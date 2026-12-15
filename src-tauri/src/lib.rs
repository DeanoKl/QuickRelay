pub mod audio;
pub mod config;
pub mod input_fsm;
pub mod input_win32;
pub mod models;
pub mod overlay_win32;
pub mod region_picker;
pub mod scoreboard;
pub mod sender_win32;
pub mod storage;
pub mod wgc_capture;

use audio::LoopbackState;
use chrono::Utc;
use config::AppRuntimeConfig;
use input_win32::{ControllerInfo, InputRuntime, StatusChangedPayload};
use models::{
    ApplicationSettings, BackupRecord, ChatChannel, ChimeKind, GameProfile, OverlaySettings,
    Preset, SessionHistory,
};
use overlay_win32::{sync_overlay_windows, update_overlay_position_from_physical};
use serde::Serialize;
use std::collections::VecDeque;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use storage::StorageManager;
use tauri::menu::{MenuBuilder, MenuItemBuilder};
use tauri::tray::TrayIconBuilder;
use tauri::{AppHandle, Emitter, Manager, WindowEvent};
use uuid::Uuid;

const MAX_LOGS: usize = 250;

#[derive(Debug, Clone, Serialize)]
pub struct LogEntry {
    pub timestamp: String,
    pub message: String,
}

pub struct AppState {
    pub settings: Arc<Mutex<ApplicationSettings>>,
    pub storage: StorageManager,
    pub runtime: InputRuntime,
    pub logs: Arc<Mutex<VecDeque<LogEntry>>>,
    pub runtime_config: Arc<AppRuntimeConfig>,
    pub history: Arc<Mutex<SessionHistory>>,
    pub loopback: Arc<LoopbackState>,
    /// Incremented for every queued save; the value most recently released.
    pub save_generation: Arc<AtomicU64>,
    pub save_released: Arc<AtomicU64>,
    /// Mirrors `settings.enabled` so the tray icon can be refreshed without locking settings.
    pub tray_enabled: Arc<AtomicBool>,
    /// The tray's enable/pause entry, relabelled as the state changes.
    pub toggle_item: Option<tauri::menu::MenuItem<tauri::Wry>>,
}

/// Marks a settings save as queued. From this moment until [`release_save_lock`], the input thread
/// ignores new presses, because the UI may already show settings that are not yet written.
pub fn request_save_lock(state: &AppState) {
    let generation = state.save_generation.fetch_add(1, Ordering::SeqCst) + 1;
    state.runtime_config.saving_in_progress.store(true, Ordering::SeqCst);
    // Safety net: if a command is dropped before it releases the lock, do not stay deaf forever.
    // Only release if no newer save has been requested since (otherwise that newer hold would end early).
    let current = Arc::clone(&state.save_generation);
    let released = Arc::clone(&state.save_released);
    let runtime = Arc::clone(&state.runtime_config);
    std::thread::spawn(move || {
        std::thread::sleep(std::time::Duration::from_millis(3000));
        if current.load(Ordering::SeqCst) == generation
            && released.load(Ordering::SeqCst) < generation
        {
            released.store(generation, Ordering::SeqCst);
            runtime.saving_in_progress.store(false, Ordering::SeqCst);
        }
    });
}

fn release_save_lock(state: &AppState) {
    state
        .save_released
        .store(state.save_generation.load(Ordering::SeqCst), Ordering::SeqCst);
    state
        .runtime_config
        .saving_in_progress
        .store(false, Ordering::SeqCst);
}

#[derive(Debug, Serialize)]
pub struct AppSummary {
    pub schema_version: u32,
    pub enabled: bool,
    pub active_preset_name: String,
    pub current_channel: String,
    pub preset_count: usize,
}

fn push_log(logs: &Arc<Mutex<VecDeque<LogEntry>>>, msg: &str) {
    if let Ok(mut guard) = logs.lock() {
        if guard.len() >= MAX_LOGS {
            guard.pop_front();
        }
        guard.push_back(LogEntry {
            timestamp: Utc::now().to_rfc3339(),
            message: msg.to_string(),
        });
    }
}

fn emit_status_from_settings(
    app: &AppHandle,
    settings: &ApplicationSettings,
    ctrl_count: usize,
    game_foreground: bool,
) {
    let active_preset = settings
        .presets
        .iter()
        .find(|p| p.id == settings.active_preset_id);
    let active_preset_name = active_preset
        .map(|p| p.name.clone())
        .unwrap_or_else(|| "None".to_string());
    let effective_channel = active_preset
        .map(|p| p.default_channel.resolve(settings.current_channel))
        .unwrap_or(settings.current_channel);
    let _ = app.emit(
        "quickrelay://status-changed",
        StatusChangedPayload {
            enabled: settings.enabled,
            active_preset_id: settings.active_preset_id.clone(),
            active_preset_name,
            current_channel: format!("{:?}", effective_channel),
            game_foreground,
            foreground_process: sender_win32::get_foreground_process_name(),
            controllers_connected: ctrl_count,
        },
    );
}

#[tauri::command]
fn get_app_state(state: tauri::State<'_, AppState>) -> Result<AppSummary, String> {
    let settings = state.settings.lock().map_err(|e| e.to_string())?;
    let active_preset_name = settings
        .presets
        .iter()
        .find(|p| p.id == settings.active_preset_id)
        .map(|p| p.name.clone())
        .unwrap_or_else(|| "None".to_string());

    Ok(AppSummary {
        schema_version: settings.schema_version,
        enabled: settings.enabled,
        active_preset_name,
        current_channel: format!("{:?}", settings.current_channel),
        preset_count: settings.presets.len(),
    })
}

