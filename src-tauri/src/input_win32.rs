use crate::input_fsm::{CounterKeyEvent, FsmEffect, InputFsm, MenuFsmPhase, RawInputEvent};
use crate::models::{ApplicationSettings, DeviceType, KeyboardTriggerScope};
use crate::config::AppRuntimeConfig;
use crate::models::SessionHistory;
use crate::storage::StorageManager;
use crate::sender_win32::{
    get_foreground_process_name, is_own_window_foreground, send_chat_message, vk_from_key_name,
};

/// True when keyboard triggers may fire for the current foreground window.
pub fn keyboard_triggers_allowed(scope: KeyboardTriggerScope, game_foreground: bool) -> bool {
    match scope {
        KeyboardTriggerScope::GameOnly => game_foreground,
        KeyboardTriggerScope::GameOrQuickRelay => game_foreground || is_own_window_foreground(),
        KeyboardTriggerScope::Global => true,
    }
}



#[derive(Default)]
struct PollState {
    xi_connected: [bool; 4],
    mm_connected: [bool; 4],
    last_probe_ms: u64,
}
use serde::Serialize;
use std::collections::HashSet;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};
use tauri::{AppHandle, Emitter, Manager};

#[cfg(windows)]
use windows::Win32::Media::Multimedia::{joyGetPosEx, JOYINFOEX, JOY_RETURNBUTTONS, JOY_RETURNPOV};
#[cfg(windows)]
use windows::Win32::UI::Input::KeyboardAndMouse::GetAsyncKeyState;
#[cfg(windows)]
use windows::Win32::UI::Input::XboxController::{
    XInputGetState, XINPUT_GAMEPAD_A, XINPUT_GAMEPAD_B, XINPUT_GAMEPAD_BACK,
    XINPUT_GAMEPAD_DPAD_DOWN, XINPUT_GAMEPAD_DPAD_LEFT, XINPUT_GAMEPAD_DPAD_RIGHT,
    XINPUT_GAMEPAD_DPAD_UP, XINPUT_GAMEPAD_LEFT_SHOULDER, XINPUT_GAMEPAD_LEFT_THUMB,
    XINPUT_GAMEPAD_RIGHT_SHOULDER, XINPUT_GAMEPAD_RIGHT_THUMB, XINPUT_GAMEPAD_START,
    XINPUT_GAMEPAD_X, XINPUT_GAMEPAD_Y, XINPUT_STATE,
};

