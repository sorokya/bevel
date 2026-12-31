//! Built-in user-visible strings and date-control locale settings.
//!
//! Apps translate their own captions; bevel's built-in chrome (the system menu, the edit
//! context menu, message box buttons, common dialogs, the MDI Window menu, the Customize
//! and Palette Properties dialogs, and the date controls) reads its text from [`Strings`].
//! The default is today's English text, so apps that never call [`Ui::set_strings`] are
//! unaffected.
//!
//! The bundled fonts cover WGL4 only: Western and Central European Latin, Greek, Cyrillic
//! and Turkish. bevel adds no fonts, scripts or bidi support.
//!
//! [`Ui::set_strings`]: crate::Ui::set_strings

use std::borrow::Cow;
use std::sync::OnceLock;

use crate::date::Weekday;

pub(crate) const BUTTON_OK: &str = "OK";
pub(crate) const BUTTON_CANCEL: &str = "Cancel";
pub(crate) const BUTTON_ABORT: &str = "&Abort";
pub(crate) const BUTTON_RETRY: &str = "&Retry";
pub(crate) const BUTTON_IGNORE: &str = "&Ignore";
pub(crate) const BUTTON_YES: &str = "&Yes";
pub(crate) const BUTTON_NO: &str = "&No";

pub(crate) const MONTH_NAMES: [&str; 12] = [
    "January",
    "February",
    "March",
    "April",
    "May",
    "June",
    "July",
    "August",
    "September",
    "October",
    "November",
    "December",
];

pub(crate) const WEEKDAY_NAMES: [&str; 7] = [
    "Sunday",
    "Monday",
    "Tuesday",
    "Wednesday",
    "Thursday",
    "Friday",
    "Saturday",
];

pub(crate) const WEEKDAY_SHORT_NAMES: [&str; 7] = ["Su", "Mo", "Tu", "We", "Th", "Fr", "Sa"];

pub(crate) const WEEKDAY_NARROW_NAMES: [&str; 7] = ["S", "M", "T", "W", "T", "F", "S"];

pub(crate) const AM: &str = "AM";
pub(crate) const PM: &str = "PM";

pub(crate) const DEFAULT_FILE_FILTER: &str = "All Files (*.*)";

const COLOR_NAMES: [&str; 16] = [
    "Black", "Maroon", "Green", "Olive", "Navy", "Purple", "Teal", "Silver", "Gray", "Red", "Lime",
    "Yellow", "Blue", "Fuchsia", "Aqua", "White",
];

