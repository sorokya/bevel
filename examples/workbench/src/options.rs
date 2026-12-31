//! Bevel Workbench's Tools → Options dialog: the VS.NET 2002 category-tree shape with
//! original, descriptive category names. The pages that matter to the demo are real:
//! Environment > General, Environment > Fonts and Colors, Text Editor > All Languages and
//! Windows Forms Designer. Every other leaf shows a placeholder named after its category.
//!
//! The dialog edits a copy of [`WorkbenchOptionsState`]; the app applies it to the status
//! bar, the code Memo and the `DesignSurface` only after OK.

use bevel::{
    Button, CheckBox, Color, ComboBox, ComboStyle, Font, FontFamily, FormId, Handle, Highlighter,
    Label, ListBox, Memo, ModalResult, NodeId, Panel, RadioButton, Span, SpinEdit, TreeNode,
    TreeView, Ui,
};

use crate::Msg;

/// A page in the category tree.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Page {
    General,
    Fonts,
    AllLanguages,
    Designer,
    Placeholder,
}

pub const ENVIRONMENT: [(&str, &str); 10] = [
    ("general", "General"),
    ("documents", "Documents"),
    ("dynamic_help", "Dynamic Help"),
    ("fonts", "Fonts and Colors"),
    ("help", "Help"),
    ("international", "International Settings"),
    ("keyboard", "Keyboard"),
    ("projects_solutions", "Projects and Solutions"),
    ("task_list", "Task List"),
    ("web_browser", "Web Browser"),
];

pub const TEXT_EDITOR: [(&str, &str); 2] = [("all_languages", "All Languages"), ("csharp", "C#")];

pub const DEBUGGING: [(&str, &str); 2] = [
    ("debugging_general", "General"),
    ("debugging_just_my_code", "Just-In-Time"),
];

pub const HTML_DESIGNER: [(&str, &str); 2] = [
    ("html_general", "General"),
    ("html_validation", "Validation"),
];

pub const PROJECTS: [(&str, &str); 2] = [
    ("projects_general", "General"),
    ("projects_build", "Build and Run"),
];

pub const WINDOWS_FORMS: [(&str, &str); 2] = [("forms_general", "General"), ("forms_data", "Data")];

/// The display elements the code pane can colour.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Element {
    Plain = 0,
    Comment,
    Keyword,
    String,
    Number,
    Operator,
}

pub const ELEMENTS: [(&str, Element); 6] = [
    ("Plain Text", Element::Plain),
    ("Comment", Element::Comment),
    ("Keyword", Element::Keyword),
    ("String", Element::String),
    ("Number", Element::Number),
    ("Operator", Element::Operator),
];

pub const PALETTE: [(&str, Color); 16] = [
    ("Black", Color::rgb(0x000000)),
    ("Maroon", Color::rgb(0x800000)),
    ("Green", Color::rgb(0x008000)),
    ("Olive", Color::rgb(0x808000)),
    ("Navy", Color::rgb(0x000080)),
    ("Purple", Color::rgb(0x800080)),
    ("Teal", Color::rgb(0x008080)),
    ("Silver", Color::rgb(0xc0c0c0)),
    ("Gray", Color::rgb(0x808080)),
    ("Red", Color::rgb(0xff0000)),
    ("Lime", Color::rgb(0x00ff00)),
    ("Yellow", Color::rgb(0xffff00)),
    ("Blue", Color::rgb(0x0000ff)),
    ("Fuchsia", Color::rgb(0xff00ff)),
    ("Aqua", Color::rgb(0x00ffff)),
    ("White", Color::rgb(0xffffff)),
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ElementStyle {
    pub fg: Color,
    pub bg: Color,
    pub bold: bool,
}

impl ElementStyle {
    const fn new(fg: Color) -> Self {
        Self {
            fg,
            bg: Color::rgb(0xffffff),
            bold: false,
        }
    }
}

/// The settings the dialog edits and the app applies.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WorkbenchOptionsState {
    pub tabbed: bool,
    pub show_status: bool,
    pub recent_files: i32,
    pub show_start_page: bool,
    pub font_family: String,
    pub font_size: u16,
    pub elements: [ElementStyle; 6],
    pub line_numbers: bool,
    pub word_wrap: bool,
    pub tab_size: i32,
    pub indent_size: i32,
    pub insert_spaces: bool,
    pub grid: i32,
    pub snap: bool,
}

