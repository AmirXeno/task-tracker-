use crate::{
    domain::{date, day, historical_habit},
    store::*,
};
use anyhow::{ensure, Context, Result};
use chrono::{Datelike, Days, Local, TimeZone};
#[path = "smart.rs"]
pub(crate) mod smart;
use serde::Deserialize;
use serde_json::{json, Value as V};
use std::collections::{BTreeMap, HashSet};

fn s(v: &V) -> &str {
    v.as_str().unwrap_or("")
}
fn active(v: &V) -> bool {
    v["removed"] != true && v["suppressed"] != true && v["purged"] != true
}
fn routine(t: &V) -> bool {
    t["habit"] == true
        || t["legacyOccurrence"] == true
        || ["routine", "occurrence", "fromRecurring", "missingRoutineId"]
            .iter()
            .any(|k| !t[*k].is_null())
}
fn open_task(t: &V, today: &str) -> bool {
    active(t) && t["archived"] != true && t["done"].is_null() && !historical_habit(t, today)
}
pub fn tracking(rows: &Rows, at: i64) -> String {
    day(
        at,
        rows.get("prefs:general")
            .and_then(|v| v["boundary"].as_i64())
            .unwrap_or(4)
            .clamp(0, 23),
    )
}
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Move {
    pub id: String,
    pub sources: Vec<String>,
    pub day: String,
    pub minutes: i64,
}

pub fn transfer(e: &mut Edit, today: &str, moves: Vec<Move>) -> Result<()> {
    ensure!(
        !moves.is_empty() && moves.len() <= 500,
        "Select 1–500 moves"
    );
    let mut used = HashSet::new();
    let mut targets = HashSet::new();
    let slots = e.list("a:")?;
    for m in moves {
        let t = e.task(&m.id)?;
        ensure!(
            open_task(&t, today) && !routine(&t),
            "Choose an open non-routine task"
        );
        let timer = e.get(&format!("timer:{}", m.id))?;
        ensure!(
            timer.is_null() || timer["status"] == "finished",
            "Stop the active timer first"
        );
        ensure!(
            date(&m.day)? >= date(today)?
                && date(&m.day)?.to_string() == m.day
                && (1..=1440).contains(&m.minutes),
            "Check date and minutes"
        );
        let target = format!("a:{}:{}", m.day, m.id);
        ensure!(
            targets.insert(target.clone()),
            "Two moves share a destination"
        );
        let dest = e.get(&target)?;
        ensure!(
            dest.is_null()
                || (dest["removed"] == true
                    && dest["suppressed"] != true
                    && dest["rescheduledOn"] != today),
            "Destination occupied or moved in this batch"
        );

        ensure!(
            !m.sources.is_empty()
                || !slots
                    .values()
                    .any(|a| active(a) && a["task"] == m.id && s(&a["day"]) >= today),
            "Choose the source appointment"
        );
        for key in m.sources {
            ensure!(
                key.starts_with("a:") && used.insert(key.clone()) && !targets.contains(&key),
                "Invalid or duplicate source"
            );
            let mut a = e.get(&key)?;
            ensure!(
                active(&a)
                    && a["task"] == m.id
                    && a["routine"] != true
                    && key == format!("a:{}:{}", s(&a["day"]), m.id),
                "Appointment changed"
            );
            a["removed"] = json!(true);
            a["rescheduledOn"] = json!(today);
            e.put(&key, a);
        }
        e.execute(Action::Allocate {
            id: m.id,
            day: m.day,
            minutes: m.minutes,
        })?;
    }
    Ok(())
}

