//! Bevel Write: a 2002-era rich-text word processor built from bevel's widgets.
//!
//! The window follows the stock Windows XP/Vista word processor's measurements (a 28 px
//! toolbar, a 28 px format bar, a 19 px ruler with 96 px inches and 12 px eighth ticks, a
//! sunken page view and a 20 px status bar). The menus, glyphs, text and sample memo are
//! original; no Microsoft name, icon or bitmap is used.

mod editor;
mod glyphs;

use bevel::{
    Align, Application, Bevel, BorderStyle, Button, Canvas, Color, ComboBox, ComboStyle,
    DroppedFile, Edit, FindAction, FindDialog, FindDialogOptions, FindDirection, FindRequest, Font,
    FontChoice, FormId, Handle, Key, KeyEvent, Label, ListBox, LockKeys, Menu, MenuItem,
    ModalResult, MouseButton, MouseEvent, MouseKind, Panel, Point, RadioButton, Rect, Shortcut,
    Size, StatusBar, StatusPanel, Theme, ToolBar, ToolButton, Ui, find_next,
};
use editor::{
    Align as TextAlign, Bullet, Document, FACE_CAPTION, FACE_MONO, FACE_UI, FACE_XP, Face, INCH,
    MARGIN, PAGE_BORDER, Pos, RULER_HEIGHT, Selection, Style,
};
use glyphs::icon;

/// The Classic and XP dialog face, embedded so the demo starts even without
/// `crates/bevel-fonts/fonts` on disk.
const UI_FONT: &[u8] = include_bytes!("../../../crates/bevel-fonts/fonts/bevel-classic-sans.bvf");

/// The point sizes the format bar offers, from the Font dialog's small-size list.
const SIZES: [u16; 14] = [8, 9, 10, 11, 12, 14, 16, 18, 20, 22, 24, 28, 32, 36];

/// Toolbar cell width and the separator width measured from the XP capture.
const TOOL_BUTTON: i32 = 23;
const SEPARATOR: i32 = 8;
/// Format bar positions, measured in XP content pixels.
#[path = "../../shared/app_icons.rs"]
mod app_icons;

const FONT_COMBO: Rect = Rect::new(4, 3, 160, 21);
const SIZE_COMBO: Rect = Rect::new(172, 3, 50, 21);
const SCRIPT_COMBO: Rect = Rect::new(230, 3, 120, 21);
const TOGGLE_BAR: Point = Point::new(360, 3);
const TOGGLE_WIDTH: i32 = 103;
const ALIGN_BAR: Point = Point::new(460, 3);
const ALIGN_WIDTH: i32 = 69;
const BULLET_BAR: Point = Point::new(536, 3);
const BULLET_WIDTH: i32 = 23;

/// The themes the editor can wear. Classic is the default so the first frame and its
/// snapshot are Classic.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ThemeChoice {
    Classic,
    Xp,
    Vista,
}

impl ThemeChoice {
    pub fn name(self) -> &'static str {
        match self {
            Self::Classic => "Classic",
            Self::Xp => "XP",
            Self::Vista => "Vista",
        }
    }

    fn build(self) -> Theme {
        match self {
            Self::Classic => Theme::classic(),
            Self::Xp => Theme::try_xp().expect("the embedded XP theme loads"),
            Self::Vista => Theme::try_vista().expect("the embedded Vista theme loads"),
        }
    }

    fn next(self) -> Self {
        match self {
            Self::Classic => Self::Xp,
            Self::Xp => Self::Vista,
            Self::Vista => Self::Classic,
        }
    }
}

/// The toolbar's commands.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tool {
    New,
    Open,
    Save,
    Print,
    Preview,
    Find,
    Cut,
    Copy,
    Paste,
    Undo,
    Date,
}

/// The fixed clock the demo's date dialog inserts from. Keeping it fixed makes the sample
/// and the snapshots deterministic; the date is the day the sample memo was written.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DateParts {
    pub year: i32,
    pub month: u32,
    pub day: u32,
    pub hour: u32,
    pub minute: u32,
}

impl Default for DateParts {
    fn default() -> Self {
        Self {
            year: 2026,
            month: 12,
            day: 14,
            hour: 9,
            minute: 30,
        }
    }
}

/// The stock formats in the Date and Time dialog.
const DATE_FORMATS: [&str; 8] = [
    "%d %B %Y",
    "%d %B, %Y",
    "%A, %d %B %Y",
    "%m/%d/%Y",
    "%d/%m/%Y",
    "%H:%M",
    "%H:%M:%S",
    "%d %B %Y %H:%M",
];

fn month_name(month: u32) -> &'static str {
    const NAMES: [&str; 12] = [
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
    NAMES[(month as usize).clamp(1, 12) - 1]
}

fn weekday_name(year: i32, month: u32, day: u32) -> &'static str {
    // Zeller's congruence, for the demo's fixed clock and any test date.
    let (mut y, m) = (year, month as i32);
    if m < 3 {
        y -= 1;
    }
    let k = y.rem_euclid(100);
    let j = y.div_euclid(100);
    let m = if m < 3 { m + 12 } else { m };
    let h = (day as i32 + (13 * (m + 1)) / 5 + k + k / 4 + j / 4 + 5 * j).rem_euclid(7);
    match h {
        0 => "Saturday",
        1 => "Sunday",
        2 => "Monday",
        3 => "Tuesday",
        4 => "Wednesday",
        5 => "Thursday",
        _ => "Friday",
    }
}

fn format_date(parts: DateParts, format: &str) -> String {
    let mut out = String::new();
    let mut chars = format.chars().peekable();
    while let Some(ch) = chars.next() {
        if ch != '%' {
            out.push(ch);
            continue;
        }
        match chars.next() {
            Some('d') => out.push_str(&format!("{:02}", parts.day)),
            Some('m') => out.push_str(&format!("{:02}", parts.month)),
            Some('Y') => out.push_str(&parts.year.to_string()),
            Some('H') => out.push_str(&format!("{:02}", parts.hour)),
            Some('M') => out.push_str(&format!("{:02}", parts.minute)),
            Some('S') => out.push_str("00"),
            Some('B') => out.push_str(month_name(parts.month)),
            Some('A') => out.push_str(weekday_name(parts.year, parts.month, parts.day)),
            Some(other) => {
                out.push('%');
                out.push(other);
            }
            None => out.push('%'),
        }
    }
    out
}

/// Messages are user actions only; programmatic setters stay silent (DESIGN.md §3).
#[derive(Debug, Clone, PartialEq)]
pub enum Msg {
    Tool(Tool),
    NewDocument,
    Open,
    Save,
    SaveAs,
    Print,
    Preview,
    PageSetup,
    Undo,
    Cut,
    Copy,
    Paste,
    PasteSpecial,
    SelectAll,
    ShowFind,
    ShowReplace,
    Find(FindAction),
    Replace(FindAction),
    FindNext,
    ToggleToolbar,
    ToggleFormatBar,
    ToggleRuler,
    ToggleStatus,
    LockKeys(LockKeys),
    FilesDropped(Vec<DroppedFile>),
    Theme(ThemeChoice),
    NextTheme,
    ShowFont,
    FontPicked(FontChoice),
    ShowParagraph,
    ParagraphDone(ModalResult),
    ShowTabs,
    TabsDone(ModalResult),
    TabsPicked(Option<usize>),
    TabsSet,
    TabsClear,
    TabsClearAll,
    ShowDate,
    DateDone(ModalResult),
    ShowBullets,
    BulletsDone(ModalResult),
    SetAlign(TextAlign),
    ToggleBold,
    ToggleItalic,
    ToggleUnderline,
    ToggleBullets,
    SetColor(Color),
    FacePicked(Option<usize>),
    SizePicked(Option<usize>),
    ScriptPicked(Option<usize>),
    RulerMouse(MouseEvent),
    RulerResize(Size),
    EditorMouse(MouseEvent),
    EditorKey(KeyEvent),
    EditorResize(Size),
    Object,
    About,
    Help,
    Exit,
    Ignore,
}

/// Which ruler marker is being dragged.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Drag {
    First,
    Left,
    Right,
}

struct ParagraphDialog {
    left: Handle<Edit<Msg>>,
    right: Handle<Edit<Msg>>,
    first: Handle<Edit<Msg>>,
    alignment: [Handle<RadioButton<Msg>>; 3],
    /// The OK button, clicked by the harness tests.
    #[allow(dead_code)]
    ok: Handle<Button<Msg>>,
}

struct TabsDialog {
    list: Handle<ListBox<Msg>>,
    edit: Handle<Edit<Msg>>,
    tabs: Vec<i32>,
}

struct DateDialog {
    list: Handle<ListBox<Msg>>,
    formats: Vec<String>,
    /// The OK button, clicked by the harness tests.
    #[allow(dead_code)]
    ok: Handle<Button<Msg>>,
}

struct BulletsDialog {
    list: Handle<ListBox<Msg>>,
    styles: Vec<Bullet>,
}

