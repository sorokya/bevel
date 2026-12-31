# Lists, trees and grids

bevel has five data views: `ListBox` (one column), `ListView` (report, icons and list
styles), `TreeView` (hierarchy), `Grid` (a table with editors) and `PropertyGrid` (the
two-column name/value inspector). `PickList` is the searchable popup picker used for
"choose a record" and "go to anything" flows.

All of them are views over data the app owns. The app fills rows or cells, receives user
events as messages, and updates the view with silent setters when its model changes.

## Mouse wheel and scrolling

Every scrolling view follows one wheel rule: one notch scrolls three lines by default (rows
in `ListBox`, `ListView`, `TreeView` and `Grid`; text lines in `Memo` and `PickList`; 8 px
lines in `ScrollBox`). On Windows the default comes from `SPI_GETWHEELSCROLLLINES`.
`ui.wheel_lines()` reads the setting and `ui.set_wheel_lines(n)` changes it. Smooth
high-resolution and touchpad deltas accumulate into whole lines. `top_row()` reports the
first visible row in the list views and the grid.

## ListBox

`ListBox` is a single-column list. `.items(["Alpha", "Beta"])`, `.with_selected(0)`,
`.virtual_rows(count, |row| text)`, `.multi_select(true)`, `.on_change(Fn(Option<usize>) ->
M)` and `.on_double_click(Fn(usize) -> M)`. With `multi_select`, each row has a check box
and `selected_rows()` reports the checked rows. `.headings(rows)`, `.row_indents(...)`,
`.row_images(...)`, `.row_height(px)` and `.picture_column(width)` add section headings,
indentation, small pictures in rows and fixed row metrics.

## ListView

<img src="images/lists.png" width="628" alt="The Library app: a category tree on the left and a filtered report list on the right with Title, Author, Category and Status columns.">

```rust
{{#include ../samples/src/bin/list_tree.rs}}
```

<img src="images/lists-context.png" width="628" alt="The same Library app with the row context menu open over a selected row, offering Toggle read and Open.">

- **Styles**: `ListViewStyle::Report` is the default table; `LargeIcon`, `SmallIcon` and
  `List` are the icon views. `row_select(true)` highlights whole rows.
- **Columns**: `Column::new("Title").with_width(190)` and `.with_alignment(Alignment::Right)`.
- **Rows**: `ListItem::new(caption)` with `.subitem(text)`, `.subitem_image(column, index)`
  (column 1 and later), `.image(index)`, `.bold(true)`, `.checked(bool)`, `.hint(text)` and
  `.tooltip(Tooltip)`. For large data sets `set_virtual_rows(count, |row| ListItem)` and
  `set_count(new_count)` ask for visible rows only.
- **Events**: `on_change(Fn(Option<usize>) -> M)`, `on_activate(Fn(usize) -> M)` on
  double-click/Enter, `on_click(Fn(usize) -> M)` on single click, `on_column_click(Fn(usize)
  -> M)`, `on_hover(Fn(Option<usize>) -> M)`, `on_scroll(Fn(usize) -> M)` and
  `on_context_menu(Fn(usize, Point) -> M)`. The point is relative to the list widget;
  `Ui::popup_menu` wants a form-client point, so convert it with `Ui::widget_rect` minus the
  window frame offset, as `client_point` in the sample does.
- **Runtime**: `set_items`, `set_images`, `set_image(index, image)`, `set_selected`,
  `set_selected_row`, `ensure_visible(row)`, `set_sort_indicator(Some((column, ascending)))`,
  `set_row_checked`, `hit_test(point, font, metrics)`, `selected`, `selected_rows`.

The sample filters the list by rebuilding it with `set_items` in `update`. `ListView` has no
built-in filter or sorting: the app sorts or filters its own rows and repopulates the view.
Sorting needs to preserve the selection by index or key. `set_sort_indicator` only paints the
header arrow.

## TreeView

```rust
{{#include ../samples/src/bin/snippets.rs:tree-build}}
```

The tree in the sample has a `Categories` root with child nodes. `TreeView::new()` takes
`.with_images(ImageList)`, `.show_lines(bool)`, `.show_buttons(bool)`, `.show_root(bool)`,
`.hide_selection(bool)`, `.on_change(Fn(Option<NodeId>) -> M)`,
`.on_activate(Fn(NodeId) -> M)`, `.on_click(Fn(NodeId) -> M)`,
`.on_expand(Fn(NodeId) -> M)`, `.on_collapse(Fn(NodeId) -> M)`,
`.on_context_menu(Fn(NodeId, Point) -> M)`, `.on_hover(Fn(Option<NodeId>) -> M)`,
`.editable_labels(bool)` with `.on_label_edit(Fn(NodeId, String) -> M)`, and `.on_drop(...)`.

