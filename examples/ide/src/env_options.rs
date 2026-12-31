//! Bevel Studio's Tools → Environment Options dialog, Editor page: the C++Builder-era
//! editor setup with a Display tab (face, size, gutter, right margin) and a Colors tab
//! (element list, 16-colour foreground/background grid, weight flags and a live sample).
//!
//! The dialog edits a copy of [`EditorOptionsState`]; the app applies it to the real code
//! Memos and their highlighter only after OK.

use bevel::{
    Align, Button, CheckBox, Color, ComboBox, ComboStyle, Font, FontFamily, FormId, Handle,
    Highlighter, Label, ListBox, Memo, ModalResult, PageControl, Span, SpinEdit, TabSheet, Ui,
};

use crate::Msg;

/// The editable elements, in the list's order.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Element {
    Whitespace = 0,
    Comment,
    Reserved,
    String,
    Number,
    Symbol,
    Plain,
}

pub const ELEMENTS: [(&str, Element); 7] = [
    ("Whitespace", Element::Whitespace),
    ("Comment", Element::Comment),
    ("Reserved word", Element::Reserved),
    ("String", Element::String),
    ("Number", Element::Number),
    ("Symbol", Element::Symbol),
    ("Plain text", Element::Plain),
];

/// The 16-colour VGA/Windows palette the editor's colour grid shows. Original colour values,
/// not a copied palette bitmap.
pub const PALETTE: [Color; 16] = [
    Color::rgb(0x000000),
    Color::rgb(0x800000),
    Color::rgb(0x008000),
    Color::rgb(0x808000),
    Color::rgb(0x000080),
    Color::rgb(0x800080),
    Color::rgb(0x008080),
    Color::rgb(0xc0c0c0),
    Color::rgb(0x808080),
    Color::rgb(0xff0000),
    Color::rgb(0x00ff00),
    Color::rgb(0xffff00),
    Color::rgb(0x0000ff),
    Color::rgb(0xff00ff),
    Color::rgb(0x00ffff),
    Color::rgb(0xffffff),
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ElementStyle {
    pub fg: Color,
    pub bg: Color,
    pub bold: bool,
    pub italic: bool,
    pub underline: bool,
}

impl ElementStyle {
    const fn new(fg: Color, bold: bool) -> Self {
        Self {
            fg,
            bg: Color::rgb(0xffffff),
            bold,
            italic: false,
            underline: false,
        }
    }
}

/// The editor settings the dialog edits and the app applies.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EditorOptionsState {
    pub font_family: String,
    pub font_size: u16,
    pub gutter: bool,
    pub right_margin: bool,
    pub margin_column: i32,
    pub elements: [ElementStyle; 7],
}

impl Default for EditorOptionsState {
    fn default() -> Self {
        Self {
            font_family: "bevel Mono".to_owned(),
            font_size: 10,
            gutter: true,
            right_margin: false,
            margin_column: 80,
            elements: [
                ElementStyle::new(Color::rgb(0x000000), false),
                ElementStyle::new(Color::rgb(0x008000), false),
                ElementStyle::new(Color::rgb(0x000080), true),
                ElementStyle::new(Color::rgb(0x000080), false),
                ElementStyle::new(Color::rgb(0x000000), false),
                ElementStyle::new(Color::rgb(0x000000), false),
                ElementStyle::new(Color::rgb(0x000000), false),
            ],
        }
    }
}

