use std::mem::size_of;
use windows::Win32::Graphics::Gdi::{
    CDS_TYPE, ChangeDisplaySettingsW, DEVMODEW, DISP_CHANGE_SUCCESSFUL, DM_DISPLAYFREQUENCY,
    DM_PELSHEIGHT, DM_PELSWIDTH, ENUM_CURRENT_SETTINGS, EnumDisplaySettingsW,
};

#[derive(Clone, Copy)]
pub struct DisplayMode {
    dev_mode: DEVMODEW,
}

impl DisplayMode {
    pub fn current() -> Result<Self, String> {
        let mut mode = DEVMODEW {
            dmSize: size_of::<DEVMODEW>() as u16,
            ..Default::default()
        };
        // SAFETY: `mode` is initialized with `dmSize` set to `size_of::<DEVMODEW>()`,
        // and `None` requests the primary display's current settings.
        let ok = unsafe { EnumDisplaySettingsW(None, ENUM_CURRENT_SETTINGS, &mut mode) }.as_bool();
        if !ok {
            return Err("現在の表示モードを取得できません。".to_string());
        }
        Ok(Self { dev_mode: mode })
    }

    pub fn summary(&self) -> String {
        format!(
            "{}×{} @ {}Hz",
            self.dev_mode.dmPelsWidth, self.dev_mode.dmPelsHeight, self.dev_mode.dmDisplayFrequency
        )
    }

    pub fn change_to(width: i32, height: i32, hz: i32) -> Result<(), String> {
        let mut mode = Self::current()?.dev_mode;
        mode.dmFields = Default::default();
        if width > 0 && height > 0 {
            mode.dmFields |= DM_PELSWIDTH | DM_PELSHEIGHT;
            mode.dmPelsWidth = width as u32;
            mode.dmPelsHeight = height as u32;
        }
        if hz > 0 {
            mode.dmFields |= DM_DISPLAYFREQUENCY;
            mode.dmDisplayFrequency = hz as u32;
        }
        // SAFETY: `mode` was populated by `EnumDisplaySettingsW` and only requested fields are set.
        let result = unsafe { ChangeDisplaySettingsW(Some(&mode), CDS_TYPE(0)) };
        if result != DISP_CHANGE_SUCCESSFUL {
            return Err(format!("表示モードを変更できません (code {})。", result.0));
        }
        Ok(())
    }

    pub fn restore(&self) -> Result<(), String> {
        // SAFETY: `self.dev_mode` is the exact `DEVMODEW` previously captured via `EnumDisplaySettingsW`.
        let result = unsafe { ChangeDisplaySettingsW(Some(&self.dev_mode), CDS_TYPE(0)) };
        if result != DISP_CHANGE_SUCCESSFUL {
            return Err(format!("元の表示モードへ戻せません (code {})。", result.0));
        }
        Ok(())
    }
}
