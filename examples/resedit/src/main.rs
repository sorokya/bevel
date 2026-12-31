//! Bevel Resource Editor: a 2002-era resource editor.
//!
//! A menu, a standard toolbar, a Resource View tree on the left, a Controls palette below it,
//! a Properties grid on the right and a docked document area: dialogs open in a design surface
//! with a real frame, grid, handles, a live Properties grid, Format alignment, Ctrl+D tab
//! order and a Test Dialog command; string, accelerator, menu, version and icon resources
//! each get their editor. File > Save writes the model as a resource script through the
//! standard Save As dialog and the in-memory file system.

mod glyphs;
mod model;

use bevel::{
    Align, Application, Bevel, BorderStyle, Button, Canvas, CheckBox, Color, ComboBox, DesignEvent,
    DesignId, DesignItem, DesignKeyboard, DesignSurface, DockHost, DockPanel, DockSide, DockSizes,
    Edit, FileDialog, FileDialogAction, FileDialogOptions, FileDialogResult, FileFilter,
    FileSystem, FileView, Font, FormId, Grid, GridColumn, GroupBox, Handle, HandleStyle, Image,
    ImageView, Key, KeyEvent, Label, ListBox, Memo, MemoryFileSystem, Menu, MenuBarPreview,
    MenuItem, MenuPreviewEvent, MessageButtons, MessageIcon, ModalResult, MouseButton, MouseEvent,
    MouseKind, NodeId, Panel, Point, PropertyGrid, PropertyId, PropertyRow, RadioButton, Rect,
    ScrollBar, ScrollBox, Shortcut, StatusBar, StatusPanel, Theme, ToolBar, ToolButton, TreeView,
    Ui, Value as PropValue,
};
use glyphs::icon;
use model::{
    AccelRow, Control, ControlKind, Dialog, Kind, MenuNode, MenuTree, Resource, StringRow,
};

#[path = "../../shared/app_icons.rs"]
mod app_icons;

const FONT: &[u8] = include_bytes!("../../../assets/fonts/wine-ms-sans-serif.bvf");
/// Where the numbered Ctrl+D badges' item ids start.
const BADGE: u32 = 10_000;

/// The themes the editor can wear. Classic is the default, so its first frame is the Classic
/// snapshots.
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

/// The Format menu's commands.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FormatCmd {
    AlignLeft,
    AlignRight,
    AlignTop,
    AlignBottom,
    SameWidth,
    SameHeight,
    CenterInDialog,
}

