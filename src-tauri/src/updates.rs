use super::*;
use reqwest::blocking::Client;
use ring::signature::{UnparsedPublicKey, ED25519};
use semver::Version;
use sha2::{Digest, Sha256};
use std::{
    fs,
    io::{Read, Write},
    path::Path,
    time::Duration,
};

const CURRENT: &str = env!("CARGO_PKG_VERSION");
const API: &str = "https://api.github.com/repos/AmirXeno/task-tracker-/releases/latest";
const DOWNLOAD: &str = "https://github.com/AmirXeno/task-tracker-/releases/download";
const EXE: &str = "QuestHUD-Next.exe";
const LIMIT: u64 = 150 * 1024 * 1024;
static BUSY: Mutex<()> = Mutex::new(());

fn client() -> Result<Client> {
    Ok(Client::builder()
        .user_agent(concat!("QuestHUD-Next/", env!("CARGO_PKG_VERSION")))
        .connect_timeout(Duration::from_secs(10))
        .timeout(Duration::from_secs(180))
        .redirect(reqwest::redirect::Policy::custom(|a| {
            let host = a.url().host_str().unwrap_or_default();
            if a.previous().len() < 5
                && a.url().scheme() == "https"
                && (host == "github.com" || host.ends_with(".githubusercontent.com"))
            {
                a.follow()
            } else {
                a.stop()
            }
        }))
        .build()?)
}

fn candidate(data: &V) -> Result<Option<Version>> {
    let tag = data["tag_name"]
        .as_str()
        .and_then(|s| s.strip_prefix('v'))
        .context("Expected a vX.Y.Z release")?;
    let v = Version::parse(tag)?;
    ensure!(
        data["draft"] == false
            && data["prerelease"] == false
            && v.pre.is_empty()
            && v.build.is_empty(),
        "Expected a stable release"
    );
    if v <= Version::parse(CURRENT)? {
        return Ok(None);
    }
    let assets = data["assets"].as_array().context("Missing release files")?;
    for name in [EXE, "QuestHUD-Next.exe.sig"] {
        ensure!(
            assets
                .iter()
                .any(|a| a["name"] == name && a["state"] == "uploaded"),
            "Release v{v} is missing {name}"
        );
    }
    Ok(Some(v))
}
fn latest(client: &Client) -> Result<(Option<Version>, bool)> {
    let r = client.get(API).timeout(Duration::from_secs(20)).send()?;
    if r.status() == reqwest::StatusCode::NOT_FOUND {
        return Ok((None, false));
    }
    let data: V = serde_json::from_reader(r.error_for_status()?.take(1024 * 1024))?;
    Ok((candidate(&data)?, true))
}
fn fetch(client: &Client, v: &Version, file: &str, max: u64) -> Result<Vec<u8>> {
    let r = client
        .get(format!("{DOWNLOAD}/v{v}/{file}"))
        .send()?
        .error_for_status()?;
    ensure!(r.status().is_success(), "Unexpected release redirect");
    let mut bytes = Vec::new();
    r.take(max + 1).read_to_end(&mut bytes)?;
    ensure!(
        !bytes.is_empty() && bytes.len() as u64 <= max,
        "Invalid download size"
    );
    Ok(bytes)
}
fn verify_update(key: &[u8], v: &Version, bytes: &[u8], sig: &[u8]) -> Result<()> {
    let message = format!(
        "QuestHUD-Next/windows-x64/v{v}\n{:x}",
        Sha256::digest(bytes)
    );
    UnparsedPublicKey::new(&ED25519, key)
        .verify(message.as_bytes(), sig)
        .map_err(|_| anyhow::anyhow!("Update signature verification failed"))
}
#[cfg(windows)]
fn replace(target: &Path, stage: &Path, previous: &Path) -> Result<()> {
    use windows::{
        core::HSTRING,
        Win32::Storage::FileSystem::{ReplaceFileW, REPLACE_FILE_FLAGS},
    };
    ensure!(!previous.exists(), "Rollback file already exists");
    unsafe {
        ReplaceFileW(
            &HSTRING::from(target.as_os_str()),
            &HSTRING::from(stage.as_os_str()),
            &HSTRING::from(previous.as_os_str()),
            REPLACE_FILE_FLAGS(0),
            None,
            None,
        )
    }
    .context("Could not replace the executable. Check folder permissions and free space.")?;
    Ok(())
}
#[cfg(not(windows))]
fn replace(_: &Path, _: &Path, _: &Path) -> Result<()> {
    anyhow::bail!("Windows only")
}

