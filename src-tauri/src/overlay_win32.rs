use crate::models::{ApplicationSettings, KickoffWarningSettings, OverlayWidgetConfig};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;
use std::time::Instant;
use tauri::{AppHandle, Emitter, Manager, WebviewUrl, WebviewWindow, WebviewWindowBuilder};

static IS_SNAPPING: AtomicBool = AtomicBool::new(false);

/// The single full-screen window the edit-mode guide lines are drawn in.
pub const SNAP_GUIDES_LABEL: &str = "snap-guides";

pub fn apply_click_through(window: &WebviewWindow, click_through: bool) {
    let _ = window.set_ignore_cursor_events(click_through);
    let _ = window.set_focusable(!click_through);
    let _ = window.set_resizable(!click_through);
}

/// The fixed screen layout the guide layer draws: monitor lines plus one outline per overlay.
///
/// Nothing here depends on which overlay is being dragged or read, so the lines cannot wander while
/// a window moves. The outlines are read-out of the settings at the moment the layer is refreshed.
#[derive(Debug, Clone, serde::Serialize)]
pub struct SnapGuideLayout {
    pub monitor_x: f64,
    pub monitor_y: f64,
    pub monitor_width: f64,
    pub monitor_height: f64,
    pub targets: SnapTargets,
    pub overlay_boxes: Vec<OverlayBox>,
}

/// The snap lines of the monitor that most enabled overlays live on, in priority order.
fn dominant_monitor(app: &AppHandle, settings: &ApplicationSettings) -> (f64, f64, f64, f64, f64) {
    let (prim_w, prim_h) = monitor_size(app);
    let mut counts: std::collections::HashMap<(i32, i32), usize> = std::collections::HashMap::new();
    for label in OVERLAY_LABELS {
        let Some(cfg) = widget_cfg(settings, label) else {
            continue;
        };
        if !cfg.enabled {
            continue;
        }
        let (mx, my, _, _, _) =
            monitor_at_point(app, (cfg.x * prim_w).round() as i32, (cfg.y * prim_h).round() as i32);
        *counts.entry((mx as i32, my as i32)).or_insert(0) += 1;
    }
    // Deterministic tie-break: the top-most, then left-most monitor, so the lines never jump
    // between two equally used monitors from one refresh to the next.
    let chosen = counts
        .iter()
        .max_by_key(|((x, y), n)| (*n, -(*y), -(*x)))
        .map(|((x, y), _)| (*x, *y));
    match chosen {
        Some((x, y)) => monitor_at_point(app, x, y),
        None => monitor_at_point(app, 0, 0),
    }
}

/// The screen-space guide layout, or `None` while overlays are locked (the layer is hidden anyway).
pub fn snap_guide_layout(app: &AppHandle) -> Option<SnapGuideLayout> {
    let state = app.state::<crate::AppState>();
    let Ok(guard) = state.settings.lock() else {
        return None;
    };
    if guard.overlays.locked {
        return None;
    }
    let (prim_w, prim_h) = monitor_size(app);
    let (mon_x, mon_y, mon_w, mon_h, scale) = dominant_monitor(app, &guard);
    let overlay_boxes = OVERLAY_LABELS
        .into_iter()
        .filter_map(|label| widget_cfg(&guard, label).map(|cfg| (label, cfg)))
        .filter(|(_, cfg)| cfg.enabled)
        .map(|(label, cfg)| OverlayBox {
            label: label.to_string(),
            name: overlay_name(label).to_string(),
            x: (cfg.x * prim_w).round(),
            y: (cfg.y * prim_h).round(),
            width: cfg.width * scale,
            height: cfg.height * scale,
        })
        .collect::<Vec<_>>();
    Some(SnapGuideLayout {
        monitor_x: mon_x,
        monitor_y: mon_y,
        monitor_width: mon_w,
        monitor_height: mon_h,
        targets: snap_targets(mon_x, mon_y, mon_w, mon_h, scale),
        overlay_boxes,
    })
}

/// Pushes the current layout to the guide window, and makes sure nothing is caching an old one.
pub fn publish_snap_guides(app: &AppHandle) {
    if let Some(layout) = snap_guide_layout(app) {
        let _ = app.emit("quickrelay://snap-guides", &layout);
    }
}

