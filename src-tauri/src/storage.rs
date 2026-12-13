use crate::models::{
    ApplicationSettings, BackupRecord, ExportBundle, Preset, PresetShareCode, SessionHistory,
    SCHEMA_VERSION,
};
use chrono::Utc;
use std::fs;
use std::path::{Path, PathBuf};
use thiserror::Error;
use uuid::Uuid;

#[derive(Debug, Error)]
pub enum StorageError {
    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),
    #[error("Invalid JSON data: {0}")]
    Json(#[from] serde_json::Error),
    #[error("Backup not found: {0}")]
    BackupNotFound(String),
    #[error("Unsupported or invalid schema version: {0}")]
    InvalidSchema(u32),
}

pub struct StorageManager {
    root_dir: PathBuf,
}

impl StorageManager {
    pub fn new(root_dir: impl Into<PathBuf>) -> Self {
        Self {
            root_dir: root_dir.into(),
        }
    }

    pub fn root_dir(&self) -> &Path {
        &self.root_dir
    }

    pub fn settings_path(&self) -> PathBuf {
        self.root_dir.join("settings.json")
    }

    pub fn backups_dir(&self) -> PathBuf {
        self.root_dir.join("backups")
    }

    pub fn exports_dir(&self) -> PathBuf {
        self.root_dir.join("exports")
    }

    pub fn backgrounds_dir(&self) -> PathBuf {
        self.root_dir.join("backgrounds")
    }

    pub fn sounds_dir(&self) -> PathBuf {
        self.root_dir.join("sounds")
    }

    pub fn save_sound_effect(&self, filename: &str, data: &[u8]) -> Result<String, StorageError> {
        let dir = self.sounds_dir();
        fs::create_dir_all(&dir)?;
        let safe_name: String = filename
            .chars()
            .map(|c| {
                if c.is_ascii_alphanumeric() || c == '.' || c == '-' || c == '_' {
                    c
                } else {
                    '_'
                }
            })
            .collect();
        let final_name = if safe_name.trim_matches('_').is_empty() {
            "sound.wav".to_string()
        } else {
            safe_name
        };
        let path = dir.join(final_name);
        fs::write(&path, data)?;
        Ok(path.to_string_lossy().to_string())
    }

    pub fn save_background_media(&self, filename: &str, data: &[u8]) -> Result<String, StorageError> {
        let dir = self.backgrounds_dir();
        fs::create_dir_all(&dir)?;
        let safe_name: String = filename
            .chars()
            .map(|c| {
                if c.is_ascii_alphanumeric() || c == '.' || c == '-' || c == '_' {
                    c
                } else {
                    '_'
                }
            })
            .collect();
        let final_name = if safe_name.trim_matches('_').is_empty() {
            "background.bin".to_string()
        } else {
            safe_name
        };
        let path = dir.join(final_name);
        fs::write(&path, data)?;
        Ok(path.to_string_lossy().to_string())
    }

    pub fn load_or_init(&self) -> Result<ApplicationSettings, StorageError> {
        fs::create_dir_all(&self.root_dir)?;
        fs::create_dir_all(self.backups_dir())?;

        let path = self.settings_path();
        if !path.exists() {
            let defaults = ApplicationSettings::default();
            self.write_atomic(&path, &defaults)?;
            return Ok(defaults);
        }

        let raw = fs::read_to_string(&path)?;
        match serde_json::from_str::<ApplicationSettings>(&raw) {
            Ok(settings) => Ok(settings),
            Err(_) => {
                let corrupt_name = format!(
                    "settings.corrupt.{}.json",
                    Utc::now().format("%Y%m%d_%H%M%S_%3f")
                );
                let _ = fs::rename(&path, self.root_dir.join(corrupt_name));
                let defaults = ApplicationSettings::default();
                self.write_atomic(&path, &defaults)?;
                Ok(defaults)
            }
        }
    }

    pub fn save_settings(&self, settings: &ApplicationSettings) -> Result<BackupRecord, StorageError> {
        fs::create_dir_all(&self.root_dir)?;
        fs::create_dir_all(self.backups_dir())?;

        let path = self.settings_path();
        self.write_atomic(&path, settings)?;
        let record = self.create_backup(settings, "backup")?;
        self.prune_auto_backups(40);
        Ok(record)
    }

