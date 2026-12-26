use crate::components::widgets::{checkbox_row, field_label, segment_button, tool_button};
use crate::main_window::{LauncherApp, ModalState};
use crate::runtime::AppRuntime;
use crate::text_input::TextInput;
use crate::theme;
use gpui::{Context, Entity, IntoElement, RenderImage, div, img, prelude::*, px};
use std::sync::Arc;

pub(crate) struct ProfileEditor {
    pub(crate) editing_index: Option<usize>,
    pub(crate) name: Entity<TextInput>,
    pub(crate) path: Entity<TextInput>,
    pub(crate) arguments: Entity<TextInput>,
    pub(crate) change_resolution: bool,
    pub(crate) width: Entity<TextInput>,
    pub(crate) height: Entity<TextInput>,
    pub(crate) change_refresh_rate: bool,
    pub(crate) refresh_rate: Entity<TextInput>,
    pub(crate) ignore_dpi_scaling: bool,
    pub(crate) restore_delay_ms: Entity<TextInput>,
    pub(crate) icon_preview: Option<Arc<RenderImage>>,
    pub(crate) last_preview_path: String,
    pub(crate) error_message: Option<String>,
}

impl LauncherApp {
    pub(crate) fn render_edit_modal(
        &self,
        editor: &ProfileEditor,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let title = if editor.editing_index.is_some() {
            "設定を編集"
        } else {
            "タイトルを追加"
        };
        let icon_el = div()
            .w(px(40.0))
            .h(px(40.0))
            .rounded(px(theme::RADIUS_MD))
            .bg(theme::color(theme::BG_BADGE))
            .border_1()
            .border_color(theme::color(theme::BORDER_SUBTLE))
            .flex()
            .items_center()
            .justify_center()
            .flex_shrink_0()
            .child(match &editor.icon_preview {
                Some(image) => img(Arc::clone(image))
                    .w(px(30.0))
                    .h(px(30.0))
                    .into_any_element(),
                None => div()
                    .text_size(px(14.0))
                    .text_color(theme::color(theme::TEXT_MUTED))
                    .child("VN")
                    .into_any_element(),
            });

        div()
            .id("edit-modal-backdrop")
            .absolute()
            .inset_0()
            .bg(theme::overlay_scrim())
            .flex()
            .items_center()
            .justify_center()
            .p(px(16.0))
            .child(
                div()
                    .w(px(540.0))
                    .max_h(px(520.0))
                    .rounded(px(theme::RADIUS_LG))
                    .bg(theme::color(theme::BG_CARD))
                    .border_1()
                    .border_color(theme::color(theme::BORDER_STRONG))
                    .flex()
                    .flex_col()
                    .overflow_hidden()
                    .child(
                        div()
                            .px(px(18.0))
                            .py(px(12.0))
                            .bg(theme::color(theme::BG_SURFACE))
                            .border_b_1()
                            .border_color(theme::color(theme::BORDER_SUBTLE))
                            .flex()
                            .items_center()
                            .justify_between()
                            .child(
                                div()
                                    .text_size(px(14.0))
                                    .font_weight(gpui::FontWeight::SEMIBOLD)
                                    .text_color(theme::color(theme::TEXT_PRIMARY))
                                    .child(title),
                            )
                            .child(
                                div()
                                    .id("btn-modal-close")
                                    .px(px(8.0))
                                    .py(px(2.0))
                                    .rounded(px(theme::RADIUS_SM))
                                    .text_size(px(13.0))
                                    .text_color(theme::color(theme::TEXT_MUTED))
                                    .cursor_pointer()
                                    .hover(|h| h.bg(theme::color(theme::BG_HOVER)))
                                    .on_click(cx.listener(|this, _, _, cx| this.cancel_modal(cx)))
                                    .child("✕"),
                            ),
                    )
                    .child(self.render_edit_modal_body(editor, icon_el, cx))
                    .child(
                        div()
                            .px(px(18.0))
                            .py(px(12.0))
                            .bg(theme::color(theme::BG_SURFACE))
                            .border_t_1()
                            .border_color(theme::color(theme::BORDER_SUBTLE))
                            .flex()
                            .items_center()
                            .justify_between()
                            .gap(px(10.0))
                            .child(
                                div()
                                    .text_size(px(12.0))
                                    .text_color(theme::color(theme::TEXT_DANGER))
                                    .child(editor.error_message.clone().unwrap_or_default()),
                            )
                            .child(
                                div()
                                    .flex()
                                    .gap(px(8.0))
                                    .child(
                                        tool_button("btn-edit-cancel", "キャンセル", true, false)
                                            .on_click(
                                                cx.listener(|this, _, _, cx| this.cancel_modal(cx)),
                                            ),
                                    )
                                    .child(
                                        div()
                                            .id("btn-edit-save")
                                            .h(px(30.0))
                                            .px(px(16.0))
                                            .rounded(px(theme::RADIUS_SM))
                                            .bg(theme::color(theme::ACCENT))
                                            .text_color(theme::color(theme::TEXT_ON_ACCENT))
                                            .text_size(px(12.0))
                                            .font_weight(gpui::FontWeight::MEDIUM)
                                            .flex()
                                            .items_center()
                                            .justify_center()
                                            .cursor_pointer()
                                            .hover(|h| h.bg(theme::color(theme::ACCENT_HOVER)))
                                            .on_click(
                                                cx.listener(|this, _, _, cx| this.save_editor(cx)),
                                            )
                                            .child("保存"),
                                    ),
                            ),
                    ),
            )
    }