pub struct WriteApp {
    main: FormId,
    toolbar_panel: Handle<Panel>,
    toolbar_edge: Handle<Canvas<Msg>>,
    standard: Handle<ToolBar<Msg>>,
    format_panel: Handle<Panel>,
    format_edge: Handle<Canvas<Msg>>,
    ruler_panel: Handle<Panel>,
    toggles: Handle<ToolBar<Msg>>,
    alignment: Handle<ToolBar<Msg>>,
    bullet_button: Handle<ToolBar<Msg>>,
    font_combo: Handle<ComboBox<Msg>>,
    size_combo: Handle<ComboBox<Msg>>,
    script_combo: Handle<ComboBox<Msg>>,
    ruler: Handle<Canvas<Msg>>,
    page: Handle<Canvas<Msg>>,
    status: Handle<StatusBar<Msg>>,
    faces: Vec<Face>,
    doc: Document,
    clipboard: String,
    sel: Selection,
    typing: Style,
    layout: Option<editor::Layout>,
    page_size: Size,
    ruler_width: i32,
    undo: Vec<(Document, Selection)>,
    /// Whether the last edit was a run of typing that the next character joins.
    typing_run: bool,
    drag: Option<Drag>,
    dragging_text: bool,
    find: Option<FindDialog<Msg>>,
    replace: Option<FindDialog<Msg>>,
    font_form: Option<FormId>,
    last_find: Option<FindRequest>,
    paragraph: Option<ParagraphDialog>,
    tabs: Option<TabsDialog>,
    date: Option<DateDialog>,
    bullets: Option<BulletsDialog>,
    message: String,
    clock: DateParts,
    show_toolbar: bool,
    show_format: bool,
    show_ruler: bool,
    show_status: bool,
    theme: ThemeChoice,
}

impl WriteApp {
    /// The lock-key indicators in the status bar.
    fn apply_lock_keys(&mut self, locks: LockKeys, ui: &mut Ui<Msg>) {
        let pane = |on: bool, caption: &str| {
            if on {
                caption.to_owned()
            } else {
                String::new()
            }
        };
        ui[self.status].set_text(1, pane(locks.num, "NUM"));
        ui[self.status].set_text(2, pane(locks.caps, "CAPS"));
        ui[self.status].set_text(3, pane(locks.scroll, "SCRL"));
    }

    fn snapshot(&mut self) {
        self.undo.push((self.doc.clone(), self.sel));
        if self.undo.len() > 64 {
            self.undo.remove(0);
        }
        self.typing_run = false;
    }

    fn current_style(&self) -> Style {
        if self.sel.is_empty() {
            self.typing
        } else {
            self.doc.style_at(self.sel.ordered().0)
        }
    }

    fn current_paragraph(&self) -> usize {
        self.sel.caret.p
    }

    fn rebuild(&mut self, ui: &mut Ui<Msg>) {
        let width = self.page_size.width.max(1);
        let faces = &self.faces;
        let layout = editor::layout(
            &self.doc,
            width,
            |style, text| {
                let face = &faces[style.face as usize % faces.len()].font;
                ui.text_size_with(face, text, style.size, style.bold).width
            },
            |style| {
                let face = &faces[style.face as usize % faces.len()].font;
                ui.text_size_with(face, "Ag", style.size, style.bold).height + 2
            },
        );
        self.layout = Some(layout);
        self.draw_page(ui);
        self.draw_ruler(ui);
        self.draw_edges(ui);
        self.sync_format(ui);
    }

    fn page_edge(&self, scheme: &bevel::theme::classic::Scheme) -> (Color, Color, Color) {
        match self.theme {
            ThemeChoice::Classic => (
                scheme.button_shadow,
                scheme.button_dark_shadow,
                scheme.button_highlight,
            ),
            ThemeChoice::Xp => (
                Color::rgb(0xaca899),
                Color::rgb(0x716f64),
                Color::rgb(0xf1efe2),
            ),
            ThemeChoice::Vista => (
                Color::rgb(0xa0a0a0),
                Color::rgb(0x696969),
                Color::rgb(0xf1eded),
            ),
        }
    }

    fn draw_page(&mut self, ui: &mut Ui<Msg>) {
        let Some(layout) = self.layout.as_ref() else {
            return;
        };
        let scheme = ui.scheme().clone();
        let edge = self.page_edge(&scheme);
        let height = self.page_size.height;
        let canvas = self.page;
        let (doc, faces, sel) = (&self.doc, &self.faces, self.sel);
        ui[canvas].draw(|d| {
            editor::paint_document(
                d, layout, doc, faces, &scheme, sel, sel.caret, true, height, edge,
            );
        });
    }

    fn draw_ruler(&mut self, ui: &mut Ui<Msg>) {
        let width = self.ruler_width.max(1);
        let paragraph = self.current_paragraph().min(self.doc.paras.len() - 1);
        let scheme = ui.scheme().clone();
        let (light, dark, _) = self.page_edge(&scheme);
        let ruler = self.ruler;
        let paragraph = &self.doc.paras[paragraph];
        ui[ruler].draw(|d| {
            editor::paint_ruler(d, width, paragraph, &scheme, (light, dark));
        });
    }

    fn draw_edges(&mut self, ui: &mut Ui<Msg>) {
        let scheme = ui.scheme().clone();
        let (light, _, _) = self.page_edge(&scheme);
        let top = scheme.button_highlight;
        for canvas in [self.toolbar_edge, self.format_edge] {
            ui[canvas].draw(|d| {
                d.fill_rect(Rect::new(0, 0, 10_000, 1), light);
                d.fill_rect(Rect::new(0, 1, 10_000, 1), top);
            });
        }
    }

    fn sync_format(&mut self, ui: &mut Ui<Msg>) {
        let style = self.current_style();
        let face = style.face.min(self.faces.len() as u8 - 1);
        ui[self.font_combo].set_selected(Some(face as usize));
        if let Some(row) = SIZES.iter().position(|size| *size == style.size) {
            ui[self.size_combo].set_selected(Some(row));
        }
        ui[self.script_combo].set_selected(Some(0));
        ui[self.toggles].set_down(0, style.bold);
        ui[self.toggles].set_down(1, style.italic);
        ui[self.toggles].set_down(2, style.underline);
        let paragraph = self.current_paragraph();
        let align = self.doc.paras[paragraph].align;
        ui[self.alignment].set_down(
            match align {
                TextAlign::Left => 0,
                TextAlign::Center => 1,
                TextAlign::Right => 2,
            },
            true,
        );
        ui[self.bullet_button].set_down(0, self.doc.paras[paragraph].bullet != Bullet::None);
        ui[self.standard].set_button_enabled(12, !self.undo.is_empty());
        self.sync_view_menu(ui);
    }

    fn sync_view_menu(&mut self, ui: &mut Ui<Msg>) {
        let (toolbar, format, ruler, status, theme) = (
            self.show_toolbar,
            self.show_format,
            self.show_ruler,
            self.show_status,
            self.theme,
        );
        if let Some(menu) = ui.menu_mut(self.main)
            && let Some(view) = menu
                .items_mut()
                .get_mut(2)
                .and_then(|item| item.submenu_mut())
        {
            let items = view.items_mut();
            if items.len() > 5 {
                items[0].set_checked(toolbar);
                items[1].set_checked(format);
                items[2].set_checked(ruler);
                items[3].set_checked(status);
                if let Some(themes) = items[5].submenu_mut() {
                    for (index, item) in themes.items_mut().iter_mut().enumerate() {
                        item.set_checked(index == theme as usize);
                    }
                }
            }
        }
    }

    fn after_selection(&mut self, ui: &mut Ui<Msg>) {
        self.typing_run = false;
        self.draw_page(ui);
        self.draw_ruler(ui);
        self.sync_format(ui);
    }

    fn insert_text(&mut self, text: &str, ui: &mut Ui<Msg>) {
        // A run of typed characters is one undo unit, as in the stock editor; replacing a
        // selection or pasting starts a new one.
        if !self.typing_run {
            self.snapshot();
        }
        self.typing_run = true;
        let (from, to) = self.sel.ordered();
        self.doc.delete(from, to);
        let caret = self.doc.insert_text(from, text, self.typing);
        self.sel = Selection::caret(caret);
        self.typing = self.doc.style_at(caret);
        self.rebuild(ui);
    }

    fn delete_selection(&mut self, ui: &mut Ui<Msg>) {
        let (from, to) = self.sel.ordered();
        if from == to {
            return;
        }
        self.snapshot();
        self.doc.delete(from, to);
        self.sel = Selection::caret(from);
        self.typing = self.doc.style_at(from);
        self.rebuild(ui);
    }

    fn select_all(&mut self, ui: &mut Ui<Msg>) {
        let last = self.doc.paras.len() - 1;
        self.sel = Selection::range(Pos::new(0, 0), Pos::new(last, self.doc.paras[last].len()));
        self.typing = self.doc.style_at(Pos::new(0, 0));
        self.after_selection(ui);
    }

    fn toggle_style(&mut self, which: u8, ui: &mut Ui<Msg>) {
        let style = self.current_style();
        let set = match which {
            0 => !style.bold,
            1 => !style.italic,
            _ => !style.underline,
        };
        self.snapshot();
        let range = if self.sel.is_empty() {
            Selection::range(self.sel.caret, self.sel.caret)
        } else {
            self.sel
        };
        let mut typing = self.typing;
        self.doc.style_range(range, |style| match which {
            0 => style.bold = set,
            1 => style.italic = set,
            _ => style.underline = set,
        });
        match which {
            0 => typing.bold = set,
            1 => typing.italic = set,
            _ => typing.underline = set,
        }
        self.typing = typing;
        self.rebuild(ui);
    }

    fn apply_style(&mut self, mut f: impl FnMut(&mut Style), ui: &mut Ui<Msg>) {
        self.snapshot();
        let range = if self.sel.is_empty() {
            Selection::range(self.sel.caret, self.sel.caret)
        } else {
            self.sel
        };
        f(&mut self.typing);
        self.doc.style_range(range, f);
        self.rebuild(ui);
    }

