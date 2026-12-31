# Bevel Resource Editor

A 2002-era resource editor built from bevel's docking host, tree, design surface, property
grid, data grid, menu designer, standard dialogs and common dialogs, in the shape of the
resource editors bundled with IDEs of the time. The name, layout and every glyph are original;
no product names, icons or screenshots are copied.

```sh
cargo run -p resedit
```

View → Theme switches Classic, XP and Vista; start in another theme with `--theme=xp` or
`BEVEL_RESEDIT_THEME=vista`.

## What it shows

- **The shell**: a 900 × 620 window with File / Edit / View / Insert / Format / Tools / Window /
  Help, a standard toolbar of original 16 × 16 glyphs, a left **Resource View** tree
  (`Project1.rc` → Accelerator / Dialog / Icon / Menu / String Table / Version, with the
  project's items and original per-type glyphs; folders open and close their icons), a
  **Controls** palette below it, a right **Properties** grid and a docked document area. Double-clicking a resource opens its editor in a tab; tabs can be closed and
  reopened from the tree.
- **The dialog editor**: a `DesignSurface` with a real theme frame, a dotted 8 px grid,
  selection and eight sizing handles, drag and resize, Delete, palette click/drag creation and
  Format → Align Left/Right/Top/Bottom, Make Same Width/Height and Center in Dialog. The
  Controls palette is a flat VS.NET-style list (Pointer then each tool, with an original
  16 × 16 glyph, a hot highlight and a pushed selection) that arms click/drag creation. The
  Properties grid edits ID, Caption, Visible, Disabled, Tabstop and Group live on the selected
  control, and the dialog's ID, caption, System menu, Minimize box, Maximize box and Context
  help when nothing is selected; the designed frame and Test Dialog use those style bits (a
  `DS_MODALFRAME` dialog shows close, plus "?" when Context help is on). Ctrl+D shows numbered
  tab-order badges; clicking controls in sequence assigns their order. Ctrl+T (or Format → Test
  Dialog) opens the designed dialog as a real modal bevel window.
- **The string table**: a `Grid` of symbol ID / numeric Value / Caption with in-place editing
  and New String / Delete (`IDS_APP_TITLE`, 103, "Bevel Resource Editor"); the dump writes the
  symbols, and Resource Symbols lists them beside the numeric IDs.
- **The accelerator table**: a `Grid` of ID / Modifiers / Key / Type, plus **Next Key Typed**,
  which moves the focus to a capture canvas and writes the next key combination into the
  selected row.
- **The menu editor**: `MenuBarPreview` with the "Type Here" in-place slots and open drop
  panels; the menu model regenerates the script below it.
- **The version editor**: a two-column Key / Value grid for FILEVERSION, ProductName and the
  rest of the version block.
- **The icon editor**: a 32 × 32 pixel canvas over a 16-color original palette, with a pixel
  grid, painted with the left button.
- **Saving and symbols**: File → Save writes a deterministic resource-script text through the
  standard Save As dialog and the in-memory file system; View → Resource Symbols lists every
  symbol and value in a modal dialog.

## Keys

| Key | Action |
|---|---|
| Ctrl+S | Save the resource script through Save As |
| Ctrl+D | Toggle tab-order mode on the dialog editor |
| Ctrl+T | Test the active dialog as a real modal window |

## Theme fonts
bevel's default `bundled-fonts` feature embeds the free faces from `bevel-fonts`, so this
example sets no fonts and carries no font-loading code. Classic uses bevel Classic Sans;
XP and Vista use the theme's default faces and runtime theme switches bring the right
face with them. The faces are Apache-2.0 and SIL OFL-1.1 with their license texts in
`crates/bevel-fonts/`; see `assets/fonts/README.md` for provenance and rebuild commands.

## Tests

`cargo test -p resedit` drives the app through the harness: the Resource View tree and opening
documents, live property editing, the Format commands, Ctrl+D tab order, the modal Test Dialog,
string insertion/deletion and edits, accelerator edits with a captured key combination, the
resource-script dump, and Classic/XP/Vista snapshots of the dialog editor plus the string table.
`cargo xtask web-test` runs the browser spec.

