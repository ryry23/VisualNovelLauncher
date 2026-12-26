use super::cmdline::parse_arguments;
use super::process::ProcessHandle;
use super::shortcut::ShortcutInfo;
use super::to_wide_null;
use std::mem::size_of;
use std::path::{Path, PathBuf};
use windows::Win32::UI::Shell::{SEE_MASK_NOCLOSEPROCESS, SHELLEXECUTEINFOW, ShellExecuteExW};
use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;
use windows::core::PCWSTR;

#[derive(Debug, Clone)]
pub struct LaunchInfo {
    pub launch_path: String,
    pub target_path: String,
    pub arguments: String,
    pub working_directory: String,
    pub icon_path: String,
}

impl LaunchInfo {
    pub fn resolve(path: &str, additional_arguments: &str) -> Self {
        let full_path = normalize_full_path(Path::new(path));
        let full_str = full_path.to_string_lossy().into_owned();
        let default_dir = full_path
            .parent()
            .map(|p| p.to_string_lossy().into_owned())
            .unwrap_or_else(|| ".".to_string());

        let is_lnk = full_path
            .extension()
            .and_then(|e| e.to_str())
            .is_some_and(|ext| ext.eq_ignore_ascii_case("lnk"));

        if !is_lnk {
            return Self {
                launch_path: full_str.clone(),
                target_path: full_str.clone(),
                arguments: additional_arguments.to_string(),
                working_directory: default_dir,
                icon_path: full_str,
            };
        }

        if let Ok(shortcut) = ShortcutInfo::read(&full_path) {
            let working_directory = if !shortcut.working_directory.is_empty()
                && Path::new(&shortcut.working_directory).is_dir()
            {
                shortcut.working_directory.clone()
            } else {
                Path::new(&shortcut.target_path)
                    .parent()
                    .map(|p| p.to_string_lossy().into_owned())
                    .unwrap_or(default_dir)
            };

            let target_path =
                find_executable_argument(&shortcut.arguments, Path::new(&working_directory))
                    .unwrap_or_else(|| shortcut.target_path.clone());
            let icon_path = if Path::new(&target_path).exists() {
                target_path.clone()
            } else {
                shortcut.target_path.clone()
            };

            return Self {
                launch_path: shortcut.target_path,
                target_path,
                arguments: join_arguments(&shortcut.arguments, additional_arguments),
                working_directory,
                icon_path,
            };
        }

        Self {
            launch_path: full_str.clone(),
            target_path: full_str.clone(),
            arguments: additional_arguments.to_string(),
            working_directory: default_dir,
            icon_path: full_str,
        }
    }

    pub fn default_display_name(&self) -> String {
        Path::new(&self.target_path)
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or_default()
            .to_string()
    }
}

pub fn launch_shell_execute(info: &LaunchInfo) -> Result<Option<ProcessHandle>, String> {
    let file = to_wide_null(&info.launch_path);
    let params = to_wide_null(&info.arguments);
    let dir = to_wide_null(&info.working_directory);
    let verb = to_wide_null("open");

    let mut exec_info = SHELLEXECUTEINFOW {
        cbSize: size_of::<SHELLEXECUTEINFOW>() as u32,
        fMask: SEE_MASK_NOCLOSEPROCESS,
        lpVerb: PCWSTR(verb.as_ptr()),
        lpFile: PCWSTR(file.as_ptr()),
        lpParameters: if info.arguments.is_empty() {
            PCWSTR::null()
        } else {
            PCWSTR(params.as_ptr())
        },
        lpDirectory: if info.working_directory.is_empty() {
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

pub(crate) fn normalize_full_path(path: &Path) -> PathBuf {
    std::path::absolute(path).unwrap_or_else(|_| path.to_path_buf())
}

fn join_arguments(first: &str, second: &str) -> String {
    match (first.trim().is_empty(), second.trim().is_empty()) {
        (true, true) => String::new(),
        (false, true) => first.to_string(),
        (true, false) => second.to_string(),
        (false, false) => format!("{first} {second}"),
    }
}

fn find_executable_argument(arguments: &str, base_dir: &Path) -> Option<String> {
    for arg in parse_arguments(arguments) {
        let p = Path::new(&arg);
        let is_exe = p
            .extension()
            .and_then(|e| e.to_str())
            .is_some_and(|ext| ext.eq_ignore_ascii_case("exe"));
        if !is_exe {
            continue;
        }
        let candidate = if p.is_absolute() {
            p.to_path_buf()
        } else {
            base_dir.join(p)
        };
        let normalized = normalize_full_path(&candidate);
        if normalized.exists() {
            return Some(normalized.to_string_lossy().into_owned());
        }
    }
    None
}