    fn set_alignment(&mut self, align: TextAlign, ui: &mut Ui<Msg>) {
        self.snapshot();
        let range = self.doc.paragraph_range(self.sel);
        for p in range {
            self.doc.paras[p].align = align;
        }
        self.rebuild(ui);
    }

    fn toggle_bullets(&mut self, ui: &mut Ui<Msg>) {
        let range = self.doc.paragraph_range(self.sel);
        let all = range
            .clone()
            .all(|p| self.doc.paras[p].bullet != Bullet::None);
        let style = if all { Bullet::None } else { Bullet::Round };
        self.snapshot();
        for p in range {
            self.doc.paras[p].bullet = style;
        }
        self.rebuild(ui);
    }

    fn undo(&mut self, ui: &mut Ui<Msg>) {
        if let Some((doc, sel)) = self.undo.pop() {
            self.doc = doc;
            self.sel = Selection::caret(self.doc.clamp(sel.caret));
            self.typing = self.doc.style_at(self.sel.caret);
            self.typing_run = false;
            self.rebuild(ui);
        } else {
            self.message = "Nothing to undo".to_owned();
        }
    }

    fn copy(&mut self) {
        let text = self.doc.selected_text(self.sel);
        if !text.is_empty() {
            self.message = text.clone();
            self.clipboard = text;
        }
    }

    fn cut(&mut self, ui: &mut Ui<Msg>) {
        self.copy();
        self.delete_selection(ui);
    }

    fn paste(&mut self, ui: &mut Ui<Msg>) {
        self.typing_run = false;
        if self.clipboard.is_empty() {
            self.message = "The clipboard is empty".to_owned();
            return;
        }
        let text = self.clipboard.clone();
        self.insert_text(&text, ui);
    }

    fn move_caret(&mut self, key: Key, shift: bool, ctrl: bool, ui: &mut Ui<Msg>) {
        let caret = self.sel.caret;
        let mut next = caret;
        match key {
            Key::Home if ctrl => next = Pos::new(0, 0),
            Key::End if ctrl => {
                let p = self.doc.paras.len() - 1;
                next = Pos::new(p, self.doc.paras[p].len());
            }
            Key::Left => {
                if caret.c > 0 {
                    next.c -= 1;
                } else if caret.p > 0 {
                    next.p -= 1;
                    next.c = self.doc.paras[next.p].len();
                }
            }
            Key::Right => {
                if caret.c < self.doc.paras[caret.p].len() {
                    next.c += 1;
                } else if caret.p + 1 < self.doc.paras.len() {
                    next.p += 1;
                    next.c = 0;
                }
            }
            Key::Up | Key::Down => {
                if let Some(layout) = &self.layout
                    && let Some(line) = layout.line_for(caret)
                {
                    let x = layout.x_at(line, caret);
                    let target = if key == Key::Up {
                        line.checked_sub(1)
                    } else {
                        (line + 1 < layout.lines.len()).then_some(line + 1)
                    };
                    if let Some(target) = target {
                        next = layout.hit(Point::new(x, layout.lines[target].y + 1));
                    }
                }
            }
            Key::Home => next.c = 0,
            Key::End => next.c = self.doc.paras[caret.p].len(),
            _ => {}
        }
        let next = self.doc.clamp(next);
        if shift {
            self.sel.caret = next;
        } else {
            self.sel = Selection::caret(next);
        }
        self.typing = self.doc.style_at(next);
        self.after_selection(ui);
    }

    fn editor_key(&mut self, event: &KeyEvent, ui: &mut Ui<Msg>) {
        if !event.pressed {
            return;
        }
        let ctrl = event.modifiers.ctrl;
        let shift = event.modifiers.shift;
        match event.key {
            Key::Char(c) if ctrl => match c.to_ascii_lowercase() {
                'a' => self.select_all(ui),
                'b' => self.toggle_style(0, ui),
                'c' => self.copy(),
                'e' => self.set_alignment(TextAlign::Center, ui),
                'f' => self.show_find(ui),
                'h' => self.show_replace(ui),
                'i' => self.toggle_style(1, ui),
                'l' => self.set_alignment(TextAlign::Left, ui),
                'r' => self.set_alignment(TextAlign::Right, ui),
                'u' => self.toggle_style(2, ui),
                'v' => self.paste(ui),
                'x' => self.cut(ui),
                'z' => self.undo(ui),
                _ => {}
            },
            Key::Char(_) if event.text.is_some() => {
                let text = event.text.clone().unwrap_or_default();
                self.insert_text(&text, ui);
            }
            Key::Enter => self.insert_text("\n", ui),
            Key::Tab => self.insert_text("\t", ui),
            Key::Backspace => {
                if self.sel.is_empty() {
                    let caret = self.sel.caret;
                    let from = if caret.c > 0 {
                        Pos::new(caret.p, caret.c - 1)
                    } else if caret.p > 0 {
                        Pos::new(caret.p - 1, self.doc.paras[caret.p - 1].len())
                    } else {
                        return;
                    };
                    self.snapshot();
                    self.doc.delete(from, caret);
                    self.sel = Selection::caret(from);
                    self.typing = self.doc.style_at(from);
                    self.rebuild(ui);
                } else {
                    self.delete_selection(ui);
                }
            }
            Key::Delete => {
                if self.sel.is_empty() {
                    let caret = self.sel.caret;
                    let to = if caret.c < self.doc.paras[caret.p].len() {
                        Pos::new(caret.p, caret.c + 1)
                    } else if caret.p + 1 < self.doc.paras.len() {
                        Pos::new(caret.p + 1, 0)
                    } else {
                        return;
                    };
                    self.snapshot();
                    self.doc.delete(caret, to);
                    self.rebuild(ui);
                } else {
                    self.delete_selection(ui);
                }
            }
            Key::Left | Key::Right | Key::Up | Key::Down | Key::Home | Key::End => {
                self.move_caret(event.key, shift, ctrl, ui);
            }
            Key::F(3) => self.find_next(ui),
            _ => {}
        }
    }

    fn show_find(&mut self, ui: &mut Ui<Msg>) {
        if let Some(dialog) = &self.find {
            dialog.focus_find(ui);
            return;
        }
        let selected = self.doc.selected_text(self.sel);
        self.find = Some(
            ui.find_dialog(
                self.main,
                FindDialogOptions::new()
                    .find_what(selected)
                    .show_whole_word(true)
                    .direction(FindDirection::Down),
                Msg::Find,
            ),
        );
    }

    fn show_replace(&mut self, ui: &mut Ui<Msg>) {
        if let Some(dialog) = &self.replace {
            dialog.focus_find(ui);
            return;
        }
        let selected = self.doc.selected_text(self.sel);
        self.replace = Some(
            ui.replace_dialog(
                self.main,
                FindDialogOptions::new()
                    .find_what(selected)
                    .show_whole_word(true)
                    .direction(FindDirection::Down),
                Msg::Replace,
            ),
        );
    }

    fn find_request(&mut self, request: FindRequest, ui: &mut Ui<Msg>) {
        if request.what.is_empty() {
            return;
        }
        let text = self.doc.plain();
        let (first, last) = self.sel.ordered();
        let from = match request.direction {
            FindDirection::Down => self.doc.flat_index(last),
            FindDirection::Up => self.doc.flat_index(first),
        };
        let from_byte = text.chars().take(from).map(char::len_utf8).sum();
        match find_next(&text, from_byte, &request) {
            Some(found) => {
                let start = text[..found.start].chars().count();
                let end = text[..found.end].chars().count();
                let anchor = self.doc.pos_at_flat(start);
                let caret = self.doc.pos_at_flat(end);
                self.sel = Selection::range(anchor, caret);
                self.typing = self.doc.style_at(anchor);
                self.last_find = Some(request);
                ui.focus(self.page);
                self.after_selection(ui);
                ui[self.status].set_text(
                    0,
                    if found.wrapped {
                        "Find: search wrapped"
                    } else {
                        "Find: match selected"
                    },
                );
            }
            None => {
                self.message = format!("Cannot find \"{}\"", request.what);
                ui.message_dialog(
                    self.main,
                    &self.message,
                    "Bevel Write",
                    bevel::MessageIcon::Information,
                    bevel::MessageButtons::Ok,
                    |_| Msg::Ignore,
                );
            }
        }
    }

    fn find_next(&mut self, ui: &mut Ui<Msg>) {
        if let Some(request) = self.last_find.clone() {
            self.find_request(request, ui);
        }
    }

    fn replace_request(&mut self, request: FindRequest, action: FindAction, ui: &mut Ui<Msg>) {
        if request.what.is_empty() {
            return;
        }
        let selected = self.doc.selected_text(self.sel);
        let matches = if request.match_case {
            selected == request.what
        } else {
            selected.eq_ignore_ascii_case(&request.what)
        };
        if action == FindAction::ReplaceAll {
            self.snapshot();
            let mut from = Pos::new(0, 0);
            let mut count = 0;
            while count < 10_000 {
                let text = self.doc.plain();
                let byte = text
                    .chars()
                    .take(self.doc.flat_index(from))
                    .map(char::len_utf8)
                    .sum();
                let Some(found) = find_next(&text, byte, &request) else {
                    break;
                };
                let start = text[..found.start].chars().count();
                let end = text[..found.end].chars().count();
                let anchor = self.doc.pos_at_flat(start);
                let caret = self.doc.pos_at_flat(end);
                let style = self.doc.style_at(anchor);
                from = self
                    .doc
                    .replace(Selection::range(anchor, caret), &request.replace, style);
                count += 1;
            }
            self.sel = Selection::caret(from);
            self.typing = self.doc.style_at(from);
            self.rebuild(ui);
            self.message = format!("Replace All: {count} occurrence(s) replaced");
            return;
        }
        if matches {
            self.snapshot();
            let style = self.doc.style_at(self.sel.ordered().0);
            self.doc.replace(self.sel, &request.replace, style);
            let mut request = request;
            request.direction = FindDirection::Down;
            self.find_request(request, ui);
        } else {
            self.find_request(request, ui);
        }
    }

