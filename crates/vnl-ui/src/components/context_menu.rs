use crate::components::widgets::checkbox_row;
use crate::main_window::{LauncherApp, ModalState};
use crate::runtime::{self, AppRuntime};
use crate::theme;
use gpui::{AnyElement, Context, IntoElement, MouseButton, Pixels, Point, div, prelude::*, px};

pub(crate) struct ContextMenuState {
    pub(crate) index: usize,
    pub(crate) position: Point<Pixels>,
}

impl LauncherApp {
    pub(crate) fn render_app_menu(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        if !self.app_menu_open {
            return None;
        }
        let minimize_to_tray = cx.global::<AppRuntime>().settings.minimize_to_tray_on_close;
        let is_running = self.running;

        Some(
            div()
                .id("app-menu-backdrop")
                .absolute()
                .inset_0()
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(|this, _, _, cx| {
                        this.app_menu_open = false;
                        cx.notify();
                    }),
                )
                .on_mouse_down(
                    MouseButton::Right,
                    cx.listener(|this, _, _, cx| {
                        this.app_menu_open = false;
                        cx.notify();
                    }),
                )
                .child(
                    div()
                        .id("app-menu-popup")
                        .absolute()
                        .left(px(6.0))
                        .top(px(38.0))
                        .w(px(268.0))
                        .p(px(5.0))
                        .rounded(px(theme::RADIUS_MD))
                        .bg(theme::color(theme::BG_CARD))
                        .border_1()
                        .border_color(theme::color(theme::BORDER_STRONG))
                        .shadow_lg()
                        .flex()
                        .flex_col()
                        .gap(px(2.0))
                        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                        .on_mouse_down(MouseButton::Right, |_, _, cx| cx.stop_propagation())
                        .child(
                            div()
                                .id("app-menu-minimize-to-tray")
                                .px(px(8.0))
                                .py(px(6.0))
                                .rounded(px(4.0))
                                .cursor_pointer()
                                .hover(|h| h.bg(theme::color(theme::BG_HOVER)))
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    let next = !minimize_to_tray;
                                    if let Err(err) = runtime::set_minimize_to_tray(next, cx) {
                                        this.banner = Some((err, true));
                                    }
                                    cx.notify();
                                }))
                                .child(checkbox_row(
                                    "chk-minimize-to-tray",
                                    "ウィンドウ終了時にタスクトレイに収納",
                                    minimize_to_tray,
                                )),
                        )
                        .child(
                            div()
                                .my(px(2.0))
                                .h(px(1.0))
                                .bg(theme::color(theme::BORDER_SUBTLE)),
                        )
                        .child(
                            div()
                                .id("app-menu-quit")
                                .h(px(28.0))
                                .px(px(10.0))
                                .rounded(px(4.0))
                                .flex()
                                .items_center()
                                .text_size(px(12.0))
                                .text_color(theme::color(if is_running {
                                    theme::TEXT_MUTED
                                } else {
                                    theme::TEXT_DANGER
                                }))
                                .when(!is_running, |s| {
                                    s.cursor_pointer()
                                        .hover(|h| h.bg(theme::color(theme::BG_DANGER_HOVER)))
                                })
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.app_menu_open = false;
                                    runtime::request_quit_app(cx);
                                }))
                                .child("ランチャーを終了"),
                        ),
                )
                .into_any_element(),
        )
    }

    pub(crate) fn render_context_menu(
        &self,
        viewport_width: f32,
        viewport_height: f32,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let menu = self.context_menu.as_ref()?;
        let idx = menu.index;
        if idx >= self.profiles.len() || self.running {
            return None;
        }
        let menu_w = 156.0f32;
        let menu_h = 114.0f32;
        let left = f32::from(menu.position.x)
            .min((viewport_width - menu_w - 8.0).max(8.0))
            .max(8.0);
        let top = f32::from(menu.position.y)
            .min((viewport_height - menu_h - 8.0).max(8.0))
            .max(8.0);

        Some(
            div()
                .id("context-menu-backdrop")
                .absolute()
                .inset_0()
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(|this, _, _, cx| {
                        this.context_menu = None;
                        cx.notify();
                    }),
                )
                .on_mouse_down(
                    MouseButton::Right,
                    cx.listener(|this, _, _, cx| {
                        this.context_menu = None;
                        cx.notify();
                    }),
                )
                .child(
                    div()
                        .id("context-menu-popup")
                        .absolute()
                        .left(px(left))
                        .top(px(top))
                        .w(px(menu_w))
                        .p(px(4.0))
                        .rounded(px(theme::RADIUS_MD))
                        .bg(theme::color(theme::BG_CARD))
                        .border_1()
                        .border_color(theme::color(theme::BORDER_STRONG))
                        .shadow_lg()
                        .flex()
                        .flex_col()
                        .gap(px(2.0))
                        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                        .on_mouse_down(MouseButton::Right, |_, _, cx| cx.stop_propagation())
                        .child(
                            context_menu_item("ctx-launch", "▶", "起動", false).on_click(
                                cx.listener(move |this, _, window, cx| {
                                    this.context_menu = None;
                                    this.selected = Some(idx);
                                    this.launch_selected(window, cx);
                                }),
                            ),
                        )
                        .child(context_menu_item("ctx-edit", "✎", "編集", false).on_click(
                            cx.listener(move |this, _, _, cx| {
                                this.context_menu = None;
                                if let Some(p) = this.profiles.get(idx).cloned() {
                                    this.open_editor(Some(idx), p, cx);
                                }
                            }),
                        ))
                        .child(
                            div()
                                .my(px(2.0))
                                .h(px(1.0))
                                .bg(theme::color(theme::BORDER_SUBTLE)),
                        )
                        .child(
                            div()
                                .id("ctx-delete")
                                .h(px(28.0))
                                .px(px(10.0))
                                .rounded(px(4.0))
                                .flex()
                                .items_center()
                                .gap(px(8.0))
                                .text_size(px(12.0))
                                .text_color(theme::color(theme::TEXT_DANGER))
                                .cursor_pointer()
                                .hover(|h| h.bg(theme::color(theme::BG_DANGER_HOVER)))
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.context_menu = None;
                                    this.modal = ModalState::ConfirmDelete(idx);
                                    cx.notify();
                                }))
                                .child(icon_trash())
                                .child("削除"),
                        ),
                )
                .into_any_element(),
        )
    }
}

