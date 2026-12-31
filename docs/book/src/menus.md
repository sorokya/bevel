# Menus, toolbars and commands

Menus are plain data. The app builds a `Menu` of `MenuItem`s and gives it to a form with
`FormBuilder::menu`, `Ui::set_menu` or `Ui::popup_menu`. Choosing an item sends the message it
carries; while a menu is open, bevel runs the Win32 menu loop (hover, submenu delay, arrows,
letters, Enter and Esc) and keeps the keyboard away from the form.

## A menu bar

```rust,ignore
use bevel::{Menu, MenuItem, Shortcut};

fn menu_bar() -> Menu<Msg> {
    Menu::new()
        .submenu(
            "&File",
            Menu::new()
                .item(MenuItem::new("&New").with_shortcut(Shortcut::ctrl('n')).on_click(Msg::New))
                .item(MenuItem::new("&Open...").with_shortcut(Shortcut::ctrl('o')).on_click(Msg::Open))
                .separator()
                .item(MenuItem::new("E&xit").on_click(Msg::Exit)),
        )
        .submenu(
            "&Edit",
            Menu::new()
                .item(MenuItem::new("&Undo").with_shortcut(Shortcut::ctrl('z')).on_click(Msg::Undo))
                .separator()
                .item(MenuItem::new("Cu&t").with_shortcut(Shortcut::ctrl('x')).on_click(Msg::Cut))
                .item(MenuItem::new("&Copy").with_shortcut(Shortcut::ctrl('c')).on_click(Msg::Copy))
                .item(MenuItem::new("&Paste").with_shortcut(Shortcut::ctrl('v')).on_click(Msg::Paste)),
        )
        .submenu(
            "&View",
            Menu::new()
                .item(MenuItem::new("&Toolbar").checked(true).on_click(Msg::ToggleToolbar))
                .item(MenuItem::new("&Status bar").checked(true).on_click(Msg::ToggleStatus)),
        )
        .submenu("&Help", Menu::new().item(MenuItem::new("&About").on_click(Msg::About)))
}

let mut form = ui.form().caption("Editor").size(640, 480).menu(menu_bar());
```

The `&` marks the accelerator letter. `Shortcut::ctrl('s')` shows Ctrl+S at the right of the
item and chooses it while the menu is closed; `Shortcut::command('s')` uses Cmd on macOS and
Ctrl elsewhere. Other constructors are `Shortcut::key(Key::F5)` for a key without modifiers
and `Shortcut::new(key, modifiers)` for anything else.

While a text box has the focus, its editing keys run before the menu shortcuts by default.
For a document with its own undo stack, `FormBuilder::accelerators_first(true)` runs the
menu shortcuts (and the form's `on_key`) before a focused text control, so Edit > Undo
(Ctrl+Z) reaches the document even from a text field; plain typing and the clipboard keys
still stay with the field. See
[accelerators and document undo](keyboard.md#accelerators-and-document-undo).

`MenuItem::checked(true)` shows a check mark (use `.radio(true)` with it for a bullet);
`.enabled(false)` grays an item out. Choosing a disabled item does nothing.

## Updating a menu

Menus are data, so the app can replace one when state changes. `Ui::set_menu` swaps a form's
menu bar; `Ui::menu_mut` edits it in place:

```rust,ignore
let mut menu = menu_bar();
if let Some(item) = menu.items_mut().first_mut().submenu_mut() {
    item.items_mut()[1].set_enabled(has_selection);
}
ui.set_menu(main, Some(menu));
```

Programmatic changes to menu items are silent, like every other setter.

## Context menus

A form can ask for a right click or the context-menu key:

```rust,ignore
let mut form = ui.form().caption("Editor").on_context_menu(Msg::ContextMenu);

// In update:
Msg::ContextMenu(point) => {
    ui.popup_menu(self.main, editor_menu(), point);
}
```

`Ui::popup_menu` takes the point in the form's client coordinates. `Ui::set_form_context_menu`
does the same for a form created elsewhere (a floating tool window, for example).

## Toolbars

`ToolBar` holds `ToolButton`s. A push button sends a message, a check button carries a down
state, a drop-down button opens a `Menu`, and `separator`/`divider` space the groups. An
`ImageList` supplies the pictures by index; captions and hints are optional.

```rust,ignore
let toolbar = form.add(
    ToolBar::new()
        .with_images(images.clone())
        .button(ToolButton::new("&Open").image(0).hint("Open a file").on_click(Msg::Open))
        .button(ToolButton::check("&Bold").image(1).on_click(Msg::ToggleBold))
        .button(ToolButton::separator())
        .button(ToolButton::drop_down("&Recent", recent_menu())),
);
```

`ToolButton::on_click` takes a message (and `on_click_with` a closure computing one); `ToolBar::set_down`
changes a check button silently. Use `.show_captions(true)`, `.list(true)`,
`.button_size(width, height)` and `.with_images(list)` for the large-button toolbars of 2002-era
apps.

## Flat command bars

The default (`CommandBarStyle::Native`) draws the active theme's own menu bar and toolbar.
The opt-in flat style gives apps the 2001–2002 look: a flat menu bar with an attached open
title, a near-white popup with an icon gutter and hot highlight, flat toolbar buttons and a
dotted gripper.

```rust,ignore
ui.set_command_bar_style(CommandBarStyle::Flat);
```

Menu item icons come from a shared list: `ui.set_menu_images(images)` and
`MenuItem::image(index)`.

Next: [dialogs and common dialogs](dialogs.md).
