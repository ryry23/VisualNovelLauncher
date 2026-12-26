use crate::to_wide_null;
use crate::tray::{TRAY_WINDOW_CLASS, TRAY_WINDOW_NAME, WM_TRAY_SHOW_LAUNCHER};
use std::thread;
use std::time::Duration;
use windows::Win32::Foundation::{
    CloseHandle, ERROR_ALREADY_EXISTS, GetLastError, HANDLE, LPARAM, WPARAM,
};
use windows::Win32::System::Threading::CreateMutexW;
use windows::Win32::UI::WindowsAndMessaging::{FindWindowW, PostMessageW};
use windows::core::PCWSTR;

const SINGLE_INSTANCE_MUTEX_NAME: &str = "Local\\VisualNovelLauncher.SingleInstance";
const NOTIFY_MAX_ATTEMPTS: usize = 10;
const NOTIFY_RETRY_INTERVAL: Duration = Duration::from_millis(50);

/// Holds the named mutex used to ensure only one launcher instance runs per user session.
pub struct SingleInstanceGuard(HANDLE);

impl Drop for SingleInstanceGuard {
    fn drop(&mut self) {
        if !self.0.is_invalid() {
            // SAFETY: `self.0` is an owned mutex handle returned by `CreateMutexW`.
            unsafe {
                let _ = CloseHandle(self.0);
            }
        }
    }
}

/// Attempts to acquire the session-local single-instance mutex.
///
/// Returns `Some(guard)` for the primary instance, or `None` when another instance
/// is already running.
pub fn try_acquire_single_instance() -> Option<SingleInstanceGuard> {
    try_acquire_named_mutex(SINGLE_INSTANCE_MUTEX_NAME).unwrap_or_default()
}

fn try_acquire_named_mutex(name: &str) -> Result<Option<SingleInstanceGuard>, String> {
    let wide_name = to_wide_null(name);
    // SAFETY: `wide_name` is a valid null-terminated UTF-16 string.
    let handle = unsafe { CreateMutexW(None, false, PCWSTR(wide_name.as_ptr())) }
        .map_err(|err| format!("多重起動防止用 Mutex を作成できませんでした: {err}"))?;

    // SAFETY: Called immediately after `CreateMutexW` on the same thread to inspect its status.
    let already_exists = unsafe { GetLastError() } == ERROR_ALREADY_EXISTS;
    if already_exists {
        // SAFETY: `handle` is owned by this call and will not be kept.
        unsafe {
            let _ = CloseHandle(handle);
        }
        return Ok(None);
    }

    Ok(Some(SingleInstanceGuard(handle)))
}

/// Signals the running launcher instance to open and focus its main window.
///
/// Retries briefly in case the primary instance acquired the mutex but has not finished
/// creating its hidden tray message window yet.
pub fn notify_existing_instance() {
    let class_name = to_wide_null(TRAY_WINDOW_CLASS);
    let window_name = to_wide_null(TRAY_WINDOW_NAME);

    for attempt in 0..NOTIFY_MAX_ATTEMPTS {
        let class_ptr = PCWSTR(class_name.as_ptr());
        let window_ptr = PCWSTR(window_name.as_ptr());
        // SAFETY: Both pointers reference valid null-terminated UTF-16 buffers.
        let found = unsafe { FindWindowW(class_ptr, window_ptr) };
        if let Ok(hwnd) = found {
            // SAFETY: Sends a custom `WM_APP` message asynchronously to the existing tray window.
            let posted =
                unsafe { PostMessageW(Some(hwnd), WM_TRAY_SHOW_LAUNCHER, WPARAM(0), LPARAM(0)) };
            if posted.is_ok() {
                return;
            }
        }
        if attempt + 1 < NOTIFY_MAX_ATTEMPTS {
            thread::sleep(NOTIFY_RETRY_INTERVAL);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn unique_mutex_name(label: &str) -> String {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        let pid = std::process::id();
        format!("Local\\VisualNovelLauncher.Test.{label}.{pid}.{nanos}")
    }

    #[test]
    fn named_mutex_rejects_second_holder_until_dropped() {
        let name = unique_mutex_name("single_instance");

        let first = try_acquire_named_mutex(&name).expect("first mutex call should succeed");
        assert!(first.is_some(), "first holder should acquire the mutex");

        let second = try_acquire_named_mutex(&name).expect("second mutex call should succeed");
        assert!(second.is_none(), "second holder should be rejected");

        drop(first);

        let third = try_acquire_named_mutex(&name).expect("third mutex call should succeed");
        assert!(third.is_some(), "mutex should be acquirable after drop");
    }
}
