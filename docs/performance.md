# Performance

This document covers bevel's performance rules, how to measure them, and recorded numbers.
Tables keep the date they were measured; replace a table with a fresh dated one when it is no
longer useful. All timings are for release builds unless a table says otherwise.

## Principles and budgets

From DESIGN.md §15 and §6.2:

- **Idle CPU is zero**: no polling and no continuous loop. Nothing redraws unless input, a
  widget property, a theme change, a timer or `ui.request_redraw` makes it dirty.
- **Continuous redraw only on request** (`ui.request_animation_frame`), for example animated
  content in a viewport. The whole window repaints when anything in it is dirty; damage regions
  only if measurements show they are needed.
- **No per-frame allocation for the draw list**; buffers are reused.
- **Layout only when something affecting layout changes**, never per frame. Lists and trees
  are virtualized for large data.
- **Lazy loading**: build glyph atlases on demand and load only the themes in use.
- **Minimal dependencies with default features off**, and measure native and WASM size in CI
  (`cargo xtask size`).
- **wgpu stays the default renderer** behind a small backend trait. A CPU backend remains an
  option for tiny utilities if wgpu's startup time or memory is too high; it is not required
  for bevel to be usable. One wgpu `Device` is shared by all windows.
- **Start only the native GPU API** (DX12 on Windows, Metal on macOS, Vulkan on Linux) and
  create a second instance with the remaining backends (GL) only when that finds no GPU
  (`render::backend_attempts`). wgpu's default initializes every backend it is given, which
  costs startup time and memory. `WGPU_BACKEND` overrides the choice.

The measured reference points are: 0% idle CPU on Linux and Windows, about 0.16% on macOS
(the same floor the bare baselines show), and no idle frames in the browser. Startup is about
28 ms on Linux, 140 ms on macOS, 388 ms on the Windows laptop and under 100 ms in Chromium.
Most of the memory is the GPU driver, shared with other apps. A softbuffer CPU backend would
bring startup under 40 ms and memory under 12 MiB on Linux and Windows, so it stays a
worthwhile optional backend, with the strongest case on Windows.

## How to measure

```sh
cargo xtask measure          # startup, idle memory, idle CPU: smoke-app, explorer, mapper,
                             # both baselines; then the mapper animation: CPU and frame rate
cargo xtask measure --example gallery,appearance   # chosen examples instead (any comma list)
cargo xtask measure --web    # hello in Chromium with WebGL2 and with WebGPU
cargo xtask measure --web --example gallery,appearance  # theme examples, plus theme switches
cargo xtask size             # hello (or --example <name>): native binary, WASM, JS glue
cargo xtask size --no-web    # native binary only
```

`measure` builds release binaries and runs each app 5 times (`--runs <n>` changes this). For
each run:

- **Startup** is from spawning the process to the app's first presented frame. Each native
  app prints `first frame presented` on stderr right after its first `present`: `smoke-app`
  through `env_logger`, the baselines directly.
- **Idle RSS** is the resident set size 2 s after the first frame.
- **Idle CPU** is CPU time used over the next 5 s as a percentage of one core.

The report gives the median startup and RSS and the worst idle CPU. For the mapper's animation
the report gives the worst CPU and the median frame rate logged by the app.

The default apps:

| App | What it is |
| --- | --- |
| `smoke-app` | the counter test program (`tools/smoke-app`): the same 300×200 window as `hello`, with a label and a button, plus `env_logger` so `measure` can read its first frame |
| `explorer` | a file-browser-style main window with menus, a toolbar, tree, list view, splitter and status bar |
| `mapper` | the Canvas/Viewport example: a 640×480 map drawn by the app's wgpu pipeline, two Canvases, a track bar and a status bar |
| `baseline-wgpu` | bare winit + wgpu: one 300×200 window cleared to a color, same device settings as bevel except wgpu's default backend selection |
| `baseline-softbuffer` | bare winit + softbuffer: one 300×200 window filled on the CPU |

