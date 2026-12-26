use crate::theme;
use gpui::{IntoElement, RenderImage, SharedString, div, img, prelude::*, px};
use std::sync::Arc;
use vnl_app::AppServices;
use vnl_domain::{AppProfile, RawIcon};

pub fn to_render_image(raw: RawIcon) -> Option<Arc<RenderImage>> {
    let rgba = image::RgbaImage::from_raw(raw.width, raw.height, raw.pixels)?;
    Some(Arc::new(RenderImage::new(vec![image::Frame::new(rgba)])))
}

pub fn load_render_icons_for_profiles(
    services: &AppServices,
    profiles: &[AppProfile],
) -> Vec<Option<Arc<RenderImage>>> {
    services
        .load_raw_icons_for_profiles(profiles)
        .into_iter()
        .map(|raw| raw.and_then(to_render_image))
        .collect()
}

pub fn build_profile_badges(profile: &AppProfile, dpi_percent: u32) -> Vec<(String, bool)> {
    let mut badges = Vec::new();
    if profile.change_resolution {
        badges.push((format!("{}×{}", profile.width, profile.height), true));
    }
    if profile.change_refresh_rate {
        badges.push((format!("{} Hz", profile.refresh_rate), true));
    }
    if !profile.change_resolution && !profile.change_refresh_rate {
        badges.push((profile.display_mode_summary(), false));
    }
    if profile.ignore_dpi_scaling {
        badges.push(("DPI 無視".to_string(), true));
    } else {
        badges.push((profile.dpi_summary(dpi_percent), false));
    }
    badges
}

pub fn profile_icon_box(
    icon: Option<&Arc<RenderImage>>,
    initial_char: &str,
    box_size: f32,
    img_size: f32,
    font_size: f32,
) -> impl IntoElement {
    let radius = if box_size >= 50.0 {
        theme::RADIUS_LG
    } else {
        theme::RADIUS_MD
    };
    div()
        .w(px(box_size))
        .h(px(box_size))
        .rounded(px(radius))
        .bg(theme::color(theme::BG_BADGE))
        .border_1()
        .border_color(theme::color(theme::BORDER_SUBTLE))
        .flex()
        .items_center()
        .justify_center()
        .flex_shrink_0()
        .overflow_hidden()
        .child(match icon {
            Some(render_img) => img(Arc::clone(render_img))
                .w(px(img_size))
                .h(px(img_size))
                .into_any_element(),
            None => div()
                .text_size(px(font_size))
                .font_weight(gpui::FontWeight::BOLD)
                .text_color(theme::color(theme::ACCENT))
                .child(initial_char.to_string())
                .into_any_element(),
        })
}

pub fn badge_pill(label: String, highlight: bool) -> impl IntoElement {
    div()
        .px(px(8.0))
        .py(px(2.0))
        .rounded(px(99.0))
        .bg(theme::color(if highlight {
            theme::ACCENT_SUBTLE
        } else {
            theme::BG_BADGE
        }))
        .text_size(px(11.0))
        .text_color(theme::color(if highlight {
            theme::TEXT_PRIMARY
        } else {
            theme::TEXT_SECONDARY
        }))
        .child(label)
}

pub fn field_label(text: &'static str) -> impl IntoElement {
    div()
        .text_size(px(12.0))
        .text_color(theme::color(theme::TEXT_SECONDARY))
        .child(text)
}

pub fn tool_button(
    id: &'static str,
    label: &'static str,
    enabled: bool,
    danger: bool,
) -> gpui::Stateful<gpui::Div> {
    div()
        .id(id)
        .h(px(30.0))
        .px(px(10.0))
        .rounded(px(theme::RADIUS_SM))
        .bg(theme::color(theme::BG_BADGE))
        .border_1()
        .border_color(theme::color(theme::BORDER_SUBTLE))
        .flex()
        .items_center()
        .justify_center()
        .text_size(px(12.0))
        .text_color(theme::color(if !enabled {
            theme::TEXT_MUTED
        } else if danger {
            theme::TEXT_DANGER
        } else {
            theme::TEXT_PRIMARY
        }))
        .when(enabled, |s| {
            s.cursor_pointer().hover(move |h| {
                h.bg(theme::color(if danger {
                    theme::BG_DANGER_HOVER
                } else {
                    theme::BG_HOVER
                }))
            })
        })
        .child(label)
}

pub fn checkbox_row(
    id: &'static str,
    label: &'static str,
    checked: bool,
) -> gpui::Stateful<gpui::Div> {
    div()
        .id(id)
        .flex()
        .items_center()
        .gap(px(8.0))
        .cursor_pointer()
        .child(
            div()
                .w(px(16.0))
                .h(px(16.0))
                .rounded(px(4.0))
                .border_1()
                .border_color(theme::color(if checked {
                    theme::ACCENT
                } else {
                    theme::BORDER_STRONG
                }))
                .bg(theme::color(if checked {
                    theme::ACCENT
                } else {
                    theme::BG_INPUT
                }))
                .flex()
                .items_center()
                .justify_center()
                .text_size(px(11.0))
                .text_color(theme::color(theme::TEXT_ON_ACCENT))
                .child(if checked { "✓" } else { "" }),
        )
        .child(
            div()
                .text_size(px(12.0))
                .text_color(theme::color(theme::TEXT_PRIMARY))
                .child(label),
        )
}

pub fn segment_button(id: &'static str, label: &str, active: bool) -> gpui::Stateful<gpui::Div> {
    let label: SharedString = label.to_string().into();
    div()
        .id(id)
        .h(px(28.0))
        .px(px(10.0))
        .rounded(px(theme::RADIUS_SM))
        .border_1()
        .border_color(theme::color(if active {
            theme::ACCENT
        } else {
            theme::BORDER_SUBTLE
        }))
        .bg(theme::color(if active {
            theme::ACCENT_SUBTLE
        } else {
            theme::BG_INPUT
        }))
        .flex()
        .items_center()
        .justify_center()
        .text_size(px(12.0))
        .text_color(theme::color(if active {
            theme::TEXT_PRIMARY
        } else {
            theme::TEXT_MUTED
        }))
        .cursor_pointer()
        .child(label)
}
