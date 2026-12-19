use std::slice;

pub const WIDTH: u32 = 800;
pub const HEIGHT: u32 = 100;
pub const OFFSET: i32 = -200;

// NOTE: I am actually schizophrenic. Nobody should do this.
pub fn draw_palette(ptr: *mut u32, (width, height): (usize, usize)) {
    // Textbox
    unsafe { slice::from_raw_parts_mut::<u32>(ptr, width * height) }
        .chunks_exact_mut(width)
        .for_each(|span| span.fill(0xFF00_0000));
    unsafe { slice::from_raw_parts_mut::<u32>(ptr, width * height) }
        .chunks_exact_mut(width)
        .enumerate()
        .filter_map(|(y, row)| {
            (10..height.saturating_sub(10))
                .contains(&y)
                .then_some(row)
        })
        .filter_map(|row| row.get_mut(10..width.saturating_sub(10)))
        .for_each(|span| span.fill(0xFF17_1717));
}
