use std::collections::HashSet;
use std::sync::mpsc::Receiver;
use std::time::Duration;
use vnl_domain::{
    AppProfile, AppSettings, DisplayMode, DisplayModeRequest, LaunchTarget, RawIcon, TrayEvent,
    TrayWorkArea,
};

pub trait RestoreGuard: Send {
    fn restore(&mut self);
}

pub trait DisplayRestoreGuard: Send {
    fn restore(&mut self) -> Result<(), String>;
}

pub trait DisplayPort: Send + Sync {
    fn current(&self) -> Result<DisplayMode, String>;
    fn apply(&self, request: &DisplayModeRequest) -> Result<Box<dyn DisplayRestoreGuard>, String>;
}

pub trait DpiPort: Send + Sync {
    fn current_dpi_percent(&self) -> u32;
    fn apply_ignore_scaling(&self, target_path: &str) -> Result<Box<dyn RestoreGuard>, String>;
}

pub trait TargetResolverPort: Send + Sync {
    fn resolve(&self, entry_path: &str, additional_arguments: &str) -> LaunchTarget;
}

pub trait LaunchedProcess: Send {
    fn has_exited(&self) -> bool;
}

pub trait ProcessPort: Send + Sync {
    fn capture_pids(&self, executable_path: &str) -> HashSet<u32>;
    fn launch(&self, target: &LaunchTarget) -> Result<Option<Box<dyn LaunchedProcess>>, String>;
    fn find_new_pid(&self, executable_path: &str, existing_pids: &HashSet<u32>) -> Option<u32>;
    fn wait_for_pid_exit(&self, pid: u32);
}

pub trait IconPort: Send + Sync {
    fn extract_icon(&self, path: &str) -> Option<RawIcon>;
}

pub trait TrayHandlePort: Send + Sync {
    fn set_visible(&self, visible: bool);
}

pub trait TrayPort: Send + Sync {
    fn start(
        &self,
        initially_visible: bool,
    ) -> Result<(Box<dyn TrayHandlePort>, Receiver<TrayEvent>), String>;
    fn cursor_pos(&self) -> Option<(i32, i32)>;
    fn work_area_for_point(&self, x: i32, y: i32) -> TrayWorkArea;
}

pub trait StoragePort: Send + Sync {
    fn load_profiles(&self) -> Result<Vec<AppProfile>, String>;
    fn save_profiles(&self, profiles: &[AppProfile]) -> Result<(), String>;
    fn load_settings(&self) -> Result<AppSettings, String>;
    fn save_settings(&self, settings: &AppSettings) -> Result<(), String>;
}

pub trait ClockPort: Send + Sync {
    fn current_local_timestamp(&self) -> String;
    fn now_monotonic_ms(&self) -> u64;
    fn sleep(&self, duration: Duration);
}
