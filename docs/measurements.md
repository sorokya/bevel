# Measurements (M0 item 9, M1 item 9, M2 item 10, M3 item 5)

How expensive is bevel's default stack (winit + wgpu) compared with the least an app can do?
These numbers decide whether wgpu stays the default renderer (DESIGN.md §6).

## How to measure

```sh
cargo xtask measure          # startup, idle memory, idle CPU: hello, explorer, mapper, both
                             # baselines; then the mapper's animation: CPU and frame rate
cargo xtask measure --example gallery,appearance   # the all-theme examples instead
cargo xtask measure --web    # the same for hello in Chromium, with WebGL2 and with WebGPU
cargo xtask measure --web --example gallery        # ... including a theme switch in Chromium
cargo xtask size             # hello (or --example <name>): native binary, WASM, JS glue
```

`measure` builds release binaries and runs each app 5 times (`--runs <n>` to change). For
each run:

- **Startup** is the time from spawning the process to the app's first presented frame. Each
  app prints "first frame presented" on stderr right after its first `present`.
- **Idle RSS** is the resident set size 2 s after the first frame.
- **Idle CPU** is the CPU time used over the next 5 s, as a percentage of one core.

The report gives the median startup and RSS, and the worst idle CPU.

The apps:

| App | What it is |
| --- | --- |
| `hello` | bevel's counter example: one 300×200 window with a frame, a label and a button |
| `explorer` | the M2 example: a file-browser-style main window (since M2) |
| `mapper` | the M3 Canvas/Viewport example (since M3) |
| `baseline-wgpu` | bare winit + wgpu: one 300×200 window cleared to a color, same device settings as bevel |
| `baseline-softbuffer` | bare winit + softbuffer: one 300×200 window filled on the CPU |

`measure --example gallery,appearance` replaces the native list with those all-theme examples
(the mapper animation is skipped). `BEVEL_GALLERY_THEME=xp` or `=vista` makes the gallery
apply a theme during `init`, so idle memory and CPU can be sampled with a theme texture
uploaded. `measure --web --example gallery,appearance` measures those pages in Chromium and
also times the gallery's first theme switch and a scheme switch.

Each app uses the same winit version and features as bevel.

## Results

All three machines on 2026-12-11. The tables show the current code, which starts only the
platform's native GPU API (see "Findings"); `baseline-wgpu` deliberately keeps wgpu's
default, which starts every backend.

### Linux laptop

Intel Core Ultra 5 335 (Panther Lake, integrated GPU), 30 GiB RAM, Arch Linux, KDE Plasma 6.8
on Wayland, scale factor 2, Mesa 26.3.1 (Vulkan), rustc 1.100.1.

| App | Startup (median) | Idle RSS (median) | Idle CPU (max) |
| --- | ---: | ---: | ---: |
| hello | 27 ms | 24.1 MiB | 0.00 % |
| baseline-wgpu | 46 ms | 51.0 MiB | 0.00 % |
| baseline-softbuffer | 7 ms | 7.9 MiB | 0.00 % |

Before hello started Vulkan alone it took 48 ms and 54.5 MiB: initializing Mesa's GL driver
as well cost about 20 ms and 30 MiB.

Binary sizes (x86_64, stripped; gzip shown because that is roughly what a download costs):

| App | Release profile | + fat LTO, 1 codegen unit |
| --- | ---: | ---: |
| hello | 8.3 MiB (3.1 MiB gz)¹ | 7.5 MiB (3.1 MiB gz) |
| baseline-wgpu | 7.5 MiB (2.8 MiB gz) | 6.3 MiB (2.6 MiB gz) |
| baseline-wgpu, Vulkan only (no GLES) | | 5.8 MiB (2.4 MiB gz) |
| baseline-softbuffer | 3.4 MiB (1.2 MiB gz) | |

¹ With `env_logger`'s default features (which pull in `regex`) hello was 9.2 MiB.

### MacBook

Apple M1 Pro, 16 GiB RAM, macOS 26.7.2, scale factor 2, Metal, rustc 1.99.1. Run over SSH with
`cargo xtask remote mac -- cargo xtask gui-run -- cargo xtask measure` (docs/testing.md).

| App | Startup (median) | Idle RSS (median) | Idle CPU (max) |
| --- | ---: | ---: | ---: |
| hello | 124 ms | 77.4 MiB | 0.16 % |
| baseline-wgpu | 150 ms | 85.6 MiB | 0.16 % |
| baseline-softbuffer | 150 ms | 81.6 MiB | 0.16 % |

hello's release binary (aarch64, not stripped): 5.7 MiB (2.1 MiB gzipped).

The first run found hello at **101 % idle CPU** and 119 MiB: on macOS, winit's
`is_maximized` briefly gives a borderless window a title bar, which reports a resize, and
bevel asked `is_maximized` on every resize. bevel now asks only when the size changed (and
on macOS no longer asks at all; see docs/milestones/M0.md item 2).

### Windows laptop

Intel Core i7-11800H, 64 GiB RAM, NVIDIA GeForce RTX 3070 Laptop GPU (the only GPU Windows
exposes), Windows 10 21H2, scale factor 1, rustc 1.100.1.

