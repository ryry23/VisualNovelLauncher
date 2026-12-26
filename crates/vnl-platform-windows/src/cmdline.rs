use super::to_wide_null;
use windows::Win32::Foundation::{HLOCAL, LocalFree};
use windows::Win32::UI::Shell::CommandLineToArgvW;
use windows::core::{PCWSTR, PWSTR};

struct LocalFreeGuard(*mut PWSTR);

impl Drop for LocalFreeGuard {
    fn drop(&mut self) {
        if !self.0.is_null() {
            // SAFETY: `self.0` was allocated by `CommandLineToArgvW` and must be freed via `LocalFree`.
            let _ = unsafe { LocalFree(Some(HLOCAL(self.0.cast()))) };
        }
    }
}

pub fn parse_arguments(arguments: &str) -> Vec<String> {
    if arguments.trim().is_empty() {
        return Vec::new();
    }
    let command_line = to_wide_null(format!("launcher.exe {arguments}"));
    let mut count = 0i32;
    // SAFETY: `command_line` is a valid NUL-terminated UTF-16 string and `count` is a valid out pointer.
    let ptr = unsafe { CommandLineToArgvW(PCWSTR(command_line.as_ptr()), &mut count) };
    if ptr.is_null() || count <= 1 {
        let _guard = LocalFreeGuard(ptr);
        return Vec::new();
    }
    let _guard = LocalFreeGuard(ptr);
    let mut result = Vec::with_capacity((count - 1) as usize);
    for idx in 1..count {
        // SAFETY: `CommandLineToArgvW` returns `count` valid NUL-terminated wide string pointers.
        let arg = unsafe { (*ptr.add(idx as usize)).to_string() }.unwrap_or_default();
        result.push(arg);
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_quoted_and_unquoted_arguments() {
        let parsed = parse_arguments(r#"-fullscreen "C:\Program Files\Game\app.exe" --mode=1"#);
        assert_eq!(
            parsed,
            vec!["-fullscreen", r"C:\Program Files\Game\app.exe", "--mode=1"]
        );
    }

    #[test]
    fn empty_arguments_returns_empty_vec() {
        assert!(parse_arguments("   ").is_empty());
    }
}
