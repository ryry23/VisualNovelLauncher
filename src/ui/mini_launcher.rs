use crate::model::AppProfile;
use crate::ui::app::load_icons_for_profiles;
use crate::ui::runtime::{
    self, AppRuntime, close_mini_launcher, open_or_focus_main_window, request_quit_app,
};
use crate::ui::theme;
use gpui::{
    Context, FocusHandle, IntoElement, KeyDownEvent, Render, RenderImage, Window, div, img,
    prelude::*, px,
};
use std::sync::Arc;
use std::time::Duration;

pub struct MiniLauncherApp {
    focus_handle: FocusHandle,
    profiles: Vec<AppProfile>,
    icons: Vec<Option<Arc<RenderImage>>>,
    hovered_index: Option<usize>,
    activated_once: bool,
    error_message: Option<String>,
}

impl MiniLauncherApp {
    pub fn new(profiles: Vec<AppProfile>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let focus_handle = cx.focus_handle();
        window.focus(&focus_handle, cx);
        let activated_once = window.is_window_active();
        cx.observe_window_activation(window, |this, window, cx| {
            if window.is_window_active() {
                this.activated_once = true;
            } else if this.activated_once {
                cx.global_mut::<AppRuntime>().mini_window = None;
                window.remove_window();
            }
        })
        .detach();

        let icons = vec![None; profiles.len()];
        let mut app = Self {
            focus_handle,
            profiles,
            icons,
            hovered_index: None,
            activated_once,
            error_message: None,
        };
        app.reload_icons(cx);
        app
    }

    fn reload_icons(&mut self, cx: &mut Context<Self>) {
        if self.profiles.is_empty() {
            return;
        }
        let profiles = self.profiles.clone();
        let (tx, rx) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let icons = load_icons_for_profiles(&profiles);
            let _ = tx.send(icons);
        });
        cx.spawn(async move |this, cx| {
            loop {
                match rx.try_recv() {
                    Ok(icons) => {
                        let _ = this.update(cx, |app, cx| {
                            app.icons = icons;
                            cx.notify();
                        });
                        break;
                    }
                    Err(std::sync::mpsc::TryRecvError::Empty) => {
                        cx.background_executor()
                            .timer(Duration::from_millis(20))
                            .await;
                    }
                    Err(std::sync::mpsc::TryRecvError::Disconnected) => break,
                }
            }
        })
        .detach();
    }

    fn launch_at(&mut self, idx: usize, cx: &mut Context<Self>) {
        let Some(profile) = self.profiles.get(idx).cloned() else {
            return;
        };
        match runtime::start_launch(idx, profile, cx) {
            Ok(()) => {
                close_mini_launcher(cx);
            }
            Err(err) => {
                self.error_message = Some(err);
                cx.notify();
            }
        }
    }
}

impl Render for MiniLauncherApp {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let is_running = cx.global::<AppRuntime>().is_running();
        let running_name = cx.global::<AppRuntime>().running_game.clone();

        let (right_header_text, right_header_color) = if let Some(name) = running_name {
            (format!("{name} 実行中"), theme::TEXT_WARNING)
        } else if let Some(idx) = self.hovered_index
            && let Some(profile) = self.profiles.get(idx)
        {
            (profile.mini_summary(), theme::ACCENT_HOVER)
        } else {
            (format!("{}件", self.profiles.len()), theme::TEXT_MUTED)
        };

        let mut list = div()
            .id("mini-profile-list")
            .flex_1()
            .overflow_y_scroll()
            .p(px(6.0))
            .flex()
            .flex_col()
            .gap(px(2.0));

