//! Trạng thái màn hình chính: vùng làm việc, DPI, sáng/tối, fullscreen.

use windows_sys::Win32::Foundation::{POINT, RECT};
use windows_sys::Win32::Graphics::Gdi::{
    GetMonitorInfoW, MONITOR_DEFAULTTOPRIMARY, MONITORINFO, MonitorFromPoint,
};
use windows_sys::Win32::UI::HiDpi::{GetDpiForMonitor, MDT_EFFECTIVE_DPI};
use windows_sys::Win32::UI::WindowsAndMessaging::*;

use crate::tray;

pub struct Screen {
    /// Phần màn hình không tính taskbar; cạnh dưới là mép trên của taskbar.
    pub work: RECT,
    pub dpi: u32,
    pub light: bool,
    pub fullscreen: bool,
}

impl Screen {
    pub fn read() -> Self {
        unsafe {
            let monitor = MonitorFromPoint(POINT { x: 0, y: 0 }, MONITOR_DEFAULTTOPRIMARY);
            let mut info = MONITORINFO {
                cbSize: size_of::<MONITORINFO>() as u32,
                ..std::mem::zeroed()
            };
            GetMonitorInfoW(monitor, &mut info);
            let (mut dpi, mut dpi_y) = (96, 96);
            GetDpiForMonitor(monitor, MDT_EFFECTIVE_DPI, &mut dpi, &mut dpi_y);
            Screen {
                work: info.rcWork,
                dpi,
                light: tray::light_theme(),
                fullscreen: foreground_covers(&info.rcMonitor),
            }
        }
    }
}

/// App đang dùng có phủ kín màn hình không, bỏ qua cửa sổ của chính Windows.
unsafe fn foreground_covers(monitor: &RECT) -> bool {
    unsafe {
        let hwnd = GetForegroundWindow();
        let mut rect: RECT = std::mem::zeroed();
        if hwnd.is_null() || GetWindowRect(hwnd, &mut rect) == 0 {
            return false;
        }
        let covers = rect.left <= monitor.left
            && rect.top <= monitor.top
            && rect.right >= monitor.right
            && rect.bottom >= monitor.bottom;
        // Khi taskbar tự ẩn, cửa sổ phóng to cũng phủ kín màn hình nhưng không phải fullscreen.
        let style = GetWindowLongW(hwnd, GWL_STYLE) as u32;
        let maximized = IsZoomed(hwnd) != 0 && style & WS_CAPTION == WS_CAPTION;
        if !covers || maximized {
            return false;
        }
        let mut class = [0u16; 64];
        let len = GetClassNameW(hwnd, class.as_mut_ptr(), class.len() as i32);
        let class = String::from_utf16_lossy(&class[..len.max(0) as usize]);
        // Desktop, Start, Search, Task View.
        !matches!(
            class.as_str(),
            "Progman" | "WorkerW" | "Windows.UI.Core.CoreWindow" | "XamlExplorerHostIslandWindow"
        )
    }
}
