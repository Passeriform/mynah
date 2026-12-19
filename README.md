# What and Why

Command palette is the carcinization equivalent of UI. Everything will eventually converge into `Ctrl/Cmd + K`.

To follow the theme, I'm writing it written in Rust as well.

I'm building it with minimal tool-belt. I've put a bunch of restrictions on what I'm allowed to do here:

- Minimal abstraction: I'm not allowed to abstract constructs. That means no wrapper structs, no common binding functions, no wrapped states.
- Minimal dependency footprint: I'm only allowed to use dependencies that have minimum transitive dependencies and small size footprint.
- Minimal runtime memory footprint: If something can be done without allocation, I must do it as such.
- As close to memory as possible: If something can be done by pointer shenanigans, it should be done as such. 
- Minimal SLoC: The libs are powerful enough. I have to un-invent the wheel.
- High performance: I have to stick to making whatever I've made as performant as possible. I'll add benchmarking once animations and shaders come into picture.
- Optional hygiene: I'm allowed to spill code spaghetti and have to hold myself from refactoring things out. 
- Optional safety: Ironically, I'm allowed to escape the bounds of safe-Rust to do things that would "shoot my feet".

It may or may not lead to interesting/frustrating compromises. But I'll try to stick hard to make it as performant as possible.

But this will be a toy for my own operation. Please use at your own risk. You have been **WARNED**.

# Info Dump

- All protocol objects needs to be requested from `GlobalList` using `bind_singleton` *(common)* or `bind_specific` *(rare)*.
- `EventQueue` is the Kafka *(fml)* of wayland. Need to explore different types of queueing that can be done and when to use them. This shit is Arc + Mutex'd so thread-safe *(Send + Sync)* and synchronized. Have fun.
- `WlShm` is shared memory out of which `create_pool` creates a one-time thick *SLAB* of `WlShmPool` for client/server zero-copy (single-`mmap`) use. Arena allocators spruce up in places where I'd never expect. Beautiful. No comment.
- `WlBuffer` is metadata for interpreting the raw bytes of the frame data file.
- A file (or rather a descriptor) is needed to share data frames. This is the "actual" data that gets used in compositor. Other abstractions are simply interpretation semantics. **HERE LIES THE GOLD BABY**.
- `WlCompositor` is like a provisioner for surfaces and regions. Any "renderable" requires a primitive to be provisioned by the compositor first.
- `WlSurface` is a primitive interface and every other kind of surface is a specific role assigned to it. Following are some types. Details further below:
    - `ZwlrLayerSurfaceV1`
    - `XdgTopLevelSurface`
    - `XdgPopupSurface`
    - `XdgSurface`
- `WlSeat` is a combination of keyboard, mouse, pointer, other IMEs, etc. To interact with UI a seat must be requested. *Anakin's fury was justified*.
- Interface versioning => No definite source of truth as of yet but I'll find it eventually
- `WlBuffer` when mapped to a `WlSurface` that's larger than its span, expands based on `baseSize` and behaves like a multiplier on the buffer. In short, small buffer + big surface = **FILL**.
- Wayland allows for `udata` in bindings. This is to avoid globals. If application needs a state, pass it in the binding and use in callbacks.

## Surface Types

### WlSubsurface

- Punch-hole surface embedding with differential frame-rate/processing system rendering
- Inverted scene-graphing mapper that can position two surfaces in logical hierarchy
- Exposes positioning semantics for some reason. Can be used to tweak where to place on its parent. Weird, but I shall not digress until required.
- **[IMPORTANT]** Pointer-events are handled separately. Events don't bubble to parent surface. `ENTER` in subsurface will issue `EXIT` in parent surface. 
- **[VERDICT]** Only use when embedding separate rendering contexts (OpenGL, Vulkan, WGPU, etc)

### ZwlrLayerSurfaceV1

- Extended surface type given by wayland-protocols-wlr
- Consider them only to be used as part of the modular desktop ideology.
- **[IMPORTANT]** Pointer-events pass through it for some reason (Still need to explore why exactly that happens).
- **[VERDICT]** Don't use for things that require interaction based presence semantics. Only keep for "PERSISTENT" desktop items. 

## Comparisons:

### ZwlrLayerSurfaceV1 vs XdgPopupSurface:

- Use ZwlrLayerSurfaceV1 for persistent components, XdgPopupSurface is short-lived.

| - | ZwlrLayerSurfaceV1 | XdgPopupSurface |
| :---: | --- | --- |
|   **Lifecycle**   |   Zwlr lifecycle needs to be controlled                                                   |   XdgPopup can be dismissed natively                                |
|   **Ownership**   |   Zwlr is top-level                                                                       |   XdgPopup needs to be tied to an XdgTopLevel surface               |
|   **Positioning** |   Zwlr uses `get_layer_surface` to give "layer" surface that can be used for positioning  |   XdgPopup requires a XdgPositioner                                 |
|   **Seat**        |   Zwlr has implicit `set_keyboard_interactivity` like top-level window                    |   XdgPopup has imperative `grab` for keyboard focus stacking        |
|   **Clipping**    |   Zwlr sits on global z-index and can breach exclusive zones                              |   XdgPopup inherits clipping and exclusivity rules from its parent  |

### ZwlrLayerSurfaceV1 vs XdgTopLevel
    <TBD>

### State vs UData

- Use `State` for *effectively* global state management in lifecycle.
- Use `UData` for attaching metadata to specific objects. 
