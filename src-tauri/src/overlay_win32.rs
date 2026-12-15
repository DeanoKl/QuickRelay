use crate::models::{ApplicationSettings, KickoffWarningSettings, OverlayWidgetConfig};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;
use std::time::Instant;
use tauri::{AppHandle, Emitter, Manager, WebviewUrl, WebviewWindow, WebviewWindowBuilder};

static IS_SNAPPING: AtomicBool = AtomicBool::new(false);

pub fn apply_click_through(window: &WebviewWindow, click_through: bool) {
    let _ = window.set_ignore_cursor_events(click_through);
    let _ = window.set_focusable(!click_through);
    let _ = window.set_resizable(!click_through);
}

pub fn sync_overlay_windows(
    app: &AppHandle,
    settings: &ApplicationSettings,
    game_foreground: bool,
) {
    let locked = settings.overlays.locked;
    let hide_for_pause = settings.overlays.hide_when_paused && !settings.enabled;
    let hide_for_desktop = settings.overlays.only_show_in_game && !game_foreground;
    let hide_locked_overlays = locked && (hide_for_pause || hide_for_desktop);
    sync_one(
        app,
        "overlay-status",
        "status",
        &settings.overlays.status,
        locked,
        !hide_locked_overlays,
    );
    // Quick Chat Preview stays hidden while locked until a quick-chat direction is pressed.
    sync_one(
        app,
        "overlay-preview",
        "preview",
        &settings.overlays.preview,
        locked,
        !locked,
    );
    sync_one(
        app,
        "overlay-counter",
        "counter",
        &settings.overlays.counter,
        locked,
        !hide_locked_overlays,
    );
    sync_one(
        app,
        "overlay-clock",
        "clock",
        &settings.overlays.clock,
        locked,
        !hide_locked_overlays,
    );
    let _ = app.emit("quickrelay://overlays-updated", &settings.overlays);
}

pub fn set_preview_visible(app: &AppHandle, visible: bool) {
    if let Some(win) = app.get_webview_window("overlay-preview") {
        if visible {
            apply_click_through(&win, true);
            if !win.is_visible().unwrap_or(false) {
                let _ = win.show();
            }
        } else if win.is_visible().unwrap_or(false) {
            let _ = win.hide();
        }
    }
}

#[cfg(windows)]
pub fn is_left_button_down() -> bool {
    use windows::Win32::UI::Input::KeyboardAndMouse::{GetAsyncKeyState, VK_LBUTTON};
    unsafe { (GetAsyncKeyState(VK_LBUTTON.0 as i32) as u16 & 0x8000) != 0 }
}

#[cfg(not(windows))]
pub fn is_left_button_down() -> bool {
    false
}

pub fn monitor_size(app: &AppHandle) -> (f64, f64) {
    app.primary_monitor()
        .ok()
        .flatten()
        .map(|m| {
            let s = m.size();
            (s.width.max(1) as f64, s.height.max(1) as f64)
        })
        .unwrap_or((1920.0, 1080.0))
}

fn monitor_at_point(app: &AppHandle, x: i32, y: i32) -> (f64, f64, f64, f64, f64) {
    if let Ok(monitors) = app.available_monitors() {
        for m in &monitors {
            let p = m.position();
            let s = m.size();
            let mx = p.x;
            let my = p.y;
            let mw = s.width as i32;
            let mh = s.height as i32;
            if x >= mx && x < mx + mw && y >= my && y < my + mh {
                return (mx as f64, my as f64, mw.max(1) as f64, mh.max(1) as f64, m.scale_factor());
            }
        }
    }
    if let Ok(Some(m)) = app.primary_monitor() {
        let p = m.position();
        let s = m.size();
        return (
            p.x as f64,
            p.y as f64,
            s.width.max(1) as f64,
            s.height.max(1) as f64,
            m.scale_factor(),
        );
    }
    (0.0, 0.0, 1920.0, 1080.0, 1.0)
}

