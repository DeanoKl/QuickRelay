//! Drag-a-box selection for the scoreboard region, in the style of a screenshot tool.
//!
//! Opening the picker covers the screen with a click-through-to-nothing dimmed window. The window
//! only covers the gaps: it follows the pointer between the press and the release, so the box is
//! never painted by the picker itself. When the button comes up, the four strips are removed
//! before the region under the box is captured, which keeps the dimming out of the saved preview.
//!
//! Everything here reads the pointer and the screen only; no game process is involved.

use crate::models::ApplicationSettings;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;
use tauri::{AppHandle, WebviewUrl, WebviewWindowBuilder};

/// Set while the picker window exists, so a second click on "Select region" is a no-op.
static PICKING: AtomicBool = AtomicBool::new(false);

/// A box on screen, in physical pixels as `(x, y, width, height)`.
pub type BoxRect = (i32, i32, u32, u32);

/// How a selection ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Picked {
    /// The user dragged a box.
    Box(BoxRect),
    /// The user pressed Escape or right-clicked.
    Cancelled,
}

/// A finished selection, waited on by the command that opened the picker.
static RESULT: Mutex<Option<Picked>> = Mutex::new(None);

pub const PICKER_LABEL: &str = "region-picker";
pub const PICKER_URL: &str = "index.html?overlay=picker";

/// True when `label` is the picker, so pointer events there never reach the overlay snapping code.
pub fn is_picker(label: &str) -> bool {
    label == PICKER_LABEL
}

/// True while a selection is open, so the input thread can stay idle instead of playing quick chats.
pub fn is_picking() -> bool {
    PICKING.load(Ordering::SeqCst)
}

/// Runs one selection and blocks until the user finishes or presses Escape.
///
/// Returns the picked region in physical pixels, clamped to sane bounds and never smaller than a
/// clock glyph, so a stray click cannot leave the reader pointed at two pixels.
pub fn pick_region(app: &AppHandle) -> Result<(i32, i32, i32, i32), String> {
    if PICKING
        .compare_exchange(false, true, Ordering::SeqCst, Ordering::SeqCst)
        .is_err()
    {
        return Err("A region selection is already open".to_string());
    }
    if let Ok(mut slot) = RESULT.lock() {
        *slot = None;
    }

    let (vx, vy, vw, vh) = virtual_screen_rect(app);
    let window = WebviewWindowBuilder::new(app, PICKER_LABEL, WebviewUrl::App(PICKER_URL.into()))
        .title("Select the scoreboard region")
        .inner_size(800.0, 600.0)
        .position(0.0, 0.0)
        .decorations(false)
        .transparent(true)
        .shadow(false)
        .always_on_top(true)
        .skip_taskbar(true)
        .resizable(false)
        .visible(false)
        .build()
        .map_err(|e| format!("Could not open the selection window: {e}"))?;

    // Same rule as the guide layer: position is physical, size has to be given in logical pixels or
    // it gets multiplied by the DPI factor again. A slightly over-sized picker is harmless.
    let scale = crate::overlay_win32::scale_at_point(app, vx.saturating_add((vw / 2) as i32), vy.saturating_add((vh / 2) as i32));
    let _ = window.set_position(tauri::PhysicalPosition::new(vx, vy));
    let _ = window.set_size(tauri::LogicalSize::new(
        (vw as f64 / scale).round(),
        (vh as f64 / scale).round(),
    ));
    let _ = window.set_position(tauri::PhysicalPosition::new(vx, vy));
    let _ = window.set_focus();
    let _ = window.show();

    // Hide the pointer for the duration: the selector draws its own crosshair, and a pointer
    // arrow hopping around on top of the game just gets in the way of lining the box up.
    let restore = hide_pointer();

    // Wait for the pointer to come up: the window that opened the picker may still have the button
    // held, and both windows cover the same screen.
    let mut waited = 0u32;
    while left_button_down() && waited < 3000 {
        std::thread::sleep(std::time::Duration::from_millis(16));
        waited += 16;
    }

    let picked = wait_for_selection();
    let _ = window.hide();
    let _ = window.destroy();
    if let Some(steps) = restore {
        show_pointer(steps);
    }
    PICKING.store(false, Ordering::SeqCst);

    match picked {
        Ok(Picked::Box((x, y, w, h))) => Ok((x, y, w.max(24) as i32, h.max(12) as i32)),
        Ok(Picked::Cancelled) => Err("Selection cancelled".to_string()),
        Err(_) => Err("Selection timed out".to_string()),
    }
}

