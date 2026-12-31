# Lists, trees and grids

bevel has four data views. `ListBox` is the simple single-column list; `ListView` is the
Win32 report/icon control; `TreeView` is the hierarchical tree; `Grid` is a full table with
an optional row indicator, header sorting and in-place editing. `PropertyGrid` is the
two-column name/value inspector used by IDE-style apps.

## Mouse wheel

Every scrolling widget uses the same lines-per-notch rule: one wheel notch scrolls three
lines by default (rows in `ListBox`, `ListView`, `TreeView` and `Grid`; text lines in `Memo`
and `PickList`; 8 px lines in `ScrollBox`; one row per notch in a closed `ComboBox`). On
Windows the default comes from the system's `SPI_GETWHEELSCROLLLINES` setting; everywhere an
app can change the app-wide setting with `ui.set_wheel_lines(n)` and read it back with
`ui.wheel_lines()`. The same rule applies sideways to tilt-wheel and horizontal scrolling.

High-resolution wheels and touchpads send fractional or smooth pixel deltas. bevel
accumulates them across events until they form whole lines, so many small deltas add up to
the same distance as one notch. `top_row()` reports the first visible row in `ListBox`,
`ListView`, `TreeView` and `Grid`.

## ListBox

```rust,ignore
let list = form.add(
    ListBox::new()
        .items(["Alpha", "Beta", "Gamma"])
        .with_selected(0)
        .bounds(8, 8, 200, 140)
        .on_change(Msg::Picked)
        .on_double_click(Msg::Opened),
);
```

`on_change` receives `Option<usize>` (`None` when the selection is cleared) and
`on_double_click` the row. `multi_select(true)` adds check boxes; `selected_rows()` reports
them. For large data sets use `virtual_rows(count, |row| text)`: the list asks for the text
of visible rows only.

## PickList

`PickList` is the searchable picker popup: a VS.NET-style "Go to" list or a combo drop-down
with a filter edit at the top. Add it to the form once, give it rows and callbacks, and open
it anchored to a widget rectangle or a point in the form's client coordinates. It keeps the
keyboard focus in its filter edit while open and shows a virtual list of rows with an optional
image (16×16 or 32×32), primary text and optional right-aligned gray detail text.

```rust,ignore
let pick = form.add(
    PickList::new()
        .rows([
            PickRow::new("Wooden sword").detail("Weapon").image(sword_icon),
            PickRow::new("Health potion").detail("Consumable").image(potion_icon),
        ])
        .visible_rows(6)
        .width(280)
        .image_size(16) // or 32
        .on_pick(Msg::Picked) // Fn(usize) -> M: index into the app's rows
        .on_cancel(Msg::Canceled),
);
// In update, anchored to a widget's client rectangle:
ui.open_pick_list_below(pick, open_button);
// or to a point (the list flips above near the bottom of the window):
ui.open_pick_list_at(pick, point);
```

By default the filter is a case-insensitive substring search over each row's primary and
detail text, rerun on every keystroke. For large or custom searches install
`.on_filter(Msg::Filter)` and answer the `String` message by calling `ui[pick].set_rows(...)`
with the already-filtered rows. Only the visible rows are painted, so tens of thousands of
rows stay cheap (10,000 rows filter in a few milliseconds on the CPU; see
[performance.md](../../performance.md)).

While open, Up/Down/PageUp/PageDown/Home/End move the selection, Enter picks it, Esc cancels,
typing edits the filter, the pointer hovers and clicks rows, the wheel scrolls and a click
outside cancels. `set_rows` and `set_row_image` update rows or delayed images while the list
is open without losing the filter or selection. Every setter (`set_rows`, `set_row_image`,
`set_selected`, `set_filter`, `set_visible_rows`, `set_width`, `set_image_size`) is silent, and
`Ui::close_pick_list` closes the popup without sending `on_cancel`.

## ListView

`ListView` rows are `ListItem`s with a caption and per-column `subitem`s. Columns are
`Column`s from the header module; `ImageView`-style images come from an `ImageList`.

```rust,ignore
let mut list = ListView::new()
    .with_style(ListViewStyle::Report)
    .with_images(images.clone())
    .multi_select(true)
    .bounds(8, 8, 400, 200)
    .on_change(Msg::Selected)
    .on_activate(Msg::Open)
    .on_column_click(Msg::SortBy);
for (i, title) in ["Name", "Size", "Type"].iter().enumerate() {
    list = list.column(Column::new(*title).with_width([180, 80, 120][i]));
}
let list = form.add(list);
ui[list].set_items([
    ListItem::new("readme.txt").image(0).subitem("1 KB").subitem("Text Document"),
    ListItem::new("photo.bmp").image(1).subitem("48 KB").subitem("Bitmap Image"),
]);
ui[list].set_selected(Some(0));
```