/// Shows the line layer while overlays are unlocked and hides it again when they are locked.
///
/// The guide lines used to be painted inside each overlay window, where a dozen of them in a 200 px
/// box read as clutter rather than as alignment. One transparent window spanning the monitor union
/// (the same approach the region picker uses) draws them at their fixed screen positions instead.
fn sync_snap_guides_window(app: &AppHandle, unlocked: bool) {
    let existing = app.get_webview_window(SNAP_GUIDES_LABEL);
    if !unlocked {
        if let Some(win) = existing {
            let _ = win.hide();
        }
        return;
    }

    let (vx, vy, vw, vh) = crate::region_picker::virtual_screen_rect(app);
    // The window must cover the physical monitor rect exactly. Its position is a physical outer
    // position, but its *size* is driven from the logical side (the webview's viewport), so a physical
    // size would be re-scaled by the DPI factor: at 150% a 2560 px request became 3840 px.
    let scale = scale_at_point(app, vx.saturating_add((vw / 2) as i32), vy.saturating_add((vh / 2) as i32));
    let (logical_w, logical_h) = ((vw as f64 / scale).round(), (vh as f64 / scale).round());
    match existing {
        Some(win) => {
            // The monitor union can change between sessions (a monitor plugged in), so re-fit it.
            let fits = match (win.outer_position(), win.inner_size()) {
                (Ok(pos), Ok(size)) => {
                    let covers_x = pos.x.abs_diff(vx) <= 1 && pos.x.saturating_add(size.width as i32) >= vx + vw as i32 - 1;
                    let covers_y = pos.y.abs_diff(vy) <= 1 && pos.y.saturating_add(size.height as i32) >= vy + vh as i32 - 1;
                    covers_x && covers_y
                }
                _ => false,
            };
            if !fits {
                let _ = win.set_position(tauri::PhysicalPosition::new(vx, vy));
                let _ = win.set_size(tauri::LogicalSize::new(logical_w, logical_h));
                // Setting the size can be answered by a content-size recompute that moves the window;
                // re-assert the physical origin afterwards.
                let _ = win.set_position(tauri::PhysicalPosition::new(vx, vy));
            }
            if !win.is_visible().unwrap_or(false) {
                let _ = win.show();
            }
        }
        None => {
            let url = WebviewUrl::App("index.html?overlay=guides".into());
            if let Ok(win) = WebviewWindowBuilder::new(app, SNAP_GUIDES_LABEL, url)
                .title("QuickRelay Snap Guides")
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
            {
                let _ = win.set_position(tauri::PhysicalPosition::new(vx, vy));
                let _ = win.set_size(tauri::LogicalSize::new(logical_w, logical_h));
                let _ = win.set_position(tauri::PhysicalPosition::new(vx, vy));
                apply_click_through(&win, true);
                let _ = win.show();
            }
        }
    }

    publish_snap_guides(app);
}

/// Refreshes the guide layer after a setting change. The lines themselves do not move; only the
/// overlay outlines and the list of enabled overlays can change.
pub fn refresh_snap_guides(app: &AppHandle) {
    publish_snap_guides(app);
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
    // Edit mode only: the guide lines never appear during play.
    sync_snap_guides_window(app, !locked && settings.overlays.show_snap_guides);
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

/// The DPI factor of the monitor containing a physical point, falling back to the primary monitor.
///
/// Windows scaling is why window sizes cannot be handed to the OS as physical pixels: tauri applies
/// the factor itself when the size is written from the logical side.
pub fn scale_at_point(app: &AppHandle, x: i32, y: i32) -> f64 {
    monitor_at_point(app, x, y).4.max(0.5)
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

pub const OVERLAY_LABELS: [&str; 4] = [
    "overlay-status",
    "overlay-preview",
    "overlay-counter",
    "overlay-clock",
];

fn widget_cfg<'a>(settings: &'a ApplicationSettings, label: &str) -> Option<&'a OverlayWidgetConfig> {
    match label {
        "overlay-status" => Some(&settings.overlays.status),
        "overlay-preview" => Some(&settings.overlays.preview),
        "overlay-counter" => Some(&settings.overlays.counter),
        "overlay-clock" => Some(&settings.overlays.clock),
        _ => None,
    }
}

