# Keyboard, focus and text input

bevel follows the Win32 dialog manager and common controls for keyboard behaviour: Tab and
Shift+Tab walk the tab order, the arrow keys move inside groups, `&` letters are mnemonics,
Enter and Esc press a form's default and cancel buttons, and text controls have the standard
editing keys. The exact rules, their Win32/VCL sources and the tests that pin them are the
[behaviour catalogue](../../behavior.md). This chapter is the working guide.

## Tab order and groups

Every widget has a `tab_order` (an `i32`; lower comes first, unset keeps creation order) and
a `tab_stop` override. `Tab` moves to the next stop and wraps at the end; disabled and hidden
controls are skipped. Focusable widgets are tab stops by default, and `tab_stop(false)`
removes one without disabling it.

Radio buttons form a group with the other radio buttons in the same parent. Tab enters the
group at its checked button (or the first one when none is checked), and the plain arrow keys
move and check the buttons inside the group. `start_group(true)` marks the first control of a
new arrow-key group (Win32's `WS_GROUP`): the arrows stay inside the group, while Tab still
crosses groups. The first control of a form or container starts a group implicitly.

A widget can be a focus scope (`focus_scope(true)`): Tab and Shift+Tab cycle only inside its
subtree, like the active pane of a classic MDI application. Dock panels are focus scopes
automatically. A scope can also set `visual_tab_order(true)` to order descendants by their
laid-out position (top-to-bottom, then left-to-right) instead of `tab_order` or creation
order. F6 and Shift+F6 cycle the dock host's panes and re-announce the active pane even when
it was already active, so the app can move focus into it. `Ui::focus_first_in(handle)` moves
focus to the first tab stop inside a container. `PageControl::ctrl_tab_pages(false)` leaves
Ctrl+Tab and Ctrl+Shift+Tab for the app's document switching in a docked editor.

Grids and property grids do not consume Tab for cell navigation by default: arrow keys move
between cells, Enter or F2 edits, and Tab leaves the grid for the next control. A grid with
`entry_mode(true)` works like a spreadsheet instead: Tab and Shift+Tab move between editable
cells (skipping read-only columns), Enter commits and moves down, Tab past the last editable cell
or Down on the last row calls `on_append_row`, and Shift+Tab on the first editable cell leaves the
grid backwards. An empty grid leaves on Tab and Shift+Tab; Down and Insert call `on_append_row` /
`on_insert_row`. Esc closes the cell editor and then calls `on_escape`; without `on_escape` a
modal grid lets the dialog's Cancel button handle Esc, while Enter still activates a modal default
button when no cell editor is open. Ctrl+D, Alt+Up/Down and Insert call the row callbacks.
`on_append_row` lets the app add a row, focus its first cell and open its picker. A column divider
reports `on_column_resized(col, width)` when the drag ends; double-clicking the divider calls
`on_column_autosize(col)`.

```rust,ignore
let mut form = ui.form().caption("Options").size(320, 140);
// Group 1: the first control starts a group implicitly.
form.add(RadioButton::new("&Small").checked(true).bounds(12, 12, 100, 17));
form.add(RadioButton::new("&Large").bounds(12, 32, 100, 17));
// Group 2 starts here: the arrow keys stay inside each group, Tab crosses them.
form.add(RadioButton::new("&Black").start_group(true).bounds(140, 12, 100, 17));
form.add(RadioButton::new("&White").bounds(140, 32, 100, 17));
```

## Mnemonics and focus cues

An `&` in a caption marks its accelerator letter. Alt plus that letter activates the control
(a button clicks, a check toggles, a radio checks); a plain letter does too when the focused
control does not take characters, so a text box types instead. A label's mnemonic moves the
focus to the next control rather than clicking the label. When two controls share a letter,
the accelerator cycles the focus without activating anything; two menu-bar items sharing a
letter cycle the bar highlight without opening a menu.

`KeyboardCues` chooses when `&` underlines and focus rectangles appear. The default,
`KeyboardCues::WhenUsed`, matches Windows 2000 and later: clicking with the mouse hides both,
and Alt brings the underlines back while Tab or an arrow key brings back the focus
rectangles. `KeyboardCues::Always` draws them all the time, like Windows 98.
`Ui::set_keyboard_cues` switches styles; `Button::default(true)` and `Button::cancel(true)`
make the Enter and Esc buttons. A focusable `Canvas` or `Viewport` draws the same dotted focus
rectangle over its content while focused. Every widget can override its caption-derived
accessible name with `accessible_name("...")` / `set_accessible_name`, which accessibility
and the test harness report.

## Focus help and hover state

To show a help pane for the field that has focus without polling, read
`Ui::focused() -> Option<WidgetId>` and compare it with a handle's id
(`ui.focused() == Some(field.id())`, or `WidgetId::from(field)`). `Ui::hovered()` returns the
widget under the pointer, cleared over empty areas, popups and outside the window. Both
return the public `WidgetId`; `Handle::id()` turns a typed handle into one.

A form can hear about focus changes with `FormBuilder::on_focus_change`:

```rust,ignore
let form = ui
    .form()
    .caption("Options")
    .on_focus_change(|old, new| Msg::FocusChanged(old, new));
// In update: look up new (or read ui.focused()) and update the help text.
Msg::FocusChanged(_, new) => ui[self.help].set_caption(match new {
    Some(id) if id == self.name.id() => "The account name.",
    Some(id) if id == self.comment.id() => "Shown on reports.",
    _ => "",
}),
```

`on_focus_change` fires for user focus moves — Tab, Shift+Tab, clicking a focusable widget,
arrow keys and accelerators — and passes `(old, new)` (`old` is `None` when nothing had the
focus). Programmatic `Ui::focus` and a form's initial focus stay silent, like every setter;
call `Ui::focused()` after startup to show the initial field's help. This one form-level hook
covers every focusable widget instead of adding `on_focus`/`on_blur` pairs to each control
type.

The same rules apply to menus: Alt or F10 enters the menu bar, arrows wrap, Esc closes one
level and mnemonics pick items, as described in [menus, toolbars and commands](menus.md).

## Esc: widget, form, then cancel button

Plain Esc is offered to the focused widget first, then to the form's `on_key` handler, and
only when neither handles it does it click the form's cancel button (or close the open
popup). Open menus, combo drop-downs, pickers and dock flyouts still consume Esc first, and a
widget that opts into every key (`Wants::all_keys`, such as an open drop-down or an inline
grid editor) keeps Esc for itself.