Each app uses the same winit version and features as bevel. The native default roster uses
`smoke-app` rather than the README's minimal `hello` example, which installs no logger and so
prints no `first frame presented`; `measure --web` still measures `hello`, which reports frames
through its canvas. Tables below that name `hello` as the measured counter were recorded
before that split. The mapper animation run sets `MAPPER_ANIMATE=1`; `cargo xtask measure` does
this itself. With `--example` the native list is replaced by the named examples and the mapper
animation is skipped unless `mapper` is in the list.

`measure --web` measures Chromium in headless mode. **Startup** runs from navigation start
(fetching and compiling the WASM included) to the first presented frame. **WASM memory** and
**JS heap** are the page's memory; the browser and GPU process memory is not included because
the browser owns it and shares it with every tab. **Idle frames** is the number of frames
presented over the idle window. **Idle CPU** covers all Chromium processes over 5 s; Chromium
reports CPU in 10 ms steps, so one step is 0.20%.

`size` reports raw and gzipped bytes. The native binary is a release build (unstripped unless
noted); the browser build uses the `wasm-release` profile plus `wasm-opt -Oz`, and the gzipped
column is roughly download cost.

Environment variables:

- `WGPU_BACKEND` overrides the GPU backend choice (for example `vulkan`, `dx12`, `gl`).
- `BEVEL_GALLERY_THEME=xp` or `=vista` makes the gallery apply that theme during `init`,
  before the first frame, so its memory and idle CPU include the theme texture. Without it
  the gallery and appearance start in Classic and paint no theme texture on the first frame.
- `MAPPER_ANIMATE=1` starts the mapper with its water animating. `measure` sets it for the
  animation run.
- `WASM_OPT` sets the path to `wasm-opt` (default: on `PATH`). If it is missing the WASM is
  not size-optimized and `size` says so.
- `GITHUB_STEP_SUMMARY` appends the `size` report to that file.
- Remote runs use `cargo xtask remote <host> -- cargo xtask gui-run ...` (see
  docs/testing.md §4); `BEVEL_SSH` overrides the ssh command and `gui-run --env NAME=VALUE`
  passes environment variables to the measured app.

The theme timing test in docs/testing.md (§1) measures decode, the first recolored upload and
an edited scheme's recolor/upload:

```sh
cargo test --release -p bevel --all-features \
    theme::recolor::tests::time_builtin_theme_load_and_scheme_switch -- --ignored --nocapture
```

## Machines

- **Linux laptop**: Intel Core Ultra 5 335 (Panther Lake, integrated GPU), 30 GiB RAM, Arch
  Linux, KDE Plasma 6.8 on Wayland, scale factor 2, Mesa 26.3.1 (Vulkan), rustc 1.100.1.
- **MacBook**: Apple silicon (integrated GPU), 16 GiB RAM, macOS 26.7.2, scale factor 2, Metal, rustc 1.99.1.
  Measured over SSH inside the desktop session.
- **Windows laptop**: Intel Core i7-11800H, 64 GiB RAM, NVIDIA GeForce RTX 3070 Laptop GPU
  (the only GPU Windows exposes), Windows 10 21H2, scale factor 1, rustc 1.100.1.

## Linux laptop: 2026-12-14 refresh

Release builds, 5 runs per app. Startup and RSS are medians; idle CPU is the worst run.

### Startup, idle memory and idle CPU

| App | Startup | Idle RSS | Idle CPU |
| --- | ---: | ---: | ---: |
| `hello` | 28 ms | 24.5 MiB | 0.00% |
| `explorer` | 28 ms | 26.7 MiB | 0.00% |
| `mapper` | 25 ms | 25.8 MiB | 0.00% |
| `baseline-wgpu` | 48 ms | 50.2 MiB | 0.00% |
| `baseline-softbuffer` | 11 ms | 8.0 MiB | 0.00% |

