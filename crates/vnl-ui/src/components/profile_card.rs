use crate::components::context_menu::ContextMenuState;
use crate::components::widgets::{badge_pill, build_profile_badges, profile_icon_box};
use crate::main_window::LauncherApp;
use crate::theme;
use gpui::{
    ClickEvent, Context, IntoElement, MouseButton, MouseDownEvent, Render, RenderImage, Window,
    div, prelude::*, px,
};
use std::sync::Arc;
use vnl_domain::AppProfile;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ViewMode {
    WideCard,
    SquareCard,
    SlimList,
}

#[derive(Clone)]
pub(crate) struct DraggedProfile {
    pub(crate) index: usize,
    pub(crate) name: String,
    pub(crate) path: String,
    pub(crate) icon: Option<Arc<RenderImage>>,
    pub(crate) badges: Vec<(String, bool)>,
    pub(crate) view_mode: ViewMode,
    pub(crate) card_width: f32,
}

struct DragPreview(DraggedProfile);

impl Render for DragPreview {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        let d = &self.0;
        let initial_char = d.name.chars().next().unwrap_or('V').to_string();

        match d.view_mode {
            ViewMode::WideCard => {
                let mut badge_wrap = div().flex().flex_wrap().gap(px(5.0));
                for (label, highlight) in &d.badges {
                    badge_wrap = badge_wrap.child(badge_pill(label.clone(), *highlight));
                }
                div()
                    .w(px(d.card_width))
                    .p(px(12.0))
                    .rounded(px(theme::RADIUS_LG))
                    .bg(theme::color(theme::BG_ACTIVE))
                    .border_1()
                    .border_color(theme::color(theme::ACCENT))
                    .shadow_xl()
                    .opacity(0.92)
                    .flex()
                    .items_center()
                    .gap(px(12.0))
                    .child(profile_icon_box(
                        d.icon.as_ref(),
                        &initial_char,
                        44.0,
                        32.0,
                        16.0,
                    ))
                    .child(
                        div()
                            .min_w_0()
                            .flex_1()
                            .flex()
                            .flex_col()
                            .gap(px(6.0))
                            .child(
                                div()
                                    .text_size(px(13.0))
                                    .font_weight(gpui::FontWeight::SEMIBOLD)
                                    .text_color(theme::color(theme::TEXT_PRIMARY))
                                    .truncate()
                                    .child(d.name.clone()),
                            )
                            .child(badge_wrap),
                    )
            }
            ViewMode::SquareCard => {
                let mut badge_wrap = div().flex().flex_wrap().justify_center().gap(px(4.0));
                for (label, highlight) in d.badges.iter().take(2) {
                    badge_wrap = badge_wrap.child(badge_pill(label.clone(), *highlight));
                }
                div()
                    .w(px(d.card_width))
                    .h(px(154.0))
                    .p(px(12.0))
                    .rounded(px(theme::RADIUS_LG))
                    .bg(theme::color(theme::BG_ACTIVE))
                    .border_1()
                    .border_color(theme::color(theme::ACCENT))
                    .shadow_xl()
                    .opacity(0.92)
                    .flex()
                    .flex_col()
                    .items_center()
                    .justify_between()
                    .gap(px(8.0))
                    .child(profile_icon_box(
                        d.icon.as_ref(),
                        &initial_char,
                        52.0,
                        36.0,
                        20.0,
                    ))
                    .child(
                        div()
                            .w_full()
                            .flex()
                            .flex_col()
                            .items_center()
                            .gap(px(6.0))
                            .child(
                                div()
                                    .w_full()
                                    .text_center()
                                    .text_size(px(12.0))
                                    .font_weight(gpui::FontWeight::SEMIBOLD)
                                    .text_color(theme::color(theme::TEXT_PRIMARY))
                                    .truncate()
                                    .child(d.name.clone()),
                            )
                            .child(badge_wrap),
                    )
            }
            ViewMode::SlimList => {
                let mut badge_row = div().flex().items_center().gap(px(6.0)).flex_shrink_0();
                for (label, highlight) in &d.badges {
                    badge_row = badge_row.child(badge_pill(label.clone(), *highlight));
                }
                div()
                    .w(px(d.card_width))
                    .px(px(12.0))
                    .py(px(10.0))
                    .rounded(px(theme::RADIUS_MD))
                    .bg(theme::color(theme::BG_ACTIVE))
                    .border_1()
                    .border_color(theme::color(theme::ACCENT))
                    .shadow_xl()
                    .opacity(0.92)
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap(px(12.0))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(12.0))
                            .min_w_0()
                            .flex_1()
                            .child(profile_icon_box(
                                d.icon.as_ref(),
                                &initial_char,
                                36.0,
                                28.0,
                                14.0,
                            ))
                            .child(
                                div()
                                    .min_w_0()
                                    .flex_1()
                                    .flex()
                                    .flex_col()
                                    .gap(px(2.0))
                                    .child(
                                        div()
                                            .text_size(px(13.0))
                                            .font_weight(gpui::FontWeight::SEMIBOLD)
                                            .text_color(theme::color(theme::TEXT_PRIMARY))
                                            .truncate()
                                            .child(d.name.clone()),
                                    )
                                    .child(
                                        div()
                                            .text_size(px(11.0))
                                            .text_color(theme::color(theme::TEXT_MUTED))
                                            .truncate()
                                            .child(d.path.clone()),
                                    ),
                            ),
                    )
                    .child(badge_row)
            }
        }
    }
}