| App | Startup (median) | Idle RSS (median) | Idle CPU (max) |
| --- | ---: | ---: | ---: |
| hello | 391 ms | 84.4 MiB | 0.00 % |
| baseline-wgpu | 636 ms | 129.1 MiB | 0.00 % |
| baseline-softbuffer | 38 ms | 11.4 MiB | 0.00 % |

How the backends compare (`WGPU_BACKEND`, 3 runs each, before bevel chose DX12 by itself;
hello then took 696 ms and 130.1 MiB with all of them):

| Backend | hello startup | hello RSS | baseline-wgpu startup |
| --- | ---: | ---: | ---: |
| all (wgpu's default; picks Vulkan here) | 696 ms | 130.1 MiB | 660 ms |
| dx12 | 420 ms | 84.5 MiB | 414 ms |
| vulkan | 435 ms | 110.6 MiB | 421 ms |
| gl | 239 ms | 62.1 MiB | 230 ms |

hello's release binary (x86_64; debug info is in the separate `.pdb`): 5.9 MiB (2.4 MiB
gzipped).

### Browsers

hello's release build (`wasm-release` profile + `wasm-opt -Oz`) is 2023 KiB of WASM (817 KiB
gzipped) plus 153 KiB of JS glue (23 KiB gzipped).

Headless Chromium on the Linux laptop's GPU, 5 runs each (`cargo xtask measure --web`):

| Backend | GPU (as the browser reports it) | Startup (median) | WASM memory | JS heap | Idle frames (max) | Idle CPU (max) |
| --- | --- | ---: | ---: | ---: | ---: | ---: |
| WebGL2 | ANGLE on Vulkan, Intel Mesa | 77 ms | 9.6 MiB | 2.0 MiB | 0 | 0.20 % |
| WebGPU | Intel xe-3lpg | 67 ms | 9.6 MiB | 1.3 MiB | 0 | 0.00 % |

Startup runs from navigation start (fetching and compiling the WASM included) to the first
presented frame. Idle CPU covers all Chromium processes, which Chromium reports in 10 ms
steps: 0.20 % is a single step in 5 s. The memory of the browser and its GPU process isn't
included; it is the browser's, shared with every other tab.

## Findings

- **Idle CPU is zero** everywhere (0.16 % on macOS, the same as the baselines): nothing
  redraws or polls without input. In the browser, hello presents no frames while idle.
- **Start only the native GPU API.** wgpu's default instance initializes every backend it
  has, which costs time and memory even though only one is used. bevel asks for DX12 on
  Windows, Metal on macOS and Vulkan on Linux first, and creates a second instance with the
  rest (GL) only if that finds no GPU (`render::backend_attempts`; `WGPU_BACKEND` still
  overrides). That made hello start in 391 ms instead of 696 ms on Windows (130 → 84 MiB) and
  in 27 ms instead of 48 ms on Linux (55 → 24 MiB). It now beats the bare wgpu baseline.
- **bevel itself costs little:** its frame, text, glyph atlas and widgets add a few
  milliseconds and megabytes, and about 0.8 MiB of binary.
- **wgpu is the cost**, compared with softbuffer: on Linux about 20 ms and 16 MiB, on Windows
  about 350 ms and 73 MiB. Most of it is loading and initializing the GPU driver, so it
  depends on the machine. The NVIDIA laptop is the slow case: DX12 alone still takes 0.4 s
  there. On macOS window creation dominates and wgpu adds nothing measurable. wgpu also
  adds about 4 MiB of binary.
- **Binary size:** fat LTO saves about 10 %. Dropping the GLES backend on desktop saves only
  about 0.5 MiB and loses the fallback for machines without Vulkan, so we keep it. bevel does
  not set downstream apps' profiles; apps that care can enable LTO and `strip` themselves.
- **WASM is large** (817 KiB gzipped), almost all of it wgpu with both the WebGPU and WebGL2
  paths and naga's WGSL front end. Options for later: pre-translate the one shader so naga's
  WGSL front end can be dropped, or offer a WebGL2-only build. Once loaded it is cheap: under
  10 MiB of WASM memory and 80 ms to the first frame.

## Conclusion

wgpu stays the default renderer. On every machine idle CPU is zero and the first frame comes
quickly enough for a desktop tool: 27 ms on Linux, 124 ms on macOS, 391 ms on the Windows
laptop, and under 80 ms in a browser. The memory is mostly the GPU driver, which every
GPU-accelerated app pays and which counts for less than it looks (much of it is shared
library pages).

Windows remains the slowest, and that is the NVIDIA driver; a machine with an integrated GPU
is worth measuring when one is available.

A CPU backend (softbuffer) would bring startup under 40 ms and memory under 12 MiB on Linux
and Windows. It remains a worthwhile *optional* backend for tiny utilities, with the strongest
case on Windows, but bevel doesn't need it to be usable.

## M1: the core widgets

Linux laptop, 2026-12-11, after M1 added the widget tree, layout, keyboard handling, scheme
files (serde + RON), the clipboard (arboard) and six widgets.

