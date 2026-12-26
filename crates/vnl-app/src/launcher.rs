use crate::ports::{ClockPort, DisplayRestoreGuard, LaunchedProcess, ProcessPort, RestoreGuard};
use crate::services::AppServices;
use std::collections::HashSet;
use std::time::Duration;
use vnl_domain::{AppProfile, DisplayModeRequest, LaunchState};

const WRAPPER_GRACE_PERIOD_MS: u64 = 10_000;
const PROCESS_POLL_INTERVAL: Duration = Duration::from_millis(250);

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LaunchEvent {
    StateChanged(LaunchState),
    Finished {
        error: Option<String>,
        restore_error: Option<String>,
    },
}

pub fn run_launch_sequence(
    profile: AppProfile,
    services: &AppServices,
    on_event: &mut dyn FnMut(LaunchEvent),
) {
    let mut state = LaunchState::start_resolving(profile.name.clone());
    on_event(LaunchEvent::StateChanged(state.clone()));

    let target = services
        .target_resolver
        .resolve(&profile.path, &profile.arguments);
    if target.launch_path.is_empty() || target.target_path.is_empty() {
        let message = "起動対象を解決できませんでした。".to_string();
        on_event(LaunchEvent::StateChanged(LaunchState::fail(
            message.clone(),
        )));
        on_event(LaunchEvent::Finished {
            error: Some(message),
            restore_error: None,
        });
        return;
    }

    let display_request = DisplayModeRequest::from_profile(&profile);
    let changes_display_mode = !display_request.is_empty();

    // Declared in acquisition order so Drop (on panic/early return) unwinds in reverse order:
    // DPI guard first, display guard second.
    let mut display_guard: Option<Box<dyn DisplayRestoreGuard>> = None;
    let mut dpi_guard: Option<Box<dyn RestoreGuard>> = None;

    let result: Result<(), String> = (|| {
        if changes_display_mode {
            state = state
                .clone()
                .into_applying_env("表示モードを切り替えています…");
            on_event(LaunchEvent::StateChanged(state.clone()));
            display_guard = Some(services.display.apply(&display_request)?);
        }

        if profile.ignore_dpi_scaling && services.capabilities.supports_dpi_override {
            state = state
                .clone()
                .into_applying_env("DPI 互換設定を適用しています…");
            on_event(LaunchEvent::StateChanged(state.clone()));
            dpi_guard = Some(services.dpi.apply_ignore_scaling(&target.target_path)?);
        }

        let existing_pids = services.process.capture_pids(&target.target_path);
        let launched = services.process.launch(&target)?;
        state = state
            .clone()
            .into_running(format!("{} を実行中", profile.name));
        on_event(LaunchEvent::StateChanged(state.clone()));

        wait_for_target(
            &target.target_path,
            &existing_pids,
            launched,
            services.process.as_ref(),
            services.clock.as_ref(),
        );
        Ok(())
    })();

    let run_error = result.err();

    // 1. Always restore DPI compatibility first.
    if let Some(mut guard) = dpi_guard.take() {
        guard.restore();
    }

    // 2. Wait RestoreDelayMs, then restore display mode if it was changed.
    let mut restore_error = None;
    if let Some(mut guard) = display_guard.take() {
        state = state
            .clone()
            .into_restoring("元の表示モードへ戻しています…");
        on_event(LaunchEvent::StateChanged(state));
        if profile.restore_delay_ms > 0 {
            services
                .clock
                .sleep(Duration::from_millis(profile.restore_delay_ms as u64));
        }
        if let Err(err) = guard.restore() {
            restore_error = Some(err);
        }
    }

    on_event(LaunchEvent::StateChanged(LaunchState::finish()));
    on_event(LaunchEvent::Finished {
        error: run_error,
        restore_error,
    });
}