impl LauncherApp {
    pub(crate) fn render_list(
        &self,
        viewport_width: f32,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let mut list = div()
            .id("profile-list")
            .flex_1()
            .overflow_y_scroll()
            .p(px(12.0))
            .flex()
            .flex_col()
            .gap(px(8.0));

        if self.profiles.is_empty() {
            list = list.child(
                div()
                    .flex_1()
                    .min_h(px(240.0))
                    .rounded(px(theme::RADIUS_LG))
                    .border_1()
                    .border_color(theme::color(theme::BORDER_SUBTLE))
                    .bg(theme::color(theme::BG_SURFACE))
                    .flex()
                    .flex_col()
                    .items_center()
                    .justify_center()
                    .gap(px(8.0))
                    .child(
                        div()
                            .text_size(px(14.0))
                            .font_weight(gpui::FontWeight::MEDIUM)
                            .text_color(theme::color(theme::TEXT_PRIMARY))
                            .child("登録されているアプリがありません"),
                    )
                    .child(
                        div()
                            .text_size(px(12.0))
                            .text_color(theme::color(theme::TEXT_MUTED))
                            .child(
                                "右上の「+」または .exe / .lnk をドラッグ＆ドロップしてください",
                            ),
                    ),
            );
            return list;
        }

        let inner_width = (viewport_width - 28.0).max(200.0);
        match self.view_mode {
            ViewMode::SlimList => {
                for (idx, profile) in self.profiles.iter().enumerate() {
                    let is_selected = self.selected == Some(idx);
                    let icon = self.icons.get(idx).and_then(Clone::clone);
                    list = list.child(self.render_profile_row(
                        idx,
                        profile,
                        icon,
                        is_selected,
                        inner_width,
                        cx,
                    ));
                }
            }
            ViewMode::WideCard => {
                let cols = if viewport_width >= 960.0 {
                    3u16
                } else if viewport_width >= 560.0 {
                    2u16
                } else {
                    1u16
                };
                let card_width =
                    ((inner_width - 10.0 * f32::from(cols - 1)) / f32::from(cols)).max(160.0);
                let mut grid = div().grid().grid_cols(cols).gap(px(10.0));
                for (idx, profile) in self.profiles.iter().enumerate() {
                    let is_selected = self.selected == Some(idx);
                    let icon = self.icons.get(idx).and_then(Clone::clone);
                    grid = grid.child(self.render_wide_card(
                        idx,
                        profile,
                        icon,
                        is_selected,
                        card_width,
                        cx,
                    ));
                }
                list = list.child(grid);
            }
            ViewMode::SquareCard => {
                let cols = ((viewport_width - 28.0) / 160.0).floor().clamp(3.0, 5.0) as u16;
                let card_width =
                    ((inner_width - 10.0 * f32::from(cols - 1)) / f32::from(cols)).max(120.0);
                let mut grid = div().grid().grid_cols(cols).gap(px(10.0));
                for (idx, profile) in self.profiles.iter().enumerate() {
                    let is_selected = self.selected == Some(idx);
                    let icon = self.icons.get(idx).and_then(Clone::clone);
                    grid = grid.child(self.render_square_card(
                        idx,
                        profile,
                        icon,
                        is_selected,
                        card_width,
                        cx,
                    ));
                }
                list = list.child(grid);
            }
        }

        list
    }