| | M0 | M1 |
| --- | ---: | ---: |
| hello, stripped x86_64 binary | 8.3 MiB (3.1 MiB gz) | 8.9 MiB (3.4 MiB gz) |
| gallery, stripped x86_64 binary | | 9.1 MiB |
| hello WASM, `wasm-release` + `wasm-opt -Oz` | 2023 KiB (817 KiB gz) | 2141 KiB (862 KiB gz) |
| gallery WASM | | 2207 KiB (889 KiB gz) |
| hello startup (median of 5) | 27 ms | 27 ms |
| hello idle RSS | 24.1 MiB | 24.3 MiB |
| hello idle CPU | 0.00 % | 0.00 % |
| gallery idle CPU (no Edit focused) | | 0 ticks in 5 s |

The new dependencies are arboard (with its X11 and Wayland clipboard code) on desktop, and
serde and RON everywhere; how much each costs wasn't measured separately. The WASM build
doesn't include arboard, so its 45 KiB (gzipped) of growth is bevel's new code plus serde
and RON. The gallery, which uses every widget, is 0.2 MiB larger than hello.

While an Edit has the focus, the caret blinks every 530 ms, which redraws the window twice
a second.


## M2: the app widgets

2026-12-12, after M2 added popups, menus, scroll bars, images, the toolbar and status bar,
lists, combo boxes, the list and tree views, pages, the splitter, the scroll box and
message boxes. `measure` now runs the explorer example as well: a 640×460 main window with
a menu bar, a toolbar with images, a tree, a list view, a splitter and a status bar.

Linux laptop:

| | M1 | M2 |
| --- | ---: | ---: |
| hello, stripped x86_64 binary | 8.9 MiB (3.4 MiB gz) | 9.0 MiB (3.4 MiB gz) |
| gallery, stripped x86_64 binary | 9.1 MiB | 9.2 MiB (3.5 MiB gz) |
| explorer, stripped x86_64 binary | | 9.4 MiB (3.6 MiB gz) |
| hello WASM, `wasm-release` + `wasm-opt -Oz` | 2141 KiB (862 KiB gz) | 2201 KiB (887 KiB gz) |
| gallery WASM | 2207 KiB (889 KiB gz) | 2269 KiB (916 KiB gz) |
| explorer WASM | | 2252 KiB (920 KiB gz) |

Startup, idle memory and idle CPU (median of 5 runs; CPU is the worst run):

| Machine | hello | explorer | baseline-wgpu |
| --- | ---: | ---: | ---: |
| Linux laptop | 23 ms, 24.3 MiB, 0.00 % | 26 ms, 25.1 MiB, 0.00 % | 38 ms, 50.8 MiB, 0.00 % |
| MacBook | 140 ms, 77.4 MiB, 0.16 % | 141 ms, 79.0 MiB, 0.16 % | 170 ms, 86.0 MiB, 0.14 % |
| Windows laptop | 393 ms, 83.9 MiB, 0.00 % | 381 ms, 84.5 MiB, 0.00 % | 637 ms, 129.1 MiB, 0.00 % |

A full main window costs at most 3 ms and 2 MiB more than hello's one button (on Windows
the difference is lost in the driver's noise): the widgets,
the icons in the atlas and the extra glyphs. M2's code adds about 0.1 MiB to every binary
(hello uses none of it) and 25 KiB of gzipped WASM. Nothing uses CPU while idle; the explorer
starts with its tree focused, which has no caret.


## M3: custom rendering

2026-12-12, after M3 added Canvas, Viewport, background tasks, app timers, the progress bar
and the track bar. `measure` now runs the mapper example as well: a 640×480 window whose map
is drawn by the app's own wgpu pipeline into a Viewport, with two Canvases, a track bar and
a status bar. It then runs the mapper again with its water animating (`MAPPER_ANIMATE=1`)
and reports CPU over the 5-second window and the frame rate the app logs from its `on_frame`
messages.

Linux laptop:

| | M2 | M3 |
| --- | ---: | ---: |
| hello, stripped x86_64 binary | 9.0 MiB (3.4 MiB gz) | 9.0 MiB (3.4 MiB gz) |
| gallery, stripped | 9.2 MiB (3.5 MiB gz) | 9.2 MiB (3.5 MiB gz) |
| explorer, stripped | 9.4 MiB (3.6 MiB gz) | 9.4 MiB (3.6 MiB gz) |
| mapper, stripped | | 9.2 MiB (3.5 MiB gz) |
| hello WASM, `wasm-release` + `wasm-opt -Oz` | 2201 KiB (887 KiB gz) | 2210 KiB (892 KiB gz) |
| gallery WASM | 2269 KiB (916 KiB gz) | 2279 KiB (920 KiB gz) |
| explorer WASM | 2252 KiB (920 KiB gz) | 2262 KiB (925 KiB gz) |
| mapper WASM | | 2175 KiB (885 KiB gz) |

Startup, idle memory and idle CPU (median of 5 runs; CPU is the worst run):

| Machine | hello | explorer | mapper | baseline-wgpu |
| --- | ---: | ---: | ---: | ---: |
| Linux laptop | 21 ms, 24.5 MiB, 0.00 % | 26 ms, 25.1 MiB, 0.00 % | 29 ms, 26.0 MiB, 0.00 % | 47 ms, 50.7 MiB, 0.00 % |
| MacBook | 144 ms, 77.5 MiB, 0.12 % | 133 ms, 79.1 MiB, 0.12 % | 133 ms, 79.6 MiB, 0.12 % | 157 ms, 85.9 MiB, 0.10 % |
| Windows laptop | 392 ms, 84.6 MiB, 0.00 % | 383 ms, 84.4 MiB, 0.00 % | 424 ms, 86.5 MiB, 0.00 % | 646 ms, 128.9 MiB, 0.00 % |