fn s(text: &'static str) -> Cow<'static, str> {
    Cow::Borrowed(text)
}

fn cows<const N: usize>(texts: [&'static str; N]) -> [Cow<'static, str>; N] {
    texts.map(Cow::Borrowed)
}

/// The text of bevel's built-in controls, menus and dialogs.
///
/// Start from [`Strings::default`] and change the fields you translate, then pass the table
/// to [`Ui::set_strings`](crate::Ui::set_strings). Captions keep their `&` mnemonic markers.
/// Strings that contain `{}` are format templates: the value that fills the hole is
/// substituted when the text is shown.
///
/// ```
/// use bevel::Strings;
///
/// let mut strings = Strings::default();
/// strings.system_menu.close = "&Fermer".into();
/// strings.edit_menu.copy = "&Copier".into();
/// strings.buttons.ok = "Valider".into();
/// assert_eq!(strings.system_menu.close, "&Fermer");
/// ```
#[derive(Debug, Clone, Default, PartialEq, Eq)]
#[non_exhaustive]
pub struct Strings {
    /// Message box button captions.
    pub buttons: ButtonStrings,
    /// The window system menu's items.
    pub system_menu: SystemMenuStrings,
    /// The Edit and Memo built-in context menu.
    pub edit_menu: EditMenuStrings,
    /// The Open and Save As common dialogs.
    pub file_dialog: FileDialogStrings,
    /// The Find and Replace common dialogs.
    pub find_dialog: FindDialogStrings,
    /// The ChooseFont dialog.
    pub font_dialog: FontDialogStrings,
    /// The ChooseColor dialog.
    pub color_dialog: ColorDialogStrings,
    /// The MDI child system menu and Window menu helper.
    pub mdi: MdiStrings,
    /// The toolbar Customize dialog and toolbar overflow menu.
    pub customize: CustomizeStrings,
    /// The Palette Properties dialog and component palette menu.
    pub palette: PaletteStrings,
    /// The MonthCalendar and DateTimePicker month and day names.
    pub calendar: CalendarStrings,
    /// The sixteen VGA colour names used by the font dialog and property grid.
    pub colors: ColorStrings,
    /// The PropertyGrid's boolean and category text.
    pub property_grid: PropertyGridStrings,
    /// The menu designer's empty-slot text.
    pub menu_designer: MenuDesignerStrings,
}

/// Message box button captions (Win32's `MessageBox`).
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct ButtonStrings {
    /// The OK button.
    pub ok: Cow<'static, str>,
    /// The Cancel button.
    pub cancel: Cow<'static, str>,
    /// The Abort button.
    pub abort: Cow<'static, str>,
    /// The Retry button.
    pub retry: Cow<'static, str>,
    /// The Ignore button.
    pub ignore: Cow<'static, str>,
    /// The Yes button.
    pub yes: Cow<'static, str>,
    /// The No button.
    pub no: Cow<'static, str>,
}

impl Default for ButtonStrings {
    fn default() -> Self {
        Self {
            ok: s(BUTTON_OK),
            cancel: s(BUTTON_CANCEL),
            abort: s(BUTTON_ABORT),
            retry: s(BUTTON_RETRY),
            ignore: s(BUTTON_IGNORE),
            yes: s(BUTTON_YES),
            no: s(BUTTON_NO),
        }
    }
}

/// The window system menu's items.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct SystemMenuStrings {
    /// Restore.
    pub restore: Cow<'static, str>,
    /// Move.
    pub move_item: Cow<'static, str>,
    /// Size.
    pub size: Cow<'static, str>,
    /// Minimize.
    pub minimize: Cow<'static, str>,
    /// Maximize.
    pub maximize: Cow<'static, str>,
    /// Close.
    pub close: Cow<'static, str>,
}

impl Default for SystemMenuStrings {
    fn default() -> Self {
        Self {
            restore: s("&Restore"),
            move_item: s("&Move"),
            size: s("&Size"),
            minimize: s("Mi&nimize"),
            maximize: s("Ma&ximize"),
            close: s("&Close"),
        }
    }
}

/// The Edit and Memo built-in context menu.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct EditMenuStrings {
    /// Undo.
    pub undo: Cow<'static, str>,
    /// Cut.
    pub cut: Cow<'static, str>,
    /// Copy.
    pub copy: Cow<'static, str>,
    /// Paste.
    pub paste: Cow<'static, str>,
    /// Delete.
    pub delete: Cow<'static, str>,
    /// Select All.
    pub select_all: Cow<'static, str>,
}

impl Default for EditMenuStrings {
    fn default() -> Self {
        Self {
            undo: s("&Undo"),
            cut: s("Cu&t"),
            copy: s("&Copy"),
            paste: s("&Paste"),
            delete: s("&Delete"),
            select_all: s("Select &All"),
        }
    }
}

