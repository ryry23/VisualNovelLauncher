use super::{from_wide_null, to_wide_null};
use std::path::Path;
use windows::Win32::System::Com::{
    CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED, CoCreateInstance, CoInitializeEx,
    CoUninitialize, IPersistFile, STGM_READ,
};
use windows::Win32::UI::Shell::{IShellLinkW, SLGP_RAWPATH, ShellLink};
use windows::core::{Interface, PCWSTR};

pub struct ShortcutInfo {
    pub target_path: String,
    pub arguments: String,
    pub working_directory: String,
}

struct ComGuard(bool);

impl Drop for ComGuard {
    fn drop(&mut self) {
        if self.0 {
            // SAFETY: Balances a successful `CoInitializeEx` on this thread.
            unsafe { CoUninitialize() };
        }
    }
}

impl ShortcutInfo {
    pub fn read(path: &Path) -> Result<Self, String> {
        // SAFETY: Standard per-thread COM initialization for reading shell links.
        let init = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) };
        let _com = ComGuard(init.is_ok());

        // SAFETY: `ShellLink` is a standard Windows COM class supporting `IShellLinkW`.
        let link: IShellLinkW = unsafe { CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER) }
            .map_err(|err| format!("ショートカットを解析できません: {err}"))?;
        let persist: IPersistFile = link
            .cast()
            .map_err(|err| format!("IPersistFile を取得できません: {err}"))?;

        let wide_path = to_wide_null(path);
        // SAFETY: `wide_path` is a NUL-terminated UTF-16 path.
        unsafe { persist.Load(PCWSTR(wide_path.as_ptr()), STGM_READ) }
            .map_err(|err| format!("ショートカットを読み込めません: {err}"))?;

        let mut target_buf = vec![0u16; 1024];
        // SAFETY: `target_buf` is a writable UTF-16 buffer of its exact length.
        unsafe { link.GetPath(&mut target_buf, std::ptr::null_mut(), SLGP_RAWPATH.0 as u32) }
            .map_err(|err| format!("リンク先パスを取得できません: {err}"))?;
        let target_path = from_wide_null(&target_buf);
        if target_path.is_empty() || !Path::new(&target_path).exists() {
            return Err("ショートカットのリンク先が見つかりません。".to_string());
        }

        let mut args_buf = vec![0u16; 4096];
        // SAFETY: `args_buf` is a writable UTF-16 buffer.
        let arguments = if unsafe { link.GetArguments(&mut args_buf) }.is_ok() {
            from_wide_null(&args_buf)
        } else {
            String::new()
        };

        let mut dir_buf = vec![0u16; 1024];
        // SAFETY: `dir_buf` is a writable UTF-16 buffer.
        let working_directory = if unsafe { link.GetWorkingDirectory(&mut dir_buf) }.is_ok() {
            from_wide_null(&dir_buf)
        } else {
            String::new()
        };

        Ok(Self {
            target_path,
            arguments,
            working_directory,
        })
    }
}
