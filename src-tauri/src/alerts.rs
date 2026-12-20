use crate::store::*;
use anyhow::Result;
use rusqlite::Connection;
use tauri::{AppHandle, Emitter};
use tauri_plugin_notification::NotificationExt;
use windows::{core::w, Win32::System::Registry::*};

pub struct Alert {
    pub title: &'static str,
    pub task: String,
    pub sound: &'static str,
}

// Portable builds have no installer to register the toast identity.
fn register() -> Result<()> {
    let name = w!("QuestHUD Next");
    unsafe {
        RegSetKeyValueW(
            HKEY_CURRENT_USER,
            w!("Software\\Classes\\AppUserModelId\\local.questhud.next"),
            w!("DisplayName"),
            REG_SZ.0,
            Some(name.as_ptr().cast()),
            ((name.len() + 1) * 2) as u32,
        )
        .ok()?;
    }
    Ok(())
}
pub fn notify(app: &AppHandle, alerts: Vec<Alert>) {
    if alerts.is_empty()
        || (cfg!(debug_assertions) && std::env::var_os("QUESTHUD_TEST_PROFILE").is_some())
    {
        return;
    }
    let app = app.clone();
    tauri::async_runtime::spawn_blocking(move || {
        static REGISTERED: std::sync::OnceLock<()> = std::sync::OnceLock::new();
        if REGISTERED.get().is_none() && register().map(|_| REGISTERED.set(())).is_err() {
            let _ = app.emit("problem", "Windows notification registration failed.");
        }
        for a in alerts {
            if app
                .notification()
                .builder()
                .title(a.title)
                .body(a.task)
                .sound(a.sound)
                .show()
                .is_err()
            {
                let _ = app.emit("problem", "Could not send Windows timer notification.");
            }
        }
    });
}
pub fn apply_with_alerts(c: &mut Connection, r: Request, at: i64) -> Result<(Update, Vec<Alert>)> {
    let relevant = matches!(
        r.action,
        Action::Review { .. }
            | Action::Timer { .. }
            | Action::Control { .. }
            | Action::Finish { .. }
            | Action::DeleteTask { .. }
            | Action::Tick
    );
    if !relevant {
        return Ok((apply(c, r, at)?, vec![]));
    }
    let e = Edit {
        c,
        rows: Rows::new(),
        at,
    };
    if e.get("prefs:general")?["notifications"] == false {
        return Ok((apply(c, r, at)?, vec![]));
    }
    let before = e.list("timer:")?;
    let rev = revision(c)?;
    let u = apply(c, r, at)?;
    let mut alerts = Vec::new();
    if u.rev == rev {
        return Ok((u, alerts));
    }
    let e = Edit {
        c,
        rows: Rows::new(),
        at,
    };
    for (key, timer) in &u.rows {
        let Some(id) = key.strip_prefix("timer:") else {
            continue;
        };
        let old = before.get(key).and_then(|v| v["status"].as_str());
        let (title, sound) = match timer["status"].as_str() {
            Some("running") => (
                if matches!(old, Some("paused" | "recovery")) {
                    "Timer resumed"
                } else {
                    "Timer started"
                },
                "Default",
            ),
            Some("expired") => ("Countdown finished", "Reminder"),
            Some("break") => ("Focus complete · Break started", "Reminder"),
            Some("ready") => ("Pomodoro break finished", "Reminder"),
            Some("finished") if matches!(old, Some("running" | "paused" | "recovery")) => {
                ("Timer finished", "Reminder")
            }
            _ => continue,
        };
        let task = e
            .get(&format!("t:{id}"))
            .ok()
            .and_then(|v| v["title"].as_str().map(str::to_owned))
            .unwrap_or_else(|| "QuestHUD Next".into());
        alerts.push(Alert { title, task, sound });
    }
    Ok((u, alerts))
}