/// The Open and Save As common dialogs.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct FileDialogStrings {
    /// The default Open dialog caption.
    pub open: Cow<'static, str>,
    /// The default Save As dialog caption.
    pub save_as: Cow<'static, str>,
    /// The default folder picker caption.
    pub browse_folder: Cow<'static, str>,
    /// The Look in label of an Open dialog.
    pub look_in: Cow<'static, str>,
    /// The Save in label of a Save As dialog.
    pub save_in: Cow<'static, str>,
    /// The List view menu item.
    pub view_list: Cow<'static, str>,
    /// The Details view menu item.
    pub view_details: Cow<'static, str>,
    /// The toolbar Back button's caption and hint.
    pub back: Cow<'static, str>,
    /// The toolbar Up button's caption.
    pub up: Cow<'static, str>,
    /// The toolbar Up button's hint.
    pub up_hint: Cow<'static, str>,
    /// The New Folder button's caption.
    pub new_folder: Cow<'static, str>,
    /// The New Folder button's hint.
    pub new_folder_hint: Cow<'static, str>,
    /// The Views button's caption and hint.
    pub views: Cow<'static, str>,
    /// The Details list's Name column.
    pub column_name: Cow<'static, str>,
    /// The Details list's Size column.
    pub column_size: Cow<'static, str>,
    /// The Details list's Type column.
    pub column_type: Cow<'static, str>,
    /// The Details list's Modified column.
    pub column_modified: Cow<'static, str>,
    /// The File name label.
    pub file_name: Cow<'static, str>,
    /// The Files of type label of an Open dialog.
    pub files_of_type: Cow<'static, str>,
    /// The Save as type label of a Save As dialog.
    pub save_as_type: Cow<'static, str>,
    /// The Encoding label.
    pub encoding: Cow<'static, str>,
    /// The four text-encoding choices.
    pub encodings: [Cow<'static, str>; 4],
    /// The Open as read-only check box.
    pub read_only: Cow<'static, str>,
    /// The Open accept button.
    pub open_button: Cow<'static, str>,
    /// The Save accept button.
    pub save_button: Cow<'static, str>,
    /// The Cancel button.
    pub cancel: Cow<'static, str>,
    /// The default file filter label.
    pub all_files: Cow<'static, str>,
    /// The overwrite prompt's caption.
    pub confirm_save_as: Cow<'static, str>,
    /// The overwrite prompt; `{}` is the file name.
    pub replace_prompt: Cow<'static, str>,
    /// The missing-file message.
    pub file_not_found: Cow<'static, str>,
    /// Shown when a waiting folder window did not come back in front of its form.
    pub picker_still_open_folder: Cow<'static, str>,
    /// Shown when a waiting file window did not come back in front of its form.
    pub picker_still_open_file: Cow<'static, str>,
    /// The button that abandons a hidden system picker.
    pub picker_stop_waiting: Cow<'static, str>,
    /// The numbered New Folder name; `{}` is the number.
    pub new_folder_numbered: Cow<'static, str>,
    /// A file size in megabytes; `{}` is the number.
    pub size_mb: Cow<'static, str>,
    /// A file size in kilobytes; `{}` is the number.
    pub size_kb: Cow<'static, str>,
    /// A file size in bytes; `{}` is the number.
    pub size_bytes: Cow<'static, str>,
    /// The Details type for a folder.
    pub type_folder: Cow<'static, str>,
    /// The Details type for a text document.
    pub type_text_document: Cow<'static, str>,
    /// The Details type for a bitmap image.
    pub type_bitmap_image: Cow<'static, str>,
    /// The Details type for an application.
    pub type_application: Cow<'static, str>,
    /// The Details type for a DLL.
    pub type_application_extension: Cow<'static, str>,
    /// The Details type for a help file.
    pub type_help_file: Cow<'static, str>,
    /// The Details type for a CSV file.
    pub type_csv_file: Cow<'static, str>,
    /// The Details type for a zipped folder.
    pub type_zip_folder: Cow<'static, str>,
    /// The Details type for any other file.
    pub type_file: Cow<'static, str>,
}

impl Default for FileDialogStrings {
    fn default() -> Self {
        Self {
            open: s("Open"),
            save_as: s("Save As"),
            browse_folder: s("Browse for Folder"),
            look_in: s("Look &in:"),
            save_in: s("Save &in:"),
            view_list: s("L&ist"),
            view_details: s("&Details"),
            back: s("Back"),
            up: s("Up"),
            up_hint: s("Up One Level"),
            new_folder: s("New Folder"),
            new_folder_hint: s("Create New Folder"),
            views: s("Views"),
            column_name: s("Name"),
            column_size: s("Size"),
            column_type: s("Type"),
            column_modified: s("Modified"),
            file_name: s("File &name:"),
            files_of_type: s("Files of &type:"),
            save_as_type: s("Save as &type:"),
            encoding: s("&Encoding:"),
            encodings: cows(["ANSI", "Unicode", "Unicode big endian", "UTF-8"]),
            read_only: s("Open as &read-only"),
            open_button: s("&Open"),
            save_button: s("&Save"),
            cancel: s("Cancel"),
            all_files: s(DEFAULT_FILE_FILTER),
            confirm_save_as: s("Confirm Save As"),
            replace_prompt: s("\"{}\" already exists.\nDo you want to replace it?"),
            file_not_found: s("File not found.\nCheck the file name and try again."),
            picker_still_open_folder: s(
                "The folder window is still open. It may be behind this window.",
            ),
            picker_still_open_file: s(
                "The file window is still open. It may be behind this window.",
            ),
            picker_stop_waiting: s("Stop Waiting"),
            new_folder_numbered: s("New Folder ({})"),
            size_mb: s("{} MB"),
            size_kb: s("{} KB"),
            size_bytes: s("{} bytes"),
            type_folder: s("File Folder"),
            type_text_document: s("Text Document"),
            type_bitmap_image: s("Bitmap Image"),
            type_application: s("Application"),
            type_application_extension: s("Application Extension"),
            type_help_file: s("Help File"),
            type_csv_file: s("Microsoft Excel CSV File"),
            type_zip_folder: s("Compressed (zipped) Folder"),
            type_file: s("File"),
        }
    }
}

