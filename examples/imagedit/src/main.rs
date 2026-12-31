//! Bevel Image Editor: a 2002-era icon and bitmap editor.
//!
//! A menu, a standard toolbar, a two-column tool palette, a color palette strip and a status
//! bar around a zoomed canvas in a scroll box, with an actual-size preview. The document is an
//! in-app RGBA buffer with real tools (pencil, brush, eraser, bucket, picker, line, rectangle,
//! ellipse, text and a rectangular selection with move/cut/copy/paste), per-stroke undo, and
//! uncompressed BMP open/save through bevel's common file dialogs.

mod bmp;
mod document;
mod glyphs;

use bevel::{
    Align, Application, BorderStyle, Button, Canvas, Color, Drawing, EdgeStyle, FileDialog,
    FileDialogAction, FileDialogOptions, FileDialogResult, FileFilter, FileSystem, FileView, Font,
    FormId, Handle, Key, KeyEvent, Label, MemoryFileSystem, Menu, MenuItem, MessageButtons,
    MessageIcon, MouseButton, MouseEvent, MouseKind, Panel, RadioButton, ScrollBox, Shortcut,
    SpinEdit, StatusBar, StatusPanel, Theme, ToolBar, ToolButton, Ui,
};
use document::Bitmap;
use glyphs::icon;

const FONT: &[u8] = include_bytes!("../../../assets/fonts/wine-ms-sans-serif.bvf");

/// The themes the editor can wear. Classic is the default.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ThemeChoice {
    Classic,
    Xp,
    Vista,
}

impl ThemeChoice {
    pub fn name(self) -> &'static str {
        match self {
            ThemeChoice::Classic => "Classic",
            ThemeChoice::Xp => "XP",
            ThemeChoice::Vista => "Vista",
        }
    }

    fn build(self) -> Theme {
        match self {
            ThemeChoice::Classic => Theme::classic(),
            ThemeChoice::Xp => Theme::try_xp().expect("the embedded XP theme loads"),
            ThemeChoice::Vista => Theme::try_vista().expect("the embedded Vista theme loads"),
        }
    }
}

/// Theme faces are not part of the MIT `bevel` crate (`assets/fonts/README.md`). Native builds
/// read them from `crates/bevel-fonts/fonts`; the browser embeds them.
#[cfg(not(target_arch = "wasm32"))]
mod theme_fonts {
    use std::path::PathBuf;

    use bevel::Font;

    pub const FAMILIES: [(&str, &str); 4] = [
        ("bevel XP Sans", "bevel-xp-sans.bvf"),
        ("bevel UI Sans", "bevel-ui-sans.bvf"),
        ("bevel Vista UI Sans", "bevel-vista-sans.bvf"),
        ("bevel Caption Sans", "bevel-caption-sans.bvf"),
    ];

    fn candidates(file: &str) -> Vec<PathBuf> {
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

    pub fn register<M: Send + 'static>(ui: &mut bevel::Ui<M>) -> Vec<&'static str> {
        let mut missing = Vec::new();
        for (family, file) in FAMILIES {
            let font = candidates(file).into_iter().find_map(|path| {
                let bytes = std::fs::read(path).ok()?;
                Font::from_bytes(&bytes).ok()
            });
            match font {
                Some(font) => ui.set_theme_font(family, font),
                None => missing.push(family),
            }
        }
        missing
    }
}

#[cfg(target_arch = "wasm32")]
mod theme_fonts {
    use bevel::Font;

    pub fn register<M: Send + 'static>(ui: &mut bevel::Ui<M>) -> Vec<&'static str> {
        let families = [
            (
                "bevel XP Sans",
                &include_bytes!("../../../crates/bevel-fonts/fonts/bevel-xp-sans.bvf")[..],
            ),
            (
                "bevel UI Sans",
                &include_bytes!("../../../crates/bevel-fonts/fonts/bevel-ui-sans.bvf")[..],
            ),
            (
                "bevel Vista UI Sans",
                &include_bytes!("../../../crates/bevel-fonts/fonts/bevel-vista-sans.bvf")[..],
            ),
            (
                "bevel Caption Sans",
                &include_bytes!("../../../crates/bevel-fonts/fonts/bevel-caption-sans.bvf")[..],
            ),
        ];
        for (family, bytes) in families {
            ui.set_theme_font(
                family,
                Font::from_bytes(bytes).expect("an embedded theme strike is valid"),
            );
        }
        Vec::new()
    }
}

/// The editing tools, in palette order (two per row).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tool {
    Select,
    Pencil,
    Brush,
    Eraser,
    Fill,
    Picker,
    Line,
    Rect,
    RectFilled,
    Ellipse,
    EllipseFilled,
    Text,
}

impl Tool {
    pub const ALL: [Tool; 12] = [
        Tool::Select,
        Tool::Pencil,
        Tool::Brush,
        Tool::Eraser,
        Tool::Fill,
        Tool::Picker,
        Tool::Line,
        Tool::Rect,
        Tool::RectFilled,
        Tool::Ellipse,
        Tool::EllipseFilled,
        Tool::Text,
    ];

    fn caption(self) -> &'static str {
        match self {
            Tool::Select => "Select",
            Tool::Pencil => "Pencil",
            Tool::Brush => "Brush",
            Tool::Eraser => "Eraser",
            Tool::Fill => "Fill",
            Tool::Picker => "Color Picker",
            Tool::Line => "Line",
            Tool::Rect => "Rectangle",
            Tool::RectFilled => "Filled Rectangle",
            Tool::Ellipse => "Ellipse",
            Tool::EllipseFilled => "Filled Ellipse",
            Tool::Text => "Text",
        }
    }

    fn icon(self) -> usize {
        match self {
            Tool::Select => icon::SELECT,
            Tool::Pencil => icon::PENCIL,
            Tool::Brush => icon::BRUSH,
            Tool::Eraser => icon::ERASER,
            Tool::Fill => icon::FILL,
            Tool::Picker => icon::PICKER,
            Tool::Line => icon::LINE,
            Tool::Rect => icon::RECT,
            Tool::RectFilled => icon::RECT_FILLED,
            Tool::Ellipse => icon::ELLIPSE,
            Tool::EllipseFilled => icon::ELLIPSE_FILLED,
            Tool::Text => icon::TEXT,
        }
    }

    fn shortcut(self) -> char {
        match self {
            Tool::Select => 's',
            Tool::Pencil => 'p',
            Tool::Brush => 'b',
            Tool::Eraser => 'e',
            Tool::Fill => 'f',
            Tool::Picker => 'k',
            Tool::Line => 'l',
            Tool::Rect | Tool::RectFilled => 'r',
            Tool::Ellipse | Tool::EllipseFilled => 'o',
            Tool::Text => 't',
        }
    }
}

/// The 28 colors of the palette strip: two rows of fourteen, as in the paint programs of
/// the era. The values are an original palette, not a copy of any product's.
pub const PALETTE: [Color; 28] = [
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
    Color::rgb(0x404040),
    Color::rgb(0xff8000),
    Color::rgb(0x804000),
    Color::rgb(0x80ff00),
    Color::rgb(0x00a080),
    Color::rgb(0x8080ff),
    Color::rgb(0xff80c0),
    Color::rgb(0xd0d0d0),
    Color::rgb(0xf0e0b0),
    Color::rgb(0xb0e0f0),
    Color::rgb(0xc0a0e0),
    Color::rgb(0xf0f0f0),
];