    fn show_paragraph(&mut self, ui: &mut Ui<Msg>) {
        if self.paragraph.is_some() {
            return;
        }
        let paragraph = &self.doc.paras[self.current_paragraph()];
        let inches = |px: i32| format!("{:.2}", f64::from(px) / f64::from(INCH));
        let mut form = ui
            .form()
            .caption("Paragraph")
            .size(300, 190)
            .border(BorderStyle::Dialog)
            .modal(self.main)
            .centered()
            .on_result(Msg::ParagraphDone);
        form.add(bevel::GroupBox::new("Indentation").bounds(8, 6, 180, 100));
        form.add(Label::new("&Left:").bounds(16, 26, 36, 14));
        let left = form.add(Edit::new(inches(paragraph.left)).bounds(58, 24, 116, 20));
        form.add(Label::new("&Right:").bounds(16, 50, 40, 14));
        let right = form.add(Edit::new(inches(paragraph.right)).bounds(58, 48, 116, 20));
        form.add(Label::new("&First line:").bounds(16, 74, 56, 14));
        let first = form.add(Edit::new(inches(paragraph.first)).bounds(78, 72, 96, 20));
        form.add(bevel::GroupBox::new("Alignment").bounds(196, 6, 96, 100));
        let left_radio = form.add(
            RadioButton::new("&Left")
                .checked(paragraph.align == TextAlign::Left)
                .bounds(204, 26, 78, 17),
        );
        let center_radio = form.add(
            RadioButton::new("&Center")
                .checked(paragraph.align == TextAlign::Center)
                .bounds(204, 48, 78, 17),
        );
        let right_radio = form.add(
            RadioButton::new("&Right")
                .checked(paragraph.align == TextAlign::Right)
                .bounds(204, 70, 78, 17),
        );
        let ok = form.add(
            Button::new("&OK")
                .modal_result(ModalResult::Ok)
                .default(true)
                .bounds(126, 150, 75, 23),
        );
        form.add(
            Button::new("&Cancel")
                .modal_result(ModalResult::Cancel)
                .cancel(true)
                .bounds(208, 150, 75, 23),
        );
        self.paragraph = Some(ParagraphDialog {
            left,
            right,
            first,
            alignment: [left_radio, center_radio, right_radio],
            ok,
        });
    }

    fn paragraph_done(&mut self, result: ModalResult, ui: &mut Ui<Msg>) {
        if result == ModalResult::Ok
            && let Some(dialog) = &self.paragraph
        {
            let parse = |handle: Handle<Edit<Msg>>, ui: &mut Ui<Msg>| {
                ui[handle]
                    .text()
                    .trim()
                    .parse::<f64>()
                    .map(|inches| (inches * f64::from(INCH)).round() as i32)
                    .unwrap_or(0)
            };
            let left = parse(dialog.left, ui).clamp(0, 400);
            let right = parse(dialog.right, ui).clamp(0, 400);
            let first = parse(dialog.first, ui).clamp(-200, 400);
            let align = if ui[dialog.alignment[1]].is_checked() {
                TextAlign::Center
            } else if ui[dialog.alignment[2]].is_checked() {
                TextAlign::Right
            } else {
                TextAlign::Left
            };
            self.snapshot();
            let range = self.doc.paragraph_range(self.sel);
            for p in range {
                let paragraph = &mut self.doc.paras[p];
                paragraph.left = left;
                paragraph.right = right;
                paragraph.first = first;
                paragraph.align = align;
            }
            self.rebuild(ui);
        }
        self.paragraph = None;
    }

    fn show_tabs(&mut self, ui: &mut Ui<Msg>) {
        if self.tabs.is_some() {
            return;
        }
        let paragraph = &self.doc.paras[self.current_paragraph()];
        let tabs = paragraph.tabs.clone();
        let mut form = ui
            .form()
            .caption("Tabs")
            .size(300, 260)
            .border(BorderStyle::Dialog)
            .modal(self.main)
            .centered()
            .on_result(Msg::TabsDone);
        let list = form.add(
            ListBox::new()
                .items(
                    tabs.iter()
                        .map(|stop| format!("{:.2}\"", f64::from(*stop) / 96.0)),
                )
                .bounds(12, 12, 276, 110)
                .on_change(Msg::TabsPicked),
        );
        form.add(Label::new("Tab stop &position:").bounds(12, 136, 106, 14));
        let edit = form.add(Edit::new("").bounds(12, 152, 80, 20));
        form.add(
            Button::new("&Set")
                .on_click(Msg::TabsSet)
                .bounds(100, 150, 60, 23),
        );
        form.add(
            Button::new("&Clear")
                .on_click(Msg::TabsClear)
                .bounds(166, 150, 60, 23),
        );
        form.add(
            Button::new("Clear &All")
                .on_click(Msg::TabsClearAll)
                .bounds(232, 150, 60, 23),
        );
        form.add(
            Button::new("&OK")
                .modal_result(ModalResult::Ok)
                .default(true)
                .bounds(126, 218, 75, 23),
        );
        form.add(
            Button::new("&Cancel")
                .modal_result(ModalResult::Cancel)
                .cancel(true)
                .bounds(208, 218, 75, 23),
        );
        self.tabs = Some(TabsDialog { list, edit, tabs });
    }

    fn tabs_refresh(&mut self, ui: &mut Ui<Msg>) {
        let Some(dialog) = &mut self.tabs else {
            return;
        };
        dialog.tabs.sort_unstable();
        dialog.tabs.dedup();
        let items: Vec<String> = dialog
            .tabs
            .iter()
            .map(|stop| format!("{:.2}\"", f64::from(*stop) / 96.0))
            .collect();
        ui[dialog.list].set_items(items);
    }

    fn tabs_set(&mut self, ui: &mut Ui<Msg>) {
        let Some(dialog) = &self.tabs else {
            return;
        };
        if let Ok(inches) = ui[dialog.edit].text().trim().parse::<f64>() {
            let stop = (inches * 96.0).round() as i32;
            if stop > 0
                && let Some(dialog) = &mut self.tabs
            {
                dialog.tabs.push(stop);
            }
            self.tabs_refresh(ui);
        }
    }

    fn tabs_clear(&mut self, ui: &mut Ui<Msg>) {
        let Some(dialog) = &self.tabs else {
            return;
        };
        if let Some(row) = ui[dialog.list].selected()
            && let Some(dialog) = &mut self.tabs
            && row < dialog.tabs.len()
        {
            dialog.tabs.remove(row);
        }
        self.tabs_refresh(ui);
    }

    fn tabs_done(&mut self, result: ModalResult, ui: &mut Ui<Msg>) {
        if result == ModalResult::Ok
            && let Some(dialog) = self.tabs.take()
        {
            self.snapshot();
            let p = self.current_paragraph();
            self.doc.paras[p].tabs = dialog.tabs;
            self.rebuild(ui);
        }
        self.tabs = None;
    }

    fn show_date(&mut self, ui: &mut Ui<Msg>) {
        if self.date.is_some() {
            return;
        }
        let formats: Vec<String> = DATE_FORMATS
            .iter()
            .map(|format| format_date(self.clock, format))
            .collect();
        let mut form = ui
            .form()
            .caption("Date and Time")
            .size(320, 230)
            .border(BorderStyle::Dialog)
            .modal(self.main)
            .centered()
            .on_result(Msg::DateDone);
        let list = form.add(
            ListBox::new()
                .items(formats.iter().cloned())
                .bounds(12, 12, 296, 150),
        );
        let ok = form.add(
            Button::new("&OK")
                .modal_result(ModalResult::Ok)
                .default(true)
                .bounds(146, 190, 75, 23),
        );
        form.add(
            Button::new("&Cancel")
                .modal_result(ModalResult::Cancel)
                .cancel(true)
                .bounds(228, 190, 75, 23),
        );
        if !formats.is_empty() {
            ui[list].set_selected(Some(0));
        }
        self.date = Some(DateDialog { list, formats, ok });
    }

    fn date_done(&mut self, result: ModalResult, ui: &mut Ui<Msg>) {
        if result == ModalResult::Ok
            && let Some(dialog) = self.date.take()
            && let Some(row) = ui[dialog.list].selected()
            && let Some(text) = dialog.formats.get(row).cloned()
        {
            self.typing_run = false;
            self.insert_text(&text, ui);
            return;
        }
        self.date = None;
    }

    fn show_bullets(&mut self, ui: &mut Ui<Msg>) {
        if self.bullets.is_some() {
            return;
        }
        let current = self.doc.paras[self.current_paragraph()].bullet;
        let styles = vec![Bullet::None, Bullet::Round, Bullet::Square, Bullet::Arrow];
        let mut form = ui
            .form()
            .caption("Bullet Style")
            .size(300, 200)
            .border(BorderStyle::Dialog)
            .modal(self.main)
            .centered()
            .on_result(Msg::BulletsDone);
        let list = form.add(
            ListBox::new()
                .items(styles.iter().map(|style| style.name()))
                .bounds(12, 12, 276, 120),
        );
        form.add(
            Button::new("&OK")
                .modal_result(ModalResult::Ok)
                .default(true)
                .bounds(126, 160, 75, 23),
        );
        form.add(
            Button::new("&Cancel")
                .modal_result(ModalResult::Cancel)
                .cancel(true)
                .bounds(208, 160, 75, 23),
        );
        ui[list].set_selected(Some(
            styles
                .iter()
                .position(|style| *style == current)
                .unwrap_or(0),
        ));
        self.bullets = Some(BulletsDialog { list, styles });
    }

