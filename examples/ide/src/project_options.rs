//! Bevel Studio's Project → Options dialog: the C++Builder 5 Project Options shape with
//! original, product-neutral tab names and original control layouts.
//!
//! The dialog is example code, not a bevel common dialog. It builds a modal form from the
//! public widget API, keeps its pending state in [`ProjectOptionsDialog`], and reports
//! actions to the app. The Forms page's dual lists really move entries; the Application
//! page's title and the main form are applied only when OK closes the dialog.

use bevel::{
    Align, Button, CheckBox, ComboBox, ComboStyle, Edit, FormId, GroupBox, Handle, Label, ListBox,
    ModalResult, PageControl, RadioButton, TabSheet, Ui,
};

use crate::Msg;

/// The project settings the dialog edits. The app owns the committed state so reopening the
/// dialog shows the last applied values.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProjectOptionsState {
    pub title: String,
    pub help_file: String,
    pub main_form: usize,
    pub auto_create: Vec<String>,
    pub available: Vec<String>,
}

impl Default for ProjectOptionsState {
    fn default() -> Self {
        Self {
            title: "Project1".to_owned(),
            help_file: String::new(),
            main_form: 0,
            auto_create: vec!["Form1".to_owned()],
            available: vec!["DataModule1".to_owned(), "AboutBox".to_owned()],
        }
    }
}

/// A user action in the Project Options dialog.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ProjectOptionsAction {
    Page(usize),
    MainForm(usize),
    /// Move the selected form: `to_auto` picks the Auto-create list, `all` moves everything.
    Move {
        to_auto: bool,
        all: bool,
    },
    Title(String),
    HelpFile(String),
    LoadIcon,
    BrowseHelp,
    Default(bool),
}

/// The tab order and captions. Product names are replaced by neutral descriptions.
pub const PAGES: [&str; 12] = [
    "Forms",
    "Application",
    "Compiler",
    "Advanced",
    "C++",
    "Pascal",
    "Linker",
    "Directories",
    "Version Info",
    "Packages",
    "Assembler",
    "IDL",
];

pub struct ProjectOptionsDialog {
    form: FormId,
    pages: Handle<PageControl<Msg>>,
    main_form: Handle<ComboBox<Msg>>,
    auto_list: Handle<ListBox<Msg>>,
    available_list: Handle<ListBox<Msg>>,
    state: ProjectOptionsState,
    page: usize,
    /// A status line the dialog wants the app to show (for the buttons that have no real
    /// picker in the demo).
    pub message: Option<String>,
}

