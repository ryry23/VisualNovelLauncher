use crate::components::profile_card::ViewMode;
use crate::main_window::LauncherApp;
use crate::theme;
use gpui::{Context, IntoElement, WindowControlArea, div, prelude::*, px};
use vnl_domain::AppProfile;

impl LauncherApp {
    pub(crate) fn render_view_mode_switcher(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let mode = self.view_mode;
        div()
            .p(px(2.0))
            .rounded(px(theme::RADIUS_SM))
            .bg(theme::color(theme::BG_INPUT))
            .border_1()
            .border_color(theme::color(theme::BORDER_SUBTLE))
            .flex()
            .items_center()
            .gap(px(2.0))
            .child(
                view_mode_button(
                    "view-mode-wide",
                    mode == ViewMode::WideCard,
                    icon_wide_cards(mode == ViewMode::WideCard),
                )
                .on_click(cx.listener(|this, _, _, cx| {
                    this.view_mode = ViewMode::WideCard;
                    cx.notify();
                })),
            )
            .child(
                view_mode_button(
                    "view-mode-square",
                    mode == ViewMode::SquareCard,
                    icon_square_cards(mode == ViewMode::SquareCard),
                )
                .on_click(cx.listener(|this, _, _, cx| {
                    this.view_mode = ViewMode::SquareCard;
                    cx.notify();
                })),
            )
            .child(
                view_mode_button(
                    "view-mode-list",
                    mode == ViewMode::SlimList,
                    icon_slim_list(mode == ViewMode::SlimList),
                )
                .on_click(cx.listener(|this, _, _, cx| {
                    this.view_mode = ViewMode::SlimList;
                    cx.notify();
                })),
            )
    }

    pub(crate) fn render_toolbar(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let menu_open = self.app_menu_open;
        div()
            .h(px(36.0))
            .pl(px(6.0))
            .pr(px(4.0))
            .bg(theme::color(theme::BG_SURFACE))
            .border_b_1()
            .border_color(theme::color(theme::BORDER_SUBTLE))
            .flex()
            .items_center()
            .gap(px(8.0))
            .child(
                div()
                    .id("btn-app-menu")
                    .w(px(28.0))
                    .h(px(24.0))
                    .rounded(px(theme::RADIUS_SM))
                    .bg(theme::color(if menu_open {
                        theme::BG_ACTIVE
                    } else {
                        theme::BG_SURFACE
                    }))
                    .flex()
                    .items_center()
                    .justify_center()
                    .cursor_pointer()
                    .hover(|h| h.bg(theme::color(theme::BG_HOVER)))
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.context_menu = None;
                        this.app_menu_open = !this.app_menu_open;
                        cx.notify();
                    }))
                    .child(icon_hamburger(menu_open)),
            )
            .child(
                div()
                    .flex_1()
                    .h_full()
                    .window_control_area(WindowControlArea::Drag),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(6.0))
                    .flex_shrink_0()
                    .child(self.render_view_mode_switcher(cx))
                    .child(
                        div()
                            .id("btn-add")
                            .w(px(26.0))
                            .h(px(24.0))
                            .rounded(px(theme::RADIUS_SM))
                            .flex()
                            .items_center()
                            .justify_center()
                            .text_size(px(15.0))
                            .font_weight(gpui::FontWeight::MEDIUM)
                            .bg(theme::color(if self.running {
                                theme::BG_BADGE
                            } else {
                                theme::ACCENT
                            }))
                            .text_color(theme::color(if self.running {
                                theme::TEXT_MUTED
                            } else {
                                theme::TEXT_ON_ACCENT
                            }))
                            .when(!self.running, |s| {
                                s.cursor_pointer()
                                    .hover(|h| h.bg(theme::color(theme::ACCENT_HOVER)))
                            })
                            .on_click(cx.listener(|this, _, _, cx| {
                                if !this.running {
                                    this.context_menu = None;
                                    this.open_editor(
                                        None,
                                        AppProfile {
                                            change_refresh_rate: false,
                                            ..AppProfile::default()
                                        },
                                        cx,
                                    );
                                }
                            }))
                            .child("+"),
                    )
                    .child(
                        div()
                            .ml(px(2.0))
                            .pl(px(6.0))
                            .border_l_1()
                            .border_color(theme::color(theme::BORDER_SUBTLE))
                            .flex()
                            .items_center()
                            .gap(px(2.0))
                            .child(window_control_button("win-min", "─", false).on_click(
                                |_, window, _| {
                                    window.minimize_window();
                                },
                            ))
                            .child(window_control_button("win-max", "□", false).on_click(
                                |_, window, _| {
                                    window.zoom_window();
                                },
                            ))
                            .child(window_control_button("win-close", "✕", true).on_click(
                                cx.listener(|this, _, window, cx| {
                                    if this.allow_window_close(cx) {
                                        window.remove_window();
                                    }
                                }),
                            )),
                    ),
            )
    }
}

