use crate::main_window::LauncherApp;
use crate::theme;
use gpui::{Context, IntoElement, div, prelude::*, px};
use vnl_domain::LaunchState;

impl LauncherApp {
    pub(crate) fn render_footer(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let can_launch = self.selected.is_some() && !self.running;
        let selected_profile = self.selected.and_then(|i| self.profiles.get(i));

        let status_text = if self.running {
            self.status.clone()
        } else if let Some(profile) = selected_profile {
            profile.path.clone()
        } else {
            LaunchState::IDLE_STATUS.to_string()
        };

        let button_label = if self.running {
            "実行中…"
        } else {
            "▶ 起動"
        };

        div()
            .px(px(12.0))
            .py(px(6.0))
            .bg(theme::color(theme::BG_SURFACE))
            .border_t_1()
            .border_color(theme::color(theme::BORDER_SUBTLE))
            .flex()
            .items_center()
            .justify_between()
            .gap(px(10.0))
            .child(
                div()
                    .min_w_0()
                    .flex_1()
                    .text_size(px(11.0))
                    .text_color(theme::color(if self.running {
                        theme::TEXT_WARNING
                    } else {
                        theme::TEXT_MUTED
                    }))
                    .truncate()
                    .child(status_text),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(10.0))
                    .flex_shrink_0()
                    .child(
                        div()
                            .text_size(px(11.0))
                            .text_color(theme::color(theme::TEXT_MUTED))
                            .child(format!(
                                "DPI {}% · {}",
                                self.dpi_percent, self.display_summary
                            )),
                    )
                    .child(
                        div()
                            .id("btn-launch")
                            .h(px(26.0))
                            .px(px(12.0))
                            .rounded(px(theme::RADIUS_SM))
                            .flex()
                            .items_center()
                            .justify_center()
                            .text_size(px(12.0))
                            .font_weight(gpui::FontWeight::SEMIBOLD)
                            .bg(theme::color(if can_launch {
                                theme::ACCENT
                            } else if self.running {
                                theme::BG_WARNING
                            } else {
                                theme::BG_BADGE
                            }))
                            .text_color(theme::color(if can_launch {
                                theme::TEXT_ON_ACCENT
                            } else if self.running {
                                theme::TEXT_WARNING
                            } else {
                                theme::TEXT_MUTED
                            }))
                            .when(can_launch, |s| {
                                s.cursor_pointer()
                                    .hover(|h| h.bg(theme::color(theme::ACCENT_HOVER)))
                            })
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.launch_selected(window, cx);
                            }))
                            .child(button_label),
                    ),
            )
    }
}
