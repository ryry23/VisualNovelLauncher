use super::to_wide_null;
use std::mem::size_of;
use std::path::Path;
use vnl_app::IconPort;
use vnl_domain::RawIcon;
use windows::Win32::Graphics::Gdi::{
    BI_RGB, BITMAP, BITMAPINFO, BITMAPINFOHEADER, CreateCompatibleDC, DIB_RGB_COLORS, DeleteDC,
    DeleteObject, GetDIBits, GetObjectW, HBITMAP, HDC, HGDIOBJ,
};
use windows::Win32::Storage::FileSystem::FILE_ATTRIBUTE_NORMAL;
use windows::Win32::UI::Shell::{SHFILEINFOW, SHGFI_ICON, SHGFI_LARGEICON, SHGetFileInfoW};
use windows::Win32::UI::WindowsAndMessaging::{DestroyIcon, GetIconInfo, HICON, ICONINFO};
use windows::core::PCWSTR;

pub struct WindowsIconAdapter;

struct IconGuard(HICON);
impl Drop for IconGuard {
    fn drop(&mut self) {
        if !self.0.is_invalid() {
            // SAFETY: `self.0` is an owned icon returned by `SHGetFileInfoW`.
            let _ = unsafe { DestroyIcon(self.0) };
        }
    }
}

struct BitmapGuard(HBITMAP);
impl Drop for BitmapGuard {
    fn drop(&mut self) {
        if !self.0.is_invalid() {
            // SAFETY: `self.0` is an owned GDI bitmap from `GetIconInfo`.
            let _ = unsafe { DeleteObject(HGDIOBJ(self.0.0)) };
        }
    }
}

struct DcGuard(HDC);
impl Drop for DcGuard {
    fn drop(&mut self) {
        if !self.0.is_invalid() {
            // SAFETY: `self.0` is a memory DC created by `CreateCompatibleDC`.
            let _ = unsafe { DeleteDC(self.0) };
        }
    }
}

impl IconPort for WindowsIconAdapter {
    fn extract_icon(&self, path: &str) -> Option<RawIcon> {
        if path.is_empty() || !Path::new(path).exists() {
            return None;
        }
        let wide = to_wide_null(path);
        let mut shfi = SHFILEINFOW::default();
        // SAFETY: `wide` is NUL-terminated UTF-16 and `shfi` has its exact byte size passed.
        let res = unsafe {
            SHGetFileInfoW(
                PCWSTR(wide.as_ptr()),
                FILE_ATTRIBUTE_NORMAL,
                Some(&mut shfi),
                size_of::<SHFILEINFOW>() as u32,
                SHGFI_ICON | SHGFI_LARGEICON,
            )
        };
        if res == 0 || shfi.hIcon.is_invalid() {
            return None;
        }
        let icon = IconGuard(shfi.hIcon);

        let mut info = ICONINFO::default();
        // SAFETY: `icon.0` is a valid HICON.
        unsafe { GetIconInfo(icon.0, &mut info) }.ok()?;
        let color_bmp = BitmapGuard(info.hbmColor);
        let _mask_bmp = BitmapGuard(info.hbmMask);

        if color_bmp.0.is_invalid() {
            return None;
        }

        let mut bmp = BITMAP::default();
        // SAFETY: `color_bmp.0` is a valid HBITMAP and `bmp` receives `BITMAP` metadata.
        let got = unsafe {
            GetObjectW(
                HGDIOBJ(color_bmp.0.0),
                size_of::<BITMAP>() as i32,
                Some((&mut bmp as *mut BITMAP).cast()),
            )
        };
        if got == 0 || bmp.bmWidth <= 0 || bmp.bmHeight <= 0 {
            return None;
        }

        let width = bmp.bmWidth as usize;
        let height = bmp.bmHeight as usize;
        // SAFETY: `CreateCompatibleDC(None)` creates a memory DC compatible with the screen.
        let dc = DcGuard(unsafe { CreateCompatibleDC(None) });
        if dc.0.is_invalid() {
            return None;
        }

        let mut bmi = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: bmp.bmWidth,
                biHeight: -bmp.bmHeight, // top-down DIB
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB.0,
                ..Default::default()
            },
            ..Default::default()
        };

        let mut pixels = vec![0u8; width * height * 4];
        // SAFETY: `pixels` holds `width * height * 4` bytes matching the 32-bit top-down `BITMAPINFO`.
        let scanlines = unsafe {
            GetDIBits(
                dc.0,
                color_bmp.0,
                0,
                height as u32,
                Some(pixels.as_mut_ptr().cast()),
                &mut bmi,
                DIB_RGB_COLORS,
            )
        };
        if scanlines == 0 {
            return None;
        }

        // Legacy 24-bit icons have all-zero alpha channel; promote to opaque if needed.
        if pixels.as_chunks::<4>().0.iter().all(|px| px[3] == 0) {
            for px in pixels.as_chunks_mut::<4>().0 {
                px[3] = 255;
            }
        }

        Some(RawIcon {
            width: width as u32,
            height: height as u32,
            pixels,
        })
    }
}
