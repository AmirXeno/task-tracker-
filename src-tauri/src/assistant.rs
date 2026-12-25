//! Local stdin/stdout protocol. The desktop and offline writer share one profile lock.
use crate::{store::*, unfinished::*};
use anyhow::{ensure, Context, Result};
use serde_json::{json, Value as V};
use std::{fs::File, path::Path};
pub fn owner(dir: &Path) -> Result<File> {
    let f = File::options()
        .create(true)
        .append(true)
        .read(true)
        .open(dir.join("writer.lock"))?;
    f.try_lock()
        .context("Profile in use. Quit QuestHUD before applying offline edits.")?;
    Ok(f)
}
pub fn query(c: &rusqlite::Connection, q: &V, at: i64) -> Result<V> {
    let tx = c.unchecked_transaction()?;
    let snap = snapshot(&tx)?;
    let today = tracking(&snap.rows, at);
    let minutes = q["fallback"].as_i64().unwrap_or(30);
    ensure!((1..=1440).contains(&minutes), "Invalid fallback");
    let mut out = json!({"rev":snap.rev,"today":today});
    let cmd = q["cmd"].as_str().unwrap_or("unfinished");
    match cmd {
        "agenda" | "capacity" => {
            out["days"] = V::Array(calendar(
                &tx,
                at,
                &today,
                q["days"].as_u64().unwrap_or(1).clamp(1, 90),
                cmd == "agenda",
            )?)
        }
        "unfinished" | "suggest" | "view" => {
            let items = work(&snap.rows, &today, minutes);
            if cmd != "unfinished" {
                let horizon = q["horizon"].as_u64().unwrap_or(8);
                ensure!((1..=90).contains(&horizon), "Choose 1–90 days");
                let mut days = calendar(&tx, at, &today, horizon, false)?;
                if cmd == "suggest" {
                    out["proposal"] = if q["strategy"].is_null() {
                        suggest(&items, &days, q)?
                    } else {
                        smart::plan(&items, &mut days, q)?
                    };
                }
                out["days"] = V::Array(days);
            }
            if cmd != "suggest" {
                out["items"] = V::Array(items);
            }
        }
        "projects" | "routines" | "tasks" => {
            let prefix = match cmd {
                "tasks" => "t:",
                "projects" => "project:",
                _ => "routine:",
            };
            let mut data = vec![];
            for (key, t) in &snap.rows {
                if let Some(id) = key.strip_prefix(prefix) {
                    if t["removed"] == true
                        || t["archived"] == true
                        || t["suppressed"] == true
                        || !t["done"].is_null()
                        || t["purged"] == true
                        || crate::domain::historical_habit(t, &today)
                    {
                        continue;
                    }
                    data.push(json!({"id":id,"title":t["title"],"project":t["project"],"estimate":t["estimate"],"minutes":t["minutes"],"days":t["days"],"repeat":t["repeat"],"state":t["state"]}));
                }
            }
            out["items"] = V::Array(data);
        }
        "detail" => {
            let id = q["id"].as_str().context("Missing id")?;
            let k = if q["routine"] == true { "routine" } else { "t" };
            out["item"] = snap
                .rows
                .get(&format!("{k}:{id}"))
                .context("Unknown id")?
                .clone();
        }
        _ => anyhow::bail!("Unknown query"),
    }
    Ok(out)
}