    fn bullets_done(&mut self, result: ModalResult, ui: &mut Ui<Msg>) {
        if result == ModalResult::Ok
            && let Some(dialog) = self.bullets.take()
            && let Some(row) = ui[dialog.list].selected()
            && let Some(style) = dialog.styles.get(row).copied()
        {
            self.snapshot();
            let range = self.doc.paragraph_range(self.sel);
            for paragraph in &mut self.doc.paras[range] {
                paragraph.bullet = style;
            }
            self.rebuild(ui);
        }
        self.bullets = None;
    }

    fn toggle_view(&mut self, item: ViewItem, ui: &mut Ui<Msg>) {
        match item {
            ViewItem::Toolbar => {
                self.show_toolbar = !self.show_toolbar;
                ui[self.toolbar_panel].set_visible(self.show_toolbar);
                ui[self.toolbar_edge].set_visible(self.show_toolbar);
            }
            ViewItem::Format => {
                self.show_format = !self.show_format;
                ui[self.format_panel].set_visible(self.show_format);
                ui[self.format_edge].set_visible(self.show_format);
            }
            ViewItem::Ruler => {
                self.show_ruler = !self.show_ruler;
                ui[self.ruler_panel].set_visible(self.show_ruler);
            }
            ViewItem::Status => {
                self.show_status = !self.show_status;
                ui[self.status].set_visible(self.show_status);
            }
        }
        self.sync_view_menu(ui);
    }

    fn ruler_mouse(&mut self, event: MouseEvent, ui: &mut Ui<Msg>) {
        if event.kind == MouseKind::Down(MouseButton::Left) {
            let paragraph = self.current_paragraph();
            let hit =
                editor::ruler_hit(event.position, &self.doc.paras[paragraph], self.ruler_width);
            self.snapshot();
            self.drag = match hit {
                editor::RulerHit::First => Some(Drag::First),
                editor::RulerHit::Left => Some(Drag::Left),
                editor::RulerHit::Right => Some(Drag::Right),
                editor::RulerHit::Tab(stop) => {
                    let tabs = &mut self.doc.paras[paragraph].tabs;
                    if !tabs.contains(&stop) {
                        tabs.push(stop);
                        tabs.sort_unstable();
                    }
                    None
                }
            };
            self.rebuild(ui);
        } else if event.kind == MouseKind::Move && event.buttons.left {
            let Some(drag) = self.drag else {
                return;
            };
            let paragraph = self.current_paragraph();
            let origin = PAGE_BORDER + MARGIN;
            let text_width = self.ruler_width - 2 * (PAGE_BORDER + MARGIN);
            let target = event.position.x - origin;
            let paragraph = &mut self.doc.paras[paragraph];
            match drag {
                Drag::First => {
                    paragraph.first = (target - paragraph.left).clamp(-200, text_width);
                }
                Drag::Left => {
                    paragraph.left = target.clamp(0, text_width.saturating_sub(24));
                }
                Drag::Right => {
                    paragraph.right = (text_width - target).clamp(0, text_width);
                }
            }
            self.rebuild(ui);
        } else if event.kind == MouseKind::Up(MouseButton::Left) {
            self.drag = None;
            self.rebuild(ui);
        }
    }

    fn editor_mouse(&mut self, event: MouseEvent, ui: &mut Ui<Msg>) {
        match event.kind {
            MouseKind::Down(MouseButton::Left) => {
                ui.focus(self.page);
                let Some(layout) = &self.layout else {
                    return;
                };
                let pos = layout.hit(event.position);
                if event.clicks >= 2 {
                    let paragraph = &self.doc.paras[pos.p];
                    let chars: Vec<char> = paragraph.text().chars().collect();
                    let mut start = pos.c.min(chars.len());
                    let mut end = start;
                    while start > 0 && !chars[start - 1].is_whitespace() {
                        start -= 1;
                    }
                    while end < chars.len() && !chars[end].is_whitespace() {
                        end += 1;
                    }
                    self.sel = Selection::range(Pos::new(pos.p, start), Pos::new(pos.p, end));
                } else if event.modifiers.shift {
                    self.sel.caret = pos;
                } else {
                    self.sel = Selection::caret(pos);
                }
                self.typing = self.doc.style_at(self.sel.caret);
                self.dragging_text = event.clicks < 2;
                self.after_selection(ui);
            }
            MouseKind::Move if self.dragging_text && event.buttons.left => {
                if let Some(layout) = &self.layout {
                    let pos = layout.hit(event.position);
                    self.sel.caret = pos;
                    self.typing = self.doc.style_at(pos);
                    self.after_selection(ui);
                }
            }
            MouseKind::Up(MouseButton::Left) => self.dragging_text = false,
            _ => {}
        }
    }

    fn apply_theme(&mut self, choice: ThemeChoice, ui: &mut Ui<Msg>) {
        self.theme = choice;
        ui.set_theme(choice.build());
        self.sync_view_menu(ui);
        self.rebuild(ui);
        self.message = format!("{} theme", choice.name());
    }

    fn about(&mut self, ui: &mut Ui<Msg>) {
        ui.message_dialog(
            self.main,
            "Bevel Write\nA 2002-era rich-text word processor built from the bevel widgets.\n\nThe sample memo, icons and text are original.",
            "About Bevel Write",
            bevel::MessageIcon::Information,
            bevel::MessageButtons::Ok,
            |_| Msg::Ignore,
        );
    }

    fn unavailable(&mut self, what: &str, ui: &mut Ui<Msg>) {
        self.message = format!("{what} is not available in this demo");
        ui.message_dialog(
            self.main,
            &self.message,
            "Bevel Write",
            bevel::MessageIcon::Information,
            bevel::MessageButtons::Ok,
            |_| Msg::Ignore,
        );
    }
}

#[derive(Debug, Clone, Copy)]
enum ViewItem {
    Toolbar,
    Format,
    Ruler,
    Status,
}

impl Application for WriteApp {
    type Message = Msg;

