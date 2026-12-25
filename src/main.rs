pub mod palette;
pub mod canvas;

use std::{mem, os::fd::AsFd, ptr::null_mut};

use rustix::{
    fs::{ftruncate, memfd_create, MemfdFlags},
    mm::{mmap, MapFlags, ProtFlags},
};
use wayland_client::{
    globals::{Global, GlobalList, GlobalListHandler},
    protocol::{
        wl_compositor::WlCompositor,
        wl_keyboard, wl_pointer, wl_seat,
        wl_shm::{Format, WlShm},
        wl_subcompositor::WlSubcompositor,
        wl_subsurface::WlSubsurface,
        wl_surface::WlSurface,
    },
    Connection, Dispatch, NoopIgnore, QueueHandle,
};
use wayland_protocols::wp::{
    single_pixel_buffer::v1::client::wp_single_pixel_buffer_manager_v1::WpSinglePixelBufferManagerV1,
    viewporter::client::{wp_viewport::WpViewport, wp_viewporter::WpViewporter},
};
use wayland_protocols_wlr::layer_shell::v1::client::{
    zwlr_layer_shell_v1::{Layer, ZwlrLayerShellV1},
    zwlr_layer_surface_v1::{self, Anchor, KeyboardInteractivity, ZwlrLayerSurfaceV1},
};
use xkbcommon::xkb;

const ESC_KEY: u32 = 1;

#[derive(Default, Debug)]
struct Data;

struct State {
    running: bool,
    kbd_focus_lost: bool,
    base_surface: WlSurface,
    layer_surface: ZwlrLayerSurfaceV1,
    base_viewport: WpViewport,
    ui_surface: WlSurface,
    ui_subsurface: WlSubsurface,
    search_text: String,
    xkb_context: xkb::Context,
    xkb_state: Option<xkb::State>,
    spb_manager: WpSinglePixelBufferManagerV1,
    shared_memory: WlShm,
    queue_handle: QueueHandle<State>,
}

impl GlobalListHandler for State {
    fn runtime_add_global(
        &mut self,
        globals: &GlobalList,
        _conn: &Connection,
        queue_handle: &QueueHandle<Self>,
        global: &Global,
    ) {
        if global.interface == "wl_seat" {
            globals
                .bind_specific::<wl_seat::WlSeat, _, _>(global.name, 7..=7, queue_handle, Data)
                .expect("Failed to bind seat");
        }
    }
}

impl Dispatch<zwlr_layer_surface_v1::ZwlrLayerSurfaceV1, State> for Data {
    fn event(
        &self,
        state: &mut State,
        layer_surface: &zwlr_layer_surface_v1::ZwlrLayerSurfaceV1,
        event: zwlr_layer_surface_v1::Event,
        _: &Connection,
        _: &QueueHandle<State>,
    ) {
        match event {
            zwlr_layer_surface_v1::Event::Configure { serial, width, height } => {
                layer_surface.ack_configure(serial);
                render_root(state, (width, height));
            }
            zwlr_layer_surface_v1::Event::Closed => {
                state.running = false;
            }
            _ => {}
        }
    }
}

impl Dispatch<wl_seat::WlSeat, State> for Data {
    fn event(
        &self,
        _: &mut State,
        seat: &wl_seat::WlSeat,
        event: wl_seat::Event,
        _: &Connection,
        queue_handle: &QueueHandle<State>,
    ) {
        if let wl_seat::Event::Capabilities { capabilities } = event {
            if capabilities.contains(wl_seat::Capability::Keyboard) {
                seat.get_keyboard(queue_handle, Data);
            }

            if capabilities.contains(wl_seat::Capability::Pointer) {
                seat.get_pointer(queue_handle, Data);
            }
        }
    }
}

