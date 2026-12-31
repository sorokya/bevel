# AGENTS.md

Guidance for coding agents working in this repository. Everything here comes from the
repository's own docs, build files and scripts. Read the linked source documents before
changing behavior.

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
  `crates/bevel/tests/` with `snapshots/`. The built-in XP/Vista theme data (manifest, atlas
  recipes, generated PNGs and schemes) lives in `crates/bevel/themes/{xp,vista}/` so the
  crate can package it; Classic's scheme files stay in `assets/schemes/`. `crates/bevel-fonts/`
  is the separate `bevel-fonts` crate with the free (Apache-2.0/OFL-1.1) `.bvf` faces and their
  license texts, enabled per face by Cargo features; `bevel`'s default `bundled-fonts` feature
  embeds only the faces of compiled-in themes. The Wine face stays in `assets/fonts/` for
  rendering tests and projects that need the original metrics and is never part of
  `bevel-fonts`.
- `examples/` — workspace members: `hello` (counter), `gallery` (the core widgets and the theme
  switcher), `explorer` (app widgets and a fake file system), `mapper` (Canvas/Viewport),
  `appearance` (scheme editor), `ide` (the 2002-era IDE shell and widget-gap driver),
  `workbench` (the .NET-style IDE shell and property-grid driver), `datadesk` (the data-grid
  table browser and SQL page), `imagedit` (the 2002-era bitmap and icon editor), `helpview` (the
  compiled-help viewer with Contents/Index/Search/Favorites and a rich-text topic pane),
  `writepad` (the 2002-era rich-text word processor with a format bar, ruler and styled page),
  `resedit`
  (the 2002-era resource editor), `spy` (the 2002-era window and message inspector with
  MDI-style trees, a finder preview and a message log), `notebook` (the SysEdit-style MDI
  editor on `MdiHost`), `setup` (the 2002-era installer
  wizard with Custom Setup, a progress timer and disk-space dialogs), `mail` (the 2002-era
  three-pane mail and news client with compose, Send/Recv and Options), `reports` (the
  2002-era banded report designer and print preview), `spike-popup`
  (a research spike), and the measurement baselines
  `baseline-wgpu` / `baseline-softbuffer`. `gallery`, `explorer`, `appearance`, `ide`,
  `workbench`, `datadesk`, `imagedit`, `helpview`, `writepad`, `resedit`, `spy`, `notebook`, `setup`,
  `mail` and `reports` enable
  `theme-xp`/`theme-vista` in their own `Cargo.toml`.
- `tools/` — workspace members `atlas-gen` (theme recipes → `atlas.png` + `atlas.roles.png`),
  `desktop-drive` (OS-level input on Windows/macOS), `fontgen` (`.fon`/TrueType → `.bvf`
  strikes), `smoke-app` (the counter window with logging for the desktop smoke tests),
  `wl-input` (Wayland virtual pointer); plus `tools/linux-ui/` (Dockerfile +
  `smoke.sh`), `tools/icons/make_icons.py` and `tools/merge/union_exports.py` (a patch-merge helper).
- `xtask/` — development task runner; `cargo xtask <command>`.
- `tests/web/` — Playwright specs (including `gallery-2x.spec.ts` and the atlas/theme tests),
  `playwright.config.ts`, snapshots and `package.json`.
- `assets/` — `fonts/` (the `.bvf` strikes and their licenses), `icons/`, `schemes/` (Classic).
- `docs/` — an index in [docs/README.md](docs/README.md): [behavior.md](docs/behavior.md)
  (the Win32/VCL behavior rule catalog), [themes.md](docs/themes.md) (Classic/XP/Vista
  reference measurements and method), [parity.md](docs/parity.md) (the appearance parity
  matrix and gap worklist), [testing.md](docs/testing.md),
  [performance.md](docs/performance.md), and [book/](docs/book/src/SUMMARY.md), the
  mdBook-layout user guide (chapters in `docs/book/src/`, no mdBook build dependency). The
  crate guide is the `//!` documentation in `crates/bevel/src/lib.rs`; keep both accurate
  against the code.
