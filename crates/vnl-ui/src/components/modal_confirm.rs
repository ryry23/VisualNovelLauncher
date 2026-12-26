use crate::components::widgets::tool_button;
use crate::main_window::LauncherApp;
use crate::theme;
use gpui::{Context, IntoElement, div, prelude::*, px};

impl LauncherApp {
    pub(crate) fn render_delete_modal(
        &self,
        name: String,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        div()
            .id("delete-modal-backdrop")
            .absolute()
            .inset_0()
            .bg(theme::overlay_scrim())
            .flex()
            .items_center()
            .justify_center()
            .p(px(20.0))
            .child(
                div()
                    .w(px(380.0))
                    .rounded(px(theme::RADIUS_LG))
                    .bg(theme::color(theme::BG_CARD))
                    .border_1()
                    .border_color(theme::color(theme::BORDER_STRONG))
                    .p(px(20.0))
                    .flex()
                    .flex_col()
                    .gap(px(16.0))
                    .child(
                        div()
                            .text_size(px(14.0))
                            .font_weight(gpui::FontWeight::SEMIBOLD)
                            .text_color(theme::color(theme::TEXT_PRIMARY))
                            .child("削除の確認"),
                    )
                    .child(
                        div()
                            .text_size(px(13.0))
                            .text_color(theme::color(theme::TEXT_SECONDARY))
                            .child(format!("「{name}」を削除しますか？")),
                    )
                    .child(
                        div()
                            .flex()
                            .justify_end()
                            .gap(px(8.0))
                            .child(
                                tool_button("btn-del-cancel", "キャンセル", true, false)
                                    .on_click(cx.listener(|this, _, _, cx| this.cancel_modal(cx))),
                            )
                            .child(
                                tool_button("btn-del-ok", "削除する", true, true).on_click(
                                    cx.listener(|this, _, _, cx| this.confirm_delete(cx)),
                                ),
                            ),
                    ),
            )
    }
}
