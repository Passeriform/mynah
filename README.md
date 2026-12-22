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

# Drawing to a surface

## Draw Structure

I'm trying to go for immediate-mode rendering so I want to prepare a buffer from the pipeline which can then be written into like a normal file. Memfd can handle the creation of an in-memory file and the file handle can then be used to provision the `WlShmPool`. A buffer created in this pool can then be written to and will be used by the compositor to draw on screen.

With this setup, it gives me a simple "canvas" to write into and the compositor will take care of the rendering bits.

For now I'll park additional anti-screen tearing stuff like double buffering and frame synchronization which will be needed later when introducing `wgpu` for instance.

With the draw loop configured, I can pull a raw pointer (sorry Rust) and just write into it pixel by pixel the values I want.

## Drawing Pixels

I've chosen Argb8888 as the pixel format in my buffer, so every 32-bits will count as 1 pixel (8-bits for each channel). This gives me 0x00-0xFF per channel. I can simply `0xCC17_1717` and that corresponds to `#171717CC` (if you speak CSS).

The main problem with this is that the entire buffer is laid out in 1d byte sequence with every 4byte as a demarcation for the next pixel. There is no concept of rows, columns. So I have to invent it.

The limitation I've put on myself for this is that I can create abstractions as long as they don't allocate anything on the stack or on the heap. Ideally I want to go over the entire buffer and write it one-shot. But for my own sanity and due to the complication of the limitation, its better to go pass-by-pass drawing each layer of each UI element.

For example, a textbox with border will have the following layers drawn in subsequent passes:
- Border (a full rectangle under-paint)
- Background (overlay value replacement in the buffer)
- Text (overlay font bitmap/raster-of-vector)

This also introduces a slight inconvenience that I'll park for now, which is alpha channel mixing. I'll first replace the pixel values outright, but since I know how alpha channel will work, I can design around it.

## Rendering Rectangle

This is truly the "Hello Triangle" of this project. By taking a raw pointer and creating sliced iterator I was able to run a full loop of writing pixel values to the buffer. As expected, it was not much hassle. Mainly working with the different sizing values and casting between them is the major issue at this point (`u32`, `i32`, `usize`). But I'm resorting to keeping `usize` for now, although I've not been able to trace in my mind if this'll cause issues on 32-bit machines.

If required, I'll change everything to `u32`. Anyways the wayland pipeline is very particular about the sizing. I might as well adopt it.

## Borders

This also worked out pretty well. Although something that usually doesn't strike immediately is the cross-dependency of the element's render pass on the border pass. Since borders are decorative, they don't really conceptually land as first-in-line-to-be-drawn items. But from a single-pass layout perspective, borders are really the primary element to look out for. The render-pass for the actual element depends on the offset so as to not draw over the already-rendered border.

To figure this out cleanly. I've resorted to use `skip`+`take` combo (for now). The render pass of the element body accepts this offset from a const value but if I were to make it generic, it can be passed by the previous render-pass.

## Pretty Pipeline

The longer I look at the collection of `filter_map`(s) the more I think that I'm just creating a pipeline here. It doesn't help that Rust is good with functional-like programming with iterators.

So I'll bite the bullet. I've made a small abstraction for my sanity: a `Drawable` trait, that extends `Iterator<&mut [T]>`. Dangerous if consumed outside of this context. I'm not taking responsibility for there being a 2-D padding method on your normal iterators.

I've added `pad` method to take care of earlier border peculiarity. It abstracts the `skip`+`take` `filter_map`(s). The way it works is first it skips the padded-out rows and then takes all the rows until it hits the last non-padded row. Then for each selected row it slices and returns a sub-slice in the middle of the padding. Pretty simple. 

## Rounded Corners

I'm very excited about this. I finally get to do some school-level math.

For rounding corners of rectangle, the idea is to add a quarter of a circle and keep all pixels that fall within the circle as part of render (skip the ones that fall out of the circle).

For the duration of this exercise, there is a problem with how screen-space works. Positive Y axis in math is opposite to positive Y axis (row-axis) in screen-space.

So for this whatever would be applicable to a rectangle on a graph is flipped on Y-axis. The effect of this is simply a labeling change. It becomes irrelevant after a result collapsing trick.

From the equation of circle:

    (x - h)² + (y - k)² = r²        ; (h, k) as center

Assuming origin at the corner of the rectangle `(±h, ±k)`, the equations become,

    x = r ± √ (-y² + 2ry)       [Center at (r, r); Bottom-Left Corner]
    x = -r ± √ (-y² + 2ry)      [Center at (-r, r); Bottom-Right Corner]
    x = r ± √ (-y² - 2ry)       [Center at (r, -r); Top-Left Corner]
    x = -r ± √ (-y² - 2ry)      [Center at (-r, -r); Top-Right Corner]

Now that we have our value of `x` (column) in relation to a given `y` (row -> from iterator). Taking the case of the top-left corner, any `x'` value less than the one from the equation (`x`) can be skipped/discarded and the ones greater than `x` can be colored as expected.

Doing this gives us a nice rounding on the rectangle.

There is one more optimization that I wanted to do here. Looking at all the 4 equations, its difficult/tedious to figure out which one needs to be applied at what point. Mainly due to the fact that our buffer iterator is a linear pixel-by-pixel scanner which doesn't have context on what came before it.

To work with it, either the single iterator has to keep track of things (make a fold) or we can switch how to think of this problem.

Going back to the drawing board, the blind-spot was that we were concerned about corners, when really its the pixels that need to make the decision. So switching to a linear scanner thinking:

For every `y` (row), we first need to skip (`x'`) amount of pixels, then we need to collect the pixels inside the rectangle (`x''`) and finally we need to skip another time at the end of the row (`x'''`).

