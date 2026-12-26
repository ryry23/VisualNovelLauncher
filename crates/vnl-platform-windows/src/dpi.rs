use super::{from_wide_null, to_wide_null};
use vnl_app::{DpiPort, RestoreGuard};
use windows::Win32::Foundation::{ERROR_FILE_NOT_FOUND, ERROR_SUCCESS};
use windows::Win32::System::Registry::{
    HKEY, HKEY_CURRENT_USER, KEY_READ, KEY_WRITE, REG_OPTION_NON_VOLATILE, REG_SZ, REG_VALUE_TYPE,
    RegCloseKey, RegCreateKeyExW, RegDeleteValueW, RegQueryValueExW, RegSetValueExW,
};
use windows::Win32::UI::HiDpi::GetDpiForSystem;
use windows::core::PCWSTR;

const LAYERS_KEY: &str = r"Software\Microsoft\Windows NT\CurrentVersion\AppCompatFlags\Layers";

pub struct WindowsDpiAdapter;

pub(crate) fn current_dpi_percent() -> u32 {
    // SAFETY: `GetDpiForSystem` takes no pointers and returns the system DPI (or 0 on failure).
    let dpi = unsafe { GetDpiForSystem() };
    if dpi == 0 {
        100
    } else {
        ((f64::from(dpi) * 100.0) / 96.0).round() as u32
    }
}

struct RegKeyGuard(HKEY);

impl Drop for RegKeyGuard {
    fn drop(&mut self) {
        // SAFETY: `self.0` is an open registry key handle owned exclusively by this guard.
        let _ = unsafe { RegCloseKey(self.0) };
    }
}

fn open_layers_key() -> Result<RegKeyGuard, String> {
    let subkey = to_wide_null(LAYERS_KEY);
    let mut handle = HKEY::default();
    // SAFETY: `subkey` is NUL-terminated UTF-16 and `handle` receives the opened key.
    let status = unsafe {
        RegCreateKeyExW(
            HKEY_CURRENT_USER,
            PCWSTR(subkey.as_ptr()),
            Some(0),
            PCWSTR::null(),
            REG_OPTION_NON_VOLATILE,
            KEY_READ | KEY_WRITE,
            None,
            &mut handle,
            None,
        )
    };
    if status != ERROR_SUCCESS {
        return Err(format!(
            "DPI 互換レジストリキーを開けません (code {})。",
            status.0
        ));
    }
    Ok(RegKeyGuard(handle))
}

fn read_string_value(key: HKEY, name: &[u16]) -> Result<Option<String>, String> {
    let mut value_type = REG_VALUE_TYPE::default();
    let mut byte_len = 0u32;
    // SAFETY: Querying required buffer size with a null data pointer is safe for `RegQueryValueExW`.
    let status = unsafe {
        RegQueryValueExW(
            key,
            PCWSTR(name.as_ptr()),
            None,
            Some(&mut value_type),
            None,
            Some(&mut byte_len),
        )
    };
    if status == ERROR_FILE_NOT_FOUND {
        return Ok(None);
    }
    if status != ERROR_SUCCESS {
        return Err(format!(
            "DPI 互換レジストリ値を読み取れません (code {})。",
            status.0
        ));
    }
    if byte_len == 0 {
        return Ok(Some(String::new()));
    }
    let mut buf = vec![0u16; (byte_len as usize).div_ceil(2)];
    let mut actual_len = (buf.len() * 2) as u32;
    // SAFETY: `buf` is allocated with `actual_len` bytes and properly aligned for UTF-16.
    let status = unsafe {
        RegQueryValueExW(
            key,
            PCWSTR(name.as_ptr()),
            None,
            Some(&mut value_type),
            Some(buf.as_mut_ptr().cast::<u8>()),
            Some(&mut actual_len),
        )
    };
    if status != ERROR_SUCCESS {
        return Err(format!(
            "DPI 互換レジストリ値の取得に失敗しました (code {})。",
            status.0
        ));
    }
    Ok(Some(from_wide_null(&buf)))
}

fn write_string_value(key: HKEY, name: &[u16], value: &str) -> Result<(), String> {
    let wide = to_wide_null(value);
    // SAFETY: `wide` is a NUL-terminated UTF-16 buffer; byte slice length matches `wide.len() * 2`.
    let bytes = unsafe { std::slice::from_raw_parts(wide.as_ptr().cast::<u8>(), wide.len() * 2) };
    // SAFETY: `key` is a valid writable `HKEY`, `name` and `bytes` are valid NUL-terminated UTF-16.
    let status =
        unsafe { RegSetValueExW(key, PCWSTR(name.as_ptr()), Some(0), REG_SZ, Some(bytes)) };
    if status != ERROR_SUCCESS {
        return Err(format!(
            "DPI 互換レジストリ値を書き込めません (code {})。",
            status.0
        ));
    }
    Ok(())
}

fn delete_value(key: HKEY, name: &[u16]) -> Result<(), String> {
    // SAFETY: `key` is a valid writable `HKEY` and `name` is NUL-terminated UTF-16.
    let status = unsafe { RegDeleteValueW(key, PCWSTR(name.as_ptr())) };
    if status != ERROR_SUCCESS && status != ERROR_FILE_NOT_FOUND {
        return Err(format!(
            "DPI 互換レジストリ値を削除できません (code {})。",
            status.0
        ));
    }
    Ok(())
}

pub struct DpiOverrideGuard {
    target_path: String,
    previous_value: Option<String>,
    restored: bool,
}

impl DpiOverrideGuard {
    pub fn apply_ignore_scaling(target_path: &str) -> Result<Self, String> {
        let key = open_layers_key()?;
        let name = to_wide_null(target_path);
        let previous_value = read_string_value(key.0, &name)?;
        let mut layers = previous_value.clone().unwrap_or_else(|| "~".to_string());
        let has_flag = layers
            .split_whitespace()
            .any(|token| token.eq_ignore_ascii_case("HIGHDPIAWARE"));
        if !has_flag {
            if !layers.is_empty() {
                layers.push(' ');
            }
            layers.push_str("HIGHDPIAWARE");
        }
        write_string_value(key.0, &name, layers.trim())?;
        Ok(Self {
            target_path: target_path.to_string(),
            previous_value,
            restored: false,
        })
    }
}

impl RestoreGuard for DpiOverrideGuard {
    fn restore(&mut self) -> Result<(), String> {
        if self.restored {
            return Ok(());
        }
        self.restored = true;
        let key = open_layers_key()?;
        let name = to_wide_null(&self.target_path);
        match &self.previous_value {
            None => delete_value(key.0, &name),
            Some(prev) => write_string_value(key.0, &name, prev),
        }
    }
}

impl Drop for DpiOverrideGuard {
    fn drop(&mut self) {
        let _ = self.restore();
    }
}

impl DpiPort for WindowsDpiAdapter {
    fn current_dpi_percent(&self) -> u32 {
        current_dpi_percent()
    }

    fn apply_ignore_scaling(&self, target_path: &str) -> Result<Box<dyn RestoreGuard>, String> {
        Ok(Box::new(DpiOverrideGuard::apply_ignore_scaling(
            target_path,
        )?))
    }
}