pub const SWATCH_X0: i32 = 48;
pub const SWATCH_Y0: i32 = 4;
pub const SWATCH_W: i32 = 14;
pub const SWATCH_STEP_X: i32 = 17;
pub const SWATCH_STEP_Y: i32 = 18;
pub const SWATCH_COLS: i32 = 14;
pub const PALETTE_HEIGHT: i32 = 44;

const GRID_COLOR: Color = Color::rgb(0x808080);
const ZOOM_STEPS: [i32; 8] = [1, 2, 3, 4, 6, 8, 12, 16];

const TOOLBAR_UNDO: usize = 4;
const TOOLBAR_REDO: usize = 5;
const TOOLBAR_CUT: usize = 7;
const TOOLBAR_COPY: usize = 8;
const TOOLBAR_PASTE: usize = 9;
const TOOLBAR_GRID: usize = 13;

const VIEW_GRID: usize = 4;
const VIEW_PALETTE: usize = 5;
const VIEW_THEME: usize = 7;

#[derive(Debug, Clone, PartialEq)]
pub enum Msg {
    Tool(Tool),
    Canvas(MouseEvent),
    CanvasKey(KeyEvent),
    Palette(MouseEvent),
    ZoomIn,
    ZoomOut,
    ActualSize,
    ToggleGrid,
    TogglePalette,
    Undo,
    Redo,
    Cut,
    Copy,
    Paste,
    SelectAll,
    DeleteSelection,
    MoveSelection(i32, i32),
    NewOpen,
    ResizeOpen,
    SizeOk,
    SizeCancel,
    FlipHorizontal,
    Rotate90,
    InvertColors,
    OpenFile,
    SaveFile,
    FileDialog(FileDialogAction),
    FileResult(FileDialogResult),
    ColorPicked(Color),
    Theme(ThemeChoice),
    About,
    Ignore,
    Exit,
}

/// Which palette swatch a color dialog is editing.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Slot {
    Primary,
    Secondary,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum SizeKind {
    New,
    Resize,
}

struct SizeForm {
    form: FormId,
    width: Handle<SpinEdit<Msg>>,
    height: Handle<SpinEdit<Msg>>,
    kind: SizeKind,
    depth: Vec<Handle<RadioButton<Msg>>>,
}

/// A rubber-banded shape, in image pixels.
#[derive(Clone, Debug)]
struct Preview {
    kind: Tool,
    start: (i32, i32),
    end: (i32, i32),
    color: Color,
}

#[derive(Clone, Debug)]
enum Drag {
    Paint {
        last: (i32, i32),
        size: i32,
        color: Color,
    },
    Shape,
    Select {
        start: (i32, i32),
    },
    Move {
        start: (i32, i32),
        origin: bevel::Rect,
        float: Bitmap,
    },
}

pub struct ImageEditor {
    main: FormId,
    canvas: Handle<Canvas<Msg>>,
    preview: Handle<Canvas<Msg>>,
    palette: Handle<Canvas<Msg>>,
    toolbar: Handle<ToolBar<Msg>>,
    tool_bars: Vec<Handle<ToolBar<Msg>>>,
    status: Handle<StatusBar<Msg>>,
    doc: Bitmap,
    file_name: String,
    depth: u8,
    zoom: i32,
    grid: bool,
    palette_visible: bool,
    tool: Tool,
    primary: Color,
    secondary: Color,
    brush_size: i32,
    selection: Option<bevel::Rect>,
    clipboard: Option<Bitmap>,
    preview_shape: Option<Preview>,
    drag: Option<Drag>,
    undo: Vec<Bitmap>,
    redo: Vec<Bitmap>,
    hover: Option<(i32, i32)>,
    message: String,
    files: MemoryFileSystem,
    file: Option<FileDialog<Msg>>,
    color_form: Option<FormId>,
    color_target: Slot,
    size_form: Option<SizeForm>,
    theme: ThemeChoice,
}

fn main_menu() -> Menu<Msg> {
    Menu::new()
        .submenu(
            "&File",
            Menu::new()
                .item(
                    MenuItem::new("&New...")
                        .with_shortcut(Shortcut::ctrl('n'))
                        .on_click(Msg::NewOpen),
                )
                .item(
                    MenuItem::new("&Open...")
                        .with_shortcut(Shortcut::ctrl('o'))
                        .on_click(Msg::OpenFile),
                )
                .item(
                    MenuItem::new("Save &As...")
                        .with_shortcut(Shortcut::ctrl('s'))
                        .on_click(Msg::SaveFile),
                )
                .separator()
                .item(MenuItem::new("E&xit").on_click(Msg::Exit)),
        )
        .submenu(
            "&Edit",
            Menu::new()
                .item(
                    MenuItem::new("&Undo")
                        .with_shortcut(Shortcut::ctrl('z'))
                        .on_click(Msg::Undo),
                )
                .item(
                    MenuItem::new("&Redo")
                        .with_shortcut(Shortcut::ctrl('y'))
                        .on_click(Msg::Redo),
                )
                .separator()
                .item(
                    MenuItem::new("Cu&t")
                        .with_shortcut(Shortcut::ctrl('x'))
                        .on_click(Msg::Cut),
                )
                .item(
                    MenuItem::new("&Copy")
                        .with_shortcut(Shortcut::ctrl('c'))
                        .on_click(Msg::Copy),
                )
                .item(
                    MenuItem::new("&Paste")
                        .with_shortcut(Shortcut::ctrl('v'))
                        .on_click(Msg::Paste),
                )
                .separator()
                .item(
                    MenuItem::new("Select &All")
                        .with_shortcut(Shortcut::ctrl('a'))
                        .on_click(Msg::SelectAll),
                )
                .item(
                    MenuItem::new("&Delete")
                        .with_shortcut(Shortcut::key(Key::Delete))
                        .on_click(Msg::DeleteSelection),
                ),
        )
        .submenu(
            "&View",
            Menu::new()
                .item(MenuItem::new("Zoom &In").on_click(Msg::ZoomIn))
                .item(MenuItem::new("Zoom &Out").on_click(Msg::ZoomOut))
                .item(MenuItem::new("&Actual Size").on_click(Msg::ActualSize))
                .separator()
                .item(
                    MenuItem::new("&Grid")
                        .checked(true)
                        .on_click(Msg::ToggleGrid),
                )
                .item(
                    MenuItem::new("&Palette")
                        .checked(true)
                        .on_click(Msg::TogglePalette),
                )
                .separator()
                .submenu(
                    "&Theme",
                    Menu::new()
                        .item(
                            MenuItem::new("&Classic")
                                .radio(true)
                                .checked(true)
                                .on_click(Msg::Theme(ThemeChoice::Classic)),
                        )
                        .item(
                            MenuItem::new("&XP Luna")
                                .radio(true)
                                .on_click(Msg::Theme(ThemeChoice::Xp)),
                        )
                        .item(
                            MenuItem::new("&Vista")
                                .radio(true)
                                .on_click(Msg::Theme(ThemeChoice::Vista)),
                        ),
                ),
        )
        .submenu(
            "&Image",
            Menu::new()
                .item(MenuItem::new("&Resize...").on_click(Msg::ResizeOpen))
                .separator()
                .item(MenuItem::new("&Flip Horizontal").on_click(Msg::FlipHorizontal))
                .item(MenuItem::new("&Rotate 90").on_click(Msg::Rotate90))
                .item(MenuItem::new("&Invert Colors").on_click(Msg::InvertColors)),
        )
        .submenu(
            "&Help",
            Menu::new().item(MenuItem::new("&About Image Editor").on_click(Msg::About)),
        )
}