pub fn work(rows: &Rows, today: &str, default: i64) -> Vec<V> {
    let mut dates: BTreeMap<&str, BTreeMap<&str, &str>> = BTreeMap::new();
    let mut slots: BTreeMap<&str, Vec<V>> = BTreeMap::new();
    let mut postponed: BTreeMap<&str, HashSet<&str>> = BTreeMap::new();
    let mut spent: BTreeMap<&str, i64> = BTreeMap::new();
    for (key, v) in rows {
        let id = s(&v["task"]);
        let d = s(&v["day"]);
        if key.starts_with("a:") && v["suppressed"] != true {
            if v["removed"] == true && !s(&v["rescheduledOn"]).is_empty() {
                postponed
                    .entry(id)
                    .or_default()
                    .insert(s(&v["rescheduledOn"]));
            }
            if active(v) {
                slots
                    .entry(id)
                    .or_default()
                    .push(json!({"key":key,"day":d,"minutes":v["minutes"]}));
            }
            if d < today && (active(v) || s(&v["rescheduledOn"]) > d) {
                dates
                    .entry(id)
                    .or_default()
                    .entry(d)
                    .or_insert("unreviewed");
            }
        } else if key.starts_with("review:") {
            if let Some(outcomes) = v["outcomes"].as_object() {
                for (task, out) in outcomes {
                    if matches!(s(out), "partial" | "notDone" | "skipped" | "done") {
                        dates.entry(task).or_default().insert(&key[7..], s(out));
                    }
                }
            }
        } else if active(v)
            && (key.starts_with("s:")
                || (key.starts_with("completion:")
                    && v["legacy"] == true
                    && v["timeReview"] != "pending"))
        {
            *spent.entry(id).or_default() += v[if key.starts_with("s:") {
                "elapsed"
            } else {
                "ms"
            }]
            .as_i64()
            .unwrap_or(0)
            .max(0);
        }
    }
    let mut items = vec![];
    for (key, t) in rows.range("t:".to_string().."t;".to_string()) {
        if !open_task(t, today) {
            continue;
        }
        let id = &key[2..];
        let due = s(&t["due"]);
        let overdue = !due.is_empty() && due < today;
        let history = dates.remove(id).unwrap_or_default();
        if !overdue && !history.values().any(|v| *v != "done") {
            continue;
        }
        let plans = slots.remove(id).unwrap_or_default();
        let next = plans
            .iter()
            .find(|p| s(&p["day"]) >= today)
            .map(|p| s(&p["day"]));
        let last = history
            .values()
            .rev()
            .find(|v| **v != "unreviewed")
            .copied()
            .unwrap_or("");
        let logged = spent.get(id).copied().unwrap_or(0);
        let left = t["estimate"].as_i64().unwrap_or(0) - logged / 60000;
        let timer = rows
            .get(&format!("timer:{id}"))
            .is_some_and(|x| x["status"] != "finished");
        let reason = if routine(t) {
            "Routine"
        } else if next.is_some() {
            "Already planned"
        } else if last == "skipped" {
            "Skipped"
        } else if last == "done" {
            "Check review"
        } else if timer {
            "Timer active"
        } else {
            ""
        };
        items.push(json!({"postponements":postponed.get(id).map_or(0,HashSet::len),"id":id,"title":t["title"],"project":t["project"],"priority":t["priority"],"due":due,"overdue":overdue,"history":history,"latest":last,"routine":routine(t),"next":next,"slots":plans,"logged":logged/60000,"minutes":if left>0{left}else{default},"estimated":left<=0,"reason":reason,"timer":timer}));
    }
    items.sort_by_key(|t| {
        (
            !t["overdue"].as_bool().unwrap(),
            match s(&t["priority"]) {
                "High" => 0,
                "Low" => 2,
                _ => 1,
            },
            t["history"]
                .as_object()
                .and_then(|o| o.keys().next())
                .cloned()
                .unwrap_or_else(|| s(&t["due"]).to_string()),
            s(&t["id"]).to_string(),
        )
    });
    items
}