impl FormatCmd {
    fn name(self) -> &'static str {
        match self {
            FormatCmd::AlignLeft => "Align Left",
            FormatCmd::AlignRight => "Align Right",
            FormatCmd::AlignTop => "Align Top",
            FormatCmd::AlignBottom => "Align Bottom",
            FormatCmd::SameWidth => "Make Same Width",
            FormatCmd::SameHeight => "Make Same Height",
            FormatCmd::CenterInDialog => "Center in Dialog",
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

#[derive(Debug, Clone)]
pub enum Msg {
    Activate(NodeId),
    TreePick(Option<NodeId>),
    Open(usize),
    Status(String),
    Exit,
    About,
    SaveOpen,
    SaveAs,
    FileDialog(FileDialogAction),
    FileResult(FileDialogResult),
    Theme(ThemeChoice),
    Design(usize, DesignEvent),
    ControlTool(ControlKind),
    Palette(MouseEvent),
    Folder(NodeId, bool),
    Format(FormatCmd),
    TabOrder,
    DialogProperty(PropertyId, PropValue),
    StringEdit(usize, usize, usize, String),
    NewString(usize),
    DeleteString(usize),
    AccelEdit(usize, usize, usize, String),
    NewAccel(usize),
    DeleteAccel(usize),
    NextKey(usize),
    KeyCaptured(usize, KeyEvent),
    VersionEdit(usize, usize, usize, String),
    NewVersion(usize),
    DeleteVersion(usize),
    Menu(usize, MenuPreviewEvent),
    IconPaint(usize, Point),
    IconPalette(usize, Point),
    TestDialog,
    TestResult,
    ShowSymbols,
    DockActive(String),
    DockClose(String),
}

/// The handles of a dialog's design surface.
#[derive(Clone, Copy)]
pub struct DialogDoc {
    pub surface: Handle<DesignSurface<Msg>>,
}

/// One resource's docked document and its editor handles.
pub struct Doc {
    pub panel: Handle<DockPanel>,
    pub kind: Kind,
    pub dialog: Option<DialogDoc>,
    pub grid: Option<Handle<Grid<Msg>>>,
    pub preview: Option<Handle<MenuBarPreview>>,
    pub memo: Option<Handle<Memo<Msg>>>,
    pub capture: Option<Handle<Canvas<Msg>>>,
    pub canvas: Option<Handle<Canvas<Msg>>>,
    pub palette: Option<Handle<Canvas<Msg>>>,
}

pub struct ResourceEditor {
    main: FormId,
    resources: Vec<Resource>,
    docs: Vec<Doc>,
    tree: Handle<TreeView<Msg>>,
    palette: Handle<Canvas<Msg>>,
    palette_hot: Option<usize>,
    palette_sel: usize,
    control_icons: Vec<Image>,
    props: Handle<PropertyGrid<Msg>>,
    toolbar: Handle<ToolBar<Msg>>,
    status: Handle<StatusBar<Msg>>,
    host: Handle<DockHost<Msg>>,
    files: MemoryFileSystem,
    file_name: String,
    file: Option<FileDialog<Msg>>,
    theme: ThemeChoice,
    message: String,
    active: Option<usize>,
    /// The selected dialog resource and control (index into the dialog's controls).
    selected: Option<(usize, usize)>,
    tool: Option<ControlKind>,
    tab_mode: bool,
    tab_next: i32,
    capturing: Option<usize>,
    test_form: Option<FormId>,
    symbols_form: Option<FormId>,
    icon_color: Color,
}

/// Menu for the shell. Theme lives in View.
fn main_menu() -> Menu<Msg> {
    Menu::new()
        .submenu(
            "&File",
            Menu::new()
                .item(
                    MenuItem::new("&New Resource")
                        .on_click(Msg::Status("Insert a resource from the Insert menu".into())),
                )
                .item(MenuItem::new("&Open...").on_click(Msg::Status("Open is not used".into())))
                .item(
                    MenuItem::new("&Save")
                        .with_shortcut(Shortcut::ctrl('s'))
                        .on_click(Msg::SaveOpen),
                )
                .item(MenuItem::new("Save &As...").on_click(Msg::SaveAs))
                .separator()
                .item(MenuItem::new("E&xit").on_click(Msg::Exit)),
        )
        .submenu(
            "&Edit",
            Menu::new()
                .item(MenuItem::new("&Undo").on_click(Msg::Status("Nothing to undo".into())))
                .item(MenuItem::new("Cu&t").on_click(Msg::Status("Cut".into())))
                .item(MenuItem::new("&Copy").on_click(Msg::Status("Copy".into())))
                .item(MenuItem::new("&Paste").on_click(Msg::Status("Paste".into())))
                .item(MenuItem::new("&Delete").on_click(Msg::Status("Delete".into()))),
        )
        .submenu(
            "&View",
            Menu::new()
                .item(
                    MenuItem::new("&Resource View")
                        .on_click(Msg::Status("Resource View is on the left".into())),
                )
                .item(
                    MenuItem::new("&Properties")
                        .on_click(Msg::Status("Properties is on the right".into())),
                )
                .item(MenuItem::new("Resource &Symbols...").on_click(Msg::ShowSymbols))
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
            "&Insert",
            Menu::new()
                .item(MenuItem::new("&Dialog").on_click(Msg::Open(1)))
                .item(MenuItem::new("&Menu").on_click(Msg::Open(4)))
                .item(MenuItem::new("&String Table").on_click(Msg::Open(5)))
                .item(MenuItem::new("&Accelerator").on_click(Msg::Open(0)))
                .item(MenuItem::new("&Icon").on_click(Msg::Open(3)))
                .item(MenuItem::new("&Version").on_click(Msg::Open(6))),
        )
        .submenu(
            "F&ormat",
            Menu::new()
                .item(MenuItem::new("Align &Left").on_click(Msg::Format(FormatCmd::AlignLeft)))
                .item(MenuItem::new("Align &Right").on_click(Msg::Format(FormatCmd::AlignRight)))
                .item(MenuItem::new("Align &Top").on_click(Msg::Format(FormatCmd::AlignTop)))
                .item(MenuItem::new("Align &Bottom").on_click(Msg::Format(FormatCmd::AlignBottom)))
                .separator()
                .item(MenuItem::new("Make Same &Width").on_click(Msg::Format(FormatCmd::SameWidth)))
                .item(
                    MenuItem::new("Make Same &Height").on_click(Msg::Format(FormatCmd::SameHeight)),
                )
                .item(
                    MenuItem::new("&Center in Dialog")
                        .on_click(Msg::Format(FormatCmd::CenterInDialog)),
                )
                .separator()
                .item(
                    MenuItem::new("&Test Dialog")
                        .with_shortcut(Shortcut::ctrl('t'))
                        .on_click(Msg::TestDialog),
                )
                .item(
                    MenuItem::new("Tab &Order")
                        .with_shortcut(Shortcut::ctrl('d'))
                        .on_click(Msg::TabOrder),
                ),
        )
        .submenu(
            "&Tools",
            Menu::new()
                .item(MenuItem::new("&Next Key Typed").on_click(Msg::NextKey(0)))
                .item(MenuItem::new("Test &Dialog").on_click(Msg::TestDialog))
                .item(MenuItem::new("Resource S&ymbols...").on_click(Msg::ShowSymbols)),
        )
        .submenu(
            "&Window",
            Menu::new()
                .item(MenuItem::new("&Resource View").on_click(Msg::Status("Resource View".into())))
                .item(MenuItem::new("&Properties").on_click(Msg::Status("Properties".into())))
                .item(MenuItem::new("&Controls").on_click(Msg::Status("Controls".into()))),
        )
        .submenu(
            "&Help",
            Menu::new().item(MenuItem::new("&About Bevel Resource Editor...").on_click(Msg::About)),
        )
}

fn toolbar() -> ToolBar<Msg> {
    let mut bar = ToolBar::new().with_images(glyphs::images()).flat(true);
    for button in [
        ToolButton::new("New").image(icon::NEW).hint("New Resource"),
        ToolButton::new("Open").image(icon::OPEN).hint("Open"),
        ToolButton::new("Save")
            .image(icon::SAVE)
            .hint("Save Resource Script (Ctrl+S)")
            .on_click(Msg::SaveOpen),
        ToolButton::separator(),
        ToolButton::new("Cut").image(icon::CUT).hint("Cut"),
        ToolButton::new("Copy").image(icon::COPY).hint("Copy"),
        ToolButton::new("Paste").image(icon::PASTE).hint("Paste"),
        ToolButton::separator(),
        ToolButton::new("Undo").image(icon::UNDO).hint("Undo"),
        ToolButton::new("Redo").image(icon::REDO).hint("Redo"),
        ToolButton::separator(),
        ToolButton::new("Align Left")
            .image(icon::ALIGN_LEFT)
            .hint("Align Left")
            .on_click(Msg::Format(FormatCmd::AlignLeft)),
        ToolButton::new("Align Right")
            .image(icon::ALIGN_RIGHT)
            .hint("Align Right")
            .on_click(Msg::Format(FormatCmd::AlignRight)),
        ToolButton::new("Align Top")
            .image(icon::ALIGN_TOP)
            .hint("Align Top")
            .on_click(Msg::Format(FormatCmd::AlignTop)),
        ToolButton::new("Align Bottom")
            .image(icon::ALIGN_BOTTOM)
            .hint("Align Bottom")
            .on_click(Msg::Format(FormatCmd::AlignBottom)),
        ToolButton::new("Same Width")
            .image(icon::SAME_WIDTH)
            .hint("Make Same Width")
            .on_click(Msg::Format(FormatCmd::SameWidth)),
        ToolButton::new("Same Height")
            .image(icon::SAME_HEIGHT)
            .hint("Make Same Height")
            .on_click(Msg::Format(FormatCmd::SameHeight)),
        ToolButton::new("Center")
            .image(icon::CENTER)
            .hint("Center in Dialog")
            .on_click(Msg::Format(FormatCmd::CenterInDialog)),
        ToolButton::separator(),
        ToolButton::new("Test")
            .image(icon::TEST)
            .hint("Test Dialog (Ctrl+T)")
            .on_click(Msg::TestDialog),
        ToolButton::new("Tab Order")
            .image(icon::TAB_ORDER)
            .hint("Tab Order (Ctrl+D)")
            .on_click(Msg::TabOrder),
    ] {
        bar = bar.button(button);
    }
    bar
}

/// Builds one resource's document and returns its editor handles.
fn build_document(
    ui: &mut Ui<Msg>,
    host: Handle<DockHost<Msg>>,
    resources: &[Resource],
    index: usize,
) -> Doc {
    let resource = &resources[index];
    let title = match resource.kind {
        Kind::StringTable => "String Table".to_owned(),
        Kind::Version => "Version".to_owned(),
        _ => resource.id.clone(),
    };
    let panel_id = format!("doc{index}");
    match &resource.value {
        model::Value::Dialog(dialog) => {
            let (panel, scroll) = ui.dock_document(
                host,
                DockPanel::new(title).id(panel_id),
                ScrollBox::new().fill_viewport(true),
            );
            let surface = ui.add(
                scroll,
                DesignSurface::new()
                    .auto_size(true)
                    .form_caption(&dialog.caption)
                    .form_size(dialog.width, dialog.height)
                    .with_grid(Some(8))
                    .snap(true)
                    .guides(false)
                    .keyboard_style(DesignKeyboard::Vcl)
                    .handle_style(HandleStyle::Solid)
                    .frame_style(BorderStyle::Dialog)
                    .caption_buttons(
                        dialog.system_menu,
                        dialog.minimize_box,
                        dialog.maximize_box,
                        dialog.context_help,
                    )
                    .on_event(move |event| Msg::Design(index, event)),
            );
            Doc {
                panel,
                kind: resource.kind,
                dialog: Some(DialogDoc { surface }),
                grid: None,
                preview: None,
                memo: None,
                capture: None,
                canvas: None,
                palette: None,
            }
        }
        model::Value::Strings(_) => {
            let body = Panel::new().bevel_outer(Bevel::None);
            let (panel, body) = ui.dock_document(host, DockPanel::new(title).id(panel_id), body);
            let bar = ui.add(
                body,
                Panel::new().align(Align::Bottom).bounds(0, 0, 100, 34),
            );
            ui.add(
                bar,
                Button::new("&New String")
                    .bounds(6, 5, 92, 23)
                    .on_click(Msg::NewString(index)),
            );
            ui.add(
                bar,
                Button::new("&Delete")
                    .bounds(104, 5, 76, 23)
                    .on_click(Msg::DeleteString(index)),
            );
            let grid = ui.add(
                body,
                Grid::new()
                    .align(Align::Client)
                    .row_select(true)
                    .hide_selection(false)
                    .column(GridColumn::new("ID").with_width(120))
                    .column(GridColumn::new("Value").with_width(60))
                    .column(GridColumn::new("Caption").with_width(280))
                    .on_edit(move |row, col, text| Msg::StringEdit(index, row, col, text)),
            );
            Doc {
                panel,
                kind: resource.kind,
                dialog: None,
                grid: Some(grid),
                preview: None,
                memo: None,
                capture: None,
                canvas: None,
                palette: None,
            }
        }
        model::Value::Accelerators(_) => {
            let body = Panel::new().bevel_outer(Bevel::None);
            let (panel, body) = ui.dock_document(host, DockPanel::new(title).id(panel_id), body);
            let bar = ui.add(body, Panel::new().align(Align::Top).bounds(0, 0, 100, 36));
            ui.add(
                bar,
                Button::new("&Next Key Typed")
                    .bounds(6, 6, 120, 23)
                    .on_click(Msg::NextKey(index)),
            );
            let capture = ui.add(
                bar,
                Canvas::new()
                    .bounds(132, 6, 190, 23)
                    .focusable(true)
                    .on_key(move |event| {
                        if event.pressed
                            && !matches!(
                                event.key,
                                Key::Shift | Key::Control | Key::Alt | Key::Super
                            )
                        {
                            Some(Msg::KeyCaptured(index, event.clone()))
                        } else {
                            None
                        }
                    }),
            );
            ui[capture].draw(|draw| {
                draw.fill_rect(Rect::new(0, 0, 190, 23), Color::rgb(0xffffff));
                draw.frame_rect(Rect::new(0, 0, 190, 23), Color::rgb(0x808080));
                draw.text(Point::new(4, 6), "Press a key...", Color::rgb(0x606060));
            });
            ui.add(
                bar,
                Button::new("&New")
                    .bounds(330, 6, 64, 23)
                    .on_click(Msg::NewAccel(index)),
            );
            ui.add(
                bar,
                Button::new("Delete")
                    .bounds(400, 6, 64, 23)
                    .on_click(Msg::DeleteAccel(index)),
            );
            let grid = ui.add(
                body,
                Grid::new()
                    .align(Align::Client)
                    .row_select(true)
                    .hide_selection(false)
                    .column(GridColumn::new("ID").with_width(92))
                    .column(GridColumn::new("Modifiers").with_width(110))
                    .column(GridColumn::new("Key").with_width(80))
                    .column(GridColumn::new("Type").with_width(90))
                    .on_edit(move |row, col, text| Msg::AccelEdit(index, row, col, text)),
            );
            Doc {
                panel,
                kind: resource.kind,
                dialog: None,
                grid: Some(grid),
                preview: None,
                memo: None,
                capture: Some(capture),
                canvas: None,
                palette: None,
            }
        }
        model::Value::Menu(tree) => {
            let body = Panel::new().bevel_outer(Bevel::None);
            let (panel, body) = ui.dock_document(host, DockPanel::new(title).id(panel_id), body);
            let preview = ui.add(
                body,
                MenuBarPreview::new()
                    .align(Align::Top)
                    .bounds(0, 0, 100, 220)
                    .type_here("Type Here")
                    .on_event(move |event| Msg::Menu(index, event)),
            );
            ui[preview].set_menu(read_menu(&tree.nodes));
            let memo = ui.add(
                body,
                Memo::new(tree.dump())
                    .align(Align::Client)
                    .read_only(true)
                    .with_scroll_bars(bevel::ScrollBars::Both),
            );
            Doc {
                panel,
                kind: resource.kind,
                dialog: None,
                grid: None,
                preview: Some(preview),
                memo: Some(memo),
                capture: None,
                canvas: None,
                palette: None,
            }
        }
        model::Value::Version(_) => {
            let body = Panel::new().bevel_outer(Bevel::None);
            let (panel, body) = ui.dock_document(host, DockPanel::new(title).id(panel_id), body);
            let bar = ui.add(
                body,
                Panel::new().align(Align::Bottom).bounds(0, 0, 100, 34),
            );
            ui.add(
                bar,
                Button::new("&New Value")
                    .bounds(6, 5, 92, 23)
                    .on_click(Msg::NewVersion(index)),
            );
            ui.add(
                bar,
                Button::new("&Delete")
                    .bounds(104, 5, 76, 23)
                    .on_click(Msg::DeleteVersion(index)),
            );
            let grid = ui.add(
                body,
                Grid::new()
                    .align(Align::Client)
                    .row_select(true)
                    .column(GridColumn::new("Key").with_width(170))
                    .column(GridColumn::new("Value").with_width(430))
                    .on_edit(move |row, col, text| Msg::VersionEdit(index, row, col, text)),
            );
            Doc {
                panel,
                kind: resource.kind,
                dialog: None,
                grid: Some(grid),
                preview: None,
                memo: None,
                capture: None,
                canvas: None,
                palette: None,
            }
        }
        model::Value::Icon(_) => {
            let body = Panel::new().bevel_outer(Bevel::None);
            let (panel, body) = ui.dock_document(host, DockPanel::new(title).id(panel_id), body);
            let canvas = ui.add(
                body,
                Canvas::new()
                    .bounds(8, 8, 256, 256)
                    .on_mouse(move |event| match event {
                        MouseEvent {
                            kind: MouseKind::Down(MouseButton::Left),
                            position,
                            ..
                        } => Some(Msg::IconPaint(index, position)),
                        _ => None,
                    }),
            );
            let palette = ui.add(
                body,
                Canvas::new()
                    .bounds(8, 272, 256, 46)
                    .on_mouse(move |event| match event {
                        MouseEvent {
                            kind: MouseKind::Down(MouseButton::Left),
                            position,
                            ..
                        } => Some(Msg::IconPalette(index, position)),
                        _ => None,
                    }),
            );
            ui.add(
                body,
                Label::new("Click a cell to paint; choose a color below.").bounds(272, 8, 260, 14),
            );
            Doc {
                panel,
                kind: resource.kind,
                dialog: None,
                grid: None,
                preview: None,
                memo: None,
                capture: None,
                canvas: Some(canvas),
                palette: Some(palette),
            }
        }
    }
}

fn palette_caption(index: usize) -> &'static str {
    match index {
        0 => "Pointer",
        1 => "Button",
        2 => "Edit",
        3 => "Static",
        4 => "Group",
        5 => "Check",
        6 => "Radio",
        7 => "Combo",
        8 => "List",
        9 => "Scroll",
        _ => "Picture",
    }
}

fn palette_index(point: Point) -> Option<usize> {
    if point.y < 4 {
        return None;
    }
    let index = ((point.y - 4) / 20) as usize;
    (index < ControlKind::PALETTE.len() + 1).then_some(index)
}

fn resource_icon(kind: Kind) -> usize {
    match kind {
        Kind::Accelerator => glyphs::tree_icon::ACCELERATOR,
        Kind::Dialog => glyphs::tree_icon::DIALOG,
        Kind::Icon => glyphs::tree_icon::ICON,
        Kind::Menu => glyphs::tree_icon::MENU,
        Kind::StringTable => glyphs::tree_icon::STRINGS,
        Kind::Version => glyphs::tree_icon::VERSION,
    }
}

fn read_menu(nodes: &[MenuNode]) -> Menu<Msg> {
    let mut menu = Menu::new();
    for node in nodes {
        if node.children.is_empty() {
            menu = menu.item(
                MenuItem::new(node.caption.clone())
                    .on_click(Msg::Status(format!("Menu item {}", node.caption))),
            );
        } else {
            menu = menu.submenu(node.caption.clone(), read_menu(&node.children));
        }
    }
    menu
}

fn picture_image() -> Image {
    let mut rgba = vec![0u8; 32 * 32 * 4];
    for y in 0..32 {
        for x in 0..32 {
            let border = x < 2 || y < 2 || x > 29 || y > 29;
            let [r, g, b] = if border {
                [0x20, 0x20, 0x80]
            } else {
                [0xc0, 0xd8, 0xff]
            };
            let i = (y * 32 + x) * 4;
            rgba[i..i + 4].copy_from_slice(&[r, g, b, 0xff]);
        }
    }
    Image::from_rgba(32, 32, rgba).expect("a 32×32 picture")
}

/// Pushes a designed control's live widget into the surface's item list.
fn push_control(items: &mut Vec<DesignItem<Msg>>, id: u32, control: &Control, rect: Rect) {
    let enabled = !control.disabled;
    let visible = control.visible;
    match control.kind {
        ControlKind::Button => items.push(DesignItem::control(
            id,
            rect,
            Button::new(control.caption.clone())
                .enabled(enabled)
                .visible(visible),
        )),
        ControlKind::Edit => items.push(DesignItem::control(
            id,
            rect,
            Edit::new(&control.caption)
                .enabled(enabled)
                .visible(visible),
        )),
        ControlKind::Static => items.push(DesignItem::control(
            id,
            rect,
            Label::new(control.caption.clone())
                .auto_size(false)
                .word_wrap(true)
                .enabled(enabled)
                .visible(visible),
        )),
        ControlKind::Group => items.push(DesignItem::control(
            id,
            rect,
            GroupBox::new(control.caption.clone())
                .enabled(enabled)
                .visible(visible),
        )),
        ControlKind::Check => items.push(DesignItem::control(
            id,
            rect,
            CheckBox::new(control.caption.clone())
                .enabled(enabled)
                .visible(visible),
        )),
        ControlKind::Radio => items.push(DesignItem::control(
            id,
            rect,
            RadioButton::new(control.caption.clone())
                .enabled(enabled)
                .visible(visible),
        )),
        ControlKind::Combo => items.push(DesignItem::control(
            id,
            rect,
            ComboBox::new().enabled(enabled).visible(visible),
        )),
        ControlKind::List => items.push(DesignItem::control(
            id,
            rect,
            ListBox::new().enabled(enabled).visible(visible),
        )),
        ControlKind::Scroll => items.push(DesignItem::control(
            id,
            rect,
            ScrollBar::vertical().enabled(enabled).visible(visible),
        )),
        ControlKind::Picture => items.push(DesignItem::control(
            id,
            rect,
            ImageView::new(picture_image())
                .enabled(enabled)
                .visible(visible),
        )),
    }
}

fn design_items(dialog: &Dialog, tab_mode: bool, origin: Point) -> Vec<DesignItem<Msg>> {
    let mut items = Vec::new();
    for (index, control) in dialog.controls.iter().enumerate() {
        let mut rect = control.rect;
        rect.x += origin.x;
        rect.y += origin.y;
        push_control(&mut items, index as u32 + 1, control, rect);
        if tab_mode {
            let x = rect.x;
            let y = rect.y - 13;
            items.push(
                DesignItem::control(
                    BADGE + index as u32,
                    Rect::new(x, y, 16, 13),
                    Button::new(control.order.to_string()).enabled(false),
                )
                .locked(true),
            );
        }
    }
    items
}

fn property_text(value: PropValue) -> Option<String> {
    match value {
        PropValue::Text(text) => Some(text),
        PropValue::Integer(number) => Some(number.to_string()),
        PropValue::Bool(checked) => Some(if checked { "True" } else { "False" }.to_owned()),
        _ => None,
    }
}

impl ResourceEditor {
    fn sync(&mut self, ui: &mut Ui<Msg>) {
        ui[self.status].set_text(0, self.message.clone());
        let dock_active = ui[self.host].active_document_id().map(str::to_owned);
        let active = dock_active
            .as_deref()
            .and_then(|id| id.strip_prefix("doc"))
            .and_then(|index| index.parse::<usize>().ok())
            .and_then(|index| self.resources.get(index))
            .map(|resource| resource.id.clone())
            .or_else(|| {
                self.active
                    .and_then(|index| self.resources.get(index))
                    .map(|resource| resource.id.clone())
            })
            .unwrap_or_else(|| "No document".to_owned());
        ui[self.status].set_text(1, active);
        ui[self.status].set_text(2, self.theme.name().to_owned());
        ui.set_caption(self.main, "Bevel Resource Editor - Project1.rc");
    }

