use super::*;
fn mem() -> Connection {
    open(std::path::Path::new(":memory:")).unwrap()
}
fn go(c: &mut Connection, v: V, t: i64) -> Result<Update> {
    let rev = revision(c)?;
    apply(
        c,
        Request {
            op: uid(),
            rev,
            action: serde_json::from_value(v)?,
        },
        t,
    )
}
fn task(c: &mut Connection, id: &str) -> Result<()> {
    go(
        c,
        json!({"type":"put","key":format!("t:{id}"),"value":{"title":id}}),
        now(),
    )?;
    Ok(())
}
fn start(id: &str, parallel: bool) -> V {
    json!({"type":"timer","id":id,"mode":"stopwatch","minutes":25,"parallel":parallel})
}
#[test]
fn isolated_import() -> Result<()> {
    let Some(f) = std::env::var_os("QUESTHUD_TEST_COPY") else {
        return Ok(());
    };
    let raw = std::fs::read(f)?;
    let src: V = serde_json::from_slice(&raw)?;
    let mut c = mem();
    let out = migrate::convert(&mut c, &raw)?;
    let second = migrate::convert(&mut c, &raw)?;
    assert_eq!(out.rev, second.rev);
    for (k, p) in [
        ("quests", "t:"),
        ("completed", "completion:"),
        ("recurring", "routine:"),
        ("categories", "category:"),
        ("allocations", "a:"),
        ("goals", "goal:"),
        ("milestones", "milestone:"),
        ("periods", "period:"),
        ("projects", "project:"),
        ("daysOff", "off:"),
    ] {
        assert_eq!(
            src[k].as_array().unwrap().len(),
            out.rows.keys().filter(|s| s.starts_with(p)).count(),
            "{k}"
        )
    }
    let ms: i64 = src["sessions"]
        .as_array()
        .unwrap()
        .iter()
        .map(|x| {
            let ranges = x["segments"].as_array().unwrap();
            if ranges.is_empty() && x["kind"] == "manual" {
                x["durationMs"].as_i64().unwrap()
            } else {
                ranges
                    .iter()
                    .map(|r| r["end"].as_i64().unwrap() - r["start"].as_i64().unwrap())
                    .sum()
            }
        })
        .sum();
    assert_eq!(
        ms,
        out.rows
            .iter()
            .filter(|(k, _)| k.starts_with("s:") || k.starts_with("timer:"))
            .map(|(_, v)| v["elapsed"].as_i64().unwrap())
            .sum::<i64>()
    );
    for (d, r) in src["reviews"].as_object().unwrap() {
        let v = &out.rows[&format!("review:{d}")];
        assert!(v["note"] == r["note"] && v["nextDayNote"] == r["nextDayNote"])
    }
    let blob: Vec<u8> = c.query_row("SELECT source FROM legacy", [], |r| r.get(0))?;
    assert!(blob == raw);
    let path = std::path::PathBuf::from(std::env::var_os("QUESTHUD_TEST_COPY").unwrap())
        .with_file_name(format!("{}.sqlite", uid()));
    backup(&c, &path)?;
    let copy = open(&path)?;
    assert!(out.rows == snapshot(&copy)?.rows);
    drop(copy);
    std::fs::remove_file(path)?;
    let mut c2 = mem();
    assert!(migrate::convert(&mut c2, &raw)?.rows == out.rows);
    Ok(())
}
#[test]
fn rejected_import_preserves_state() -> Result<()> {
    let mut c = mem();
    task(&mut c, "one")?;
    let st = snapshot(&c)?;
    for data in [
        b"broken".as_slice(),
        br#"{"version":5}"#,
        br#"{"version":4}"#,
    ] {
        assert!(migrate::convert(&mut c, data).is_err());
        assert!(snapshot(&c)?.rows == st.rows)
    }
    Ok(())
}
#[test]
fn atomic_switch_and_recovery() -> Result<()> {
    let mut c = mem();
    task(&mut c, "a")?;
    task(&mut c, "b")?;
    let t = now();
    go(&mut c, start("a", false), t)?;
    assert!(go(&mut c, start("missing", false), t + 1000).is_err());
    let s = go(&mut c, start("b", false), t + 2000)?;
    assert_eq!(s.rows["timer:a"]["elapsed"], 2000);
    go(&mut c, start("a", true), t + 3000)?;
    let s = go(&mut c, json!({"type":"recover"}), t + 500000)?;
    for id in ["timer:a", "timer:b"] {
        assert_eq!(s.rows[id]["status"], "recovery")
    }
    assert_eq!(s.rows["timer:a"]["elapsed"], 2000);
    Ok(())
}
#[test]
fn pomodoro_and_break() -> Result<()> {
    let mut c = mem();
    task(&mut c, "a")?;
    let t = now();
    go(
        &mut c,
        json!({"type":"timer","id":"a","minutes":1,"mode":"pomodoro","parallel":false}),
        t,
    )?;
    let u = go(&mut c, json!({"type":"tick"}), t + 61000)?;
    assert_eq!(u.rows["timer:a"]["status"], "break");
    let u = go(&mut c, json!({"type":"tick"}), t + 400000)?;
    assert_eq!(u.rows["timer:a"]["status"], "ready");
    assert_eq!(u.rows["timer:a"]["elapsed"], 60000);
    go(
        &mut c,
        json!({"type":"control","id":"a","op":"focus"}),
        t + 500000,
    )?;
    let u = go(&mut c, json!({"type":"finish","id":"a"}), t + 501000)?;
    assert_eq!(
        u.rows.iter().find(|(k, _)| k.starts_with("s:")).unwrap().1["elapsed"],
        61000
    );
    Ok(())
}
#[test]
fn duplicate_or_stale() -> Result<()> {
    let mut c = mem();
    task(&mut c, "a")?;
    let make = |op: &str| Request {
        op: op.into(),
        rev: 1,
        action: Action::Finish { id: "a".into() },
    };
    let t = now();
    apply(&mut c, make("q"), t)?;
    apply(&mut c, make("q"), t)?;
    assert!(apply(&mut c, make("b"), t).is_err());
    assert_eq!(revision(&c)?, 2);
    assert_eq!(snapshot(&c)?.rows["t:a"]["done"], t);
    Ok(())
}
#[test]
fn recurrence() -> Result<()> {
    let t = now();
    let day = (chrono::Local::now() - chrono::Duration::days(4))
        .date_naive()
        .to_string();
    for policy in ["habit", "independent", "consolidate", "after"] {
        let mut c = mem();
        let r = go(
            &mut c,
            json!({"type":"put","key":"routine:a","value":{"title":"Routine","state":"active","start":day,"repeat":"daily","policy":policy,"every":2}}),
            t,
        )?;
        let count = r.rows.keys().filter(|k| k.starts_with("t:")).count();
        if policy == "consolidate" || policy == "after" {
            assert_eq!(count, 1)
        } else {
            assert!(count >= 4)
        }
        assert!(go(&mut c, json!({"type":"tick"}), t)?.rows.is_empty());
    }
    Ok(())
}
#[test]
fn failed_write_retries_and_preserves_history() -> Result<()> {
    let mut c = mem();
    task(&mut c, "a")?;
    let rev = revision(&c)?;
    c.execute_batch("CREATE TRIGGER blocked BEFORE INSERT ON events BEGIN SELECT RAISE(ABORT,'disk full simulation'); END;")?;
    let action = json!({"type":"finish","id":"a"});
    assert!(go(&mut c, action.clone(), now()).is_err());
    assert_eq!(revision(&c)?, rev);
    let rows = snapshot(&c)?.rows;
    assert!(rows["t:a"]["done"].is_null() && !rows.keys().any(|k| k.starts_with("base:")));
    c.execute_batch("DROP TRIGGER blocked")?;
    go(&mut c, action, now())?;
    assert_eq!(revision(&c)?, rev + 1);
    Ok(())
}
#[test]
fn boundary_day_off_and_manual_override() -> Result<()> {
    use chrono::{Local, TimeZone};
    let mut c = mem();
    let at = |hour| {
        Local
            .with_ymd_and_hms(2026, 1, 1, hour, 0, 0)
            .single()
            .unwrap()
            .timestamp_millis()
    };
    go(
        &mut c,
        json!({"type":"put","key":"off:a","value":{"start":"2026-01-01","end":"2026-01-01"}}),
        at(3),
    )?;
    go(
        &mut c,
        json!({"type":"put","key":"routine:x","value":{"title":"X","start":"2025-12-31","state":"active","policy":"habit","repeat":"daily"}}),
        at(3),
    )?;
    assert!(snapshot(&c)?.rows.contains_key("occ:x:2025-12-31"));
    go(&mut c, json!({"type":"tick"}), at(4))?;
    assert!(!snapshot(&c)?.rows.contains_key("occ:x:2026-01-01"));
    let add = json!({"type":"occurrence","id":"x","day":"2026-01-01"});
    go(&mut c, add.clone(), at(5))?;
    assert!(go(&mut c, add, at(5)).is_err());
    Ok(())
}

