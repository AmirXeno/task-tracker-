use crate::store::*;
use anyhow::{bail, ensure, Context, Result};
use chrono::{Datelike, Days, Local, NaiveDate, TimeZone, Timelike};
use serde_json::{json, Value as V};
pub fn date(s: &str) -> Result<NaiveDate> {
    Ok(NaiveDate::parse_from_str(s, "%Y-%m-%d")?)
}
pub fn day(at: i64, h: i64) -> String {
    let t = Local.timestamp_millis_opt(at).unwrap();
    let d = t.date_naive();
    if i64::from(t.hour()) < h {
        d.pred_opt().unwrap()
    } else {
        d
    }
    .to_string()
}
fn n(v: &V) -> i64 {
    v.as_i64().unwrap_or(0)
}
fn text(v: &V) -> &str {
    v.as_str().unwrap_or("")
}
fn settle(x: &mut V, at: i64) {
    if x["status"] != "running" {
        return;
    }
    let start = n(&x["since"]);
    let end = if n(&x["until"]) > 0 {
        at.min(n(&x["until"]))
    } else {
        at
    };
    if end > start {
        let mut ranges = x["ranges"].as_array().cloned().unwrap_or_default();
        ranges.push(json!([start, end]));
        x["ranges"] = json!(ranges);
        x["elapsed"] = json!(n(&x["elapsed"]) + end - start);
    }
    x["since"] = V::Null;
    x["status"] = json!("paused");
}
fn due(r: &V, d: NaiveDate) -> bool {
    let dow = d.weekday().num_days_from_sunday();
    let Ok(start) = date(text(&r["start"])) else {
        return false;
    };
    if d < start || date(text(&r["end"])).is_ok_and(|v| d > v) {
        return false;
    }
    match text(&r["repeat"]) {
        "weekdays" => (1..=5).contains(&dow),
        "weekly" => dow as i64 == n(&r["weekday"]),
        "selected" => r["days"]
            .as_array()
            .is_some_and(|days| days.contains(&json!(dow))),
        "interval" => (d - start).num_days() % n(&r["every"]).max(1) == 0,
        _ => true,
    }
}
impl Edit<'_> {
    pub fn finish(&mut self, id: String, d: &str, capture: bool) -> Result<()> {
        let mut t = self.task(&id)?;
        if t["done"].is_null() {
            if capture {
                self.baseline(d, false)?;
            }
            for (k, x) in self.timers()? {
                if x["task"] == id {
                    self.end(&k, x)
                }
            }
            t["done"] = json!(self.at);
            t["doneDay"] = json!(d);
            t["inbox"] = json!(false);
            if let Some(rid) = t["routine"].as_str() {
                let rk = format!("routine:{rid}");
                let mut r = self.get(&rk)?;
                if r["policy"] == "after" {
                    let next = date(d)?
                        .checked_add_days(Days::new(n(&r["every"]).clamp(1, 36500) as u64))
                        .context("Invalid interval")?;
                    r["next"] = json!(next.to_string());
                    self.put(&rk, r);
                }
            }
        } else {
            t["done"] = V::Null;
            t["doneDay"] = V::Null;
        }
        self.put(&format!("t:{id}"), t);
        Ok(())
    }

    fn baseline(&mut self, d: &str, manual: bool) -> Result<()> {
        let k = format!("base:{d}");
        let old = self.get(&k)?;
        if !old.is_null() && !manual {
            return Ok(());
        }
        let plan: Vec<V> = self
            .list(&format!("a:{d}:"))?
            .into_values()
            .filter(|v| v["removed"] != true)
            .collect();
        self.put(&k,json!({"day":d,"at":self.at,"plan":plan,"manual":manual,"original":if old.is_null(){json!(plan)}else{old["original"].clone()}}));
        Ok(())
    }
    fn timers(&mut self) -> Result<Rows> {
        let mut out = Rows::new();
        for (k, v) in self.list("timer:")? {
            if v["status"] != "finished" {
                out.insert(k, v);
            }
        }
        Ok(out)
    }
    fn end(&mut self, k: &str, mut x: V) {
        settle(&mut x, self.at);
        x["status"] = json!("finished");
        x["ended"] = json!(self.at);
        self.put(&format!("s:{}", text(&x["id"])), x);
        self.put(k, json!({"status":"finished"}));
    }
    fn pause_others(&mut self, except: &str) -> Result<()> {
        for (k, mut x) in self.timers()? {
            if k != except && x["status"] == "running" {
                settle(&mut x, self.at);
                self.put(&k, x)
            }
        }
        Ok(())
    }
    fn generate(&mut self, today: &str) -> Result<()> {
        let today = date(today)?;
        let off = self.list("off:")?;
        for (key, mut r) in self.list("routine:")? {
            if r["state"] != "active" {
                continue;
            }
            let id = &key[8..];
            let start = date(text(&r["start"]))?;
            let mut d = date(text(&r["last"]))
                .ok()
                .and_then(|d| d.succ_opt())
                .unwrap_or(start)
                .max(start);
            if d > today {
                continue;
            }
            ensure!(
                (today - d).num_days() < 36525,
                "Check the recurrence start date"
            );
            let policy = text(&r["policy"]).to_owned();
            let mut pending = String::new();
            if policy == "consolidate" || policy == "after" {
                for (k, t) in self.list("t:")? {
                    if t["routine"] == id && t["done"].is_null() && t["archived"] != true {
                        pending = k[2..].to_string();
                        break;
                    }
                }
            }
            while d <= today {
                let ds = d.to_string();
                let skip = off.values().any(|o| {
                    o["removed"] != true
                        && text(&o["start"]) <= ds.as_str()
                        && text(&o["end"]) >= ds.as_str()
                });
                let matches = if policy == "after" {
                    d >= date(text(&r["next"])).unwrap_or(start) && pending.is_empty()
                } else {
                    due(&r, d)
                };
                if matches && !skip {
                    let tk = format!("occ-{id}-{ds}");
                    if policy == "consolidate" && !pending.is_empty() {
                        self.put(
                            &format!("miss:{id}:{ds}"),
                            json!({"task":pending,"day":ds,"routine":id}),
                        );
                    } else if self.get(&format!("occ:{id}:{ds}"))?.is_null() {
                        let title = &r["title"];
                        self.put(&format!("t:{tk}"),json!({"title":title,"column":"Ready","board":"main","routine":id,"occurrence":ds,"habit":policy=="habit","estimate":r["minutes"],"project":r["project"],"created":self.at}));
                        self.put(&format!("occ:{id}:{ds}"), json!({"task":tk}));
                        self.put(
                            &format!("a:{ds}:{tk}"),
                            json!({"day":ds,"task":tk,"minutes":r["minutes"]}),
                        );
                        pending = tk;
                    }
                }
                d = d.succ_opt().context("Invalid date")?
            }
            r["last"] = json!(today.to_string());
            self.put(&key, r);
        }
        Ok(())
    }
    pub fn execute(&mut self, a: Action) -> Result<()> {
        let prefs = self.get("prefs:general")?;
        let d = day(
            self.at,
            prefs["boundary"].as_i64().unwrap_or(4).clamp(0, 23),
        );
        match a {
            Action::Allocate { id, day, minutes } => {
                let mut t = self.task(&id)?;
                date(&day)?;
                ensure!((0..=1440).contains(&minutes), "Invalid minutes");
                let key = format!("a:{day}:{id}");
                let mut row = self.get(&key)?;
                if minutes == 0 {
                    ensure!(
                        row.is_object() && row["routine"] != true,
                        "Select a regular allocation"
                    );
                    row["removed"] = json!(true);
                } else {
                    ensure!(t["done"].is_null(), "Task completed");
                    row["day"] = json!(day);
                    row["task"] = json!(id);
                    row["minutes"] = json!(minutes);
                    row["removed"] = json!(false);
                    t["inbox"] = json!(false);
                    self.put(&format!("t:{id}"), t);
                }
                self.put(&key, row);
            }
            Action::Correct {
                key,
                minutes,
                day,
                op,
                note,
            } => {
                let mut x = self.get(&key)?;
                ensure!(x.is_object(), "Missing time record");
                if key.starts_with("completion:") && x["legacy"] == true {
                    ensure!(
                        (0..=1000000).contains(&minutes)
                            && matches!(op.as_str(), "accept" | "edit"),
                        "Invalid time correction"
                    );
                    if x["originalMs"].is_null() {
                        x["originalMs"] = x["ms"].clone()
                    }
                    x["ms"] = if op == "accept" {
                        x["originalMs"].clone()
                    } else {
                        json!(minutes * 60000)
                    };
                    x["timeReview"] = json!(if op == "accept" {
                        "accepted"
                    } else {
                        "corrected"
                    });
                } else {
                    ensure!(
                        key.starts_with("s:") && x["status"] == "finished",
                        "Finish the timer first"
                    );
                    match op.as_str() {
                        "remove" | "restore" => x["removed"] = json!(op == "remove"),
                        "edit" => {
                            date(&day)?;
                            ensure!((0..=1440).contains(&minutes), "Use 0–1440 minutes");
                            if x["originalSession"].is_null() {
                                x["originalSession"] = x.clone()
                            }
                            x["manual"] = json!(true);
                            x["kind"] = json!("manual");
                            x["ranges"] = json!([]);
                            x["segments"] = json!([]);
                            x["elapsed"] = json!(minutes * 60000);
                            x["durationMs"] = json!(minutes * 60000);
                            x["day"] = json!(day);
                            x["note"] = json!(note);
                        }
                        _ => bail!("Unknown correction"),
                    }
                }
                x["updated"] = json!(self.at);
                self.put(&key, x);
            }
            Action::Occurrence { id, day } => {
                ensure!(date(&day)? <= date(&d)?, "Choose today or a past day");
                let r = self.get(&format!("routine:{id}"))?;
                ensure!(r["title"].is_string(), "Unknown template");
                let occ = format!("occ:{id}:{day}");
                ensure!(self.get(&occ)?.is_null(), "An occurrence already exists");
                let tk = format!("occ-{id}-{day}");
                self.put(&format!("t:{tk}"),json!({"title":r["title"],"column":"Ready","board":"main","routine":id,"occurrence":day,"manual":true,"habit":r["policy"]=="habit","estimate":r["minutes"],"project":r["project"],"created":self.at}));
                self.put(&occ, json!({"task":tk}));
                self.put(
                    &format!("a:{day}:{tk}"),
                    json!({"day":day,"task":tk,"minutes":r["minutes"]}),
                );
            }
            Action::Resolve { id, local } => {
                let k = format!("conflict:{id}");
                let mut row = self.get(&k)?;
                ensure!(
                    row.is_object() && row["resolved"] != true,
                    "Already resolved"
                );
                let target = text(&row["key"]);
                if local {
                    ensure!(
                        self.get(target)? == row["right"],
                        "Record changed since conflict. Compare and edit manually."
                    );
                    self.put(target, row["left"].clone());
                }
                row["resolved"] = json!(true);
                self.put(&k, row);
            }
            Action::Put { key, value } => {
                let generate = key.starts_with("routine:");
                put_record(self, key, value)?;
                if generate {
                    self.generate(&d)?
                }
            }
            Action::Baseline => self.baseline(&d, true)?,
            Action::Plan { id, day, minutes } => {
                let t = self.task(&id)?;
                ensure!(t["done"].is_null(), "Task completed");
                ensure!((0..=1440).contains(&minutes), "Invalid planned duration");
                if !day.is_empty() {
                    date(&day)?;
                }
                for (k, mut v) in self.list("a:")? {
                    if v["task"] == id
                        && v["removed"] != true
                        && text(&v["day"]) != day
                        && (text(&v["day"]) <= d.as_str() || day.is_empty())
                    {
                        v["removed"] = json!(true);
                        v["rescheduledOn"] = json!(d);
                        self.put(&k, v);
                    }
                }
                if !day.is_empty() {
                    self.put(
                        &format!("a:{day}:{id}"),
                        json!({"day":day,"task":id,"minutes":minutes,"at":self.at}),
                    );
                }
                let mut task = t;
                task["inbox"] = json!(false);
                self.put(&format!("t:{id}"), task);
            }
            Action::Finish { id } => self.finish(id, &d, true)?,
            Action::Review { value } => self.submit_review(value, &d)?,
            Action::Timer {
                id,
                mode,
                minutes,
                parallel,
            } => {
                let t = self.task(&id)?;
                ensure!(
                    t["done"].is_null() && t["archived"] != true,
                    "Task is not open"
                );
                ensure!(
                    matches!(mode.as_str(), "stopwatch" | "countdown" | "pomodoro")
                        && (1..=1440).contains(&minutes),
                    "Invalid timer"
                );
                self.baseline(&d, false)?;
                let key = format!("timer:{id}");
                let mut x = self.get(&key)?;
                if !parallel {
                    self.pause_others(&key)?;
                }
                if x.is_null() || x["status"] == "finished" {
                    x = json!({"id":uid(),"task":id,"mode":mode,"ranges":[],"elapsed":0,"limit":if mode=="stopwatch"{0}else{minutes*60000},"cycle":0});
                }
                ensure!(
                    matches!(text(&x["status"]), "" | "paused" | "recovery"),
                    "Session needs attention"
                );
                let left = n(&x["limit"]) - n(&x["elapsed"]);
                ensure!(
                    n(&x["limit"]) == 0 || left > 0,
                    "Finish or extend the session"
                );
                x["since"] = json!(self.at);
                x["until"] = json!(if left > 0 { self.at + left } else { 0 });
                x["status"] = json!("running");
                self.put(&key, x);
            }
            Action::Control { id, op } => {
                let k = format!("timer:{id}");
                let mut x = self.get(&k)?;
                ensure!(x.is_object() && x["status"] != "finished", "Missing timer");
                match op.as_str() {
                    "pause" => {
                        ensure!(x["status"] == "running", "Not running");
                        settle(&mut x, self.at);
                        self.put(&k, x)
                    }
                    "finish" => self.end(&k, x),
                    "extend" | "focus" => {
                        ensure!(
                            x["status"] == "expired"
                                || x["status"] == "ready"
                                || x["status"] == "break",
                            "Not waiting"
                        );
                        self.baseline(&d, false)?;
                        self.pause_others(&k)?;
                        let dur = if op == "focus" {
                            prefs["focus"].as_i64().unwrap_or(25).clamp(1, 180)
                        } else {
                            10
                        } * 60000;
                        x["limit"] = json!(n(&x["elapsed"]) + dur);
                        x["until"] = json!(self.at + dur);
                        x["since"] = json!(self.at);
                        x["status"] = json!("running");
                        self.put(&k, x)
                    }
                    _ => bail!("Unknown timer action"),
                }
            }
            Action::Log {
                id,
                minutes,
                day: when,
            } => {
                self.task(&id)?;
                date(&when)?;
                ensure!((1..=1440).contains(&minutes), "Invalid manual time");
                if when == d {
                    self.baseline(&d, false)?;
                }
                self.put(&format!("s:{}",uid()),json!({"day":when,"task":id,"elapsed":minutes*60000,"ranges":[],"status":"finished","manual":true}));
            }
            Action::PauseAll => self.pause_others("")?,
            Action::Tick | Action::Recover => {
                let recovery = matches!(a, Action::Recover);
                for (k, mut x) in self.timers()? {
                    if x["status"] == "running" && recovery {
                        x["uncertainSince"] = x["since"].take();
                        x["status"] = json!("recovery");
                        self.put(&k, x);
                        continue;
                    }
                    if x["status"] == "running" && n(&x["until"]) > 0 && n(&x["until"]) <= self.at {
                        settle(&mut x, self.at);
                        if x["mode"] == "pomodoro" {
                            let cycle = n(&x["cycle"]) + 1;
                            x["cycle"] = json!(cycle);
                            let long = cycle % prefs["cycles"].as_i64().unwrap_or(4).max(1) == 0;
                            let minutes = if long {
                                prefs["long"].as_i64().unwrap_or(15)
                            } else {
                                prefs["short"].as_i64().unwrap_or(5)
                            };
                            x["until"] = json!(n(&x["until"]) + minutes.clamp(1, 120) * 60000);
                            x["status"] = json!("break");
                        } else {
                            x["status"] = json!("expired")
                        }
                        self.put(&k, x.clone())
                    }
                    if x["status"] == "break" && n(&x["until"]) <= self.at {
                        x["status"] = json!("ready");
                        self.put(&k, x);
                    }
                }
                self.generate(&d)?;
            }
        }
        Ok(())
    }
}
