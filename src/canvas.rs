use std::{ops::Range, slice};

use cosmic_text::{Attrs, Buffer, Color, Family, FontSystem, Metrics, Shaping, SwashCache};

fn alpha_mask_blend(dst: u32, color: u32, mask: u8) -> u32 {
    let alpha = ((color >> 24) * mask as u32 + 127) / 255;
    let src = (color | 0xFF00_0000).to_le_bytes();
    let dst = dst.to_le_bytes();

    u32::from_le_bytes(std::array::from_fn(|i| {
        ((src[i] as u32 * alpha + dst[i] as u32 * (255 - alpha) + 127) / 255) as u8
    }))
}

// TODO: Shrink to a sparse list of masks if that reduces allocation.
struct Mask {
    data: Vec<u8>,
    stride: usize,
    origin: usize,
}

pub struct Canvas<I> {
    iter: I,
    size: (usize, usize),
    mask: Option<Mask>,
}

impl Canvas<()> {
    pub unsafe fn new<'a>(raw_ptr: *mut u32, (width, height): (usize, usize)) -> Canvas<impl Iterator<Item = &'a mut [u32]>> {
        let pixels = unsafe { slice::from_raw_parts_mut(raw_ptr, width * height) };
        Canvas { iter: pixels.chunks_exact_mut(width), size: (width, height), mask: None }
    }
}

impl<'a, I: Iterator<Item = &'a mut [u32]>> Canvas<I> {
    fn apply_mask(mut self, overlay: impl IntoIterator<Item = u8>) -> Self {
        let (width, height) = self.size;
        let mut overlay = overlay.into_iter();

        if let Some(mask) = &mut self.mask {
            for y in 0..height {
                let start = mask.origin + y * mask.stride;
                for (m, o) in mask.data[start..start + width].iter_mut().zip(&mut overlay) {
                    *m = (*m).min(o);
                }
            }
        } else {
            self.mask = Some(Mask { data: overlay.collect(), stride: width, origin: 0 });
        }
        self
    }

    pub fn slice(self, col_range: Range<usize>, row_range: Range<usize>) -> Canvas<impl Iterator<Item = &'a mut [u32]>> {
        let size = (col_range.len(), row_range.len());

        let mask = self.mask.map(|mut mask| {
            mask.origin += row_range.start * mask.stride + col_range.start;
            mask
        });

        let iter = self.iter
            .skip(row_range.start)
            .take(row_range.len())
            .map(move |row| &mut row[col_range.clone()]);

        Canvas { iter, size, mask }
    }

    pub fn pad(self, thickness: usize) -> Canvas<impl Iterator<Item = &'a mut [u32]>> {
        let (width, height) = self.size;
        self.slice(thickness..width - thickness, thickness..height - thickness)
    }

    pub fn round_corners(self, radius: usize) -> Self {
        let (width, height) = self.size;

        if radius > width / 2 || radius > height / 2 {
            panic!("Cannot round more than half the dimension of element");
        }

        self.apply_mask((0..width * height).map(|idx| {
            let (x, y) = ((idx % width) as f32, (idx / width) as f32);
            let (x_center, y_center) = (x + 0.5, y + 0.5);
            let r = radius as f32;

            let bleed_x = (r - x_center.min(width as f32 - x_center)).max(0.0);
            let bleed_y = (r - y_center.min(height as f32 - y_center)).max(0.0);

            let alpha = if bleed_x == 0.0 || bleed_y == 0.0 { 1.0 } else {
                let bleed_distance = f32::hypot(bleed_x, bleed_y);
                (r + 0.5 - bleed_distance).clamp(0.0, 1.0)
            };

            (alpha * 255.0).round() as u8
        }))
    }

    pub fn place_text(self, font_system: &mut FontSystem, swash_cache: &mut SwashCache, line_height_scale: f32, text: &str) -> Self {
        let (width, height) = self.size;

        let metrics = Metrics::new(height as f32 / line_height_scale, height as f32);
        let mut buffer = Buffer::new(font_system, metrics);

        buffer.set_size(Some(width as f32), Some(height as f32));
        buffer.set_text(&format!("> {text}"), &Attrs::new().family(Family::Name("Iosevka Nerd Font")), Shaping::Advanced, None);
        buffer.shape_until_scroll(font_system, true);

        let mut glyphs = vec![0u8; width * height];
        buffer.draw(font_system, swash_cache, Color(0xFFFF_FFFF), |x, y, _, _, c| {
                if x < 0 || y < 0 {
                    return;
                }

                let cell = &mut glyphs[y as usize * width + x as usize];
                *cell = c.a().max(*cell);
            },
        );

        self.apply_mask(glyphs)
    }

    pub fn fill(self, color: u32) {
        for (y, row) in self.iter.enumerate() {
            for (x, pixel) in row.iter_mut().enumerate() {
                let mask = self.mask.as_ref().map_or(255, |m| m.data[m.origin + y * m.stride + x]);
                *pixel = alpha_mask_blend(*pixel, color, mask);
            }
        }
    }
}

impl<I: Iterator> Iterator for Canvas<I> {
    type Item = I::Item;

    fn next(&mut self) -> Option<Self::Item> {
        panic!("Next cannot be directly called on Canvas. Use slice/fill to iterate.")
    }
}
