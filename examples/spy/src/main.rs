//! Bevel Spy: a 2002-era window and message inspector built with bevel.
//!
//! The desktop it inspects is a fixed, invented model (`model.rs`): four processes, five
//! threads and forty-odd windows with original class names and captions. The MDI-style frame
//! shows window, process and thread trees, a finder with a live preview, property pages and a
//! deterministic message log driven by an app timer. Every glyph, color and name is original.

mod glyphs;
mod model;

use std::time::Duration;

use bevel::{
    Align, Application, Bevel, BorderStyle, Button, Canvas, CheckBox, Color, Drawing, EdgeStyle,
    Edit, Font, FormId, Handle, Key, Label, ListBox, Memo, Menu, MenuItem, MessageButtons,
    MessageIcon, Modifiers, MouseButton, MouseEvent, MouseKind, NodeId, PageControl, Panel, Point,
    RadioButton, Rect, ScrollBars, Shortcut, Size, StatusBar, StatusPanel, TabSheet, Theme,
    TimerId, ToolBar, ToolButton, TreeNode, TreeView, Ui,
};
use glyphs::icon;
use model::{DesktopModel, EDITOR_FRAME, FakeWindow, LogEntry, MessageGenerator, MessageGroup};

#[path = "../../shared/app_icons.rs"]
mod app_icons;

const FONT: &[u8] = include_bytes!("../../../assets/fonts/wine-ms-sans-serif.bvf");
const MONO_FILE: &str = "bevel-mono.bvf";

/// The client size the window asks for; the harness and the browser use the frame around it.
pub const CLIENT_SIZE: (i32, i32) = (960, 600);
pub const WINDOW_SIZE: (u32, u32) = (980, 630);

const CAPTION_HEIGHT: i32 = 18;

const MENU_VIEW: usize = 3;
const VIEW_TOOLBAR: usize = 0;
const VIEW_STATUS: usize = 1;
const VIEW_THEME: usize = 3;

/// The MDI-style children the Window menu can show.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChildKind {
    Windows,
    Processes,
    Threads,
    Messages,
}

impl ChildKind {
    pub const ALL: [ChildKind; 4] = [
        ChildKind::Windows,
        ChildKind::Processes,
        ChildKind::Threads,
        ChildKind::Messages,
    ];

    pub fn title(self) -> &'static str {
        match self {
            ChildKind::Windows => "Windows",
            ChildKind::Processes => "Processes",
            ChildKind::Threads => "Threads",
            ChildKind::Messages => "Messages",
        }
    }
}

/// How the child windows are arranged.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Arrangement {
    Maximized,
    Cascaded,
    Tiled,
}

/// The themes the inspector can wear.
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

