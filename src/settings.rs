//! File cài đặt Pomodoro và cửa sổ để sửa nó.

use std::cell::Cell;
use std::path::PathBuf;
use std::ptr::{null, null_mut};

use windows_sys::Win32::Foundation::*;
use windows_sys::Win32::Graphics::Gdi::*;
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::UI::Controls::{EM_LIMITTEXT, EM_SETSEL};
use windows_sys::Win32::UI::HiDpi::{AdjustWindowRectExForDpi, GetDpiForWindow};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::SetFocus;
use windows_sys::Win32::UI::WindowsAndMessaging::*;
use windows_sys::core::{PCWSTR, w};

use crate::panel::{colorref, create_font, px, wide};
use crate::pomodoro::{FIELDS, Settings};

const CLASS: PCWSTR = w!("DevicePetSettings");
const STYLE: WINDOW_STYLE = WS_POPUP | WS_CAPTION | WS_SYSMENU;
/// Enter và Esc được Windows đổi thành IDOK và IDCANCEL.
const RESET: i32 = 100;
const DANGER: u32 = 0xC42B1C;
/// Căn giữa theo chiều dọc cho control STATIC; windows-sys để hằng này ở module khác.
const SS_CENTERIMAGE: u32 = 0x200;

const WIDTH: i32 = 320;
const PAD: i32 = 16;
const ROW: i32 = 34;
const EDIT_LEFT: i32 = 190;
const EDIT_WIDTH: i32 = 56;
const CONTROL: i32 = 26;
const ERROR_TOP: i32 = PAD + ROW * FIELDS.len() as i32;
const BUTTONS_TOP: i32 = ERROR_TOP + 28;
const HEIGHT: i32 = BUTTONS_TOP + 30 + PAD;

/// Các control của cửa sổ đang mở.
#[derive(Clone, Copy)]
struct Window {
    hwnd: HWND,
    labels: [HWND; FIELDS.len()],
    edits: [HWND; FIELDS.len()],
    units: [HWND; FIELDS.len()],
    error: HWND,
    /// Mặc định, Lưu, Hủy.
    buttons: [HWND; 3],
    font: HFONT,
    invalid: [bool; FIELDS.len()],
}

thread_local! {
    static WINDOW: Cell<Option<Window>> = const { Cell::new(None) };
}

fn path() -> Option<PathBuf> {
    let folder = PathBuf::from(std::env::var_os("APPDATA")?);
    Some(folder.join("DevicePet").join("settings.txt"))
}

pub fn load() -> Settings {
    let text = path().and_then(|p| std::fs::read_to_string(p).ok());
    Settings::from_text(&text.unwrap_or_default())
}

fn store(settings: Settings) -> std::io::Result<()> {
    let path = path().ok_or(std::io::ErrorKind::NotFound)?;
    if let Some(folder) = path.parent() {
        std::fs::create_dir_all(folder)?;
    }
    std::fs::write(path, settings.to_text())
}

/// Tab, Enter và Esc trong cửa sổ cài đặt. Trả về `true` nếu message đã được xử lý.
pub fn handle_keys(message: &MSG) -> bool {
    WINDOW
        .get()
        .is_some_and(|window| unsafe { IsDialogMessageW(window.hwnd, message) } != 0)
}

pub fn open(current: Settings, dpi: u32) {
    if let Some(window) = WINDOW.get() {
        unsafe { SetForegroundWindow(window.hwnd) };
        return;
    }
    unsafe {
        let instance = GetModuleHandleW(null());
        RegisterClassW(&WNDCLASSW {
            lpfnWndProc: Some(window_proc),
            hInstance: instance,
            hCursor: LoadCursorW(null_mut(), IDC_ARROW),
            hbrBackground: GetSysColorBrush(COLOR_WINDOW),
            lpszClassName: CLASS,
            ..std::mem::zeroed()
        });
        let title = w!("Cài đặt Pomodoro");
        let hwnd = CreateWindowExW(
            0,
            CLASS,
            title,
            STYLE,
            0,
            0,
            1,
            1,
            null_mut(),
            null_mut(),
            instance,
            null(),
        );
        if hwnd.is_null() {
            return;
        }
        let window = create_controls(hwnd);
        WINDOW.set(Some(window));
        fill(&window, current);
        center(hwnd, dpi);
        layout(GetDpiForWindow(hwnd));
        ShowWindow(hwnd, SW_SHOW);
        SetForegroundWindow(hwnd);
        select(window.edits[0]);
    }
}