impl EditorOptionsState {
    pub fn element(&self, element: Element) -> ElementStyle {
        self.elements[element as usize]
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EditorOptionsAction {
    Page(usize),
    Font(Option<usize>),
    Size(i32),
    Gutter(bool),
    Margin(bool),
    MarginColumn(i32),
    Element(Option<usize>),
    Foreground(usize),
    Background(usize),
    Bold(bool),
    Italic(bool),
    Underline(bool),
}

pub struct EnvironmentOptionsDialog {
    form: FormId,
    pages: Handle<PageControl<Msg>>,
    fonts: Handle<ComboBox<Msg>>,
    size: Handle<SpinEdit<Msg>>,
    gutter: Handle<CheckBox<Msg>>,
    margin: Handle<CheckBox<Msg>>,
    margin_column: Handle<SpinEdit<Msg>>,
    elements: Handle<ListBox<Msg>>,
    grid: Handle<bevel::Canvas<Msg>>,
    bold: Handle<CheckBox<Msg>>,
    italic: Handle<CheckBox<Msg>>,
    underline: Handle<CheckBox<Msg>>,
    sample: Handle<Memo<Msg>>,
    families: Vec<FontFamily>,
    state: EditorOptionsState,
    selected: usize,
    page: usize,
}

impl EnvironmentOptionsDialog {
    pub fn show(
        ui: &mut Ui<Msg>,
        owner: FormId,
        state: &EditorOptionsState,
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
        let names: Vec<String> = families.iter().map(|family| family.name.clone()).collect();
        let selected_font = families
            .iter()
            .position(|family| family.name == state.font_family)
            .unwrap_or(0);

        let mut form = ui
            .form()
            .caption("Environment Options")
            .size(526, 436)
            .border(bevel::BorderStyle::Dialog)
            .modal(owner)
            .centered()
            .help(true)
            .on_result(Msg::EditorOptionsResult);
        let form_id = form.id();

        let pages = form.add(
            PageControl::new()
                .bounds(6, 6, 512, 378)
                .on_change(|page| Msg::EditorOptions(EditorOptionsAction::Page(page))),
        );

        // Display.
        let display = form.add_to(pages, TabSheet::new("Display"));
        let page = form.add_to(display, plain_page());
        form.add_to(page, Label::new("&Editor font:").bounds(12, 12, 78, 14));
        let fonts = form.add_to(
            page,
            ComboBox::new()
                .style(ComboStyle::DropDownList)
                .items(names)
                .with_selected(selected_font)
                .bounds(96, 8, 220, 21)
                .on_change(|row| Msg::EditorOptions(EditorOptionsAction::Font(row))),
        );
        form.add_to(page, Label::new("&Size:").bounds(328, 12, 32, 14));
        let size = form.add_to(
            page,
            SpinEdit::new()
                .range(6, 72)
                .with_value(i32::from(state.font_size))
                .bounds(364, 8, 54, 21)
                .on_change(|value| Msg::EditorOptions(EditorOptionsAction::Size(value))),
        );
        form.add_to(
            page,
            Label::new("The face is used by every code pane.").bounds(12, 36, 300, 14),
        );
        form.add_to(
            page,
            bevel::GroupBox::new("Display").bounds(12, 66, 480, 120),
        );
        let gutter = form.add_to(
            page,
            CheckBox::new("&Line number gutter")
                .checked(state.gutter)
                .bounds(24, 86, 180, 17)
                .on_change(|checked| Msg::EditorOptions(EditorOptionsAction::Gutter(checked))),
        );
        let margin = form.add_to(
            page,
            CheckBox::new("Right &margin")
                .checked(state.right_margin)
                .bounds(24, 110, 120, 17)
                .on_change(|checked| Msg::EditorOptions(EditorOptionsAction::Margin(checked))),
        );
        form.add_to(page, Label::new("Column:").bounds(150, 113, 46, 14));
        let margin_column = form.add_to(
            page,
            SpinEdit::new()
                .range(20, 500)
                .with_value(state.margin_column)
                .bounds(198, 108, 64, 21)
                .on_change(|value| Msg::EditorOptions(EditorOptionsAction::MarginColumn(value))),
        );
        form.add_to(
            page,
            Label::new("The right margin is a guide only in this demo.").bounds(24, 140, 360, 14),
        );

        // Colors.
        let colors = form.add_to(pages, TabSheet::new("Colors"));
        let page = form.add_to(colors, plain_page());
        let elements = form.add_to(
            page,
            ListBox::new()
                .items(ELEMENTS.iter().map(|(name, _)| *name))
                .with_selected(0)
                .bounds(8, 8, 140, 248)
                .on_change(|row| Msg::EditorOptions(EditorOptionsAction::Element(row))),
        );
        form.add_to(page, Label::new("Foreground").bounds(160, 8, 90, 14));
        form.add_to(page, Label::new("Background").bounds(160, 30, 90, 14));
        let grid = form.add_to(
            page,
            bevel::Canvas::new()
                .bounds(160, 48, 246, 42)
                .on_mouse(|event| match event.kind {
                    bevel::MouseKind::Down(bevel::MouseButton::Left) => {
                        Some(Msg::EditorOptions(grid_action(event.position)))
                    }
                    _ => None,
                }),
        );
        let bold = form.add_to(
            page,
            CheckBox::new("&Bold")
                .checked(state.elements[0].bold)
                .bounds(160, 98, 70, 17)
                .on_change(|checked| Msg::EditorOptions(EditorOptionsAction::Bold(checked))),
        );
        let italic = form.add_to(
            page,
            CheckBox::new("&Italic")
                .checked(state.elements[0].italic)
                .bounds(232, 98, 70, 17)
                .on_change(|checked| Msg::EditorOptions(EditorOptionsAction::Italic(checked))),
        );
        let underline = form.add_to(
            page,
            CheckBox::new("&Underline")
                .checked(state.elements[0].underline)
                .bounds(304, 98, 90, 17)
                .on_change(|checked| Msg::EditorOptions(EditorOptionsAction::Underline(checked))),
        );
        let mut sample = Memo::new(SAMPLE)
            .read_only(true)
            .want_tab(true)
            .bounds(160, 124, 344, 190);
        if let Some(family) = families.get(selected_font) {
            sample = sample.font(family.font.clone()).font_size(state.font_size);
        }
        sample = sample.highlighter(highlighter(state));
        let sample = form.add_to(page, sample);

        form.add(
            Button::new("OK")
                .default(true)
                .modal_result(ModalResult::Ok)
                .bounds(247, 390, 75, 23),
        );
        form.add(
            Button::new("Cancel")
                .cancel(true)
                .modal_result(ModalResult::Cancel)
                .bounds(328, 390, 75, 23),
        );
        form.add(
            Button::new("&Help")
                .bounds(409, 390, 75, 23)
                .on_click(Msg::Status("Environment Options Help")),
        );

        let mut dialog = Self {
            form: form_id,
            pages,
            fonts,
            size,
            gutter,
            margin,
            margin_column,
            elements,
            grid,
            bold,
            italic,
            underline,
            sample,
            families,
            state: state.clone(),
            selected: 0,
            page: 0,
        };
        dialog.refresh_colors(ui);
        ui.focus(dialog.elements);
        dialog
    }

    pub fn form(&self) -> FormId {
        self.form
    }

    pub fn state(&self) -> &EditorOptionsState {
        &self.state
    }

    #[cfg(all(test, not(target_arch = "wasm32")))]
    pub fn page(&self) -> usize {
        self.page
    }

    #[cfg(all(test, not(target_arch = "wasm32")))]
    pub fn selected(&self) -> usize {
        self.selected
    }

    /// The pending face, for applying on OK.
    pub fn chosen_font(&self) -> Option<Font> {
        self.families
            .iter()
            .find(|family| family.name == self.state.font_family)
            .or_else(|| self.families.first())
            .map(|family| family.font.clone())
    }

    #[cfg(all(test, not(target_arch = "wasm32")))]
    pub fn grid(&self) -> Handle<bevel::Canvas<Msg>> {
        self.grid
    }

    #[cfg(all(test, not(target_arch = "wasm32")))]
    pub fn elements(&self) -> Handle<ListBox<Msg>> {
        self.elements
    }

    pub fn handle(&mut self, action: EditorOptionsAction, ui: &mut Ui<Msg>) {
        match action {
            EditorOptionsAction::Page(page) => self.set_page(page, ui),
            EditorOptionsAction::Font(row) => {
                if let Some(family) = row.and_then(|row| self.families.get(row)) {
                    self.state.font_family = family.name.clone();
                    let (font, size) = (family.font.clone(), self.state.font_size);
                    if let Some(sample) = ui.get(self.sample) {
                        sample.set_font(font);
                        sample.set_font_size(size);
                    }
                }
            }
            EditorOptionsAction::Size(value) => {
                self.state.font_size = value.clamp(6, 72) as u16;
                if let Some(sample) = ui.get(self.sample) {
                    sample.set_font_size(self.state.font_size);
                }
            }
            EditorOptionsAction::Gutter(checked) => self.state.gutter = checked,
            EditorOptionsAction::Margin(checked) => self.state.right_margin = checked,
            EditorOptionsAction::MarginColumn(value) => self.state.margin_column = value,
            EditorOptionsAction::Element(row) => {
                if let Some(row) = row {
                    self.select_element(row, ui);
                }
            }
            EditorOptionsAction::Foreground(index) => {
                self.set_color(index, true, ui);
            }
            EditorOptionsAction::Background(index) => {
                self.set_color(index, false, ui);
            }
            EditorOptionsAction::Bold(checked) => self.set_bold(checked, ui),
            EditorOptionsAction::Italic(checked) => {
                self.state.elements[self.selected].italic = checked;
                self.refresh_colors(ui);
            }
            EditorOptionsAction::Underline(checked) => {
                self.state.elements[self.selected].underline = checked;
                self.refresh_colors(ui);
            }
        }
    }

    fn set_page(&mut self, page: usize, ui: &mut Ui<Msg>) {
        if page > 1 {
            return;
        }
        self.page = page;
        if let Some(control) = ui.get(self.pages) {
            control.set_selected_index(page);
        }
    }

    fn select_element(&mut self, row: usize, ui: &mut Ui<Msg>) {
        if row >= ELEMENTS.len() {
            return;
        }
        self.selected = row;
        let style = self.state.elements[row];
        if let Some(bold) = ui.get(self.bold) {
            bold.set_checked(style.bold);
        }
        if let Some(italic) = ui.get(self.italic) {
            italic.set_checked(style.italic);
        }
        if let Some(underline) = ui.get(self.underline) {
            underline.set_checked(style.underline);
        }
        self.refresh_colors(ui);
    }

    fn set_color(&mut self, index: usize, foreground: bool, ui: &mut Ui<Msg>) {
        let Some(color) = PALETTE.get(index).copied() else {
            return;
        };
        let style = &mut self.state.elements[self.selected];
        if foreground {
            style.fg = color;
        } else {
            style.bg = color;
        }
        self.refresh_colors(ui);
    }

    fn set_bold(&mut self, checked: bool, ui: &mut Ui<Msg>) {
        self.state.elements[self.selected].bold = checked;
        self.refresh_colors(ui);
    }

    /// Redraws the swatch grid and re-colours the live sample from the pending state.
    fn refresh_colors(&mut self, ui: &mut Ui<Msg>) {
        let state = self.state.clone();
        let selected = self.selected;
        if let Some(grid) = ui.get(self.grid) {
            grid.draw(move |drawing| {
                let current = state.elements[selected];
                for (index, color) in PALETTE.iter().enumerate() {
                    let x = 2 + (index as i32 % 16) * 15;
                    let y = 2 + (index as i32 / 16) * 20;
                    let chosen = if index == position(&current.fg) {
                        Some(true)
                    } else if index == position(&current.bg) {
                        Some(false)
                    } else {
                        None
                    };
                    drawing.fill_rect(bevel::Rect::new(x, y, 13, 16), *color);
                    let border = match chosen {
                        Some(true) => Color::rgb(0xff0000),
                        Some(false) => Color::rgb(0x0000ff),
                        None => Color::rgb(0x808080),
                    };
                    drawing.frame_rect(bevel::Rect::new(x, y, 13, 16), border);
                }
            });
        }
        if let Some(sample) = ui.get(self.sample) {
            sample.set_highlighter(Some(highlighter(&self.state)));
        }
        if let Some(elements) = ui.get(self.elements) {
            elements.set_selected(Some(self.selected));
        }
        if let Some(size) = ui.get(self.size) {
            size.set_value(i32::from(self.state.font_size));
        }
        if let Some(gutter) = ui.get(self.gutter) {
            gutter.set_checked(self.state.gutter);
        }
        if let Some(margin) = ui.get(self.margin) {
            margin.set_checked(self.state.right_margin);
        }
        if let Some(column) = ui.get(self.margin_column) {
            column.set_value(self.state.margin_column);
        }
        if let Some(fonts) = ui.get(self.fonts) {
            let index = self
                .families
                .iter()
                .position(|family| family.name == self.state.font_family);
            fonts.set_selected(index);
        }
        // Repainting the grid is enough; a redraw of the form happens after the message.
        let _ = ui;
    }
}

fn plain_page() -> bevel::Panel {
    bevel::Panel::new()
        .bevel_outer(bevel::Bevel::None)
        .align(Align::Client)
}

/// The sample text: one line for each element kind.
const SAMPLE: &str =
    "// a comment\nvoid Paint(int count) {\n    if (count > 42) return \"wide\";\n}\n";

fn position(color: &Color) -> usize {
    PALETTE
        .iter()
        .position(|candidate| candidate == color)
        .unwrap_or(usize::MAX)
}

/// Maps a pointer inside the swatch grid to a foreground or background colour index.
fn grid_action(point: bevel::Point) -> EditorOptionsAction {
    let column = ((point.x - 2).div_euclid(15)).clamp(0, 15) as usize;
    let row = ((point.y - 2).div_euclid(20)).clamp(0, 1) as usize;
    let index = row * 16 + column;
    if row == 0 {
        EditorOptionsAction::Foreground(index)
    } else {
        EditorOptionsAction::Background(index)
    }
}

/// Builds the highlighter the editor panes use, from the given element colours.
pub fn highlighter(state: &EditorOptionsState) -> Highlighter {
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
            if c == '/' && chars.get(i + 1) == Some(&'*') {
                let start = i;
                i += 2;
                while i + 1 < chars.len() && !(chars[i] == '*' && chars[i + 1] == '/') {
                    i += 1;
                }
                i = (i + 2).min(chars.len());
                push(spans, start, i, &state, Element::Comment);
                continue;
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
                if crate::CPP_KEYWORDS.contains(&word.as_str()) {
                    push(spans, start, i, &state, Element::Reserved);
                }
                continue;
            }
            if c.is_whitespace() {
                let start = i;
                while i < chars.len() && chars[i].is_whitespace() {
                    i += 1;
                }
                push(spans, start, i, &state, Element::Whitespace);
                continue;
            }
            if "{}()[];,+-*/=<>!&|.".contains(c) {
                push(spans, i, i + 1, &state, Element::Symbol);
            }
            i += 1;
        }
    })
}

fn push(
    spans: &mut Vec<Span>,
    start: usize,
    end: usize,
    state: &EditorOptionsState,
    element: Element,
) {
    let style = state.element(element);
    let mut span = Span::new(start, end, style.fg);
    if style.bold {
        span = span.bold();
    }
    spans.push(span);
}
