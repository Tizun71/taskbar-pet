//! Vẽ bảng thông số thiết bị. Biển Pomodoro dùng chung màu và các hàm vẽ ở đây.

use windows_sys::Win32::Foundation::{COLORREF, RECT, SIZE};
use windows_sys::Win32::Graphics::Gdi::*;
use windows_sys::core::{PCWSTR, w};

use crate::devices::{Device, Kind};
use crate::status::LOW;
use crate::surface::Surface;

/// Màu dạng 0xRRGGBB.
pub struct Theme {
    pub background: u32,
    pub border: u32,
    pub text: u32,
    muted: u32,
    danger: u32,
    pub accent: u32,
    pub accent_hover: u32,
    pub accent_text: u32,
    pub button: u32,
    pub button_hover: u32,
}

const LIGHT: Theme = Theme {
    background: 0xF9F9F9,
    border: 0xCFCFCF,
    text: 0x1B1B1B,
    muted: 0x5F5F5F,
    danger: 0xC42B1C,
    accent: 0x005FB8,
    accent_hover: 0x196EBF,
    accent_text: 0xFFFFFF,
    button: 0xFFFFFF,
    button_hover: 0xEDEDED,
};
const DARK: Theme = Theme {
    background: 0x2B2B2B,
    border: 0x4A4A4A,
    text: 0xFFFFFF,
    muted: 0xB4B4B4,
    danger: 0xFF99A4,
    accent: 0x60CDFF,
    accent_hover: 0x5BBCE9,
    accent_text: 0x000000,
    button: 0x373737,
    button_hover: 0x454545,
};

pub fn theme(light: bool) -> &'static Theme {
    if light { &LIGHT } else { &DARK }
}

struct Row {
    /// Ký tự trong font Segoe MDL2 Assets, có sẵn trên Windows 10 và 11.
    icon: Option<u16>,
    name: Vec<u16>,
    value: Vec<u16>,
    color: u32,
}

/// `timer` là dòng Pomodoro ở đầu bảng: tên quãng và thời gian còn lại.
pub fn render(
    timer: Option<&(&str, String)>,
    devices: &[Device],
    dpi: u32,
    light: bool,
) -> Option<Surface> {
    let theme = theme(light);
    let mut rows = rows(devices, theme);
    if let Some((name, left)) = timer {
        let row = Row {
            icon: Some(0xE916), // đồng hồ bấm giờ
            name: wide(name),
            value: wide(left),
            color: theme.text,
        };
        rows.insert(0, row);
    }
    unsafe {
        let font = create_font(px(14, dpi), w!("Segoe UI"));
        let icon_font = create_font(px(16, dpi), w!("Segoe MDL2 Assets"));
        let surface = draw(&rows, font, icon_font, theme, dpi);
        DeleteObject(font);
        DeleteObject(icon_font);
        surface
    }
}

pub unsafe fn create_font(height: i32, face: PCWSTR) -> HFONT {
    unsafe {
        CreateFontW(
            -height,
            0,
            0,
            0,
            FW_NORMAL as i32,
            0,
            0,
            0,
            DEFAULT_CHARSET as _,
            OUT_DEFAULT_PRECIS as _,
            CLIP_DEFAULT_PRECIS as _,
            ANTIALIASED_QUALITY as _,
            0,
            face,
        )
    }
}

fn glyph(kind: Kind) -> u16 {
    match kind {
        Kind::Mouse => 0xE962,
        Kind::Keyboard => 0xE92E,
        Kind::Headphones => 0xE7F6,
        Kind::Speaker => 0xE7F5,
        Kind::Phone => 0xE8EA,
        Kind::Gamepad => 0xE7FC,
        Kind::Other => 0xE702, // logo Bluetooth
    }
}

pub fn px(value: i32, dpi: u32) -> i32 {
    value * dpi as i32 / 96
}

fn rows(devices: &[Device], theme: &Theme) -> Vec<Row> {
    let mut rows: Vec<Row> = devices
        .iter()
        .filter(|d| d.connected)
        .map(|d| match d.battery {
            Some(b) => Row {
                icon: Some(glyph(d.kind)),
                name: wide(&d.name),
                value: wide(&format!("{b}%")),
                color: if b <= LOW { theme.danger } else { theme.text },
            },
            None => Row {
                icon: Some(glyph(d.kind)),
                name: wide(&d.name),
                value: wide("không rõ"),
                color: theme.muted,
            },
        })
        .collect();
    if rows.is_empty() {
        rows.push(Row {
            icon: None,
            name: wide("Không có thiết bị nào đang kết nối"),
            value: Vec::new(),
            color: theme.text,
        });
    }
    rows
}

pub fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().collect()
}