impl ProjectOptionsDialog {
    pub fn show(ui: &mut Ui<Msg>, owner: FormId, state: &ProjectOptionsState) -> Self {
        let mut form = ui
            .form()
            .caption("Project Options")
            .size(446, 416)
            .border(bevel::BorderStyle::Dialog)
            .modal(owner)
            .centered()
            .help(true)
            .on_result(Msg::ProjectOptionsResult);
        let form_id = form.id();

        let pages = form.add(
            PageControl::new()
                .bounds(6, 6, 432, 358)
                .on_change(|page| Msg::ProjectOptions(ProjectOptionsAction::Page(page))),
        );

        let forms = form.add_to(pages, TabSheet::new(PAGES[0]));
        let page = form.add_to(forms, Page::panel());
        form.add_to(page, Label::new("&Main form:").bounds(8, 8, 70, 14));
        let names: Vec<String> = state
            .auto_create
            .iter()
            .chain(state.available.iter())
            .cloned()
            .collect();
        let main_form = form.add_to(
            page,
            ComboBox::new()
                .style(ComboStyle::DropDownList)
                .items(names)
                .with_selected(
                    state
                        .main_form
                        .min(state.auto_create.len().saturating_sub(1)),
                )
                .bounds(78, 6, 180, 21)
                .on_change(|row| {
                    Msg::ProjectOptions(ProjectOptionsAction::MainForm(row.unwrap_or(0)))
                }),
        );
        form.add_to(
            page,
            GroupBox::new("Auto-create forms").bounds(8, 34, 196, 282),
        );
        form.add_to(
            page,
            GroupBox::new("Available forms").bounds(236, 34, 188, 282),
        );
        let auto_list = form.add_to(
            page,
            ListBox::new()
                .items(state.auto_create.clone())
                .with_selected(0)
                .bounds(14, 50, 184, 258),
        );
        let available_list = form.add_to(
            page,
            ListBox::new()
                .items(state.available.clone())
                .bounds(242, 50, 176, 258),
        );
        // The four mover buttons, centered between the lists.
        let (x, w) = (205, 26);
        form.add_to(
            page,
            Button::new(">")
                .bounds(x, 93, w, 23)
                .on_click(Msg::ProjectOptions(ProjectOptionsAction::Move {
                    to_auto: true,
                    all: false,
                })),
        );
        form.add_to(
            page,
            Button::new(">>")
                .bounds(x, 120, w, 23)
                .on_click(Msg::ProjectOptions(ProjectOptionsAction::Move {
                    to_auto: true,
                    all: true,
                })),
        );
        form.add_to(
            page,
            Button::new("<")
                .bounds(x, 165, w, 23)
                .on_click(Msg::ProjectOptions(ProjectOptionsAction::Move {
                    to_auto: false,
                    all: false,
                })),
        );
        form.add_to(
            page,
            Button::new("<<")
                .bounds(x, 192, w, 23)
                .on_click(Msg::ProjectOptions(ProjectOptionsAction::Move {
                    to_auto: false,
                    all: true,
                })),
        );

        let application = form.add_to(pages, TabSheet::new(PAGES[1]));
        let page = form.add_to(application, Page::panel());
        form.add_to(page, Label::new("&Title:").bounds(10, 14, 54, 14));
        let _title = form.add_to(
            page,
            Edit::new(&state.title)
                .bounds(70, 12, 260, 21)
                .on_change(|text| Msg::ProjectOptions(ProjectOptionsAction::Title(text))),
        );
        form.add_to(page, Label::new("&Help file:").bounds(10, 44, 58, 14));
        let _help_file = form.add_to(
            page,
            Edit::new(&state.help_file)
                .bounds(70, 42, 220, 21)
                .on_change(|text| Msg::ProjectOptions(ProjectOptionsAction::HelpFile(text))),
        );
        form.add_to(
            page,
            Button::new("...")
                .bounds(296, 42, 26, 21)
                .on_click(Msg::ProjectOptions(ProjectOptionsAction::BrowseHelp)),
        );
        form.add_to(page, GroupBox::new("Icon").bounds(10, 76, 312, 88));
        form.add_to(page, Label::new("Application icon").bounds(20, 94, 130, 14));
        form.add_to(
            page,
            Button::new("Load Icon...")
                .bounds(20, 116, 96, 23)
                .on_click(Msg::ProjectOptions(ProjectOptionsAction::LoadIcon)),
        );
        form.add_to(
            page,
            Label::new("The icon is embedded in the executable.").bounds(20, 146, 280, 14),
        );
        form.add_to(page, GroupBox::new("Output").bounds(10, 174, 312, 86));
        form.add_to(page, Label::new("Target name:").bounds(20, 194, 80, 14));
        form.add_to(page, Edit::new("Project1").bounds(104, 192, 200, 21));
        form.add_to(
            page,
            CheckBox::new("&Rebuild before running")
                .checked(true)
                .bounds(20, 224, 180, 17),
        );

        let compiler = form.add_to(pages, TabSheet::new(PAGES[2]));
        let page = form.add_to(compiler, Page::panel());
        form.add_to(
            page,
            GroupBox::new("Code generation").bounds(10, 10, 196, 110),
        );
        form.add_to(
            page,
            RadioButton::new("&None")
                .checked(true)
                .bounds(22, 30, 120, 17),
        );
        form.add_to(page, RadioButton::new("&Speed").bounds(22, 52, 120, 17));
        form.add_to(page, RadioButton::new("Si&ze").bounds(22, 74, 120, 17));
        form.add_to(page, GroupBox::new("Debugging").bounds(216, 10, 200, 110));
        form.add_to(
            page,
            CheckBox::new("&Debug information")
                .checked(true)
                .bounds(228, 30, 170, 17),
        );
        form.add_to(
            page,
            CheckBox::new("&Line number information")
                .checked(true)
                .bounds(228, 52, 180, 17),
        );
        form.add_to(
            page,
            CheckBox::new("&Assertions")
                .checked(true)
                .bounds(228, 74, 160, 17),
        );
        form.add_to(page, GroupBox::new("Warnings").bounds(10, 132, 406, 160));
        form.add_to(
            page,
            CheckBox::new("&Warnings")
                .checked(true)
                .bounds(22, 152, 160, 17),
        );
        form.add_to(
            page,
            CheckBox::new("Warn on &portability")
                .checked(true)
                .bounds(22, 174, 180, 17),
        );
        form.add_to(
            page,
            CheckBox::new("&Use message window")
                .checked(true)
                .bounds(22, 196, 180, 17),
        );

        let advanced = form.add_to(pages, TabSheet::new(PAGES[3]));
        let page = form.add_to(advanced, Page::panel());
        form.add_to(page, GroupBox::new("Processor").bounds(10, 10, 406, 208));
        for (row, caption) in [
            "&Instruction scheduling",
            "Pentium-safe &FDIV",
            "&Minimal debug information",
            "&Emit underlines",
            "&Fast floating point",
        ]
        .into_iter()
        .enumerate()
        {
            form.add_to(
                page,
                CheckBox::new(caption)
                    .checked(row != 2)
                    .bounds(24, 30 + row as i32 * 24, 280, 17),
            );
        }

        let cpp = form.add_to(pages, TabSheet::new(PAGES[4]));
        let page = form.add_to(cpp, Page::panel());
        form.add_to(
            page,
            Label::new("Precompiled &header file:").bounds(10, 14, 140, 14),
        );
        form.add_to(page, Edit::new("PROJECT1.PCH").bounds(154, 12, 250, 21));
        form.add_to(
            page,
            CheckBox::new("&Use precompiled headers")
                .checked(true)
                .bounds(10, 44, 220, 17),
        );
        form.add_to(
            page,
            CheckBox::new("&Standard stack frames")
                .checked(true)
                .bounds(10, 68, 220, 17),
        );
        form.add_to(
            page,
            CheckBox::new("&Generate underlines")
                .checked(true)
                .bounds(10, 92, 220, 17),
        );
        form.add_to(
            page,
            CheckBox::new("&Member pointers")
                .checked(true)
                .bounds(10, 116, 220, 17),
        );

        let pascal = form.add_to(pages, TabSheet::new(PAGES[5]));
        let page = form.add_to(pascal, Page::panel());
        form.add_to(page, GroupBox::new("Language").bounds(10, 10, 406, 120));
        form.add_to(
            page,
            RadioButton::new("&Object Pascal")
                .checked(true)
                .bounds(24, 30, 180, 17),
        );
        form.add_to(
            page,
            RadioButton::new("C&ompatible syntax").bounds(24, 54, 180, 17),
        );
        form.add_to(
            page,
            CheckBox::new("&Range checking")
                .checked(true)
                .bounds(24, 80, 180, 17),
        );
        form.add_to(
            page,
            CheckBox::new("&Overflow checking")
                .checked(true)
                .bounds(24, 102, 180, 17),
        );

        let linker = form.add_to(pages, TabSheet::new(PAGES[6]));
        let page = form.add_to(linker, Page::panel());
        form.add_to(page, GroupBox::new("Linking").bounds(10, 10, 406, 150));
        form.add_to(
            page,
            CheckBox::new("&Generate map file").bounds(24, 30, 200, 17),
        );
        form.add_to(
            page,
            CheckBox::new("&Dynamic RTL")
                .checked(true)
                .bounds(24, 54, 200, 17),
        );
        form.add_to(
            page,
            CheckBox::new("&Debug info")
                .checked(true)
                .bounds(24, 78, 200, 17),
        );
        form.add_to(
            page,
            CheckBox::new("&Link with runtime packages")
                .checked(true)
                .bounds(24, 102, 240, 17),
        );
        form.add_to(page, Label::new("Map file:").bounds(10, 174, 60, 14));
        form.add_to(page, Edit::new("Project1.map").bounds(74, 172, 200, 21));

        let directories = form.add_to(pages, TabSheet::new(PAGES[7]));
        let page = form.add_to(directories, Page::panel());
        for (row, (caption, value)) in [
            ("&Include path:", "$(BCB)\\include"),
            ("&Library path:", "$(BCB)\\lib"),
            ("&Object path:", ".\\obj"),
            ("&Output path:", ".\\bin"),
            ("&Source path:", ".\\src"),
        ]
        .into_iter()
        .enumerate()
        {
            let y = 10 + row as i32 * 30;
            form.add_to(page, Label::new(caption).bounds(10, y + 3, 90, 14));
            form.add_to(
                page,
                ComboBox::new()
                    .items([value])
                    .with_selected(0)
                    .bounds(104, y, 264, 21),
            );
            form.add_to(page, Button::new("...").bounds(374, y, 26, 21));
        }
        form.add_to(
            page,
            GroupBox::new("Conditionals").bounds(10, 166, 406, 110),
        );
        form.add_to(
            page,
            Label::new("Conditional defines:").bounds(22, 186, 120, 14),
        );
        form.add_to(page, Edit::new("DEBUG;_RTL").bounds(146, 184, 254, 21));
        form.add_to(
            page,
            CheckBox::new("&Inherit from parent project").bounds(22, 214, 220, 17),
        );

        let version = form.add_to(pages, TabSheet::new(PAGES[8]));
        let page = form.add_to(version, Page::panel());
        form.add_to(
            page,
            CheckBox::new("&Include version information")
                .checked(true)
                .bounds(10, 10, 240, 17),
        );
        for (row, (caption, value)) in [
            ("&Company:", "Bevel Software"),
            ("&Product:", "Project1"),
            ("&Version:", "1.0.0.0"),
            ("&Copyright:", "Original demo"),
        ]
        .into_iter()
        .enumerate()
        {
            let y = 42 + row as i32 * 30;
            form.add_to(page, Label::new(caption).bounds(10, y + 3, 90, 14));
            form.add_to(page, Edit::new(value).bounds(104, y, 300, 21));
        }

        let packages = form.add_to(pages, TabSheet::new(PAGES[9]));
        let page = form.add_to(packages, Page::panel());
        form.add_to(
            page,
            CheckBox::new("&Build with runtime packages")
                .checked(true)
                .bounds(10, 10, 260, 17),
        );
        form.add_to(page, Label::new("&Search path:").bounds(10, 42, 80, 14));
        form.add_to(page, Edit::new("$(BCB)\\lib").bounds(94, 40, 314, 21));
        form.add_to(page, GroupBox::new("Packages").bounds(10, 74, 406, 200));
        form.add_to(
            page,
            ListBox::new()
                .items(["rtl", "vcl", "vcldb", "bevel"])
                .with_selected(0)
                .bounds(20, 94, 386, 138),
        );
        form.add_to(
            page,
            Button::new("&Add...")
                .bounds(20, 242, 76, 23)
                .on_click(Msg::Status("Add package")),
        );
        form.add_to(
            page,
            Button::new("&Remove")
                .bounds(102, 242, 76, 23)
                .on_click(Msg::Status("Remove package")),
        );

        let assembler = form.add_to(pages, TabSheet::new(PAGES[10]));
        let page = form.add_to(assembler, Page::panel());
        form.add_to(
            page,
            CheckBox::new("&Assembler output")
                .checked(true)
                .bounds(10, 10, 240, 17),
        );
        form.add_to(
            page,
            CheckBox::new("&Generate listing").bounds(10, 34, 240, 17),
        );
        form.add_to(page, Label::new("&Assembler:").bounds(10, 66, 80, 14));
        form.add_to(
            page,
            ComboBox::new()
                .style(ComboStyle::DropDownList)
                .items(["Default assembler", "External assembler"])
                .with_selected(0)
                .bounds(94, 64, 220, 21),
        );

        let idl = form.add_to(pages, TabSheet::new(PAGES[11]));
        let page = form.add_to(idl, Page::panel());
        form.add_to(page, CheckBox::new("&Generate IDL").bounds(10, 10, 240, 17));
        form.add_to(
            page,
            CheckBox::new("&Use interface repository").bounds(10, 34, 260, 17),
        );
        form.add_to(
            page,
            Label::new("&Output directory:").bounds(10, 66, 104, 14),
        );
        form.add_to(page, Edit::new(".\\idl").bounds(118, 64, 260, 21));
        form.add_to(page, Label::new("&Defines:").bounds(10, 98, 80, 14));
        form.add_to(page, Edit::new("").bounds(94, 96, 284, 21));

        let _default = form.add(
            CheckBox::new("&Default")
                .checked(true)
                .bounds(10, 372, 100, 17)
                .on_change(|checked| Msg::ProjectOptions(ProjectOptionsAction::Default(checked))),
        );
        form.add(
            Button::new("OK")
                .default(true)
                .modal_result(ModalResult::Ok)
                .bounds(167, 370, 75, 23),
        );
        form.add(
            Button::new("Cancel")
                .cancel(true)
                .modal_result(ModalResult::Cancel)
                .bounds(248, 370, 75, 23),
        );
        form.add(
            Button::new("&Help")
                .bounds(329, 370, 75, 23)
                .on_click(Msg::Status("Project Options Help")),
        );

        let dialog = Self {
            form: form_id,
            pages,
            main_form,
            auto_list,
            available_list,
            state: state.clone(),
            page: 0,
            message: None,
        };
        ui.focus(dialog.auto_list);
        dialog
    }