fn wait_for_target(
    target_path: &str,
    existing_pids: &HashSet<u32>,
    launched_process: Option<Box<dyn LaunchedProcess>>,
    process_port: &dyn ProcessPort,
    clock: &dyn ClockPort,
) {
    let mut launcher_exit_ms: Option<u64> = None;

    loop {
        if let Some(pid) = process_port.find_new_pid(target_path, existing_pids) {
            process_port.wait_for_pid_exit(pid);
            return;
        }

        let launcher_exited = launched_process
            .as_ref()
            .is_none_or(|proc| proc.has_exited());
        if launcher_exited {
            let since = *launcher_exit_ms.get_or_insert_with(|| clock.now_monotonic_ms());
            if clock.now_monotonic_ms().saturating_sub(since) >= WRAPPER_GRACE_PERIOD_MS {
                return;
            }
        }

        clock.sleep(PROCESS_POLL_INTERVAL);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::capabilities::PlatformCapabilities;
    use crate::ports::{
        DisplayPort, DpiPort, IconPort, StoragePort, TargetResolverPort, TrayHandlePort, TrayPort,
    };
    use std::path::PathBuf;
    use std::sync::atomic::{AtomicU64, Ordering};
    use std::sync::mpsc::Receiver;
    use std::sync::{Arc, Mutex};
    use vnl_domain::{AppSettings, DisplayMode, LaunchTarget, RawIcon, TrayEvent, TrayWorkArea};

    type Log = Arc<Mutex<Vec<String>>>;

    struct FakeDisplayGuard {
        log: Log,
        restored: bool,
        restore_err: Option<String>,
    }

    impl DisplayRestoreGuard for FakeDisplayGuard {
        fn restore(&mut self) -> Result<(), String> {
            if self.restored {
                return Ok(());
            }
            self.restored = true;
            self.log
                .lock()
                .expect("lock log")
                .push("display_restore".to_string());
            match &self.restore_err {
                Some(err) => Err(err.clone()),
                None => Ok(()),
            }
        }
    }

    impl Drop for FakeDisplayGuard {
        fn drop(&mut self) {
            let _ = self.restore();
        }
    }

    struct FakeDisplayPort {
        log: Log,
        fail_apply: bool,
    }

    impl DisplayPort for FakeDisplayPort {
        fn current(&self) -> Result<DisplayMode, String> {
            Ok(DisplayMode {
                width: 1920,
                height: 1080,
                refresh_rate: 144,
            })
        }

        fn apply(
            &self,
            _request: &DisplayModeRequest,
        ) -> Result<Box<dyn DisplayRestoreGuard>, String> {
            self.log
                .lock()
                .expect("lock log")
                .push("display_apply".to_string());
            if self.fail_apply {
                return Err("display apply failed".to_string());
            }
            Ok(Box::new(FakeDisplayGuard {
                log: Arc::clone(&self.log),
                restored: false,
                restore_err: None,
            }))
        }
    }

    struct FakeDpiGuard {
        log: Log,
        restored: bool,
    }

    impl RestoreGuard for FakeDpiGuard {
        fn restore(&mut self) {
            if self.restored {
                return;
            }
            self.restored = true;
            self.log
                .lock()
                .expect("lock log")
                .push("dpi_restore".to_string());
        }
    }

    impl Drop for FakeDpiGuard {
        fn drop(&mut self) {
            self.restore();
        }
    }

    struct FakeDpiPort {
        log: Log,
        fail_apply: bool,
    }

    impl DpiPort for FakeDpiPort {
        fn current_dpi_percent(&self) -> u32 {
            125
        }

        fn apply_ignore_scaling(
            &self,
            _target_path: &str,
        ) -> Result<Box<dyn RestoreGuard>, String> {
            self.log
                .lock()
                .expect("lock log")
                .push("dpi_apply".to_string());
            if self.fail_apply {
                return Err("dpi apply failed".to_string());
            }
            Ok(Box::new(FakeDpiGuard {
                log: Arc::clone(&self.log),
                restored: false,
            }))
        }
    }

    struct FakeResolver;
    impl TargetResolverPort for FakeResolver {
        fn resolve(&self, entry_path: &str, additional_arguments: &str) -> LaunchTarget {
            LaunchTarget {
                launch_path: entry_path.to_string(),
                target_path: entry_path.to_string(),
                arguments: additional_arguments.to_string(),
                working_directory: r"C:\Games".to_string(),
                icon_path: entry_path.to_string(),
            }
        }
    }

    struct FakeLaunchedProcess {
        exited: bool,
    }

    impl LaunchedProcess for FakeLaunchedProcess {
        fn has_exited(&self) -> bool {
            self.exited
        }
    }

    struct FakeProcessPort {
        log: Log,
        fail_launch: bool,
        new_pid: Option<u32>,
        wrapper_exited: bool,
    }

    impl ProcessPort for FakeProcessPort {
        fn capture_pids(&self, _executable_path: &str) -> HashSet<u32> {
            HashSet::new()
        }

        fn launch(
            &self,
            _target: &LaunchTarget,
        ) -> Result<Option<Box<dyn LaunchedProcess>>, String> {
            self.log
                .lock()
                .expect("lock log")
                .push("process_launch".to_string());
            if self.fail_launch {
                return Err("launch failed".to_string());
            }
            Ok(Some(Box::new(FakeLaunchedProcess {
                exited: self.wrapper_exited,
            })))
        }

        fn find_new_pid(
            &self,
            _executable_path: &str,
            _existing_pids: &HashSet<u32>,
        ) -> Option<u32> {
            self.new_pid
        }

        fn wait_for_pid_exit(&self, pid: u32) {
            self.log
                .lock()
                .expect("lock log")
                .push(format!("wait_pid:{pid}"));
        }
    }

    struct FakeIconPort;
    impl IconPort for FakeIconPort {
        fn extract_icon(&self, _path: &str) -> Option<RawIcon> {
            None
        }
    }

    struct FakeTrayPort;
    impl TrayPort for FakeTrayPort {
        fn start(
            &self,
            _initially_visible: bool,
        ) -> Result<(Box<dyn TrayHandlePort>, Receiver<TrayEvent>), String> {
            Err("unused".to_string())
        }
        fn cursor_pos(&self) -> Option<(i32, i32)> {
            None
        }
        fn work_area_for_point(&self, _x: i32, _y: i32) -> TrayWorkArea {
            TrayWorkArea {
                left: 0,
                top: 0,
                right: 1920,
                bottom: 1080,
                dpi_scale: 1.0,
            }
        }
    }

    struct FakeStoragePort;
    impl StoragePort for FakeStoragePort {
        fn load_profiles(&self) -> Result<Vec<AppProfile>, String> {
            Ok(Vec::new())
        }
        fn save_profiles(&self, _profiles: &[AppProfile]) -> Result<(), String> {
            Ok(())
        }
        fn load_settings(&self) -> Result<AppSettings, String> {
            Ok(AppSettings::default())
        }
        fn save_settings(&self, _settings: &AppSettings) -> Result<(), String> {
            Ok(())
        }
    }

    struct FakeClockPort {
        log: Log,
        now_ms: AtomicU64,
    }

    impl ClockPort for FakeClockPort {
        fn current_local_timestamp(&self) -> String {
            "2026-12-26 12:00:00".to_string()
        }

        fn now_monotonic_ms(&self) -> u64 {
            self.now_ms.load(Ordering::SeqCst)
        }

        fn sleep(&self, duration: Duration) {
            let ms = duration.as_millis() as u64;
            self.now_ms.fetch_add(ms, Ordering::SeqCst);
            self.log
                .lock()
                .expect("lock log")
                .push(format!("sleep:{ms}"));
        }
    }

    fn make_services(
        log: Log,
        fail_display: bool,
        fail_dpi: bool,
        fail_launch: bool,
        new_pid: Option<u32>,
        wrapper_exited: bool,
    ) -> AppServices {
        AppServices {
            capabilities: PlatformCapabilities {
                supports_dpi_override: true,
                supported_extensions: vec!["exe".to_string(), "lnk".to_string()],
                default_storage_dir: PathBuf::from("."),
            },
            display: Arc::new(FakeDisplayPort {
                log: Arc::clone(&log),
                fail_apply: fail_display,
            }),
            dpi: Arc::new(FakeDpiPort {
                log: Arc::clone(&log),
                fail_apply: fail_dpi,
            }),
            target_resolver: Arc::new(FakeResolver),
            process: Arc::new(FakeProcessPort {
                log: Arc::clone(&log),
                fail_launch,
                new_pid,
                wrapper_exited,
            }),
            icon: Arc::new(FakeIconPort),
            tray: Arc::new(FakeTrayPort),
            storage: Arc::new(FakeStoragePort),
            clock: Arc::new(FakeClockPort {
                log,
                now_ms: AtomicU64::new(0),
            }),
        }
    }

    fn full_profile() -> AppProfile {
        AppProfile {
            name: "Sample".to_string(),
            path: r"C:\Games\Sample.exe".to_string(),
            change_resolution: true,
            change_refresh_rate: true,
            ignore_dpi_scaling: true,
            width: 1280,
            height: 720,
            refresh_rate: 60,
            restore_delay_ms: 500,
            ..AppProfile::default()
        }
    }

    #[test]
    fn restores_in_exact_order_dpi_then_delay_then_display() {
        let log: Log = Arc::new(Mutex::new(Vec::new()));
        let services = make_services(Arc::clone(&log), false, false, false, Some(42), false);
        let mut events = Vec::new();

        run_launch_sequence(full_profile(), &services, &mut |ev| events.push(ev));

        let entries = log.lock().expect("lock").clone();
        assert_eq!(
            entries,
            vec![
                "display_apply",
                "dpi_apply",
                "process_launch",
                "wait_pid:42",
                "dpi_restore",
                "sleep:500",
                "display_restore",
            ]
        );
        assert_eq!(
            events.last(),
            Some(&LaunchEvent::Finished {
                error: None,
                restore_error: None
            })
        );
    }

    #[test]
    fn restores_display_when_dpi_apply_fails() {
        let log: Log = Arc::new(Mutex::new(Vec::new()));
        let services = make_services(Arc::clone(&log), false, true, false, Some(42), false);
        let mut events = Vec::new();

        run_launch_sequence(full_profile(), &services, &mut |ev| events.push(ev));

        let entries = log.lock().expect("lock").clone();
        assert_eq!(
            entries,
            vec!["display_apply", "dpi_apply", "sleep:500", "display_restore"]
        );
        assert_eq!(
            events.last(),
            Some(&LaunchEvent::Finished {
                error: Some("dpi apply failed".to_string()),
                restore_error: None,
            })
        );
    }

    #[test]
    fn restores_dpi_and_display_when_process_launch_fails() {
        let log: Log = Arc::new(Mutex::new(Vec::new()));
        let services = make_services(Arc::clone(&log), false, false, true, None, false);
        let mut events = Vec::new();

        run_launch_sequence(full_profile(), &services, &mut |ev| events.push(ev));

        let entries = log.lock().expect("lock").clone();
        assert_eq!(
            entries,
            vec![
                "display_apply",
                "dpi_apply",
                "process_launch",
                "dpi_restore",
                "sleep:500",
                "display_restore",
            ]
        );
        assert_eq!(
            events.last(),
            Some(&LaunchEvent::Finished {
                error: Some("launch failed".to_string()),
                restore_error: None,
            })
        );
    }

    #[test]
    fn finishes_after_ten_second_grace_period_when_wrapper_exits_without_target() {
        let log: Log = Arc::new(Mutex::new(Vec::new()));
        let services = make_services(Arc::clone(&log), false, false, false, None, true);
        let mut events = Vec::new();

        run_launch_sequence(full_profile(), &services, &mut |ev| events.push(ev));

        let entries = log.lock().expect("lock").clone();
        let poll_sleeps = entries.iter().filter(|e| *e == "sleep:250").count();
        assert_eq!(poll_sleeps, 40);
        assert_eq!(
            entries.iter().rev().take(3).cloned().collect::<Vec<_>>(),
            vec!["display_restore", "sleep:500", "dpi_restore",]
        );
        assert_eq!(
            events.last(),
            Some(&LaunchEvent::Finished {
                error: None,
                restore_error: None
            })
        );
    }
}
