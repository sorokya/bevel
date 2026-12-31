# Widgets

Widgets share one construction style. `Widget::new(...)` is the constructor; builders consume
the value and use bare nouns (`caption`, `enabled`, `bounds`, `with_placeholder`); runtime
setters are `set_<noun>` and are silent; getters are bare nouns, with `is_`/`has_` for
booleans. Events are wired with `on_click(message)` for a zero-argument action and
`on_change(closure)` for an event that carries a value; computed zero-argument messages use
`on_click_with(closure)`.

Every widget has the shared builders: `.bounds(x, y, w, h)`, `.anchors(...)`,
`.align(...)`, `.auto_size(bool)`, `.constraints(...)`, `.enabled(bool)`, `.visible(bool)`,
`.tab_order(i32)`, `.tab_stop(bool)`, `.start_group(bool)`, `.font(Font)`,
`.font_size(u16)`, `.cursor_shape(Cursor)`, `.with_hint(text)`, `.with_tooltip(Tooltip)`,
`.with_accessible_name(name)` and `.with_accessible_description(text)`.


<img src="images/widgets-text.png" width="488" alt="Text widgets: plain, bold, error-colored, gray and image labels, a link label, an edit field with a placeholder, read-only and password fields, and a memo inside a group box.">

```rust
{{#include ../samples/src/bin/widgets_text.rs}}
```

**`Label`** draws static text. `alignment`, `word_wrap`, `bold(bool)`, `text_color(...)` and
`image(Image)` are builders. A `TextColor` is a scheme role such as `ColorRole::ErrorText` or
`ColorRole::GrayText`, so a validation message follows a scheme switch, or an explicit
`Color`. A label has no click event; use `LinkLabel` when the text is a link.

**`LinkLabel`** draws link-colored text, underlined on hover or always with
`always_underline(true)`, with a hand cursor and `on_click(msg)` for a click, Enter or Space.
It can also show an image. A `LinkLabel` without `on_click` looks like a link but does
nothing.

**`Edit`** is the single-line text field with selection, undo, clipboard and IME support.
`with_placeholder(text)` paints a cue inside an empty box; it is not part of `text()`.
`read_only(true)`, `password(char)`, `max_length(n)`, `drag_and_drop(true)`,
`on_change(Fn(String) -> M)` and `on_escape(message)` are the usual builders. Runtime methods
include `text()`, `set_text(...)`, `selected_text()`, `set_selection(start, end)`,
`select_all()`, `is_read_only()` and `set_read_only(...)`.

**`Memo`** is the multiline editor. Word wrap is on by default; turn it off with
`word_wrap(false)` when editing code. `with_scroll_bars(ScrollBars::Vertical | Horizontal |
Both)`, `line_numbers(true)`, `read_only(true)`, `tab_stops(n)`, `want_tab(bool)`,
`want_return(bool)`, `on_change`, `on_scroll`, `on_caret`, `on_key` and `on_files_dropped` are
available. A memo uses the UI font by default, like a VCL `TMemo` on a form; `.monospace(true)`
(`is_monospace()` / `set_monospace()`) chooses the bundled fixed-width face at 10 pt for code,
logs or disassembly, and an explicit widget font (`.font(font)` / `.font_size(10)`) still wins.

For code editors, `Memo` also has optional syntax highlighting and code insight:

```rust
{{#include ../samples/src/bin/snippets.rs:memo-tools}}
```

- `highlighter(|line, spans| ...)` runs once per logical line and fills `Span`s with a color
  and optional bold. It has no cross-line state.
- `completion_source(|ctx| ...)` returns `CompletionItem`s (`CompletionKind` values such as
  `Method`, `Type`, `Keyword`); completion opens on Ctrl+Space, Ctrl+J, `.` or `->`, and with
  `auto_completion(true)` while typing. `on_completion(String)` receives accepted text.
- `signature_source(|ctx| ...)` returns `Signature` overloads shown while typing arguments
  of a call.
- `with_decorations(vec![Decoration::new((line, start, end), DecorationStyle::Squiggle(color))])`
  draws compiler-style marks with an optional `.hint(text)`. `with_chips(...)` draws icon
  and label pills over reference ranges (`Chip::new(range, background).label(text, color)`,
  `.image(icon)`, `.tooltip(Tooltip)`, `.arrow(bool)`); `on_chip_click` receives a
  `ChipEvent`, and `chip_at_point` queries the chip under a point.
- `link_at(|byte_offset| Some((start, end)))` marks ranges as Ctrl+click links with a hand
  cursor and link color; `on_link_click(Fn(usize) -> M)` gets the byte offset.
