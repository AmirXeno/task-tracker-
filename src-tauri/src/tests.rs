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
        if policy != "independent" {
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
#[test]
fn pending_dates_and_reminders() -> Result<()> {
    use chrono::{Local, TimeZone};
    let mut c = mem();
    let at = Local
        .with_ymd_and_hms(2026, 1, 6, 1, 0, 0)
        .single()
        .unwrap()
        .timestamp_millis();
    for (k, v) in [
        (
            "prefs:general",
            json!({"trackingStart":"2026-01-01","reviewTime":"01:00","boundary":4}),
        ),
        ("review:2026-01-01", json!({"status":"submitted"})),
        ("review:2026-01-02", json!({"status":"skipped"})),
        ("off:trip", json!({"start":"2026-01-03","end":"2026-01-03"})),
        ("review:2026-01-04", json!({"status":"draft","note":"سلام"})),
    ] {
        go(&mut c, json!({"type":"put","key":k,"value":v}), at)?;
    }
    fn view(c: &Connection, at: i64) -> Edit<'_> {
        Edit {
            c,
            at,
            rows: Rows::new(),
        }
    }
    assert_eq!(view(&c, at - 1).pending_reviews()?, ["2026-01-04"]);
    assert_eq!(
        view(&c, at).pending_reviews()?,
        ["2026-01-05", "2026-01-04"]
    );
    go(
        &mut c,
        json!({"type":"put","key":"prefs:reviewClock","value":{"snooze":true,"until":at+900000}}),
        at,
    )?;
    assert!(view(&c, at).review_prompt()?.is_none());
    assert!(view(&c, at + 900000).review_prompt()?.is_some());
    go(
        &mut c,
        json!({"type":"review","value":{"day":"2026-01-04","status":"skipped","note":"سلام"}}),
        at,
    )?;
    assert_eq!(view(&c, at).pending_reviews()?, ["2026-01-05"]);
    assert_eq!(view(&c, at).get("review:2026-01-04")?["note"], "سلام");
    Ok(())
}
#[test]
fn catch_up_is_atomic() -> Result<()> {
    let mut c = mem();
    let at = now();
    for id in ["a", "b"] {
        task(&mut c, id)?;
        for d in ["2025-01-01", "2025-01-02"] {
            go(
                &mut c,
                json!({"type":"allocate","id":id,"day":d,"minutes":30}),
                at,
            )?;
        }
    }
    let mut action = json!({"type":"review","value":{"day":"2025-01-01","status":"submitted","outcomes":{"a":"done"}}});
    assert!(go(&mut c, action.clone(), at).is_err());
    assert!(snapshot(&c)?.rows["t:a"]["done"].is_null());
    action["value"]["outcomes"]["b"] = json!("partial");
    go(&mut c, action, at)?;
    let rows = snapshot(&c)?.rows;
    assert_eq!(rows["t:a"]["doneDay"], "2025-01-01");
    assert!(rows["t:b"]["done"].is_null());
    assert_eq!(rows["a:2025-01-02:b"]["minutes"], 30);
    assert!(!rows.keys().any(|k| k.starts_with("base:")));
    Ok(())
}
#[test]
fn time_corrections_keep_original() -> Result<()> {
    let mut c = mem();
    task(&mut c, "a")?;
    let at = now();
    go(&mut c, start("a", false), at)?;
    let end = go(
        &mut c,
        json!({"type":"control","id":"a","op":"finish"}),
        at + 60000,
    )?;
    let k = end.rows.keys().find(|k| k.starts_with("s:")).unwrap();
    for op in ["edit", "remove", "restore"] {
        let u = go(
            &mut c,
            json!({"type":"correct","key":k,"op":op,"minutes":5,"day":"2025-01-01","note":"test"}),
            at + 60001,
        )?;
        assert_eq!(u.rows[k]["originalSession"]["elapsed"], 60000);
        assert_eq!(u.rows[k]["elapsed"], 300000);
        assert_eq!(u.rows[k]["removed"] == true, op == "remove");
    }
    Ok(())
}

