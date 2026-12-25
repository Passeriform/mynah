use std::{iter, sync::Arc};

use cosmic_text::{FontSystem, SwashCache, fontdb::Source};

use crate::canvas::Canvas;

pub const WIDTH: u32 = 600;
pub const HEIGHT: u32 = 800;
pub const OFFSET: i32 = 100;

// NOTE: A little better. But now we've just abstracted the problem.
pub fn draw_textbox<'a, I: Iterator<Item = &'a mut [u32]>, F: Fn() -> Canvas<I>>(init: F, text: &str) {
    let border_radius: usize = 15;
    let font_line_height_scale: f32 = 1.249;
    let mut font_system = FontSystem::new_with_fonts(iter::once(Source::Binary(Arc::new(include_bytes!("../assets/IosevkaNerdFont-Medium.ttf")))));
    let mut swash_cache = SwashCache::new();

    init()
        .round_corners(border_radius)
        .fill(0xFF00_0000);

    let container_padding: usize = 8;
    init()
        .pad(container_padding)
        .round_corners(border_radius - container_padding)
        .fill(0xFF17_1717);

    // Text
    let content_padding = 18;
    init()
        .pad(container_padding + content_padding)
        .place_text(&mut font_system, &mut swash_cache, font_line_height_scale, text)
        .fill(0xFFFF_FFFF);
}

pub fn draw_listbox<'a, I: Iterator<Item = &'a mut [u32]>, F: Fn() -> Canvas<I>>(init: F) {
    let border_radius: usize = 15;

    init()
        .round_corners(border_radius)
        .fill(0xFF00_0000);

    let container_padding: usize = 8;
    init()
        .pad(container_padding)
        .round_corners(border_radius - container_padding)
        .fill(0xFF17_1717);
}

pub unsafe fn draw_palette(ptr: *mut u32, search_text: &str, (width, height): (usize, usize)) {
    let element_gap: usize = 20;
    let input_height = 80;
    draw_textbox(|| unsafe { Canvas::new(ptr, (width, height)).slice(0..width, 0..input_height) }, search_text);
    draw_listbox(|| unsafe { Canvas::new(ptr, (width, height)).slice(0..width, input_height + element_gap..height) });
}