    fn open(&mut self, ui: &mut Ui<Msg>, index: usize) {
        let doc = &self.docs[index];
        ui.show_panel(doc.panel);
        ui.activate_panel(doc.panel);
        self.active = Some(index);
        if doc.dialog.is_some() {
            self.selected = None;
        }
        self.refresh_properties(ui, index);
        self.message = format!("Opened {}", self.resources[index].id);
        self.sync(ui);
    }

    fn dialog(&self, index: usize) -> Option<&Dialog> {
        match &self.resources.get(index)?.value {
            model::Value::Dialog(dialog) => Some(dialog),
            _ => None,
        }
    }

    fn surface(&self, index: usize) -> Option<Handle<DesignSurface<Msg>>> {
        self.docs.get(index)?.dialog.map(|doc| doc.surface)
    }

    fn rebuild_dialog(&mut self, ui: &mut Ui<Msg>, index: usize, selection: Vec<DesignId>) {
        let tab_mode = self.tab_mode;
        let Some(dialog) = self.dialog(index) else {
            return;
        };
        if let Some(surface) = self.surface(index) {
            let origin = ui[surface].form_client_origin();
            let items = design_items(dialog, tab_mode, origin);
            ui[surface].set_items(items);
            ui[surface].set_selection(selection);
        }
    }