fn standard_toolbar(images: bevel::ImageList) -> ToolBar<Msg> {
    ToolBar::new()
        .with_images(images)
        .button(
            ToolButton::new("New")
                .image(icon::NEW)
                .hint("New image")
                .on_click(Msg::NewOpen),
        )
        .button(
            ToolButton::new("Open")
                .image(icon::OPEN)
                .hint("Open a bitmap")
                .on_click(Msg::OpenFile),
        )
        .button(
            ToolButton::new("Save")
                .image(icon::SAVE)
                .hint("Save as a bitmap")
                .on_click(Msg::SaveFile),
        )
        .button(ToolButton::separator())
        .button(
            ToolButton::new("Undo")
                .image(icon::UNDO)
                .hint("Undo the last stroke")
                .on_click(Msg::Undo),
        )
        .button(
            ToolButton::new("Redo")
                .image(icon::REDO)
                .hint("Redo the last stroke")
                .on_click(Msg::Redo),
        )
        .button(ToolButton::separator())
        .button(
            ToolButton::new("Cut")
                .image(icon::CUT)
                .hint("Cut the selection")
                .on_click(Msg::Cut),
        )
        .button(
            ToolButton::new("Copy")
                .image(icon::COPY)
                .hint("Copy the selection")
                .on_click(Msg::Copy),
        )
        .button(
            ToolButton::new("Paste")
                .image(icon::PASTE)
                .hint("Paste over the selection")
                .on_click(Msg::Paste),
        )
        .button(ToolButton::separator())
        .button(
            ToolButton::new("Zoom In")
                .image(icon::ZOOM_IN)
                .hint("Zoom in (+)")
                .on_click(Msg::ZoomIn),
        )
        .button(
            ToolButton::new("Zoom Out")
                .image(icon::ZOOM_OUT)
                .hint("Zoom out (-)")
                .on_click(Msg::ZoomOut),
        )
        .button(
            ToolButton::check("Grid")
                .image(icon::GRID)
                .hint("Show the pixel grid at 4x and up")
                .on_click(Msg::ToggleGrid),
        )
}

/// The 5×7 pixel letter the Text tool stamps. A full text-entry tool with a caret and a face
/// picker is out of scope.
const TEXT_GLYPH: [&str; 7] = [
    "01110", "10001", "10001", "11111", "10001", "10001", "10001",
];

impl Application for ImageEditor {
    type Message = Msg;

    fn init(ui: &mut Ui<Msg>) -> Self {
        ui.set_font(Font::from_bytes(FONT).expect("the bundled font is valid"));
        let missing_fonts = theme_fonts::register(ui);
        if !missing_fonts.is_empty() {
            log::warn!(
                "theme fonts not found ({}); falling back to MS Sans Serif",
                missing_fonts.join(", ")
            );
        }
        let theme = initial_theme();
        ui.set_theme(theme.build());
        let images = glyphs::images();
        let mut form = ui
            .form()
            .caption("Bevel Image Editor - untitled.bmp")
            .icon(glyphs::app_icon())
            .size(960, 580)
            .menu(main_menu())
            .on_close(Msg::Exit);
        let main = form.id();
        let toolbar = form.add(standard_toolbar(images.clone()));
        let status = form.add(
            StatusBar::new()
                .panel(StatusPanel::new("Ready").width(280))
                .panel(StatusPanel::new("").width(110))
                .panel(StatusPanel::new("").width(120))
                .panel(StatusPanel::new("")),
        );
        let palette = form.add(
            Canvas::new()
                .align(Align::Bottom)
                .bounds(0, 0, 100, PALETTE_HEIGHT)
                .color(Color::rgb(0xc0c0c0))
                .on_mouse(|event| Some(Msg::Palette(event))),
        );
        let side = form.add(
            Panel::new()
                .align(Align::Left)
                .bounds(0, 0, 54, 100)
                .bevel_outer(bevel::Bevel::None),
        );
        let mut tool_bars = Vec::new();
        for row in 0..6 {
            let mut bar = ToolBar::new().with_images(images.clone());
            for column in 0..2 {
                let tool = Tool::ALL[row * 2 + column];
                bar = bar.button(
                    ToolButton::check(tool.caption())
                        .image(tool.icon())
                        .hint(format!("{} ({})", tool.caption(), tool.shortcut()))
                        .grouped(true)
                        .down(tool == Tool::Pencil)
                        .on_click_with(move || Msg::Tool(tool)),
                );
            }
            tool_bars.push(form.add_to(side, bar));
        }
        let preview_panel = form.add(
            Panel::new()
                .align(Align::Right)
                .bounds(0, 0, 150, 100)
                .bevel_outer(bevel::Bevel::None),
        );
        form.add_to(
            preview_panel,
            Label::new("Actual size").bounds(8, 6, 130, 14),
        );
        let preview = form.add_to(
            preview_panel,
            Canvas::new()
                .align(Align::Client)
                .bounds(0, 22, 150, 100)
                .color(Color::rgb(0x808080)),
        );
        let scroll = form.add(ScrollBox::new().align(Align::Client));
        let doc = document::demo();
        let zoom = 6;
        let canvas = form.add_to(
            scroll,
            Canvas::new()
                .bounds(0, 0, doc.width * zoom, doc.height * zoom)
                .focusable(true)
                .on_mouse(|event| Some(Msg::Canvas(event)))
                .on_key(|event| {
                    // Leave shortcuts such as Ctrl+C/X/V/Z to the menu bar.
                    let m = event.modifiers;
                    (!(m.ctrl || m.alt || m.logo)).then(|| Msg::CanvasKey(event.clone()))
                }),
        );

        let mut files = MemoryFileSystem::demo();
        let demo = bmp::to_text(&bmp::encode(&doc));
        files.add_file(
            "/Documents",
            "demo.bmp",
            demo.len() as u64,
            "12/13/2026 10:00 AM",
            &demo,
        );
        let mut sketch = Bitmap::new(24, 24, Color::rgb(0xffffff));
        sketch.rectangle(
            (3, 3),
            (20, 20),
            Color::rgb(0x000080),
            Some(Color::rgb(0xffe060)),
        );
        sketch.line((3, 20), (20, 3), Color::rgb(0x800000));
        let sketch = bmp::to_text(&bmp::encode(&sketch));
        files.add_file(
            "/Desktop",
            "sketch.bmp",
            sketch.len() as u64,
            "12/09/2026 11:08 AM",
            &sketch,
        );

        let mut app = ImageEditor {
            main,
            canvas,
            preview,
            palette,
            toolbar,
            tool_bars,
            status,
            doc,
            file_name: "untitled.bmp".to_owned(),
            depth: 24,
            zoom,
            grid: true,
            palette_visible: true,
            tool: Tool::Pencil,
            primary: Color::rgb(0x000000),
            secondary: Color::rgb(0xffffff),
            brush_size: 4,
            selection: None,
            clipboard: None,
            preview_shape: None,
            drag: None,
            undo: Vec::new(),
            redo: Vec::new(),
            hover: None,
            message: String::new(),
            files,
            file: None,
            color_form: None,
            color_target: Slot::Primary,
            size_form: None,
            theme,
        };
        if !missing_fonts.is_empty() {
            app.message = format!("Fonts missing: {}", missing_fonts.join(", "));
        }
        app.redraw_all(ui);
        app.sync(ui);
        if theme != ThemeChoice::Classic {
            app.apply_theme(ui, theme);
        }
        ui.focus(canvas);
        app
    }

