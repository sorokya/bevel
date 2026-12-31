//! Bevel Studio's Search → Find and Find in Files dialog.
//!
//! C++Builder 5's Find Text window is a modeless two-page dialog: a Find page with a
//! direction and a Find Next button, and a Find in Files page with three search scopes, a
//! disabled directory-options group and OK/Cancel/Help. The demo builds it from the public
//! widget API (PageControl, TabSheet, combo boxes, check boxes and groups) so it is example
//! code, not a new common dialog. Find Next leaves the window up; Find in Files' OK closes
//! it after the app has run the search, as the real modal page does.
//!
//! The text, options and history survive closing and reopening. The two pages share the
//! text and the three options: switching pages copies them across, as the one dialog's
//! fields appeared to do.

use bevel::{
    Button, CheckBox, ComboBox, FormId, GroupBox, Handle, Label, PageControl, RadioButton,
    TabSheet, Ui,
};

use crate::Msg;
use crate::search;

/// The Find in Files "Where" choice.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Where {
    /// Every source file in the demo project.
    #[default]
    Project,
    /// Only documents whose tab is still open.
    OpenFiles,
    /// The real dialog's directory tree; the demo has none.
    Directories,
}

impl Where {
    pub fn name(self) -> &'static str {
        match self {
            Where::Project => "Search all files in project",
            Where::OpenFiles => "Search all open files",
            Where::Directories => "Search in directories",
        }
    }
}

/// The values the dialog carries from one opening to the next.
#[derive(Debug, Clone, PartialEq)]
pub struct FindTextState {
    pub text: String,
    pub options: search::Options,
    pub where_to: Where,
    pub direction: bevel::FindDirection,
    pub history: Vec<String>,
}

impl Default for FindTextState {
    fn default() -> Self {
        Self {
            text: String::new(),
            options: search::Options::new(),
            where_to: Where::Project,
            direction: bevel::FindDirection::Down,
            history: Vec::new(),
        }
    }
}

/// What the user asked the Find Text dialog for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FindTextAction {
    /// A tab was chosen.
    Page(usize),
    /// A field changed; the dialog keeps the other page's copy in step.
    Changed,
    /// The Find page's Find Next button.
    FindNext,
    /// The Find in Files page's OK button.
    FindInFiles,
    /// Cancel, Esc or the close box.
    Close,
    /// The Help button.
    Help,
}

/// The dialog's field values, read when a button is pressed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FindTextRequest {
    pub text: String,
    pub options: search::Options,
    pub where_to: Where,
    pub direction: bevel::FindDirection,
    pub page: usize,
}

/// A live Find Text window.
pub struct FindTextDialog {
    form: FormId,
    pages: Handle<PageControl<Msg>>,
    find: Handle<ComboBox<Msg>>,
    files: Handle<ComboBox<Msg>>,
    find_case: Handle<CheckBox<Msg>>,
    find_word: Handle<CheckBox<Msg>>,
    find_regex: Handle<CheckBox<Msg>>,
    files_case: Handle<CheckBox<Msg>>,
    files_word: Handle<CheckBox<Msg>>,
    files_regex: Handle<CheckBox<Msg>>,
    forward: Handle<RadioButton<Msg>>,
    project: Handle<RadioButton<Msg>>,
    open_files: Handle<RadioButton<Msg>>,
    directories: Handle<RadioButton<Msg>>,
    /// Shown disabled on the Find in Files page; kept so the measured control set is
    /// complete, and read by the harness only.
    #[allow(dead_code)]
    masks: Handle<ComboBox<Msg>>,
    #[allow(dead_code)]
    subfolders: Handle<CheckBox<Msg>>,
    page: usize,
}

