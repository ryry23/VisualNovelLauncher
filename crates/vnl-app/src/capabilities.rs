use std::path::{Path, PathBuf};

#[derive(Debug, Clone)]
pub struct PlatformCapabilities {
    pub supports_dpi_override: bool,
    pub supported_extensions: Vec<String>,
    pub default_storage_dir: PathBuf,
}

impl PlatformCapabilities {
    pub fn is_supported_path(&self, path: &Path) -> bool {
        if !path.is_file() {
            return false;
        }
        let Some(ext) = path.extension().and_then(|e| e.to_str()) else {
            return false;
        };
        self.supported_extensions
            .iter()
            .any(|supported| ext.eq_ignore_ascii_case(supported))
    }
}
