//! The Open and Save As dialogs: an XP-style common file dialog with a places bar, a
//! folder-tree Look in drop-down, a report file list, a file-name combo and filters.
//!
//! The layout follows the XP `GetOpenFileName` measured on Luna Blue: a 562×450 window, a
//! 100 px places column, the Look in row at y 6, the file list from (103, 33) and the file
//! name and filter rows anchored above the bottom edge. Vista's real Notepad uses the newer
//! shell file dialog; bevel keeps this layout in the Vista theme and uses the Vista atlas for
//! its widgets (recorded as Derived in docs/themes.md).

use std::rc::Rc;

use crate::{
    Anchors, Handle,
    app::{FormId, Ui},
    dialog::{MessageButtons, MessageIcon, ModalResult},
    frame::{BorderStyle, FrameLayout, FrameSizes, WindowState},
    geometry::{Point, Rect, Size},
    menu::{Menu, MenuItem},
    paint::PaintCx,
    widget::{
        Accessible, Base, PointerEvent, PointerKind, Role, Widget, common_widget_methods,
        sealed::WidgetImpl,
    },
    widgets::{
        Button, CheckBox, Column, ComboBox, ComboStyle, Label, ListItem, ListView, ToolBar,
        ToolButton,
    },
};

use super::{
    fs::{FileEntry, FileSystem, Place},
    icons,
};

/// Which dialog this is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum FileDialogMode {
    /// The Open dialog.
    Open,
    /// The Save As dialog.
    Save,
}

/// How the file list shows its entries.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub enum FileView {
    /// Names in a single-column list.
    #[default]
    List,
    /// Names with size, type and modified columns.
    Details,
}

/// One entry of a Files of type list.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FileFilter {
    /// The text shown in the Files of type list, such as `Text Documents (*.txt)`.
    pub label: String,
    /// The wildcard patterns that match, such as `*.txt`.
    pub patterns: Vec<String>,
}

impl FileFilter {
    /// `FileFilter::new("Text Documents (*.txt)", ["*.txt"])`.
    pub fn new<S: Into<String>>(
        label: impl Into<String>,
        patterns: impl IntoIterator<Item = S>,
    ) -> Self {
        Self {
            label: label.into(),
            patterns: patterns.into_iter().map(Into::into).collect(),
        }
    }

    /// The first pattern's extension without the dot, for Save As.
    pub(crate) fn extension(&self) -> Option<&str> {
        let pattern = self.patterns.first()?;
        let suffix = pattern.strip_prefix("*.")?;
        (!suffix.is_empty() && suffix != "*").then_some(suffix)
    }
}

/// What an Open or Save As dialog opens with.
#[derive(Debug, Clone)]
#[non_exhaustive]
pub struct FileDialogOptions {
    /// The dialog's caption.
    pub caption: String,
    /// The folder it opens in.
    pub initial_dir: Option<String>,
    /// The name shown in File name when it opens.
    pub initial_name: String,
    /// The entries of the Files of type list.
    pub filters: Vec<FileFilter>,
    /// The filter selected when it opens.
    pub filter_index: usize,
    /// How the file list starts: a list or details.
    pub view: FileView,
    /// Whether hidden and system files show at first.
    pub show_hidden: bool,
    /// Show "Open as read-only" (Open only).
    pub allow_read_only: bool,
    /// Show Notepad's text-encoding row under the type row. Off by default: the row is the
    /// app's own, not part of the Win32 template.
    pub show_encoding: bool,
}

impl Default for FileDialogOptions {
    fn default() -> Self {
        Self {
            caption: String::new(),
            initial_dir: None,
            initial_name: String::new(),
            filters: vec![FileFilter::new(
                crate::strings::DEFAULT_FILE_FILTER,
                ["*.*"],
            )],
            filter_index: 0,
            view: FileView::List,
            show_hidden: false,
            allow_read_only: false,
            show_encoding: false,
        }
    }
}

impl FileDialogOptions {
    /// The default options: the current folder, no name and an "All Files" filter.
    pub fn new() -> Self {
        Self::default()
    }

    /// Sets the dialog's caption.
    #[doc(alias = "title")]
    pub fn caption(mut self, caption: impl Into<String>) -> Self {
        self.caption = caption.into();
        self
    }

    /// Sets the folder the dialog opens in.
    pub fn initial_dir(mut self, dir: impl Into<String>) -> Self {
        self.initial_dir = Some(dir.into());
        self
    }

    /// Sets the name shown in File name when the dialog opens.
    pub fn initial_name(mut self, name: impl Into<String>) -> Self {
        self.initial_name = name.into();
        self
    }

    /// Sets the entries of the Files of type list.
    pub fn filters(mut self, filters: impl IntoIterator<Item = FileFilter>) -> Self {
        self.filters = filters.into_iter().collect();
        if self.filter_index >= self.filters.len() {
            self.filter_index = 0;
        }
        self
    }

    /// Selects the filter at `index` when the dialog opens.
    pub fn filter_index(mut self, index: usize) -> Self {
        self.filter_index = index;
        self
    }

    /// Sets how the file list starts: a list or details.
    pub fn view(mut self, view: FileView) -> Self {
        self.view = view;
        self
    }

    /// Chooses whether hidden and system files show at first.
    pub fn show_hidden(mut self, show: bool) -> Self {
        self.show_hidden = show;
        self
    }

    /// Shows "Open as read-only" in an Open dialog.
    pub fn allow_read_only(mut self, allow: bool) -> Self {
        self.allow_read_only = allow;
        self
    }

    /// Draws the application-specific Encoding row under the type row.
    pub fn show_encoding(mut self, show: bool) -> Self {
        self.show_encoding = show;
        self
    }
}