fn virtual_bounds(app: &AppHandle) -> (f64, f64, f64, f64) {
    if let Ok(monitors) = app.available_monitors() {
        if !monitors.is_empty() {
            let mut min_x = f64::MAX;
            let mut min_y = f64::MAX;
            let mut max_x = f64::MIN;
            let mut max_y = f64::MIN;
            for m in monitors {
                let p = m.position();
                let s = m.size();
                min_x = min_x.min(p.x as f64);
                min_y = min_y.min(p.y as f64);
                max_x = max_x.max(p.x as f64 + s.width as f64);
                max_y = max_y.max(p.y as f64 + s.height as f64);
            }
            return (min_x, min_y, max_x, max_y);
        }
    }
    let (w, h) = monitor_size(app);
    (0.0, 0.0, w, h)
}

fn widget_cfg<'a>(settings: &'a ApplicationSettings, label: &str) -> Option<&'a OverlayWidgetConfig> {
    match label {
        "overlay-status" => Some(&settings.overlays.status),
        "overlay-preview" => Some(&settings.overlays.preview),
        "overlay-counter" => Some(&settings.overlays.counter),
        "overlay-clock" => Some(&settings.overlays.clock),
        _ => None,
    }
}

pub fn update_overlay_position_from_physical(
    app: &AppHandle,
    label: &str,
    phys_x: i32,
    phys_y: i32,
    settings: &mut ApplicationSettings,
    snap_now: bool,
) -> bool {
    if settings.overlays.locked || IS_SNAPPING.load(Ordering::Relaxed) {
        return false;
    }

    let (prim_w, prim_h) = monitor_size(app);
    let (mon_x, mon_y, mon_w, mon_h, scale) = monitor_at_point(app, phys_x, phys_y);
    let (vmin_x, vmin_y, vmax_x, vmax_y) = virtual_bounds(app);
    let (log_w, log_h) = widget_cfg(settings, label)
        .map(|c| (c.width, c.height))
        .unwrap_or((260.0, 80.0));
    let win_w = log_w * scale;
    let win_h = log_h * scale;

    let mut snapped_x = phys_x as f64;
    let mut snapped_y = phys_y as f64;

    if snap_now {
        let snap_dist = 16.0 * scale;

        // 1. Snap to the current monitor's edges.
        if (snapped_x - mon_x).abs() <= snap_dist {
            snapped_x = mon_x;
        } else if ((mon_x + mon_w - win_w) - snapped_x).abs() <= snap_dist {
            snapped_x = (mon_x + mon_w - win_w).max(mon_x);
        }
        if (snapped_y - mon_y).abs() <= snap_dist {
            snapped_y = mon_y;
        } else if ((mon_y + mon_h - win_h) - snapped_y).abs() <= snap_dist {
            snapped_y = (mon_y + mon_h - win_h).max(mon_y);
        }

        // 2. Snap to other enabled overlay windows (edges & alignments).
        for other_label in ["overlay-status", "overlay-preview", "overlay-counter", "overlay-clock"] {
            if other_label == label {
                continue;
            }
            let Some(other) = widget_cfg(settings, other_label) else {
                continue;
            };
            if !other.enabled {
                continue;
            }
            let ox = other.x * prim_w;
            let oy = other.y * prim_h;
            let (_, _, _, _, o_scale) = monitor_at_point(app, ox.round() as i32, oy.round() as i32);
            let ow = other.width * o_scale;
            let oh = other.height * o_scale;
            let gap = 8.0 * scale;

            for tx in [ox, ox + ow + gap, ox - win_w - gap, ox + ow - win_w] {
                if (snapped_x - tx).abs() <= snap_dist {
                    snapped_x = tx;
                    break;
                }
            }
            for ty in [oy, oy + oh + gap, oy - win_h - gap, oy + oh - win_h] {
                if (snapped_y - ty).abs() <= snap_dist {
                    snapped_y = ty;
                    break;
                }
            }
        }
    }

    snapped_x = snapped_x.clamp(vmin_x, (vmax_x - win_w).max(vmin_x));
    snapped_y = snapped_y.clamp(vmin_y, (vmax_y - win_h).max(vmin_y));

    if snap_now {
        let sx_i = snapped_x.round() as i32;
        let sy_i = snapped_y.round() as i32;
        if sx_i != phys_x || sy_i != phys_y {
            if let Some(win) = app.get_webview_window(label) {
                IS_SNAPPING.store(true, Ordering::Relaxed);
                let _ = win.set_position(tauri::PhysicalPosition::new(sx_i, sy_i));
                IS_SNAPPING.store(false, Ordering::Relaxed);
            }
        }
    }

    let norm_x = snapped_x / prim_w;
    let norm_y = snapped_y / prim_h;

    match label {
        "overlay-status" => {
            settings.overlays.status.x = norm_x;
            settings.overlays.status.y = norm_y;
            true
        }
        "overlay-preview" => {
            settings.overlays.preview.x = norm_x;
            settings.overlays.preview.y = norm_y;
            true
        }
        "overlay-counter" => {
            settings.overlays.counter.x = norm_x;
            settings.overlays.counter.y = norm_y;
            true
        }
        "overlay-clock" => {
            settings.overlays.clock.x = norm_x;
            settings.overlays.clock.y = norm_y;
            true
        }
        _ => false,
    }
}