    pub fn form(&self) -> FormId {
        self.form
    }

    pub fn state(&self) -> &ProjectOptionsState {
        &self.state
    }

    #[cfg(all(test, not(target_arch = "wasm32")))]
    pub fn page(&self) -> usize {
        self.page
    }

    #[cfg(all(test, not(target_arch = "wasm32")))]
    pub fn auto_list(&self) -> Handle<ListBox<Msg>> {
        self.auto_list
    }

    #[cfg(all(test, not(target_arch = "wasm32")))]
    pub fn available_list(&self) -> Handle<ListBox<Msg>> {
        self.available_list
    }

    pub fn handle(&mut self, action: ProjectOptionsAction, ui: &mut Ui<Msg>) {
        match action {
            ProjectOptionsAction::Page(page) => self.set_page(page, ui),
            ProjectOptionsAction::MainForm(row) => {
                self.state.main_form = row;
            }
            ProjectOptionsAction::Title(title) => self.state.title = title,
            ProjectOptionsAction::HelpFile(file) => self.state.help_file = file,
            ProjectOptionsAction::LoadIcon => {
                self.message = Some("Icon: would load an icon".to_owned());
            }
            ProjectOptionsAction::BrowseHelp => {
                self.message = Some("Help file: browse".to_owned());
            }
            ProjectOptionsAction::Default(_) => {}
            ProjectOptionsAction::Move { to_auto, all } => self.move_forms(to_auto, all, ui),
        }
    }