impl FindTextDialog {
    pub fn show(ui: &mut Ui<Msg>, owner: FormId, state: &FindTextState) -> Self {
        let position = ui
            .form_rect(owner)
            .map(|rect| (rect.x + 70, rect.y + 60))
            .unwrap_or((120, 120));
        let mut form = ui
            .form()
            .caption("Find Text")
            .position(position.0, position.1)
            .size(450, 310)
            .border(bevel::BorderStyle::Dialog)
            .help(true);
        let form_id = form.id();

        let pages = form.add(
            PageControl::new()
                .bounds(4, 4, 442, 278)
                .on_change(|page| Msg::FindText(FindTextAction::Page(page))),
        );

        // ---- The Find page -------------------------------------------------------------
        let page = form.add_to(pages, TabSheet::new("Find"));
        let sheet = form.add_to(page, Page::panel());
        form.add_to(sheet, Label::new("Text to &find:").bounds(8, 10, 72, 14));
        let find = form.add_to(
            sheet,
            ComboBox::new()
                .items(state.history.clone())
                .with_selected(0)
                .bounds(82, 8, 346, 21)
                .on_text(|_| Msg::FindText(FindTextAction::Changed)),
        );
        form.add_to(sheet, GroupBox::new("Options").bounds(8, 38, 210, 90));
        let find_case = form.add_to(
            sheet,
            CheckBox::new("&Case sensitive")
                .checked(state.options.match_case)
                .bounds(20, 56, 180, 17),
        );
        let find_word = form.add_to(
            sheet,
            CheckBox::new("&Whole words only")
                .checked(state.options.whole_word)
                .bounds(20, 76, 180, 17),
        );
        let find_regex = form.add_to(
            sheet,
            CheckBox::new("&Regular expressions")
                .checked(state.options.regex)
                .bounds(20, 96, 180, 17),
        );
        form.add_to(sheet, GroupBox::new("Direction").bounds(226, 38, 206, 66));
        let forward = form.add_to(
            sheet,
            RadioButton::new("&Forward")
                .checked(state.direction == bevel::FindDirection::Down)
                .bounds(238, 56, 120, 17),
        );
        let _backward = form.add_to(
            sheet,
            RadioButton::new("&Backward")
                .checked(state.direction == bevel::FindDirection::Up)
                .bounds(238, 76, 120, 17),
        );
        form.add_to(
            sheet,
            Button::new("Find &Next")
                .default(true)
                .bounds(214, 200, 72, 23)
                .on_click(Msg::FindText(FindTextAction::FindNext)),
        );
        form.add_to(
            sheet,
            Button::new("Cancel")
                .cancel(true)
                .bounds(292, 200, 72, 23)
                .on_click(Msg::FindText(FindTextAction::Close)),
        );
        form.add_to(
            sheet,
            Button::new("&Help")
                .bounds(370, 200, 72, 23)
                .on_click(Msg::FindText(FindTextAction::Help)),
        );

        // ---- The Find in Files page ----------------------------------------------------
        let page = form.add_to(pages, TabSheet::new("Find in Files"));
        let sheet = form.add_to(page, Page::panel());
        form.add_to(sheet, Label::new("Text to &find:").bounds(8, 10, 72, 14));
        let files = form.add_to(
            sheet,
            ComboBox::new()
                .items(state.history.clone())
                .with_selected(0)
                .bounds(82, 8, 346, 21)
                .on_text(|_| Msg::FindText(FindTextAction::Changed)),
        );
        form.add_to(sheet, GroupBox::new("Options").bounds(8, 38, 210, 90));
        let files_case = form.add_to(
            sheet,
            CheckBox::new("&Case sensitive")
                .checked(state.options.match_case)
                .bounds(20, 56, 180, 17),
        );
        let files_word = form.add_to(
            sheet,
            CheckBox::new("&Whole words only")
                .checked(state.options.whole_word)
                .bounds(20, 76, 180, 17),
        );
        let files_regex = form.add_to(
            sheet,
            CheckBox::new("&Regular expressions")
                .checked(state.options.regex)
                .bounds(20, 96, 180, 17),
        );
        form.add_to(sheet, GroupBox::new("Where").bounds(226, 38, 206, 104));
        let project = form.add_to(
            sheet,
            RadioButton::new("Search all files in &project")
                .checked(state.where_to == Where::Project)
                .bounds(238, 56, 186, 17),
        );
        let open_files = form.add_to(
            sheet,
            RadioButton::new("Search all &open files")
                .checked(state.where_to == Where::OpenFiles)
                .bounds(238, 76, 186, 17),
        );
        let directories = form.add_to(
            sheet,
            RadioButton::new("Search in &directories")
                .checked(state.where_to == Where::Directories)
                .bounds(238, 96, 186, 17),
        );
        // The real page's directory list, masks and recursion are shown but not simulated;
        // the demo project has no directory tree to search.
        form.add_to(
            sheet,
            GroupBox::new("Directory options").bounds(226, 144, 206, 58),
        );
        form.add_to(sheet, Label::new("File &masks:").bounds(238, 160, 62, 14));
        let masks = form.add_to(
            sheet,
            ComboBox::new()
                .items(["*.cpp;*.h", "*.*"])
                .with_selected(0)
                .enabled(false)
                .bounds(300, 158, 120, 21),
        );
        let subfolders = form.add_to(
            sheet,
            CheckBox::new("Include &subdirectories")
                .enabled(false)
                .bounds(238, 180, 186, 17),
        );
        form.add_to(
            sheet,
            Button::new("OK")
                .default(true)
                .bounds(214, 208, 72, 23)
                .on_click(Msg::FindText(FindTextAction::FindInFiles)),
        );
        form.add_to(
            sheet,
            Button::new("Cancel")
                .cancel(true)
                .bounds(292, 208, 72, 23)
                .on_click(Msg::FindText(FindTextAction::Close)),
        );
        form.add_to(
            sheet,
            Button::new("&Help")
                .bounds(370, 208, 72, 23)
                .on_click(Msg::FindText(FindTextAction::Help)),
        );

        if !state.text.is_empty() {
            ui[find].set_text(state.text.clone());
            ui[files].set_text(state.text.clone());
        }

        // Find in Files has its own menu command; Search → Find opens the Find page.
        let page = 0;
        let dialog = Self {
            form: form_id,
            pages,
            find,
            files,
            find_case,
            find_word,
            find_regex,
            files_case,
            files_word,
            files_regex,
            forward,
            project,
            open_files,
            directories,
            masks,
            subfolders,
            page,
        };
        ui[pages].set_selected_index(page);
        ui.focus(find);
        dialog
    }

