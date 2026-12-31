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

bevel is MIT and ships no font data. This example enables the `theme-xp`, `theme-vista`
and opt-in `accessibility` (AccessKit) features and loads the strikes from
`crates/bevel-fonts/fonts/`:

The `accessibility` feature is bevel's opt-in AccessKit wiring (gallery is the showcase app);
other examples stay on the default features.

- `bevel-xp-sans.bvf` (XP UI text),
- `bevel-vista-sans.bvf` (Vista dialog/control text),
- `bevel-ui-sans.bvf` (Vista caption and menu text),
- `bevel-caption-sans.bvf` (XP captions).

Native builds look for them in `$BEVEL_FONTS`, `crates/bevel-fonts/fonts/` (the current directory), the
workspace's `crates/bevel-fonts/fonts/` (`cargo run`/`cargo test` from a checkout), and `crates/bevel-fonts/fonts` or
`fonts` beside the executable. If a family is missing the app falls back to MS Sans Serif and
says so in the status line. The browser build embeds the strikes with `include_bytes!` so it
works without a file system.

**Distribution:** an app that embeds these strikes must ship their licenses too. The XP face
is Apache-2.0 (`crates/bevel-fonts/licenses/LICENSE-Apache-2.0-DroidSans.txt`); the Vista and caption faces
are OFL-1.1 (`LICENSE-OFL-1.1-Selawik.txt`, `LICENSE-OFL-1.1-FiraSans.txt`). See
`assets/fonts/README.md` for provenance and rebuild commands.

## Tests

`cargo test -p gallery` runs the harness snapshots, including `gallery_xp`,
`gallery_xp_olive`, `gallery_xp_silver`, `gallery_vista` and the check that switching back to
Classic restores the original pixels. `cargo xtask web-test` runs the browser test.