    fn refresh_properties(&mut self, ui: &mut Ui<Msg>, index: usize) {
        let Some(resource) = self.resources.get(index) else {
            return;
        };
        let Some(dialog) = self.dialog(index).cloned() else {
            ui[self.props].set_rows([
                PropertyRow::read_only("Resource", resource.id.clone()),
                PropertyRow::read_only("Type", resource.kind.name()),
            ]);
            return;
        };
        let control = self
            .selected
            .filter(|(selected, _)| *selected == index)
            .and_then(|(_, control)| dialog.controls.get(control).cloned());
        let mut rows = Vec::new();
        if let Some(control) = control {
            rows.push(PropertyRow::text("ID", control.id).id(1));
            rows.push(PropertyRow::text("Caption", control.caption).id(2));
            rows.push(PropertyRow::read_only("Type", control.kind.name()));
            rows.push(PropertyRow::bool("Visible", control.visible).id(3));
            rows.push(PropertyRow::bool("Disabled", control.disabled).id(4));
            rows.push(PropertyRow::bool("Tabstop", control.tabstop).id(5));
            rows.push(PropertyRow::bool("Group", control.group).id(6));
            rows.push(PropertyRow::read_only(
                "Tab Order",
                control.order.to_string(),
            ));
        } else {
            rows.push(PropertyRow::read_only("Dialog", dialog.id));
            rows.push(PropertyRow::text("Caption", dialog.caption).id(10));
            rows.push(PropertyRow::read_only("Width", dialog.width.to_string()));
            rows.push(PropertyRow::read_only("Height", dialog.height.to_string()));
            rows.push(PropertyRow::read_only(
                "Controls",
                dialog.controls.len().to_string(),
            ));
            rows.push(PropertyRow::bool("System menu", dialog.system_menu).id(11));
            rows.push(PropertyRow::bool("Minimize box", dialog.minimize_box).id(12));
            rows.push(PropertyRow::bool("Maximize box", dialog.maximize_box).id(13));
            rows.push(PropertyRow::bool("Context help", dialog.context_help).id(14));
        }
        ui[self.props].set_rows(rows);
    }

    fn design_event(&mut self, ui: &mut Ui<Msg>, index: usize, event: DesignEvent) {
        match event {
            DesignEvent::Select(ids) => {
                if self.tab_mode
                    && let Some(id) = ids.last().copied()
                {
                    let control = if id.get() >= BADGE {
                        (id.get() - BADGE) as usize
                    } else {
                        (id.get() as usize).saturating_sub(1)
                    };
                    if let Some(dialog) = self.dialog(index).cloned()
                        && control < dialog.controls.len()
                    {
                        let order = self.tab_next;
                        self.tab_next += 1;
                        if let model::Value::Dialog(dialog) = &mut self.resources[index].value {
                            dialog.controls[control].order = order;
                        }
                        self.selected = Some((index, control));
                        self.message = format!("Tab order: control {}", order);
                        self.rebuild_dialog(ui, index, vec![(control as u32 + 1).into()]);
                        self.refresh_properties(ui, index);
                        self.sync(ui);
                        return;
                    }
                }
                let ids: Vec<DesignId> = ids.into_iter().filter(|id| id.get() < BADGE).collect();
                self.selected = ids
                    .last()
                    .map(|id| (index, (id.get() as usize).saturating_sub(1)));
                if let Some(surface) = self.surface(index) {
                    ui[surface].set_selection(ids);
                }
                self.refresh_properties(ui, index);
            }
            DesignEvent::Move(changes) | DesignEvent::Resize(changes) => {
                if let model::Value::Dialog(dialog) = &mut self.resources[index].value {
                    for change in &changes {
                        let control = (change.id.get() as usize).saturating_sub(1);
                        if let Some(control) = dialog.controls.get_mut(control) {
                            control.rect = change.after;
                        }
                    }
                }
                let selection: Vec<DesignId> = changes.iter().map(|change| change.id).collect();
                self.rebuild_dialog(ui, index, selection);
                self.refresh_properties(ui, index);
                self.message = "Control moved".to_owned();
                self.sync(ui);
            }
            DesignEvent::Delete(ids) => {
                let mut indices: Vec<usize> = ids
                    .iter()
                    .filter(|id| id.get() < BADGE)
                    .map(|id| (id.get() as usize).saturating_sub(1))
                    .collect();
                indices.sort_unstable();
                indices.dedup();
                if let model::Value::Dialog(dialog) = &mut self.resources[index].value {
                    for index in indices.into_iter().rev() {
                        if index < dialog.controls.len() {
                            dialog.controls.remove(index);
                        }
                    }
                }
                self.selected = None;
                self.rebuild_dialog(ui, index, Vec::new());
                self.refresh_properties(ui, index);
                self.message = "Control deleted".to_owned();
                self.sync(ui);
            }
            DesignEvent::Create(create) => {
                let Some(kind) = self.tool else {
                    return;
                };
                let (width, height) = kind.creation_size();
                let rect = if create.clicked {
                    Rect::new(create.rect.x, create.rect.y, width, height)
                } else {
                    create.rect
                };
                if let model::Value::Dialog(dialog) = &mut self.resources[index].value {
                    let count = dialog.controls.iter().filter(|c| c.kind == kind).count() + 1;
                    let name = kind.name().to_ascii_uppercase().replace(' ', "_");
                    let id = format!("IDC_{name}_{count}");
                    let order = dialog
                        .controls
                        .iter()
                        .map(|control| control.order)
                        .max()
                        .unwrap_or(-1)
                        + 1;
                    let added = id.clone();
                    dialog.controls.push(Control {
                        id,
                        kind,
                        rect,
                        caption: match kind {
                            ControlKind::Button => "Button",
                            ControlKind::Edit => "Edit1",
                            ControlKind::Static => "Static",
                            ControlKind::Group => "Group",
                            ControlKind::Check => "Check Box",
                            ControlKind::Radio => "Radio Button",
                            _ => "",
                        }
                        .to_owned(),
                        visible: true,
                        disabled: false,
                        tabstop: true,
                        group: false,
                        order,
                    });
                    let control = dialog.controls.len() - 1;
                    self.selected = Some((index, control));
                    self.tool = None;
                    self.message = format!("Added {added}");
                    self.rebuild_dialog(ui, index, vec![(control as u32 + 1).into()]);
                    self.refresh_properties(ui, index);
                    if let Some(surface) = self.surface(index) {
                        ui[surface].set_creating(false);
                    }
                    self.palette_sel = 0;
                    self.draw_palette(ui);
                    self.sync(ui);
                }
            }
            DesignEvent::Activate(_) => {}
            // Tab Order is a VS.NET workbench feature; the C++Builder-style tools leave it
            // off.
            DesignEvent::TabOrder(_) | DesignEvent::TabOrderDone => {}
            DesignEvent::Zoom(_) | DesignEvent::ContextMenu(..) => {}
            _ => {}
        }
    }

    fn format_selection(&mut self, ui: &mut Ui<Msg>, command: FormatCmd) {
        let Some(index) = self.active.filter(|index| self.surface(*index).is_some()) else {
            self.message = "Select a dialog first".to_owned();
            self.sync(ui);
            return;
        };
        let Some(surface) = self.surface(index) else {
            return;
        };
        let selected: Vec<usize> = ui[surface]
            .selection()
            .iter()
            .filter(|id| id.get() < BADGE)
            .map(|id| (id.get() as usize).saturating_sub(1))
            .collect();
        if selected.is_empty() {
            self.message = "Select one or more controls".to_owned();
            self.sync(ui);
            return;
        }
        let Some(dialog) = self.dialog(index).cloned() else {
            return;
        };
        let primary = *selected.last().expect("a selection");
        let Some(anchor) = dialog.controls.get(primary) else {
            return;
        };
        let (ax, ay, aw, ah) = (
            anchor.rect.x,
            anchor.rect.y,
            anchor.rect.width,
            anchor.rect.height,
        );
        if let model::Value::Dialog(dialog) = &mut self.resources[index].value {
            for control_index in &selected {
                let Some(control) = dialog.controls.get_mut(*control_index) else {
                    continue;
                };
                match command {
                    FormatCmd::AlignLeft => control.rect.x = ax,
                    FormatCmd::AlignRight => control.rect.x = ax + aw - control.rect.width,
                    FormatCmd::AlignTop => control.rect.y = ay,
                    FormatCmd::AlignBottom => control.rect.y = ay + ah - control.rect.height,
                    FormatCmd::SameWidth => control.rect.width = aw,
                    FormatCmd::SameHeight => control.rect.height = ah,
                    FormatCmd::CenterInDialog => {
                        control.rect.x = (dialog.width - control.rect.width) / 2;
                        control.rect.y = (dialog.height - control.rect.height) / 2;
                    }
                }
            }
        }
        let selection: Vec<DesignId> = selected
            .iter()
            .map(|index| (*index as u32 + 1).into())
            .collect();
        self.rebuild_dialog(ui, index, selection);
        self.refresh_properties(ui, index);
        self.message = format!("Format: {}", command.name());
        self.sync(ui);
    }

