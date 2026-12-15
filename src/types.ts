export type ThemeMode = "Dark" | "Light";

export interface AppearanceSettings {
  preset: string;
  accent_color: string;
  corner_style: string;
  font_size: number;
  surface_style?: string;
  custom_bg_color?: string;
  custom_panel_color?: string;
  custom_text_color?: string;
  bg_image_url?: string;
  bg_media_path?: string;
  bg_media_type?: string;
  bg_image_opacity?: number;
  bg_image_blur?: number;
  panel_opacity?: number;
}
export type ChatChannel = "Public" | "Team" | "Party";
export type ChannelOverride = "Inherit" | "Public" | "Team" | "Party";
export type Direction = "Up" | "Down" | "Left" | "Right";
export type MenuType = "Primary" | "Secondary";
export type PressMode = "Hold" | "Single" | "Double" | "Triple";
export type DeviceType = "XInput" | "WinMM" | "Keyboard";

export type AppAction =
  | "DirectionUp"
  | "DirectionDown"
  | "DirectionLeft"
  | "DirectionRight"
  | "SecondaryMenu"
  | "EnableApp"
  | "DisableApp"
  | "ToggleApp"
  | "CycleChatChannel"
  | "CyclePreset"
  | "NextPreset"
  | "PreviousPreset"
  | "SessionCounterUnlock"
  | "SessionCounterCommit";

export interface QuickChatMessage {
  id: string;
  slot_index: number;
  menu_type: MenuType;
  direction: Direction;
  choice_index: number;
  text: string;
  enabled: boolean;
  channel_override: ChannelOverride;
}

export interface InputBinding {
  id: string;
  device_type: DeviceType;
  device_id: string;
  input_code: string;
  press_mode: PressMode;
  action: AppAction;
  enabled: boolean;
  /** True when this is the only trigger for its action on its device: one press can open a category
   * and then pick a message. Set by the Controls UI. */
  repeats?: boolean;
}

export interface Preset {
  id: string;
  name: string;
  enabled: boolean;
  sort_order: number;
  recall_shortcut: InputBinding | null;
  default_channel: ChannelOverride;
  primary_menu: QuickChatMessage[];
  secondary_menu: QuickChatMessage[];
}

export interface GameProfile {
  id: string;
  name: string;
  process_names: string[];
  public_chat_key: string;
  team_chat_key: string;
  party_chat_key: string;
  chat_open_delay_ms: number;
  auto_preset_id: string | null;
}

export interface OverlayWidgetConfig {
  enabled: boolean;
  x: number;
  y: number;
  width: number;
  height: number;
  opacity: number;
  font_scale: number;
}

export interface OverlaySettings {
  locked: boolean;
  only_show_in_game?: boolean;
  hide_when_paused?: boolean;
  show_snap_guides?: boolean;
  status: OverlayWidgetConfig;
  preview: OverlayWidgetConfig;
  counter: OverlayWidgetConfig;
  clock?: OverlayWidgetConfig;
}

/** Snap lines the backend lands an overlay on, in physical pixels. */
export interface SnapTargets {
  left: number;
  center_x: number;
  right: number;
  third_x: number;
  two_thirds_x: number;
  quarter_x: number;
  three_quarters_x: number;
  golden_x0: number;
  golden_x1: number;
  top: number;
  center_y: number;
  bottom: number;
  third_y: number;
  two_thirds_y: number;
  quarter_y: number;
  three_quarters_y: number;
  golden_y0: number;
  golden_y1: number;
  distance: number;
}

export interface OverlayBox {
  label: string;
  name: string;
  x: number;
  y: number;
  width: number;
  height: number;
}

/**
 * The fixed screen layout the guide window draws. It depends only on the monitor and the saved
 * overlay positions, never on which window is being dragged, so the lines stay put.
 */
export interface SnapGuideLayout {
  monitor_x: number;
  monitor_y: number;
  monitor_width: number;
  monitor_height: number;
  targets: SnapTargets;
  overlay_boxes: OverlayBox[];
}

export interface KickoffWarningSettings {  enabled: boolean;
  warn_secs: number;
  urgent_secs: number;
  vignette_enabled?: boolean;
  vignette_duration_ms?: number;
  vignette_beat_hz?: number;
  vignette_intensity?: number;
  vignette_thickness?: number;
  vignette_start_color?: string;
  vignette_mid_color?: string;
  vignette_end_color?: string;
  vignette_play_chime?: boolean;
}