    fn update(&mut self, message: Msg, ui: &mut Ui<Msg>) {
        let noisy = match &message {
            Msg::Canvas(event) | Msg::Palette(event) => matches!(
                event.kind,
                MouseKind::Move | MouseKind::Enter | MouseKind::Leave
            ),
            _ => false,
        };
        if !noisy {
            log::info!("{message:?}");
        }
        match message {
            Msg::Tool(tool) => {
                self.tool = tool;
                self.message = format!("Tool: {}", tool.caption());
            }
            Msg::Canvas(event) => self.canvas_event(ui, event),
            Msg::CanvasKey(event) => self.key_event(ui, &event),
            Msg::Palette(event) => self.palette_event(ui, event),
            Msg::ZoomIn => {
                let next = ZOOM_STEPS
                    .iter()
                    .copied()
                    .find(|zoom| *zoom > self.zoom)
                    .unwrap_or(self.zoom);
                self.set_zoom(ui, next);
            }
            Msg::ZoomOut => {
                let next = ZOOM_STEPS
                    .iter()
                    .rev()
                    .copied()
                    .find(|zoom| *zoom < self.zoom)
                    .unwrap_or(self.zoom);
                self.set_zoom(ui, next);
            }
            Msg::ActualSize => self.set_zoom(ui, 1),
            Msg::ToggleGrid => {
                self.grid = !self.grid;
                self.message = format!("Pixel grid: {}", if self.grid { "on" } else { "off" });
                self.redraw_editor(ui);
            }
            Msg::TogglePalette => {
                self.palette_visible = !self.palette_visible;
                let visible = self.palette_visible;
                ui[self.palette].set_visible(visible);
                self.message = format!(
                    "Color palette: {}",
                    if visible { "shown" } else { "hidden" }
                );
            }
            Msg::Undo => {
                if let Some(previous) = self.undo.pop() {
                    self.redo.push(std::mem::replace(&mut self.doc, previous));
                    self.selection = None;
                    self.preview_shape = None;
                    self.drag = None;
                    self.message = "Undo".to_owned();
                    self.document_changed(ui);
                } else {
                    self.message = "Nothing to undo".to_owned();
                }
            }
            Msg::Redo => {
                if let Some(next) = self.redo.pop() {
                    self.undo.push(std::mem::replace(&mut self.doc, next));
                    self.selection = None;
                    self.preview_shape = None;
                    self.drag = None;
                    self.message = "Redo".to_owned();
                    self.document_changed(ui);
                } else {
                    self.message = "Nothing to redo".to_owned();
                }
            }
            Msg::Cut => self.cut(ui),
            Msg::Copy => self.copy(ui),
            Msg::Paste => self.paste(ui),
            Msg::SelectAll => {
                self.selection = Some(self.doc.rect());
                self.redraw_editor(ui);
            }
            Msg::DeleteSelection => self.delete_selection(ui),
            Msg::MoveSelection(dx, dy) => self.move_selection(ui, dx, dy),
            Msg::NewOpen => self.show_size_dialog(ui, SizeKind::New),
            Msg::ResizeOpen => self.show_size_dialog(ui, SizeKind::Resize),
            Msg::SizeOk => self.apply_size(ui),
            Msg::SizeCancel => {
                if let Some(size) = self.size_form.take() {
                    ui.close(size.form);
                }
            }
            Msg::FlipHorizontal => {
                self.begin_undo();
                self.doc.flip_horizontal();
                self.message = "Flipped horizontally".to_owned();
                self.document_changed(ui);
            }
            Msg::Rotate90 => {
                self.begin_undo();
                self.doc.rotate_90();
                self.selection = None;
                self.message = "Rotated 90 degrees".to_owned();
                self.document_changed(ui);
            }
            Msg::InvertColors => {
                self.begin_undo();
                self.doc.invert();
                self.message = "Colors inverted".to_owned();
                self.document_changed(ui);
            }
            Msg::OpenFile => self.show_file_dialog(ui, false),
            Msg::SaveFile => self.show_file_dialog(ui, true),
            Msg::FileDialog(action) => {
                if let Some(dialog) = &mut self.file {
                    dialog.handle(action, ui);
                }
            }
            Msg::FileResult(result) => self.file_result(ui, result),
            Msg::ColorPicked(color) => {
                match self.color_target {
                    Slot::Primary => self.primary = color,
                    Slot::Secondary => self.secondary = color,
                }
                self.color_form = None;
                self.message = "Color chosen".to_owned();
                self.redraw_palette(ui);
            }
            Msg::Theme(choice) => self.apply_theme(ui, choice),
            Msg::About => {
                ui.message_dialog(
                    self.main,
                    "Bevel Image Editor\nA small bitmap and icon editor.\n\nAll artwork is drawn from primitives.",
                    "About Image Editor",
                    MessageIcon::Information,
                    MessageButtons::Ok,
                    |_| Msg::Ignore,
                );
            }
            Msg::Ignore => {}
            Msg::Exit => ui.close(self.main),
        }
        self.sync(ui);
    }
}

impl ImageEditor {
    fn effect_color(&self, button: MouseButton) -> Color {
        if button == MouseButton::Right {
            self.secondary
        } else {
            self.primary
        }
    }

    fn image_point(&self, position: bevel::Point) -> (i32, i32) {
        (
            (position.x / self.zoom).clamp(0, self.doc.width - 1),
            (position.y / self.zoom).clamp(0, self.doc.height - 1),
        )
    }

    fn set_zoom(&mut self, ui: &mut Ui<Msg>, zoom: i32) {
        self.zoom = zoom.clamp(1, 16);
        self.message = format!("Zoom: {}x", self.zoom);
        self.redraw_editor(ui);
    }

    fn begin_undo(&mut self) {
        self.undo.push(self.doc.clone());
        if self.undo.len() > 64 {
            self.undo.remove(0);
        }
        self.redo.clear();
    }

    /// Called after anything that changes the document or its size.
    fn document_changed(&mut self, ui: &mut Ui<Msg>) {
        self.redraw_all(ui);
    }

    fn redraw_all(&mut self, ui: &mut Ui<Msg>) {
        self.redraw_editor(ui);
        self.redraw_preview(ui);
        self.redraw_palette(ui);
    }