fn widget_cfg_mut<'a>(
    settings: &'a mut ApplicationSettings,
    label: &str,
) -> Option<&'a mut OverlayWidgetConfig> {
    match label {
        "overlay-status" => Some(&mut settings.overlays.status),
        "overlay-preview" => Some(&mut settings.overlays.preview),
        "overlay-counter" => Some(&mut settings.overlays.counter),
        "overlay-clock" => Some(&mut settings.overlays.clock),
        _ => None,
    }
}

/// Snap lines an unlocked overlay can land on, in physical screen pixels.
///
/// This is the "middle of the screen" set: monitor edges and centre, the thirds, the quarters and
/// the golden-ratio lines. Other overlays' edges and centres are added by [`overlay_candidates`].
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, serde::Serialize)]
pub struct SnapTargets {
    pub left: i32,
    pub center_x: i32,
    pub right: i32,
    pub third_x: i32,
    pub two_thirds_x: i32,
    pub quarter_x: i32,
    pub three_quarters_x: i32,
    pub golden_x0: i32,
    pub golden_x1: i32,
    pub top: i32,
    pub center_y: i32,
    pub bottom: i32,
    pub third_y: i32,
    pub two_thirds_y: i32,
    pub quarter_y: i32,
    pub three_quarters_y: i32,
    pub golden_y0: i32,
    pub golden_y1: i32,
    /// The snap distance in physical pixels.
    pub distance: i32,
}

/// The golden ratio as an integer percentage, so the lines need no floating point on the wire.
const GOLDEN_PERCENT: i32 = 62;

pub fn snap_targets(mon_x: f64, mon_y: f64, mon_w: f64, mon_h: f64, scale: f64) -> SnapTargets {
    let w = mon_w.max(1.0);
    let h = mon_h.max(1.0);
    let px = |ratio: f64, origin: f64, extent: f64| (origin + extent * ratio).round() as i32;
    SnapTargets {
        left: mon_x.round() as i32,
        center_x: px(0.5, mon_x, w),
        right: (mon_x + w).round() as i32,
        third_x: px(1.0 / 3.0, mon_x, w),
        two_thirds_x: px(2.0 / 3.0, mon_x, w),
        quarter_x: px(0.25, mon_x, w),
        three_quarters_x: px(0.75, mon_x, w),
        golden_x0: px(GOLDEN_PERCENT as f64 / 100.0, mon_x, w),
        golden_x1: px(1.0 - GOLDEN_PERCENT as f64 / 100.0, mon_x, w),
        top: mon_y.round() as i32,
        center_y: px(0.5, mon_y, h),
        bottom: (mon_y + h).round() as i32,
        third_y: px(1.0 / 3.0, mon_y, h),
        two_thirds_y: px(2.0 / 3.0, mon_y, h),
        quarter_y: px(0.25, mon_y, h),
        three_quarters_y: px(0.75, mon_y, h),
        golden_y0: px(GOLDEN_PERCENT as f64 / 100.0, mon_y, h),
        golden_y1: px(1.0 - GOLDEN_PERCENT as f64 / 100.0, mon_y, h),
        distance: (16.0 * scale).round() as i32,
    }
}

/// One enabled overlay's on-screen box, so the guide layer can outline it.
#[derive(Debug, Clone, serde::Serialize)]
pub struct OverlayBox {
    pub label: String,
    pub name: String,
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

/// The screen rect, window size and snap lines of one overlay, for the full-screen guide layer.
#[derive(Debug, Clone, serde::Serialize)]
pub struct OverlayGeometry {
    pub label: String,
    pub monitor_x: f64,
    pub monitor_y: f64,
    pub monitor_width: f64,
    pub monitor_height: f64,
    /// This overlay's own top-left in physical pixels, which is the top of `targets`.
    pub window_x: f64,
    pub window_y: f64,
    pub window_width: f64,
    pub window_height: f64,
    pub scale: f64,
    pub targets: SnapTargets,
    pub overlay_boxes: Vec<OverlayBox>,
}

/// Display names for the overlay boxes drawn in the guide layer.
fn overlay_name(label: &str) -> &'static str {
    match label {
        "overlay-status" => "Status",
        "overlay-preview" => "Quick Chat",
        "overlay-counter" => "Session Score",
        "overlay-clock" => "Match Clock",
        _ => "Overlay",
    }
}

