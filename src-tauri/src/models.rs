use chrono::Utc;
use serde::{Deserialize, Serialize};
use uuid::Uuid;

pub const SCHEMA_VERSION: u32 = 1;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ThemeMode {
    Dark,
    Light,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum ChatChannel {
    Public,
    Team,
    Party,
}

impl ChatChannel {
    pub const ALL: [ChatChannel; 3] = [ChatChannel::Public, ChatChannel::Team, ChatChannel::Party];
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ChannelOverride {
    Inherit,
    Public,
    Team,
    Party,
}

impl ChannelOverride {
    pub fn resolve(self, fallback: ChatChannel) -> ChatChannel {
        match self {
            ChannelOverride::Inherit => fallback,
            ChannelOverride::Public => ChatChannel::Public,
            ChannelOverride::Team => ChatChannel::Team,
            ChannelOverride::Party => ChatChannel::Party,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Direction {
    Up,
    Down,
    Left,
    Right,
}

impl Direction {
    pub const ALL: [Direction; 4] = [
        Direction::Up,
        Direction::Down,
        Direction::Left,
        Direction::Right,
    ];

    pub fn index(self) -> usize {
        match self {
            Direction::Up => 0,
            Direction::Down => 1,
            Direction::Left => 2,
            Direction::Right => 3,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum MenuType {
    #[default]
    Primary,
    Secondary,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum PressMode {
    Hold,
    Single,
    Double,
    Triple,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum DeviceType {
    XInput,
    WinMM,
    Keyboard,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum ChimeKind {
    SecondaryMenu,
    AppEnabled,
    AppDisabled,
    ChannelPublic,
    ChannelTeam,
    ChannelParty,
    PresetSwitch,
}

/// When keyboard triggers are allowed to fire.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum KeyboardTriggerScope {
    /// Only while the target game is the foreground window. Prevents typing in other apps from triggering sends.
    GameOnly,
    /// While the game is foreground or the QuickRelay window is focused.
    GameOrQuickRelay,
    /// Always, even in other applications.
    Global,
}

/// Defaults to `GameOnly` so keyboard buttons configured by older versions cannot leak into other apps.
impl Default for KeyboardTriggerScope {
    fn default() -> Self {
        Self::GameOnly
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum AppAction {
    DirectionUp,
    DirectionDown,
    DirectionLeft,
    DirectionRight,
    SecondaryMenu,
    EnableApp,
    DisableApp,
    ToggleApp,
    CycleChatChannel,
    CyclePreset,
    NextPreset,
    PreviousPreset,
    SessionCounterUnlock,
    SessionCounterCommit,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct QuickChatMessage {
    pub id: String,
    pub slot_index: usize,
    pub menu_type: MenuType,
    pub direction: Direction,
    pub choice_index: usize,
    pub text: String,
    pub enabled: bool,
    pub channel_override: ChannelOverride,
}

impl QuickChatMessage {
    pub fn new(
        menu_type: MenuType,
        direction: Direction,
        choice_index: usize,
        text: impl Into<String>,
    ) -> Self {
        let slot_index = direction.index() * 4 + choice_index;
        Self {
            id: Uuid::new_v4().to_string(),
            slot_index,
            menu_type,
            direction,
            choice_index,
            text: text.into(),
            enabled: true,
            channel_override: ChannelOverride::Inherit,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct InputBinding {
    pub id: String,
    pub device_type: DeviceType,
    pub device_id: String,
    pub input_code: String,
    pub press_mode: PressMode,
    pub action: AppAction,
    pub enabled: bool,
    /// Set when this binding is the only trigger for its action on its device, so the same physical
    /// press may open the category menu and then pick a message (for example one controller button
    /// acting as the "Down" direction in a game where the D-Pad is taken).
    #[serde(default)]
    pub repeats: bool,
}

impl InputBinding {
    pub fn new(
        device_type: DeviceType,
        input_code: impl Into<String>,
        press_mode: PressMode,
        action: AppAction,
    ) -> Self {
        Self {
            id: Uuid::new_v4().to_string(),
            device_type,
            device_id: "default".to_string(),
            input_code: input_code.into(),
            press_mode,
            action,
            enabled: true,
            repeats: false,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Preset {
    pub id: String,
    pub name: String,
    pub enabled: bool,
    pub sort_order: usize,
    pub recall_shortcut: Option<InputBinding>,
    pub default_channel: ChannelOverride,
    pub primary_menu: Vec<QuickChatMessage>,
    pub secondary_menu: Vec<QuickChatMessage>,
}

impl Preset {
    pub fn empty(name: impl Into<String>, sort_order: usize) -> Self {
        let mut primary = Vec::with_capacity(16);
        let mut secondary = Vec::with_capacity(16);
        for dir in Direction::ALL {
            for choice in 0..4 {
                primary.push(QuickChatMessage::new(MenuType::Primary, dir, choice, ""));
                secondary.push(QuickChatMessage::new(MenuType::Secondary, dir, choice, ""));
            }
        }
        Self {
            id: Uuid::new_v4().to_string(),
            name: name.into(),
            enabled: true,
            sort_order,
            recall_shortcut: None,
            default_channel: ChannelOverride::Inherit,
            primary_menu: primary,
            secondary_menu: secondary,
        }
    }

    pub fn default_rocket_league() -> Self {
        let mut preset = Self::empty("Rocket League — Starter", 0);
        let primary_samples = [
            "I got it!",
            "Centering!",
            "In position.",
            "Take the shot!",
            "Defending...",
            "Need boost!",
            "Rotating back.",
            "Go for it!",
            "Nice shot!",
            "Great pass!",
            "Thanks!",
            "What a save!",
            "No problem.",
            "Close one!",
            "My bad...",
            "gg",
        ];
        for (i, text) in primary_samples.iter().enumerate() {
            preset.primary_menu[i].text = (*text).to_string();
        }
        preset.secondary_menu[0].text = "Faking.".to_string();
        preset.secondary_menu[1].text = "Bumping!".to_string();
        preset.secondary_menu[4].text = "All yours.".to_string();
        preset.secondary_menu[8].text = "Calculated.".to_string();
        preset.secondary_menu[12].text = "One more game?".to_string();
        preset
    }

    pub fn message_for(&self, menu: MenuType, first: Direction, second: Direction) -> Option<&QuickChatMessage> {
        let idx = first.index() * 4 + second.index();
        match menu {
            MenuType::Primary => self.primary_menu.get(idx),
            MenuType::Secondary => self.secondary_menu.get(idx),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GameProfile {
    pub id: String,
    pub name: String,
    pub process_names: Vec<String>,
    pub public_chat_key: String,
    pub team_chat_key: String,
    pub party_chat_key: String,
    pub chat_open_delay_ms: u64,
    pub auto_preset_id: Option<String>,
}

impl GameProfile {
    pub fn default_rocket_league() -> Self {
        Self {
            id: "rocket-league".to_string(),
            name: "Rocket League".to_string(),
            process_names: vec!["RocketLeague.exe".to_string()],
            public_chat_key: "T".to_string(),
            team_chat_key: "Y".to_string(),
            party_chat_key: "U".to_string(),
            chat_open_delay_ms: 65,
            auto_preset_id: None,
        }
    }

    pub fn chat_key_for(&self, channel: ChatChannel) -> &str {
        match channel {
            ChatChannel::Public => &self.public_chat_key,
            ChatChannel::Team => &self.team_chat_key,
            ChatChannel::Party => &self.party_chat_key,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct OverlayWidgetConfig {
    pub enabled: bool,
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
    pub opacity: f64,
    pub font_scale: f64,
}

fn default_true() -> bool {
    true
}

fn default_clock_overlay() -> OverlayWidgetConfig {
    OverlayWidgetConfig {
        enabled: false,
        x: 0.42,
        y: 0.88,
        width: 300.0,
        height: 96.0,
        opacity: 0.9,
        font_scale: 1.0,
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct OverlaySettings {
    pub locked: bool,
    #[serde(default)]
    pub only_show_in_game: bool,
    #[serde(default = "default_true")]
    pub hide_when_paused: bool,
    #[serde(default = "default_true")]
    pub show_snap_guides: bool,
    pub status: OverlayWidgetConfig,
    pub preview: OverlayWidgetConfig,
    pub counter: OverlayWidgetConfig,
    #[serde(default = "default_clock_overlay")]
    pub clock: OverlayWidgetConfig,
}

impl OverlaySettings {
    /// Resets positions and sizes to defaults while preserving lock/visibility toggles.
    pub fn reset_preserving_toggles(&self) -> Self {
        let defaults = Self::default();
        let keep_enabled = |orig: &OverlayWidgetConfig, fresh: OverlayWidgetConfig| OverlayWidgetConfig {
            enabled: orig.enabled,
            ..fresh
        };
        Self {
            locked: self.locked,
            only_show_in_game: self.only_show_in_game,
            hide_when_paused: self.hide_when_paused,
            show_snap_guides: self.show_snap_guides,
            status: keep_enabled(&self.status, defaults.status),
            preview: keep_enabled(&self.preview, defaults.preview),
            counter: keep_enabled(&self.counter, defaults.counter),
            clock: keep_enabled(&self.clock, defaults.clock),
        }
    }
}

impl Default for OverlaySettings {
    fn default() -> Self {
        Self {
            locked: true,
            only_show_in_game: false,
            hide_when_paused: true,
            show_snap_guides: true,
            status: OverlayWidgetConfig {
                enabled: true,
                x: 0.02,
                y: 0.03,
                width: 260.0,
                height: 76.0,
                opacity: 0.9,
                font_scale: 1.0,
            },
            preview: OverlayWidgetConfig {
                enabled: true,
                x: 0.02,
                y: 0.14,
                width: 300.0,
                height: 156.0,
                opacity: 0.94,
                font_scale: 1.0,
            },
            counter: OverlayWidgetConfig {
                enabled: false,
                x: 0.80,
                y: 0.03,
                width: 210.0,
                height: 76.0,
                opacity: 0.9,
                font_scale: 1.0,
            },
            clock: default_clock_overlay(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ChimeChannelConfig {
    pub enabled: bool,
    pub volume: f32,
    #[serde(default)]
    pub custom_path: String,
}

impl Default for ChimeChannelConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            volume: 0.7,
            custom_path: String::new(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SoundSettings {
    pub master_volume: f32,
    pub secondary_menu: ChimeChannelConfig,
    pub app_enabled: ChimeChannelConfig,
    pub app_disabled: ChimeChannelConfig,
    pub public_channel: ChimeChannelConfig,
    pub team_channel: ChimeChannelConfig,
    pub party_channel: ChimeChannelConfig,
    pub preset_switch: ChimeChannelConfig,
}

impl Default for SoundSettings {
    fn default() -> Self {
        Self {
            master_volume: 0.8,
            secondary_menu: ChimeChannelConfig::default(),
            app_enabled: ChimeChannelConfig::default(),
            app_disabled: ChimeChannelConfig::default(),
            public_channel: ChimeChannelConfig::default(),
            team_channel: ChimeChannelConfig::default(),
            party_channel: ChimeChannelConfig::default(),
            preset_switch: ChimeChannelConfig::default(),
        }
    }
}

/// Warns when sound is audible in the shared output/input loopback stream, i.e. an open mic is
/// almost certainly transmitting game audio. Useful for push-to-talk players.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LoopbackMeterSettings {
    pub enabled: bool,
    pub threshold: f32,
}

impl Default for LoopbackMeterSettings {
    fn default() -> Self {
        Self {
            enabled: false,
            threshold: crate::audio::DEFAULT_SILENCE_THRESHOLD,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
pub struct SessionCounterState {
    pub score: i32,
    pub armed: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ScoreboardSettings {
    pub enabled: bool,
    /// Screen region in physical pixels where the blue score is.
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
    /// How long one confirmed reading is trusted before falling back to the session counter.
    pub stale_after_ms: u64,
}

impl Default for ScoreboardSettings {
    fn default() -> Self {
        // Defaults match the layout shipped with the HUD in the app's reference screenshot: the
        // scoreboard strip runs across the top middle of a 1920x1080 display, with the blue score on
        // the left, the clock in the middle and the orange score on the right. The region is wide
        // enough for double-digit scores and is ignored while `enabled` is false.
        Self {
            enabled: false,
            x: 660,
            y: 28,
            width: 620,
            height: 44,
            stale_after_ms: 5000,
        }
    }
}

fn default_surface_style() -> String {
    "elevated".to_string()
}

fn default_bg_image_opacity() -> f32 {
    0.25
}

fn default_panel_opacity() -> f32 {
    1.0
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct AppearanceSettings {
    pub preset: String,
    pub accent_color: String,
    pub corner_style: String,
    pub font_size: u8,
    #[serde(default = "default_surface_style")]
    pub surface_style: String,
    #[serde(default)]
    pub custom_bg_color: String,
    #[serde(default)]
    pub custom_panel_color: String,
    #[serde(default)]
    pub custom_text_color: String,
    #[serde(default)]
    pub bg_image_url: String,
    #[serde(default)]
    pub bg_media_path: String,
    #[serde(default)]
    pub bg_media_type: String,
    #[serde(default = "default_bg_image_opacity")]
    pub bg_image_opacity: f32,
    #[serde(default)]
    pub bg_image_blur: u8,
    #[serde(default = "default_panel_opacity")]
    pub panel_opacity: f32,
}

impl Default for AppearanceSettings {
    fn default() -> Self {
        Self {
            preset: "tactical-dark".to_string(),
            accent_color: "#22d3ee".to_string(),
            corner_style: "balanced".to_string(),
            font_size: 13,
            surface_style: default_surface_style(),
            custom_bg_color: String::new(),
            custom_panel_color: String::new(),
            custom_text_color: String::new(),
            bg_image_url: String::new(),
            bg_media_path: String::new(),
            bg_media_type: String::new(),
            bg_image_opacity: default_bg_image_opacity(),
            bg_image_blur: 0,
            panel_opacity: default_panel_opacity(),
        }
    }
}

fn default_vignette_duration_ms() -> u64 {
    3500
}
fn default_one_f32() -> f32 {
    1.0
}
fn default_start_color() -> String {
    "#facc15".to_string()
}
fn default_mid_color() -> String {
    "#f97316".to_string()
}
fn default_end_color() -> String {
    "#ef4444".to_string()
}

/// Countdown/kickoff warning thresholds on the Status overlay and tabbed-out monitor vignette.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct KickoffWarningSettings {
    pub enabled: bool,
    pub warn_secs: u32,
    pub urgent_secs: u32,
    #[serde(default = "default_true")]
    pub vignette_enabled: bool,
    #[serde(default = "default_vignette_duration_ms")]
    pub vignette_duration_ms: u64,
    #[serde(default = "default_one_f32")]
    pub vignette_beat_hz: f32,
    #[serde(default = "default_one_f32")]
    pub vignette_intensity: f32,
    #[serde(default = "default_one_f32")]
    pub vignette_thickness: f32,
    #[serde(default = "default_start_color")]
    pub vignette_start_color: String,
    #[serde(default = "default_mid_color")]
    pub vignette_mid_color: String,
    #[serde(default = "default_end_color")]
    pub vignette_end_color: String,
    #[serde(default = "default_true")]
    pub vignette_play_chime: bool,
}

impl KickoffWarningSettings {
    /// Ensures `warn_secs >= 2`, `urgent_secs < warn_secs`, and vignette parameters stay in safe ranges.
    pub fn clamp(&mut self) {
        self.warn_secs = self.warn_secs.max(2);
        if self.urgent_secs >= self.warn_secs {
            self.urgent_secs = self.warn_secs - 1;
        }
        self.vignette_duration_ms = self.vignette_duration_ms.clamp(1500, 10_000);
        self.vignette_beat_hz = self.vignette_beat_hz.clamp(0.5, 4.0);
        self.vignette_intensity = self.vignette_intensity.clamp(0.25, 2.0);
        self.vignette_thickness = self.vignette_thickness.clamp(0.5, 2.5);
    }
}

impl Default for KickoffWarningSettings {
    fn default() -> Self {
        Self {
            enabled: true,
            warn_secs: 30,
            urgent_secs: 10,
            vignette_enabled: true,
            vignette_duration_ms: default_vignette_duration_ms(),
            vignette_beat_hz: 1.0,
            vignette_intensity: 1.0,
            vignette_thickness: 1.0,
            vignette_start_color: default_start_color(),
            vignette_mid_color: default_mid_color(),
            vignette_end_color: default_end_color(),
            vignette_play_chime: true,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ApplicationSettings {
    pub schema_version: u32,
    pub enabled: bool,
    pub active_preset_id: String,
    pub active_game_profile_id: String,
    pub current_channel: ChatChannel,
    pub enabled_channels: Vec<ChatChannel>,
    pub first_press_timeout_ms: u64,
    pub debounce_ms: u64,
    pub multi_press_window_ms: u64,
    pub hold_threshold_ms: u64,
    pub theme: ThemeMode,
    #[serde(default)]
    pub appearance: AppearanceSettings,
    pub launch_on_startup: bool,
    pub launch_minimized: bool,
    #[serde(default)]
    pub keyboard_trigger_scope: KeyboardTriggerScope,
    /// Single key (or key name such as `F12`) that instantly hides the window, pauses QuickRelay
    /// and hides the overlays. Empty means no panic key.
    #[serde(default)]
    pub panic_key: String,
    pub wizard_completed: bool,
    pub presets: Vec<Preset>,
    pub game_profiles: Vec<GameProfile>,
    pub bindings: Vec<InputBinding>,
    pub overlays: OverlaySettings,
    pub sounds: SoundSettings,
    #[serde(default)]
    pub loopback_meter: LoopbackMeterSettings,
    /// Screen capture of the in-game scoreboard, used for `{score}` and `{time}`.
    #[serde(default)]
    pub scoreboard: ScoreboardSettings,
    #[serde(default)]
    pub kickoff_warning: KickoffWarningSettings,
    #[serde(default)]
    pub active_menu: MenuType,
    pub session_counter: SessionCounterState,
}

impl Default for ApplicationSettings {
    fn default() -> Self {
        let starter_preset = Preset::default_rocket_league();
        let starter_id = starter_preset.id.clone();
        let rl_profile = GameProfile::default_rocket_league();
        let rl_profile_id = rl_profile.id.clone();

        Self {
            schema_version: SCHEMA_VERSION,
            enabled: true,
            active_preset_id: starter_id,
            active_game_profile_id: rl_profile_id,
            current_channel: ChatChannel::Team,
            enabled_channels: vec![ChatChannel::Public, ChatChannel::Team, ChatChannel::Party],
            first_press_timeout_ms: 1500,
            debounce_ms: 30,
            multi_press_window_ms: 280,
            hold_threshold_ms: 350,
            theme: ThemeMode::Dark,
            appearance: AppearanceSettings::default(),
            launch_on_startup: false,
            launch_minimized: false,
            keyboard_trigger_scope: KeyboardTriggerScope::default(),
            panic_key: String::new(),
            wizard_completed: false,
            presets: vec![starter_preset],
            game_profiles: vec![rl_profile],
            bindings: vec![
                InputBinding::new(DeviceType::XInput, "DPadUp", PressMode::Single, AppAction::DirectionUp),
                InputBinding::new(DeviceType::XInput, "DPadDown", PressMode::Single, AppAction::DirectionDown),
                InputBinding::new(DeviceType::XInput, "DPadLeft", PressMode::Single, AppAction::DirectionLeft),
                InputBinding::new(DeviceType::XInput, "DPadRight", PressMode::Single, AppAction::DirectionRight),
                InputBinding::new(DeviceType::XInput, "LeftShoulder", PressMode::Single, AppAction::SecondaryMenu),
                InputBinding::new(DeviceType::Keyboard, "F9", PressMode::Single, AppAction::ToggleApp),
                InputBinding::new(DeviceType::Keyboard, "F10", PressMode::Single, AppAction::CycleChatChannel),
            ],
            overlays: OverlaySettings::default(),
            sounds: SoundSettings::default(),
            loopback_meter: LoopbackMeterSettings::default(),
            scoreboard: ScoreboardSettings::default(),
            kickoff_warning: KickoffWarningSettings::default(),
            active_menu: MenuType::Primary,
            session_counter: SessionCounterState::default(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BackupRecord {
    pub id: String,
    pub timestamp: String,
    pub app_version: String,
    pub schema_version: u32,
    pub file_path: String,
}

#[cfg(test)]
mod history_tests {
    use super::*;

    fn history(deltas: &[i32]) -> SessionHistory {
        let mut h = SessionHistory::default();
        for (i, d) in deltas.iter().enumerate() {
            h.record(*d, *d, "Preset", "Game");
            assert_eq!(h.matches[i].delta, *d);
        }
        h
    }

    #[test]
    fn new_fields_are_written_and_read_back() {
        let mut settings = ApplicationSettings {
            keyboard_trigger_scope: KeyboardTriggerScope::Global,
            ..ApplicationSettings::default()
        };
        settings.loopback_meter.enabled = true;
        settings.loopback_meter.threshold = 0.02;
        settings.bindings[0].repeats = true;

        let json = serde_json::to_string(&settings).unwrap();
        for key in ["keyboard_trigger_scope", "loopback_meter", "\"repeats\"", "threshold"] {
            assert!(json.contains(key), "missing {key} in serialized settings");
        }

        let back: ApplicationSettings = serde_json::from_str(&json).unwrap();
        assert_eq!(back.keyboard_trigger_scope, KeyboardTriggerScope::Global);
        assert!(back.loopback_meter.enabled);
        assert!((back.loopback_meter.threshold - 0.02).abs() < 1e-6);
        assert!(back.bindings[0].repeats);

        // Older files without the new fields must still load with safe defaults.
        let mut value: serde_json::Value = serde_json::from_str(&json).unwrap();
        let obj = value.as_object_mut().unwrap();
        obj.remove("keyboard_trigger_scope");
        obj.remove("loopback_meter");
        for b in obj["bindings"].as_array_mut().unwrap() {
            b.as_object_mut().unwrap().remove("repeats");
        }
        let old: ApplicationSettings = serde_json::from_value(value).unwrap();
        assert_eq!(old.keyboard_trigger_scope, KeyboardTriggerScope::GameOnly);
        assert!(!old.loopback_meter.enabled);
        assert!(!old.bindings[0].repeats);
    }

    #[test]
    fn stats_count_wins_losses_and_net() {
        let h = history(&[1, 1, -2, 3]);
        assert_eq!(h.wins(), 3);
        assert_eq!(h.losses(), 1);
        assert_eq!(h.net(), 3);
        // Two wins, then a loss, then one win: the longest run is 2.
        assert_eq!(h.best_streak(), 2);
    }

    #[test]
    fn current_streak_reports_latest_run() {
        let h = history(&[1, 1, 1, -1, -1]);
        assert_eq!(h.current_streak(), ('L', 2));
        assert_eq!(history(&[]).current_streak(), ('-', 0));
        assert_eq!(history(&[1, 1, 0]).current_streak(), ('-', 0));
    }

    #[test]
    fn history_is_capped() {
        let mut h = SessionHistory::default();
        for i in 0..(SessionHistory::MAX_ENTRIES + 25) {
            h.record(1, i as i32, "P", "G");
        }
        assert_eq!(h.matches.len(), SessionHistory::MAX_ENTRIES);
    }

    #[test]
    fn csv_has_header_and_quotes_preset_names() {
        let mut h = SessionHistory::default();
        h.record(2, 2, "Say \"hi\"", "Game");
        let csv = h.to_csv();
        let mut lines = csv.lines();
        assert_eq!(lines.next(), Some("timestamp,delta,score_after,preset,game"));
        let row = lines.next().unwrap();
        assert!(row.contains(",2,2,\"Say 'hi'\",\"Game\""));
    }

    mod csv_properties {
        use super::*;
        use proptest::prelude::*;

        proptest! {
            /// Preset and game names are free text. Line breaks are stripped and inner quotes are
            /// replaced, so every row keeps exactly five fields and no stray quote can break out of
            /// its column, whatever the user typed.
            #[test]
            fn every_row_keeps_five_fields(
                preset in ".*",
                game in ".*",
                delta in -100i32..100,
                score in -1000i32..1000,
            ) {
                let mut history = SessionHistory::default();
                history.record(delta, score, &preset, &game);
                let csv = history.to_csv();
                let mut lines = csv.lines();
                prop_assert_eq!(lines.next(), Some("timestamp,delta,score_after,preset,game"));
                let row = lines.next().unwrap();
                prop_assert!(!row.contains('\n') && !row.contains('\r'));

                // Field count, ignoring commas inside the two quoted columns.
                let mut in_quotes = false;
                let mut fields = 1;
                for ch in row.chars() {
                    match ch {
                        '"' => in_quotes = !in_quotes,
                        ',' if !in_quotes => fields += 1,
                        _ => {}
                    }
                }
                prop_assert_eq!(fields, 5, "row {:?}", row);
                prop_assert!(!in_quotes, "unbalanced quotes in {:?}", row);
            }
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ExportBundle {
    pub schema_version: u32,
    pub exported_at: String,
    pub presets: Vec<Preset>,
    /// Set by "Copy as share code": the whole file is the preset's text alone.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub share_code: Option<PresetShareCode>,
}

/// A single preset packed for sharing through chat, Discord or a forum post.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PresetShareCode {
    pub id: String,
    pub name: String,
    pub author: String,
    pub created_at: String,
    pub preset: Preset,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SessionEntry {
    pub id: String,
    pub timestamp: String,
    pub delta: i32,
    pub score_after: i32,
    pub preset_name: String,
    pub game_profile: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SessionHistory {
    pub schema_version: u32,
    pub matches: Vec<SessionEntry>,
}

impl Default for SessionHistory {
    fn default() -> Self {
        Self {
            schema_version: SCHEMA_VERSION,
            matches: Vec::new(),
        }
    }
}

impl SessionHistory {
    pub const MAX_ENTRIES: usize = 1000;

    pub fn record(&mut self, delta: i32, score_after: i32, preset_name: &str, game_profile: &str) {
        self.matches.push(SessionEntry {
            id: Uuid::new_v4().to_string(),
            timestamp: Utc::now().to_rfc3339(),
            delta,
            score_after,
            preset_name: preset_name.to_string(),
            game_profile: game_profile.to_string(),
        });
        if self.matches.len() > Self::MAX_ENTRIES {
            let excess = self.matches.len() - Self::MAX_ENTRIES;
            self.matches.drain(..excess);
        }
    }

    pub fn wins(&self) -> usize {
        self.matches.iter().filter(|m| m.delta > 0).count()
    }

    pub fn losses(&self) -> usize {
        self.matches.iter().filter(|m| m.delta < 0).count()
    }

    pub fn net(&self) -> i32 {
        self.matches.iter().map(|m| m.delta).sum()
    }

    /// Longest run of wins in recorded order.
    pub fn best_streak(&self) -> usize {
        let mut best = 0;
        let mut run = 0;
        for m in &self.matches {
            if m.delta > 0 {
                run += 1;
                best = best.max(run);
            } else {
                run = 0;
            }
        }
        best
    }

    pub fn current_streak(&self) -> (char, usize) {
        let mut iter = self.matches.iter().rev();
        let Some(first) = iter.next() else {
            return ('-', 0);
        };
        let sign = if first.delta > 0 {
            'W'
        } else if first.delta < 0 {
            'L'
        } else {
            return ('-', 0);
        };
        let mut count = 1;
        for m in iter {
            let s = if m.delta > 0 {
                'W'
            } else if m.delta < 0 {
                'L'
            } else {
                break;
            };
            if s != sign {
                break;
            }
            count += 1;
        }
        (sign, count)
    }

    /// CSV with a header row. Preset and game names are free text, so line breaks are stripped (they
    /// would otherwise split one match across two rows) and inner quotes are replaced rather than
    /// escaped, so the field count stays exactly five.
    pub fn to_csv(&self) -> String {
        let clean = |s: &str| {
            s.replace(['\r', '\n'], " ")
                .replace('"', "'")
                .trim()
                .to_string()
        };
        let mut out = String::from("timestamp,delta,score_after,preset,game\n");
        for m in &self.matches {
            out.push_str(&format!(
                "{},{},{},\"{}\",\"{}\"\n",
                m.timestamp,
                m.delta,
                m.score_after,
                clean(&m.preset_name),
                clean(&m.game_profile)
            ));
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn legacy_settings_without_clock_snap_guides_or_kickoff_deserializes() {
        let mut val = serde_json::to_value(ApplicationSettings::default()).unwrap();
        let obj = val.as_object_mut().unwrap();
        obj.remove("kickoff_warning");
        let ov = obj.get_mut("overlays").unwrap().as_object_mut().unwrap();
        ov.remove("clock");
        ov.remove("show_snap_guides");

        let parsed: ApplicationSettings = serde_json::from_value(val).unwrap();
        assert!(!parsed.overlays.clock.enabled);
        assert_eq!(parsed.overlays.clock.width, 300.0);
        assert!(parsed.overlays.show_snap_guides);
        assert!(parsed.kickoff_warning.enabled);
        assert_eq!(parsed.kickoff_warning.warn_secs, 30);
        assert_eq!(parsed.kickoff_warning.urgent_secs, 10);
    }

    #[test]
    fn reset_preserving_toggles_keeps_clock_enabled_and_resets_position() {
        let mut ov = OverlaySettings::default();
        ov.clock.enabled = true;
        ov.clock.x = 0.1;
        ov.clock.y = 0.2;
        ov.show_snap_guides = false;

        let reset = ov.reset_preserving_toggles();
        assert!(reset.clock.enabled);
        assert!(!reset.show_snap_guides);
        assert_eq!(reset.clock.x, OverlaySettings::default().clock.x);
        assert_eq!(reset.clock.y, OverlaySettings::default().clock.y);
    }

    #[test]
    fn kickoff_warning_clamp_enforces_urgent_below_warn() {
        let mut kw = KickoffWarningSettings {
            enabled: true,
            warn_secs: 15,
            urgent_secs: 20,
            ..Default::default()
        };
        kw.clamp();
        assert_eq!(kw.warn_secs, 15);
        assert_eq!(kw.urgent_secs, 14);

        let mut tiny = KickoffWarningSettings {
            enabled: true,
            warn_secs: 0,
            urgent_secs: 5,
            ..Default::default()
        };
        tiny.clamp();
        assert_eq!(tiny.warn_secs, 2);
        assert_eq!(tiny.urgent_secs, 1);
    }
}
