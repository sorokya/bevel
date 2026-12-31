# bevel

A cross-platform (desktop + WASM) Rust GUI library for building apps that look and feel like
classic 2002-era Win32 applications, the kind built with:

- Borland C++ Builder 5
- Visual Studio 2002

**Early development:** there is no usable API yet. See [DESIGN.md](DESIGN.md) for the plan.

# Documentation

- [The bevel book](docs/book/src/SUMMARY.md) — a guided tour from the first app to themes,
  docking, custom drawing, testing and the browser. It is an [mdBook](https://rust-lang.github.io/mdBook/)
  layout; run `mdbook serve docs/book` from the repository root, or read the Markdown.
- The crate guide: `cargo doc --open -p bevel` covers the message model, layout, themes and
  the module map.
- [DESIGN.md](DESIGN.md) — the architecture and the design rules.
- [docs/api-conventions.md](docs/api-conventions.md) and [CHANGELOG.md](CHANGELOG.md) — the
  public API conventions and the pre-0.1.0 rename table.
- [docs/README.md](docs/README.md) — the documentation index: theme measurements, behavior
  rules, testing and performance.
- [docs/testing.md](docs/testing.md) — the test matrix and how to run it.
- The [examples](examples/README.md) are the executable reference.

# Requirements

- Themes: The entire GUI should be customizable with some built in theme options (Classic, XP, Vista) and color schemes for each.
- Simple developer experience: We don't want a complicated library to work with. Strive to keep the API simple but powerful enough to build
  complex tools.
- Beyond simple components: One particular use case will require arbitrary rendering into a space inside of the GUI. I may not
  be explaining that clearly but in my head I see a "data studio" application that is rendering a 2d isometric map for a game. We
  will also need to draw simple images within components like button icons, list cells, etc.
- Performance: Apps built with the library should open fast and run smooth while consuming minimal system resources.

# Development

```sh
cargo run -p hello                    # run an example natively
cargo run -p ide                      # the Bevel Studio IDE shell (examples/ide)
cargo run -p workbench                # the Bevel Workbench .NET-style IDE shell (examples/workbench)
cargo run -p writepad                 # the Bevel Write rich-text word processor (examples/writepad)
cargo run -p mail                     # the Bevel Mail three-pane mail and news client (examples/mail)
cargo run -p reports                  # the Bevel Reports banded report designer (examples/reports)
cargo xtask web --serve               # build it for the browser, serve on http://127.0.0.1:8080/
cargo xtask web --release --serve     # optimized browser build (runs wasm-opt if installed)
cargo xtask size                      # report native and wasm artifact sizes
cargo xtask measure                   # startup, idle memory and idle CPU vs. baselines (docs/performance.md)
cargo xtask measure --web             # the same for the browser build in Chromium
```

Testing, including Linux desktops in Docker, browsers, and remote Windows and macOS machines,
is described in [docs/testing.md](docs/testing.md).

Environment variables for development (desktop):

- `BEVEL_VIRTUAL_WINDOWS=1`: host all forms as virtual windows inside one OS window, as in the
  browser.
- `BEVEL_SCREENSHOT=<dir>`: render each window's first frame offscreen to `<dir>/*.png`, then
  exit.
- `RUST_LOG=info` (with an `env_logger`-style logger, as in the examples): logs the GPU adapter
  and the time to the first frame.

Browser builds need the wasm target (`rustup target add wasm32-unknown-unknown`). Install
[binaryen](https://github.com/WebAssembly/binaryen) for `wasm-opt`, or point `WASM_OPT` at it.

# License

MIT