#[test]
fn timer_toasts_follow_commits() -> Result<()> {
    let mut c = mem();
    task(&mut c, "a")?;
    task(&mut c, "b")?;
    let t = now();
    let mut run =
        |action: V, ms: i64, op: &str| -> Result<Vec<(&'static str, String, &'static str)>> {
            let r = Request {
                op: op.into(),
                rev: revision(&c)?,
                action: serde_json::from_value(action)?,
            };
            let (_, alerts) = alerts::apply_with_alerts(&mut c, r, t + ms)?;
            Ok(alerts
                .into_iter()
                .map(|a| (a.title, a.task, a.sound))
                .collect())
        };
    let tick = json!({"type":"tick"});
    let finish = json!({"type":"control","op":"finish","id":"a"});
    let bounded =
        |mode: &str| json!({"type":"timer","id":"a","minutes":1,"parallel":false,"mode":mode});
    assert_eq!(
        run(start("a", false), 0, "start")?,
        vec![("Timer started", "a".to_string(), "Default")]
    );
    assert!(run(start("a", false), 1, "start")?.is_empty());
    assert!(run(start("a", false), 2, "bad").is_err());
    let switch = run(start("b", false), 3, "switch")?;
    assert_eq!(switch.len(), 1);
    assert_eq!(switch[0].1, "b");
    assert_eq!(run(start("a", true), 4, "resume")?[0].0, "Timer resumed");
    assert_eq!(run(finish.clone(), 5, "manual")?[0].2, "Reminder");
    assert_eq!(
        run(json!({"type":"finish","id":"b"}), 6, "done")?[0].0,
        "Timer finished"
    );
    run(bounded("countdown"), 10, "count")?;
    assert!(run(tick.clone(), 60009, "early")?.is_empty());
    assert_eq!(
        run(tick.clone(), 60010, "expiry")?[0].0,
        "Countdown finished"
    );
    assert!(run(tick.clone(), 60011, "again")?.is_empty());
    assert!(run(finish.clone(), 60012, "ack")?.is_empty());
    run(bounded("pomodoro"), 60013, "pom")?;
    assert_eq!(run(tick.clone(), 120013, "focus")?[0].2, "Reminder");
    assert_eq!(run(tick, 420013, "break")?[0].0, "Pomodoro break finished");
    assert!(run(finish, 420014, "ack2")?.is_empty());
    run(
        json!({"type":"put","key":"prefs:general","value":{"notifications":false}}),
        420015,
        "mute",
    )?;
    assert!(run(start("a", false), 420016, "quiet")?.is_empty());
    Ok(())
}