An `Edit` can take Esc directly with `on_escape(message)`; its handler runs before the form
`on_key` and the cancel button, so a filter field can clear itself:

```rust,ignore
let filter = form.add(
    Edit::new("")
        .on_escape(Msg::ClearFilter)
        .bounds(8, 8, 180, 21),
);

// In update:
Msg::ClearFilter => {
    ui[self.filter].set_text("");
    self.refilter(ui);
}
```

`Memo` already has a widget-level `on_key` hook, which sees Esc the same way; the form's
`FormBuilder::on_key` sees Esc whenever the focused widget declines it. Without either
handler, a dialog's `Button::cancel(true)` still receives Esc exactly as before.

## Accelerators and document undo

By default a focused text control keeps its editing keys first (`Ctrl/Cmd+Z`, clipboard,
arrow keys), and the form's menu shortcuts and `on_key` handler see a key only after the
control declines it. That matches a plain Win32 `EDIT` control with its own single-level
undo, and it is what existing apps get.

An app with a document-level undo stack can opt into Win32's `TranslateAccelerator` order on
a form with `.accelerators_first(true)` (or `Ui::set_accelerators_first(form, true)`): menu
shortcuts and the form's `on_key` handler are then offered to a focused text control first.
An `Edit > Undo` item with `Shortcut::command('z')` therefore reaches the document while an
`Edit`, `Memo`, `SpinEdit`, drop-down `ComboBox` or inline grid/tree editor has the focus,
and `Ctrl+Y` reaches `Edit > Redo` the same way. If no accelerator matches, the control's own
undo still runs.

The rule keeps the control's local text behaviour:

- Plain typing always goes to the text control.
- The clipboard and select-all keys (`Ctrl/Cmd+A`, `C`, `X`, `V`, Shift+Delete,
  Ctrl+Insert, Shift+Insert) stay local even when the menu lists a shortcut for them.
- Esc still goes to the focused widget first, as described above.
- Defaults are unchanged: a form without `accelerators_first` keeps the text control's keys
  first.

```rust,ignore
let form = ui
    .form()
    .caption("Editor")
    .size(800, 600)
    .menu(menu_bar()) // Edit > Undo Ctrl+Z, Redo Ctrl+Y
    .accelerators_first(true);
```

## Text editing and the context menu

