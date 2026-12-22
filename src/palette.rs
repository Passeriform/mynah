use std::slice;

pub const WIDTH: u32 = 600;
pub const HEIGHT: u32 = 800;
pub const OFFSET: i32 = 100;
// TODO: Convert to splits and percents

trait Drawable<'a, T: 'a>: Iterator<Item = &'a mut [T]> + Sized {
    // NOTE: This should only be internally accessible when making a struct out of the trait.
    fn slice(self, row_range: (usize, usize), col_range: (usize, usize)) -> impl Iterator<Item = &'a mut [T]> {
        let (row_start, row_end) = row_range;
        let (col_start, col_end) = col_range;
        self.enumerate().filter_map(move |(row_idx, row)| {
            if row_idx < row_start || row_idx >= row_end { return None }
            row.get_mut(col_start..col_end)
        })
    }

    fn truncate(self, ends: (usize, usize), (width, height): (usize, usize),) -> impl Iterator<Item = &'a mut [T]> {
        let (col_end, row_end) = ends;

        if col_end > width || row_end > height {
            panic!("Failed to truncate. Ends longer than bounds.")
        }

        self.slice((0, row_end), (0, col_end))
    }

    fn pad(
        self,
        thickness: usize,
        (width, height): (usize, usize),
    ) -> impl Iterator<Item = &'a mut [T]> {
        self.slice((thickness, height - thickness), (thickness, width - thickness))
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

fn raw(ptr: *mut u32) -> impl Iterator<Item = &'static mut [u32]> {
    unsafe { slice::from_raw_parts_mut::<u32>(ptr, (WIDTH * HEIGHT) as usize) }.chunks_exact_mut(WIDTH as usize)
}

// NOTE: A little better. But now we've just abstracted the problem.
pub fn draw_textbox<'a, I: Iterator<Item = &'a mut [u32]>, F: Fn() -> I>(init: F, (width, height): (usize, usize)) {
    let border_radius: usize = 15;

    init()
        .round_corners(border_radius, (width, height))
        .for_each(|span| span.fill(0xFF00_0000));

    // TODO: New width and height should invisibly pass onto the chain in pipeline
    let container_padding: usize = 8;
    let (content_width, content_height) =  (width - (2 * container_padding), height - (2 * container_padding));
    init()
        .pad(container_padding, (width, height))
        .round_corners(border_radius - container_padding, (content_width, content_height))
        .for_each(|span| span.fill(0xFF17_1717));

    // Cursor
    let content_padding = 16;
    let (cursor_width, cursor_height) =  (content_width - (2 * content_padding), content_height - (2 * content_padding));
    let caret_width: usize = 2;
    init()
        .pad(container_padding + content_padding, (width, height))
        .truncate((caret_width, cursor_height), (cursor_width, cursor_height))
        .for_each(|span| span.fill(0xFFFF_FFFF));
}

pub fn draw_listbox<'a, I: Iterator<Item = &'a mut [u32]>, F: Fn() -> I>(init: F, (width, height): (usize, usize)) {
    let border_radius: usize = 15;

    init()
        .round_corners(border_radius, (width, height))
        .for_each(|span| span.fill(0xFF00_0000));

    let container_padding: usize = 8;
    let (content_width, content_height) =  (width - (2 * container_padding), height - (2 * container_padding));
    init()
        .pad(container_padding, (width, height))
        .round_corners(border_radius - container_padding, (content_width, content_height))
        .for_each(|span| span.fill(0xFF17_1717));
}

pub fn draw_palette(ptr: *mut u32, (width, height): (usize, usize)) {
    let element_gap: usize = 20;
    let input_height = 80;
    let result_height = height - (input_height + element_gap);
    draw_textbox(|| raw(ptr).skip(0).take(input_height), (width, input_height));
    draw_listbox(|| raw(ptr).skip(input_height + element_gap).take(result_height), (width, result_height));
}