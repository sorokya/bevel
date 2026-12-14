# Gaps in the resource editor example

- **The resource script is written, not compiled or read back.** File → Open is not wired to a
  parser; the demo's resources are built in `model::demo`. The dump covers dialogs, menus,
  string tables, accelerator tables, the icon reference and the version block, but it is a
  presentation of the model, not a byte-exact compiler input.
- **Binary resources are references.** The icon editor edits a 32 × 32 pixels buffer and the
  dump says `ICON "app.ico"`; there is no `.ico` encoder. bevel's common dialogs move file
  contents as strings, so a real binary provider would need a byte-oriented interface.
- **Dialog metrics are in dialog units in a real `.rc`.** The model stores pixels so the
  Designer's coordinates are the same numbers the Properties grid shows; the dump writes them
  in the same positions with an 8 pt MS Sans Serif font line. Converting to base dialog units
  needs the font's average width, which the demo does not compute.
- **The icon editor is deliberately small.** It has one 32 × 32 image, a fixed original palette
  and no undo, zoom, multi-image icons or transparency editing.
- **Properties editing is a useful subset.** The grid edits a control's ID, caption and four
  flags; style bits, fonts, the dialog's position and control-specific properties are not
  exposed. The menu and version editors edit their text directly rather than through a shared
  property inspector.
- **No undo in the resource model.** Deleting a control, a string, an accelerator or a version
  value is immediate. The dialog editor's drag/resize can be undone only by moving the control
  back.
- **The tab-order badges are small disabled buttons** painted by the design surface, because
  the surface has no per-item overlay hook. The numbers are correct; their chrome is a
  simplification of the tiny numbered boxes the 2002 resource editors used.
- **Save As is the only file command.** Open, recent files and the project file are stubs; the
  in-memory demo file system stands in for a real provider on every platform.