/// What the file dialog asks its app to do after a user action.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum FileDialogAction {
    /// The selected row changed (or was cleared): show its name in File name.
    Select(Option<usize>),
    /// A row was double-clicked: open it, or go into a folder.
    Activate(usize),
    /// Up one folder.
    Up,
    /// The New Folder command.
    NewFolder,
    /// A different file list view.
    View(FileView),
    /// A places-bar shortcut was chosen.
    Place(usize),
    /// An entry of the Look in drop-down was chosen.
    LookIn(usize),
    /// The File name text changed (for apps that want to mirror it).
    NameChanged,
    /// A different Files of type entry was chosen.
    FilterChanged(usize),
    /// Open or Save was pressed.
    Accept,
    /// The overwrite prompt's answer.
    Overwrite(bool),
    /// Cancel, Esc or the close button.
    Cancel,
    /// The internal message boxes' OK.
    Noop,
}

/// How the dialog ended; the typed result message the app receives.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum FileDialogResult {
    /// The user chose a file to open.
    Open {
        /// The chosen path.
        path: String,
        /// The filter that was selected.
        filter: usize,
        /// Whether the read-only box was checked.
        read_only: bool,
    },
    /// The user chose a path to save to.
    Save {
        /// The chosen path.
        path: String,
        /// The filter that was selected.
        filter: usize,
    },
    /// The dialog was canceled or closed.
    Canceled,
    /// The picker could not give a usable answer (for example a path that is not valid
    /// Unicode), or the system picker failed. Cancel is separate.
    Failed {
        /// A plain message for the user.
        message: String,
    },
}

/// Fills in the default title, filter and localized All files label, matching what the
/// bevel dialog has always shown. Shared by the system picker and the fallback dialog.
fn prepare_file_options(
    strings: &crate::strings::Strings,
    mode: FileDialogMode,
    mut options: FileDialogOptions,
) -> FileDialogOptions {
    let file_strings = &strings.file_dialog;
    if options.filters.is_empty() {
        options.filters = vec![FileFilter::new(file_strings.all_files.as_ref(), ["*.*"])];
    } else if file_strings.all_files.as_ref() != crate::strings::DEFAULT_FILE_FILTER {
        for filter in &mut options.filters {
            if filter.label == crate::strings::DEFAULT_FILE_FILTER {
                filter.label = file_strings.all_files.as_ref().to_owned();
            }
        }
    }
    if options.filter_index >= options.filters.len() {
        options.filter_index = 0;
    }
    if options.caption.is_empty() {
        options.caption = match mode {
            FileDialogMode::Open => file_strings.open.as_ref().to_owned(),
            FileDialogMode::Save => file_strings.save_as.as_ref().to_owned(),
        };
    }
    options
}

/// The bevel-drawn Open or Save As dialog.
pub(crate) struct BevelFileDialog<M> {
    form: FormId,
    mode: FileDialogMode,
    fs: Box<dyn FileSystem>,
    cwd: String,
    entries: Vec<FileEntry>,
    filter_index: usize,
    name_filter: Option<String>,
    view: FileView,
    selected: Option<usize>,
    pending: Option<FileDialogResult>,
    options: FileDialogOptions,
    list: Handle<ListView<M>>,
    places: Handle<PlacesBar<M>>,
    look: Handle<ComboBox<M>>,
    look_paths: Vec<String>,
    name: Handle<ComboBox<M>>,
    read_only: Option<Handle<CheckBox<M>>>,
    message: Rc<dyn Fn(FileDialogAction) -> M>,
    result: Rc<dyn Fn(FileDialogResult) -> M>,
}

