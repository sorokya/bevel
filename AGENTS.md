# AGENTS.md

Guidance for coding agents working in this repository. Everything here comes from the
repository's own docs, build files and scripts. Read the linked source documents before
changing behaviour.

## Project

**bevel** is a cross-platform (desktop + WASM) Rust GUI library for apps that look and feel
like 2002-era Win32/VCL applications (Borland C++ Builder 5, Visual Studio 2002). It is early
development: there is no usable API yet and the API may change.

Stated goals ([README.md](README.md), [DESIGN.md](DESIGN.md) §1):

- **Authentic look**: Classic, XP and Vista themes with runtime-switchable color schemes; faithful enough to pass a screenshot at a glance.
- **Simple API**: a small surface learnable in an afternoon, deep enough for complex tools.
- **Custom rendering**: arbitrary app drawing, including GPU content, inside widgets; images in buttons, list cells and tree nodes.
- **Fast and light**: quick startup, 0% CPU when idle, small memory footprint.
- **General purpose**: built first for the author's tools, intended for wider publication.

Non-goals for now ([DESIGN.md](DESIGN.md) §1): a visual form designer/RAD IDE, complex text
shaping/bidi, native OS widgets, and pixel-exact reproduction of Microsoft artwork (all theme
art is original).

Package facts ([Cargo.toml](Cargo.toml), [crates/bevel/Cargo.toml](crates/bevel/Cargo.toml)):
MIT license, edition 2024, `rust-version = "1.88"`, workspace resolver `3`; `winit` is pinned
exactly to `=0.31.0-beta.5`.

## Repository layout

- `crates/bevel/` — the single library crate. Modules mirror the intended future crates:
  `app`, `widget`, `layout`, `input`, `keyboard`, `menu`, `popup`, `paint`, `render`,
  `platform`, `theme`, `text`, `image`, `scroll`, `task`, `widgets`. Tests live in
  `crates/bevel/tests/` with `snapshots/`.
- `examples/` — workspace members: `hello` (counter), `gallery` (M1 widgets), `explorer` (M2 app widgets, fake file system), `mapper` (M3 Canvas/Viewport), `spike-popup` (M0 research), and the measurement baselines `baseline-wgpu` / `baseline-softbuffer`.
- `tools/` — workspace members `desktop-drive` (OS-level input on Windows/macOS), `fontgen` (font → `.bvf` strikes), `wl-input` (Wayland virtual pointer); plus `tools/linux-ui/` (Dockerfile + `smoke.sh`) and `tools/icons/make_icons.py`.
- `xtask/` — development task runner; `cargo xtask <command>`.
- `tests/web/` — Playwright specs, `playwright.config.ts`, snapshots and `package.json`.
- `assets/` — `fonts/`, `icons/`, `schemes/`.
- `docs/` — [testing.md](docs/testing.md), [measurements.md](docs/measurements.md), [milestones/](docs/milestones/).
- `.github/workflows/ci.yml` — CI definitions.

Do not assume the multi-crate layout sketched in [DESIGN.md](DESIGN.md) §14 exists. Per the
M0 decision, everything is in the single `bevel` crate until the interfaces settle.

## Milestones and status

Detail lives in [docs/milestones/](docs/milestones/); the roadmap is [DESIGN.md](DESIGN.md)
§17. M0–M3 are marked complete in their documents and the latest commit is
`Add the core widgets, app widgets and custom rendering (M1-M3)`.

- **M0 – prototype (done)**: winit + wgpu, one frameless window with a bevel-drawn Classic
  caption, the message model, measurements and popup/font spikes. See [M0.md](docs/milestones/M0.md).
- **M1 – core (done 2026-12-11)**: widget tree, anchors/align/autosize, keyboard/focus,
  Classic color-scheme files, first widgets and Edit, `gallery`. See [M1.md](docs/milestones/M1.md).
- **M2 – app widgets (done)**: popups, menus, scroll bars, images, toolbar/status bar, lists,
  combo boxes, ListView/TreeView, pages, splitter, scroll box, message boxes, `explorer`.
  See [M2.md](docs/milestones/M2.md).
- **M3 – custom rendering (done)**: Canvas, Viewport, background tasks/futures,
  app timers, ProgressBar/TrackBar, `mapper`. See [M3.md](docs/milestones/M3.md).
- **Next on the roadmap**: M4 XP/Vista (`atlas-gen`, recoloring, fonts, HiDPI), then M5 docking, then M6 polish. These have no milestone files yet.

A new milestone gets a `docs/milestones/Mn.md` following the existing files: a `**Goal:**` line,
`## Done when`, `## Decisions`, numbered work sections with checkboxes under `## Work items`,
and `## Out of scope for Mn`; M1–M3 also close with `## Results` or `## Notes from the work`.

## Build, run, test

From [README.md](README.md), [docs/testing.md](docs/testing.md) and
[.github/workflows/ci.yml](.github/workflows/ci.yml).