export interface KickoffAlertPayload {
  active: boolean;
  duration_ms: number;
  remaining_ms: number;
  beat_hz: number;
  intensity: number;
  thickness: number;
  start_color: string;
  mid_color: string;
  end_color: string;
}

export interface ChimeChannelConfig {
  enabled: boolean;
  volume: number;
  custom_path?: string;
}

export interface SoundSettings {
  master_volume: number;
  secondary_menu: ChimeChannelConfig;
  app_enabled: ChimeChannelConfig;
  app_disabled: ChimeChannelConfig;
  public_channel: ChimeChannelConfig;
  team_channel: ChimeChannelConfig;
  party_channel: ChimeChannelConfig;
  preset_switch: ChimeChannelConfig;
}

export interface SessionCounterState {
  score: number;
  armed: boolean;
}

export type KeyboardTriggerScope = "GameOnly" | "GameOrQuickRelay" | "Global";

export interface LoopbackMeterSettings {
  enabled: boolean;
  threshold: number;
}

/** Screen region the scoreboard reader samples, in physical pixels. */
export interface ScoreboardSettings {
  enabled: boolean;
  x: number;
  y: number;
  width: number;
  height: number;
  stale_after_ms: number;
}

/** What the scoreboard reader last saw, and why it failed if it did. */
export interface ScoreboardReading {
  detected: boolean;
  score: number | null;
  opponent_score: number | null;
  clock_secs: number | null;
  score_color?: string | null;
  opponent_score_color?: string | null;
}

export interface ScoreboardState {
  reading: ScoreboardReading | null;
  last_error: string | null;
}

export interface ApplicationSettings {
  schema_version: number;
  enabled: boolean;
  active_preset_id: string;
  active_game_profile_id: string;
  current_channel: ChatChannel;
  enabled_channels: ChatChannel[];
  first_press_timeout_ms: number;
  debounce_ms: number;
  multi_press_window_ms: number;
  hold_threshold_ms: number;
  theme: ThemeMode;
  appearance: AppearanceSettings;
  launch_on_startup: boolean;
  launch_minimized: boolean;
  keyboard_trigger_scope: KeyboardTriggerScope;
  /** Key name that hides the window, pauses QuickRelay and hides overlays. Empty = unused. */
  panic_key: string;
  wizard_completed: boolean;
  presets: Preset[];
  game_profiles: GameProfile[];
  bindings: InputBinding[];
  overlays: OverlaySettings;
  sounds: SoundSettings;
  loopback_meter: LoopbackMeterSettings;
  session_counter: SessionCounterState;
  scoreboard: ScoreboardSettings;
  kickoff_warning?: KickoffWarningSettings;
  active_menu?: MenuType;
}

export interface SessionEntry {
  id: string;
  timestamp: string;
  delta: number;
  score_after: number;
  preset_name: string;
  game_profile: string;
}

export interface SessionHistory {
  schema_version: number;
  matches: SessionEntry[];
}

export interface LoopbackPayload {
  playing: boolean;
  level: number;
}

/** Payload of `quickrelay://hold-progress`; `null` means no Hold binding is currently held. */
export interface HoldProgressPayload {
  progress: number | null;
}

export interface BackupRecord {
  id: string;
  timestamp: string;
  app_version: string;
  schema_version: number;
  file_path: string;
}

export interface ControllerInfo {
  id: string;
  name: string;
  backend: string;
  connected: boolean;
}

export interface LogEntry {
  timestamp: string;
  message: string;
}

export type ChimeKind =
  | "SecondaryMenu"
  | "AppEnabled"
  | "AppDisabled"
  | "ChannelPublic"
  | "ChannelTeam"
  | "ChannelParty"
  | "PresetSwitch";

export interface StatusChangedPayload {
  enabled: boolean;
  active_preset_id: string;
  active_preset_name: string;
  current_channel: string;
  game_foreground: boolean;
  foreground_process: string | null;
  controllers_connected: number;
}

export interface CounterChangedPayload {
  score: number;
  armed: boolean;
  pending_sign: number | null;
  pending_digits: string;
}

export type FsmPhasePayload =
  | "Idle"
  | { PrimaryCategorySelected: { first: Direction; started_at_ms: number } }
  | { SecondaryArmed: { started_at_ms: number } }
  | { SecondaryCategorySelected: { first: Direction; started_at_ms: number } };