impl<M: Send + Clone + 'static> BevelFileDialog<M> {
    pub(super) fn show(
        ui: &mut Ui<M>,
        owner: FormId,
        mode: FileDialogMode,
        options: FileDialogOptions,
        fs: Box<dyn FileSystem>,
        message: Rc<dyn Fn(FileDialogAction) -> M>,
        result: impl Fn(FileDialogResult) -> M + 'static,
    ) -> Self {
        let options = prepare_file_options(&ui.strings, mode, options);
        let strings = ui.strings.clone();
        let file_strings = strings.file_dialog.clone();
        let places = fs.places();
        let cwd = options
            .initial_dir
            .as_ref()
            .filter(|dir| fs.is_dir(dir))
            .cloned()
            .or_else(|| {
                places
                    .iter()
                    .find(|place| place.label == "Documents" && fs.is_dir(&place.path))
                    .map(|place| place.path.clone())
            })
            .or_else(|| {
                places
                    .iter()
                    .find(|place| fs.is_dir(&place.path))
                    .map(|place| place.path.clone())
            })
            .unwrap_or_default();

        let outer = Size::new(562, 450);
        let client = resizable_client(ui, outer);
        let (width, height) = (client.width, client.height);
        let themed = ui.theme().is_some_and(|theme| {
            theme.resolve("Window.Frame.Fixed").is_some()
                || theme.resolve("Window.Frame.Resizable").is_some()
        });
        let (
            look_y,
            toolbar_y,
            list_y,
            name_off,
            filter_off,
            places_off,
            places_y,
            places_x,
            places_w,
            list_x,
            field_x,
            field_w,
            button_w,
            button_right,
        ) = if themed {
            (5, 3, 33, 91, 63, 79, 36, 5, 85, 99, 195, 246, 75, 80)
        } else {
            (4, 4, 33, 89, 61, 79, 32, 5, 88, 98, 195, 246, 75, 80)
        };

        let mut form = ui
            .form()
            .caption(options.caption.clone())
            .size(outer.width, outer.height)
            .border(BorderStyle::ResizableDialog)
            .modal(owner)
            .centered()
            .help(true);
        let result = Rc::new(result);
        let cancel_result = result.clone();
        form = form.on_result(move |_| cancel_result(FileDialogResult::Canceled));

        let look_label = if mode == FileDialogMode::Open {
            file_strings.look_in.as_ref()
        } else {
            file_strings.save_in.as_ref()
        };
        form.add(
            Label::new(look_label)
                .bounds(55, 10, 40, 17)
                .anchors(Anchors::LEFT | Anchors::TOP),
        );
        let look = form.add(
            ComboBox::<M>::new()
                .style(ComboStyle::DropDown)
                .drop_down_count(14)
                .bounds(99, look_y, 261, 22)
                .anchors(Anchors::LEFT | Anchors::TOP)
                .on_change({
                    let message = message.clone();
                    move |index| match index {
                        Some(index) => message(FileDialogAction::LookIn(index)),
                        None => message(FileDialogAction::Noop),
                    }
                }),
        );

        let view_menu = Menu::new()
            .item(
                MenuItem::new(file_strings.view_list.as_ref())
                    .radio(true)
                    .checked(options.view == FileView::List)
                    .on_click(message(FileDialogAction::View(FileView::List))),
            )
            .item(
                MenuItem::new(file_strings.view_details.as_ref())
                    .radio(true)
                    .checked(options.view == FileView::Details)
                    .on_click(message(FileDialogAction::View(FileView::Details))),
            );
        let toolbar = ToolBar::<M>::new()
            .align(crate::Align::None)
            .transparent(true)
            .flat(!themed)
            .with_images(icons::toolbar_images())
            .bounds(
                if themed { 367 } else { 371 },
                if themed { toolbar_y } else { toolbar_y - 2 },
                108,
                22,
            )
            .anchors(Anchors::LEFT | Anchors::TOP)
            .button(
                ToolButton::new(file_strings.back.as_ref())
                    .image(0)
                    .hint(file_strings.back.as_ref())
                    .enabled(false),
            )
            .button(
                ToolButton::new(file_strings.up.as_ref())
                    .image(1)
                    .hint(file_strings.up_hint.as_ref())
                    .on_click_with({
                        let message = message.clone();
                        move || message(FileDialogAction::Up)
                    }),
            )
            .button(
                ToolButton::new(file_strings.new_folder.as_ref())
                    .image(2)
                    .hint(file_strings.new_folder_hint.as_ref())
                    .on_click_with({
                        let message = message.clone();
                        move || message(FileDialogAction::NewFolder)
                    }),
            )
            .button(
                ToolButton::drop_down(file_strings.views.as_ref(), view_menu)
                    .image(3)
                    .hint(file_strings.views.as_ref()),
            );
        form.add(toolbar);

        let selected_place = places
            .iter()
            .position(|place| place.path == cwd)
            .unwrap_or(0);
        let places_bar = form.add(
            PlacesBar::<M>::new(places.clone(), selected_place)
                .bounds(places_x, places_y, places_w, (height - places_off).max(40))
                .anchors(Anchors::LEFT | Anchors::TOP | Anchors::BOTTOM)
                .on_select({
                    let message = message.clone();
                    move |index| message(FileDialogAction::Place(index))
                }),
        );

        let name_y = height - name_off;
        let filter_y = height - filter_off;
        let list_bottom_off = if themed { name_off } else { 89 };
        let list_height = (height - list_bottom_off - 9 - list_y).max(60);
        let list = form.add(
            ListView::<M>::new()
                .with_images(icons::list_images())
                .column(Column::new(file_strings.column_name.as_ref()).with_width(160))
                .column(Column::new(file_strings.column_size.as_ref()).with_width(64))
                .column(Column::new(file_strings.column_type.as_ref()).with_width(88))
                .column(Column::new(file_strings.column_modified.as_ref()).with_width(100))
                .show_header(options.view == FileView::Details)
                .row_select(false)
                .bounds(list_x, list_y, (width - list_x - 6).max(150), list_height)
                .anchors(Anchors::ALL)
                .on_change({
                    let message = message.clone();
                    move |row| message(FileDialogAction::Select(row))
                })
                .on_activate({
                    let message = message.clone();
                    move |row| message(FileDialogAction::Activate(row))
                }),
        );

        form.add(
            Label::new(file_strings.file_name.as_ref())
                .bounds(102, name_y + 3, 80, 17)
                .anchors(Anchors::LEFT | Anchors::BOTTOM),
        );
        let name = form.add(
            ComboBox::<M>::new()
                .style(ComboStyle::DropDown)
                .drop_down_count(8)
                .bounds(field_x, name_y, field_w, 22)
                .anchors(Anchors::LEFT | Anchors::RIGHT | Anchors::BOTTOM)
                .on_text({
                    let message = message.clone();
                    move |_| message(FileDialogAction::NameChanged)
                }),
        );
        form.ui()
            .get(name)
            .expect("the File name combo")
            .set_text(options.initial_name.clone());
        form.add(
            Label::new(if mode == FileDialogMode::Open {
                file_strings.files_of_type.as_ref()
            } else {
                file_strings.save_as_type.as_ref()
            })
            .bounds(102, filter_y + 3, 88, 17)
            .anchors(Anchors::LEFT | Anchors::BOTTOM),
        );
        let filters: Vec<String> = options.filters.iter().map(|f| f.label.clone()).collect();
        form.add(
            ComboBox::<M>::new()
                .style(ComboStyle::DropDownList)
                .items(filters)
                .with_selected(options.filter_index)
                .drop_down_count(10)
                .bounds(field_x, filter_y, field_w, 22)
                .anchors(Anchors::LEFT | Anchors::RIGHT | Anchors::BOTTOM)
                .on_change({
                    let message = message.clone();
                    move |index| message(FileDialogAction::FilterChanged(index.unwrap_or(0)))
                }),
        );
        if options.show_encoding {
            let encoding_y = filter_y + if themed { 29 } else { 28 };
            form.add(
                Label::new(file_strings.encoding.as_ref())
                    .bounds(102, encoding_y + 3, 88, 17)
                    .anchors(Anchors::LEFT | Anchors::BOTTOM),
            );
            form.add(
                ComboBox::<M>::new()
                    .style(ComboStyle::DropDownList)
                    .items(file_strings.encodings.clone())
                    .with_selected(0)
                    .drop_down_count(4)
                    .bounds(field_x, encoding_y, field_w, 22)
                    .anchors(Anchors::LEFT | Anchors::RIGHT | Anchors::BOTTOM),
            );
        }

        let read_only = options.allow_read_only.then(|| {
            form.add(
                CheckBox::new(file_strings.read_only.as_ref())
                    .bounds(103, height - 24, 150, 17)
                    .anchors(Anchors::LEFT | Anchors::BOTTOM),
            )
        });

        let button_x = width - button_right;
        form.add(
            Button::new(if mode == FileDialogMode::Open {
                file_strings.open_button.as_ref()
            } else {
                file_strings.save_button.as_ref()
            })
            .default(true)
            .bounds(button_x, name_y, button_w, 22)
            .anchors(Anchors::RIGHT | Anchors::BOTTOM)
            .on_click(message(FileDialogAction::Accept)),
        );
        form.add(
            Button::new(file_strings.cancel.as_ref())
                .cancel(true)
                .modal_result(ModalResult::Cancel)
                .bounds(button_x, filter_y, button_w, 22)
                .anchors(Anchors::RIGHT | Anchors::BOTTOM),
        );
        form.add(
            SizeGrip::new()
                .bounds(width - 16, height - 16, 16, 16)
                .anchors(Anchors::RIGHT | Anchors::BOTTOM),
        );

        let form = form.id();
        let mut dialog = Self {
            form,
            mode,
            fs,
            cwd,
            entries: Vec::new(),
            filter_index: options.filter_index,
            name_filter: None,
            view: options.view,
            selected: None,
            pending: None,
            options,
            list,
            places: places_bar,
            look,
            look_paths: Vec::new(),
            name,
            read_only,
            message,
            result,
        };
        dialog.refresh_look(ui);
        dialog.refresh(ui);
        ui.focus(list);
        dialog
    }

    /// The dialog's form, for example to close it.
    pub fn form(&self) -> FormId {
        self.form
    }

    /// The folder the dialog is showing.
    pub fn directory(&self) -> &str {
        &self.cwd
    }

    /// Applies a user action. The app forwards [`FileDialogAction`] values here; the dialog
    /// updates its widgets, and sends the typed result when the user accepts or cancels.
    pub fn handle(&mut self, action: FileDialogAction, ui: &mut Ui<M>) {
        match action {
            FileDialogAction::Select(Some(row)) => {
                self.selected = Some(row);
                if let Some(entry) = self.entries.get(row)
                    && let Some(name) = ui.get(self.name)
                {
                    name.set_text(entry.name.clone());
                }
            }
            FileDialogAction::Select(None) => self.selected = None,
            FileDialogAction::Activate(row) => {
                if let Some(entry) = self.entries.get(row).cloned() {
                    let path = self.fs.join(&self.cwd, &entry.name);
                    if entry.is_dir {
                        self.navigate(ui, path);
                    } else {
                        let read_only = self.read_only_checked(ui);
                        let result = self.make_result(path, read_only);
                        self.finish(ui, result);
                    }
                }
            }
            FileDialogAction::Up => {
                if let Some(parent) = self.fs.parent(&self.cwd) {
                    self.navigate(ui, parent);
                }
            }
            FileDialogAction::NewFolder => self.new_folder(ui),
            FileDialogAction::View(view) => {
                self.view = view;
                self.refresh(ui);
            }
            FileDialogAction::Place(index) => {
                if let Some(place) = self.fs.places().get(index) {
                    self.navigate(ui, place.path.clone());
                    if let Some(bar) = ui.get(self.places) {
                        bar.set_selected(Some(index));
                    }
                }
            }
            FileDialogAction::LookIn(index) => {
                if let Some(path) = self.look_paths.get(index).cloned() {
                    self.navigate(ui, path);
                }
            }
            FileDialogAction::NameChanged => {}
            FileDialogAction::FilterChanged(index) => {
                if index < self.options.filters.len() {
                    self.filter_index = index;
                    self.name_filter = None;
                    self.refresh(ui);
                }
            }
            FileDialogAction::Accept => self.accept(ui),
            FileDialogAction::Overwrite(yes) => {
                if let Some(result) = self.pending.take()
                    && yes
                {
                    self.finish(ui, result);
                }
            }
            FileDialogAction::Cancel => {
                ui.close(self.form);
                let message = (self.result)(FileDialogResult::Canceled);
                ui.sender().send(message);
            }
            FileDialogAction::Noop => {}
        }
    }

    /// The entries the list is showing, in display order.
    pub fn visible_entries(&self) -> &[FileEntry] {
        &self.entries
    }

    /// The chosen Files of type index.
    pub fn filter_index(&self) -> usize {
        self.filter_index
    }

    /// The current list view style.
    pub fn view(&self) -> FileView {
        self.view
    }

    /// Puts the keyboard focus in the File name box.
    pub fn focus_name(&self, ui: &mut Ui<M>) {
        ui.focus(self.name);
    }

    fn make_result(&self, path: String, read_only: bool) -> FileDialogResult {
        match self.mode {
            FileDialogMode::Open => FileDialogResult::Open {
                path,
                filter: self.filter_index,
                read_only,
            },
            FileDialogMode::Save => FileDialogResult::Save {
                path,
                filter: self.filter_index,
            },
        }
    }

    fn read_only_checked(&self, ui: &mut Ui<M>) -> bool {
        self.read_only
            .and_then(|handle| ui.get(handle))
            .is_some_and(|check| check.is_checked())
    }

    fn finish(&mut self, ui: &mut Ui<M>, result: FileDialogResult) {
        let message = (self.result)(result);
        ui.close(self.form);
        ui.sender().send(message);
    }

    fn navigate(&mut self, ui: &mut Ui<M>, path: String) {
        if !self.fs.is_dir(&path) {
            return;
        }
        self.cwd = path;
        self.selected = None;
        self.name_filter = None;
        if let Some(name) = ui.get(self.name) {
            name.set_text("");
        }
        self.refresh_look(ui);
        self.refresh(ui);
    }

    /// Rebuilds the Look in drop-down as an indented folder tree and shows the current name.
    fn refresh_look(&mut self, ui: &mut Ui<M>) {
        let mut labels = Vec::new();
        let mut paths = Vec::new();
        let mut indents = Vec::new();
        for place in self.fs.places() {
            if !self.fs.is_dir(&place.path) {
                continue;
            }
            labels.push(place.label.clone());
            paths.push(place.path.clone());
            indents.push(0);
            if let Ok(entries) = self.fs.list(&place.path) {
                let mut children: Vec<_> =
                    entries.into_iter().filter(|entry| entry.is_dir).collect();
                children.sort_by_key(|entry| entry.name.to_lowercase());
                for child in children.into_iter().take(40) {
                    labels.push(child.name.clone());
                    paths.push(self.fs.join(&place.path, &child.name));
                    indents.push(10);
                }
            }
        }
        if !paths.iter().any(|path| path == &self.cwd) {
            labels.push(self.fs.display_name(&self.cwd));
            paths.push(self.cwd.clone());
            indents.push(0);
        }
        self.look_paths = paths;
        if let Some(combo) = ui.get(self.look) {
            combo.set_items(labels);
            combo.set_item_indents(indents);
            combo.set_image(Some(icons::folder_icon()));
            combo.set_text(self.fs.display_name(&self.cwd));
        }
    }

    /// Rebuilds the rows from the current folder, filter and view.
    fn refresh(&mut self, ui: &mut Ui<M>) {
        let strings = ui.strings.clone();
        let type_strings = strings.file_dialog.clone();
        let entries = self.fs.list(&self.cwd).unwrap_or_default();
        let typed = self.name_filter.clone();
        let patterns: Vec<String> = if typed.is_some() {
            Vec::new()
        } else {
            self.options
                .filters
                .get(self.filter_index)
                .map(|filter| filter.patterns.clone())
                .unwrap_or_default()
        };
        let mut visible: Vec<FileEntry> = entries
            .into_iter()
            .filter(|entry| self.options.show_hidden || !entry.hidden)
            .filter(|entry| {
                entry.is_dir
                    || match &typed {
                        Some(pattern) => matches_pattern(&entry.name, Some(pattern.as_str())),
                        None => {
                            patterns.is_empty()
                                || patterns
                                    .iter()
                                    .any(|pattern| matches_pattern(&entry.name, Some(pattern)))
                        }
                    }
            })
            .collect();
        visible.sort_by(|a, b| {
            b.is_dir
                .cmp(&a.is_dir)
                .then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
        });
        self.entries = visible;
        let details = self.view == FileView::Details;
        let items: Vec<ListItem> = self
            .entries
            .iter()
            .map(|entry| {
                let mut item = ListItem::new(entry.name.clone())
                    .image(icons::file_image(entry.is_dir, &entry.name));
                if details {
                    item = item
                        .subitem(if entry.is_dir {
                            String::new()
                        } else {
                            format_size(entry.size, &type_strings)
                        })
                        .subitem(entry.type_name_with(&strings))
                        .subitem(entry.modified.clone());
                }
                item
            })
            .collect();
        let count = items.len();
        if let Some(list) = ui.get(self.list) {
            list.set_show_header(details);
            if details {
                let width = list.columns().iter().map(Column::width).sum::<i32>();
                list.set_column_width(0, 160.max(width - 252));
            } else {
                list.set_column_width(0, 400);
                for column in 1..list.columns().len() {
                    list.set_column_width(column, 0);
                }
            }
            list.set_items(items);
            list.set_selected(None);
        }
        self.selected = None;
        if count == 0 {
            // Keep the list scroll position at the top for an empty folder.
            if let Some(list) = ui.get(self.list) {
                list.set_selected(None);
            }
        }
    }

    fn new_folder(&mut self, ui: &mut Ui<M>) {
        let folder_strings = ui.strings.file_dialog.clone();
        let mut name = folder_strings.new_folder.as_ref().to_owned();
        let mut number = 2;
        while self.fs.exists(&self.fs.join(&self.cwd, &name)) {
            name = crate::strings::fill_template(&folder_strings.new_folder_numbered, number);
            number += 1;
        }
        if let Ok(path) = self.fs.create_dir(&self.cwd, &name) {
            self.refresh(ui);
            if let Some(row) = self
                .entries
                .iter()
                .position(|entry| self.fs.join(&self.cwd, &entry.name) == path)
            {
                self.selected = Some(row);
                if let Some(list) = ui.get(self.list) {
                    list.set_selected(Some(row));
                }
                if let Some(combo) = ui.get(self.name) {
                    combo.set_text(name);
                }
            }
        }
    }

    fn accept(&mut self, ui: &mut Ui<M>) {
        let file_strings = ui.strings.file_dialog.clone();
        let typed = ui
            .get(self.name)
            .map(|combo| ComboBox::text(combo).trim().to_owned())
            .unwrap_or_default();
        if typed.is_empty() {
            return;
        }
        if typed.contains('*') || typed.contains('?') {
            self.name_filter = Some(typed);
            self.refresh(ui);
            return;
        }
        let mut path = if self.fs.is_absolute(&typed) {
            typed.clone()
        } else {
            self.fs.join(&self.cwd, &typed)
        };
        if self.fs.is_dir(&path) {
            self.navigate(ui, path);
            return;
        }
        if self.mode == FileDialogMode::Save && self.fs.is_absolute(&typed) {
            // Saving into another folder: show it, so the list and filters match.
            if let Some(parent) = self.fs.parent(&path)
                && self.fs.is_dir(&parent)
            {
                self.cwd = parent;
                self.refresh_look(ui);
                self.refresh(ui);
            }
        }
        if self.mode == FileDialogMode::Save {
            path = self.with_extension(path);
            if self.fs.exists(&path) {
                let name = self.fs.display_name(&path);
                let text = crate::strings::fill_template(&file_strings.replace_prompt, &name);
                let message = self.message.clone();
                self.pending = Some(self.make_result(path, false));
                ui.message_dialog(
                    self.form,
                    &text,
                    file_strings.confirm_save_as.as_ref(),
                    MessageIcon::Warning,
                    MessageButtons::YesNo,
                    move |result| message(FileDialogAction::Overwrite(result == ModalResult::Yes)),
                );
                return;
            }
        } else if !self.fs.exists(&path) {
            let message = self.message.clone();
            ui.message_dialog(
                self.form,
                file_strings.file_not_found.as_ref(),
                file_strings.open.as_ref(),
                MessageIcon::Error,
                MessageButtons::Ok,
                move |_| message(FileDialogAction::Noop),
            );
            return;
        }
        let read_only = self.read_only_checked(ui);
        let result = self.make_result(path, read_only);
        self.finish(ui, result);
    }

    fn with_extension(&self, path: String) -> String {
        let name = self.fs.display_name(&path);
        if name.contains('.') {
            return path;
        }
        let Some(extension) = self
            .options
            .filters
            .get(self.filter_index)
            .and_then(FileFilter::extension)
        else {
            return path;
        };
        format!("{path}.{extension}")
    }
}

