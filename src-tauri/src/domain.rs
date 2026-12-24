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
pub fn historical_habit(t: &V, today: &str) -> bool {
    let occurrence = text(&t["occurrence"]);
    (t["habit"] == true && !occurrence.is_empty() && occurrence != today)
        || (t["legacyOccurrence"] == true && !t["fromRecurring"].is_null() && occurrence.is_empty())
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
const RETENTION: i64 = 30 * 86400000;
fn trash_deadline(row: &V) -> i64 {
    row["deletedAt"]
        .as_i64()
        .or_else(|| row["updated"].as_i64())
        .unwrap_or(i64::MAX)
        .saturating_add(RETENTION)
}
impl Edit<'_> {
    fn expire_trash(&mut self) -> Result<()> {
        // Keep only a deletion marker so offline replicas and references to logged time remain valid.
        let keys = {
            let mut query=self.c.prepare("SELECT k FROM records WHERE (k GLOB 't:*' OR k GLOB 'goal:*' OR k GLOB 'period:*' OR k GLOB 'project:*' OR k GLOB 'routine:*') AND json_extract(body,'$.removed')=1 AND json_extract(body,'$.purged') IS NOT 1 AND coalesce(json_extract(body,'$.deletedAt'),json_extract(body,'$.updated'))<=?")?;
            let rows = query.query_map([self.at - RETENTION], |r| r.get::<_, String>(0))?;
            rows.collect::<rusqlite::Result<Vec<_>>>()?
        };
        for key in keys {
            let row = self.get(&key)?;
            if row["removed"] != true || trash_deadline(&row) > self.at {
                continue;
            }
            let mut marker = json!({"removed":true,"purged":true,"updated":self.at});
            if key.starts_with("t:") {
                marker["title"] = json!("Deleted task");
            }
            self.put(&key, marker);
        }
        Ok(())
    }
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
        let tasks = self.list("t:")?;
        let plan: Vec<V> = self
            .list(&format!("a:{d}:"))?
            .into_values()
            .filter(|v| {
                tasks
                    .get(&format!("t:{}", text(&v["task"])))
                    .is_some_and(|t| t["removed"] != true)
            })
            .filter(|v| v["removed"] != true && v["suppressed"] != true)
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
    pub(crate) fn generate(&mut self, today: &str) -> Result<()> {
        let today = date(today)?;
        let off = self.list("off:")?;
        for (key, mut r) in self.list("routine:")? {
            if r["state"] != "active" || r["removed"] == true {
                continue;
            }
            let id = &key[8..];
            let start = date(text(&r["start"]))?;
            let mut d = date(text(&r["last"]))
                .ok()
                .and_then(|d| d.succ_opt())
                .unwrap_or(start)
                .max(start);
            // A habit resets at the tracking boundary. Offline gaps are not debts.
            if r["policy"] == "habit" {
                d = d.max(today);
            }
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
                    if t["suppressed"] != true
                        && t["removed"] != true
                        && t["routine"] == id
                        && t["done"].is_null()
                        && t["archived"] != true
                    {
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
                        self.put(&format!("t:{tk}"),json!({"title":title,"column":"Ready","board":"main","routine":id,"occurrence":ds,"habit":policy=="habit","category":r["category"],"estimate":r["minutes"],"project":r["project"],"created":self.at}));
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
    fn reconcile_off(&mut self, old: Rows, today: &str) -> Result<()> {
        let off = self.list("off:")?;
        let covered = |rows: &Rows, day: &str| {
            rows.values()
                .any(|o| o["removed"] != true && text(&o["start"]) <= day && text(&o["end"]) >= day)
        };
        let logs = self.list("s:")?;
        let timers = self.timers()?;
        for (k, mut t) in self.list("t:")? {
            let ds = text(&t["occurrence"]).to_owned();
            if ds.is_empty() || t["manual"] == true || !t["done"].is_null() {
                continue;
            }
            let id = &k[2..];
            let hide = covered(&off, &ds)
                && !logs
                    .values()
                    .chain(timers.values())
                    .any(|x| x["task"] == id && x["removed"] != true);
            if hide != (t["suppressed"] == true) {
                t["suppressed"] = json!(hide);
                self.put(&k, t);
                let ak = format!("a:{ds}:{id}");
                let mut a = self.get(&ak)?;
                if a.is_object() {
                    a["suppressed"] = json!(hide);
                    self.put(&ak, a)
                }
            }
        }
        let templates = self.list("routine:")?;
        let mut seen = std::collections::HashSet::new();
        for o in old.values().filter(|o| o["removed"] != true) {
            let mut d = date(text(&o["start"]))?;
            let end = date(text(&o["end"]))?.min(date(today)?);
            ensure!((end - d).num_days() < 36525, "Time off range too long");
            while d <= end {
                let ds = d.to_string();
                if !covered(&off, &ds) && seen.insert(d) {
                    for (k, r) in &templates {
                        let id = &k[8..];
                        if r["state"] != "active"
                            || r["removed"] == true
                            || r["trashGaps"].as_array().is_some_and(|gaps| {
                                gaps.iter().any(|gap| {
                                    text(&gap[0]) <= ds.as_str() && ds.as_str() < text(&gap[1])
                                })
                            })
                            || (r["policy"] == "habit" && ds.as_str() < today)
                            || (if r["policy"] == "after" {
                                ds.as_str() < r["next"].as_str().unwrap_or(text(&r["start"]))
                            } else {
                                !due(r, d)
                            })
                            || !self.get(&format!("occ:{id}:{ds}"))?.is_null()
                        {
                            continue;
                        }
                        if matches!(text(&r["policy"]), "after" | "consolidate")
                            && self.list("t:")?.values().any(|x| {
                                x["suppressed"] != true
                                    && x["removed"] != true
                                    && x["routine"] == id
                                    && x["done"].is_null()
                                    && x["archived"] != true
                            })
                        {
                            continue;
                        }
                        self.execute(Action::Occurrence {
                            id: id.into(),
                            day: ds.clone(),
                        })?;
                        let tk = format!("t:occ-{id}-{ds}");
                        let mut task = self.get(&tk)?;
                        task["manual"] = json!(false);
                        self.put(&tk, task);
                    }
                }
                d = d.succ_opt().context("Date overflow")?;
            }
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
            Action::Transfer { today, moves } => {
                ensure!(today == d, "Day changed. Refresh preview.");
                crate::unfinished::transfer(self, &d, moves)?;
            }
            Action::TaskBatch { today, changes } => {
                ensure!(today == d, "Day changed. Refresh preview.");
                crate::assistant::patch(self, changes, &d)?;
            }
            Action::PlanTrash { key, restore } => {
                ensure!(
                    key.split_once(':').is_some_and(|(group, id)| matches!(
                        group,
                        "goal" | "period" | "project" | "routine"
                    ) && !id.is_empty()),
                    "Invalid planning item"
                );
                let mut row = self.get(&key)?;
                ensure!(
                    row["title"].is_string() && row["purged"] != true,
                    "Item no longer available"
                );
                ensure!(
                    (row["removed"] == true) == restore,
                    "Item changed. Refresh first."
                );
                if restore {
                    ensure!(
                        self.at < trash_deadline(&row),
                        "Trash recovery period ended"
                    );
                }
                if restore && key.starts_with("routine:") {
                    // Skip dates in Trash even if a time-off range is later cleared.
                    let start = day(
                        n(&row["deletedAt"]),
                        prefs["boundary"].as_i64().unwrap_or(4).clamp(0, 23),
                    );
                    if start < d {
                        let mut gaps = row["trashGaps"].as_array().cloned().unwrap_or_default();
                        gaps.push(json!([start, d]));
                        row["trashGaps"] = json!(gaps);
                    }
                    row["last"] = json!(d);
                }
                row["removed"] = json!(!restore);
                row["deletedAt"] = if restore { V::Null } else { json!(self.at) };
                row["updated"] = json!(self.at);
                self.put(&key, row);
            }
            Action::DeleteTask { id } => {
                let mut task = self.task(&id)?;
                let key = format!("timer:{id}");
                let timer = self.get(&key)?;
                if timer.is_object() && timer["status"] != "finished" {
                    self.end(&key, timer);
                }
                task["removed"] = json!(true);
                task["deletedAt"] = json!(self.at);
                task["updated"] = json!(self.at);
                self.put(&format!("t:{id}"), task);
            }
            Action::RestoreTask { id } => {
                let key = format!("t:{id}");
                let mut task = self.get(&key)?;
                ensure!(task["removed"] == true, "Task is not in Trash");
                ensure!(
                    task["purged"] != true && self.at < trash_deadline(&task),
                    "Trash recovery period ended"
                );
                task["deletedAt"] = V::Null;
                if let Some(board) = task["board"]
                    .as_str()
                    .filter(|id| !id.is_empty() && *id != "main")
                {
                    let record = self.get(&format!("board:{board}"))?;
                    let columns = record["columns"].as_array().context("Missing board")?;
                    if !columns
                        .iter()
                        .take(columns.len().saturating_sub(1))
                        .any(|col| col == &task["column"])
                    {
                        task["column"] = columns.first().context("Missing column")?.clone();
                    }
                }
                task["removed"] = json!(false);
                task["updated"] = json!(self.at);
                self.put(&key, task);
            }
            Action::ClearOff { start, end } => {
                let lo = date(&start)?;
                let hi = date(&end)?;
                ensure!(lo <= hi, "Invalid time off range");
                let old = self.list("off:")?;
                for (k, o) in &old {
                    if o["removed"] == true
                        || text(&o["start"]) > end.as_str()
                        || text(&o["end"]) < start.as_str()
                    {
                        continue;
                    }
                    let mut removed = o.clone();
                    removed["removed"] = json!(true);
                    self.put(k, removed);
                    for (field, edge) in [("end", lo.pred_opt()), ("start", hi.succ_opt())] {
                        let mut piece = o.clone();
                        let id = uid();
                        piece["id"] = json!(id);
                        piece["uid"] = json!(id);
                        piece[field] = json!(edge.context("Date overflow")?.to_string());
                        if text(&piece["start"]) <= text(&piece["end"]) {
                            self.put(&format!("off:{id}"), piece)
                        }
                    }
                }
                self.reconcile_off(old, &d)?;
            }
            Action::Reorder { id, before } => {
                let t = self.task(&id)?;
                let dest = self.task(&before)?;
                ensure!(
                    t["board"] == dest["board"]
                        && t["column"] == dest["column"]
                        && t["done"].is_null()
                        && dest["done"].is_null(),
                    "Choose an open card in this column"
                );
                let mut cards: Vec<_> = self
                    .list("t:")?
                    .into_iter()
                    .filter(|(_, x)| {
                        x["board"] == t["board"]
                            && x["column"] == t["column"]
                            && !historical_habit(x, &d)
                            && x["archived"] != true
                            && x["removed"] != true
                            && x["suppressed"] != true
                            && x["done"].is_null()
                    })
                    .collect();
                cards.sort_by_key(|(_, x)| x["order"].as_i64().unwrap_or(n(&x["created"])));
                let i = cards
                    .iter()
                    .position(|(k, _)| k[2..] == id)
                    .context("Card no longer active")?;
                let j = cards
                    .iter()
                    .position(|(k, _)| k[2..] == before)
                    .context("Card no longer active")?;
                let item = cards.remove(i);
                cards.insert(j, item);
                for (rank, (k, mut x)) in cards.into_iter().enumerate() {
                    x["order"] = json!(rank);
                    self.put(&k, x)
                }
            }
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
                if op == "note" {
                    ensure!(
                        (key.starts_with("completion:") && x["legacy"] == true)
                            || (key.starts_with("s:") && x["status"] == "finished"),
                        "Select a finished entry"
                    );
                    x["note"] = json!(note);
                } else if key.starts_with("completion:") && x["legacy"] == true {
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
                ensure!(
                    r["removed"] != true,
                    "Restore this routine from Trash first"
                );
                let occ = format!("occ:{id}:{day}");
                ensure!(r["state"] != "archived", "Template archived");
                if let Some(tid) = self.get(&occ)?["task"].as_str() {
                    let mut t = self.task(tid)?;
                    ensure!(t["suppressed"] == true, "An occurrence already exists");
                    t["suppressed"] = json!(false);
                    t["manual"] = json!(true);
                    self.put(&format!("t:{tid}"), t);
                    let ak = format!("a:{day}:{tid}");
                    let mut a = self.get(&ak)?;
                    if a.is_object() {
                        a["suppressed"] = json!(false);
                        self.put(&ak, a)
                    }
                    return Ok(());
                }
                let tk = format!("occ-{id}-{day}");
                self.put(&format!("t:{tk}"),json!({"title":r["title"],"column":"Ready","board":"main","routine":id,"occurrence":day,"manual":true,"category":r["category"],"habit":r["policy"]=="habit","estimate":r["minutes"],"project":r["project"],"created":self.at}));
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
                let off = key.starts_with("off:");
                let old = if off {
                    ensure!(
                        date(text(&value["start"]))? <= date(text(&value["end"]))?,
                        "Invalid time off"
                    );
                    self.list("off:")?
                } else {
                    Rows::new()
                };
                put_record(self, key, value)?;
                if off {
                    self.reconcile_off(old, &d)?
                }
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
                self.expire_trash()?;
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