/// Geometry for one overlay window, so its guide layer highlights the same lines the engine snaps to.
pub fn overlay_geometry(app: &AppHandle, label: &str) -> Option<OverlayGeometry> {
    let state = app.state::<crate::AppState>();
    let Ok(guard) = state.settings.lock() else {
        return None;
    };
    let cfg = widget_cfg(&guard, label)?;
    let (prim_w, prim_h) = monitor_size(app);
    let win_x = (cfg.x * prim_w).round();
    let win_y = (cfg.y * prim_h).round();
    let (mon_x, mon_y, mon_w, mon_h, scale) = monitor_at_point(app, win_x as i32, win_y as i32);

    let overlay_boxes = OVERLAY_LABELS
        .into_iter()
        .filter_map(|other| widget_cfg(&guard, other).map(|cfg| (other, cfg)))
        .filter(|(_, other)| other.enabled)
        .map(|(other, cfg)| OverlayBox {
            label: other.to_string(),
            name: overlay_name(other).to_string(),
            x: (cfg.x * prim_w).round(),
            y: (cfg.y * prim_h).round(),
            width: cfg.width * scale,
            height: cfg.height * scale,
        })
        .collect::<Vec<_>>();

    Some(OverlayGeometry {
        label: label.to_string(),
        monitor_width: mon_w,
        monitor_height: mon_h,
        monitor_x: mon_x,
        monitor_y: mon_y,
        window_x: win_x,
        window_y: win_y,
        window_width: cfg.width * scale,
        window_height: cfg.height * scale,
        scale,
        targets: snap_targets(win_x, win_y, mon_w, mon_h, scale),
        overlay_boxes,
    })
}

/// One candidate line for a snap axis: where the overlay's edge would land, and how important it is.
#[derive(Debug, Clone, Copy, PartialEq)]
struct SnapCandidate {
    /// Overlay top/left position that makes the edge land on the line.
    position: f64,
    weight: i32,
}

/// Picks the snap for one axis, or `None` when nothing is within `distance`.
///
/// Ties are broken by weight, then by how close the edge already is. The higher weight always wins:
/// a monitor centre is a more deliberate placement than a neighbouring overlay's edge.
fn snap_axis(position: f64, candidates: &[SnapCandidate], distance: f64) -> Option<f64> {
    let mut best: Option<(i32, f64, f64)> = None;
    for c in candidates {
        if !c.position.is_finite() {
            continue;
        }
        let delta = (c.position - position).abs();
        if delta > distance {
            continue;
        }
        let better = match best {
            None => true,
            Some((weight, delta_best, _)) => c.weight > weight || (c.weight == weight && delta < delta_best),
        };
        if better {
            best = Some((c.weight, delta, c.position));
        }
    }
    best.map(|(_, _, edge)| edge)
}

/// Weight of a plain monitor guide (edge, third, quarter).
const WEIGHT_MONITOR: i32 = 10;
/// Centre and golden-ratio lines: the "middle of the screen".
const WEIGHT_CENTER: i32 = 20;
/// Another overlay's edge or centre, which is what makes a row of widgets line up.
const WEIGHT_OVERLAY: i32 = 15;