unsafe fn draw(
    rows: &[Row],
    font: HFONT,
    icon_font: HFONT,
    theme: &Theme,
    dpi: u32,
) -> Option<Surface> {
    let (pad_x, pad_y, gap, line) = (px(12, dpi), px(8, dpi), px(24, dpi), px(24, dpi));

    let probe = Surface::new(1, 1)?;
    let (mut name_width, mut value_width) = (0, 0);
    unsafe {
        let old = SelectObject(probe.dc, font);
        for row in rows {
            name_width = name_width.max(text_width(probe.dc, &row.name));
            value_width = value_width.max(text_width(probe.dc, &row.value));
        }
        SelectObject(probe.dc, old);
    }
    let name_width = name_width.min(px(280, dpi));
    let has_icons = rows.iter().any(|r| r.icon.is_some());
    let icon_space = if has_icons { px(26, dpi) } else { 0 };
    let value_space = if value_width > 0 { gap + value_width } else { 0 };

    let width = pad_x * 2 + icon_space + name_width + value_space;
    let height = pad_y * 2 + line * rows.len() as i32;
    let mut surface = Surface::new(width, height)?;
    surface.pixels().fill(theme.background);

    unsafe {
        let old = SelectObject(surface.dc, font);
        SetBkMode(surface.dc, TRANSPARENT as _);
        for (i, row) in rows.iter().enumerate() {
            let top = pad_y + line * i as i32;
            let icon_area = RECT {
                left: pad_x,
                top,
                right: pad_x + icon_space,
                bottom: top + line,
            };
            let name_area = RECT {
                left: icon_area.right,
                right: icon_area.right + name_width,
                ..icon_area
            };
            let value_area = RECT {
                left: name_area.right,
                right: width - pad_x,
                ..name_area
            };
            if let Some(icon) = row.icon {
                SelectObject(surface.dc, icon_font);
                draw_text(surface.dc, &[icon], icon_area, theme.text, DT_LEFT);
                SelectObject(surface.dc, font);
            }
            let left = DT_LEFT | DT_END_ELLIPSIS;
            draw_text(surface.dc, &row.name, name_area, theme.text, left);
            draw_text(surface.dc, &row.value, value_area, row.color, DT_RIGHT);
        }
        SelectObject(surface.dc, old);
    }
    let border = px(1, dpi).max(1) as f32;
    let whole = RECT {
        left: 0,
        top: 0,
        right: width,
        bottom: height,
    };
    shape(&mut surface, whole, px(8, dpi) as f32, border, theme.border);
    Some(surface)
}

pub unsafe fn text_width(dc: HDC, text: &[u16]) -> i32 {
    let mut size = SIZE { cx: 0, cy: 0 };
    unsafe { GetTextExtentPoint32W(dc, text.as_ptr(), text.len() as i32, &mut size) };
    size.cx
}

pub unsafe fn draw_text(
    dc: HDC,
    text: &[u16],
    mut area: RECT,
    color: u32,
    format: DRAW_TEXT_FORMAT,
) {
    if text.is_empty() {
        return;
    }
    let format = format | DT_SINGLELINE | DT_VCENTER | DT_NOPREFIX;
    unsafe {
        SetTextColor(dc, colorref(color));
        DrawTextW(dc, text.as_ptr(), text.len() as i32, &mut area, format);
    }
}

/// Đổi 0xRRGGBB sang COLORREF 0xBBGGRR.
pub fn colorref(color: u32) -> COLORREF {
    (color & 0xFF) << 16 | color & 0xFF00 | color >> 16
}

/// GDI không ghi alpha, nên alpha của vùng `area` được đặt ở đây, kèm bo góc và viền.
pub fn shape(surface: &mut Surface, area: RECT, radius: f32, border: f32, border_color: u32) {
    let width = surface.width;
    let half_w = (area.right - area.left) as f32 / 2.0;
    let half_h = (area.bottom - area.top) as f32 / 2.0;
    for (i, pixel) in surface.pixels().iter_mut().enumerate() {
        let (column, row) = (i as i32 % width, i as i32 / width);
        if !(area.left..area.right).contains(&column) || !(area.top..area.bottom).contains(&row) {
            continue;
        }
        let x = (column - area.left) as f32 + 0.5 - half_w;
        let y = (row - area.top) as f32 + 0.5 - half_h;
        // Khoảng cách có dấu tới mép hình chữ nhật bo góc, âm là bên trong.
        let qx = x.abs() - half_w + radius;
        let qy = y.abs() - half_h + radius;
        let distance = qx.max(0.0).hypot(qy.max(0.0)) + qx.max(qy).min(0.0) - radius;
        let coverage = (0.5 - distance).clamp(0.0, 1.0);
        let edge = (distance + border + 0.5).clamp(0.0, 1.0);
        let source = *pixel;
        let channel = |shift: u32| {
            let inner = (source >> shift & 255) as f32;
            let outer = (border_color >> shift & 255) as f32;
            ((inner + (outer - inner) * edge) * coverage + 0.5) as u32
        };
        let alpha = (coverage * 255.0 + 0.5) as u32;
        *pixel = alpha << 24 | channel(16) << 16 | channel(8) << 8 | channel(0);
    }
}