    fn redraw_editor(&mut self, ui: &mut Ui<Msg>) {
        let image = self.doc.to_image();
        let (width, height) = (self.doc.width, self.doc.height);
        let zoom = self.zoom;
        let (w, h) = (width * zoom, height * zoom);
        let grid = self.grid;
        let selection = self.selection;
        let float = match &self.drag {
            Some(Drag::Move { float, .. }) => Some(float.to_image()),
            _ => None,
        };
        let preview: Vec<(i32, i32)> = self
            .preview_shape
            .as_ref()
            .map(|shape| shape_pixels(width, height, shape))
            .unwrap_or_default();
        let preview_color = self.preview_shape.as_ref().map(|shape| shape.color);
        ui[self.canvas].set_bounds(0, 0, w, h);
        ui[self.canvas].draw(|d| {
            d.image_stretched(bevel::Rect::new(0, 0, w, h), &image);
            if grid && zoom >= 4 {
                for x in 0..=width {
                    d.fill_rect(bevel::Rect::new(x * zoom, 0, 1, h), GRID_COLOR);
                }
                for y in 0..=height {
                    d.fill_rect(bevel::Rect::new(0, y * zoom, w, 1), GRID_COLOR);
                }
            }
            if let (Some(float), Some(rect)) = (&float, selection) {
                d.image_stretched(
                    bevel::Rect::new(
                        rect.x * zoom,
                        rect.y * zoom,
                        float.width() as i32 * zoom,
                        float.height() as i32 * zoom,
                    ),
                    float,
                );
            }
            if let Some(color) = preview_color {
                for (x, y) in preview {
                    d.fill_rect(bevel::Rect::new(x * zoom, y * zoom, zoom, zoom), color);
                }
            }
            if let Some(rect) = selection {
                dashed_frame(
                    d,
                    bevel::Rect::new(
                        rect.x * zoom,
                        rect.y * zoom,
                        rect.width * zoom,
                        rect.height * zoom,
                    ),
                );
            }
            d.edge(bevel::Rect::new(0, 0, w, h), EdgeStyle::SunkenThin);
        });
    }

    fn redraw_preview(&mut self, ui: &mut Ui<Msg>) {
        let image = self.doc.to_image();
        let (w, h) = (self.doc.width, self.doc.height);
        ui[self.preview].draw(|d| {
            d.image_stretched(bevel::Rect::new(0, 0, w, h), &image);
            d.frame_rect(bevel::Rect::new(0, 0, w, h), Color::rgb(0x000000));
        });
    }

    fn redraw_palette(&mut self, ui: &mut Ui<Msg>) {
        let (primary, secondary) = (self.primary, self.secondary);
        ui[self.palette].draw(|d| {
            for (index, color) in PALETTE.iter().enumerate() {
                let column = index as i32 % SWATCH_COLS;
                let row = index as i32 / SWATCH_COLS;
                let rect = bevel::Rect::new(
                    SWATCH_X0 + column * SWATCH_STEP_X,
                    SWATCH_Y0 + row * SWATCH_STEP_Y,
                    SWATCH_W,
                    SWATCH_W,
                );
                d.fill_rect(rect, *color);
                d.frame_rect(rect, Color::rgb(0x404040));
            }
            d.fill_rect(bevel::Rect::new(6, 12, 16, 16), secondary);
            d.frame_rect(bevel::Rect::new(6, 12, 16, 16), Color::rgb(0x000000));
            d.fill_rect(bevel::Rect::new(14, 4, 16, 16), primary);
            d.frame_rect(bevel::Rect::new(14, 4, 16, 16), Color::rgb(0x000000));
            d.fill_rect(bevel::Rect::new(0, 0, 4096, 1), Color::rgb(0xffffff));
            d.fill_rect(
                bevel::Rect::new(0, PALETTE_HEIGHT - 1, 4096, 1),
                Color::rgb(0x808080),
            );
        });
    }

    fn canvas_event(&mut self, ui: &mut Ui<Msg>, event: MouseEvent) {
        match event.kind {
            MouseKind::Move | MouseKind::Enter => {
                self.hover = Some(self.image_point(event.position));
                if let Some(drag) = self.drag.take() {
                    let drag = self.continue_drag(ui, drag, event.position);
                    self.drag = drag;
                }
                self.sync(ui);
            }
            MouseKind::Leave => {
                self.hover = None;
                self.sync(ui);
            }
            MouseKind::Down(button) => self.pointer_down(ui, button, event),
            MouseKind::Up(_) => self.pointer_up(ui),
            MouseKind::Wheel(_)
            | MouseKind::HorizontalWheel(_)
            | MouseKind::WheelPixels { .. }
            | MouseKind::Zoom { .. } => {}
        }
    }

    fn pointer_down(&mut self, ui: &mut Ui<Msg>, button: MouseButton, event: MouseEvent) {
        let at = self.image_point(event.position);
        let color = self.effect_color(button);
        match self.tool {
            Tool::Select => {
                let inside = self
                    .selection
                    .is_some_and(|rect| rect.contains(bevel::Point::new(at.0, at.1)));
                if inside {
                    let rect = self.selection.expect("checked above");
                    self.begin_undo();
                    let float = self.doc.crop(rect);
                    self.doc.clear(rect, self.secondary);
                    self.drag = Some(Drag::Move {
                        start: at,
                        origin: rect,
                        float,
                    });
                    self.redraw_editor(ui);
                } else {
                    self.selection = Some(bevel::Rect::new(at.0, at.1, 1, 1));
                    self.drag = Some(Drag::Select { start: at });
                    self.redraw_editor(ui);
                }
            }
            Tool::Pencil | Tool::Brush | Tool::Eraser => {
                self.begin_undo();
                let size = if self.tool == Tool::Pencil {
                    1
                } else {
                    self.brush_size
                };
                let color = if self.tool == Tool::Eraser {
                    self.secondary
                } else {
                    color
                };
                self.doc.brush(at, size, color);
                self.drag = Some(Drag::Paint {
                    last: at,
                    size,
                    color,
                });
                self.redraw_editor(ui);
            }
            Tool::Fill => {
                self.begin_undo();
                self.doc.flood_fill(at, color);
                self.drag = None;
                self.redraw_editor(ui);
            }
            Tool::Picker => {
                let picked = self.doc.pixel(at.0, at.1);
                if button == MouseButton::Right {
                    self.secondary = picked;
                } else {
                    self.primary = picked;
                }
                self.message = format!(
                    "Picked color #{:02x}{:02x}{:02x}",
                    picked.r, picked.g, picked.b
                );
                self.redraw_palette(ui);
            }
            Tool::Line | Tool::Rect | Tool::RectFilled | Tool::Ellipse | Tool::EllipseFilled => {
                self.begin_undo();
                self.preview_shape = Some(Preview {
                    kind: self.tool,
                    start: at,
                    end: at,
                    color,
                });
                self.drag = Some(Drag::Shape);
                self.redraw_editor(ui);
            }
            Tool::Text => {
                self.begin_undo();
                self.stamp_text(at, color);
                self.drag = None;
                self.redraw_editor(ui);
            }
        }
        self.sync(ui);
    }