    fn init(ui: &mut Ui<Msg>) -> Self {
        let fallback = Font::from_bytes(UI_FONT).expect("the bundled face is valid");
        ui.set_font(fallback.clone());
        let families = [
            ("MS Sans Serif", "bevel-classic-sans.bvf"),
            ("bevel UI Sans", "bevel-ui-sans.bvf"),
            ("bevel XP Sans", "bevel-xp-sans.bvf"),
            ("bevel Vista UI Sans", "bevel-vista-sans.bvf"),
            ("bevel Caption Sans", "bevel-caption-sans.bvf"),
            ("bevel Mono", "bevel-mono.bvf"),
        ];
        for (family, file) in families {
            let font = theme_fonts::load(file).unwrap_or_else(|| fallback.clone());
            ui.set_theme_font(family, font);
        }
        let all = ui.font_families();
        let faces: Vec<Face> = [
            "bevel UI Sans",
            "bevel XP Sans",
            "bevel Caption Sans",
            "bevel Mono",
        ]
        .iter()
        .map(|name| Face {
            name: (*name).to_owned(),
            font: all
                .iter()
                .find(|family| family.name == *name)
                .map(|family| family.font.clone())
                .unwrap_or_else(|| fallback.clone()),
        })
        .collect();
        let theme = initial_theme();
        ui.set_theme(theme.build());
        let default = Style::new(FACE_UI, 10);
        let doc = sample_document(default);
        let typing = doc.style_at(Pos::new(0, 0));

        let mut form = ui
            .form()
            .caption("Sample Memo - Bevel Write")
            .icon(app_icons::writepad())
            .size(591, 400)
            .menu(main_menu(theme))
            .on_key(|event| {
                if event.pressed
                    && event.modifiers.ctrl
                    && event.modifiers.shift
                    && matches!(event.key, Key::Char('t') | Key::Char('T'))
                {
                    Some(Msg::NextTheme)
                } else {
                    None
                }
            })
            .on_lock_keys(Msg::LockKeys)
            .on_close(Msg::Exit);
        let main = form.id();

        let toolbar_panel = form.add(
            Panel::new()
                .align(Align::Top)
                .bounds(0, 0, 100, 28)
                .bevel_outer(Bevel::None),
        );
        let standard = form.add_to(toolbar_panel, standard_toolbar());
        let toolbar_edge = form.add(Canvas::new().align(Align::Top).bounds(0, 0, 100, 2));
        let format_panel = form.add(
            Panel::new()
                .align(Align::Top)
                .bounds(0, 0, 100, 28)
                .bevel_outer(Bevel::None),
        );
        let names: Vec<String> = faces.iter().map(|face| face.name.clone()).collect();
        let font_combo = form.add_to(
            format_panel,
            ComboBox::new()
                .align(Align::None)
                .style(ComboStyle::DropDownList)
                .items(names)
                .with_selected(0)
                .bounds(
                    FONT_COMBO.x,
                    FONT_COMBO.y,
                    FONT_COMBO.width,
                    FONT_COMBO.height,
                )
                .on_change(Msg::FacePicked),
        );
        let size_combo = form.add_to(
            format_panel,
            ComboBox::new()
                .align(Align::None)
                .style(ComboStyle::DropDownList)
                .items(SIZES.iter().map(u16::to_string))
                .with_selected(SIZES.iter().position(|size| *size == 10).unwrap_or(0))
                .bounds(
                    SIZE_COMBO.x,
                    SIZE_COMBO.y,
                    SIZE_COMBO.width,
                    SIZE_COMBO.height,
                )
                .on_change(Msg::SizePicked),
        );
        let script_combo = form.add_to(
            format_panel,
            ComboBox::new()
                .align(Align::None)
                .style(ComboStyle::DropDownList)
                .items([
                    "Western",
                    "Central European",
                    "Cyrillic",
                    "Greek",
                    "Turkish",
                ])
                .with_selected(0)
                .bounds(
                    SCRIPT_COMBO.x,
                    SCRIPT_COMBO.y,
                    SCRIPT_COMBO.width,
                    SCRIPT_COMBO.height,
                )
                .on_change(Msg::ScriptPicked),
        );
        let toggles = form.add_to(
            format_panel,
            format_toolbar(ToggleKind::Styles).bounds(TOGGLE_BAR.x, TOGGLE_BAR.y, TOGGLE_WIDTH, 0),
        );
        let alignment = form.add_to(
            format_panel,
            format_toolbar(ToggleKind::Align).bounds(ALIGN_BAR.x, ALIGN_BAR.y, ALIGN_WIDTH, 0),
        );
        let bullet_button = form.add_to(
            format_panel,
            format_toolbar(ToggleKind::Bullets).bounds(BULLET_BAR.x, BULLET_BAR.y, BULLET_WIDTH, 0),
        );
        let format_edge = form.add(Canvas::new().align(Align::Top).bounds(0, 0, 100, 2));

        let ruler_panel = form.add(
            Panel::new()
                .align(Align::Top)
                .bounds(0, 0, 100, RULER_HEIGHT + 7)
                .bevel_outer(Bevel::None),
        );
        form.add_to(
            ruler_panel,
            Canvas::new().align(Align::Top).bounds(0, 0, 100, 2),
        );
        let ruler = form.add_to(
            ruler_panel,
            Canvas::new()
                .align(Align::Top)
                .bounds(0, 0, 100, RULER_HEIGHT)
                .on_mouse(|event| Some(Msg::RulerMouse(event)))
                .on_resize(Msg::RulerResize),
        );

        let status = form.add(
            StatusBar::new()
                .size_grip(true)
                .panel(StatusPanel::new("For Help, press F1").spring())
                // The lock indicators, as Bevel Write's 2002 model shows them: NUM, CAPS
                // and SCRL come on with the lock. The browser reports them exactly; on the
                // desktop bevel tracks the lock keys (see docs/themes.md).
                .panel(StatusPanel::new("").width(46))
                .panel(StatusPanel::new("").width(46))
                .panel(StatusPanel::new("").width(46)),
        );

        let page = form.add(
            Canvas::new()
                .align(Align::Client)
                .focusable(true)
                .on_mouse(|event| Some(Msg::EditorMouse(event)))
                .on_key(editor_key_message)
                .on_resize(Msg::EditorResize)
                .on_files_dropped(|files| Some(Msg::FilesDropped(files.to_vec()))),
        );

        let mut app = WriteApp {
            main,
            toolbar_panel,
            toolbar_edge,
            standard,
            format_panel,
            format_edge,
            ruler_panel,
            toggles,
            alignment,
            bullet_button,
            font_combo,
            size_combo,
            script_combo,
            ruler,
            page,
            status,
            faces,
            doc,
            clipboard: String::new(),
            sel: Selection::caret(Pos::new(0, 0)),
            typing,
            layout: None,
            page_size: Size::new(0, 0),
            ruler_width: 0,
            undo: Vec::new(),
            typing_run: false,
            drag: None,
            dragging_text: false,
            find: None,
            replace: None,
            font_form: None,
            last_find: None,
            paragraph: None,
            tabs: None,
            date: None,
            bullets: None,
            message: String::new(),
            clock: DateParts::default(),
            show_toolbar: true,
            show_format: true,
            show_ruler: true,
            show_status: true,
            theme,
        };
        let locks = ui.lock_keys();
        app.apply_lock_keys(locks, ui);
        if theme != ThemeChoice::Classic {
            app.apply_theme(theme, ui);
        }
        app
    }

    fn update(&mut self, message: Msg, ui: &mut Ui<Msg>) {
        match message {
            Msg::LockKeys(locks) => self.apply_lock_keys(locks, ui),
            Msg::Tool(tool) => match tool {
                Tool::New => {
                    self.snapshot();
                    self.doc = Document::new(self.doc.default);
                    self.sel = Selection::caret(Pos::new(0, 0));
                    self.typing = self.doc.default;
                    self.rebuild(ui);
                }
                Tool::Open => self.unavailable("Opening files", ui),
                Tool::Save => self.unavailable("Saving files", ui),
                Tool::Print => self.unavailable("Printing", ui),
                Tool::Preview => self.unavailable("Print preview", ui),
                Tool::Find => self.show_find(ui),
                Tool::Cut => self.cut(ui),
                Tool::Copy => self.copy(),
                Tool::Paste => self.paste(ui),
                Tool::Undo => self.undo(ui),
                Tool::Date => self.show_date(ui),
            },
            Msg::NewDocument => {
                self.snapshot();
                self.doc = Document::new(self.doc.default);
                self.sel = Selection::caret(Pos::new(0, 0));
                self.typing = self.doc.default;
                self.rebuild(ui);
            }
            Msg::FilesDropped(files) => {
                let Some(file) = files.first() else {
                    return;
                };
                let text = if file.bytes.is_some() {
                    file.text()
                } else {
                    file.path
                        .as_ref()
                        .and_then(|path| std::fs::read_to_string(path).ok())
                };
                let Some(text) = text else {
                    self.message = format!("Cannot open {}", file.name);
                    return;
                };
                self.snapshot();
                let default = self.doc.default;
                self.doc = Document::new(default);
                for line in text.lines() {
                    self.doc.push(Document::paragraph(line, default));
                }
                self.sel = Selection::caret(Pos::new(0, 0));
                self.typing = default;
                self.message = format!("Opened {}", file.name);
                self.rebuild(ui);
            }
            Msg::Open => self.unavailable("Opening files", ui),
            Msg::Save | Msg::SaveAs => self.unavailable("Saving files", ui),
            Msg::Print => self.unavailable("Printing", ui),
            Msg::Preview => self.unavailable("Print preview", ui),
            Msg::PageSetup => self.unavailable("Page setup", ui),
            Msg::Undo => self.undo(ui),
            Msg::Cut => self.cut(ui),
            Msg::Copy => self.copy(),
            Msg::Paste => self.paste(ui),
            Msg::PasteSpecial => self.unavailable("Paste Special", ui),
            Msg::SelectAll => self.select_all(ui),
            Msg::ShowFind => self.show_find(ui),
            Msg::ShowReplace => self.show_replace(ui),
            Msg::Find(action) => {
                let mut dialog = self.find.take();
                let request = dialog.as_mut().and_then(|dialog| dialog.handle(action, ui));
                self.find = (action != FindAction::Close).then_some(dialog).flatten();
                if let Some(request) = request {
                    self.find_request(request, ui);
                }
            }
            Msg::Replace(action) => {
                let mut dialog = self.replace.take();
                let request = dialog.as_mut().and_then(|dialog| dialog.handle(action, ui));
                self.replace = (action != FindAction::Close).then_some(dialog).flatten();
                if let Some(request) = request {
                    self.replace_request(request, action, ui);
                }
            }
            Msg::FindNext => self.find_next(ui),
            Msg::ToggleToolbar => self.toggle_view(ViewItem::Toolbar, ui),
            Msg::ToggleFormatBar => self.toggle_view(ViewItem::Format, ui),
            Msg::ToggleRuler => self.toggle_view(ViewItem::Ruler, ui),
            Msg::ToggleStatus => self.toggle_view(ViewItem::Status, ui),
            Msg::Theme(choice) => self.apply_theme(choice, ui),
            Msg::NextTheme => self.apply_theme(self.theme.next(), ui),
            Msg::ShowFont => {
                let style = self.current_style();
                let mut choice =
                    FontChoice::new(self.faces[style.face as usize].name.clone(), style.size);
                choice.bold = style.bold;
                choice.underline = style.underline;
                choice.color = style.color;
                self.font_form = Some(ui.font_dialog(self.main, choice, Msg::FontPicked));
            }
            Msg::FontPicked(choice) => {
                self.font_form = None;
                let face = self
                    .faces
                    .iter()
                    .position(|face| face.name == choice.family)
                    .map(|index| index as u8)
                    .unwrap_or(self.current_style().face);
                self.apply_style(
                    |style| {
                        style.face = face;
                        style.size = choice.point_size;
                        style.bold = choice.bold;
                        style.underline = choice.underline;
                        style.color = choice.color;
                    },
                    ui,
                );
            }
            Msg::ShowParagraph => self.show_paragraph(ui),
            Msg::ParagraphDone(result) => self.paragraph_done(result, ui),
            Msg::ShowTabs => self.show_tabs(ui),
            Msg::TabsDone(result) => self.tabs_done(result, ui),
            Msg::TabsPicked(row) => {
                let Some(dialog) = &self.tabs else {
                    return;
                };
                if let Some(stop) = row.and_then(|row| dialog.tabs.get(row)).copied() {
                    ui[dialog.edit].set_text(format!("{:.2}", f64::from(stop) / 96.0));
                }
            }
            Msg::TabsSet => self.tabs_set(ui),
            Msg::TabsClear => self.tabs_clear(ui),
            Msg::TabsClearAll => {
                if let Some(dialog) = &mut self.tabs {
                    dialog.tabs.clear();
                }
                self.tabs_refresh(ui);
            }
            Msg::ShowDate => self.show_date(ui),
            Msg::DateDone(result) => self.date_done(result, ui),
            Msg::ShowBullets => self.show_bullets(ui),
            Msg::BulletsDone(result) => self.bullets_done(result, ui),
            Msg::SetAlign(align) => self.set_alignment(align, ui),
            Msg::ToggleBold => self.toggle_style(0, ui),
            Msg::ToggleItalic => self.toggle_style(1, ui),
            Msg::ToggleUnderline => self.toggle_style(2, ui),
            Msg::ToggleBullets => self.toggle_bullets(ui),
            Msg::SetColor(color) => self.apply_style(|style| style.color = color, ui),
            Msg::FacePicked(row) => {
                if let Some(face) = row {
                    let face = face as u8;
                    self.apply_style(|style| style.face = face, ui);
                }
            }
            Msg::SizePicked(row) => {
                if let Some(size) = row.and_then(|row| SIZES.get(row)).copied() {
                    self.apply_style(|style| style.size = size, ui);
                }
            }
            Msg::ScriptPicked(_) => {}
            Msg::RulerMouse(event) => self.ruler_mouse(event, ui),
            Msg::RulerResize(size) => {
                self.ruler_width = size.width;
                self.draw_ruler(ui);
            }
            Msg::EditorMouse(event) => self.editor_mouse(event, ui),
            Msg::EditorKey(event) => self.editor_key(&event, ui),
            Msg::EditorResize(size) => {
                if self.page_size.width == 0 {
                    ui.focus(self.page);
                }
                self.page_size = size;
                self.rebuild(ui);
            }
            Msg::Object => self.unavailable("Inserting objects", ui),
            Msg::About => self.about(ui),
            Msg::Help => {
                self.message = "The demo has no help file".to_owned();
                ui.message_dialog(
                    self.main,
                    &self.message,
                    "Bevel Write Help",
                    bevel::MessageIcon::Information,
                    bevel::MessageButtons::Ok,
                    |_| Msg::Ignore,
                );
            }
            Msg::Exit => ui.close(self.main),
            Msg::Ignore => {}
        }
    }
}

