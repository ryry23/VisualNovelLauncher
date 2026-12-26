use crate::model::{AppProfile, AppSettings, ProfileStore, SettingsStore};
use crate::ui::app::LauncherApp;
use crate::ui::mini_launcher::MiniLauncherApp;
use crate::win32::display::DisplayMode;
use crate::win32::dpi::DpiOverrideGuard;
use crate::win32::launch::{LaunchInfo, launch_shell_execute};
use crate::win32::process;
use crate::win32::tray::{ScreenRect, TrayEvent, TrayHandle, cursor_pos, work_area_for_point};
use gpui::{
    App, AsyncApp, Bounds, Global, TitlebarOptions, WindowBackgroundAppearance, WindowBounds,
    WindowHandle, WindowKind, WindowOptions, point, prelude::*, px, size,
};
use std::path::Path;
use std::sync::mpsc::Receiver;
use std::time::{Duration, Instant};

const HOVER_CLOSE_DELAY: Duration = Duration::from_millis(280);

pub struct MiniWindowTrack {
    pub handle: WindowHandle<MiniLauncherApp>,
    pub popup_rect: ScreenRect,
    pub icon_rect: ScreenRect,
    pub leave_since: Option<Instant>,
}

enum LaunchEvent {
    Status(String),
    Finished {
        error: Option<String>,
        restore_error: Option<String>,
    },
}

pub struct AppRuntime {
    pub settings_store: SettingsStore,
    pub settings: AppSettings,
    pub tray: Option<TrayHandle>,
    pub main_window: Option<WindowHandle<LauncherApp>>,
    pub mini_track: Option<MiniWindowTrack>,
    pub running_game: Option<String>,
    pub running_status: String,
    pub quitting: bool,
}

impl Global for AppRuntime {}

impl AppRuntime {
    pub fn is_running(&self) -> bool {
        self.running_game.is_some()
    }
}

pub fn init_runtime(cx: &mut App) -> Receiver<TrayEvent> {
    let settings_store = SettingsStore::default_portable();
    let settings = settings_store.load().unwrap_or_default();

    let (tray, tray_rx) = match TrayHandle::start(settings.minimize_to_tray_on_close) {
        Ok((handle, rx)) => (Some(handle), rx),
        Err(_) => {
            let (_tx, rx) = std::sync::mpsc::channel();
            (None, rx)
        }
    };

    cx.set_global(AppRuntime {
        settings_store,
        settings,
        tray,
        main_window: None,
        mini_track: None,
        running_game: None,
        running_status: "アプリを選択してください".to_string(),
        quitting: false,
    });

    tray_rx
}

pub fn start_tray_event_loop(tray_rx: Receiver<TrayEvent>, cx: &mut App) {
    cx.spawn(async move |cx: &mut AsyncApp| {
        loop {
            while let Ok(event) = tray_rx.try_recv() {
                cx.update(|cx| match event {
                    TrayEvent::Hover {
                        cursor_x,
                        cursor_y,
                        icon_rect,
                    } => {
                        open_or_keep_mini_launcher(cursor_x, cursor_y, icon_rect, cx);
                    }
                    TrayEvent::LeftClick {
                        cursor_x,
                        cursor_y,
                        icon_rect,
                    } => {
                        toggle_mini_launcher(cursor_x, cursor_y, icon_rect, cx);
                    }
                    TrayEvent::OpenLauncher => {
                        close_mini_launcher(cx);
                        open_or_focus_main_window(cx);
                    }
                    TrayEvent::Quit => {
                        request_quit_app(cx);
                    }
                });
            }
            cx.update(check_mini_launcher_hover_leave);
            cx.background_executor()
                .timer(Duration::from_millis(40))
                .await;
        }
    })
    .detach();
}

fn check_mini_launcher_hover_leave(cx: &mut App) {
    let should_close = {
        let Some(track) = cx.global_mut::<AppRuntime>().mini_track.as_mut() else {
            return;
        };
        let Some((x, y)) = cursor_pos() else {
            return;
        };
        let bridge_rect = ScreenRect {
            left: track.popup_rect.left.min(track.icon_rect.left) - 4,
            top: track.popup_rect.bottom.min(track.icon_rect.top) - 4,
            right: track.popup_rect.right.max(track.icon_rect.right) + 4,
            bottom: track.popup_rect.bottom.max(track.icon_rect.bottom) + 4,
        };
        let inside = track.popup_rect.expanded(4).contains(x, y)
            || track.icon_rect.expanded(6).contains(x, y)
            || bridge_rect.contains(x, y);
        if inside {
            track.leave_since = None;
            false
        } else {
            let now = Instant::now();
            match track.leave_since {
                None => {
                    track.leave_since = Some(now);
                    false
                }
                Some(since) => now.duration_since(since) >= HOVER_CLOSE_DELAY,
            }
        }
    };
    if should_close {
        close_mini_launcher(cx);
    }
}