Native example:

```sh
cargo run -p hello
```

Web (needs `rustup target add wasm32-unknown-unknown`; install binaryen/`wasm-opt` or set
`WASM_OPT`):

```sh
cargo xtask web --serve                # http://127.0.0.1:8080/
cargo xtask web --release --serve      # optimized build, runs wasm-opt if installed
```

Tests, snapshots and measurements:

```sh
cargo test                             # in-process harness + snapshots
BEVEL_UPDATE_SNAPSHOTS=1 cargo test    # write new/changed snapshots; inspect them first
cargo xtask linux-ui                   # real X11 + Wayland windows in Docker; `x11` / `wayland` / `all`
cargo xtask web-test                   # Playwright, Chromium only; `--update` accepts new screenshots
cargo xtask size                       # native + wasm artifact sizes; `--no-web` skips wasm
cargo xtask measure                    # startup, idle memory/CPU vs baselines
cargo xtask measure --web              # the same in Chromium (WebGL2 and WebGPU)
```

Browser tests are Chromium-only: Playwright projects are Chromium WebGL2 and Chromium with
WebGPU. Firefox is not automated ("Firefox isn't tested"); check it by hand with
`cargo xtask web --serve` when web platform code changes.

Remote macOS/Windows testing ([docs/testing.md](docs/testing.md) §4):

```sh
cargo xtask remote mac -- cargo test --workspace
cargo xtask remote win --fetch crates/bevel/tests/snapshots -- cargo test --workspace
cargo xtask remote mac --fetch target/desktop-drive -- cargo xtask desktop-test
cargo xtask remote win --fetch target/desktop-drive -- cargo xtask desktop-test
cargo xtask remote mac -- cargo xtask gui-run -- cargo xtask measure
cargo xtask remote win -- cargo xtask size --no-web
```

`remote` copies tracked and new (not ignored) files to `~/bevel` and runs the command over
SSH; `--fetch` copies results back. Windows/macOS windows must be opened inside the logged-in
desktop session via `cargo xtask gui-run -- <command>`. `BEVEL_SSH` overrides the ssh command.
`desktop-test` accepts `window`, `popup`, `keys`, `themes`, `explorer`, `mapper` or `all`.

A change touching platform, input or window code must pass on every platform: Linux
X11/Wayland (`cargo xtask linux-ui`), browsers (`cargo xtask web-test`), and real
Windows/macOS via `cargo xtask remote <host> ... -- cargo xtask desktop-test`.

CI runs the in-process harness, Linux desktops and browser tests, plus formatting, clippy,
docs, wasm clippy, MSRV and size. Exact CI commands:

```sh
cargo fmt --all --check
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo test --workspace --locked
RUSTDOCFLAGS="-D warnings" cargo doc --workspace --no-deps --locked
cargo clippy --workspace --exclude xtask --all-targets --locked --target wasm32-unknown-unknown -- -D warnings
cargo check --package bevel --locked
cargo xtask linux-ui all
cargo xtask web-test
cargo xtask size          # `cargo xtask size --no-web` on non-Linux
```

## Design rules and invariants

From [DESIGN.md](DESIGN.md) and the milestone docs; follow these unless a design change is
recorded first.

- **Architecture**: retained widget tree; mutations through typed `Handle<W>`; events become
  app-defined messages handled in `update`. No `Rc<RefCell<…>>` in app code. Keep the single
  `bevel` crate + module boundary until interfaces settle.
- **Messages**: only user actions send messages; programmatic setters (`set_checked`,
  `set_text`, …) do not, to avoid `update` loops (M1 decision). Long-running work is never
  done in `update`; use `ui.sender()`, `ui.spawn(future)` or timers (M3).
- **Layout**: anchors/align/autosize run only when something affecting layout changes, never
  per frame. Positions are logical pixels at 96 DPI (DESIGN §4, §8).
- **Rendering**: widgets paint a backend-independent draw list; wgpu is the default backend
  behind a small boundary. Start only the platform's native GPU API (DX12/Metal/Vulkan),
  falling back to GL; `WGPU_BACKEND` overrides (DESIGN §6, [measurements.md](docs/measurements.md)).
  Do not add per-frame allocation for the draw list.
- **Redraw policy**: nothing redraws unless input, a property/theme change, a timer, or an
  explicit request; idle CPU must stay 0%. Continuous redraw only via explicit animation
  (`ui.request_animation_frame`, `Viewport::set_animating`) (DESIGN §6.2, M3).
- **Pixel fidelity**: snap geometry to whole device pixels; Classic and 9-slice art use
  nearest-neighbor sampling, linear filtering only for scaled images/viewports. `ui_scale` is
  a whole number (`max(1, round(os_scale_factor))`). Canvas is GDI-shaped and pixel-exact
  (e.g. `LineTo` excludes its end point); measured behaviour is documented in the milestone
  notes. Snapshot comparisons use ±2 per channel in the harness to allow GPU gradient
  differences.