    /// Keeps only the newest `keep` automatic `backup_*` files (pre-restore snapshots are kept).
    fn prune_auto_backups(&self, keep: usize) {
        let Ok(entries) = fs::read_dir(self.backups_dir()) else {
            return;
        };
        let mut autos: Vec<PathBuf> = entries
            .filter_map(|e| e.ok().map(|e| e.path()))
            .filter(|p| {
                p.file_name()
                    .and_then(|n| n.to_str())
                    .is_some_and(|n| n.starts_with("backup_") && n.ends_with(".json"))
            })
            .collect();
        if autos.len() <= keep {
            return;
        }
        autos.sort();
        let excess = autos.len() - keep;
        for p in autos.into_iter().take(excess) {
            let _ = fs::remove_file(p);
        }
    }

    pub fn list_backups(&self) -> Result<Vec<BackupRecord>, StorageError> {
        let dir = self.backups_dir();
        if !dir.exists() {
            return Ok(Vec::new());
        }

        let mut records = Vec::new();
        for entry in fs::read_dir(dir)? {
            let entry = entry?;
            let path = entry.path();
            if path.extension().and_then(|e| e.to_str()) != Some("json") {
                continue;
            }
            if let Ok(raw) = fs::read_to_string(&path) {
                if let Ok(parsed) = serde_json::from_str::<ApplicationSettings>(&raw) {
                    let id = path
                        .file_stem()
                        .and_then(|s| s.to_str())
                        .unwrap_or_default()
                        .to_string();
                    let modified = entry
                        .metadata()
                        .and_then(|m| m.modified())
                        .ok()
                        .map(chrono::DateTime::<Utc>::from)
                        .unwrap_or_else(Utc::now)
                        .to_rfc3339();
                    records.push(BackupRecord {
                        id,
                        timestamp: modified,
                        app_version: env!("CARGO_PKG_VERSION").to_string(),
                        schema_version: parsed.schema_version,
                        file_path: path.to_string_lossy().to_string(),
                    });
                }
            }
        }
        records.sort_by(|a, b| b.id.cmp(&a.id));
        Ok(records)
    }

    pub fn restore_backup(&self, backup_id: &str) -> Result<ApplicationSettings, StorageError> {
        let target_path = self.backups_dir().join(format!("{backup_id}.json"));
        if !target_path.exists() {
            return Err(StorageError::BackupNotFound(backup_id.to_string()));
        }

        // Validate target backup BEFORE touching current settings.
        let raw = fs::read_to_string(&target_path)?;
        let restored: ApplicationSettings = serde_json::from_str(&raw)?;
        if restored.schema_version == 0 || restored.schema_version > SCHEMA_VERSION {
            return Err(StorageError::InvalidSchema(restored.schema_version));
        }

        // Always snapshot current settings before overwriting.
        let current_path = self.settings_path();
        if current_path.exists() {
            if let Ok(cur_raw) = fs::read_to_string(&current_path) {
                if let Ok(cur_settings) = serde_json::from_str::<ApplicationSettings>(&cur_raw) {
                    self.create_backup(&cur_settings, "pre_restore")?;
                }
            }
        }

        self.write_atomic(&current_path, &restored)?;
        Ok(restored)
    }

    pub fn delete_backup(&self, backup_id: &str) -> Result<(), StorageError> {
        let target_path = self.backups_dir().join(format!("{backup_id}.json"));
        if !target_path.exists() {
            return Err(StorageError::BackupNotFound(backup_id.to_string()));
        }
        fs::remove_file(target_path)?;
        Ok(())
    }

    pub fn export_presets(&self, presets: &[Preset]) -> Result<String, StorageError> {
        let bundle = ExportBundle {
            schema_version: SCHEMA_VERSION,
            exported_at: Utc::now().to_rfc3339(),
            presets: presets.to_vec(),
            share_code: None,
        };
        Ok(serde_json::to_string_pretty(&bundle)?)
    }

    /// Writes a share code with a stable slot-id scheme (`slot-<menu>-<index>`) so two people who
    /// exchange snippets of the same code see identical, small JSON.
    pub fn share_code(&self, preset: &Preset, author: &str) -> String {
        let mut normalized = preset.clone();
        normalized.sort_order = 0;
        normalized.recall_shortcut = None;
        for (menu, slots) in [
            ("primary", &mut normalized.primary_menu),
            ("secondary", &mut normalized.secondary_menu),
        ] {
            for (i, msg) in slots.iter_mut().enumerate() {
                msg.id = format!("slot-{menu}-{i}");
            }
        }
        let bundle = ExportBundle {
            schema_version: SCHEMA_VERSION,
            exported_at: Utc::now().to_rfc3339(),
            presets: vec![normalized.clone()],
            share_code: Some(PresetShareCode {
                id: Uuid::new_v4().to_string(),
                name: normalized.name.clone(),
                author: author.to_string(),
                created_at: Utc::now().to_rfc3339(),
                preset: normalized,
            }),
        };
        serde_json::to_string_pretty(&bundle).unwrap_or_default()
    }