pub fn open_or_focus_main_window(cx: &mut App) {
    if let Some(handle) = cx.global::<AppRuntime>().main_window {
        let focused = handle
            .update(cx, |app, window, cx| {
                app.sync_from_runtime(cx);
                window.activate_window();
            })
            .is_ok();
        if focused {
            cx.activate(true);
            return;
        }
        cx.global_mut::<AppRuntime>().main_window = None;
    }

    let bounds = WindowBounds::centered(None, size(px(780.0), px(520.0)), cx);
    let options = WindowOptions {
        window_bounds: Some(bounds),
        window_min_size: Some(size(px(540.0), px(380.0))),
        titlebar: Some(TitlebarOptions {
            title: Some("Visual Novel Launcher".into()),
            appears_transparent: true,
            ..Default::default()
        }),
        ..Default::default()
    };

    let task = cx.open_window(options, |window, cx| {
        let view = cx.new(|cx| LauncherApp::new(window, cx));
        let view_for_close = view.clone();
        window.on_window_should_close(cx, move |_window, cx| {
            view_for_close.update(cx, |app, cx| app.allow_window_close(cx))
        });
        window.defer(cx, |window, _cx| {
            window.refresh();
        });
        view
    });

    cx.spawn(async move |cx: &mut AsyncApp| {
        if let Ok(handle) = task.await {
            cx.update(|cx| {
                cx.global_mut::<AppRuntime>().main_window = Some(handle);
                cx.activate(true);
            });
        }
    })
    .detach();
}

pub fn open_or_keep_mini_launcher(
    cursor_x: i32,
    cursor_y: i32,
    icon_rect: ScreenRect,
    cx: &mut App,
) {
    if let Some(track) = cx.global_mut::<AppRuntime>().mini_track.as_mut() {
        track.icon_rect = icon_rect;
        track.leave_since = None;
        return;
    }
    spawn_mini_launcher(cursor_x, cursor_y, icon_rect, cx);
}

pub fn toggle_mini_launcher(cursor_x: i32, cursor_y: i32, icon_rect: ScreenRect, cx: &mut App) {
    if let Some(track) = cx.global_mut::<AppRuntime>().mini_track.take() {
        let was_open = track
            .handle
            .update(cx, |_, window, _| {
                window.remove_window();
            })
            .is_ok();
        if was_open {
            return;
        }
    }
    spawn_mini_launcher(cursor_x, cursor_y, icon_rect, cx);
}

fn spawn_mini_launcher(cursor_x: i32, cursor_y: i32, icon_rect: ScreenRect, cx: &mut App) {
    let profiles = ProfileStore::default_portable().load().unwrap_or_default();
    let item_count = profiles.len();
    let popup_width: f32 = 268.0;
    let list_height = if item_count == 0 {
        56.0
    } else {
        (item_count as f32 * 32.0 + 12.0).clamp(44.0, 268.0)
    };
    let popup_height: f32 = 34.0 + list_height + 34.0;

    let anchor_x = icon_rect.center_x();
    let work = work_area_for_point(cursor_x, cursor_y);
    let scale = work.dpi_scale.max(1.0);
    let work_left = work.left as f32 / scale;
    let work_top = work.top as f32 / scale;
    let work_right = work.right as f32 / scale;
    let work_bottom = work.bottom as f32 / scale;
    let margin = 10.0;

    let desired_x = (anchor_x as f32 / scale) - popup_width * 0.5;
    let min_x = work_left + margin;
    let max_x = (work_right - popup_width - margin).max(min_x);
    let x = desired_x.clamp(min_x, max_x);

    let min_y = work_top + margin;
    let max_y = (work_bottom - popup_height - margin).max(min_y);
    let y = max_y;

    let popup_rect = ScreenRect {
        left: (x * scale).round() as i32,
        top: (y * scale).round() as i32,
        right: ((x + popup_width) * scale).round() as i32,
        bottom: ((y + popup_height) * scale).round() as i32,
    };

    let bounds = WindowBounds::Windowed(Bounds {
        origin: point(px(x), px(y)),
        size: size(px(popup_width), px(popup_height)),
    });

    let options = WindowOptions {
        window_bounds: Some(bounds),
        titlebar: None,
        focus: true,
        show: true,
        kind: WindowKind::PopUp,
        is_movable: false,
        is_resizable: false,
        is_minimizable: false,
        window_background: WindowBackgroundAppearance::Blurred,
        ..Default::default()
    };

    let task = cx.open_window(options, |window, cx| {
        let view = cx.new(|cx| MiniLauncherApp::new(profiles, window, cx));
        window.defer(cx, |window, _cx| {
            window.activate_window();
            window.refresh();
        });
        view
    });

    cx.spawn(async move |cx: &mut AsyncApp| {
        if let Ok(handle) = task.await {
            cx.update(|cx| {
                cx.global_mut::<AppRuntime>().mini_track = Some(MiniWindowTrack {
                    handle,
                    popup_rect,
                    icon_rect,
                    leave_since: None,
                });
                cx.activate(true);
            });
        }
    })
    .detach();
}