/// A live Open or Save As dialog.
///
/// With the `native-dialogs` feature this uses the system's own picker when one is available
/// and falls back to bevel's drawn dialog on the web, in tests and when no system picker is
/// running. The options and result types are the same either way.
pub struct FileDialog<M> {
    inner: FileDialogInner<M>,
}

enum FileDialogInner<M> {
    Bevel(Box<BevelFileDialog<M>>),
    #[cfg(all(feature = "native-dialogs", not(target_arch = "wasm32")))]
    Native(crate::commdlg::native::NativeFileDialog<M>),
}

impl<M: Send + Clone + 'static> FileDialog<M> {
    /// Shows an Open dialog over `owner`. `message` maps the dialog's user actions to the
    /// app's messages; `result` produces the typed result message when the dialog ends.
    pub fn open(
        ui: &mut Ui<M>,
        owner: FormId,
        options: FileDialogOptions,
        fs: Box<dyn FileSystem>,
        message: impl Fn(FileDialogAction) -> M + 'static,
        result: impl Fn(FileDialogResult) -> M + 'static,
    ) -> Self {
        Self::show_dialog(
            ui,
            owner,
            FileDialogMode::Open,
            options,
            fs,
            message,
            result,
        )
    }

    /// Shows a Save As dialog over `owner`.
    pub fn save(
        ui: &mut Ui<M>,
        owner: FormId,
        options: FileDialogOptions,
        fs: Box<dyn FileSystem>,
        message: impl Fn(FileDialogAction) -> M + 'static,
        result: impl Fn(FileDialogResult) -> M + 'static,
    ) -> Self {
        Self::show_dialog(
            ui,
            owner,
            FileDialogMode::Save,
            options,
            fs,
            message,
            result,
        )
    }

    fn show_dialog(
        ui: &mut Ui<M>,
        owner: FormId,
        mode: FileDialogMode,
        options: FileDialogOptions,
        fs: Box<dyn FileSystem>,
        message: impl Fn(FileDialogAction) -> M + 'static,
        result: impl Fn(FileDialogResult) -> M + 'static,
    ) -> Self {
        let message: Rc<dyn Fn(FileDialogAction) -> M> = Rc::new(message);
        #[cfg(all(feature = "native-dialogs", not(target_arch = "wasm32")))]
        if ui.native_picker_available(owner) {
            let options = prepare_file_options(&ui.strings, mode, options);
            let result: Rc<dyn Fn(FileDialogResult) -> M> = Rc::new(result);
            let factory_options = options.clone();
            let factory_result = result.clone();
            let fallback_message = message.clone();
            let fallback = Box::new(move |ui: &mut Ui<M>| {
                BevelFileDialog::show(
                    ui,
                    owner,
                    mode,
                    factory_options,
                    fs,
                    fallback_message,
                    move |result_value| factory_result(result_value),
                )
            });
            let native = ui
                .start_native_file_picker(owner, mode, options, result, fallback, message.clone())
                .expect("the native picker was available");
            return Self {
                inner: FileDialogInner::Native(native),
            };
        }
        let bevel = BevelFileDialog::show(ui, owner, mode, options, fs, message, result);
        Self {
            inner: FileDialogInner::Bevel(Box::new(bevel)),
        }
    }

    /// The dialog's form, when bevel owns the dialog. `None` for a system picker.
    pub fn form(&self) -> Option<FormId> {
        match &self.inner {
            FileDialogInner::Bevel(dialog) => Some(dialog.form()),
            #[cfg(all(feature = "native-dialogs", not(target_arch = "wasm32")))]
            FileDialogInner::Native(dialog) => dialog
                .state
                .borrow()
                .fallback
                .as_ref()
                .map(BevelFileDialog::form),
        }
    }

    /// Whether this is a system picker rather than bevel's own dialog.
    pub fn is_native(&self) -> bool {
        match &self.inner {
            FileDialogInner::Bevel(_) => false,
            #[cfg(all(feature = "native-dialogs", not(target_arch = "wasm32")))]
            FileDialogInner::Native(dialog) => dialog.state.borrow().fallback.is_none(),
        }
    }

    /// The folder the dialog is showing (the starting folder for a system picker).
    pub fn directory(&self) -> &str {
        match &self.inner {
            FileDialogInner::Bevel(dialog) => dialog.directory(),
            #[cfg(all(feature = "native-dialogs", not(target_arch = "wasm32")))]
            FileDialogInner::Native(dialog) => &dialog.directory,
        }
    }

    /// Applies a user action. The app forwards [`FileDialogAction`] values here; the dialog
    /// updates its widgets, and sends the typed result when the user accepts or cancels.
    pub fn handle(&mut self, action: FileDialogAction, ui: &mut Ui<M>) {
        match &mut self.inner {
            FileDialogInner::Bevel(dialog) => dialog.handle(action, ui),
            #[cfg(all(feature = "native-dialogs", not(target_arch = "wasm32")))]
            FileDialogInner::Native(dialog) => {
                if dialog.state.borrow().fallback.is_some() {
                    if let Some(fallback) = dialog.state.borrow_mut().fallback.as_mut() {
                        fallback.handle(action, ui);
                    }
                    let update = dialog.state.borrow().fallback.as_ref().map(|fallback| {
                        (
                            fallback.directory().to_owned(),
                            fallback.filter_index(),
                            fallback.view(),
                        )
                    });
                    if let Some((directory, filter_index, view)) = update {
                        dialog.directory = directory;
                        dialog.filter_index = filter_index;
                        dialog.view = view;
                    }
                } else if let FileDialogAction::Overwrite(yes) = action {
                    ui.resolve_native_overwrite(&dialog.state, yes);
                }
            }
        }
    }

    /// The entries the list is showing, in display order.
    pub fn visible_entries(&self) -> &[FileEntry] {
        match &self.inner {
            FileDialogInner::Bevel(dialog) => dialog.visible_entries(),
            #[cfg(all(feature = "native-dialogs", not(target_arch = "wasm32")))]
            FileDialogInner::Native(_) => &[],
        }
    }

    /// The chosen Files of type index.
    pub fn filter_index(&self) -> usize {
        match &self.inner {
            FileDialogInner::Bevel(dialog) => dialog.filter_index(),
            #[cfg(all(feature = "native-dialogs", not(target_arch = "wasm32")))]
            FileDialogInner::Native(dialog) => dialog.filter_index,
        }
    }

    /// The current list view style.
    pub fn view(&self) -> FileView {
        match &self.inner {
            FileDialogInner::Bevel(dialog) => dialog.view(),
            #[cfg(all(feature = "native-dialogs", not(target_arch = "wasm32")))]
            FileDialogInner::Native(dialog) => dialog.view,
        }
    }

    /// Puts the keyboard focus in the File name box.
    pub fn focus_name(&self, ui: &mut Ui<M>) {
        match &self.inner {
            FileDialogInner::Bevel(dialog) => dialog.focus_name(ui),
            #[cfg(all(feature = "native-dialogs", not(target_arch = "wasm32")))]
            FileDialogInner::Native(dialog) => {
                if let Some(fallback) = dialog.state.borrow().fallback.as_ref() {
                    fallback.focus_name(ui);
                }
            }
        }
    }
}