fn sync_one(
    app: &AppHandle,
    label: &str,
    kind: &str,
    cfg: &OverlayWidgetConfig,
    locked: bool,
    show_now: bool,
) {
    if !cfg.enabled {
        if let Some(win) = app.get_webview_window(label) {
            if win.is_visible().unwrap_or(false) {
                let _ = win.hide();
            }
        }
        return;
    }

    let (mon_w, mon_h) = monitor_size(app);
    let (vmin_x, vmin_y, vmax_x, vmax_y) = virtual_bounds(app);
    let pos_x = (cfg.x * mon_w).clamp(vmin_x, (vmax_x - 40.0).max(vmin_x)).round() as i32;
    let pos_y = (cfg.y * mon_h).clamp(vmin_y, (vmax_y - 40.0).max(vmin_y)).round() as i32;

    if let Some(win) = app.get_webview_window(label) {
        let _ = win.set_size(tauri::LogicalSize::new(cfg.width, cfg.height));
        let dragging = !locked && is_left_button_down();
        if !dragging {
            let needs_move = win
                .outer_position()
                .map(|p| (p.x - pos_x).abs() > 1 || (p.y - pos_y).abs() > 1)
                .unwrap_or(true);
            if needs_move {
                IS_SNAPPING.store(true, Ordering::Relaxed);
                let _ = win.set_position(tauri::PhysicalPosition::new(pos_x, pos_y));
                IS_SNAPPING.store(false, Ordering::Relaxed);
            }
        }
        apply_click_through(&win, locked);
        let currently_visible = win.is_visible().unwrap_or(false);
        if show_now && !currently_visible {
            let _ = win.show();
        } else if !show_now && currently_visible {
            let _ = win.hide();
        }
        return;
    }

    let url = WebviewUrl::App(format!("index.html?overlay={kind}").into());
    if let Ok(win) = WebviewWindowBuilder::new(app, label, url)
        .title(format!("QuickRelay {kind}"))
        .inner_size(cfg.width, cfg.height)
        .decorations(false)
        .transparent(true)
        .shadow(false)
        .always_on_top(true)
        .skip_taskbar(true)
        .visible(show_now)
        .resizable(!locked)
        .build()
    {
        let _ = win.set_position(tauri::PhysicalPosition::new(pos_x, pos_y));
        apply_click_through(&win, locked);
    }
}

#[derive(Debug, Clone, serde::Serialize)]
pub struct KickoffAlertPayload {
    pub active: bool,
    pub duration_ms: u64,
    pub remaining_ms: u64,
    pub beat_hz: f32,
    pub intensity: f32,
    pub thickness: f32,
    pub start_color: String,
    pub mid_color: String,
    pub end_color: String,
}

impl Default for KickoffAlertPayload {
    fn default() -> Self {
        let kw = KickoffWarningSettings::default();
        Self {
            active: false,
            duration_ms: kw.vignette_duration_ms,
            remaining_ms: 0,
            beat_hz: kw.vignette_beat_hz,
            intensity: kw.vignette_intensity,
            thickness: kw.vignette_thickness,
            start_color: kw.vignette_start_color,
            mid_color: kw.vignette_mid_color,
            end_color: kw.vignette_end_color,
        }
    }
}

struct StoredAlert {
    payload: KickoffAlertPayload,
    started_at: Option<Instant>,
}