    fn toggle_tab_order(&mut self, ui: &mut Ui<Msg>) {
        self.tab_mode = !self.tab_mode;
        self.tab_next = 1;
        let surfaces: Vec<(usize, Handle<DesignSurface<Msg>>)> = (0..self.docs.len())
            .filter_map(|index| self.surface(index).map(|surface| (index, surface)))
            .collect();
        for (index, surface) in surfaces {
            let selection = ui[surface].selection().to_vec();
            let Some(dialog) = self.dialog(index).cloned() else {
                continue;
            };
            let origin = ui[surface].form_client_origin();
            ui[surface].set_items(design_items(&dialog, self.tab_mode, origin));
            ui[surface].set_selection(selection);
        }
        self.message = if self.tab_mode {
            "Tab order: click the controls in order".to_owned()
        } else {
            "Tab order mode ended".to_owned()
        };
        self.sync(ui);
    }

    fn test_dialog(&mut self, ui: &mut Ui<Msg>) {
        let Some(index) = self.active.filter(|index| self.dialog(*index).is_some()) else {
            self.message = "Select a dialog first".to_owned();
            self.sync(ui);
            return;
        };
        if self.test_form.is_some() {
            return;
        }
        let Some(dialog) = self.dialog(index).cloned() else {
            return;
        };
        let width = dialog.width + 12;
        let height = dialog.height + 32;
        let mut form = ui
            .form()
            .caption(&dialog.caption)
            .size(width, height)
            .border(BorderStyle::Dialog)
            .caption_buttons(
                dialog.system_menu,
                dialog.minimize_box,
                dialog.maximize_box,
                dialog.context_help,
            )
            .modal(self.main)
            .on_result(|_| Msg::TestResult);
        let id = form.id();
        for control in &dialog.controls {
            if !control.visible {
                continue;
            }
            let rect = control.rect;
            let caption = control.caption.clone();
            let enabled = !control.disabled;
            match control.kind {
                ControlKind::Button => {
                    let button = Button::new(caption.clone())
                        .bounds(rect.x, rect.y, rect.width, rect.height)
                        .enabled(enabled)
                        .modal_result(if control.id.eq_ignore_ascii_case("IDCANCEL") {
                            ModalResult::Cancel
                        } else {
                            ModalResult::Ok
                        });
                    form.add(button);
                }
                ControlKind::Edit => {
                    form.add(
                        Edit::new(&caption)
                            .bounds(rect.x, rect.y, rect.width, rect.height)
                            .enabled(enabled),
                    );
                }
                ControlKind::Static => {
                    form.add(
                        Label::new(caption.clone())
                            .bounds(rect.x, rect.y, rect.width, rect.height)
                            .enabled(enabled),
                    );
                }
                ControlKind::Group => {
                    form.add(
                        GroupBox::new(caption.clone())
                            .bounds(rect.x, rect.y, rect.width, rect.height)
                            .enabled(enabled),
                    );
                }
                ControlKind::Check => {
                    form.add(
                        CheckBox::new(caption.clone())
                            .bounds(rect.x, rect.y, rect.width, rect.height)
                            .enabled(enabled),
                    );
                }
                ControlKind::Radio => {
                    form.add(
                        RadioButton::new(caption.clone())
                            .bounds(rect.x, rect.y, rect.width, rect.height)
                            .enabled(enabled),
                    );
                }
                ControlKind::Combo => {
                    form.add(
                        ComboBox::new()
                            .bounds(rect.x, rect.y, rect.width, rect.height)
                            .enabled(enabled),
                    );
                }
                ControlKind::List => {
                    form.add(
                        ListBox::new()
                            .bounds(rect.x, rect.y, rect.width, rect.height)
                            .enabled(enabled),
                    );
                }
                ControlKind::Scroll => {
                    form.add(
                        ScrollBar::vertical()
                            .bounds(rect.x, rect.y, rect.width, rect.height)
                            .enabled(enabled),
                    );
                }
                ControlKind::Picture => {
                    form.add(
                        ImageView::new(picture_image())
                            .bounds(rect.x, rect.y, rect.width, rect.height)
                            .enabled(enabled),
                    );
                }
            }
        }
        self.test_form = Some(id);
        self.message = "Test dialog running".to_owned();
        self.sync(ui);
    }

    fn show_symbols(&mut self, ui: &mut Ui<Msg>) {
        if self.symbols_form.is_some() {
            return;
        }
        let rows = model::symbols(&self.resources);
        let mut form = ui
            .form()
            .caption("Resource Symbols")
            .size(400, 340)
            .border(BorderStyle::Dialog)
            .modal(self.main)
            .on_result(|_| Msg::Status("Resource symbols closed".into()));
        let id = form.id();
        let bar = form.add(Panel::new().align(Align::Bottom).bounds(0, 0, 100, 38));
        form.add_to(
            bar,
            Button::new("OK")
                .bounds(246, 8, 72, 23)
                .modal_result(ModalResult::Ok),
        );
        form.add_to(
            bar,
            Button::new("Cancel")
                .bounds(324, 8, 72, 23)
                .modal_result(ModalResult::Cancel),
        );
        let grid = form.add(
            Grid::new()
                .align(Align::Client)
                .row_select(true)
                .hide_selection(false)
                .column(GridColumn::new("Name").with_width(220))
                .column(GridColumn::new("Value").with_width(120)),
        );
        ui[grid].set_cells(
            rows.into_iter()
                .map(|(name, value)| vec![name, (value as i32).to_string()]),
        );
        self.symbols_form = Some(id);
        self.message = "Resource symbols".to_owned();
        self.sync(ui);
    }

    fn refresh_strings(&mut self, ui: &mut Ui<Msg>, index: usize) {
        let Some(doc) = self.docs.get(index) else {
            return;
        };
        let Some(grid) = doc.grid else {
            return;
        };
        if let model::Value::Strings(rows) = &self.resources[index].value {
            ui[grid].set_cells(rows.iter().map(|row| {
                vec![
                    row.symbol.clone(),
                    row.value.to_string(),
                    row.caption.clone(),
                ]
            }));
        }
    }

    fn refresh_accels(&mut self, ui: &mut Ui<Msg>, index: usize) {
        let Some(doc) = self.docs.get(index) else {
            return;
        };
        let Some(grid) = doc.grid else {
            return;
        };
        if let model::Value::Accelerators(rows) = &self.resources[index].value {
            ui[grid].set_cells(rows.iter().map(|row| {
                vec![
                    row.id.to_string(),
                    row.modifiers.clone(),
                    row.key.clone(),
                    row.kind.clone(),
                ]
            }));
        }
    }

    fn refresh_version(&mut self, ui: &mut Ui<Msg>, index: usize) {
        let Some(doc) = self.docs.get(index) else {
            return;
        };
        let Some(grid) = doc.grid else {
            return;
        };
        if let model::Value::Version(rows) = &self.resources[index].value {
            ui[grid].set_cells(
                rows.iter()
                    .map(|(key, value)| vec![key.clone(), value.clone()]),
            );
        }
    }

    fn refresh_menu(&mut self, ui: &mut Ui<Msg>, index: usize) {
        let Some(doc) = self.docs.get(index) else {
            return;
        };
        let Some(preview) = doc.preview else {
            return;
        };
        if let model::Value::Menu(tree) = &self.resources[index].value {
            ui[preview].set_menu(read_menu(&tree.nodes));
            if let Some(memo) = doc.memo {
                ui[memo].set_text(tree.dump());
            }
        }
    }

    fn draw_icon(&mut self, ui: &mut Ui<Msg>, index: usize) {
        let Some(doc) = self.docs.get(index) else {
            return;
        };
        let Some(canvas) = doc.canvas else {
            return;
        };
        let Some(model::Value::Icon(icon)) = self.resources.get(index).map(|r| &r.value) else {
            return;
        };
        let icon = icon.clone();
        let color = self.icon_color;
        ui[canvas].draw(move |draw| {
            draw.fill_rect(Rect::new(0, 0, 256, 256), Color::rgb(0xffffff));
            for y in 0..32 {
                for x in 0..32 {
                    let pixel = icon.pixel(x, y);
                    if pixel.a > 0 {
                        draw.fill_rect(
                            Rect::new(x * 8, y * 8, 8, 8),
                            Color::new(pixel.r, pixel.g, pixel.b, 0xff),
                        );
                    }
                }
            }
            for step in 0..=32 {
                let at = step * 8;
                draw.line(Point::new(at, 0), Point::new(at, 255), Color::rgb(0xa0a0a0));
                draw.line(Point::new(0, at), Point::new(255, at), Color::rgb(0xa0a0a0));
            }
        });
        if let Some(palette) = doc.palette {
            ui[palette].draw(move |draw| {
                draw.fill_rect(Rect::new(0, 0, 256, 46), Color::rgb(0xf0f0f0));
                for (slot, swatch) in model::PALETTE.iter().enumerate() {
                    let x = 2 + (slot % 8) as i32 * 32;
                    let y = 2 + (slot / 8) as i32 * 22;
                    draw.fill_rect(Rect::new(x, y, 30, 20), *swatch);
                    draw.frame_rect(
                        Rect::new(x, y, 30, 20),
                        if *swatch == color {
                            Color::rgb(0x000000)
                        } else {
                            Color::rgb(0x808080)
                        },
                    );
                }
            });
        }
    }

