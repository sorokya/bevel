# Testing apps

bevel's headless harness runs an app without a display. It lays out the forms, injects
pointer, keyboard, IME, clipboard and timer input, and renders frames through the platform's
GPU (or its software fallback), so behaviour and pixels can be asserted in ordinary Rust
tests. It is available as `bevel::testing` on non-WASM targets.

```rust,ignore
use bevel::testing::Harness;
use bevel::{Key, Modifiers, Point};

#[test]
fn increment_counts_clicks() {
    let mut harness = Harness::<App>::new(320, 240).expect("a GPU adapter");
    let label = harness.app().label;

    harness.click(Point::new(59, 78));
    harness.press_key(Key::Char('i'), Modifiers::ALT);

    assert_eq!(harness.app().count, 2);
    assert_eq!(harness.ui()[label].caption(), "2");
    harness.assert_snapshot("counter_2");
}
```

`Harness::new(width, height)` starts a desktop of that logical size. Use
`Harness::with_scale(width, height, scale)` for a 2× display. `app()` borrows the app state,
`ui()` the `Ui`, and `send(message)` runs `update` with a message as if a widget had sent it.

## Input

- Pointer: `pointer_move`, `pointer_enter`, `pointer_leave`, `pointer_down`, `pointer_up`,
  `click`, `right_click`, `double_click` (scripts click counts 1 and 2, independent of
  elapsed time), `drag(from, to)`, `wheel` and `hwheel` (by integer
  notches), `wheel_notches` and `hwheel_notches` (by fractional notches for high-resolution
  wheels), `wheel_pixels` (by device pixels for smooth scrolling/touchpads) and
  `mouse_button(button, pressed)`.
- Keyboard: `press_key(key, modifiers)`, `type_text`, `hold(modifiers)`, `hold_shift`.
  `bevel::testing::command_modifiers()` returns the editing and menu shortcut modifier for
  the active platform rules: Command on macOS, Ctrl elsewhere.

## Testing the macOS rules on another host

Platform conventions (Command shortcuts, Option word motion and text entry, Control+click
as a context click, and `Cmd+` shortcut names) all go through `bevel::is_macos()`. In debug
and test builds, setting `BEVEL_TEST_PLATFORM=macos` makes it answer as on a Mac, so the
whole suite can run with macOS rules on Linux or Windows:

```sh
BEVEL_TEST_PLATFORM=macos cargo test --workspace --locked --no-fail-fast
```

Release builds keep the compile-time target check and ignore the variable. Tests that work
with shortcuts should use `command_modifiers()` for command shortcuts, and raw
`Modifiers::CTRL` only where Ctrl really stays Ctrl on macOS (Ctrl+Tab, Ctrl+Space and the
Control+click context gesture).
- IME: `ime_preedit` and `ime_commit`.
- Clipboard: `clipboard()` and `set_clipboard(text)`.
- Time: `run_timers`, `run_timers_after(elapsed)`, `fire_due_timers`;
  `wait_for_message(timeout)` waits for a background task or sender.

By handle: `click_widget(handle)`, `focus_widget(handle)`, `has_focus(handle)`,
`widget_rect(handle)`, `form_rect(form)` and `form_client_rect(form)`.

By name: every widget reports an accessible role, name, value and state.
`harness.find::<Button<Msg>>("Increment")` finds a widget by name, `widgets::<W>()` lists all
of a type, and `accessible(handle)` returns the record. The name is the caption without its
`&`, which makes tests independent of pixel coordinates.

## Snapshots

`assert_snapshot(name)` renders the desktop and compares it with
`tests/snapshots/<name>.png` in the crate being tested (relative to `CARGO_MANIFEST_DIR`).
Pixels may differ by at most 2 per channel, to allow for GPU gradient rounding. On failure
the render is written next to the expected image as `<name>.new.png`; CI uploads those.

To accept an intentional visual change:

```sh
BEVEL_UPDATE_SNAPSHOTS=1 cargo test
```

Then inspect the changed PNGs before committing them — the committed images are the source
of truth. The same variable works for the widget tests in `crates/bevel/tests/` and for the
examples' own `tests/snapshots/`.

## What to test

The examples test themselves this way: the counter clicks by coordinates and checks a
snapshot, Explorer and Data Desk drive trees, lists and grids by messages, and the dock
examples save and restore layouts. For a widget's keyboard behaviour, a harness test that
presses keys is usually clearer (and faster) than a screenshot. Use snapshots for appearance
and for the few interactions whose result is only visible in pixels. Hover changes are tested
by moving the pointer over tree nodes/list rows and checking the `on_hover` messages and
`Ui::hovered()`; focus changes by tabbing and clicking and checking `on_focus_change` and
`Ui::focused()`; rich tooltip content with `tooltip_text()` and a snapshot.

Next: [web and WASM deployment](web.md).
