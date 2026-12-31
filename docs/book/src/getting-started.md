# Getting started

bevel is a Rust GUI library for desktop and browser apps that look and work like classic
2002-era Win32 programs. It draws its own window frames, controls and themes and runs on
Windows, macOS, Linux (X11 and Wayland) and WebAssembly.

## Requirements

- Rust 1.88 or newer.
- On Linux, the usual X11, Wayland and Vulkan development packages. The GPU layer chooses
  Vulkan, Metal or DX12 first and falls back to OpenGL; `WGPU_BACKEND` overrides the choice.
- For a browser build, the `wasm32-unknown-unknown` target:

```sh
rustup target add wasm32-unknown-unknown
```

Install [binaryen](https://github.com/WebAssembly/binaryen) for `wasm-opt`, or point the
`WASM_OPT` environment variable at it.

## Add bevel to a project

```sh
cargo add bevel
```

or in `Cargo.toml`:

```toml
[dependencies]
bevel = "0.1"
```

The default features are `theme-classic` and `bundled-fonts`. The bundled faces are free
`.bvf` strikes from the `bevel-fonts` crate, so a small app draws text without setting a
font. Add the other themes when the app switches to them at run time:

```toml
[dependencies]
bevel = { version = "0.1", features = ["theme-xp", "theme-vista"] }
```

Other features:

- `theme-xp`, `theme-vista`: compile in the XP and Vista theme data and their scheme files.
- `accessibility`: opt-in AccessKit screen-reader wiring on desktop (not yet wired on macOS).
- `native-dialogs`: use the system's own Open, Save and folder pickers when available.

`default-features = false` embeds no font data and expects the app to supply a font with
`Ui::set_font` or `set_theme_font`.

## Run the examples

The repository examples are the quickest way to see the library and the full API:

```sh
cargo run -p hello       # the smallest app
cargo run -p gallery     # every widget and the Classic/XP/Vista switcher
cargo run -p explorer    # menus, toolbar, tree, list, splitter, status bar, dialogs
cargo run -p mapper      # Canvas and Viewport drawing, tasks and timers
```

The [examples README](../../../examples/README.md) describes all of them. For the browser:

```sh
cargo xtask web --serve                # serve hello on http://127.0.0.1:8080/
cargo xtask web --example gallery --serve
```

## Where to go next

- [Your first app](first-app.md) builds a small reading list from scratch.
- The [README](../../../README.md) has the minimal program and its picture.
- The API documentation is `cargo doc --open -p bevel`; the crate docs are the reference for
  every public type.
- [docs/README.md](../../../docs/README.md) indexes the design, theme, behavior and testing
  documents for contributors.
