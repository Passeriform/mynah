use std::{iter, ops::RangeBounds, slice, sync::{Arc, LazyLock}};

use cosmic_text::{Attrs, Buffer, Color, Family, FontSystem, Metrics, Shaping, SwashCache, fontdb::Source};

pub const WIDTH: u32 = 600;
pub const HEIGHT: u32 = 800;
pub const OFFSET: i32 = 100;

const FONT_LINE_HEIGHT_SCALE: f32 = 1.249;

static mut FONT_SYSTEM: LazyLock<FontSystem> = LazyLock::new(|| FontSystem::new_with_fonts(iter::once(Source::Binary(Arc::new(include_bytes!("../assets/IosevkaNerdFont-Medium.ttf"))))));
static mut SWASH_CACHE: LazyLock<SwashCache> = LazyLock::new(|| SwashCache::new());

trait Drawable<'a, T: 'a>: Iterator<Item = &'a mut [T]> + Sized {
    fn slice<R: RangeBounds<usize>>(self, col_range: R, row_range: R) -> impl Iterator<Item = &'a mut [T]> {
        self.enumerate().filter_map(move |(row_idx, row)| {
            if !row_range.contains(&row_idx) {
                return None;
            }

            row.get_mut((col_range.start_bound().cloned(), col_range.end_bound().cloned()))
        })
    }

    fn pad(self, thickness: usize, (width, height): (usize, usize)) -> impl Iterator<Item = &'a mut [T]> {
        self.slice(thickness..width - thickness, thickness..height - thickness)
    }

    // TODO: Alias rounded corners with alpha mixing
    fn round_corners(self, radius: usize, (width, height): (usize, usize)) -> impl Iterator<Item = &'a mut [T]> {
        self.enumerate().filter_map(move |(row_idx, row): (usize, &'a mut [T])| {
            if radius == 0 {
                return Some(row);
            }

            if row_idx >= radius && row_idx <= height - radius {
                return Some(row);
            }

            let idx_offset = if row_idx < radius { row_idx } else { height - row_idx - 1 };
            let start = radius - (idx_offset * (2 * radius - idx_offset)).isqrt();
            let end = width - start;
            row.get_mut(start..end)
        })
    }

    fn reserve_text(self, color: u32, (width, height): (usize, usize)) -> impl Iterator<Item = impl Iterator<Item = (&'a mut T, u32)>> {
        let metrics = Metrics::new(height as f32 / FONT_LINE_HEIGHT_SCALE, height as f32);
        let mut buffer = Buffer::new(unsafe { &mut FONT_SYSTEM }, metrics);

        buffer.set_size(Some(width as f32), Some(height as f32));
        buffer.set_text("> app: vscode", &Attrs::new().family(Family::Name("Iosevka Nerd Font")), Shaping::Advanced, None);
        buffer.shape_until_scroll(unsafe { &mut FONT_SYSTEM }, true);

        let mut scan_lines = vec![Vec::new(); height];
        buffer.draw(
            unsafe { &mut FONT_SYSTEM },
            unsafe { &mut SWASH_CACHE },
            Color(color),
            |x, y, w, h, color| {
                let a = color.a() as u32;
                if a == 0 || x < 0 || y < 0 {
                    return;
                }

                let packed = ((color.a() as u32) << 24)
                    | ((color.r() as u32) << 16)
                    | ((color.g() as u32) << 8)
                    | (color.b() as u32);

                for row_y in (y as usize)..(y as usize + h as usize).min(height) {
                    scan_lines[row_y].push((x as usize, w as usize, packed));
                }
            }
        );

        self.zip(scan_lines).map(|(row, spans)| {
            row.iter_mut().enumerate().filter_map(move |(col_idx, pixel)| {
                spans
                    .iter()
                    .rev()
                    .find(|&&(x, w, _)| col_idx >= x && col_idx < x + w)
                    .map(|&(_, _, color)| (pixel, color))
            })
        })
    }

}

impl<'a, T: 'a, I> Drawable<'a, T> for I where I: Iterator<Item = &'a mut [T]> {}

fn raw(ptr: *mut u32) -> impl Iterator<Item = &'static mut [u32]> {
    unsafe { slice::from_raw_parts_mut::<u32>(ptr, (WIDTH * HEIGHT) as usize) }
        .chunks_exact_mut(WIDTH as usize)
}

fn alpha_blend(foreground: u32, background: u32) -> u32 {
    let alpha = (foreground >> 24) & 0xFF;

    if alpha == 255 { return foreground; }
    if alpha == 0 { return background; }

    let inv_alpha = 255 - alpha;
    let red = (((foreground >> 16) & 0xFF) * alpha + ((background >> 16) & 0xFF) * inv_alpha) / 255;
    let green = (((foreground >> 8) & 0xFF) * alpha + ((background >> 8) & 0xFF) * inv_alpha) / 255;
    let blue = ((foreground & 0xFF) * alpha + (background & 0xFF) * inv_alpha) / 255;

    (255 << 24) | (red << 16) | (green << 8) | blue
}

// NOTE: A little better. But now we've just abstracted the problem.
pub fn draw_textbox<'a, I: Iterator<Item = &'a mut [u32]>, F: Fn() -> I>(init: F, (width, height): (usize, usize)) {
    let border_radius: usize = 15;

    init()
        .round_corners(border_radius, (width, height))
        .for_each(|span| span.fill(0xFF00_0000));

    // TODO: New width and height should invisibly pass onto the chain in pipeline
    let container_padding: usize = 8;
    let (content_width, content_height) = (width - (2 * container_padding), height - (2 * container_padding));
    init()
        .pad(container_padding, (width, height))
        .round_corners(border_radius - container_padding, (content_width, content_height))
        .for_each(|span| span.fill(0xFF17_1717));

    // Text
    let content_padding = 18;
    let (text_width, text_height) = (content_width - (2 * content_padding), content_height - (2 * content_padding));
    init()
        .pad(container_padding + content_padding, (width, height))
        .reserve_text(0xFFFF_FFFF, (text_width, text_height))
        .for_each(|span| span.for_each(|(pixel, color)| *pixel = alpha_blend(color, *pixel)));
}

pub fn draw_listbox<'a, I: Iterator<Item = &'a mut [u32]>, F: Fn() -> I>(init: F, (width, height): (usize, usize)) {
    let border_radius: usize = 15;

    init()
        .round_corners(border_radius, (width, height))
        .for_each(|span| span.fill(0xFF00_0000));

    let container_padding: usize = 8;
    let (content_width, content_height) = (width - (2 * container_padding), height - (2 * container_padding));
    init()
        .pad(container_padding, (width, height))
        .round_corners(border_radius - container_padding, (content_width, content_height))
        .for_each(|span| span.fill(0xFF17_1717));
}

pub fn draw_palette(ptr: *mut u32, (width, height): (usize, usize)) {
    let element_gap: usize = 20;
    let input_height = 80;
    let result_height = height - (input_height + element_gap);
    draw_textbox(|| raw(ptr).slice(0..width, 0..input_height), (width, input_height));
    draw_listbox(|| raw(ptr).slice(0..width, input_height + element_gap..height), (width, result_height));
}