/// The Find and Replace common dialogs.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct FindDialogStrings {
    /// The Find dialog caption.
    pub find: Cow<'static, str>,
    /// The Replace dialog caption.
    pub replace: Cow<'static, str>,
    /// The Find what label.
    pub find_what: Cow<'static, str>,
    /// The Replace with label.
    pub replace_with: Cow<'static, str>,
    /// The Match whole word only check box.
    pub whole_word: Cow<'static, str>,
    /// The Match case check box.
    pub match_case: Cow<'static, str>,
    /// The Direction group box.
    pub direction: Cow<'static, str>,
    /// The Up radio button.
    pub up: Cow<'static, str>,
    /// The Down radio button.
    pub down: Cow<'static, str>,
    /// The Find Next button.
    pub find_next: Cow<'static, str>,
    /// The Replace button.
    pub replace_button: Cow<'static, str>,
    /// The Replace All button.
    pub replace_all: Cow<'static, str>,
    /// The Cancel button.
    pub cancel: Cow<'static, str>,
}

impl Default for FindDialogStrings {
    fn default() -> Self {
        Self {
            find: s("Find"),
            replace: s("Replace"),
            find_what: s("Fi&nd what:"),
            replace_with: s("Replace &with:"),
            whole_word: s("Match &whole word only"),
            match_case: s("Match &case"),
            direction: s("Direction"),
            up: s("&Up"),
            down: s("&Down"),
            find_next: s("&Find Next"),
            replace_button: s("&Replace"),
            replace_all: s("Replace &All"),
            cancel: s("Cancel"),
        }
    }
}

/// The ChooseFont dialog.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct FontDialogStrings {
    /// The dialog caption.
    pub caption: Cow<'static, str>,
    /// The Font family label.
    pub font: Cow<'static, str>,
    /// The Font style label.
    pub font_style: Cow<'static, str>,
    /// The Size label.
    pub size: Cow<'static, str>,
    /// The Regular style.
    pub regular: Cow<'static, str>,
    /// The Bold style.
    pub bold: Cow<'static, str>,
    /// The Effects group box.
    pub effects: Cow<'static, str>,
    /// The Sample group box.
    pub sample: Cow<'static, str>,
    /// The Strikeout check box.
    pub strikeout: Cow<'static, str>,
    /// The Underline check box.
    pub underline: Cow<'static, str>,
    /// The Color label.
    pub color: Cow<'static, str>,
    /// The Sample field's text.
    pub sample_text: Cow<'static, str>,
    /// The Script label.
    pub script: Cow<'static, str>,
    /// The Western script name.
    pub script_western: Cow<'static, str>,
    /// The OK button.
    pub ok: Cow<'static, str>,
    /// The Cancel button.
    pub cancel: Cow<'static, str>,
    /// The colour field's fallback when no named colour matches.
    pub custom_color: Cow<'static, str>,
}

impl Default for FontDialogStrings {
    fn default() -> Self {
        Self {
            caption: s("Font"),
            font: s("&Font:"),
            font_style: s("Font st&yle:"),
            size: s("&Size:"),
            regular: s("Regular"),
            bold: s("Bold"),
            effects: s("Effects"),
            sample: s("Sample"),
            strikeout: s("Stri&keout"),
            underline: s("&Underline"),
            color: s("Colo&r:"),
            sample_text: s("AaBbYyZz"),
            script: s("Scri&pt:"),
            script_western: s("Western"),
            ok: s("&OK"),
            cancel: s("&Cancel"),
            custom_color: s("Custom"),
        }
    }
}

