#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use gpui::{App, QuitMode};
use std::sync::Arc;
use vnl_app::AppServices;
use vnl_platform_windows::{
    WindowsClockAdapter, WindowsDisplayAdapter, WindowsDpiAdapter, WindowsIconAdapter,
    WindowsProcessAdapter, WindowsTargetResolverAdapter, WindowsTrayAdapter,
    notify_existing_instance, try_acquire_single_instance, windows_capabilities,
};
use vnl_storage_json::JsonStorageAdapter;
use vnl_ui::runtime;

fn build_services() -> Arc<AppServices> {
    let capabilities = windows_capabilities();
    let storage = Arc::new(JsonStorageAdapter::new(
        capabilities.default_storage_dir.clone(),
    ));

    Arc::new(AppServices {
        capabilities,
        display: Arc::new(WindowsDisplayAdapter),
        dpi: Arc::new(WindowsDpiAdapter),
        target_resolver: Arc::new(WindowsTargetResolverAdapter),
        process: Arc::new(WindowsProcessAdapter),
        icon: Arc::new(WindowsIconAdapter),
        tray: Arc::new(WindowsTrayAdapter),
        storage,
        clock: Arc::new(WindowsClockAdapter::new()),
    })
}

fn main() {
    let Some(_instance_guard) = try_acquire_single_instance() else {
        notify_existing_instance();
        return;
    };

    let services = build_services();
    gpui_platform::application()
        .with_quit_mode(QuitMode::Explicit)
        .run(move |cx: &mut App| {
            let tray_rx = runtime::init_runtime(services, cx);
            runtime::open_or_focus_main_window(cx);
            runtime::start_tray_event_loop(tray_rx, cx);

            cx.on_window_closed(|cx, _| {
                runtime::handle_window_closed(cx);
            })
            .detach();
        });
}
