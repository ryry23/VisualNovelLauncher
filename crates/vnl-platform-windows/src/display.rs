use std::mem::size_of;
use vnl_app::{DisplayPort, RestoreGuard};
use vnl_domain::{DisplayMode, DisplayModeRequest};
use windows::Win32::Graphics::Gdi::{
    CDS_TYPE, ChangeDisplaySettingsW, DEVMODEW, DISP_CHANGE_SUCCESSFUL, DM_DISPLAYFREQUENCY,
    DM_PELSHEIGHT, DM_PELSWIDTH, ENUM_CURRENT_SETTINGS, EnumDisplaySettingsW,
};

pub struct WindowsDisplayAdapter;

struct WindowsDisplayRestoreGuard {
    original: DEVMODEW,
    restored: bool,
}

impl RestoreGuard for WindowsDisplayRestoreGuard {
    fn restore(&mut self) -> Result<(), String> {
        if self.restored {
            return Ok(());
        }
        self.restored = true;
        // SAFETY: `self.original` is the exact `DEVMODEW` previously captured via `EnumDisplaySettingsW`.
        let result = unsafe { ChangeDisplaySettingsW(Some(&self.original), CDS_TYPE(0)) };
        if result != DISP_CHANGE_SUCCESSFUL {
            return Err(format!(
                "元の表示モードへ復元できません (code {})。",
                result.0
            ));
        }
        Ok(())
    }
}

impl Drop for WindowsDisplayRestoreGuard {
    fn drop(&mut self) {
        let _ = self.restore();
    }
}

fn current_dev_mode() -> Result<DEVMODEW, String> {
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
    Ok(mode)
}

impl DisplayPort for WindowsDisplayAdapter {
    fn current(&self) -> Result<DisplayMode, String> {
        let mode = current_dev_mode()?;
        Ok(DisplayMode {
            width: mode.dmPelsWidth,
            height: mode.dmPelsHeight,
            refresh_rate: mode.dmDisplayFrequency,
        })
    }

    fn apply(&self, request: &DisplayModeRequest) -> Result<Box<dyn RestoreGuard>, String> {
        let original = current_dev_mode()?;
        let mut next = original;
        next.dmFields = Default::default();
        if let (Some(width), Some(height)) = (request.width, request.height)
            && width > 0
            && height > 0
        {
            next.dmFields |= DM_PELSWIDTH | DM_PELSHEIGHT;
            next.dmPelsWidth = width;
            next.dmPelsHeight = height;
        }
        if let Some(hz) = request.refresh_rate
            && hz > 0
        {
            next.dmFields |= DM_DISPLAYFREQUENCY;
            next.dmDisplayFrequency = hz;
        }
        // SAFETY: `next` was populated by `EnumDisplaySettingsW` and only requested fields are set.
        let result = unsafe { ChangeDisplaySettingsW(Some(&next), CDS_TYPE(0)) };
        if result != DISP_CHANGE_SUCCESSFUL {
            return Err(format!("表示モードを変更できません (code {})。", result.0));
        }
        Ok(Box::new(WindowsDisplayRestoreGuard {
            original,
            restored: false,
        }))
    }
}