        if self.profiles.is_empty() {
            list = list.child(
                div()
                    .h(px(44.0))
                    .flex()
                    .items_center()
                    .justify_center()
                    .text_size(px(12.0))
                    .text_color(theme::color(theme::TEXT_MUTED))
                    .child("アプリが未登録です"),
            );
        } else {
            for (idx, profile) in self.profiles.iter().enumerate() {
                let icon = self.icons.get(idx).cloned().flatten();
                let initial_char = profile.name.chars().next().unwrap_or('V').to_string();
                let icon_box = div()
                    .w(px(20.0))
                    .h(px(20.0))
                    .rounded(px(4.0))
                    .bg(theme::color(theme::BG_BADGE))
                    .flex()
                    .items_center()
                    .justify_center()
                    .flex_shrink_0()
                    .overflow_hidden()
                    .child(match icon {
                        Some(render_img) => {
                            img(render_img).w(px(16.0)).h(px(16.0)).into_any_element()
                        }
                        None => div()
                            .text_size(px(10.0))
                            .font_weight(gpui::FontWeight::BOLD)
                            .text_color(theme::color(theme::ACCENT))
                            .child(initial_char)
                            .into_any_element(),
                    });

                list = list.child(
                    div()
                        .id(("mini-row", idx))
                        .h(px(30.0))
                        .px(px(8.0))
                        .rounded(px(theme::RADIUS_SM))
                        .flex()
                        .items_center()
                        .gap(px(8.0))
                        .when(!is_running, |s| {
                            s.cursor_pointer()
                                .hover(|h| h.bg(theme::color(theme::BG_HOVER)))
                        })
                        .when(is_running, |s| s.opacity(0.6))
                        .on_hover(cx.listener(move |this, hovered: &bool, _, cx| {
                            if *hovered {
                                this.hovered_index = Some(idx);
                            } else if this.hovered_index == Some(idx) {
                                this.hovered_index = None;
                            }
                            cx.notify();
                        }))
                        .on_click(cx.listener(move |this, _, _, cx| {
                            if !cx.global::<AppRuntime>().is_running() {
                                this.launch_at(idx, cx);
                            }
                        }))
                        .child(icon_box)
                        .child(
                            div()
                                .min_w_0()
                                .flex_1()
                                .text_size(px(12.0))
                                .text_color(theme::color(theme::TEXT_PRIMARY))
                                .truncate()
                                .child(profile.name.clone()),
                        ),
                );
            }
        }

        let mut root = div()
            .id("mini-launcher-root")
            .track_focus(&self.focus_handle)
            .size_full()
            .rounded(px(theme::RADIUS_LG))
            .bg(theme::color(theme::BG_BASE))
            .border_1()
            .border_color(theme::color(theme::BORDER_STRONG))
            .text_color(theme::color(theme::TEXT_PRIMARY))
            .flex()
            .flex_col()
            .overflow_hidden()
            .on_key_down(cx.listener(|_this, event: &KeyDownEvent, _window, cx| {
                if event.keystroke.key == "escape" {
                    close_mini_launcher(cx);
                }
            }))
            // Header: "クイック起動" + Top-Right hover settings summary
            .child(
                div()
                    .h(px(34.0))
                    .px(px(10.0))
                    .bg(theme::color(theme::BG_SURFACE))
                    .border_b_1()
                    .border_color(theme::color(theme::BORDER_SUBTLE))
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap(px(8.0))
                    .child(
                        div()
                            .text_size(px(12.0))
                            .font_weight(gpui::FontWeight::SEMIBOLD)
                            .text_color(theme::color(theme::TEXT_PRIMARY))
                            .flex_shrink_0()
                            .child("クイック起動"),
                    )
                    .child(
                        div()
                            .min_w_0()
                            .text_size(px(11.0))
                            .text_color(theme::color(right_header_color))
                            .truncate()
                            .child(right_header_text),
                    ),
            );

        if let Some(err) = &self.error_message {
            root = root.child(
                div()
                    .px(px(10.0))
                    .py(px(5.0))
                    .bg(theme::color(theme::BG_DANGER_HOVER))
                    .text_size(px(11.0))
                    .text_color(theme::color(theme::TEXT_PRIMARY))
                    .child(err.clone()),
            );
        }

        root.child(list)
            // Footer: "ランチャーを開く" & "終了"
            .child(
                div()
                    .h(px(34.0))
                    .px(px(8.0))
                    .bg(theme::color(theme::BG_SURFACE))
                    .border_t_1()
                    .border_color(theme::color(theme::BORDER_SUBTLE))
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(
                        div()
                            .id("mini-open-launcher")
                            .px(px(8.0))
                            .py(px(4.0))
                            .rounded(px(4.0))
                            .text_size(px(11.0))
                            .text_color(theme::color(theme::TEXT_SECONDARY))
                            .cursor_pointer()
                            .hover(|h| h.bg(theme::color(theme::BG_HOVER)))
                            .on_click(cx.listener(|_this, _, _, cx| {
                                close_mini_launcher(cx);
                                open_or_focus_main_window(cx);
                            }))
                            .child("ランチャーを開く"),
                    )
                    .child(
                        div()
                            .id("mini-quit-app")
                            .px(px(8.0))
                            .py(px(4.0))
                            .rounded(px(4.0))
                            .text_size(px(11.0))
                            .text_color(theme::color(if is_running {
                                theme::TEXT_MUTED
                            } else {
                                theme::TEXT_DANGER
                            }))
                            .when(!is_running, |s| {
                                s.cursor_pointer()
                                    .hover(|h| h.bg(theme::color(theme::BG_DANGER_HOVER)))
                            })
                            .on_click(cx.listener(|_this, _, _, cx| {
                                request_quit_app(cx);
                            }))
                            .child("終了"),
                    ),
            )
    }
}