Mapper with the water animating, 5 runs, CPU as the worst run of one core:

| App | CPU | Frames a second (median) |
| --- | ---: | ---: |
| `mapper`, animating (120 Hz display) | 6.60% | 119.9 |

All-theme and other examples (`--example`), measured the same day:

| App | Startup | Idle RSS | Idle CPU |
| --- | ---: | ---: | ---: |
| `gallery` (Classic) | 28 ms | 26.8 MiB | 0.00% |
| `appearance` | 27 ms | 26.7 MiB | 0.00% |
| `ide` (Bevel Studio) | 30 ms | 29.7 MiB | 0.00% |
| `workbench` | 31 ms | 30.1 MiB | 0.00% |
| `notebook` | 28 ms | 26.9 MiB | 0.40% |
| `mail` | 29 ms | 26.8 MiB | 0.00% |
| `reports` | 28 ms | 28.2 MiB | 0.00% |
| `datadesk` | 30 ms | 28.4 MiB | 0.00% |

`notebook` is the only measured app that focuses a text editor (its active MDI `Memo`) at
startup. The caret blink timer wakes every 530 ms and redraws the window twice a second, which
shows as 0.20–0.40% in the harness's 10 ms CPU ticks (1–2 ticks per 5 s). With the editor
unfocused it is 0.00%. Hidden or minimized through KWin's show-desktop, the window receives
`Focused(false)`, the caret timer is canceled and idle CPU is 0 ticks over 5 s. This is the
documented caret timer, not a redraw loop.

### Size

`cargo xtask size` for `hello` on Linux x86_64:

| Artifact | Size | Gzipped |
| --- | ---: | ---: |
| native binary (linux-x86_64, release) | 13 341.2 KiB | 4099.3 KiB |
| wasm (`wasm-release` + `wasm-opt -Oz`) | 2325.5 KiB | 943.3 KiB |
| wasm-bindgen JS glue | 155.7 KiB | 23.4 KiB |

### Browser

Headless Chromium on the Linux laptop's GPU, 5 runs each, release WASM:
`cargo xtask measure --web --example gallery` (2026-12-14) and `cargo xtask measure --web`
for `hello` (2026-12-12):

| App | Backend | GPU (as the browser reports it) | Startup (median) | WASM memory | JS heap | Idle frames (max) | Idle CPU (max) |
| --- | --- | --- | ---: | ---: | ---: | ---: | ---: |
| `hello` | WebGL2 | ANGLE on Vulkan, Intel Mesa | 77 ms | 9.6 MiB | 2.0 MiB | 0 | 0.20% |
| `hello` | WebGPU | Intel xe-3lpg | 64 ms | 9.6 MiB | 1.3 MiB | 0 | 0.00% |
| `gallery` | WebGL2 | ANGLE on Vulkan, Intel Mesa | 90 ms | 11.5 MiB | 2.1 MiB | 0 | 0.00% |
| `gallery` | WebGPU | Intel xe-3lpg | 73 ms | 11.5 MiB | 1.4 MiB | 0 | 0.00% |

The themed apps start in Classic, so the gallery's 11.5 MiB of WASM memory is the embedded
strikes/atlases and the larger example, not a decoded theme texture.

The gallery's one-off theme costs in Chromium (2026-12-14), from the key press that applies
the theme to the next presented frame; the first switch pays atlas decode, recolor, upload
and glyph rebuild. The key delivery and menu close are included, so these are upper bounds.
The scheme switch (recolor, upload, repaint) is the same order as the native measurement. No
console errors or bevel warnings occur while the atlas is decoded and recolored.

| Backend | First theme switch (Classic → XP) | Scheme switch (Luna Blue → Olive Green) |
| --- | ---: | ---: |
| WebGL2 | 22.6 ms | 4.6 ms |
| WebGPU | 22.2 ms | 3.7 ms |

## Example and artifact sizes

