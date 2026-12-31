//! The Browse for Folder dialog: a folder-selecting common dialog in the style of the
//! Open/Save dialog. It reuses the same [`FileSystem`] abstraction, places bar, folder-tree
//! Look in combo and report list, but lists folders only.
//!
//! Like [`FileDialog`](super::FileDialog), it is a live modal controller over its form. The
//! app keeps the returned [`FolderDialog`], forwards [`FolderDialogAction`] messages to
//! [`FolderDialog::handle`], and receives a typed [`FolderDialogResult`]. It works on native
//! windows, virtual windows and the browser with any [`FileSystem`] provider;
//! [`StdFileSystem`](super::StdFileSystem) is desktop-only exactly as with the file dialog,
//! while browser apps supply a virtual provider such as [`MemoryFileSystem`](super::MemoryFileSystem).

use std::rc::Rc;

use crate::{
    Anchors, Handle,
    app::{FormId, Ui},
    dialog::ModalResult,
    frame::BorderStyle,
    geometry::Size,
    menu::{Menu, MenuItem},
    widgets::{
        Button, Column, ComboBox, ComboStyle, Label, ListItem, ListView, ToolBar, ToolButton,
    },
};

use super::{
    FileView, PlacesBar,
    file::{SizeGrip, resizable_client},
    fs::{FileEntry, FileSystem},
    icons,
};

/// What a Browse for Folder dialog opens with.
#[derive(Debug, Clone)]
#[non_exhaustive]
pub struct FolderDialogOptions {
    /// The dialog's caption.
    pub caption: String,
    /// The folder it opens in.
    pub initial_dir: Option<String>,
    /// How the folder list starts: a list or details.
    pub view: FileView,
    /// Whether hidden folders show at first.
    pub show_hidden: bool,
}

impl Default for FolderDialogOptions {
    fn default() -> Self {
        Self {
            caption: String::new(),
            initial_dir: None,
            view: FileView::List,
            show_hidden: false,
        }
    }
}

impl FolderDialogOptions {
    /// The default options: the current folder, a list view and hidden folders hidden.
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

    /// Sets how the folder list starts: a list or details.
    pub fn view(mut self, view: FileView) -> Self {
        self.view = view;
        self
    }

    /// Chooses whether hidden folders show at first.
    pub fn show_hidden(mut self, show: bool) -> Self {
        self.show_hidden = show;
        self
    }
}

/// What a folder dialog asks its app to do after a user action.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum FolderDialogAction {
    /// The selected folder row changed (or was cleared).
    Select(Option<usize>),
    /// A folder row was double-clicked: go into it.
    Activate(usize),
    /// Up one folder.
    Up,
    /// The New Folder command.
    NewFolder,
    /// A different list view.
    View(FileView),
    /// A places-bar shortcut was chosen.
    Place(usize),
    /// An entry of the Look in drop-down was chosen.
    LookIn(usize),
    /// OK was pressed.
    Accept,
    /// Cancel, Esc or the close button.
    Cancel,
    /// The dialog did not need the app to do anything.
    Noop,
}