    fn draw_palette(&mut self, ui: &mut Ui<Msg>) {
        let scheme = ui.scheme().clone();
        let icons = self.control_icons.clone();
        let selected = self.palette_sel;
        let hot = self.palette_hot;
        ui[self.palette].draw(move |draw| {
            draw.fill_rect(Rect::new(0, 0, 260, 300), scheme.button_face);
            for (slot, icon) in icons.iter().enumerate() {
                let row = Rect::new(2, 4 + slot as i32 * 20, 190, 20);
                if slot == selected {
                    draw.fill_rect(row, scheme.button_highlight);
                    draw.line(
                        Point::new(row.x, row.y),
                        Point::new(row.right() - 1, row.y),
                        scheme.button_shadow,
                    );
                    draw.line(
                        Point::new(row.x, row.y),
                        Point::new(row.x, row.bottom() - 1),
                        scheme.button_shadow,
                    );
                    draw.line(
                        Point::new(row.x, row.bottom() - 1),
                        Point::new(row.right() - 1, row.bottom() - 1),
                        scheme.button_light,
                    );
                    draw.line(
                        Point::new(row.right() - 1, row.y),
                        Point::new(row.right() - 1, row.bottom() - 1),
                        scheme.button_light,
                    );
                } else if hot == Some(slot) {
                    draw.fill_rect(row, scheme.button_highlight);
                    draw.frame_rect(row, scheme.button_light);
                }
                draw.image(Point::new(6, row.y + 2), icon);
                draw.text(
                    Point::new(27, row.y + 4),
                    palette_caption(slot),
                    scheme.button_text,
                );
            }
        });
    }

    /// Arms a palette tool (`None` is Pointer) and draws its pushed state.
    fn arm_tool(&mut self, ui: &mut Ui<Msg>, kind: Option<ControlKind>, slot: usize) {
        self.palette_sel = slot;
        match kind {
            Some(kind) => {
                let Some(index) = self.active.filter(|index| self.surface(*index).is_some()) else {
                    self.message = "Open a dialog first".to_owned();
                    self.draw_palette(ui);
                    self.sync(ui);
                    return;
                };
                self.tool = Some(kind);
                let (width, height) = kind.creation_size();
                if let Some(surface) = self.surface(index) {
                    ui[surface].set_creation_size(width, height);
                    ui[surface].set_creating(true);
                }
                self.message = format!("Click or drag to place a {}", kind.name());
            }
            None => {
                self.tool = None;
                if let Some(index) = self.active
                    && let Some(surface) = self.surface(index)
                {
                    ui[surface].set_creating(false);
                }
                self.message = "Pointer".to_owned();
            }
        }
        self.draw_palette(ui);
        self.sync(ui);
    }

    fn palette_event(&mut self, ui: &mut Ui<Msg>, event: MouseEvent) {
        let index = palette_index(event.position);
        match event.kind {
            MouseKind::Move | MouseKind::Enter => {
                if self.palette_hot != index {
                    self.palette_hot = index;
                    self.draw_palette(ui);
                }
            }
            MouseKind::Leave => {
                if self.palette_hot.is_some() {
                    self.palette_hot = None;
                    self.draw_palette(ui);
                }
            }
            MouseKind::Down(MouseButton::Left) => {
                if let Some(index) = index {
                    if index == 0 {
                        self.arm_tool(ui, None, 0);
                    } else if let Some(kind) = ControlKind::PALETTE.get(index - 1).copied() {
                        self.arm_tool(ui, Some(kind), index);
                    }
                }
            }
            _ => {}
        }
    }

    fn apply_theme(&mut self, ui: &mut Ui<Msg>, choice: ThemeChoice) {
        self.theme = choice;
        ui.set_theme(choice.build());
        check_theme(ui.menu_mut(self.main), choice);
        self.message = format!("Theme: {}, scheme: {}", choice.name(), ui.scheme().name);
        log::info!(target: "resedit", "{}", self.message);
        self.draw_palette(ui);
        self.sync(ui);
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
                FileFilter::new("Resource Scripts (*.rc)", ["*.rc"]),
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
                self.message = format!("Opened {path}");
            }
            FileDialogResult::Save { path, .. } => {
                let text = model::rc_text(&self.resources);
                match self.files.write(&path, &text) {
                    Ok(()) => {
                        self.file_name = file_name(&path);
                        self.message = format!(
                            "Saved {path} ({} bytes, {} lines)",
                            text.len(),
                            text.lines().count()
                        );
                    }
                    Err(error) => self.message = format!("Cannot save {path}: {error}"),
                }
            }
            FileDialogResult::Canceled => self.message = "File dialog canceled".to_owned(),
            FileDialogResult::Failed { message } => self.message = message,
            _ => {}
        }
        self.sync(ui);
    }
}

fn check_theme(menu: Option<&mut Menu<Msg>>, choice: ThemeChoice) {
    let Some(menu) = menu else {
        return;
    };
    for item in menu.items_mut() {
        if let Some(submenu) = item.submenu_mut() {
            let items = submenu.items_mut();
            if items.iter().any(|item| item.caption().contains("Classic")) {
                for (index, item) in items.iter_mut().enumerate() {
                    item.set_checked(index == choice as usize);
                }
                return;
            }
            check_theme(Some(submenu), choice);
        }
    }
}

fn file_name(path: &str) -> String {
    path.rsplit('/').next().unwrap_or(path).to_owned()
}

impl Application for ResourceEditor {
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
        let resources = model::demo();
        let mut files = MemoryFileSystem::demo();
        files.add_file(
            "/Documents",
            "Project1.rc",
            2_400,
            "12/14/2026 9:00 AM",
            &model::rc_text(&resources),
        );

        let mut form = ui
            .form()
            .caption("Bevel Resource Editor - Project1.rc")
            .icon(app_icons::resedit())
            .size(900, 620)
            .menu(main_menu())
            .on_close(Msg::Exit);
        let main = form.id();
        let toolbar = form.add(toolbar());
        let status = form.add(
            StatusBar::new()
                .panel(StatusPanel::new("Ready").spring())
                .panel(StatusPanel::new("No document").width(210))
                .panel(StatusPanel::new("Classic").width(90)),
        );
        let host = form.add(
            DockHost::new()
                .sizes(DockSizes {
                    left: 196,
                    right: 216,
                    top: 160,
                    bottom: 140,
                })
                .active_files_menu(false)
                .on_activate(|id| Msg::DockActive(id.to_owned()))
                .on_close(|id| Msg::DockClose(id.to_owned())),
        );

        let (_resource_panel, tree_body) = form.ui().dock_tool(
            host,
            DockPanel::new("Resource View").id("resources"),
            DockSide::Left,
            Panel::new().bevel_outer(Bevel::None),
        );
        let tree = form.add_to(
            tree_body,
            TreeView::new()
                .align(Align::Client)
                .with_images(glyphs::tree_images())
                .show_lines(false)
                .show_buttons(true)
                .on_activate(Msg::Activate)
                .on_change(Msg::TreePick)
                .on_expand(|node| Msg::Folder(node, true))
                .on_collapse(|node| Msg::Folder(node, false)),
        );
        let (controls_panel, controls_body) = form.ui().dock_tool(
            host,
            DockPanel::new("Controls").id("controls"),
            DockSide::Left,
            Panel::new().bevel_outer(Bevel::None),
        );
        form.ui().dock_new_group(controls_panel, DockSide::Left);
        let palette = form.add_to(
            controls_body,
            Canvas::new()
                .align(Align::Client)
                .on_mouse(|event| Some(Msg::Palette(event))),
        );

        let (_properties_panel, properties_body) = form.ui().dock_tool(
            host,
            DockPanel::new("Properties").id("properties"),
            DockSide::Right,
            Panel::new().bevel_outer(Bevel::None),
        );
        let props = form.add_to(
            properties_body,
            PropertyGrid::new()
                .align(Align::Client)
                .on_change(Msg::DialogProperty),
        );

        let mut docs = Vec::new();
        for index in 0..resources.len() {
            docs.push(build_document(form.ui(), host, &resources, index));
        }
        ui[tree].add_root(
            bevel::TreeNode::new("Project1.rc")
                .key("root")
                .image(glyphs::tree_icon::RC_FILE)
                .has_children(true),
        );
        let root = ui[tree].roots()[0];
        for kind in Kind::ALL {
            let folder = ui[tree].add_child(
                root,
                bevel::TreeNode::new(kind.name())
                    .key(format!("folder:{}", kind.name()))
                    .image(glyphs::tree_icon::FOLDER_OPEN)
                    .has_children(true),
            );
            if let Some(folder) = folder {
                for (index, resource) in resources.iter().enumerate() {
                    if resource.kind == kind {
                        ui[tree].add_child(
                            folder,
                            bevel::TreeNode::new(resource.id.clone())
                                .key(format!("res:{index}"))
                                .image(resource_icon(kind))
                                .has_children(false),
                        );
                    }
                }
            }
        }
        ui[tree].expand(root);
        for child in ui[tree].children(root).unwrap_or_default().to_vec() {
            ui[tree].expand(child);
        }