pub fn close_mini_launcher(cx: &mut App) {
    if let Some(track) = cx.global_mut::<AppRuntime>().mini_track.take() {
        let _ = track.handle.update(cx, |_, window, _| {
            window.remove_window();
        });
    }
}

pub fn set_minimize_to_tray(enabled: bool, cx: &mut App) -> Result<(), String> {
    let runtime = cx.global_mut::<AppRuntime>();
    runtime.settings.minimize_to_tray_on_close = enabled;
    if let Some(tray) = &runtime.tray {
        tray.set_visible(enabled);
    }
    runtime.settings_store.save(&runtime.settings)
}

pub fn handle_window_closed(cx: &mut App) {
    let open_windows = cx.windows();
    let should_quit = {
        let runtime = cx.global_mut::<AppRuntime>();
        if let Some(main_h) = runtime.main_window
            && !open_windows
                .iter()
                .any(|w| w.window_id() == main_h.window_id())
        {
            runtime.main_window = None;
        }
        if let Some(track) = &runtime.mini_track
            && !open_windows
                .iter()
                .any(|w| w.window_id() == track.handle.window_id())
        {
            runtime.mini_track = None;
        }
        let tray_unavailable = runtime.tray.is_none();
        let quit_needed = runtime.quitting
            || (open_windows.is_empty()
                && (!runtime.settings.minimize_to_tray_on_close || tray_unavailable));
        if quit_needed {
            runtime.tray = None;
        }
        quit_needed
    };

    if should_quit {
        cx.quit();
    }
}

pub fn request_quit_app(cx: &mut App) {
    if cx.global::<AppRuntime>().is_running() {
        close_mini_launcher(cx);
        open_or_focus_main_window(cx);
        if let Some(handle) = cx.global::<AppRuntime>().main_window {
            let _ = handle.update(cx, |app, _window, cx| {
                app.show_banner(
                    "起動したアプリを終了してから閉じてください。".to_string(),
                    false,
                    cx,
                );
            });
        }
        return;
    }

    let (main_h, mini_h) = {
        let runtime = cx.global_mut::<AppRuntime>();
        runtime.quitting = true;
        runtime.tray = None;
        (
            runtime.main_window.take(),
            runtime.mini_track.take().map(|t| t.handle),
        )
    };

    if let Some(h) = mini_h {
        let _ = h.update(cx, |_, window, _| window.remove_window());
    }
    if let Some(h) = main_h {
        let _ = h.update(cx, |_, window, _| window.remove_window());
    }
    cx.quit();
}