The mapper animating (5 runs; CPU is the worst run, as a share of one core):

| Machine | CPU | Frames a second (median) |
| --- | ---: | ---: |
| Linux laptop (120 Hz display) | 8.0 % | 119.9 |
| MacBook (120 frames a second, so a 120 Hz display) | 36.9 % | 119.9 |
| Windows laptop, desktop shown over RDP | 0.6 % | 32.0 |

M3 adds about 9 KiB of WASM (5 KiB gzipped) to every app and nothing measurable to native
binaries. The mapper's WASM came out 35 KiB smaller than hello's; why wasn't investigated
(both link the same bevel, and `wasm-opt` keeps what each app reaches). Its idle CPU is
zero: the map is rendered once and then only after a change. While the water animates, it renders a frame
for every display refresh and nothing in between: 8 % of a core for 120 frames a second
on the Linux laptop's GPU, and 37 % on the MacBook. On macOS even the softbuffer baseline
shows 0.12 % while idle, so that is the system's share, not bevel's. Why an animating
frame costs more than four times as much CPU on macOS wasn't investigated. The Windows
laptop's desktop was being shown over Remote Desktop during the run, which usually limits
it to about 30 frames a second; that probably explains its 32 frames and its low CPU, but
a run on its own display wasn't made.


## M4: XP/Vista themes

2026-12-12. XP and Vista are data themes behind `theme-xp` and `theme-vista`; Classic stays
the only default feature and `hello` stays a Classic-only app. `gallery`, `explorer` and
`appearance` enable both features in their own `Cargo.toml`. Native builds read the three
`.bvf` strikes from `crates/bevel-fonts/fonts/`; browser builds embed them with `include_bytes!`, together
with both built-in atlases. `bevel` itself packages the atlases but no font data.

### Sizes

`cargo xtask size`, Linux x86_64, unstripped release binaries and `wasm-release` +
`wasm-opt -Oz`; the tool's KiB and gzipped KiB. The stripped rows are the same binaries after
`strip`, for comparison with the earlier milestones:

| Example | Themes | Native | Native, stripped | WASM | JS glue |
| --- | --- | ---: | ---: | ---: | ---: |
| hello | Classic only | 13115.6 (4013.1 gz) | 9.11 MiB (3.45 gz) | 2237.1 (903.8 gz) | 155.7 (23.4 gz) |
| gallery | XP + Vista | 13929.6 (4299.5 gz) | 9.78 MiB (3.70 gz) | 3119.8 (1249.4 gz) | 155.7 (23.4 gz) |
| explorer | XP + Vista | 14289.3 (4411.7 gz) | 10.03 MiB (3.80 gz) | 3125.0 (1260.6 gz) | 154.5 (23.2 gz) |
| appearance | XP + Vista | 14143.0 (4359.8 gz) | 9.92 MiB (3.75 gz) | 3183.3 (1274.6 gz) | 155.7 (23.4 gz) |

Against M3's stripped numbers, `hello` is 9.11 vs 9.0 MiB native and 2237.1 vs 2210 KiB of
WASM (903.8 vs 892 KiB gzipped). The theme data is not in it: M4's shared theme resolution,
text styles and nine-slice path are compiled into Classic-only builds and add about 0.1 MiB
native and 27 KiB of WASM. Nothing else changed in `hello`.

Growth over the pre-theme item-15 baseline (same `xtask size` units):

| Example | Native | WASM |
| --- | ---: | ---: |
| gallery | +541.7 KiB (+191.1 gz) | +804.8 KiB (+314.0 gz) |
| explorer | +654.0 KiB (+223.5 gz) | +828.2 KiB (+320.3 gz) |
| appearance | new | new |

Asset bytes embedded by the browser build (and by the native binary for the atlases):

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
| browser build total | 550,273 |

The three strikes grew by 11,548 bytes when the Vista faces moved to unhinted outlines and
the fitted grayscale curve (2026-12-13); the browser build's embedded assets grow by the same
amount before compression. Most of the browser growth is still the three strikes (about 498
KiB). Native builds read them
from disk at startup and pay only the atlases (about 31 KiB of PNG, decompressed at runtime to
one 512×192 and one 768×200 RGBA texture when a theme is selected). `wasm-bindgen`'s glue is
unchanged.

The `ide` example (added in M5 and not in the M4 table above) embeds `bevel-mono.bvf` for the
code editor. Measured 2026-12-13 with `cargo xtask size --example ide`: WASM 3809.7 KiB
(1512.7 KiB gzipped), native 14524.9 KiB (4507.2 gzipped). With the strike removed the WASM
is 3614.6 KiB (1447.1 gzipped) and native is unchanged, so embedding bevel Mono costs
**+195.1 KiB of WASM, +65.6 KiB gzipped** and nothing native (native builds read it from
`crates/bevel-fonts/fonts/`). `bevel-mono-smooth.bvf` (804,140 bytes) is used only by the Vista Notepad
lookalike in the test binary, not by an example.