unsafe fn create_controls(hwnd: HWND) -> Window {
    let child = |class: PCWSTR, text: &str, style: u32, extra: u32, id: i32| {
        let text: Vec<u16> = wide(text).into_iter().chain([0]).collect();
        unsafe {
            CreateWindowExW(
                extra,
                class,
                text.as_ptr(),
                WS_CHILD | WS_VISIBLE | style,
                0,
                0,
                0,
                0,
                hwnd,
                id as usize as HMENU,
                GetModuleHandleW(null()),
                null(),
            )
        }
    };
    let label = |text: &str| child(w!("STATIC"), text, SS_CENTERIMAGE, 0, 0);
    let button = |text: &str, style: i32, id: i32| {
        child(w!("BUTTON"), text, WS_TABSTOP | style as u32, 0, id)
    };
    let edit_style = WS_TABSTOP | (ES_NUMBER | ES_RIGHT) as u32;
    Window {
        hwnd,
        labels: FIELDS.each_ref().map(|f| label(f.label)),
        edits: FIELDS.each_ref().map(|_| {
            let edit = child(w!("EDIT"), "", edit_style, WS_EX_CLIENTEDGE, 0);
            unsafe { SendMessageW(edit, EM_LIMITTEXT, 3, 0) };
            edit
        }),
        units: FIELDS.each_ref().map(|f| label(f.unit)),
        error: label(""),
        buttons: [
            button("Mặc định", BS_PUSHBUTTON, RESET),
            button("Lưu", BS_DEFPUSHBUTTON, IDOK),
            button("Hủy", BS_PUSHBUTTON, IDCANCEL),
        ],
        font: null_mut(),
        invalid: [false; FIELDS.len()],
    }
}

/// Kích thước cửa sổ kể cả viền và thanh tiêu đề.
fn outer_size(dpi: u32) -> (i32, i32) {
    let mut frame = RECT {
        left: 0,
        top: 0,
        right: px(WIDTH, dpi),
        bottom: px(HEIGHT, dpi),
    };
    unsafe { AdjustWindowRectExForDpi(&mut frame, STYLE, 0, 0, dpi) };
    (frame.right - frame.left, frame.bottom - frame.top)
}

/// Đặt cửa sổ vào giữa màn hình chính.
unsafe fn center(hwnd: HWND, dpi: u32) {
    let (width, height) = outer_size(dpi);
    unsafe {
        let x = (GetSystemMetrics(SM_CXSCREEN) - width) / 2;
        let y = (GetSystemMetrics(SM_CYSCREEN) - height) / 2;
        SetWindowPos(hwnd, null_mut(), x, y, width, height, SWP_NOZORDER);
    }
}

/// Xếp lại các control và đổi font theo DPI.
fn layout(dpi: u32) {
    let Some(mut window) = WINDOW.get() else {
        return;
    };
    let old = window.font;
    window.font = unsafe { create_font(px(14, dpi), w!("Segoe UI")) };
    WINDOW.set(Some(window));
    let place = |hwnd, x, y, width, height| {
        unsafe {
            MoveWindow(hwnd, px(x, dpi), px(y, dpi), px(width, dpi), px(height, dpi), 1);
            SendMessageW(hwnd, WM_SETFONT, window.font as usize, 1);
        }
    };
    for i in 0..FIELDS.len() {
        let top = PAD + ROW * i as i32;
        // Chừa chỗ cho viền đỏ bên trái ô nhập.
        place(window.labels[i], PAD, top, EDIT_LEFT - PAD - 6, CONTROL);
        place(window.edits[i], EDIT_LEFT, top, EDIT_WIDTH, CONTROL);
        let unit_left = EDIT_LEFT + EDIT_WIDTH + 10;
        place(window.units[i], unit_left, top, WIDTH - PAD - unit_left, CONTROL);
    }
    place(window.error, PAD, ERROR_TOP, WIDTH - PAD * 2, 20);
    let [reset, save, cancel] = window.buttons;
    place(reset, PAD, BUTTONS_TOP, 84, 30);
    place(cancel, WIDTH - PAD - 76, BUTTONS_TOP, 76, 30);
    place(save, WIDTH - PAD - 76 * 2 - 8, BUTTONS_TOP, 76, 30);
    unsafe {
        DeleteObject(old);
        InvalidateRect(window.hwnd, null(), 1);
    }
}

