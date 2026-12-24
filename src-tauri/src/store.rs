use anyhow::{bail, ensure, Context, Result};
use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value as V};
use std::collections::BTreeMap;
use std::path::Path;
pub type Rows = BTreeMap<String, V>;
#[derive(Deserialize, Debug)]
#[serde(tag = "type", rename_all = "camelCase")]
pub enum Action {
    Transfer {
        today: String,
        moves: Vec<crate::unfinished::Move>,
    },
    TaskBatch {
        today: String,
        changes: Vec<V>,
    },
    PlanTrash {
        key: String,
        restore: bool,
    },
    DeleteTask {
        id: String,
    },
    RestoreTask {
        id: String,
    },
    ClearOff {
        start: String,
        end: String,
    },
    Reorder {
        id: String,
        before: String,
    },
    Correct {
        key: String,
        minutes: i64,
        day: String,
        op: String,
        note: String,
    },
    Allocate {
        id: String,
        day: String,
        minutes: i64,
    },
    Review {
        value: V,
    },
    Occurrence {
        id: String,
        day: String,
    },
    Resolve {
        id: String,
        local: bool,
    },
    Put {
        key: String,
        value: V,
    },
    Finish {
        id: String,
    },
    Plan {
        id: String,
        day: String,
        minutes: i64,
    },
    Timer {
        id: String,
        mode: String,
        minutes: i64,
        parallel: bool,
    },
    Control {
        id: String,
        op: String,
    },
    Log {
        id: String,
        minutes: i64,
        day: String,
    },
    Baseline,
    Tick,
    Recover,
    PauseAll,
}
#[derive(Deserialize)]
pub struct Request {
    pub op: String,
    pub rev: i64,
    pub action: Action,
}
#[derive(Serialize, Clone, Debug)]
pub struct Update {
    pub rev: i64,
    pub rows: Rows,
}
pub fn uid() -> String {
    uuid::Uuid::new_v4().to_string()
}
pub fn now() -> i64 {
    chrono::Local::now().timestamp_millis()
}
pub fn open(path: &Path) -> Result<Connection> {
    let c = Connection::open(path)?;
    c.busy_timeout(std::time::Duration::from_secs(3))?;
    let v: i64 = c.query_row("pragma user_version", [], |r| r.get(0))?;
    ensure!(v <= 1, "Newer database. Open with a compatible build.");
    c.execute_batch("PRAGMA journal_mode=WAL; PRAGMA synchronous=FULL; PRAGMA foreign_keys=ON;
 BEGIN IMMEDIATE;
 CREATE TABLE IF NOT EXISTS records(k TEXT PRIMARY KEY, body TEXT NOT NULL CHECK(json_valid(body)));
 CREATE TABLE IF NOT EXISTS events(rev INTEGER PRIMARY KEY,op TEXT UNIQUE NOT NULL,at INTEGER NOT NULL,patch TEXT NOT NULL);
 CREATE TABLE IF NOT EXISTS legacy(hash TEXT PRIMARY KEY, source BLOB NOT NULL);
 CREATE TABLE IF NOT EXISTS sync_seen(id TEXT PRIMARY KEY);
 CREATE TABLE IF NOT EXISTS sync_heads(k TEXT PRIMARY KEY, body TEXT NOT NULL);
 PRAGMA user_version=1; COMMIT;")?;
    Ok(c)
}
pub fn revision(c: &Connection) -> Result<i64> {
    Ok(c.query_row("select coalesce(max(rev),0) from events", [], |r| r.get(0))?)
}
pub fn snapshot(c: &Connection) -> Result<Update> {
    let mut stmt = c.prepare("SELECT k,body FROM records")?;
    let mut rows = Rows::new();
    for r in stmt.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)))? {
        let (k, v) = r?;
        rows.insert(k, serde_json::from_str(&v)?);
    }
    Ok(Update {
        rev: revision(c)?,
        rows,
    })
}
pub struct Edit<'a> {
    pub c: &'a Connection,
    pub rows: Rows,
    pub at: i64,
}
impl<'a> Edit<'a> {
    pub fn get(&self, key: &str) -> Result<V> {
        if let Some(v) = self.rows.get(key) {
            return Ok(v.clone());
        }
        let v: Option<String> = self
            .c
            .query_row("select body from records where k=?", [key], |r| r.get(0))
            .optional()?;
        Ok(match v {
            Some(x) => serde_json::from_str(&x)?,
            None => V::Null,
        })
    }
    pub fn list(&self, p: &str) -> Result<Rows> {
        let mut out = Rows::new();
        let mut stmt = self
            .c
            .prepare("SELECT k,body FROM records WHERE k>=?1 AND k<?2")?;
        for r in stmt.query_map([p, &format!("{p}~")], |r| {
            Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?))
        })? {
            let (k, v) = r?;
            out.insert(k, serde_json::from_str(&v)?);
        }
        for (k, v) in self.rows.iter().filter(|(k, _)| k.starts_with(p)) {
            out.insert(k.clone(), v.clone());
        }
        Ok(out)
    }
    pub fn put(&mut self, k: &str, v: V) {
        self.rows.insert(k.to_owned(), v);
    }
    pub fn task(&self, id: &str) -> Result<V> {
        let t = self.get(&format!("t:{id}"))?;
        ensure!(t.is_object(), "Missing task");
        ensure!(t["removed"] != true, "Task is in Trash. Restore it first.");
        Ok(t)
    }
    pub fn commit(self, op: &str) -> Result<Update> {
        let mut rev = revision(self.c)?;
        if !self.rows.is_empty() {
            rev += 1;
            for (k, v) in &self.rows {
                self.c.execute(
                    "INSERT OR REPLACE INTO records VALUES(?1,?2)",
                    params![k, v.to_string()],
                )?;
            }
            self.c.execute(
                "INSERT INTO events VALUES(?,?,?,?)",
                params![rev, op, self.at, serde_json::to_string(&self.rows)?],
            )?;
        }
        Ok(Update {
            rev,
            rows: self.rows,
        })
    }
}
pub fn apply(c: &mut Connection, r: Request, at: i64) -> Result<Update> {
    let tx = c.transaction()?;
    if tx
        .query_row("SELECT 1 FROM events WHERE op=?", [&r.op], |r| {
            r.get::<_, i64>(0)
        })
        .optional()?
        .is_some()
    {
        return snapshot(&tx);
    }
    ensure!(revision(&tx)? == r.rev, "State changed. Refresh and retry.");
    let mut e = Edit {
        c: &tx,
        rows: Rows::new(),
        at,
    };
    e.execute(r.action)?;
    let update = e.commit(&r.op)?;
    tx.commit()?;
    Ok(update)
}
pub fn backup(c: &Connection, path: &Path) -> Result<()> {
    ensure!(!path.exists(), "Choose a new backup name");
    let mut target = Connection::open(path)?;
    {
        let b = rusqlite::backup::Backup::new(c, &mut target)?;
        b.run_to_completion(128, std::time::Duration::from_millis(10), None)?;
    }
    verify(&target)?;
    ensure!(
        snapshot(c)?.rows == snapshot(&target)?.rows,
        "Backup mismatch"
    );
    Ok(())
}
pub fn verify(c: &Connection) -> Result<()> {
    ensure!(
        c.query_row("PRAGMA integrity_check", [], |r| r.get::<_, String>(0))? == "ok",
        "Database integrity check failed"
    );
    ensure!(
        c.query_row("PRAGMA user_version", [], |r| r.get::<_, i64>(0))? == 1,
        "Unknown backup schema"
    );
    let s = snapshot(c)?;
    for (k, v) in &s.rows {
        ensure!(v.is_object(), "Bad record {k}");
        if k.starts_with("t:") {
            ensure!(v["title"].is_string(), "Task title missing")
        }
        if k.starts_with("s:") || k.starts_with("a:") {
            let id = v["task"].as_str().context("Orphan record")?;
            ensure!(s.rows.contains_key(&format!("t:{id}")), "Unknown task {id}")
        }
    }
    Ok(())
}
pub fn put_record(e: &mut Edit, key: String, mut v: V) -> Result<()> {
    ensure!(v.is_object() && key.len() < 512, "Invalid data");
    let prefix = key.split(':').next().unwrap_or("");
    if matches!(prefix, "project" | "period" | "goal" | "routine") {
        ensure!(
            e.get(&key)?["removed"] != true && v["removed"] != true,
            "Use Trash to restore this item"
        );
    }
    match prefix {
        "t" | "board" | "project" | "goal" | "milestone" | "period" | "routine" | "workspace"
        | "category" => {
            ensure!(
                v["title"].as_str().is_some_and(|t| !t.trim().is_empty()),
                "A title is required"
            );
            if prefix == "t" {
                let old = e.get(&key)?;
                ensure!(
                    old["removed"] != true && v["removed"] != true,
                    "Use Trash to restore a deleted task"
                );
                ensure!(old["done"] == v["done"], "Use completion command");
                if let Some(day) = v["due"].as_str().filter(|d| !d.is_empty()) {
                    crate::domain::date(day)?;
                }
                if let Some(board) = v["board"]
                    .as_str()
                    .filter(|x| !x.is_empty() && *x != "main")
                {
                    let b = e.get(&format!("board:{board}"))?;
                    ensure!(
                        b["columns"]
                            .as_array()
                            .is_some_and(|a| a.iter().any(|c| c == &v["column"])),
                        "Unknown board column"
                    );
                }
            }
            if prefix == "board" {
                let cols = v["columns"].as_array().context("Missing columns")?;
                ensure!(
                    cols.len() >= 2
                        && cols
                            .iter()
                            .all(|c| c.as_str().is_some_and(|s| !s.trim().is_empty())),
                    "Board needs at least two columns"
                );
            }
            if prefix == "routine" {
                crate::domain::date(v["start"].as_str().context("Missing start date")?)?;
                ensure!(v["every"].as_i64().unwrap_or(1) > 0, "Invalid recurrence");
            }
        }
        "review" | "off" | "prefs" | "layout" | "alert" => {}
        _ => bail!("Unsupported record"),
    }
    v["updated"] = json!(e.at);
    e.put(&key, v);
    Ok(())
}