Linux x86_64, `cargo xtask size`. Native binaries are unstripped release builds unless a
stripped column is shown; browser builds use `wasm-release` + `wasm-opt -Oz`.

Theme examples, 2026-12-12:

| Example | Themes | Native | Native, stripped | WASM | JS glue |
| --- | --- | ---: | ---: | ---: | ---: |
| `gallery` | XP + Vista | 13929.6 KiB (4299.5 gz) | 9.78 MiB (3.70 gz) | 3119.8 KiB (1249.4 gz) | 155.7 KiB (23.4 gz) |
| `explorer` | XP + Vista | 14289.3 KiB (4411.7 gz) | 10.03 MiB (3.80 gz) | 3125.0 KiB (1260.6 gz) | 154.5 KiB (23.2 gz) |
| `appearance` | XP + Vista | 14143.0 KiB (4359.8 gz) | 9.92 MiB (3.75 gz) | 3183.3 KiB (1274.6 gz) | 155.7 KiB (23.4 gz) |

Additional examples, 2026-12-13:

| Example | Native | Native, gzipped | WASM | WASM, gzipped | JS glue |
| --- | ---: | ---: | ---: | ---: | ---: |
| `ide` | 14524.9 KiB | 4507.2 KiB | 3809.7 KiB | 1512.7 KiB | |
| `workbench` | 14527.9 KiB | 4514.8 KiB | 3846.9 KiB | 1526.6 KiB | 155.7 KiB (23.4 gz) |

`ide` embeds `bevel-mono.bvf` for its code editor. Without that strike its WASM is 3614.6 KiB
(1447.1 KiB gz) and its native binary is unchanged, so the strike costs 195.1 KiB of WASM
(65.6 KiB gz) and nothing native (native builds read it from `assets/fonts/`).

`datadesk` against `explorer` in the same tree, 2026-12-13 (the Data Desk grid plus its own
tree, dataset generator, SQL parser, navigator glyphs and second page):

| Artifact | `datadesk` | `explorer` | Difference |
| --- | ---: | ---: | ---: |
| native binary (linux-x86_64, release) | 14 444.6 KiB | 14 440.3 KiB | +4.3 KiB |
| native, gzipped | 4496.9 KiB | 4465.6 KiB | +31.3 KiB |
| WASM (`wasm-release` + `wasm-opt -Oz`) | 3569.6 KiB | 3544.4 KiB | +25.2 KiB |
| WASM, gzipped | 1426.6 KiB | 1414.1 KiB | +12.5 KiB |
| wasm-bindgen JS glue | 154.5 KiB | 154.5 KiB | — |

The absolute WASM figures differ from the 2026-12-12 table: the two builds here use the
current `wasm-release` profile and theme/atlas data. The comparison is between two builds of
the same tree.

Embedded asset bytes (2026-12-13). Native builds read fonts from disk at startup and pay only
the atlases (about 31 KiB of PNG, decompressed at runtime to one 512×192 and one 768×200 RGBA
texture when a theme is selected). Browser builds embed the atlases and three font strikes:

