use crate::profile::AppProfile;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DisplayMode {
    pub width: u32,
    pub height: u32,
    pub refresh_rate: u32,
}

impl DisplayMode {
    pub fn summary(&self) -> String {
        format!("{}×{} @ {}Hz", self.width, self.height, self.refresh_rate)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct DisplayModeRequest {
    pub width: Option<u32>,
    pub height: Option<u32>,
    pub refresh_rate: Option<u32>,
}

impl DisplayModeRequest {
    pub fn from_profile(profile: &AppProfile) -> Self {
        let (width, height) =
            if profile.change_resolution && profile.width > 0 && profile.height > 0 {
                (Some(profile.width as u32), Some(profile.height as u32))
            } else {
                (None, None)
            };
        let refresh_rate = if profile.change_refresh_rate && profile.refresh_rate > 0 {
            Some(profile.refresh_rate as u32)
        } else {
            None
        };
        Self {
            width,
            height,
            refresh_rate,
        }
    }

    pub fn is_empty(&self) -> bool {
        self.width.is_none() && self.height.is_none() && self.refresh_rate.is_none()
    }
}