- `auto_indent(true)`, `auto_close_braces(true)`, `indent_unit(text)` and
  `line_comment(prefix)` add editor typing helpers (`Tab`/`Shift+Tab` indent, Ctrl+/ toggles
  the comment). `context_menu_items(|info, point| items)` prepends app commands to the
  built-in Edit menu; `context_menu_edit_commands(false)` lets the app supply the whole
  menu.

### Text traps

- `Label` and `Button` parse `&` as an accelerator; use `&&` for a literal ampersand in a
  caption.
- `Edit::set_text`, `set_selection` and `select_all` are silent. Changing text in `update`
  does not fire `on_change`; only typing does.
- A `Memo` is a document editor, not a read-only field; `.read_only(true)` stops editing but
  still allows selection and copying.
- `Span` and `Decoration` ranges use character columns on one logical line, not bytes.
  `Memo` has byte-offset helpers (`caret_byte`, `byte_at_char`, …) when the app works in
  byte offsets.
- Word-wrapped long lines are still one logical line for the highlighter.

## Buttons, check boxes and radio buttons

<img src="images/widgets-buttons.png" width="271" alt="Buttons: OK, a Save button with an icon, a disabled Cancel button, checked and unchecked toggle buttons, checked, unchecked, grayed and disabled check boxes, and a radio group with a disabled option.">

```rust
{{#include ../samples/src/bin/widgets_buttons.rs}}
```

**`Button`** sends its message on click, Enter or Space. `.default(true)` makes it the form's
Enter button, `.cancel(true)` the Esc button, `.image(Image)` adds a picture left of the
caption, `.frameless(true)` removes the face and frame, and `.toggle(true)` makes a
push-like toggle with `.checked(bool)`, `set_checked(bool)`, `is_checked()` and
`on_toggle(Fn(bool) -> M)`.

**`CheckBox`** has `.checked(bool)`, `.state(CheckState)` (Unchecked, Checked, Grayed),
`.allow_grayed(bool)`, `.on_change(Fn(bool) -> M)` and `.on_state(Fn(CheckState) -> M)`.
`on_change` treats the grayed state as false; use `on_state` when three states matter.

**`RadioButton`** groups itself with other radio buttons in the same parent. `.checked(true)`
selects one; `.start_group(true)` starts a new arrow-key group without changing the parent.
Tab enters a group at its checked button and the arrow keys move inside it.

### Button traps

- `Button::on_click(message)` needs a `Clone` message; a click does not pass a bool. Use
  `on_click_with` for a computed message.
- `CheckBox::on_change` reports only checked and unchecked; use `on_state` for grayed.
- A disabled control is skipped by Tab and ignores input; `enabled(false)` is not the same as
  hiding it.
- Icons on buttons are an `Image`, not an index into an `ImageList`.

## Choices and ranges

<img src="images/widgets-choices.png" width="448" alt="Choices and ranges: a list box, two combo boxes, a spin edit, a horizontal track bar, a segmented progress bar and a vertical scroll bar.">

```rust
{{#include ../samples/src/bin/widgets_choices.rs}}
```

