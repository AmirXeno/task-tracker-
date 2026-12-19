use crate::{domain::date, store::*};
use anyhow::{ensure, Context, Result};
use chrono::{Local, TimeZone};
use rusqlite::{params, Connection};
use serde_json::{json, Value as V};
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;
fn num(x: &V) -> Result<i64> {
    x.as_i64().context("Expected an integer ID or timestamp")
}
fn timestamp(x: &V) -> Result<String> {
    Ok(Local
        .timestamp_millis_opt(num(x)?)
        .single()
        .context("Invalid timestamp")?
        .date_naive()
        .to_string())
}
fn get<'a>(s: &'a V, g: &str) -> Result<&'a Vec<V>> {
    s[g].as_array()
        .with_context(|| format!("Missing {g} collection"))
}
pub fn convert(c: &mut Connection, raw: &[u8]) -> Result<Update> {
    let hash = format!("{:x}", Sha256::digest(raw));
    let s: V = serde_json::from_slice(raw)?;
    ensure!(
        s["version"] == 4,
        "Only validated QuestHUD v4 exports are supported. Keep the original file."
    );
    let tx = c.transaction()?;
    if tx.query_row("SELECT count(*) FROM legacy WHERE hash=?", [&hash], |r| {
        r.get::<_, i64>(0)
    })? == 1
    {
        return snapshot(&tx);
    }
    ensure!(
        snapshot(&tx)?.rows.keys().all(|k| k.starts_with("layout:")
            || k.starts_with("prefs:")
            || k.starts_with("workspace:")),
        "Import into a fresh profile only. Existing work was left unchanged."
    );
    let groups = [
        ("categories", "category"),
        ("periods", "period"),
        ("goals", "goal"),
        ("projects", "project"),
        ("milestones", "milestone"),
        ("recurring", "routine"),
        ("quests", "t"),
        ("completed", "completion"),
        ("daysOff", "off"),
        ("sessions", "s"),
        ("allocations", "a"),
    ];
    let mut ids = BTreeMap::new();
    let mut unique = std::collections::HashSet::new();
    for (g, p) in groups {
        for x in get(&s, g)? {
            let old = num(&x["id"])?;
            let id = x["uid"]
                .as_str()
                .map(String::from)
                .unwrap_or_else(|| format!("legacy-{hash}-{p}-{old}"));
            ensure!(
                !id.is_empty()
                    && unique.insert((p, id.clone()))
                    && ids.insert((p, old), id).is_none(),
                "Duplicate identity in {g}"
            );
        }
    }
    let id = |p: &str, x: &V| -> Result<String> {
        ids.get(&(p, num(x)?))
            .cloned()
            .with_context(|| format!("Missing {p} reference {x}"))
    };
    let mut e = Edit {
        c: &tx,
        rows: Rows::new(),
        at: now(),
    };
    for (g, p) in groups {
        for x in get(&s, g)? {
            let uid = id(p, &x["id"])?;
            let mut key = format!("{p}:{uid}");
            let mut v = x.clone();
            for (from, to, group) in [
                ("taskId", "task", "t"),
                ("fromRecurring", "routine", "routine"),
                ("projectId", "project", "project"),
                ("periodId", "period", "period"),
                ("goalId", "goal", "goal"),
                ("milestoneId", "milestone", "milestone"),
                ("cat", "category", "category"),
            ] {
                if !x[from].is_null() {
                    if group == "routine" && !ids.contains_key(&(group, num(&x[from])?)) {
                        // Historical templates can be absent. Preserve the old ID without inventing a schedule.
                        v["missingRoutineId"] = x[from].clone();
                        v["habit"] = json!(true);
                        v["occurrence"] = x["occurrenceDay"].clone();
                    } else {
                        v[to] = json!(id(group, &x[from])?);
                    }
                }
            }
            match p {
                "category" => v["title"] = x["name"].clone(),
                "routine" => {
                    v["policy"] = json!("habit");
                    v["minutes"] = json!(x["estimateMinutes"]
                        .as_i64()
                        .or(x["sessionMinutes"].as_i64())
                        .or(s["settings"]["sessionMinutes"].as_i64())
                        .unwrap_or(60));
                    if x["start"].is_null() {
                        v["start"] = x["createdDay"].clone()
                    }
                    date(v["start"].as_str().context("Routine start")?)?;
                    v["last"] = x["materializedThrough"].clone();
                }
                "t" => {
                    ensure!(x["title"].is_string(), "Invalid task");
                    v["board"] = json!("main");
                    v["column"] = json!(match x["status"].as_str() {
                        Some("backlog") => "Backlog",
                        Some("doing") => "In progress",
                        Some("waiting") => "Waiting",
                        _ => "Ready",
                    });
                    v["notes"] = x["obj"].clone();
                    v["estimate"] = x["estimateMinutes"].clone();
                    v["priority"] = json!(if x["pinned"] == true {
                        "High"
                    } else {
                        "Normal"
                    });
                    if !x["due"].is_null() {
                        v["due"] = json!(timestamp(&x["due"])?);
                    }
                    if x["status"] == "done" {
                        v["done"] = json!(x["completedAt"].as_i64().unwrap_or(1));
                        if x["completedAt"].is_i64() {
                            v["doneDay"] = json!(timestamp(&x["completedAt"])?);
                        }
                    }
                    if let (Some(r), Some(day)) =
                        (v["routine"].as_str(), x["occurrenceDay"].as_str())
                    {
                        date(day)?;
                        let k = format!("occ:{r}:{day}");
                        ensure!(!e.rows.contains_key(&k), "Repeated routine date");
                        e.put(&k, json!({"task":uid}));
                        v["habit"] = json!(true);
                        v["occurrence"] = json!(day);
                    }
                }
                "completion" => {
                    if let (Some(t), Some(d)) = (v["task"].as_str(), x["day"].as_str()) {
                        let tk = format!("t:{t}");
                        if let Some(row) = e.rows.get_mut(&tk) {
                            row["doneDay"] = json!(d)
                        }
                    }
                }
                "a" => {
                    let d = x["day"].as_str().context("Invalid allocation")?;
                    date(d)?;
                    key = format!("a:{d}:{}", id("t", &x["taskId"])?);
                    ensure!(
                        x["minutes"].as_f64().is_some_and(|m| m > 0.0),
                        "Invalid allocation"
                    );
                }
                "s" => {
                    let mut ranges = vec![];
                    let mut elapsed = 0i64;
                    for r in x["segments"].as_array().context("Invalid ranges")? {
                        let (a, b) = (num(&r["start"])?, num(&r["end"])?);
                        ensure!(b >= a && a >= 0, "Invalid time range");
                        elapsed = elapsed.checked_add(b - a).context("Duration overflow")?;
                        ranges.push([a, b]);
                    }
                    if x["kind"] == "manual" && ranges.is_empty() {
                        elapsed = num(&x["durationMs"])?;
                        ensure!(elapsed >= 0, "Invalid duration");
                    }
                    v["ranges"] = json!(ranges);
                    v["elapsed"] = json!(elapsed);
                    v["id"] = json!(uid);
                    v["mode"] = json!("countdown");
                    v["limit"] = x["limitMs"].clone();
                    if x["status"] != "finished" {
                        key = format!("timer:{}", id("t", &x["taskId"])?);
                        if x["status"] == "running" {
                            v["status"] = json!("recovery");
                            v["uncertainSince"] = x["runStart"].clone();
                        }
                    }
                }
                _ => {}
            }
            ensure!(
                !e.rows.contains_key(&key),
                "Ambiguous duplicate {g} entry. No changes written."
            );
            e.put(&key, v);
        }
    }
    for (d, r) in s["reviews"].as_object().context("Invalid reviews")? {
        date(d)?;
        let mut v = r.clone();
        let mut outcomes = json!({});
        if let Some(o) = r["outcomes"].as_object() {
            for (k, val) in o {
                outcomes[id("t", &json!(k.parse::<i64>()?))?] = val.clone()
            }
        }
        v["outcomes"] = outcomes;
        e.put(&format!("review:{d}"), v);
    }
    let mut prefs = s["settings"].clone();
    ensure!(
        prefs.is_object() && (0..=12).contains(&num(&prefs["dayBoundary"])?),
        "Invalid settings"
    );
    prefs["boundary"] = prefs["dayBoundary"].clone();
    e.put("prefs:general", prefs);
    e.put(
        "prefs:legacyUI",
        s["ui"]
            .as_object()
            .map(|_| s["ui"].clone())
            .unwrap_or(json!({})),
    );
    tx.execute("INSERT INTO legacy VALUES(?,?)", params![hash, raw])?;
    e.commit(&format!("import-{hash}"))?;
    verify(&tx)?;
    let out = snapshot(&tx)?;
    tx.commit()?;
    Ok(out)
}