    pub fn form(&self) -> FormId {
        self.form
    }

    #[cfg(all(test, not(target_arch = "wasm32")))]
    pub fn page(&self) -> usize {
        self.page
    }

    /// Brings the window forward on `page`, as reopening the command does.
    pub fn select_page(&mut self, page: usize, ui: &mut Ui<Msg>) {
        self.set_page(page, ui);
    }

    /// Reads the visible page's fields.
    pub fn request(&self, ui: &Ui<Msg>) -> FindTextRequest {
        let (text, case, word, regex) = if self.page == 1 {
            (
                ui[self.files].text(),
                ui[self.files_case].is_checked(),
                ui[self.files_word].is_checked(),
                ui[self.files_regex].is_checked(),
            )
        } else {
            (
                ui[self.find].text(),
                ui[self.find_case].is_checked(),
                ui[self.find_word].is_checked(),
                ui[self.find_regex].is_checked(),
            )
        };
        let direction = if ui[self.forward].is_checked() {
            bevel::FindDirection::Down
        } else {
            bevel::FindDirection::Up
        };
        let where_to = match (
            ui[self.project].is_checked(),
            ui[self.open_files].is_checked(),
            ui[self.directories].is_checked(),
        ) {
            (_, _, true) => Where::Directories,
            (_, true, false) => Where::OpenFiles,
            _ => Where::Project,
        };
        FindTextRequest {
            text,
            options: search::Options {
                match_case: case,
                whole_word: word,
                regex,
            },
            where_to,
            direction,
            page: self.page,
        }
    }

