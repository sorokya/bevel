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

### Windows laptop, MacBook, browsers

Not measured yet. Run `cargo xtask measure` and `cargo xtask size` there and add a section
like the one above.

## Findings so far

- **Idle CPU is zero** for all three apps: nothing redraws or polls without input.
- **bevel adds little to wgpu:** about 9 ms of startup, 3.5 MiB of memory and 0.8 MiB of
  binary over the bare wgpu window. Its frame, text, glyph atlas and widgets are cheap.
- **wgpu is the cost:** compared with softbuffer it adds about 32 ms of startup and 43 MiB of
  RSS. Most of that is loading and initializing the Vulkan driver (Mesa's driver and shader
  compiler are mapped into the process), so it depends on the machine and driver. It also
  adds about 4 MiB of binary.
- **Binary size:** fat LTO saves about 10 %. Dropping the GLES backend on desktop saves only
  about 0.5 MiB and loses the fallback for machines without Vulkan, so we keep it. bevel does
  not set downstream apps' profiles; apps that care can enable LTO and `strip` themselves.
- **WASM is large** (817 KiB gzipped), almost all of it wgpu with both the WebGPU and WebGL2
  paths and naga's WGSL front end. Options for later: pre-translate the one shader so naga's
  WGSL front end can be dropped, or offer a WebGL2-only build.

## Conclusion (provisional, Linux only)

wgpu is acceptable as the default. On this machine, 48 ms to the first frame and 0 % idle CPU
are good for a desktop tool. The 50 MiB of RSS is mostly the GPU driver, which every
GPU-accelerated app pays and which counts for less than it looks (much of it is shared library
pages). A CPU backend would bring startup under 10 ms and memory under 10 MiB, so it remains a
worthwhile *optional* backend for tiny utilities. It is not needed to make bevel usable.
Confirm this on Windows and macOS before closing M0.