Styles are `Report` (default), `LargeIcon`, `SmallIcon` and `List`. `set_sort_indicator`
shows the header arrow; `selected_rows` and `selected` report the selection. `set_selected` scrolls
the row into view immediately, and `ensure_visible(row)` does the same without changing the
selection; both are silent. Rows can also carry an image in a subitem column
(`subitem_image`) and a bold caption (`bold`).

`set_images(images)` replaces the image list after construction without rebuilding the rows
or changing the selection or scroll position. Report, list, small-icon and large-icon views
all resolve their rows' existing image indices against the new list; `images()` reads it
back. Setter-only updates are silent, so an app can push a thumbnail into an `ImageList` and
swap the list in place.

`on_hover(|row: Option<usize>| Msg)` reports the hovered row when it changes, and `None`
when the pointer leaves the rows (over the header, scroll bars, empty area or out of the
list). `hovered_row()` reads the same state. Per-row tooltips come from
`ListItem::hint(text)` or `ListItem::tooltip(Tooltip)`; for content built lazily from the
app's model, `tooltip_for(|row| Option<Tooltip>)` is evaluated synchronously when the pointer
rests on the row. A callback `Some` wins over the row's tooltip, then hint, then the list's
own hint. Line wrapping follows `TooltipOptions::max_width`.

`hit_test(point, font, metrics)` returns the row under a widget-relative point, for custom
hit testing. `on_context_menu(|row, point| ...)` reports the row and widget-relative point
when the user right-clicks a row or presses the context-menu key / Shift+F10 with a row
focused. (A form-level `on_context_menu` still takes precedence, as before.)

## TreeView

```rust,ignore
let tree = form.add(
    TreeView::new()
        .with_images(images.clone())
        .show_lines(true)
        .show_buttons(true)
        .bounds(8, 8, 200, 240)
        .on_change(Msg::NodePicked)
        .on_expand(Msg::ExpandNode)
        .on_activate(Msg::OpenNode),
);
let root = ui[tree].add_root(TreeNode::new("Workspace").key("root").has_children(true));
for name in ["src", "tests", "Cargo.toml"] {
    ui[tree].add_child(root, TreeNode::new(name).key(name));
}
ui[tree].expand(root);
```

`TreeNode` carries a caption, an optional gray secondary caption (`.detail("#1")`), an
optional app key, image indices, bold/dimmed state and `has_children` for lazy loading: a
node with `has_children(true)` shows a `+` before its children arrive, and expanding it sends
`on_expand`. The detail text is drawn after the main caption in `gray_text` (or the selection
text color when the row is selected) and is part of the row's label for hit testing and
horizontal scrolling; `set_detail` updates it silently. Use `set_children` to fill it,
`key(id)` and `find(key)` to map back to app data, `selected()`/`set_selected(Some(id))` and
`selected_rows()`/`set_selected_rows(ids)` for the selection and
`on_label_edit` for in-place renaming.

Images are shared in an `ImageList`. It can grow after creation: `ImageList::push(image)`
appends an owned image and returns its index immediately, and `ImageList::add(&image)`
returns the index of a copy. `TreeView::set_images(list)` replaces the tree's list and
`set_node_image(node, index)` (or `set_image(node, Option<usize>)`) swaps one node's icon;
both are silent and keep every node, its expansion state and the selection, so thumbnails
that arrive later can replace row icons in place. `node_image(id)` and `images()` read
them back.

