# Measurements (M0 item 9)

How expensive is bevel's default stack (winit + wgpu) compared with the least an app can do?
These numbers decide whether wgpu stays the default renderer (DESIGN.md §6).

## How to measure

```sh
cargo xtask measure          # startup, idle memory, idle CPU: hello and both baselines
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

### Linux laptop: 2026-12-11

Intel Core Ultra 5 335 (Panther Lake, integrated GPU), 30 GiB RAM, Arch Linux, KDE Plasma 6.8
on Wayland, scale factor 2, Mesa 26.3.1 (Vulkan), rustc 1.100.1.

| App | Startup (median) | Idle RSS (median) | Idle CPU (max) |
| --- | ---: | ---: | ---: |
| hello | 48 ms | 54.5 MiB | 0.00 % |
| baseline-wgpu | 39 ms | 51.0 MiB | 0.00 % |
| baseline-softbuffer | 7 ms | 8.0 MiB | 0.00 % |

Binary sizes (x86_64, stripped; gzip shown because that is roughly what a download costs):

| App | Release profile | + fat LTO, 1 codegen unit |
| --- | ---: | ---: |
| hello | 8.3 MiB (3.1 MiB gz)¹ | 7.5 MiB (3.1 MiB gz) |
| baseline-wgpu | 7.5 MiB (2.8 MiB gz) | 6.3 MiB (2.6 MiB gz) |
| baseline-wgpu, Vulkan only (no GLES) | | 5.8 MiB (2.4 MiB gz) |
| baseline-softbuffer | 3.4 MiB (1.2 MiB gz) | |

¹ With `env_logger`'s default features (which pull in `regex`) hello was 9.2 MiB.

Web (hello, `wasm-release` profile + `wasm-opt -Oz`): 2023 KiB WASM (817 KiB gzipped) plus
153 KiB of JS glue (23 KiB gzipped).

### MacBook: 2026-12-11

Apple M1 Pro, 16 GiB RAM, macOS 26.7.2, scale factor 2, Metal, rustc 1.99.1. Run over SSH with
`cargo xtask remote mac -- cargo xtask gui-run -- cargo xtask measure` (docs/testing.md).

| App | Startup (median) | Idle RSS (median) | Idle CPU (max) |
| --- | ---: | ---: | ---: |
| hello | 136 ms | 77.5 MiB | 0.16 % |
| baseline-wgpu | 157 ms | 85.6 MiB | 0.14 % |
| baseline-softbuffer | 163 ms | 77.4 MiB | 0.38 % |

hello's release binary (aarch64, not stripped): 5.7 MiB (2.1 MiB gzipped).

The first run found hello at **101 % idle CPU** and 119 MiB: on macOS, winit's
`is_maximized` briefly gives a borderless window a title bar, which reports a resize, and
bevel asked `is_maximized` on every resize. bevel now asks only when the size changed.

### Windows laptop: 2026-12-11

Intel Core i7-11800H, 64 GiB RAM, NVIDIA GeForce RTX 3070 Laptop GPU (the only GPU Windows
exposes), Windows 10 21H2, scale factor 1, rustc 1.100.1.

| App | Startup (median) | Idle RSS (median) | Idle CPU (max) |
| --- | ---: | ---: | ---: |
| hello | 696 ms | 130.1 MiB | 0.00 % |
| baseline-wgpu | 660 ms | 129.1 MiB | 0.00 % |
| baseline-softbuffer | 42 ms | 11.6 MiB | 0.00 % |

With wgpu limited to one backend (`WGPU_BACKEND`, 3 runs each):

| Backend | hello startup | hello RSS | baseline-wgpu startup |
| --- | ---: | ---: | ---: |
| all (default; picks Vulkan here) | 696 ms | 130.1 MiB | 660 ms |
| dx12 | 420 ms | 84.5 MiB | 414 ms |
| vulkan | 435 ms | 110.6 MiB | 421 ms |
| gl | 239 ms | 62.1 MiB | 230 ms |

hello's release binary (x86_64; debug info is in the separate `.pdb`): 5.9 MiB (2.4 MiB
gzipped).

### Browsers

Not measured yet. Playwright (`cargo xtask web-test`) could time the first frame through the
`data-bevel-frames` counter.

## Findings so far

- **Idle CPU is zero** (under 0.4 % on macOS, the same as the baselines) for all three apps:
  nothing redraws or polls without input.
- **bevel adds little to wgpu** on every OS: within about 35 ms of startup and 4 MiB of
  memory of the bare wgpu window (on macOS it is even slightly below it), and 0.8 MiB of
  binary. Its frame, text, glyph atlas and widgets are cheap.
- **wgpu is the cost:** compared with softbuffer it adds about 32 ms of startup and 43 MiB of
  RSS. Most of that is loading and initializing the Vulkan driver (Mesa's driver and shader
  compiler are mapped into the process), so it depends on the machine and driver. It also
  adds about 4 MiB of binary. On macOS window creation dominates and wgpu adds nothing
  measurable. **On Windows wgpu is slow to start:** about 0.65 s more than softbuffer on
  this machine. Initializing every backend (Vulkan, DX12 and GL) costs about 270 ms of that;
  the rest is the NVIDIA driver itself (DX12 alone still takes 0.4 s).
- **Binary size:** fat LTO saves about 10 %. Dropping the GLES backend on desktop saves only
  about 0.5 MiB and loses the fallback for machines without Vulkan, so we keep it. bevel does
  not set downstream apps' profiles; apps that care can enable LTO and `strip` themselves.
- **WASM is large** (817 KiB gzipped), almost all of it wgpu with both the WebGPU and WebGL2
  paths and naga's WGSL front end. Options for later: pre-translate the one shader so naga's
  WGSL front end can be dropped, or offer a WebGL2-only build.

## Conclusion (provisional)

wgpu is acceptable as the default. 48 ms (Linux) and 136 ms (macOS) to the first frame with
0 % idle CPU are good for a desktop tool. The 50–130 MiB of RSS is mostly the GPU driver,
which every GPU-accelerated app pays and which counts for less than it looks (much of it is
shared library pages).

Windows is the weak spot: 0.7 s to the first frame on this laptop. Two follow-ups:

- Pick backends per platform instead of initializing all of them (DX12 first on Windows, GL as
  the fallback), which saves about 270 ms here. Still honor `WGPU_BACKEND`.
- Measure a Windows machine with an integrated GPU before deciding more; a discrete NVIDIA GPU
  is the slow case.

A CPU backend would bring startup under 50 ms and memory under 12 MiB on Linux and Windows, so
it remains a worthwhile *optional* backend for tiny utilities, and its case is stronger on
Windows. It is not needed to make bevel usable.