/// Blocks until the picker reports a result. Bounded so a closed window cannot hang the app.
fn wait_for_selection() -> Result<Picked, &'static str> {
    for _ in 0..(120 * 60) {
        if let Ok(Some(picked)) = RESULT.lock().map(|slot| *slot) {
            return Ok(picked);
        }
        std::thread::sleep(std::time::Duration::from_millis(16));
    }
    Err("Selection timed out")
}

/// Called by the picker window with the box the user dragged (in window-local logical pixels),
/// or `None` to cancel. Converts to physical virtual-screen pixels using the window's origin and DPI scale.
pub fn submit_selection_from_window(
    window: &tauri::WebviewWindow,
    box_: Option<(i32, i32, u32, u32)>,
) {
    let converted = box_.map(|(x, y, w, h)| {
        let scale = window.scale_factor().unwrap_or(1.0);
        let origin = window.outer_position().map(|p| (p.x, p.y)).unwrap_or((0, 0));
        let px = origin.0 + (x as f64 * scale).round() as i32;
        let py = origin.1 + (y as f64 * scale).round() as i32;
        let pw = (w as f64 * scale).round().max(1.0) as u32;
        let ph = (h as f64 * scale).round().max(1.0) as u32;
        (px, py, pw, ph)
    });
    submit_selection(converted);
}

#[cfg(windows)]
pub fn virtual_screen_rect(app: &AppHandle) -> (i32, i32, u32, u32) {
    use windows::Win32::UI::WindowsAndMessaging::{
        GetSystemMetrics, SM_CXVIRTUALSCREEN, SM_CYVIRTUALSCREEN, SM_XVIRTUALSCREEN,
        SM_YVIRTUALSCREEN,
    };
    let (vx, vy, vw, vh) = unsafe {
        (
            GetSystemMetrics(SM_XVIRTUALSCREEN),
            GetSystemMetrics(SM_YVIRTUALSCREEN),
            GetSystemMetrics(SM_CXVIRTUALSCREEN),
            GetSystemMetrics(SM_CYVIRTUALSCREEN),
        )
    };
    if vw > 0 && vh > 0 {
        (vx, vy, vw as u32, vh as u32)
    } else {
        let (mw, mh) = crate::overlay_win32::monitor_size(app);
        (0, 0, mw as u32, mh as u32)
    }
}

#[cfg(not(windows))]
fn virtual_screen_rect(app: &AppHandle) -> (i32, i32, u32, u32) {
    let (mw, mh) = crate::overlay_win32::monitor_size(app);
    (0, 0, mw as u32, mh as u32)
}

/// Called by the picker window with the box the user dragged, or `None` to cancel.
pub fn submit_selection(box_: Option<BoxRect>) {
    let picked = box_.map_or(Picked::Cancelled, Picked::Box);
    if let Ok(mut slot) = RESULT.lock() {
        *slot = Some(picked);
    }
}

/// Stores the picked region in the settings as enabled, so one gesture is all it takes.
pub fn apply_to_settings(settings: &mut ApplicationSettings, region: (i32, i32, i32, i32)) {
    settings.scoreboard.x = region.0;
    settings.scoreboard.y = region.1;
    settings.scoreboard.width = region.2;
    settings.scoreboard.height = region.3;
    settings.scoreboard.enabled = true;
}

/// True while the left mouse button is held, used to ignore the click that opened the picker.
#[cfg(windows)]
fn left_button_down() -> bool {
    use windows::Win32::UI::Input::KeyboardAndMouse::{GetAsyncKeyState, VK_LBUTTON};
    unsafe { (GetAsyncKeyState(VK_LBUTTON.0 as i32) as u16 & 0x8000) != 0 }
}

#[cfg(not(windows))]
fn left_button_down() -> bool {
    false
}

/// Hides the pointer while the selector is open, returning how many steps to undo.
///
/// `ShowCursor` counts calls rather than setting a flag, so leaving without undoing exactly these
/// steps is what makes a pointer vanish for good.
#[cfg(windows)]
fn hide_pointer() -> Option<i32> {
    use windows::Win32::UI::WindowsAndMessaging::ShowCursor;
    let before = unsafe { ShowCursor(false) };
    if before < 0 {
        // Already hidden by something else: undo our call and leave it as we found it.
        unsafe { ShowCursor(true) };
        None
    } else {
        Some(before + 1)
    }
}

#[cfg(windows)]
fn show_pointer(steps: i32) {
    use windows::Win32::UI::WindowsAndMessaging::ShowCursor;
    for _ in 0..steps {
        unsafe { ShowCursor(true) };
    }
}

#[cfg(not(windows))]
fn hide_pointer() -> Option<i32> {
    None
}

#[cfg(not(windows))]
fn show_pointer(_steps: i32) {}

