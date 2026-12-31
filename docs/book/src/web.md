# Browser

bevel builds for `wasm32-unknown-unknown`. The same app source runs in the browser: forms
become virtual windows inside one canvas, and the platform supplies the canvas, pointer and
keyboard input, clipboard, files and animation clock.

## Building

```sh
rustup target add wasm32-unknown-unknown
cargo xtask web --serve                 # serve hello on http://127.0.0.1:8080/
cargo xtask web --release --serve       # optimized wasm-release build (runs wasm-opt if available)
cargo xtask web --example gallery --serve
```

`cargo xtask web` builds the chosen example's WASM, runs `wasm-bindgen` and writes an
`index.html` and JS glue. Install [binaryen](https://github.com/WebAssembly/binaryen) for
`wasm-opt`, or set `WASM_OPT` to its path. `--example a,b` serves the first at `/` and the
others under `/<name>/`.

## Entry point

On desktop the app calls `bevel::run`. On WASM the same call fills the page's `<body>`. To
mount into a specific element, use `bevel::run_in` (WASM only), which takes an
`HtmlElement`:

```rust
{{#include ../samples/src/bin/snippets.rs:web-run-in}}
```

A `<canvas>` element is drawn into directly; any other element gets a canvas that fills it.
bevel styles a canvas it creates as 100% of its parent, so the page controls the size. The
sample omits the `Application` implementation; it is the same app you run natively.

The sample crate for this guide shows the WASM dependencies an app needs:

```toml
[target.'cfg(target_arch = "wasm32")'.dependencies]
wasm-bindgen.workspace = true
web-sys = { workspace = true, features = ["console", "Document", "Element", "HtmlElement", "Window"] }
```

For a standalone crate, set `wasm-bindgen = "0.2"` and `web-sys = { version = "0.3", features =
[ ... ] }`; bevel declares the same `wasm-bindgen = "0.2"` range, so Cargo unifies the two
requirements in `Cargo.lock` if you call it directly.

## Differences from desktop

- One OS window: every form is a virtual window inside the canvas. Floating dock windows are
  virtual too.
- Background tasks run on the page event loop, not on threads; their futures need not be
  `Send` (`MaybeSend` is empty in the browser). A blocking task stalls the page, so use
  non-blocking futures or `set_timer` steps.
- The clipboard is asynchronous: a paste arrives through the widget's paste path after
  `Ui::paste_into`, not during the call. `Ui::clipboard_image` returns the last picture copied
  through the UI.
- Dropped files arrive as names and bytes (`DroppedFile { name, bytes, .. }`), because the
  browser never exposes paths. Desktop drops give a path.
- Lock keys are exact from `KeyboardEvent.getModifierState` (`LockKeyState::Known`) once the
  first key event arrives.
- IME composition uses a transparent textarea at the caret, because winit's web backend has
  no hidden input; its key and composition events are forwarded to the canvas.
- In-app drags use bevel's own pointer events, not HTML5 drag events, so there is no browser
  drag image; the drop cursor still follows Ctrl/Move/NoDrop.
- `run` installs a panic hook that logs Rust panics to the console.
- `Font::from_bytes` reads embedded `.bvf` strikes; there is no system font lookup. Include
  the strike bytes in the WASM binary or embed them with `include_bytes!`.
- The canvas backing store is CSS size times `ui_scale`. Fractional browser zoom uses a
  whole-number scale and nearest-neighbor sampling; `image-rendering: pixelated` keeps art
  crisp.

## Browser tests

```sh
cargo xtask web-test                 # Playwright specs in Chromium (WebGL2 and WebGPU)
cargo xtask web-test --update        # accept new screenshots
cargo xtask web-test --project=chromium-2x
```

The specs live in `tests/web/`; they load built examples, drive them with real browser
input, compare screenshots and fail on console errors. Chromium is the automated browser.
Firefox works but has no automated suite; check it by hand with `cargo xtask web --serve`
when web platform code changes. The 2× project covers the device-pixel-ratio canvas sizing.
See [docs/testing.md](../../../docs/testing.md) for the full test matrix.

## Traps

- `bevel::run_in` exists only for `wasm32`; keep it behind `#[cfg(target_arch = "wasm32")]`
  and call `bevel::run` on other targets.
- `Default` assets such as local files are not available in the browser; embed data or fetch
  it asynchronously and deliver it as a message.
- `std::thread::spawn` does not work in the browser; use `Ui::spawn` or timers.
- `FileDialog` and `FolderDialog` need a `MemoryFileSystem` or app-provided `FileSystem` on
  WASM because there is no `StdFileSystem` there.
- Text input in the browser goes through the hidden textarea; test IME and typing through
  `Harness` first, then verify once in Chromium.

Next: [packaging an app](packaging.md).
