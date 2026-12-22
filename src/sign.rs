//! Vẽ biển hỏi khi hết một quãng Pomodoro.
//!
//! Biển gồm hai cửa sổ chồng lên nhau: thân biển để click xuyên qua,
//! còn cửa sổ nút chỉ nhận chuột ở pixel có hình.

use windows_sys::Win32::Foundation::RECT;
use windows_sys::Win32::Graphics::Gdi::*;
use windows_sys::core::w;

use crate::panel::{create_font, draw_text, px, shape, text_width, theme, wide};
use crate::pomodoro::Question;
use crate::surface::Surface;

pub struct Sign {
    pub body: Surface,
    pub buttons: Surface,
    /// Góc của cửa sổ nút tính từ góc thân biển.
    pub offset: (i32, i32),
    /// Vùng từng nút trong cửa sổ nút.
    pub areas: [RECT; 2],
}

pub fn render(question: &Question, hovered: Option<usize>, dpi: u32, light: bool) -> Option<Sign> {
    unsafe {
        let font = create_font(px(14, dpi), w!("Segoe UI"));
        let sign = draw(question, hovered, font, dpi, light);
        DeleteObject(font);
        sign
    }
}

unsafe fn draw(
    question: &Question,
    hovered: Option<usize>,
    font: HFONT,
    dpi: u32,
    light: bool,
) -> Option<Sign> {
    let theme = theme(light);
    let (pad, gap, line, button_height) = (px(12, dpi), px(8, dpi), px(24, dpi), px(30, dpi));
    let title = wide(&format!("{} {}", question.done, question.ask));
    let labels = question.buttons.each_ref().map(|b| wide(b));

    let probe = Surface::new(1, 1)?;
    let (title_width, widths) = unsafe {
        let old = SelectObject(probe.dc, font);
        let widths = labels
            .each_ref()
            .map(|l| text_width(probe.dc, l) + px(28, dpi));
        let title_width = text_width(probe.dc, &title);
        SelectObject(probe.dc, old);
        (title_width, widths)
    };

    let buttons_width = widths[0] + gap + widths[1];
    let width = title_width.max(buttons_width) + pad * 2;
    let height = pad + line + gap + button_height + pad;
    let mut body = Surface::new(width, height)?;
    body.pixels().fill(theme.background);
    let mut buttons = Surface::new(buttons_width, button_height)?;
    let area = |left, width| RECT {
        left,
        top: 0,
        right: left + width,
        bottom: button_height,
    };
    let areas = [area(0, widths[0]), area(widths[0] + gap, widths[1])];

    unsafe {
        let old = SelectObject(body.dc, font);
        SetBkMode(body.dc, TRANSPARENT as _);
        let title_area = RECT {
            left: 0,
            top: pad,
            right: width,
            bottom: pad + line,
        };
        draw_text(body.dc, &title, title_area, theme.text, DT_CENTER);
        SelectObject(body.dc, old);
    }
    let border = px(1, dpi).max(1) as f32;
    let whole = RECT {
        left: 0,
        top: 0,
        right: width,
        bottom: height,
    };
    shape(&mut body, whole, px(8, dpi) as f32, border, theme.border);

    let styles = [
        (theme.accent, theme.accent_hover, theme.accent_text),
        (theme.button, theme.button_hover, theme.text),
    ];
    unsafe {
        let old = SelectObject(buttons.dc, font);
        SetBkMode(buttons.dc, TRANSPARENT as _);
        for (i, (normal, hover, text)) in styles.into_iter().enumerate() {
            let fill = if hovered == Some(i) { hover } else { normal };
            for row in buttons.pixels().chunks_exact_mut(buttons_width as usize) {
                row[areas[i].left as usize..areas[i].right as usize].fill(fill);
            }
            draw_text(buttons.dc, &labels[i], areas[i], text, DT_CENTER);
            let edge = if i == 0 { fill } else { theme.border };
            shape(&mut buttons, areas[i], px(4, dpi) as f32, border, edge);
        }
        SelectObject(buttons.dc, old);
    }
    Some(Sign {
        body,
        buttons,
        offset: ((width - buttons_width) / 2, pad + line + gap),
        areas,
    })
}