The `workbench` example (added after M5) embeds the same strikes as `ide`, including bevel
Mono for its C# page. Measured 2026-12-13 with `cargo xtask size --example workbench`: WASM
3846.9 KiB (1526.6 KiB gzipped), native 14527.9 KiB (4514.8 KiB gzipped), and 155.7 KiB
(23.4 KiB gzipped) of `wasm-bindgen` glue. The extra docking host and categorized property
grid do not change the atlas or add a dependency.

### Accessibility feature size

AccessKit is behind the opt-in `accessibility` feature (desktop targets only; no WASM code
or dependencies), so the default build's size is unchanged. `cargo xtask size --no-web` for
`hello` on Linux x86_64:

| Config | Native | Gzipped |
| --- | ---: | ---: |
| default (no `accessibility`; effectively the pre-AccessKit size) | 13306.4 KiB | 4082.5 KiB |
| `--features accessibility` (`accesskit` 0.25.2 + `accesskit_unix` 0.24.2) | 17253.8 KiB | 5268.8 KiB |
| delta (opt-in cost) | +3947.4 KiB (about 3.95 MB) | +1186.3 KiB |

The default is within 2.7 KiB (0.02%) of the 13303.7 KiB pre-AccessKit baseline; the
AccessKit dependency is not in it. The opt-in growth is the AccessKit tree/diff core plus the
Linux AT-SPI/zbus stack; the Windows
adapter (`accesskit_windows` 0.35.3) is target-specific and was not measured here. `gallery`
enables the feature as the showcase; the other examples and `hello` use the default features.

### Startup, idle memory and idle CPU

Linux laptop, 5 runs each, median startup and RSS, worst idle CPU. `gallery` and `appearance`
start in Classic unless `BEVEL_GALLERY_THEME` is set (a measurement hook in the gallery: XP or
Vista is applied during `init`, before the first frame):

| App | Startup | Idle RSS | Idle CPU |
| --- | ---: | ---: | ---: |
| hello (Classic only) | 27 ms | 22.6 MiB | 0.00 % |
| gallery, Classic | 27 ms | 25.6 MiB | 0.00 % |
| gallery, XP | 30 ms | 27.1 MiB | 0.00 % |
| gallery, Vista | 31 ms | 27.6 MiB | 0.00 % |
| explorer (Classic first frame) | 33 ms | 26.2 MiB | 0.00 % |
| appearance (Classic first frame) | 33 ms | 26.1 MiB | 0.00 % |
| baseline-wgpu | 43 ms | 50.5 MiB | 0.00 % |
| baseline-softbuffer | 7 ms | 8.0 MiB | 0.00 % |

`hello` matches M3 (21–27 ms, 24.5 MiB, 0.00 %) within run-to-run noise: it never decodes a
theme. The theme examples start in Classic and paint no theme texture, so their first frame is
Classic too. With XP or Vista applied during `init` the first frame costs about 3 ms more and
the resident set about 1.5–2 MiB: the decoded neutral atlas, the recolored RGBA copy and the
theme texture. **Idle CPU is 0.00 % with XP and with Vista active**, and the existing
`repeated_frames_neither_recolor_nor_upload`/`switching_themes_uploads_once_per_switch_and_never_per_frame`
tests prove no frame recolors or uploads the atlas.

### Theme load, recolor and scheme switch

Release build on the Linux laptop, the ignored timing test
`time_builtin_theme_load_and_scheme_switch` (best of five per step, median of three runs;
an idle 240×140 frame measures about 0.39 ms):

| Step | XP | Vista |
| --- | ---: | ---: |
| Decode `Theme::xp()`/`vista()` (manifest + both PNGs) | 1.75 ms | 1.89 ms |
| First themed frame, `set_theme` through the first presented frame | 2.85 ms | 2.86 ms |
| ...above the idle frame (includes decode, recolor, upload, extra paint) | 2.40 ms | 2.41 ms |
| Recolor + upload + extra paint (that minus the decode) | 0.65 ms | 0.52 ms |
| Edited scheme: recolor + upload + paint | 0.79 ms total, 0.45 ms above idle | |

The atlas recolors are the same order as the item-5 synthetic measurements (1.2 ms for 512×512,
5.0 ms for 1024×1024): XP's 512×192 and Vista's 768×200 are smaller, and the cost is paid once
per distinct palette. Editing a role in the appearance editor produces a new palette, so it
recolors; switching back to a cached palette only uploads.

### MacBook and Windows laptop

Run on 2026-12-13 through `cargo xtask remote <host> -- cargo xtask gui-run [--env
BEVEL_GALLERY_THEME=xp|vista] -- cargo xtask measure [--example gallery,appearance]`, 5 runs
each, release builds:

| Machine | App | Startup | Idle RSS | Idle CPU |
| --- | --- | ---: | ---: | ---: |
| MacBook (Apple M1 Pro, Metal, 2×) | hello | 140 ms | 77.6 MiB | 0.16 % |
| MacBook | gallery, Classic | 120 ms | 79.1 MiB | 0.14 % |
| MacBook | gallery, XP | 123 ms | 80.6 MiB | 0.16 % |
| MacBook | gallery, Vista | 125 ms | 81.2 MiB | 0.16 % |
| MacBook | appearance | 135 ms | 79.6 MiB | 0.16 % |
| Windows laptop (RTX 3070, DX12, 1×) | hello | 388 ms | 84.7 MiB | 0.00 % |
| Windows laptop | gallery, Classic | 394 ms | 85.8 MiB | 0.00 % |
| Windows laptop | gallery, XP | 398 ms | 86.7 MiB | 0.00 % |
| Windows laptop | gallery, Vista | 400 ms | 87.2 MiB | 0.00 % |
| Windows laptop | appearance | 401 ms | 85.8 MiB | 0.00 % |

