#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ScreenRect {
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
}

impl ScreenRect {
    pub fn contains(self, x: i32, y: i32) -> bool {
        x >= self.left && x <= self.right && y >= self.top && y <= self.bottom
    }

    pub fn expanded(self, pad: i32) -> Self {
        Self {
            left: self.left - pad,
            top: self.top - pad,
            right: self.right + pad,
            bottom: self.bottom + pad,
        }
    }

    pub fn center_x(self) -> i32 {
        self.left + (self.right - self.left) / 2
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TrayEvent {
    Hover {
        cursor_x: i32,
        cursor_y: i32,
        icon_rect: ScreenRect,
    },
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