#[derive(Debug, Clone, Serialize)]
pub struct ControllerInfo {
    pub id: String,
    pub name: String,
    pub backend: String,
    pub connected: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct RecordedInputPayload {
    pub device_type: DeviceType,
    pub input_code: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct StatusChangedPayload {
    pub enabled: bool,
    pub active_preset_id: String,
    pub active_preset_name: String,
    pub current_channel: String,
    pub game_foreground: bool,
    pub foreground_process: Option<String>,
    pub controllers_connected: usize,
}

#[derive(Debug, Clone, Serialize)]
pub struct SendFeedbackPayload {
    pub ok: bool,
    pub message: String,
}

pub struct InputRuntime {
    pub recording_active: Arc<AtomicBool>,
    pub controllers: Arc<Mutex<Vec<ControllerInfo>>>,
    pub game_foreground: Arc<AtomicBool>,
    pub runtime_config: Arc<AppRuntimeConfig>,
    /// True while the panic hotkey watcher is running, so it is not restarted on every press.
    pub panic_hotkey_active: Arc<AtomicBool>,
    /// Set when the panic key fires, so the UI can show why QuickRelay went quiet.
    pub panicked: Arc<AtomicBool>,
}

impl InputRuntime {
    pub fn spawn(
        app: AppHandle,
        settings: Arc<Mutex<ApplicationSettings>>,
        history: Arc<Mutex<SessionHistory>>,
        history_storage: StorageManager,
        log_fn: Arc<dyn Fn(&str) + Send + Sync>,
    ) -> Self {
        let recording_active = Arc::new(AtomicBool::new(false));
        let controllers = Arc::new(Mutex::new(Vec::<ControllerInfo>::new()));
        let game_foreground = Arc::new(AtomicBool::new(false));

        let rec_clone = Arc::clone(&recording_active);
        let ctrl_clone = Arc::clone(&controllers);
        let fg_clone = Arc::clone(&game_foreground);
        let runtime_config = Arc::new(AppRuntimeConfig::default());
        let runtime_config_for_thread = Arc::clone(&runtime_config);
        let panic_hotkey_active = Arc::new(AtomicBool::new(false));
        let panic_hotkey_for_thread = Arc::clone(&panic_hotkey_active);
        let panicked = Arc::new(AtomicBool::new(false));
        let panicked_for_thread = Arc::clone(&panicked);

        thread::spawn(move || {
            let panicked_barrier = panicked_for_thread;
            let panic_hotkey_active = panic_hotkey_for_thread;
            let start = Instant::now();
            let mut fsm = InputFsm::new();
            let mut prev_down: HashSet<(DeviceType, String)> = HashSet::new();
            let mut prev_fg = false;
            let mut prev_ctrl_count = usize::MAX;
            let mut prev_counter_down: HashSet<u16> = HashSet::new();
            let mut poll_state = PollState::default();
            let mut last_fg_check: u64 = 0;
            let mut cached_fg: (Option<String>, bool) = (None, false);
            // Latched keys from the current poll iteration. They are part of `prev_down` when the next
            // iteration runs, so a poll that lands mid-save cannot re-host a press that was already handled.
            let mut handled_down: Vec<(DeviceType, String)> = Vec::new();
            let mut prev_keyboard_allowed = false;
            let mut prev_panic_down = false;
            let mut prev_hold_bucket: Option<i32> = Some(0);
            let mut prev_score = settings.lock().map(|s| s.session_counter.score).unwrap_or(0);

            loop {
                let now_ms = start.elapsed().as_millis() as u64;
                let mut current_down: HashSet<(DeviceType, String)> = HashSet::new();
                let mut detected_ctrls: Vec<ControllerInfo> = Vec::new();

                // Disconnected controller slots are expensive to query (XInput/WinMM can block
                // for milliseconds each), so only re-probe empty slots every 2 seconds.
                let probe = now_ms.saturating_sub(poll_state.last_probe_ms) >= 2000;
                if probe {
                    poll_state.last_probe_ms = now_ms;
                }
                poll_xinput(&mut current_down, &mut detected_ctrls, &mut poll_state, probe);
                // WinMM usually mirrors XInput pads (duplicate input); only use it as a fallback.
                if !poll_state.xi_connected.iter().any(|c| *c) {
                    poll_winmm(&mut current_down, &mut detected_ctrls, &mut poll_state, probe);
                }

                let (counter_armed, fg_process, is_fg, bound_keys, keyboard_allowed) = {
                    let guard = settings.lock().unwrap();
                    // Foreground process lookup opens a process handle; 5x per second is plenty.
                    if now_ms.saturating_sub(last_fg_check) >= 200 {
                        last_fg_check = now_ms;
                        let fg_proc = get_foreground_process_name();
                        let active_profile = guard
                            .game_profiles
                            .iter()
                            .find(|p| p.id == guard.active_game_profile_id)
                            .or_else(|| guard.game_profiles.first());
                        let fg_match = match (&fg_proc, active_profile) {
                            (Some(name), Some(prof)) => prof
                                .process_names
                                .iter()
                                .any(|p| p.eq_ignore_ascii_case(name)),
                            _ => false,
                        };
                        cached_fg = (fg_proc, fg_match);
                    }
                    let fg_proc = cached_fg.0.clone();
                    let fg_match = cached_fg.1;
                    let mut keys: Vec<String> = guard
                        .bindings
                        .iter()
                        .filter(|b| b.enabled && b.device_type == DeviceType::Keyboard)
                        .map(|b| b.input_code.clone())
                        .collect();
                    for preset in &guard.presets {
                        if let Some(ref sc) = preset.recall_shortcut {
                            if sc.enabled && sc.device_type == DeviceType::Keyboard {
                                keys.push(sc.input_code.clone());
                            }
                        }
                    }
                    let keyboard_allowed =
                        keyboard_triggers_allowed(guard.keyboard_trigger_scope, fg_match);
                    (
                        guard.session_counter.armed,
                        fg_proc,
                        fg_match,
                        keys,
                        keyboard_allowed,
                    )
                };

                // Keyboard triggers only fire while their scope allows it. Keys that become allowed while
                // held still count as held, so leaving the game with W held cannot fire a "W" binding on return.
                let recording = rec_clone.load(Ordering::Relaxed);
                if keyboard_allowed || prev_keyboard_allowed {
                    poll_keyboard(&bound_keys, recording, &mut current_down);
                }
                prev_keyboard_allowed = keyboard_allowed;

                // Panic key: polled straight from the OS so it works even while the rest of the loop
                // is holding off for a save or an input recording, and regardless of the trigger scope.
                let panic_vk = {
                    let guard = settings.lock().unwrap();
                    vk_from_key_name(&guard.panic_key)
                };
                if let Some(vk) = panic_vk {
                    if watch_panic_key(vk, &mut prev_panic_down, &panic_hotkey_active) {
                        panicked_barrier.store(true, Ordering::Relaxed);
                        perform_panic(&app, &settings, &log_fn);
                    }
                } else {
                    prev_panic_down = false;
                }

                if let Ok(mut c_guard) = ctrl_clone.lock() {
                    *c_guard = detected_ctrls.clone();
                }

                // Handle Listen recording mode.
                if rec_clone.load(Ordering::Relaxed) {
                    if let Some((dev, code)) = current_down.difference(&prev_down).next().cloned() {
                        rec_clone.store(false, Ordering::Relaxed);
                        let _ = app.emit(
                            "quickrelay://input-recorded",
                            RecordedInputPayload {
                                device_type: dev,
                                input_code: code,
                            },
                        );
                    }
                    prev_down = current_down;
                    thread::sleep(Duration::from_millis(8));
                    continue;
                }

                fsm.game_is_foreground = is_fg;

                // While the region selector covers the screen, the user is dragging a box rather than
                // playing. Ignore triggers without losing track of what is held, so the click that
                // starts the selection cannot also fire a chat and a held key is not replayed after.
                if crate::region_picker::is_picking() {
                    prev_down = current_down;
                    handled_down.clear();
                    thread::sleep(Duration::from_millis(8));
                    continue;
                }

                // While a save is in flight the UI already shows the new settings but the shared state
                // (and the config on disk) is still the previous one. Skip input handling for this poll,
                // but keep `prev_down` current so a press held across the save is not replayed afterwards.
                if runtime_config_for_thread
                    .saving_in_progress
                    .load(Ordering::Relaxed)
                {
                    prev_down = current_down;
                    handled_down.clear();
                    thread::sleep(Duration::from_millis(8));
                    continue;
                }

                let held_from_this_poll = handled_down.clone();
                let was_down = |dev: &DeviceType, code: &str| {
                    prev_down.contains(&(*dev, code.to_string()))
                        || held_from_this_poll.contains(&(*dev, code.to_string()))
                };
                let newly_pressed: Vec<(DeviceType, String)> = current_down
                    .iter()
                    .filter(|(dev, code)| !was_down(dev, code))
                    .cloned()
                    .collect();
                let newly_released: Vec<(DeviceType, String)> = prev_down
                    .iter()
                    .filter(|(dev, code)| !current_down.contains(&(*dev, code.clone())))
                    .cloned()
                    .collect();

                let mut all_effects: Vec<FsmEffect> = Vec::new();
                {
                    let mut s_guard = settings.lock().unwrap();

                    // One physical trigger should not act twice. A binding marked `repeats` may be the
                    // only directional binding on a device (for example a single controller button bound
                    // to Down); if that same press already sent a message, it cannot also count as the
                    // second press of the menu. Cancel the pending category and require a fresh press.
                    let mut fired_send = false;
                    for (dev, code) in newly_pressed {
                        let repeats = s_guard.bindings.iter().any(|b| {
                            b.enabled
                                && b.device_type == dev
                                && b.input_code.eq_ignore_ascii_case(&code)
                                && b.repeats
                        });
                        if repeats && fired_send && fsm.phase_awaits_second_press() {
                            all_effects.push(FsmEffect::FsmStateChanged {
                                phase: MenuFsmPhase::Idle,
                            });
                            all_effects.extend(fsm.handle_event(
                                RawInputEvent::ForcePhase(MenuFsmPhase::Idle),
                                now_ms,
                                &mut s_guard,
                            ));
                        }
                        let press_effects = fsm.handle_event(
                            RawInputEvent::ButtonDown {
                                device_type: dev,
                                code: code.clone(),
                            },
                            now_ms,
                            &mut s_guard,
                        );
                        if press_effects
                            .iter()
                            .any(|e| matches!(e, FsmEffect::SendChat { .. }))
                        {
                            fired_send = true;
                        }
                        all_effects.extend(press_effects);
                    }
                    for (dev, code) in newly_released {
                        all_effects.extend(fsm.handle_event(
                            RawInputEvent::ButtonUp {
                                device_type: dev,
                                code,
                            },
                            now_ms,
                            &mut s_guard,
                        ));
                    }

                    if counter_armed {
                        for ev in poll_counter_keys(&mut prev_counter_down) {
                            all_effects.extend(fsm.handle_event(
                                RawInputEvent::CounterKey(ev),
                                now_ms,
                                &mut s_guard,
                            ));
                        }
                    } else {
                        // Disarmed: forget held keys so the next arming starts from a fresh baseline.
                        prev_counter_down.clear();
                    }

                    all_effects.extend(fsm.handle_event(RawInputEvent::Tick, now_ms, &mut s_guard));

                    // Hold feedback for the preview overlay. Rounded to 5% so a long hold emits a
                    // couple of dozen small events instead of hundreds, and nothing at all when idle.
                    let hold = fsm.hold_progress(now_ms, s_guard.hold_threshold_ms);
                    let hold_bucket = hold.map(|p| (p * 20.0).round() as i32);
                    if hold_bucket != prev_hold_bucket {
                        prev_hold_bucket = hold_bucket;
                        let _ = app.emit(
                            "quickrelay://hold-progress",
                            serde_json::json!({ "progress": hold }),
                        );
                    }
                }

                // Execute side effects outside settings lock.
                for effect in all_effects {
                    match effect {
                        FsmEffect::SendChat { text, channel, .. } => {
                            let profile = {
                                let guard = settings.lock().unwrap();
                                guard
                                    .game_profiles
                                    .iter()
                                    .find(|p| p.id == guard.active_game_profile_id)
                                    .or_else(|| guard.game_profiles.first())
                                    .cloned()
                            };
                            if let Some(prof) = profile {
                                match send_chat_message(&prof, channel, &text) {
                                    Ok(()) => {
                                        let _ = app.emit(
                                            "quickrelay://send-result",
                                            SendFeedbackPayload {
                                                ok: true,
                                                message: format!("Sent via {:?} channel", channel),
                                            },
                                        );
                                    }
                                    Err(err) => {
                                        log_fn(&format!("Send failed: {err}"));
                                        let _ = app.emit(
                                            "quickrelay://send-result",
                                            SendFeedbackPayload {
                                                ok: false,
                                                message: err,
                                            },
                                        );
                                    }
                                }
                            }
                        }
                        FsmEffect::SendBlocked { reason } => {
                            let message = format!("Blocked: {:?}", reason);
                            log_fn(&message);
                            let _ = app.emit(
                                "quickrelay://send-result",
                                SendFeedbackPayload { ok: false, message },
                            );
                        }
                        FsmEffect::FsmStateChanged { phase } => {
                            let (preview_enabled, locked) = {
                                let g = settings.lock().unwrap();
                                (g.overlays.preview.enabled, g.overlays.locked)
                            };
                            if preview_enabled && locked {
                                crate::overlay_win32::set_preview_visible(
                                    &app,
                                    phase != MenuFsmPhase::Idle,
                                );
                            }
                            let _ = app.emit("quickrelay://fsm-state", phase);
                        }
                        FsmEffect::AppEnabledChanged { .. } => {
                            let s_snap = settings.lock().unwrap().clone();
                            if s_snap.overlays.hide_when_paused {
                                crate::overlay_win32::sync_overlay_windows(&app, &s_snap, is_fg);
                            }
                            emit_status(&app, &settings, is_fg, fg_process.clone(), detected_ctrls.len());
                        }
                        FsmEffect::ChannelChanged { .. }
                        | FsmEffect::ActivePresetChanged { .. } => {
                            emit_status(&app, &settings, is_fg, fg_process.clone(), detected_ctrls.len());
                        }
                        FsmEffect::CounterChanged {
                            score,
                            armed,
                            pending_sign,
                            pending_digits,
                        } => {
                            let _ = app.emit(
                                "quickrelay://counter-changed",
                                serde_json::json!({
                                    "score": score,
                                    "armed": armed,
                                    "pending_sign": pending_sign,
                                    "pending_digits": pending_digits,
                                }),
                            );
                            // A committed adjustment is one recorded match (win/loss/tie). Record it, then
                            // drop the history lock before emitting so overlays that call back into commands
                            // can never block on it.
                            if !armed && score != prev_score {
                                {
                                    let mut history_guard = history.lock().unwrap();
                                    // Always settings before history, never the reverse.
                                    let (preset_name, game_profile) = {
                                        let g = settings.lock().unwrap();
                                        let preset = g
                                            .presets
                                            .iter()
                                            .find(|p| p.id == g.active_preset_id)
                                            .map(|p| p.name.clone())
                                            .unwrap_or_default();
                                        let profile = g
                                            .game_profiles
                                            .iter()
                                            .find(|p| p.id == g.active_game_profile_id)
                                            .map(|p| p.name.clone())
                                            .unwrap_or_default();
                                        (preset, profile)
                                    };
                                    history_guard.record(
                                        score - prev_score,
                                        score,
                                        &preset_name,
                                        &game_profile,
                                    );
                                    if let Err(err) = history_storage.save_history(&history_guard) {
                                        log_fn(&format!("Could not save session history: {err}"));
                                    }
                                }
                                let _ = app.emit("quickrelay://history-changed", ());
                            }
                            prev_score = score;
                        }
                        FsmEffect::PlayChime(kind) => {
                            // Inside a match on the game the main window is hidden behind it, so its
                            // WebAudio chime is never heard. Play the built-in chime natively instead;
                            // outside the game the window plays it (including custom sound files).
                            if is_fg {
                                let sounds = settings.lock().map(|g| g.sounds.clone()).ok();
                                if let Some(sounds) = sounds {
                                    crate::audio::play_native_chime(kind, &sounds);
                                }
                            } else {
                                let _ = app.emit("quickrelay://chime", kind);
                            }
                        }
                    }
                }

                if is_fg != prev_fg || detected_ctrls.len() != prev_ctrl_count {
                    let fg_changed = is_fg != prev_fg;
                    prev_fg = is_fg;
                    prev_ctrl_count = detected_ctrls.len();
                    fg_clone.store(is_fg, Ordering::Relaxed);
                    if fg_changed {
                        let s_snap = settings.lock().unwrap().clone();
                        if s_snap.overlays.only_show_in_game {
                            crate::overlay_win32::sync_overlay_windows(&app, &s_snap, is_fg);
                        }
                    }
                    emit_status(&app, &settings, is_fg, fg_process, detected_ctrls.len());
                }

                handled_down = current_down.into_iter().collect();
                prev_down = handled_down.iter().cloned().collect();
                let _ = MenuFsmPhase::Idle;
                thread::sleep(Duration::from_millis(8));
            }
        });

        Self {
            recording_active,
            controllers,
            game_foreground,
            runtime_config,
            panic_hotkey_active,
            panicked,
        }
    }
}

/// Raw "is this key down right now" that ignores the trigger scope. The high bit of
/// `GetAsyncKeyState` is the live pressed state; the low bit is per-call noise and must be masked off
/// or the panic key would look held or released at random.
#[cfg(windows)]
fn raw_key_down(vk: u16) -> bool {
    unsafe { (GetAsyncKeyState(vk as i32) as u16 & 0x8000) != 0 }
}

#[cfg(not(windows))]
fn raw_key_down(_vk: u16) -> bool {
    false
}

/// Hides the window, hides the overlays and pauses QuickRelay. Pausing is deliberately done
/// non-persistently: after a panic you expect to press a key to come back, and reloading the app
/// should not leave it silently disabled.
fn perform_panic(
    app: &AppHandle,
    settings: &Arc<Mutex<ApplicationSettings>>,
    log_fn: &Arc<dyn Fn(&str) + Send + Sync>,
) {
    if let Some(win) = app.get_webview_window("main") {
        let _ = win.hide();
    }
    let snapshot = {
        let mut guard = settings.lock().unwrap();
        guard.enabled = false;
        guard.clone()
    };
    crate::overlay_win32::sync_overlay_windows(app, &snapshot, false);
    crate::refresh_tray_icon(app, &snapshot);
    let _ = app.emit("quickrelay://panic", ());
    log_fn("Panic key pressed: window hidden and QuickRelay paused.");
}

/// Registers `vk` as a system-wide hotkey while the panic key is held. Once registered, Windows
/// delivers the key only to QuickRelay, so it never reaches the game's chat box. The watcher also
/// unregisters it on release, so the key behaves normally again afterwards.
fn ensure_panic_hotkey(active: &Arc<AtomicBool>, vk: u16) {
    if active.swap(true, Ordering::Relaxed) {
        return;
    }
    let active = Arc::clone(active);
    thread::spawn(move || {
        #[cfg(windows)]
        {
            use windows::Win32::UI::Input::KeyboardAndMouse::{
                RegisterHotKey, UnregisterHotKey, MOD_NOREPEAT,
            };
            const PANIC_HOTKEY_ID: i32 = 0x5150;
            unsafe {
                // No window handle: the WM_HOTKEY message is simply never delivered, which is the
                // point. Registration only needs to make Windows stop routing the key elsewhere.
                if RegisterHotKey(None, PANIC_HOTKEY_ID, MOD_NOREPEAT, vk as u32).is_ok() {
                    while raw_key_down(vk) {
                        thread::sleep(Duration::from_millis(20));
                    }
                    let _ = UnregisterHotKey(None, PANIC_HOTKEY_ID);
                }
                // If another program already owns this combo, registration fails. Nothing else to do:
                // the panic action itself already ran, only the masking of the key is unavailable.
            }
        }
        active.store(false, Ordering::Relaxed);
    });
}

/// Returns true exactly once per physical press of the panic key.
fn watch_panic_key(vk: u16, prev_down: &mut bool, hotkey_active: &Arc<AtomicBool>) -> bool {
    let down_now = raw_key_down(vk);
    let fired = down_now && !*prev_down;
    if fired {
        ensure_panic_hotkey(hotkey_active, vk);
    }
    *prev_down = down_now;
    fired
}

fn emit_status(
    app: &AppHandle,
    settings: &Arc<Mutex<ApplicationSettings>>,
    game_foreground: bool,
    foreground_process: Option<String>,
    controllers_connected: usize,
) {
    if let Ok(guard) = settings.lock() {
        let active_preset = guard
            .presets
            .iter()
            .find(|p| p.id == guard.active_preset_id);
        let preset_name = active_preset
            .map(|p| p.name.clone())
            .unwrap_or_else(|| "None".to_string());
        let effective_channel = active_preset
            .map(|p| p.default_channel.resolve(guard.current_channel))
            .unwrap_or(guard.current_channel);
        let _ = app.emit(
            "quickrelay://status-changed",
            StatusChangedPayload {
                enabled: guard.enabled,
                active_preset_id: guard.active_preset_id.clone(),
                active_preset_name: preset_name,
                current_channel: format!("{:?}", effective_channel),
                game_foreground,
                foreground_process,
                controllers_connected,
            },
        );
    }
}

#[cfg(windows)]
fn poll_xinput(
    down: &mut HashSet<(DeviceType, String)>,
    ctrls: &mut Vec<ControllerInfo>,
    ps: &mut PollState,
    probe: bool,
) {
    let mapping = [
        (XINPUT_GAMEPAD_DPAD_UP.0, "DPadUp"),
        (XINPUT_GAMEPAD_DPAD_DOWN.0, "DPadDown"),
        (XINPUT_GAMEPAD_DPAD_LEFT.0, "DPadLeft"),
        (XINPUT_GAMEPAD_DPAD_RIGHT.0, "DPadRight"),
        (XINPUT_GAMEPAD_A.0, "A"),
        (XINPUT_GAMEPAD_B.0, "B"),
        (XINPUT_GAMEPAD_X.0, "X"),
        (XINPUT_GAMEPAD_Y.0, "Y"),
        (XINPUT_GAMEPAD_LEFT_SHOULDER.0, "LeftShoulder"),
        (XINPUT_GAMEPAD_RIGHT_SHOULDER.0, "RightShoulder"),
        (XINPUT_GAMEPAD_LEFT_THUMB.0, "LeftThumb"),
        (XINPUT_GAMEPAD_RIGHT_THUMB.0, "RightThumb"),
        (XINPUT_GAMEPAD_START.0, "Start"),
        (XINPUT_GAMEPAD_BACK.0, "Back"),
    ];

    for slot in 0..4u32 {
        if !ps.xi_connected[slot as usize] && !probe {
            continue;
        }
        let mut state = XINPUT_STATE::default();
        let res = unsafe { XInputGetState(slot, &mut state) };
        ps.xi_connected[slot as usize] = res == 0;
        if res == 0 {
            ctrls.push(ControllerInfo {
                id: format!("xinput-{slot}"),
                name: format!("XInput Controller #{}", slot + 1),
                backend: "XInput".to_string(),
                connected: true,
            });
            let buttons = state.Gamepad.wButtons.0;
            for (mask, name) in mapping {
                if (buttons & mask) != 0 {
                    down.insert((DeviceType::XInput, name.to_string()));
                }
            }
        }
    }
}

#[cfg(not(windows))]
fn poll_xinput(
    _down: &mut HashSet<(DeviceType, String)>,
    _ctrls: &mut Vec<ControllerInfo>,
    _ps: &mut PollState,
    _probe: bool,
) {
}

#[cfg(windows)]
fn poll_winmm(
    down: &mut HashSet<(DeviceType, String)>,
    ctrls: &mut Vec<ControllerInfo>,
    ps: &mut PollState,
    probe: bool,
) {
    for joy_id in 0..4u32 {
        if !ps.mm_connected[joy_id as usize] && !probe {
            continue;
        }
        let mut info = JOYINFOEX {
            dwSize: std::mem::size_of::<JOYINFOEX>() as u32,
            dwFlags: (JOY_RETURNBUTTONS | JOY_RETURNPOV) as u32,
            ..Default::default()
        };
        let res = unsafe { joyGetPosEx(joy_id, &mut info) };
        ps.mm_connected[joy_id as usize] = res == 0;
        if res == 0 {
            ctrls.push(ControllerInfo {
                id: format!("winmm-{joy_id}"),
                name: format!("WinMM Joystick #{}", joy_id + 1),
                backend: "WinMM".to_string(),
                connected: true,
            });
            match info.dwPOV {
                0 => {
                    down.insert((DeviceType::WinMM, "DPadUp".to_string()));
                }
                9000 => {
                    down.insert((DeviceType::WinMM, "DPadRight".to_string()));
                }
                18000 => {
                    down.insert((DeviceType::WinMM, "DPadDown".to_string()));
                }
                27000 => {
                    down.insert((DeviceType::WinMM, "DPadLeft".to_string()));
                }
                _ => {}
            }
            for btn in 0..16u32 {
                if (info.dwButtons & (1 << btn)) != 0 {
                    down.insert((DeviceType::WinMM, format!("Btn{}", btn + 1)));
                }
            }
        }
    }
}

#[cfg(not(windows))]
fn poll_winmm(
    _down: &mut HashSet<(DeviceType, String)>,
    _ctrls: &mut Vec<ControllerInfo>,
    _ps: &mut PollState,
    _probe: bool,
) {
}

#[cfg(windows)]
fn is_vk_down(vk: u16) -> bool {
    let state = unsafe { GetAsyncKeyState(vk as i32) };
    (state as u16 & 0x8000) != 0
}

#[cfg(not(windows))]
fn is_vk_down(_vk: u16) -> bool {
    false
}

/// Keys the Listen recorder can currently capture. The recorder must expose every control key
/// `vk_from_key_name` understands, otherwise bindings for Backspace, Escape, F13-F24 and friends
/// can never be recorded.
pub const RECORDABLE_KEYS: &[&str] = &[
    "F1", "F2", "F3", "F4", "F5", "F6", "F7", "F8", "F9", "F10", "F11", "F12", "F13", "F14", "F15",
    "F16", "F17", "F18", "F19", "F20", "F21", "F22", "F23", "F24", "1", "2", "3", "4", "5", "6",
    "7", "8", "9", "0", "A", "B", "C", "D", "E", "F", "G", "H", "I", "J", "K", "L", "M", "N", "O",
    "P", "Q", "R", "S", "T", "U", "V", "W", "X", "Y", "Z", "Up", "Down", "Left", "Right", "Space",
    "Tab", "Insert", "Delete", "Home", "End", "PageUp", "PageDown", "Enter", "Backspace", "Escape",
    "Shift", "Ctrl", "Alt",
];

fn poll_keyboard(bound_keys: &[String], recording: bool, down: &mut HashSet<(DeviceType, String)>) {
    if recording {
        for key in RECORDABLE_KEYS {
            if let Some(vk) = vk_from_key_name(key) {
                if is_vk_down(vk) {
                    down.insert((DeviceType::Keyboard, key.to_string()));
                }
            }
        }
        return;
    }

    for key in bound_keys {
        if let Some(vk) = vk_from_key_name(key) {
            if is_vk_down(vk) {
                down.insert((DeviceType::Keyboard, key.clone()));
            }
        }
    }
}

fn poll_counter_keys(prev: &mut HashSet<u16>) -> Vec<CounterKeyEvent> {
    let mut events = Vec::new();
    let watched: &[(u16, CounterKeyEvent)] = &[
        (0xBB, CounterKeyEvent::Plus),     // VK_OEM_PLUS
        (0x6B, CounterKeyEvent::Plus),     // VK_ADD
        (0xBD, CounterKeyEvent::Minus),    // VK_OEM_MINUS
        (0x6D, CounterKeyEvent::Minus),    // VK_SUBTRACT
        (0x08, CounterKeyEvent::Backspace),
        (0x0D, CounterKeyEvent::Commit),
        (0x1B, CounterKeyEvent::Cancel),
        (0x30, CounterKeyEvent::Digit(0)),
        (0x31, CounterKeyEvent::Digit(1)),
        (0x32, CounterKeyEvent::Digit(2)),
        (0x33, CounterKeyEvent::Digit(3)),
        (0x34, CounterKeyEvent::Digit(4)),
        (0x35, CounterKeyEvent::Digit(5)),
        (0x36, CounterKeyEvent::Digit(6)),
        (0x37, CounterKeyEvent::Digit(7)),
        (0x38, CounterKeyEvent::Digit(8)),
        (0x39, CounterKeyEvent::Digit(9)),
    ];

    // The counter keys are only polled while the counter is armed, so an empty `prev` means "first poll
    // since arming", not "nothing appears held". Keys already down at that moment (for example the key
    // that just armed the counter) are recorded as held instead of presses.
    let first_poll = prev.is_empty();

    let mut now_down = HashSet::new();
    for (vk, ev) in watched {
        if is_vk_down(*vk) {
            now_down.insert(*vk);
            if !first_poll && !prev.contains(vk) {
                events.push(ev.clone());
            }
        }
    }
    *prev = now_down;
    events
}

#[cfg(test)]
mod scope_tests {
    use super::*;

    #[test]
    fn game_only_scope_ignores_other_windows() {
        assert!(keyboard_triggers_allowed(KeyboardTriggerScope::GameOnly, true));
        assert!(!keyboard_triggers_allowed(KeyboardTriggerScope::GameOnly, false));
    }

    #[test]
    fn global_scope_always_allows() {
        assert!(keyboard_triggers_allowed(KeyboardTriggerScope::Global, false));
        assert!(keyboard_triggers_allowed(KeyboardTriggerScope::Global, true));
    }

    #[test]
    fn recordable_keys_are_all_understood() {
        for key in RECORDABLE_KEYS {
            assert!(vk_from_key_name(key).is_some(), "{key} has no virtual key");
        }
    }
}
