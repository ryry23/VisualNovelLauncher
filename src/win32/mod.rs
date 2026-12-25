pub mod cmdline;
pub mod display;
pub mod dpi;
pub mod icon;
pub mod launch;
pub mod process;
pub mod shortcut;

use std::ffi::OsStr;
use std::os::windows::ffi::OsStrExt;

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