    /// Moves the selected row (or every row) between the two forms lists.
    pub fn move_forms(&mut self, to_auto: bool, all: bool, ui: &mut Ui<Msg>) {
        let (from, to, from_handle, to_handle) = if to_auto {
            (
                &mut self.state.available,
                &mut self.state.auto_create,
                self.available_list,
                self.auto_list,
            )
        } else {
            (
                &mut self.state.auto_create,
                &mut self.state.available,
                self.auto_list,
                self.available_list,
            )
        };
        if from.is_empty() {
            return;
        }
        let selected = ui[from_handle].selected().unwrap_or(0).min(from.len() - 1);
        let moved: Vec<String> = if all {
            std::mem::take(from)
        } else {
            vec![from.remove(selected)]
        };
        to.extend(moved);
        ui[from_handle].set_items(from.clone());
        ui[to_handle].set_items(to.clone());
        if !from.is_empty() {
            ui[from_handle].set_selected(Some(selected.min(from.len() - 1)));
        }
        if !to.is_empty() {
            ui[to_handle].set_selected(Some(to.len() - 1));
        }
        self.sync_main_form(ui);
    }

    fn set_page(&mut self, page: usize, ui: &mut Ui<Msg>) {
        if page >= PAGES.len() {
            return;
        }
        self.page = page;
        if let Some(control) = ui.get(self.pages) {
            control.set_selected_index(page);
        }
    }

    /// The main-form combo lists the auto-created forms in order, so it follows a move.
    fn sync_main_form(&mut self, ui: &mut Ui<Msg>) {
        self.state.main_form = self
            .state
            .main_form
            .min(self.state.auto_create.len().saturating_sub(1));
        if let Some(combo) = ui.get(self.main_form) {
            combo.set_items(self.state.auto_create.clone());
            combo.set_selected(Some(self.state.main_form));
        }
    }
}

/// A plain client page inside a tab sheet (the dialog's controls are added directly to the
/// form, as in VCL, so this is only a named anchor for the layout above).
struct Page;

impl Page {
    fn panel() -> bevel::Panel {
        bevel::Panel::new()
            .bevel_outer(bevel::Bevel::None)
            .align(Align::Client)
    }
}

/// A one-line summary for the app's status bar after OK.
pub fn summary(state: &ProjectOptionsState) -> String {
    let main = state
        .auto_create
        .get(state.main_form)
        .cloned()
        .unwrap_or_else(|| "none".to_owned());
    format!("Project options: {} (main form {main})", state.title)
}
