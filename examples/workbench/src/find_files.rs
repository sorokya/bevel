//! Bevel Workbench's Edit → Find and Replace → Find in Files dialog.
//!
//! The shape follows VS.NET 2002's modeless-in-the-real-tool dialog: Find what, Look in,
//! a Find options group (match case, whole word, regular expressions and their syntax combo,
//! subfolders), File types, the Display in Find 2 check and Find/Stop/Close/Help. The demo
//! makes it modal and runs the search on Find; Stop is disabled because searching the
//! in-memory project is instant. Only the small regex subset in `examples/shared/search.rs`
//! is supported, and both the check and its combo say so.

use bevel::{Button, CheckBox, ComboBox, ComboStyle, FormId, GroupBox, Handle, Label, Ui};

use crate::Msg;

/// The fixed-dialog frame's side/bottom border and the client's top offset, for `theme`.
pub(crate) fn fixed_frame(theme: Option<&bevel::Theme>) -> (i32, i32) {
    match theme {
        Some(theme) if theme.metrics().fixed_caption_height > 0 => {
            let metrics = theme.metrics();
            (
                metrics.fixed_border_width.max(1),
                metrics.fixed_caption_height,
            )
        }
        // Classic: a 3 px border around an 18 px caption plus its 1 px separator.
        _ => (3, 22),
    }
}

/// A fixed dialog's client rectangle for an outer rectangle in `theme`.
#[cfg(all(test, not(target_arch = "wasm32")))]
pub fn client_rect(outer: bevel::Rect, theme: Option<&bevel::Theme>) -> bevel::Rect {
    let (border, top) = fixed_frame(theme);
    bevel::Rect::new(
        outer.x + border,
        outer.y + top,
        (outer.width - 2 * border).max(0),
        (outer.height - border - top).max(0),
    )
}

/// The measured content bottom (the button row ends at 225) plus VS2002's 8 px bottom
/// margin, framed for the active theme.
fn outer_height(theme: Option<&bevel::Theme>) -> i32 {
    let (border, top) = fixed_frame(theme);
    225 + 8 + border + top
}

/// The widest child ends at 460, with 10 px to the client's right edge.
fn outer_width(theme: Option<&bevel::Theme>) -> i32 {
    let (border, _) = fixed_frame(theme);
    460 + 10 + 2 * border
}

/// VS.NET's Look in choices, in the order the combo lists them.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum LookIn {
    #[default]
    CurrentProject,
    EntireSolution,
    CurrentDocument,
}

impl LookIn {
    pub fn name(self) -> &'static str {
        match self {
            LookIn::CurrentProject => "Current Project",
            LookIn::EntireSolution => "Entire Solution",
            LookIn::CurrentDocument => "Current Document",
        }
    }
}

/// The values the dialog remembers between openings.
#[derive(Debug, Clone, PartialEq)]
pub struct FindFilesState {
    pub what: String,
    pub match_case: bool,
    pub whole_word: bool,
    pub regex: bool,
    pub look_in: LookIn,
    pub subfolders: bool,
    pub file_types: String,
    pub display_find2: bool,
    pub history: Vec<String>,
}

impl Default for FindFilesState {
    fn default() -> Self {
        Self {
            what: String::new(),
            match_case: false,
            whole_word: false,
            regex: false,
            look_in: LookIn::CurrentProject,
            subfolders: true,
            file_types: "*.*; *.cs".to_owned(),
            display_find2: false,
            history: Vec::new(),
        }
    }
}

/// What the Find in Files dialog asks for when Find is pressed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FindFilesRequest {
    pub what: String,
    pub match_case: bool,
    pub whole_word: bool,
    pub regex: bool,
    pub look_in: LookIn,
    pub subfolders: bool,
    pub file_types: String,
    pub display_find2: bool,
}

pub struct FindFilesDialog {
    form: FormId,
    what: Handle<ComboBox<Msg>>,
    look_in: Handle<ComboBox<Msg>>,
    match_case: Handle<CheckBox<Msg>>,
    whole_word: Handle<CheckBox<Msg>>,
    regex: Handle<CheckBox<Msg>>,
    /// The syntax combo beside "Use:"; the demo applies its first entry only.
    #[allow(dead_code)]
    syntax: Handle<ComboBox<Msg>>,
    subfolders: Handle<CheckBox<Msg>>,
    file_types: Handle<ComboBox<Msg>>,
    display_find2: Handle<CheckBox<Msg>>,
    /// Every direct child, so the harness can prove the dialog's client area encloses them.
    #[allow(dead_code)]
    labels: Vec<Handle<Label>>,
    #[allow(dead_code)]
    groups: Vec<Handle<GroupBox>>,
    #[allow(dead_code)]
    buttons: Vec<Handle<Button<Msg>>>,
}

