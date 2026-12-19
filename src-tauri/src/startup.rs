use anyhow::{ensure, Result};
use std::{
    fs,
    path::{Path, PathBuf},
    sync::Mutex,
};
use windows::{
    core::{Interface, HSTRING},
    Win32::{System::Com::*, UI::Shell::*},
};
static LOCK: Mutex<()> = Mutex::new(());
const NAME: &str = "QuestHUD Next.lnk";
struct Apartment;
impl Drop for Apartment {
    fn drop(&mut self) {
        unsafe { CoUninitialize() }
    }
}

fn folder() -> Result<PathBuf> {
    #[cfg(debug_assertions)]
    if let Some(dir) = std::env::var_os("QUESTHUD_TEST_PROFILE") {
        let path = PathBuf::from(dir).join("startup");
        fs::create_dir_all(&path)?;
        return Ok(path);
    }
    unsafe {
        let p = SHGetKnownFolderPath(&FOLDERID_Startup, KF_FLAG_DEFAULT, None)?;
        let result = p.to_string();
        CoTaskMemFree(Some(p.0.cast()));
        Ok(result?.into())
    }
}
fn shell() -> Result<IShellLinkW> {
    Ok(unsafe { CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER)? })
}
fn target(path: &Path) -> Result<PathBuf> {
    let link = shell()?;
    let mut buf = vec![0u16; 32768];
    unsafe {
        link.cast::<IPersistFile>()?
            .Load(&HSTRING::from(path), STGM_READ)?;
        link.GetPath(&mut buf, std::ptr::null_mut(), 0)?;
    }
    let len = buf.iter().position(|v| *v == 0).unwrap_or(buf.len());
    Ok(String::from_utf16(&buf[..len])?.into())
}
fn create(path: &Path, exe: &Path) -> Result<()> {
    ensure!(!path.try_exists()?, "Shortcut name already in use");
    let link = shell()?;
    unsafe {
        link.SetPath(&HSTRING::from(exe))?;
        link.SetWorkingDirectory(&HSTRING::from(exe.parent().unwrap()))?;
        link.SetDescription(windows::core::w!("QuestHUD Next at sign-in"))?;
        link.cast::<IPersistFile>()?
            .Save(&HSTRING::from(path), true)?;
    }
    Ok(())
}
fn matches(dir: &Path, exe: &Path) -> Result<Vec<PathBuf>> {
    let mut found = Vec::new();
    for file in fs::read_dir(dir)? {
        let file = file?;
        let path = file.path();
        if !path
            .extension()
            .is_some_and(|s| s.eq_ignore_ascii_case("lnk"))
        {
            continue;
        }
        let named = file.file_name().eq_ignore_ascii_case(NAME);
        let Ok(dest) = target(&path) else {
            ensure!(!named, "Could not read the QuestHUD Next shortcut.");
            continue;
        };
        if dest.as_os_str().eq_ignore_ascii_case(exe.as_os_str()) {
            found.push(path)
        } else {
            ensure!(!named && !dest.file_name().is_some_and(|n|n.eq_ignore_ascii_case("questhud-next.exe")),
                "A different shortcut or QuestHUD Next installation is already in Startup. Check shell:startup.");
        }
    }
    Ok(found)
}
fn update(dir: &Path, exe: &Path, enabled: Option<bool>) -> Result<bool> {
    let found = matches(dir, exe)?;
    match enabled {
        None => return Ok(!found.is_empty()),
        Some(true) if found.is_empty() => create(&dir.join(NAME), exe)?,
        Some(false) => {
            for path in found {
                ensure!(
                    target(&path)?
                        .as_os_str()
                        .eq_ignore_ascii_case(exe.as_os_str()),
                    "Startup changed. Retry."
                );
                fs::remove_file(path)?;
            }
        }
        _ => {}
    }
    let on = !matches(dir, exe)?.is_empty();
    ensure!(Some(on) == enabled, "Could not verify startup shortcut.");
    Ok(on)
}
fn apartment() -> Result<Apartment> {
    unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED).ok()? };
    Ok(Apartment)
}
#[tauri::command]
pub async fn startup(window: tauri::WebviewWindow, enabled: Option<bool>) -> Result<bool, String> {
    if window.label() != "main" {
        return Err("Use Settings in the main window".into());
    }
    tauri::async_runtime::spawn_blocking(move || {
        std::thread::spawn(move || -> Result<bool> {
            let _guard = LOCK
                .lock()
                .map_err(|_| anyhow::anyhow!("Startup unavailable"))?;
            let _apt = apartment()?;
            update(&folder()?, &std::env::current_exe()?, enabled)
        })
        .join()
        .map_err(|_| "Windows shortcut check failed".to_string())?
        .map_err(|e| e.to_string())
    })
    .await
    .map_err(|e| e.to_string())?
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn existing_shortcuts() -> Result<()> {
        let _apt = apartment()?;
        let dir = std::env::temp_dir().join(crate::store::uid());
        fs::create_dir(&dir)?;
        let exe = std::env::current_exe()?;
        let path = dir.join(NAME);
        create(&path, &exe)?;
        assert!(update(&dir, &exe, None)?);
        assert!(update(&dir, &exe, Some(true))?);
        fs::rename(&path, dir.join("renamed.lnk"))?;
        assert!(update(&dir, &exe, Some(true))?);
        assert_eq!(fs::read_dir(&dir)?.count(), 1);
        assert!(!update(&dir, &exe, Some(false))?);
        assert!(update(&dir, &exe, Some(true))?);
        assert!(!update(&dir, &exe, Some(false))?);
        create(&path, &std::env::current_dir()?.join("unrelated.exe"))?;
        assert!(update(&dir, &exe, Some(false)).is_err());
        assert!(path.exists());
        fs::remove_file(path)?;
        fs::remove_dir(dir)?;
        Ok(())
    }
}

#[cfg(test)]
#[test]
fn read_only_startup_probe() -> Result<()> {
    if let Some(exe) = std::env::var_os("QUESTHUD_VERIFY_SHORTCUT") {
        let _apt = apartment()?;
        let dir = folder()?;
        assert!(update(&dir, Path::new(&exe), None)?);
        assert_eq!(matches(&dir, Path::new(&exe))?.len(), 1);
    }
    Ok(())
}