    fn render_edit_modal_body(
        &self,
        editor: &ProfileEditor,
        icon_el: impl IntoElement,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let change_res = editor.change_resolution;
        let change_hz = editor.change_refresh_rate;
        let ignore_dpi = editor.ignore_dpi_scaling;
        let supports_dpi_override = cx
            .global::<AppRuntime>()
            .services
            .capabilities
            .supports_dpi_override;

        let mut display_dpi_card = div()
            .p(px(12.0))
            .rounded(px(theme::RADIUS_MD))
            .bg(theme::color(theme::BG_SURFACE))
            .border_1()
            .border_color(theme::color(theme::BORDER_SUBTLE))
            .flex()
            .flex_col()
            .gap(px(10.0))
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap(px(10.0))
                    .child(
                        checkbox_row("chk-res", "解像度を変更する", change_res).on_click(
                            cx.listener(|this, _, _, cx| {
                                if let ModalState::Edit(ed) = &mut this.modal {
                                    ed.change_resolution = !ed.change_resolution;
                                    let dis = !ed.change_resolution;
                                    ed.width.update(cx, |i, cx| i.set_disabled(dis, cx));
                                    ed.height.update(cx, |i, cx| i.set_disabled(dis, cx));
                                    cx.notify();
                                }
                            }),
                        ),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(6.0))
                            .child(div().w(px(84.0)).child(editor.width.clone()))
                            .child(
                                div()
                                    .text_size(px(12.0))
                                    .text_color(theme::color(theme::TEXT_MUTED))
                                    .child("×"),
                            )
                            .child(div().w(px(84.0)).child(editor.height.clone())),
                    ),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap(px(10.0))
                    .child(
                        checkbox_row("chk-hz", "リフレッシュレートを変更する", change_hz).on_click(
                            cx.listener(|this, _, _, cx| {
                                if let ModalState::Edit(ed) = &mut this.modal {
                                    ed.change_refresh_rate = !ed.change_refresh_rate;
                                    let dis = !ed.change_refresh_rate;
                                    ed.refresh_rate.update(cx, |i, cx| i.set_disabled(dis, cx));
                                    cx.notify();
                                }
                            }),
                        ),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(6.0))
                            .child(div().w(px(84.0)).child(editor.refresh_rate.clone()))
                            .child(
                                div()
                                    .text_size(px(12.0))
                                    .text_color(theme::color(theme::TEXT_MUTED))
                                    .child("Hz"),
                            ),
                    ),
            );

        if supports_dpi_override {
            display_dpi_card = display_dpi_card.child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap(px(10.0))
                    .child(field_label("DPI スケーリング"))
                    .child(
                        div()
                            .flex()
                            .gap(px(6.0))
                            .child(
                                segment_button(
                                    "dpi-system",
                                    &format!("システム ({}%)", self.dpi_percent),
                                    !ignore_dpi,
                                )
                                .on_click(cx.listener(
                                    |this, _, _, cx| {
                                        if let ModalState::Edit(ed) = &mut this.modal {
                                            ed.ignore_dpi_scaling = false;
                                            cx.notify();
                                        }
                                    },
                                )),
                            )
                            .child(
                                segment_button("dpi-ignore", "無視 (100%)", ignore_dpi).on_click(
                                    cx.listener(|this, _, _, cx| {
                                        if let ModalState::Edit(ed) = &mut this.modal {
                                            ed.ignore_dpi_scaling = true;
                                            cx.notify();
                                        }
                                    }),
                                ),
                            ),
                    ),
            );
        }

        display_dpi_card = display_dpi_card.child(
            div()
                .pt(px(6.0))
                .border_t_1()
                .border_color(theme::color(theme::BORDER_SUBTLE))
                .flex()
                .items_center()
                .justify_between()
                .child(field_label("復元待機時間"))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(6.0))
                        .child(div().w(px(84.0)).child(editor.restore_delay_ms.clone()))
                        .child(
                            div()
                                .text_size(px(12.0))
                                .text_color(theme::color(theme::TEXT_MUTED))
                                .child("ms"),
                        ),
                ),
        );

        div()
            .id("edit-modal-body")
            .flex_1()
            .overflow_y_scroll()
            .p(px(18.0))
            .flex()
            .flex_col()
            .gap(px(12.0))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(12.0))
                    .child(icon_el)
                    .child(
                        div()
                            .flex_1()
                            .flex()
                            .flex_col()
                            .gap(px(4.0))
                            .child(field_label("名前"))
                            .child(editor.name.clone()),
                    ),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(4.0))
                    .child(field_label("登録ファイル (.exe / .lnk)"))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(8.0))
                            .child(div().flex_1().child(editor.path.clone()))
                            .child(tool_button("btn-browse", "参照…", true, false).on_click(
                                cx.listener(|this, _, _, cx| this.browse_executable(cx)),
                            )),
                    ),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(4.0))
                    .child(field_label("起動引数"))
                    .child(editor.arguments.clone()),
            )
            .child(display_dpi_card)
    }
}