fn matches_pattern(name: &str, pattern: Option<&str>) -> bool {
    let Some(pattern) = pattern else {
        return true;
    };
    if pattern == "*.*" || pattern == "*" {
        return true;
    }
    let (name, pattern) = (name.to_lowercase(), pattern.to_lowercase());
    let pattern = pattern.strip_prefix('*').unwrap_or(&pattern);
    let pattern = pattern.strip_prefix('.').unwrap_or(pattern);
    name.rsplit_once('.')
        .map(|(_, extension)| extension == pattern)
        .unwrap_or(false)
}

pub(crate) fn format_size(size: u64, strings: &crate::strings::FileDialogStrings) -> String {
    if size >= 1_048_576 {
        crate::strings::fill_template(&strings.size_mb, size.div_ceil(1_048_576))
    } else if size >= 1_024 {
        crate::strings::fill_template(&strings.size_kb, size.div_ceil(1_024))
    } else {
        crate::strings::fill_template(&strings.size_bytes, size)
    }
}

/// The client size of a resizable dialog at `outer` in the active theme.
pub(crate) fn resizable_client<M: Send + 'static>(ui: &Ui<M>, outer: Size) -> Size {
    let themed = ui.theme().is_some_and(|theme| {
        theme.resolve("Window.Frame.Fixed").is_some()
            || theme.resolve("Window.Frame.Resizable").is_some()
    });
    let sizes = if themed {
        FrameSizes::themed(&ui.metrics())
    } else {
        FrameSizes::classic(&ui.scheme.metrics)
    };
    FrameLayout::new(
        Rect::from_origin_size(Point::default(), outer),
        WindowState::Normal,
        &sizes,
        BorderStyle::ResizableDialog,
    )
    .client
    .size()
}