// Generate future occurrences only in the in-memory edit overlay. Never commit it.
pub fn calendar(
    c: &rusqlite::Connection,
    at: i64,
    today: &str,
    len: u64,
    details: bool,
) -> Result<Vec<V>> {
    let mut edit = Edit {
        c,
        at,
        rows: Rows::new(),
    };
    let prefs = edit.get("prefs:general")?;
    let off = edit.list("off:")?;
    let mut days = vec![];
    for n in 0..len {
        let d = date(today)?
            .checked_add_days(Days::new(n))
            .context("Invalid range")?;
        let ds = d.to_string();
        edit.generate(&ds)?;
        let dow = d.weekday().num_days_from_sunday() as usize;
        let holiday = off
            .values()
            .any(|o| active(o) && s(&o["start"]) <= ds.as_str() && ds.as_str() <= s(&o["end"]));
        let mut booked = 0;
        let mut major = 0;
        let mut remaining = 1440;
        if n == 0 {
            let hour = prefs["boundary"].as_i64().unwrap_or(4).clamp(0, 23) as u32;
            let tomorrow = d.succ_opt().context("Tracking date overflow")?;
            let end = tomorrow
                .and_hms_opt(hour, 0, 0)
                .context("Invalid boundary")?;
            remaining = (0..=180)
                .find_map(|m| {
                    Local
                        .from_local_datetime(&(end + chrono::Duration::minutes(m)))
                        .earliest()
                })
                .map_or(0, |t| ((t.timestamp_millis() - at) / 60000).clamp(0, 1440));
        }
        let mut appointments = vec![];
        for a in edit
            .list(&format!("a:{ds}:"))?
            .values()
            .filter(|a| active(a))
        {
            let id = s(&a["task"]);
            let t = edit.get(&format!("t:{id}"))?;
            if !active(&t) || t.is_null() {
                continue;
            }
            if a["minutes"].as_i64().unwrap_or(0) >= 60 {
                major += 1
            }
            booked += a["minutes"].as_i64().unwrap_or(0);
            if details {
                appointments.push(json!({"id":id,"title":t["title"],"minutes":a["minutes"],"done":!t["done"].is_null(),"routine":routine(&t)}));
            }
        }
        days.push(json!({"major":major,"remainingToday":remaining,"day":ds,"dow":dow,"booked":booked,"off":holiday,"capacity":prefs["availability"][dow].as_f64().map(|h|(h*60.).round() as i64),"tasks":appointments}));
    }
    Ok(days)
}
pub fn suggest(items: &[V], days: &[V], options: &V) -> Result<V> {
    let ids = options["ids"].as_array().context("Select tasks")?;
    ensure!(
        ids.iter().all(|id| items.iter().any(|t| t["id"] == *id)),
        "Task no longer in queue. Refresh preview."
    );
    let mut result = vec![];
    let mut excluded = vec![];
    let mut free: Vec<_> = days
        .iter()
        .map(|d| {
            if d["off"] == true
                || options["rest"]
                    .as_array()
                    .is_some_and(|r| r.contains(&d["dow"]))
            {
                return 0;
            }
            d["capacity"]
                .as_i64()
                .or_else(|| options["limits"][s(&d["day"])].as_i64())
                .unwrap_or(0)
                .clamp(0, 1440)
                - d["booked"].as_i64().unwrap_or(0)
        })
        .collect();
    for item in items.iter().filter(|t| ids.contains(&t["id"])) {
        let m = item["minutes"].as_i64().unwrap_or(0);
        if item["reason"] == "" {
            if let Some(j) = free.iter().position(|f| *f >= m) {
                free[j] -= m;
                let sources: Vec<_> = item["slots"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .map(|p| &p["key"])
                    .collect();
                result.push(
                    json!({"id":item["id"],"day":days[j]["day"],"minutes":m,"sources":sources}),
                );
                continue;
            }
        }
        excluded.push(json!({"id":item["id"],"reason":if item["reason"]==""{"No known capacity"}else{s(&item["reason"])}}));
    }
    Ok(json!({"moves":result,"excluded":excluded}))
}
