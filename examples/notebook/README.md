# Bevel Notebook

A SysEdit-style MDI text editor built on bevel's `MdiHost`: four documents open cascaded, each
a real framed child window using the active theme's caption art, frame and buttons.

```sh
cargo run -p notebook
```

Classic is the default; start in XP or Vista with `--theme=xp` or
`BEVEL_NOTEBOOK_THEME=vista`.

## What it shows

- **The MDI client**: a sunken app-workspace area holding framed children with system-menu
  icons and Minimize / Maximize / Close buttons. One child is active; the rest draw their
  inactive captions.
- **Mouse**: drag a caption, resize from an edge or corner, click to activate and raise,
  double-click a caption to maximize or restore, and click the child's icon to open its window
  menu (Restore, Move, Size, Minimize, Maximize, Close, Next; double-click closes the child).
- **Maximized children** lose their frame. The child's icon moves to the left of the menu bar
  and its Minimize / Restore / Close buttons to the right, and the parent caption becomes
  `Bevel Notebook - [Title]`.
- **Minimized children** become 160-pixel icon-title bars along the bottom of the client.
- **Window menu**: Cascade, Tile Horizontally, Tile Vertically and Arrange Icons with Win32's
  geometry, then the numbered child list (a check marks the active child) and
  *More Windows...* once there are more than nine.
- **Keyboard**: Ctrl+F6 and Ctrl+Shift+F6 cycle children, Ctrl+F4 closes the active one.
- **Files**: New adds a document; Open shows a made-up file list in a modal dialog; Save
  reports in the status bar. Dropping a text file from the operating system (or the browser)
  on a document opens it as a new MDI child. Edit → Select All selects the active memo's text;
  Cut, Copy and Paste use the system clipboard through the library (`Ui::set_clipboard_text`
  and `Ui::paste_into`; the sample has no OS file integration).
- **Toolbar**: 23×22 glyph buttons with hints for New, Open, Save, Cut, Copy, Paste and the
  three Window arrangements, in the same native `ToolBar` style as the other examples.

## Theme fonts

bevel is MIT and ships no font data. This example enables `theme-xp` and `theme-vista` and
loads the strikes from `crates/bevel-fonts/fonts/` (`bevel-xp-sans.bvf`, `bevel-ui-sans.bvf`,
`bevel-vista-sans.bvf`, `bevel-caption-sans.bvf`). Native builds search `$BEVEL_FONTS`, the
current directory's `crates/bevel-fonts/fonts/`, the workspace's `crates/bevel-fonts/fonts/`, and the executable's
`crates/bevel-fonts/fonts/` or `fonts/`; a missing family falls back to MS Sans Serif and is logged. The
browser build embeds the same strikes. **Distribution:** shipping the app means shipping the
strikes' licenses (Apache-2.0 for the XP face, OFL-1.1 for the Vista, caption and UI faces);
see `assets/fonts/README.md`.

## Tests

`cargo test -p notebook` drives the app through the harness: cascade and tile geometry,
activation by click and Ctrl+F6, maximizing into the menu bar and restoring, minimizing and
arranging icons, Ctrl+F4, the Window menu's numbered list, check and *More Windows...*, caption
consistency against the main window in every theme, and snapshots of the cascaded Classic/XP/
Vista frames, a maximized child in Classic and XP, vertical tiling and minimized icons.
`cargo xtask web-test` runs the browser spec.