/// The dialog's bottom-right sizing grip. The frame machinery marks the window resizable and
/// this widget paints the three diagonal ridges in the corner.
pub struct SizeGrip {
    base: Base,
}

#[allow(dead_code)]
impl SizeGrip {
    pub(crate) fn new() -> Self {
        Self {
            base: Base::with_size(16, 16),
        }
    }

    common_widget_methods!();
}

impl<M: 'static> WidgetImpl<M> for SizeGrip {
    fn base(&self) -> &Base {
        &self.base
    }

    fn base_mut(&mut self) -> &mut Base {
        &mut self.base
    }

    fn accessible(&self) -> Accessible {
        Accessible {
            role: Role::Panel,
            name: "Size grip".to_owned(),
            value: None,
            checked: None,
            description: None,
        }
    }

    fn size_grip(&self) -> bool {
        true
    }

    fn paint(&self, cx: &mut PaintCx<'_>) {
        let rect = cx.rect;
        let highlight = cx.scheme.button_highlight;
        let shadow = cx.scheme.button_shadow;
        for offset in [4, 7, 10] {
            for step in 0..3 {
                let x = rect.right() - offset + step;
                let y = rect.bottom() - 4 - step;
                cx.list().fill_rect(Rect::new(x, y, 1, 1), shadow);
                cx.list().fill_rect(Rect::new(x - 1, y, 1, 1), highlight);
            }
        }
    }
}

