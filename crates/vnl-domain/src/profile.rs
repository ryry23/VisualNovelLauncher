use serde::{Deserialize, Serialize};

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
    pub fn changes_display_mode(&self) -> bool {
        self.change_resolution || self.change_refresh_rate
    }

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

pub fn parse_clamped_i32(raw: &str, default: i32, min: i32, max: i32) -> i32 {
    raw.trim().parse::<i32>().unwrap_or(default).clamp(min, max)
}

pub fn reorder_profiles(profiles: &mut Vec<AppProfile>, from: usize, to: usize) -> bool {
    if from == to || from >= profiles.len() || to >= profiles.len() {
        return false;
    }
    let profile = profiles.remove(from);
    profiles.insert(to, profile);
    true
}

pub fn mark_profile_launched(
    profiles: &mut [AppProfile],
    index: usize,
    expected_path: &str,
    timestamp: String,
) -> bool {
    if let Some(target) = profiles.get_mut(index)
        && target.path == expected_path
    {
        target.last_launched_at = Some(timestamp);
        return true;
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;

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

    #[test]
    fn reorder_profiles_moves_item_and_rejects_invalid_indices() {
        let mut list = vec![
            AppProfile {
                name: "A".to_string(),
                ..AppProfile::default()
            },
            AppProfile {
                name: "B".to_string(),
                ..AppProfile::default()
            },
            AppProfile {
                name: "C".to_string(),
                ..AppProfile::default()
            },
        ];
        assert!(reorder_profiles(&mut list, 0, 2));
        let names: Vec<_> = list.iter().map(|p| p.name.as_str()).collect();
        assert_eq!(names, vec!["B", "C", "A"]);
        assert!(!reorder_profiles(&mut list, 1, 1));
        assert!(!reorder_profiles(&mut list, 5, 0));
    }

    #[test]
    fn parse_clamped_i32_handles_bounds_and_invalid_input() {
        assert_eq!(parse_clamped_i32(" 1920 ", 800, 320, 16384), 1920);
        assert_eq!(parse_clamped_i32("10", 800, 320, 16384), 320);
        assert_eq!(parse_clamped_i32("99999", 800, 320, 16384), 16384);
        assert_eq!(parse_clamped_i32("abc", 800, 320, 16384), 800);
    }

    #[test]
    fn mark_profile_launched_updates_only_matching_path() {
        let mut list = vec![AppProfile {
            name: "A".to_string(),
            path: r"C:\Games\A.exe".to_string(),
            ..AppProfile::default()
        }];
        assert!(!mark_profile_launched(
            &mut list,
            0,
            r"C:\Games\Other.exe",
            "2026-12-26 12:00:00".to_string(),
        ));
        assert_eq!(list[0].last_launched_at, None);

        assert!(mark_profile_launched(
            &mut list,
            0,
            r"C:\Games\A.exe",
            "2026-12-26 12:00:00".to_string(),
        ));
        assert_eq!(
            list[0].last_launched_at.as_deref(),
            Some("2026-12-26 12:00:00")
        );
    }
}
