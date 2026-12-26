use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

fn default_true() -> bool {
    true
}

fn default_width() -> i32 {
    800
}

fn default_height() -> i32 {
    600
}

fn default_refresh_rate() -> i32 {
    60
}

fn default_restore_delay_ms() -> i32 {
    500
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "PascalCase")]
pub struct AppProfile {
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub path: String,
    #[serde(default)]
    pub arguments: String,
    #[serde(default)]
    pub change_resolution: bool,
    #[serde(default = "default_true")]
    pub change_refresh_rate: bool,
    #[serde(default)]
    pub ignore_dpi_scaling: bool,
    #[serde(default = "default_width")]
    pub width: i32,
    #[serde(default = "default_height")]
    pub height: i32,
    #[serde(default = "default_refresh_rate")]
    pub refresh_rate: i32,
    #[serde(default = "default_restore_delay_ms")]
    pub restore_delay_ms: i32,
    #[serde(default)]
    pub last_launched_at: Option<String>,
}

impl Default for AppProfile {
    fn default() -> Self {
        Self {
            name: String::new(),
            path: String::new(),
            arguments: String::new(),
            change_resolution: false,
            change_refresh_rate: true,
            ignore_dpi_scaling: false,
            width: 800,
            height: 600,
            refresh_rate: 60,
            restore_delay_ms: 500,
            last_launched_at: None,
        }
    }
}

impl AppProfile {
    pub fn display_mode_summary(&self) -> String {
        if !self.change_resolution && !self.change_refresh_rate {
            return "システム設定を使用".to_string();
        }
        let res = if self.change_resolution {
            format!("{}×{}", self.width, self.height)
        } else {
            "システムの解像度".to_string()
        };
        let hz = if self.change_refresh_rate {
            format!("{} Hz", self.refresh_rate)
        } else {
            "システムのHz".to_string()
        };
        format!("{res} / {hz}")
    }

    pub fn dpi_summary(&self, current_dpi_percent: u32) -> String {
        if self.ignore_dpi_scaling {
            "無視（100%）".to_string()
        } else {
            format!("システム設定（{current_dpi_percent}%）")
        }
    }

    pub fn mini_summary(&self) -> String {
        let mut parts = Vec::new();
        if self.change_resolution {
            parts.push(format!("{}×{}", self.width, self.height));
        }
        if self.change_refresh_rate {
            parts.push(format!("{}Hz", self.refresh_rate));
        }
        if self.ignore_dpi_scaling {
            parts.push("DPI無視".to_string());
        }
        if parts.is_empty() {
            "変更なし".to_string()
        } else {
            parts.join(" · ")
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "PascalCase")]
pub struct AppSettings {
    #[serde(default = "default_true")]
    pub minimize_to_tray_on_close: bool,
}

impl Default for AppSettings {
    fn default() -> Self {
        Self {
            minimize_to_tray_on_close: true,
        }
    }
}

pub struct SettingsStore {
    file_path: PathBuf,
}

impl SettingsStore {
    pub fn default_portable() -> Self {
        let base_dir = std::env::current_exe()
            .ok()
            .and_then(|p| p.parent().map(Path::to_path_buf))
            .unwrap_or_else(|| PathBuf::from("."));
        Self {
            file_path: base_dir.join("settings.json"),
        }
    }

    #[cfg(test)]
    pub fn with_path(file_path: PathBuf) -> Self {
        Self { file_path }
    }

    pub fn load(&self) -> Result<AppSettings, String> {
        if !self.file_path.exists() {
            return Ok(AppSettings::default());
        }
        let raw = std::fs::read_to_string(&self.file_path)
            .map_err(|err| format!("settings.json を読み込めませんでした: {err}"))?;
        let trimmed = raw.trim_start_matches('\u{feff}');
        serde_json::from_str(trimmed)
            .map_err(|err| format!("settings.json の解析に失敗しました: {err}"))
    }

