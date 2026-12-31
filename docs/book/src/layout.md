# Layout

bevel uses explicit layout. A widget has bounds, optional anchors, an alignment, autosize and
size constraints. A layout pass runs when something that affects layout changes: a widget is
added or removed, a form resizes, the font or theme changes. It never runs once per frame.

<img src="images/layout.png" width="648" alt="The layout example: a toolbar on top, a tree on the left, a splitter, a find group box, a memo and a status bar.">

```rust
{{#include ../samples/src/bin/layout.rs}}
```

## Bounds

`bounds(x, y, width, height)` places a widget relative to its parent's top-left corner. For a
child of a form that is the client area (inside the frame and menu bar); for a child of a
`Panel`, `GroupBox` or `ScrollBox` it is that container's client area.

Coordinates are logical pixels at 96 DPI. On a 2× display the platform draws at twice the
pixels, but the app keeps writing 96-DPI numbers.

A top-level form's `.size(width, height)` is its outer size including the frame and menu bar.
`.client_size(width, height)` asks for a client area and lets the frame add its borders;
that is usually what fixed dialogs need.

## Anchors

`Anchors` keep a widget's distance to the parent's edges when the parent resizes. The
default is `LEFT | TOP`: the widget keeps its position and size. Give opposite edges to
stretch an axis:

- `LEFT | RIGHT` stretches width and keeps the margins.
- `TOP | BOTTOM` stretches height.
- `ALL` stretches both.
- Anchoring to neither edge in an axis keeps the widget's relative position in that axis.

Anchors record the parent size the bounds were designed for. `set_bounds` resets that
reference, as in VCL, and `FormBuilder::size` resets it for widgets already added. Set the
form size before adding widgets, or call `set_bounds` after resizing.

In the example, the edit box in the group box is anchored left and right, and the memo is
anchored `ALL`, so both follow the window's width and the memo grows with its height.

## Align

`Align` docks a widget to an edge and takes its space from the parent's client area before
the remaining children are placed. The pass always processes edges in this order:

1. `Top`
2. `Bottom`
3. `Left`
4. `Right`
5. `Client` (fills what is left)
6. `None` (ordinary bounds and anchors)

Within one edge class, creation order decides. `Top` and `Bottom` keep their height and fill
the width; `Left` and `Right` keep their width and fill the remaining height. Aligned widgets
ignore anchors. A hidden aligned widget takes no space.

The example places the toolbar at the top, the tree at the left, a `Splitter` after the tree
and the right panel as `Client`; the status bar is added at the bottom. The layout order puts
the bottom bar before the tree and the client even though the status bar is created later.

`Splitter::new()` is 3 px, aligned left and resizes the aligned widget before it. It has
`.min_size(30)`, `.grip(bool)` and `.auto_snap(bool)`.

## Autosize and constraints

`.auto_size(true)` asks a widget for its preferred size: a label measures its text, a button
its caption, a toolbar its buttons and font. `.constraints(Constraints { min_width,
min_height, max_width, max_height })` clamps the result; zero maximum means no limit.

A `ToolBar` sizes its height from its buttons, but its width follows the form because it is
aligned `Top`. Tool buttons that have no image need `.show_captions(true)`; otherwise they
draw blank. Toolbar captions are plain text and do not parse `&` mnemonics.

## Containers

- `Panel` is a plain container with an optional bevel and caption. `.bevel_outer(Bevel::None)`
  removes the default raised edge, as in the example's right panel. `.field(true)` paints a
  sunken field frame.
- `GroupBox` draws a framed caption and places children below the caption inside the frame.
  `.framed(false)` removes the frame but keeps the caption for accessibility.
- `ScrollBox` has a sunken border and automatic vertical and horizontal scroll bars. Its
  content extent comes from the child rectangles. `.fill_viewport(true)` keeps `Align::None`
  children at least viewport-sized; `.scroll_position()` and `.set_scroll_position(Point)`
  read and set the scroll offset silently.
- `PageControl` and `TabSheet` make property pages; `TabControl` is the simple tab strip.
  See [widgets](widgets.md#tabs-and-pages).

Children of a container use that container's coordinates and anchors. `form.add_to(group,
widget)` adds a widget to a container and returns its handle.

There is no flow layout, grid layout or margin/padding container yet. Rows of controls use
explicit bounds; reflow on resize uses anchors, align or app code in `on_resize`. That is a
deliberate limit of the current API.

## Querying geometry

`Ui::widget_rect(handle)` returns a widget's rectangle in form-client coordinates.
`Ui::form_rect(form)` is the form's outer rectangle and `Ui::form_client_origin(form)` is the
client area's origin on the desktop. `Ui::form_child_rects(form)` lists direct children's
accessible names and client-relative rectangles for layout tests.

## Traps

- Calling `form.ui()` while the builder is alive, or finishing the form first; see
  [how an app is built](how-an-app-is-built.md#form-building-and-borrowing).
- Setting `.size(...)` after adding widgets resets their anchor reference.
- `Align` applies in edge order, not only creation order. A `Client` widget added before the
  `Bottom` status bar still stops above the status bar.
- `Panel` and `GroupBox` children are positioned inside the container's client area, not the
  form's.
- A `ToolBar` without images draws blank buttons until `.show_captions(true)` or `.image(i)`.

Next: [widgets](widgets.md).