/// Theme faces are not part of the MIT `bevel` crate (`assets/fonts/README.md`). Native
/// builds read them from `crates/bevel-fonts/fonts`; the browser embeds them.
#[cfg(not(target_arch = "wasm32"))]
mod theme_fonts {
    use std::path::PathBuf;

    use bevel::Font;

    pub fn candidates(file: &str) -> Vec<PathBuf> {
        let mut dirs = Vec::new();
        if let Some(dir) = std::env::var_os("BEVEL_FONTS") {
            dirs.push(PathBuf::from(dir));
        }
        dirs.push(PathBuf::from("crates/bevel-fonts/fonts"));
        dirs.push(PathBuf::from(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../crates/bevel-fonts/fonts"
        )));
        if let Ok(exe) = std::env::current_exe()
            && let Some(dir) = exe.parent()
        {
            dirs.push(dir.join("crates/bevel-fonts/fonts"));
            dirs.push(dir.join("fonts"));
        }
        dirs.into_iter().map(|dir| dir.join(file)).collect()
    }

    pub fn load(file: &str) -> Option<Font> {
        candidates(file).into_iter().find_map(|path| {
            let bytes = std::fs::read(path).ok()?;
            Font::from_bytes(&bytes).ok()
        })
    }
}

#[cfg(target_arch = "wasm32")]
mod theme_fonts {
    use bevel::Font;

    pub fn load(file: &str) -> Option<Font> {
        let bytes: &[u8] = match file {
            "bevel-classic-sans.bvf" => {
                include_bytes!("../../../crates/bevel-fonts/fonts/bevel-classic-sans.bvf")
            }
            "bevel-ui-sans.bvf" => {
                include_bytes!("../../../crates/bevel-fonts/fonts/bevel-ui-sans.bvf")
            }
            "bevel-xp-sans.bvf" => {
                include_bytes!("../../../crates/bevel-fonts/fonts/bevel-xp-sans.bvf")
            }
            "bevel-vista-sans.bvf" => {
                include_bytes!("../../../crates/bevel-fonts/fonts/bevel-vista-sans.bvf")
            }
            "bevel-caption-sans.bvf" => {
                include_bytes!("../../../crates/bevel-fonts/fonts/bevel-caption-sans.bvf")
            }
            "bevel-mono.bvf" => include_bytes!("../../../crates/bevel-fonts/fonts/bevel-mono.bvf"),
            _ => return None,
        };
        Font::from_bytes(bytes).ok()
    }
}

/// Which keys the page consumes. Everything else falls through to the form's global keys and
/// the menu shortcuts, so Ctrl+S and the theme cycle still work while the text has focus.
fn editor_key_message(event: &KeyEvent) -> Option<Msg> {
    if !event.pressed {
        return None;
    }
    let handled = match event.key {
        Key::Char(c) if event.modifiers.ctrl => matches!(
            c.to_ascii_lowercase(),
            'a' | 'b' | 'c' | 'e' | 'f' | 'h' | 'i' | 'l' | 'r' | 'u' | 'v' | 'x' | 'z'
        ),
        Key::Char(_) => event.text.is_some() && !event.modifiers.alt,
        Key::Enter
        | Key::Tab
        | Key::Backspace
        | Key::Delete
        | Key::Left
        | Key::Right
        | Key::Up
        | Key::Down
        | Key::Home
        | Key::End
        | Key::F(3) => true,
        _ => false,
    };
    handled.then(|| Msg::EditorKey(event.clone()))
}

fn main_menu(theme: ThemeChoice) -> Menu<Msg> {
    let item = |caption: &str, message: Msg| MenuItem::new(caption).on_click(message);
    let theme_item = |caption: &str, choice: ThemeChoice| {
        MenuItem::new(caption)
            .radio(true)
            .checked(theme == choice)
            .on_click(Msg::Theme(choice))
    };
    Menu::new()
        .submenu(
            "&File",
            Menu::new()
                .item(item("&New", Msg::Tool(Tool::New)).with_shortcut(Shortcut::ctrl('n')))
                .item(item("&Open...", Msg::Open).with_shortcut(Shortcut::ctrl('o')))
                .item(item("&Save", Msg::Save).with_shortcut(Shortcut::ctrl('s')))
                .item(item("Save &As...", Msg::SaveAs))
                .separator()
                .item(item("&Print...", Msg::Print).with_shortcut(Shortcut::ctrl('p')))
                .item(item("Print Pre&view", Msg::Preview))
                .item(item("Page Set&up...", Msg::PageSetup))
                .separator()
                .item(item("E&xit", Msg::Exit)),
        )
        .submenu(
            "&Edit",
            Menu::new()
                .item(item("&Undo", Msg::Undo).with_shortcut(Shortcut::ctrl('z')))
                .separator()
                .item(item("Cu&t", Msg::Cut).with_shortcut(Shortcut::ctrl('x')))
                .item(item("&Copy", Msg::Copy).with_shortcut(Shortcut::ctrl('c')))
                .item(item("&Paste", Msg::Paste).with_shortcut(Shortcut::ctrl('v')))
                .item(item("Paste &Special...", Msg::PasteSpecial))
                .item(item("Select &All", Msg::SelectAll).with_shortcut(Shortcut::ctrl('a')))
                .separator()
                .item(item("&Find...", Msg::ShowFind).with_shortcut(Shortcut::ctrl('f')))
                .item(item("Find &Next", Msg::FindNext).with_shortcut(Shortcut::key(Key::F(3))))
                .item(item("Rep&lace...", Msg::ShowReplace).with_shortcut(Shortcut::ctrl('h'))),
        )
        .submenu(
            "&View",
            Menu::new()
                .item(
                    MenuItem::new("&Toolbar")
                        .checked(true)
                        .on_click(Msg::ToggleToolbar),
                )
                .item(
                    MenuItem::new("&Format Bar")
                        .checked(true)
                        .on_click(Msg::ToggleFormatBar),
                )
                .item(
                    MenuItem::new("&Ruler")
                        .checked(true)
                        .on_click(Msg::ToggleRuler),
                )
                .item(
                    MenuItem::new("&Status Bar")
                        .checked(true)
                        .on_click(Msg::ToggleStatus),
                )
                .separator()
                .submenu(
                    "&Theme",
                    Menu::new()
                        .item(theme_item("&Classic", ThemeChoice::Classic))
                        .item(theme_item("&XP Luna", ThemeChoice::Xp))
                        .item(theme_item("&Vista", ThemeChoice::Vista)),
                ),
        )
        .submenu(
            "&Insert",
            Menu::new()
                .item(item("&Date and Time...", Msg::ShowDate))
                .item(item("&Object...", Msg::Object)),
        )
        .submenu(
            "&Format",
            Menu::new()
                .item(item("&Font...", Msg::ShowFont))
                .item(item("&Bullet Style...", Msg::ShowBullets))
                .item(item("&Paragraph...", Msg::ShowParagraph))
                .item(item("&Tabs...", Msg::ShowTabs)),
        )
        .submenu(
            "&Help",
            Menu::new()
                .item(item("&Help Topics", Msg::Help).with_shortcut(Shortcut::key(Key::F(1))))
                .separator()
                .item(item("&About Bevel Write", Msg::About)),
        )
}