    pub fn save(&self, settings: &AppSettings) -> Result<(), String> {
        let json = serde_json::to_string_pretty(settings)
            .map_err(|err| format!("settings.json のシリアライズに失敗しました: {err}"))?;
        std::fs::write(&self.file_path, json)
            .map_err(|err| format!("settings.json を保存できませんでした: {err}"))
    }
}

pub struct ProfileStore {
    file_path: PathBuf,
}

impl ProfileStore {
    pub fn default_portable() -> Self {
        let base_dir = std::env::current_exe()
            .ok()
            .and_then(|p| p.parent().map(Path::to_path_buf))
            .unwrap_or_else(|| PathBuf::from("."));
        Self {
            file_path: base_dir.join("profiles.json"),
        }
    }

    #[cfg(test)]
    pub fn with_path(file_path: PathBuf) -> Self {
        Self { file_path }
    }

    pub fn load(&self) -> Result<Vec<AppProfile>, String> {
        if !self.file_path.exists() {
            return Ok(Vec::new());
        }
        let raw = std::fs::read_to_string(&self.file_path)
            .map_err(|err| format!("profiles.json を読み込めませんでした: {err}"))?;
        let trimmed = raw.trim_start_matches('\u{feff}');
        serde_json::from_str(trimmed)
            .map_err(|err| format!("profiles.json の解析に失敗しました: {err}"))
    }

    pub fn save(&self, profiles: &[AppProfile]) -> Result<(), String> {
        let json = serde_json::to_string_pretty(profiles)
            .map_err(|err| format!("profiles.json のシリアライズに失敗しました: {err}"))?;
        std::fs::write(&self.file_path, json)
            .map_err(|err| format!("profiles.json を保存できませんでした: {err}"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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
        let parsed: Vec<AppProfile> = serde_json::from_str(sample).expect("parse legacy json");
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
        let parsed: Vec<AppProfile> = serde_json::from_str("[{}]").expect("parse empty object");
        assert_eq!(parsed[0], AppProfile::default());
        assert!(parsed[0].change_refresh_rate);
        assert_eq!(parsed[0].width, 800);
        assert_eq!(parsed[0].height, 600);
        assert_eq!(parsed[0].refresh_rate, 60);
        assert_eq!(parsed[0].restore_delay_ms, 500);
    }

    #[test]
    fn store_save_and_load_roundtrip() {
        let dir = std::env::temp_dir().join(format!(
            "vnl-test-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map_or(0, |d| d.as_nanos())
        ));
        std::fs::create_dir_all(&dir).expect("create temp dir");
        let store = ProfileStore::with_path(dir.join("profiles.json"));
        assert_eq!(store.load().expect("load missing"), Vec::new());

        let profiles = vec![AppProfile {
            name: "Test".to_string(),
            path: "C:\\Test\\App.exe".to_string(),
            ..AppProfile::default()
        }];
        store.save(&profiles).expect("save");
        assert_eq!(store.load().expect("reload"), profiles);

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn settings_store_defaults_and_roundtrip() {
        let dir = std::env::temp_dir().join(format!(
            "vnl-settings-test-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map_or(0, |d| d.as_nanos())
        ));
        std::fs::create_dir_all(&dir).expect("create temp dir");
        let store = SettingsStore::with_path(dir.join("settings.json"));

        let initial = store.load().expect("load missing settings");
        assert!(initial.minimize_to_tray_on_close);

        let updated = AppSettings {
            minimize_to_tray_on_close: false,
        };
        store.save(&updated).expect("save settings");
        assert_eq!(store.load().expect("reload settings"), updated);

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn mini_summary_formats_active_options() {
        let profile = AppProfile {
            change_resolution: true,
            width: 1280,
            height: 720,
            change_refresh_rate: true,
            refresh_rate: 60,
            ignore_dpi_scaling: true,
            ..AppProfile::default()
        };
        assert_eq!(profile.mini_summary(), "1280×720 · 60Hz · DPI無視");

        let plain = AppProfile {
            change_resolution: false,
            change_refresh_rate: false,
            ignore_dpi_scaling: false,
            ..AppProfile::default()
        };
        assert_eq!(plain.mini_summary(), "変更なし");
    }
}
