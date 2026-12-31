# Own drawing

`Canvas` is a GDI-shaped 2D drawing surface inside the widget tree; `Viewport` is a texture
the app renders itself with wgpu. Both are ordinary widgets: they clip to their parent, are
covered by menus and dialogs, can be focused, and send messages like any other control.

<img src="images/canvas.png" width="520" alt="A Chart window with a Canvas showing a grid, three colored bars, a diagonal line, two markers and the caption Weekly totals.">

```rust
{{#include ../samples/src/bin/canvas.rs}}
```

## Canvas

`Canvas` records a draw list when the app changes it, then repaints. `Canvas::draw(|d| ...)`
replaces the drawing and requests a repaint; `draw_more(|d| ...)` appends; `clear()` empties
it. The closure runs while recording, not during painting, and must be `'static`; capture
only owned data. Mutating any widget through `ui[handle]` also invalidates layout and
requests a repaint, so an explicit redraw call is not needed.

`Drawing` methods are chainable and use logical pixels from the top-left:

- `fill_rect(Rect, Color)`, `frame_rect(Rect, Color)`, `rectangle(Rect, border, fill)`,
  `color_swatch(Rect, Color, border)`
- `line(Point, Point, Color)`, `pixel(Point, Color)`
- `text(at, text, color)`, `bold_text(...)`, `text_with(at, text, color, font, size, bold)`
- `image(at, &Image)`, `image_stretched(dest, &Image)`,
  `image_part(dest, &Image, source)`
- `edge(Rect, EdgeStyle)` with `Raised`, `Sunken`, `Etched`, `RaisedThin`, `SunkenThin`
- `push_clip(Rect)` and `pop_clip()`

`Ui::text_size(text, bold)` and `Ui::text_size_with(&font, text, size, bold)` measure text
for layout. A `Canvas` with `.auto_size(true)` sizes itself to its drawing. `.color(...)` sets
the area behind the drawing.

### Mouse, keys and pointer input

`on_mouse(Fn(MouseEvent) -> Option<M>)` and `on_key(Fn(&KeyEvent) -> Option<M>)` return a
message or `None` to decline it. `on_resize(Fn(Size) -> M)` reports the laid-out size.

`MouseEvent` has `kind`, widget-local `position`, `buttons`, `modifiers` and `clicks`.
`MouseKind` is `Down(MouseButton)`, `Up(MouseButton)`, `Move`, `Enter`, `Leave`, `Wheel(i32)`,
`HorizontalWheel(i32)`, `WheelPixels { x, y, source }` and `Zoom { delta, phase }`.
`MouseButton` includes `Left`, `Right`, `Middle`, `Back` and `Forward`. Canvas and Viewport
are the widgets that receive right, middle and side-button events; the platform captures a
button from press to release, even when the pointer leaves the widget or window.

`Wheel` and `HorizontalWheel` deliver notched lines. Touchpads and high-resolution wheels
send `WheelPixels` with fractional logical-pixel deltas, and `Zoom` for a pinch. For a
zoomable view, use `ScrollZoom`: `handle(kind, modifiers)` accumulates smooth scroll and
pinch deltas into whole `Zoom { steps }` or `Pan { x, y }` actions. `scroll_zooms(true)`
makes plain smooth scroll zoom for views without scroll bars.

`.cursor(Cursor::Crosshair)` sets the pointer shape and `set_cursor(Cursor::Grabbing)`
changes it at run time without moving the pointer. Named shapes include `Arrow`, `Text`,
`Hand`, `Crosshair`, `Move`, `Grab`, `Grabbing` and resize arrows. Custom bitmap cursors are
not supported.

`.focusable(true)` lets a Canvas or Viewport take keyboard focus. A focused Canvas draws the
dotted focus rectangle over its content. With `on_key`, a Canvas or Viewport receives keys
before menu shortcuts, like a text control, and a declined key still falls through to menus
and the form's `on_key`.

### Drop targets and tooltips

`.on_files_dropped(Fn(&[DroppedFile]) -> Option<M>)` makes the canvas an OS drop target.
`.on_files_dropped_at(Fn(Point, &[DroppedFile]) -> Option<M>)` also gives the drop point in
canvas coordinates. `.on_tooltip(Fn(Point) -> Option<Tooltip>)` supplies per-point rich
tooltips, for example a tooltip for the chart point or list row under the pointer.

### Drop-down panels

`DropDownPanel` is a push button with a drop-down arrow that opens a small popup panel below
it. The content is recorded with the same `Drawing` API; clicks arrive with popup-local
points.

```rust
{{#include ../samples/src/bin/snippets.rs:dropdown-panel}}
```

## Viewport and wgpu

<img src="images/viewport.png" width="428" alt="A Viewport showing a gradient triangle on a dark background inside a window.">

```rust
{{#include ../samples/src/bin/viewport.rs}}
```

A `Viewport` owns a `ViewportRenderer` and shows the texture it renders. bevel calls
`render` when the viewport first appears, when its size changes, and after the app calls
`renderer_mut()` or `invalidate()`; otherwise it reuses the last texture. `ViewportCx` gives
`device`, `queue`, `format`, `size` (device pixels) and `scale` (device pixels per logical
pixel). bevel re-exports the matching wgpu as `bevel::wgpu`.

- `Viewport::new(renderer)` takes the renderer value. `.focusable`, `.cursor`, `.on_mouse`,
  `.on_key`, `.on_resize`, `.animate(bool)` and `.on_frame(Fn(Duration) -> M)` are the usual
  builders.
- `ui[viewport].renderer_mut()` gives a mutable borrow and asks for one new render;
  `ui[viewport].invalidate()` does the same without borrowing the renderer.
- Animation is opt-in: `.animate(true)` with `.on_frame` sends a message before each
  display-rate frame. Stop with `set_animating(false)`. Nothing renders continuously by
  default, so an idle app keeps 0% CPU.
- Multiply coordinates by `cx.scale` when drawing in device pixels. The picture is clipped to
  the widget rectangle.

## Traps

- A Canvas drawing closure is recorded, not re-run each frame. To animate, use a timer or
  `Viewport::animate` and redraw explicitly.
- `Canvas::draw` replaces the whole drawing; `draw_more` adds to the previous drawing and
  accumulates if called repeatedly.
- Mouse positions are relative to the Canvas/Viewport, not the form. Subtract the form client
  origin with `Ui::form_client_origin` when converting to form coordinates.
- `Viewport` uses the texture format bevel passes in `cx.format`; build pipelines with that
  format, not a hard-coded one.
- Images in a Canvas are drawn at their own pixel size with `image`; use `image_stretched`
  for a destination rectangle. Nearest-neighbor sampling keeps crisp pixel art sharp.

Next: [keyboard and focus](keyboard.md).
