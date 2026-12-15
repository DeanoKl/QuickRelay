use crate::models::{ChatChannel, GameProfile};
use std::path::Path;
use std::thread;
use std::time::Duration;

#[cfg(windows)]
use windows::core::PWSTR;
#[cfg(windows)]
use windows::Win32::Foundation::{CloseHandle, BOOL, HWND, LPARAM, RECT};
#[cfg(windows)]
use windows::Win32::Graphics::Gdi::{
    GetMonitorInfoW, MonitorFromWindow, MONITORINFO, MONITOR_DEFAULTTONEAREST,
};
#[cfg(windows)]
use windows::Win32::System::Threading::{
    OpenProcess, QueryFullProcessImageNameW, PROCESS_NAME_WIN32,
    PROCESS_QUERY_LIMITED_INFORMATION,
};
#[cfg(windows)]
use windows::Win32::UI::Input::KeyboardAndMouse::{
    MapVirtualKeyW, SendInput, VkKeyScanW, INPUT, INPUT_0, INPUT_KEYBOARD, KEYBDINPUT,
    KEYBD_EVENT_FLAGS, KEYEVENTF_KEYUP, KEYEVENTF_UNICODE, MAPVK_VK_TO_VSC, VIRTUAL_KEY,
    VK_BACK, VK_DELETE, VK_DOWN, VK_END, VK_ESCAPE, VK_F1, VK_F10, VK_F11, VK_F12, VK_F2,
    VK_F3, VK_F4, VK_F5, VK_F6, VK_F7, VK_F8, VK_F9, VK_HOME, VK_INSERT, VK_LCONTROL, VK_LEFT,
    VK_LMENU, VK_LSHIFT, VK_NEXT, VK_PRIOR, VK_RETURN, VK_RIGHT, VK_SHIFT, VK_SPACE, VK_TAB,
    VK_UP,
};
#[cfg(windows)]
use windows::Win32::UI::WindowsAndMessaging::{
    EnumWindows, GetForegroundWindow, GetWindowRect, GetWindowThreadProcessId, IsIconic,
    IsWindowVisible,
};
use std::sync::atomic::{AtomicIsize, Ordering};

pub fn vk_from_key_name(name: &str) -> Option<u16> {
    let trimmed = name.trim();
    if trimmed.len() == 1 {
        let ch = trimmed.chars().next()?.to_ascii_uppercase();
        if ch.is_ascii_uppercase() || ch.is_ascii_digit() {
            return Some(ch as u16);
        }
    }

    match trimmed.to_ascii_uppercase().as_str() {
        "ENTER" | "RETURN" => Some(0x0D),
        "ESC" | "ESCAPE" => Some(0x1B),
        "SPACE" => Some(0x20),
        "TAB" => Some(0x09),
        "BACKSPACE" | "BACK" => Some(0x08),
        "INSERT" => Some(0x2D),
        "DELETE" | "DEL" => Some(0x2E),
        "HOME" => Some(0x24),
        "END" => Some(0x23),
        "PAGEUP" | "PGUP" => Some(0x21),
        "PAGEDOWN" | "PGDN" => Some(0x22),
        "UP" | "ARROWUP" => Some(0x26),
        "DOWN" | "ARROWDOWN" => Some(0x28),
        "LEFT" | "ARROWLEFT" => Some(0x25),
        "RIGHT" | "ARROWRIGHT" => Some(0x27),
        "SHIFT" | "LSHIFT" => Some(0xA0),
        "CTRL" | "CONTROL" | "LCTRL" => Some(0xA2),
        "ALT" | "LALT" => Some(0xA4),
        "F1" => Some(0x70),
        "F2" => Some(0x71),
        "F3" => Some(0x72),
        "F4" => Some(0x73),
        "F5" => Some(0x74),
        "F6" => Some(0x75),
        "F7" => Some(0x76),
        "F8" => Some(0x77),
        "F9" => Some(0x78),
        "F10" => Some(0x79),
        "F11" => Some(0x7A),
        "F12" => Some(0x7B),
        "F13" => Some(0x7C),
        "F14" => Some(0x7D),
        "F15" => Some(0x7E),
        "F16" => Some(0x7F),
        "F17" => Some(0x80),
        "F18" => Some(0x81),
        "F19" => Some(0x82),
        "F20" => Some(0x83),
        "F21" => Some(0x84),
        "F22" => Some(0x85),
        "F23" => Some(0x86),
        "F24" => Some(0x87),
        _ => None,
    }
}

