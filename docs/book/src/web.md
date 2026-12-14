# Web and WASM deployment

bevel builds for `wasm32-unknown-unknown`. The same app source runs in the browser: forms
become virtual windows inside one canvas, and the platform supplies the canvas, input, the
clipboard and the animation clock.

## Building

```sh
rustup target add wasm32-unknown-unknown
cargo xtask web --serve                 # debug build, served on http://127.0.0.1:8080/
cargo xtask web --release --serve       # optimized build (runs wasm-opt when installed)
cargo xtask web --example gallery --serve
```

`xtask web` builds the example's WASM, runs `wasm-bindgen` and writes the page it serves.
Install [binaryen](https://github.com/WebAssembly/binaryen) for `wasm-opt`, or set `WASM_OPT`
to its path.

## The app's entry point

On desktop the app calls `bevel::run`; on WASM the same call fills the page's `<body>`. To
mount into a specific element, use `run_in` (WASM only), which needs an `HtmlElement`:

```rust,ignore
#[cfg(target_arch = "wasm32")]
fn main() {
    use wasm_bindgen::JsCast;

    let element = web_sys::window()
        .and_then(|window| window.document())
        .and_then(|document| document.get_element_by_id("app"))
        .and_then(|element| element.dyn_into::<web_sys::HtmlElement>().ok())
        .expect("the page has a #app element");
    if let Err(error) = bevel::run_in::<App>(element) {
        web_sys::console::error_1(&format!("{error}").into());
    }
}
```

A `<canvas>` element is drawn into directly; any other element gets a canvas that fills it.
bevel styles a canvas it creates as 100% of its parent, so the page controls the size.

The app's `Cargo.toml` needs the WASM dependencies the examples use:

```toml
[target.'cfg(target_arch = "wasm32")'.dependencies]
wasm-bindgen.workspace = true
log = "0.4"
web-sys = { workspace = true, features = ["console", "Document", "Element", "HtmlElement", "Window"] }
```

## Differences from desktop

- One OS window: every form is a virtual window inside the canvas. Floating dock windows are
  virtual too.
- Background tasks run on the page's event loop, not on threads, and their futures need not
  be `Send`. A blocking task stalls the page, so await or yield instead.
- The clipboard is asynchronous: a paste arrives through the widget's paste path after
  `Ui::paste_into`, not during the call.
- Dropped files arrive as names and bytes (`DroppedFile { name, bytes, .. }`), because the
  browser never exposes paths. Desktop drops give a path.
- Lock keys are exact from `KeyboardEvent.getModifierState` (`LockKeyState::Known`) once the
  first key event has arrived.
- IME composition uses a transparent textarea at the caret, because winit's web backend has
  no hidden input; its key and composition events are forwarded to the canvas.
- In-app drags use bevel's own pointer events, not HTML5 drag events, so no browser drag
  image is shown; the drop cursor still follows Ctrl/Move/NoDrop.
- `run` installs a panic hook that logs Rust panics to the console.
- `Font::from_bytes` still reads embedded strikes; there is no system font lookup.
- The browser tests are Chromium-only (WebGL2 and WebGPU projects). Firefox works but is not
  automated; check it by hand with `cargo xtask web --serve`.

## Testing in the browser

```sh
cargo xtask web-test                 # all Playwright specs, Chromium
cargo xtask web-test --update        # accept new screenshots
cargo xtask web-test --project=chromium-2x
```

The specs live in `tests/web/`; they load the built examples, drive them and compare
screenshots. See `docs/testing.md` for the full matrix.

Next: [behaviour and look references](references.md).