impl<M: 'static> Widget<M> for SizeGrip {}

/// The vertical places bar. It is a small custom widget because Win32's places area is a
/// list of large icon-and-label rows, not a ListView, ListBox or toolbar.
pub struct PlacesBar<M> {
    base: Base,
    places: Vec<Place>,
    selected: Option<usize>,
    hover: Option<usize>,
    on_select: Option<Box<dyn Fn(usize) -> M>>,
}

impl<M> std::fmt::Debug for PlacesBar<M> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("PlacesBar")
            .field("places", &self.places.len())
            .field("selected", &self.selected)
            .finish_non_exhaustive()
    }
}

impl<M> PlacesBar<M> {
    /// A places bar with `places`, starting on `selected`.
    pub fn new(places: Vec<Place>, selected: usize) -> Self {
        Self {
            base: Base::with_size(92, 300),
            places,
            selected: Some(selected),
            hover: None,
            on_select: None,
        }
    }

    common_widget_methods!();

    /// Sends `message(index)` when the user chooses a place.
    pub fn on_select(mut self, message: impl Fn(usize) -> M + 'static) -> Self {
        self.on_select = Some(Box::new(message));
        self
    }

    /// Replaces the places the bar shows.
    pub fn set_places(&mut self, places: Vec<Place>) {
        self.places = places;
    }