#[test]
fn no_history_does_not_invent_a_backlog() -> Result<()> {
    use chrono::{Local, TimeZone};
    let c = mem();
    let at = Local
        .with_ymd_and_hms(2026, 1, 6, 9, 0, 0)
        .single()
        .unwrap()
        .timestamp_millis();
    let e = Edit {
        c: &c,
        at,
        rows: Rows::new(),
    };
    assert!(e.pending_reviews()?.is_empty());
    assert!(e.review_prompt()?.is_none());
    Ok(())
}

#[test]
fn compare_review_queue_to_reference() -> Result<()> {
    let Some(path) = std::env::var_os("QUESTHUD_REVIEW_REFERENCE_DB") else {
        return Ok(());
    };
    let c = Connection::open_with_flags(path, rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY)?;
    let expected: Vec<String> = serde_json::from_str(&std::env::var("QUESTHUD_EXPECTED_DATES")?)?;
    let e = Edit {
        c: &c,
        at: now(),
        rows: Rows::new(),
    };
    let actual = e.pending_reviews()?;
    anyhow::ensure!(expected == actual, "Review queue differs from reference");
    println!("Matched {} pending dates", actual.len());
    Ok(())
}
#[test]
fn offline_merge_retains_local_and_resolves_import() -> Result<()> {
    let mut c = mem();
    let mut data = json!({"version":4,"settings":{"dayBoundary":4},"categories":[{"name":"Lab","id":1}],"periods":[],"goals":[],"projects":[],"milestones":[],"recurring":[],"quests":[{"id":1,"uid":"a","title":"Local","cat":1}],"completed":[],"daysOff":[],"sessions":[],"allocations":[],"reviews":{}});
    migrate::convert(&mut c, &serde_json::to_vec(&data)?)?;
    data["quests"][0]["title"] = json!("New");
    let raw = serde_json::to_vec(&data)?;
    let s = desktop::merge(&mut c, &raw)?;
    assert_eq!(s.rows["t:a"]["title"], "Local");
    assert_eq!(
        s.rows.keys().filter(|k| k.starts_with("category:")).count(),
        1
    );
    assert_eq!(s.rev, desktop::merge(&mut c, &raw)?.rev);
    let key = s
        .rows
        .iter()
        .filter(|(_, row)| row["key"] == "t:a")
        .find_map(|(k, _)| k.strip_prefix("conflict:"))
        .unwrap();
    go(
        &mut c,
        json!({"type":"resolve","id":key,"local":true}),
        now(),
    )?;
    assert_eq!(snapshot(&c)?.rows["t:a"]["title"], "New");
    Ok(())
}
#[test]
fn clear_overlaps_and_restore_once() -> Result<()> {
    use chrono::{Local, TimeZone};
    let at = Local
        .with_ymd_and_hms(2026, 1, 6, 12, 0, 0)
        .single()
        .unwrap()
        .timestamp_millis();
    let mut c = mem();
    go(
        &mut c,
        json!({"type":"put","key":"routine:x","value":{"title":"X","start":"2026-01-02","state":"active","policy":"habit","repeat":"daily"}}),
        at - 4 * 86400000,
    )?;
    go(&mut c, json!({"type":"tick"}), at - 3 * 86400000)?;
    for k in ["off:a", "off:b"] {
        go(
            &mut c,
            json!({"type":"put","key":k,"value":{"start":"2026-01-01","end":"2026-01-05"}}),
            at,
        )?;
    }
    assert_eq!(snapshot(&c)?.rows["t:occ-x-2026-01-03"]["suppressed"], true);
    go(
        &mut c,
        json!({"type":"put","key":"routine:y","value":{"title":"Y","start":"2026-01-02","state":"active","policy":"habit","repeat":"daily"}}),
        at,
    )?;
    for _ in 0..2 {
        go(
            &mut c,
            json!({"type":"clearOff","start":"2026-01-03","end":"2026-01-03"}),
            at,
        )?;
    }
    let rows = snapshot(&c)?.rows;
    assert_eq!(rows["t:occ-x-2026-01-03"]["suppressed"], false);
    assert_eq!(rows["t:occ-x-2026-01-02"]["suppressed"], true);
    assert!(!rows.contains_key("t:occ-y-2026-01-03"));
    assert_eq!(
        rows.iter()
            .filter(|(k, v)| k.starts_with("off:") && v["removed"] != true)
            .count(),
        4
    );
    Ok(())
}
#[test]
fn habit_gap_only_creates_current_card_and_keeps_history() -> Result<()> {
    use chrono::{Local, TimeZone};
    let at = |d, h| {
        Local
            .with_ymd_and_hms(2026, 1, d, h, 0, 0)
            .single()
            .unwrap()
            .timestamp_millis()
    };
    let mut c = mem();
    go(
        &mut c,
        json!({"type":"put","key":"routine:x","value":{"title":"X","start":"2025-01-01","state":"active","policy":"habit","repeat":"daily"}}),
        at(1, 12),
    )?;
    go(&mut c, json!({"type":"recover"}), at(9, 3))?;
    let rows = snapshot(&c)?.rows;
    assert_eq!(rows.keys().filter(|k| k.starts_with("t:")).count(), 2);
    assert!(rows.contains_key("a:2026-01-08:occ-x-2026-01-08"));
    assert!(domain::historical_habit(
        &rows["t:occ-x-2026-01-01"],
        "2026-01-08"
    ));
    go(&mut c, json!({"type":"tick"}), at(9, 4))?;
    assert!(go(&mut c, json!({"type":"tick"}), at(9, 5))?
        .rows
        .is_empty());
    assert!(snapshot(&c)?.rows.contains_key("occ:x:2026-01-09"));
    Ok(())
}
#[test]
fn trash_preserves_time_and_restore_does_not_restart_timer() -> Result<()> {
    let mut c = mem();
    task(&mut c, "x")?;
    let at = now();
    go(&mut c, start("x", false), at)?;
    go(&mut c, json!({"type":"deleteTask","id":"x"}), at + 3000)?;
    let rows = snapshot(&c)?.rows;
    assert_eq!(rows["t:x"]["removed"], true);
    assert_eq!(rows["timer:x"]["status"], "finished");
    assert!(rows
        .iter()
        .any(|(k, v)| k.starts_with("s:") && v["task"] == "x" && v["elapsed"] == 3000));
    assert!(go(&mut c, start("x", false), at + 4000).is_err());
    assert!(go(
        &mut c,
        json!({"type":"put","key":"t:x","value":{"title":"stale"}}),
        at + 4000
    )
    .is_err());
    go(&mut c, json!({"type":"restoreTask","id":"x"}), at + 5000)?;
    let rows = snapshot(&c)?.rows;
    assert_eq!(rows["t:x"]["removed"], false);
    assert_eq!(rows["timer:x"]["status"], "finished");
    verify(&c)
}
#[test]
fn deleted_occurrence_skips_review_and_does_not_cancel_template() -> Result<()> {
    use chrono::{Local, TimeZone};
    let at = Local
        .with_ymd_and_hms(2026, 1, 1, 12, 0, 0)
        .single()
        .unwrap()
        .timestamp_millis();
    let mut c = mem();
    go(
        &mut c,
        json!({"type":"put","key":"routine:r","value":{"title":"Habit","start":"2026-01-01","state":"active","policy":"habit","repeat":"daily"}}),
        at,
    )?;
    go(
        &mut c,
        json!({"type":"deleteTask","id":"occ-r-2026-01-01"}),
        at,
    )?;
    go(&mut c, json!({"type":"baseline"}), at)?;
    assert_eq!(snapshot(&c)?.rows["base:2026-01-01"]["plan"], json!([]));
    go(
        &mut c,
        json!({"type":"review","value":{"day":"2026-01-01","status":"submitted","outcomes":{}}}),
        at,
    )?;
    go(&mut c, json!({"type":"tick"}), at + 86400000)?;
    let rows = snapshot(&c)?.rows;
    assert_eq!(rows["t:occ-r-2026-01-01"]["removed"], true);
    assert!(rows.contains_key("t:occ-r-2026-01-02"));
    verify(&c)
}
#[test]
fn trash_expiry_and_planning_links() -> Result<()> {
    let mut c = mem();
    let at = now();
    let end = at + 30 * 86400000;
    let plan = |key: &str, restore: bool| json!({"type":"planTrash","key":key,"restore":restore});
    for key in ["project:p", "goal:g", "period:d"] {
        go(
            &mut c,
            json!({"type":"put","key":key,"value":{"title":"Private"}}),
            at,
        )?;
        go(&mut c, plan(key, false), at)?;
    }
    go(
        &mut c,
        json!({"type":"put","key":"t:a","value":{"title":"Keep","project":"p"}}),
        at,
    )?;
    task(&mut c, "b")?;
    go(&mut c, json!({"type":"deleteTask","id":"b"}), at)?;
    assert!(go(&mut c, plan("t:a", false), at).is_err());
    assert!(go(
        &mut c,
        json!({"type":"put","key":"goal:g","value":{"title":"stale"}}),
        at
    )
    .is_err());
    go(&mut c, json!({"type":"tick"}), end - 1)?;
    assert_eq!(snapshot(&c)?.rows["period:d"]["title"], "Private");
    go(&mut c, plan("project:p", true), end - 1)?;
    assert!(go(&mut c, plan("goal:g", true), end).is_err());
    go(&mut c, json!({"type":"recover"}), end)?;
    let rows = snapshot(&c)?.rows;
    assert_eq!(rows["t:a"]["project"], "p");
    assert_eq!(rows["project:p"]["removed"], false);
    for key in ["period:d", "goal:g", "t:b"] {
        assert_eq!(rows[key]["purged"], true);
        assert_ne!(rows[key]["title"], "Private");
    }
    assert!(go(&mut c, json!({"type":"restoreTask","id":"b"}), end + 1).is_err());
    assert!(go(&mut c, json!({"type":"tick"}), end + 1)?.rows.is_empty());
    verify(&c)
}
#[test]
fn legacy_trash_uses_updated_timestamp() -> Result<()> {
    let mut c = mem();
    c.execute(
        "INSERT INTO records VALUES('t:old',?)",
        [json!({"title":"Old","removed":true,"updated":now()-31*86400000}).to_string()],
    )?;
    go(&mut c, json!({"type":"tick"}), now())?;
    assert_eq!(snapshot(&c)?.rows["t:old"]["purged"], true);
    Ok(())
}
#[test]
fn routine_trash_stops_generation_preserves_history_and_skips_gap() -> Result<()> {
    use chrono::{Local, TimeZone};
    let mut c = mem();
    let at = Local
        .with_ymd_and_hms(2026, 1, 1, 12, 0, 0)
        .single()
        .unwrap()
        .timestamp_millis();
    let day = 86400000;
    let put = json!({"type":"put","key":"routine:r","value":{"title":"Practice","start":"2026-01-01","state":"active","policy":"independent","repeat":"daily","minutes":20}});
    go(&mut c, put.clone(), at)?;
    let first = snapshot(&c)?.rows;
    let trash = |restore| json!({"type":"planTrash","key":"routine:r","restore":restore});
    go(&mut c, trash(false), at)?;
    assert!(go(&mut c, put, at + 1).is_err());
    assert!(go(
        &mut c,
        json!({"type":"occurrence","id":"r","day":"2026-01-02"}),
        at + day
    )
    .is_err());
    go(&mut c, json!({"type":"tick"}), at + day)?;
    go(
        &mut c,
        json!({"type":"put","key":"off:x","value":{"start":"2026-01-02","end":"2026-01-03"}}),
        at + 2 * day,
    )?;
    go(
        &mut c,
        json!({"type":"clearOff","start":"2026-01-02","end":"2026-01-02"}),
        at + 2 * day,
    )?;
    go(&mut c, trash(true), at + 4 * day)?;
    go(
        &mut c,
        json!({"type":"clearOff","start":"2026-01-03","end":"2026-01-03"}),
        at + 4 * day,
    )?;
    go(&mut c, json!({"type":"recover"}), at + 5 * day)?;
    let rows = snapshot(&c)?.rows;
    assert_eq!(rows.keys().filter(|k| k.starts_with("occ:r:")).count(), 2);
    assert!(rows.contains_key("occ:r:2026-01-06"));
    go(&mut c, trash(false), at + 5 * day)?;
    go(&mut c, json!({"type":"tick"}), at + 35 * day)?;
    let rows = snapshot(&c)?.rows;
    assert_eq!(rows["routine:r"]["purged"], true);
    for k in [
        "t:occ-r-2026-01-01",
        "a:2026-01-01:occ-r-2026-01-01",
        "occ:r:2026-01-01",
    ] {
        assert_eq!(rows[k], first[k]);
    }
    assert!(go(&mut c, trash(true), at + 35 * day).is_err());
    verify(&c)
}

#[path = "unfinished_tests.rs"]
mod unfinished_tests;