static KICKOFF_ALERT: Mutex<Option<StoredAlert>> = Mutex::new(None);

pub fn current_kickoff_alert() -> KickoffAlertPayload {
    let Ok(guard) = KICKOFF_ALERT.lock() else {
        return KickoffAlertPayload::default();
    };
    let Some(stored) = guard.as_ref() else {
        return KickoffAlertPayload::default();
    };
    if !stored.payload.active {
        return stored.payload.clone();
    }
    let elapsed = stored
        .started_at
        .map(|t| t.elapsed().as_millis() as u64)
        .unwrap_or(stored.payload.duration_ms);
    if elapsed >= stored.payload.duration_ms {
        return KickoffAlertPayload {
            active: false,
            remaining_ms: 0,
            ..stored.payload.clone()
        };
    }
    KickoffAlertPayload {
        remaining_ms: stored.payload.duration_ms - elapsed,
        ..stored.payload.clone()
    }
}

/// Shows a click-through, border-vignette window spanning `monitor_rect` in physical pixels,
/// stores the alert state (for newly-mounted WebView2), and emits `quickrelay://kickoff-alert`.
pub fn trigger_kickoff_vignette(
    app: &AppHandle,
    monitor_rect: (i32, i32, i32, i32),
    kw: &KickoffWarningSettings,
) {
    let mut clamped = kw.clone();
    clamped.clamp();
    let payload = KickoffAlertPayload {
        active: true,
        duration_ms: clamped.vignette_duration_ms,
        remaining_ms: clamped.vignette_duration_ms,
        beat_hz: clamped.vignette_beat_hz,
        intensity: clamped.vignette_intensity,
        thickness: clamped.vignette_thickness,
        start_color: clamped.vignette_start_color,
        mid_color: clamped.vignette_mid_color,
        end_color: clamped.vignette_end_color,
    };
    if let Ok(mut guard) = KICKOFF_ALERT.lock() {
        *guard = Some(StoredAlert {
            payload: payload.clone(),
            started_at: Some(Instant::now()),
        });
    }
    show_kickoff_vignette(app, monitor_rect);
    let _ = app.emit("quickrelay://kickoff-alert", &payload);
}

pub fn clear_kickoff_vignette(app: &AppHandle) {
    if let Ok(mut guard) = KICKOFF_ALERT.lock() {
        *guard = None;
    }
    hide_kickoff_vignette(app);
    let _ = app.emit("quickrelay://kickoff-alert", KickoffAlertPayload::default());
}

/// Shows a click-through, border-vignette window spanning the monitor `(x, y, w, h)` in physical pixels.
pub fn show_kickoff_vignette(app: &AppHandle, monitor_rect: (i32, i32, i32, i32)) {
    let (mx, my, mw, mh) = monitor_rect;
    if mw <= 0 || mh <= 0 {
        return;
    }
    let label = "overlay-vignette";
    if let Some(win) = app.get_webview_window(label) {
        let _ = win.set_position(tauri::PhysicalPosition::new(mx, my));
        let _ = win.set_size(tauri::PhysicalSize::new(mw as u32, mh as u32));
        apply_click_through(&win, true);
        if !win.is_visible().unwrap_or(false) {
            let _ = win.show();
        }
        return;
    }
    let url = WebviewUrl::App("index.html?overlay=vignette".into());
    if let Ok(win) = WebviewWindowBuilder::new(app, label, url)
        .title("QuickRelay Kickoff Vignette")
        .inner_size(800.0, 600.0)
        .decorations(false)
        .transparent(true)
        .shadow(false)
        .always_on_top(true)
        .skip_taskbar(true)
        .visible(false)
        .resizable(false)
        .build()
    {
        let _ = win.set_position(tauri::PhysicalPosition::new(mx, my));
        let _ = win.set_size(tauri::PhysicalSize::new(mw as u32, mh as u32));
        apply_click_through(&win, true);
        let _ = win.show();
    }
}

pub fn hide_kickoff_vignette(app: &AppHandle) {
    if let Some(win) = app.get_webview_window("overlay-vignette") {
        if win.is_visible().unwrap_or(false) {
            let _ = win.hide();
        }
    }
}