        let mut app = ResourceEditor {
            main,
            resources,
            docs,
            tree,
            palette,
            palette_hot: None,
            palette_sel: 0,
            control_icons: glyphs::control_images(),
            props,
            toolbar,
            status,
            host,
            files,
            file_name: "Project1.rc".to_owned(),
            file: None,
            theme,
            message: if missing_fonts.is_empty() {
                "Ready".to_owned()
            } else {
                format!("Fonts missing: {}", missing_fonts.join(", "))
            },
            active: None,
            selected: None,
            tool: None,
            tab_mode: false,
            tab_next: 1,
            capturing: None,
            test_form: None,
            symbols_form: None,
            icon_color: Color::rgb(0x000000),
        };
        // Every editor exists so double-clicking a resource only has to show its document.
        for (index, doc) in app.docs.iter().enumerate() {
            if index != 1 {
                ui.close_panel(doc.panel);
            }
        }
        for index in 0..app.docs.len() {
            if app.docs[index].dialog.is_some() {
                app.rebuild_dialog(ui, index, Vec::new());
            }
        }
        app.open(ui, 1);
        for index in 0..app.docs.len() {
            if let Some(grid) = app.docs[index].grid {
                match &app.resources[index].value {
                    model::Value::Strings(rows) => {
                        ui[grid].set_cells(rows.iter().map(|row| {
                            vec![
                                row.symbol.clone(),
                                row.value.to_string(),
                                row.caption.clone(),
                            ]
                        }));
                    }
                    model::Value::Accelerators(rows) => {
                        ui[grid].set_cells(rows.iter().map(|row| {
                            vec![
                                row.id.to_string(),
                                row.modifiers.clone(),
                                row.key.clone(),
                                row.kind.clone(),
                            ]
                        }));
                    }
                    model::Value::Version(rows) => {
                        ui[grid].set_cells(
                            rows.iter()
                                .map(|(key, value)| vec![key.clone(), value.clone()]),
                        );
                    }
                    _ => {}
                }
            }
            app.draw_icon(ui, index);
        }
        ui[app.toolbar].set_button_enabled(2, true);
        app.draw_palette(ui);
        if theme != ThemeChoice::Classic {
            app.apply_theme(ui, theme);
        }
        ui.focus(app.tree);
        app
    }

    fn update(&mut self, message: Msg, ui: &mut Ui<Msg>) {
        log::info!("{message:?}");
        match message {
            Msg::Activate(node) => {
                if let Some(key) = ui[self.tree].key(node).map(str::to_owned)
                    && let Some(index) = key.strip_prefix("res:")
                    && let Ok(index) = index.parse::<usize>()
                {
                    self.open(ui, index);
                }
            }
            Msg::TreePick(node) => {
                if let Some(node) = node
                    && let Some(key) = ui[self.tree].key(node)
                    && let Some(rest) = key.strip_prefix("res:")
                    && let Ok(index) = rest.parse::<usize>()
                {
                    self.message = format!("Selected {}", self.resources[index].id);
                    self.sync(ui);
                }
            }
            Msg::Open(index) => {
                if index < self.resources.len() {
                    self.open(ui, index);
                }
            }
            Msg::Status(text) => {
                self.message = text;
                self.sync(ui);
            }
            Msg::Exit => ui.close(self.main),
            Msg::About => {
                ui.message_dialog(
                    self.main,
                    "Bevel Resource Editor\n\nA 2002-era resource editor built with bevel.\nEvery glyph is original.",
                    "About Bevel Resource Editor",
                    MessageIcon::Information,
                    MessageButtons::Ok,
                    |_| Msg::Status("About closed".into()),
                );
            }
            Msg::SaveOpen | Msg::SaveAs => self.show_file_dialog(ui, true),
            Msg::FileDialog(action) => {
                if let Some(dialog) = &mut self.file {
                    dialog.handle(action, ui);
                }
            }
            Msg::FileResult(result) => self.file_result(ui, result),
            Msg::Theme(choice) => self.apply_theme(ui, choice),
            Msg::Design(index, event) => self.design_event(ui, index, event),
            Msg::ControlTool(kind) => {
                let slot = ControlKind::PALETTE
                    .iter()
                    .position(|candidate| *candidate == kind)
                    .map_or(1, |index| index + 1);
                self.arm_tool(ui, Some(kind), slot);
            }
            Msg::Palette(event) => self.palette_event(ui, event),
            Msg::Folder(node, open) => {
                let tree = self.tree;
                if ui[tree]
                    .key(node)
                    .is_some_and(|key| key.starts_with("folder:"))
                {
                    let image = if open {
                        glyphs::tree_icon::FOLDER_OPEN
                    } else {
                        glyphs::tree_icon::FOLDER_CLOSED
                    };
                    ui[tree].set_image(node, Some(image));
                }
            }
            Msg::Format(command) => self.format_selection(ui, command),
            Msg::TabOrder => self.toggle_tab_order(ui),
            Msg::DialogProperty(id, value) => {
                let Some(text) = property_text(value) else {
                    return;
                };
                let Some(index) = self.active else {
                    return;
                };
                if let Some((selected, control)) = self.selected {
                    if selected == index {
                        let control_index = control;
                        if let model::Value::Dialog(dialog) = &mut self.resources[index].value
                            && let Some(control) = dialog.controls.get_mut(control_index)
                        {
                            match id.get() {
                                1 => control.id = text,
                                2 => control.caption = text,
                                3 => control.visible = text == "True",
                                4 => control.disabled = text == "True",
                                5 => control.tabstop = text == "True",
                                6 => control.group = text == "True",
                                _ => return,
                            }
                            self.rebuild_dialog(ui, index, vec![(control_index as u32 + 1).into()]);
                            self.refresh_properties(ui, index);
                            self.message = "Property changed".to_owned();
                            self.sync(ui);
                        }
                    }
                } else {
                    let mut caption = None;
                    let mut buttons = None;
                    if let model::Value::Dialog(dialog) = &mut self.resources[index].value {
                        match id.get() {
                            10 => {
                                dialog.caption = text;
                                caption = Some(dialog.caption.clone());
                            }
                            11 => dialog.system_menu = text == "True",
                            12 => dialog.minimize_box = text == "True",
                            13 => dialog.maximize_box = text == "True",
                            14 => dialog.context_help = text == "True",
                            _ => return,
                        }
                        if matches!(id.get(), 11..=14) {
                            buttons = Some((
                                dialog.system_menu,
                                dialog.minimize_box,
                                dialog.maximize_box,
                                dialog.context_help,
                            ));
                        }
                    }
                    if let Some(surface) = self.surface(index) {
                        if let Some(caption) = caption {
                            ui[surface].set_form_caption(&caption);
                        }
                        if let Some((system_menu, minimize, maximize, help)) = buttons {
                            ui[surface].set_frame_style(BorderStyle::Dialog);
                            ui[surface].set_caption_buttons(system_menu, minimize, maximize, help);
                        }
                    }
                    self.rebuild_dialog(ui, index, Vec::new());
                    self.refresh_properties(ui, index);
                    self.message = "Dialog property changed".to_owned();
                    self.sync(ui);
                }
            }
            Msg::StringEdit(index, row, col, text) => {
                if let model::Value::Strings(rows) = &mut self.resources[index].value
                    && let Some(row) = rows.get_mut(row)
                {
                    match col {
                        0 => row.symbol = text,
                        1 => {
                            if let Ok(value) = text.trim().parse() {
                                row.value = value;
                            }
                        }
                        _ => row.caption = text,
                    }
                    self.message = "String changed".to_owned();
                    self.sync(ui);
                }
            }
            Msg::NewString(index) => {
                let row = self
                    .docs
                    .get(index)
                    .and_then(|doc| doc.grid)
                    .and_then(|grid| ui[grid].caret().map(|(row, _)| row));
                if let model::Value::Strings(rows) = &mut self.resources[index].value {
                    let at = row.map_or(rows.len(), |row| (row + 1).min(rows.len()));
                    let value = rows.iter().map(|row| row.value).max().unwrap_or(102) + 1;
                    rows.insert(
                        at,
                        StringRow {
                            symbol: format!("IDS_STRING{value}"),
                            value,
                            caption: "New string".to_owned(),
                        },
                    );
                    self.refresh_strings(ui, index);
                    self.message = "New string".to_owned();
                    self.sync(ui);
                }
            }
            Msg::DeleteString(index) => {
                let row = self
                    .docs
                    .get(index)
                    .and_then(|doc| doc.grid)
                    .and_then(|grid| ui[grid].caret().map(|(row, _)| row));
                if let (Some(row), model::Value::Strings(rows)) =
                    (row, &mut self.resources[index].value)
                    && row < rows.len()
                {
                    rows.remove(row);
                    self.refresh_strings(ui, index);
                    self.message = "String deleted".to_owned();
                    self.sync(ui);
                }
            }
            Msg::AccelEdit(index, row, col, text) => {
                if let model::Value::Accelerators(rows) = &mut self.resources[index].value
                    && let Some(row) = rows.get_mut(row)
                {
                    match col {
                        0 => {
                            if let Ok(id) = text.trim().parse() {
                                row.id = id;
                            }
                        }
                        1 => row.modifiers = text,
                        2 => row.key = text,
                        _ => row.kind = text,
                    }
                    self.message = "Accelerator changed".to_owned();
                    self.sync(ui);
                }
            }
            Msg::NewAccel(index) => {
                let row = self
                    .docs
                    .get(index)
                    .and_then(|doc| doc.grid)
                    .and_then(|grid| ui[grid].caret().map(|(row, _)| row));
                if let model::Value::Accelerators(rows) = &mut self.resources[index].value {
                    let at = row.map_or(rows.len(), |row| (row + 1).min(rows.len()));
                    let id = rows.iter().map(|row| row.id).max().unwrap_or(40000) + 1;
                    rows.insert(
                        at,
                        AccelRow {
                            id,
                            modifiers: "None".to_owned(),
                            key: "A".to_owned(),
                            kind: "VIRTKEY".to_owned(),
                        },
                    );
                    self.refresh_accels(ui, index);
                    self.message = "New accelerator".to_owned();
                    self.sync(ui);
                }
            }
            Msg::DeleteAccel(index) => {
                let row = self
                    .docs
                    .get(index)
                    .and_then(|doc| doc.grid)
                    .and_then(|grid| ui[grid].caret().map(|(row, _)| row));
                if let (Some(row), model::Value::Accelerators(rows)) =
                    (row, &mut self.resources[index].value)
                    && row < rows.len()
                {
                    rows.remove(row);
                    self.refresh_accels(ui, index);
                    self.message = "Accelerator deleted".to_owned();
                    self.sync(ui);
                }
            }
            Msg::NextKey(index) => {
                if index < self.docs.len() {
                    self.open(ui, index);
                }
                if let Some(capture) = self.docs.get(index).and_then(|doc| doc.capture) {
                    self.capturing = Some(index);
                    ui.focus(capture);
                    self.message = "Press the key combination".to_owned();
                    self.sync(ui);
                }
            }
            Msg::KeyCaptured(index, event) => {
                if self.capturing != Some(index) {
                    return;
                }
                let row = self
                    .docs
                    .get(index)
                    .and_then(|doc| doc.grid)
                    .and_then(|grid| {
                        ui[grid]
                            .caret()
                            .map(|(row, _)| row)
                            .or_else(|| ui[grid].rows().checked_sub(1))
                    });
                let (modifiers, key) = model::capture_key(&event.key, event.modifiers);
                let mut captured_row = None;
                if let (Some(row), model::Value::Accelerators(rows)) =
                    (row, &mut self.resources[index].value)
                    && let Some(accel) = rows.get_mut(row)
                {
                    accel.modifiers = modifiers.clone();
                    accel.key = key.clone();
                    accel.kind = "VIRTKEY".to_owned();
                    captured_row = Some(row);
                    self.refresh_accels(ui, index);
                    self.message = format!("Captured {modifiers}+{key}");
                }
                if let (Some(row), Some(grid)) =
                    (captured_row, self.docs.get(index).and_then(|doc| doc.grid))
                {
                    ui[grid].set_selected(Some((row, 1)));
                    ui.focus(grid);
                }
                self.capturing = None;
                self.sync(ui);
            }
            Msg::VersionEdit(index, row, col, text) => {
                if let model::Value::Version(rows) = &mut self.resources[index].value
                    && let Some(row) = rows.get_mut(row)
                {
                    if col == 0 {
                        row.0 = text;
                    } else {
                        row.1 = text;
                    }
                    self.message = "Version value changed".to_owned();
                    self.sync(ui);
                }
            }
            Msg::NewVersion(index) => {
                let row = self
                    .docs
                    .get(index)
                    .and_then(|doc| doc.grid)
                    .and_then(|grid| ui[grid].caret().map(|(row, _)| row));
                if let model::Value::Version(rows) = &mut self.resources[index].value {
                    let at = row.map_or(rows.len(), |row| (row + 1).min(rows.len()));
                    rows.insert(at, ("NewValue".to_owned(), "".to_owned()));
                    self.refresh_version(ui, index);
                    self.message = "New version value".to_owned();
                    self.sync(ui);
                }
            }
            Msg::DeleteVersion(index) => {
                let row = self
                    .docs
                    .get(index)
                    .and_then(|doc| doc.grid)
                    .and_then(|grid| ui[grid].caret().map(|(row, _)| row));
                if let (Some(row), model::Value::Version(rows)) =
                    (row, &mut self.resources[index].value)
                    && row < rows.len()
                {
                    rows.remove(row);
                    self.refresh_version(ui, index);
                    self.message = "Version value deleted".to_owned();
                    self.sync(ui);
                }
            }
            Msg::Menu(index, event) => {
                if let model::Value::Menu(tree) = &mut self.resources[index].value {
                    apply_menu_event(tree, event);
                    self.refresh_menu(ui, index);
                    self.message = "Menu changed".to_owned();
                    self.sync(ui);
                }
            }
            Msg::IconPaint(index, point) => {
                let x = point.x / 8;
                let y = point.y / 8;
                if let model::Value::Icon(icon) = &mut self.resources[index].value
                    && (0..32).contains(&x)
                    && (0..32).contains(&y)
                {
                    icon.set_pixel(x, y, self.icon_color);
                    self.draw_icon(ui, index);
                    self.message = format!("Painted pixel {x}, {y}");
                    self.sync(ui);
                }
            }
            Msg::IconPalette(index, point) => {
                let column = ((point.x - 2) / 32).clamp(0, 7) as usize;
                let row = ((point.y - 2) / 22).clamp(0, 1) as usize;
                let slot = row * 8 + column;
                if let Some(color) = model::PALETTE.get(slot) {
                    self.icon_color = *color;
                    self.draw_icon(ui, index);
                    self.message = "Color picked".to_owned();
                    self.sync(ui);
                }
            }
            Msg::TestDialog => self.test_dialog(ui),
            Msg::TestResult => {
                self.test_form = None;
                self.message = "Test dialog closed".to_owned();
                self.sync(ui);
            }
            Msg::ShowSymbols => self.show_symbols(ui),
            Msg::DockActive(id) => {
                if let Some(index) = id.strip_prefix("doc").and_then(|index| index.parse().ok())
                    && index < self.resources.len()
                {
                    self.active = Some(index);
                    if self.dialog(index).is_some() {
                        self.selected = None;
                    }
                    self.refresh_properties(ui, index);
                    self.message = format!("Activated {}", self.resources[index].id);
                    self.sync(ui);
                }
            }
            Msg::DockClose(id) => {
                self.message = format!("Closed {id}");
                self.sync(ui);
            }
        }
    }
}