`Edit` and `Memo` implement the Win32 editing keys: Home/End to line ends, Ctrl+arrows by
word, Shift to extend, double-click a word, triple-click a line (the whole text in a
single-line edit), and Undo/Redo. Ctrl+A follows the active theme's generation in a
single-line `Edit`: Classic and XP ignore it, as their EDIT control did, while Vista selects
all text. A multiline `Memo` always selects all on Ctrl+A, and macOS uses Command+A in every
text control. See [Accelerators and document undo](#accelerators-and-document-undo) for
letting a form's Edit > Undo shortcut take precedence over a focused text control.

Right-clicking an `Edit` or `Memo`, or pressing the Apps key or Shift+F10, opens the system
EDIT menu at the pointer or the caret: Undo, Cut, Copy, Paste, Delete, Select All. The items
enable by state — Undo needs undo history, Cut/Copy/Delete need a selection, Paste needs
clipboard text, Select All needs text that is not all selected, and a read-only control
keeps Copy. The menu acts on the control through its own commands, so the app receives no
message.

To replace that menu, give the widget its own `Menu` with `Ui::set_widget_context_menu`:

```rust,ignore
use bevel::{Menu, MenuItem};

ui.set_widget_context_menu(
    edit,
    Some(
        Menu::new()
            .item(MenuItem::new("&Open File...").on_click(Msg::OpenFile))
            .item(MenuItem::new("&Properties").on_click(Msg::Properties)),
    ),
);
// None restores the built-in EDIT menu.
ui.set_widget_context_menu(edit, None);
```

A form-level `on_context_menu` still takes precedence over both the widget's own menu and
its built-in menu, as it did before.

## Mouse wheel

`Ui::wheel_lines()` is the app-wide lines-per-notch setting: 3 by default, or the Windows
`SPI_GETWHEELSCROLLLINES` system value where available. Change it silently with
`Ui::set_wheel_lines(n)`; every scrolling widget follows the same setting (see
[lists](lists.md#mouse-wheel)). High-resolution smooth deltas are accumulated into whole
lines before they reach a scrolling widget, and `Canvas`/`Viewport` receive
`MouseKind::Wheel(lines)` or `HorizontalWheel(columns)` in those lines.

For smooth touchpad use, `Canvas` and `Viewport` with an `on_mouse` handler receive each
two-finger scroll's fractional logical-pixel delta as `MouseKind::WheelPixels { x, y }`
(positive right and away from the user) instead of waiting for whole lines, and a pinch
gesture as `MouseKind::Zoom { delta, phase }` (positive zooms in). Wheel, button, scroll and
gesture events all carry the current `Modifiers`.

## Keys on a focused Canvas or Viewport

A `Canvas` or `Viewport` with an `on_key` handler receives keys before matching menu
shortcuts, as a text control keeps its editing keys. Tool keys such as B, E, G, I and S,
clipboard shortcuts such as Ctrl+C/X/V, and Esc reach the focused view even inside a
`DockHost` or a form with a menu bar. A key the view's handler declines still falls through
to the menu shortcuts, the form's `on_key` and the default/cancel buttons. Arrows go to the
view (it takes arrow navigation itself) while Tab still moves the focus.

## IME and dead keys

A dead key (for example `´` followed by `e`) arrives on X11, Wayland and Windows already
composed by winit: the composed character is in `KeyEvent.text`, and the text control
inserts it exactly once. macOS and Linux XIM route composition through the IME instead.
During composition an `Edit` or `Memo` shows the preedit inline with an underline;
`preedit_text()` returns it. Commit inserts the composed text once, and an empty preedit
cancels it.

```rust,ignore
// True while the focused text control is composing through the IME.
let composing = !ui[edit].preedit_text().is_empty();
```

bevel enables the platform IME only while a text widget with a caret has the focus, and
moves the candidate window with the caret. On the web, winit has no hidden input for IME, so
bevel creates a transparent textarea at the caret and forwards its key and composition
events to the canvas.

For deterministic screenshots, `Ui::set_caret_blink(false)` keeps the caret visible instead
of blinking:

```rust,ignore
ui.set_caret_blink(false);
```

## Lock keys

`Ui::lock_keys()` reports Caps Lock, Num Lock and Scroll Lock as a `LockKeys` value. Each
lock also has a `LockKeyState` saying how well it is known:

- `LockKeyState::Known`: the platform reported the state directly (the browser's
  `KeyboardEvent.getModifierState`).
- `LockKeyState::Inferred`: bevel started tracking from startup and toggled on lock-key
  presses (`Key::CapsLock`, `Key::NumLock`, `Key::ScrollLock`). Windows and macOS do not
  expose lock state to winit, so the value before the first press is unknown and starts
  false; after the first press it follows each toggle.
- `LockKeyState::Unknown`: the platform has no such key (Num Lock and Scroll Lock on many
  Mac keyboards).

`FormBuilder::on_lock_keys` sends a message whenever a lock changes from user input. A
classic status bar shows NUM, CAPS and SCRL from the value:

```rust,ignore
let mut form = ui
    .form()
    .caption("Editor")
    .on_lock_keys(Msg::LockKeys);

// In init, read the current state to fill the indicators before the first key press.
let locks = ui.lock_keys();
let caps_on = locks.caps && locks.caps_state != LockKeyState::Unknown;

// In update:
Msg::LockKeys(locks) => {
    ui[self.status].set_text(1, if locks.num { "NUM" } else { "" });
    ui[self.status].set_text(2, if locks.caps { "CAPS" } else { "" });
    ui[self.status].set_text(3, if locks.scroll { "SCRL" } else { "" });
}
```

Next: [themes, schemes and HiDPI](themes.md).
