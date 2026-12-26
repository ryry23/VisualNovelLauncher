pub mod clock;
pub mod cmdline;
pub mod display;
pub mod dpi;
pub mod icon;
pub mod process;
pub mod shortcut;
pub mod single_instance;
pub mod target_resolver;
pub mod tray;

use std::ffi::OsStr;
use std::os::windows::ffi::OsStrExt;
use std::path::{Path, PathBuf};
use vnl_app::PlatformCapabilities;

pub use clock::WindowsClockAdapter;
pub use display::WindowsDisplayAdapter;
pub use dpi::WindowsDpiAdapter;
pub use icon::WindowsIconAdapter;
pub use process::WindowsProcessAdapter;
pub use single_instance::{
    SingleInstanceGuard, notify_existing_instance, try_acquire_single_instance,
};
pub use target_resolver::WindowsTargetResolverAdapter;
pub use tray::WindowsTrayAdapter;

pub fn windows_capabilities() -> PlatformCapabilities {
    let default_storage_dir = std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(Path::to_path_buf))
        .unwrap_or_else(|| PathBuf::from("."));
    PlatformCapabilities {
        supports_dpi_override: true,
        supported_extensions: vec!["exe".to_string(), "lnk".to_string()],
        default_storage_dir,
    }
}

pub(crate) fn to_wide_null(value: impl AsRef<OsStr>) -> Vec<u16> {
    value
        .as_ref()
        .encode_wide()
        .chain(std::iter::once(0))
        .collect()
}

pub(crate) fn from_wide_null(slice: &[u16]) -> String {
    let len = slice.iter().position(|&c| c == 0).unwrap_or(slice.len());
    String::from_utf16_lossy(&slice[..len])
}