impl Default for WorkbenchOptionsState {
    fn default() -> Self {
        Self {
            tabbed: true,
            show_status: true,
            recent_files: 6,
            show_start_page: true,
            font_family: "bevel Mono".to_owned(),
            font_size: 10,
            elements: [
                ElementStyle::new(Color::rgb(0x000000)),
                ElementStyle::new(Color::rgb(0x008000)),
                ElementStyle::new(Color::rgb(0x0000ff)),
                ElementStyle::new(Color::rgb(0x800000)),
                ElementStyle::new(Color::rgb(0x000000)),
                ElementStyle::new(Color::rgb(0x000000)),
            ],
            line_numbers: true,
            word_wrap: false,
            tab_size: 8,
            indent_size: 4,
            insert_spaces: true,
            grid: 8,
            snap: true,
        }
    }
}

impl WorkbenchOptionsState {
    pub fn element(&self, element: Element) -> ElementStyle {
        self.elements[element as usize]
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum OptionsAction {
    /// A tree selection by key, or `None` when a folder node is chosen.
    Tree(Option<NodeId>),
    /// A page selection from a test or a shortcut.
    Page(usize),
    Tabbed(bool),
    ShowStatus(bool),
    RecentFiles(i32),
    ShowStartPage(Option<usize>),
    Font(Option<usize>),
    Size(Option<usize>),
    Element(Option<usize>),
    Foreground(Option<usize>),
    Background(Option<usize>),
    CustomForeground,
    CustomBackground,
    Bold(bool),
    UseDefaults,
    LineNumbers(bool),
    WordWrap(bool),
    TabSize(i32),
    IndentSize(i32),
    InsertSpaces(bool),
    Grid(i32),
    Snap(bool),
}

pub struct OptionsDialog {
    form: FormId,
    tree: Handle<TreeView<Msg>>,
    pages: [Handle<Panel>; 5],
    placeholder: Handle<Label>,
    size: Handle<ComboBox<Msg>>,
    elements: Handle<ListBox<Msg>>,
    foreground: Handle<ComboBox<Msg>>,
    background: Handle<ComboBox<Msg>>,
    swatch: Handle<bevel::Canvas<Msg>>,
    bold: Handle<CheckBox<Msg>>,
    sample: Handle<Memo<Msg>>,
    line_numbers: Handle<CheckBox<Msg>>,
    word_wrap: Handle<CheckBox<Msg>>,
    tab_size: Handle<SpinEdit<Msg>>,
    indent_size: Handle<SpinEdit<Msg>>,
    insert_spaces: Handle<RadioButton<Msg>>,
    keep_tabs: Handle<RadioButton<Msg>>,
    grid: Handle<SpinEdit<Msg>>,
    snap: Handle<CheckBox<Msg>>,
    families: Vec<FontFamily>,
    state: WorkbenchOptionsState,
    selected: usize,
    page: Page,
    /// A status line for the app after an action (the custom-colour choices).
    pub message: Option<String>,
}

impl OptionsDialog {
    pub fn show(
        ui: &mut Ui<Msg>,
        owner: FormId,
        state: &WorkbenchOptionsState,
        mono: Option<Font>,
    ) -> Self {
        let mut families = ui.font_families();
        if let Some(mono) = mono {
            let name = mono.name().to_owned();
            if !families.iter().any(|family| family.name == name) {
                let sizes: Vec<u16> = mono.sizes().collect();
                families.insert(0, FontFamily::new(name, mono, sizes, true));
            }
        }
        let names: Vec<String> = families
            .iter()
            .map(|family| {
                if family.name.contains("Mono") || family.name.contains("mono") {
                    format!("{} (fixed width)", family.name)
                } else {
                    family.name.clone()
                }
            })
            .collect();
        let selected_font = families
            .iter()
            .position(|family| family.name == state.font_family)
            .unwrap_or(0);
        let sizes: Vec<String> = [8, 9, 10, 11, 12, 14, 16, 18, 20, 24]
            .into_iter()
            .map(|size| size.to_string())
            .collect();
        let selected_size = sizes
            .iter()
            .position(|size| size == &state.font_size.to_string())
            .unwrap_or(2);
        let color_names: Vec<String> = PALETTE
            .iter()
            .map(|(name, _)| (*name).to_owned())
            .chain(std::iter::once("Custom...".to_owned()))
            .collect();

        let mut form = ui
            .form()
            .caption("Options")
            .size(606, 406)
            .border(bevel::BorderStyle::Dialog)
            .modal(owner)
            .centered()
            .help(true)
            .on_result(Msg::OptionsResult);
        let form_id = form.id();

        let tree = form.add(
            TreeView::new()
                .bounds(8, 8, 178, 336)
                .on_change(|node| Msg::Options(OptionsAction::Tree(node))),
        );
        build_tree(form.ui(), tree);

        // The right page area: one panel per real page plus a title placeholder.
        let area = (194, 8, 400, 336);
        let general = form.add(
            Panel::new()
                .bevel_outer(bevel::Bevel::None)
                .bounds(area.0, area.1, area.2, area.3),
        );
        form.add_to(general, Label::new("Window layout").bounds(8, 8, 120, 14));
        form.add_to(
            general,
            RadioButton::new("&Tabbed documents")
                .checked(state.tabbed)
                .bounds(20, 28, 170, 17)
                .on_select(Msg::Options(OptionsAction::Tabbed(true))),
        );
        form.add_to(
            general,
            RadioButton::new("&Multiple documents")
                .checked(!state.tabbed)
                .bounds(20, 50, 180, 17)
                .on_select(Msg::Options(OptionsAction::Tabbed(false))),
        );
        form.add_to(
            general,
            CheckBox::new("Show &status bar")
                .checked(state.show_status)
                .bounds(8, 82, 180, 17)
                .on_change(|checked| Msg::Options(OptionsAction::ShowStatus(checked))),
        );
        form.add_to(general, Label::new("&Recent files:").bounds(8, 112, 78, 14));
        form.add_to(
            general,
            SpinEdit::new()
                .range(0, 20)
                .with_value(state.recent_files)
                .bounds(94, 108, 54, 21)
                .on_change(|value| Msg::Options(OptionsAction::RecentFiles(value))),
        );
        form.add_to(
            general,
            Label::new("Show Start &Page:").bounds(8, 142, 96, 14),
        );
        form.add_to(
            general,
            ComboBox::new()
                .style(ComboStyle::DropDownList)
                .items(["At startup", "Never", "Always"])
                .with_selected(if state.show_start_page { 0 } else { 1 })
                .bounds(110, 138, 170, 21)
                .on_change(|row| Msg::Options(OptionsAction::ShowStartPage(row))),
        );

        let fonts = form.add(
            Panel::new()
                .bevel_outer(bevel::Bevel::None)
                .bounds(area.0, area.1, area.2, area.3),
        );
        form.add_to(
            fonts,
            Label::new("Show settings for:").bounds(8, 8, 104, 14),
        );
        form.add_to(
            fonts,
            ComboBox::new()
                .style(ComboStyle::DropDownList)
                .items(["Text Editor", "Printer"])
                .with_selected(0)
                .bounds(118, 4, 200, 21),
        );
        form.add_to(fonts, Label::new("&Font:").bounds(8, 36, 40, 14));
        form.add_to(
            fonts,
            ComboBox::new()
                .style(ComboStyle::DropDownList)
                .items(names)
                .with_selected(selected_font)
                .bounds(52, 32, 214, 21)
                .on_change(|row| Msg::Options(OptionsAction::Font(row))),
        );
        form.add_to(fonts, Label::new("Si&ze:").bounds(276, 36, 34, 14));
        let size = form.add_to(
            fonts,
            ComboBox::new()
                .style(ComboStyle::DropDownList)
                .items(sizes)
                .with_selected(selected_size)
                .bounds(314, 32, 66, 21)
                .on_change(|row| Msg::Options(OptionsAction::Size(row))),
        );
        let elements = form.add_to(
            fonts,
            ListBox::new()
                .items(ELEMENTS.iter().map(|(name, _)| *name))
                .with_selected(0)
                .bounds(8, 68, 160, 130)
                .on_change(|row| Msg::Options(OptionsAction::Element(row))),
        );
        form.add_to(
            fonts,
            Label::new("Item foreground:").bounds(180, 68, 100, 14),
        );
        let foreground = form.add_to(
            fonts,
            ComboBox::new()
                .style(ComboStyle::DropDownList)
                .items(color_names.clone())
                .with_selected(color_index(state.elements[0].fg))
                .bounds(284, 64, 108, 21)
                .on_change(|row| Msg::Options(OptionsAction::Foreground(row))),
        );
        form.add_to(
            fonts,
            Label::new("Item background:").bounds(180, 96, 104, 14),
        );
        let background = form.add_to(
            fonts,
            ComboBox::new()
                .style(ComboStyle::DropDownList)
                .items(color_names)
                .with_selected(color_index(state.elements[0].bg))
                .bounds(284, 92, 108, 21)
                .on_change(|row| Msg::Options(OptionsAction::Background(row))),
        );
        let swatch = form.add_to(fonts, bevel::Canvas::new().bounds(180, 122, 212, 26));
        let bold = form.add_to(
            fonts,
            CheckBox::new("&Bold")
                .checked(state.elements[0].bold)
                .bounds(180, 154, 90, 17)
                .on_change(|checked| Msg::Options(OptionsAction::Bold(checked))),
        );
        form.add_to(
            fonts,
            Button::new("Use &Defaults")
                .bounds(8, 206, 104, 23)
                .on_click(Msg::Options(OptionsAction::UseDefaults)),
        );
        form.add_to(
            fonts,
            CheckBox::new("&Custom colours...")
                .bounds(180, 178, 150, 17)
                .on_change(|_| Msg::Options(OptionsAction::CustomForeground)),
        );
        let mut sample = Memo::new(SAMPLE).read_only(true).bounds(8, 236, 384, 92);
        if let Some(family) = families.get(selected_font) {
            sample = sample.font(family.font.clone()).font_size(state.font_size);
        }
        sample = sample.highlighter(highlighter(state));
        let sample = form.add_to(fonts, sample);

        let editor = form.add(
            Panel::new()
                .bevel_outer(bevel::Bevel::None)
                .bounds(area.0, area.1, area.2, area.3),
        );
        form.add_to(editor, Label::new("Display").bounds(8, 8, 80, 14));
        let line_numbers = form.add_to(
            editor,
            CheckBox::new("&Line numbers")
                .checked(state.line_numbers)
                .bounds(20, 28, 150, 17)
                .on_change(|checked| Msg::Options(OptionsAction::LineNumbers(checked))),
        );
        let word_wrap = form.add_to(
            editor,
            CheckBox::new("&Word wrap")
                .checked(state.word_wrap)
                .bounds(20, 50, 150, 17)
                .on_change(|checked| Msg::Options(OptionsAction::WordWrap(checked))),
        );
        form.add_to(editor, Label::new("Tab &size:").bounds(8, 80, 64, 14));
        let tab_size = form.add_to(
            editor,
            SpinEdit::new()
                .range(1, 16)
                .with_value(state.tab_size)
                .bounds(78, 76, 54, 21)
                .on_change(|value| Msg::Options(OptionsAction::TabSize(value))),
        );
        form.add_to(editor, Label::new("&Indent size:").bounds(8, 110, 72, 14));
        let indent_size = form.add_to(
            editor,
            SpinEdit::new()
                .range(1, 16)
                .with_value(state.indent_size)
                .bounds(86, 106, 54, 21)
                .on_change(|value| Msg::Options(OptionsAction::IndentSize(value))),
        );
        form.add_to(editor, Label::new("Tabs:").bounds(8, 142, 40, 14));
        let insert_spaces = form.add_to(
            editor,
            RadioButton::new("&Insert spaces")
                .checked(state.insert_spaces)
                .bounds(20, 160, 140, 17)
                .on_select(Msg::Options(OptionsAction::InsertSpaces(true))),
        );
        let keep_tabs = form.add_to(
            editor,
            RadioButton::new("&Keep tabs")
                .checked(!state.insert_spaces)
                .bounds(20, 182, 140, 17)
                .on_select(Msg::Options(OptionsAction::InsertSpaces(false))),
        );
        form.add_to(
            editor,
            Label::new("The tab size is applied to the code pane on OK.").bounds(8, 216, 330, 14),
        );

        let designer = form.add(
            Panel::new()
                .bevel_outer(bevel::Bevel::None)
                .bounds(area.0, area.1, area.2, area.3),
        );
        form.add_to(designer, Label::new("Layout").bounds(8, 8, 60, 14));
        form.add_to(designer, Label::new("&Grid size:").bounds(8, 34, 62, 14));
        let grid = form.add_to(
            designer,
            SpinEdit::new()
                .range(2, 32)
                .with_value(state.grid)
                .bounds(76, 30, 54, 21)
                .on_change(|value| Msg::Options(OptionsAction::Grid(value))),
        );
        let snap = form.add_to(
            designer,
            CheckBox::new("&Snap to grid")
                .checked(state.snap)
                .bounds(8, 62, 150, 17)
                .on_change(|checked| Msg::Options(OptionsAction::Snap(checked))),
        );
        form.add_to(
            designer,
            Label::new("The grid size and snapping drive the form designer.")
                .bounds(8, 94, 330, 14),
        );

        let placeholder_panel = form.add(
            Panel::new()
                .bevel_outer(bevel::Bevel::None)
                .bounds(area.0, area.1, area.2, area.3),
        );
        let placeholder = form.add_to(placeholder_panel, Label::new("").bounds(12, 12, 340, 20));

        form.add(
            Button::new("OK")
                .default(true)
                .modal_result(ModalResult::Ok)
                .bounds(347, 352, 75, 23),
        );
        form.add(
            Button::new("Cancel")
                .cancel(true)
                .modal_result(ModalResult::Cancel)
                .bounds(428, 352, 75, 23),
        );
        form.add(
            Button::new("&Help")
                .bounds(509, 352, 75, 23)
                .on_click(Msg::Status("Options Help")),
        );

        let mut dialog = Self {
            form: form_id,
            tree,
            pages: [general, fonts, editor, designer, placeholder_panel],
            placeholder,
            size,
            elements,
            foreground,
            background,
            swatch,
            bold,
            sample,
            line_numbers,
            word_wrap,
            tab_size,
            indent_size,
            insert_spaces,
            keep_tabs,
            grid,
            snap,
            families,
            state: state.clone(),
            selected: 0,
            page: Page::General,
            message: None,
        };
        dialog.set_page(Page::General, ui);
        dialog.refresh_fonts(ui);
        ui.focus(dialog.tree);
        dialog
    }

    pub fn form(&self) -> FormId {
        self.form
    }

    pub fn state(&self) -> &WorkbenchOptionsState {
        &self.state
    }

    #[cfg(all(test, not(target_arch = "wasm32")))]
    pub fn page(&self) -> Page {
        self.page
    }

    pub fn selected(&self) -> usize {
        self.selected
    }

    pub fn chosen_font(&self) -> Option<Font> {
        self.families
            .iter()
            .find(|family| family.name == self.state.font_family)
            .or_else(|| self.families.first())
            .map(|family| family.font.clone())
    }

    #[cfg(all(test, not(target_arch = "wasm32")))]
    pub fn tree(&self) -> Handle<TreeView<Msg>> {
        self.tree
    }

    #[cfg(all(test, not(target_arch = "wasm32")))]
    pub fn elements(&self) -> Handle<ListBox<Msg>> {
        self.elements
    }

    pub fn set_custom_color(&mut self, foreground: bool, color: Color, ui: &mut Ui<Msg>) {
        let style = &mut self.state.elements[self.selected];
        if foreground {
            style.fg = color;
        } else {
            style.bg = color;
        }
        self.refresh_fonts(ui);
    }

    pub fn handle(&mut self, action: OptionsAction, ui: &mut Ui<Msg>) {
        match action {
            OptionsAction::Tree(node) => self.select_tree(node, ui),
            OptionsAction::Page(index) => self.select_page(index, ui),
            OptionsAction::Tabbed(checked) => self.state.tabbed = checked,
            OptionsAction::ShowStatus(checked) => self.state.show_status = checked,
            OptionsAction::RecentFiles(value) => self.state.recent_files = value,
            OptionsAction::ShowStartPage(row) => {
                self.state.show_start_page = row != Some(1);
            }
            OptionsAction::Font(row) => {
                if let Some(family) = row.and_then(|row| self.families.get(row)) {
                    self.state.font_family = family.name.clone();
                    let (font, size) = (family.font.clone(), self.state.font_size);
                    if let Some(sample) = ui.get(self.sample) {
                        sample.set_font(font);
                        sample.set_font_size(size);
                    }
                }
            }
            OptionsAction::Size(row) => {
                let sizes = self.sample_sizes();
                if let Some(size) = row.and_then(|row| sizes.get(row)).copied() {
                    self.state.font_size = size;
                    if let Some(sample) = ui.get(self.sample) {
                        sample.set_font_size(size);
                    }
                }
            }
            OptionsAction::Element(row) => {
                if let Some(row) = row {
                    self.select_element(row, ui);
                }
            }
            OptionsAction::Foreground(row) => {
                if let Some(row) = row {
                    if row >= PALETTE.len() {
                        self.message = Some("Custom foreground: open the colour dialog".to_owned());
                    } else {
                        self.state.elements[self.selected].fg = PALETTE[row].1;
                        self.refresh_fonts(ui);
                    }
                }
            }
            OptionsAction::Background(row) => {
                if let Some(row) = row {
                    if row >= PALETTE.len() {
                        self.message = Some("Custom background: open the colour dialog".to_owned());
                    } else {
                        self.state.elements[self.selected].bg = PALETTE[row].1;
                        self.refresh_fonts(ui);
                    }
                }
            }
            OptionsAction::CustomForeground => {
                self.message = Some("custom foreground".to_owned());
            }
            OptionsAction::CustomBackground => {
                self.message = Some("custom background".to_owned());
            }
            OptionsAction::Bold(checked) => {
                self.state.elements[self.selected].bold = checked;
                self.refresh_fonts(ui);
            }
            OptionsAction::UseDefaults => {
                let defaults = WorkbenchOptionsState::default();
                self.state.elements = defaults.elements;
                self.state.font_family = defaults.font_family;
                self.state.font_size = defaults.font_size;
                self.refresh_fonts(ui);
            }
            OptionsAction::LineNumbers(checked) => self.state.line_numbers = checked,
            OptionsAction::WordWrap(checked) => self.state.word_wrap = checked,
            OptionsAction::TabSize(value) => self.state.tab_size = value,
            OptionsAction::IndentSize(value) => self.state.indent_size = value,
            OptionsAction::InsertSpaces(checked) => self.state.insert_spaces = checked,
            OptionsAction::Grid(value) => self.state.grid = value,
            OptionsAction::Snap(checked) => self.state.snap = checked,
        }
    }

    fn sample_sizes(&self) -> Vec<u16> {
        vec![8, 9, 10, 11, 12, 14, 16, 18, 20, 24]
    }

    fn select_tree(&mut self, node: Option<NodeId>, ui: &mut Ui<Msg>) {
        let Some(node) = node else {
            return;
        };
        let key = ui[self.tree].key(node).map(str::to_owned);
        let Some(key) = key else {
            return;
        };
        if let Some(tree) = ui.get(self.tree) {
            tree.set_selected(Some(node));
        }
        self.page = match page_key(&key) {
            Some(0) => Page::General,
            Some(1) => Page::Fonts,
            Some(2) => Page::AllLanguages,
            Some(3) => Page::Designer,
            _ => Page::Placeholder,
        };
        if self.page == Page::Placeholder {
            let label = TREE_LABELS
                .iter()
                .find(|(candidate, _)| *candidate == key)
                .map(|(_, label)| *label)
                .unwrap_or("Options");
            if let Some(placeholder) = ui.get(self.placeholder) {
                placeholder.set_caption(label);
            }
        }
        self.show_pages(ui);
    }

    fn select_page(&mut self, index: usize, ui: &mut Ui<Msg>) {
        self.page = match index {
            0 => Page::General,
            1 => Page::Fonts,
            2 => Page::AllLanguages,
            3 => Page::Designer,
            _ => Page::Placeholder,
        };
        self.show_pages(ui);
    }

    fn set_page(&mut self, page: Page, ui: &mut Ui<Msg>) {
        self.page = page;
        self.show_pages(ui);
    }

    fn show_pages(&mut self, ui: &mut Ui<Msg>) {
        let visible = [
            self.page == Page::General,
            self.page == Page::Fonts,
            self.page == Page::AllLanguages,
            self.page == Page::Designer,
            self.page == Page::Placeholder,
        ];
        for (handle, visible) in self.pages.iter().copied().zip(visible) {
            if let Some(page) = ui.get(handle) {
                page.set_visible(visible);
            }
        }
    }

    fn select_element(&mut self, row: usize, ui: &mut Ui<Msg>) {
        if row >= ELEMENTS.len() {
            return;
        }
        self.selected = row;
        self.refresh_fonts(ui);
    }

    fn refresh_fonts(&mut self, ui: &mut Ui<Msg>) {
        let style = self.state.elements[self.selected];
        if let Some(foreground) = ui.get(self.foreground) {
            foreground.set_selected(Some(color_index(style.fg)));
        }
        if let Some(background) = ui.get(self.background) {
            background.set_selected(Some(color_index(style.bg)));
        }
        if let Some(bold) = ui.get(self.bold) {
            bold.set_checked(style.bold);
        }
        if let Some(elements) = ui.get(self.elements) {
            elements.set_selected(Some(self.selected));
        }
        if let Some(sample) = ui.get(self.sample) {
            sample.set_highlighter(Some(highlighter(&self.state)));
        }
        if let Some(swatch) = ui.get(self.swatch) {
            let (fg, bg) = (style.fg, style.bg);
            swatch.draw(move |drawing| {
                drawing.fill_rect(bevel::Rect::new(0, 0, 212, 26), bg);
                drawing.text(bevel::Point::new(4, 6), "Sample text", fg);
            });
        }
        if let Some(size) = ui.get(self.size) {
            let index = self
                .sample_sizes()
                .iter()
                .position(|size| *size == self.state.font_size);
            size.set_selected(index);
        }
        if let Some(tab) = ui.get(self.tab_size) {
            tab.set_value(self.state.tab_size);
        }
        if let Some(indent) = ui.get(self.indent_size) {
            indent.set_value(self.state.indent_size);
        }
        if let Some(line_numbers) = ui.get(self.line_numbers) {
            line_numbers.set_checked(self.state.line_numbers);
        }
        if let Some(word_wrap) = ui.get(self.word_wrap) {
            word_wrap.set_checked(self.state.word_wrap);
        }
        if let Some(grid) = ui.get(self.grid) {
            grid.set_value(self.state.grid);
        }
        if let Some(snap) = ui.get(self.snap) {
            snap.set_checked(self.state.snap);
        }
        if let Some(insert) = ui.get(self.insert_spaces) {
            insert.set_checked(self.state.insert_spaces);
        }
        if let Some(keep) = ui.get(self.keep_tabs) {
            keep.set_checked(!self.state.insert_spaces);
        }
    }
}

/// Builds the category tree and selects Environment > General.
fn build_tree(ui: &mut Ui<Msg>, tree: Handle<TreeView<Msg>>) {
    let root =
        |ui: &mut Ui<Msg>, key: &str, label: &str| ui[tree].add_root(TreeNode::new(label).key(key));
    let add_group = |ui: &mut Ui<Msg>, key: &str, label: &str, leaves: &[(&str, &str)]| {
        let group = root(ui, key, label);
        for (key, label) in leaves {
            ui[tree].add_child(group, TreeNode::new(*label).key(*key));
        }
        ui[tree].expand(group);
    };
    add_group(ui, "environment", "Environment", &ENVIRONMENT);
    add_group(ui, "source_control", "Source Control", &[]);
    add_group(ui, "text_editor", "Text Editor", &TEXT_EDITOR);
    add_group(ui, "debugging", "Debugging", &DEBUGGING);
    add_group(ui, "html_designer", "HTML Designer", &HTML_DESIGNER);
    add_group(ui, "projects", "Projects", &PROJECTS);
    add_group(
        ui,
        "windows_forms",
        "Windows Forms Designer",
        &WINDOWS_FORMS,
    );
    if let Some(node) = ui[tree].find("general") {
        ui[tree].set_selected(Some(node));
    }
}

/// A status line the dialog wants the app to show (the custom-colour choices).
pub fn take_message(dialog: &mut OptionsDialog) -> Option<String> {
    dialog.message.take()
}

fn page_key(key: &str) -> Option<usize> {
    match key {
        "general" => Some(0),
        "fonts" => Some(1),
        "all_languages" => Some(2),
        "forms_general" => Some(3),
        _ => None,
    }
}

/// Every leaf's key and caption, for the placeholder pages.
pub const TREE_LABELS: [(&str, &str); 20] = [
    ("general", "General"),
    ("documents", "Documents"),
    ("dynamic_help", "Dynamic Help"),
    ("fonts", "Fonts and Colors"),
    ("help", "Help"),
    ("international", "International Settings"),
    ("keyboard", "Keyboard"),
    ("projects_solutions", "Projects and Solutions"),
    ("task_list", "Task List"),
    ("web_browser", "Web Browser"),
    ("all_languages", "All Languages"),
    ("csharp", "C#"),
    ("debugging_general", "General"),
    ("debugging_just_my_code", "Just-In-Time"),
    ("html_general", "General"),
    ("html_validation", "Validation"),
    ("projects_general", "General"),
    ("projects_build", "Build and Run"),
    ("forms_general", "General"),
    ("forms_data", "Data"),
];

const SAMPLE: &str =
    "// a comment\npublic void Paint(int count) {\n    if (count > 42) return \"wide\";\n}\n";

fn color_index(color: Color) -> usize {
    PALETTE
        .iter()
        .position(|(_, candidate)| *candidate == color)
        .unwrap_or(0)
}

pub fn highlighter(state: &WorkbenchOptionsState) -> Highlighter {
    let state = state.clone();
    Box::new(move |line: &str, spans: &mut Vec<Span>| {
        let chars: Vec<char> = line.chars().collect();
        let mut i = 0;
        while i < chars.len() {
            let c = chars[i];
            if c == '/' && chars.get(i + 1) == Some(&'/') {
                push(spans, i, chars.len(), &state, Element::Comment);
                break;
            }
            if c == '"' || c == '\'' {
                let quote = c;
                let start = i;
                i += 1;
                while i < chars.len() {
                    if chars[i] == '\\' {
                        i += 2;
                        continue;
                    }
                    if chars[i] == quote {
                        i += 1;
                        break;
                    }
                    i += 1;
                }
                push(spans, start, i.min(chars.len()), &state, Element::String);
                continue;
            }
            if c.is_ascii_digit() {
                let start = i;
                while i < chars.len() && (chars[i].is_ascii_alphanumeric() || chars[i] == '.') {
                    i += 1;
                }
                push(spans, start, i, &state, Element::Number);
                continue;
            }
            if c.is_ascii_alphabetic() || c == '_' {
                let start = i;
                while i < chars.len() && (chars[i].is_ascii_alphanumeric() || chars[i] == '_') {
                    i += 1;
                }
                let word: String = chars[start..i].iter().collect();
                if crate::CS_KEYWORDS.contains(&word.as_str()) {
                    push(spans, start, i, &state, Element::Keyword);
                }
                continue;
            }
            if "{}()[];,+-*/=<>!&|.".contains(c) {
                push(spans, i, i + 1, &state, Element::Operator);
            }
            i += 1;
        }
    })
}

fn push(
    spans: &mut Vec<Span>,
    start: usize,
    end: usize,
    state: &WorkbenchOptionsState,
    element: Element,
) {
    let style = state.element(element);
    let mut span = Span::new(start, end, style.fg);
    if style.bold {
        span = span.bold();
    }
    spans.push(span);
}
