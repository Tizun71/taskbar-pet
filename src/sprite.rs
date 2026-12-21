//! Giải mã sprite sheet và thu nhỏ theo DPI. Pixel ra là BGRA đã nhân alpha.

use std::io::Cursor;

pub const CELL: usize = 128;
const COLUMNS: usize = 4;
const CELLS: usize = 44;
/// Alpha thấp hơn mức này là bụi quanh viền, bỏ đi.
const NOISE_ALPHA: u8 = 16;

/// Vùng chứa chó trong ô 128×128 (trái, trên, phải, dưới), dùng để nhận hover.
pub const BODY: [i32; 4] = [14, 22, 114, 112];

pub struct Sheet {
    pub size: usize,
    cells: Vec<u32>,
}

impl Sheet {
    /// `size` là cạnh ô sau khi thu nhỏ.
    pub fn load(size: usize) -> Self {
        let (pixels, width) = decode();
        let mut cells = Vec::with_capacity(CELLS * size * size);
        for cell in 0..CELLS {
            let x = (cell % COLUMNS) * CELL;
            let y = (cell / COLUMNS) * CELL;
            scale(&pixels, width, [x, y, CELL], size, &mut cells);
        }
        Sheet { size, cells }
    }

    pub fn cell(&self, index: usize) -> &[u32] {
        let len = self.size * self.size;
        &self.cells[index * len..][..len]
    }
}

/// Ảnh vuông cho icon tray: khung nghỉ mở mắt, cắt sát thân.
pub fn icon(size: usize) -> Vec<u32> {
    let (pixels, width) = decode();
    let mut icon = Vec::with_capacity(size * size);
    scale(&pixels, width, [2 * CELL + 16, 26, 88], size, &mut icon);
    icon
}

/// Đường chân trong ô 128×128. Các khung nằm thấp hơn khung đứng.
pub fn foot(cell: usize) -> i32 {
    match cell {
        38 => 117,
        39..44 => 118,
        _ => 111,
    }
}

fn decode() -> (Vec<u8>, usize) {
    let mut decoder = png::Decoder::new(Cursor::new(include_bytes!("../assets/pet1.png")));
    decoder.set_transformations(
        png::Transformations::normalize_to_color8() | png::Transformations::ALPHA,
    );
    let mut reader = decoder.read_info().expect("pet1.png hỏng");
    let mut pixels = vec![0; reader.output_buffer_size().expect("pet1.png quá lớn")];
    let info = reader.next_frame(&mut pixels).expect("pet1.png hỏng");
    assert_eq!(info.color_type, png::ColorType::Rgba);
    (pixels, info.width as usize)
}

/// Lấy trung bình theo diện tích vùng vuông `[x, y, cạnh]` xuống `out`×`out`.
fn scale(
    pixels: &[u8],
    width: usize,
    [x0, y0, side]: [usize; 3],
    out: usize,
    into: &mut Vec<u32>,
) {
    let ratio = side as f32 / out as f32;
    for oy in 0..out {
        for ox in 0..out {
            let mut sum = [0f32; 4];
            let mut area = 0f32;
            for (sy, wy) in span(oy, ratio, side) {
                for (sx, wx) in span(ox, ratio, side) {
                    let p = &pixels[((y0 + sy) * width + x0 + sx) * 4..][..4];
                    let weight = wx * wy;
                    area += weight;
                    if p[3] >= NOISE_ALPHA {
                        let alpha = weight * p[3] as f32;
                        sum[3] += alpha;
                        for c in 0..3 {
                            sum[c] += alpha * p[c] as f32 / 255.0;
                        }
                    }
                }
            }
            let [r, g, b, a] = sum.map(|v| (v / area + 0.5) as u32);
            into.push(a << 24 | r << 16 | g << 8 | b);
        }
    }
}

/// Các pixel nguồn mà pixel đích `i` phủ lên, kèm độ phủ.
fn span(i: usize, ratio: f32, side: usize) -> impl Iterator<Item = (usize, f32)> {
    let start = i as f32 * ratio;
    let end = start + ratio;
    (start as usize..(end.ceil() as usize).min(side))
        .map(move |s| (s, end.min(s as f32 + 1.0) - start.max(s as f32)))
        .filter(|&(_, w)| w > 0.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_animation_cell_has_art_and_stays_premultiplied() {
        let sheet = Sheet::load(64);
        let used = (0..6)
            .chain(8..15)
            .chain(16..22)
            .chain(24..34)
            .chain(36..44);
        for cell in used {
            let pixels = sheet.cell(cell);
            let solid = pixels.iter().filter(|&&p| p >> 24 > 200).count();
            assert!(solid > 300, "ô {cell} trống");
            for &p in pixels {
                let a = p >> 24;
                let channels = [p >> 16 & 255, p >> 8 & 255, p & 255];
                assert!(channels.iter().all(|&c| c <= a));
            }
        }
    }

    #[test]
    fn scales_to_fractional_dpi() {
        for size in [64, 80, 96, 112, 160] {
            assert_eq!(Sheet::load(size).cell(43).len(), size * size);
        }
    }
}