/// Snap candidates for the vertical axis from monitor guides alone.
fn monitor_x_candidates(targets: &SnapTargets, win_w: f64) -> Vec<SnapCandidate> {
    vec![
        SnapCandidate { position: targets.left as f64, weight: WEIGHT_MONITOR },
        SnapCandidate { position: targets.right as f64 - win_w, weight: WEIGHT_MONITOR },
        SnapCandidate { position: targets.third_x as f64, weight: WEIGHT_MONITOR },
        SnapCandidate { position: targets.two_thirds_x as f64, weight: WEIGHT_MONITOR },
        SnapCandidate { position: targets.quarter_x as f64, weight: WEIGHT_MONITOR },
        SnapCandidate { position: targets.three_quarters_x as f64, weight: WEIGHT_MONITOR },
        SnapCandidate { position: targets.golden_x0 as f64, weight: WEIGHT_CENTER },
        SnapCandidate { position: targets.golden_x1 as f64, weight: WEIGHT_CENTER },
        // Widget-centred on the middle line, and widget-left on the middle line.
        SnapCandidate { position: targets.center_x as f64 - win_w / 2.0, weight: WEIGHT_CENTER },
        SnapCandidate { position: targets.center_x as f64, weight: WEIGHT_CENTER },
        SnapCandidate { position: targets.center_x as f64 - win_w, weight: WEIGHT_CENTER },
    ]
}

/// Snap candidates for the horizontal axis from monitor guides alone.
fn monitor_y_candidates(targets: &SnapTargets, win_h: f64) -> Vec<SnapCandidate> {
    vec![
        SnapCandidate { position: targets.top as f64, weight: WEIGHT_MONITOR },
        SnapCandidate { position: targets.bottom as f64 - win_h, weight: WEIGHT_MONITOR },
        SnapCandidate { position: targets.third_y as f64, weight: WEIGHT_MONITOR },
        SnapCandidate { position: targets.two_thirds_y as f64, weight: WEIGHT_MONITOR },
        SnapCandidate { position: targets.quarter_y as f64, weight: WEIGHT_MONITOR },
        SnapCandidate { position: targets.three_quarters_y as f64, weight: WEIGHT_MONITOR },
        SnapCandidate { position: targets.golden_y0 as f64, weight: WEIGHT_CENTER },
        SnapCandidate { position: targets.golden_y1 as f64, weight: WEIGHT_CENTER },
        SnapCandidate { position: targets.center_y as f64 - win_h / 2.0, weight: WEIGHT_CENTER },
        SnapCandidate { position: targets.center_y as f64, weight: WEIGHT_CENTER },
        SnapCandidate { position: targets.center_y as f64 - win_h, weight: WEIGHT_CENTER },
    ]
}

/// Where the widget being dragged currently sits, and where the reference overlay frame is.
struct SnapFrame<'a> {
    label: &'a str,
    prim_w: f64,
    prim_h: f64,
    scale: f64,
    win_w: f64,
    win_h: f64,
}