    /// Applies a dialog action. Close closes the window; everything else is the app's.
    pub fn handle(&mut self, action: FindTextAction, ui: &mut Ui<Msg>) {
        match action {
            FindTextAction::Page(page) => self.set_page(page, ui),
            FindTextAction::Changed => self.copy_fields(ui),
            FindTextAction::Close => ui.close(self.form),
            FindTextAction::FindNext | FindTextAction::FindInFiles | FindTextAction::Help => {}
        }
    }

    fn set_page(&mut self, page: usize, ui: &mut Ui<Msg>) {
        if page == self.page || page > 1 {
            return;
        }
        // The text and options were shared by the real dialog; carry them between pages.
        self.copy_fields(ui);
        self.page = page;
        if let Some(control) = ui.get(self.pages) {
            control.set_selected_index(page);
        }
        let focus = if page == 1 { self.files } else { self.find };
        ui.focus(focus);
    }

    /// Copies the current page's text and options to the other page, so switching tabs (or
    /// a later search from either page) sees the same values.
    fn copy_fields(&mut self, ui: &mut Ui<Msg>) {
        let (text, case, word, regex, target) = if self.page == 1 {
            (
                ui[self.files].text(),
                ui[self.files_case].is_checked(),
                ui[self.files_word].is_checked(),
                ui[self.files_regex].is_checked(),
                (self.find, self.find_case, self.find_word, self.find_regex),
            )
        } else {
            (
                ui[self.find].text(),
                ui[self.find_case].is_checked(),
                ui[self.find_word].is_checked(),
                ui[self.find_regex].is_checked(),
                (
                    self.files,
                    self.files_case,
                    self.files_word,
                    self.files_regex,
                ),
            )
        };
        if let Some(combo) = ui.get(target.0) {
            combo.set_text(text);
        }
        if let Some(check) = ui.get(target.1) {
            check.set_checked(case);
        }
        if let Some(check) = ui.get(target.2) {
            check.set_checked(word);
        }
        if let Some(check) = ui.get(target.3) {
            check.set_checked(regex);
        }
    }

    /// The history items and masks exist so the pages match the measured control set; the
    /// masks combo and subfolder check stay disabled.
    #[cfg(all(test, not(target_arch = "wasm32")))]
    pub fn masks(&self) -> Handle<ComboBox<Msg>> {
        self.masks
    }

    #[cfg(all(test, not(target_arch = "wasm32")))]
    pub fn subfolders(&self) -> Handle<CheckBox<Msg>> {
        self.subfolders
    }

    #[cfg(all(test, not(target_arch = "wasm32")))]
    pub fn find_field(&self) -> Handle<ComboBox<Msg>> {
        self.find
    }

    #[cfg(all(test, not(target_arch = "wasm32")))]
    pub fn files_field(&self) -> Handle<ComboBox<Msg>> {
        self.files
    }

    #[cfg(all(test, not(target_arch = "wasm32")))]
    pub fn project_radio(&self) -> Handle<RadioButton<Msg>> {
        self.project
    }

    #[cfg(all(test, not(target_arch = "wasm32")))]
    pub fn case_check(&self, page: usize) -> Handle<CheckBox<Msg>> {
        if page == 1 {
            self.files_case
        } else {
            self.find_case
        }
    }

    #[cfg(all(test, not(target_arch = "wasm32")))]
    pub fn regex_check(&self, page: usize) -> Handle<CheckBox<Msg>> {
        if page == 1 {
            self.files_regex
        } else {
            self.find_regex
        }
    }
}

/// A plain client page inside a tab sheet.
struct Page;

impl Page {
    fn panel() -> bevel::Panel {
        bevel::Panel::new()
            .bevel_outer(bevel::Bevel::None)
            .align(bevel::Align::Client)
    }
}
