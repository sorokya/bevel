# Testing

bevel's headless harness runs an app without a display. It lays out forms, injects pointer,
keyboard, IME, clipboard, timer and file-drop input through the normal hit testing and
dispatch, and renders frames offscreen through a GPU adapter or software Vulkan/OpenGL
fallback. Tests use the same widgets and event path as a real window. The harness is
available on non-WASM targets as `bevel::testing::Harness`.

```rust
{{#include ../samples/src/bin/testing.rs}}
```

`Harness::<App>::new(width, height)` starts an in-memory desktop of that logical size and
returns `Result<Self, Error>` (it fails when no GPU adapter is available).
`Harness::scaled(width, height, 2)` renders at 2× for HiDPI tests. `app()` borrows the app
state, `ui()` the `Ui`, and `send(message)` runs `update` as if a widget had sent it. Copy
handles out of `harness.app()` before calling another harness method; do not hold a borrow
across a mutable call.

## Input

- Pointer: `pointer_move`, `pointer_enter`, `pointer_leave`, `pointer_down`, `pointer_up`,
  `click`, `right_click`, `double_click` (scripts click counts 1 and 2 independent of elapsed
  time), `drag(from, to)`, `wheel(point, notches)`, `hwheel`, `wheel_notches`,
  `hwheel_notches`, `wheel_pixels`, `pinch`, `pinch_gesture`, and
  `mouse_button(button, pressed)`.
- Keyboard: `press_key(key, modifiers)`, `type_text`, `hold(modifiers)`, `hold_shift`,
  `key_down`, `key_up`. `bevel::testing::command_modifiers()` is Command on macOS, Ctrl
  elsewhere.
- IME: `ime_preedit(text)` and `ime_commit(text)`.
- Clipboard: `clipboard()`, `set_clipboard(text)`, `clipboard_image()`,
  `set_clipboard_image(image)`.
- Time: `run_timers`, `run_timers_after(elapsed)`, `run_due_timers`;
  `wait_for_message(timeout)` waits for a background task or sender. `use_virtual_clock()`
  and `set_elapsed(elapsed)` make `Ui::now()`, timers, tooltips and animation read a
  deterministic clock, so repeated frames are byte-identical.
- Drops: `files_dropped(point, files)`, `file_dropped(point, path)`,
  `files_hover(point, hovered)`, `is_dragging()`, `drag_effect()`.
- Locks: `lock_keys()`.

By handle: `click_widget(handle)`, `focus_widget(handle)`, `has_focus(handle)`,
`widget_rect(handle)`, `form_rect(form)`, `form_client_rect(form)`,
`toolbar_button_rects(handle)`, `cursor()`. By name: `find::<W>("Increment")`,
`widgets::<W>()`, `accessible(handle)`, `widget_tooltips()`. Accessible names are derived
from captions without `&`, which makes tests independent of pixel coordinates. Also
`menu_items()`, `menu_items_with_shortcuts()`, `menu_bar_highlight()` and `form_state(form)`.

## Snapshots

`harness.render()` returns a `testing::Screenshot` with `width`, `height`, `pixels` (RGBA),
`pixel(x, y)`, `save_png(path)` and `Screenshot::load_png(path)`.
`harness.assert_snapshot(name)` renders the desktop and compares it with
`<CARGO_MANIFEST_DIR>/tests/snapshots/<name>.png`. Pixels may differ by at most 2 per channel
to allow for GPU gradient rounding, so a snapshot is not a pixel-exact hardware test. On
failure it writes `<name>.new.png` next to the expected image and panics.

To accept an intentional visual change:

```sh
BEVEL_UPDATE_SNAPSHOTS=1 cargo test
```

Inspect every changed PNG before committing it; committed snapshots are the source of truth.
CI uploads `*.new.png` on failure. Snapshots need a Vulkan or software adapter on Linux CI
(lavapipe is installed there); they work on software adapters without a physical GPU.

## What to test

The examples test themselves with the harness: pointer and keyboard input, message handling,
tree/list/grid editing, dialogs, docking layouts and theme switching. Use a harness test with
keys and widget handles for behavior, and snapshots for appearance and interactions whose
result is only visible in pixels. Snapshots at 2× catch blurry or mis-scaled art.

For keyboard behavior, prefer sending the real key (`press_key(Key::Tab, Modifiers::NONE)`)
and asserting focus, captions or messages rather than calling setters directly. For menus,
assert the accessible names and shortcuts; for tooltips, check `tooltip_text()` or a
snapshot.

## Platform rules in tests

Platform conventions (Command shortcuts, Option word motion, Control+click as context click
and `Cmd+` shortcut names) go through `bevel::is_macos()`. In debug and test builds,
`BEVEL_TEST_PLATFORM=macos` makes it behave as on a Mac, so the suite can run with macOS rules
on Linux or Windows:

```sh
BEVEL_TEST_PLATFORM=macos cargo test --workspace --locked --no-fail-fast
```

Use `command_modifiers()` for command shortcuts and raw `Modifiers::CTRL` only where Ctrl
really stays Ctrl on macOS (Ctrl+Tab, Ctrl+Space and Control+click). Release builds ignore
`BEVEL_TEST_PLATFORM` and use the compile-time target.

## Traps

- Do not hold `harness.app()` or `harness.ui()` borrows across `harness.click(...)` and
  other mutable calls; copy the handles and values first.
- Coordinate clicks depend on window cascade position, frame, menu bar and font size. Use
  `find::<Button<Msg>>("Increment")` and `click_widget` when possible.
- `Harness::new` returns `Result`; a missing GPU adapter is an error, not an empty frame.
- The snapshot directory is relative to `CARGO_MANIFEST_DIR`, so tests in another crate
  write their own `tests/snapshots`.
- `assert_snapshot` compares the whole desktop. Close or dismiss popups and dialogs before
  taking the next snapshot unless the popup is what you are testing.
- `Harness` is `cfg(not(target_arch = "wasm32"))`; gate harness tests with the same cfg so
  the crate still builds for the browser.

Next: [browser](web.md).
