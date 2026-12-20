use crate::{
    domain::{date, day},
    store::*,
};
use anyhow::{ensure, Result};
use chrono::{Local, NaiveTime, TimeZone, Timelike};
use serde_json::{json, Value as V};
use std::collections::HashSet;

impl Edit<'_> {
    pub fn pending_reviews(&self) -> Result<Vec<String>> {
        let prefs = self.get("prefs:general")?;
        let boundary = prefs["boundary"].as_i64().unwrap_or(4).clamp(0, 23);
        let today = date(&day(self.at, boundary))?;
        let start = prefs["trackingStart"].as_str().and_then(|s| date(s).ok());
        let mut cursor = if let Some(start) = start {
            start
        } else {
            let first: Option<i64> = self.c.query_row(
                "SELECT (SELECT at FROM events ORDER BY rev LIMIT 1)",
                [],
                |r| r.get(0),
            )?;
            date(&day(first.unwrap_or(self.at), boundary))?
        };
        let time = NaiveTime::parse_from_str(prefs["reviewTime"].as_str().unwrap_or(""), "%H:%M")
            .unwrap_or_else(|_| NaiveTime::from_hms_opt(23, 0, 0).unwrap());
        let current = Local
            .timestamp_millis_opt(self.at)
            .single()
            .unwrap()
            .naive_local();
        let off = self.list("off:")?;
        let reviews = self.list("review:")?;
        let mut queue = vec![];
        ensure!(
            (today - cursor).num_days() < 36525,
            "Check the review tracking start date"
        );
        while cursor <= today {
            let due = if i64::from(time.hour()) < boundary {
                cursor.succ_opt().unwrap()
            } else {
                cursor
            };
            if due.and_time(time) > current {
                break;
            }
            let d = cursor.to_string();
            if !off.values().any(|o| {
                o["removed"] != true
                    && o["start"].as_str().is_some_and(|s| s <= d.as_str())
                    && o["end"].as_str().is_some_and(|s| s >= d.as_str())
            }) && !reviews
                .get(&format!("review:{d}"))
                .is_some_and(|r| matches!(r["status"].as_str(), Some("submitted" | "skipped")))
            {
                queue.push(d)
            }
            cursor = cursor.succ_opt().unwrap();
        }
        queue.reverse();
        Ok(queue)
    }
    pub fn submit_review(&mut self, mut value: V, today: &str) -> Result<()> {
        let d = value["day"].as_str().unwrap_or("").to_owned();
        ensure!(date(&d)? <= date(today)?, "Cannot close a future review");
        if value["status"] == "submitted" {
            let planned: HashSet<String> = self
                .list(&format!("a:{d}:"))?
                .values()
                .filter(|a| {
                    a["removed"] != true
                        || a["rescheduledOn"].as_str().is_some_and(|s| s > d.as_str())
                })
                .filter_map(|a| a["task"].as_str().map(str::to_owned))
                .collect();
            for (key, t) in self.list("t:")? {
                let id = &key[2..];
                if t["suppressed"] == true
                    || t["removed"] == true
                    || t["archived"] == true
                    || !t["done"].is_null()
                    || (!planned.contains(id) && t["occurrence"] != d)
                {
                    continue;
                }
                match value["outcomes"][id].as_str() {
                    Some("done") => self.finish(id.to_owned(), &d, d == today)?,
                    Some("partial" | "notDone" | "skipped") => {}
                    _ => anyhow::bail!("Choose an outcome for every open task"),
                }
            }
        } else {
            ensure!(value["status"] == "skipped", "Invalid review status")
        }
        value["submittedAt"] = json!(self.at);
        put_record(self, format!("review:{d}"), value)
    }
    pub fn review_prompt(&self) -> Result<Option<String>> {
        let p = self.get("prefs:general")?;
        if p["reviewEnabled"] == false || p["notifications"] == false {
            return Ok(None);
        }
        let today = day(self.at, p["boundary"].as_i64().unwrap_or(4).clamp(0, 23));
        if self.list("off:")?.values().any(|o| {
            o["removed"] != true
                && o["start"].as_str().is_some_and(|s| s <= today.as_str())
                && o["end"].as_str().is_some_and(|s| s >= today.as_str())
        }) {
            return Ok(None);
        }
        let pending = self.pending_reviews()?;
        let clock = self.get("prefs:reviewClock")?;
        if pending.is_empty()
            || clock["until"].as_i64().unwrap_or(0) > self.at
                && (clock["snooze"] == true || clock["latest"] == pending[0])
        {
            return Ok(None);
        }
        Ok(Some(pending[0].clone()))
    }
}
#[tauri::command]
pub fn pending_reviews(state: tauri::State<super::Db>) -> Result<Vec<String>, String> {
    super::db(&state)
        .and_then(|c| {
            Edit {
                c: &c,
                rows: Rows::new(),
                at: now(),
            }
            .pending_reviews()
        })
        .map_err(|e| e.to_string())
}