pub fn build_unicode_key_pairs(text: &str) -> Vec<(u16, bool)> {
    let mut pairs = Vec::with_capacity(text.len() * 2);
    for unit in text.encode_utf16() {
        pairs.push((unit, false));
        pairs.push((unit, true));
    }
    pairs
}

#[derive(Debug, Clone, Copy)]
pub struct GameWindowInfo {
    pub hwnd: isize,
    pub rect: (i32, i32, i32, i32),
    pub monitor_rect: (i32, i32, i32, i32),
}

#[cfg(windows)]
unsafe fn process_name_for_hwnd(hwnd: HWND) -> Option<String> {
    if hwnd.0.is_null() {
        return None;
    }
    let mut pid: u32 = 0;
    GetWindowThreadProcessId(hwnd, Some(&mut pid));
    if pid == 0 {
        return None;
    }
    let handle = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?;
    let mut buf = [0u16; 1024];
    let mut size = buf.len() as u32;
    let ok = QueryFullProcessImageNameW(
        handle,
        PROCESS_NAME_WIN32,
        PWSTR(buf.as_mut_ptr()),
        &mut size,
    );
    let _ = CloseHandle(handle);
    ok.ok()?;
    let full = String::from_utf16_lossy(&buf[..size as usize]);
    Path::new(&full)
        .file_name()
        .and_then(|s| s.to_str())
        .map(|s| s.to_string())
}

#[cfg(windows)]
pub fn get_foreground_process_name() -> Option<String> {
    unsafe { process_name_for_hwnd(GetForegroundWindow()) }
}

/// Finds a visible, non-minimized top-level window matching any of `process_names`,
/// returning its HWND, window rect, and the physical rect `(x, y, w, h)` of the monitor it sits on.
#[cfg(windows)]
pub fn find_game_window(process_names: &[String]) -> Option<GameWindowInfo> {
    if process_names.is_empty() {
        return None;
    }
    struct Search<'a> {
        targets: &'a [String],
        found: Option<GameWindowInfo>,
    }
    unsafe extern "system" fn enum_proc(hwnd: HWND, lparam: LPARAM) -> BOOL {
        let state = &mut *(lparam.0 as *mut Search<'_>);
        if !IsWindowVisible(hwnd).as_bool() || IsIconic(hwnd).as_bool() {
            return BOOL(1);
        }
        let Some(proc_name) = process_name_for_hwnd(hwnd) else {
            return BOOL(1);
        };
        if !state
            .targets
            .iter()
            .any(|t| proc_name.eq_ignore_ascii_case(t))
        {
            return BOOL(1);
        }
        let mut rect = RECT::default();
        if GetWindowRect(hwnd, &mut rect).is_err() {
            return BOOL(1);
        }
        if rect.right - rect.left < 200 || rect.bottom - rect.top < 200 {
            return BOOL(1);
        }
        let hmon = MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST);
        let mut mi = MONITORINFO {
            cbSize: std::mem::size_of::<MONITORINFO>() as u32,
            ..Default::default()
        };
        let monitor_rect = if GetMonitorInfoW(hmon, &mut mi).as_bool() {
            (
                mi.rcMonitor.left,
                mi.rcMonitor.top,
                mi.rcMonitor.right - mi.rcMonitor.left,
                mi.rcMonitor.bottom - mi.rcMonitor.top,
            )
        } else {
            (
                rect.left,
                rect.top,
                rect.right - rect.left,
                rect.bottom - rect.top,
            )
        };
        state.found = Some(GameWindowInfo {
            hwnd: hwnd.0 as isize,
            rect: (rect.left, rect.top, rect.right, rect.bottom),
            monitor_rect,
        });
        BOOL(0)
    }

    let mut search = Search {
        targets: process_names,
        found: None,
    };
    unsafe {
        let _ = EnumWindows(Some(enum_proc), LPARAM(&mut search as *mut _ as isize));
    }
    search.found
}

