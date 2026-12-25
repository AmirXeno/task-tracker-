use super::*;
use crate::{assistant, unfinished};
use chrono::Days;
#[test]
fn selective_atomic_transfer() -> Result<()> {
    let mut c = mem();
    let at = now();
    let day = domain::day(at, 4);
    let d = domain::date(&day)?;
    let tomorrow = (d + Days::new(1)).to_string();
    let later = (d + Days::new(2)).to_string();
    task(&mut c, "one")?;
    for date in [&day, &later] {
        go(
            &mut c,
            json!({"type":"allocate","id":"one","day":date,"minutes":45}),
            at,
        )?;
    }
    let rev = revision(&c)?;
    let mv = json!({"id":"one","day":tomorrow,"minutes":30,"sources":[format!("a:{day}:one")]});
    let bad = json!({"id":"one","day":later,"minutes":20,"sources":[]});
    let original = snapshot(&c)?;
    assert!(go(
        &mut c,
        json!({"type":"transfer","today":day,"moves":[mv,bad]}),
        at
    )
    .is_err());
    assert_eq!(snapshot(&c)?.rows, original.rows);
    let request = |op: &str| Request {
        rev,
        op: op.into(),
        action: serde_json::from_value(json!({"type":"transfer","today":day,"moves":[mv]}))
            .unwrap(),
    };
    apply(&mut c, request("repeat"), at)?;
    apply(&mut c, request("repeat"), at)?;
    assert_eq!(revision(&c)?, rev + 1);
    assert!(apply(&mut c, request("stale"), at).is_err());
    let rows = snapshot(&c)?.rows;
    assert_eq!(rows[&format!("a:{day}:one")]["removed"], true);
    assert_eq!(rows[&format!("a:{tomorrow}:one")]["minutes"], 30);
    assert_eq!(
        rows[&format!("a:{later}:one")],
        original.rows[&format!("a:{later}:one")]
    );
    Ok(())
}
#[test]
fn outcome_history_and_capacity() -> Result<()> {
    let mut rows = Rows::new();
    for id in ["a", "b", "c"] {
        rows.insert(
            format!("t:{id}"),
            json!({"title":"same","estimate":60,"due":"2026-01-01"}),
        );
    }
    rows.insert("s:1".into(), json!({"task":"a","elapsed":3600000}));
    rows.insert("s:2".into(), json!({"task":"b","elapsed":1200000}));
    rows.insert(
        "review:2026-01-01".into(),
        json!({"outcomes":{"a":"partial"}}),
    );
    rows.insert(
        "review:2026-01-02".into(),
        json!({"outcomes":{"a":"skipped"}}),
    );
    rows.insert(
        "a:2026-01-05:c".into(),
        json!({"task":"c","day":"2026-01-05","minutes":35}),
    );
    let items = unfinished::work(&rows, "2026-01-04", 30);
    assert_eq!(items.len(), 3);
    let a = items.iter().find(|x| x["id"] == "a").unwrap();
    assert_eq!(a["history"]["2026-01-01"], "partial");
    assert_eq!(a["latest"], "skipped");
    assert_eq!(a["minutes"], 30);
    assert_eq!(a["estimated"], true);
    let days = vec![
        json!({"dow":5,"day":"fri","capacity":90}),
        json!({"off":true,"capacity":90}),
        json!({"day":"empty"}),
        json!({"day":"full","capacity":50,"booked":30}),
        json!({"day":"free","capacity":40}),
    ];
    let v = unfinished::suggest(&items, &days, &json!({"ids":["a","b","c"],"rest":[5]}))?;
    assert_eq!(
        v["moves"],
        json!([{"id":"b","day":"free","minutes":40,"sources":[]}])
    );
    assert_eq!(v["excluded"].as_array().unwrap().len(), 2);
    Ok(())
}
#[test]
fn offline_owner_and_preview() -> Result<()> {
    let dir = std::env::temp_dir().join(uid());
    std::fs::create_dir(&dir)?;
    let c = open(&dir.join("questhud.sqlite"))?;
    let req = json!({"op":"skill-example-1234","rev":0,"action":{"type":"taskBatch","today":domain::day(now(),4),"changes":[{"kind":"t","id":"sample","create":true,"fields":{"title":"demo"}}]}});
    let lock = assistant::owner(&dir)?;
    let apply = json!({"cmd":"apply","request":req});
    assert!(assistant::run(&dir, apply.clone()).is_err());
    assistant::run(&dir, json!({"cmd":"preview","request":req}))?;
    assert_eq!(revision(&c)?, 0);
    drop(lock);
    let result = assistant::run(&dir, apply.clone())?;
    assert!(std::path::Path::new(result["backup"].as_str().unwrap()).exists());
    assert_eq!(assistant::run(&dir, apply)?["alreadyApplied"], true);
    assert_eq!(revision(&c)?, 1);
    drop(c);
    std::fs::remove_dir_all(dir)?;
    Ok(())
}

