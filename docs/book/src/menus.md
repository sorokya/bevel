# Menus and toolbars

Menus are plain data. The app builds a `Menu` of `MenuItem`s and gives it to a form with
`FormBuilder::menu`, `Ui::set_menu` or `Ui::popup_menu`. Choosing an item sends the message
it carries. While a menu is open, bevel runs the Win32 menu loop and keeps the keyboard away
from the form.

<img src="images/menus-toolbar.png" width="568" alt="A Notes window with a File/View/Help menu bar, a toolbar with New, Open, Bold and Insert buttons, a memo and a status bar.">

<img src="images/menus-context.png" width="568" alt="The same window with a context menu open over the memo: Insert note and About.">

```rust
{{#include ../samples/src/bin/menus_toolbar.rs}}
```

## Menu bars

`Menu::new()` holds `.item(MenuItem)`, `.separator()` and `.submenu(caption, menu)`.
`MenuItem::new(caption)` accepts `.with_shortcut(Shortcut)`, `.checked(bool)`,
`.radio(bool)`, `.enabled(bool)`, `.image(index)` (with `Ui::set_menu_images`),
`.default(bool)` and `.on_click(message)` or `.on_click_with(closure)`.

`Shortcut::ctrl('s')` shows Ctrl+S; `Shortcut::command('s')` shows Cmd on macOS and Ctrl
elsewhere and uses the platform command modifier. `Shortcut::key(Key::F5)` has no modifiers;
`Shortcut::new(key, modifiers)` takes any key and modifier set. `Shortcut::ctrl(',')` works
for Ctrl+,.

The `&` in a menu caption marks its accelerator letter. A check mark is `.checked(true)`; use
`.radio(true)` with it for a bullet. A disabled item is skipped by keyboard navigation and a
shortcut never fires from a disabled item or a disabled submenu.

### Updating a menu

Programmatic menu edits are silent like every other setter. `Ui::menu_mut(form)` returns
`Option<&mut Menu<M>>` and `Ui::set_menu(form, Some(menu))` replaces the whole bar. The
`menus_toolbar` sample toggles a check mark and toolbar button state together:

- Keep the view state (`show_toolbar`, `show_status`) in the app struct.
- In `update`, set the widget visible and call `menu_mut` to update the check mark.
- Do not hold a `menu_mut` borrow across another `ui[...]` call.

### Context menus

`FormBuilder::on_context_menu(closure)` sends a message with a `Point` in form-client
coordinates when the user right-clicks the form or presses the menu key. Call
`ui.popup_menu(form, menu, point)` in `update`. By contrast, a per-widget context event
(`ListView::on_context_menu`, `TreeView::on_context_menu`, `Grid::on_context_menu`) gives a
point relative to that widget; convert it to form-client coordinates first. The
`client_point` helper in the [lists sample](../samples/src/bin/list_tree.rs) shows the
formula: add the widget's `Ui::widget_rect` origin and subtract the frame/menu offset
(`Ui::form_client_origin(form) - Ui::form_rect(form).origin()`). `Ui::set_form_context_menu` sets the handler
on an existing form, such as a floating tool window.

`Ui::set_widget_context_menu(widget, Some(menu))` replaces a widget's own context menu;
`None` restores the built-in text editing menu. A form-level context handler still runs
first. Menus opened from a widget or a `Canvas` should check the widget's hit test before
choosing items, because the form handler only knows the point.

## Toolbars

`ToolBar` holds `ToolButton`s. `ToolBar::new()` is aligned to the top and auto-sized to its
buttons. Builders: `.with_images(ImageList)`, `.button(ToolButton)`, `.flat(bool)`,
`.button_faces(bool)`, `.show_captions(bool)`, `.list(bool)`, `.button_size(w, h)` and
`.transparent(bool)`.

For multi-row 2002 tool bands, `ToolBand` hosts several banded `ToolBar`s with labels,
customization and layout persistence; the single `ToolBar` covers the common case.
`ToolButton::new(caption)` is a push button; `ToolButton::check(caption)` is a toggle;
`ToolButton::drop_down(caption, menu)` opens a menu; `ToolButton::separator()` and
`ToolButton::divider()` space groups. Each takes `.image(index)`, `.enabled(bool)`,
`.down(bool)`, `.grouped(bool)`, `.allow_all_up(bool)`, `.visible(bool)`, `.hint(text)` and
`.on_click(message)` or `.on_click_with(closure)`.

At run time, `ui[toolbar].set_down(index, bool)`, `set_button_enabled(index, bool)`,
`set_button_visible(index, bool)`, `is_down(index)` and `is_button_enabled(index)` are
silent. `set_images(ImageList)` swaps the toolbar's pictures in place and keeps button state.

### Toolbar traps

- A tool button with no image and `show_captions(false)` draws blank. Add images or turn
  captions on.
- Toolbar captions are plain text. An `&` in a `ToolButton` caption is drawn as a literal
  `&`; mnemonics belong to menu items and `Button`s.
- `ToolBar` width fills an `Align::Top` position; its height comes from the buttons. If you
  place it with `Align::None`, give it explicit bounds.
- Tool buttons are indexed by creation order, including separators.

## Status bars

`StatusBar<M>` is generic when it has panel click callbacks. `StatusPanel::new(text)` takes
`.spring()`, `.width(n)`, `.auto_width()`, `.alignment(...)`, `.bevel(...)`, `.link(bool)` and
`.visible(bool)`; `StatusBar::on_panel_click` receives a clicked panel's index. Panel indices
are 0-based in creation order. `ui[status].set_text(index, text)`, `text(index)`, `set_panel_width`,
`set_panel_visible` and `set_panel_link` are the runtime methods.

A status bar is a `Bottom` widget by default; give it `.align(Align::Bottom)` when mixing it
with other aligned children. Link panels use the scheme's link color, underline, a hand
cursor and send their index through `StatusBar::on_panel_click`.

## Command bars

The default command bar style (`CommandBarStyle::Native`) draws the active theme's own menu
bar and toolbar. `ui.set_command_bar_style(CommandBarStyle::Flat)` opts into flat 2001–2002
command bars: a flat menu bar, near-white popup with icon gutter, flat toolbar buttons and a
dotted gripper. `MenuItem::image(index)` takes an index into the list given to
`Ui::set_menu_images`.

## Traps

- `MenuItem::on_click` takes a `Clone` message for a zero-argument item; use
  `on_click_with` to compute one.
- A keyboard shortcut only matches an enabled menu item in the form's menu bar (not a
  context menu), and only an `on_click` message action. Put an accelerator on the menu item
  the user can see.
- A focused text control keeps its editing keys before menu shortcuts by default. For a
  document with its own Undo stack, call `.accelerators_first(true)` on the form; see
  [keyboard and focus](keyboard.md#accelerators-and-document-undo).
- `ui.menu_mut(form)` borrows the `Ui` mutably; finish it in a small block before changing
  other widgets.

Next: [dialogs](dialogs.md).
