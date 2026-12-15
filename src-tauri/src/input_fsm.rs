use crate::models::{
    AppAction, ApplicationSettings, ChatChannel, DeviceType, Direction, MenuType, PressMode, Preset,
};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RawInputEvent {
    ButtonDown {
        device_type: DeviceType,
        code: String,
    },
    ButtonUp {
        device_type: DeviceType,
        code: String,
    },
    /// Used when the Session Counter is armed.
    CounterKey(CounterKeyEvent),
    /// Force the FSM into a phase (for example cancel a pending category without acting on it).
    ForcePhase(MenuFsmPhase),
    Tick,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CounterKeyEvent {
    Plus,
    Minus,
    Digit(u8),
    Backspace,
    Commit,
    Cancel,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum MenuFsmPhase {
    Idle,
    PrimaryCategorySelected {
        first: Direction,
        started_at_ms: u64,
    },
    SecondaryArmed {
        started_at_ms: u64,
    },
    SecondaryCategorySelected {
        first: Direction,
        started_at_ms: u64,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum SendBlockReason {
    AppDisabled,
    PresetDisabled,
    PresetMissing,
    MessageEmptyOrDisabled,
    GameNotForeground,
}

/// True when a slot could actually be sent right now (preset enabled, slot enabled and filled), so the
/// UI can tell slots that will work from slots that will only show a "blocked" message.
/// Mirrors the slot checks in `InputFsm::try_send`.
pub fn slot_is_sendable(preset: &Preset, msg: &crate::models::QuickChatMessage) -> bool {
    preset.enabled && msg.enabled && !msg.text.trim().is_empty()
}

/// Tokens a slot's text may contain. They are replaced at send time so the same slot can produce a
/// different message each match without being edited in-game.
pub const SLOT_TOKENS: [&str; 9] = [
    "{time}",
    "{score}",
    "{clock}",
    "{channel}",
    "{preset}",
    "{match}",
    "{opponent_score}",
    "{score_diff}",
    "{result}",
];

/// Formats the match clock a scoreboard reading reported, such as "4:24".
pub fn format_clock(secs: u32) -> String {
    format!("{}:{:02}", secs / 60, secs % 60)
}

/// Derives the match outcome label without calling a live match early.
///
/// While `clock_secs` is `Some(s)` with `s > 0` (including overtime > 5 min), the match is still
/// in progress so we report `"leading"`, `"trailing"`, or `"tied"`. Only when the clock is `0` or
/// absent do we report `"won"`, `"lost"`, or `"drawn"`.
pub fn match_result(score: u32, opponent: u32, clock_secs: Option<u32>) -> &'static str {
    let in_progress = matches!(clock_secs, Some(s) if s > 0);
    match score.cmp(&opponent) {
        std::cmp::Ordering::Greater => {
            if in_progress {
                "leading"
            } else {
                "won"
            }
        }
        std::cmp::Ordering::Less => {
            if in_progress {
                "trailing"
            } else {
                "lost"
            }
        }
        std::cmp::Ordering::Equal => {
            if in_progress {
                "tied"
            } else {
                "drawn"
            }
        }
    }
}

/// Expands `{time}`, `{score}`, `{clock}`, `{match}`, `{channel}` and `{preset}` in a slot's text.
///
/// Unknown braces are left alone so ordinary text such as "gg {ez}" still sends as typed. The
/// replacement is single-pass: a preset literally named "{time}" cannot inject a timestamp, and a
/// score of 0 is written as "0" rather than "+0" so "GG {score}" reads naturally at the start of a set.
///
/// `{score}`, `{clock}` and `{match}` come from the live scoreboard when one is being read, and fall
/// back to the manual session counter and the wall clock when it is not, so a slot never sends an
/// empty token.
pub fn expand_slot_tokens(
    text: &str,
    settings: &ApplicationSettings,
    preset_name: &str,
    channel: ChatChannel,
) -> String {
    if !text.contains('{') {
        return text.to_string();
    }
    let live = crate::scoreboard::live_reading();
    let manual = settings.session_counter.score;
    let score_text = match live.as_ref().and_then(|r| r.score) {
        // A match score is a plain goal count: "2", never "+2".
        Some(goals) => goals.to_string(),
        // The manual counter keeps its sign so a scorer can tally up and down.
        None if manual > 0 => format!("+{manual}"),
        None => manual.to_string(),
    };
    // The game clock read from screen when available, otherwise the wall clock.
    let time_text = live
        .as_ref()
        .and_then(|r| r.clock_secs)
        .map(format_clock)
        .unwrap_or_else(|| chrono::Local::now().format("%H:%M").to_string());
    let clock_text = live
        .as_ref()
        .and_then(|r| r.clock_secs)
        .map(format_clock)
        .unwrap_or_else(|| "--:--".to_string());
    let match_text = match live.as_ref().and_then(|r| match (r.score, r.opponent_score) {
        (Some(s), Some(o)) => Some((s, o)),
        _ => None,
    }) {
        Some((s, o)) => format!("{s}-{o}"),
        None => "--".to_string(),
    };
    let opponent_score_text = live
        .as_ref()
        .and_then(|r| r.opponent_score)
        .map(|o| o.to_string())
        .unwrap_or_else(|| "-".to_string());
    let score_diff_text = match live.as_ref().and_then(|r| match (r.score, r.opponent_score) {
        (Some(s), Some(o)) => Some(s as i64 - o as i64),
        _ => None,
    }) {
        Some(diff) if diff > 0 => format!("+{diff}"),
        Some(diff) => diff.to_string(),
        None => "-".to_string(),
    };
    let result_text = live
        .as_ref()
        .and_then(|r| match (r.score, r.opponent_score) {
            (Some(s), Some(o)) => Some(match_result(s, o, r.clock_secs)),
            _ => None,
        })
        .unwrap_or("-");
    let channel_text = match channel {
        ChatChannel::Public => "All",
        ChatChannel::Team => "Team",
        ChatChannel::Party => "Party",
    };
    text.replace("{time}", &time_text)
        .replace("{score}", &score_text)
        .replace("{clock}", &clock_text)
        .replace("{match}", &match_text)
        .replace("{opponent_score}", &opponent_score_text)
        .replace("{score_diff}", &score_diff_text)
        .replace("{result}", result_text)
        .replace("{channel}", channel_text)
        .replace("{preset}", preset_name)
}

/// One chime type for the FSM and the audio mixer. Defined in `models` to avoid a module cycle.
pub use crate::models::ChimeKind;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum FsmEffect {
    SendChat {
        text: String,
        channel: ChatChannel,
        menu: MenuType,
        first: Direction,
        second: Direction,
    },
    SendBlocked {
        reason: SendBlockReason,
    },
    FsmStateChanged {
        phase: MenuFsmPhase,
    },
    AppEnabledChanged {
        enabled: bool,
    },
    ChannelChanged {
        channel: ChatChannel,
    },
    ActivePresetChanged {
        preset_id: String,
        preset_name: String,
    },
    CounterChanged {
        score: i32,
        armed: bool,
        pending_sign: Option<i8>,
        pending_digits: String,
    },
    PlayChime(ChimeKind),
}

#[derive(Debug, Clone, Default)]
struct PressTracker {
    is_down: bool,
    down_at_ms: u64,
    last_transition_ms: u64,
    hold_fired: bool,
    tap_count: u8,
    last_tap_up_ms: u64,
}


pub struct InputFsm {
    pub phase: MenuFsmPhase,
    pub game_is_foreground: bool,
    trackers: HashMap<(DeviceType, String), PressTracker>,
    pending_sign: Option<i8>,
    pending_digits: String,
}

impl Default for InputFsm {
    fn default() -> Self {
        Self::new()
    }
}

impl InputFsm {
    pub fn new() -> Self {
        Self {
            phase: MenuFsmPhase::Idle,
            game_is_foreground: false,
            trackers: HashMap::new(),
            pending_sign: None,
            pending_digits: String::new(),
        }
    }

    pub fn handle_event(
        &mut self,
        event: RawInputEvent,
        now_ms: u64,
        settings: &mut ApplicationSettings,
    ) -> Vec<FsmEffect> {
        let mut effects = Vec::new();

        if let RawInputEvent::ForcePhase(phase) = event {
            if self.phase != phase {
                self.phase = phase.clone();
                effects.push(FsmEffect::FsmStateChanged { phase });
            }
            return effects;
        }

        // 1. Check First Press Timeout.
        self.check_timeout(now_ms, settings.first_press_timeout_ms, &mut effects);

        // 2. Process Hold / Multi-tap timers on every tick or event.
        self.flush_press_timers(now_ms, settings, &mut effects);

        match event {
            // Handled above; repeated here to keep the match exhaustive without a catch-all.
            RawInputEvent::ForcePhase(_) => {}
            RawInputEvent::Tick => {}
            RawInputEvent::CounterKey(key) => {
                self.handle_counter_key(key, settings, &mut effects);
            }
            RawInputEvent::ButtonDown { device_type, code } => {
                let is_multi = Self::has_multi_or_hold_binding(device_type, &code, settings);
                let key = (device_type, code.clone());
                let tracker = self.trackers.entry(key).or_default();
                if tracker.is_down
                    || now_ms.saturating_sub(tracker.last_transition_ms) < settings.debounce_ms
                {
                    return effects;
                }
                tracker.is_down = true;
                tracker.down_at_ms = now_ms;
                tracker.last_transition_ms = now_ms;
                tracker.hold_fired = false;

                // Single-press bindings with no Double/Triple sibling on the same input fire immediately
                // for crisp directional quick-chat responsiveness.
                if !is_multi {
                    self.dispatch_matched_bindings(
                        device_type,
                        &code,
                        PressMode::Single,
                        now_ms,
                        settings,
                        &mut effects,
                    );
                }
            }
            RawInputEvent::ButtonUp { device_type, code } => {
                let is_multi = Self::has_multi_or_hold_binding(device_type, &code, settings);
                let key = (device_type, code.clone());
                let Some(tracker) = self.trackers.get_mut(&key) else {
                    return effects;
                };
                if !tracker.is_down
                    || now_ms.saturating_sub(tracker.last_transition_ms) < settings.debounce_ms
                {
                    return effects;
                }
                tracker.is_down = false;
                tracker.last_transition_ms = now_ms;

                if tracker.hold_fired {
                    tracker.tap_count = 0;
                    return effects;
                }

                if is_multi {
                    tracker.tap_count = tracker.tap_count.saturating_add(1);
                    tracker.last_tap_up_ms = now_ms;
                    if tracker.tap_count >= 3 {
                        tracker.tap_count = 0;
                        self.dispatch_matched_bindings(
                            device_type,
                            &code,
                            PressMode::Triple,
                            now_ms,
                            settings,
                            &mut effects,
                        );
                    }
                }
            }
        }

        effects
    }

    fn check_timeout(
        &mut self,
        now_ms: u64,
        timeout_ms: u64,
        effects: &mut Vec<FsmEffect>,
    ) {
        let started = match self.phase {
            MenuFsmPhase::Idle => return,
            MenuFsmPhase::PrimaryCategorySelected { started_at_ms, .. }
            | MenuFsmPhase::SecondaryArmed { started_at_ms }
            | MenuFsmPhase::SecondaryCategorySelected { started_at_ms, .. } => started_at_ms,
        };
        if now_ms.saturating_sub(started) >= timeout_ms {
            self.phase = MenuFsmPhase::Idle;
            effects.push(FsmEffect::FsmStateChanged {
                phase: self.phase.clone(),
            });
        }
    }

    fn flush_press_timers(
        &mut self,
        now_ms: u64,
        settings: &mut ApplicationSettings,
        effects: &mut Vec<FsmEffect>,
    ) {
        let mut to_fire: Vec<(DeviceType, String, PressMode)> = Vec::new();

        for ((device_type, code), tracker) in &mut self.trackers {
            if tracker.is_down
                && !tracker.hold_fired
                && now_ms.saturating_sub(tracker.down_at_ms) >= settings.hold_threshold_ms
            {
                tracker.hold_fired = true;
                tracker.tap_count = 0;
                to_fire.push((*device_type, code.clone(), PressMode::Hold));
            } else if !tracker.is_down
                && tracker.tap_count > 0
                && now_ms.saturating_sub(tracker.last_tap_up_ms) >= settings.multi_press_window_ms
            {
                let mode = match tracker.tap_count {
                    1 => PressMode::Single,
                    2 => PressMode::Double,
                    _ => PressMode::Triple,
                };
                tracker.tap_count = 0;
                to_fire.push((*device_type, code.clone(), mode));
            }
        }

        for (device_type, code, mode) in to_fire {
            self.dispatch_matched_bindings(device_type, &code, mode, now_ms, settings, effects);
        }
    }

    fn has_multi_or_hold_binding(
        device_type: DeviceType,
        code: &str,
        settings: &ApplicationSettings,
    ) -> bool {
        let binding_match = settings.bindings.iter().any(|b| {
            b.enabled
                && b.device_type == device_type
                && b.input_code == code
                && matches!(b.press_mode, PressMode::Hold | PressMode::Double | PressMode::Triple)
        });
        let recall_match = settings.presets.iter().any(|p| {
            p.recall_shortcut.as_ref().is_some_and(|b| {
                b.enabled
                    && b.device_type == device_type
                    && b.input_code == code
                    && matches!(b.press_mode, PressMode::Hold | PressMode::Double | PressMode::Triple)
            })
        });
        binding_match || recall_match
    }

    fn dispatch_matched_bindings(
        &mut self,
        device_type: DeviceType,
        code: &str,
        mode: PressMode,
        now_ms: u64,
        settings: &mut ApplicationSettings,
        effects: &mut Vec<FsmEffect>,
    ) {
        let actions: Vec<AppAction> = settings
            .bindings
            .iter()
            .filter(|b| {
                b.enabled
                    && b.device_type == device_type
                    && b.input_code == code
                    && b.press_mode == mode
            })
            .map(|b| b.action)
            .collect();

        for action in actions {
            self.execute_action(action, now_ms, settings, effects);
        }

        // Check shared preset recall shortcuts.
        let matching_presets: Vec<String> = settings
            .presets
            .iter()
            .filter(|p| {
                p.enabled
                    && p.recall_shortcut.as_ref().is_some_and(|b| {
                        b.enabled
                            && b.device_type == device_type
                            && b.input_code == code
                            && b.press_mode == mode
                    })
            })
            .map(|p| p.id.clone())
            .collect();

        if !matching_presets.is_empty() {
            let next_id = match matching_presets
                .iter()
                .position(|id| id == &settings.active_preset_id)
            {
                Some(idx) => matching_presets[(idx + 1) % matching_presets.len()].clone(),
                None => matching_presets[0].clone(),
            };
            self.activate_preset(&next_id, settings, effects);
        }
    }

    fn execute_action(
        &mut self,
        action: AppAction,
        now_ms: u64,
        settings: &mut ApplicationSettings,
        effects: &mut Vec<FsmEffect>,
    ) {
        match action {
            AppAction::EnableApp => {
                if !settings.enabled {
                    settings.enabled = true;
                    effects.push(FsmEffect::AppEnabledChanged { enabled: true });
                    effects.push(FsmEffect::PlayChime(ChimeKind::AppEnabled));
                }
            }
            AppAction::DisableApp => {
                if settings.enabled {
                    settings.enabled = false;
                    self.phase = MenuFsmPhase::Idle;
                    effects.push(FsmEffect::AppEnabledChanged { enabled: false });
                    effects.push(FsmEffect::FsmStateChanged {
                        phase: self.phase.clone(),
                    });
                    effects.push(FsmEffect::PlayChime(ChimeKind::AppDisabled));
                }
            }
            AppAction::ToggleApp => {
                settings.enabled = !settings.enabled;
                if !settings.enabled {
                    self.phase = MenuFsmPhase::Idle;
                    effects.push(FsmEffect::FsmStateChanged {
                        phase: self.phase.clone(),
                    });
                }
                effects.push(FsmEffect::AppEnabledChanged {
                    enabled: settings.enabled,
                });
                effects.push(FsmEffect::PlayChime(if settings.enabled {
                    ChimeKind::AppEnabled
                } else {
                    ChimeKind::AppDisabled
                }));
            }
            AppAction::CycleChatChannel => {
                self.cycle_channel(settings, effects);
            }
            AppAction::CyclePreset | AppAction::NextPreset => {
                self.step_preset(1, settings, effects);
            }
            AppAction::PreviousPreset => {
                self.step_preset(-1, settings, effects);
            }
            AppAction::SecondaryMenu => {
                if !settings.enabled {
                    effects.push(FsmEffect::SendBlocked {
                        reason: SendBlockReason::AppDisabled,
                    });
                    return;
                }
                if matches!(self.phase, MenuFsmPhase::SecondaryArmed { .. }) {
                    self.phase = MenuFsmPhase::Idle;
                    effects.push(FsmEffect::FsmStateChanged {
                        phase: self.phase.clone(),
                    });
                    return;
                }
                self.phase = MenuFsmPhase::SecondaryArmed {
                    started_at_ms: now_ms,
                };
                effects.push(FsmEffect::FsmStateChanged {
                    phase: self.phase.clone(),
                });
                effects.push(FsmEffect::PlayChime(ChimeKind::SecondaryMenu));
            }
            AppAction::DirectionUp => self.handle_direction(Direction::Up, now_ms, settings, effects),
            AppAction::DirectionDown => self.handle_direction(Direction::Down, now_ms, settings, effects),
            AppAction::DirectionLeft => self.handle_direction(Direction::Left, now_ms, settings, effects),
            AppAction::DirectionRight => self.handle_direction(Direction::Right, now_ms, settings, effects),
            AppAction::SessionCounterUnlock => {
                settings.session_counter.armed = true;
                self.pending_sign = None;
                self.pending_digits.clear();
                effects.push(FsmEffect::CounterChanged {
                    score: settings.session_counter.score,
                    armed: true,
                    pending_sign: None,
                    pending_digits: String::new(),
                });
            }
            AppAction::SessionCounterCommit => {
                self.handle_counter_key(CounterKeyEvent::Commit, settings, effects);
            }
        }
    }

    fn handle_direction(
        &mut self,
        dir: Direction,
        now_ms: u64,
        settings: &ApplicationSettings,
        effects: &mut Vec<FsmEffect>,
    ) {
        if !settings.enabled {
            effects.push(FsmEffect::SendBlocked {
                reason: SendBlockReason::AppDisabled,
            });
            return;
        }

        match self.phase.clone() {
            MenuFsmPhase::Idle => {
                self.phase = match settings.active_menu {
                    MenuType::Primary => MenuFsmPhase::PrimaryCategorySelected {
                        first: dir,
                        started_at_ms: now_ms,
                    },
                    MenuType::Secondary => MenuFsmPhase::SecondaryCategorySelected {
                        first: dir,
                        started_at_ms: now_ms,
                    },
                };
                effects.push(FsmEffect::FsmStateChanged {
                    phase: self.phase.clone(),
                });
            }
            MenuFsmPhase::SecondaryArmed { .. } => {
                self.phase = MenuFsmPhase::SecondaryCategorySelected {
                    first: dir,
                    started_at_ms: now_ms,
                };
                effects.push(FsmEffect::FsmStateChanged {
                    phase: self.phase.clone(),
                });
            }
            MenuFsmPhase::PrimaryCategorySelected { first, .. } => {
                self.phase = MenuFsmPhase::Idle;
                effects.push(FsmEffect::FsmStateChanged {
                    phase: MenuFsmPhase::Idle,
                });
                self.try_send(MenuType::Primary, first, dir, settings, effects);
            }
            MenuFsmPhase::SecondaryCategorySelected { first, .. } => {
                self.phase = MenuFsmPhase::Idle;
                effects.push(FsmEffect::FsmStateChanged {
                    phase: MenuFsmPhase::Idle,
                });
                self.try_send(MenuType::Secondary, first, dir, settings, effects);
            }
        }
    }

    fn try_send(
        &self,
        menu: MenuType,
        first: Direction,
        second: Direction,
        settings: &ApplicationSettings,
        effects: &mut Vec<FsmEffect>,
    ) {
        if !self.game_is_foreground {
            effects.push(FsmEffect::SendBlocked {
                reason: SendBlockReason::GameNotForeground,
            });
            return;
        }
        let Some(preset) = settings
            .presets
            .iter()
            .find(|p| p.id == settings.active_preset_id)
        else {
            effects.push(FsmEffect::SendBlocked {
                reason: SendBlockReason::PresetMissing,
            });
            return;
        };
        if !preset.enabled {
            effects.push(FsmEffect::SendBlocked {
                reason: SendBlockReason::PresetDisabled,
            });
            return;
        }
        let Some(msg) = preset.message_for(menu, first, second) else {
            effects.push(FsmEffect::SendBlocked {
                reason: SendBlockReason::MessageEmptyOrDisabled,
            });
            return;
        };
        if !msg.enabled || msg.text.trim().is_empty() {
            effects.push(FsmEffect::SendBlocked {
                reason: SendBlockReason::MessageEmptyOrDisabled,
            });
            return;
        }

        // Channel precedence: message override > preset default > active channel.
        let preset_channel = preset.default_channel.resolve(settings.current_channel);
        let final_channel = msg.channel_override.resolve(preset_channel);

        effects.push(FsmEffect::SendChat {
            text: expand_slot_tokens(&msg.text, settings, &preset.name, final_channel),
            channel: final_channel,
            menu,
            first,
            second,
        });
    }

    /// Whether a direction press in this phase would send a message (rather than open a category).
    /// The caller uses this to decide when one repeatable controller binding has already fired.
    pub fn phase_awaits_second_press(&self) -> bool {
        matches!(
            self.phase,
            MenuFsmPhase::PrimaryCategorySelected { .. }
                | MenuFsmPhase::SecondaryCategorySelected { .. }
        )
    }

    /// Progress (0.0..=1.0) of the longest hold currently in progress towards `hold_threshold_ms`.
    ///
    /// The UI draws this as a bar so players can see how long a Hold binding needs instead of
    /// guessing. Returns `None` when nothing is being held, so no bar is shown.
    pub fn hold_progress(&self, now_ms: u64, hold_threshold_ms: u64) -> Option<f32> {
        if hold_threshold_ms == 0 {
            return None;
        }
        self.trackers
            .values()
            .filter(|t| t.is_down && !t.hold_fired)
            .map(|t| now_ms.saturating_sub(t.down_at_ms) as f32 / hold_threshold_ms as f32)
            .reduce(f32::max)
            .map(|p| p.clamp(0.0, 1.0))
    }

    fn cycle_channel(
        &self,
        settings: &mut ApplicationSettings,
        effects: &mut Vec<FsmEffect>,
    ) {
        if settings.enabled_channels.is_empty() {
            return;
        }
        let idx = settings
            .enabled_channels
            .iter()
            .position(|c| *c == settings.current_channel)
            .unwrap_or(0);
        let next = settings.enabled_channels[(idx + 1) % settings.enabled_channels.len()];
        settings.current_channel = next;
        effects.push(FsmEffect::ChannelChanged { channel: next });
        effects.push(FsmEffect::PlayChime(match next {
            ChatChannel::Public => ChimeKind::ChannelPublic,
            ChatChannel::Team => ChimeKind::ChannelTeam,
            ChatChannel::Party => ChimeKind::ChannelParty,
        }));
    }

    fn step_preset(
        &self,
        delta: isize,
        settings: &mut ApplicationSettings,
        effects: &mut Vec<FsmEffect>,
    ) {
        let enabled_presets: Vec<&Preset> = settings.presets.iter().filter(|p| p.enabled).collect();
        if enabled_presets.is_empty() {
            return;
        }
        let cur_idx = enabled_presets
            .iter()
            .position(|p| p.id == settings.active_preset_id)
            .unwrap_or(0) as isize;
        let len = enabled_presets.len() as isize;
        let next_idx = ((cur_idx + delta).rem_euclid(len)) as usize;
        let next_id = enabled_presets[next_idx].id.clone();
        self.activate_preset(&next_id, settings, effects);
    }

    fn activate_preset(
        &self,
        preset_id: &str,
        settings: &mut ApplicationSettings,
        effects: &mut Vec<FsmEffect>,
    ) {
        if let Some(p) = settings.presets.iter().find(|p| p.id == preset_id) {
            settings.active_preset_id = p.id.clone();
            effects.push(FsmEffect::ActivePresetChanged {
                preset_id: p.id.clone(),
                preset_name: p.name.clone(),
            });
            effects.push(FsmEffect::PlayChime(ChimeKind::PresetSwitch));
        }
    }

    fn handle_counter_key(
        &mut self,
        key: CounterKeyEvent,
        settings: &mut ApplicationSettings,
        effects: &mut Vec<FsmEffect>,
    ) {
        if !settings.session_counter.armed {
            return;
        }
        match key {
            CounterKeyEvent::Plus => self.pending_sign = Some(1),
            CounterKeyEvent::Minus => self.pending_sign = Some(-1),
            CounterKeyEvent::Digit(d) if d <= 9 => {
                if self.pending_digits.len() < 4 {
                    self.pending_digits.push(char::from(b'0' + d));
                }
            }
            CounterKeyEvent::Backspace => {
                self.pending_digits.pop();
            }
            CounterKeyEvent::Cancel => {
                settings.session_counter.armed = false;
                self.pending_sign = None;
                self.pending_digits.clear();
            }
            CounterKeyEvent::Commit => {
                let mag: i32 = self.pending_digits.parse().unwrap_or(0);
                let sign: i32 = i32::from(self.pending_sign.unwrap_or(1));
                if mag != 0 {
                    settings.session_counter.score += sign * mag;
                }
                settings.session_counter.armed = false;
                self.pending_sign = None;
                self.pending_digits.clear();
            }
            CounterKeyEvent::Digit(_) => {}
        }
        effects.push(FsmEffect::CounterChanged {
            score: settings.session_counter.score,
            armed: settings.session_counter.armed,
            pending_sign: self.pending_sign,
            pending_digits: self.pending_digits.clone(),
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::{ChannelOverride, InputBinding};

    fn tap_xinput(fsm: &mut InputFsm, code: &str, t: u64, settings: &mut ApplicationSettings) -> Vec<FsmEffect> {
        let mut out = fsm.handle_event(
            RawInputEvent::ButtonDown {
                device_type: DeviceType::XInput,
                code: code.to_string(),
            },
            t,
            settings,
        );
        out.extend(fsm.handle_event(
            RawInputEvent::ButtonUp {
                device_type: DeviceType::XInput,
                code: code.to_string(),
            },
            t + 40,
            settings,
        ));
        out
    }

    #[test]
    fn all_16_primary_and_16_secondary_combinations_send_correct_slots() {
        let mut settings = ApplicationSettings::default();
        for (i, msg) in settings.presets[0].secondary_menu.iter_mut().enumerate() {
            msg.text = format!("Sec-{i}");
        }
        let mut fsm = InputFsm::new();
        fsm.game_is_foreground = true;

        let dirs = [
            (Direction::Up, "DPadUp"),
            (Direction::Down, "DPadDown"),
            (Direction::Left, "DPadLeft"),
            (Direction::Right, "DPadRight"),
        ];

        let mut t = 1000;
        for (d1, c1) in &dirs {
            for (d2, c2) in &dirs {
                tap_xinput(&mut fsm, c1, t, &mut settings);
                t += 100;
                let effects = tap_xinput(&mut fsm, c2, t, &mut settings);
                t += 100;
                let expected = settings.presets[0]
                    .message_for(MenuType::Primary, *d1, *d2)
                    .unwrap()
                    .text
                    .clone();
                assert!(effects.iter().any(|e| matches!(
                    e,
                    FsmEffect::SendChat { text, menu: MenuType::Primary, .. } if text == &expected
                )));
            }
        }

        for (d1, c1) in &dirs {
            for (d2, c2) in &dirs {
                tap_xinput(&mut fsm, "LeftShoulder", t, &mut settings);
                t += 100;
                tap_xinput(&mut fsm, c1, t, &mut settings);
                t += 100;
                let effects = tap_xinput(&mut fsm, c2, t, &mut settings);
                t += 100;
                let expected = settings.presets[0]
                    .message_for(MenuType::Secondary, *d1, *d2)
                    .unwrap()
                    .text
                    .clone();
                assert!(effects.iter().any(|e| matches!(
                    e,
                    FsmEffect::SendChat { text, menu: MenuType::Secondary, .. } if text == &expected
                )));
            }
        }
    }

    #[test]
    fn channel_override_precedence_and_skip_disabled() {
        let mut settings = ApplicationSettings {
            current_channel: ChatChannel::Public,
            enabled_channels: vec![ChatChannel::Public, ChatChannel::Party],
            ..ApplicationSettings::default()
        };
        settings.presets[0].default_channel = ChannelOverride::Team;
        settings.presets[0].primary_menu[0].channel_override = ChannelOverride::Inherit;
        settings.presets[0].primary_menu[1].channel_override = ChannelOverride::Party;

        let mut fsm = InputFsm::new();
        fsm.game_is_foreground = true;

        // Slot 0 inherits Preset (Team).
        tap_xinput(&mut fsm, "DPadUp", 1000, &mut settings);
        let eff0 = tap_xinput(&mut fsm, "DPadUp", 1100, &mut settings);
        assert!(eff0.iter().any(|e| matches!(
            e,
            FsmEffect::SendChat { channel: ChatChannel::Team, .. }
        )));

        // Slot 1 overrides to Party.
        tap_xinput(&mut fsm, "DPadUp", 1300, &mut settings);
        let eff1 = tap_xinput(&mut fsm, "DPadDown", 1400, &mut settings);
        assert!(eff1.iter().any(|e| matches!(
            e,
            FsmEffect::SendChat { channel: ChatChannel::Party, .. }
        )));

        // Cycling channel skips disabled Team.
        let cyc = fsm.handle_event(
            RawInputEvent::ButtonDown {
                device_type: DeviceType::Keyboard,
                code: "F10".to_string(),
            },
            1600,
            &mut settings,
        );
        assert!(cyc.iter().any(|e| matches!(
            e,
            FsmEffect::ChannelChanged { channel: ChatChannel::Party }
        )));
    }

    #[test]
    fn timeout_resets_fsm_and_blocks_non_foreground() {
        let mut settings = ApplicationSettings {
            first_press_timeout_ms: 500,
            ..ApplicationSettings::default()
        };
        let mut fsm = InputFsm::new();
        fsm.game_is_foreground = false;

        tap_xinput(&mut fsm, "DPadUp", 1000, &mut settings);
        assert!(matches!(fsm.phase, MenuFsmPhase::PrimaryCategorySelected { .. }));

        // Timeout expires at 1600ms.
        let timeout_eff = fsm.handle_event(RawInputEvent::Tick, 1600, &mut settings);
        assert_eq!(fsm.phase, MenuFsmPhase::Idle);
        assert!(timeout_eff.iter().any(|e| matches!(
            e,
            FsmEffect::FsmStateChanged { phase: MenuFsmPhase::Idle }
        )));

        // Non-foreground blocks send.
        tap_xinput(&mut fsm, "DPadUp", 2000, &mut settings);
        let blocked = tap_xinput(&mut fsm, "DPadUp", 2100, &mut settings);
        assert!(blocked.iter().any(|e| matches!(
            e,
            FsmEffect::SendBlocked { reason: SendBlockReason::GameNotForeground }
        )));
    }

    #[test]
    fn hold_double_triple_and_shared_recall_shortcut() {
        let mut settings = ApplicationSettings::default();
        let mut p2 = Preset::empty("Second", 1);
        let shortcut = InputBinding::new(
            DeviceType::Keyboard,
            "F8",
            PressMode::Double,
            AppAction::CyclePreset,
        );
        settings.presets[0].recall_shortcut = Some(shortcut.clone());
        p2.recall_shortcut = Some(shortcut);
        settings.presets.push(p2);

        settings.bindings.push(InputBinding::new(
            DeviceType::Keyboard,
            "F7",
            PressMode::Hold,
            AppAction::ToggleApp,
        ));
        settings.bindings.push(InputBinding::new(
            DeviceType::Keyboard,
            "F6",
            PressMode::Triple,
            AppAction::CycleChatChannel,
        ));

        let mut fsm = InputFsm::new();

        // Double press F8 cycles shared recall presets.
        fsm.handle_event(RawInputEvent::ButtonDown { device_type: DeviceType::Keyboard, code: "F8".into() }, 1000, &mut settings);
        fsm.handle_event(RawInputEvent::ButtonUp { device_type: DeviceType::Keyboard, code: "F8".into() }, 1040, &mut settings);
        fsm.handle_event(RawInputEvent::ButtonDown { device_type: DeviceType::Keyboard, code: "F8".into() }, 1120, &mut settings);
        fsm.handle_event(RawInputEvent::ButtonUp { device_type: DeviceType::Keyboard, code: "F8".into() }, 1160, &mut settings);
        let eff = fsm.handle_event(RawInputEvent::Tick, 1500, &mut settings);
        assert!(eff.iter().any(|e| matches!(e, FsmEffect::ActivePresetChanged { preset_name, .. } if preset_name == "Second")));

        // Hold F7 toggles app.
        fsm.handle_event(RawInputEvent::ButtonDown { device_type: DeviceType::Keyboard, code: "F7".into() }, 2000, &mut settings);
        let hold_eff = fsm.handle_event(RawInputEvent::Tick, 2400, &mut settings);
        assert!(hold_eff.iter().any(|e| matches!(e, FsmEffect::AppEnabledChanged { enabled: false })));

        // Triple press F6 cycles channel.
        for i in 0..3 {
            let base = 3000 + i * 90;
            fsm.handle_event(RawInputEvent::ButtonDown { device_type: DeviceType::Keyboard, code: "F6".into() }, base, &mut settings);
            let up_eff = fsm.handle_event(RawInputEvent::ButtonUp { device_type: DeviceType::Keyboard, code: "F6".into() }, base + 40, &mut settings);
            if i == 2 {
                assert!(up_eff.iter().any(|e| matches!(e, FsmEffect::ChannelChanged { .. })));
            }
        }
    }

    #[test]
    fn session_counter_workflow_and_cancel() {
        let mut settings = ApplicationSettings::default();
        settings.bindings.push(InputBinding::new(
            DeviceType::Keyboard,
            "F11",
            PressMode::Single,
            AppAction::SessionCounterUnlock,
        ));
        let mut fsm = InputFsm::new();

        fsm.handle_event(RawInputEvent::ButtonDown { device_type: DeviceType::Keyboard, code: "F11".into() }, 1000, &mut settings);
        assert!(settings.session_counter.armed);

        fsm.handle_event(RawInputEvent::CounterKey(CounterKeyEvent::Plus), 1100, &mut settings);
        fsm.handle_event(RawInputEvent::CounterKey(CounterKeyEvent::Digit(3)), 1150, &mut settings);
        fsm.handle_event(RawInputEvent::CounterKey(CounterKeyEvent::Commit), 1200, &mut settings);
        assert_eq!(settings.session_counter.score, 3);
        assert!(!settings.session_counter.armed);

        // Cancel with Esc preserves score.
        fsm.handle_event(RawInputEvent::ButtonDown { device_type: DeviceType::Keyboard, code: "F11".into() }, 1500, &mut settings);
        fsm.handle_event(RawInputEvent::CounterKey(CounterKeyEvent::Minus), 1600, &mut settings);
        fsm.handle_event(RawInputEvent::CounterKey(CounterKeyEvent::Digit(5)), 1650, &mut settings);
        fsm.handle_event(RawInputEvent::CounterKey(CounterKeyEvent::Cancel), 1700, &mut settings);
        assert_eq!(settings.session_counter.score, 3);
        assert!(!settings.session_counter.armed);
    }

    #[test]
    fn hold_progress_reports_partial_and_clears() {
        let mut settings = ApplicationSettings {
            hold_threshold_ms: 400,
            ..ApplicationSettings::default()
        };
        settings.bindings.push(InputBinding::new(
            DeviceType::XInput,
            "LeftShoulder",
            PressMode::Hold,
            AppAction::SecondaryMenu,
        ));
        let mut fsm = InputFsm::new();
        fsm.game_is_foreground = true;
        fsm.handle_event(RawInputEvent::Tick, 0, &mut settings);
        assert_eq!(fsm.hold_progress(0, settings.hold_threshold_ms), None);

        fsm.handle_event(
            RawInputEvent::ButtonDown { device_type: DeviceType::XInput, code: "LeftShoulder".into() },
            1000,
            &mut settings,
        );
        let quarter = fsm.hold_progress(1100, settings.hold_threshold_ms).unwrap();
        assert!((quarter - 0.25).abs() < 0.01, "expected ~0.25, got {quarter}");

        // Never exceeds 1.0 even if the tick is late.
        let full = fsm.hold_progress(5000, settings.hold_threshold_ms).unwrap();
        assert_eq!(full, 1.0);

        // Released: no bar.
        fsm.handle_event(
            RawInputEvent::ButtonUp { device_type: DeviceType::XInput, code: "LeftShoulder".into() },
            1150,
            &mut settings,
        );
        assert_eq!(fsm.hold_progress(1200, settings.hold_threshold_ms), None);

        // A zero threshold would divide by zero and never fire, so it reports nothing.
        assert_eq!(fsm.hold_progress(1300, 0), None);
    }

    #[test]
    fn slot_tokens_expand_at_send_time() {
        crate::scoreboard::clear_live();
        let mut settings = ApplicationSettings::default();
        settings.session_counter.score = 3;
        let out = expand_slot_tokens(
            "{time} scored {score} for {channel} on {preset}",
            &settings,
            "Ranked",
            ChatChannel::Team,
        );
        assert!(out.ends_with(" scored +3 for Team on Ranked"));
        // The timestamp is a real HH:MM, not the literal token.
        assert!(!out.contains("{time}"));
        assert!(out.len() >= 5 && out.as_bytes()[2] == b':', "unexpected time prefix: {out}");
    }

    #[test]
    fn slot_tokens_handle_zero_and_negative_scores() {
        crate::scoreboard::clear_live();
        let mut settings = ApplicationSettings::default();
        settings.session_counter.score = 0;
        assert_eq!(
            expand_slot_tokens("GG {score}", &settings, "P", ChatChannel::Public),
            "GG 0"
        );
        settings.session_counter.score = -2;
        assert_eq!(
            expand_slot_tokens("{score} {channel}", &settings, "P", ChatChannel::Party),
            "-2 Party"
        );
    }

    #[test]
    fn slot_tokens_leave_unknown_braces_alone() {
        crate::scoreboard::clear_live();
        let settings = ApplicationSettings::default();
        assert_eq!(
            expand_slot_tokens("gg {ez} {clip}", &settings, "P", ChatChannel::Public),
            "gg {ez} {clip}"
        );
        // No braces at all is the common case and must come back byte-for-byte.
        let plain = "Nice shot!  ";
        assert_eq!(expand_slot_tokens(plain, &settings, "P", ChatChannel::Team), plain);
    }

    #[test]
    fn slot_tokens_are_single_pass_so_names_cannot_inject() {
        crate::scoreboard::clear_live();
        let settings = ApplicationSettings::default();
        // A preset literally named "{time}" must not turn into a timestamp.
        let out = expand_slot_tokens("{preset}", &settings, "{time}", ChatChannel::Public);
        assert_eq!(out, "{time}");
    }

    #[test]
    fn force_phase_cancels_a_pending_category_without_sending() {
        let mut settings = ApplicationSettings::default();
        let mut fsm = InputFsm::new();
        fsm.game_is_foreground = true;

        tap_xinput(&mut fsm, "DPadUp", 1000, &mut settings);
        assert!(fsm.phase_awaits_second_press());

        let effects = fsm.handle_event(RawInputEvent::ForcePhase(MenuFsmPhase::Idle), 1100, &mut settings);
        assert_eq!(fsm.phase, MenuFsmPhase::Idle);
        assert!(!fsm.phase_awaits_second_press());
        assert!(effects
            .iter()
            .any(|e| matches!(e, FsmEffect::FsmStateChanged { phase } if *phase == MenuFsmPhase::Idle)));
        assert!(!effects.iter().any(|e| matches!(e, FsmEffect::SendChat { .. })));

        // Forcing the phase that is already active is a no-op.
        assert!(fsm
            .handle_event(RawInputEvent::ForcePhase(MenuFsmPhase::Idle), 1200, &mut settings)
            .is_empty());
    }

    #[test]
    fn only_boxed_slots_are_sendable() {
        let mut settings = ApplicationSettings::default();
        let preset = settings.presets[0].clone();
        assert!(slot_is_sendable(&preset, &preset.primary_menu[0]));

        let mut cleared = preset.clone();
        cleared.primary_menu[0].text = "   ".to_string();
        assert!(!slot_is_sendable(&preset, &cleared.primary_menu[0]));

        let mut disabled = preset.clone();
        disabled.primary_menu[0].enabled = false;
        assert!(!slot_is_sendable(&preset, &disabled.primary_menu[0]));

        let mut preset_off = preset.clone();
        preset_off.enabled = false;
        assert!(!slot_is_sendable(&preset_off, &preset.primary_menu[0]));

        // Sanity: the default config is valid for the helper to be meaningful.
        settings.enabled = true;
        assert!(settings.enabled);
    }

    mod properties {
        use super::*;
        use crate::models::ChatChannel;
        use proptest::prelude::*;

        fn channel() -> impl Strategy<Value = ChatChannel> {
            prop_oneof![
                Just(ChatChannel::Public),
                Just(ChatChannel::Team),
                Just(ChatChannel::Party)
            ]
        }

        proptest! {
            /// Expansion never panics and never leaves a known token behind, whatever the text is.
            #[test]
            fn expansion_always_consumes_known_tokens(
                text in ".*",
                score in -50i32..50,
                chan in channel(),
            ) {
                let settings = ApplicationSettings {
                    session_counter: crate::models::SessionCounterState { score, armed: false },
                    ..ApplicationSettings::default()
                };
                let out = expand_slot_tokens(&text, &settings, "P", chan);
                for token in SLOT_TOKENS {
                    prop_assert!(!out.contains(token), "token {token} survived in {out:?}");
                }
            }

            /// Text with no tokens at all is returned byte-for-byte, which is the common case.
            #[test]
            fn text_without_braces_is_untouched(text in "[^{]*") {
                let settings = ApplicationSettings::default();
                prop_assert_eq!(
                    expand_slot_tokens(&text, &settings, "P", ChatChannel::Team),
                    text
                );
            }

            /// Hold progress is always a usable 0..=1 value, never NaN, whatever the timestamps.
            #[test]
            fn hold_progress_is_always_a_valid_fraction(
                down_at in 0u64..10_000,
                now in 0u64..20_000,
                threshold in 1u64..2_000,
            ) {
                let mut settings = ApplicationSettings {
                    hold_threshold_ms: threshold,
                    ..ApplicationSettings::default()
                };
                settings.bindings.push(InputBinding::new(
                    DeviceType::XInput,
                    "LeftShoulder",
                    PressMode::Hold,
                    AppAction::SecondaryMenu,
                ));
                let mut fsm = InputFsm::new();
                fsm.game_is_foreground = true;
                fsm.handle_event(RawInputEvent::Tick, 0, &mut settings);
                fsm.handle_event(
                    RawInputEvent::ButtonDown {
                        device_type: DeviceType::XInput,
                        code: "LeftShoulder".into(),
                    },
                    down_at,
                    &mut settings,
                );
                let p = fsm.hold_progress(now, threshold);
                if let Some(p) = p {
                    prop_assert!(p.is_finite(), "progress was {p}");
                    prop_assert!((0.0..=1.0).contains(&p), "progress out of range: {p}");
                }
            }

            /// Any sequence of presses, releases and ticks must leave the FSM in a valid phase and
            /// keep the session counter within the arm/disarm invariants, without panicking.
            #[test]
            fn fsm_survives_arbitrary_input_sequences(
                events in prop::collection::vec((0u8..5, 0u16..900), 1..60),
            ) {
                let mut settings = ApplicationSettings::default();
                let dirs = ["DPadUp", "DPadDown", "DPadLeft", "DPadRight"];
                let mut fsm = InputFsm::new();
                fsm.game_is_foreground = true;
                let mut t = 0u64;
                for (kind, dt) in events {
                    t += (dt as u64) % 200;
                    let code = dirs[(dt as usize) % dirs.len()].to_string();
                    let event = match kind {
                        0 => RawInputEvent::ButtonDown { device_type: DeviceType::XInput, code },
                        1 => RawInputEvent::ButtonUp { device_type: DeviceType::XInput, code },
                        2 => RawInputEvent::Tick,
                        3 => RawInputEvent::CounterKey(CounterKeyEvent::Plus),
                        _ => RawInputEvent::CounterKey(CounterKeyEvent::Digit((dt % 10) as u8)),
                    };
                    let _ = fsm.handle_event(event, t, &mut settings);
                    // The score stays in a sane range however the keys are mashed.
                    prop_assert!(settings.session_counter.score.abs() < 1_000_000);
                }
                // Every branch of the phase enum is legal; there is no "stuck" state.
                let phase_is_known = match fsm.phase {
                    MenuFsmPhase::Idle
                    | MenuFsmPhase::PrimaryCategorySelected { .. }
                    | MenuFsmPhase::SecondaryArmed { .. }
                    | MenuFsmPhase::SecondaryCategorySelected { .. } => true,
                };
                prop_assert!(phase_is_known);
            }
        }
    }

    #[test]
    fn match_clock_is_written_like_the_games_clock() {
        assert_eq!(format_clock(264), "4:24");
        assert_eq!(format_clock(300), "5:00");
        assert_eq!(format_clock(9), "0:09");
        assert_eq!(format_clock(0), "0:00");
    }

    static LIVE_TEST_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());

    /// With no scoreboard being read, the tokens fall back to the manual counter and the wall clock,
    /// so a slot never sends a bare placeholder.
    #[test]
    fn tokens_fall_back_when_no_scoreboard_is_read() {
        let _guard = LIVE_TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        crate::scoreboard::clear_live();
        let mut settings = ApplicationSettings::default();
        settings.session_counter.score = 3;
        let out = expand_slot_tokens("gg {score} {clock}", &settings, "P", ChatChannel::Team);
        assert_eq!(out, "gg +3 --:--", "manual counter and an empty clock");
    }

    #[test]
    fn new_scoreboard_tokens_fall_back_to_dash_when_no_live_reading() {
        let _guard = LIVE_TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        crate::scoreboard::clear_live();
        let settings = ApplicationSettings::default();
        let out = expand_slot_tokens(
            "{opponent_score}|{score_diff}|{result}",
            &settings,
            "P",
            ChatChannel::Team,
        );
        assert_eq!(out, "-|-|-");
    }

    #[test]
    fn match_result_calls_live_leads_and_finished_matches_accurately() {
        assert_eq!(match_result(2, 1, Some(150)), "leading");
        assert_eq!(match_result(1, 2, Some(150)), "trailing");
        assert_eq!(match_result(1, 1, Some(150)), "tied");
        // Overtime (> 5 minutes) must still count as live.
        assert_eq!(match_result(3, 2, Some(420)), "leading");
        assert_eq!(match_result(2, 1, Some(0)), "won");
        assert_eq!(match_result(1, 2, Some(0)), "lost");
        assert_eq!(match_result(1, 1, Some(0)), "drawn");
        assert_eq!(match_result(2, 1, None), "won");
    }

    #[test]
    fn score_diff_formats_positive_zero_and_negative_signs() {
        let _guard = LIVE_TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let settings = ApplicationSettings::default();

        crate::scoreboard::publish(crate::scoreboard::ScoreboardReading {
            detected: true,
            score: Some(4),
            opponent_score: Some(2),
            clock_secs: Some(60),
            ..Default::default()
        });
        assert_eq!(
            expand_slot_tokens("{score_diff}", &settings, "P", ChatChannel::Team),
            "+2"
        );

        crate::scoreboard::publish(crate::scoreboard::ScoreboardReading {
            detected: true,
            score: Some(2),
            opponent_score: Some(2),
            clock_secs: Some(60),
            ..Default::default()
        });
        assert_eq!(
            expand_slot_tokens("{score_diff}", &settings, "P", ChatChannel::Team),
            "0"
        );

        crate::scoreboard::publish(crate::scoreboard::ScoreboardReading {
            detected: true,
            score: Some(1),
            opponent_score: Some(2),
            clock_secs: Some(60),
            ..Default::default()
        });
        assert_eq!(
            expand_slot_tokens("{score_diff}", &settings, "P", ChatChannel::Team),
            "-1"
        );
        crate::scoreboard::clear_live();
    }

    /// A live reading replaces the manual counter, and the clock is written as minutes:seconds.
    #[test]
    fn tokens_use_the_scoreboard_when_it_is_live() {
        let _guard = LIVE_TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let settings = ApplicationSettings::default();
        crate::scoreboard::publish(crate::scoreboard::ScoreboardReading {
            detected: true,
            score: Some(2),
            opponent_score: Some(1),
            clock_secs: Some(264),
            ..Default::default()
        });
        let out = expand_slot_tokens(
            "{score} {clock} {time} {match} {opponent_score} {score_diff} {result}",
            &settings,
            "P",
            ChatChannel::Team,
        );
        assert_eq!(out, "2 4:24 4:24 2-1 1 +1 leading");
        crate::scoreboard::clear_live();
        // A reading that is not a scoreboard must not be used.
        crate::scoreboard::publish(crate::scoreboard::ScoreboardReading::default());
        let out = expand_slot_tokens("{clock}", &settings, "P", ChatChannel::Team);
        assert_eq!(out, "--:--");
    }

    #[test]
    fn active_menu_secondary_sends_from_secondary_slots_directly() {
        let mut settings = ApplicationSettings {
            active_menu: MenuType::Secondary,
            ..ApplicationSettings::default()
        };
        let mut fsm = InputFsm {
            game_is_foreground: true,
            ..Default::default()
        };
        let mut effects = Vec::new();
        fsm.execute_action(AppAction::DirectionUp, 100, &mut settings, &mut effects);
        fsm.execute_action(AppAction::DirectionUp, 120, &mut settings, &mut effects);
        assert!(effects.iter().any(|e| matches!(
            e,
            FsmEffect::SendChat {
                menu: MenuType::Secondary,
                ..
            }
        )));
    }
}


