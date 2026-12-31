# Translation

Apps translate their own captions. bevel also draws a small amount of built-in interface text:
the window system menu, the Edit/Memo context menu, message box buttons, the file, folder,
find, font and color dialogs, MDI and toolbar menus, the Palette Properties dialog and date
controls. Those built-ins come from one replaceable string table, `Strings`, and a `Locale`.

<img src="images/translation.png" width="418" alt="The Translation sample: a header label, a January 2026 month calendar starting on Monday with the month named janvier, a short date 15.1.2026, and a time field.">

```rust
{{#include ../samples/src/bin/translation.rs}}
```

## Built-in strings

`Strings` groups the built-in text into fields: `buttons`, `system_menu`, `edit_menu`,
`file_dialog`, `find_dialog`, `font_dialog`, `color_dialog`, `mdi`, `customize`, `palette`,
`calendar`, `colors`, `property_grid` and `menu_designer`. Every field defaults to bevel's
current English text, including `&` mnemonic markers.

Start from `Strings::default()` and change what you translate:

- `strings.system_menu.close = "&Fermer".into();`
- `strings.edit_menu.copy = "&Copier".into();`
- `strings.buttons.ok = "Valider".into();`
- `strings.file_dialog.open_button = "&Ouvrir".into();`
- `strings.calendar.months[0] = "janvier".into();`

Then install the table with `ui.set_strings(strings)`. `Ui::strings()` returns the active
table. `set_strings` relayouts and repaints every form; widgets that paint their own dialogs
read the table on the next frame, and dialogs opened later use it for their captions and
labels. Strings containing `{}` are templates: the file dialog's overwrite prompt and
numbered New Folder name, the Customize dialog's new band name, and the Palette Properties
page name fill the hole at run time.

`Strings` and its section structs are `#[non_exhaustive]`; build them from `Default` and
assign fields instead of using struct literals.

## Date controls and locale

`MonthCalendar` and `DateTimePicker` read month and weekday names from `Strings::calendar`:
`months`, `weekdays` (full names), `weekday_short` (two-letter headers) and `weekday_narrow`
(one-letter headers), plus `am`, `pm` and `today`.

`Locale` sets layout and format:

- `first_weekday: Weekday` (Sunday by default): the month grid and header start on this
  day; Monday-first moves the first of the month into the correct column.
- `date_order: DateOrder` (`Mdy`, `Dmy`, `Ymd`) and `date_separator` (`/` by default) for the
  `DateTimePicker` short date.
- `hour_24: bool` (false by default): when true the time picker shows `HH:mm:ss` and edits
  without an AM/PM segment.

Install it with `ui.set_locale(Locale::default().first_weekday(Weekday::Monday)
.date_order(DateOrder::Dmy).date_separator("."))`. `Ui::locale()` reads the active locale;
`set_locale` relayouts and repaints every form. Month and day names still come from
`Strings`, so translate both for a complete language.

## Language scope

The bundled fonts cover **WGL4**: Western and Central European Latin, Greek, Cyrillic and
Turkish. bevel adds no fonts or scripts and does no bidirectional text layout or complex
shaping. CJK, Arabic, Hebrew and other non-WGL4 scripts are out of scope; an app that needs
them must supply its own fonts and rendering and cannot rely on the bundled strikes. The
string table and locale cover the text bevel itself draws, not the app's own captions.

## Traps

- `set_strings` and `set_locale` relayout every form. Install them before adding widgets when
  possible, or before showing dialogs.
- `Strings` fields are public, but the structs are non-exhaustive; create with `Default` and
  mutate fields rather than naming every field in a literal.
- A translated string that contains `&` still marks a mnemonic; keep the marker letter unique
  within its menu or form.
- `DateOrder::Dmy` changes order only; the separator comes from `date_separator`.
- The locale's first weekday affects `MonthCalendar`, not `Date` arithmetic.

Next: [testing](testing.md).
