# Bevel Data Desk

A 2002-era table browser built from bevel's data grid: an alias tree, a DBNavigator-style
toolbar, a database-style grid with an indicator column, field properties, a status bar and a
small SQL page. The catalog is made up (a few thousand generated customers, orders and
parts) so the demo runs the same everywhere, including the browser.

```sh
cargo run -p datadesk
```

View → Theme switches Classic, XP and Vista; start in another theme with `--theme=xp` or
`BEVEL_DATADESK_THEME=vista`.

## What it shows

- **The grid** (`bevel::Grid`): a fixed header row and indicator column, 24 px rows with 1 px
  silver lines, whole-row selection, a dotted focus cell, per-column alignment, check and
  combo cells, inline editing, both scroll bars with the fixed cells staying put, and a sort
  arrow from a header click.
- **The navigator**: First, Prior, Next, Last, Insert, Delete, Edit, Post, Cancel and Refresh
  with original 16×16 glyphs. Their enabled states follow the browse/edit/insert mode, and
  Insert draws the grid's `*` insert marker.
- **The panes**: an alias tree on the left, the table on the right, and a `PropertyGrid` of the
  current record's fields. The status bar shows the last action, `Record n of N` and the mode.
- **The SQL page**: a `Memo` with the SQL highlighter; `Run` parses
  `SELECT * [WHERE field = value] [ORDER BY field [ASC|DESC]]` and applies it to the table.
  There is no database behind it: the statement only filters and sorts the demo rows.
- **Menus and themes**: File/Edit/View/Table/Tools/Help, and View → Theme switching the whole
  app between Classic, XP and Vista. Edit → Find (Ctrl+F) opens bevel's common Find dialog and
  searches the visible rows cell by cell, wrapping at the end and moving the grid's current
  cell to the match. The switch is logged to the `datadesk` target as well as the status bar.

## Theme fonts

bevel is MIT and ships no font data. This example enables `theme-xp` and `theme-vista` and
loads the strikes from `crates/bevel-fonts/fonts/` (`bevel-xp-sans.bvf`, `bevel-ui-sans.bvf`,
`bevel-vista-sans.bvf`, `bevel-caption-sans.bvf`). Native builds search `$BEVEL_FONTS`, the
current directory's `crates/bevel-fonts/fonts/`, the workspace's `crates/bevel-fonts/fonts/`, and the executable's
`crates/bevel-fonts/fonts/` or `fonts/`; a missing family falls back to MS Sans Serif and is logged. The
browser build embeds the same strikes.

**Distribution:** shipping the app means shipping the strikes' licenses: Apache-2.0 for the XP
face and OFL-1.1 for the Vista and caption faces. See `assets/fonts/README.md`.

## Tests

`cargo test -p datadesk` drives the app through the harness: the record count, the navigator's
rows and mode-driven buttons, insert/post/cancel, canceling an edit, sorting from a header
click, the SQL filter/order (and a malformed statement), table switching in the tree, the
Find dialog's next-match and wrap-around search, and a snapshot per theme. `cargo xtask web-test` runs the browser spec.

The demo stops at a single table window, a local substring SQL parser and simple cell editors; these limits keep it a widget showcase.