    pub fn history_path(&self) -> PathBuf {
        self.root_dir.join("session-history.json")
    }

    pub fn load_history(&self) -> Result<SessionHistory, StorageError> {
        let path = self.history_path();
        if !path.exists() {
            return Ok(SessionHistory::default());
        }
        let raw = fs::read_to_string(&path)?;
        Ok(serde_json::from_str::<SessionHistory>(&raw).unwrap_or_default())
    }

    pub fn save_history(&self, history: &SessionHistory) -> Result<(), StorageError> {
        fs::create_dir_all(&self.root_dir)?;
        self.write_atomic(&self.history_path(), history)
    }

    /// Writes text where the user chose (built lazily so serialization errors reach the UI).
    pub fn write_text_file(path: &Path, contents: &str) -> Result<String, StorageError> {
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)?;
        }
        fs::write(path, contents)?;
        Ok(path.to_string_lossy().to_string())
    }

    /// Validates and appends imported presets without overwriting existing ones.
    /// Returns the number of newly added presets.
    pub fn import_presets(
        &self,
        json_payload: &str,
        existing: &mut Vec<Preset>,
    ) -> Result<usize, StorageError> {
        let bundle: ExportBundle = serde_json::from_str(json_payload)?;
        if bundle.schema_version == 0 || bundle.schema_version > SCHEMA_VERSION {
            return Err(StorageError::InvalidSchema(bundle.schema_version));
        }

        let mut added = 0;
        for mut preset in bundle.presets {
            preset.id = Uuid::new_v4().to_string();
            preset.sort_order = existing.len();
            preset.name = deduplicate_name(&preset.name, existing);
            existing.push(preset);
            added += 1;
        }
        Ok(added)
    }

    fn create_backup(
        &self,
        settings: &ApplicationSettings,
        prefix: &str,
    ) -> Result<BackupRecord, StorageError> {
        let ts = Utc::now();
        let id = format!(
            "{}_{}_{}",
            prefix,
            ts.format("%Y%m%d_%H%M%S_%3f"),
            &Uuid::new_v4().to_string()[..6]
        );
        let path = self.backups_dir().join(format!("{id}.json"));
        self.write_atomic(&path, settings)?;
        Ok(BackupRecord {
            id,
            timestamp: ts.to_rfc3339(),
            app_version: env!("CARGO_PKG_VERSION").to_string(),
            schema_version: settings.schema_version,
            file_path: path.to_string_lossy().to_string(),
        })
    }

    fn write_atomic<T: serde::Serialize>(&self, path: &Path, value: &T) -> Result<(), StorageError> {
        let tmp_path = path.with_extension("json.tmp");
        let json = serde_json::to_string_pretty(value)?;
        fs::write(&tmp_path, json)?;
        fs::rename(&tmp_path, path)?;
        Ok(())
    }
}

