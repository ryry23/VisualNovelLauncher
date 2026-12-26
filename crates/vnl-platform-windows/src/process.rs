use super::target_resolver::normalize_full_path;
use super::{from_wide_null, to_wide_null};
use std::collections::HashSet;
use std::mem::size_of;
use std::path::Path;
use vnl_app::{LaunchedProcess, ProcessPort};
use vnl_domain::LaunchTarget;
use windows::Win32::Foundation::{CloseHandle, HANDLE, WAIT_OBJECT_0};
use windows::Win32::System::Diagnostics::ToolHelp::{
    CreateToolhelp32Snapshot, PROCESSENTRY32W, Process32FirstW, Process32NextW, TH32CS_SNAPPROCESS,
};
use windows::Win32::System::Threading::{
    INFINITE, OpenProcess, PROCESS_NAME_FORMAT, PROCESS_QUERY_LIMITED_INFORMATION,
    PROCESS_SYNCHRONIZE, QueryFullProcessImageNameW, WaitForSingleObject,
};
use windows::Win32::UI::Shell::{SEE_MASK_NOCLOSEPROCESS, SHELLEXECUTEINFOW, ShellExecuteExW};
use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;
use windows::core::{PCWSTR, PWSTR};

pub struct WindowsProcessAdapter;

pub(crate) struct ProcessHandle(HANDLE);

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

    pub fn wait_for_exit(&self) {
        // SAFETY: `self.0` is an owned valid process handle opened with `SYNCHRONIZE`.
        let _ = unsafe { WaitForSingleObject(self.0, INFINITE) };
    }
}

impl LaunchedProcess for ProcessHandle {
    fn has_exited(&self) -> bool {
        // SAFETY: `self.0` is an owned valid process handle; timeout 0 polls without blocking.
        unsafe { WaitForSingleObject(self.0, 0) == WAIT_OBJECT_0 }
    }
}

impl Drop for ProcessHandle {
    fn drop(&mut self) {
        // SAFETY: `self.0` is owned exclusively by `ProcessHandle`.
        let _ = unsafe { CloseHandle(self.0) };
    }
}

impl ProcessPort for WindowsProcessAdapter {
    fn capture_pids(&self, executable_path: &str) -> HashSet<u32> {
        find_matching_pids(executable_path).into_iter().collect()
    }

    fn launch(&self, target: &LaunchTarget) -> Result<Option<Box<dyn LaunchedProcess>>, String> {
        let handle = launch_shell_execute(target)?;
        Ok(handle.map(|h| Box::new(h) as Box<dyn LaunchedProcess>))
    }

    fn find_new_pid(&self, executable_path: &str, existing_pids: &HashSet<u32>) -> Option<u32> {
        find_matching_pids(executable_path)
            .into_iter()
            .find(|pid| !existing_pids.contains(pid))
    }

    fn wait_for_pid_exit(&self, pid: u32) {
        if let Some(target_handle) = open_process_for_wait(pid) {
            target_handle.wait_for_exit();
        }
    }
}

fn launch_shell_execute(target: &LaunchTarget) -> Result<Option<ProcessHandle>, String> {
    let file = to_wide_null(&target.launch_path);
    let params = to_wide_null(&target.arguments);
    let dir = to_wide_null(&target.working_directory);
    let verb = to_wide_null("open");

    let mut exec_info = SHELLEXECUTEINFOW {
        cbSize: size_of::<SHELLEXECUTEINFOW>() as u32,
        fMask: SEE_MASK_NOCLOSEPROCESS,
        lpVerb: PCWSTR(verb.as_ptr()),
        lpFile: PCWSTR(file.as_ptr()),
        lpParameters: if target.arguments.is_empty() {
            PCWSTR::null()
        } else {
            PCWSTR(params.as_ptr())
        },
        lpDirectory: if target.working_directory.is_empty() {
            PCWSTR::null()
        } else {
            PCWSTR(dir.as_ptr())
        },
        nShow: SW_SHOWNORMAL.0,
        ..Default::default()
    };

    // SAFETY: All wide string buffers live across the `ShellExecuteExW` call and `cbSize` is set.
    unsafe { ShellExecuteExW(&mut exec_info) }
        .map_err(|err| format!("プロセスを開始できませんでした: {err}"))?;

    Ok(ProcessHandle::from_raw(exec_info.hProcess))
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