#[cfg(not(windows))]
pub fn find_game_window(_process_names: &[String]) -> Option<GameWindowInfo> {
    None
}

#[cfg(not(windows))]
pub fn get_foreground_process_name() -> Option<String> {
    None
}

/// Native handle of the foreground window as an integer. Compared against handles handed to us by
/// Tauri (`hwnd()`), avoiding an extra Win32 dependency in the main crate.
pub fn foreground_window_handle() -> isize {
    #[cfg(windows)]
    unsafe {
        GetForegroundWindow().0 as isize
    }
    #[cfg(not(windows))]
    {
        0
    }
}

static OWN_WINDOW_HANDLES: AtomicIsize = AtomicIsize::new(0);

/// Registers the main window handle so keyboard triggers can tell QuickRelay's own window apart.
pub fn set_own_window_handle(handle: isize) {
    OWN_WINDOW_HANDLES.store(handle, Ordering::Relaxed);
}

/// True when the foreground window is QuickRelay's own main window.
pub fn is_own_window_foreground() -> bool {
    let own = OWN_WINDOW_HANDLES.load(Ordering::Relaxed);
    own != 0 && foreground_window_handle() == own
}

pub fn is_target_game_foreground(profile: &GameProfile) -> bool {
    let Some(fg) = get_foreground_process_name() else {
        return false;
    };
    profile
        .process_names
        .iter()
        .any(|p| p.eq_ignore_ascii_case(&fg))
}

#[cfg(windows)]
fn make_vk_input(vk: u16, key_up: bool) -> INPUT {
    let scan = unsafe { MapVirtualKeyW(vk as u32, MAPVK_VK_TO_VSC) } as u16;
    let flags = if key_up {
        KEYEVENTF_KEYUP
    } else {
        KEYBD_EVENT_FLAGS(0)
    };
    INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 {
            ki: KEYBDINPUT {
                wVk: VIRTUAL_KEY(vk),
                wScan: scan,
                dwFlags: flags,
                time: 0,
                dwExtraInfo: 0,
            },
        },
    }
}

#[cfg(windows)]
fn send_vk_tap(vk: u16) -> Result<(), String> {
    let inputs = [make_vk_input(vk, false), make_vk_input(vk, true)];
    let sent = unsafe { SendInput(&inputs, std::mem::size_of::<INPUT>() as i32) };
    if sent != inputs.len() as u32 {
        return Err("SendInput failed for virtual key".to_string());
    }
    Ok(())
}

#[cfg(windows)]
fn send_text_and_enter(text: &str) -> Result<(), String> {
    for ch in text.chars() {
        let code = ch as u32;
        if code <= 0xFFFF {
            let vk_and_shift = unsafe { VkKeyScanW(code as u16) };
            let vk = (vk_and_shift & 0xFF) as u16;
            let shift_state = (vk_and_shift >> 8) & 0xFF;

            // Use real virtual-key + hardware scan code for standard keyboard characters
            // (Unreal Engine 3 / Rocket League ignores KEYEVENTF_UNICODE with wVk=0).
            if vk_and_shift != -1 && vk != 0xFF && (shift_state & 0x06) == 0 {
                let needs_shift = (shift_state & 0x01) != 0;
                let mut seq = Vec::with_capacity(4);
                if needs_shift {
                    seq.push(make_vk_input(VK_SHIFT.0, false));
                }
                seq.push(make_vk_input(vk, false));
                seq.push(make_vk_input(vk, true));
                if needs_shift {
                    seq.push(make_vk_input(VK_SHIFT.0, true));
                }
                let sent = unsafe { SendInput(&seq, std::mem::size_of::<INPUT>() as i32) };
                if sent != seq.len() as u32 {
                    return Err("SendInput failed for character".to_string());
                }
                thread::sleep(Duration::from_millis(3));
                continue;
            }
        }

        // Fallback to KEYEVENTF_UNICODE for emojis or non-keyboard characters.
        let mut buf = [0u16; 2];
        let units = ch.encode_utf16(&mut buf);
        let mut seq = Vec::with_capacity(units.len() * 2);
        for &unit in units.iter() {
            seq.push(INPUT {
                r#type: INPUT_KEYBOARD,
                Anonymous: INPUT_0 {
                    ki: KEYBDINPUT {
                        wVk: VIRTUAL_KEY(0),
                        wScan: unit,
                        dwFlags: KEYEVENTF_UNICODE,
                        time: 0,
                        dwExtraInfo: 0,
                    },
                },
            });
            seq.push(INPUT {
                r#type: INPUT_KEYBOARD,
                Anonymous: INPUT_0 {
                    ki: KEYBDINPUT {
                        wVk: VIRTUAL_KEY(0),
                        wScan: unit,
                        dwFlags: KEYEVENTF_UNICODE | KEYEVENTF_KEYUP,
                        time: 0,
                        dwExtraInfo: 0,
                    },
                },
            });
        }
        let sent = unsafe { SendInput(&seq, std::mem::size_of::<INPUT>() as i32) };
        if sent != seq.len() as u32 {
            return Err("SendInput failed for unicode character".to_string());
        }
        thread::sleep(Duration::from_millis(3));
    }

    thread::sleep(Duration::from_millis(25));
    send_vk_tap(VK_RETURN.0)?;
    Ok(())
}