`hello` is within run-to-run noise of M0 on both machines (MacBook 124 ms / 77.4 MiB, Windows
391 ms / 84.4 MiB); the MacBook's 0.14–0.16 % idle CPU is the same floor its baselines show
(`baseline-wgpu` 0.14 %, `baseline-softbuffer` 0.16 % in this run), not bevel work. An active
XP or Vista theme costs about 1.5–2 MiB of RSS (the recolored atlas and the theme's strikes)
and 3–6 ms of startup. Native gallery binary with both themes: 6,851.1 KiB (2,544.3 gz) on
macOS aarch64, 6,905.5 KiB (2,866.0 gz) on Windows x86_64 (`cargo xtask size --no-web
--example gallery`).

### Browser

Headless Chromium on the Linux laptop's GPU, 5 runs each, release WASM (`wasm-release` +
`wasm-opt -Oz`), `cargo xtask measure --web` for hello and
`cargo xtask measure --web --example gallery,appearance` for the theme examples:

| App | Backend | GPU (as the browser reports it) | Startup (median) | WASM memory | JS heap | Idle frames (max) | Idle CPU (max) |
| --- | --- | --- | ---: | ---: | ---: | ---: | ---: |
| hello | WebGL2 | ANGLE on Vulkan, Intel Mesa | 77 ms | 9.6 MiB | 2.0 MiB | 0 | 0.20 % |
| hello | WebGPU | Intel xe-3lpg | 64 ms | 9.6 MiB | 1.3 MiB | 0 | 0.00 % |
| gallery | WebGL2 | ANGLE on Vulkan, Intel Mesa | 88 ms | 10.8 MiB | 2.1 MiB | 0 | 0.20 % |
| gallery | WebGPU | Intel xe-3lpg | 66 ms | 10.8 MiB | 1.4 MiB | 0 | 0.20 % |
| appearance | WebGL2 | ANGLE on Vulkan, Intel Mesa | 195 ms | 10.8 MiB | 2.0 MiB | 0 | 0.20 % |
| appearance | WebGPU | Intel xe-3lpg | 84 ms | 10.8 MiB | 1.3 MiB | 0 | 0.20 % |

The themed apps start in Classic, so 10.8 MiB of WASM memory is the embedded strikes/atlases
and the larger example, not a decoded theme texture. Startup for `appearance` includes its
larger form and font registration. Idle CPU 0.20 % is one 10 ms step in 5 s, as before.

The gallery's one-off theme costs in Chromium (from the key press that applies it to the next
presented frame; the first switch pays atlas decode + recolor + upload + glyph rebuild):

| Backend | First theme switch (Classic → XP) | Scheme switch (Luna Blue → Olive Green) |
| --- | ---: | ---: |
| WebGL2 | 24.5 ms | 4.4 ms |
| WebGPU | 22.2 ms | 3.2 ms |

The key delivery and menu close are included, so this is an upper bound; the scheme switch
(recolor + upload + repaint) is the same order as the native measurement. No console errors or
bevel warnings occur while the atlas is decoded and recolored.


## M5: docking

The dock shell costs no idle work: zones, splitters, tabs, auto-hide timers and floating
windows all redraw only on input, a theme/layout change or a fired one-shot timer. Measured on
the Linux laptop (release, 3 runs, `cargo xtask measure --example ide --runs 3`):

| App | Startup (median) | Idle RSS (median) | Idle CPU (max) |
| --- | ---: | ---: | ---: |
| ide (Bevel Studio with the dock host) | 30 ms | 27.0 MiB | 0.00 % |

The IDE is larger than `hello` because it carries the palette, toolbar, three document panes
and the docking furniture. A floating pane adds one more window and one more wgpu surface to
the same device, atlas, glyph cache and font strikes; the harness cannot drive the UI to open
one during `xtask measure`, so no separate RSS figure is claimed. Startup is unchanged by
docking (30 ms is within the noise of the IDE before phase 2), and an open auto-hide flyout
or a floating window still shows 0.00 % idle CPU because nothing animates and no periodic
timer runs unless the pointer is on an auto-hide tab.

## M6: data grid and Data Desk

`cargo xtask size --no-web` for `hello` is unchanged by the grid: `hello` never constructs one,
so the linker drops the widget (13 225.8 KiB native, 4053.7 KiB gzipped; the same binary as
before the change). The new example and the closest all-theme example measure:

| Artifact | `datadesk` | `explorer` | Difference |
| --- | ---: | ---: | ---: |
| native binary (linux-x86_64, release) | 14 444.6 KiB | 14 440.3 KiB | +4.3 KiB |
| native, gzipped | 4496.9 KiB | 4465.6 KiB | +31.3 KiB |
| wasm (`wasm-release` + `wasm-opt -Oz`) | 3569.6 KiB | 3544.4 KiB | +25.2 KiB |
| wasm, gzipped | 1426.6 KiB | 1414.1 KiB | +12.5 KiB |
| wasm-bindgen JS glue | 154.5 KiB | 154.5 KiB | — |