impl FindFilesDialog {
    pub fn show(ui: &mut Ui<Msg>, owner: FormId, state: &FindFilesState) -> Self {
        let width = outer_width(ui.theme());
        let height = outer_height(ui.theme());
        let mut form = ui
            .form()
            .caption("Find in Files")
            .size(width, height)
            .border(bevel::BorderStyle::Dialog)
            .modal(owner)
            .centered()
            .help(true);
        let form_id = form.id();
        let mut labels = Vec::new();
        let mut groups = Vec::new();
        let mut buttons = Vec::new();

        labels.push(form.add(Label::new("Find &what:").bounds(10, 12, 72, 14)));
        let what = form.add(
            ComboBox::new()
                .items(state.history.clone())
                .with_selected(0)
                .bounds(86, 10, 372, 21),
        );
        labels.push(form.add(Label::new("&Look in:").bounds(10, 42, 72, 14)));
        let look_in = form.add(
            ComboBox::new()
                .style(ComboStyle::DropDownList)
                .items([
                    LookIn::CurrentProject.name(),
                    LookIn::EntireSolution.name(),
                    LookIn::CurrentDocument.name(),
                ])
                .with_selected(match state.look_in {
                    LookIn::CurrentProject => 0,
                    LookIn::EntireSolution => 1,
                    LookIn::CurrentDocument => 2,
                })
                .bounds(86, 40, 372, 21),
        );

        groups.push(form.add(GroupBox::new("Find options").bounds(10, 70, 450, 84)));
        let match_case = form.add(
            CheckBox::new("Match &case")
                .checked(state.match_case)
                .bounds(20, 88, 180, 17),
        );
        let whole_word = form.add(
            CheckBox::new("Match &whole word")
                .checked(state.whole_word)
                .bounds(20, 108, 180, 17),
        );
        let regex = form.add(
            CheckBox::new("&Use:")
                .checked(state.regex)
                .bounds(20, 128, 52, 17),
        );
        let syntax = form.add(
            ComboBox::new()
                .style(ComboStyle::DropDownList)
                .items(["Regular expressions", "Wildcards"])
                .with_selected(0)
                .bounds(74, 126, 156, 21),
        );
        let subfolders = form.add(
            CheckBox::new("Look in &subfolders")
                .checked(state.subfolders)
                .bounds(250, 88, 196, 17),
        );
        let display_find2 = form.add(
            CheckBox::new("Display in Find &2")
                .checked(state.display_find2)
                .bounds(250, 108, 196, 17),
        );

        labels.push(form.add(Label::new("File &types:").bounds(10, 164, 72, 14)));
        let file_types = form.add(
            ComboBox::new()
                .items(["*.*; *.cs", "*.cs", "*.*"])
                .bounds(86, 162, 190, 21),
        );

        buttons.push(
            form.add(
                Button::new("&Find")
                    .default(true)
                    .bounds(130, 202, 72, 23)
                    .on_click(Msg::FindFilesSubmit),
            ),
        );
        buttons.push(form.add(Button::new("&Stop").enabled(false).bounds(208, 202, 72, 23)));
        buttons.push(
            form.add(
                Button::new("&Close")
                    .cancel(true)
                    .bounds(286, 202, 72, 23)
                    .on_click(Msg::FindFilesCancel),
            ),
        );
        buttons.push(
            form.add(
                Button::new("&Help")
                    .bounds(364, 202, 72, 23)
                    .on_click(Msg::Status("Find in Files Help")),
            ),
        );

        if !state.what.is_empty() {
            ui[what].set_text(state.what.clone());
        }
        if !state.file_types.is_empty() {
            ui[file_types].set_text(state.file_types.clone());
            ui[file_types].set_selected(None);
        }
        ui.focus(what);
        Self {
            form: form_id,
            what,
            look_in,
            match_case,
            whole_word,
            regex,
            syntax,
            subfolders,
            file_types,
            display_find2,
            labels,
            groups,
            buttons,
        }
    }

    pub fn form(&self) -> FormId {
        self.form
    }

    /// Reads the dialog's fields just before Find closes it.
    pub fn request(&self, ui: &Ui<Msg>) -> FindFilesRequest {
        let look_in = match ui[self.look_in].selected().unwrap_or(0) {
            1 => LookIn::EntireSolution,
            2 => LookIn::CurrentDocument,
            _ => LookIn::CurrentProject,
        };
        FindFilesRequest {
            what: ui[self.what].text(),
            match_case: ui[self.match_case].is_checked(),
            whole_word: ui[self.whole_word].is_checked(),
            regex: ui[self.regex].is_checked(),
            look_in,
            subfolders: ui[self.subfolders].is_checked(),
            file_types: ui[self.file_types].text(),
            display_find2: ui[self.display_find2].is_checked(),
        }
    }

    /// The "Use:" syntax combo; only the first entry (the shared regex subset) is applied.
    #[cfg(all(test, not(target_arch = "wasm32")))]
    pub fn syntax(&self) -> Handle<ComboBox<Msg>> {
        self.syntax
    }

    #[cfg(all(test, not(target_arch = "wasm32")))]
    pub fn what_field(&self) -> Handle<ComboBox<Msg>> {
        self.what
    }

    #[cfg(all(test, not(target_arch = "wasm32")))]
    pub fn look_in_field(&self) -> Handle<ComboBox<Msg>> {
        self.look_in
    }

    #[cfg(all(test, not(target_arch = "wasm32")))]
    pub fn file_types_field(&self) -> Handle<ComboBox<Msg>> {
        self.file_types
    }

    #[cfg(all(test, not(target_arch = "wasm32")))]
    pub fn regex_check(&self) -> Handle<CheckBox<Msg>> {
        self.regex
    }

    #[cfg(all(test, not(target_arch = "wasm32")))]
    pub fn labels(&self) -> Vec<Handle<Label>> {
        self.labels.clone()
    }

    #[cfg(all(test, not(target_arch = "wasm32")))]
    pub fn groups(&self) -> Vec<Handle<GroupBox>> {
        self.groups.clone()
    }

    #[cfg(all(test, not(target_arch = "wasm32")))]
    pub fn buttons(&self) -> Vec<Handle<Button<Msg>>> {
        self.buttons.clone()
    }

    #[cfg(all(test, not(target_arch = "wasm32")))]
    pub fn checkboxes(&self) -> Vec<Handle<CheckBox<Msg>>> {
        vec![
            self.match_case,
            self.whole_word,
            self.regex,
            self.subfolders,
            self.display_find2,
        ]
    }

    #[cfg(all(test, not(target_arch = "wasm32")))]
    pub fn combos(&self) -> Vec<Handle<ComboBox<Msg>>> {
        vec![self.what, self.look_in, self.syntax, self.file_types]
    }
}
