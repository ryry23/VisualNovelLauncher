use std::path::Path;

/// Resolved target derived from a registered entry file (`entry_path`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LaunchTarget {
    /// Executable invoked directly when starting the title (起動ファイル).
    pub launch_path: String,
    /// Executable monitored for exit and targeted by temporary DPI overrides (監視対象).
    pub target_path: String,
    /// Combined command-line arguments passed when launching.
    pub arguments: String,
    /// Working directory used when launching.
    pub working_directory: String,
    /// Source file path used for icon extraction (アイコン元).
    pub icon_path: String,
}

impl LaunchTarget {
    pub fn default_display_name(&self) -> String {
        Path::new(&self.target_path)
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or_default()
            .to_string()
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub enum LaunchState {
    #[default]
    Idle,
    Resolving {
        profile_name: String,
    },
    ApplyingDisplay {
        profile_name: String,
    },
    ApplyingDpi {
        profile_name: String,
    },
    Running {
        profile_name: String,
    },
    RestoringDisplay {
        profile_name: String,
    },
    Failed {
        message: String,
    },
}

impl LaunchState {
    pub fn is_busy(&self) -> bool {
        !matches!(self, Self::Idle)
    }

    pub fn active_profile_name(&self) -> Option<&str> {
        match self {
            Self::Resolving { profile_name }
            | Self::ApplyingDisplay { profile_name }
            | Self::ApplyingDpi { profile_name }
            | Self::Running { profile_name }
            | Self::RestoringDisplay { profile_name } => Some(profile_name.as_str()),
            Self::Idle | Self::Failed { .. } => None,
        }
    }

    pub fn start_resolving(profile_name: impl Into<String>) -> Self {
        Self::Resolving {
            profile_name: profile_name.into(),
        }
    }

    pub fn into_applying_display(self) -> Self {
        let profile_name = self.active_profile_name().unwrap_or_default().to_string();
        Self::ApplyingDisplay { profile_name }
    }

    pub fn into_applying_dpi(self) -> Self {
        let profile_name = self.active_profile_name().unwrap_or_default().to_string();
        Self::ApplyingDpi { profile_name }
    }

    pub fn into_running(self) -> Self {
        let profile_name = self.active_profile_name().unwrap_or_default().to_string();
        Self::Running { profile_name }
    }

    pub fn into_restoring_display(self) -> Self {
        let profile_name = self.active_profile_name().unwrap_or_default().to_string();
        Self::RestoringDisplay { profile_name }
    }

    pub fn fail(message: impl Into<String>) -> Self {
        Self::Failed {
            message: message.into(),
        }
    }

    pub fn finish() -> Self {
        Self::Idle
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn launch_state_transitions_and_busy_invariant() {
        let idle = LaunchState::Idle;
        assert!(!idle.is_busy());
        assert_eq!(idle.active_profile_name(), None);

        let resolving = LaunchState::start_resolving("Sample");
        assert!(resolving.is_busy());
        assert_eq!(resolving.active_profile_name(), Some("Sample"));

        let applying_display = resolving.into_applying_display();
        assert!(applying_display.is_busy());
        assert_eq!(applying_display.active_profile_name(), Some("Sample"));

        let applying_dpi = applying_display.into_applying_dpi();
        assert!(applying_dpi.is_busy());
        assert_eq!(applying_dpi.active_profile_name(), Some("Sample"));

        let running = applying_dpi.into_running();
        assert!(running.is_busy());
        assert_eq!(running.active_profile_name(), Some("Sample"));

        let restoring = running.into_restoring_display();
        assert!(restoring.is_busy());
        assert_eq!(restoring.active_profile_name(), Some("Sample"));

        let done = LaunchState::finish();
        assert!(!done.is_busy());
        assert_eq!(done.active_profile_name(), None);
    }

    #[test]
    fn failed_state_is_busy_until_cleared() {
        let failed = LaunchState::fail("エラー");
        assert!(failed.is_busy());
        assert_eq!(failed.active_profile_name(), None);
        assert_eq!(LaunchState::finish(), LaunchState::Idle);
    }
}
