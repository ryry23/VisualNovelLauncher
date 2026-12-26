#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod model;
mod ui;
mod win32;

use gpui::{App, QuitMode};
use ui::runtime;

fn main() {
    gpui_platform::application()
        .with_quit_mode(QuitMode::Explicit)
        .run(|cx: &mut App| {
            let tray_rx = runtime::init_runtime(cx);
            runtime::open_or_focus_main_window(cx);
            runtime::start_tray_event_loop(tray_rx, cx);

            cx.on_window_closed(|cx, _| {
                runtime::handle_window_closed(cx);
            })
            .detach();
        });
}
