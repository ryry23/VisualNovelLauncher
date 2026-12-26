use super::cmdline::parse_arguments;
use super::shortcut::ShortcutInfo;
use std::path::{Path, PathBuf};
use vnl_app::TargetResolverPort;
use vnl_domain::LaunchTarget;

pub struct WindowsTargetResolverAdapter;

impl TargetResolverPort for WindowsTargetResolverAdapter {
    fn resolve(&self, entry_path: &str, additional_arguments: &str) -> LaunchTarget {
        let full_path = normalize_full_path(Path::new(entry_path));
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
            return LaunchTarget {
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

            return LaunchTarget {
                launch_path: shortcut.target_path,
                target_path,
                arguments: join_arguments(&shortcut.arguments, additional_arguments),
                working_directory,
                icon_path,
            };
        }

        LaunchTarget {
            launch_path: full_str.clone(),
            target_path: full_str.clone(),
            arguments: additional_arguments.to_string(),
            working_directory: default_dir,
            icon_path: full_str,
        }
    }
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
