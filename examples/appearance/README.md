# Appearance

The Win32 Display Properties → Appearance → Advanced editor, built from bevel widgets: a
sample form on the left (toolbar, tabs, buttons, check and radio boxes, edit, combo, list and
status bar) and the Appearance controls on the right.

```sh
cargo run -p appearance
```

Start in XP or Vista with `--theme=xp` or `BEVEL_APPEARANCE_THEME=vista` (Classic is the
default).

- **Theme** picks Classic, XP or Vista. Each shows its own preset scheme and recolors the
  built-in atlas once; the sample and the editor repaint immediately. The menu-less editor is
  fully keyboard accessible: Tab reaches the theme radios, the item box/list, every colour and
  metric field, the palette, and Load/Save.
- **Item** lists the Classic system colours (`Active Title Bar`, `Menu`, `3D Objects`, …) or
  the active theme's roles. Color 1 and Color 2 take `#rrggbb`; the palette below the fields
  sets Color 1. The second field is disabled for items that have only one colour.
- **Size** edits the five Win98 metrics (window border, title bar, caption buttons, scrollbar,
  menu). Changing one relayouts and repaints at once.
- **Scheme file** is a path plus Load/Save. Save writes `Scheme::to_ron`; Load reads the file
  with `Scheme::from_ron` and shows the error's file, line, column and field in the status bar
  without losing the current scheme. In the browser there is no file system: the RON appears
  in the read-only box so it can be selected and copied, and Save refreshes that box.

## Theme fonts

bevel is MIT and ships no font data. This example enables `theme-xp` and `theme-vista` and
loads `bevel-xp-sans.bvf`, `bevel-vista-sans.bvf`, `bevel-ui-sans.bvf` and
`bevel-caption-sans.bvf` from
`crates/bevel-fonts/fonts/` at startup (`$BEVEL_FONTS`, the current directory, the workspace tree, or
beside the executable); a missing family falls back to MS Sans Serif with a status-line
message. The browser build embeds them with `include_bytes!`.

**Distribution:** anyone shipping this editor with the strikes must ship their licenses:
Apache-2.0 for `bevel-xp-sans.bvf` and `bevel-vista-sans.bvf`, OFL-1.1 for
`bevel-ui-sans.bvf` and `bevel-caption-sans.bvf`. See `assets/fonts/README.md`.

## Tests

`cargo test -p appearance` covers a save/load round trip, editing a colour and the palette,
and snapshots the editor in Classic, XP and Vista (`appearance`, `appearance_xp`,
`appearance_vista`). `cargo xtask web-test` includes `appearance.spec.ts`, which switches all
three themes in Chromium and checks the atlas decode has no console errors.