/// Theme faces are not part of the MIT `bevel` crate (`assets/fonts/README.md`).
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

    pub fn load(file: &str) -> Option<Font> {
        candidates(file).into_iter().find_map(|path| {
            let bytes = std::fs::read(path).ok()?;
            Font::from_bytes(&bytes).ok()
        })
    }

    pub fn register<M: Send + 'static>(ui: &mut bevel::Ui<M>) -> Vec<&'static str> {
        let mut missing = Vec::new();
        for (family, file) in FAMILIES {
            match load(file) {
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

    pub fn load(file: &str) -> Option<Font> {
        let bytes: &[u8] = match file {
            "bevel-xp-sans.bvf" => {
                include_bytes!("../../../crates/bevel-fonts/fonts/bevel-xp-sans.bvf")
            }
            "bevel-ui-sans.bvf" => {
                include_bytes!("../../../crates/bevel-fonts/fonts/bevel-ui-sans.bvf")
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

    pub fn register<M: Send + 'static>(ui: &mut bevel::Ui<M>) -> Vec<&'static str> {
        for (family, file) in [
            ("bevel XP Sans", "bevel-xp-sans.bvf"),
            ("bevel UI Sans", "bevel-ui-sans.bvf"),
            ("bevel Vista UI Sans", "bevel-vista-sans.bvf"),
            ("bevel Caption Sans", "bevel-caption-sans.bvf"),
        ] {
            if let Some(font) = load(file) {
                ui.set_theme_font(family, font);
            }
        }
        Vec::new()
    }
}

/// Which page of the Window Properties dialog is showing.
pub const PROPERTY_TABS: [&str; 5] = ["General", "Styles", "Windows", "Class", "Process"];

/// The finder's two OK actions.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FindMode {
    Properties,
    Messages,
}

/// The Output page's switches.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OutputOption {
    LineNumbers,
    RawParams,
    DecodedParams,
}

#[derive(Debug, Clone)]
pub enum Msg {
    Ignore,
    Theme(ThemeChoice),
    ToggleToolbar,
    ToggleStatus,
    Exit,
    About,
    Activate(ChildKind),
    CloseChild(ChildKind),
    MdiMouse(ChildKind, MouseEvent),
    WorkspaceResize(Size),
    TreeSelection(ChildKind, Option<NodeId>),
    TreeActivate(ChildKind, NodeId),
    ExpandAll,
    CollapseAll,
    FindOpen,
    FindClose,
    FindMouse(MouseEvent),
    FindMode(FindMode),
    FindHideSpy(bool),
    FindOk,
    FindHelp,
    PropertiesOpen(u32),
    PropertiesClose,
    PropertiesTab(usize),
    PropertiesSync,
    PropertiesHelp,
    OptionsOpen,
    OptionsClose,
    OptionsTab(usize),
    OptionsGroup(MessageGroup, bool),
    OptionsGroupsAll(bool),
    OptionsOutput(OutputOption, bool),
    OptionsProcessAll,
    OptionsProcessOnly,
    OptionsProcessPicked(Option<usize>),
    OptionsHelp,
    ToggleLogging,
    ClearLog,
    LogTick,
    Cascade,
    Tile,
    ArrangeIcons,
}

/// One child's content widget.
#[derive(Debug, Clone, Copy)]
enum Content {
    Tree(Handle<TreeView<Msg>>),
    Log(Handle<Memo<Msg>>),
}

struct MdiChild {
    kind: ChildKind,
    panel: Handle<Panel>,
    caption: Handle<Canvas<Msg>>,
    content: Content,
    closed: bool,
}

struct FindDialog {
    form: FormId,
    canvas: Handle<Canvas<Msg>>,
    handle: Handle<Edit<Msg>>,
    caption: Handle<Edit<Msg>>,
    class: Handle<Edit<Msg>>,
    style: Handle<Edit<Msg>>,
    rect: Handle<Edit<Msg>>,
    hit: Option<u32>,
    dragging: bool,
    /// The pointer in the finder canvas's coordinates, for the drag cursor.
    cursor: Point,
    mode: FindMode,
    /// Every direct child, so the harness can prove the dialog's client encloses them.
    #[allow(dead_code)]
    labels: Vec<Handle<Label>>,
    #[allow(dead_code)]
    edits: Vec<Handle<Edit<Msg>>>,
    #[allow(dead_code)]
    radios: Vec<Handle<RadioButton<Msg>>>,
    #[allow(dead_code)]
    check: Handle<CheckBox<Msg>>,
    #[allow(dead_code)]
    buttons: Vec<Handle<Button<Msg>>>,
}

struct PropertiesDialog {
    form: FormId,
    pages: Handle<PageControl<Msg>>,
    hwnd: u32,
    general: Vec<Handle<Edit<Msg>>>,
    styles: Handle<ListBox<Msg>>,
    ex_styles: Handle<ListBox<Msg>>,
    windows: Handle<ListBox<Msg>>,
    class_name: Handle<Edit<Msg>>,
    class_module: Handle<Edit<Msg>>,
    class_styles: Handle<ListBox<Msg>>,
    process_name: Handle<Edit<Msg>>,
    process_id: Handle<Edit<Msg>>,
    thread_id: Handle<Edit<Msg>>,
}

struct OptionsDialog {
    form: FormId,
    pages: Handle<PageControl<Msg>>,
    groups: Vec<(MessageGroup, Handle<CheckBox<Msg>>)>,
    all_windows: Handle<RadioButton<Msg>>,
    one_process: Handle<RadioButton<Msg>>,
    processes: Handle<ListBox<Msg>>,
}

pub struct Spy {
    pub main: FormId,
    pub toolbar: Handle<ToolBar<Msg>>,
    pub status: Handle<StatusBar<Msg>>,
    pub workspace: Handle<Panel>,
    pub workspace_canvas: Handle<Canvas<Msg>>,
    pub workspace_size: Size,
    pub model: DesktopModel,
    children: Vec<MdiChild>,
    pub active: ChildKind,
    pub arrangement: Arrangement,
    pub theme: ThemeChoice,
    pub selected: u32,
    pub message: String,
    window_nodes: Vec<(NodeId, u32)>,
    pub generator: MessageGenerator,
    pub log: Vec<LogEntry>,
    pub logging_timer: Option<TimerId>,
    pub groups: [bool; 8],
    pub output_line_numbers: bool,
    pub output_raw: bool,
    pub output_decoded: bool,
    pub option_process: Option<usize>,
    find: Option<FindDialog>,
    properties: Option<PropertiesDialog>,
    options: Option<OptionsDialog>,
}

impl Application for Spy {
    type Message = Msg;

    fn init(ui: &mut Ui<Msg>) -> Self {
        ui.set_font(Font::from_bytes(FONT).expect("the bundled font is valid"));
        let missing = theme_fonts::register(ui);
        if !missing.is_empty() {
            log::warn!(
                "theme fonts not found ({}); falling back to MS Sans Serif",
                missing.join(", ")
            );
        }
        let mono = theme_fonts::load(MONO_FILE);
        if mono.is_none() {
            log::warn!("{MONO_FILE} not found; the message log uses the UI face");
        }
        let theme = initial_theme();
        ui.set_theme(theme.build());

        let images = glyphs::images();
        let workspace_color = ui.scheme().app_workspace;
        let mut form = ui
            .form()
            .caption("Bevel Spy")
            .icon(app_icons::spy())
            .size(CLIENT_SIZE.0, CLIENT_SIZE.1)
            .menu(main_menu())
            .on_close(Msg::Exit);
        let main = form.id();
        let toolbar = form.add(toolbar(images));
        let status = form.add(
            StatusBar::new()
                .panel(StatusPanel::new("For Help, press F1").width(260))
                .panel(StatusPanel::new("Ready").spring())
                .panel(StatusPanel::new("").width(190)),
        );
        let workspace = form.add(
            Panel::new()
                .align(Align::Client)
                .bevel_outer(Bevel::None)
                .bevel_inner(Bevel::None),
        );
        let workspace_canvas = form.add_to(
            workspace,
            Canvas::new()
                .align(Align::Client)
                .color(workspace_color)
                .on_resize(Msg::WorkspaceResize),
        );

        let mut app = Spy {
            main,
            toolbar,
            status,
            workspace,
            workspace_canvas,
            workspace_size: Size::new(CLIENT_SIZE.0, CLIENT_SIZE.1 - 80),
            model: DesktopModel::new(),
            children: Vec::new(),
            active: ChildKind::Windows,
            arrangement: Arrangement::Maximized,
            theme,
            selected: EDITOR_FRAME,
            message: "Ready".to_owned(),
            window_nodes: Vec::new(),
            generator: MessageGenerator::new(0x5ee0_2002),
            log: Vec::new(),
            logging_timer: None,
            groups: [true; 8],
            output_line_numbers: false,
            output_raw: false,
            output_decoded: true,
            option_process: None,
            find: None,
            properties: None,
            options: None,
        };
        app.ensure_child(ui, ChildKind::Windows);
        app.arrange(ui);
        // A few lines so the Messages child is not empty when it is first opened.
        app.seed_log(ui, 12);
        if let Some(tree) = app.tree_handle(ChildKind::Windows) {
            if let Some(node) = app
                .window_nodes
                .iter()
                .find(|(_, hwnd)| *hwnd == EDITOR_FRAME)
                .map(|(node, _)| *node)
            {
                ui[tree].set_selected(Some(node));
            }
            ui.focus(tree);
        }
        if theme != ThemeChoice::Classic {
            app.apply_theme(ui, theme);
        }
        app
    }

    fn update(&mut self, message: Msg, ui: &mut Ui<Msg>) {
        log::info!("{message:?}");
        self.clear_closed_dialogs(ui);
        match message {
            Msg::Ignore | Msg::WorkspaceResize(_) => {}
            Msg::Theme(choice) => self.apply_theme(ui, choice),
            Msg::ToggleToolbar => {
                let show = !ui[self.toolbar].is_visible();
                ui[self.toolbar].set_visible(show);
                if let Some(menu) = ui.menu_mut(self.main) {
                    menu.items_mut()[MENU_VIEW]
                        .submenu_mut()
                        .expect("View")
                        .items_mut()[VIEW_TOOLBAR]
                        .set_checked(show);
                }
                self.message = if show {
                    "Toolbar shown".to_owned()
                } else {
                    "Toolbar hidden".to_owned()
                };
            }
            Msg::ToggleStatus => {
                let show = !ui[self.status].is_visible();
                ui[self.status].set_visible(show);
                if let Some(menu) = ui.menu_mut(self.main) {
                    menu.items_mut()[MENU_VIEW]
                        .submenu_mut()
                        .expect("View")
                        .items_mut()[VIEW_STATUS]
                        .set_checked(show);
                }
            }
            Msg::Exit => ui.close(self.main),
            Msg::About => {
                ui.message_dialog(
                    self.main,
                    "Bevel Spy\nA 2002-era window and message inspector built with bevel.\n\n\
                     The desktop it inspects is invented: every process, class, caption and \
                     glyph in this demo is original.",
                    "About Bevel Spy",
                    MessageIcon::Information,
                    MessageButtons::Ok,
                    |_| Msg::Ignore,
                );
            }
            Msg::Activate(kind) => self.show_child(ui, kind),
            Msg::CloseChild(kind) => self.close_child(ui, kind),
            Msg::MdiMouse(kind, event) => self.mdi_mouse(ui, kind, event),
            Msg::TreeSelection(kind, node) => self.tree_selection(ui, kind, node),
            Msg::TreeActivate(kind, node) => self.tree_activate(ui, kind, node),
            Msg::ExpandAll => self.expand_active(ui, true),
            Msg::CollapseAll => self.expand_active(ui, false),
            Msg::FindOpen => self.open_finder(ui),
            Msg::FindClose => self.close_finder(ui),
            Msg::FindMouse(event) => self.find_mouse(ui, event),
            Msg::FindMode(mode) => {
                if let Some(find) = &mut self.find {
                    find.mode = mode;
                }
            }
            Msg::FindHideSpy(on) => {
                self.message = if on {
                    "Hide Spy is on".to_owned()
                } else {
                    "Hide Spy is off".to_owned()
                };
            }
            Msg::FindOk => self.find_ok(ui),
            Msg::FindHelp => {
                ui.message_dialog(
                    self.main,
                    "Drag the Finder Tool over the preview to choose a window.\n\n\
                     Choose Show Properties to open its property pages, or Messages to open \
                     the message log.",
                    "Window Search",
                    MessageIcon::Information,
                    MessageButtons::Ok,
                    |_| Msg::Ignore,
                );
            }
            Msg::PropertiesOpen(hwnd) => self.open_properties(ui, hwnd),
            Msg::PropertiesClose => self.close_properties(ui),
            Msg::PropertiesTab(index) => {
                if let Some(props) = &self.properties {
                    let pages = props.pages;
                    ui[pages].set_selected_index(index);
                }
            }
            Msg::PropertiesSync => {
                self.sync_properties(ui);
                self.message = "Window properties synchronized".to_owned();
            }
            Msg::PropertiesHelp => {
                ui.message_dialog(
                    self.main,
                    "The property pages show the selected window's general data, style flags, \
                     child windows, class and owning process.",
                    "Window Properties",
                    MessageIcon::Information,
                    MessageButtons::Ok,
                    |_| Msg::Ignore,
                );
            }
            Msg::OptionsOpen => self.open_options(ui),
            Msg::OptionsClose => self.close_options(ui),
            Msg::OptionsTab(index) => {
                if let Some(options) = &self.options {
                    let pages = options.pages;
                    ui[pages].set_selected_index(index);
                }
            }
            Msg::OptionsGroup(group, on) => {
                self.groups[group.index()] = on;
                if let Some(options) = &self.options
                    && let Some((_, check)) = options.groups.iter().find(|(g, _)| *g == group)
                {
                    ui[*check].set_checked(on);
                }
            }
            Msg::OptionsGroupsAll(on) => {
                self.groups = [on; 8];
                if let Some(options) = &self.options {
                    for (_, check) in &options.groups {
                        ui[*check].set_checked(on);
                    }
                }
                self.message = if on {
                    "All message groups on".to_owned()
                } else {
                    "All message groups off".to_owned()
                };
            }
            Msg::OptionsOutput(option, on) => match option {
                OutputOption::LineNumbers => {
                    self.output_line_numbers = on;
                    if let Some(memo) = self.log_handle() {
                        ui[memo].set_line_numbers(on);
                    }
                }
                OutputOption::RawParams => self.output_raw = on,
                OutputOption::DecodedParams => self.output_decoded = on,
            },
            Msg::OptionsProcessAll => {
                self.option_process = None;
                if let Some(options) = &self.options {
                    ui[options.all_windows].set_checked(true);
                }
            }
            Msg::OptionsProcessOnly => {
                self.option_process = Some(self.option_process.unwrap_or(0));
                if let Some(options) = &self.options {
                    ui[options.one_process].set_checked(true);
                    let row = self.option_process.unwrap_or(0);
                    ui[options.processes].set_selected(Some(row));
                }
            }
            Msg::OptionsProcessPicked(row) => {
                if self.option_process.is_some()
                    && let Some(row) = row
                {
                    self.option_process = Some(row);
                }
            }
            Msg::OptionsHelp => {
                ui.message_dialog(
                    self.main,
                    "Windows limits the log to a process. Messages chooses the groups to log. \
                     Output chooses line numbers and how parameters are written.",
                    "Message Options",
                    MessageIcon::Information,
                    MessageButtons::Ok,
                    |_| Msg::Ignore,
                );
            }
            Msg::ToggleLogging => self.toggle_logging(ui),
            Msg::ClearLog => self.clear_log(ui),
            Msg::LogTick => {
                if self.logging_timer.is_some() {
                    self.append_messages(ui, 2);
                }
            }
            Msg::Cascade => self.set_arrangement(ui, Arrangement::Cascaded),
            Msg::Tile => self.set_arrangement(ui, Arrangement::Tiled),
            Msg::ArrangeIcons => {
                self.message = "Arrange Icons is not available in this demo".to_owned();
            }
        }
        self.sync(ui);
    }
}

fn main_menu() -> Menu<Msg> {
    let item = |caption: &str, message: Msg| MenuItem::new(caption).on_click(message);
    Menu::new()
        .submenu(
            "&Spy",
            Menu::new()
                .item(item("&Windows", Msg::Activate(ChildKind::Windows)))
                .item(item("&Processes", Msg::Activate(ChildKind::Processes)))
                .item(item("&Threads", Msg::Activate(ChildKind::Threads)))
                .item(item("Log &Messages", Msg::Activate(ChildKind::Messages)))
                .separator()
                .item(item("E&xit", Msg::Exit)),
        )
        .submenu(
            "&Tree",
            Menu::new()
                .item(item("&Expand All", Msg::ExpandAll))
                .item(item("&Collapse All", Msg::CollapseAll)),
        )
        .submenu(
            "&Search",
            Menu::new().item(
                MenuItem::new("&Find Window...")
                    .with_shortcut(Shortcut::new(Key::F(3), Modifiers::ALT))
                    .on_click(Msg::FindOpen),
            ),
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
                    MenuItem::new("&Status Bar")
                        .checked(true)
                        .on_click(Msg::ToggleStatus),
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
            "&Messages",
            Menu::new()
                .item(
                    MenuItem::new("&Start/Stop Logging")
                        .with_shortcut(Shortcut::key(Key::F(8)))
                        .on_click(Msg::ToggleLogging),
                )
                .item(
                    MenuItem::new("&Clear")
                        .with_shortcut(Shortcut::key(Key::Delete))
                        .on_click(Msg::ClearLog),
                )
                .separator()
                .item(item("&Message Options...", Msg::OptionsOpen)),
        )
        .submenu(
            "&Window",
            Menu::new()
                .item(item("&Cascade", Msg::Cascade))
                .item(item("&Tile", Msg::Tile))
                .item(item("&Arrange Icons", Msg::ArrangeIcons))
                .separator()
                .item(item("&1 Windows", Msg::Activate(ChildKind::Windows)))
                .item(item("&2 Processes", Msg::Activate(ChildKind::Processes)))
                .item(item("&3 Threads", Msg::Activate(ChildKind::Threads)))
                .item(item("&4 Messages", Msg::Activate(ChildKind::Messages))),
        )
        .submenu(
            "&Help",
            Menu::new().item(item("&About Bevel Spy...", Msg::About)),
        )
}

fn toolbar(images: bevel::ImageList) -> ToolBar<Msg> {
    let mut bar = ToolBar::new().flat(true).with_images(images);
    for (caption, image, message) in [
        ("Windows", icon::WINDOWS, Msg::Activate(ChildKind::Windows)),
        (
            "Processes",
            icon::PROCESSES,
            Msg::Activate(ChildKind::Processes),
        ),
        ("Threads", icon::THREADS, Msg::Activate(ChildKind::Threads)),
    ] {
        bar = bar.button(
            ToolButton::new(caption)
                .image(image)
                .hint(caption)
                .on_click_with(move || message.clone()),
        );
    }
    bar = bar
        .button(ToolButton::separator())
        .button(
            ToolButton::new("Find Window")
                .image(icon::FIND)
                .hint("Find Window (Alt+F3)")
                .on_click(Msg::FindOpen),
        )
        .button(
            ToolButton::new("Properties")
                .image(icon::PROPERTIES)
                .hint("Window Properties")
                .on_click(Msg::PropertiesOpen(0)),
        )
        .button(ToolButton::separator())
        .button(
            ToolButton::new("Messages")
                .image(icon::MESSAGES)
                .hint("Log Messages (Ctrl+M)")
                .on_click(Msg::Activate(ChildKind::Messages)),
        )
        .button(
            ToolButton::new("Clear")
                .image(icon::CLEAR)
                .hint("Clear the message log (Del)")
                .on_click(Msg::ClearLog),
        )
        .button(
            ToolButton::new("Options")
                .image(icon::OPTIONS)
                .hint("Message Options")
                .on_click(Msg::OptionsOpen),
        );
    bar
}

/// Blends two colors, for the child-window caption bands.
fn mix(a: Color, b: Color, t: f32) -> Color {
    let blend = |x: u8, y: u8| (f32::from(x) + (f32::from(y) - f32::from(x)) * t).round() as u8;
    Color::new(blend(a.r, b.r), blend(a.g, b.g), blend(a.b, b.b), 255)
}

/// The finder tool's box, in the finder canvas's coordinates.
const FINDER_BOX: Rect = Rect::new(8, 8, 56, 56);
/// The inline desktop preview, in the finder canvas's coordinates.
const FIND_PREVIEW: Rect = Rect::new(8, 72, 204, 172);
const FIND_CANVAS_W: i32 = 220;
const FIND_CANVAS_H: i32 = 252;
/// The finder's content width: the fields end at 472, leaving 8 px on the right.
const FIND_CLIENT_W: i32 = 480;
/// The content height: the radio/check column ends at 283, the button row starts at 291 and
/// its 23 px height plus a 7 px bottom margin ends the client at 321.
const FIND_CLIENT_H: i32 = 321;
const FIND_BUTTON_Y: i32 = 291;

/// A fixed dialog's frame: the border and the caption below the top edge.
fn fixed_frame(theme: Option<&Theme>) -> (i32, i32) {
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

/// An outer size that gives the finder a `FIND_CLIENT_W × FIND_CLIENT_H` client in `theme`.
fn find_dialog_size(theme: Option<&Theme>) -> (i32, i32) {
    let (border, top) = fixed_frame(theme);
    (FIND_CLIENT_W + 2 * border, FIND_CLIENT_H + border + top)
}

/// Draws the finder's crosshair glyph at `center`.
fn crosshair(d: &mut Drawing, center: Point, radius: i32, color: Color) {
    for step in 0..40 {
        let angle = f64::from(step) * std::f64::consts::TAU / 40.0;
        let x = center.x + (angle.cos() * f64::from(radius)).round() as i32;
        let y = center.y + (angle.sin() * f64::from(radius)).round() as i32;
        d.pixel(Point::new(x, y), color);
    }
    let gap = (radius / 4).max(2);
    d.line(
        Point::new(center.x - radius - 2, center.y),
        Point::new(center.x - gap, center.y),
        color,
    );
    d.line(
        Point::new(center.x + gap, center.y),
        Point::new(center.x + radius + 2, center.y),
        color,
    );
    d.line(
        Point::new(center.x, center.y - radius - 2),
        Point::new(center.x, center.y - gap),
        color,
    );
    d.line(
        Point::new(center.x, center.y + gap),
        Point::new(center.x, center.y + radius + 2),
        color,
    );
}

fn map_preview(rect: Rect) -> Rect {
    let inner = FIND_PREVIEW.inset(2);
    Rect::new(
        inner.x + rect.x * inner.width / 1024,
        inner.y + rect.y * inner.height / 768,
        (rect.width * inner.width / 1024).max(3),
        (rect.height * inner.height / 768).max(3),
    )
}

fn preview_desktop_point(local: Point) -> Option<Point> {
    let inner = FIND_PREVIEW.inset(2);
    if !inner.contains(local) {
        return None;
    }
    Some(Point::new(
        (local.x - inner.x) * 1024 / inner.width,
        (local.y - inner.y) * 768 / inner.height,
    ))
}

impl Spy {
    fn ensure_child(&mut self, ui: &mut Ui<Msg>, kind: ChildKind) {
        if self.children.iter().any(|child| child.kind == kind) {
            return;
        }
        let panel = ui.add(
            self.workspace,
            Panel::new()
                .bevel_outer(Bevel::Raised)
                .bevel_inner(Bevel::None)
                .bounds(2, 2, 200, 200),
        );
        let caption = ui.add(
            panel,
            Canvas::new()
                .align(Align::Top)
                .bounds(0, 0, 100, CAPTION_HEIGHT)
                .on_mouse(move |event| Some(Msg::MdiMouse(kind, event))),
        );
        let content = match kind {
            ChildKind::Windows | ChildKind::Processes | ChildKind::Threads => {
                let tree = ui.add(
                    panel,
                    TreeView::new()
                        .align(Align::Client)
                        .show_lines(true)
                        .with_images(glyphs::tree_images())
                        .on_change(move |node| Msg::TreeSelection(kind, node))
                        .on_activate(move |node| Msg::TreeActivate(kind, node)),
                );
                self.build_tree(ui, tree, kind);
                Content::Tree(tree)
            }
            ChildKind::Messages => {
                let mut memo = Memo::new("")
                    .align(Align::Client)
                    .read_only(true)
                    .window_background(true)
                    .with_scroll_bars(ScrollBars::Both)
                    .word_wrap(false)
                    .line_numbers(self.output_line_numbers);
                if let Some(font) = theme_fonts::load(MONO_FILE) {
                    memo = memo.font(font);
                }
                let log = ui.add(panel, memo);
                Content::Log(log)
            }
        };
        self.children.push(MdiChild {
            kind,
            panel,
            caption,
            content,
            closed: false,
        });
        if self.children.len() == 1 {
            self.active = kind;
        }
        self.refresh_log(ui);
        self.arrange(ui);
    }

    fn build_tree(&mut self, ui: &mut Ui<Msg>, tree: Handle<TreeView<Msg>>, kind: ChildKind) {
        match kind {
            ChildKind::Windows => {
                let root = ui[tree].add_root(
                    TreeNode::new("Desktop")
                        .key(format!("{:08X}", model::DESKTOP))
                        .image(glyphs::tree_icon::DESKTOP),
                );
                self.collect_window_nodes(ui, tree, root, model::DESKTOP, &mut 0);
                ui[tree].expand(root);
                if let Some(node) = self
                    .window_nodes
                    .iter()
                    .find(|(_, hwnd)| *hwnd == EDITOR_FRAME)
                    .map(|(node, _)| *node)
                {
                    ui[tree].expand(node);
                }
            }
            ChildKind::Processes => {
                let process_nodes: Vec<(u32, &'static str, &'static str)> = self
                    .model
                    .processes
                    .iter()
                    .map(|process| (process.id, process.name, process.module))
                    .collect();
                for (id, name, module) in process_nodes {
                    let root = ui[tree].add_root(
                        TreeNode::new(format!("{name} ({module})  PID {:08X}", id))
                            .key(format!("P{id:08X}"))
                            .image(glyphs::tree_icon::PROCESS),
                    );
                    let threads: Vec<(u32, Vec<u32>)> = self
                        .model
                        .process(id)
                        .map(|process| {
                            process
                                .threads
                                .iter()
                                .map(|thread| (thread.id, thread.windows.clone()))
                                .collect()
                        })
                        .unwrap_or_default();
                    for (thread, windows) in threads {
                        let node = ui[tree].add_child(
                            root,
                            TreeNode::new(format!("Thread {thread:08X}"))
                                .key(format!("T{thread:08X}"))
                                .image(glyphs::tree_icon::THREAD),
                        );
                        if let Some(node) = node {
                            for hwnd in windows {
                                self.add_window_leaf(ui, tree, node, hwnd);
                            }
                        }
                    }
                    ui[tree].expand(root);
                }
            }
            ChildKind::Threads => {
                let threads: Vec<(u32, u32, &'static str)> = self
                    .model
                    .processes
                    .iter()
                    .flat_map(|process| {
                        process
                            .threads
                            .iter()
                            .map(move |thread| (thread.id, process.id, process.name))
                    })
                    .collect();
                for (thread, process, name) in threads {
                    let root = ui[tree].add_root(
                        TreeNode::new(format!("Thread {thread:08X}  ({name})"))
                            .key(format!("T{thread:08X}"))
                            .image(glyphs::tree_icon::THREAD),
                    );
                    let windows: Vec<u32> = self
                        .model
                        .thread(thread)
                        .map(|(_, thread)| thread.windows.clone())
                        .unwrap_or_default();
                    for hwnd in windows {
                        self.add_window_leaf(ui, tree, root, hwnd);
                    }
                    let _ = process;
                    ui[tree].expand(root);
                }
            }
            ChildKind::Messages => {}
        }
    }

    fn collect_window_nodes(
        &mut self,
        ui: &mut Ui<Msg>,
        tree: Handle<TreeView<Msg>>,
        parent: NodeId,
        hwnd: u32,
        depth: &mut i32,
    ) {
        if *depth > 8 {
            return;
        }
        *depth += 1;
        let children: Vec<FakeWindow> = self.model.children(hwnd).cloned().collect();
        for child in children {
            let Some(node) = ui[tree].add_child(
                parent,
                TreeNode::new(child.label())
                    .key(child.handle())
                    .image(glyphs::kind_icon(child.kind)),
            ) else {
                continue;
            };
            self.window_nodes.push((node, child.hwnd));
            self.collect_window_nodes(ui, tree, node, child.hwnd, depth);
        }
        *depth -= 1;
    }

    fn add_window_leaf(
        &mut self,
        ui: &mut Ui<Msg>,
        tree: Handle<TreeView<Msg>>,
        parent: NodeId,
        hwnd: u32,
    ) {
        let Some(window) = self.model.window(hwnd) else {
            return;
        };
        let node = TreeNode::new(window.label())
            .key(window.handle())
            .image(glyphs::kind_icon(window.kind));
        if let Some(node) = ui[tree].add_child(parent, node) {
            self.window_nodes.push((node, hwnd));
        }
    }

    fn tree_handle(&self, kind: ChildKind) -> Option<Handle<TreeView<Msg>>> {
        self.children
            .iter()
            .find(|child| child.kind == kind)
            .and_then(|child| match child.content {
                Content::Tree(tree) => Some(tree),
                Content::Log(_) => None,
            })
    }

    fn log_handle(&self) -> Option<Handle<Memo<Msg>>> {
        self.children
            .iter()
            .find(|child| child.kind == ChildKind::Messages)
            .and_then(|child| match child.content {
                Content::Log(log) => Some(log),
                Content::Tree(_) => None,
            })
    }

    fn active_tree(&self) -> Option<Handle<TreeView<Msg>>> {
        self.tree_handle(self.active)
    }

    fn show_child(&mut self, ui: &mut Ui<Msg>, kind: ChildKind) {
        self.ensure_child(ui, kind);
        if let Some(child) = self.children.iter_mut().find(|child| child.kind == kind) {
            child.closed = false;
        }
        self.active = kind;
        self.message = format!("{} view", kind.title());
        self.arrange(ui);
    }

    fn close_child(&mut self, ui: &mut Ui<Msg>, kind: ChildKind) {
        if let Some(child) = self.children.iter_mut().find(|child| child.kind == kind) {
            child.closed = true;
        }
        if self.active == kind
            && let Some(next) = self.children.iter().find(|child| !child.closed)
        {
            self.active = next.kind;
        }
        self.message = format!("{} closed", kind.title());
        self.arrange(ui);
    }

    fn mdi_mouse(&mut self, ui: &mut Ui<Msg>, kind: ChildKind, event: MouseEvent) {
        if !matches!(event.kind, MouseKind::Down(MouseButton::Left)) {
            return;
        }
        let width = self
            .children
            .iter()
            .find(|child| child.kind == kind)
            .and_then(|child| ui.widget_rect(child.caption))
            .map_or(200, |rect| rect.width);
        if event.position.x >= width - 14 {
            self.close_child(ui, kind);
        } else if event.position.x >= width - 28 {
            self.active = kind;
            self.arrangement = Arrangement::Maximized;
            self.arrange(ui);
        } else if event.position.x >= width - 42 {
            self.active = kind;
            self.message = format!("{} minimized", kind.title());
            self.arrange(ui);
        } else {
            self.active = kind;
            self.arrange(ui);
        }
    }

    fn set_arrangement(&mut self, ui: &mut Ui<Msg>, arrangement: Arrangement) {
        self.arrangement = arrangement;
        for child in &mut self.children {
            child.closed = false;
        }
        self.message = match arrangement {
            Arrangement::Cascaded => "Windows cascaded".to_owned(),
            Arrangement::Tiled => "Windows tiled".to_owned(),
            Arrangement::Maximized => "Window maximized".to_owned(),
        };
        self.arrange(ui);
    }

    fn arrange(&mut self, ui: &mut Ui<Msg>) {
        let size = self.workspace_size;
        let (width, height) = (size.width.max(120), size.height.max(80));
        let active = self.active;
        let arrangement = self.arrangement;
        let shown: Vec<ChildKind> = self
            .children
            .iter()
            .filter(|child| !child.closed)
            .filter(|child| arrangement != Arrangement::Maximized || child.kind == active)
            .map(|child| child.kind)
            .collect();
        let count = shown.len().max(1);
        for child in &mut self.children {
            let visible = shown.contains(&child.kind);
            ui[child.panel].set_visible(visible);
            if !visible {
                continue;
            }
            let index = shown
                .iter()
                .position(|kind| *kind == child.kind)
                .unwrap_or(0);
            let bounds = match arrangement {
                Arrangement::Maximized => Rect::new(1, 1, width - 2, height - 2),
                Arrangement::Cascaded => Rect::new(
                    6 + index as i32 * 22,
                    6 + index as i32 * 22,
                    width * 2 / 3,
                    height * 2 / 3,
                ),
                Arrangement::Tiled => {
                    let columns = if count == 1 { 1 } else { 2 };
                    let rows = count.div_ceil(columns);
                    let cell_w = width / columns as i32;
                    let cell_h = height / rows as i32;
                    Rect::new(
                        (index % columns) as i32 * cell_w,
                        (index / columns) as i32 * cell_h,
                        cell_w - 2,
                        cell_h - 2,
                    )
                }
            };
            ui[child.panel].set_bounds(bounds.x, bounds.y, bounds.width, bounds.height);
            paint_caption(
                ui,
                child.caption,
                child.kind.title(),
                child.kind == active,
                bounds.width - 2,
            );
        }
    }

    fn tree_selection(&mut self, ui: &mut Ui<Msg>, kind: ChildKind, node: Option<NodeId>) {
        let Some(node) = node else {
            return;
        };
        let Some(tree) = self.tree_handle(kind) else {
            return;
        };
        let Some(key) = ui[tree].key(node) else {
            return;
        };
        if let Ok(hwnd) = u32::from_str_radix(key.trim_start_matches('P'), 16)
            && let Some(window) = self.model.window(hwnd)
        {
            self.selected = hwnd;
            self.message = window.label();
        }
    }

    fn tree_activate(&mut self, ui: &mut Ui<Msg>, kind: ChildKind, node: NodeId) {
        let Some(tree) = self.tree_handle(kind) else {
            return;
        };
        let Some(key) = ui[tree].key(node) else {
            return;
        };
        if let Ok(hwnd) = u32::from_str_radix(key.trim_start_matches('P'), 16)
            && self.model.window(hwnd).is_some()
        {
            self.selected = hwnd;
            self.open_properties(ui, hwnd);
        }
    }

    fn expand_active(&mut self, ui: &mut Ui<Msg>, expand: bool) {
        let Some(tree) = self.active_tree() else {
            self.message = "The active view is not a tree".to_owned();
            return;
        };
        let roots = ui[tree].roots().to_vec();
        for root in roots {
            expand_node(ui, tree, root, expand);
        }
        self.message = if expand {
            "Tree expanded".to_owned()
        } else {
            "Tree collapsed".to_owned()
        };
    }

    fn apply_theme(&mut self, ui: &mut Ui<Msg>, choice: ThemeChoice) {
        self.theme = choice;
        ui.set_theme(choice.build());
        let workspace_color = ui.scheme().app_workspace;
        ui[self.workspace_canvas].set_color(Some(workspace_color));
        if let Some(theme) = ui
            .menu_mut(self.main)
            .and_then(|menu| menu.items_mut()[MENU_VIEW].submenu_mut())
            .and_then(|view| view.items_mut().get_mut(VIEW_THEME))
            .and_then(|theme| theme.submenu_mut())
        {
            for (index, item) in theme.items_mut().iter_mut().enumerate() {
                item.set_checked(index == choice as usize);
            }
        }
        self.message = format!("Theme: {}", choice.name());
        self.arrange(ui);
        self.render_finder(ui);
    }

    fn sync(&mut self, ui: &mut Ui<Msg>) {
        let status = self.status;
        if ui[status].panel_count() >= 3 {
            ui[status].set_text(1, self.message.clone());
            let selected = self
                .model
                .window(self.selected)
                .map(|window| window.handle())
                .unwrap_or_default();
            ui[status].set_text(
                2,
                format!(
                    "{} window{}  {}",
                    self.model.windows.len(),
                    if self.model.windows.len() == 1 {
                        ""
                    } else {
                        "s"
                    },
                    selected
                ),
            );
        }
    }

    // --- Find Window ---------------------------------------------------------------

    fn open_finder(&mut self, ui: &mut Ui<Msg>) {
        if let Some(find) = &self.find {
            if ui.form_rect(find.form).is_some() {
                return;
            }
            self.find = None;
        }
        let found = self
            .model
            .window(self.selected)
            .map(|window| window.handle())
            .unwrap_or_default();
        let (width, height) = find_dialog_size(ui.theme());
        let mut form = ui
            .form()
            .caption("Find Window")
            .size(width, height)
            .border(BorderStyle::Dialog)
            .modal(self.main)
            .centered()
            .help(true)
            .on_close(Msg::FindClose);
        let form_id = form.id();
        let mut labels = Vec::new();
        labels.push(
            form.add(
                Label::new("Drag the Finder Tool over the preview to select a window:")
                    .bounds(8, 8, 400, 14),
            ),
        );
        let canvas = form.add(
            Canvas::new()
                .bounds(8, 24, FIND_CANVAS_W, FIND_CANVAS_H)
                .on_mouse(|event| Some(Msg::FindMouse(event))),
        );
        let mut edits = Vec::new();
        for (index, (caption, value)) in [
            ("Handle:", found.clone()),
            ("Caption:", String::new()),
            ("Class:", String::new()),
            ("Style:", String::new()),
            ("Rect:", String::new()),
        ]
        .into_iter()
        .enumerate()
        {
            let y = 28 + index as i32 * 38;
            labels.push(form.add(Label::new(caption).bounds(244, y, 220, 14)));
            edits.push(
                form.add(
                    Edit::new(&value)
                        .bounds(244, y + 14, 228, 20)
                        .read_only(true),
                ),
            );
        }
        let radios = vec![
            form.add(
                RadioButton::new("Show &Properties")
                    .bounds(244, 224, 220, 17)
                    .checked(true)
                    .on_select(Msg::FindMode(FindMode::Properties)),
            ),
            form.add(
                RadioButton::new("Show &Messages")
                    .bounds(244, 244, 220, 17)
                    .on_select(Msg::FindMode(FindMode::Messages)),
            ),
        ];
        let check = form.add(
            CheckBox::new("&Hide Spy")
                .bounds(244, 266, 220, 17)
                .on_change(Msg::FindHideSpy),
        );
        let buttons = vec![
            form.add(
                Button::new("OK")
                    .bounds(239, FIND_BUTTON_Y, 75, 23)
                    .default(true)
                    .on_click(Msg::FindOk),
            ),
            form.add(
                Button::new("Cancel")
                    .bounds(322, FIND_BUTTON_Y, 75, 23)
                    .cancel(true)
                    .on_click(Msg::FindClose),
            ),
            form.add(
                Button::new("Help")
                    .bounds(405, FIND_BUTTON_Y, 68, 23)
                    .on_click(Msg::FindHelp),
            ),
        ];
        // The dialog opens with its default button focused, as a Win32 dialog does when its
        // first tab stop is a read-only field: the Handle edit must not blink a caret.
        let ok = buttons[0];
        self.find = Some(FindDialog {
            form: form_id,
            canvas,
            handle: edits[0],
            caption: edits[1],
            class: edits[2],
            style: edits[3],
            rect: edits[4],
            hit: None,
            dragging: false,
            cursor: Point::default(),
            mode: FindMode::Properties,
            labels,
            edits,
            radios,
            check,
            buttons,
        });
        ui.focus(ok);
        self.render_finder(ui);
        self.sync_finder(ui);
    }

    fn close_finder(&mut self, ui: &mut Ui<Msg>) {
        if let Some(find) = self.find.take() {
            ui.close(find.form);
        }
    }

    fn find_ok(&mut self, ui: &mut Ui<Msg>) {
        let Some(find) = self.find.take() else {
            return;
        };
        let hit = find.hit;
        let mode = find.mode;
        ui.close(find.form);
        let Some(hwnd) = hit else {
            self.message = "No window selected".to_owned();
            return;
        };
        self.selected = hwnd;
        match mode {
            FindMode::Properties => self.open_properties(ui, hwnd),
            FindMode::Messages => {
                self.show_child(ui, ChildKind::Messages);
                self.message = format!("Messages for {:08X}", hwnd);
            }
        }
    }

    fn find_mouse(&mut self, ui: &mut Ui<Msg>, event: MouseEvent) {
        let Some(find) = &mut self.find else {
            return;
        };
        match event.kind {
            MouseKind::Down(MouseButton::Left) => {
                if FINDER_BOX.contains(event.position) {
                    find.dragging = true;
                    find.cursor = event.position;
                    find.hit = None;
                    self.sync_finder(ui);
                    self.render_finder(ui);
                }
            }
            MouseKind::Move if find.dragging => {
                find.cursor = event.position;
                let hit = preview_desktop_point(event.position)
                    .and_then(|point| self.model.preview_hit(point))
                    .map(|window| window.hwnd)
                    .or_else(|| {
                        preview_desktop_point(event.position)
                            .filter(|point| {
                                self.model
                                    .window(model::DESKTOP)
                                    .is_some_and(|desktop| desktop.rect.contains(*point))
                            })
                            .map(|_| model::DESKTOP)
                    });
                let changed = hit != find.hit;
                if changed {
                    find.hit = hit;
                }
                if changed {
                    self.sync_finder(ui);
                }
                self.render_finder(ui);
            }
            MouseKind::Up(MouseButton::Left) if find.dragging => {
                find.dragging = false;
                let hit = preview_desktop_point(event.position)
                    .and_then(|point| self.model.preview_hit(point))
                    .map(|window| window.hwnd);
                if hit.is_some() {
                    find.hit = hit;
                }
                self.sync_finder(ui);
                self.render_finder(ui);
            }
            _ => {}
        }
    }

    fn sync_finder(&mut self, ui: &mut Ui<Msg>) {
        let Some(find) = &self.find else {
            return;
        };
        let (handle, caption, class, style, rect) =
            match find.hit.and_then(|hwnd| self.model.window(hwnd)) {
                Some(window) => (
                    window.handle(),
                    window.caption.to_owned(),
                    window.class.to_owned(),
                    format!("{:08X}", window.style),
                    window.rect_text(),
                ),
                None => (
                    String::new(),
                    String::new(),
                    String::new(),
                    String::new(),
                    String::new(),
                ),
            };
        ui[find.handle].set_text(&handle);
        ui[find.caption].set_text(&caption);
        ui[find.class].set_text(&class);
        ui[find.style].set_text(&style);
        ui[find.rect].set_text(&rect);
    }

    fn render_finder(&self, ui: &mut Ui<Msg>) {
        let Some(find) = &self.find else {
            return;
        };
        let canvas = find.canvas;
        let hit = find.hit;
        let dragging = find.dragging;
        let cursor = find.cursor;
        let preview: Vec<(u32, Rect, &'static str)> = self
            .model
            .preview_windows()
            .into_iter()
            .map(|window| (window.hwnd, window.rect, window.caption))
            .collect();
        let scheme = ui.scheme().clone();
        let window_color = scheme.window;
        let text_color = scheme.window_text;
        let frame_color = scheme.window_frame;
        let face = scheme.button_face;
        let caption_color = scheme.active_caption;
        let ink = Color::rgb(0x00_0000);
        let highlight_text = scheme.highlight_text;
        let preview_rect = FIND_PREVIEW;
        let finder_box = FINDER_BOX;
        ui[canvas].draw(move |d| {
            d.fill_rect(preview_rect, window_color);
            d.edge(preview_rect, EdgeStyle::Sunken);
            let inner = preview_rect.inset(2);
            d.push_clip(inner);
            for (_hwnd, rect, caption) in &preview {
                let mapped = map_preview(*rect);
                d.fill_rect(mapped, face);
                d.frame_rect(mapped, frame_color);
                let band = Rect::new(mapped.x + 1, mapped.y + 1, mapped.width - 2, 10);
                if band.width > 0 && band.height > 0 {
                    d.fill_rect(band, caption_color);
                    d.push_clip(band);
                    if mapped.width > 42 {
                        let shown: String =
                            caption.chars().take((mapped.width / 6) as usize).collect();
                        d.text(
                            Point::new(mapped.x + 3, mapped.y + 1),
                            shown,
                            highlight_text,
                        );
                    }
                    d.pop_clip();
                }
            }
            d.pop_clip();
            if let Some(hwnd) = hit
                && let Some((_, rect, _)) =
                    preview.iter().find(|(candidate, _, _)| *candidate == hwnd)
            {
                let mapped = map_preview(*rect);
                // The real tool marks the hovered window with a thick inverted frame.
                for inset in 0..3 {
                    d.frame_rect(mapped.inset(inset), ink);
                }
            }
            d.fill_rect(finder_box, window_color);
            d.edge(finder_box, EdgeStyle::Sunken);
            if !dragging {
                let center = Point::new(
                    finder_box.x + finder_box.width / 2,
                    finder_box.y + finder_box.height / 2,
                );
                crosshair(d, center, 10, text_color);
            } else {
                crosshair(d, cursor, 8, ink);
            }
            d.text(Point::new(72, 20), "Finder Tool", text_color);
            d.text(Point::new(72, 36), "Drag over the preview;", text_color);
            d.text(Point::new(72, 50), "release to choose.", text_color);
        });
    }

    // --- Window Properties ----------------------------------------------------------

    fn open_properties(&mut self, ui: &mut Ui<Msg>, hwnd: u32) {
        let hwnd = if hwnd == 0 { self.selected } else { hwnd };
        let hwnd = if self.model.window(hwnd).is_some() {
            hwnd
        } else {
            EDITOR_FRAME
        };
        if let Some(props) = self.properties.take() {
            ui.close(props.form);
        }
        let window = self.model.window(hwnd).expect("a known window").clone();
        let parent = window
            .parent
            .and_then(|parent| self.model.window(parent))
            .map(|parent| parent.label())
            .unwrap_or_else(|| "(none)".to_owned());
        let process = self.model.process(window.process);
        let process_name = process.map_or("", |process| process.name);
        let module = process.map_or("", |process| process.module);
        let thread = window.thread;
        let child_labels: Vec<String> = self
            .model
            .children(hwnd)
            .map(|child| child.label())
            .collect();
        let styles = DesktopModel::style_names(&window);
        let ex_styles = DesktopModel::ex_style_names(&window);
        let style_text = format!("{:08X}", window.style);
        let rect_text = window.rect_text();
        let handle_text = window.handle();
        let caption_text = window.caption.to_owned();
        let class_text = window.class.to_owned();
        let process_text = format!("{:08X}  {process_name}", window.process);
        let thread_text = format!("{thread:08X}");

        let mut form = ui
            .form()
            .caption(format!("Window Properties - {}", window.handle()))
            .size(470, 420)
            .border(BorderStyle::Dialog)
            .modal(self.main)
            .centered()
            .on_close(Msg::PropertiesClose);
        let form_id = form.id();
        let pages = form.add(
            PageControl::new()
                .bounds(8, 8, 454, 348)
                .on_change(Msg::PropertiesTab),
        );

        let general = form.add_to(pages, TabSheet::new(PROPERTY_TABS[0]));
        let mut general_fields = Vec::new();
        for (index, (caption, value)) in [
            ("Handle:", handle_text),
            ("Caption:", caption_text),
            ("Class:", class_text.clone()),
            ("Style:", style_text),
            ("Rect:", rect_text),
            ("Parent:", parent),
            ("Process:", process_text),
            ("Thread:", thread_text.clone()),
        ]
        .into_iter()
        .enumerate()
        {
            let y = 8 + index as i32 * 35;
            form.add_to(general, Label::new(caption).bounds(10, y, 100, 14));
            general_fields.push(
                form.add_to(
                    general,
                    Edit::new(&value)
                        .bounds(112, y - 3, 330, 20)
                        .read_only(true),
                ),
            );
        }

        let styles_sheet = form.add_to(pages, TabSheet::new(PROPERTY_TABS[1]));
        form.add_to(
            styles_sheet,
            Label::new("Style flags:").bounds(10, 6, 300, 14),
        );
        let style_list = form.add_to(styles_sheet, ListBox::new().bounds(10, 22, 430, 116));
        form.add_to(
            styles_sheet,
            Label::new("Extended style flags:").bounds(10, 144, 300, 14),
        );
        let ex_list = form.add_to(styles_sheet, ListBox::new().bounds(10, 160, 430, 98));
        form.add_to(
            styles_sheet,
            Button::new("&Synchronize")
                .bounds(334, 276, 106, 23)
                .on_click(Msg::PropertiesSync),
        );

        let windows_sheet = form.add_to(pages, TabSheet::new(PROPERTY_TABS[2]));
        form.add_to(
            windows_sheet,
            Label::new("Child windows, in tree order:").bounds(10, 6, 300, 14),
        );
        let window_list = form.add_to(windows_sheet, ListBox::new().bounds(10, 22, 430, 260));

        let class_sheet = form.add_to(pages, TabSheet::new(PROPERTY_TABS[3]));
        form.add_to(
            class_sheet,
            Label::new("Class name:").bounds(10, 8, 100, 14),
        );
        let class_name = form.add_to(
            class_sheet,
            Edit::new(class_text.clone())
                .bounds(112, 5, 320, 20)
                .read_only(true),
        );
        form.add_to(class_sheet, Label::new("Module:").bounds(10, 42, 100, 14));
        let class_module = form.add_to(
            class_sheet,
            Edit::new(module).bounds(112, 39, 320, 20).read_only(true),
        );
        form.add_to(
            class_sheet,
            Label::new("Class styles:").bounds(10, 76, 200, 14),
        );
        let class_styles = form.add_to(class_sheet, ListBox::new().bounds(10, 92, 430, 190));

        let process_sheet = form.add_to(pages, TabSheet::new(PROPERTY_TABS[4]));
        form.add_to(
            process_sheet,
            Label::new("Process name:").bounds(10, 8, 100, 14),
        );
        let process_name_edit = form.add_to(
            process_sheet,
            Edit::new(process_name)
                .bounds(112, 5, 320, 20)
                .read_only(true),
        );
        form.add_to(
            process_sheet,
            Label::new("Process ID:").bounds(10, 42, 100, 14),
        );
        let process_id = form.add_to(
            process_sheet,
            Edit::new(format!("{:08X}", window.process))
                .bounds(112, 39, 320, 20)
                .read_only(true),
        );
        form.add_to(
            process_sheet,
            Label::new("Thread ID:").bounds(10, 76, 100, 14),
        );
        let thread_id = form.add_to(
            process_sheet,
            Edit::new(thread_text)
                .bounds(112, 73, 320, 20)
                .read_only(true),
        );
        form.add_to(
            process_sheet,
            Label::new("Module:").bounds(10, 110, 100, 14),
        );
        form.add_to(
            process_sheet,
            Edit::new(module).bounds(112, 107, 320, 20).read_only(true),
        );

        form.add(
            Button::new("OK")
                .bounds(228, 366, 75, 23)
                .default(true)
                .on_click(Msg::PropertiesClose),
        );
        form.add(
            Button::new("Cancel")
                .bounds(310, 366, 75, 23)
                .cancel(true)
                .on_click(Msg::PropertiesClose),
        );
        form.add(
            Button::new("Help")
                .bounds(392, 366, 68, 23)
                .on_click(Msg::PropertiesHelp),
        );

        ui[style_list].set_items(styles);
        ui[ex_list].set_items(ex_styles);
        ui[window_list].set_items(if child_labels.is_empty() {
            vec!["(no child windows)".to_owned()]
        } else {
            child_labels
        });
        ui[class_styles].set_items(DesktopModel::class_styles(&window));

        self.properties = Some(PropertiesDialog {
            form: form_id,
            pages,
            hwnd,
            general: general_fields,
            styles: style_list,
            ex_styles: ex_list,
            windows: window_list,
            class_name,
            class_module,
            class_styles,
            process_name: process_name_edit,
            process_id,
            thread_id,
        });
        self.selected = hwnd;
        self.message = format!("Window Properties: {}", window.handle());
    }

    fn close_properties(&mut self, ui: &mut Ui<Msg>) {
        if let Some(props) = self.properties.take() {
            ui.close(props.form);
        }
    }

    fn sync_properties(&mut self, ui: &mut Ui<Msg>) {
        let Some(props) = &mut self.properties else {
            return;
        };
        let Some(window) = self.model.window(props.hwnd).cloned() else {
            return;
        };
        let parent = window
            .parent
            .and_then(|parent| self.model.window(parent))
            .map(|parent| parent.label())
            .unwrap_or_else(|| "(none)".to_owned());
        let process = self.model.process(window.process);
        let process_name = process.map_or("", |process| process.name);
        let module = process.map_or("", |process| process.module);
        let values = [
            window.handle(),
            window.caption.to_owned(),
            window.class.to_owned(),
            format!("{:08X}", window.style),
            window.rect_text(),
            parent,
            format!("{:08X}  {process_name}", window.process),
            format!("{:08X}", window.thread),
        ];
        for (handle, value) in props.general.iter().zip(values) {
            ui[*handle].set_text(&value);
        }
        ui[props.styles].set_items(DesktopModel::style_names(&window));
        ui[props.ex_styles].set_items(DesktopModel::ex_style_names(&window));
        let children: Vec<String> = self
            .model
            .children(window.hwnd)
            .map(|child| child.label())
            .collect();
        ui[props.windows].set_items(if children.is_empty() {
            vec!["(no child windows)".to_owned()]
        } else {
            children
        });
        ui[props.class_name].set_text(window.class);
        ui[props.class_module].set_text(module);
        ui[props.class_styles].set_items(DesktopModel::class_styles(&window));
        ui[props.process_name].set_text(process_name);
        ui[props.process_id].set_text(format!("{:08X}", window.process));
        ui[props.thread_id].set_text(format!("{:08X}", window.thread));
    }

    // --- Message Options ------------------------------------------------------------

    fn open_options(&mut self, ui: &mut Ui<Msg>) {
        if let Some(options) = &self.options {
            if ui.form_rect(options.form).is_some() {
                return;
            }
            self.options = None;
        }
        let mut form = ui
            .form()
            .caption("Message Options")
            .size(420, 360)
            .border(BorderStyle::Dialog)
            .modal(self.main)
            .centered()
            .help(true)
            .on_close(Msg::OptionsClose);
        let form_id = form.id();
        let pages = form.add(
            PageControl::new()
                .bounds(8, 8, 404, 292)
                .on_change(Msg::OptionsTab),
        );

        let windows = form.add_to(pages, TabSheet::new("Windows"));
        let all_windows = form.add_to(
            windows,
            RadioButton::new("&All windows")
                .bounds(10, 8, 200, 17)
                .checked(self.option_process.is_none())
                .on_select(Msg::OptionsProcessAll),
        );
        let one_process = form.add_to(
            windows,
            RadioButton::new("Windows in the &selected process")
                .bounds(10, 28, 280, 17)
                .checked(self.option_process.is_some())
                .on_select(Msg::OptionsProcessOnly),
        );
        form.add_to(windows, Label::new("Processes:").bounds(10, 52, 200, 14));
        let process_list = form.add_to(
            windows,
            ListBox::new()
                .bounds(10, 68, 380, 170)
                .on_change(Msg::OptionsProcessPicked),
        );
        let names: Vec<String> = self
            .model
            .processes
            .iter()
            .map(|process| format!("{:08X}  {}", process.id, process.name))
            .collect();

        let messages = form.add_to(pages, TabSheet::new("Messages"));
        form.add_to(
            messages,
            Label::new("Select the message groups to log:").bounds(10, 8, 300, 14),
        );
        let mut group_checks = Vec::new();
        for (index, group) in MessageGroup::ALL.into_iter().enumerate() {
            let column = index % 2;
            let row = index / 2;
            let check = form.add_to(
                messages,
                CheckBox::new(group.caption())
                    .bounds(10 + column as i32 * 190, 28 + row as i32 * 22, 180, 17)
                    .checked(self.groups[group.index()])
                    .on_change(move |on| Msg::OptionsGroup(group, on)),
            );
            group_checks.push((group, check));
        }
        form.add_to(
            messages,
            Button::new("A&ll")
                .bounds(238, 132, 66, 23)
                .on_click(Msg::OptionsGroupsAll(true)),
        );
        form.add_to(
            messages,
            Button::new("&None")
                .bounds(310, 132, 66, 23)
                .on_click(Msg::OptionsGroupsAll(false)),
        );

        let output = form.add_to(pages, TabSheet::new("Output"));
        form.add_to(
            output,
            Label::new("What each logged line shows:").bounds(10, 8, 300, 14),
        );
        form.add_to(
            output,
            CheckBox::new("&Line numbers")
                .bounds(10, 30, 260, 17)
                .checked(self.output_line_numbers)
                .on_change(|on| Msg::OptionsOutput(OutputOption::LineNumbers, on)),
        );
        form.add_to(
            output,
            CheckBox::new("&Raw message parameters")
                .bounds(10, 52, 260, 17)
                .checked(self.output_raw)
                .on_change(|on| Msg::OptionsOutput(OutputOption::RawParams, on)),
        );
        form.add_to(
            output,
            CheckBox::new("&Decoded parameters")
                .bounds(10, 74, 260, 17)
                .checked(self.output_decoded)
                .on_change(|on| Msg::OptionsOutput(OutputOption::DecodedParams, on)),
        );

        form.add(
            Button::new("OK")
                .bounds(176, 308, 75, 23)
                .default(true)
                .on_click(Msg::OptionsClose),
        );
        form.add(
            Button::new("Cancel")
                .bounds(258, 308, 75, 23)
                .cancel(true)
                .on_click(Msg::OptionsClose),
        );
        form.add(
            Button::new("Help")
                .bounds(340, 308, 66, 23)
                .on_click(Msg::OptionsHelp),
        );
        ui[process_list].set_items(names);
        if let Some(row) = self.option_process {
            ui[process_list].set_selected(Some(row));
        }
        self.options = Some(OptionsDialog {
            form: form_id,
            pages,
            groups: group_checks,
            all_windows,
            one_process,
            processes: process_list,
        });
        self.message = "Message Options".to_owned();
    }

    fn close_options(&mut self, ui: &mut Ui<Msg>) {
        if let Some(options) = self.options.take() {
            ui.close(options.form);
        }
    }

    // --- Logging --------------------------------------------------------------------

    fn toggle_logging(&mut self, ui: &mut Ui<Msg>) {
        if let Some(timer) = self.logging_timer.take() {
            ui.kill_timer(timer);
            self.message = "Message logging stopped".to_owned();
        } else {
            self.logging_timer = Some(ui.set_timer(Duration::from_millis(160), Msg::LogTick));
            self.message = "Message logging started".to_owned();
            self.append_messages(ui, 2);
        }
    }

    fn clear_log(&mut self, ui: &mut Ui<Msg>) {
        self.log.clear();
        self.refresh_log(ui);
        self.message = "Message log cleared".to_owned();
    }

    fn seed_log(&mut self, _ui: &mut Ui<Msg>, count: usize) {
        for _ in 0..count {
            if let Some(entry) =
                self.generator
                    .next(&self.model, &self.groups, self.process_filter())
            {
                self.log.push(entry);
            }
        }
    }

    fn append_messages(&mut self, ui: &mut Ui<Msg>, count: usize) {
        for _ in 0..count {
            if let Some(entry) =
                self.generator
                    .next(&self.model, &self.groups, self.process_filter())
            {
                self.log.push(entry);
            }
        }
        if self.log.len() > 500 {
            let excess = self.log.len() - 500;
            self.log.drain(0..excess);
        }
        self.refresh_log(ui);
    }

    fn process_filter(&self) -> Option<u32> {
        self.option_process
            .and_then(|index| self.model.processes.get(index))
            .map(|process| process.id)
    }

    fn refresh_log(&mut self, ui: &mut Ui<Msg>) {
        let Some(memo) = self.log_handle() else {
            return;
        };
        let decoded = self.output_decoded && !self.output_raw;
        let text = self
            .log
            .iter()
            .map(|entry| entry.format(decoded))
            .collect::<Vec<_>>()
            .join("\r\n");
        ui[memo].set_text(text);
        ui[memo].set_line_numbers(self.output_line_numbers);
    }

    fn clear_closed_dialogs(&mut self, ui: &Ui<Msg>) {
        if self
            .find
            .as_ref()
            .is_some_and(|find| ui.form_rect(find.form).is_none())
        {
            self.find = None;
        }
        if self
            .properties
            .as_ref()
            .is_some_and(|props| ui.form_rect(props.form).is_none())
        {
            self.properties = None;
        }
        if self
            .options
            .as_ref()
            .is_some_and(|options| ui.form_rect(options.form).is_none())
        {
            self.options = None;
        }
    }
}

/// Paints a child window's caption: a two-color band, the title and three small buttons.
fn paint_caption(
    ui: &mut Ui<Msg>,
    caption: Handle<Canvas<Msg>>,
    title: &str,
    active: bool,
    width: i32,
) {
    let scheme = ui.scheme().clone();
    let (start, end, text) = if active {
        (
            scheme.active_caption,
            scheme.gradient_active_caption,
            scheme.caption_text,
        )
    } else {
        (
            scheme.inactive_caption,
            scheme.gradient_inactive_caption,
            scheme.inactive_caption_text,
        )
    };
    let width = width.max(60);
    let height = CAPTION_HEIGHT;
    ui[caption].draw(move |d| {
        let bands = 5;
        for band in 0..bands {
            let t = band as f32 / (bands - 1) as f32;
            d.fill_rect(
                Rect::new(0, band * height / bands, width, height / bands + 1),
                mix(start, end, t),
            );
        }
        let shown: String = title.chars().take((width / 7).max(1) as usize).collect();
        d.text(Point::new(4, 4), shown, text);
        let right = width - 4;
        d.line(
            Point::new(right - 34, height - 6),
            Point::new(right - 26, height - 6),
            text,
        );
        d.frame_rect(Rect::new(right - 22, 5, 8, 7), text);
        d.line(Point::new(right - 12, 5), Point::new(right - 5, 12), text);
        d.line(Point::new(right - 5, 5), Point::new(right - 12, 12), text);
    });
}

fn expand_node(ui: &mut Ui<Msg>, tree: Handle<TreeView<Msg>>, node: NodeId, expand: bool) {
    let children = ui[tree]
        .children(node)
        .map(|children| children.to_vec())
        .unwrap_or_default();
    if expand {
        ui[tree].expand(node);
    } else {
        ui[tree].collapse(node);
    }
    for child in children {
        expand_node(ui, tree, child, expand);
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

/// The theme named by `BEVEL_SPY_THEME` or `--theme=<name>`.
fn initial_theme() -> ThemeChoice {
    if let Ok(name) = std::env::var("BEVEL_SPY_THEME")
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
    bevel::run::<Spy>()
}

#[cfg(target_arch = "wasm32")]
fn main() {
    use wasm_bindgen::JsCast;
    let element = web_sys::window()
        .and_then(|window| window.document())
        .and_then(|element| element.get_element_by_id("app"))
        .and_then(|element| element.dyn_into::<web_sys::HtmlElement>().ok())
        .expect("the page has a #app element");
    if let Err(error) = bevel::run_in::<Spy>(element) {
        web_sys::console::error_1(&format!("{error}").into());
    }
}

#[cfg(all(test, not(target_arch = "wasm32")))]
mod tests;

#[cfg(all(test, not(target_arch = "wasm32")))]
mod site;