pub fn start_launch(profile_index: usize, profile: AppProfile, cx: &mut App) -> Result<(), String> {
    if cx.global::<AppRuntime>().is_running() {
        return Err("別のアプリが起動中です。終了してから実行してください。".to_string());
    }
    if !Path::new(&profile.path).is_file() {
        return Err("アプリが見つかりません。設定を編集してください。".to_string());
    }

    // Persist LastLaunchedAt on disk so both main & mini views stay in sync.
    let store = ProfileStore::default_portable();
    if let Ok(mut list) = store.load()
        && let Some(target) = list.get_mut(profile_index)
        && target.path == profile.path
    {
        target.last_launched_at = Some(crate::win32::current_local_timestamp());
        let _ = store.save(&list);
    }

    {
        let runtime = cx.global_mut::<AppRuntime>();
        runtime.running_game = Some(profile.name.clone());
        runtime.running_status = "起動を準備しています…".to_string();
    }
    notify_windows(cx);

    let (tx, rx) = std::sync::mpsc::channel::<LaunchEvent>();
    std::thread::spawn(move || run_launch_sequence(profile, &tx));

    cx.spawn(async move |cx: &mut AsyncApp| {
        loop {
            match rx.try_recv() {
                Ok(LaunchEvent::Status(msg)) => {
                    cx.update(|cx| {
                        cx.global_mut::<AppRuntime>().running_status = msg;
                        notify_windows(cx);
                    });
                }
                Ok(LaunchEvent::Finished {
                    error,
                    restore_error,
                }) => {
                    cx.update(|cx| {
                        {
                            let runtime = cx.global_mut::<AppRuntime>();
                            runtime.running_game = None;
                            runtime.running_status = "アプリを選択してください".to_string();
                        }
                        let err_msg = error.or(restore_error);
                        if let Some(handle) = cx.global::<AppRuntime>().main_window {
                            let _ = handle.update(cx, |app, _window, cx| {
                                app.on_launch_finished(err_msg.clone(), cx);
                            });
                        } else if let Some(err) = err_msg {
                            open_or_focus_main_window(cx);
                            if let Some(handle) = cx.global::<AppRuntime>().main_window {
                                let _ = handle.update(cx, |app, _window, cx| {
                                    app.show_banner(err, true, cx);
                                });
                            }
                        }
                        if let Some(track) = &cx.global::<AppRuntime>().mini_track {
                            let handle = track.handle;
                            let _ = handle.update(cx, |_, _window, cx| cx.notify());
                        }
                    });
                    break;
                }
                Err(std::sync::mpsc::TryRecvError::Empty) => {
                    cx.background_executor()
                        .timer(Duration::from_millis(80))
                        .await;
                }
                Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                    cx.update(|cx| {
                        {
                            let runtime = cx.global_mut::<AppRuntime>();
                            runtime.running_game = None;
                            runtime.running_status = "アプリを選択してください".to_string();
                        }
                        notify_windows(cx);
                    });
                    break;
                }
            }
        }
    })
    .detach();

    Ok(())
}

fn notify_windows(cx: &mut App) {
    if let Some(handle) = cx.global::<AppRuntime>().main_window {
        let _ = handle.update(cx, |app, _window, cx| {
            app.sync_from_runtime(cx);
        });
    }
    if let Some(track) = &cx.global::<AppRuntime>().mini_track {
        let handle = track.handle;
        let _ = handle.update(cx, |_, _window, cx| {
            cx.notify();
        });
    }
}

fn run_launch_sequence(profile: AppProfile, tx: &std::sync::mpsc::Sender<LaunchEvent>) {
    let launch_info = LaunchInfo::resolve(&profile.path, &profile.arguments);
    let changes_display_mode = profile.change_resolution || profile.change_refresh_rate;
    let original = match DisplayMode::current() {
        Ok(mode) => mode,
        Err(err) => {
            let _ = tx.send(LaunchEvent::Finished {
                error: Some(err),
                restore_error: None,
            });
            return;
        }
    };

    let mut dpi_guard: Option<DpiOverrideGuard> = None;
    let mut run_error: Option<String> = None;

    let result: Result<(), String> = (|| {
        if changes_display_mode {
            let _ = tx.send(LaunchEvent::Status(
                "表示モードを切り替えています…".to_string(),
            ));
            DisplayMode::change_to(
                if profile.change_resolution {
                    profile.width
                } else {
                    0
                },
                if profile.change_resolution {
                    profile.height
                } else {
                    0
                },
                if profile.change_refresh_rate {
                    profile.refresh_rate
                } else {
                    0
                },
            )?;
        }

        if profile.ignore_dpi_scaling {
            dpi_guard = Some(DpiOverrideGuard::apply_ignore_scaling(
                &launch_info.target_path,
            )?);
        }

        let existing_pids = process::capture_pids(&launch_info.target_path);
        let launched = launch_shell_execute(&launch_info)?;
        let _ = tx.send(LaunchEvent::Status(format!("{} を実行中", profile.name)));
        process::wait_for_target(&launch_info.target_path, &existing_pids, launched);
        Ok(())
    })();

    if let Err(err) = result {
        run_error = Some(err);
    }

    if let Some(mut guard) = dpi_guard {
        guard.restore();
    }

    let mut restore_error = None;
    if changes_display_mode {
        let _ = tx.send(LaunchEvent::Status(
            "元の表示モードへ戻しています…".to_string(),
        ));
        if profile.restore_delay_ms > 0 {
            std::thread::sleep(Duration::from_millis(profile.restore_delay_ms as u64));
        }
        if let Err(err) = original.restore() {
            restore_error = Some(err);
        }
    }

    let _ = tx.send(LaunchEvent::Finished {
        error: run_error,
        restore_error,
    });
}