fn context_menu_item(
    id: &'static str,
    glyph: &'static str,
    label: &'static str,
    danger: bool,
) -> gpui::Stateful<gpui::Div> {
    div()
        .id(id)
        .h(px(28.0))
        .px(px(10.0))
        .rounded(px(4.0))
        .flex()
        .items_center()
        .gap(px(8.0))
        .text_size(px(12.0))
        .text_color(theme::color(if danger {
            theme::TEXT_DANGER
        } else {
            theme::TEXT_PRIMARY
        }))
        .cursor_pointer()
        .hover(move |h| {
            h.bg(theme::color(if danger {
                theme::BG_DANGER_HOVER
            } else {
                theme::BG_HOVER
            }))
        })
        .child(div().w(px(13.0)).text_center().child(glyph))
        .child(label)
}

fn icon_trash() -> impl IntoElement {
    let c = theme::color(theme::TEXT_DANGER);
    div()
        .w(px(13.0))
        .h(px(13.0))
        .flex()
        .flex_col()
        .items_center()
        .justify_center()
        .gap(px(1.0))
        .child(div().w(px(5.0)).h(px(1.5)).rounded(px(0.5)).bg(c))
        .child(div().w(px(11.0)).h(px(1.5)).rounded(px(0.5)).bg(c))
        .child(
            div()
                .w(px(8.0))
                .h(px(7.0))
                .rounded_b(px(1.5))
                .border_1()
                .border_t_0()
                .border_color(c),
        )
}