fn deduplicate_name(base: &str, existing: &[Preset]) -> String {
    if !existing.iter().any(|p| p.name == base) {
        return base.to_string();
    }
    let mut counter = 2;
    loop {
        let candidate = format!("{base} ({counter})");
        if !existing.iter().any(|p| p.name == candidate) {
            return candidate;
        }
        counter += 1;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    #[test]
    fn save_creates_backup_and_restore_creates_pre_restore_snapshot() {
        let dir = tempdir().unwrap();
        let storage = StorageManager::new(dir.path());
        let mut settings = storage.load_or_init().unwrap();

        settings.first_press_timeout_ms = 2200;
        let b1 = storage.save_settings(&settings).unwrap();

        settings.first_press_timeout_ms = 900;
        let _b2 = storage.save_settings(&settings).unwrap();

        let restored = storage.restore_backup(&b1.id).unwrap();
        assert_eq!(restored.first_press_timeout_ms, 2200);

        let backups = storage.list_backups().unwrap();
        assert!(backups.iter().any(|b| b.id.starts_with("pre_restore_")));
    }

    #[test]
    fn corrupted_backup_does_not_overwrite_current_settings() {
        let dir = tempdir().unwrap();
        let storage = StorageManager::new(dir.path());
        let mut settings = storage.load_or_init().unwrap();
        settings.first_press_timeout_ms = 1800;
        storage.save_settings(&settings).unwrap();

        let bad_path = storage.backups_dir().join("bad_backup.json");
        fs::write(&bad_path, "{ not valid json").unwrap();

        let err = storage.restore_backup("bad_backup").unwrap_err();
        assert!(matches!(err, StorageError::Json(_)));

        let reloaded = storage.load_or_init().unwrap();
        assert_eq!(reloaded.first_press_timeout_ms, 1800);
    }

    #[test]
    fn corrupted_settings_recovers_with_defaults() {
        let dir = tempdir().unwrap();
        let storage = StorageManager::new(dir.path());
        fs::write(storage.settings_path(), "corrupt!").unwrap();

        let recovered = storage.load_or_init().unwrap();
        assert_eq!(recovered.schema_version, SCHEMA_VERSION);
        assert!(!recovered.presets.is_empty());
    }

    #[test]
    fn import_presets_appends_and_deduplicates_without_overwriting() {
        let dir = tempdir().unwrap();
        let storage = StorageManager::new(dir.path());
        let settings = storage.load_or_init().unwrap();

        let exported = storage.export_presets(&settings.presets).unwrap();
        let mut list = settings.presets.clone();
        let count = storage.import_presets(&exported, &mut list).unwrap();

        assert_eq!(count, 1);
        assert_eq!(list.len(), 2);
        assert_eq!(list[1].name, "Rocket League — Starter (2)");

        // Malformed import must leave list untouched.
        assert!(storage.import_presets("{bad", &mut list).is_err());
        assert_eq!(list.len(), 2);
    }

    #[test]
    fn share_code_round_trips_through_import() {
        let dir = tempdir().unwrap();
        let storage = StorageManager::new(dir.path());
        let settings = storage.load_or_init().unwrap();
        let code = storage.share_code(&settings.presets[0], "Tester");

        // The share code must be valid JSON that the normal import path accepts.
        let parsed: serde_json::Value = serde_json::from_str(&code).unwrap();
        assert_eq!(parsed["share_code"]["author"], "Tester");
        assert_eq!(parsed["presets"][0]["id"], settings.presets[0].id);

        let mut list = settings.presets.clone();
        let added = storage.import_presets(&code, &mut list).unwrap();
        assert_eq!(added, 1);
        assert_eq!(list.len(), 2);
        // Slot ids are normalized so two people exchanging the same code see the same layout.
        assert_eq!(list[1].primary_menu[0].id, "slot-primary-0");
        assert_eq!(list[1].primary_menu[0].text, settings.presets[0].primary_menu[0].text);
    }

    #[test]
    fn every_save_creates_one_restorable_backup() {
        let dir = tempdir().unwrap();
        let storage = StorageManager::new(dir.path());
        let mut settings = storage.load_or_init().unwrap();
        let before = storage.list_backups().unwrap().len();

        settings.debounce_ms = 77;
        let record = storage.save_settings(&settings).unwrap();
        let after = storage.list_backups().unwrap();

        assert_eq!(after.len(), before + 1);
        assert!(after.iter().any(|b| b.id == record.id));
        // The live file and the snapshot describe the same state.
        assert!(storage.settings_path().is_file());
        let restored = storage.restore_backup(&record.id).unwrap();
        assert_eq!(restored.debounce_ms, 77);
    }

    #[test]
    fn round_trip_keeps_new_settings_fields() {
        use crate::models::KeyboardTriggerScope;
        let dir = tempdir().unwrap();
        let storage = StorageManager::new(dir.path());
        let mut settings = storage.load_or_init().unwrap();
        settings.keyboard_trigger_scope = KeyboardTriggerScope::GameOrQuickRelay;
        settings.loopback_meter.enabled = true;
        settings.loopback_meter.threshold = 0.015;
        storage.save_settings(&settings).unwrap();

        let raw = fs::read_to_string(storage.settings_path()).unwrap();
        assert!(raw.contains("keyboard_trigger_scope"), "settings file lost the scope field");
        assert!(raw.contains("loopback_meter"), "settings file lost the loopback field");

        let reloaded = storage.load_or_init().unwrap();
        assert_eq!(reloaded.keyboard_trigger_scope, KeyboardTriggerScope::GameOrQuickRelay);
        assert!(reloaded.loopback_meter.enabled);
    }

    #[test]
    fn session_history_persists_and_defaults_when_missing() {
        let dir = tempdir().unwrap();
        let storage = StorageManager::new(dir.path());
        assert!(storage.load_history().unwrap().matches.is_empty());

        let mut h = SessionHistory::default();
        h.record(1, 1, "P", "G");
        storage.save_history(&h).unwrap();
        let reloaded = storage.load_history().unwrap();
        assert_eq!(reloaded.net(), 1);
    }
}