**`ListBox`** shows one column of text. `.items(...)`, `.with_selected(row)`, `.multi_select(bool)`,
`.on_change(Fn(Option<usize>) -> M)` and `.on_double_click(Fn(usize) -> M)`. For large data
sets `.virtual_rows(count, |row| text)` asks for visible rows only. It can show a checkbox
per row, bold section headings and small row images; see
[lists, trees and grids](lists.md#listbox).

**`ComboBox`** is a Win32 combo box. `ComboStyle::DropDownList` is a closed choice list;
`ComboStyle::DropDown` has an editable text field. Use `.items(...)`, `.with_selected(row)`,
`.on_change(Fn(Option<usize>) -> M)`, `.drop_down_count(rows)`, `.with_selected(...)`,
`.set_items(...)` and `.select(Option<usize>)`. The popup is a plain text list; there are no
icons or columns inside a combo box. Use `PickList` when a searchable picker with images is
needed.

**`SpinEdit`** pairs a number field with up/down arrows. `.range(min, max)`,
`.with_value(n)`, `.step(n)`, `.page(n)`, `.on_change(Fn(i32) -> M)`, `.on_text(Fn(String)
-> M)`; runtime `.value()`, `set_value(n)`, `set_range(min, max)`. Typed text is clamped on
commit; `.on_text` receives the live text when validation needs it.

**`TrackBar`** is a slider with `.horizontal()`/`.vertical()`, `.with_range(min, max)`,
`.with_position(n)`, `.frequency(n)`, `.tick_marks(TickMarks)`, `.compact()` and
`.on_change(Fn(i32) -> M)`. **`ProgressBar`** has `.horizontal()`/`.vertical()`,
`.with_range`, `.with_position`, `.smooth(bool)`, `.with_style(ProgressStyle)` and silent
`set_position`.

**`ScrollBar`** is a standalone scroll bar: `.horizontal()`/`.vertical()`,
`.range(total, page)`, `.with_position(n)`, `.small_change(n)`, `.large_change(n)` and
`.on_change(Fn(i32) -> M)`.

### Choice traps

- Programmatic `.set_selected(...)` on a list box, combo box, list view, tree view or
  `PickList` is silent. `set_items` and `set_rows` keep the selection where it still fits.
- `ComboBox::on_change` reports a row index; the editable text also has `on_text`.
- `ProgressBar` and `TrackBar` values are integers in the range, not percentages unless the
  range is `0..=100`.
- `ScrollBar::range(total, page)` takes the content length and the visible page length, not
  the maximum position.

## Tabs and pages

<img src="images/widgets-tabs.png" width="348" alt="A page control with General and Advanced tabs; the General tab shows an unchecked Read only check box, a Name label and an edit box.">

```rust
{{#include ../samples/src/bin/widgets_tabs.rs}}
```

**`PageControl`** is the Win32 property sheet: add `TabSheet` children with captions; the
control shows one page at a time and handles Ctrl+Tab and tab accelerators. `on_change` sends
the selected index; `set_selected_index(i)` is silent. `TabControl` is the simpler tab strip:
`.tabs(["One", "Two"])`, `.on_change(Fn(usize) -> M)`, `.selected_index()`,
`.set_selected_index(i)`. It gives the app one client area for the selected tab rather than a
container per page.

### Tab traps

- A `TabSheet` is a container: add its controls with `form.add_to(sheet, widget)`.
- In a docked document editor call `.ctrl_tab_pages(false)` on the `PageControl` so Ctrl+Tab
  still switches documents in the dock host.
- `selected_index` starts at 0; an empty `PageControl` has no pages.

## Dates and pictures

<img src="images/widgets-dates.png" width="428" alt="Dates and pictures: a December 2026 month calendar, a short date picker, a time picker showing 9:30:00 AM, and a centered 64×64 landscape picture with a sun and hills.">

```rust
{{#include ../samples/src/bin/widgets_dates.rs}}
```

**`MonthCalendar`** shows a month grid. `.with_date(Date::new(y, m, d))`, `.today(date)`,
`.first_day(Weekday)` and `.on_change(Fn(Date) -> M)` configure it; `date()`, `view()`,
`set_date(Date)` and `show_month(year, month)` read and change it silently. The locale's
first weekday and the `Strings::calendar` month and weekday names are used for the grid.

**`DateTimePicker`** is a date or time field. `DtpStyle::ShortDate` has a drop-down calendar,
`DtpStyle::LongDate` shows the weekday, month, day and year, and `DtpStyle::Time` has an
up-down buddy. Use `.with_date(Some(date))`, `.with_time(Some(time))`, `.with_date(None)` for
`show_none(true)`, and `.on_change(Fn(DateTimeValue) -> M)`. `DateTimeValue` is either a
date or a time.

**`ImageView`** shows an `Image`. `.center(true)` centers it, `.stretch(true)` fills the
widget and `.proportional(true)` scales while keeping the aspect ratio. `set_image(Option<Image>)`
changes or clears the picture silently. `ImageView` has no click handler; put a `Canvas` or
a `Button` around it when it needs to react to clicks.

### Image and picture traps

- `Image::from_rgba(width, height, pixels)` takes tight RGBA rows, top row first. It rejects
  an indexed PNG; `Image::from_png` supports RGB, RGBA, gray and gray-alpha PNGs.
  `Image::from_bmp` reads BMP. `with_color_key(Color)` and `with_auto_color_key()` make a
  color transparent.
- `ImageList::new(width, height)` is a fixed-size strip. `add(&image)` cuts or pads with
  transparency to the list size; it never scales. The list can grow after construction with
  `push(image)`, and `set(index, image)` replaces one slot in place.
- Images are shared cheaply, but decoded RGBA stays in memory. Very large numbers of unique
  large pictures belong behind an app-side cache or in a `Viewport` texture.

## Images and tooltips

`ImageView` and `ImageList` cover pictures in controls. Tooltips are on every widget:

- `.with_hint("Open a file")` sets a plain text hint that wraps beside the pointer and stays
  clear of the hovered widget.
- `.with_tooltip(Tooltip::new("readme.txt").line("1 KB · Text document").image(picture))`
  sets a rich tooltip with text lines and an optional picture.
  `Tooltip::image_from_list(list, index)` and `TooltipImagePosition::Left` place a picture
  from a shared list.
- `TreeView` and `ListView` also have per-node and per-row hints, tooltips and
  `tooltip_for` callbacks evaluated on hover. `Grid` has `set_cell_hint`.
- `Ui::set_tooltip_options` changes the Win32-timed delays and maximum width;
  `Ui::set_tooltips_enabled` turns them off.

Next: [menus and toolbars](menus.md).