The grid plus the Data Desk's own tree, dataset generator, SQL parser, navigator glyphs and
second page cost about 25 KiB of WASM over the explorer, so the widget does not move bevel's
size budget noticeably. (The absolute WASM figures are larger than the M4 table above because
that table predates later theme/atlas growth and the current `wasm-release` profile; the
comparison here is between two builds of the same tree, which is what the change affects.)

## M6 refresh: 2026-12-14 (99879d2)

Refreshed after the rest of M6: ComponentPalette, dockable toolbar bands, MdiHost and Bevel
Notebook, Bevel Mail and Bevel Reports, and the Vista caption-frame fix (`99879d2`, 2026-12-14).
Linux laptop, same machine as above, `CARGO_TARGET_DIR` in a separate worktree, release builds,
5 runs per app (median startup/RSS, worst idle CPU).

### Size

`cargo xtask size` for `hello`, native + wasm:

| Artifact | Previous | Now | Change |
| --- | ---: | ---: | ---: |
| native binary (linux-x86_64) | 13 225.8 KiB (4053.7 gz) | 13 341.2 KiB (4099.3 gz) | +115.4 KiB (+0.9 %), +45.6 gz |
| wasm (`wasm-release` + `wasm-opt -Oz`) | 2237.1 KiB (903.8 gz)¹ | 2325.5 KiB (943.3 gz) | +88.4 KiB (+4.0 %), +39.5 gz |
| wasm-bindgen JS glue | 155.7 KiB (23.4 gz) | 155.7 KiB (23.4 gz) | — |

¹ The previous native figure is the M6 data-grid note (same tree before the later M6 work);
the previous WASM figure is the M4 table, which predates the M5/M6 growth and the current
`wasm-release` profile. The M6 delta is small; the WASM figure is cumulative since M4.

### Startup and idle memory/CPU

Default `cargo xtask measure` roster, next to the previous Linux laptop figures:

| App | Startup (prev → now) | Idle RSS (prev → now) | Idle CPU (now) |
| --- | ---: | ---: | ---: |
| hello | 27 → 28 ms | 22.6 → 24.5 MiB | 0.00 % |
| explorer | 33 → 28 ms | 26.2 → 26.7 MiB | 0.00 % |
| mapper | 29 → 25 ms | 26.0 → 25.8 MiB | 0.00 % |
| baseline-wgpu | 43 → 48 ms | 50.5 → 50.2 MiB | 0.00 % |
| baseline-softbuffer | 7 → 11 ms | 8.0 → 8.0 MiB | 0.00 % |

The mapper animating was 6.60 % CPU (max) at 119.9 frames a second, down from 8.0 % in M3 at
the same frame rate.

All-theme examples and the newer M6 examples (`cargo xtask measure --example
gallery,appearance` and `--example ide,workbench,notebook`, plus `--example
mail,reports,datadesk`):

| App | Startup (median) | Idle RSS (median) | Idle CPU (max) |
| --- | ---: | ---: | ---: |
| gallery, Classic | 28 ms (M4: 27) | 26.8 MiB (M4: 25.6) | 0.00 % |
| appearance | 27 ms (M4: 33) | 26.7 MiB (M4: 26.1) | 0.00 % |
| ide (Bevel Studio) | 30 ms (M5: 30) | 29.7 MiB (M5: 27.0) | 0.00 % |
| workbench | 31 ms | 30.1 MiB | 0.00 % |
| notebook | 28 ms | 26.9 MiB | 0.40 % |
| mail | 29 ms | 26.8 MiB | 0.00 % |
| reports | 28 ms | 28.2 MiB | 0.00 % |
| datadesk | 30 ms | 28.4 MiB | 0.00 % |

`measure` accepts arbitrary comma-separated example names through `--example`. `ide`,
`workbench`, `mail`, `reports` and `datadesk` all stay at 0.00 % idle CPU. `notebook` is the
only app that focuses a text editor (its active MDI `Memo`) at startup: the caret blink timer
wakes every 530 ms and redraws the window twice a second, which shows up as 0.20–0.40 % in the
harness' 10 ms CPU ticks (1–2 ticks per 5 s). That is the documented caret timer, not a redraw
loop; with an unfocused editor it is 0.00 %. Confirmed with the window hidden/minimized through
KWin's show-desktop (the window receives `Focused(false)` and the caret timer is cancelled):
0 CPU ticks over 5 s.

### Browser

`cargo xtask measure --web --example gallery`, headless Chromium on the same GPU:

| Backend | GPU (browser) | Startup | WASM memory | JS heap | Idle frames | Idle CPU |
| --- | --- | ---: | ---: | ---: | ---: | ---: |
| WebGL2 | ANGLE on Vulkan, Intel Mesa | 90 ms (M4: 88) | 11.5 MiB (M4: 10.8) | 2.1 MiB | 0 | 0.00 % (M4: 0.20 %) |
| WebGPU | Intel xe-3lpg | 73 ms (M4: 66) | 11.5 MiB (M4: 10.8) | 1.4 MiB | 0 | 0.00 % (M4: 0.20 %) |

