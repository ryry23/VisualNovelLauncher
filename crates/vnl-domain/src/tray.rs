#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ScreenRect {
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
}

impl ScreenRect {
    pub fn center_x(self) -> i32 {
        self.left + (self.right - self.left) / 2
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TrayEvent {
    LeftClick {
        cursor_x: i32,
        cursor_y: i32,
        icon_rect: ScreenRect,
    },
    OpenLauncher,
    Quit,
}

#[derive(Debug, Clone, Copy)]
pub struct TrayWorkArea {
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
    pub dpi_scale: f32,
}
