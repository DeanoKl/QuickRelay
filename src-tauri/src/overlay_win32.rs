use crate::models::{ApplicationSettings, OverlayWidgetConfig};
use std::sync::atomic::{AtomicBool, Ordering};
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
) -> bool {
    if settings.overlays.locked || IS_SNAPPING.load(Ordering::Relaxed) {
        return false;
    }

    let (mon_w, mon_h) = monitor_size(app);
    let (win_w, win_h) = widget_cfg(settings, label)
        .map(|c| (c.width, c.height))
        .unwrap_or((260.0, 80.0));

    let mut snapped_x = phys_x as f64;
    let mut snapped_y = phys_y as f64;
    let snap_dist = 16.0;

    // 1. Snap to screen edges.
    if snapped_x.abs() <= snap_dist {
        snapped_x = 0.0;
    } else if ((mon_w - win_w) - snapped_x).abs() <= snap_dist {
        snapped_x = (mon_w - win_w).max(0.0);
    }
    if snapped_y.abs() <= snap_dist {
        snapped_y = 0.0;
    } else if ((mon_h - win_h) - snapped_y).abs() <= snap_dist {
        snapped_y = (mon_h - win_h).max(0.0);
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
        let ox = other.x * mon_w;
        let oy = other.y * mon_h;
        let ow = other.width;
        let oh = other.height;

        for tx in [ox, ox + ow + 8.0, ox - win_w - 8.0, ox + ow - win_w] {
            if (snapped_x - tx).abs() <= snap_dist {
                snapped_x = tx.max(0.0);
                break;
            }
        }
        for ty in [oy, oy + oh + 8.0, oy - win_h - 8.0, oy + oh - win_h] {
            if (snapped_y - ty).abs() <= snap_dist {
                snapped_y = ty.max(0.0);
                break;
            }
        }
    }

    let sx_i = snapped_x.round() as i32;
    let sy_i = snapped_y.round() as i32;
    if sx_i != phys_x || sy_i != phys_y {
        if let Some(win) = app.get_webview_window(label) {
            IS_SNAPPING.store(true, Ordering::Relaxed);
            let _ = win.set_position(tauri::PhysicalPosition::new(sx_i, sy_i));
            IS_SNAPPING.store(false, Ordering::Relaxed);
        }
    }

    let norm_x = (snapped_x / mon_w).clamp(0.0, 0.96);
    let norm_y = (snapped_y / mon_h).clamp(0.0, 0.96);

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
    let pos_x = (cfg.x.clamp(0.0, 0.96) * mon_w).round();
    let pos_y = (cfg.y.clamp(0.0, 0.96) * mon_h).round();

    if let Some(win) = app.get_webview_window(label) {
        let _ = win.set_size(tauri::LogicalSize::new(cfg.width, cfg.height));
        let _ = win.set_position(tauri::PhysicalPosition::new(pos_x as i32, pos_y as i32));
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
        let _ = win.set_position(tauri::PhysicalPosition::new(pos_x as i32, pos_y as i32));
        apply_click_through(&win, locked);
    }
}
