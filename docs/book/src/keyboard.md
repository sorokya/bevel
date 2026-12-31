# Keyboard and focus

bevel follows the Win32 dialog manager and common-control rules for keyboard navigation: Tab
and Shift+Tab walk the tab order, arrows move inside groups, Alt letters are mnemonics, Enter
and Esc press default and cancel buttons, and text controls use the standard editing keys.
The exact rule catalog with Win32/VCL sources is [docs/behavior.md](../../behavior.md).

<img src="images/keyboard.png" width="448" alt="The Keyboard sample: a filter edit with an Esc hint, Name and Comment fields, two radio groups, a focus help label and OK and Cancel buttons.">

```rust
{{#include ../samples/src/bin/keyboard.rs}}
```

## Tab order and groups

Every widget has a `tab_order(i32)` (lower comes first; unset keeps creation order) and a
`tab_stop(bool)` override. Tab moves to the next stop and wraps at the end; disabled and
hidden controls are skipped. Focusable widgets are stops by default; `tab_stop(false)`
removes a stop without disabling the control.

Radio buttons group themselves with other radio buttons in the same parent. Tab enters a
group at its checked button (or the first one), and plain arrows move and check inside the
group. `start_group(true)` marks the first control of a new arrow-key group, like Win32's
`WS_GROUP`; Tab still crosses groups. The first control of a form or container starts a
group implicitly.

A widget can be a focus scope (`focus_scope(true)`): Tab and Shift+Tab cycle only inside its
subtree, like an active pane in a classic MDI application. Dock panels are scopes
automatically. `visual_tab_order(true)` orders descendants by their laid-out position
(top-to-bottom, then left-to-right) instead of `tab_order` or creation order.
`Ui::focus_first_in(container)` moves focus to the first stop inside a container.
`Ui::focus_next()` advances focus, and `Ui::focus_widget_id(WidgetId)` restores focus by a
stable id (for example after closing a picker). F6 and Shift+F6 cycle the dock host's panes;
Ctrl+Tab and Ctrl+Shift+Tab cycle documents.

`PageControl::ctrl_tab_pages(false)` leaves Ctrl+Tab and Ctrl+Shift+Tab to the app's
document switching in a docked editor.

Grids and property grids do not trap Tab by default: arrow keys move between cells, Enter or
F2 edits, and Tab leaves the grid. A grid with `.entry_mode(true)` behaves like a
spreadsheet: Tab and Shift+Tab move between editable cells (skipping read-only columns),
Enter commits and moves down, Tab past the last cell or Down on the last row calls
`on_append_row`, and Shift+Tab on the first editable cell leaves backwards. Esc closes the
cell editor and then calls `on_escape`; without `on_escape`, a modal grid lets the dialog's
Cancel button handle Esc.

## Mnemonics and focus cues

An `&` in a caption marks its accelerator letter. Alt plus that letter activates the control
(a button clicks, a check toggles, a radio checks); a plain letter does too when the focused
control does not take characters, so a text box types instead. A label's mnemonic moves focus
to the next control rather than clicking the label. When two controls share a letter, the
accelerator cycles focus without activating; two menu-bar items sharing a letter cycle the
bar highlight without opening a menu.

`KeyboardCues::WhenUsed` (the default) hides underlines and focus rectangles after mouse
use and shows them again after Alt or Tab/arrows, as Windows 2000 and later do.
`KeyboardCues::Always` draws them always, like Windows 98. `ui.set_keyboard_cues(cues)`
switches styles. `Button::default(true)` and `.cancel(true)` make the Enter and Esc buttons.
A focusable Canvas or Viewport draws a dotted focus rectangle over its content while focused.

Every widget can override its caption-derived accessible name with
`.accessible_name("...")` or `set_accessible_name(...)`; accessibility and the test harness
report it. Use `.with_accessible_description(text)` when a screen reader needs a longer
description than the tooltip.

## Focus help and hover state

`Ui::focused() -> Option<WidgetId>` and `Ui::hovered() -> Option<WidgetId>` let an app show
help for the control under keyboard focus or the pointer without polling. Compare a handle's
`id()`:

The `on_focus_change` callback on the form receives `(old, new)` for user focus moves: Tab,
Shift+Tab, clicking, arrows and accelerators. Programmatic `Ui::focus` and the form's
initial focus stay silent like every setter; call `notify_programmatic_focus(true)` on the
form if the app also wants messages for programmatic focus changes. Read `ui.focused()`
after startup to show help for the initial field.

## Esc: widget, form, then cancel button

Plain Esc is offered to the focused widget first, then the form's `on_key` handler, and
only when neither handles it does it press the form's cancel button (or close the open
popup). Open menus, combo drop-downs, pickers and dock flyouts still take Esc first, and a
widget that opts into every key (a drop-down or inline grid editor) keeps Esc for itself.

An `Edit` can take Esc directly with `on_escape(message)`; its handler runs before the form
`on_key` and cancel button, so a filter field can clear itself:

```rust
{{#include ../samples/src/bin/snippets.rs:filter-escape}}
```

`Memo` has `on_key`, which sees Esc the same way; the form's `on_key` sees Esc whenever the
focused widget declines it. `FormBuilder::on_key` returns `Option<Msg>`:

```rust
{{#include ../samples/src/bin/snippets.rs:form-key}}
```

