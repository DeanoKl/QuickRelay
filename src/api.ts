import { invoke } from "@tauri-apps/api/core";
import type {
  ApplicationSettings,
  BackupRecord,
  ChatChannel,
  ControllerInfo,
  GameProfile,
  KickoffAlertPayload,
  LogEntry,
  OverlaySettings,
  Preset,
  ScoreboardReading,
  ScoreboardSettings,
  ScoreboardState,
  SessionHistory,
  SnapGuideLayout,
} from "./types";

export const api = {
  getSettings: () => invoke<ApplicationSettings>("get_settings"),
  /** Tells the backend that input-relevant settings are being edited and not yet saved. */
  beginSettingsSave: () => invoke<void>("begin_settings_save"),
  saveSettings: (newSettings: ApplicationSettings) =>
    invoke<BackupRecord>("save_settings", { newSettings }),
  setAppEnabled: (enabled: boolean) => invoke<void>("set_app_enabled", { enabled }),

  createPreset: (name: string) => invoke<Preset>("create_preset", { name }),
  savePreset: (preset: Preset) => invoke<void>("save_preset", { preset }),
  duplicatePreset: (presetId: string) => invoke<Preset>("duplicate_preset", { presetId }),
  deletePreset: (presetId: string) => invoke<void>("delete_preset", { presetId }),
  reorderPresets: (orderedIds: string[]) => invoke<void>("reorder_presets", { orderedIds }),
  setActivePreset: (presetId: string) => invoke<void>("set_active_preset", { presetId }),
  exportPresets: (presetIds: string[] | null) =>
    invoke<string>("export_presets", { presetIds }),
  exportPresetsToFile: (presetIds: string[] | null, filenameHint?: string) =>
    invoke<string>("export_presets_to_file", { presetIds, filenameHint }),
  saveBackgroundMedia: (filename: string, bytes: Uint8Array) =>
    invoke<string>("save_background_media", bytes, {
      headers: { "x-filename": filename.replace(/[^A-Za-z0-9._-]/g, "_") },
    }),
  saveSoundEffect: (filename: string, bytes: Uint8Array) =>
    invoke<string>("save_sound_effect", bytes, {
      headers: { "x-filename": filename.replace(/[^A-Za-z0-9._-]/g, "_") },
    }),
  importPresets: (jsonPayload: string) => invoke<number>("import_presets", { jsonPayload }),

  saveGameProfile: (profile: GameProfile) => invoke<void>("save_game_profile", { profile }),
  deleteGameProfile: (profileId: string) => invoke<void>("delete_game_profile", { profileId }),

  listControllers: () => invoke<ControllerInfo[]>("list_controllers"),
  startInputRecording: () => invoke<void>("start_input_recording"),
  cancelInputRecording: () => invoke<void>("cancel_input_recording"),
  testSendChat: (channel: ChatChannel, text: string) =>
    invoke<string>("test_send_chat", { channel, text }),

  setOverlaysLocked: (locked: boolean) => invoke<void>("set_overlays_locked", { locked }),
  previewOverlaySettings: (overlays: OverlaySettings) =>
    invoke<void>("preview_overlay_settings", { overlays }),
  resetOverlayPositions: () => invoke<OverlaySettings>("reset_overlay_positions"),
  /** The fixed guide-line layout for the full-screen guide window. */
  snapGuideLayout: () => invoke<SnapGuideLayout | null>("snap_guide_layout"),
  /** Where the guide window actually is, in physical pixels, for diagnosing stretching. */
  snapGuideWindowReport: () => invoke<string[] | null>("snap_guide_window_report"),
  listBackups: () => invoke<BackupRecord[]>("list_backups"),
  restoreBackup: (backupId: string) =>
    invoke<ApplicationSettings>("restore_backup", { backupId }),
  deleteBackup: (backupId: string) => invoke<void>("delete_backup", { backupId }),
  openBackupFolder: () => invoke<string>("open_backup_folder"),

  resetSessionScore: () => invoke<void>("reset_session_score"),
  getSessionHistory: () => invoke<SessionHistory>("get_session_history"),
  exportSessionCsvToFile: (path: string) =>
    invoke<string>("export_session_csv_to_file", { path }),
  getShareCode: (presetId: string, author?: string) =>
    invoke<string>("get_share_code", { presetId, author: author ?? null }),
  isAutostartEnabled: () => invoke<boolean>("is_autostart_enabled"),
  setLoopbackMeter: (enabled: boolean, threshold?: number) =>
    invoke<void>("set_loopback_meter", { enabled, threshold: threshold ?? null }),

  scoreboardStatus: () => invoke<ScoreboardState>("scoreboard_status"),
  testScoreboard: () => invoke<ScoreboardReading>("test_scoreboard"),
  saveScoreboardPreview: (path: string) =>
    invoke<void>("save_scoreboard_preview", { path }),
  pickScoreboardRegion: () =>
    invoke<ScoreboardSettings>("pick_scoreboard_region"),
  finishScoreboardRegion: (box: [number, number, number, number] | null) =>
    invoke<void>("finish_scoreboard_region", { box }),

  getLogs: () => invoke<LogEntry[]>("get_logs"),
  clearLogs: () => invoke<void>("clear_logs"),
  getKickoffAlert: () => invoke<KickoffAlertPayload>("get_kickoff_alert"),
  testKickoffVignette: () => invoke<void>("test_kickoff_vignette"),
};

