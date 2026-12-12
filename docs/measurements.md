# Measurements (M0 item 9)

How expensive is bevel's default stack (winit + wgpu) compared with the least an app can do?
These numbers decide whether wgpu stays the default renderer (DESIGN.md §6).

## How to measure

```sh
cargo xtask measure          # startup, idle memory, idle CPU: hello and both baselines
cargo xtask measure --web    # the same for hello in Chromium, with WebGL2 and with WebGPU
cargo xtask size             # hello: native binary, WASM, JS glue (raw and gzipped)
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