fn set_text(hwnd: HWND, text: &str) {
    let text: Vec<u16> = wide(text).into_iter().chain([0]).collect();
    unsafe { SetWindowTextW(hwnd, text.as_ptr()) };
}

fn text(hwnd: HWND) -> String {
    let mut buffer = [0u16; 16];
    let len = unsafe { GetWindowTextW(hwnd, buffer.as_mut_ptr(), buffer.len() as i32) };
    String::from_utf16_lossy(&buffer[..len as usize])
}

fn select(edit: HWND) {
    unsafe {
        SetFocus(edit);
        SendMessageW(edit, EM_SETSEL, 0, -1);
    }
}

fn fill(window: &Window, settings: Settings) {
    for (edit, value) in window.edits.into_iter().zip(settings.0) {
        set_text(edit, &value.to_string());
    }
}

fn show_error(mut window: Window, invalid: [bool; FIELDS.len()], message: &str) {
    window.invalid = invalid;
    WINDOW.set(Some(window));
    set_text(window.error, message);
    unsafe { InvalidateRect(window.hwnd, null(), 1) };
}

fn save(window: Window) {
    let mut values = [0; FIELDS.len()];
    let mut invalid = [false; FIELDS.len()];
    for (i, field) in FIELDS.iter().enumerate() {
        match field.parse(&text(window.edits[i])) {
            Some(value) => values[i] = value,
            None => invalid[i] = true,
        }
    }
    if let Some(i) = invalid.iter().position(|&bad| bad) {
        let field = &FIELDS[i];
        let message = format!("{}: từ {} đến {}", field.label, field.min, field.max);
        show_error(window, invalid, &message);
        return select(window.edits[i]);
    }
    let settings = Settings(values);
    if store(settings).is_err() {
        return show_error(window, invalid, "Không ghi được file cài đặt");
    }
    crate::apply_settings(settings);
    unsafe { DestroyWindow(window.hwnd) };
}

/// Viền đỏ quanh các ô nhập sai.
unsafe fn paint(window: &Window) {
    unsafe {
        let mut paint: PAINTSTRUCT = std::mem::zeroed();
        let dc = BeginPaint(window.hwnd, &mut paint);
        let brush = CreateSolidBrush(colorref(DANGER));
        let thickness = px(2, GetDpiForWindow(window.hwnd));
        for (edit, _) in window.edits.iter().zip(window.invalid).filter(|(_, bad)| *bad) {
            let mut area: RECT = std::mem::zeroed();
            GetWindowRect(*edit, &mut area);
            MapWindowPoints(null_mut(), window.hwnd, (&raw mut area).cast(), 2);
            area.left -= thickness;
            area.top -= thickness;
            area.right += thickness;
            area.bottom += thickness;
            FillRect(dc, &area, brush);
        }
        DeleteObject(brush);
        EndPaint(window.hwnd, &paint);
    }
}

unsafe extern "system" fn window_proc(
    hwnd: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    let Some(window) = WINDOW.get().filter(|w| w.hwnd == hwnd) else {
        return unsafe { DefWindowProcW(hwnd, message, wparam, lparam) };
    };
    match message {
        WM_COMMAND => match (wparam & 0xFFFF) as i32 {
            IDOK => save(window),
            IDCANCEL => unsafe {
                DestroyWindow(hwnd);
            },
            RESET => {
                fill(&window, Settings::default());
                show_error(window, [false; FIELDS.len()], "");
            }
            _ => {}
        },
        WM_PAINT => unsafe { paint(&window) },
        WM_CTLCOLORSTATIC => unsafe {
            let dc = wparam as HDC;
            if lparam as HWND == window.error {
                SetTextColor(dc, colorref(DANGER));
            }
            SetBkMode(dc, TRANSPARENT as _);
            return GetSysColorBrush(COLOR_WINDOW) as LRESULT;
        },
        WM_DPICHANGED => {
            // SAFETY: lparam của WM_DPICHANGED trỏ tới khung Windows đề xuất.
            let area = unsafe { &*(lparam as *const RECT) };
            let (width, height) = (area.right - area.left, area.bottom - area.top);
            let flags = SWP_NOZORDER | SWP_NOACTIVATE;
            unsafe { SetWindowPos(hwnd, null_mut(), area.left, area.top, width, height, flags) };
            layout((wparam & 0xFFFF) as u32);
        }
        WM_DESTROY => {
            WINDOW.set(None);
            unsafe { DeleteObject(window.font) };
        }
        _ => return unsafe { DefWindowProcW(hwnd, message, wparam, lparam) },
    }
    0
}