- `TreeNode::new(caption)` carries `.key("table:items")`, `.detail("#1")` (a secondary gray
  caption), `.image(index)`, `.selected_image(index)`, `.has_children(true)`, `.bold(true)`,
  `.dimmed(true)`, `.hint`, `.tooltip` and `.renameable(bool)`.
- Add nodes with `add_root`, `add_child`, `set_children(id, children)` and remove them with
  `remove(id)` or `clear()`. `NodeId` stays valid until its node is removed.
- Lazy loading: a node with `has_children(true)` shows a `+` before children exist. Expanding
  it sends `on_expand`; the app answers by calling `set_children(id, children)` once.
- Runtime: `expand(id)`, `collapse(id)`, `is_expanded(id)`, `set_selected(Some(id))`,
  `selected()`, `selected_rows()`, `set_selected_rows(ids)`, `find(key)`,
  `set_node_image(id, index)`, `set_images(list)`, `set_detail(id, text)`, `set_bold`,
  `set_dimmed`, `visible_nodes()`, `top_row()`.

### Tree traps

- There is no visibility filter. To filter, save the selection and expanded keys, `clear()`
  and rebuild matching nodes, then expand and select again with `find(key)`. Expansion and
  scroll position are lost unless the app stores them.
- Every structural call rebuilds the visible row list. Add a large batch of children in one
  `set_children` call rather than calling `add_child` in a loop for thousands of rows. The
  tree paints only visible rows, but `find(key)` is a linear scan; cache `NodeId`s by key when
  lookups are frequent.
- Use the tree's `on_context_menu` for per-node menus; the handler gets the clicked `NodeId`
  and a widget-relative point. Convert the point to form-client coordinates before
  `Ui::popup_menu`, the same way as for `ListView`.
- A double-click toggles expand when `on_activate` is not set; with `on_activate` it opens
  the node instead.

## Grid and PropertyGrid

<img src="images/grid.png" width="708" alt="The Inventory app: an editable grid with Name, Kind, Count and Fragile columns and a selected row, beside a PropertyGrid with Item and Notes categories.">

```rust
{{#include ../samples/src/bin/grid_property.rs}}
```

**`Grid`** is a string table with columns, an optional row indicator, a caret and in-place
editors. `GridColumn::new("Name")` takes `.with_width(px)`, `.with_alignment(...)`,
`.edit(GridEdit)`, `.read_only()`, `.check()`, `.combo(values)` and `.app_edit()`. `GridEdit`
is `Text`, `None`, `Check`, `Combo(Vec<String>)` or `App`; cells are only strings.

- Builders: `.column(...)`, `.header(bool)`, `.indicator(bool)`, `.indicator_width(px)`,
  `.row_height(px)`, `.row_select(bool)`, `.hide_selection(bool)`, `.row_resize(bool)`,
  `.entry_mode(bool)`, `.on_select(Fn(usize, usize) -> M)`,
  `.on_edit(Fn(usize, usize, String) -> M)`, `.on_activate(Fn(usize, usize) -> M)`,
  `.on_header_click(Fn(usize) -> M)`, `.on_expander(Fn(usize) -> M)`,
  `.on_column_resized(Fn(usize, i32) -> M)`, `.on_column_autosize(Fn(usize) -> M)`,
  `.on_context_menu(Fn(usize, usize, Point) -> M)`.
- Data: `set_columns`, `set_cells(rows)`, `set_virtual_cells(rows, |row, col| text)`,
  `set_text(row, col, text)`, `set_cell_image(row, col, Some(image))` (the sample puts a small
item icon beside each Name),
  `set_cell_color(row, col, Some(TextColor::Role(ColorRole::ErrorText)))`,
  `set_cell_hint(row, col, Some(text))`, `insert_cells(row)`, `remove_cells(row)`,
  `set_insert_row(Some(row))`, `set_row_details(GridRowDetail { .. })`.
- Selection and scrolling: `set_selected(Some((row, col)))` scrolls into view silently;
  `select_range(start, end)` selects a block; `ensure_visible((row, col))`;
  `caret()`, `selection()`, `cell_bounds(row, col)`, `hit_test(point, font, metrics)`.