    fn bind_item_interactions(
        &self,
        el: gpui::Stateful<gpui::Div>,
        drag_data: DraggedProfile,
        cx: &mut Context<Self>,
    ) -> gpui::Stateful<gpui::Div> {
        let running = self.running;
        let idx = drag_data.index;
        el.on_mouse_down(
            MouseButton::Left,
            cx.listener(move |this, _event: &MouseDownEvent, _, cx| {
                if this.running {
                    return;
                }
                this.context_menu = None;
                this.selected = Some(idx);
                cx.notify();
            }),
        )
        .on_click(cx.listener(move |this, event: &ClickEvent, window, cx| {
            if this.running {
                return;
            }
            if event.click_count() >= 2 {
                this.selected = Some(idx);
                this.launch_selected(window, cx);
            }
        }))
        .on_mouse_down(
            MouseButton::Right,
            cx.listener(move |this, event: &MouseDownEvent, _, cx| {
                if this.running {
                    return;
                }
                this.selected = Some(idx);
                this.context_menu = Some(ContextMenuState {
                    index: idx,
                    position: event.position,
                });
                cx.stop_propagation();
                cx.notify();
            }),
        )
        .when(!running, |s| {
            s.on_drag(drag_data, |drag, _, _, cx| {
                cx.new(|_| DragPreview(drag.clone()))
            })
            .drag_over::<DraggedProfile>(|style, _, _, _| {
                style.border_color(theme::color(theme::TEXT_WARNING))
            })
            .on_drop(cx.listener(move |this, dragged: &DraggedProfile, _, cx| {
                this.reorder_profile(dragged.index, idx, cx);
            }))
        })
    }

    fn render_wide_card(
        &self,
        idx: usize,
        profile: &AppProfile,
        icon: Option<Arc<RenderImage>>,
        is_selected: bool,
        card_width: f32,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let initial_char = profile.name.chars().next().unwrap_or('V').to_string();
        let badges = build_profile_badges(profile, self.dpi_percent);
        let drag_data = DraggedProfile {
            index: idx,
            name: profile.name.clone(),
            path: profile.path.clone(),
            icon: icon.clone(),
            badges: badges.clone(),
            view_mode: ViewMode::WideCard,
            card_width,
        };

        let icon_box = profile_icon_box(icon.as_ref(), &initial_char, 44.0, 32.0, 16.0);

        let mut badge_wrap = div().flex().flex_wrap().gap(px(5.0));
        for (label, highlight) in badges {
            badge_wrap = badge_wrap.child(badge_pill(label, highlight));
        }

        let card = div()
            .id(("wide-card", idx))
            .w_full()
            .min_w_0()
            .p(px(12.0))
            .rounded(px(theme::RADIUS_LG))
            .border_1()
            .border_color(theme::color(if is_selected {
                theme::ACCENT
            } else {
                theme::BORDER_SUBTLE
            }))
            .bg(theme::color(if is_selected {
                theme::BG_ACTIVE
            } else {
                theme::BG_CARD
            }))
            .when(!self.running, |s| {
                s.cursor_pointer().hover(|h| {
                    h.bg(theme::color(if is_selected {
                        theme::BG_ACTIVE
                    } else {
                        theme::BG_HOVER
                    }))
                })
            });

        self.bind_item_interactions(card, drag_data, cx)
            .flex()
            .items_center()
            .gap(px(12.0))
            .child(icon_box)
            .child(
                div()
                    .min_w_0()
                    .flex_1()
                    .flex()
                    .flex_col()
                    .gap(px(6.0))
                    .child(
                        div()
                            .text_size(px(13.0))
                            .font_weight(gpui::FontWeight::SEMIBOLD)
                            .text_color(theme::color(theme::TEXT_PRIMARY))
                            .truncate()
                            .child(profile.name.clone()),
                    )
                    .child(badge_wrap),
            )
    }