| Asset | Bytes |
| --- | ---: |
| XP `atlas.png` / `atlas.roles.png` | 5,020 / 15,834 |
| Vista `atlas.png` / `atlas.roles.png` | 6,228 / 13,726 |
| both atlases | 40,808 |
| `bevel-xp-sans.bvf` | 84,441 |
| `bevel-ui-sans.bvf` | 207,450 |
| `bevel-caption-sans.bvf` | 217,574 |
| `bevel-mono.bvf` (Bevel Studio's editor face) | 199,359 |
| three font strikes | 509,465 |
| browser build total (three strikes + both atlases) | 550,273 |

The three strikes grew by 11,548 bytes when the Vista faces moved to unhinted outlines and a
fitted grayscale curve (2026-12-13); the browser build's embedded assets grow by the same
amount before compression. Most of the browser build's asset bytes are the three strikes
(about 498 KiB).

### Accessibility feature size

AccessKit is behind the opt-in `accessibility` feature (desktop targets only; no WASM code or
dependencies), so the default build's size is unchanged. `cargo xtask size --no-web` for
`hello` on Linux x86_64, 2026-12-14:

| Config | Native | Gzipped |
| --- | ---: | ---: |
| default (no `accessibility`) | 13306.4 KiB | 4082.5 KiB |
| `--features accessibility` (`accesskit` 0.25.2 + `accesskit_unix` 0.24.2) | 17253.8 KiB | 5268.8 KiB |
| delta (opt-in cost) | +3947.4 KiB (about 3.95 MB) | +1186.3 KiB |

The opt-in cost is the AccessKit tree/diff core plus the Linux AT-SPI/zbus stack; the Windows
adapter (`accesskit_windows` 0.35.3) is target-specific and was not measured here. `gallery`
enables the feature; the other examples and `hello` use the default features.

### Theme load, recolor and scheme switch

Linux laptop, release build, 2026-12-12. The timing test is
`theme::recolor::tests::time_builtin_theme_load_and_scheme_switch`, best of five per step and
median of three runs. An idle 240×140 frame measures about 0.39 ms.

| Step | XP | Vista |
| --- | ---: | ---: |
| Decode `Theme::xp()`/`Theme::vista()` (manifest + both PNGs) | 1.75 ms | 1.89 ms |
| First themed frame, `set_theme` through the first presented frame | 2.85 ms | 2.86 ms |
| Above the idle frame (includes decode, recolor, upload, extra paint) | 2.40 ms | 2.41 ms |
| Recolor + upload + extra paint (that minus the decode) | 0.65 ms | 0.52 ms |

An edited scheme (XP): recolor + upload + paint is 0.79 ms total, 0.45 ms above idle. The
cost is paid once per distinct palette: editing a role in the appearance editor produces a
new palette and recolors, while switching back to a cached palette only uploads. The XP
(512×192) and Vista (768×200) atlases are smaller than 512×512 and 1024×1024; recoloring is
in the same order as those synthetic sizes.

With XP or Vista applied at startup the first frame costs about 3 ms more and the resident set
about 1.5–2 MiB more than Classic: the decoded neutral atlas, the recolored RGBA copy and the
theme texture. Idle CPU is 0.00% with XP and with Vista active. The tests
`repeated_frames_neither_recolor_nor_upload` and
`switching_themes_uploads_once_per_switch_and_never_per_frame` check that no frame recolors or
uploads the atlas.

## MacBook and Windows laptop: 2026-12-13

Run through `cargo xtask remote <host> -- cargo xtask gui-run [--env
BEVEL_GALLERY_THEME=xp|vista] -- cargo xtask measure [--example gallery,appearance]`, 5 runs
each, release builds. Startup and RSS are medians; idle CPU is the worst run.

| Machine | App | Startup | Idle RSS | Idle CPU |
| --- | --- | ---: | ---: | ---: |
| MacBook (Apple silicon, Metal, 2×) | `hello` | 140 ms | 77.6 MiB | 0.16% |
| MacBook | `gallery`, Classic | 120 ms | 79.1 MiB | 0.14% |
| MacBook | `gallery`, XP | 123 ms | 80.6 MiB | 0.16% |
| MacBook | `gallery`, Vista | 125 ms | 81.2 MiB | 0.16% |
| MacBook | `appearance` | 135 ms | 79.6 MiB | 0.16% |
| Windows laptop (RTX 3070, DX12, 1×) | `hello` | 388 ms | 84.7 MiB | 0.00% |
| Windows laptop | `gallery`, Classic | 394 ms | 85.8 MiB | 0.00% |
| Windows laptop | `gallery`, XP | 398 ms | 86.7 MiB | 0.00% |
| Windows laptop | `gallery`, Vista | 400 ms | 87.2 MiB | 0.00% |
| Windows laptop | `appearance` | 401 ms | 85.8 MiB | 0.00% |

The MacBook's 0.14–0.16% is the same floor its bare baselines show (`baseline-wgpu` 0.14%,
`baseline-softbuffer` 0.16% in the same run), not bevel work. An active XP or Vista theme
costs about 1.5–2 MiB of RSS (the recolored atlas and the theme's strikes) and 3–6 ms of
startup. The native `gallery` binary with both themes is 6,851.1 KiB (2544.3 KiB gz) on macOS
aarch64 and 6,905.5 KiB (2866.0 KiB gz) on Windows x86_64 (`cargo xtask size --no-web --example
gallery`, 2026-12-13).

The Windows backend comparison (2026-12-11, `WGPU_BACKEND`, 3 runs each) explains the choice
of native API first:

| Backend | `hello` startup | `hello` RSS | `baseline-wgpu` startup |
| --- | ---: | ---: | ---: |
| all (wgpu's default; picked Vulkan here) | 696 ms | 130.1 MiB | 660 ms |
| dx12 | 420 ms | 84.5 MiB | 414 ms |
| vulkan | 435 ms | 110.6 MiB | 421 ms |
| gl | 239 ms | 62.1 MiB | 230 ms |

## PickList filtering with 10,000 rows

Recorded 2026-12-15 on the Linux x86_64 laptop, release profile, except for the debug test
build column. The test
`crates/bevel/tests/pickers.rs::ten_thousand_rows_filter_without_visible_lag` filters 10,000
rows of `Record N` / `group N % 97` (four filter changes, then opening and typing nine
characters through the harness):

| Operation | Release | Debug test build |
| --- | ---: | ---: |
| Filter one keystroke over 10,000 rows (average of 4 queries) | 102 µs | 3.27 ms |
| Open list and type 9 characters (filter + harness settle/repaint) | 9.3 ms | 34 ms |

Painting asks only for the visible rows (8–10 rows by default). The filter lowercases the
query once and scans ASCII rows with a byte-window case-insensitive match, and row width is
measured once when the list opens (fixed `.width(...)` skips even that). The unit test
`widgets::pick_list::tests::ten_thousand_row_filter_is_fast` records the same four-query loop
at 17 ms debug (about 4.3 ms per keystroke).

## Findings and decisions

- **Idle CPU is zero** on Linux and Windows and at the system floor on macOS. In the browser,
  idle frames are 0. The only nonzero measured app is `notebook`, from the focused editor's
  caret blink timer.
- **Starting only the native GPU API** cuts startup and memory compared with wgpu's default
  backend enumeration: the 2026-12-11 Windows comparison above shows 420–435 ms with DX12 or
  Vulkan alone against 696 ms with all backends. `render::backend_attempts` falls back to GL
  only when the native API finds no GPU; `WGPU_BACKEND` still overrides.
- **bevel itself adds little**: in the 2026-12-11 comparison its frame, text, glyph atlas and
  widgets added a few milliseconds, a few megabytes of RSS and about 0.8 MiB of binary over
  `baseline-wgpu`.
- **wgpu dominates the cost** against softbuffer: on Linux about 20 ms and 16 MiB, on Windows
  about 350 ms and 73 MiB (2026-12-11). Most of it is loading and initializing the GPU driver,
  so it depends on the machine; the NVIDIA Windows laptop is the slow case, where DX12 alone
  still takes about 0.4 s. On macOS window creation dominates and wgpu adds nothing
  measurable. wgpu also adds about 4 MiB of binary.
- **Binary size**: fat LTO with one codegen unit saves about 10% (2026-12-11). Dropping the
  GLES backend on desktop saves only about 0.5 MiB and loses the fallback for machines
  without Vulkan, so it stays. bevel does not set downstream apps' profiles; apps that care
  can enable LTO and `strip` themselves.
- **WASM is large**: the `hello` build is 2325.5 KiB (943.3 KiB gz) on 2026-12-14, almost all
  of it wgpu with both the WebGPU and WebGL2 paths and naga's WGSL front end. Options if the
  size matters: pre-translate the one shader so naga's WGSL front end can be dropped, or
  offer a WebGL2-only build. Once loaded it is cheap: 9.6–11.5 MiB of WASM memory and 64–90 ms
  to the first frame in Chromium.

## Bundled fonts and the free Classic face (p1-fonts, 2026-12-31)

`bevel` now has a default `bundled-fonts` feature that depends on the separate
`bevel-fonts` crate. It embeds only the faces needed by the compiled-in themes: the free
`bevel Classic Sans` (Liberation Sans, 8 pt 1-bit, 97,262 bytes) and `bevel Mono` (199,359
bytes) for the default Classic-only build; `bevel-xp-sans.bvf` + `bevel-caption-sans.bvf`
only with `theme-xp`; `bevel-vista-sans.bvf` + `bevel-ui-sans.bvf` + `bevel-mono-smooth.bvf`
only with `theme-vista`. The Wine face stays in `assets/fonts/` for bevel's own rendering
tests and is never linked by `bevel-fonts`.

`cargo xtask size --example hello`, Linux x86_64, unstripped release and `wasm-release` +
`wasm-opt -Oz`:

| Artifact | Before (hello with `theme-xp`/`theme-vista` and Wine embedded) | After (default features, Classic only + bundled free faces) | Change |
| --- | ---: | ---: | ---: |
| native binary (linux-x86_64) | 14,457.2 KiB (4,486.7 gz) | 13,872.8 KiB (4,292.5 gz) | −584.4 KiB (−4.0 %), −194.2 gz |
| wasm | 2,459.6 KiB (998.2 gz) | 2,639.3 KiB (1,056.1 gz) | +179.7 KiB (+7.3 %), +57.9 gz |
| wasm-bindgen JS glue | 163.4 KiB (24.3 gz) | 161.7 KiB (24.1 gz) | −1.7 KiB, −0.2 gz |

The native drop is the XP/Vista theme data (`hello` is now a default-feature Classic app);
the WASM growth is the 97,262-byte Classic face plus the 199,359-byte mono face replacing the
26,555-byte Wine face that the old example embedded. `grep -a` on both the release native
binary and `hello_bg.wasm` finds `bevel Classic Sans` and `bevel Mono` and none of `bevel XP
Sans`, `bevel Caption Sans`, `bevel Vista UI Sans`, `bevel UI Sans`, `bevel Mono Smooth` or
`MS Sans Serif`, so the uncompiled themes' font data is absent. The temporary proof apps with
`features = ["theme-xp"]` and `["theme-vista"]` (same 30-line code, `Theme::xp()`/`vista()`)
embed their own faces and render correctly.


### EO Studio: no duplicate faces (2026-12-31)

EO Studio now depends on `bevel-fonts` with only the faces it uses (XP, Vista, UI, Caption,
Arial-metric and Mono) and on `bevel` with `default-features = false` plus its explicit
themes (`theme-classic`, `theme-xp`, `theme-vista`, `native-dialogs`), so bevel's default
`bundled-fonts` faces are not linked a second time. `cargo build --release -p eostudio` on
Linux x86_64: 50,355,408 bytes before, 48,381,584 bytes after (−1,973,824 bytes, −1.92 MiB).
Family-name occurrences in the release binary (`grep -ao <name> | wc -l`): `bevel XP Sans`
11 → 7, `bevel UI Sans` 12 → 8, `bevel Vista UI Sans` 11 → 7, `bevel Caption Sans` 7 → 5,
`bevel Mono` 24 → 8, `bevel Classic Sans` 4 → 0; `MS Sans Serif` stays 102 and `bevel Metric
Sans` 16. EO Studio's faces and license texts now come from `bevel-fonts` constants (the Wine
face stays a path in `assets/fonts`); its license window text is unchanged.