    /// Continues the drag with the pointer at `position`; returns the drag to keep.
    fn continue_drag(
        &mut self,
        ui: &mut Ui<Msg>,
        mut drag: Drag,
        position: bevel::Point,
    ) -> Option<Drag> {
        let at = self.image_point(position);
        match &mut drag {
            Drag::Paint { last, size, color } => {
                let from = *last;
                self.doc.stroke(from, at, *size, *color);
                *last = at;
                self.redraw_editor(ui);
            }
            Drag::Shape => {
                if let Some(shape) = &mut self.preview_shape {
                    shape.end = at;
                }
                self.redraw_editor(ui);
            }
            Drag::Select { start } => {
                self.selection = Some(rect_between(*start, at));
                self.redraw_editor(ui);
            }
            Drag::Move { start, origin, .. } => {
                let dx = at.0 - start.0;
                let dy = at.1 - start.1;
                let x = (origin.x + dx).clamp(0, (self.doc.width - origin.width).max(0));
                let y = (origin.y + dy).clamp(0, (self.doc.height - origin.height).max(0));
                self.selection = Some(bevel::Rect::new(x, y, origin.width, origin.height));
                self.redraw_editor(ui);
            }
        }
        Some(drag)
    }

    fn pointer_up(&mut self, ui: &mut Ui<Msg>) {
        match self.drag.take() {
            Some(Drag::Shape) => {
                if let Some(shape) = self.preview_shape.take() {
                    commit_shape(&mut self.doc, &shape);
                    self.message = format!("{} drawn", shape.kind.caption());
                }
                self.redraw_editor(ui);
            }
            Some(Drag::Move { float, .. }) => {
                if let Some(rect) = self.selection {
                    self.doc.blit(&float, rect.x, rect.y);
                }
                self.redraw_editor(ui);
            }
            Some(Drag::Select { .. }) => self.redraw_editor(ui),
            Some(Drag::Paint { .. }) => {
                self.message = "Stroke".to_owned();
            }
            None => {}
        }
        self.sync(ui);
    }

    fn stamp_text(&mut self, at: (i32, i32), color: Color) {
        for (y, row) in TEXT_GLYPH.iter().enumerate() {
            for (x, cell) in row.chars().enumerate() {
                if cell == '1' {
                    self.doc.set_pixel(at.0 + x as i32, at.1 + y as i32, color);
                }
            }
        }
    }

    fn key_event(&mut self, ui: &mut Ui<Msg>, event: &KeyEvent) {
        if !event.pressed || event.modifiers.ctrl || event.modifiers.alt || event.modifiers.logo {
            return;
        }
        match event.key {
            Key::Char(c) => match c.to_ascii_lowercase() {
                '+' | '=' => {
                    let next = ZOOM_STEPS
                        .iter()
                        .copied()
                        .find(|zoom| *zoom > self.zoom)
                        .unwrap_or(self.zoom);
                    self.set_zoom(ui, next);
                }
                '-' => {
                    let next = ZOOM_STEPS
                        .iter()
                        .rev()
                        .copied()
                        .find(|zoom| *zoom < self.zoom)
                        .unwrap_or(self.zoom);
                    self.set_zoom(ui, next);
                }
                '[' => {
                    self.brush_size = (self.brush_size - 1).max(1);
                    self.message = format!("Brush size: {}", self.brush_size);
                }
                ']' => {
                    self.brush_size = (self.brush_size + 1).min(16);
                    self.message = format!("Brush size: {}", self.brush_size);
                }
                shortcut => {
                    if let Some(tool) = Tool::ALL
                        .into_iter()
                        .find(|tool| tool.shortcut() == shortcut)
                    {
                        self.tool = tool;
                        self.message = format!("Tool: {}", tool.caption());
                    }
                }
            },
            Key::Delete => self.delete_selection(ui),
            Key::Left => self.move_selection(ui, -1, 0),
            Key::Right => self.move_selection(ui, 1, 0),
            Key::Up => self.move_selection(ui, 0, -1),
            Key::Down => self.move_selection(ui, 0, 1),
            Key::Escape => {
                self.selection = None;
                self.redraw_editor(ui);
            }
            _ => {}
        }
        self.sync(ui);
    }

    fn palette_event(&mut self, ui: &mut Ui<Msg>, event: MouseEvent) {
        let index = palette_index(event.position);
        if let MouseKind::Down(button @ (MouseButton::Left | MouseButton::Right)) = event.kind {
            let Some(index) = index else {
                return;
            };
            let color = PALETTE[index];
            if event.clicks >= 2 {
                self.color_target = if button == MouseButton::Right {
                    Slot::Secondary
                } else {
                    Slot::Primary
                };
                self.open_color_dialog(ui, color);
            } else if button == MouseButton::Right {
                self.secondary = color;
                self.message = format!(
                    "Secondary color: #{:02x}{:02x}{:02x}",
                    color.r, color.g, color.b
                );
            } else {
                self.primary = color;
                self.message = format!(
                    "Primary color: #{:02x}{:02x}{:02x}",
                    color.r, color.g, color.b
                );
            }
            self.redraw_palette(ui);
            self.sync(ui);
        }
    }

    fn open_color_dialog(&mut self, ui: &mut Ui<Msg>, initial: Color) {
        if self
            .color_form
            .is_some_and(|form| ui.form_rect(form).is_some())
        {
            return;
        }
        self.color_form = Some(ui.color_dialog(self.main, initial, Msg::ColorPicked));
    }

    fn copy_selection(&mut self) -> bool {
        let Some(rect) = self.selection else {
            return false;
        };
        self.clipboard = Some(self.doc.crop(rect));
        true
    }

    fn copy(&mut self, _ui: &mut Ui<Msg>) {
        if self.copy_selection() {
            self.message = "Copied the selection".to_owned();
        } else {
            self.message = "Nothing selected".to_owned();
        }
    }

    fn cut(&mut self, ui: &mut Ui<Msg>) {
        let Some(rect) = self.selection else {
            self.message = "Nothing selected".to_owned();
            return;
        };
        self.clipboard = Some(self.doc.crop(rect));
        self.begin_undo();
        self.doc.clear(rect, self.secondary);
        self.message = "Cut the selection".to_owned();
        self.redraw_editor(ui);
    }

    fn paste(&mut self, ui: &mut Ui<Msg>) {
        let Some(clipboard) = self.clipboard.clone() else {
            self.message = "The clipboard is empty".to_owned();
            return;
        };
        let at = self.selection.map_or((0, 0), |rect| (rect.x, rect.y));
        let x = at.0.clamp(0, (self.doc.width - clipboard.width).max(0));
        let y = at.1.clamp(0, (self.doc.height - clipboard.height).max(0));
        self.begin_undo();
        self.doc.blit(&clipboard, x, y);
        self.selection = Some(bevel::Rect::new(x, y, clipboard.width, clipboard.height));
        self.message = "Pasted the selection".to_owned();
        self.redraw_editor(ui);
    }

    fn delete_selection(&mut self, ui: &mut Ui<Msg>) {
        let Some(rect) = self.selection else {
            self.message = "Nothing selected".to_owned();
            return;
        };
        self.begin_undo();
        self.doc.clear(rect, self.secondary);
        self.message = "Cleared the selection".to_owned();
        self.redraw_editor(ui);
    }