- `.github/workflows/ci.yml` — CI definitions.

Do not assume the multi-crate layout sketched in [DESIGN.md](DESIGN.md) §14 exists.
Everything is in the single `bevel` crate until the interfaces settle.

## Status

[DESIGN.md](DESIGN.md) §17 lists what is implemented. XP and Vista appearance work continues
against lossless references captured from local QEMU VMs (`cargo xtask vm`, docs/testing.md);
those captures stay untracked in `target/reference/`. The appearance parity matrix and its
ranked gap worklist are in [docs/parity.md](docs/parity.md); promote a cell to "measured"
only with a capture file named there.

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
cargo test -p bevel --all-features     # the XP/Vista unit and snapshot suites
cargo test -p bevel --features theme-xp,theme-vista --test themes
cargo test -p bevel --features theme-xp,theme-vista --test part_coverage
BEVEL_UPDATE_SNAPSHOTS=1 cargo test -p bevel --features theme-xp,theme-vista --test themes
cargo test -p atlas-gen                # theme recipe primitives and determinism
cargo run -p atlas-gen -- all --check  # regenerate and byte-compare both theme atlases
cargo xtask guide-pictures --check     # the README and guide pictures are current
mdbook build docs/book                 # the app-author guide (samples compile as a workspace crate)
cargo xtask linux-ui                   # real X11 + Wayland windows in Docker; `x11` / `wayland` / `all`
cargo xtask web-test                   # Playwright, Chromium only; `--update` accepts new screenshots
cargo xtask web-test --project=chromium-2x  # just the 2× browser case
cargo xtask size                       # native + wasm artifact sizes; `--no-web` skips wasm
cargo xtask measure                    # startup, idle memory/CPU vs baselines
cargo xtask measure --example gallery,appearance  # the all-theme examples
cargo xtask measure --web              # the same in Chromium (WebGL2 and WebGPU)
cargo xtask measure --web --example gallery       # theme load/switch cost in Chromium
```

Theme art is generated from the recipes in `crates/bevel/themes/<theme>/atlas.ron`; do not
hand-paint `atlas.png`/`atlas.roles.png`. `atlas-gen --check` (and its tests) rejects a
hand-edited PNG, a pattern wider or taller than 16 cells, one with more than four symbols, and
a gradient with more than eight stops. Recolor/theme timing:
`cargo test --release -p bevel --all-features theme::recolor::tests::time_builtin_theme_load_and_scheme_switch -- --ignored --nocapture`.

Browser tests are Chromium-only: Playwright projects are Chromium WebGL2 and Chromium with
WebGPU. Firefox is not automated ("Firefox isn't tested"); check it by hand with
`cargo xtask web --serve` when web platform code changes.

Remote macOS/Windows testing ([docs/testing.md](docs/testing.md) §4):

```sh
cargo xtask remote mac -- cargo test --workspace
cargo xtask remote win --fetch crates/bevel/tests/snapshots -- cargo test --workspace
cargo xtask remote mac --fetch target/desktop-drive -- cargo xtask desktop-test
cargo xtask remote win --fetch target/desktop-drive -- cargo xtask desktop-test
cargo xtask remote mac --fetch target/desktop-drive -- cargo xtask desktop-test themes
cargo xtask remote mac -- cargo xtask gui-run -- cargo xtask measure
cargo xtask remote mac -- cargo xtask gui-run -- cargo xtask measure --example gallery,appearance
cargo xtask remote win -- cargo xtask size --no-web
cargo xtask remote win -- cargo xtask gui-run -- cargo xtask measure --example gallery,appearance
```

`remote` copies tracked and new (not ignored) files to `bevel` in the remote home directory
and runs the command there over SSH; `--fetch` copies results back. Windows/macOS windows must be opened inside the logged-in
desktop session via `cargo xtask gui-run -- <command>`. `BEVEL_SSH` overrides the ssh command.
`desktop-test` accepts `window`, `popup`, `keys`, `themes`, `explorer`, `mapper`, `dock` or
`all`.

A change touching platform, input or window code must pass on every platform: Linux
X11/Wayland (`cargo xtask linux-ui`), browsers (`cargo xtask web-test`), and real
Windows/macOS via `cargo xtask remote <host> ... -- cargo xtask desktop-test`.

Reference VM captures ([docs/testing.md](docs/testing.md) §5) follow a strict session
workflow, so the XP/Vista guests stay usable for the next person. The guests are shared, so an
exclusive session lock is required:

```sh
BEVEL_VM_DIR=/path/to/bevel-vms cargo xtask vm lock <owner> --wait 1800
BEVEL_VM_OWNER=<owner> cargo xtask vm start xp     # or `vista`; resumes a suspended guest
BEVEL_VM_OWNER=<owner> cargo xtask vm shot xp target/reference/xp/<name>.png
BEVEL_VM_OWNER=<owner> cargo xtask vm input xp move 540 300 click left
# ... restore the guest to how you found it: close every window you opened and put the
# scheme back to the default (XP Luna Blue / Vista Basic) ...
BEVEL_VM_OWNER=<owner> cargo xtask vm suspend xp   # saves the desktop and quits QEMU
BEVEL_VM_DIR=/path/to/bevel-vms cargo xtask vm unlock <owner>
```

Only one agent may hold the lock; `lock-status` shows the holder and a lock older than two
hours is stale (only `unlock --force` or `lock --force` breaks it). `create`, `start`, `shot`,
`input`, `stop`, `suspend` and `driver` refuse to run unless `BEVEL_VM_OWNER` matches the lock
holder; `help`, `status`, `list` and `lock-status` are read-only. `cargo xtask vm session <owner> -- <command...>`
takes the lock, runs the command with `BEVEL_VM_OWNER` set, and releases it on exit. A run must
restore the guest before suspending and unlocking. When the VMs live outside the repository, set
`BEVEL_VM_DIR` to the VM directory, e.g. `BEVEL_VM_DIR=/path/to/bevel-vms cargo xtask vm start xp`.

CI runs the in-process harness, Linux desktops and browser tests, plus formatting, clippy,
docs, wasm clippy, MSRV and size. Exact CI commands:

```sh
cargo fmt --all --check
cargo xtask check-links
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo test --workspace --locked
cargo test -p bevel --all-features --locked
cargo test -p atlas-gen
cargo run -p atlas-gen -- all --check
RUSTDOCFLAGS="-D warnings" cargo doc --workspace --no-deps --locked
cargo clippy --workspace --exclude xtask --all-targets --locked --target wasm32-unknown-unknown -- -D warnings
cargo check --package bevel --locked
cargo xtask linux-ui all
cargo xtask web-test
cargo xtask size          # `cargo xtask size --no-web` on non-Linux
```

## Design rules and invariants

From [DESIGN.md](DESIGN.md), [docs/themes.md](docs/themes.md), [docs/parity.md](docs/parity.md)
and [docs/behavior.md](docs/behavior.md); follow these unless a design change is recorded first.

- **Architecture**: retained widget tree; mutations through typed `Handle<W>`; events become
  app-defined messages handled in `update`. No `Rc<RefCell<…>>` in app code. Keep the single
  `bevel` crate + module boundary until interfaces settle.
- **Messages**: only user actions send messages; programmatic setters (`set_checked`,
  `set_text`, …) do not, to avoid `update` loops (DESIGN §3). Long-running work is never
  done in `update`; use `ui.sender()`, `ui.spawn(future)` or timers (DESIGN §3.4).
- **Layout**: anchors/align/autosize run only when something affecting layout changes, never
  per frame. Positions are logical pixels at 96 DPI (DESIGN §4, §8).
- **Rendering**: widgets paint a backend-independent draw list; wgpu is the default backend
  behind a small boundary. Start only the platform's native GPU API (DX12/Metal/Vulkan),
  falling back to GL; `WGPU_BACKEND` overrides (DESIGN §6, [docs/performance.md](docs/performance.md)).
  Do not add per-frame allocation for the draw list.
- **Redraw policy**: nothing redraws unless input, a property/theme change, a timer, or an
  explicit request; idle CPU must stay 0%. Continuous redraw only via explicit animation
  (`ui.request_animation_frame`, `Viewport::set_animating`) (DESIGN §6.2).
- **Pixel fidelity**: snap geometry to whole device pixels; Classic and 9-slice art use
  nearest-neighbor sampling, linear filtering only for scaled images/viewports. `ui_scale` is
  a whole number (`max(1, round(os_scale_factor))`). Canvas is GDI-shaped and pixel-exact
  (e.g. `LineTo` excludes its end point); measured behavior is documented in
  [docs/themes.md](docs/themes.md). Snapshot comparisons use ±2 per channel in the harness to
  allow GPU gradient differences.
- **Art and fonts**: draw everything yourself from original pixel patterns; do not copy
  Microsoft bitmaps/icons or transcribe a reference screenshot's pixels. Screenshots supply
  measurements only; every part is drawn from primitives in `atlas.ron`, and `atlas-gen
  --check`'s guards (16-cell / four-symbol patterns, eight-stop gradients) enforce it. Fonts
  are pre-drawn `.bvf` v2 strikes (per-strike scale 1/2 and weight, optional kerning, 1-bit
  or 8-bit coverage), built by `tools/fontgen` from open-source TrueType faces (Liberation
  Sans → "bevel Classic Sans", Droid Sans → "bevel XP Sans", Selawik → "bevel UI Sans", Fira
  Sans Bold → "bevel Caption Sans", Cousine → "bevel Mono", WGL4 subset) with no runtime
  rasterizer. Free faces live in `crates/bevel-fonts/fonts/` and ship in the
  `bevel-fonts` crate (see [assets/fonts/README.md](assets/fonts/README.md)); the Wine face
  stays in `assets/fonts/` for rendering tests and projects that need the original metrics
  and is never part of `bevel-fonts`. Apps that embed a face ship its license; the LGPL Wine face also needs its
  source offer. `bevel`'s default `bundled-fonts` feature embeds only the free faces of the
  compiled-in themes and is off with `default-features = false`.
- **Dependencies**: minimal, default features off where possible; measure size and startup.
  `unsafe_code = "deny"` in workspace lints — any exception must be narrowly scoped and
  justified. The only planned one is winit's raw parent-handle call for Wayland popups
  (DESIGN §5.4). The font rasterizer (`skrifa`/`zeno`) is a dependency of `fontgen` only,
  and `atlas-gen` uses only `png`/`ron`/`serde`, so `bevel`'s tree and WASM build stay put.
- **Themes**: Classic is drawn in code from system colors/metrics; XP/Vista are data (theme
  manifest, neutral atlas, role map, schemes) in `crates/bevel/themes/`, behind
  `theme-xp`/`theme-vista`. Each role-map pixel holds two role indices plus a blend; a scheme
  change recolors once on the CPU (`lerp` the roles, multiply by the sRGB luminance), caches
  by resolved palette and uploads one texture. Unknown parts fall back to Classic; a test
  fails if a requested part is missing (DESIGN §7).
- **Accessibility**: every widget exposes role, name, value, state and bounds from day one;
  AccessKit is wired behind the opt-in `accessibility` feature (DESIGN §11).
- **Platforms**: Windows, macOS, Linux (Wayland + X11) and WASM; virtual windows are used for WASM, tests and `BEVEL_VIRTUAL_WINDOWS=1`. The macOS menu bar is in the window, not the global bar (DESIGN §5.5).
- **Public wgpu**: apps using `Viewport` depend on bevel's re-exported `bevel::wgpu` so
  versions cannot drift (DESIGN §6.4).

## Fidelity to real Win32/VCL

bevel targets "faithful enough that a screenshot passes at a glance" (DESIGN.md §1) and
iterates art by comparing reference screenshots side by side (§7.4). Snapshot tests compare
widgets against archived Windows 98/2000 screenshots and the VM captures; details no
screenshot shows are marked "Derived, not seen". The `xp_fidelity`/`vista_fidelity` harnesses
print per-region pixel error as guidance: the art rule is original primitives, not copied
pixels. [docs/parity.md](docs/parity.md) is the single source of truth for per-widget/state
parity and the ranked gap worklist; promote a cell to "measured" only with a capture file
named there.

New or changed widgets must match the look and behavior of real Win32 common controls, VCL
(C++ Builder 5) or VS2002 controls — keyboard, mouse and metrics — be measured against
archived screenshots, and have measurements plus derived details recorded in
[docs/themes.md](docs/themes.md). Reference captures come from the QEMU guests in
[docs/testing.md](docs/testing.md) §5. An agent using them must take the session lock, start
the VM, capture, restore the guest to how it found it, suspend, and unlock again; never leave
a guest running or in a changed state (see "Reference VM captures" in Build, run, test).

## Conventions

- **Formatting/lints**: default `rustfmt` and `clippy` (there are no custom
  `rustfmt.toml`/`clippy.toml`/`deny.toml` files). CI requires `cargo fmt --all --check`,
  clippy with `-D warnings` on native and `wasm32-unknown-unknown`, and rustdoc with
  `-D warnings`.
- **Commit messages**: inferred from `git log` — short imperative, sentence-case subject
  (e.g. "Fix the web build and add automated testing", "Drop Firefox from the browser tests"),
  No conventional-commit prefixes.
- **Documenting decisions**: record design decisions in [DESIGN.md](DESIGN.md); record theme
  and appearance measurements and derived details in [docs/themes.md](docs/themes.md). Update
  [docs/performance.md](docs/performance.md) when performance, size or startup changes, and
  [docs/testing.md](docs/testing.md) when test setup or commands change.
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
- [ ] Release builds are warning-free (debug-only code disappears in release, so
      `debug_assertions`-only helpers warn there): `RUSTFLAGS="-D warnings" cargo build
      --workspace --release --locked`, the same with `-p bevel --release --all-features`, and
      `--target wasm32-unknown-unknown` with `--workspace --exclude xtask` (CI's
      `release-warnings` job)
- [ ] Wasm-sensitive code also passes `cargo clippy --workspace --exclude xtask --all-targets --locked --target wasm32-unknown-unknown -- -D warnings`
- [ ] `cargo test --workspace --locked` (snapshots unchanged, or intentionally updated and reviewed)
- [ ] `cargo test -p bevel --all-features --locked` and, when art changes, `cargo test -p atlas-gen`
      plus `cargo run -p atlas-gen -- all --check`
- [ ] `RUSTDOCFLAGS="-D warnings" cargo doc --workspace --no-deps --locked`
- [ ] Platform/UI changes: run `cargo xtask linux-ui all` and `cargo xtask web-test`; use
      `desktop-test` on real Windows/macOS when relevant
- [ ] Performance/size changes: re-run `cargo xtask size` and/or `cargo xtask measure` and
      update [docs/performance.md](docs/performance.md)
- [ ] Documentation changes: run `cargo xtask check-links`
- [ ] Update [DESIGN.md](DESIGN.md) for architectural choices, [docs/themes.md](docs/themes.md)
      for theme measurements and [docs/parity.md](docs/parity.md) for appearance parity
- [ ] Do not introduce dependencies, unsafe code, or new platform assumptions without a
      documented reason