fn apply_menu_event(tree: &mut MenuTree, event: MenuPreviewEvent) {
    match event {
        MenuPreviewEvent::Create {
            parent,
            index,
            text,
        } => {
            if let Some(nodes) = tree.nodes_at_mut(&parent) {
                let at = index.min(nodes.len());
                nodes.insert(
                    at,
                    MenuNode {
                        caption: if text.is_empty() {
                            "Item".to_owned()
                        } else {
                            text
                        },
                        id: None,
                        children: Vec::new(),
                    },
                );
            }
        }
        MenuPreviewEvent::Rename { path, text } => {
            if let Some((last, parent)) = path.split_last()
                && let Some(nodes) = tree.nodes_at_mut(parent)
                && let Some(node) = nodes.get_mut(*last)
            {
                node.caption = text;
            }
        }
        MenuPreviewEvent::Insert(path) | MenuPreviewEvent::SelectEmpty { parent: path, .. } => {
            if let Some((last, parent)) = path.split_last()
                && let Some(nodes) = tree.nodes_at_mut(parent)
            {
                let at = (*last).min(nodes.len());
                nodes.insert(
                    at,
                    MenuNode {
                        caption: "Item".to_owned(),
                        id: None,
                        children: Vec::new(),
                    },
                );
            }
        }
        MenuPreviewEvent::Delete(path) => {
            if let Some((last, parent)) = path.split_last()
                && let Some(nodes) = tree.nodes_at_mut(parent)
                && *last < nodes.len()
            {
                nodes.remove(*last);
            }
        }
        MenuPreviewEvent::Select(_) | MenuPreviewEvent::Activate(_) => {}
        _ => {}
    }
    let mut next = 40_100;
    assign_menu_ids(&mut tree.nodes, &mut next);
}

fn assign_menu_ids(nodes: &mut [MenuNode], next: &mut u32) {
    for node in nodes {
        if node.children.is_empty() {
            if node.id.is_none() {
                node.id = Some(*next);
                *next += 1;
            }
        } else {
            assign_menu_ids(&mut node.children, next);
        }
    }
}

fn theme_named(name: &str) -> Option<ThemeChoice> {
    match name.trim().to_ascii_lowercase().as_str() {
        "classic" | "98" | "2000" => Some(ThemeChoice::Classic),
        "xp" | "luna" => Some(ThemeChoice::Xp),
        "vista" | "aero" => Some(ThemeChoice::Vista),
        _ => None,
    }
}

/// The theme named by `BEVEL_RESEDIT_THEME` or `--theme=<name>`.
fn initial_theme() -> ThemeChoice {
    if let Ok(name) = std::env::var("BEVEL_RESEDIT_THEME")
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
    bevel::run::<ResourceEditor>()
}

#[cfg(target_arch = "wasm32")]
fn main() {
    use wasm_bindgen::JsCast;
    let element = web_sys::window()
        .and_then(|window| window.document())
        .and_then(|document| document.get_element_by_id("app"))
        .and_then(|element| element.dyn_into::<web_sys::HtmlElement>().ok())
        .expect("the page has a #app element");
    if let Err(error) = bevel::run_in::<ResourceEditor>(element) {
        web_sys::console::error_1(&format!("{error}").into());
    }
}

#[cfg(all(test, not(target_arch = "wasm32")))]
mod tests;

#[cfg(all(test, not(target_arch = "wasm32")))]
mod site;