/// The ChooseColor dialog.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct ColorDialogStrings {
    /// The dialog caption.
    pub caption: Cow<'static, str>,
    /// The Basic colors label.
    pub basic_colors: Cow<'static, str>,
    /// The Custom colors label.
    pub custom_colors: Cow<'static, str>,
    /// The button that opens the custom-color area.
    pub define_show: Cow<'static, str>,
    /// The button that closes the custom-color area.
    pub define_hide: Cow<'static, str>,
    /// The Color preview label.
    pub color: Cow<'static, str>,
    /// The Solid preview label.
    pub solid: Cow<'static, str>,
    /// The Hue field label.
    pub hue: Cow<'static, str>,
    /// The Sat field label.
    pub sat: Cow<'static, str>,
    /// The Lum field label.
    pub lum: Cow<'static, str>,
    /// The Red field label.
    pub red: Cow<'static, str>,
    /// The Green field label.
    pub green: Cow<'static, str>,
    /// The Blue field label.
    pub blue: Cow<'static, str>,
    /// The Add to Custom Colors button.
    pub add_custom: Cow<'static, str>,
    /// The OK button.
    pub ok: Cow<'static, str>,
    /// The Cancel button.
    pub cancel: Cow<'static, str>,
}

impl Default for ColorDialogStrings {
    fn default() -> Self {
        Self {
            caption: s("Color"),
            basic_colors: s("Basic colors"),
            custom_colors: s("Custom colors:"),
            define_show: s("&Define Custom Colors >>"),
            define_hide: s("&Define Custom Colors <<"),
            color: s("Color"),
            solid: s("Solid"),
            hue: s("&Hue:"),
            sat: s("&Sat:"),
            lum: s("&Lum:"),
            red: s("&Red:"),
            green: s("&Green:"),
            blue: s("&Blue:"),
            add_custom: s("&Add to Custom Colors"),
            ok: s("&OK"),
            cancel: s("&Cancel"),
        }
    }
}

/// The sixteen VGA colour names.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct ColorStrings {
    /// The colour names, in the order of the standard VGA palette (Black through White).
    pub names: [Cow<'static, str>; 16],
}

impl Default for ColorStrings {
    fn default() -> Self {
        Self {
            names: cows(COLOR_NAMES),
        }
    }
}

/// The MDI child system menu and Window menu helper.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct MdiStrings {
    /// The More Windows item.
    pub more_windows: Cow<'static, str>,
    /// The Next item in a child's system menu.
    pub next: Cow<'static, str>,
}

impl Default for MdiStrings {
    fn default() -> Self {
        Self {
            more_windows: s("&More Windows..."),
            next: s("&Next"),
        }
    }
}

/// The toolbar Customize dialog and toolbar overflow menu.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct CustomizeStrings {
    /// The dialog caption.
    pub caption: Cow<'static, str>,
    /// The toolbar overflow and context menu's Customize item.
    pub menu_item: Cow<'static, str>,
    /// The toolbar overflow's Add or Remove Buttons submenu.
    pub add_or_remove_buttons: Cow<'static, str>,
    /// The fallback caption of an unnamed toolbar button in the overflow menu.
    pub unnamed_button: Cow<'static, str>,
    /// The Toolbars tab.
    pub toolbars: Cow<'static, str>,
    /// The Commands tab.
    pub commands: Cow<'static, str>,
    /// The New button.
    pub new: Cow<'static, str>,
    /// The Rename button.
    pub rename: Cow<'static, str>,
    /// The Delete button.
    pub delete: Cow<'static, str>,
    /// The Reset button.
    pub reset: Cow<'static, str>,
    /// The Add button.
    pub add: Cow<'static, str>,
    /// The OK button.
    pub ok: Cow<'static, str>,
    /// The Cancel button.
    pub cancel: Cow<'static, str>,
    /// The new band's title; `{}` is the number.
    pub custom_band: Cow<'static, str>,
}

impl Default for CustomizeStrings {
    fn default() -> Self {
        Self {
            caption: s("Customize"),
            menu_item: s("Customize..."),
            add_or_remove_buttons: s("Add or Remove Buttons"),
            unnamed_button: s("Button"),
            toolbars: s("Toolbars"),
            commands: s("Commands"),
            new: s("New"),
            rename: s("Rename"),
            delete: s("Delete"),
            reset: s("Reset"),
            add: s("Add"),
            ok: s("OK"),
            cancel: s("Cancel"),
            custom_band: s("Custom {}"),
        }
    }
}

