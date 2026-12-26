use std::path::PathBuf;
use vnl_app::StoragePort;
use vnl_domain::{AppSettings, Profile};

pub struct JsonStorageAdapter {
    profiles_path: PathBuf,
    settings_path: PathBuf,
}

impl JsonStorageAdapter {
    pub fn new(base_dir: PathBuf) -> Self {
        Self {
            profiles_path: base_dir.join("profiles.json"),
            settings_path: base_dir.join("settings.json"),
        }
    }
}

impl StoragePort for JsonStorageAdapter {
    fn load_profiles(&self) -> Result<Vec<Profile>, String> {
        if !self.profiles_path.exists() {
            return Ok(Vec::new());
        }
        let raw = std::fs::read_to_string(&self.profiles_path)
            .map_err(|err| format!("profiles.json を読み込めませんでした: {err}"))?;
        let trimmed = raw.trim_start_matches('\u{feff}');
        serde_json::from_str(trimmed)
            .map_err(|err| format!("profiles.json の解析に失敗しました: {err}"))
    }

    fn save_profiles(&self, profiles: &[Profile]) -> Result<(), String> {
        let json = serde_json::to_string_pretty(profiles)
            .map_err(|err| format!("profiles.json のシリアライズに失敗しました: {err}"))?;
        std::fs::write(&self.profiles_path, json)
            .map_err(|err| format!("profiles.json を保存できませんでした: {err}"))
    }

    fn load_settings(&self) -> Result<AppSettings, String> {
        if !self.settings_path.exists() {
            return Ok(AppSettings::default());
        }
        let raw = std::fs::read_to_string(&self.settings_path)
            .map_err(|err| format!("settings.json を読み込めませんでした: {err}"))?;
        let trimmed = raw.trim_start_matches('\u{feff}');
        serde_json::from_str(trimmed)
            .map_err(|err| format!("settings.json の解析に失敗しました: {err}"))
    }

    fn save_settings(&self, settings: &AppSettings) -> Result<(), String> {
        let json = serde_json::to_string_pretty(settings)
            .map_err(|err| format!("settings.json のシリアライズに失敗しました: {err}"))?;
        std::fs::write(&self.settings_path, json)
            .map_err(|err| format!("settings.json を保存できませんでした: {err}"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_dir(prefix: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "{prefix}-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map_or(0, |d| d.as_nanos())
        ));
        std::fs::create_dir_all(&dir).expect("create temp dir");
        dir
    }

    #[test]
    fn roundtrip_matches_legacy_pascal_case_schema() {
        let sample = r#"[
  {
    "Name": "Sample VN",
    "Path": "C:\\Games\\Sample\\Game.exe",
    "Arguments": "-window",
    "ChangeResolution": true,
    "ChangeRefreshRate": true,
    "IgnoreDpiScaling": true,
    "Width": 1280,
    "Height": 720,
    "RefreshRate": 60,
    "RestoreDelayMs": 500
  }
]"#;
        let parsed: Vec<Profile> = serde_json::from_str(sample).expect("parse legacy json");
        assert_eq!(parsed.len(), 1);
        assert_eq!(parsed[0].name, "Sample VN");
        assert_eq!(parsed[0].width, 1280);
        assert!(parsed[0].ignore_dpi_scaling);
        assert_eq!(parsed[0].last_launched_at, None);

        let serialized = serde_json::to_string_pretty(&parsed).expect("serialize");
        assert!(serialized.contains("\"Name\""));
        assert!(serialized.contains("\"ChangeRefreshRate\""));
        assert!(serialized.contains("\"RestoreDelayMs\""));
        assert!(serialized.contains("\"LastLaunchedAt\""));
    }

    #[test]
    fn missing_fields_use_legacy_defaults() {
        let parsed: Vec<Profile> = serde_json::from_str("[{}]").expect("parse empty object");
        assert_eq!(parsed[0], Profile::default());
        assert!(parsed[0].change_refresh_rate);
        assert_eq!(parsed[0].width, 800);
        assert_eq!(parsed[0].height, 600);
        assert_eq!(parsed[0].refresh_rate, 60);
        assert_eq!(parsed[0].restore_delay_ms, 500);
    }

    #[test]
    fn profiles_save_and_load_roundtrip_with_bom() {
        let dir = temp_dir("vnl-storage-profiles");
        let storage = JsonStorageAdapter::new(dir.clone());
        assert_eq!(storage.load_profiles().expect("load missing"), Vec::new());

        let profiles = vec![Profile {
            name: "Test".to_string(),
            path: r"C:\Test\App.exe".to_string(),
            ..Profile::default()
        }];
        storage.save_profiles(&profiles).expect("save");
        assert_eq!(storage.load_profiles().expect("reload"), profiles);

        let bom_json = format!(
            "\u{feff}{}",
            serde_json::to_string_pretty(&profiles).expect("serialize")
        );
        std::fs::write(dir.join("profiles.json"), bom_json).expect("write bom");
        assert_eq!(storage.load_profiles().expect("reload bom"), profiles);

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn settings_defaults_and_roundtrip() {
        let dir = temp_dir("vnl-storage-settings");
        let storage = JsonStorageAdapter::new(dir.clone());

        let initial = storage.load_settings().expect("load missing settings");
        assert!(initial.minimize_to_tray_on_close);

        let updated = AppSettings {
            minimize_to_tray_on_close: false,
        };
        storage.save_settings(&updated).expect("save settings");
        assert_eq!(storage.load_settings().expect("reload settings"), updated);

        let _ = std::fs::remove_dir_all(&dir);
    }
}