These three sections can be thought of separately.

---

For `x'`, we skip the current pixel if

    x' < r ± √ (-y² - 2ry)

and since, `r + √ (-y² - 2ry)` would give us a large value which would be the other end of the circle on its axis (inside the rectangle), we simply need,

    x' < r - √ (-y² - 2ry)

At this point, we also know that `y` is always going to be positive in screen-space (or negative in XY plane), so the decision becomes:

    x' < r - √ (2ry - y²)

    =>  x' < r - √ (y(2r - y))

---

For `x'''`, since the rounding will be uniform, the decision taken for `x'` can be taken for `x'''` as well

---

For `x''`, we split the rounded rectangle where the rounding becomes flat. This gives us three parts:

a) the distance between the start and the edge of the new rectangle
b) the width of the new rectangle
c) the distance between the farther edge of the new rectangle and the end of the rounded rectangle

So the pixels to be taken are from `a + b + c`, where,

    a = r - x ; length apart from x itself (distance from the axis)
    b = w - 2r ; where `w` is width of the original rectangle and `r` is border-radius
    c = r - x ; same on the farther side

    =>  length = a + b + c 
    =>  length = r - x + w - 2r + r - x
    =>  length = w - 2x

The way you created slices from iterator is by using the `slice[start..end]` syntax.

So,

    end = start + length = x + (w - 2x)

    =>  end = w - x

In code,

```rs
let start = radius - (row_idx * (2 * radius - row_idx)).isqrt();
let end = width - start;
```

This covers the top-left and top-right border radius.

Following were simply matter of optimizing the previous outcome:

- Looking at bottom corners, we need to do the same thing, just the Y-axis changes. We can put the Y-axis at `h - r` where `h` is height of the original rectangle and `r` is border-radius.
- Looking at the middle of the rectangle, we can skip those rows entirely.

**Formally, we can skip all rows for which the distance from the "nearest horizontal edge" exceeds the border radius.**

We can also collapse the conditions of both top and bottom edges by computing `row_offset` for each row as:

```rs
    let idx_offset = if row_idx < radius {
        row_idx
    } else {
        height - row_idx - 1
    };
```

> [!NOTE]
> We can also do some shenanigans with min and absolute value or taking the distance from the middle of the rectangle to make the math pretty but that won't translate as well to code. So I'm not gonna do allat.

Summing up,

    if y >= r && y <= h - r
        range(y) = slice
    else
        if y < r
            idx_offset = row_idx
        else
            idx_offset = height - row_idx - 1

        start = radius - (idx_offset * (2 * radius - idx_offset)).isqrt()
        end = width - start

        range(y) = slice[start..end]

> [!NOTE] While working on this, I found myself stuck at finding the word for the region enclosed within two concentric circles. After 4 hours I found it randomly on a Google image search. Its Annulus. Thank you very much.

## Overdraw Bug

After writing this out for hours I could not figure out this bug where my second element in the buffer (which has an offset was not rendering fully). Turns out I just need to read the code that I've written sometimes. I was creating mutable chunks based on element-desired `height` passed from the caller and then calling `skip(offset)` on the resulting chunks to skip rows. Turns out I was using the same height as a limiter on the actual iterator as well. So the iterator would go from `offset` to `height` instead of `height + offset`. This required a change in how I was creating the buffer. So now, buffer is a first class parameter in the construction of the iterator itself while also skipping those parts for further functions down the chain.

This is also an elegant solution, because offset becomes a property of buffer initialization directly instead of being tied to configuration of the pipeline.

## First Refactor (What is Love. Baby You're Hurting Me Ow Ow Ow)

Its bittersweet. As much as I like a WYSIWYG draw loop, I have to admit, this shit will make zero sense if I take a month off of this project. So in the spirit of the holidays, I've decided to do a little itsy bitsy refactor.

I still will hold my hand on the limitation. So only abstracting what is understandably a proper logical encapsulation.

A bit higher into that logical space, the breakdown looks something similar to this:

    1. Create iterator from raw pointer
    2. Slice the iterator only for the element
    3. Reduce it further for each layer of the element
    4. Pick pixels to draw
    5. Draw on pixels

Holistically, only step 3 & 4 are actually the juicy bits in this loop. Everything around it is what **needs** to be done for these steps to remain "pure".

Additionally, since the pointer is actually created in step 1, every layer in step 3 demands a new iterator over it (since layers can be overlapping).

So ideally the control of demanding for an iterator should be with step 3.

Updating the flow with this mental model:

    1. Request new iterator for layer
    2. Slice the iterator for the element + layer
    3. Pick pixels to draw in the layer
    4. Draw on pixels

For requesting a new iterator, the main arguments required are element offset (should be kept on top-level of the pipeline) and element dimensions (can be either top-level or element-level).

It'd also be really nice if I could configure how much offset to reserve for a particular instance of an element (regardless of how many times the internal layers request it).

I'm an avid functional Kool-Aid drinker. I see an opportunity to spasm about currying, I take it.

### Ze Plan (Functional Abstraction on Imperative Operations)

I can prepare a closure with configurable values for offset and dimensions and pass that as sort of an `init` function for internal layers to call whenever they want to create the new iterator. The configuration for offset and dimensions can still sit on top-level but it'll be used when `init` closure is actually called.

Rust has `Fn` as its first-class function as a trait. So I can convert my element renders into generic which expects an `init` argument which will be a closure that implements `Fn` and returns me the iterator required.

The main challenge here is to never allocate anything. So everything here is going to be "cached" operations on iterator, or rather a prepared chain of methods already pre-called within the `init` method.

With this, the elements can also get rid of additional `offset` that was being passed into them, which really should be the concern of the top-level caller as the "positioner" rather than element (It's my opinion. My opinion is correct).
