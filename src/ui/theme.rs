use gpui::{Hsla, Rgba, rgb};

pub const BG_BASE: u32 = 0x181b20;
pub const BG_SURFACE: u32 = 0x14171c;
pub const BG_CARD: u32 = 0x1c2026;
pub const BG_HOVER: u32 = 0x222730;
pub const BG_ACTIVE: u32 = 0x282e37;
pub const BG_INPUT: u32 = 0x111418;
pub const BG_BADGE: u32 = 0x252b35;
pub const BG_DANGER_HOVER: u32 = 0x5c2323;
pub const BG_WARNING: u32 = 0x3b2f17;

pub const BORDER_SUBTLE: u32 = 0x252b34;
pub const BORDER_STRONG: u32 = 0x38414f;
pub const BORDER_FOCUS: u32 = 0x5c9cf5;

pub const ACCENT: u32 = 0x4f8ef7;
pub const ACCENT_HOVER: u32 = 0x629cf9;
pub const ACCENT_SUBTLE: u32 = 0x1f2d45;

pub const TEXT_PRIMARY: u32 = 0xe6e9ef;
pub const TEXT_SECONDARY: u32 = 0xb4bcc8;
pub const TEXT_MUTED: u32 = 0x7e8796;
pub const TEXT_ON_ACCENT: u32 = 0xffffff;
pub const TEXT_DANGER: u32 = 0xf27979;
pub const TEXT_WARNING: u32 = 0xf0c265;

pub const RADIUS_SM: f32 = 6.0;
pub const RADIUS_MD: f32 = 8.0;
pub const RADIUS_LG: f32 = 12.0;

pub fn color(hex: u32) -> Rgba {
    rgb(hex)
}

pub fn overlay_scrim() -> Hsla {
    Hsla {
        h: 0.0,
        s: 0.0,
        l: 0.0,
        a: 0.58,
    }
}