    /// Highlights the place at `selected`, or none.
    pub fn set_selected(&mut self, selected: Option<usize>) {
        self.selected = selected;
    }

    fn row(&self, index: usize, rect: Rect) -> Rect {
        // The measured XP places toolbar uses fixed 71 px buttons with the fifth row
        // clipped by the bar: the labels sit 71 px apart (105, 176, 247, 318, 389 on the
        // 450 px dialog), not an even division of the column.
        let top = 4.min(rect.height / 4);
        const ROW: i32 = 71;
        Rect::new(rect.x, rect.y + top + index as i32 * ROW, rect.width, ROW)
    }

    fn index_at(&self, point: Point, rect: Rect) -> Option<usize> {
        (0..self.places.len()).find(|index| self.row(*index, rect).contains(point))
    }
}

impl<M: 'static> WidgetImpl<M> for PlacesBar<M> {
    fn base(&self) -> &Base {
        &self.base
    }

    fn base_mut(&mut self) -> &mut Base {
        &mut self.base
    }

    fn accessible(&self) -> Accessible {
        Accessible {
            role: Role::List,
            name: "Places".to_owned(),
            value: self
                .selected
                .and_then(|index| self.places.get(index))
                .map(|place| place.label.clone()),
            checked: None,
            description: None,
        }
    }

    fn paint(&self, cx: &mut PaintCx<'_>) {
        let rect = cx.rect;
        let themed = cx.theme().is_some_and(|theme| {
            theme.resolve("Window.Frame.Fixed").is_some()
                || theme.resolve("Window.Frame.Resizable").is_some()
        });
        let background = if themed {
            cx.role_color("places_background")
                .unwrap_or(cx.scheme.button_face)
        } else {
            cx.scheme.button_shadow
        };
        let border = if themed {
            cx.role_color("places_border")
                .unwrap_or(cx.scheme.button_shadow)
        } else {
            cx.scheme.button_dark_shadow
        };
        cx.list().fill_rect(rect, background);
        cx.frame_rect(rect, border);
        cx.list()
            .fill_rect(Rect::new(rect.right() - 1, rect.y, 1, rect.height), border);
        let images = icons::place_images();
        let style = cx.ui_style();
        for (index, place) in self.places.iter().enumerate() {
            let row = self.row(index, rect);
            let selected = self.selected == Some(index);
            let hovered = self.hover == Some(index);
            if selected {
                let fill = if themed {
                    cx.scheme.window
                } else {
                    cx.scheme.button_shadow
                };
                // The measured selection is one pixel wider on each side than the row and
                // starts four rows above it, so its icon and label sit inside the box.
                let panel = Rect::new(row.x + 2, row.y - 4, row.width, 69);
                cx.list().fill_rect(panel.inset(2), fill);
                cx.frame_rect(
                    panel.inset(1),
                    if themed {
                        cx.role_color("places_selected_border")
                            .unwrap_or(cx.scheme.highlight)
                    } else {
                        cx.scheme.button_highlight
                    },
                );
            } else if hovered {
                let fill = if themed {
                    cx.role_color("places_hover").unwrap_or(cx.scheme.window)
                } else {
                    cx.scheme.button_highlight
                };
                cx.list().fill_rect(row.inset(2), fill);
            }
            if let Some(image) = images.get(index.min(images.len() - 1)) {
                let x = row.x + (row.width - image.width() as i32) / 2;
                cx.image(
                    Rect::new(x, row.y + 1, image.width() as i32, image.height() as i32),
                    image,
                );
            }
            let lines = wrap_label(&place.label, 13);
            let mut y = row.y + 34;
            for line in lines.iter().take(2) {
                let size = cx.measure(line, style);
                cx.text(
                    Point::new(row.x + (row.width - size.width) / 2, y),
                    line,
                    if themed {
                        cx.scheme.window_text
                    } else {
                        cx.scheme.highlight_text
                    },
                    style,
                    None,
                );
                y += size.height;
            }
        }
    }

    fn pointer(&mut self, event: PointerEvent, cx: &mut crate::widget::EventCx<'_, M>) {
        let rect = self.base.bounds;
        match event.kind {
            PointerKind::Move | PointerKind::Enter => {
                let hover = self.index_at(event.position, rect);
                if hover != self.hover {
                    self.hover = hover;
                    cx.request_redraw();
                }
            }
            PointerKind::Leave => {
                if self.hover.take().is_some() {
                    cx.request_redraw();
                }
            }
            PointerKind::Down => {
                if let Some(index) = self.index_at(event.position, rect) {
                    self.selected = Some(index);
                    if let Some(handler) = &self.on_select {
                        let message = handler(index);
                        cx.emit(message);
                    }
                    cx.request_redraw();
                }
            }
            PointerKind::Up => {}
        }
    }
}

impl<M: 'static> Widget<M> for PlacesBar<M> {}

fn wrap_label(text: &str, width: usize) -> Vec<String> {
    let mut lines = Vec::new();
    let mut current = String::new();
    for word in text.split_whitespace() {
        if !current.is_empty() && current.len() + 1 + word.len() > width {
            lines.push(current);
            current = String::new();
        }
        if !current.is_empty() {
            current.push(' ');
        }
        current.push_str(word);
    }
    if !current.is_empty() {
        lines.push(current);
    }
    lines
}