#[test]
fn smart_modes_and_limits() -> Result<()> {
    let a = json!({"id":"a","minutes":60,"reason":"","slots":[],"postponements":3});
    let b = json!({"id":"b","minutes":30,"due":"2026-01-01","reason":"","slots":[]});
    let mut days = vec![
        json!({"day":"2026-01-01","capacity":200,"booked":80,"dow":4}),
        json!({"day":"2026-01-02","capacity":200,"dow":5}),
    ];
    let items = [a, b];
    let mut opts = json!({"ids":["a","b"],"strategy":"balanced"});
    let plan = unfinished::smart::plan(&items, &mut days, &opts)?;
    assert_eq!(plan["moves"][0]["day"], "2026-01-02");
    assert_eq!(plan["moves"][0]["warning"], true);
    assert_eq!(plan["moves"][1]["day"], "2026-01-01");
    opts["strategy"] = json!("asap");
    assert_eq!(
        unfinished::smart::plan(&items, &mut days, &opts)?["moves"][0]["day"],
        "2026-01-01"
    );
    opts["strategy"] = json!("deadline");
    assert_eq!(
        unfinished::smart::plan(&items, &mut days, &opts)?["moves"][0]["id"],
        "b"
    );
    opts["rest"] = json!([5]);
    opts["reduced"] = json!([4]);
    days[0]["remainingToday"] = json!(20);
    let p = unfinished::smart::plan(&items, &mut days, &opts)?;
    assert_eq!(days[0]["budget"], 20);
    assert_eq!(days[0]["target"], 120);
    assert_eq!(days[1]["budget"], 0);
    assert_eq!(p["moves"], json!([]));
    days[0]["major"] = json!(3);
    days[0]["booked"] = json!(0);
    days[0]["remainingToday"] = json!(200);
    let p = unfinished::smart::plan(&items, &mut days, &opts)?;
    assert_eq!(p["moves"].as_array().unwrap().len(), 1);
    assert_eq!(p["moves"][0]["id"], "b");
    Ok(())
}
#[test]
fn smart_splits_are_complete_or_excluded() -> Result<()> {
    let task =
        json!({"id":"a","minutes":95,"reason":"","slots":[{"key":"a:old:a"}],"due":"2026-01-02"});
    let mut days = vec![
        json!({"day":"2026-01-01","capacity":80}),
        json!({"day":"2026-01-02","capacity":60}),
        json!({"day":"2026-01-03","capacity":150}),
    ];
    let mut opts = json!({"ids":["a"],"strategy":"balanced"});
    let items = [task];
    let p = unfinished::smart::plan(&items, &mut days, &opts)?;
    let parts = p["moves"].as_array().unwrap();
    assert_eq!(parts.len(), 2);
    assert_eq!(
        parts
            .iter()
            .map(|x| x["minutes"].as_i64().unwrap())
            .sum::<i64>(),
        95
    );
    assert!(parts.iter().all(|x| x["minutes"].as_i64().unwrap() >= 30));
    assert_eq!(parts[0]["sources"], json!(["a:old:a"]));
    assert_eq!(parts[1]["sources"], json!([]));
    opts["split"] = json!(false);
    assert_eq!(
        unfinished::smart::plan(&items, &mut days, &opts)?["moves"][0]["day"],
        "2026-01-03"
    );
    days[2]["off"] = json!(true);
    assert_eq!(
        unfinished::smart::plan(&items, &mut days, &opts)?["moves"],
        json!([])
    );
    opts["split"] = json!(true);
    opts["minimum"] = json!(50);
    assert_eq!(
        unfinished::smart::plan(&items, &mut days, &opts)?["moves"],
        json!([])
    );
    Ok(())
}
#[test]
fn split_transfer_keeps_old_history() -> Result<()> {
    let mut c = mem();
    let at = now();
    let today = domain::day(at, 4);
    let d = domain::date(&today)?;
    let old = (d - Days::new(1)).to_string();
    let next = (d + Days::new(1)).to_string();
    task(&mut c, "one")?;
    go(
        &mut c,
        json!({"type":"allocate","id":"one","day":old,"minutes":100}),
        at,
    )?;
    let src = format!("a:{old}:one");
    go(
        &mut c,
        json!({"type":"transfer","today":today,"moves":[
        {"id":"one","day":today,"minutes":50,"sources":[src]},
        {"id":"one","day":next,"minutes":50,"sources":[]}
        ]}),
        at,
    )?;
    let rows = snapshot(&c)?.rows;
    assert_eq!(rows[&src]["removed"], true);
    assert_eq!(rows[&format!("a:{today}:one")]["minutes"], 50);
    assert_eq!(rows[&format!("a:{next}:one")]["minutes"], 50);
    assert_eq!(unfinished::work(&rows, &today, 30)[0]["postponements"], 1);
    Ok(())
}