impl Dispatch<wl_keyboard::WlKeyboard, State> for Data {
    fn event(
        &self,
        state: &mut State,
        _: &wl_keyboard::WlKeyboard,
        event: wl_keyboard::Event,
        _: &Connection,
        _: &QueueHandle<State>,
    ) {
        match event {
            wl_keyboard::Event::Keymap { format, fd, size } => {
                if format == wl_keyboard::KeymapFormat::XkbV1 {
                    let keymap = unsafe {
                        xkb::Keymap::new_from_fd(
                            &state.xkb_context,
                            fd,
                            size as usize,
                            xkb::KEYMAP_FORMAT_TEXT_V1,
                            xkb::KEYMAP_COMPILE_NO_FLAGS,
                        )
                    }.expect("Failed to compile XKB keymap").expect("Keymap was None");

                    state.xkb_state = Some(xkb::State::new(&keymap));
                }
            }
            wl_keyboard::Event::Enter { surface, .. } => {
                if surface == state.base_surface || surface == state.ui_surface {
                    state.kbd_focus_lost = false;
                }
            }
            wl_keyboard::Event::Modifiers { mods_depressed, mods_latched, mods_locked, group, .. } => {
                if let Some(xkb_state) = &mut state.xkb_state {
                    xkb_state.update_mask(mods_depressed, mods_latched, mods_locked, 0, 0, group);
                }
            }
            wl_keyboard::Event::Key { key, state: key_state, .. } => {
                if key == ESC_KEY {
                    state.running = false;
                    return;
                }

                // TODO: Remove after debouncing repeat keys
                if key_state != wl_keyboard::KeyState::Pressed {
                    return;
                }

                if let Some(xkb_state) = &state.xkb_state {
                    let keycode = xkb::Keycode::new(key + 8);
                    let key_sym = xkb_state.key_get_one_sym(keycode);

                    match key_sym {
                        xkb::Keysym::BackSpace => {
                            state.search_text.pop();
                        }
                        xkb::Keysym::Return | xkb::Keysym::KP_Enter => {
                            // TODO: No-op for search. Run the selected command.
                        }
                        _ => {
                            let utf8 = xkb_state.key_get_utf8(keycode);
                            if !utf8.is_empty() && !utf8.chars().all(|c| c.is_control()) {
                                state.search_text.push_str(&utf8);
                            }
                        }
                    }
                }
            }
            wl_keyboard::Event::Leave { surface, .. } if surface == state.base_surface || surface == state.ui_surface => {
                state.kbd_focus_lost = true;
            }
            _ => {}
        }
    }
}

impl Dispatch<wl_pointer::WlPointer, State> for Data {
    fn event(
        &self,
        _: &mut State,
        _: &wl_pointer::WlPointer,
        _: wl_pointer::Event,
        _: &Connection,
        _: &QueueHandle<State>,
    ) {
    }
}

fn render_palette(surface: &WlSurface, state: &State, (width, height): (u32, u32)) {
    let owned_fd = memfd_create(c"mynah-palette", MemfdFlags::CLOEXEC)
        .expect("Failed to create in-memory file");
    ftruncate(&owned_fd, (width * height * 4) as u64).expect("Failed to truncate memfd");
    let ptr = unsafe {
        mmap(
            null_mut(),
            (width * height * 4) as usize,
            ProtFlags::READ | ProtFlags::WRITE,
            MapFlags::SHARED,
            &owned_fd,
            0,
        )
        .expect("Failed to create memory mapping")
    } as *mut u32;

    unsafe { palette::draw_palette(ptr, &state.search_text, (width as usize, height as usize)) };

    let pool = state.shared_memory.create_pool(
        owned_fd.as_fd(),
        (width * height * 4) as i32,
        &state.queue_handle,
        NoopIgnore,
    );
    let buffer = pool.create_buffer(
        0,
        width as i32,
        height as i32,
        (width * 4) as i32,
        Format::Argb8888,
        &state.queue_handle,
        NoopIgnore,
    );
    pool.destroy();

    surface.attach(Some(&buffer), 0, 0);
    surface.damage_buffer(0, 0, width as i32, height as i32);
}

