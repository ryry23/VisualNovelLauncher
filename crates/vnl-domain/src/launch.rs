use std::path::Path;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LaunchTarget {
    pub launch_path: String,
    pub target_path: String,
    pub arguments: String,
    pub working_directory: String,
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
    ApplyingEnv {
        profile_name: String,
        status: String,
    },
    Running {
        profile_name: String,
        status: String,
    },
    Restoring {
        profile_name: String,
        status: String,
    },
    Failed {
        message: String,
    },
}

impl LaunchState {
    pub const IDLE_STATUS: &'static str = "アプリを選択してください";

    pub fn is_busy(&self) -> bool {
        !matches!(self, Self::Idle)
    }

    pub fn running_profile_name(&self) -> Option<&str> {
        match self {
            Self::Resolving { profile_name }
            | Self::ApplyingEnv { profile_name, .. }
            | Self::Running { profile_name, .. }
            | Self::Restoring { profile_name, .. } => Some(profile_name.as_str()),
            Self::Idle | Self::Failed { .. } => None,
        }
    }

    pub fn status_text(&self) -> &str {
        match self {
            Self::Idle => Self::IDLE_STATUS,
            Self::Resolving { .. } => "起動を準備しています…",
            Self::ApplyingEnv { status, .. }
            | Self::Running { status, .. }
            | Self::Restoring { status, .. } => status.as_str(),
            Self::Failed { message } => message.as_str(),
        }
    }

    pub fn start_resolving(profile_name: impl Into<String>) -> Self {
        Self::Resolving {
            profile_name: profile_name.into(),
        }
    }

    pub fn into_applying_env(self, status: impl Into<String>) -> Self {
        let profile_name = self.running_profile_name().unwrap_or_default().to_string();
        Self::ApplyingEnv {
            profile_name,
            status: status.into(),
        }
    }

    pub fn into_running(self, status: impl Into<String>) -> Self {
        let profile_name = self.running_profile_name().unwrap_or_default().to_string();
        Self::Running {
            profile_name,
            status: status.into(),
        }
    }

    pub fn into_restoring(self, status: impl Into<String>) -> Self {
        let profile_name = self.running_profile_name().unwrap_or_default().to_string();
        Self::Restoring {
            profile_name,
            status: status.into(),
        }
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
        assert_eq!(idle.status_text(), LaunchState::IDLE_STATUS);

        let resolving = LaunchState::start_resolving("Sample");
        assert!(resolving.is_busy());
        assert_eq!(resolving.running_profile_name(), Some("Sample"));

        let applying = resolving.into_applying_env("表示モードを切り替えています…");
        assert!(applying.is_busy());
        assert_eq!(applying.running_profile_name(), Some("Sample"));

        let running = applying.into_running("Sample を実行中");
        assert!(running.is_busy());
        assert_eq!(running.status_text(), "Sample を実行中");

        let restoring = running.into_restoring("元の表示モードへ戻しています…");
        assert!(restoring.is_busy());

        let done = LaunchState::finish();
        assert!(!done.is_busy());
        assert_eq!(done.running_profile_name(), None);
    }

    #[test]
    fn failed_state_is_busy_until_cleared() {
        let failed = LaunchState::fail("エラー");
        assert!(failed.is_busy());
        assert_eq!(failed.status_text(), "エラー");
        assert_eq!(LaunchState::finish(), LaunchState::Idle);
    }
}
