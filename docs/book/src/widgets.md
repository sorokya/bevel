# Widgets tour

This chapter is a quick tour of the widget families. Every widget is built with a `new`
constructor, configured with chainable builder methods (`.bounds`, `.anchors`, `.align`,
`.enabled`, …) and added to a form or container with `FormBuilder::add` or `Ui::add`. The
[gallery](../../../examples/gallery/src/main.rs) puts them all on one page and is the best
reference for exact geometry; the widget types live in `crates/bevel/src/widgets/`.

## Labels and text

`Label` draws static text, with an optional `&` accelerator underline, word wrap and
alignment. `.bold(true)` (or `set_bold(bool)`, `is_bold()`) draws the caption with the
existing bold text path, including word-wrapped lines and AutoSize measurement; the label
keeps the active theme's UI face and point size. An optional `.image(Image)` draws a picture
left of the caption at the image's own size; AutoSize includes it, and `set_image(Option<Image>)`
changes or clears it.
`.text_color(TextColor)` (also `.color(...)` and `set_text_color(Option<TextColor>)`) sets
the caption color to a scheme role such as `ColorRole::ErrorText` or `ColorRole::GrayText`,
or to an explicit `Color`. `TextColor::Role` follows the active scheme, so a validation
label stays readable when the user switches schemes; `Scheme::error_text` is the red
validation role (default `#cc0000` for old scheme files). `LinkLabel` is the
hyperlink-style label: link-colored text (from the scheme's `link` color, or its own
`.text_color`), underlined on hover or always with `.always_underline(true)`, a hand
cursor, a dotted focus rectangle, and `on_click(Msg::Clicked)` for clicks, Enter and Space.
It can also draw an optional `.image(Image)` left of its caption, with AutoSize including
the image. `Edit` is a single-line text field with selection, clipboard and IME support.
`.with_placeholder("Filter")` (also `set_placeholder(…)` and `placeholder()`) sets a cue
banner painted in the scheme's `gray_text` color inside the empty box, with the same
padding as normal text; unlike Win32's default `EM_SETCUEBANNER` it stays visible while the
box is focused and empty, and it is never part of `text()`. `PickList` passes `.with_placeholder(…)`
to its filter box. `Memo` is the multiline editor; it uses the UI font by default, like a
VCL `TMemo` on a form, and `.monospace(true)` (`is_monospace()`/`set_monospace()`) chooses
the bundled fixed-width face at 10 pt for code, logs or disassembly (an explicit widget font
still wins).

```rust,ignore
let label = form.add(Label::new("&Name:").bounds(10, 12, 60, 14));
let bold = form.add(Label::new("Section").bold(true).bounds(10, 28, 100, 14));
let error = form.add(
    Label::new("Missing: key")
        .text_color(ColorRole::ErrorText)
        .bounds(10, 30, 120, 14),
);
let icon_label = form.add(Label::new("Ready").image(icon.clone()).bounds(10, 48, 10, 10));
let link = form.add(
    LinkLabel::new("Documentation")
        .image(icon.clone())
        .always_underline(true)
        .bounds(10, 70, 10, 10)
        .on_click(Msg::Docs),
);
let edit = form.add(Edit::new("").bounds(74, 10, 180, 21));
let memo = form.add(
    Memo::new("Notes")
        .word_wrap(true)
        .scroll_bars(ScrollBars::Both)
        .bounds(10, 80, 244, 120),
);
```

## Tooltips

Every widget has a `.with_hint(text)` tooltip through its shared base (a label, button, list row
or tree node included), `.set_hint(...)` changes it silently, and `ToolButton` defaults its
hint to its caption. For richer content give the widget a `Tooltip`: text lines and an
optional picture (an `Image`, including one from `Image::from_rgba`, or an `ImageList` entry
via `image_from_list`) placed above or left of the lines. Pictures are scaled down
proportionally to fit `TOOLTIP_IMAGE_MAX` (256 px) in each direction, and the popup is
measured from the picture and wrapped lines so placement, clamping, delays, reshow and
dismissal match text tooltips. Tooltips use Win32's timing by default (500 ms initial, 100 ms
reshow, 5 s autopop); `Ui::set_tooltip_options` changes the delays and `max_width`, and
`Ui::set_tooltips_enabled` switches them off.

```rust,ignore
use bevel::{Tooltip, TooltipImagePosition};

let picture: bevel::Image = app.preview_image();
ui[item_label].set_tooltip(Some(
    Tooltip::new("readme.txt")
        .line("1 KB · Text Document")
        .image(picture)
        .image_position(TooltipImagePosition::Left),
));
// Or as a builder on any widget:
let label = form.add(
    Label::new("Picture")
        .with_tooltip(Tooltip::new("Preview").with_image(picture.clone()))
        .bounds(10, 10, 100, 14),
);
```

A tooltip stands next to the pointer and clear of the hovered part. Widgets with per-item
content report the part under the pointer (a list row, tree node, grid cell, memo line or
chip, toolbar button, palette item, dock tab, design item, or the canvas area); a plain
widget keeps the whole-widget clearance. For a large part such as a canvas or a tall cell,
the tooltip stays beside the pointer rather than jumping outside the whole part. Moving to
another row with the same text moves a showing tooltip with the pointer.