fn render_backdrop(
    surface: &WlSurface,
    viewport: &WpViewport,
    state: &State,
    (width, height): (u32, u32),
) {
    let buffer = state.spb_manager.create_u32_rgba_buffer(0x4444_4444, 0x4444_4444, 0x4444_4444, 0x8888_8888, &state.queue_handle, NoopIgnore);
    viewport.set_destination(width as i32, height as i32);
    surface.attach(Some(&buffer), 0, 0);
    surface.damage_buffer(0, 0, 1, 1);
}

fn render_root(state: &mut State, (width, height): (u32, u32)) {
    state.layer_surface.set_size(width, height);

    render_backdrop(&state.base_surface, &state.base_viewport, state, (width, height));
    render_palette(&state.ui_surface, state, (palette::WIDTH, palette::HEIGHT));

    state.ui_subsurface.set_position((width - palette::WIDTH) as i32 / 2, palette::OFFSET);

    state.ui_surface.commit();
    state.base_surface.commit();
}

fn init() {
    let conn =
        unsafe { Connection::connect_to_env() }.expect("Failed to connect to Wayland server");
    let mut event_queue = conn.new_event_queue();
    let queue_handle = event_queue.handle();
    let global_list = GlobalList::init(&conn, &queue_handle).expect("Failed to init global list");

    let spb_manager = global_list
        .bind_singleton::<WpSinglePixelBufferManagerV1, _, _>(1..=1, &queue_handle, NoopIgnore)
        .expect("Failed to bind single pixel buffer manager");
    let viewporter = global_list
        .bind_singleton::<WpViewporter, _, _>(1..=1, &queue_handle, NoopIgnore)
        .expect("Failed to bind viewporter");

    let layer_shell = global_list
        .bind_singleton::<ZwlrLayerShellV1, _, _>(5..=5, &queue_handle, NoopIgnore)
        .expect("Failed to bind layer shell");

    let _seat = global_list
        .bind_singleton::<wl_seat::WlSeat, _, _>(7..=7, &queue_handle, Data)
        .expect("Failed to bind seat");

    let shared_memory = global_list
        .bind_singleton::<WlShm, _, _>(2..=2, &queue_handle, NoopIgnore)
        .expect("Failed to bind shared memory");

    let compositor = global_list
        .bind_singleton::<WlCompositor, _, _>(6..=6, &queue_handle, NoopIgnore)
        .expect("Failed to bind compositor");
    let subcompositor = global_list
        .bind_singleton::<WlSubcompositor, _, _>(1..=1, &queue_handle, NoopIgnore)
        .expect("Failed to bind subcompositor");

    let base_surface = compositor.create_surface(&queue_handle, NoopIgnore);
    let base_viewport = viewporter.get_viewport(&base_surface, &queue_handle, NoopIgnore);

    let layer_surface = layer_shell.get_layer_surface(
        &base_surface,
        None,
        Layer::Overlay,
        "mynah",
        &queue_handle,
        Data,
    );
    layer_surface.set_anchor(Anchor::Top | Anchor::Left | Anchor::Bottom | Anchor::Right);
    layer_surface.set_exclusive_zone(-1);
    layer_surface.set_keyboard_interactivity(KeyboardInteractivity::OnDemand);

    let ui_surface = compositor.create_surface(&queue_handle, NoopIgnore);
    let ui_subsurface =
        subcompositor.get_subsurface(&ui_surface, &base_surface, &queue_handle, NoopIgnore);

    base_surface.commit();

    let mut state = State {
        running: true,
        kbd_focus_lost: false,
        base_surface,
        layer_surface,
        base_viewport,
        ui_surface,
        ui_subsurface,
        xkb_context: xkb::Context::new(xkb::CONTEXT_NO_FLAGS),
        xkb_state: None,
        search_text: String::new(),
        spb_manager,
        shared_memory,
        queue_handle,
    };

    println!("Mynah is up 🔥");

    while state.running {
        event_queue
            .blocking_dispatch(&mut state)
            .expect("Failed to send dispatch message to event queue");

        if mem::take(&mut state.kbd_focus_lost) {
            state.running = false;
        }
    }
}

fn main() {
    init();
}