/// How a folder dialog ended; the typed result message the app receives.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum FolderDialogResult {
    /// The user chose a folder.
    Folder {
        /// The chosen folder path.
        path: String,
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

/// The bevel-drawn Browse for Folder dialog.
pub(crate) struct BevelFolderDialog<M> {
    form: FormId,
    fs: Box<dyn FileSystem>,
    cwd: String,
    entries: Vec<FileEntry>,
    view: FileView,
    selected: Option<usize>,
    options: FolderDialogOptions,
    list: Handle<ListView<M>>,
    places: Handle<PlacesBar<M>>,
    look: Handle<ComboBox<M>>,
    look_paths: Vec<String>,
    result: Rc<dyn Fn(FolderDialogResult) -> M>,
}

impl<M: Send + Clone + 'static> BevelFolderDialog<M> {
    /// Shows a folder picker over `owner`. `message` maps the dialog's user actions to the
    /// app's messages; `result` produces the typed result message when the dialog ends.
    pub fn browse(
        ui: &mut Ui<M>,
        owner: FormId,
        mut options: FolderDialogOptions,
        fs: Box<dyn FileSystem>,
        message: Rc<dyn Fn(FolderDialogAction) -> M>,
        result: impl Fn(FolderDialogResult) -> M + 'static,
    ) -> Self {
        let file_strings = ui.strings.file_dialog.clone();
        let ok_caption = ui.strings.buttons.ok.as_ref().to_owned();
        if options.caption.is_empty() {
            options.caption = file_strings.browse_folder.as_ref().to_owned();
        }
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

        // The same outer height as the Open/Save dialog so all five places-bar shortcuts fit.
        let outer = Size::new(500, 450);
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
            bottom_off,
            places_off,
            places_y,
            places_x,
            places_w,
            list_x,
            button_w,
            button_right,
        ) = if themed {
            (5, 3, 33, 91, 79, 36, 5, 85, 99, 75, 80)
        } else {
            (4, 4, 33, 89, 79, 32, 5, 88, 98, 75, 80)
        };
        let toolbar_x = (width - 195).max(list_x + 120);
        let look_w = (toolbar_x - 6 - 99).max(120);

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
        form = form.on_result(move |_| cancel_result(FolderDialogResult::Canceled));

        form.add(
            Label::new(file_strings.look_in.as_ref())
                .bounds(55, 10, 40, 17)
                .anchors(Anchors::LEFT | Anchors::TOP),
        );
        let look = form.add(
            ComboBox::<M>::new()
                .style(ComboStyle::DropDown)
                .drop_down_count(14)
                .bounds(99, look_y, look_w, 22)
                .anchors(Anchors::LEFT | Anchors::RIGHT | Anchors::TOP)
                .on_change({
                    let message = message.clone();
                    move |index| match index {
                        Some(index) => message(FolderDialogAction::LookIn(index)),
                        None => message(FolderDialogAction::Noop),
                    }
                }),
        );

        let view_menu = Menu::new()
            .item(
                MenuItem::new(file_strings.view_list.as_ref())
                    .radio(true)
                    .checked(options.view == FileView::List)
                    .on_click(message(FolderDialogAction::View(FileView::List))),
            )
            .item(
                MenuItem::new(file_strings.view_details.as_ref())
                    .radio(true)
                    .checked(options.view == FileView::Details)
                    .on_click(message(FolderDialogAction::View(FileView::Details))),
            );
        let toolbar = ToolBar::<M>::new()
            .align(crate::Align::None)
            .transparent(true)
            .flat(!themed)
            .with_images(icons::toolbar_images())
            .bounds(
                toolbar_x,
                if themed { toolbar_y } else { toolbar_y - 2 },
                108,
                22,
            )
            .anchors(Anchors::RIGHT | Anchors::TOP)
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
                        move || message(FolderDialogAction::Up)
                    }),
            )
            .button(
                ToolButton::new(file_strings.new_folder.as_ref())
                    .image(2)
                    .hint(file_strings.new_folder_hint.as_ref())
                    .on_click_with({
                        let message = message.clone();
                        move || message(FolderDialogAction::NewFolder)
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
                    move |index| message(FolderDialogAction::Place(index))
                }),
        );

        let list_height = (height - bottom_off - 9 - list_y).max(60);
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
                    move |row| message(FolderDialogAction::Select(row))
                })
                .on_activate({
                    let message = message.clone();
                    move |row| message(FolderDialogAction::Activate(row))
                }),
        );

        let ok_y = height - bottom_off;
        let cancel_y = height - 63;
        let button_x = width - button_right;
        form.add(
            Button::new(ok_caption)
                .default(true)
                .bounds(button_x, ok_y, button_w, 22)
                .anchors(Anchors::RIGHT | Anchors::BOTTOM)
                .on_click(message(FolderDialogAction::Accept)),
        );
        form.add(
            Button::new(file_strings.cancel.as_ref())
                .cancel(true)
                .modal_result(ModalResult::Cancel)
                .bounds(button_x, cancel_y, button_w, 22)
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
            fs,
            cwd,
            entries: Vec::new(),
            view: options.view,
            selected: None,
            options,
            list,
            places: places_bar,
            look,
            look_paths: Vec::new(),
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

    /// The folder entries the list is showing, in display order.
    pub fn visible_entries(&self) -> &[FileEntry] {
        &self.entries
    }

    /// The current list view style.
    pub fn view(&self) -> FileView {
        self.view
    }

    /// Puts the keyboard focus in the folder list.
    pub fn focus_list(&self, ui: &mut Ui<M>) {
        ui.focus(self.list);
    }

    /// Applies a user action. The app forwards [`FolderDialogAction`] values here; the
    /// dialog updates its widgets and sends the typed result when the user accepts or
    /// cancels.
    pub fn handle(&mut self, action: FolderDialogAction, ui: &mut Ui<M>) {
        match action {
            FolderDialogAction::Select(Some(row)) => {
                self.selected = (row < self.entries.len()).then_some(row);
            }
            FolderDialogAction::Select(None) => self.selected = None,
            FolderDialogAction::Activate(row) => {
                if let Some(entry) = self.entries.get(row).cloned()
                    && entry.is_dir
                {
                    self.navigate(ui, self.fs.join(&self.cwd, &entry.name));
                }
            }
            FolderDialogAction::Up => {
                if let Some(parent) = self.fs.parent(&self.cwd) {
                    self.navigate(ui, parent);
                }
            }
            FolderDialogAction::NewFolder => self.new_folder(ui),
            FolderDialogAction::View(view) => {
                self.view = view;
                self.refresh(ui);
            }
            FolderDialogAction::Place(index) => {
                if let Some(place) = self.fs.places().get(index) {
                    self.navigate(ui, place.path.clone());
                    if let Some(bar) = ui.get(self.places) {
                        bar.set_selected(Some(index));
                    }
                }
            }
            FolderDialogAction::LookIn(index) => {
                if let Some(path) = self.look_paths.get(index).cloned() {
                    self.navigate(ui, path);
                }
            }
            FolderDialogAction::Accept => self.accept(ui),
            FolderDialogAction::Cancel => {
                ui.close(self.form);
                let message = (self.result)(FolderDialogResult::Canceled);
                ui.sender().send(message);
            }
            FolderDialogAction::Noop => {}
        }
    }

    fn finish(&mut self, ui: &mut Ui<M>, path: String) {
        let message = (self.result)(FolderDialogResult::Folder { path });
        ui.close(self.form);
        ui.sender().send(message);
    }

    fn accept(&mut self, ui: &mut Ui<M>) {
        let path = self
            .selected
            .and_then(|row| self.entries.get(row))
            .filter(|entry| entry.is_dir)
            .map(|entry| self.fs.join(&self.cwd, &entry.name))
            .unwrap_or_else(|| self.cwd.clone());
        self.finish(ui, path);
    }

    fn navigate(&mut self, ui: &mut Ui<M>, path: String) {
        if !self.fs.is_dir(&path) {
            return;
        }
        self.cwd = path;
        self.selected = None;
        self.refresh_look(ui);
        self.refresh(ui);
    }

    /// Rebuilds the Look in drop-down as an indented folder tree.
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

    /// Rebuilds the rows from the current folder (folders only) and view.
    fn refresh(&mut self, ui: &mut Ui<M>) {
        let strings = ui.strings.clone();
        let mut visible: Vec<FileEntry> = self
            .fs
            .list(&self.cwd)
            .unwrap_or_default()
            .into_iter()
            .filter(|entry| entry.is_dir)
            .filter(|entry| self.options.show_hidden || !entry.hidden)
            .collect();
        visible.sort_by_key(|a| a.name.to_lowercase());
        self.entries = visible;
        let details = self.view == FileView::Details;
        let items: Vec<ListItem> = self
            .entries
            .iter()
            .map(|entry| {
                let mut item =
                    ListItem::new(entry.name.clone()).image(icons::file_image(true, &entry.name));
                if details {
                    item = item
                        .subitem(String::new())
                        .subitem(entry.type_name_with(&strings))
                        .subitem(entry.modified.clone());
                }
                item
            })
            .collect();
        if let Some(list) = ui.get(self.list) {
            list.set_show_header(details);
            if details {
                let width = list.columns().iter().map(Column::width).sum::<i32>();
                list.set_column_width(0, 160.max(width - 252));
            } else {
                list.set_column_width(0, 300);
                for column in 1..list.columns().len() {
                    list.set_column_width(column, 0);
                }
            }
            list.set_items(items);
            list.set_selected(None);
        }
        self.selected = None;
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
            }
        }
    }
}

