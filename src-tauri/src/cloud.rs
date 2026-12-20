//! One encrypted vault per account. A version precondition prevents lost cloud writes.
//! The last acknowledged snapshot is the common ancestor for offline edits.
use super::{db, Db};
use crate::store::*;
use anyhow::{anyhow, ensure, Context, Result};
use base64::{engine::general_purpose::URL_SAFE_NO_PAD as B64, Engine};
use chacha20poly1305::{
    aead::{Aead, Payload},
    KeyInit, XChaCha20Poly1305, XNonce,
};
use rand::{rngs::OsRng, RngCore};
use reqwest::blocking::Client;
use rusqlite::{params, Connection, OptionalExtension};
use serde_json::{json, Value as V};
use std::sync::Mutex;
use tauri::{AppHandle, Emitter, Manager, WebviewWindow};
pub struct SyncLock(pub Mutex<()>);
fn secret() -> Result<keyring::Entry> {
    Ok(keyring::Entry::new(
        "local.questhud.next",
        "encrypted-sync",
    )?)
}
fn random<const N: usize>() -> [u8; N] {
    let mut b = [0; N];
    OsRng.fill_bytes(&mut b);
    b
}
fn cipher(key: &str) -> Result<XChaCha20Poly1305> {
    XChaCha20Poly1305::new_from_slice(&B64.decode(key)?)
        .map_err(|_| anyhow!("Expected a 32-byte recovery key"))
}
fn seal(key: &str, aad: &str, data: &Rows) -> Result<String> {
    let nonce = random::<24>();
    let raw = serde_json::to_vec(data)?;
    let encrypted = cipher(key)?
        .encrypt(
            XNonce::from_slice(&nonce),
            Payload {
                aad: aad.as_bytes(),
                msg: &raw,
            },
        )
        .map_err(|_| anyhow!("Encryption failed"))?;
    Ok(B64.encode([nonce.as_slice(), &encrypted].concat()))
}
fn unseal(key: &str, aad: &str, data: &str) -> Result<Rows> {
    let bytes = B64.decode(data)?;
    ensure!(bytes.len() >= 40, "Truncated vault");
    let raw = cipher(key)?
        .decrypt(
            XNonce::from_slice(&bytes[..24]),
            Payload {
                aad: aad.as_bytes(),
                msg: &bytes[24..],
            },
        )
        .map_err(|_| anyhow!("Recovery key mismatch or modified vault. No data replaced."))?;
    let rows: Rows = serde_json::from_slice(&raw)?;
    ensure!(
        rows.iter().all(|(k, v)| shared(k) && v.is_object()),
        "Unexpected data in vault"
    );
    Ok(rows)
}
fn shared(k: &str) -> bool {
    matches!(
        k.split(':').next().unwrap_or(""),
        "t" | "s"
            | "a"
            | "occ"
            | "goal"
            | "project"
            | "period"
            | "milestone"
            | "category"
            | "completion"
            | "routine"
            | "off"
            | "review"
            | "base"
            | "miss"
            | "workspace"
            | "board"
            | "layout"
            | "conflict"
    ) && !k.starts_with("layout:widget")
        && k != "layout:default"
}
fn merge(base: &Rows, local: &Rows, remote: &Rows) -> Rows {
    let mut out = remote.clone();
    for (k, l) in local {
        let Some(r) = remote.get(k) else {
            out.insert(k.clone(), l.clone());
            continue;
        };
        let b = base.get(k).unwrap_or(&V::Null);
        if r == l || l == b {
            continue;
        }
        if r == b {
            out.insert(k.clone(), l.clone());
            continue;
        }
        if l["purged"] == true || r["purged"] == true {
            // A restore made before expiry wins over an offline cleanup pass.
            if r["purged"] == true && l["removed"] != true
                || l["purged"] == true && r["removed"] == true
            {
                out.insert(k.clone(), l.clone());
            }
            continue;
        }
        let mut v = r.clone();
        let mut conflict = false;
        for (f, z) in l.as_object().unwrap() {
            if f == "updated" || z == &b[f] || z == &r[f] {
                continue;
            }
            if r[f] == b[f] {
                v[f] = z.clone()
            } else {
                conflict = true
            }
        }
        if (l["archived"] != r["archived"]
            || l["removed"] != r["removed"]
            || k.starts_with("base:"))
            && l != r
        {
            conflict = true
        }
        if conflict {
            let key = format!("conflict:{}", uid());
            out.insert(key, json!({"key":k,"left":l,"right":r,"at":now()}));
        } else {
            out.insert(k.clone(), v);
        }
    }
    out
}
fn head(c: &Connection, id: &str) -> Result<(i64, Rows)> {
    let data: Option<String> = c
        .query_row("SELECT body FROM sync_heads WHERE k=?", [id], |r| r.get(0))
        .optional()?;
    Ok(if let Some(body) = data {
        serde_json::from_str(&body)?
    } else {
        (0, Rows::new())
    })
}
fn client() -> Result<Client> {
    Ok(Client::builder()
        .timeout(std::time::Duration::from_secs(15))
        .redirect(reqwest::redirect::Policy::none())
        .build()?)
}
fn authorize(http: &Client, config: &mut V, credentials: V) -> Result<()> {
    let grant = if credentials["refresh_token"].is_string() {
        "refresh_token"
    } else {
        "password"
    };
    let res = http
        .post(format!(
            "https://{}.supabase.co/auth/v1/token?grant_type={grant}",
            config["project"].as_str().unwrap()
        ))
        .header("apikey", config["public"].as_str().unwrap())
        .json(&credentials)
        .send()?
        .error_for_status()?
        .json::<V>()?;
    ensure!(
        res["user"]["id"].is_string()
            && res["refresh_token"].is_string()
            && res["access_token"].is_string(),
        "Sign-in failed"
    );
    config["owner"] = res["user"]["id"].clone();
    config["refresh"] = res["refresh_token"].clone();
    let mut saved = config.clone();
    saved.as_object_mut().unwrap().remove("access");
    if grant == "refresh_token" {
        secret()?.set_password(&saved.to_string())?;
    }
    config["access"] = res["access_token"].clone();
    Ok(())
}
fn sync_once(app: &AppHandle, access: &mut V) -> Result<String> {
    let state = app.state::<Db>();
    let http = client()?;
    let owner = access["owner"].as_str().context("Missing owner")?;
    let url = format!(
        "https://{}.supabase.co/rest/v1/questhud_vault",
        access["project"].as_str().unwrap()
    );
    let key = access["key"].as_str().context("Missing key")?;
    let auth = |r: reqwest::blocking::RequestBuilder| {
        r.header("apikey", access["public"].as_str().unwrap())
            .bearer_auth(access["access"].as_str().unwrap())
    };
    let index = auth(http.get(format!("{url}?select=version")))
        .send()?
        .error_for_status()?
        .json::<Vec<V>>()?;
    let version = index
        .first()
        .and_then(|v| v["version"].as_i64())
        .unwrap_or(0);
    let (rev, local, (prior, base)) = {
        let c = db(&state)?;
        let mut s = snapshot(&c)?;
        s.rows.retain(|k, _| shared(k));
        (s.rev, s.rows, head(&c, owner)?)
    };
    ensure!(version >= prior, "Cloud rollback detected. Sync paused.");
    let remote = if version == 0 {
        Rows::new()
    } else if prior == version && access["check"] != true {
        base.clone()
    } else {
        let mut res = auth(http.get(format!("{url}?select=ciphertext&version=eq.{version}")))
            .send()?
            .error_for_status()?;
        let mut body = Vec::new();
        use std::io::Read;
        res.by_ref().take(8400000).read_to_end(&mut body)?;
        let v: V = serde_json::from_slice(&body)?;
        unseal(
            key,
            &format!("{owner}:{version}"),
            v[0]["ciphertext"]
                .as_str()
                .context("Vault changed. Retrying later.")?,
        )?
    };
    let combined = merge(&base, &local, &remote);
    let mut next = version;
    if combined != remote || version == 0 {
        next += 1;
        let blob = seal(key, &format!("{owner}:{next}"), &combined)?;
        ensure!(
            blob.len() <= 8388608,
            "Vault limit reached. Local changes retained."
        );
        let req = if version == 0 {
            http.post(&url)
        } else {
            http.patch(format!("{url}?version=eq.{version}"))
        };
        let res = auth(req)
            .header("Prefer", "return=representation")
            .query(&[("select", "version")])
            .json(&json!({"version":next,"ciphertext":blob}))
            .send()?
            .error_for_status()?
            .json::<Vec<V>>()?;
        ensure!(res.len() == 1, "Concurrent edit. Retrying later.")
    }
    if prior == next && combined == local {
        return Ok("Up to date".into());
    }
    let mut c = db(&state)?;
    let tx = c.transaction()?;
    ensure!(
        revision(&tx)? == rev,
        "New local edits queued. Retrying later."
    );
    let changed: Rows = combined
        .iter()
        .filter(|(k, v)| local.get(*k) != Some(*v))
        .map(|(k, v)| (k.clone(), v.clone()))
        .collect();
    let u = Edit {
        c: &tx,
        rows: changed,
        at: now(),
    }
    .commit(&uid())?;
    verify(&tx)?;
    tx.execute(
        "INSERT OR REPLACE INTO sync_heads VALUES(?,?)",
        params![owner, serde_json::to_string(&(next, combined))?],
    )?;
    tx.commit()?;
    drop(c);
    super::broadcast(app, &u);
    Ok("Up to date".into())
}
fn cycle(app: &AppHandle, mut cfg: V) -> Result<String> {
    ensure!(
        cfg["project"].is_string() && cfg["public"].is_string(),
        "Reconnect device"
    );
    if cfg["access"].is_null() {
        let owner = cfg["owner"].as_str().context("Reconnect device")?;
        let state = app.state::<Db>();
        let known = {
            let c = db(&state)?;
            head(&c, owner)?.0 > 0
        };
        ensure!(
            known,
            "Profile changed. Disconnect and explicitly pair this profile."
        );
        let token = cfg["refresh"].clone();
        authorize(&client()?, &mut cfg, json!({"refresh_token":token}))?;
    }
    sync_once(app, &mut cfg)
}
pub fn disconnected() -> bool {
    (cfg!(debug_assertions) && std::env::var_os("QUESTHUD_TEST_PROFILE").is_some())
        || matches!(
            secret().map(|s| s.get_password()),
            Ok(Err(keyring::Error::NoEntry))
        )
}
pub fn worker(app: AppHandle) {
    std::thread::spawn(move || loop {
        std::thread::sleep(std::time::Duration::from_secs(120));
        let lock = app.state::<SyncLock>();
        let Ok(_guard) = lock.0.try_lock() else {
            continue;
        };
        if let Ok(raw) = secret().and_then(|s| Ok(s.get_password()?)) {
            let result = serde_json::from_str(&raw)
                .map_err(anyhow::Error::from)
                .and_then(|v| cycle(&app, v));
            let _ = app.emit(
                "sync-status",
                result.unwrap_or_else(|e| format!("Pending · {e}")),
            );
        }
    });
}
#[tauri::command]
pub async fn cloud(
    app: AppHandle,
    window: WebviewWindow,
    action: String,
    config: V,
) -> Result<String, String> {
    if window.label() != "main" {
        return Err("Use main application".into());
    }
    if cfg!(debug_assertions) && std::env::var_os("QUESTHUD_TEST_PROFILE").is_some() {
        return if action == "status" {
            Ok("Disabled".into())
        } else {
            Err("Sync disabled for isolated tests".into())
        };
    }
    tauri::async_runtime::spawn_blocking(move || -> Result<String> {
        let lock = app.state::<SyncLock>();
        let _guard = lock.0.lock().map_err(|_| anyhow!("Sync locked"))?;
        match action.as_str() {
            "generate" => Ok(B64.encode(random::<32>())),
            "disconnect" => {
                secret()?.delete_credential()?;
                Ok("Disconnected".into())
            }
            "status" => Ok(if secret()?.get_password().is_ok() {
                "Enabled"
            } else {
                "Disabled"
            }
            .into()),
            "sync" => cycle(&app, serde_json::from_str(&secret()?.get_password()?)?),
            "connect" => {
                ensure!(
                    matches!(secret()?.get_password(), Err(keyring::Error::NoEntry)),
                    "Disconnect before changing accounts"
                );
                let mut cfg = config;
                let project = cfg["project"].as_str().context("Missing project")?;
                ensure!(
                    project.len() == 20
                        && project
                            .bytes()
                            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit()),
                    "Enter the Supabase project reference only"
                );
                ensure!(
                    cfg["public"]
                        .as_str()
                        .is_some_and(|s| s.starts_with("sb_publishable_")),
                    "Use a publishable key"
                );
                cipher(cfg["key"].as_str().context("Missing recovery key")?)?;
                let password = cfg
                    .as_object_mut()
                    .context("Missing config")?
                    .remove("password")
                    .context("Missing password")?;
                let email = cfg["email"].clone();
                authorize(
                    &client()?,
                    &mut cfg,
                    json!({"email":email,"password":password}),
                )?;
                cfg["check"] = json!(true);
                let result = cycle(&app, cfg.clone())?;
                cfg.as_object_mut().unwrap().remove("access");
                cfg.as_object_mut().unwrap().remove("check");
                secret()?.set_password(&cfg.to_string())?;
                Ok(result)
            }
            _ => Err(anyhow!("Unknown action")),
        }
    })
    .await
    .map_err(|e| e.to_string())?
    .map_err(|e| e.to_string())
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn vault_authentication() {
        let key = B64.encode(random::<32>());
        let data = Rows::from([("t:1".to_string(), json!({"title":"private task"}))]);
        let c = seal(&key, "u:1", &data).unwrap();
        assert!(!c.contains("private task"));
        assert_eq!(unseal(&key, "u:1", &c).unwrap(), data);
        assert!(unseal(&key, "u:2", &c).is_err());
        assert!(unseal(&B64.encode(random::<32>()), "u:1", &c).is_err());
        assert!(!shared("timer:a"));
        assert!(!shared("prefs:device"))
    }
    #[test]
    fn concurrent_edits() {
        let rows = |s: &str, t: &str| Rows::from([("t:1".into(), json!({"title":s,"notes":t}))]);
        let b = rows("a", "b");
        let l = rows("x", "b");
        let r = rows("a", "y");
        let both = merge(&b, &l, &r);
        assert_eq!(both, rows("x", "y"));
        assert_eq!(merge(&b, &r, &l), both);
        assert_eq!(merge(&both, &both, &both), both);
        let collision = merge(&b, &l, &rows("another", "b"));
        assert_eq!(collision.len(), 2)
    }
}
