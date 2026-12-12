# Measurements (M0 item 9, M1 item 9, M2 item 10, M3 item 5)

How expensive is bevel's default stack (winit + wgpu) compared with the least an app can do?
These numbers decide whether wgpu stays the default renderer (DESIGN.md §6).

## How to measure

```sh
cargo xtask measure          # startup, idle memory, idle CPU: hello, explorer, mapper, both
                             # baselines; then the mapper's animation: CPU and frame rate
cargo xtask measure --web    # the same for hello in Chromium, with WebGL2 and with WebGPU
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
| `baseline-wgpu` | bare winit + wgpu: one 300×200 window cleared to a color, same device settings as bevel |
| `baseline-softbuffer` | bare winit + softbuffer: one 300×200 window filled on the CPU |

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


## M4: XP/Vista themes in the examples (items 14 and 15)

2026-12-12. `gallery` and `explorer` now enable `theme-xp` and `theme-vista` in their own
`Cargo.toml`, and the new `appearance` editor enables both too. Native builds load the three
`.bvf` strikes from `assets/fonts/`; the browser builds embed them with `include_bytes!`
(497,917 B of font data, plus the XP 12,382 B and Vista 11,973 B atlas PNGs). `bevel`'s own
default feature set is still Classic-only, and `hello` is unchanged.

`cargo xtask size`, Linux x86_64, unstripped release binaries and `wasm-release` + `wasm-opt
-Oz`; measurements are the tool's KiB and gzipped KiB:

| Example | Artifact | Before item 15 | After | Change |
| --- | --- | ---: | ---: | ---: |
| gallery | native | 13387.9 (4108.4 gz) | 13918.8 (4292.5 gz) | +530.9 (+184.1 gz) |
| gallery | wasm | 2315.0 (935.4 gz) | 3120.5 (1246.7 gz) | +805.5 (+311.3 gz) |
| explorer | native | 13635.3 (4188.2 gz) | 14275.5 (4405.1 gz) | +640.2 (+216.9 gz) |
| explorer | wasm | 2296.8 (940.3 gz) | 3125.8 (1257.9 gz) | +829.0 (+317.6 gz) |
| appearance | native | — | 14131.8 (4353.0 gz) | new |

The native growth is the XP/Vista theme code plus both built-in atlases; the fonts are read
from disk at startup and cost no binary space there. The browser growth is mostly the three
embedded strikes (about 486 KiB) and the atlases (about 24 KiB); the rest is the recolor,
theme-selection and example code. `wasm-bindgen`'s glue is unchanged. The first frame still
starts in Classic and paints no theme texture; `Theme::xp()`/`Theme::vista()` decode their
atlases only when the app selects them, and the recolor is the one-off 1.2–5.4 ms measured in
the M4 item 5 notes. Idle CPU is unchanged at 0 %: the theme texture and atlas are uploaded
only on a theme or scheme change.