    fn move_selection(&mut self, ui: &mut Ui<Msg>, dx: i32, dy: i32) {
        let Some(rect) = self.selection else {
            return;
        };
        let x = (rect.x + dx).clamp(0, (self.doc.width - rect.width).max(0));
        let y = (rect.y + dy).clamp(0, (self.doc.height - rect.height).max(0));
        if (x, y) == (rect.x, rect.y) {
            return;
        }
        self.begin_undo();
        let piece = self.doc.crop(rect);
        self.doc.clear(rect, self.secondary);
        self.doc.blit(&piece, x, y);
        self.selection = Some(bevel::Rect::new(x, y, rect.width, rect.height));
        self.message = format!("Selection moved to {x}, {y}");
        self.redraw_editor(ui);
    }

    fn show_size_dialog(&mut self, ui: &mut Ui<Msg>, kind: SizeKind) {
        if self.size_form.is_some() {
            return;
        }
        let (title, width, height) = match kind {
            SizeKind::New => ("New Image", 64, 48),
            SizeKind::Resize => ("Resize Image", self.doc.width, self.doc.height),
        };
        let tall = kind == SizeKind::New;
        let mut form = ui
            .form()
            .caption(title)
            .size(330, if tall { 210 } else { 150 })
            .border(BorderStyle::Dialog)
            .modal(self.main)
            .centered();
        let form_id = form.id();
        form.add(Label::new("&Width:").bounds(22, 20, 60, 14));
        let spin_width = form.add(
            SpinEdit::new()
                .range(1, 512)
                .with_value(width)
                .bounds(96, 18, 70, 21),
        );
        form.add(Label::new("&Height:").bounds(22, 50, 60, 14));
        let spin_height = form.add(
            SpinEdit::new()
                .range(1, 512)
                .with_value(height)
                .bounds(96, 48, 70, 21),
        );
        let mut depth = Vec::new();
        if tall {
            form.add(Label::new("Color &depth:").bounds(22, 80, 90, 14));
            for (index, (caption, bits)) in
                [("&1-bit", 1), ("&4-bit", 4), ("8-&bit", 8), ("&24-bit", 24)]
                    .into_iter()
                    .enumerate()
            {
                let column = index as i32 % 2;
                let row = index as i32 / 2;
                depth.push(
                    form.add(
                        RadioButton::new(caption)
                            .bounds(30 + column * 140, 96 + row * 20, 130, 17)
                            .checked(bits == 24)
                            .on_select(Msg::Ignore),
                    ),
                );
            }
        }
        let y = if tall { 150 } else { 90 };
        form.add(
            Button::new("OK")
                .bounds(150, y, 64, 22)
                .on_click(Msg::SizeOk),
        );
        form.add(
            Button::new("Cancel")
                .bounds(226, y, 64, 22)
                .on_click(Msg::SizeCancel),
        );
        self.size_form = Some(SizeForm {
            form: form_id,
            width: spin_width,
            height: spin_height,
            kind,
            depth,
        });
    }

    fn apply_size(&mut self, ui: &mut Ui<Msg>) {
        let Some(size) = self.size_form.take() else {
            return;
        };
        let width = ui[size.width].value();
        let height = ui[size.height].value();
        for (index, radio) in size.depth.iter().enumerate() {
            if ui[*radio].is_checked() {
                self.depth = [1, 4, 8, 24][index];
            }
        }
        ui.close(size.form);
        match size.kind {
            SizeKind::New => {
                let fill = if self.depth == 32 {
                    Color::new(0, 0, 0, 0)
                } else {
                    Color::rgb(0xffffff)
                };
                self.doc = Bitmap::new(width, height, fill);
                self.file_name = "untitled.bmp".to_owned();
                self.selection = None;
                self.preview_shape = None;
                self.drag = None;
                self.undo.clear();
                self.redo.clear();
                self.zoom = 1;
                self.message = format!("New {width} x {height}, {}-bit", self.depth);
                self.redraw_editor(ui);
            }
            SizeKind::Resize => {
                self.begin_undo();
                self.doc = self.doc.resized(width, height);
                self.selection = None;
                self.message = format!("Resized to {width} x {height}");
                self.redraw_editor(ui);
            }
        }
    }

    fn show_file_dialog(&mut self, ui: &mut Ui<Msg>, save: bool) {
        if self.file.is_some() {
            return;
        }
        let options = FileDialogOptions::new()
            .caption(if save { "Save As" } else { "Open" })
            .initial_dir("/Documents")
            .initial_name(&self.file_name)
            .view(FileView::List)
            .filters([
                FileFilter::new("Bitmap Images (*.bmp)", ["*.bmp"]),
                FileFilter::new("All Files (*.*)", ["*.*"]),
            ]);
        let files: Box<dyn FileSystem> = Box::new(self.files.clone());
        self.file = Some(if save {
            FileDialog::save(
                ui,
                self.main,
                options,
                files,
                Msg::FileDialog,
                Msg::FileResult,
            )
        } else {
            FileDialog::open(
                ui,
                self.main,
                options,
                files,
                Msg::FileDialog,
                Msg::FileResult,
            )
        });
    }

    fn file_result(&mut self, ui: &mut Ui<Msg>, result: FileDialogResult) {
        self.file = None;
        match result {
            FileDialogResult::Open { path, .. } => {
                let decoded = self
                    .files
                    .read(&path)
                    .map_err(|error| error.to_string())
                    .and_then(|text| bmp::decode(&bmp::from_text(&text)));
                match decoded {
                    Ok(bitmap) => {
                        let name = file_name(&path);
                        self.doc = bitmap;
                        self.file_name = name.clone();
                        self.selection = None;
                        self.preview_shape = None;
                        self.drag = None;
                        self.undo.clear();
                        self.redo.clear();
                        self.message = format!("Opened {name}");
                        self.redraw_all(ui);
                    }
                    Err(error) => {
                        self.message = format!("Cannot open {path}: {error}");
                    }
                }
            }
            FileDialogResult::Save { path, .. } => {
                let bytes = bmp::encode(&self.doc);
                match self.files.write(&path, &bmp::to_text(&bytes)) {
                    Ok(()) => {
                        self.file_name = file_name(&path);
                        self.message = format!("Saved {path} ({} bytes)", bytes.len());
                    }
                    Err(error) => self.message = format!("Cannot save {path}: {error}"),
                }
            }
            FileDialogResult::Canceled => self.message = "File dialog canceled".to_owned(),
            FileDialogResult::Failed { message } => self.message = message,
            _ => {}
        }
    }

    fn apply_theme(&mut self, ui: &mut Ui<Msg>, choice: ThemeChoice) {
        self.theme = choice;
        ui.set_theme(choice.build());
        if let Some(theme) = ui
            .menu_mut(self.main)
            .and_then(|menu| menu.items_mut()[2].submenu_mut())
            .and_then(|view| view.items_mut()[VIEW_THEME].submenu_mut())
        {
            for (index, item) in theme.items_mut().iter_mut().enumerate() {
                item.set_checked(index == choice as usize);
            }
        }
        self.message = format!("Theme: {}, scheme: {}", choice.name(), ui.scheme().name);
        log::info!(target: "imagedit", "{}", self.message);
        self.redraw_all(ui);
    }

