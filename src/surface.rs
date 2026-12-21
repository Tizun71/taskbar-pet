//! Bitmap 32-bit trong bộ nhớ và cách đưa nó lên cửa sổ layered.

use std::ptr::{null, null_mut};

use windows_sys::Win32::Foundation::{HWND, POINT, SIZE};
use windows_sys::Win32::Graphics::Gdi::*;
use windows_sys::Win32::UI::WindowsAndMessaging::{
    CreateIconIndirect, HICON, ICONINFO, ULW_ALPHA, UpdateLayeredWindow,
};

pub struct Surface {
    pub dc: HDC,
    pub width: i32,
    pub height: i32,
    bitmap: HBITMAP,
    previous: HGDIOBJ,
    bits: *mut u32,
}

impl Surface {
    pub fn new(width: i32, height: i32) -> Option<Self> {
        unsafe {
            let mut info: BITMAPINFO = std::mem::zeroed();
            info.bmiHeader = BITMAPINFOHEADER {
                biSize: size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: width,
                biHeight: -height, // từ trên xuống
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB,
                ..std::mem::zeroed()
            };
            let dc = CreateCompatibleDC(null_mut());
            let mut bits = null_mut();
            let bitmap = CreateDIBSection(dc, &info, DIB_RGB_COLORS, &mut bits, null_mut(), 0);
            if bitmap.is_null() {
                DeleteDC(dc);
                return None;
            }
            let previous = SelectObject(dc, bitmap);
            Some(Surface {
                dc,
                width,
                height,
                bitmap,
                previous,
                bits: bits.cast(),
            })
        }
    }

    pub fn pixels(&mut self) -> &mut [u32] {
        // SAFETY: `bits` trỏ tới DIB 32-bit đúng width×height, sống cùng `self`.
        unsafe {
            GdiFlush();
            std::slice::from_raw_parts_mut(self.bits, (self.width * self.height) as usize)
        }
    }

    pub fn present(&self, hwnd: HWND, x: i32, y: i32) {
        let position = POINT { x, y };
        let size = SIZE {
            cx: self.width,
            cy: self.height,
        };
        let origin = POINT { x: 0, y: 0 };
        let blend = BLENDFUNCTION {
            BlendOp: AC_SRC_OVER as u8,
            BlendFlags: 0,
            SourceConstantAlpha: 255,
            AlphaFormat: AC_SRC_ALPHA as u8,
        };
        unsafe {
            UpdateLayeredWindow(
                hwnd,
                null_mut(),
                &position,
                &size,
                self.dc,
                &origin,
                0,
                &blend,
                ULW_ALPHA,
            );
        }
    }
}

impl Drop for Surface {
    fn drop(&mut self) {
        unsafe {
            SelectObject(self.dc, self.previous);
            DeleteObject(self.bitmap);
            DeleteDC(self.dc);
        }
    }
}

/// Tạo HICON từ ảnh vuông BGRA đã nhân alpha.
pub fn create_icon(premultiplied: &[u32], size: i32) -> HICON {
    let Some(mut surface) = Surface::new(size, size) else {
        return null_mut();
    };
    for (to, &p) in surface.pixels().iter_mut().zip(premultiplied) {
        // Icon dùng màu chưa nhân alpha.
        let a = p >> 24;
        let straight =
            |shift: u32| ((p >> shift & 255) * 255).checked_div(a).unwrap_or(0).min(255);
        *to = a << 24 | straight(16) << 16 | straight(8) << 8 | straight(0);
    }
    unsafe {
        let mask = CreateBitmap(size, size, 1, 1, null());
        // Bitmap phải rời khỏi DC trước khi Windows sao chép nó vào icon.
        SelectObject(surface.dc, surface.previous);
        let icon = CreateIconIndirect(&ICONINFO {
            fIcon: 1,
            xHotspot: 0,
            yHotspot: 0,
            hbmMask: mask,
            hbmColor: surface.bitmap,
        });
        DeleteObject(mask);
        icon
    }
}
