//! Icon khay hệ thống, thông báo, menu và mục "Chạy cùng Windows".

use std::ptr::{null, null_mut};

use windows_sys::Win32::Foundation::{ERROR_SUCCESS, HWND, POINT};
use windows_sys::Win32::System::Registry::*;
use windows_sys::Win32::UI::Shell::*;
use windows_sys::Win32::UI::WindowsAndMessaging::*;
use windows_sys::core::{PCWSTR, w};

use crate::devices::Device;
use crate::pomodoro::Question;

pub const CALLBACK: u32 = WM_APP + 2;

const RUN_KEY: PCWSTR = w!("Software\\Microsoft\\Windows\\CurrentVersion\\Run");
const RUN_VALUE: PCWSTR = w!("DevicePet");
const THEME_KEY: PCWSTR =
    w!("Software\\Microsoft\\Windows\\CurrentVersion\\Themes\\Personalize");

const MENU_AUTOSTART: usize = 1;
const MENU_QUIT: usize = 2;
const MENU_START: usize = 3;
const MENU_STOP: usize = 4;
const MENU_SETTINGS: usize = 5;

const DEFAULT_TIP: &str = "Pin thiết bị Bluetooth";

/// Lựa chọn trong menu mà phần còn lại của app phải xử lý.
pub enum Command {
    StartFocus,
    StopPomodoro,
    OpenSettings,
}

fn data(hwnd: HWND) -> NOTIFYICONDATAW {
    NOTIFYICONDATAW {
        cbSize: size_of::<NOTIFYICONDATAW>() as u32,
        hWnd: hwnd,
        uID: 1,
        ..unsafe { std::mem::zeroed() }
    }
}

pub fn add(hwnd: HWND, icon: HICON) {
    let mut data = data(hwnd);
    data.uFlags = NIF_MESSAGE | NIF_ICON | NIF_TIP;
    data.uCallbackMessage = CALLBACK;
    data.hIcon = icon;
    data.szTip = fixed(DEFAULT_TIP);
    unsafe { Shell_NotifyIconW(NIM_ADD, &data) };
}

/// Đổi chữ khi trỏ vào icon, `None` là chữ mặc định.
pub fn set_tip(hwnd: HWND, tip: Option<&str>) {
    let mut data = data(hwnd);
    data.uFlags = NIF_TIP;
    data.szTip = fixed(tip.unwrap_or(DEFAULT_TIP));
    unsafe { Shell_NotifyIconW(NIM_MODIFY, &data) };
}

pub fn remove(hwnd: HWND) {
    unsafe { Shell_NotifyIconW(NIM_DELETE, &data(hwnd)) };
}

pub fn notify_low(hwnd: HWND, devices: &[&Device]) {
    let lines: Vec<String> = devices
        .iter()
        .filter_map(|d| Some(format!("{}: còn {}%", d.name, d.battery?)))
        .collect();
    notify(hwnd, "Thiết bị sắp hết pin", &lines.join("\n"), NIIF_WARNING);
}

pub fn notify_question(hwnd: HWND, question: &Question) {
    notify(hwnd, &question.done, question.ask, NIIF_NONE);
}

fn notify(hwnd: HWND, title: &str, text: &str, icon: u32) {
    let mut data = data(hwnd);
    data.uFlags = NIF_INFO;
    data.dwInfoFlags = icon;
    data.szInfoTitle = fixed(title);
    data.szInfo = fixed(text);
    unsafe { Shell_NotifyIconW(NIM_MODIFY, &data) };
}

/// Mở menu tại con trỏ. Hàm này tự bơm message nên không được gọi khi đang mượn state.
pub fn show_menu(hwnd: HWND, pomodoro_active: bool) -> Option<Command> {
    unsafe {
        let menu = CreatePopupMenu();
        if pomodoro_active {
            AppendMenuW(menu, MF_STRING, MENU_STOP, w!("Dừng Pomodoro"));
        } else {
            AppendMenuW(menu, MF_STRING, MENU_START, w!("Bắt đầu tập trung"));
        }
        AppendMenuW(menu, MF_STRING, MENU_SETTINGS, w!("Cài đặt Pomodoro…"));
        AppendMenuW(menu, MF_SEPARATOR, 0, null());
        let autostart = autostart_enabled();
        let check = if autostart { MF_CHECKED } else { MF_UNCHECKED };
        AppendMenuW(
            menu,
            MF_STRING | check,
            MENU_AUTOSTART,
            w!("Chạy cùng Windows"),
        );
        AppendMenuW(menu, MF_SEPARATOR, 0, null());
        AppendMenuW(menu, MF_STRING, MENU_QUIT, w!("Thoát"));

        let mut cursor = POINT { x: 0, y: 0 };
        GetCursorPos(&mut cursor);
        // Thiếu bước này thì menu không tự đóng khi bấm ra ngoài.
        SetForegroundWindow(hwnd);
        let flags = TPM_RETURNCMD | TPM_NONOTIFY | TPM_RIGHTBUTTON;
        let choice = TrackPopupMenu(menu, flags, cursor.x, cursor.y, 0, hwnd, null());
        DestroyMenu(menu);
        match choice as usize {
            MENU_START => return Some(Command::StartFocus),
            MENU_STOP => return Some(Command::StopPomodoro),
            MENU_SETTINGS => return Some(Command::OpenSettings),
            MENU_AUTOSTART => set_autostart(!autostart),
            MENU_QUIT => {
                DestroyWindow(hwnd);
            }
            _ => {}
        }
    }
    None
}

fn autostart_enabled() -> bool {
    unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            RUN_KEY,
            RUN_VALUE,
            RRF_RT_REG_SZ,
            null_mut(),
            null_mut(),
            null_mut(),
        ) == ERROR_SUCCESS
    }
}

fn set_autostart(enabled: bool) {
    unsafe {
        if !enabled {
            RegDeleteKeyValueW(HKEY_CURRENT_USER, RUN_KEY, RUN_VALUE);
        } else if let Ok(exe) = std::env::current_exe() {
            let command: Vec<u16> = format!("\"{}\"", exe.display())
                .encode_utf16()
                .chain([0])
                .collect();
            RegSetKeyValueW(
                HKEY_CURRENT_USER,
                RUN_KEY,
                RUN_VALUE,
                REG_SZ,
                command.as_ptr().cast(),
                (command.len() * 2) as u32,
            );
        }
    }
}

pub fn light_theme() -> bool {
    let mut value = 0u32;
    let mut size = 4u32;
    let status = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            THEME_KEY,
            w!("SystemUsesLightTheme"),
            RRF_RT_REG_DWORD,
            null_mut(),
            (&raw mut value).cast(),
            &mut size,
        )
    };
    status == ERROR_SUCCESS && value != 0
}

/// Đổi chuỗi sang mảng UTF-16 cố định, cắt bớt nếu dài, luôn kết thúc bằng 0.
fn fixed<const N: usize>(text: &str) -> [u16; N] {
    let mut to = [0; N];
    let mut len = 0;
    for c in text.chars() {
        let mut units = [0; 2];
        let units = c.encode_utf16(&mut units);
        if len + units.len() >= N {
            break;
        }
        to[len..len + units.len()].copy_from_slice(units);
        len += units.len();
    }
    to
}

#[cfg(test)]
mod tests {
    use super::fixed;

    #[test]
    fn fixed_truncates_without_splitting_surrogate_pairs() {
        assert_eq!(fixed::<4>("ab👾"), [b'a' as u16, b'b' as u16, 0, 0]);
        assert_eq!(fixed::<3>("abc"), [b'a' as u16, b'b' as u16, 0]);
    }
}