/// The Palette Properties dialog and component palette menu.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct PaletteStrings {
    /// The dialog caption.
    pub caption: Cow<'static, str>,
    /// The Pages label.
    pub pages: Cow<'static, str>,
    /// The Components label.
    pub components: Cow<'static, str>,
    /// The Add button.
    pub add: Cow<'static, str>,
    /// The Delete button.
    pub delete: Cow<'static, str>,
    /// The Rename button.
    pub rename: Cow<'static, str>,
    /// The Move Up button.
    pub move_up: Cow<'static, str>,
    /// The Move Down button.
    pub move_down: Cow<'static, str>,
    /// The Hidden marker on a hidden component.
    pub hidden: Cow<'static, str>,
    /// The Hide button.
    pub hide: Cow<'static, str>,
    /// The Show button.
    pub show: Cow<'static, str>,
    /// The OK button.
    pub ok: Cow<'static, str>,
    /// The Cancel button.
    pub cancel: Cow<'static, str>,
    /// A new page's name; `{}` is the number.
    pub page_name: Cow<'static, str>,
    /// The component palette's Properties menu item.
    pub menu_properties: Cow<'static, str>,
    /// The component palette's Show Hints menu item.
    pub menu_show_hints: Cow<'static, str>,
    /// The component palette's Hide menu item.
    pub menu_hide: Cow<'static, str>,
}

impl Default for PaletteStrings {
    fn default() -> Self {
        Self {
            caption: s("Palette Properties"),
            pages: s("Pages"),
            components: s("Components"),
            add: s("Add"),
            delete: s("Delete"),
            rename: s("Rename"),
            move_up: s("Move Up"),
            move_down: s("Move Down"),
            hidden: s("Hidden"),
            hide: s("Hide"),
            show: s("Show"),
            ok: s("OK"),
            cancel: s("Cancel"),
            page_name: s("Page{}"),
            menu_properties: s("P&roperties…"),
            menu_show_hints: s("Show &Hints"),
            menu_hide: s("&Hide"),
        }
    }
}

/// The MonthCalendar and DateTimePicker month and day names.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct CalendarStrings {
    /// The twelve month names, January through December.
    pub months: [Cow<'static, str>; 12],
    /// The seven full weekday names, Sunday through Saturday.
    pub weekdays: [Cow<'static, str>; 7],
    /// The seven two-letter weekday headers (Classic and Vista), Sunday through Saturday.
    pub weekday_short: [Cow<'static, str>; 7],
    /// The seven one-letter weekday headers (Classic and XP), Sunday through Saturday.
    pub weekday_narrow: [Cow<'static, str>; 7],
    /// The Today footer label.
    pub today: Cow<'static, str>,
    /// The morning marker in a 12-hour time.
    pub am: Cow<'static, str>,
    /// The afternoon marker in a 12-hour time.
    pub pm: Cow<'static, str>,
}

impl Default for CalendarStrings {
    fn default() -> Self {
        Self {
            months: cows(MONTH_NAMES),
            weekdays: cows(WEEKDAY_NAMES),
            weekday_short: cows(WEEKDAY_SHORT_NAMES),
            weekday_narrow: cows(WEEKDAY_NARROW_NAMES),
            today: s("Today:"),
            am: s(AM),
            pm: s(PM),
        }
    }
}

impl CalendarStrings {
    pub(crate) fn month(&self, month: u32) -> &str {
        let index = month.clamp(1, 12) as usize - 1;
        &self.months[index]
    }

    pub(crate) fn weekday_name(&self, weekday: Weekday) -> &str {
        &self.weekdays[weekday.index() as usize]
    }

    pub(crate) fn weekday_header(&self, weekday: Weekday, two_letters: bool) -> &str {
        let index = weekday.index() as usize;
        if two_letters {
            &self.weekday_short[index]
        } else {
            &self.weekday_narrow[index]
        }
    }
}

/// The PropertyGrid's boolean and category text.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct PropertyGridStrings {
    /// The true value's display text.
    pub true_text: Cow<'static, str>,
    /// The false value's display text.
    pub false_text: Cow<'static, str>,
    /// The default category band's name.
    pub misc: Cow<'static, str>,
    /// The value shown when selected items differ.
    pub different: Cow<'static, str>,
    /// The colour drop-down entry that opens the colour dialog.
    pub other_color: Cow<'static, str>,
    /// The context-menu command that resets a changed row to its default.
    pub reset: Cow<'static, str>,
}

impl Default for PropertyGridStrings {
    fn default() -> Self {
        Self {
            true_text: s("True"),
            false_text: s("False"),
            misc: s("Misc"),
            different: s("(different)"),
            other_color: s("Other..."),
            reset: s("Reset"),
        }
    }
}

/// The menu designer's empty-slot text.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct MenuDesignerStrings {
    /// The Windows-style empty slot's text.
    pub type_here: Cow<'static, str>,
}

impl Default for MenuDesignerStrings {
    fn default() -> Self {
        Self {
            type_here: s("Type Here"),
        }
    }
}

/// The order of the parts in a short date.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum DateOrder {
    /// Month, day, year (`M/D/YYYY`, the default).
    #[default]
    Mdy,
    /// Day, month, year (`D/M/YYYY`).
    Dmy,
    /// Year, month, day (`YYYY/M/D`).
    Ymd,
}

