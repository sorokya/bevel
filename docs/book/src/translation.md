# Translation and locale

Apps translate their own captions, labels and messages. bevel also draws a small amount of
built-in interface text — the window system menu, the Edit/Memo context menu, message box
buttons, the file/find/font/color common dialogs, the MDI and toolbar menus, and the
Palette Properties dialog — and the date controls format month and weekday names and short
dates. Those built-ins are reachable through one replaceable string table and a locale.

## Built-in strings

`Strings` groups the built-in text into fields such as `buttons`, `system_menu`,
`edit_menu`, `file_dialog`, `find_dialog`, `font_dialog`, `color_dialog`, `mdi`,
`customize`, `palette` and `calendar`. Every field defaults to bevel's current English
text, including `&` mnemonic markers, so an app that never installs a table is unchanged.
Start from `Strings::default()` and change what you translate:

```rust,ignore
let mut strings = Strings::default();
strings.system_menu.close = "&Fermer".into();
strings.edit_menu.copy = "&Copier".into();
strings.buttons.ok = "Valider".into();
strings.file_dialog.open_button = "&Ouvrir".into();
strings.calendar.months[0] = "janvier".into();
ui.set_strings(strings);
```

`Ui::strings()` returns the active table. `Ui::set_strings` relayouts and repaints every
form, like `set_scheme`; widgets that paint their own dialogs read the new table on the next
frame, and dialogs opened afterwards use it for their captions and labels. Strings that
contain `{}` are templates: the file dialog's overwrite prompt and numbered New Folder name,
the Customize dialog's new band name and the Palette Properties page name fill the hole at
run time.

The system menu, edit context menu and message box captions are translated too, so tests
can assert translated text through `Harness::menu_items()` and button captions without
pixel comparisons.

## Date controls and locale

The `MonthCalendar` and `DateTimePicker` read month and weekday names from
`Strings::calendar`: `months`, `weekdays` (full names), `weekday_short` (two-letter Vista
headers) and `weekday_narrow` (one-letter Classic/XP headers), plus `am`/`pm` and the
`Today:` footer label.

`Locale` controls the layout and format of those controls:

- `first_weekday: Weekday` (Sunday by default). `MonthCalendar`'s grid and weekday header
  start on this day; Monday-first shifts the first of the month into the correct column.
- `date_order: DateOrder` (`Mdy`, `Dmy`, `Ymd`) and `date_separator` (`/` by default) for
  the `DateTimePicker`'s short date. The default is `M/D/YYYY`.
- `hour_24: bool` (false by default): when true the time picker shows `HH:mm:ss` and edits
  without an AM/PM segment.

```rust,ignore
ui.set_locale(
    Locale::default()
        .first_weekday(Weekday::Monday)
        .date_order(DateOrder::Dmy)
        .date_separator("."),
);
```

`Ui::locale()` reads the active locale; `Ui::set_locale` relayouts and redraws like
`Ui::set_strings`. Month and day names still come from `Strings`, so translate both for a
complete language.

## Language scope

The bundled fonts are subset to **WGL4**: Western and Central European Latin, Greek,
Cyrillic and Turkish. bevel does not add fonts or scripts and does no bidirectional text
layout or complex shaping. CJK (Chinese, Japanese, Korean), Arabic, Hebrew and other
non-WGL4 scripts are out of scope; an app that needs them must supply its own fonts and
rendering and cannot rely on the bundled strikes. The string table and locale cover the
text bevel itself draws, not the app's own captions.

Next: [testing apps](testing.md).