Gallery theme costs (upper bound including key delivery and menu close): WebGL2 22.6 ms for
the first Classic → XP switch and 4.6 ms for the Luna Blue → Olive Green scheme switch; WebGPU
22.2 ms and 3.7 ms (M4: 24.5 / 4.4 ms and 22.2 / 3.2 ms). Idle frames are still 0, and idle CPU
is below the 0.2 % (one 10 ms step) floor in both backends.

### Regressions over 10 %

- **baseline-softbuffer startup 7 → 11 ms (+57 %)** and **baseline-wgpu 43 → 48 ms (+11.6 %)**:
  4–5 ms absolute changes in the bare baselines (not bevel code); process spawn and GPU init
  noise on this laptop, with the earlier runs of this session also seeing 7–8 ms and 38–48 ms.
- **ide idle RSS 27.0 → 29.7 MiB (+10.0 %)**: Bevel Studio now constructs the M6 component
  palette, its properties editor and the additional M6 dialogs/panes; startup is unchanged and
  idle CPU is still 0.00 %.
- **gallery WebGPU startup 66 → 73 ms (+10.6 %)**: 7 ms, one headless measurement; WebGL2 moved
  only 88 → 90 ms and idle CPU/frames are unchanged. Gallery also gained controls since M4.
- **gallery WebGPU scheme switch 3.2 → 3.7 ms (+0.5 ms)**: sub-millisecond timing noise.
- **notebook idle CPU 0.40 %**: explained above by the focused Memo's caret blink timer (a
  single 10 ms tick per 5 s; 0 ticks when hidden/minimized), not an idle redraw regression.

No code changes were needed: all measured idle processes are at the timer-free 0 % floor
except the expected caret blink, and no per-frame allocation or continuous redraw was found.

## M6: PickList filtering with 10,000 rows

`crates/bevel/tests/pickers.rs::ten_thousand_rows_filter_without_visible_lag` measures the
built-in local substring filter over 10,000 rows of `Record N` / `group N % 97` (four
filter changes, then opening and typing nine characters through the harness on this Linux
x86_64 laptop, release profile):

| Operation | Release | Debug test build |
| --- | ---: | ---: |
| Filter one keystroke over 10,000 rows (average of 4 queries) | 102 µs | 3.27 ms |
| Open list and type 9 characters (filter + harness settle/repaint) | 9.3 ms | 34 ms |

Painting asks only for the visible rows (8–10 rows by default), the filter lowercases the
query once and scans ASCII rows with a byte-window case-insensitive match, and the row width
is measured once when the list opens (fixed `.width(...)` skips even that). The unit test
`widgets::pick_list::tests::ten_thousand_row_filter_is_fast` records the same four-query
loop at 17 ms debug (~4.3 ms per keystroke).

## M6: bundled fonts and the free Classic face (p1-fonts, 2026-12-31)

`bevel` now has a default `bundled-fonts` feature that depends on the separate
`bevel-fonts` crate. It embeds only the faces needed by the compiled-in themes: the free
`bevel Classic Sans` (Liberation Sans, 8 pt 1-bit, 97,525 bytes) and `bevel Mono` (199,359
bytes) for the default Classic-only build; `bevel-xp-sans.bvf` + `bevel-caption-sans.bvf`
only with `theme-xp`; `bevel-vista-sans.bvf` + `bevel-ui-sans.bvf` + `bevel-mono-smooth.bvf`
only with `theme-vista`. The Wine face stays in `assets/fonts/` for existing examples,
snapshots and EO Studio and is never linked by `bevel-fonts`.

`cargo xtask size --example hello`, Linux x86_64, unstripped release and `wasm-release` +
`wasm-opt -Oz`:

| Artifact | Before (hello with `theme-xp`/`theme-vista` and Wine embedded) | After (default features, Classic only + bundled free faces) | Change |
| --- | ---: | ---: | ---: |
| native binary (linux-x86_64) | 14,457.2 KiB (4,486.7 gz) | 13,872.9 KiB (4,292.5 gz) | −584.3 KiB (−4.0 %), −194.2 gz |
| wasm | 2,459.6 KiB (998.2 gz) | 2,639.5 KiB (1,055.8 gz) | +179.9 KiB (+7.3 %), +57.6 gz |
| wasm-bindgen JS glue | 163.4 KiB (24.3 gz) | 161.7 KiB (24.1 gz) | −1.7 KiB, −0.2 gz |

The native drop is the XP/Vista theme data (`hello` is now a default-feature Classic app);
the WASM growth is the 97,525-byte Classic face plus the 199,359-byte mono face replacing the
26,555-byte Wine face that the old example embedded. `grep -a` on both the release native
binary and `hello_bg.wasm` finds `bevel Classic Sans` and `bevel Mono` and none of `bevel XP
Sans`, `bevel Caption Sans`, `bevel Vista UI Sans`, `bevel UI Sans`, `bevel Mono Smooth` or
`MS Sans Serif`, so the uncompiled themes' font data is absent. The temporary proof apps with
`features = ["theme-xp"]` and `["theme-vista"]` (same 30-line code, `Theme::xp()`/`vista()`)
embed their own faces and render correctly.
