use std::slice;

pub const WIDTH: u32 = 600;
pub const HEIGHT: u32 = 800;
pub const OFFSET: i32 = 100;
// TODO: Convert to splits and percents
const GAP: usize = 20;
const PADDING: usize = 8;
const BORDER_RADIUS: usize = 15;

trait Drawable<'a, T: 'a>: Iterator<Item = &'a mut [T]> + Sized {
    fn pad(
        self,
        thickness: usize,
        (width, height): (usize, usize),
    ) -> impl Iterator<Item = &'a mut [T]> {
        self.enumerate()
            .filter_map(move |(row_idx, row): (usize, &'a mut [T])| {
                if thickness <= 0 {
                    return Some(row);
                }
                if row_idx < thickness || row_idx >= height - thickness {
                    return None;
                }
                row.get_mut(thickness..width - thickness)
            })
    }

    fn round_corners(
        self,
        radius: usize,
        (width, height): (usize, usize),
    ) -> impl Iterator<Item = &'a mut [T]> {
        self.enumerate()
            .filter_map(move |(row_idx, row): (usize, &'a mut [T])| {
                if radius <= 0 {
                    return Some(row);
                }
                if row_idx >= radius && row_idx <= height - radius {
                    return Some(row);
                }

                let idx_offset = if row_idx < radius {
                    row_idx
                } else {
                    height - row_idx - 1
                };
                let start = radius - (idx_offset * (2 * radius - idx_offset)).isqrt();
                let end = width - start;
                row.get_mut(start..end)
            })
    }
}

impl<'a, T: 'a, I> Drawable<'a, T> for I where I: Iterator<Item = &'a mut [T]> {}

fn raw(ptr: *mut u32, offset: usize, (width, height): (usize, usize)) -> impl Iterator<Item = &'static mut [u32]> {
    unsafe { slice::from_raw_parts_mut::<u32>(ptr, width * (height + offset)) }.chunks_exact_mut(width).skip(offset)
}

fn split_height(percent: usize, gap: usize, height: usize) -> (usize, usize) {
    assert!(percent < 100, "Failed to split layout. Percentage exceeds 100: {}", percent);

    let h1 = (percent * height).saturating_div(100);
    let h2 = height - h1 - gap;
    (h1, h2)
}

// NOTE: A little better. But now we've just abstracted the problem.
pub fn draw_textbox(ptr: *mut u32, offset: usize, (width, height): (usize, usize)) {
    raw(ptr, offset, (width, height))
        .round_corners(BORDER_RADIUS, (width, height))
        .for_each(|span| span.fill(0xFF00_0000));
    raw(ptr, offset, (width, height))
        .pad(PADDING, (width, height))
        .round_corners(BORDER_RADIUS - PADDING, (width - (2 * PADDING), height - (2 * PADDING)))
        .for_each(|span| span.fill(0xFF17_1717));
}

pub fn draw_listbox(ptr: *mut u32, offset: usize, (width, height): (usize, usize)) {
    raw(ptr, offset, (width, height))
        .round_corners(BORDER_RADIUS, (width, height))
        .for_each(|span| span.fill(0xFF00_0000));
    raw(ptr, offset, (width, height))
        .pad(PADDING, (width, height))
        .round_corners(BORDER_RADIUS - PADDING, (width - (2 * PADDING), height - (2 * PADDING)))
        .for_each(|span| span.fill(0xFF17_1717));
}

pub fn draw_palette(ptr: *mut u32, (width, height): (usize, usize)) {
    let (input_height, result_height) = split_height(11, GAP, height);
    draw_textbox(ptr, 0, (width, input_height));
    draw_listbox(ptr, input_height + GAP, (width, result_height));
}