use super::from_wide_null;
use super::launch::normalize_full_path;
use std::collections::HashSet;
use std::mem::size_of;
use std::path::Path;
use std::time::{Duration, Instant};
use windows::Win32::Foundation::{CloseHandle, HANDLE, WAIT_OBJECT_0};
use windows::Win32::System::Diagnostics::ToolHelp::{
    CreateToolhelp32Snapshot, PROCESSENTRY32W, Process32FirstW, Process32NextW, TH32CS_SNAPPROCESS,
};
use windows::Win32::System::Threading::{
    INFINITE, OpenProcess, PROCESS_NAME_FORMAT, PROCESS_QUERY_LIMITED_INFORMATION,
    PROCESS_SYNCHRONIZE, QueryFullProcessImageNameW, WaitForSingleObject,
};
use windows::core::PWSTR;

pub struct ProcessHandle(HANDLE);

// SAFETY: Windows process `HANDLE` values are kernel handles safe to send across threads.
unsafe impl Send for ProcessHandle {}

impl ProcessHandle {
    pub fn from_raw(handle: HANDLE) -> Option<Self> {
        if handle.is_invalid() || handle.0.is_null() {
            None
        } else {
            Some(Self(handle))
        }
    }

    pub fn has_exited(&self) -> bool {
        // SAFETY: `self.0` is an owned valid process handle; timeout 0 polls without blocking.
        unsafe { WaitForSingleObject(self.0, 0) == WAIT_OBJECT_0 }
    }

    pub fn wait_for_exit(&self) {
        // SAFETY: `self.0` is an owned valid process handle opened with `SYNCHRONIZE`.
        let _ = unsafe { WaitForSingleObject(self.0, INFINITE) };
    }
}

impl Drop for ProcessHandle {
    fn drop(&mut self) {
        // SAFETY: `self.0` is owned exclusively by `ProcessHandle`.
        let _ = unsafe { CloseHandle(self.0) };
    }
}

pub fn capture_pids(executable_path: &str) -> HashSet<u32> {
    find_matching_pids(executable_path).into_iter().collect()
}

pub fn wait_for_target(
    target_path: &str,
    existing_pids: &HashSet<u32>,
    launched_process: Option<ProcessHandle>,
) {
    let mut launcher_exit_time: Option<Instant> = None;

    loop {
        if let Some(pid) = find_matching_pids(target_path)
            .into_iter()
            .find(|pid| !existing_pids.contains(pid))
            && let Some(target_handle) = open_process_for_wait(pid)
        {
            target_handle.wait_for_exit();
            return;
        }

        let launcher_exited = launched_process
            .as_ref()
            .is_none_or(ProcessHandle::has_exited);
        if launcher_exited {
            let since = *launcher_exit_time.get_or_insert_with(Instant::now);
            if since.elapsed() >= Duration::from_secs(10) {
                return;
            }
        }

        std::thread::sleep(Duration::from_millis(250));
    }
}

fn open_process_for_wait(pid: u32) -> Option<ProcessHandle> {
    // SAFETY: Standard Win32 call requesting `SYNCHRONIZE` access for exit waiting.
    let handle = unsafe { OpenProcess(PROCESS_SYNCHRONIZE, false, pid) }.ok()?;
    ProcessHandle::from_raw(handle)
}

fn find_matching_pids(executable_path: &str) -> Vec<u32> {
    let expected = normalize_full_path(Path::new(executable_path))
        .to_string_lossy()
        .to_ascii_lowercase();

    // SAFETY: `TH32CS_SNAPPROCESS` with pid 0 snapshots all processes.
    let Ok(snapshot_raw) = (unsafe { CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) }) else {
        return Vec::new();
    };
    let Some(snapshot) = ProcessHandle::from_raw(snapshot_raw) else {
        return Vec::new();
    };

    let mut entry = PROCESSENTRY32W {
        dwSize: size_of::<PROCESSENTRY32W>() as u32,
        ..Default::default()
    };

    let mut matches = Vec::new();
    // SAFETY: `snapshot.0` is a valid ToolHelp handle and `entry.dwSize` is initialized.
    if unsafe { Process32FirstW(snapshot.0, &mut entry) }.is_ok() {
        loop {
            if let Some(image_path) = query_process_image_path(entry.th32ProcessID)
                && image_path.to_ascii_lowercase() == expected
            {
                matches.push(entry.th32ProcessID);
            }
            // SAFETY: `snapshot.0` and `entry` remain valid for iterating the snapshot.
            if unsafe { Process32NextW(snapshot.0, &mut entry) }.is_err() {
                break;
            }
        }
    }
    matches
}

fn query_process_image_path(pid: u32) -> Option<String> {
    if pid == 0 {
        return None;
    }
    // SAFETY: Standard Win32 call requesting limited query access to inspect image path.
    let handle = unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) }.ok()?;
    let guard = ProcessHandle::from_raw(handle)?;
    let mut buf = vec![0u16; 1024];
    let mut size = buf.len() as u32;
    // SAFETY: `buf` is a writable UTF-16 buffer of length `size`.
    unsafe {
        QueryFullProcessImageNameW(
            guard.0,
            PROCESS_NAME_FORMAT(0),
            PWSTR(buf.as_mut_ptr()),
            &mut size,
        )
    }
    .ok()?;
    Some(from_wide_null(&buf[..size as usize]))
}