#[allow(non_upper_case_globals)]
impl DateOrder {
    /// Upper-case alias for [`DateOrder::Mdy`].
    pub const MDY: Self = Self::Mdy;
    /// Upper-case alias for [`DateOrder::Dmy`].
    pub const DMY: Self = Self::Dmy;
    /// Upper-case alias for [`DateOrder::Ymd`].
    pub const YMD: Self = Self::Ymd;
}

/// The date controls' locale: the first weekday, the short date order and separator and the
/// time format.
///
/// The month and day names come from [`Strings::calendar`]. Pass a locale to
/// [`Ui::set_locale`](crate::Ui::set_locale); it relayouts and redraws like
/// [`Ui::set_strings`](crate::Ui::set_strings).
///
/// ```
/// use bevel::{DateOrder, Locale, Weekday};
///
/// let locale = Locale::default()
///     .first_weekday(Weekday::Monday)
///     .date_order(DateOrder::Dmy)
///     .date_separator(".");
/// assert_eq!(locale.first_weekday, Weekday::Monday);
/// assert_eq!(locale.date_order, DateOrder::Dmy);
/// ```
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct Locale {
    /// The weekday the month calendar's grid starts on (Sunday by default, like
    /// `LOCALE_IFIRSTDAYOFWEEK` 0).
    pub first_weekday: Weekday,
    /// The order of the parts in a DateTimePicker short date (MDY by default).
    pub date_order: DateOrder,
    /// The separator between short-date parts (`/` by default).
    pub date_separator: Cow<'static, str>,
    /// Whether the DateTimePicker shows a 24-hour time without a meridiem (false by
    /// default, showing `h:mm:ss AM/PM`).
    pub hour_24: bool,
}

impl Default for Locale {
    fn default() -> Self {
        Self {
            first_weekday: Weekday::Sunday,
            date_order: DateOrder::Mdy,
            date_separator: s("/"),
            hour_24: false,
        }
    }
}

impl Locale {
    /// The default locale: Sunday first, `M/D/YYYY` and a 12-hour clock.
    pub fn new() -> Self {
        Self::default()
    }

    /// Sets the first weekday of the month calendar's grid.
    pub fn first_weekday(mut self, first_weekday: Weekday) -> Self {
        self.first_weekday = first_weekday;
        self
    }

    /// Sets the order of the DateTimePicker's short date.
    pub fn date_order(mut self, date_order: DateOrder) -> Self {
        self.date_order = date_order;
        self
    }

    /// Sets the DateTimePicker's short-date separator.
    pub fn date_separator(mut self, separator: impl Into<Cow<'static, str>>) -> Self {
        self.date_separator = separator.into();
        self
    }

    /// Alias for [`Locale::date_separator`].
    pub fn separator(self, separator: impl Into<Cow<'static, str>>) -> Self {
        self.date_separator(separator)
    }

    /// Sets whether the DateTimePicker uses a 24-hour clock.
    pub fn hour_24(mut self, hour_24: bool) -> Self {
        self.hour_24 = hour_24;
        self
    }
}

pub(crate) fn fill_template(template: &str, value: impl std::fmt::Display) -> String {
    template.replacen("{}", &value.to_string(), 1)
}

pub(crate) fn default_strings() -> &'static Strings {
    static DEFAULTS: OnceLock<Strings> = OnceLock::new();
    DEFAULTS.get_or_init(Strings::default)
}

pub(crate) fn default_locale() -> &'static Locale {
    static DEFAULT: OnceLock<Locale> = OnceLock::new();
    DEFAULT.get_or_init(Locale::default)
}
