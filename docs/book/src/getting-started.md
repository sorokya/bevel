# Getting started

bevel is a Rust GUI library for apps that look and behave like 2002-era Win32 programs. It
draws its own window frames, controls and themes, runs on Windows, macOS, Linux (X11 and
Wayland) and in the browser through WebAssembly. Its default `bundled-fonts` feature embeds
the free faces for the compiled-in themes so a small app draws text out of the box; an app
can replace them with its own licensed strikes or turn them off with `default-features =
false`.

**bevel is early software.** The API is incomplete and will change. The crates are not
published yet, so the examples in this repository are the best starting point.

## Requirements

- Rust 1.88 or newer (the crate's MSRV).
- On Linux, the usual winit/wayland/X11 development packages.
- For a browser build, the `wasm32-unknown-unknown` target:

  ```sh
  rustup target add wasm32-unknown-unknown
  ```

  Install [binaryen](https://github.com/WebAssembly/binaryen) for `wasm-opt`, or point the
  `WASM_OPT` environment variable at it.

## Run an example

The quickest way to see bevel is the counter in `examples/hello`:

```sh
cargo run -p hello
```

Other useful examples:

```sh
cargo run -p gallery     # every widget, with the Classic/XP/Vista switcher
cargo run -p explorer    # menus, toolbar, tree, list view, splitter, status bar
cargo run -p mapper      # Canvas and Viewport custom drawing, tasks and timers
cargo xtask web --serve  # build for the browser, serve on http://127.0.0.1:8080/
```

`cargo xtask web --serve` serves the default example (`hello`); pass
`--example gallery` to serve another one.

## Starting an example in a theme

Besides `gallery`'s `BEVEL_GALLERY_THEME` measurement hook, every theme-carrying example
accepts the same start-up theme: `--theme=classic|xp|vista` (the aliases `98`/`2000`, `luna`
and `aero` work too), or the matching `BEVEL_<APP>_THEME` environment variable, for example:

```sh
cargo run -p explorer -- --theme=xp
BEVEL_WORKBENCH_THEME=vista cargo run -p workbench
```

Classic remains the default, so a plain run and the Classic snapshots stay unchanged.
`setup`, `mail` and `reports` also read the browser's `?theme=` query parameter. Each
example's README names its own variable.

## Adding bevel to an app

The examples use a path dependency on the workspace crate:

```toml
[dependencies]
bevel = { path = "../bevel" }
# Only when the app supplies XP/Vista art:
# bevel = { path = "../bevel", features = ["theme-xp", "theme-vista"] }
```

Classic drawing is always compiled. The `theme-classic` feature (the default) selects
Classic's built-in schemes; `theme-xp` and `theme-vista` compile in the data-driven themes.
The theme examples enable both. `bundled-fonts` (also default) embeds the free faces of the
compiled-in themes; `default-features = false` embeds no font data and expects the app to
call `Ui::set_font`.

## Environment variables

- `BEVEL_VIRTUAL_WINDOWS=1` hosts every form as a virtual window inside one OS window, the
  way the browser does.
- `BEVEL_SCREENSHOT=<dir>` renders each window's first frame offscreen to `<dir>/*.png` and
  exits.
- `RUST_LOG=info` (with an `env_logger`-style logger) logs the GPU adapter and the time to
  the first frame.

Next: [your first app](first-app.md).