    fn render_square_card(
        &self,
        idx: usize,
        profile: &AppProfile,
        icon: Option<Arc<RenderImage>>,
        is_selected: bool,
        card_width: f32,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let initial_char = profile.name.chars().next().unwrap_or('V').to_string();
        let all_badges = build_profile_badges(profile, self.dpi_percent);
        let drag_data = DraggedProfile {
            index: idx,
            name: profile.name.clone(),
            path: profile.path.clone(),
            icon: icon.clone(),
            badges: all_badges.clone(),
            view_mode: ViewMode::SquareCard,
            card_width,
        };
        let badges: Vec<_> = all_badges.into_iter().take(2).collect();

        let icon_box = profile_icon_box(icon.as_ref(), &initial_char, 52.0, 36.0, 20.0);

        let mut badge_wrap = div().flex().flex_wrap().justify_center().gap(px(4.0));
        for (label, highlight) in badges {
            badge_wrap = badge_wrap.child(badge_pill(label, highlight));
        }

        let card = div()
            .id(("square-card", idx))
            .w_full()
            .min_w_0()
            .h(px(154.0))
            .p(px(12.0))
            .rounded(px(theme::RADIUS_LG))
            .border_1()
            .border_color(theme::color(if is_selected {
                theme::ACCENT
            } else {
                theme::BORDER_SUBTLE
            }))
            .bg(theme::color(if is_selected {
                theme::BG_ACTIVE
            } else {
                theme::BG_CARD
            }))
            .when(!self.running, |s| {
                s.cursor_pointer().hover(|h| {
                    h.bg(theme::color(if is_selected {
                        theme::BG_ACTIVE
                    } else {
                        theme::BG_HOVER
                    }))
                })
            });

        self.bind_item_interactions(card, drag_data, cx)
            .flex()
            .flex_col()
            .items_center()
            .justify_between()
            .gap(px(8.0))
            .child(icon_box)
            .child(
                div()
                    .w_full()
                    .flex()
                    .flex_col()
                    .items_center()
                    .gap(px(6.0))
                    .child(
                        div()
                            .w_full()
                            .text_center()
                            .text_size(px(12.0))
                            .font_weight(gpui::FontWeight::SEMIBOLD)
                            .text_color(theme::color(theme::TEXT_PRIMARY))
                            .truncate()
                            .child(profile.name.clone()),
                    )
                    .child(badge_wrap),
            )
    }

    fn render_profile_row(
        &self,
        idx: usize,
        profile: &AppProfile,
        icon: Option<Arc<RenderImage>>,
        is_selected: bool,
        row_width: f32,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let initial_char = profile.name.chars().next().unwrap_or('V').to_string();
        let badges = build_profile_badges(profile, self.dpi_percent);
        let drag_data = DraggedProfile {
            index: idx,
            name: profile.name.clone(),
            path: profile.path.clone(),
            icon: icon.clone(),
            badges: badges.clone(),
            view_mode: ViewMode::SlimList,
            card_width: row_width,
        };

        let icon_box = profile_icon_box(icon.as_ref(), &initial_char, 36.0, 28.0, 14.0);

        let mut badge_row = div().flex().items_center().gap(px(6.0)).flex_shrink_0();
        for (label, highlight) in badges {
            badge_row = badge_row.child(badge_pill(label, highlight));
        }

        let row = div()
            .id(("profile-row", idx))
            .px(px(12.0))
            .py(px(10.0))
            .rounded(px(theme::RADIUS_MD))
            .border_1()
            .border_color(theme::color(if is_selected {
                theme::ACCENT
            } else {
                theme::BORDER_SUBTLE
            }))
            .bg(theme::color(if is_selected {
                theme::BG_ACTIVE
            } else {
                theme::BG_CARD
            }))
            .when(!self.running, |s| {
                s.cursor_pointer().hover(|h| {
                    h.bg(theme::color(if is_selected {
                        theme::BG_ACTIVE
                    } else {
                        theme::BG_HOVER
                    }))
                })
            });

        self.bind_item_interactions(row, drag_data, cx)
            .flex()
            .items_center()
            .justify_between()
            .gap(px(12.0))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(12.0))
                    .min_w_0()
                    .flex_1()
                    .child(icon_box)
                    .child(
                        div()
                            .min_w_0()
                            .flex_1()
                            .flex()
                            .flex_col()
                            .gap(px(2.0))
                            .child(
                                div()
                                    .text_size(px(13.0))
                                    .font_weight(gpui::FontWeight::SEMIBOLD)
                                    .text_color(theme::color(theme::TEXT_PRIMARY))
                                    .truncate()
                                    .child(profile.name.clone()),
                            )
                            .child(
                                div()
                                    .text_size(px(11.0))
                                    .text_color(theme::color(theme::TEXT_MUTED))
                                    .truncate()
                                    .child(profile.path.clone()),
                            ),
                    ),
            )
            .child(badge_row)
    }
}