pub fn patch(e: &mut Edit, changes: Vec<V>, today: &str) -> Result<()> {
    ensure!(
        !changes.is_empty() && changes.len() <= 250,
        "Check batch size"
    );
    for change in changes {
        let kind = change["kind"].as_str().context("Missing kind")?;
        ensure!(matches!(kind, "routine" | "t"), "Unsupported kind");
        let id = change["id"].as_str().context("Missing id")?;
        ensure!(!id.is_empty() && id.len() < 200, "Invalid id");
        let key = format!("{kind}:{id}");
        let mut t = e.get(&key)?;
        ensure!(
            t.is_null() == (change["create"] == true),
            "Check id and create flag"
        );
        if t.is_null() {
            t = if kind == "t" {
                json!({"created":e.at,"board":"main","column":"Ready","inbox":true,"priority":"Normal","checklist":[]})
            } else {
                json!({"start":today,"state":"active","repeat":"daily","policy":"habit","minutes":30,"every":1})
            };
        }
        ensure!(
            t["removed"] != true
                && t["archived"] != true
                && t["done"].is_null()
                && t["purged"] != true
                && t["suppressed"] != true,
            "Inactive item"
        );
        for (field, val) in change["fields"].as_object().context("Missing fields")? {
            match field.as_str() {
                "title" => ensure!(
                    val.as_str().is_some_and(|s| !s.trim().is_empty()),
                    "Invalid title"
                ),
                "project" => ensure!(
                    val.is_null()
                        || e.get(&format!(
                            "project:{}",
                            val.as_str().context("Invalid project")?
                        ))?["title"]
                            .is_string(),
                    "Unknown project"
                ),
                "priority" if kind == "t" => ensure!(
                    matches!(val.as_str(), Some("High" | "Normal" | "Low")),
                    "Invalid priority"
                ),
                "estimate" if kind == "t" => {
                    ensure!(val.as_i64().is_some_and(|m| m > 0), "Invalid estimate")
                }
                "due" if kind == "t" => {
                    if !val.is_null() {
                        crate::domain::date(val.as_str().context("Invalid deadline")?)?;
                    }
                }
                "minutes" if kind == "routine" => ensure!(
                    val.as_i64().is_some_and(|m| (1..=1440).contains(&m)),
                    "Invalid minutes"
                ),
                "days" if kind == "routine" => {
                    ensure!(
                        val.as_array().is_some_and(|a| !a.is_empty()
                            && a.iter().all(|n| n.as_u64().is_some_and(|i| i < 7))),
                        "Invalid weekdays"
                    );
                    t["repeat"] = json!("selected");
                }
                _ => anyhow::bail!("Unsupported field {field}"),
            }
            t[field] = val.clone();
        }
        e.execute(Action::Put { key, value: t })?;
        if let Some(d) = change["day"].as_str() {
            ensure!(
                kind == "t"
                    && change["create"] == true
                    && crate::domain::date(d)? >= crate::domain::date(today)?,
                "Use transfer for existing tasks"
            );
            e.execute(Action::Allocate {
                id: id.to_owned(),
                day: d.to_owned(),
                minutes: change["minutes"]
                    .as_i64()
                    .filter(|n| *n > 0)
                    .context("Specify minutes")?,
            })?;
        }
    }
    Ok(())
}

pub fn run(dir: &Path, q: V) -> Result<V> {
    let path = dir.join("questhud.sqlite");
    ensure!(path.is_file(), "No existing QuestHUD profile");
    let cmd = q["cmd"].as_str().unwrap_or("");
    let at = now();
    if !matches!(cmd, "apply" | "preview") {
        let c = rusqlite::Connection::open_with_flags(
            path,
            rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY,
        )?;
        return query(&c, &q, at);
    }
    let _guard = if cmd == "apply" {
        Some(owner(dir)?)
    } else {
        None
    };
    let flags = if cmd == "apply" {
        rusqlite::OpenFlags::SQLITE_OPEN_READ_WRITE
    } else {
        rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY
    };
    let mut c = rusqlite::Connection::open_with_flags(path, flags)?;
    verify(&c)?;
    let r: Request = serde_json::from_value(q["request"].clone())?;
    ensure!(
        matches!(r.action, Action::Transfer { .. } | Action::TaskBatch { .. })
            && r.op.starts_with("skill-")
            && r.op.len() > 12,
        "Expected skill operation"
    );
    let rev = revision(&c)?;
    if c.query_row(
        "SELECT EXISTS(SELECT 1 FROM events WHERE op=?1)",
        [&r.op],
        |row| row.get::<_, bool>(0),
    )? {
        return Ok(json!({"alreadyApplied":true,"rev":rev}));
    }
    ensure!(r.rev == rev, "State changed. Preview again.");
    if cmd == "preview" {
        let tx = c.transaction()?;
        let mut e = Edit {
            c: &tx,
            rows: Rows::new(),
            at,
        };
        e.execute(r.action)?;
        return Ok(json!({"rev":rev,"changed":e.rows.keys().collect::<Vec<_>>()}));
    }
    let backups = dir.join("backups");
    std::fs::create_dir_all(&backups)?;
    let b = backups.join(format!("skill-{}-{}.sqlite", at, uid()));
    backup(&c, &b)?;
    let u = apply(&mut c, r, at)?;
    verify(&c)?;
    Ok(json!({"rev":u.rev,"changed":u.rows.len(),"backup":b}))
}
pub fn cli() {
    let result = (|| -> Result<V> {
        let q: V = serde_json::from_reader(std::io::stdin().lock())?;
        #[cfg(debug_assertions)]
        if let Some(dir) = std::env::var_os("QUESTHUD_TEST_PROFILE") {
            return run(Path::new(&dir), q);
        }
        let p = std::env::var_os("LOCALAPPDATA").context("No profile")?;
        run(&Path::new(&p).join("local.questhud.next"), q)
    })();
    let mut out = match result {
        Ok(v) => v,
        Err(e) => json!({"error":e.to_string()}),
    };
    out["protocol"] = json!(1);
    out["version"] = json!(env!("CARGO_PKG_VERSION"));
    println!("{out}");
}