fn window_control_button(
    id: &'static str,
    glyph: &'static str,
    danger: bool,
) -> gpui::Stateful<gpui::Div> {
    div()
        .id(id)
        .w(px(28.0))
        .h(px(26.0))
        .rounded(px(4.0))
        .flex()
        .items_center()
        .justify_center()
        .text_size(px(11.0))
        .text_color(theme::color(theme::TEXT_SECONDARY))
        .cursor_pointer()
        .hover(move |h| {
            h.bg(theme::color(if danger {
                theme::BG_DANGER_HOVER
            } else {
                theme::BG_HOVER
            }))
            .text_color(theme::color(theme::TEXT_PRIMARY))
        })
        .child(glyph)
}

fn view_mode_button(
    id: &'static str,
    active: bool,
    icon: impl IntoElement,
) -> gpui::Stateful<gpui::Div> {
    div()
        .id(id)
        .w(px(26.0))
        .h(px(24.0))
        .rounded(px(4.0))
        .bg(theme::color(if active {
            theme::ACCENT_SUBTLE
        } else {
            theme::BG_INPUT
        }))
        .flex()
        .items_center()
        .justify_center()
        .cursor_pointer()
        .when(!active, |s| {
            s.hover(|h| h.bg(theme::color(theme::BG_HOVER)))
        })
        .child(icon)
}

fn icon_wide_cards(active: bool) -> impl IntoElement {
    let c = theme::color(if active {
        theme::ACCENT
    } else {
        theme::TEXT_MUTED
    });
    div()
        .flex()
        .flex_col()
        .gap(px(2.0))
        .child(
            div()
                .flex()
                .gap(px(2.0))
                .child(div().w(px(6.0)).h(px(4.0)).rounded(px(1.0)).bg(c))
                .child(div().w(px(6.0)).h(px(4.0)).rounded(px(1.0)).bg(c)),
        )
        .child(
            div()
                .flex()
                .gap(px(2.0))
                .child(div().w(px(6.0)).h(px(4.0)).rounded(px(1.0)).bg(c))
                .child(div().w(px(6.0)).h(px(4.0)).rounded(px(1.0)).bg(c)),
        )
}

fn icon_square_cards(active: bool) -> impl IntoElement {
    let c = theme::color(if active {
        theme::ACCENT
    } else {
        theme::TEXT_MUTED
    });
    div()
        .flex()
        .flex_col()
        .gap(px(2.0))
        .child(
            div()
                .flex()
                .gap(px(2.0))
                .child(div().w(px(5.0)).h(px(5.0)).rounded(px(1.0)).bg(c))
                .child(div().w(px(5.0)).h(px(5.0)).rounded(px(1.0)).bg(c)),
        )
        .child(
            div()
                .flex()
                .gap(px(2.0))
                .child(div().w(px(5.0)).h(px(5.0)).rounded(px(1.0)).bg(c))
                .child(div().w(px(5.0)).h(px(5.0)).rounded(px(1.0)).bg(c)),
        )
}

fn icon_slim_list(active: bool) -> impl IntoElement {
    let c = theme::color(if active {
        theme::ACCENT
    } else {
        theme::TEXT_MUTED
    });
    div()
        .flex()
        .flex_col()
        .gap(px(2.5))
        .child(div().w(px(13.0)).h(px(2.0)).rounded(px(1.0)).bg(c))
        .child(div().w(px(13.0)).h(px(2.0)).rounded(px(1.0)).bg(c))
        .child(div().w(px(13.0)).h(px(2.0)).rounded(px(1.0)).bg(c))
}

fn icon_hamburger(active: bool) -> impl IntoElement {
    let c = theme::color(if active {
        theme::TEXT_PRIMARY
    } else {
        theme::TEXT_SECONDARY
    });
    div()
        .flex()
        .flex_col()
        .gap(px(3.0))
        .child(div().w(px(14.0)).h(px(1.5)).rounded(px(1.0)).bg(c))
        .child(div().w(px(14.0)).h(px(1.5)).rounded(px(1.0)).bg(c))
        .child(div().w(px(14.0)).h(px(1.5)).rounded(px(1.0)).bg(c))
}
