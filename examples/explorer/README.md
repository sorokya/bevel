# Explorer

A file-browser demo built from the app widgets: menus, a toolbar with images, an address
combo box, a folder tree, a report-mode list view, a splitter, a status bar, context menus,
message boxes, a Properties dialog and an Options dialog with pages and a scroll box. The
files are imaginary, so the same demo runs everywhere, including the browser.

```sh
cargo run -p explorer
```

View → Theme switches the whole app between Classic, XP and Vista. Classic is the default, so
its first frame and the committed Classic snapshots are unchanged. The switch is reported on
the status bar and in the `explorer` log target, which `cargo xtask linux-ui` and
`cargo xtask desktop-test` assert. Start in another theme with
`cargo run -p explorer -- --theme=xp` or `BEVEL_EXPLORER_THEME=vista cargo run -p explorer`.

Dragging the selected list rows onto a folder node in the tree moves the fake files into it
(a folder dropped into itself shows the move error). This is bevel's in-app drag and drop:
the list is the drag source, the tree a drop target, and the app applies the move in `update`.

## Theme fonts
bevel's default `bundled-fonts` feature embeds the free faces from `bevel-fonts`, so this
example sets no fonts and carries no font-loading code. Classic uses bevel Classic Sans;
XP and Vista use the theme's default faces and runtime theme switches bring the right
face with them. The faces are Apache-2.0 and SIL OFL-1.1 with their license texts in
`crates/bevel-fonts/`; see `assets/fonts/README.md` for provenance and rebuild commands.

## Tests

`cargo test -p explorer` drives the app through the harness (navigation, delete confirmation,
the dialogs, and `explorer_xp`/`explorer_vista` plus the switch back to Classic).
`cargo xtask web-test` runs the browser test.