- **Art and fonts**: draw everything yourself from original pixel patterns; do not copy
  Microsoft bitmaps/icons. Fonts are pre-drawn strikes (`.bvf`), with no runtime rasterizer;
  font files are not part of the MIT crate (DESIGN §9, [assets/fonts/README.md](assets/fonts/README.md)).
- **Dependencies**: minimal, default features off where possible; measure size and startup.
  `unsafe_code = "deny"` in workspace lints — any exception must be narrowly scoped and
  justified. The only planned one is winit's raw parent-handle call for Wayland popups
  (DESIGN §5.4).
- **Themes**: Classic is drawn in code from system colors/metrics; XP/Vista use 9-slice
  atlases recolored once on the CPU. Unknown parts fall back to Classic (DESIGN §7).
- **Accessibility**: every widget exposes role, name, value, state and bounds from day one;
  AccessKit wiring comes later (DESIGN §11, M1).
- **Platforms**: Windows, macOS, Linux (Wayland + X11) and WASM; virtual windows are used for WASM, tests and `BEVEL_VIRTUAL_WINDOWS=1`. The macOS menu bar is in the window, not the global bar (DESIGN §5.5).
- **Public wgpu**: apps using `Viewport` depend on bevel's re-exported `bevel::wgpu` so
  versions cannot drift (M3 decision).

## Fidelity to real Win32/VCL

bevel targets "faithful enough that a screenshot passes at a glance" (DESIGN.md §1) and iterates art by comparing reference screenshots side by side (§7.4). M2/M3 snapshot tests compare widgets against archived Windows 98/2000 screenshots (their "Done when"); M3 measures against GUIdebook's lossless screenshots and marks details no screenshot shows as "Derived, not seen".
New or changed widgets must match the look and behaviour of real Win32 common controls, VCL (C++ Builder 5) or VS2002 controls — keyboard, mouse and metrics — be measured against archived screenshots, and have measurements plus derived/guessed details recorded in the milestone's "Notes from the work".

## Conventions

- **Formatting/lints**: default `rustfmt` and `clippy` (there are no custom
  `rustfmt.toml`/`clippy.toml`/`deny.toml` files). CI requires `cargo fmt --all --check`,
  clippy with `-D warnings` on native and `wasm32-unknown-unknown`, and rustdoc with
  `-D warnings`.
- **Commit messages**: inferred from `git log` — short imperative, sentence-case subject
  (e.g. "Fix the web build and add automated testing", "Drop Firefox from the browser tests"),
  sometimes with a milestone parenthetical such as "(M0 items 9-10)". No conventional-commit
  prefixes.
- **Documenting decisions**: record design decisions in [DESIGN.md](DESIGN.md) and in the
  relevant milestone's `Decisions` table; record non-obvious findings in its `Notes from the
  work` section. Update [docs/measurements.md](docs/measurements.md) when performance, size or
  startup changes, and [docs/testing.md](docs/testing.md) when test setup or commands change.
  M0 explicitly says findings are written back into DESIGN.md.
- **Snapshots**: committed PNGs are the source of truth. After an intentional visual change,
  run `BEVEL_UPDATE_SNAPSHOTS=1 cargo test` (or `cargo xtask web-test --update`) and review the
  new images before committing; CI uploads `*.new.png` on failure.
- **Python helpers**: if a script or one-off task needs Python packages beyond the standard
  library (e.g. `pycairo`, `Pillow`, `fonttools`), create a virtual environment and install
  them there (`python3 -m venv .venv && .venv/bin/pip install <pkg>`, or a venv in a
  scratch/temp directory for throwaway work). Never install into the system Python or use
  `pip install --user`/`--break-system-packages`, and don't stall on a missing module: make
  the venv and continue. Keep `.venv/` out of git.

## Before you finish a change

- [ ] `cargo fmt --all --check`
- [ ] `cargo clippy --workspace --all-targets --locked -- -D warnings`
- [ ] Wasm-sensitive code also passes `cargo clippy --workspace --exclude xtask --all-targets --locked --target wasm32-unknown-unknown -- -D warnings`
- [ ] `cargo test --workspace --locked` (snapshots unchanged, or intentionally updated and reviewed)
- [ ] `RUSTDOCFLAGS="-D warnings" cargo doc --workspace --no-deps --locked`
- [ ] Platform/UI changes: run `cargo xtask linux-ui all` and `cargo xtask web-test`; use
      `desktop-test` on real Windows/macOS when relevant
- [ ] Performance/size changes: re-run `cargo xtask size` and/or `cargo xtask measure` and
      update [docs/measurements.md](docs/measurements.md)
- [ ] Update the matching milestone `Decisions`/`Notes` and [DESIGN.md](DESIGN.md) for
      architectural choices
- [ ] Do not introduce dependencies, unsafe code, or new platform assumptions without a
      documented reason