    fn sync(&mut self, ui: &mut Ui<Msg>) {
        let (width, height) = self.doc.size();
        let status = &mut ui[self.status];
        status.set_text(
            0,
            if self.message.is_empty() {
                "Ready".to_owned()
            } else {
                self.message.clone()
            },
        );
        status.set_text(
            1,
            self.hover
                .map_or(String::new(), |(x, y)| format!("{x}, {y}")),
        );
        status.set_text(2, format!("{width} x {height}"));
        status.set_text(3, format!("Zoom: {}x", self.zoom));
        ui.set_caption(
            self.main,
            format!("Bevel Image Editor - {}", self.file_name),
        );

        let undo = !self.undo.is_empty();
        let redo = !self.redo.is_empty();
        let has_selection = self.selection.is_some();
        let clipboard = self.clipboard.is_some();
        let toolbar = self.toolbar;
        let bar = &mut ui[toolbar];
        bar.set_button_enabled(TOOLBAR_UNDO, undo);
        bar.set_button_enabled(TOOLBAR_REDO, redo);
        bar.set_button_enabled(TOOLBAR_CUT, has_selection);
        bar.set_button_enabled(TOOLBAR_COPY, has_selection);
        bar.set_button_enabled(TOOLBAR_PASTE, clipboard);
        bar.set_down(TOOLBAR_GRID, self.grid);
        for (index, tool) in Tool::ALL.into_iter().enumerate() {
            let handle = self.tool_bars[index / 2];
            ui[handle].set_down(index % 2, tool == self.tool);
        }

        if let Some(menu) = ui.menu_mut(self.main) {
            if let Some(edit) = menu.items_mut()[1].submenu_mut() {
                edit.items_mut()[0].set_enabled(undo);
                edit.items_mut()[1].set_enabled(redo);
                edit.items_mut()[3].set_enabled(has_selection);
                edit.items_mut()[4].set_enabled(has_selection);
                edit.items_mut()[5].set_enabled(clipboard);
                edit.items_mut()[7].set_enabled(true);
            }
            if let Some(view) = menu.items_mut()[2].submenu_mut() {
                view.items_mut()[VIEW_GRID].set_checked(self.grid);
                view.items_mut()[VIEW_PALETTE].set_checked(self.palette_visible);
            }
        }
    }
}

/// The dashed rectangle a selection or a floating selection shows ("marching ants").
fn dashed_frame(d: &mut Drawing, rect: bevel::Rect) {
    let black = Color::rgb(0x000000);
    let white = Color::rgb(0xffffff);
    d.frame_rect(rect, black);
    let mut x = rect.x + 2;
    while x < rect.right() {
        d.fill_rect(bevel::Rect::new(x, rect.y, 1, 1), white);
        d.fill_rect(bevel::Rect::new(x, rect.bottom() - 1, 1, 1), white);
        x += 4;
    }
    let mut y = rect.y + 2;
    while y < rect.bottom() {
        d.fill_rect(bevel::Rect::new(rect.x, y, 1, 1), white);
        d.fill_rect(bevel::Rect::new(rect.right() - 1, y, 1, 1), white);
        y += 4;
    }
}

/// The palette swatch index at `position`, if any.
fn palette_index(position: bevel::Point) -> Option<usize> {
    let column = (position.x - SWATCH_X0).div_euclid(SWATCH_STEP_X);
    let row = (position.y - SWATCH_Y0).div_euclid(SWATCH_STEP_Y);
    if !(0..SWATCH_COLS).contains(&column) || !(0..2).contains(&row) {
        return None;
    }
    let in_cell = (position.x - SWATCH_X0) % SWATCH_STEP_X < SWATCH_W
        && (position.y - SWATCH_Y0) % SWATCH_STEP_Y < SWATCH_W;
    in_cell.then_some((row * SWATCH_COLS + column) as usize)
}

fn rect_between(from: (i32, i32), to: (i32, i32)) -> bevel::Rect {
    let x = from.0.min(to.0);
    let y = from.1.min(to.1);
    bevel::Rect::new(x, y, (to.0 - from.0).abs() + 1, (to.1 - from.1).abs() + 1)
}

fn commit_shape(doc: &mut Bitmap, shape: &Preview) {
    match shape.kind {
        Tool::Line => doc.line(shape.start, shape.end, shape.color),
        Tool::Rect => doc.rectangle(shape.start, shape.end, shape.color, None),
        Tool::RectFilled => doc.rectangle(shape.start, shape.end, shape.color, Some(shape.color)),
        Tool::Ellipse => doc.ellipse(shape.start, shape.end, shape.color, None),
        Tool::EllipseFilled => {
            doc.ellipse(shape.start, shape.end, shape.color, Some(shape.color));
        }
        _ => {}
    }
}

/// The image pixels a rubber-banded shape would commit, for the preview.
fn shape_pixels(width: i32, height: i32, shape: &Preview) -> Vec<(i32, i32)> {
    let mut mask = Bitmap::new(width, height, Color::new(0, 0, 0, 0));
    let ink = Color::rgb(0xffffff);
    match shape.kind {
        Tool::Line => mask.line(shape.start, shape.end, ink),
        Tool::Rect => mask.rectangle(shape.start, shape.end, ink, None),
        Tool::RectFilled => mask.rectangle(shape.start, shape.end, ink, Some(ink)),
        Tool::Ellipse => mask.ellipse(shape.start, shape.end, ink, None),
        Tool::EllipseFilled => mask.ellipse(shape.start, shape.end, ink, Some(ink)),
        _ => {}
    }
    let mut pixels = Vec::new();
    for y in 0..height {
        for x in 0..width {
            if mask.pixel(x, y).a > 0 {
                pixels.push((x, y));
            }
        }
    }
    pixels
}

fn file_name(path: &str) -> String {
    path.rsplit(['/', '\\'])
        .next()
        .filter(|name| !name.is_empty())
        .unwrap_or("untitled.bmp")
        .to_owned()
}

fn theme_named(name: &str) -> Option<ThemeChoice> {
    match name.trim().to_ascii_lowercase().as_str() {
        "classic" | "98" | "2000" => Some(ThemeChoice::Classic),
        "xp" | "luna" => Some(ThemeChoice::Xp),
        "vista" | "aero" => Some(ThemeChoice::Vista),
        _ => None,
    }
}

/// The theme named by `BEVEL_IMAGEDIT_THEME` or `--theme=<name>`.
fn initial_theme() -> ThemeChoice {
    if let Ok(name) = std::env::var("BEVEL_IMAGEDIT_THEME")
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
    bevel::run::<ImageEditor>()
}

#[cfg(target_arch = "wasm32")]
fn main() {
    use wasm_bindgen::JsCast;
    let element = web_sys::window()
        .and_then(|window| window.document())
        .and_then(|document| document.get_element_by_id("app"))
        .and_then(|element| element.dyn_into::<web_sys::HtmlElement>().ok())
        .expect("the page has a #app element");
    if let Err(error) = bevel::run_in::<ImageEditor>(element) {
        web_sys::console::error_1(&format!("{error}").into());
    }
}

#[cfg(all(test, not(target_arch = "wasm32")))]
mod tests;

#[cfg(all(test, not(target_arch = "wasm32")))]
mod site;