#[cfg(not(windows))]
fn send_vk_tap(_vk: u16) -> Result<(), String> {
    Ok(())
}

#[cfg(not(windows))]
fn send_text_and_enter(_text: &str) -> Result<(), String> {
    Ok(())
}

/// Sends a chat message through standard OS input only if the target game is foreground.
pub fn send_chat_message(
    profile: &GameProfile,
    channel: ChatChannel,
    text: &str,
) -> Result<(), String> {
    if !is_target_game_foreground(profile) {
        return Err("Target game is not the foreground window".to_string());
    }
    let key_name = profile.chat_key_for(channel);
    let vk = vk_from_key_name(key_name)
        .ok_or_else(|| format!("Unsupported chat key binding: {key_name}"))?;

    send_vk_tap(vk)?;
    if profile.chat_open_delay_ms > 0 {
        thread::sleep(Duration::from_millis(profile.chat_open_delay_ms));
    }

    if !is_target_game_foreground(profile) {
        return Err("Target game lost focus before chat text was sent".to_string());
    }

    send_text_and_enter(text)?;
    Ok(())
}

#[cfg(windows)]
#[allow(dead_code)]
fn _keep_vk_imports_used() {
    let _ = (
        VK_BACK, VK_DELETE, VK_DOWN, VK_END, VK_ESCAPE, VK_F1, VK_F2, VK_F3, VK_F4, VK_F5, VK_F6,
        VK_F7, VK_F8, VK_F9, VK_F10, VK_F11, VK_F12, VK_HOME, VK_INSERT, VK_LCONTROL, VK_LEFT,
        VK_LMENU, VK_LSHIFT, VK_NEXT, VK_PRIOR, VK_RIGHT, VK_SPACE, VK_TAB, VK_UP,
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn maps_common_keys_to_virtual_key_codes() {
        assert_eq!(vk_from_key_name("t"), Some(0x54));
        assert_eq!(vk_from_key_name("Y"), Some(0x59));
        assert_eq!(vk_from_key_name("U"), Some(0x55));
        assert_eq!(vk_from_key_name("Enter"), Some(0x0D));
        assert_eq!(vk_from_key_name("F10"), Some(0x79));
        assert_eq!(vk_from_key_name("F13"), Some(0x7C));
        assert_eq!(vk_from_key_name("F24"), Some(0x87));
        assert_eq!(vk_from_key_name("UnknownKey"), None);
    }

    #[test]
    fn builds_unicode_key_down_and_up_pairs() {
        let pairs = build_unicode_key_pairs("gg!");
        assert_eq!(pairs.len(), 6);
        assert_eq!(pairs[0], (b'g' as u16, false));
        assert_eq!(pairs[1], (b'g' as u16, true));
    }
}