#[tauri::command]
fn get_settings(state: tauri::State<'_, AppState>) -> Result<ApplicationSettings, String> {
    state
        .settings
        .lock()
        .map(|g| g.clone())
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn save_settings(
    app: AppHandle,
    state: tauri::State<'_, AppState>,
    mut new_settings: ApplicationSettings,
) -> Result<BackupRecord, String> {
    new_settings.kickoff_warning.clamp();
    let result = (|| {
        let (startup_changed, enabled_changed) = {
            let mut guard = state.settings.lock().map_err(|e| e.to_string())?;
            let startup_changed = guard.launch_on_startup != new_settings.launch_on_startup;
            let enabled_changed = guard.enabled != new_settings.enabled;
            *guard = new_settings.clone();
            (startup_changed, enabled_changed)
        };
        let record = state
            .storage
            .save_settings(&new_settings)
            .map_err(|e| e.to_string())?;
        if startup_changed {
            if let Err(err) = config::apply_autostart(new_settings.launch_on_startup) {
                push_log(&state.logs, &format!("Could not update Windows startup: {err}"));
            }
        }
        if enabled_changed {
            // Controller/ToggleApp changes arrive this way and are often made while the game is
            // focused, so announce them natively instead of relying on the hidden window.
            audio::play_native_chime(
                if new_settings.enabled {
                    ChimeKind::AppEnabled
                } else {
                    ChimeKind::AppDisabled
                },
                &new_settings.sounds,
            );
        }
        let fg = state.runtime.game_foreground.load(Ordering::Relaxed);
        sync_overlay_windows(&app, &new_settings, fg);
        let _ = app.emit("quickrelay://appearance-updated", &new_settings.appearance);
        let ctrl_count = state.runtime.controllers.lock().map(|c| c.len()).unwrap_or(0);
        emit_status_from_settings(&app, &new_settings, ctrl_count, fg);
        refresh_tray_icon(&app, &new_settings);
        push_log(&state.logs, "Settings saved and backup created.");
        Ok(record)
    })();
    release_save_lock(&state);
    result
}

/// Called the moment the UI has input-relevant edits pending, so the input thread stops using
/// settings that no longer match what the user sees. `save_settings` releases the hold.
#[tauri::command]
fn begin_settings_save(state: tauri::State<'_, AppState>) {
    request_save_lock(&state);
}

#[tauri::command]
fn set_app_enabled(
    app: AppHandle,
    state: tauri::State<'_, AppState>,
    enabled: bool,
) -> Result<(), String> {
    let snapshot = {
        let mut guard = state.settings.lock().map_err(|e| e.to_string())?;
        guard.enabled = enabled;
        guard.clone()
    };
    state.storage.save_settings(&snapshot).map_err(|e| e.to_string())?;
    let ctrl_count = state.runtime.controllers.lock().map(|c| c.len()).unwrap_or(0);
    let fg = state.runtime.game_foreground.load(Ordering::Relaxed);
    sync_overlay_windows(&app, &snapshot, fg);
    emit_status_from_settings(&app, &snapshot, ctrl_count, fg);
    refresh_tray_icon(&app, &snapshot);
    Ok(())
}

/// Keeps the tray icon, its tooltip and its enable/disable label in sync with the app state.
fn refresh_tray_icon(app: &AppHandle, settings: &ApplicationSettings) {
    let preset = settings
        .presets
        .iter()
        .find(|p| p.id == settings.active_preset_id)
        .map(|p| p.name.as_str())
        .unwrap_or("No preset");
    if let Some(tray) = app.tray_by_id("main-tray") {
        let _ = tray.set_tooltip(Some(if settings.enabled {
            format!("QuickRelay - active ({preset})")
        } else {
            format!("QuickRelay - paused ({preset})")
        }));
    }
    if let Some(state) = app.try_state::<AppState>() {
        state.tray_enabled.store(settings.enabled, Ordering::Relaxed);
    }
    if let Some(item) = app.try_state::<AppState>().and_then(|s| s.toggle_item.clone()) {
        let _ = item.set_text(if settings.enabled {
            "Pause QuickRelay"
        } else {
            "Enable QuickRelay"
        });
    }
}

#[tauri::command]
fn create_preset(
    app: AppHandle,
    state: tauri::State<'_, AppState>,
    name: String,
) -> Result<Preset, String> {
    let (preset, snapshot) = {
        let mut guard = state.settings.lock().map_err(|e| e.to_string())?;
        let preset = Preset::empty(name, guard.presets.len());
        guard.presets.push(preset.clone());
        guard.active_preset_id = preset.id.clone();
        (preset, guard.clone())
    };
    state.storage.save_settings(&snapshot).map_err(|e| e.to_string())?;
    let ctrl_count = state.runtime.controllers.lock().map(|c| c.len()).unwrap_or(0);
    let fg = state.runtime.game_foreground.load(Ordering::Relaxed);
    emit_status_from_settings(&app, &snapshot, ctrl_count, fg);
    Ok(preset)
}

#[tauri::command]
fn save_preset(
    app: AppHandle,
    state: tauri::State<'_, AppState>,
    preset: Preset,
) -> Result<(), String> {
    let snapshot = {
        let mut guard = state.settings.lock().map_err(|e| e.to_string())?;
        if let Some(slot) = guard.presets.iter_mut().find(|p| p.id == preset.id) {
            *slot = preset;
        } else {
            guard.presets.push(preset);
        }
        guard.clone()
    };
    state.storage.save_settings(&snapshot).map_err(|e| e.to_string())?;
    let ctrl_count = state.runtime.controllers.lock().map(|c| c.len()).unwrap_or(0);
    let fg = state.runtime.game_foreground.load(Ordering::Relaxed);
    sync_overlay_windows(&app, &snapshot, fg);
    emit_status_from_settings(&app, &snapshot, ctrl_count, fg);
    Ok(())
}

#[tauri::command]
fn duplicate_preset(
    state: tauri::State<'_, AppState>,
    preset_id: String,
) -> Result<Preset, String> {
    let (dup, snapshot) = {
        let mut guard = state.settings.lock().map_err(|e| e.to_string())?;
        let orig = guard
            .presets
            .iter()
            .find(|p| p.id == preset_id)
            .cloned()
            .ok_or_else(|| "Preset not found".to_string())?;
        let mut dup = orig;
        dup.id = Uuid::new_v4().to_string();
        dup.name = format!("{} (Copy)", dup.name);
        dup.sort_order = guard.presets.len();
        guard.presets.push(dup.clone());
        (dup, guard.clone())
    };
    state.storage.save_settings(&snapshot).map_err(|e| e.to_string())?;
    Ok(dup)
}

#[tauri::command]
fn delete_preset(
    app: AppHandle,
    state: tauri::State<'_, AppState>,
    preset_id: String,
) -> Result<(), String> {
    let snapshot = {
        let mut guard = state.settings.lock().map_err(|e| e.to_string())?;
        if guard.presets.len() <= 1 {
            return Err("At least one preset must remain.".to_string());
        }
        guard.presets.retain(|p| p.id != preset_id);
        for (i, p) in guard.presets.iter_mut().enumerate() {
            p.sort_order = i;
        }
        if guard.active_preset_id == preset_id {
            guard.active_preset_id = guard.presets[0].id.clone();
        }
        guard.clone()
    };
    state.storage.save_settings(&snapshot).map_err(|e| e.to_string())?;
    let ctrl_count = state.runtime.controllers.lock().map(|c| c.len()).unwrap_or(0);
    let fg = state.runtime.game_foreground.load(Ordering::Relaxed);
    sync_overlay_windows(&app, &snapshot, fg);
    emit_status_from_settings(&app, &snapshot, ctrl_count, fg);
    Ok(())
}

#[tauri::command]
fn reorder_presets(
    state: tauri::State<'_, AppState>,
    ordered_ids: Vec<String>,
) -> Result<(), String> {
    let snapshot = {
        let mut guard = state.settings.lock().map_err(|e| e.to_string())?;
        let mut reordered = Vec::with_capacity(guard.presets.len());
        for id in &ordered_ids {
            if let Some(p) = guard.presets.iter().find(|p| &p.id == id).cloned() {
                reordered.push(p);
            }
        }
        for p in &guard.presets {
            if !ordered_ids.contains(&p.id) {
                reordered.push(p.clone());
            }
        }
        for (i, p) in reordered.iter_mut().enumerate() {
            p.sort_order = i;
        }
        guard.presets = reordered;
        guard.clone()
    };
    state.storage.save_settings(&snapshot).map_err(|e| e.to_string())?;
    Ok(())
}

#[tauri::command]
fn set_active_preset(
    app: AppHandle,
    state: tauri::State<'_, AppState>,
    preset_id: String,
) -> Result<(), String> {
    let snapshot = {
        let mut guard = state.settings.lock().map_err(|e| e.to_string())?;
        if !guard.presets.iter().any(|p| p.id == preset_id) {
            return Err("Preset not found".to_string());
        }
        guard.active_preset_id = preset_id;
        guard.clone()
    };
    state.storage.save_settings(&snapshot).map_err(|e| e.to_string())?;
    let ctrl_count = state.runtime.controllers.lock().map(|c| c.len()).unwrap_or(0);
    let fg = state.runtime.game_foreground.load(Ordering::Relaxed);
    sync_overlay_windows(&app, &snapshot, fg);
    emit_status_from_settings(&app, &snapshot, ctrl_count, fg);
    Ok(())
}

#[tauri::command]
fn export_presets(
    state: tauri::State<'_, AppState>,
    preset_ids: Option<Vec<String>>,
) -> Result<String, String> {
    let guard = state.settings.lock().map_err(|e| e.to_string())?;
    let selected: Vec<Preset> = match preset_ids {
        Some(ids) => guard
            .presets
            .iter()
            .filter(|p| ids.contains(&p.id))
            .cloned()
            .collect(),
        None => guard.presets.clone(),
    };
    state
        .storage
        .export_presets(&selected)
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn export_presets_to_file(
    state: tauri::State<'_, AppState>,
    preset_ids: Option<Vec<String>>,
    filename_hint: Option<String>,
) -> Result<String, String> {
    let selected: Vec<Preset> = {
        let guard = state.settings.lock().map_err(|e| e.to_string())?;
        match preset_ids {
            Some(ids) => guard
                .presets
                .iter()
                .filter(|p| ids.contains(&p.id))
                .cloned()
                .collect(),
            None => guard.presets.clone(),
        }
    };
    let count = selected.len();
    let json = state
        .storage
        .export_presets(&selected)
        .map_err(|e| e.to_string())?;

    let exports_dir = state.storage.exports_dir();
    std::fs::create_dir_all(&exports_dir).map_err(|e| e.to_string())?;

    let raw_name = filename_hint.unwrap_or_else(|| "quickrelay-presets".to_string());
    let safe_name: String = raw_name
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '-' || c == '_' {
                c
            } else {
                '_'
            }
        })
        .collect();
    let stem = if safe_name.trim_matches('_').is_empty() {
        "quickrelay-presets".to_string()
    } else {
        safe_name
    };
    let ts = Utc::now().format("%Y%m%d_%H%M%S");
    let file_path = exports_dir.join(format!("{stem}_{ts}.json"));
    std::fs::write(&file_path, json).map_err(|e| e.to_string())?;

    #[cfg(windows)]
    {
        let arg = format!("/select,{}", file_path.to_string_lossy());
        let _ = std::process::Command::new("explorer").arg(arg).spawn();
    }

    push_log(&state.logs, &format!("Exported {count} preset(s) to disk."));
    Ok(file_path.to_string_lossy().to_string())
}

