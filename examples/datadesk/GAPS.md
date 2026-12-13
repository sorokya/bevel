# Bevel Data Desk: gaps against a 2002 database desktop

The Data Desk recreates the *shape* of the database desktop tools that shipped with the 2002
RAD IDEs: an alias/table tree, a database grid with an indicator column, a navigator, an
object inspector for the current record, and a SQL editor. This file lists what those tools
do that the demo cannot express yet, with a suggested API. It keeps the design rules in
`DESIGN.md`: retained widgets, `Handle<W>`, messages from user actions only, no
`Rc<RefCell<…>>` in app code, no new dependencies, and no per-frame allocation.

## Closed by the new grid

### 1. The database grid itself

**Real behaviour.** A data-aware grid binds to a dataset, shows a fixed title row and an
indicator column, highlights the current row, edits cells in place (text, pick list, check
box), resizes columns, and posts the edit when the user moves to another record.

**Now.** `Grid` has the fixed header and indicator cells, row and cell selection, the dotted
focus rectangle, inline `Edit`/check/combo editors, column and row resizing, both scroll bars
with fixed cells pinned, a virtual cell source (100 000 rows), header-click sorting with the
sort arrow, and `on_select`/`on_edit`/`on_header_click`/`on_column_resized`. The demo owns its
records and applies edits in `update`.

**Still wanted.** A data source that the grid can write back into (the current `on_edit`
message is enough for the demo but a real binding would not copy the record into a
`Vec<Vec<String>>`), per-column formatting (`DisplayFormat`), a lookup column that shows one
field and stores another, multi-row block selection, and a per-cell custom-draw hook (the
virtual source supplies text; an image or owner-drawn cell would need a callback that paints
through `PaintCx`).

### 2. DBNavigator

**Real behaviour.** The navigator moves First/Prior/Next/Last, inserts, deletes (with
confirmation), edits, posts, cancels and refreshes; its buttons enable and disable with the
dataset state, and it takes an optional confirmation prompt and a visible-button mask.

**Now.** The demo's toolbar draws the same ten commands with original glyphs and enables them
from its own browse/edit/insert mode (`ToolBar::set_button_enabled`). It is app-owned, so it
does not need a widget of its own.

**Still wanted.** A reusable navigator widget (it would want a raster button strip, which the
toolbar already is), and a delete confirmation prompt in the demo (a message box is available;
the demo deletes immediately to keep its tests short).

## Window management and data

### 3. Multiple documents and alias management

**Real behaviour.** The database desktop keeps several query/table windows open, each with its
own dataset, and an alias manager edits the connection aliases.

**Now.** One table window: the tree switches the grid's table in place. The theme, menus and
status bar are shared.

**Still wanted.** A `DockHost`-based document area with one grid per open table. M5's dock host
and document tabs already provide the machinery; the demo would need per-document state
(dataset, view, filter, order) behind `Handle`s instead of its single set of fields.

### 4. SQL

**Real behaviour.** The SQL editor runs real queries against a database, with multiple
statements, joins, aggregates and a result grid per statement.

**Now.** A deliberately tiny parser (`src/sql.rs`): `SELECT * [WHERE field = value]
[ORDER BY field [ASC|DESC]]`, applied to the in-memory rows. It is enough to demonstrate the
filter and sort path and is unit-tested.

**Still wanted.** A real query engine is out of scope for bevel; the grid already accepts a
filtered/sorted view, so an app with a real engine only has to supply different cells.

### 5. Rich record editing

**Real behaviour.** Memo fields open a drop-down memo editor, date fields a calendar, and
field validation runs before Post.

**Now.** Text, check and pick-list editors; the app validates nothing (an empty inserted
record can be posted).

**Still wanted.** A per-column editor hook (a widget-provided editor like the combo list) and
a validation callback on `on_edit` before the grid writes an owned cell.