`on_hover(|node: Option<NodeId>| Msg)` reports the hovered node when it changes, and `None`
when the pointer leaves the nodes (or the tree); `hovered_node()` reads the same state.
Node tooltips come from `TreeNode::hint(text)` or `TreeNode::tooltip(Tooltip)`, and
`tooltip_for(|node| Option<Tooltip>)` is evaluated synchronously on hover for rich content
built lazily from the app's model. Precedence is `tooltip_for` when it returns `Some`, then
the node's `tooltip`, then its `hint`, then the tree's own hint. The silently updated
`set_node_hint`/`set_node_tooltip` setters change content for the next hover. Tooltip lines
wrap at `TooltipOptions::max_width` and can include an image (see
[tooltips](widgets.md#tooltips)).

## Grid

`Grid` is the data grid: headers, an optional row indicator, a caret, in-place editors and
sorting hooks. The app owns the data and pushes a rectangular block of strings; the grid
never holds model objects.

```rust,ignore
let grid = form.add(
    Grid::new()
        .row_select(true)
        .bounds(8, 8, 500, 260)
        .on_select(Msg::Selected)
        .on_edit(Msg::CellEdited)
        .on_header_click(Msg::SortBy),
);
ui[grid].set_columns([
    GridColumn::new("Name").with_width(180),
    GridColumn::new("Size").with_width(80).with_alignment(Alignment::Right),
]);
ui[grid].set_cells([
    vec!["readme.txt".into(), "1024".into()],
    vec!["photo.bmp".into(), "49152".into()],
]);
ui[grid].set_selected(Some((0, 0)));
ui[grid].set_sort_indicator(Some((1, false)));
```

`GridColumn` controls width, alignment and edit style (`GridEdit::Text`, `None`, `Check`,
`Combo` or `App`; `.check()`, `.read_only()`, `.combo(...)`, `.app_edit()` and `.with_edit(...)`
are the shortcuts). `set_cells` takes any iterator of rows (`Vec<String>` per row); `rows`,
`cols`, `caret`, `selection` and `set_selected` are the query/setter pair. `set_selected` scrolls the cell
into view immediately (clamping past the end), and `ensure_visible((row, column))` scrolls a
cell into view without changing the selection; both are silent. `on_select` receives
`(row, column)`, `on_edit` `(row, column, text)` and `on_header_click` the column.
`set_insert_row` draws the insert row and `GridRowDetail` supplies an expandable detail row.

A cell can also show an optional `Image` to the left of its text with
`set_cell_image(row, col, Some(image))` (or clear it with `None`; `cell_image(row, col)`
reads it back). The image is drawn at its own pixel size (16×16 is typical), vertically
centered, with a 4 px gap before the text; selected rows draw the image unchanged. The setter
is silent and keeps the selection, caret and scroll position, so background decoders can
fill images in as they arrive. It works for owned and virtual cells. `set_cells` and
`set_virtual_cells` clear the images; inserting or removing a row moves them with the rows.

A cell's text color is set the same silent way with `set_cell_color(row, col,
Option<TextColor>)` (read back with `cell_color(row, col)`). A `TextColor` is a scheme role
such as `TextColor::Role(ColorRole::ErrorText)` or `ColorRole::GrayText`, or an explicit
`TextColor::Rgb(Color)`. Selected cells keep the selection text color, as Win32 does, and a
disabled grid draws `gray_text`; clearing the cells clears the colors and inserting or
removing a row moves them with their rows.

A `GridEdit::App` column (`.app_edit()`) delegates editing to the app instead of starting a
built-in editor. F2, Enter, a double click, a click on the cell's drop button, Alt+Down or
typing sends `on_app_edit(row, col, rect)`, where `rect` is the cell's rectangle in the
**form's client coordinates** — exactly what `Ui::open_pick_list(handle, rect)` expects.
Typing sends `on_app_edit_text(row, col, rect, text)` when that callback is installed (so the
app can open a picker pre-filtered), otherwise it falls back to `on_app_edit`. The grid
draws a combo-style 17 px drop button on the focused or hovered app-editor cell and never
starts an inline editor or sends `on_edit`; the app sets the cell's text and image with the
normal setters after its picker reports a choice.

```rust,ignore
let grid = form.add(
    Grid::new()
        .column(GridColumn::new("Name").with_width(160))
        .column(GridColumn::new("Kind").with_width(120).app_edit())
        .on_app_edit(Msg::OpenKindPicker), // (row, col, rect)
        .on_app_edit_text(Msg::OpenKindPickerFiltered), // (row, col, rect, text)
);
// In update: ui.open_pick_list(pick, rect); after on_pick: ui[grid].set_text(row, col, value);
```

`hit_test(point, font, metrics)` returns the `(row, column)` cell under a widget-relative
point (header, indicator and scroll bars return `None`). `on_context_menu(|row, column,
point| ...)` reports the cell and widget-relative point on a right-click or the
context-menu key / Shift+F10.

## PropertyGrid

```rust,ignore
ui[props].set_rows([
    PropertyRow::category(
        "Appearance",
        [
            PropertyRow::color("Back color", Color::rgb(0xffffff)),
            PropertyRow::bool("Visible", true),
            PropertyRow::choice("Border style", ["None", "Fixed", "Sizeable"], 1),
            PropertyRow::integer("Width", 320, 0, 4096).description("Width in pixels."),
        ],
    ),
    PropertyRow::read_only("Name", "Form1"),
]);
```

`on_change(id, value)` reports edits and `on_activate(id)` the `…` buttons.
`PropertySort::Name` and `PropertySort::Category` give the VS2002 alphabetic and categorized
views; `selected` and `selected_description` query the current row.

The [gallery](../../../examples/gallery/src/main.rs), [explorer](../../../examples/explorer/src/main.rs)
and [datadesk](../../../examples/datadesk/src/main.rs) examples exercise these controls with
thousands of rows.

Next: [docking and MDI](docking.md).