fn install(app: &AppHandle, client: &Client, v: &Version) -> Result<()> {
    ensure!(
        cfg!(all(
            windows,
            target_arch = "x86_64",
            feature = "custom-protocol",
            not(debug_assertions)
        )),
        "Install from the Windows x64 release build"
    );
    let target = std::env::current_exe()?;
    let dir = target.parent().context("Missing application folder")?;
    let stage = dir.join(format!("QuestHUD-{}.tmp", uid()));
    let previous = dir.join(format!("QuestHUD-Next-previous-{}.exe", uid()));
    let sig = fetch(client, v, "QuestHUD-Next.exe.sig", 64)?;
    let bytes = fetch(client, v, EXE, LIMIT)?;
    let key = include_bytes!("release.pub");
    verify_update(key, v, &bytes, &sig)?;
    let mut file =
        fs::File::create_new(&stage).context("The application folder must be writable")?;
    let result = (|| -> Result<()> {
        file.write_all(&bytes)?;
        file.sync_all()?;
        drop(file);
        verify_update(key, v, &fs::read(&stage)?, &sig)?;
        let folder = profile(app)?.join("backups");
        fs::create_dir_all(&folder)?;
        geometry(app, false)?;
        let lock = app.state::<cloud::SyncLock>();
        let _sync = lock
            .0
            .try_lock()
            .map_err(|_| anyhow::anyhow!("Wait for sync to finish"))?;
        let state = app.state::<Db>();
        let c = db(&state)?;
        let active:bool=c.query_row("SELECT EXISTS(SELECT 1 FROM records WHERE json_extract(body,'$.status') IN ('running','break'))",[],|row|row.get(0))?;
        ensure!(
            !active,
            "Pause active timers and finish breaks before updating"
        );
        backup(
            &c,
            &folder.join(format!("before-update-{CURRENT}-{}.sqlite", uid())),
        )?;
        replace(&target, &stage, &previous)
    })();
    if result.is_err() {
        let _ = fs::remove_file(stage);
    }
    result?;
    app.request_restart();
    Ok(())
}
#[tauri::command]
pub async fn update(
    app: AppHandle,
    window: WebviewWindow,
    version: Option<String>,
) -> Result<V, String> {
    if window.label() != "main" {
        return Err("Use the main window".into());
    }
    tauri::async_runtime::spawn_blocking(move || -> Result<V> {
        let _guard = BUSY
            .try_lock()
            .map_err(|_| anyhow::anyhow!("An update check is already running"))?;
        let client = client()?;
        let (next, published) = latest(&client)?;
        if let Some(expected) = version {
            let v = next
                .as_ref()
                .filter(|v| v.to_string() == expected)
                .context("Release changed. Check again.")?;
            install(&app, &client, v)?;
        }
        Ok(json!({"current":CURRENT,"next":next.map(|v|v.to_string()),"published":published}))
    })
    .await
    .map_err(|e| e.to_string())?
    .map_err(|e| format!("{e:#}"))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn stable_newer_with_both_assets() {
        let mut release = json!({"tag_name":"v99.0.0","draft":false,"prerelease":false,"assets":[{"name":EXE,"state":"uploaded"}]});
        assert!(candidate(&release).is_err());
        release["assets"]
            .as_array_mut()
            .unwrap()
            .push(json!({"name":"QuestHUD-Next.exe.sig","state":"uploaded"}));
        assert!(candidate(&release).unwrap().is_some());
        release["tag_name"] = json!("v99.0.0-beta.1");
        assert!(candidate(&release).is_err());
        for tag in [format!("v{CURRENT}"), "v0.0.1".into()] {
            release["tag_name"] = json!(tag);
            assert!(candidate(&release).unwrap().is_none());
        }
    }
    #[test]
    fn verifies_version_and_contents() {
        use ring::signature::{Ed25519KeyPair, KeyPair};
        let pair = Ed25519KeyPair::from_seed_unchecked(&[7; 32]).unwrap();
        let key = pair.public_key().as_ref();
        let sig = pair.sign(
            format!(
                "QuestHUD-Next/windows-x64/v1.0.0\n{:x}",
                Sha256::digest(b"binary")
            )
            .as_bytes(),
        );
        let v = Version::new(1, 0, 0);
        assert!(verify_update(key, &v, b"binary", sig.as_ref()).is_ok());
        assert!(verify_update(key, &v, b"changed", sig.as_ref()).is_err());
        assert!(verify_update(key, &Version::new(2, 0, 0), b"binary", sig.as_ref()).is_err());
    }
    #[cfg(windows)]
    #[test]
    fn keeps_rollback_copy() -> Result<()> {
        let dir = std::env::temp_dir().join(uid());
        fs::create_dir(&dir)?;
        let (a, b, c) = (dir.join("app"), dir.join("staged"), dir.join("previous"));
        fs::write(&a, b"old")?;
        fs::write(&b, b"new")?;
        replace(&a, &b, &c)?;
        assert_eq!(fs::read(&a)?, b"new");
        assert_eq!(fs::read(&c)?, b"old");
        fs::remove_dir_all(dir)?;
        Ok(())
    }
    #[test]
    #[ignore = "Requires GitHub access"]
    fn check_public_release() -> Result<()> {
        let client = client()?;
        let (next, published) = latest(&client)?;
        println!("published={published} next={next:?}");
        if published {
            let v = Version::parse(CURRENT)?;
            verify_update(
                include_bytes!("release.pub"),
                &v,
                &fetch(&client, &v, EXE, LIMIT)?,
                &fetch(&client, &v, "QuestHUD-Next.exe.sig", 64)?,
            )?;
        }
        Ok(())
    }
}
