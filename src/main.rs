#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod model;
mod ui;
mod win32;

use gpui::{App, TitlebarOptions, WindowBounds, WindowOptions, prelude::*, px, size};
use ui::app::LauncherApp;

fn main() {
    gpui_platform::application().run(|cx: &mut App| {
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

        cx.open_window(options, |window, cx| {
            let view = cx.new(|cx| LauncherApp::new(window, cx));
            let view_for_close = view.clone();
            window.on_window_should_close(cx, move |_window, cx| {
                view_for_close.update(cx, |app, cx| app.allow_window_close(cx))
            });
            window.defer(cx, |window, _cx| {
                window.refresh();
            });
            view
        })
        .detach_and_log_err(cx);

        cx.on_window_closed(|cx, _| {
            if cx.windows().is_empty() {
                cx.quit();
            }
        })
        .detach();

        cx.activate(true);
    });
}