#[tauri::command]
fn save_background_media(
    state: tauri::State<'_, AppState>,
    request: tauri::ipc::Request<'_>,
) -> Result<String, String> {
    let tauri::ipc::InvokeBody::Raw(data) = request.body() else {
        return Err("Expected raw file bytes".to_string());
    };
    let filename = request
        .headers()
        .get("x-filename")
        .and_then(|v| v.to_str().ok())
        .unwrap_or("background.bin")
        .to_string();
    state
        .storage
        .save_background_media(&filename, data)
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn save_sound_effect(
    state: tauri::State<'_, AppState>,
    request: tauri::ipc::Request<'_>,
) -> Result<String, String> {
    let tauri::ipc::InvokeBody::Raw(data) = request.body() else {
        return Err("Expected raw audio bytes".to_string());
    };
    let filename = request
        .headers()
        .get("x-filename")
        .and_then(|v| v.to_str().ok())
        .unwrap_or("sound.wav")
        .to_string();
    state
        .storage
        .save_sound_effect(&filename, data)
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn import_presets(
    state: tauri::State<'_, AppState>,
    json_payload: String,
) -> Result<usize, String> {
    let (added, snapshot) = {
        let mut guard = state.settings.lock().map_err(|e| e.to_string())?;
        let added = state
            .storage
            .import_presets(&json_payload, &mut guard.presets)
            .map_err(|e| e.to_string())?;
        (added, guard.clone())
    };
    state.storage.save_settings(&snapshot).map_err(|e| e.to_string())?;
    push_log(&state.logs, &format!("Imported {added} preset(s)."));
    Ok(added)
}

#[tauri::command]
fn save_game_profile(
    state: tauri::State<'_, AppState>,
    profile: GameProfile,
) -> Result<(), String> {
    let snapshot = {
        let mut guard = state.settings.lock().map_err(|e| e.to_string())?;
        if let Some(slot) = guard.game_profiles.iter_mut().find(|p| p.id == profile.id) {
            *slot = profile;
        } else {
            guard.game_profiles.push(profile);
        }
        guard.clone()
    };
    state.storage.save_settings(&snapshot).map_err(|e| e.to_string())?;
    Ok(())
}

#[tauri::command]
fn delete_game_profile(
    state: tauri::State<'_, AppState>,
    profile_id: String,
) -> Result<(), String> {
    let snapshot = {
        let mut guard = state.settings.lock().map_err(|e| e.to_string())?;
        if guard.game_profiles.len() <= 1 {
            return Err("At least one game profile must remain.".to_string());
        }
        guard.game_profiles.retain(|p| p.id != profile_id);
        if guard.active_game_profile_id == profile_id {
            guard.active_game_profile_id = guard.game_profiles[0].id.clone();
        }
        guard.clone()
    };
    state.storage.save_settings(&snapshot).map_err(|e| e.to_string())?;
    Ok(())
}

#[tauri::command]
fn list_controllers(state: tauri::State<'_, AppState>) -> Result<Vec<ControllerInfo>, String> {
    state
        .runtime
        .controllers
        .lock()
        .map(|g| g.clone())
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn start_input_recording(state: tauri::State<'_, AppState>) {
    state.runtime.recording_active.store(true, Ordering::Relaxed);
}

#[tauri::command]
fn cancel_input_recording(state: tauri::State<'_, AppState>) {
    state.runtime.recording_active.store(false, Ordering::Relaxed);
}

#[tauri::command]
fn test_send_chat(
    state: tauri::State<'_, AppState>,
    channel: ChatChannel,
    text: String,
) -> Result<String, String> {
    let profile = {
        let guard = state.settings.lock().map_err(|e| e.to_string())?;
        guard
            .game_profiles
            .iter()
            .find(|p| p.id == guard.active_game_profile_id)
            .or_else(|| guard.game_profiles.first())
            .cloned()
            .ok_or_else(|| "No game profile configured".to_string())?
    };
    sender_win32::send_chat_message(&profile, channel, &text)?;
    Ok("Test chat sent".to_string())
}

#[tauri::command]
fn preview_overlay_settings(app: AppHandle, overlays: OverlaySettings) {
    let _ = app.emit("quickrelay://overlays-updated", &overlays);
}

/// The fixed guide-line layout the full-screen edit layer draws while overlays are unlocked.
#[tauri::command]
fn snap_guide_layout(app: AppHandle) -> Option<overlay_win32::SnapGuideLayout> {
    overlay_win32::snap_guide_layout(&app)
}

/// Where the guide layer ended up in physical pixels, next to what it should cover.
///
/// Kept as a command because a window can look "placed" in tauri's terms and still be the wrong size
/// on screen once DPI scaling is applied.
#[tauri::command]
fn snap_guide_window_report(app: AppHandle) -> Option<Vec<String>> {
    let win = app.get_webview_window(overlay_win32::SNAP_GUIDES_LABEL)?;
    let (vx, vy, vw, vh) = crate::region_picker::virtual_screen_rect(&app);
    let scale = overlay_win32::scale_at_point(&app, vx + (vw / 2) as i32, vy + (vh / 2) as i32);
    let pos = win.outer_position().map(|p| (p.x, p.y)).unwrap_or((0, 0));
    let size = win.inner_size().map(|s| (s.width, s.height)).unwrap_or((0, 0));
    let mut lines = vec![
        format!("virtual screen: origin ({vx}, {vy}) size {vw}x{vh}"),
        format!("dpi scale at centre: {scale}"),
        format!("window outer position: ({}, {})", pos.0, pos.1),
        format!("window inner size: {}x{}", size.0, size.1),
        format!("expected origin: ({vx}, {vy})"),
        format!("expected size: {vw}x{vh}"),
    ];
    for m in app.available_monitors().unwrap_or_default() {
        let p = m.position();
        let s = m.size();
        lines.push(format!(
            "monitor: pos ({}, {}) size {}x{} scale {}",
            p.x,
            p.y,
            s.width,
            s.height,
            m.scale_factor()
        ));
    }
    Some(lines)
}

#[tauri::command]
fn set_overlays_locked(
    app: AppHandle,
    state: tauri::State<'_, AppState>,
    locked: bool,
) -> Result<(), String> {
    let snapshot = {
        let mut guard = state.settings.lock().map_err(|e| e.to_string())?;
        guard.overlays.locked = locked;
        guard.clone()
    };
    state.storage.save_settings(&snapshot).map_err(|e| e.to_string())?;
    let fg = state.runtime.game_foreground.load(Ordering::Relaxed);
    sync_overlay_windows(&app, &snapshot, fg);
    Ok(())
}

#[tauri::command]
fn reset_overlay_positions(
    app: AppHandle,
    state: tauri::State<'_, AppState>,
) -> Result<OverlaySettings, String> {
    let snapshot = {
        let mut guard = state.settings.lock().map_err(|e| e.to_string())?;
        let prev = guard.overlays.clone();
        // Reset positions and sizes, and keep only whether each widget is shown.
        let fresh = prev.reset_preserving_toggles();
        guard.overlays = fresh;
        guard.clone()
    };
    state.storage.save_settings(&snapshot).map_err(|e| e.to_string())?;
    let fg = state.runtime.game_foreground.load(Ordering::Relaxed);
    sync_overlay_windows(&app, &snapshot, fg);
    Ok(snapshot.overlays)
}

#[tauri::command]
fn list_backups(state: tauri::State<'_, AppState>) -> Result<Vec<BackupRecord>, String> {
    state.storage.list_backups().map_err(|e| e.to_string())
}

#[tauri::command]
fn restore_backup(
    app: AppHandle,
    state: tauri::State<'_, AppState>,
    backup_id: String,
) -> Result<ApplicationSettings, String> {
    let restored = state
        .storage
        .restore_backup(&backup_id)
        .map_err(|e| e.to_string())?;
    {
        let mut guard = state.settings.lock().map_err(|e| e.to_string())?;
        *guard = restored.clone();
    }
    let fg = state.runtime.game_foreground.load(Ordering::Relaxed);
    sync_overlay_windows(&app, &restored, fg);
    let ctrl_count = state.runtime.controllers.lock().map(|c| c.len()).unwrap_or(0);
    emit_status_from_settings(&app, &restored, ctrl_count, fg);
    push_log(&state.logs, &format!("Restored backup {backup_id}."));
    Ok(restored)
}

#[tauri::command]
fn delete_backup(state: tauri::State<'_, AppState>, backup_id: String) -> Result<(), String> {
    state
        .storage
        .delete_backup(&backup_id)
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn open_backup_folder(state: tauri::State<'_, AppState>) -> Result<String, String> {
    let path = state.storage.backups_dir();
    let _ = std::fs::create_dir_all(&path);
    #[cfg(windows)]
    {
        let _ = std::process::Command::new("explorer").arg(&path).spawn();
    }
    Ok(path.to_string_lossy().to_string())
}

#[tauri::command]
fn reset_session_score(
    app: AppHandle,
    state: tauri::State<'_, AppState>,
) -> Result<(), String> {
    let snapshot = {
        let mut guard = state.settings.lock().map_err(|e| e.to_string())?;
        guard.session_counter.score = 0;
        guard.session_counter.armed = false;
        guard.clone()
    };
    state.storage.save_settings(&snapshot).map_err(|e| e.to_string())?;
    // A new session starts a fresh history list; past results are kept in the CSV export and backups.
    if let Ok(mut history) = state.history.lock() {
        *history = SessionHistory::default();
        if let Err(err) = state.storage.save_history(&history) {
            push_log(&state.logs, &format!("Could not clear session history: {err}"));
        }
    }
    let _ = app.emit(
        "quickrelay://counter-changed",
        serde_json::json!({
            "score": 0,
            "armed": false,
            "pending_sign": null,
            "pending_digits": "",
        }),
    );
    Ok(())
}

#[tauri::command]
fn get_logs(state: tauri::State<'_, AppState>) -> Result<Vec<LogEntry>, String> {
    state
        .logs
        .lock()
        .map(|g| g.iter().cloned().collect())
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn get_session_history(state: tauri::State<'_, AppState>) -> Result<SessionHistory, String> {
    state
        .history
        .lock()
        .map(|h| h.clone())
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn export_session_csv_to_file(
    state: tauri::State<'_, AppState>,
    path: String,
) -> Result<String, String> {
    let csv = state
        .history
        .lock()
        .map(|h| h.to_csv())
        .map_err(|e| e.to_string())?;
    StorageManager::write_text_file(std::path::Path::new(&path), &csv).map_err(|e| e.to_string())
}

#[tauri::command]
fn get_share_code(
    state: tauri::State<'_, AppState>,
    preset_id: String,
    author: Option<String>,
) -> Result<String, String> {
    let guard = state.settings.lock().map_err(|e| e.to_string())?;
    let preset = guard
        .presets
        .iter()
        .find(|p| p.id == preset_id)
        .ok_or_else(|| "Preset not found".to_string())?;
    Ok(state
        .storage
        .share_code(preset, author.as_deref().unwrap_or("QuickRelay user")))
}

#[tauri::command]
fn is_autostart_enabled() -> bool {
    config::is_autostart_enabled()
}

/// Opens the drag-a-box selector over the whole screen and stores what the user picked.
#[tauri::command]
async fn pick_scoreboard_region(
    app: AppHandle,
    state: tauri::State<'_, AppState>,
) -> Result<crate::models::ScoreboardSettings, String> {
    // Opens the overlay window, so it must not run on the main thread the click came in on.
    let region = tauri::async_runtime::spawn_blocking(move || region_picker::pick_region(&app))
        .await
        .map_err(|e| e.to_string())??;
    let mut guard = state.settings.lock().map_err(|e| e.to_string())?;
    region_picker::apply_to_settings(&mut guard, region);
    Ok(guard.scoreboard.clone())
}

/// Called by the picker window once the user releases the mouse or presses Escape.
#[tauri::command]
fn finish_scoreboard_region(window: tauri::WebviewWindow, box_: Option<(i32, i32, u32, u32)>) {
    region_picker::submit_selection_from_window(&window, box_);
}

/// What the scoreboard reader currently sees, for the Options page live preview.
#[tauri::command]
fn scoreboard_status() -> scoreboard::ScoreboardState {
    scoreboard::status()
}

/// Reads the scoreboard once, so the Options page can show whether the region is aimed right.
#[tauri::command]
fn test_scoreboard(state: tauri::State<'_, AppState>) -> Result<scoreboard::ScoreboardReading, String> {
    let guard = state.settings.lock().map_err(|e| e.to_string())?;
    #[cfg(windows)]
    {
        scoreboard::read_scoreboard(&guard.scoreboard)
            .ok_or_else(|| "Could not capture the screen region".to_string())
    }
    #[cfg(not(windows))]
    {
        let _ = &guard;
        Err("Scoreboard reading is only available on Windows".to_string())
    }
}

/// Writes the configured region to a PNG so the user can see exactly what is being read.
#[tauri::command]
fn save_scoreboard_preview(
    state: tauri::State<'_, AppState>,
    path: String,
) -> Result<(), String> {
    let guard = state.settings.lock().map_err(|e| e.to_string())?;
    #[cfg(windows)]
    {
        if guard.scoreboard.width <= 0 || guard.scoreboard.height <= 0 {
            return Err("Set the scoreboard region first".to_string());
        }
        scoreboard::save_region_png(&guard.scoreboard, &std::path::PathBuf::from(path))
    }
    #[cfg(not(windows))]
    {
        let _ = (&guard, path);
        Err("Scoreboard previews are only available on Windows".to_string())
    }
}

#[tauri::command]
fn set_loopback_meter(
    app: AppHandle,
    state: tauri::State<'_, AppState>,
    enabled: bool,
    threshold: Option<f32>,
) -> Result<(), String> {
    audio::set_loopback_enabled(&state.loopback, enabled);
    if let Some(t) = threshold {
        audio::set_loopback_threshold(&state.loopback, t);
    }
    if enabled {
        audio::ensure_loopback_monitor(&app, Arc::clone(&state.loopback));
    }
    Ok(())
}

#[tauri::command]
fn clear_logs(state: tauri::State<'_, AppState>) -> Result<(), String> {
    state
        .logs
        .lock()
        .map(|mut g| g.clear())
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn get_kickoff_alert() -> overlay_win32::KickoffAlertPayload {
    overlay_win32::current_kickoff_alert()
}

#[tauri::command]
async fn test_kickoff_vignette(app: AppHandle, state: tauri::State<'_, AppState>) -> Result<(), String> {
    let (procs, mut kw, sounds) = {
        let guard = state.settings.lock().map_err(|e| e.to_string())?;
        let procs = guard
            .game_profiles
            .iter()
            .find(|p| p.id == guard.active_game_profile_id)
            .or_else(|| guard.game_profiles.first())
            .map(|p| p.process_names.clone())
            .unwrap_or_default();
        (procs, guard.kickoff_warning.clone(), guard.sounds.clone())
    };
    kw.clamp();
    let monitor_rect = sender_win32::find_game_window(&procs)
        .map(|info| info.monitor_rect)
        .or_else(|| {
            app.get_webview_window("main")
                .and_then(|w| w.current_monitor().ok().flatten())
                .or_else(|| app.primary_monitor().ok().flatten())
                .map(|m| {
                    let p = m.position();
                    let s = m.size();
                    (p.x, p.y, s.width as i32, s.height as i32)
                })
        })
        .unwrap_or((0, 0, 1920, 1080));

    let app_for_show = app.clone();
    let kw_for_show = kw.clone();
    let _ = tauri::async_runtime::spawn_blocking(move || {
        overlay_win32::trigger_kickoff_vignette(&app_for_show, monitor_rect, &kw_for_show);
    })
    .await;

    if kw.vignette_play_chime {
        audio::play_native_chime(ChimeKind::AppEnabled, &sounds);
    }

    static TEST_GEN: AtomicU64 = AtomicU64::new(0);
    let gen = TEST_GEN.fetch_add(1, Ordering::Relaxed) + 1;
    let wait_ms = kw.vignette_duration_ms + 120;
    std::thread::spawn(move || {
        std::thread::sleep(std::time::Duration::from_millis(wait_ms));
        if TEST_GEN.load(Ordering::Relaxed) == gen {
            overlay_win32::clear_kickoff_vignette(&app);
        }
    });
    Ok(())
}

/// Builds the tray icon around the enable/pause entry that `AppState` keeps for relabelling.
fn setup_tray(app: &AppHandle, toggle_item: tauri::menu::MenuItem<tauri::Wry>) -> tauri::Result<()> {
    let open_item = MenuItemBuilder::with_id("open", "Open QuickRelay").build(app)?;
    let channel_item = MenuItemBuilder::with_id("channel", "Switch Chat Channel").build(app)?;
    let next_preset = MenuItemBuilder::with_id("next_preset", "Next Preset").build(app)?;
    let prev_preset = MenuItemBuilder::with_id("prev_preset", "Previous Preset").build(app)?;
    let lock_overlays = MenuItemBuilder::with_id("lock_overlays", "Toggle Overlay Lock").build(app)?;
    let wizard_item = MenuItemBuilder::with_id("wizard", "Setup Wizard").build(app)?;
    let exit_item = MenuItemBuilder::with_id("exit", "Exit QuickRelay").build(app)?;

    let menu = MenuBuilder::new(app)
        .item(&open_item)
        .separator()
        .item(&toggle_item)
        .item(&channel_item)
        .item(&next_preset)
        .item(&prev_preset)
        .item(&lock_overlays)
        .separator()
        .item(&wizard_item)
        .item(&exit_item)
        .build()?;

    let mut builder = TrayIconBuilder::with_id("main-tray")
        .menu(&menu)
        // Left-click opens the window; menu bookkeeping only happens while the menu is open, so the
        // current state of checkable items is pushed explicitly after each action instead.
        .show_menu_on_left_click(false)
        .tooltip("QuickRelay")
        .on_tray_icon_event(|tray, event| {
            if let tauri::tray::TrayIconEvent::Click {
                button: tauri::tray::MouseButton::Left,
                button_state: tauri::tray::MouseButtonState::Up,
                ..
            } = event
            {
                let app = tray.app_handle();
                if let Some(w) = app.get_webview_window("main") {
                    let _ = w.show();
                    let _ = w.set_focus();
                }
            }
        })
        .on_menu_event(|app, event| match event.id().as_ref() {
            "open" => {
                if let Some(w) = app.get_webview_window("main") {
                    let _ = w.show();
                    let _ = w.set_focus();
                }
            }
            "wizard" => {
                if let Some(w) = app.get_webview_window("main") {
                    let _ = w.show();
                    let _ = w.set_focus();
                }
                let _ = app.emit("quickrelay://navigate", "wizard");
            }
            "toggle" => {
                let state = app.state::<AppState>();
                let snapshot = {
                    let mut g = state.settings.lock().unwrap();
                    g.enabled = !g.enabled;
                    g.clone()
                };
                let _ = state.storage.save_settings(&snapshot);
                let ctrl_count = state.runtime.controllers.lock().map(|c| c.len()).unwrap_or(0);
                let fg = state.runtime.game_foreground.load(Ordering::Relaxed);
                sync_overlay_windows(app, &snapshot, fg);
                emit_status_from_settings(app, &snapshot, ctrl_count, fg);
                // The window is likely hidden behind the game right now, so announce natively.
                audio::play_native_chime(
                    if snapshot.enabled {
                        ChimeKind::AppEnabled
                    } else {
                        ChimeKind::AppDisabled
                    },
                    &snapshot.sounds,
                );
                refresh_tray_icon(app, &snapshot);
            }
            "channel" => {
                let state = app.state::<AppState>();
                let snapshot = {
                    let mut g = state.settings.lock().unwrap();
                    if !g.enabled_channels.is_empty() {
                        let idx = g
                            .enabled_channels
                            .iter()
                            .position(|c| *c == g.current_channel)
                            .unwrap_or(0);
                        g.current_channel = g.enabled_channels[(idx + 1) % g.enabled_channels.len()];
                    }
                    g.clone()
                };
                let _ = state.storage.save_settings(&snapshot);
                let ctrl_count = state.runtime.controllers.lock().map(|c| c.len()).unwrap_or(0);
                let fg = state.runtime.game_foreground.load(Ordering::Relaxed);
                emit_status_from_settings(app, &snapshot, ctrl_count, fg);
                let kind = match snapshot.current_channel {
                    ChatChannel::Public => ChimeKind::ChannelPublic,
                    ChatChannel::Team => ChimeKind::ChannelTeam,
                    ChatChannel::Party => ChimeKind::ChannelParty,
                };
                audio::play_native_chime(kind, &snapshot.sounds);
            }
            "next_preset" | "prev_preset" => {
                let delta: isize = if event.id().as_ref() == "next_preset" { 1 } else { -1 };
                let state = app.state::<AppState>();
                let snapshot = {
                    let mut g = state.settings.lock().unwrap();
                    let enabled: Vec<String> = g
                        .presets
                        .iter()
                        .filter(|p| p.enabled)
                        .map(|p| p.id.clone())
                        .collect();
                    if !enabled.is_empty() {
                        let cur = enabled
                            .iter()
                            .position(|id| id == &g.active_preset_id)
                            .unwrap_or(0) as isize;
                        let next = ((cur + delta).rem_euclid(enabled.len() as isize)) as usize;
                        g.active_preset_id = enabled[next].clone();
                    }
                    g.clone()
                };
                let _ = state.storage.save_settings(&snapshot);
                let ctrl_count = state.runtime.controllers.lock().map(|c| c.len()).unwrap_or(0);
                let fg = state.runtime.game_foreground.load(Ordering::Relaxed);
                emit_status_from_settings(app, &snapshot, ctrl_count, fg);
                audio::play_native_chime(ChimeKind::PresetSwitch, &snapshot.sounds);
                refresh_tray_icon(app, &snapshot);
            }
            "lock_overlays" => {
                let state = app.state::<AppState>();
                let snapshot = {
                    let mut g = state.settings.lock().unwrap();
                    g.overlays.locked = !g.overlays.locked;
                    g.clone()
                };
                let _ = state.storage.save_settings(&snapshot);
                let fg = state.runtime.game_foreground.load(Ordering::Relaxed);
                sync_overlay_windows(app, &snapshot, fg);
            }
            "exit" => {
                app.exit(0);
            }
            _ => {}
        });

    if let Some(icon) = app.default_window_icon().cloned() {
        builder = builder.icon(icon);
    }

    builder.build(app)?;
    Ok(())
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let mut builder = tauri::Builder::default();
    // Must be registered first: a second launch focuses the existing tray instance instead of
    // starting a second input poller that would double-send chat messages.
    #[cfg(desktop)]
    {
        builder = builder.plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| {
            if let Some(w) = app.get_webview_window("main") {
                let _ = w.show();
                let _ = w.unminimize();
                let _ = w.set_focus();
            }
        }));
    }

    builder
        .plugin(tauri_plugin_dialog::init())
        .setup(|app| {
            let data_dir = config::resolve_data_dir(app.handle());
            let storage = StorageManager::new(data_dir);
            let settings_val = storage.load_or_init().unwrap_or_default();
            let launch_minimized = settings_val.launch_minimized;
            let loopback_on = settings_val.loopback_meter.enabled;

            let settings = Arc::new(Mutex::new(settings_val.clone()));
            let logs = Arc::new(Mutex::new(VecDeque::with_capacity(MAX_LOGS)));
            push_log(&logs, "QuickRelay started.");
            if config::is_portable() {
                push_log(&logs, "Running in portable mode (data stored beside the executable).");
            }

            let history = Arc::new(Mutex::new(storage.load_history().unwrap_or_default()));
            let loopback = Arc::new(LoopbackState::default());
            audio::set_loopback_enabled(&loopback, loopback_on);
            audio::set_loopback_threshold(&loopback, settings_val.loopback_meter.threshold);

            let logs_for_thread = Arc::clone(&logs);
            let runtime = InputRuntime::spawn(
                app.handle().clone(),
                Arc::clone(&settings),
                Arc::clone(&history),
                StorageManager::new(storage.root_dir().to_path_buf()),
                Arc::new(move |msg| push_log(&logs_for_thread, msg)),
            );
            let runtime_config = Arc::clone(&runtime.runtime_config);

            // Reads the scoreboard from the screen for `{score}` / `{clock}` and match tracking.
            scoreboard::spawn_sampler(app.handle().clone(), Arc::clone(&settings));

            // Lets keyboard triggers tell "the QuickRelay window is focused" apart from the game.
            #[cfg(windows)]
            if let Some(win) = app.get_webview_window("main") {
                if let Ok(hwnd) = win.hwnd() {
                    sender_win32::set_own_window_handle(hwnd.0 as isize);
                }
            }

            let toggle_item = MenuItemBuilder::with_id(
                "toggle",
                if settings_val.enabled {
                    "Pause QuickRelay"
                } else {
                    "Enable QuickRelay"
                },
            )
            .build(app.handle())?;

            app.manage(AppState {
                settings: Arc::clone(&settings),
                storage,
                runtime,
                logs,
                runtime_config,
                history,
                loopback: Arc::clone(&loopback),
                save_generation: Arc::new(AtomicU64::new(0)),
                save_released: Arc::new(AtomicU64::new(0)),
                tray_enabled: Arc::new(AtomicBool::new(settings_val.enabled)),
                toggle_item: Some(toggle_item.clone()),
            });

            if loopback_on {
                audio::ensure_loopback_monitor(app.handle(), loopback);
            }

            setup_tray(app.handle(), toggle_item)?;
            refresh_tray_icon(app.handle(), &settings_val);
            sync_overlay_windows(app.handle(), &settings_val, false);

            if launch_minimized {
                if let Some(win) = app.get_webview_window("main") {
                    let _ = win.hide();
                }
            }

            Ok(())
        })
        .on_window_event(|window, event| {
            let label = window.label();
            if label == "main" {
                if let WindowEvent::CloseRequested { api, .. } = event {
                    api.prevent_close();
                    let _ = window.hide();
                }
            } else if label.starts_with("overlay-") && label != "overlay-vignette" && !region_picker::is_picker(label) {
                if let WindowEvent::Moved(pos) = event {
                    let app = window.app_handle().clone();
                    let label_owned = label.to_string();
                    let state = app.state::<AppState>();
                    if let Ok(mut guard) = state.settings.lock() {
                        update_overlay_position_from_physical(
                            &app,
                            &label_owned,
                            pos.x,
                            pos.y,
                            &mut guard,
                            false,
                        );
                    }
                    // Outline the overlay where it actually is, not only where it was last saved.
                    overlay_win32::refresh_snap_guides(&app);
                    static MOVE_GEN: AtomicU64 = AtomicU64::new(0);
                    let gen = MOVE_GEN.fetch_add(1, Ordering::Relaxed) + 1;
                    std::thread::spawn(move || {
                        std::thread::sleep(std::time::Duration::from_millis(160));
                        if MOVE_GEN.load(Ordering::Relaxed) != gen || overlay_win32::is_left_button_down() {
                            return;
                        }
                        if let Some(win) = app.get_webview_window(&label_owned) {
                            if let Ok(pos) = win.outer_position() {
                                let state = app.state::<AppState>();
                                let overlays_snapshot = if let Ok(mut guard) = state.settings.lock() {
                                    if update_overlay_position_from_physical(
                                        &app,
                                        &label_owned,
                                        pos.x,
                                        pos.y,
                                        &mut guard,
                                        true,
                                    ) {
                                        let _ = state.storage.save_settings(&guard);
                                        Some(guard.overlays.clone())
                                    } else {
                                        None
                                    }
                                } else {
                                    None
                                };
                                if let Some(overlays) = overlays_snapshot {
                                    let _ = app.emit("quickrelay://overlays-updated", &overlays);
                                    overlay_win32::refresh_snap_guides(&app);
                                }
                            }
                        }
                    });
                }
            }
        })
        .invoke_handler(tauri::generate_handler![
            get_app_state,
            get_settings,
            pick_scoreboard_region,
            finish_scoreboard_region,
            scoreboard_status,
            test_scoreboard,
            save_scoreboard_preview,
            begin_settings_save,
            save_settings,
            set_app_enabled,
            create_preset,
            save_preset,
            duplicate_preset,
            delete_preset,
            reorder_presets,
            set_active_preset,
            export_presets,
            export_presets_to_file,
            save_background_media,
            save_sound_effect,
            import_presets,
            save_game_profile,
            delete_game_profile,
            list_controllers,
            start_input_recording,
            cancel_input_recording,
            test_send_chat,
            set_overlays_locked,
            preview_overlay_settings,
            snap_guide_layout,
            snap_guide_window_report,
            reset_overlay_positions,
            list_backups,
            restore_backup,
            delete_backup,
            open_backup_folder,
            reset_session_score,
            get_session_history,
            export_session_csv_to_file,
            get_share_code,
            is_autostart_enabled,
            set_loopback_meter,
            get_logs,
            clear_logs,
            get_kickoff_alert,
            test_kickoff_vignette,
        ])
        .run(tauri::generate_context!())
        .expect("error while running QuickRelay");
}




