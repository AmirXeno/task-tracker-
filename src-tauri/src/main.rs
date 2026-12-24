#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
mod alerts;
mod assistant;
mod cloud;
mod desktop;
mod domain;
mod migrate;
mod reviews;
mod startup;
mod store;
mod unfinished;
mod updates;
use anyhow::{ensure, Context, Result};
use rusqlite::Connection;
use serde_json::{json, Value as V};
use std::sync::Mutex;
use store::*;
use tauri::{
    menu::{Menu, MenuItem},
    tray::TrayIconBuilder,
    AppHandle, Emitter, Manager, State, WebviewWindow,
};
use tauri_plugin_dialog::DialogExt;
use tauri_plugin_notification::NotificationExt;
struct Db(Mutex<Connection>);
fn db(state: &Db) -> Result<std::sync::MutexGuard<'_, Connection>> {
    state
        .0
        .lock()
        .map_err(|_| anyhow::anyhow!("Database unavailable. Restart QuestHUD."))
}
fn present(app: &AppHandle, name: &str) {
    if let Some(w) = app.get_webview_window(name) {
        let _ = w.show();
        let _ = w.unminimize();
        let _ = w.set_focus();
    }
}
fn broadcast(app: &AppHandle, u: &Update) {
    if !u.rows.is_empty() {
        let _ = app.emit("change", u);
    }
}
#[tauri::command]
fn load(state: State<Db>) -> Result<Update, String> {
    db(&state)
        .and_then(|c| snapshot(&c))
        .map_err(|e| e.to_string())
}
#[tauri::command]
fn dispatch(state: State<Db>, app: AppHandle, request: Request) -> Result<Update, String> {
    let (u, alerts) = db(&state)
        .and_then(|mut c| alerts::apply_with_alerts(&mut c, request, now()))
        .map_err(|e| e.to_string())?;
    broadcast(&app, &u);
    alerts::notify(&app, alerts);
    Ok(u)
}
#[tauri::command]
fn window_action(app: AppHandle, action: String) -> Result<(), String> {
    match action.as_str() {
        op @ ("later" | "dismiss" | "open" | "preview") => {
            desktop::respond(&app, op).map_err(|e| e.to_string())?
        }
        op if op.starts_with("place:") => {
            desktop::place(&app, &op[6..]).map_err(|e| e.to_string())?
        }
        "review" => {
            present(&app, "main");
            let _ = app.emit_to("main", "open-review", ());
        }
        "main" | "widget" => present(&app, &action),
        "through" | "interactive" => app
            .get_webview_window("widget")
            .ok_or("Missing widget")?
            .set_ignore_cursor_events(action == "through")
            .map_err(|e| e.to_string())?,
        "quit" => quit(&app),
        _ => return Err("Unknown action".into()),
    }
    Ok(())
}
fn geometry(app: &AppHandle, restore: bool) -> Result<()> {
    for label in ["main", "widget"] {
        let Some(w) = app.get_webview_window(label) else {
            continue;
        };
        let path = profile(app)?.join(format!("{label}-geometry.json"));
        if restore {
            let Ok(bytes) = std::fs::read(path) else {
                continue;
            };
            let Ok((x, y, width, height)) = serde_json::from_slice::<(i32, i32, u32, u32)>(&bytes)
            else {
                continue;
            };
            if let Some(m) = w.available_monitors()?.iter().find(|m| {
                let p = m.position();
                let s = m.size();
                x >= p.x
                    && y >= p.y
                    && (x as i64) + 150 <= p.x as i64 + s.width as i64
                    && (y as i64) + 80 <= p.y as i64 + s.height as i64
            }) {
                // Move first so Windows applies the destination DPI before the saved pixel size.
                w.set_position(tauri::PhysicalPosition::new(x, y))?;
                w.set_size(tauri::PhysicalSize::new(
                    width.min(m.size().width),
                    height.min(m.size().height),
                ))?;
            }
        } else if !w.is_minimized()? && !w.is_maximized()? {
            let p = w.outer_position()?;
            let s = w.inner_size()?;
            std::fs::write(path, serde_json::to_vec(&(p.x, p.y, s.width, s.height))?)?;
        }
    }
    Ok(())
}
fn quit(app: &AppHandle) {
    let _ = geometry(app, false);
    let result = (|| -> Result<()> {
        let state = app.state::<Db>();
        let mut c = db(&state)?;
        let rev = revision(&c)?;
        let u = apply(
            &mut c,
            Request {
                op: uid(),
                rev,
                action: Action::PauseAll,
            },
            now(),
        )?;
        broadcast(app, &u);
        Ok(())
    })();
    match result {
        Ok(()) => app.exit(0),
        Err(e) => {
            let _ = app.emit("problem", e.to_string());
            present(app, "main");
        }
    }
}
#[tauri::command]
async fn archive(app: AppHandle, window: WebviewWindow, kind: String) -> Result<String, String> {
    if window.label() != "main" {
        return Err("Use the main window".into());
    }
    tauri::async_runtime::spawn_blocking(move||->Result<String>{
 let state=app.state::<Db>();
 let dir=profile(&app)?.join("backups");std::fs::create_dir_all(&dir)?;
 let safety=dir.join(format!("snapshot-{}.sqlite",uid()));
 if kind=="backup"{let c=db(&state)?;backup(&c,&safety)?;return Ok(safety.display().to_string())}
 if kind=="export"{
 let path=dir.join(format!("history-{}.json",uid()));
 let c=db(&state)?;
 let events:Vec<String>=c.prepare("SELECT json_object('rev',rev,'at',at,'patch',json(patch)) FROM events ORDER BY rev")?.query_map([],|r|r.get(0))?.collect::<rusqlite::Result<_>>()?;
 let history=events.iter().map(|s|serde_json::from_str::<V>(s)).collect::<serde_json::Result<Vec<_>>>()?;
 std::fs::write(&path,serde_json::to_vec(&json!({"version":1,"snapshot":snapshot(&c)?,"history":history}))?)?;return Ok(path.display().to_string())}
 ensure!(kind=="import"||kind=="merge"||kind=="restore","Invalid operation");
 let file=app.dialog().file().add_filter("QuestHUD",&[if kind!="restore"{"json"}else{"sqlite"}]).blocking_pick_file().context("No file selected")?.into_path()?;
 let lock=app.state::<cloud::SyncLock>();
 let _guard=lock.0.try_lock().map_err(|_|anyhow::anyhow!("Sync busy. Retry later."))?;
 ensure!(cloud::disconnected(),"Disconnect sync before importing or restoring.");
 let mut c=db(&state)?;backup(&c,&safety)?;
 let out=if kind!="restore"{
 ensure!(file.metadata()?.len()<128*1024*1024,"File is too large");
 let raw=std::fs::read(file)?;
 if kind=="merge"{desktop::merge(&mut c,&raw)?}else{migrate::convert(&mut c,&raw)?}
 }else{
 let src=Connection::open_with_flags(&file,rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY)?;
 verify(&src)?;
 let saved=snapshot(&src)?;let rev=revision(&c)?.max(saved.rev)+1;
 ensure!(snapshot(&c)?.rows.keys().all(|k|k.starts_with("prefs:")||k.starts_with("layout:")),"Restore only into a clean profile");
 {let b=rusqlite::backup::Backup::new(&src,&mut c)?;b.run_to_completion(128,std::time::Duration::from_millis(10),None)?;}
 verify(&c)?;c.execute("INSERT INTO events VALUES(?,?,?,'{}')",rusqlite::params![rev,uid(),now()])?;
 apply(&mut c,Request{op:uid(),rev,action:Action::Recover},now())?;snapshot(&c)?
 };
 drop(c);app.emit("reload-all",())?;
 Ok(format!("Verified {} records. Safety copy at {}",out.rows.len(),safety.display()))
 }).await.map_err(|e|e.to_string())?.map_err(|e|e.to_string())
}
fn maintenance(app: &AppHandle, last: &mut String) -> Result<()> {
    use chrono::Local;
    let t = Local::now();
    let minute = t.format("%F %H:%M").to_string();
    let minute_changed = *last != minute;
    let state = app.state::<Db>();
    let c = &mut *db(&state)?;
    let at = now();
    let prefs = Edit {
        c,
        at,
        rows: Rows::new(),
    }
    .get("prefs:general")?;
    desktop::pulse(app, &prefs, at);
    if !minute_changed&&!c.query_row("SELECT EXISTS(SELECT 1 FROM records WHERE k LIKE 'timer:%' AND json_extract(body,'$.status') IN ('running','break') AND json_extract(body,'$.until') BETWEEN 1 AND ?)",[at],|r|r.get::<_,bool>(0))?{return Ok(())}
    let rev = revision(c)?;
    let (u, alerts) = alerts::apply_with_alerts(
        c,
        Request {
            op: uid(),
            rev,
            action: Action::Tick,
        },
        at,
    )?;
    broadcast(app, &u);
    alerts::notify(app, alerts);
    let e = Edit {
        c,
        rows: Rows::new(),
        at,
    };
    let p = e.get("prefs:general")?;
    let alert = |s: &str| {
        if p["notifications"] != false
            && !(cfg!(debug_assertions) && std::env::var_os("QUESTHUD_TEST_PROFILE").is_some())
        {
            let _ = app
                .notification()
                .builder()
                .title("QuestHUD")
                .body(s)
                .show();
        }
    };
    if minute_changed {
        *last = minute;

        let dt = t.format("%FT%H:%M").to_string();
        let today = domain::day(at, p["boundary"].as_i64().unwrap_or(4).clamp(0, 23));
        for v in e.list("t:")?.values() {
            if v["suppressed"] != true
                && v["removed"] != true
                && !domain::historical_habit(v, &today)
                && v["reminder"] == dt
                && v["done"].is_null()
                && v["archived"] != true
            {
                alert(v["title"].as_str().unwrap_or("Task reminder"))
            }
        }
        if let Some(latest) = e.review_prompt()? {
            let until = at + p["reviewEvery"].as_i64().unwrap_or(30).clamp(1, 1440) * 60000;
            let rev = revision(c)?;
            let update = apply(
                c,
                Request {
                    op: uid(),
                    rev,
                    action: Action::Put {
                        key: "prefs:reviewClock".into(),
                        value: json!({"latest":latest,"until":until}),
                    },
                },
                at,
            )?;
            broadcast(app, &update);
            alert("Daily reviews are waiting. Open Review to catch up.");
        }
    }
    Ok(())
}
fn profile(app: &AppHandle) -> Result<std::path::PathBuf> {
    #[cfg(debug_assertions)]
    if let Some(p) = std::env::var_os("QUESTHUD_TEST_PROFILE") {
        return Ok(p.into());
    }
    Ok(app.path().app_local_data_dir()?)
}
#[tauri::command]
fn unfinished_view(state: State<Db>, options: V) -> Result<V, String> {
    db(&state)
        .and_then(|c| assistant::query(&c, &options, now()))
        .map_err(|e| e.to_string())
}
fn main() {
    if std::env::args_os()
        .nth(1)
        .is_some_and(|x| x == "--questhud-json")
    {
        assistant::cli();
        return;
    }
    let builder = tauri::Builder::default();
    let builder = if cfg!(debug_assertions) && std::env::var_os("QUESTHUD_TEST_PROFILE").is_some() {
        builder
    } else {
        builder.plugin(tauri_plugin_single_instance::init(|app, _, _| {
            present(app, "main")
        }))
    };
    builder
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_notification::init())
        .invoke_handler(tauri::generate_handler![
            updates::update,
            load,
            unfinished_view,
            dispatch,
            archive,
            window_action,
            reviews::pending_reviews,
            desktop::monitors,
            startup::startup,
            cloud::cloud
        ])
        .setup(|app| {
            let dir = profile(app.handle())?;
            std::fs::create_dir_all(&dir)?;
            app.manage(assistant::owner(&dir)?);
            let mut c = open(&dir.join("questhud.sqlite"))?;
            let rev = revision(&c)?;
            apply(
                &mut c,
                Request {
                    op: uid(),
                    rev,
                    action: Action::Recover,
                },
                now(),
            )?;
            app.manage(Db(Mutex::new(c)));
            app.manage(Mutex::new(desktop::Bell::default()));

            app.manage(cloud::SyncLock(Mutex::new(())));
            // A fast WebView can invoke load before setup finishes. Create both
            // windows only after their command state and timer recovery are ready.
            for config in &app.config().app.windows {
                tauri::WebviewWindowBuilder::from_config(app, config)?.build()?;
            }
            let _ = geometry(app.handle(), true);
            if !cfg!(debug_assertions) || std::env::var_os("QUESTHUD_TEST_PROFILE").is_none() {
                cloud::worker(app.handle().clone());
            }
            let main = MenuItem::with_id(app, "main", "Open QuestHUD", true, None::<&str>)?;
            let widget =
                MenuItem::with_id(app, "widget", "Show / unlock widget", true, None::<&str>)?;
            let exit = MenuItem::with_id(app, "quit", "Pause timers and quit", true, None::<&str>)?;
            let reset = MenuItem::with_id(
                app,
                "reset",
                "Reset widget size and position",
                true,
                None::<&str>,
            )?;
            let menu = Menu::with_items(app, &[&main, &widget, &reset])?;
            for (i, _) in app.available_monitors()?.iter().enumerate() {
                menu.append(&MenuItem::with_id(
                    app,
                    format!("place:{i}"),
                    format!("Widget to display {}", i + 1),
                    true,
                    None::<&str>,
                )?)?;
            }
            menu.append(&exit)?;
            TrayIconBuilder::new()
                .icon(app.default_window_icon().unwrap().clone())
                .tooltip("QuestHUD Next")
                .menu(&menu)
                .show_menu_on_left_click(false)
                .on_tray_icon_event(|tray, event| {
                    if matches!(
                        event,
                        tauri::tray::TrayIconEvent::Click {
                            button: tauri::tray::MouseButton::Left,
                            button_state: tauri::tray::MouseButtonState::Up,
                            ..
                        }
                    ) {
                        present(tray.app_handle(), "main")
                    }
                })
                .on_menu_event(|app, event| match event.id().as_ref() {
                    "reset" => {
                        let _ = desktop::place(app, "reset");
                    }
                    op if op.starts_with("place:") => {
                        let _ = desktop::place(app, &op[6..]);
                    }
                    "quit" => quit(app),
                    "widget" => {
                        if let Some(w) = app.get_webview_window("widget") {
                            let _ = w.set_ignore_cursor_events(false);
                        }
                        present(app, "widget")
                    }
                    _ => present(app, "main"),
                })
                .build(app)?;
            let handle = app.handle().clone();
            std::thread::spawn(move || {
                let mut last = String::new();
                loop {
                    std::thread::sleep(std::time::Duration::from_secs(1));
                    if let Err(err) = maintenance(&handle, &mut last) {
                        let _ = handle.emit("problem", err.to_string());
                        std::thread::sleep(std::time::Duration::from_secs(30));
                    }
                }
            });
            Ok(())
        })
        .on_window_event(|w, e| {
            if let tauri::WindowEvent::CloseRequested { api, .. } = e {
                api.prevent_close();
                if w.label() == "bell" {
                    let _ = desktop::respond(w.app_handle(), "later");
                    return;
                }
                let _ = w.hide();
            }
        })
        .run(tauri::generate_context!())
        .expect("QuestHUD startup failed. Existing data was not reset.");
}
#[cfg(test)]
mod tests;