/// A live Browse for Folder dialog.
///
/// With the `native-dialogs` feature this uses the system's own folder picker when one is
/// available and falls back to bevel's drawn dialog on the web, in tests and when no system
/// picker is running. The options and result types are the same either way.
pub struct FolderDialog<M> {
    inner: FolderDialogInner<M>,
}

enum FolderDialogInner<M> {
    Bevel(Box<BevelFolderDialog<M>>),
    #[cfg(all(feature = "native-dialogs", not(target_arch = "wasm32")))]
    Native(crate::commdlg::native::NativeFolderDialog<M>),
}

impl<M: Send + Clone + 'static> FolderDialog<M> {
    /// Shows a folder picker over `owner`. `message` maps the dialog's user actions to the
    /// app's messages; `result` produces the typed result message when the dialog ends.
    pub fn browse(
        ui: &mut Ui<M>,
        owner: FormId,
        options: FolderDialogOptions,
        fs: Box<dyn FileSystem>,
        message: impl Fn(FolderDialogAction) -> M + 'static,
        result: impl Fn(FolderDialogResult) -> M + 'static,
    ) -> Self {
        let message: Rc<dyn Fn(FolderDialogAction) -> M> = Rc::new(message);
        #[cfg(all(feature = "native-dialogs", not(target_arch = "wasm32")))]
        if ui.native_picker_available(owner) {
            let mut options = options;
            if options.caption.is_empty() {
                options.caption = ui.strings.file_dialog.browse_folder.as_ref().to_owned();
            }
            let result: Rc<dyn Fn(FolderDialogResult) -> M> = Rc::new(result);
            let factory_options = options.clone();
            let factory_result = result.clone();
            let fallback_message = message.clone();
            let fallback = Box::new(move |ui: &mut Ui<M>| {
                BevelFolderDialog::browse(
                    ui,
                    owner,
                    factory_options,
                    fs,
                    fallback_message,
                    move |result_value| factory_result(result_value),
                )
            });
            let native = ui
                .start_native_folder_picker(owner, options, result, fallback, message.clone())
                .expect("the native picker was available");
            return Self {
                inner: FolderDialogInner::Native(native),
            };
        }
        let bevel = BevelFolderDialog::browse(ui, owner, options, fs, message, result);
        Self {
            inner: FolderDialogInner::Bevel(Box::new(bevel)),
        }
    }

    /// The dialog's form, when bevel owns the dialog. `None` for a system picker.
    pub fn form(&self) -> Option<FormId> {
        match &self.inner {
            FolderDialogInner::Bevel(dialog) => Some(dialog.form()),
            #[cfg(all(feature = "native-dialogs", not(target_arch = "wasm32")))]
            FolderDialogInner::Native(dialog) => dialog
                .state
                .borrow()
                .fallback
                .as_ref()
                .map(BevelFolderDialog::form),
        }
    }

    /// Whether this is a system picker rather than bevel's own dialog.
    pub fn is_native(&self) -> bool {
        match &self.inner {
            FolderDialogInner::Bevel(_) => false,
            #[cfg(all(feature = "native-dialogs", not(target_arch = "wasm32")))]
            FolderDialogInner::Native(dialog) => dialog.state.borrow().fallback.is_none(),
        }
    }

    /// The folder the dialog is showing (the starting folder for a system picker).
    pub fn directory(&self) -> &str {
        match &self.inner {
            FolderDialogInner::Bevel(dialog) => dialog.directory(),
            #[cfg(all(feature = "native-dialogs", not(target_arch = "wasm32")))]
            FolderDialogInner::Native(dialog) => &dialog.directory,
        }
    }

    /// The folder entries the list is showing, in display order.
    pub fn visible_entries(&self) -> &[FileEntry] {
        match &self.inner {
            FolderDialogInner::Bevel(dialog) => dialog.visible_entries(),
            #[cfg(all(feature = "native-dialogs", not(target_arch = "wasm32")))]
            FolderDialogInner::Native(_) => &[],
        }
    }

    /// The current list view style.
    pub fn view(&self) -> FileView {
        match &self.inner {
            FolderDialogInner::Bevel(dialog) => dialog.view(),
            #[cfg(all(feature = "native-dialogs", not(target_arch = "wasm32")))]
            FolderDialogInner::Native(dialog) => dialog.view,
        }
    }

    /// Puts the keyboard focus in the folder list.
    pub fn focus_list(&self, ui: &mut Ui<M>) {
        match &self.inner {
            FolderDialogInner::Bevel(dialog) => dialog.focus_list(ui),
            #[cfg(all(feature = "native-dialogs", not(target_arch = "wasm32")))]
            FolderDialogInner::Native(dialog) => {
                if let Some(fallback) = dialog.state.borrow().fallback.as_ref() {
                    fallback.focus_list(ui);
                }
            }
        }
    }

    /// Applies a user action. The app forwards [`FolderDialogAction`] values here; the dialog
    /// updates its widgets and sends the typed result when the user accepts or cancels.
    pub fn handle(&mut self, action: FolderDialogAction, ui: &mut Ui<M>) {
        match &mut self.inner {
            FolderDialogInner::Bevel(dialog) => dialog.handle(action, ui),
            #[cfg(all(feature = "native-dialogs", not(target_arch = "wasm32")))]
            FolderDialogInner::Native(dialog) => {
                if dialog.state.borrow().fallback.is_some() {
                    if let Some(fallback) = dialog.state.borrow_mut().fallback.as_mut() {
                        fallback.handle(action, ui);
                    }
                    let update = dialog
                        .state
                        .borrow()
                        .fallback
                        .as_ref()
                        .map(|fallback| (fallback.directory().to_owned(), fallback.view()));
                    if let Some((directory, view)) = update {
                        dialog.directory = directory;
                        dialog.view = view;
                    }
                }
            }
        }
    }
}