`TreeView` and `ListView` add per-node and per-row tooltips (`TreeNode::hint`,
`TreeNode::tooltip`, `ListItem::hint`, `ListItem::tooltip`, and `tooltip_for` callbacks
evaluated on hover) as well as `on_hover` messages for the hovered node/row; see
[lists, trees and grids](lists.md#listview).

## Buttons, check boxes and radio buttons

`Button` sends a message on click and can be the form's `default` (Enter) or `cancel` (Esc)
button. An optional `.image(Image)` draws a picture left of the caption; image and caption
are centered as one group, the image keeps its own size, and a disabled button draws it
grayed as Win32 does. `.toggle(true)` makes it a push-like toggle button (`BS_PUSHLIKE`):
`.checked(true)` or `set_checked(bool)` sets its state silently, `is_checked()` reads it,
and `.on_toggle(|on| Msg::Bold(on))` reports user clicks and Space key-up toggles. A checked
toggle draws pressed in every theme (Classic's sunken edge and checked dither, XP/Vista's
`Pressed` part); a disabled checked toggle keeps that pressed/sunken look with gray disabled
text, while disabled unchecked and focused states draw normally. `CheckBox` is two- or
three-state; `RadioButton` groups itself with the other radio buttons in the same parent.

```rust,ignore
form.add(Button::new("&OK").default(true).bounds(10, 10, 75, 23).on_click(Msg::Ok));
form.add(
    Button::new("&Save")
        .image(icon.clone())
        .bounds(10, 40, 100, 25)
        .on_click(Msg::Save),
);
form.add(
    Button::new("&Bold")
        .toggle(true)
        .bounds(10, 72, 75, 25)
        .on_toggle(|on| Msg::Bold(on)),
);
form.add(CheckBox::new("&Bold").bounds(10, 72, 120, 17).on_change(Msg::Bold));
form.add(RadioButton::new("&Small").checked(true).bounds(10, 94, 100, 17).on_select(Msg::Small));
form.add(RadioButton::new("&Large").bounds(10, 114, 100, 17).on_select(Msg::Large));
```

## Choices: lists and combo boxes

`ListBox` shows a single-column list, optionally virtual (a row count plus a text callback)
for very large data sets. `ComboBox` selects from a drop-down list or accepts typed text,
in the Win32 styles (`ComboStyle`).

```rust,ignore
form.add(
    ListBox::new()
        .items(["Alpha", "Beta", "Gamma"])
        .with_selected(0)
        .bounds(10, 10, 160, 100)
        .on_change(Msg::Item),
);
form.add(
    ComboBox::new()
        .style(ComboStyle::DropDownList)
        .items(["Small", "Medium", "Large"])
        .with_selected(1)
        .bounds(10, 120, 160, 21)
        .on_change(Msg::Size),
);
```

## Numbers and ranges

`SpinEdit` pairs a number field with an up-down buddy, `TrackBar` is a slider with optional
tick marks, `ScrollBar` is a standalone scroll bar and `ProgressBar` shows progress. All use
programmatic setters that are silent; user actions send the messages.

```rust,ignore
form.add(SpinEdit::new().with_range(0, 100).with_value(25).bounds(10, 10, 60, 21).on_change(Msg::Count));
form.add(TrackBar::horizontal().with_range(0, 100).with_position(50).bounds(10, 40, 180, 25).on_change(Msg::Level));
form.add(ProgressBar::horizontal().with_range(0, 100).with_position(40).bounds(10, 80, 180, 18));
```

## Tabs and pages

`TabControl` shows a row of tabs with independent pages. `PageControl` is the Win32 property
sheet: `TabSheet` children carry the captions and the control shows one at a time, with
Ctrl+Tab and the tab accelerators handled for you.

```rust,ignore
let pages = form.add(PageControl::new().align(Align::Client).on_change(Msg::Page));
let general = form.add_to(pages, TabSheet::new("&General"));
let details = form.add_to(pages, TabSheet::new("&Details"));
form.add_to(general, CheckBox::new("&Read only").bounds(10, 10, 160, 17));
```

## The shell: toolbar, status bar and menus

`ToolBar` holds `ToolButton`s (push, check, drop-down, separator, divider) and can share an
`ImageList`; `StatusBar<M>` holds `StatusPanel`s. A panel can be a hidden until needed and a
link (`.visible(false)`, `.link(true)`); `StatusBar::on_panel_click(|index| Msg::Panel(index))`
receives clicks on linked panels. Menus are covered in
[menus, toolbars and commands](menus.md).

```rust,ignore
let toolbar = form.add(
    ToolBar::new()
        .with_images(images.clone())
        .button(ToolButton::new("&Open").image(0).on_click(Msg::Open))
        .button(ToolButton::separator())
        .button(ToolButton::check("&Grid").image(1)),
);
form.add(
    StatusBar::new()
        .panel(StatusPanel::new("Ready").width(240))
        .panel(StatusPanel::new("Ln 1, Col 1"))
        .on_panel_click(|panel| Msg::StatusPanel(panel)),
);
```

## Lists, trees and grids

`ListView` is the report/list control, `TreeView` a hierarchical tree and `Grid` a data
table; `PropertyGrid` is the two-column name/value grid of a property inspector and
`PickList` a searchable picker popup with a filter edit, images and detail columns. See
[lists, trees and grids](lists.md).

## Images, calendars and dates

`ImageView` shows an `Image` (centered, stretched or proportional). `MonthCalendar` is the
month view and `DateTimePicker` a date or time field with a drop-down calendar or up-down
buddy.

```rust,ignore
form.add(ImageView::new(logo.clone()).center(true).bounds(10, 10, 64, 64));
form.add(MonthCalendar::new().bounds(10, 80, 200, 160).on_change(Msg::Date));
form.add(DateTimePicker::new().bounds(10, 250, 160, 21).on_change(Msg::When));
```

## Custom drawing and GPU content

`Canvas` is a GDI-shaped drawing surface; `Viewport` shows a texture the app renders with
wgpu. See [custom drawing](custom-drawing.md).

## Docking and MDI

`DockHost`/`DockPanel` build a VS2002-style docking shell; `MdiHost`/`MdiChild` build
classic multiple-document windows. See [docking and MDI](docking.md).

## Conventions

New and changed public APIs follow [docs/api-conventions.md](../../../docs/api-conventions.md)
and [DESIGN.md §3.5](../../../DESIGN.md#35-api-conventions). In brief:

- **Constructors.** `new(args)` is the normal constructor. `from_*` converts or parses and
  returns a `Result` when it can fail (`Image::from_rgba`, `Scheme::from_ron`). Named
  constructors exist only for real variants: `ProgressBar::horizontal`/`vertical`,
  `Theme::classic`/`try_xp`/`try_vista`.
- **Builders.** Builders consume `self` and use the bare noun or adjective: `caption(...)`,
  `enabled(true)`, `bounds(x, y, w, h)`, `items(...)`, `font(...)`. They are never called
  `set_*`; when a getter owns the bare noun, the builder is `with_<noun>` (for example
  `with_selected`, `with_hint`).
- **Runtime setters and getters.** A silent setter is `set_<noun>(value)` on a handle (or a
  `Ui` method that takes the target); a getter is `<noun>()`, and booleans read as a sentence:
  `is_` before an adjective or participle (`is_checked()`, `is_snapping()`) and `has_` before
  a thing (`has_word_wrap()`, `has_line_numbers()`). `get_*`, `_on` and `_value` spellings
  are gone. A setter never sends a message. Public names use American spelling (`Center`,
  `Canceled`, `color`).
- **Events.** A zero-argument event takes the message directly (`on_click(Msg::Save)`, where
  the message is `Clone`); an event with a value takes a function
  (`on_change(|text| Msg::TextChanged(text))`). A computed zero-argument message uses
  `on_click_with(|| ...)`. Handlers are `impl Fn(...) -> M + 'static` (or `Option<M>`), so
  they may capture app state.
- **Selection and indices.** Single selection is `selected() -> Option<T>` /
  `set_selected(Option<T>)`; multi-selection is `selected_rows() -> Vec<T>`; `selection()`
  is for text ranges and free-form sets. Indices are 0-based `usize`; stable identities use
  newtypes (`NodeId`, `PropertyId`, `DesignId`, `MdiWindowId`); tab order is `i32` and is
  named `tab_order`, not `tab_index`.
- **Labels.** `caption` is the visible text of controls, items and windows; `text` is
  editable, cell or status content; `name` is an identifier. There is no `title` synonym
  for a caption.
- **Images.** `Image` is a bitmap, `ImageList` an indexed strip, `icon` window or chrome art,
  and `image` content or an image-list index.
- **Fonts and geometry.** A font is a `Font` plus a separate point size `u16`, never a
  `(Font, u16)` tuple. `bounds` means position and size (`bounds(x, y, w, h)`); `size` means
  size only (`size(w, h)`, `set_form_size`). Scalar range controls use `position(i32)`;
  `ScrollBox` uses `scroll_position`.
- **Errors and persistence.** Fallible I/O, parsing and loaders return
  `Result<T, bevel::Error>`. A persistable layout is `XxxLayout` with `save()` and
  `load()`; hosts expose `layout`, `apply_layout` and `reset_layout`.
- **Dialogs.** Entry points are `Ui::<name>_dialog` with typed options and typed result
  callbacks; a modal dialog returns `FormId`, a modeless controller is returned by value
  with `.form()`.
- **Generics.** A widget carries the message type `M` only when it stores callbacks or a
  message-carrying menu. Widgets without events stay non-generic; `MenuBarPreview` is
  non-generic too.

## Finding widgets in tests

Every widget reports an accessible name, role, value and state, so a harness can find one by
name instead of by coordinates:

```rust,ignore
let button: Handle<Button<Msg>> = harness.find("Increment").expect("the button");
harness.click_widget(button);
```
