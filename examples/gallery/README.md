# Gallery

Every core widget and a small multiline `Memo` on one form, with a scheme and theme switcher.

```sh
cargo run -p gallery
cargo run -p gallery -- my-scheme.ron     # a scheme file to load at startup
BEVEL_GALLERY_THEME=xp cargo run -p gallery   # start in XP (measurement hook; also `vista`)
```

The View menu switches themes (Classic, XP, Vista) and the active theme's schemes; the row
below the menu bar does the same. XP has Luna Blue, Olive Green and Silver; Vista has Aero
Basic. Switching a theme recolors the built-in atlas once and swaps the font family the theme
asks for. Classic is the default and needs no theme data; switching back from XP or Vista
restores it pixel for pixel.

## Theme fonts
bevel's default `bundled-fonts` feature embeds the free faces from `bevel-fonts`, so this
example sets no fonts and carries no font-loading code. Classic uses bevel Classic Sans;
XP and Vista use the theme's default faces and runtime theme switches bring the right
face with them. The faces are Apache-2.0 and SIL OFL-1.1 with their license texts in
`crates/bevel-fonts/`; see `assets/fonts/README.md` for provenance and rebuild commands.

This example enables the `theme-xp` and `theme-vista` theme features and the opt-in
`accessibility` (AccessKit) feature; other examples stay on the default features.

## Tests

`cargo test -p gallery` runs the harness snapshots, including `gallery_xp`,
`gallery_xp_olive`, `gallery_xp_silver`, `gallery_vista` and the check that switching back to
Classic restores the original pixels. `cargo xtask web-test` runs the browser test.
