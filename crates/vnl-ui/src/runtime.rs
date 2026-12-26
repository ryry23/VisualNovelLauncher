use crate::main_window::LauncherApp;
use crate::mini_launcher::MiniLauncherApp;
use gpui::{
    App, AsyncApp, Bounds, Global, TitlebarOptions, WindowBackgroundAppearance, WindowBounds,
    WindowHandle, WindowKind, WindowOptions, point, prelude::*, px, size,
};
use std::path::Path;
use std::sync::Arc;
use std::sync::mpsc::Receiver;
use std::time::{Duration, Instant};
use vnl_app::{AppServices, LaunchEvent, TrayHandlePort, run_launch_sequence};
use vnl_domain::{AppSettings, LaunchState, Profile, ScreenRect, TrayEvent};

pub const IDLE_STATUS: &str = "タイトルを選択してください";
const HOVER_CLOSE_DELAY: Duration = Duration::from_millis(280);

pub fn launch_status_text(state: &LaunchState) -> String {
    match state {
        LaunchState::Idle => IDLE_STATUS.to_string(),
        LaunchState::Resolving { .. } => "起動を準備しています…".to_string(),
        LaunchState::ApplyingDisplay { .. } => "表示モードを切り替えています…".to_string(),
        LaunchState::ApplyingDpi { .. } => "DPI 互換上書きを適用しています…".to_string(),
        LaunchState::Running { profile_name } => format!("{profile_name} を実行中"),
        LaunchState::RestoringDisplay { .. } => "元の表示モードへ復元しています…".to_string(),
        LaunchState::Failed { message } => message.clone(),
    }
}

pub struct MiniWindowTrack {
    pub handle: WindowHandle<MiniLauncherApp>,
    pub popup_rect: ScreenRect,
    pub icon_rect: ScreenRect,
    pub leave_since: Option<Instant>,
}

pub struct AppRuntime {
    pub services: Arc<AppServices>,
    pub settings: AppSettings,
    pub tray: Option<Box<dyn TrayHandlePort>>,
    pub main_window: Option<WindowHandle<LauncherApp>>,
    pub mini_track: Option<MiniWindowTrack>,
    pub launch_state: LaunchState,
    pub quitting: bool,
}

impl Global for AppRuntime {}

impl AppRuntime {
    pub fn is_running(&self) -> bool {
        self.launch_state.is_busy()
    }

    pub fn active_profile_name(&self) -> Option<String> {
        self.launch_state.active_profile_name().map(str::to_string)
    }

    pub fn status_text(&self) -> String {
        launch_status_text(&self.launch_state)
    }
}

pub fn init_runtime(services: Arc<AppServices>, cx: &mut App) -> Receiver<TrayEvent> {
    let settings = services.storage.load_settings().unwrap_or_default();

    let (tray, tray_rx) = match services.tray.start(settings.minimize_to_tray_on_close) {
        Ok((handle, rx)) => (Some(handle), rx),
        Err(_) => {
            let (_tx, rx) = std::sync::mpsc::channel();
            (None, rx)
        }
    };

    cx.set_global(AppRuntime {
        services,
        settings,
        tray,
        main_window: None,
        mini_track: None,
        launch_state: LaunchState::Idle,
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
        let rt = cx.global_mut::<AppRuntime>();
        let Some((x, y)) = rt.services.tray.cursor_pos() else {
            return;
        };
        let Some(track) = rt.mini_track.as_mut() else {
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
    let services = Arc::clone(&cx.global::<AppRuntime>().services);
    let profiles = services.storage.load_profiles().unwrap_or_default();
    let item_count = profiles.len();
    let popup_width: f32 = 268.0;
    let list_height = if item_count == 0 {
        56.0
    } else {
        (item_count as f32 * 32.0 + 12.0).clamp(44.0, 268.0)
    };
    let popup_height: f32 = 34.0 + list_height + 34.0;

    let anchor_x = icon_rect.center_x();
    let work = services.tray.work_area_for_point(cursor_x, cursor_y);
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
    runtime.services.storage.save_settings(&runtime.settings)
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
                    "実行中のタイトルを終了してから閉じてください。".to_string(),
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

pub fn start_launch(
    profile_index: usize,
    profile: Profile,
    cx: &mut App,
) -> Result<String, String> {
    if cx.global::<AppRuntime>().is_running() {
        return Err("別のタイトルが実行中です。終了してから実行してください。".to_string());
    }
    if !Path::new(&profile.path).is_file() {
        return Err("登録ファイルが見つかりません。設定を編集してください。".to_string());
    }

    let services = Arc::clone(&cx.global::<AppRuntime>().services);
    let launched_at = services.record_launch_timestamp(profile_index, &profile.path);

    {
        let runtime = cx.global_mut::<AppRuntime>();
        runtime.launch_state = LaunchState::start_resolving(profile.name.clone());
    }
    notify_windows(cx);

    let (tx, rx) = std::sync::mpsc::channel::<LaunchEvent>();
    std::thread::spawn(move || {
        run_launch_sequence(profile, &services, &mut |event| {
            let _ = tx.send(event);
        });
    });

    cx.spawn(async move |cx: &mut AsyncApp| {
        loop {
            match rx.try_recv() {
                Ok(LaunchEvent::StateChanged(next_state)) => {
                    cx.update(|cx| {
                        cx.global_mut::<AppRuntime>().launch_state = next_state;
                        notify_windows(cx);
                    });
                }
                Ok(LaunchEvent::Finished {
                    error,
                    restore_error,
                }) => {
                    cx.update(|cx| {
                        cx.global_mut::<AppRuntime>().launch_state = LaunchState::finish();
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
                        cx.global_mut::<AppRuntime>().launch_state = LaunchState::finish();
                        notify_windows(cx);
                    });
                    break;
                }
            }
        }
    })
    .detach();

    Ok(launched_at)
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