## Accelerators and document undo

By default a focused text control keeps its editing keys first (Undo, clipboard, arrows) and
menu shortcuts and form `on_key` see a key after the control declines it. That matches a
plain Win32 `EDIT` control with its own single-level undo.

An app with a document-level undo stack opts into Win32's `TranslateAccelerator` order with
`.accelerators_first(true)` on the form (or `Ui::set_accelerators_first(form, true)`). Menu
shortcuts and the form `on_key` handler are offered before a focused text control, so
`Edit > Undo` with `Shortcut::command('z')` reaches the document while an `Edit`, `Memo`,
`SpinEdit`, editable `ComboBox` or grid editor has focus, and `Ctrl+Y` reaches Redo.

The local text rules remain: plain typing always goes to the text control; clipboard and
select-all shortcuts (`Ctrl/Cmd+A`, C, X, V, Shift+Delete, Ctrl+Insert, Shift+Insert) stay
local even when a menu lists them; Esc still goes to the focused widget first.

```rust
{{#include ../samples/src/bin/snippets.rs:accelerators-first}}
```

## Text editing and the context menu

`Edit` and `Memo` implement the Win32 editing keys: Home/End to line ends, Ctrl+arrows by
word, Shift to extend, double-click a word, triple-click a line (the whole text in a
single-line edit), and Undo/Redo. Ctrl+A follows the active theme's generation in a
single-line `Edit`: Classic and XP ignore it, as their EDIT control did, while Vista selects
all text. A multiline `Memo` always selects all on Ctrl+A, and macOS uses Command+A in every
text control.

Right-clicking an `Edit` or `Memo`, or pressing the Apps key or Shift+F10, opens the system
EDIT menu at the pointer or caret: Undo, Cut, Copy, Paste, Delete, Select All. The items
enable by state and act on the control without sending a message. `Ui::perform_edit_action`
and `Ui::edit_action_enabled` expose `EditAction::{Cut, Copy, Paste, Delete, SelectAll}` for
app menus over the focused text control.

To replace the built-in context menu, give the widget its own `Menu`:

```rust
{{#include ../samples/src/bin/snippets.rs:widget-context-menu}}
```

A form-level `on_context_menu` handler still takes precedence over both.

## IME and dead keys

A dead key (for example `´` then `e`) arrives on X11, Wayland and Windows already composed
by winit: the composed character is in `KeyEvent.text` and the text control inserts it
once. macOS and Linux XIM route composition through the IME instead. During composition an
`Edit` or `Memo` shows the preedit inline with an underline; `preedit_text()` returns it.
Commit inserts the composed text once; an empty preedit cancels it.

```rust
{{#include ../samples/src/bin/snippets.rs:ime}}
```

bevel enables the platform IME only while a text widget with a caret has focus and moves the
candidate window with the caret. On the web, bevel creates a transparent textarea at the
caret and forwards its key and composition events to the canvas.

For deterministic screenshots, `Ui::set_caret_blink(false)` keeps the caret visible instead
of blinking.

## Mouse wheel

`Ui::wheel_lines()` is the app-wide lines-per-notch setting (3 by default, or Windows'
`SPI_GETWHEELSCROLLLINES`). `Ui::set_wheel_lines(n)` changes it silently. Smooth
high-resolution and touchpad deltas accumulate into whole lines for scrolling widgets;
Canvas and Viewport receive them directly as `WheelPixels` and `Zoom` (see
[own drawing](custom-drawing.md#mouse-keys-and-pointer-input)).

## Keys on a focused Canvas or Viewport

A `Canvas` or `Viewport` with an `on_key` handler receives keys before matching menu
shortcuts, like a text control. Tool keys, clipboard shortcuts and Esc reach the focused
view even inside a `DockHost` or under a menu bar; a declined key still falls through to the
menu shortcuts, the form's `on_key` and default/cancel buttons. Arrows go to the view (it
handles arrow navigation itself); Tab still moves focus.

## Lock keys

`Ui::lock_keys()` reports Caps Lock, Num Lock and Scroll Lock as a `LockKeys` value with a
`LockKeyState` per key:

- `LockKeyState::Known`: the platform reported it directly (the browser's
  `KeyboardEvent.getModifierState`).
- `LockKeyState::Inferred`: bevel started tracking from startup and toggles on lock-key
  presses. Windows and macOS do not expose lock state to winit, so the value before the
  first press starts false and follows each toggle.
- `LockKeyState::Unknown`: the platform has no such key.

`FormBuilder::on_lock_keys` sends a message whenever a lock changes from user input:

```rust
{{#include ../samples/src/bin/snippets.rs:lock-keys}}
```

## Traps

- `on_focus_change` only reports user focus changes unless `notify_programmatic_focus(true)`
  is set; an initial `Ui::focus` does not send a message.
- Calling `Ui::focus` inside `update` does not run the focus callback, so update the help
  pane directly when focusing programmatically.
- A focus scope with only one focusable control wraps Tab on that control; add a second stop
  or a focusable control inside the pane when Tab must leave it.
- `on_key` returns `Option<Msg>`; returning `None` declines the key. `on_key_first` runs
  before focused controls, for focus-dependent app shortcuts.
- The form's `on_key` handler is not a place for long work; send a message and handle it in
  the same `update`.

Next: [clipboard, drag and drop](clipboard.md).