- Spreadsheet entry: `.entry_mode(true)` makes Tab move between cells (skipping read-only
  columns), Enter commit and move down, and Tab past the last cell or Down on the last row
  call `on_append_row`; `.on_append_row_with`, `.on_insert_row`, `.on_duplicate_row`,
  `.on_move_row` and `.on_escape` handle the row commands and Esc.

`GridEdit::App` delegates editing to the app: F2, Enter, double-click, the drop button,
Alt+Down or typing sends `on_app_edit(row, col, rect)` with the cell rectangle in
form-client coordinates, or `on_app_edit_text(row, col, rect, text)` when that callback is
installed. Open a `PickList` with `ui.open_pick_list(pick, rect)` and write the chosen value
back with `set_text`/`set_cell_image`.

`PropertyGrid` shows named rows grouped by category. `PropertyRow::text`, `integer(name,
value, min, max)`, `bool`, `choice(name, options, selected)`, `color`, `set`, `ellipsis`,
`picture`, `multiline`, `read_only` and `category(name, rows)` build rows. Modifiers:
`.description(text)`, `.category_of(name)`, `.default_value(Value)`, `.image(Image)`,
`.spin()`, `.dialog()`, `.id(PropertyId)`, `.child(...)`, `.children(...)`, `.expanded(bool)`.
Runtime: `set_rows(rows)`, `set_value(id, value)`, `set_selected(id)`, `expand(id, bool)`,
`set_sort(PropertySort)`, `set_name_width(px)`, `set_description_visible(bool)`,
`on_change(Fn(PropertyId, Value) -> M)`, `on_activate(...)`, `on_select(...)`.

### Grid and PropertyGrid traps

- A virtual `Grid` never writes an edited value back. In `on_edit(row, col, text)`, update
  the app's data and call `set_text` (or `set_cells`/`set_virtual_cells`) so the display
  changes.
- Set an explicit `.id(PropertyId::new(n))` on rows when their order changes. Rows without an
  id use their position, and selection/expansion then point at the wrong row after a
  rebuild.
- The app owns sorting. `set_sort_indicator(Some((col, ascending)))` only draws the arrow.
- `PropertyKind` has no custom editor hook. An ellipsis or color-dialog row sends
  `on_activate(id)`; open your own dialog and write the value back with `set_value`.
- Grid cells are strings; use `set_cell_image` for a small icon and stay in a real widget
  when cells need rich controls.
- `Grid::on_context_menu` and `TreeView::on_context_menu` also report a widget-relative
  point; convert it before `Ui::popup_menu`.

## PickList

<img src="images/picker.png" width="300" alt="The searchable picker opened below a button: a filter box and five rows with colored icons, book titles and right-aligned categories.">

```rust
{{#include ../samples/src/bin/pick_list.rs}}
```

`PickList` is a zero-size controller widget added to the form once. Its popup has a filter
edit and a virtual list of rows. `PickRow::new(text)` takes `.detail(text)`, `.image(Image)`
and `.heading(text)` (a non-selectable section heading). Builders: `.rows(...)`,
`.visible_rows(n)`, `.width(px)`, `.image_size(16 | 32)`, `.with_placeholder(text)`,
`.with_empty_text(text)`, `.on_pick(Fn(usize) -> M)`, `.on_cancel(M)` or
`.on_cancel_with(...)`, and `.on_filter(Fn(String) -> M)` for app-side filtering.

Open it with `ui.open_pick_list(handle, rect)` (anchored to a form-client cell rectangle),
`ui.open_pick_list_below(pick, widget)` or `ui.open_pick_list_at(pick, point)`. While open,
typing filters by default with a case-insensitive substring search over primary and detail
text. Up/Down/PageUp/PageDown/Home/End move, Enter picks, Esc cancels, the wheel scrolls and
a click outside cancels. `set_rows`, `set_row_image`, `set_selected`, `set_filter` and
`Ui::update_pick_list` are silent. `Ui::close_pick_list` closes without `on_cancel`.

### PickList traps

- The `usize` passed to `on_pick` is the row's index in the app's original rows, not in the
  filtered list.
- The widget draws nothing until opened; leave it visible and enabled so it can hold focus
  for its popup.
- After closing, restore focus to the control that opened it with
  `ui.focus_widget_id(previous.id())`; otherwise focus can stay on the hidden popup.
- Use `on_filter` and `set_rows` when the dataset is large or the search is custom; the
  built-in substring filter runs on every keystroke over the rows you passed in.

Next: [docking and MDI](docking.md).