fn standard_toolbar() -> ToolBar<Msg> {
    let mut bar = ToolBar::new()
        .flat(true)
        .button_size(TOOL_BUTTON, 22)
        .with_images(glyphs::images());
    bar = bar.button(
        ToolButton::new("New")
            .image(icon::NEW)
            .hint("New")
            .on_click(Msg::Tool(Tool::New)),
    );
    bar = bar.button(
        ToolButton::new("Open")
            .image(icon::OPEN)
            .hint("Open")
            .on_click(Msg::Tool(Tool::Open)),
    );
    bar = bar.button(
        ToolButton::new("Save")
            .image(icon::SAVE)
            .hint("Save")
            .on_click(Msg::Tool(Tool::Save)),
    );
    bar = bar.button(ToolButton::separator().width(SEPARATOR));
    bar = bar.button(
        ToolButton::new("Print")
            .image(icon::PRINT)
            .hint("Print")
            .on_click(Msg::Tool(Tool::Print)),
    );
    bar = bar.button(
        ToolButton::new("Print Preview")
            .image(icon::PREVIEW)
            .hint("Print Preview")
            .on_click(Msg::Tool(Tool::Preview)),
    );
    bar = bar.button(ToolButton::separator().width(SEPARATOR));
    bar = bar.button(
        ToolButton::new("Find")
            .image(icon::FIND)
            .hint("Find")
            .on_click(Msg::Tool(Tool::Find)),
    );
    bar = bar.button(ToolButton::separator().width(SEPARATOR));
    bar = bar.button(
        ToolButton::new("Cut")
            .image(icon::CUT)
            .hint("Cut")
            .on_click(Msg::Tool(Tool::Cut)),
    );
    bar = bar.button(
        ToolButton::new("Copy")
            .image(icon::COPY)
            .hint("Copy")
            .on_click(Msg::Tool(Tool::Copy)),
    );
    bar = bar.button(
        ToolButton::new("Paste")
            .image(icon::PASTE)
            .hint("Paste")
            .on_click(Msg::Tool(Tool::Paste)),
    );
    bar = bar.button(
        ToolButton::new("Undo")
            .image(icon::UNDO)
            .hint("Undo")
            .on_click(Msg::Tool(Tool::Undo)),
    );
    bar = bar.button(ToolButton::separator().width(SEPARATOR));
    bar = bar.button(
        ToolButton::new("Date/Time")
            .image(icon::DATE)
            .hint("Date/Time")
            .on_click(Msg::Tool(Tool::Date)),
    );
    bar = bar.button(ToolButton::separator().width(2));
    bar
}

#[derive(Clone, Copy)]
enum ToggleKind {
    Styles,
    Align,
    Bullets,
}

fn format_toolbar(kind: ToggleKind) -> ToolBar<Msg> {
    let mut bar = ToolBar::new()
        .flat(true)
        .transparent(true)
        .align(Align::None)
        .button_size(TOOL_BUTTON, 22)
        .with_images(glyphs::images());
    match kind {
        ToggleKind::Styles => {
            for (caption, image, message, index) in [
                ("Bold", icon::BOLD, Msg::ToggleBold, 0),
                ("Italic", icon::ITALIC, Msg::ToggleItalic, 1),
                ("Underline", icon::UNDERLINE, Msg::ToggleUnderline, 2),
            ] {
                let _ = index;
                bar = bar.button(
                    ToolButton::check(caption)
                        .image(image)
                        .hint(caption)
                        .on_click_with(move || message.clone()),
                );
            }
            bar = bar.button(
                ToolButton::drop_down("Font Color", color_menu())
                    .image(icon::COLOR)
                    .hint("Font Color"),
            );
        }
        ToggleKind::Align => {
            for (caption, image, message) in [
                (
                    "Align Left",
                    icon::ALIGN_LEFT,
                    Msg::SetAlign(TextAlign::Left),
                ),
                (
                    "Center",
                    icon::ALIGN_CENTER,
                    Msg::SetAlign(TextAlign::Center),
                ),
                (
                    "Align Right",
                    icon::ALIGN_RIGHT,
                    Msg::SetAlign(TextAlign::Right),
                ),
            ] {
                bar = bar.button(
                    ToolButton::check(caption)
                        .grouped(true)
                        .allow_all_up(false)
                        .down(caption == "Align Left")
                        .image(image)
                        .hint(caption)
                        .on_click_with(move || message.clone()),
                );
            }
        }
        ToggleKind::Bullets => {
            bar = bar.button(
                ToolButton::check("Bullets")
                    .image(icon::BULLETS)
                    .hint("Bullets")
                    .on_click(Msg::ToggleBullets),
            );
        }
    }
    bar
}

fn color_menu() -> Menu<Msg> {
    let colors = [
        ("Black", Color::rgb(0x000000)),
        ("Maroon", Color::rgb(0x800000)),
        ("Olive", Color::rgb(0x808000)),
        ("Green", Color::rgb(0x008000)),
        ("Teal", Color::rgb(0x008080)),
        ("Navy", Color::rgb(0x000080)),
        ("Purple", Color::rgb(0x800080)),
        ("Red", Color::rgb(0xc00000)),
        ("Blue", Color::rgb(0x0000c0)),
    ];
    let mut menu = Menu::new();
    for (name, color) in colors {
        menu = menu.item(MenuItem::new(name).on_click(Msg::SetColor(color)));
    }
    menu
}

fn style_part(paragraph: &mut editor::Paragraph, needle: &str, style: Style) {
    let text = paragraph.text();
    if let Some(byte) = text.find(needle) {
        let from = text[..byte].chars().count();
        let to = from + needle.chars().count();
        Document::style_part(paragraph, from, to, style);
    }
}

fn sample_document(default: Style) -> Document {
    let mut doc = Document::new(default);
    let heading = Style::new(FACE_CAPTION, 14)
        .bold()
        .color(Color::rgb(0x1c2f60));
    doc.push(Document::paragraph("Bevel Write", heading));

    let mut tagline = Document::paragraph(
        "A small rich-text word processor for a 2002 desktop",
        Style::new(FACE_UI, 9).italic().color(Color::rgb(0x505050)),
    );
    tagline.align = TextAlign::Center;
    doc.push(tagline);

    let body = Style::new(FACE_UI, 10);
    let mut intro = Document::paragraph(
        "Bevel Write is a demonstration rich-text editor built from the bevel widget library. Each paragraph keeps its own alignment, indents and bullets, and each run its own face, size, weight and color.",
        body,
    );
    style_part(
        &mut intro,
        "rich-text editor",
        body.bold().color(Color::rgb(0x702020)),
    );
    style_part(&mut intro, "indents", body.italic());
    style_part(
        &mut intro,
        "color",
        body.underline().color(Color::rgb(0x204080)),
    );
    doc.push(intro);

    doc.push(Document::paragraph(
        "What this sample shows",
        Style::new(FACE_XP, 11).bold(),
    ));
    for line in [
        "Menus, a standard toolbar and the format bar",
        "A ruler with draggable indent markers and tab stops",
        "Find and Replace, the Font dialog and small paragraph forms",
    ] {
        let mut bullet = Document::paragraph(line, Style::new(FACE_UI, 10));
        bullet.bullet = Bullet::Round;
        bullet.left = 24;
        doc.push(bullet);
    }

    let mut mixed = Document::paragraph(
        "Try the ruler: drag a marker, click to add a tab stop, or use Format > Paragraph. Faces here: bevel UI Sans, bevel XP Sans and bevel-mono.bvf.",
        body,
    );
    style_part(&mut mixed, "bevel UI Sans", body.bold());
    style_part(&mut mixed, "bevel XP Sans", body.bold());
    style_part(
        &mut mixed,
        "bevel-mono.bvf",
        Style::new(FACE_MONO, 9).color(Color::rgb(0x404040)),
    );
    doc.push(mixed);

    doc
}

fn theme_named(name: &str) -> Option<ThemeChoice> {
    match name.trim().to_ascii_lowercase().as_str() {
        "classic" | "98" | "2000" => Some(ThemeChoice::Classic),
        "xp" | "luna" => Some(ThemeChoice::Xp),
        "vista" | "aero" => Some(ThemeChoice::Vista),
        _ => None,
    }
}

/// The theme named by `BEVEL_WRITEPAD_THEME` or `--theme=<name>`.
fn initial_theme() -> ThemeChoice {
    if let Ok(name) = std::env::var("BEVEL_WRITEPAD_THEME")
        && let Some(theme) = theme_named(&name)
    {
        return theme;
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        for arg in std::env::args().skip(1) {
            if let Some(name) = arg.strip_prefix("--theme=")
                && let Some(theme) = theme_named(name)
            {
                return theme;
            }
        }
    }
    ThemeChoice::Classic
}

#[cfg(not(target_arch = "wasm32"))]
fn main() -> Result<(), bevel::Error> {
    env_logger::Builder::from_env(env_logger::Env::default().default_filter_or("info,wgpu=warn"))
        .init();
    bevel::run::<WriteApp>()
}

#[cfg(target_arch = "wasm32")]
fn main() {
    use wasm_bindgen::JsCast;
    let element = web_sys::window()
        .and_then(|window| window.document())
        .and_then(|document| document.get_element_by_id("app"))
        .and_then(|element| element.dyn_into::<web_sys::HtmlElement>().ok())
        .expect("the page has a #app element");
    if let Err(error) = bevel::run_in::<WriteApp>(element) {
        web_sys::console::error_1(&format!("{error}").into());
    }
}

#[cfg(all(test, not(target_arch = "wasm32")))]
mod tests;

#[cfg(all(test, not(target_arch = "wasm32")))]
mod site;
