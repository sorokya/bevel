# Contributing

bevel is an early-stage Rust GUI library. Issues and pull requests are welcome; discuss a
large change before writing it. Read [AGENTS.md](AGENTS.md) for the repository layout, design
rules and the full pre-submit checklist.

## Build and run

```sh
cargo run -p hello                   # run an example natively
cargo run -p gallery                 # every widget and the Classic/XP/Vista switcher
cargo run -p explorer                # menus, toolbar, tree, list, splitter, dialogs
cargo run -p mapper                  # Canvas and Viewport, tasks and timers
cargo xtask web --serve              # serve hello at http://127.0.0.1:8080/
cargo xtask web --example gallery --serve
cargo xtask size                     # report native and WASM artifact sizes
cargo xtask measure                  # startup, idle memory and idle CPU (docs/performance.md)
```

The [examples README](examples/README.md) lists all examples and what each one covers. Theme
examples load their free font faces from `crates/bevel-fonts/fonts/` on desktop and embed them
for the browser; `BEVEL_FONTS` points at another directory.

Browser builds need the `wasm32-unknown-unknown` target and optionally binaryen's `wasm-opt`
(or `WASM_OPT=/path/to/wasm-opt`). On Linux the native build needs the usual X11, Wayland and
Vulkan development packages.

## Test

```sh
cargo test --workspace --locked
cargo test -p bevel --all-features --locked
cargo test -p atlas-gen
cargo run -p atlas-gen -- all --check
cargo xtask check-links
```

[testing.md](docs/testing.md) describes the snapshot harness, the Linux desktop smoke tests
(`cargo xtask linux-ui all`), the browser tests (`cargo xtask web-test`), desktop tests on
real Windows and macOS machines (`cargo xtask remote ... -- cargo xtask desktop-test`), and
the reference VMs. Performance checks are in [performance.md](docs/performance.md).

The guide in `docs/book` is built with [mdBook](https://rust-lang.github.io/mdBook/):

```sh
mdbook build docs/book         # writes docs/book/book/
```

The guide's Rust samples are complete programs in the workspace crate
`docs/book/samples`; the chapters include them with mdBook `{{#include}}`, so building or
testing the workspace compiles every sample. The README's hello program is checked against
`examples/hello/src/main.rs` by a test in that crate.

The guide pictures in `docs/book/src/images/` are rendered offscreen from those samples:

```sh
cargo xtask guide-pictures             # rewrite changed pictures and sync both README hello blocks
cargo xtask guide-pictures --check     # report out-of-date READMEs or missing/changed pictures
```

Review new images before committing them. The picture script uses `bevel::testing::Harness`
at 1× and doubles each pixel into the palette PNG; the HTML shows it at logical width so
the classic pixel art stays crisp. The themes chapter's HiDPI section also compares native
1× and 2× strikes.

## Environment variables

- `BEVEL_VIRTUAL_WINDOWS=1`: host all forms as virtual windows in one OS window, as in the
  browser.
- `BEVEL_SCREENSHOT=<dir>`: render each window's first frame offscreen to `<dir>/*.png`, then
  exit.
- `RUST_LOG=info` (with an `env_logger`-style logger, as in the examples): logs the GPU
  adapter and the time to the first frame.
- `BEVEL_TEST_PLATFORM=macos`: run the macOS keyboard and shortcut rules in debug/test builds
  on any host.
- `BEVEL_UPDATE_SNAPSHOTS=1`: rewrite changed snapshots; inspect them before committing.
- `WASM_OPT`: path to `wasm-opt`.
- `BEVEL_VM_DIR`, `BEVEL_VM_OWNER`: reference VM directory and session-lock owner; see
  [docs/testing.md](docs/testing.md) §5.

## Rules

- Keep the architecture: a retained widget tree, typed `Handle<W>` handles, app-defined
  messages handled in `update`, and no `Rc<RefCell<…>>` in app code.
- Programmatic setters stay silent; only user actions send messages.
- Redraw only on input, a property or theme change, a timer or an explicit request. Idle CPU
  must stay at 0%.
- Draw all theme art from original primitives in `atlas.ron`; reference screenshots supply
  measurements only, never copied pixels. Do not add Microsoft or Borland artwork.
- Keep dependencies minimal and avoid `unsafe` code (the workspace denies it).
- Use `cargo fmt`, pass `cargo clippy --workspace --all-targets --locked -- -D warnings`, and
  keep release and wasm builds warning-free.
- Snapshots are committed PNGs. After an intentional visual change, regenerate them with
  `BEVEL_UPDATE_SNAPSHOTS=1`, inspect the new images, and commit them.
- Use American spelling in documentation and comments.
- Link other projects at a pinned commit, and keep relative links between Markdown files
  valid (`cargo xtask check-links`).
- Record design decisions in [DESIGN.md](DESIGN.md) and theme measurements in
  [docs/themes.md](docs/themes.md); update [docs/performance.md](docs/performance.md) when
  performance or size changes.

## Proposing a change

1. Open an issue or start a discussion describing the behavior or appearance you want and
   which Win32/VCL control or rule it follows.
2. Add or update tests: a harness test or snapshot, a behavior rule in
   [docs/behavior.md](docs/behavior.md) when keyboard, mouse or focus behavior changes, and a
   browser or desktop test when platform code changes.
3. Run the checks in `AGENTS.md` ("Before you finish a change").
4. Commit with a short, imperative, sentence-case subject. Do not push to `master`; open a
   pull request or send a patch.
