use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicBool;

use tauri::{AppHandle, Manager};

/// Process-wide flags that are not part of the saved settings.
#[derive(Debug, Default)]
pub struct AppRuntimeConfig {
    /// Set while a settings save is queued or running, so the input thread can hold off.
    pub saving_in_progress: AtomicBool,
}

/// Creates a `portable.flag` file next to the executable to keep all data in `./data` beside it
/// instead of `%APPDATA%`. Useful for USB sticks and machines you do not want to leave traces on.
pub fn is_portable() -> bool {
    std::env::current_exe()
        .ok()
        .and_then(|exe| exe.parent().map(|dir| dir.join("portable.flag")))
        .is_some_and(|flag| flag.is_file())
}

pub fn resolve_data_dir(app: &AppHandle) -> PathBuf {
    if is_portable() {
        if let Ok(exe) = std::env::current_exe() {
            if let Some(dir) = exe.parent() {
                return dir.join("data");
            }
        }
    }
    app.path()
        .app_data_dir()
        .unwrap_or_else(|_| std::env::temp_dir().join("quickrelay"))
}

#[cfg(windows)]
const AUTOSTART_REG_PATH: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
#[cfg(windows)]
const AUTOSTART_REG_VALUE: &str = "QuickRelay";

#[cfg(windows)]
fn quote_arg(path: &Path) -> String {
    format!("\"{}\"", path.display())
}

#[cfg(windows)]
fn write_run_value(path: Option<&Path>) -> Result<(), String> {
    use windows::core::HSTRING;
    use windows::Win32::System::Registry::{
        RegCloseKey, RegDeleteValueW, RegOpenKeyExW, RegSetValueExW, HKEY, HKEY_CURRENT_USER,
        KEY_SET_VALUE, REG_SZ,
    };

    unsafe {
        let mut key = HKEY::default();
        RegOpenKeyExW(
            HKEY_CURRENT_USER,
            &HSTRING::from(AUTOSTART_REG_PATH),
            0,
            KEY_SET_VALUE,
            &mut key,
        )
        .ok()
        .map_err(|e| format!("Could not open the Windows startup key: {e}"))?;

        let result = match path {
            Some(exe) => {
                let command = HSTRING::from(quote_arg(exe));
                let bytes =
                    std::slice::from_raw_parts(command.as_ptr() as *const u8, (command.len() + 1) * 2);
                RegSetValueExW(key, &HSTRING::from(AUTOSTART_REG_VALUE), 0, REG_SZ, Some(bytes)).ok()
            }
            None => {
                // Deleting a value that does not exist just means autostart is already off.
                let _ = RegDeleteValueW(key, &HSTRING::from(AUTOSTART_REG_VALUE));
                Ok(())
            }
        };
        let _ = RegCloseKey(key);
        result.map_err(|e| format!("Could not update the Windows startup entry: {e}"))
    }
}

/// Enables or disables launching QuickRelay with Windows through the per-user `Run` registry key.
pub fn apply_autostart(enabled: bool) -> Result<(), String> {
    #[cfg(windows)]
    {
        if enabled {
            let exe =
                std::env::current_exe().map_err(|e| format!("Could not locate the executable: {e}"))?;
            write_run_value(Some(&exe))
        } else {
            write_run_value(None)
        }
    }
    #[cfg(not(windows))]
    {
        let _ = enabled;
        Err("Start with Windows is only supported on Windows.".to_string())
    }
}

/// Reads the per-user `Run` key so the UI can show the real startup state on launch.
pub fn is_autostart_enabled() -> bool {
    #[cfg(windows)]
    {
        use windows::core::HSTRING;
        use windows::Win32::System::Registry::{
            RegCloseKey, RegOpenKeyExW, RegQueryValueExW, HKEY, HKEY_CURRENT_USER, KEY_READ, REG_SZ,
        };
        unsafe {
            let mut key = HKEY::default();
            if RegOpenKeyExW(
                HKEY_CURRENT_USER,
                &HSTRING::from(AUTOSTART_REG_PATH),
                0,
                KEY_READ,
                &mut key,
            )
            .is_err()
            {
                return false;
            }
            let mut value_type = REG_SZ;
            let mut size = 0u32;
            let exists = RegQueryValueExW(
                key,
                &HSTRING::from(AUTOSTART_REG_VALUE),
                None,
                Some(&mut value_type),
                None,
                Some(&mut size),
            )
            .is_ok();
            let _ = RegCloseKey(key);
            exists && size > 0
        }
    }
    #[cfg(not(windows))]
    {
        false
    }
}

#[cfg(all(test, windows))]
mod tests {
    use super::*;

    #[test]
    fn quote_arg_wraps_path_with_spaces() {
        let p = Path::new(r"C:\Program Files\QuickRelay\quickrelay.exe");
        assert_eq!(quote_arg(p), "\"C:\\Program Files\\QuickRelay\\quickrelay.exe\"");
    }
}
