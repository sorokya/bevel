# Custom drawing

`Canvas` is for GDI-shaped 2D drawing inside the widget tree; `Viewport` is for GPU content
the app renders itself with wgpu. Both are ordinary widgets: they are clipped by their
parents, covered by menus and windows, and can sit anywhere in the layout.

## Canvas

`Canvas` records drawing commands when the app changes them and repaints. Use
`Canvas::draw` to replace the drawing and `draw_more` to add to it; both take a closure over
`Drawing` with GDI-style calls in the canvas's logical pixels.

```rust,ignore
let gauge = form.add(
    Canvas::new()
        .color(Color::rgb(0xffffff))
        .bounds(8, 8, 220, 120)
        .on_mouse(Msg::Mouse)
        .on_resize(Msg::Resized),
);

// In update, redraw:
ui[gauge].draw(|d| {
    d.fill_rect(Rect::new(0, 0, 220, 120), Color::rgb(0xf0f0f0));
    d.frame_rect(Rect::new(0, 0, 220, 120), Color::rgb(0x808080));
    d.line(Point::new(10, 110), Point::new(210, 20), Color::rgb(0x000080));
    d.text(Point::new(10, 8), "Load", Color::rgb(0x000000));
    d.edge(Rect::new(4, 4, 212, 112), EdgeStyle::Sunken);
});
```

`Drawing` has `fill_rect`, `frame_rect`, `rectangle`, `line`, `pixel`, `text`, `bold_text`,
`text_with`, `image`, `image_stretched`, `image_part`, `edge`, `push_clip` and `pop_clip`.
`EdgeStyle` is `Raised`, `Sunken`, `Etched`, `RaisedThin` or `SunkenThin`. Measure text for
custom layout with `Ui::text_size` (and `Ui::text_size_with` for an app font).

Mouse and key input arrive through `on_mouse(MouseEvent)` and `on_key(&KeyEvent)`, which
return the message to send (or `None`). `on_resize(Size)` reports the layout size. A canvas
with `auto_size(true)` sizes itself to its drawing.

`MouseEvent` carries `kind`, widget-local `position`, the `buttons` held, the `modifiers`
(Shift, Ctrl, Alt and the logo/Command key) and `clicks`. The right and middle buttons are
captured from press to release, so a pan started on the canvas keeps receiving moves and the
release outside the widget and window. `MouseKind::Wheel(lines)` and `HorizontalWheel(columns)`
are notched wheel turns; a touchpad's smooth two-finger scroll arrives as fractional
`MouseKind::WheelPixels { x, y, source }` in logical pixels (positive right and away from the
user), and a touchpad pinch as `MouseKind::Zoom { delta, phase }` (positive zooms in). The
`source` says whether the platform reported a physical wheel, touchpad fingers or momentum
(Wayland and macOS report it; X11, Windows and the browser use `ScrollSource::Unknown`).
Canvas and Viewport take those smooth/gesture events directly instead of accumulating them
into lines, and fall back to wheel lines when no handler is set.

For a zoomable view, use the shared `ScrollZoom` helper instead of handling tiny deltas one
by one: it accumulates Ctrl+scroll and pinch deltas into whole `Zoom { steps }` actions and
leaves plain smooth scroll as `Pan { x, y }` by default (for views with scroll bars). A view
with no scroll bars can make plain smooth scroll zoom by configuring
`ScrollZoom::new().scroll_zooms(true)`; Ctrl+scroll and pinch always zoom.

The pointer shape over a canvas comes from `Cursor` (`Arrow`, `Text`, `Hand`, `Crosshair`,
`Move`, `Grab`, `Grabbing`, resize shapes…). Set it before layout with `.cursor(Cursor::Crosshair)`
or change it at runtime with `ui[canvas].set_cursor(Cursor::Grabbing)`; the window updates even
while the pointer stays still. Every widget also has `.cursor_shape(Cursor)` and
`set_cursor_shape(Cursor)`.

When a canvas or viewport has `on_key`, it gets keys before matching menu shortcuts, like a
text control's editing keys: tool letters (B/E/G/I/S), Ctrl+C/X/V, Ctrl+Z and Esc reach the
focused view inside a dock, and a key its handler declines still falls through to the menu
and the form's `on_key`.

## Drop-down panels

`DropDownPanel` is a push button with a drop-down arrow that opens a popup panel below it.
The panel content is a `Drawing` just like a canvas, supplied with `draw(|d| { … })`, and
clicks inside the panel arrive through `on_click(|point| Msg::… )` with popup-local
coordinates. The popup uses bevel's normal placement and dismissal rules (it flips above near
the bottom edge and closes on Esc, a click outside or focus loss).

## Viewport and wgpu

A `Viewport` owns a `ViewportRenderer` and shows the texture it renders. bevel calls
`render` when the viewport first appears, when its size changes, and after the app calls
`renderer_mut` or `invalidate`; otherwise the last texture is reused. bevel re-exports the
matching `wgpu` as `bevel::wgpu`, so the app's pipelines use the same version.

```rust,ignore
use bevel::{wgpu, ViewportCx, ViewportRenderer};

struct MapRenderer {
    pipeline: Option<wgpu::RenderPipeline>,
}

impl ViewportRenderer for MapRenderer {
    fn render(
        &mut self,
        cx: &ViewportCx<'_>,
        encoder: &mut wgpu::CommandEncoder,
        target: &wgpu::TextureView,
    ) {
        // cx.device, cx.queue, cx.format, cx.size (device pixels) and cx.scale.
        let pipeline = self.pipeline.get_or_insert_with(|| make_pipeline(cx));
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            /* ... clear to the map's background ... */
            ..Default::default()
        });
        pass.set_pipeline(pipeline);
        pass.draw(0..3, 0..1);
    }
}

let view = form.add(
    Viewport::new(MapRenderer { pipeline: None })
        .align(Align::Client)
        .focusable(true)
        .cursor(Cursor::Crosshair)
        .on_mouse(Msg::Mouse)
        .on_key(Msg::Key)
        .on_resize(Msg::Resized),
);
```

Change the renderer from `update` with `ui[view].renderer_mut()`, which also asks for one new
render. `ui[view].invalidate()` does the same without a mutable borrow of the renderer.

For animation, opt in: `Viewport::animate(true)` and `on_frame(|since| Msg::Frame(since))`
send a message before each frame at the display's rate. Nothing renders continuously by
default, so an idle app keeps its 0% CPU.

The [mapper example](../../../examples/mapper/src/main.rs) is a complete Canvas and Viewport
app with a wgpu map renderer, input handling, timers and animation.

Next: [clipboard, drag and drop](clipboard.md).