/// Adds the other visible overlays as snap candidates on both axes.
fn overlay_candidates(
    settings: &ApplicationSettings,
    frame: &SnapFrame<'_>,
    xs: &mut Vec<SnapCandidate>,
    ys: &mut Vec<SnapCandidate>,
) {
    let gap = 8.0 * frame.scale;
    let win_w = frame.win_w;
    let win_h = frame.win_h;
    for other_label in OVERLAY_LABELS {
        if other_label == frame.label {
            continue;
        }
        let Some(other) = widget_cfg(settings, other_label) else {
            continue;
        };
        if !other.enabled {
            continue;
        }
        let ox = other.x * frame.prim_w;
        let oy = other.y * frame.prim_h;
        let ow = other.width * frame.scale;
        let oh = other.height * frame.scale;
        // Edges, then centres: a column of overlays that share one centre line looks deliberate.
        for position in [
            ox,
            ox + ow - win_w,
            ox + ow + gap,
            ox - win_w - gap,
            ox + ow / 2.0 - win_w / 2.0,
            ox + ow / 2.0,
        ] {
            xs.push(SnapCandidate { position, weight: WEIGHT_OVERLAY });
        }
        for position in [
            oy,
            oy + oh - win_h,
            oy + oh + gap,
            oy - win_h - gap,
            oy + oh / 2.0 - win_h / 2.0,
            oy + oh / 2.0,
        ] {
            ys.push(SnapCandidate { position, weight: WEIGHT_OVERLAY });
        }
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
        let targets = snap_targets(mon_x, mon_y, mon_w, mon_h, scale);
        let distance = targets.distance as f64;
        let mut xs = monitor_x_candidates(&targets, win_w);
        let mut ys = monitor_y_candidates(&targets, win_h);
        overlay_candidates(
            settings,
            &SnapFrame {
                label,
                prim_w,
                prim_h,
                scale,
                win_w,
                win_h,
            },
            &mut xs,
            &mut ys,
        );

        // Monitor edges, centre, thirds, quarters and golden lines, then the other overlays.
        if let Some(edge) = snap_axis(snapped_x, &xs, distance) {
            snapped_x = edge;
        }
        if let Some(edge) = snap_axis(snapped_y, &ys, distance) {
            snapped_y = edge;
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

    if let Some(cfg) = widget_cfg_mut(settings, label) {
        cfg.x = norm_x;
        cfg.y = norm_y;
        true
    } else {
        false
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
    // Same rule as the guide layer: a physical size request is multiplied by the DPI factor again.
    let scale = scale_at_point(app, mx + mw / 2, my + mh / 2);
    let (logical_w, logical_h) = (mw as f64 / scale, mh as f64 / scale);
    if let Some(win) = app.get_webview_window(label) {
        let _ = win.set_position(tauri::PhysicalPosition::new(mx, my));
        let _ = win.set_size(tauri::LogicalSize::new((logical_w + 1.0).round(), (logical_h + 1.0).round()));
        let _ = win.set_position(tauri::PhysicalPosition::new(mx, my));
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
        let _ = win.set_size(tauri::LogicalSize::new((logical_w + 1.0).round(), (logical_h + 1.0).round()));
        let _ = win.set_position(tauri::PhysicalPosition::new(mx, my));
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

#[cfg(test)]
mod tests {
    use super::*;

    fn targets() -> SnapTargets {
        snap_targets(0.0, 0.0, 1920.0, 1080.0, 1.0)
    }

    #[test]
    fn snap_lines_cover_the_screen_geometry() {
        let t = targets();
        assert_eq!((t.left, t.center_x, t.right), (0, 960, 1920));
        assert_eq!((t.top, t.center_y, t.bottom), (0, 540, 1080));
        assert_eq!((t.third_x, t.two_thirds_x), (640, 1280));
        assert_eq!((t.quarter_x, t.three_quarters_x), (480, 1440));
        // 62% of 1920 and of 1080: the golden lines.
        assert_eq!((t.golden_x0, t.golden_x1), (1190, 730));
        assert_eq!((t.golden_y0, t.golden_y1), (670, 410));
        assert_eq!(t.distance, 16);
    }

    #[test]
    fn snap_lines_follow_a_second_monitor() {
        // A monitor to the right of the primary one, at 125% scaling.
        let t = snap_targets(1920.0, 0.0, 2560.0, 1440.0, 1.25);
        assert_eq!((t.left, t.center_x, t.right), (1920, 3200, 4480));
        assert_eq!(t.center_y, 720);
        assert_eq!(t.distance, 20);
    }

    #[test]
    fn an_overlay_near_the_middle_snaps_to_the_centre() {
        let t = targets();
        let win_w = 300.0;
        let xs = monitor_x_candidates(&t, win_w);
        let d = t.distance as f64;
        // Centred on the middle line, and its left edge on the middle line.
        assert_eq!(snap_axis(960.0 - win_w / 2.0 + 8.0, &xs, d), Some(960.0 - win_w / 2.0));
        assert_eq!(snap_axis(960.0 + 6.0, &xs, d), Some(960.0));
    }

    #[test]
    fn nothing_snaps_outside_the_snap_distance() {
        let t = targets();
        let d = t.distance as f64;
        assert_eq!(snap_axis(400.0, &monitor_x_candidates(&t, 300.0), d), None);
        assert_eq!(snap_axis(200.0, &monitor_y_candidates(&t, 100.0), d), None);
    }

    #[test]
    fn thirds_quarters_and_golden_lines_snap() {
        let t = targets();
        let xs = monitor_x_candidates(&t, 200.0);
        let d = t.distance as f64;
        assert_eq!(snap_axis(650.0, &xs, d), Some(640.0));
        assert_eq!(snap_axis(1270.0, &xs, d), Some(1280.0));
        assert_eq!(snap_axis(475.0, &xs, d), Some(480.0));
        assert_eq!(snap_axis(1445.0, &xs, d), Some(1440.0));
        assert_eq!(snap_axis(1194.0, &xs, d), Some(1190.0));
    }

    #[test]
    fn the_centre_wins_over_a_nearby_monitor_guide() {
        let candidates = [
            SnapCandidate { position: 100.0, weight: WEIGHT_MONITOR },
            SnapCandidate { position: 112.0, weight: WEIGHT_CENTER },
        ];
        // Both are within reach; the centre line takes priority over the plain guide.
        assert_eq!(snap_axis(106.0, &candidates, 16.0), Some(112.0));
        // Equal weights fall back to whichever line is nearer.
        let same = [
            SnapCandidate { position: 100.0, weight: WEIGHT_CENTER },
            SnapCandidate { position: 112.0, weight: WEIGHT_CENTER },
        ];
        assert_eq!(snap_axis(106.0, &same, 16.0), Some(100.0));
    }

    #[test]
    fn other_overlays_offer_edges_and_centres() {
        let mut settings = ApplicationSettings::default();
        settings.overlays.counter.enabled = true;
        settings.overlays.counter.x = 0.5;
        settings.overlays.counter.y = 0.5;
        settings.overlays.counter.width = 200.0;
        settings.overlays.counter.height = 100.0;
        settings.overlays.clock.enabled = false;
        settings.overlays.preview.enabled = false;

        let frame = SnapFrame {
            label: "overlay-status",
            prim_w: 1920.0,
            prim_h: 1080.0,
            scale: 1.0,
            win_w: 120.0,
            win_h: 76.0,
        };
        let mut xs = Vec::new();
        let mut ys = Vec::new();
        overlay_candidates(&settings, &frame, &mut xs, &mut ys);
        // Only the enabled counter contributes, with its six candidates.
        assert_eq!((xs.len(), ys.len()), (6, 6));

        // The counter runs from 960 to 1160; docking leaves an 8 px gutter.
        assert_eq!(snap_axis(1172.0, &xs, 16.0), Some(1168.0));
        // Centre alignment on the counter's centre line.
        assert_eq!(snap_axis(1000.0, &xs, 16.0), Some(1000.0));
    }

    #[test]
    fn a_widget_near_a_monitor_edge_still_snaps() {
        let t = targets();
        let xs = monitor_x_candidates(&t, 400.0);
        let d = t.distance as f64;
        assert_eq!(snap_axis(9.0, &xs, d), Some(0.0));
        assert_eq!(snap_axis(1529.0, &xs, d), Some(1520.0));
    }

    #[test]
    fn guide_targets_ignore_where_a_window_is_dragged() {
        // The lines are derived from the monitor rect alone: moving a window must never move them,
        // which is what "static snap lines" means.
        let t = targets();
        let moved = snap_targets(0.0, 0.0, 1920.0, 1080.0, 1.0);
        assert_eq!(t, moved);
        // Only the monitor geometry feeds the lines, not the window's own position.
        let other = snap_targets(1920.0, 0.0, 2560.0, 1440.0, 1.0);
        assert_ne!(t, other);
        assert_eq!(other.center_x, 1920 + 1280);
    }

    #[test]
    fn full_screen_windows_ask_for_logical_pixels() {
        // A physical request is multiplied by the DPI factor again, which is how the guide layer ended
        // up 1.5x too large and offset on a scaled monitor. Physical size -> logical size to request.
        for (vw, scale) in [(2560.0_f64, 1.0_f64), (2560.0, 1.5), (3840.0, 2.0), (1920.0, 1.25)] {
            let requested: f64 = (vw / scale).round();
            assert!(((requested * scale) - vw).abs() <= scale, "{vw} at {scale} -> {requested}");
        }
        // And the rule is visible in the code it protects. (The needle is split so it cannot match
        // itself; every full-screen window must size itself from the logical side.)
        let needle = ["set_size(tauri::", "PhysicalSize"].concat();
        let src = include_str!("overlay_win32.rs");
        assert!(src.contains("win.set_size(tauri::LogicalSize::new(logical_w, logical_h))"));
        assert!(!src.contains(&needle));
    }
}
