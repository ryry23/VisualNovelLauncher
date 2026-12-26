#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RawIcon {
    pub width: u32,
    pub height: u32,
    pub pixels: Vec<u8>,
}
