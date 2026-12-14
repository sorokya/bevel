# Layout

bevel uses explicit layout, not a constraint solver. A widget has `bounds` (position and size
in its parent's logical pixels), optional `anchors`, an `align`, and optionally autosize and
size constraints. The layout pass runs when something that affects it changes — a widget is
added or removed, a form is resized, a font or theme changes — never once per frame.

## Bounds

`bounds(x, y, width, height)` places a widget relative to the parent's top-left corner. For a
child of a form that is the client area (inside the frame and menu bar); for a child of a
`Panel` or `GroupBox` it is that container's client area.

```rust,ignore
let mut form = ui.form().caption("Layout").size(400, 300);
let label = form.add(Label::new("Name:").bounds(8, 12, 60, 14));
let edit = form.add(Edit::new("").bounds(72, 10, 200, 21));
```

Coordinates are logical pixels at 96 DPI. On a 2× display the platform draws at twice the
pixels, but the app keeps writing 96-DPI numbers.

## Anchors

`Anchors` keep a widget's distance to the parent's edges when the parent resizes. The default
is `LEFT | TOP`, which keeps the widget where it was. Anchor to opposite edges to stretch:

```rust,ignore
// Full-width edit box that keeps 8 px at both sides and its height.
form.add(
    Edit::new("")
        .anchors(Anchors::LEFT | Anchors::RIGHT)
        .bounds(8, 10, 200, 21),
);
```

Anchors remember the parent size the bounds were designed for; `set_bounds` resets that, as
in VCL. Anchoring to neither edge in an axis keeps the widget's relative position.

## Align

`Align` docks a widget to an edge and takes its space out of the parent's client area before
the remaining children are placed. The pass runs in creation order and in a fixed edge order:
every `Top` widget, then `Bottom`, `Left`, `Right`, and finally `Client`, which fills what is
left. Anchors do not apply to aligned widgets.

```rust,ignore
let mut form = ui.form().caption("Editor").size(640, 480);
form.add(ToolBar::new().align(Align::Top).bounds(0, 0, 0, 25));
form.add(StatusBar::new().align(Align::Bottom));
form.add(TreeView::new().align(Align::Left).bounds(0, 0, 180, 0));
form.add(Splitter::new());
let editor = form.add(Memo::new("").align(Align::Client));
```

This is the classic arrangement: the toolbar takes the top, the status bar the bottom, the
tree the left edge, the splitter resizes it, and the editor fills the rest. `bounds` for an
aligned widget still supplies the size along the free axis: `Top` and `Bottom` keep their
height, `Left` and `Right` their width.

## Autosize and constraints

`auto_size(true)` asks a widget for its preferred size (a label measures its text, a button
its caption, a toolbar its buttons). `Constraints` clamp the result:

```rust,ignore
form.add(
    Button::new("A very long caption")
        .auto_size(true)
        .constraints(Constraints {
            min_width: 75,
            max_width: 240,
            ..Constraints::default()
        }),
);
```

`Constraints` fields are `min_width`, `min_height`, `max_width` and `max_height`; a maximum
of zero means no limit.

## Nested containers

`Panel` and `GroupBox` are containers: add a widget to their handle and its bounds are
relative to them, and its anchors follow the container's size.

```rust,ignore
let group = form.add(GroupBox::new("Options").bounds(8, 8, 220, 120));
form.add_to(group, CheckBox::new("&Word wrap").bounds(12, 20, 190, 17));
form.add_to(group, CheckBox::new("&Line numbers").bounds(12, 40, 190, 17));
```

## Querying geometry

The UI can report where things ended up, for hit-testing or for placing a popup:
`Ui::widget_rect` gives a widget's rectangle in form-client coordinates and `Ui::form_rect`
gives a form's outer rectangle.

```rust,ignore
if let Some(rect) = ui.widget_rect(button) {
    ui.popup_menu(form, menu, Point::new(rect.x, rect.bottom()));
}
```

Next: [menus, toolbars and commands](menus.md).
