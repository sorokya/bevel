//! Bevel Studio: a 2002-era IDE shell built from bevel's existing widgets.
//!
//! The window recreates the *shape* of a classic C++ IDE — menu bar, toolbar, component
//! palette, Object Inspector, form designer, code editor, project tree and message pane —
//! without any product art or product names. It is deliberately a showcase and a gap finder:
//! every pane that the real tools implement as a docked tool window is faked here with
//! ordinary panels, splitters and canvases. `GAPS.md` lists what is missing from bevel.
//!
//! Classic is the default theme; View → Theme switches the whole app to XP or Vista and back,
//! using the same font strikes as the gallery. The form designer is an original [`Canvas`]
//! drawing: the placed controls are stand-ins, not live widgets, so clicking one selects it
//! and the Object Inspector edits its properties. The two code pages are live [`Memo`] widgets
//! with the sample source, a line-number gutter and simple C++ colouring through
//! [`Memo::highlighter`], in the fixed-width bevel Mono face (`GAPS.md`).

mod glyphs;

use bevel::{
    Align, Anchors, Application, Bevel, Canvas, Color, Column, ComboBox, ComboStyle, DockHost,
    DockPanel, DockPanelState, DockSide, DockSizes, Drawing, EdgeStyle, Font, FormId, Handle, Key,
    Label, ListItem, ListView, Memo, Menu, MenuItem, Modifiers, MouseButton, MouseEvent, MouseKind,
    NodeId, PageControl, Panel, Point, PropertyGrid, PropertyId, PropertyRow, ScrollBars, Shortcut,
    Size, Span, StatusBar, StatusPanel, TabSheet, Theme, ToolBar, ToolButton, TreeNode, TreeView,
    Ui, Value,
};

use glyphs::icon;

const FONT: &[u8] = include_bytes!("../../../assets/fonts/wine-ms-sans-serif.bvf");

/// The window's outer size. The snapshot harness and the browser test viewport match it.
pub const WINDOW: (i32, i32) = (1040, 760);

/// Where the designed form sits inside the design surface, and its caption's height.
const FORM_X: i32 = 26;
const FORM_Y: i32 = 20;
const FORM_CAPTION: i32 = 18;

/// The code editor's line-number gutter: old IDE width, and the first text row. The built-in
/// themes all put a Memo's first text line 3 px below its top.
const GUTTER_WIDTH: i32 = 38;
const GUTTER_TEXT_TOP: i32 = 3;

/// The property rows the Object Inspector's Properties page shows, by id.
mod prop {
    use bevel::PropertyId;

    pub const NAME: PropertyId = PropertyId::new(0);
    pub const CAPTION: PropertyId = PropertyId::new(1);
    pub const LEFT: PropertyId = PropertyId::new(2);
    pub const TOP: PropertyId = PropertyId::new(3);
    pub const WIDTH: PropertyId = PropertyId::new(4);
    pub const HEIGHT: PropertyId = PropertyId::new(5);
    pub const ENABLED: PropertyId = PropertyId::new(6);
    pub const VISIBLE: PropertyId = PropertyId::new(7);
    pub const COLOR: PropertyId = PropertyId::new(8);
    pub const FONT: PropertyId = PropertyId::new(9);
    pub const FONT_NAME: PropertyId = PropertyId::new(10);
    pub const FONT_SIZE: PropertyId = PropertyId::new(11);
    pub const FONT_STYLE: PropertyId = PropertyId::new(12);
    pub const ALIGN: PropertyId = PropertyId::new(13);
    pub const CURSOR: PropertyId = PropertyId::new(14);
}

/// The Events page's rows, in order.
const EVENTS: [&str; 7] = [
    "OnClick",
    "OnChange",
    "OnCreate",
    "OnKeyDown",
    "OnMouseDown",
    "OnEnter",
    "OnExit",
];

/// The `Align` property's options, in VCL order.
const ALIGNMENTS: [&str; 6] = [
    "alNone", "alTop", "alBottom", "alLeft", "alRight", "alClient",
];

/// The `Cursor` property's options.
const CURSORS: [&str; 6] = [
    "crDefault",
    "crArrow",
    "crHandPoint",
    "crIBeam",
    "crSizeNS",
    "crSizeWE",
];

/// View menu item indices, for keeping check marks and themes in step.
mod view {
    pub const INSPECTOR: usize = 0;
    pub const PROJECT: usize = 1;
    pub const PALETTE: usize = 2;
    pub const MESSAGES: usize = 3;
    pub const TOOLBARS: usize = 5;
    pub const THEME: usize = 6;
}

/// The themes the studio can wear. Classic is the default.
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
            ThemeChoice::Xp => Theme::xp().expect("the embedded XP theme loads"),
            ThemeChoice::Vista => Theme::vista().expect("the embedded Vista theme loads"),
        }
    }
}

/// What a placed design control is. `Form` is the designed form itself (index 0).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Form,
    Button,
    Edit,
    Label,
    CheckBox,
}

/// One component the inspector can edit.
#[derive(Debug, Clone)]
pub struct Component {
    pub name: String,
    pub caption: String,
    pub kind: Kind,
    pub left: i32,
    pub top: i32,
    pub width: i32,
    pub height: i32,
    pub visible: bool,
    pub enabled: bool,
    pub color: Color,
    pub font_name: String,
    pub font_size: i32,
    pub font_style: Vec<String>,
    pub align: usize,
    pub cursor: usize,
}

impl Component {
    fn new(kind: Kind, name: &str, caption: &str, x: i32, y: i32, w: i32, h: i32) -> Self {
        Self {
            name: name.to_owned(),
            caption: caption.to_owned(),
            kind,
            left: x,
            top: y,
            width: w,
            height: h,
            visible: true,
            enabled: true,
            color: Color::rgb(0x000000),
            font_name: "MS Sans Serif".to_owned(),
            font_size: 8,
            font_style: Vec::new(),
            align: 0,
            cursor: 0,
        }
    }

    /// The rectangle on the design surface, relative to the canvas.
    fn rect(&self) -> bevel::Rect {
        bevel::Rect::new(
            FORM_X + 3 + self.left,
            FORM_Y + FORM_CAPTION + self.top,
            self.width,
            self.height,
        )
    }

    /// What the designer shows for its caption (the `&` mnemonic marker is an editor
    /// convention, not painted text).
    fn display_caption(&self) -> String {
        self.caption.replace('&', "")
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum Msg {
    /// A menu or toolbar command the showcase acknowledges but does not implement.
    Status(&'static str),
    Theme(ThemeChoice),
    Exit,
    About,
    NewUnit,
    Save,
    Run,
    Pause,
    Step,
    Stop,
    ToggleToolbar,
    TogglePalette,
    ToggleInspector,
    ToggleProject,
    ToggleMessages,
    /// A user closed a dock panel.
    DockClose(String),
    /// A user activated a tool panel or document tab.
    DockActivate(String),
    /// A user floated, re-docked or auto-hid a pane.
    DockState(String, bevel::DockPanelState),
    /// Float the active tool pane (View → Float Active Pane).
    FloatActive,
    /// Re-dock the active floating tool pane (View → Dock Active Pane).
    DockActive,
    /// A user changed the dock layout.
    DockLayoutChanged,
    ResetLayout,
    /// The Object Inspector's component box.
    SelectComponent(Option<usize>),
    /// A property edit committed in the Properties grid.
    PropertyChanged(PropertyId, Value),
    /// A new row selected in the Properties grid.
    PropertySelected(PropertyId),
    /// An ellipsis row activated in the Properties grid.
    PropertyActivated(PropertyId),
    /// An event row activated (double-clicked, or Ctrl+Enter).
    EventActivated(PropertyId),
    /// A click on the design surface.
    DesignClick(Point),
    /// A project tree selection.
    Project(Option<NodeId>),
    /// A code pane scrolled from a key, the wheel or its scroll bars.
    EditorScrolled,
    /// A component palette button.
    PaletteClick(&'static str),
}

pub struct Ide {
    form: FormId,
    theme: ThemeChoice,
    toolbar: Handle<ToolBar<Msg>>,
    palette: Handle<PageControl<Msg>>,
    dock: Handle<DockHost<Msg>>,
    inspector_panel: Handle<DockPanel>,
    project_panel: Handle<DockPanel>,
    messages_panel: Handle<DockPanel>,
    form_doc: Handle<DockPanel>,
    cpp_doc: Handle<DockPanel>,
    header_doc: Handle<DockPanel>,
    project: Handle<TreeView<Msg>>,
    messages: Handle<ListView<Msg>>,
    status: Handle<StatusBar>,
    inspector_box: Handle<ComboBox<Msg>>,
    inspector_pages: Handle<PageControl<Msg>>,
    properties: Handle<PropertyGrid<Msg>>,
    events: Handle<PropertyGrid<Msg>>,
    surface: Handle<Canvas<Msg>>,
    code_gutter_cpp: Handle<Canvas<Msg>>,
    code_gutter_h: Handle<Canvas<Msg>>,
    code_cpp: Handle<Memo<Msg>>,
    code_h: Handle<Memo<Msg>>,
    /// What each gutter last drew, for the harness: its first display line and row count.
    gutter_first: [usize; 2],
    gutter_rows: [usize; 2],
    components: Vec<Component>,
    selected: usize,
    output: Vec<[String; 4]>,
    /// The code editor's fixed-width face, when the app found it. Fonts are not part of the
    /// MIT crate; the gutter measures its numbers with the same face.
    mono_font: Option<Font>,
}

/// The theme faces are not part of the MIT `bevel` crate. Native builds read the strikes
/// from `assets/fonts`; the browser embeds them. See `README.md` for the license duty.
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
        dirs.push(PathBuf::from("assets/fonts"));
        dirs.push(PathBuf::from(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../assets/fonts"
        )));
        if let Ok(exe) = std::env::current_exe()
            && let Some(dir) = exe.parent()
        {
            dirs.push(dir.join("assets/fonts"));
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

    /// The code editor's fixed-width face. It is not a theme role: the two code pages name
    /// it per widget with `Memo::font`.
    pub fn mono() -> Option<Font> {
        candidates("bevel-mono.bvf").into_iter().find_map(|path| {
            let bytes = std::fs::read(path).ok()?;
            Font::from_bytes(&bytes).ok()
        })
    }
}

#[cfg(target_arch = "wasm32")]
mod theme_fonts {
    use bevel::Font;

    const XP: &[u8] = include_bytes!("../../../assets/fonts/bevel-xp-sans.bvf");
    const UI: &[u8] = include_bytes!("../../../assets/fonts/bevel-ui-sans.bvf");
    const VISTA: &[u8] = include_bytes!("../../../assets/fonts/bevel-vista-sans.bvf");
    const CAPTION: &[u8] = include_bytes!("../../../assets/fonts/bevel-caption-sans.bvf");
    const MONO: &[u8] = include_bytes!("../../../assets/fonts/bevel-mono.bvf");

    pub fn register<M: Send + 'static>(ui: &mut bevel::Ui<M>) -> Vec<&'static str> {
        for (family, bytes) in [
            ("bevel XP Sans", XP),
            ("bevel UI Sans", UI),
            ("bevel Vista UI Sans", VISTA),
            ("bevel Caption Sans", CAPTION),
        ] {
            ui.set_theme_font(
                family,
                Font::from_bytes(bytes).expect("the bundled strike is valid"),
            );
        }
        Vec::new()
    }

    pub fn mono() -> Option<Font> {
        Font::from_bytes(MONO).ok()
    }
}

/// The component palette's pages and their stand-in buttons. Real palettes have dozens of
/// components per page and scroll arrows; these rows are representative, not exhaustive.
const PALETTE_PAGES: [(&str, &[(&str, usize)]); 6] = [
    (
        "Standard",
        &[
            ("Pointer", icon::POINTER),
            ("Button", icon::BUTTON),
            ("Label", icon::LABEL),
            ("Edit", icon::EDIT),
            ("Memo", icon::MEMO),
            ("CheckBox", icon::CHECK),
            ("RadioButton", icon::RADIO),
            ("GroupBox", icon::GROUP),
            ("Panel", icon::PANEL),
            ("Image", icon::IMAGE),
        ],
    ),
    (
        "Additional",
        &[
            ("Pointer", icon::POINTER),
            ("ListView", icon::LIST),
            ("TreeView", icon::TREE),
            ("PageControl", icon::PAGE),
            ("ComboBox", icon::COMBO),
            ("ScrollBar", icon::SCROLL),
            ("Splitter", icon::SPLITTER),
            ("ProgressBar", icon::PROGRESS),
            ("TrackBar", icon::TRACK),
            ("PopupMenu", icon::POPUP),
            ("MainMenu", icon::MENU),
        ],
    ),
    (
        "Win32",
        &[
            ("Pointer", icon::POINTER),
            ("Form", icon::FORM),
            ("Edit", icon::EDIT),
            ("Button", icon::BUTTON),
            ("CheckBox", icon::CHECK),
            ("ComboBox", icon::COMBO),
            ("ListView", icon::LIST),
            ("TreeView", icon::TREE),
            ("ProgressBar", icon::PROGRESS),
            ("TrackBar", icon::TRACK),
            ("ScrollBar", icon::SCROLL),
        ],
    ),
    (
        "System",
        &[
            ("Pointer", icon::POINTER),
            ("Timer", icon::HELP),
            ("FileListBox", icon::LIST),
            ("DirectoryListBox", icon::FOLDER),
            ("DriveComboBox", icon::COMBO),
            ("MediaPlayer", icon::RUN),
            ("OleContainer", icon::OBJECT),
            ("PaintBox", icon::IMAGE),
            ("PopupMenu", icon::POPUP),
            ("MainMenu", icon::MENU),
            ("Clipboard", icon::PASTE),
        ],
    ),
    (
        "Data Access",
        &[
            ("Pointer", icon::POINTER),
            ("DataSource", icon::OBJECT),
            ("Table", icon::LIST),
            ("Query", icon::LIST),
            ("StoredProc", icon::LIST),
            ("Database", icon::FOLDER),
            ("Session", icon::CLASS),
            ("BatchMove", icon::COPY),
            ("UpdateSQL", icon::EDIT),
            ("FieldDefs", icon::UNIT),
            ("Report", icon::MEMO),
        ],
    ),
    (
        "Dialogs",
        &[
            ("Pointer", icon::POINTER),
            ("OpenDialog", icon::OPEN),
            ("SaveDialog", icon::SAVE),
            ("FontDialog", icon::LABEL),
            ("ColorDialog", icon::IMAGE),
            ("PrintDialog", icon::LIST),
            ("PrinterSetupDialog", icon::OBJECT),
            ("FindDialog", icon::HELP),
            ("ReplaceDialog", icon::EDIT),
            ("PageSetupDialog", icon::UNIT),
            ("PrintSetupDialog", icon::FORM),
        ],
    ),
];

fn palette_toolbar(images: &bevel::ImageList, buttons: &[(&'static str, usize)]) -> ToolBar<Msg> {
    let mut bar = ToolBar::new()
        .flat(true)
        .button_size(28, 28)
        .images(images.clone());
    for (caption, image) in buttons {
        let caption = *caption;
        let image = *image;
        bar = bar.button(
            ToolButton::new(caption)
                .image(image)
                .hint(caption)
                .on_click(move || Msg::PaletteClick(caption)),
        );
    }
    bar
}

fn main_menu(theme: ThemeChoice) -> Menu<Msg> {
    let item = |caption: &str, message: Msg| MenuItem::new(caption).on_click(message);
    let disabled = |caption: &str| MenuItem::new(caption).enabled(false);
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
                .item(
                    item("&New Unit", Msg::NewUnit)
                        .shortcut(Shortcut::ctrl('n'))
                        .default(true),
                )
                .item(item("New &Form", Msg::Status("New Form")))
                .item(item("New &Application", Msg::Status("New Application")))
                .separator()
                .item(item("&Open...", Msg::Status("Open")).shortcut(Shortcut::ctrl('o')))
                .item(item("&Reopen", Msg::Status("Reopen")))
                .separator()
                .item(item("&Save", Msg::Save).shortcut(Shortcut::ctrl('s')))
                .item(item("Save &As...", Msg::Status("Save As")))
                .item(item("Save A&ll", Msg::Status("Save All")))
                .separator()
                .item(item("&Close", Msg::Status("Close")))
                .item(item("Close A&ll", Msg::Status("Close All")))
                .separator()
                .item(item("E&xit", Msg::Exit)),
        )
        .submenu(
            "&Edit",
            Menu::new()
                .item(disabled("&Undo").shortcut(Shortcut::ctrl('z')))
                .item(disabled("&Redo").shortcut(Shortcut::ctrl('y')))
                .separator()
                .item(item("Cu&t", Msg::Status("Cut")).shortcut(Shortcut::ctrl('x')))
                .item(item("&Copy", Msg::Status("Copy")).shortcut(Shortcut::ctrl('c')))
                .item(item("&Paste", Msg::Status("Paste")).shortcut(Shortcut::ctrl('v')))
                .item(item("&Delete", Msg::Status("Delete")).shortcut(Shortcut::key(Key::Delete)))
                .separator()
                .item(item("Select &All", Msg::Status("Select All")).shortcut(Shortcut::ctrl('a')))
                .separator()
                .item(item("Align to &Grid", Msg::Status("Align to Grid")))
                .item(item("Bring to &Front", Msg::Status("Bring to Front")))
                .item(item("Send to &Back", Msg::Status("Send to Back"))),
        )
        .submenu(
            "&Search",
            Menu::new()
                .item(item("&Find...", Msg::Status("Find")).shortcut(Shortcut::ctrl('f')))
                .item(
                    item("Find in &Files...", Msg::Status("Find in Files"))
                        .shortcut(Shortcut::new(Key::F(12), Modifiers::NONE)),
                )
                .item(item("&Replace...", Msg::Status("Replace")).shortcut(Shortcut::ctrl('r')))
                .item(
                    item("Search A&gain", Msg::Status("Search Again"))
                        .shortcut(Shortcut::key(Key::F(3))),
                )
                .separator()
                .item(
                    item("&Go to Line...", Msg::Status("Go to Line")).shortcut(Shortcut::ctrl('g')),
                ),
        )
        .submenu(
            "&View",
            Menu::new()
                .item(
                    MenuItem::new("&Object Inspector")
                        .shortcut(Shortcut::key(Key::F(11)))
                        .checked(true)
                        .on_click(Msg::ToggleInspector),
                )
                .item(
                    MenuItem::new("&Project Manager")
                        .shortcut(Shortcut::new(Key::F(11), Modifiers::CTRL))
                        .checked(true)
                        .on_click(Msg::ToggleProject),
                )
                .item(
                    MenuItem::new("&Component Palette")
                        .checked(true)
                        .on_click(Msg::TogglePalette),
                )
                .item(
                    MenuItem::new("&Messages")
                        .checked(true)
                        .on_click(Msg::ToggleMessages),
                )
                .separator()
                .submenu(
                    "&Toolbars",
                    Menu::new()
                        .item(
                            MenuItem::new("&Main")
                                .checked(true)
                                .on_click(Msg::ToggleToolbar),
                        )
                        .separator()
                        .item(disabled("&Customize...")),
                )
                .submenu(
                    "&Theme",
                    Menu::new()
                        .item(theme_item("&Classic", ThemeChoice::Classic))
                        .item(theme_item("&XP", ThemeChoice::Xp))
                        .item(theme_item("&Vista", ThemeChoice::Vista)),
                )
                .separator()
                .item(item("&Reset Layout", Msg::ResetLayout))
                .item(
                    item("&Float Active Pane", Msg::FloatActive).shortcut(Shortcut::new(
                        Key::Char('f'),
                        Modifiers {
                            ctrl: true,
                            shift: true,
                            ..Modifiers::NONE
                        },
                    )),
                )
                .item(
                    item("&Dock Active Pane", Msg::DockActive).shortcut(Shortcut::new(
                        Key::Char('d'),
                        Modifiers {
                            ctrl: true,
                            shift: true,
                            ..Modifiers::NONE
                        },
                    )),
                )
                .item(item("&Next Tab", Msg::Status("Next Tab")))
                .item(item("&Previous Tab", Msg::Status("Previous Tab"))),
        )
        .submenu(
            "&Project",
            Menu::new()
                .submenu(
                    "&Add to Project",
                    Menu::new()
                        .item(item("&Unit...", Msg::Status("Add Unit")))
                        .item(item("&Form...", Msg::Status("Add Form"))),
                )
                .item(disabled("&Remove from Project"))
                .separator()
                .item(
                    item("&Compile Unit", Msg::Status("Compile Unit"))
                        .shortcut(Shortcut::new(Key::F(9), Modifiers::CTRL)),
                )
                .item(
                    item("&Build Project", Msg::Status("Build Project"))
                        .shortcut(Shortcut::new(Key::F(9), Modifiers::SHIFT)),
                )
                .item(item("&Syntax Check", Msg::Status("Syntax Check")))
                .item(item("&Information", Msg::Status("Project Information"))),
        )
        .submenu(
            "&Run",
            Menu::new()
                .item(item("&Run", Msg::Run).shortcut(Shortcut::key(Key::F(9))))
                .item(disabled("&Pause").shortcut(Shortcut::key(Key::F(9))))
                .separator()
                .item(item("&Step Over", Msg::Step).shortcut(Shortcut::key(Key::F(8))))
                .item(item("&Trace Into", Msg::Step).shortcut(Shortcut::key(Key::F(7))))
                .item(item("Run to &Cursor", Msg::Step).shortcut(Shortcut::key(Key::F(4))))
                .separator()
                .item(item("&Parameters...", Msg::Status("Run Parameters")))
                .item(disabled("Program &Reset")),
        )
        .submenu(
            "&Component",
            Menu::new()
                .item(item("&New Component...", Msg::Status("New Component")))
                .item(item(
                    "&Install Component...",
                    Msg::Status("Install Component"),
                ))
                .item(item(
                    "&Import Component...",
                    Msg::Status("Import Component"),
                ))
                .separator()
                .item(item(
                    "&Configure Palette...",
                    Msg::Status("Configure Palette"),
                )),
        )
        .submenu(
            "&Tools",
            Menu::new()
                .item(item(
                    "&Environment Options...",
                    Msg::Status("Environment Options"),
                ))
                .item(item("&Editor Options...", Msg::Status("Editor Options")))
                .item(item(
                    "&Debugger Options...",
                    Msg::Status("Debugger Options"),
                ))
                .item(item("&Repository...", Msg::Status("Repository")))
                .separator()
                .item(item("&Image Editor", Msg::Status("Image Editor")))
                .item(item("&Database Desktop", Msg::Status("Database Desktop")))
                .item(item("&Grep Search", Msg::Status("Grep Search"))),
        )
        .submenu(
            "&Help",
            Menu::new()
                .item(
                    item("&Contents", Msg::Status("Help Contents"))
                        .shortcut(Shortcut::key(Key::F(1))),
                )
                .item(item("&Keyboard Map", Msg::Status("Keyboard Map")))
                .separator()
                .item(item("&About Bevel Studio", Msg::About)),
        )
}

/// The `.cpp` page of the editor.
const CPP_SOURCE: &[&str] = &[
    "// Unit1.cpp",
    "#include \"studio.h\"",
    "",
    "Form1::Form1(Widget* owner) : Form(owner) {",
    "    Caption = \"Form1\";",
    "    OnCreate = FormCreate;",
    "    Button1 = new Button(this);",
    "    Button1->Caption = \"OK\";",
    "    Button1->OnClick = Button1Click;",
    "}",
    "",
    "void Form1::Button1Click() {",
    "    Message(\"Hello from Bevel Studio.\");",
    "}",
    "",
    "void Form1::FormCreate() {",
    "    Edit1->Text = \"Design me\";",
    "    CheckBox1->Caption = \"Show grid\";",
    "}",
    "",
    "void Form1::Edit1Change() {",
    "    Caption = Edit1->Text;",
    "    Button1->Enabled = Edit1->Text.Length() > 0;",
    "}",
    "",
    "void Form1::CheckBox1Click() {",
    "    Repaint();",
    "}",
    "",
    "void Form1::Label1Click() {",
    "    Message(\"Label1 clicked.\");",
    "}",
    "",
    "void Form1::FormResize() {",
    "    Button1->Left = ClientWidth - Button1->Width - 8;",
    "}",
    "",
    "// The designer draws the form and its controls as an original Canvas",
    "// illustration; the two code pages are live Memo widgets.",
];

/// The `.h` page of the editor.
const HEADER_SOURCE: &[&str] = &[
    "// Unit1.h",
    "#ifndef Unit1H",
    "#define Unit1H",
    "",
    "class Form1 : public Form {",
    "public:",
    "    explicit Form1(Widget* owner);",
    "    void Button1Click();",
    "    void FormCreate();",
    "",
    "private:",
    "    Button*   Button1;",
    "    Edit*     Edit1;",
    "    Label*    Label1;",
    "    CheckBox* CheckBox1;",
    "};",
    "",
    "#endif",
];

/// C++ keyword list for the editor's simple colouring. Not a parser: it covers the sample
/// sources and the common language words, which is all a 2002 editor's basic token pass did.
const CPP_KEYWORDS: &[&str] = &[
    "asm",
    "auto",
    "bool",
    "break",
    "case",
    "catch",
    "char",
    "class",
    "const",
    "continue",
    "default",
    "delete",
    "do",
    "double",
    "else",
    "enum",
    "explicit",
    "extern",
    "false",
    "float",
    "for",
    "friend",
    "goto",
    "if",
    "inline",
    "int",
    "long",
    "namespace",
    "new",
    "operator",
    "private",
    "protected",
    "public",
    "register",
    "return",
    "short",
    "signed",
    "sizeof",
    "static",
    "struct",
    "switch",
    "template",
    "this",
    "throw",
    "true",
    "try",
    "typedef",
    "typename",
    "union",
    "unsigned",
    "using",
    "virtual",
    "void",
    "volatile",
    "while",
];

/// C++Builder 5's default editor colours, as used by the demo: keywords navy and bold,
/// comments green, strings navy. **Derived**, not measured from a capture: CB5's editor
/// defaults are white paper, black text, navy reserved words, green comments and navy
/// strings, with comments italic. bevel has no italic strike, so comments are green only.
const CPP_KEYWORD: Color = Color::rgb(0x000080);
const CPP_COMMENT: Color = Color::rgb(0x008000);
const CPP_STRING: Color = Color::rgb(0x000080);

/// The code pane's highlighter: one logical line at a time, character offsets. It skips
/// identifiers, comments and strings in a single left-to-right pass, so a quote in a
/// comment is not a string and a keyword in a string is not a keyword. Block comments are
/// coloured within one line only (the sample has none that span lines).
fn cpp_highlighter(line: &str, spans: &mut Vec<Span>) {
    let chars: Vec<char> = line.chars().collect();
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        if c == '/' && chars.get(i + 1) == Some(&'/') {
            spans.push(Span::new(i, chars.len(), CPP_COMMENT));
            break;
        }
        if c == '/' && chars.get(i + 1) == Some(&'*') {
            let start = i;
            i += 2;
            while i + 1 < chars.len() && !(chars[i] == '*' && chars[i + 1] == '/') {
                i += 1;
            }
            i = (i + 2).min(chars.len());
            spans.push(Span::new(start, i, CPP_COMMENT));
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
            spans.push(Span::new(start, i.min(chars.len()), CPP_STRING));
            continue;
        }
        if c.is_ascii_alphabetic() || c == '_' {
            let start = i;
            while i < chars.len() && (chars[i].is_ascii_alphanumeric() || chars[i] == '_') {
                i += 1;
            }
            let word: String = chars[start..i].iter().collect();
            if CPP_KEYWORDS.contains(&word.as_str()) {
                spans.push(Span::new(start, i, CPP_KEYWORD).bold());
            }
            continue;
        }
        i += 1;
    }
}

impl Ide {
    fn component_names(&self) -> Vec<String> {
        self.components.iter().map(|c| c.name.clone()).collect()
    }

    fn property_rows(&self) -> Vec<PropertyRow> {
        let c = &self.components[self.selected];
        vec![
            PropertyRow::text("Name", c.name.clone()).id(prop::NAME),
            PropertyRow::text("Caption", c.caption.clone()).id(prop::CAPTION),
            PropertyRow::integer("Left", c.left, 0, 4000).id(prop::LEFT),
            PropertyRow::integer("Top", c.top, 0, 4000).id(prop::TOP),
            PropertyRow::integer("Width", c.width, 8, 4000).id(prop::WIDTH),
            PropertyRow::integer("Height", c.height, 8, 4000).id(prop::HEIGHT),
            PropertyRow::bool("Enabled", c.enabled).id(prop::ENABLED),
            PropertyRow::bool("Visible", c.visible).id(prop::VISIBLE),
            PropertyRow::color("Color", c.color).id(prop::COLOR),
            PropertyRow::ellipsis("Font", c.font_name.clone())
                .id(prop::FONT)
                .child(PropertyRow::text("Name", c.font_name.clone()).id(prop::FONT_NAME))
                .child(PropertyRow::integer("Size", c.font_size, 1, 1638).id(prop::FONT_SIZE))
                .child(PropertyRow::set("Style", c.font_style.clone()).id(prop::FONT_STYLE)),
            PropertyRow::choice("Align", ALIGNMENTS, c.align).id(prop::ALIGN),
            PropertyRow::choice("Cursor", CURSORS, c.cursor).id(prop::CURSOR),
        ]
    }

    fn event_rows(&self) -> Vec<PropertyRow> {
        let (click, change, create) = match self.components[self.selected].kind {
            Kind::Form => ("(none)", "(none)", "FormCreate"),
            Kind::Button => ("Button1Click", "(none)", "(none)"),
            Kind::Edit => ("(none)", "Edit1Change", "(none)"),
            Kind::Label => ("Label1Click", "(none)", "(none)"),
            Kind::CheckBox => ("CheckBox1Click", "CheckBox1Change", "(none)"),
        };
        let values = [
            click, change, create, "(none)", "(none)", "(none)", "(none)",
        ];
        EVENTS
            .iter()
            .zip(values)
            .enumerate()
            .map(|(index, (name, value))| {
                PropertyRow::ellipsis(*name, value).id(PropertyId::new(index as u32))
            })
            .collect()
    }

    /// Rewrites the component box and both inspector pages. The grids keep their selected
    /// row by id and send no message for the programmatic change.
    fn refresh_inspector(&mut self, ui: &mut Ui<Msg>) {
        let names = self.component_names();
        ui[self.inspector_box].set_items(names);
        ui[self.inspector_box].select(Some(self.selected));
        ui[self.properties].set_rows(self.property_rows());
        ui[self.events].set_rows(self.event_rows());
    }

    fn select_component(&mut self, ui: &mut Ui<Msg>, index: usize) {
        if index < self.components.len() && index != self.selected {
            self.selected = index;
            // A new component shows its properties; the Events page is one tab away.
            ui[self.inspector_pages].set_active_page(0);
        }
        self.refresh_inspector(ui);
        ui[self.properties].select(prop::NAME);
        self.redraw_design(ui);
        let name = self.components[self.selected].name.clone();
        ui[self.status].set_text(3, format!("Selected: {name}"));
    }

    /// Applies a value committed in the Properties grid to the selected component.
    fn apply_property(&mut self, ui: &mut Ui<Msg>, id: PropertyId, value: &Value) {
        if self.selected >= self.components.len() {
            return;
        }
        let selected = self.selected;
        let c = &mut self.components[selected];
        match id {
            prop::NAME => {
                if let Some(text) = value.as_text() {
                    c.name = text.trim().to_owned();
                }
            }
            prop::CAPTION => {
                if let Some(text) = value.as_text() {
                    c.caption = text.to_owned();
                }
            }
            prop::LEFT => {
                if let Some(value) = value.as_integer() {
                    c.left = value.max(0);
                }
            }
            prop::TOP => {
                if let Some(value) = value.as_integer() {
                    c.top = value.max(0);
                }
            }
            prop::WIDTH => {
                if let Some(value) = value.as_integer() {
                    c.width = value.max(8);
                }
            }
            prop::HEIGHT => {
                if let Some(value) = value.as_integer() {
                    c.height = value.max(8);
                }
            }
            prop::ENABLED => {
                if let Some(value) = value.as_bool() {
                    c.enabled = value;
                }
            }
            prop::VISIBLE => {
                if let Some(value) = value.as_bool() {
                    c.visible = value;
                }
            }
            prop::COLOR => {
                if let Some(value) = value.as_color() {
                    c.color = value;
                }
            }
            prop::FONT_NAME => {
                if let Some(text) = value.as_text() {
                    c.font_name = text.to_owned();
                }
            }
            prop::FONT_SIZE => {
                if let Some(value) = value.as_integer() {
                    c.font_size = value;
                }
            }
            prop::FONT_STYLE => {
                if let Some(items) = value.as_set() {
                    c.font_style = items.to_vec();
                }
            }
            prop::ALIGN => {
                if let Some(value) = value.as_index() {
                    c.align = value;
                }
            }
            prop::CURSOR => {
                if let Some(value) = value.as_index() {
                    c.cursor = value;
                }
            }
            _ => {}
        }
        self.refresh_inspector(ui);
        self.redraw_design(ui);
        let name = self.components[selected].name.clone();
        let display = ui[self.properties]
            .row_by_id(id)
            .map(|row| row.display_text().to_owned())
            .unwrap_or_default();
        ui[self.status].set_text(3, format!("{name}.{} = {display}", property_label(id)));
    }

    fn show_property(&mut self, ui: &mut Ui<Msg>, id: PropertyId) {
        let name = self.components[self.selected].name.clone();
        ui[self.status].set_text(3, format!("{name}.{}", property_label(id)));
    }

    fn activate_event(&mut self, ui: &mut Ui<Msg>, id: PropertyId) {
        ui[self.status].set_text(3, format!("would create handler for {}", event_name(id)));
    }

    fn log_message(&mut self, ui: &mut Ui<Msg>, kind: &str, text: &str, file: &str, line: &str) {
        self.output.push([
            kind.to_owned(),
            text.to_owned(),
            file.to_owned(),
            line.to_owned(),
        ]);
        let items: Vec<ListItem> = self
            .output
            .iter()
            .map(|[kind, text, file, line]| {
                ListItem::new(kind.clone())
                    .subitem(text.clone())
                    .subitem(file.clone())
                    .subitem(line.clone())
            })
            .collect();
        ui[self.messages].set_items(items);
    }

    /// Repaints the designer's form, dotted grid, placed controls and selection handles.
    fn redraw_design(&self, ui: &mut Ui<Msg>) {
        let scheme = ui.scheme().clone();
        let components = self.components.clone();
        let selected = self.selected;
        let captions: Vec<String> = components.iter().map(Component::display_caption).collect();
        let sizes: Vec<Size> = captions
            .iter()
            .map(|caption| ui.text_size(caption, false))
            .collect();
        ui[self.surface].draw(move |d| {
            let form = &components[0];
            let form_rect =
                bevel::Rect::new(FORM_X, FORM_Y, form.width.max(160), form.height.max(120));
            // The designed window: a raised frame, a caption bar and a white client area.
            let outer = form_rect.inset(-3);
            d.fill_rect(outer.translate(Point::new(2, 2)), scheme.button_dark_shadow);
            d.fill_rect(outer, scheme.button_face);
            d.edge(outer, EdgeStyle::Raised);
            d.fill_rect(
                bevel::Rect::new(form_rect.x, form_rect.y, form_rect.width, FORM_CAPTION),
                scheme.active_caption,
            );
            d.fill_rect(
                bevel::Rect::new(form_rect.x + 1, form_rect.y + 1, form_rect.width - 2, 1),
                scheme.gradient_active_caption,
            );
            d.text(
                Point::new(form_rect.x + 4, form_rect.y + 3),
                captions[0].clone(),
                scheme.caption_text,
            );
            let client = bevel::Rect::new(
                form_rect.x + 3,
                form_rect.y + FORM_CAPTION,
                (form_rect.width - 6).max(1),
                (form_rect.height - FORM_CAPTION - 3).max(1),
            );
            d.fill_rect(client, scheme.window);
            // The dotted design grid, every 8 logical pixels.
            for y in (client.y + 4..client.bottom() - 2).step_by(8) {
                for x in (client.x + 4..client.right() - 2).step_by(8) {
                    d.pixel(Point::new(x, y), scheme.button_shadow);
                }
            }
            if selected == 0 {
                d.frame_rect(client.inset(1), scheme.highlight);
            }

            for (index, component) in components.iter().enumerate().skip(1) {
                if !component.visible {
                    continue;
                }
                let rect = component.rect();
                let text = captions[index].clone();
                let size = sizes[index];
                let text_color = if component.enabled {
                    component.color
                } else {
                    scheme.gray_text
                };
                match component.kind {
                    Kind::Form => {}
                    Kind::Button => {
                        d.fill_rect(rect, scheme.button_face);
                        d.edge(rect, EdgeStyle::Raised);
                        let at = Point::new(
                            rect.x + (rect.width - size.width).max(0) / 2,
                            rect.y + (rect.height - size.height).max(0) / 2,
                        );
                        d.text(at, text, text_color);
                    }
                    Kind::Edit => {
                        d.fill_rect(rect, scheme.window);
                        d.edge(rect, EdgeStyle::Sunken);
                        let at =
                            Point::new(rect.x + 4, rect.y + (rect.height - size.height).max(0) / 2);
                        d.text(at, text, text_color);
                    }
                    Kind::Label => {
                        d.text(Point::new(rect.x, rect.y), text, text_color);
                    }
                    Kind::CheckBox => {
                        let box_y = rect.y + (rect.height - 13).max(0) / 2;
                        let check_box = bevel::Rect::new(rect.x, box_y, 13, 13);
                        d.fill_rect(check_box, scheme.button_face);
                        d.edge(check_box, EdgeStyle::Raised);
                        d.fill_rect(check_box.inset(2), scheme.window);
                        d.line(
                            Point::new(check_box.x + 3, check_box.y + 7),
                            Point::new(check_box.x + 6, check_box.y + 10),
                            scheme.window_text,
                        );
                        d.line(
                            Point::new(check_box.x + 6, check_box.y + 10),
                            Point::new(check_box.x + 10, check_box.y + 3),
                            scheme.window_text,
                        );
                        let at = Point::new(
                            rect.x + 18,
                            rect.y + (rect.height - size.height).max(0) / 2,
                        );
                        d.text(at, text, text_color);
                    }
                }
                if index == selected {
                    draw_handles(d, rect);
                }
            }
        });
    }

    /// Repaints both line-number gutters from each Memo's current scroll position. Called on
    /// the user-action `EditorScrolled` message, a page/theme change and at start-up.
    fn redraw_gutters(&mut self, ui: &mut Ui<Msg>) {
        self.redraw_gutter(ui, 0, self.code_gutter_cpp, self.code_cpp);
        self.redraw_gutter(ui, 1, self.code_gutter_h, self.code_h);
    }

    fn redraw_gutter(
        &mut self,
        ui: &mut Ui<Msg>,
        index: usize,
        gutter: Handle<Canvas<Msg>>,
        memo: Handle<Memo<Msg>>,
    ) {
        let scheme = ui.scheme().clone();
        let first = ui[memo].first_visible_line();
        let line_height = ui[memo].line_height().max(1);
        let visible = ui[memo].visible_lines().max(1) as usize;
        let total = ui[memo].lines().count().max(1);
        // One number for each line the text area shows, never past the document's last line.
        let last = (first + visible - 1).min(total - 1);
        let rows = if first <= last { last - first + 1 } else { 0 };
        self.gutter_first[index] = first;
        self.gutter_rows[index] = rows;
        let digits = total.to_string().len().max(3);
        let mut numbers = Vec::new();
        if first <= last {
            for line in first..=last {
                let number = format!("{:>digits$}", line + 1);
                let width = match &self.mono_font {
                    Some(font) => ui.text_size_with(font, &number, 10, false).width,
                    None => ui.text_size(&number, false).width,
                };
                numbers.push((
                    GUTTER_TEXT_TOP + (line - first) as i32 * line_height,
                    GUTTER_WIDTH - 6 - width,
                    number,
                ));
            }
        }
        ui[gutter].draw(move |d| {
            d.fill_rect(
                bevel::Rect::new(GUTTER_WIDTH - 1, 0, 1, 10_000),
                scheme.button_shadow,
            );
            for (y, x, number) in &numbers {
                d.text(Point::new(*x, *y), number, scheme.gray_text);
            }
        });
    }

    fn apply_theme(&mut self, ui: &mut Ui<Msg>, choice: ThemeChoice) {
        self.theme = choice;
        ui.set_theme(choice.build());
        let scheme = ui.scheme().clone();
        ui[self.surface].set_color(Some(scheme.app_workspace));
        ui[self.code_gutter_cpp].set_color(Some(scheme.window));
        ui[self.code_gutter_h].set_color(Some(scheme.window));
        self.refresh_inspector(ui);
        self.redraw_design(ui);
        self.redraw_gutters(ui);
        self.refresh_theme_menu(ui);
        let text = if choice == ThemeChoice::Classic {
            // The initial status line, so switching back is pixel-identical to a fresh window.
            "Theme: Classic".to_owned()
        } else {
            format!("Theme: {}, scheme: {}", choice.name(), ui.scheme().name)
        };
        ui[self.status].set_text(3, text.clone());
        log::info!(target: "ide", "{text}");
    }

    fn refresh_theme_menu(&self, ui: &mut Ui<Msg>) {
        if let Some(items) = ui
            .menu_mut(self.form)
            .and_then(|menu| menu.items_mut().get_mut(3))
            .and_then(|item| item.submenu_mut())
            .and_then(|view| view.items_mut().get_mut(view::THEME))
            .and_then(|item| item.submenu_mut())
        {
            for (index, item) in items.items_mut().iter_mut().enumerate() {
                item.set_checked(index == self.theme as usize);
            }
        }
    }

    fn set_view_check(ui: &mut Ui<Msg>, form: FormId, item: usize, checked: bool) {
        if let Some(view) = ui
            .menu_mut(form)
            .and_then(|menu| menu.items_mut().get_mut(3))
            .and_then(|item| item.submenu_mut())
            && let Some(entry) = view.items_mut().get_mut(item)
        {
            entry.set_checked(checked);
        }
    }

    fn toggle_toolbar(&mut self, ui: &mut Ui<Msg>) {
        let shown = !ui[self.toolbar].is_visible();
        ui[self.toolbar].set_visible(shown);
        if let Some(main) = ui
            .menu_mut(self.form)
            .and_then(|menu| menu.items_mut().get_mut(3))
            .and_then(|item| item.submenu_mut())
            .and_then(|view| view.items_mut().get_mut(view::TOOLBARS))
            .and_then(|item| item.submenu_mut())
            .and_then(|bar| bar.items_mut().first_mut())
        {
            main.set_checked(shown);
        }
        ui[self.status].set_text(
            3,
            if shown {
                "Toolbar shown"
            } else {
                "Toolbar hidden"
            },
        );
    }

    fn toggle_palette(&mut self, ui: &mut Ui<Msg>) {
        let shown = !ui[self.palette].is_visible();
        ui[self.palette].set_visible(shown);
        Self::set_view_check(ui, self.form, view::PALETTE, shown);
        ui[self.status].set_text(
            3,
            if shown {
                "Palette shown"
            } else {
                "Palette hidden"
            },
        );
    }

    fn toggle_inspector(&mut self, ui: &mut Ui<Msg>) {
        self.toggle_dock_panel(
            ui,
            self.inspector_panel,
            "inspector",
            view::INSPECTOR,
            "Object Inspector",
        );
    }

    fn toggle_project(&mut self, ui: &mut Ui<Msg>) {
        self.toggle_dock_panel(
            ui,
            self.project_panel,
            "project",
            view::PROJECT,
            "Project Manager",
        );
    }

    fn toggle_messages(&mut self, ui: &mut Ui<Msg>) {
        self.toggle_dock_panel(
            ui,
            self.messages_panel,
            "messages",
            view::MESSAGES,
            "Messages",
        );
    }

    fn toggle_dock_panel(
        &mut self,
        ui: &mut Ui<Msg>,
        panel: Handle<DockPanel>,
        id: &str,
        item: usize,
        name: &str,
    ) {
        let closed = ui[self.dock].is_panel_closed(id).unwrap_or(false);
        if closed {
            ui.show_panel(panel);
            ui.activate_panel(panel);
        } else {
            ui.close_panel(panel);
        }
        Self::set_view_check(ui, self.form, item, closed);
        ui[self.status].set_text(
            3,
            if closed {
                format!("{name} shown")
            } else {
                format!("{name} hidden")
            },
        );
    }

    fn refresh_view_checks(&self, ui: &mut Ui<Msg>) {
        for (item, id) in [
            (view::INSPECTOR, "inspector"),
            (view::PROJECT, "project"),
            (view::MESSAGES, "messages"),
        ] {
            let open = !ui[self.dock].is_panel_closed(id).unwrap_or(false);
            Self::set_view_check(ui, self.form, item, open);
        }
    }

    fn reset_layout(&mut self, ui: &mut Ui<Msg>) {
        ui.reset_dock_layout(self.dock);
        self.refresh_view_checks(ui);
        ui[self.status].set_text(3, "Layout reset");
    }

    /// The tool pane `View → Float/Dock Active Pane` acts on.
    fn active_tool_panel(&self, ui: &Ui<Msg>) -> Option<Handle<DockPanel>> {
        match ui[self.dock].active_panel_id()? {
            "inspector" => Some(self.inspector_panel),
            "project" => Some(self.project_panel),
            "messages" => Some(self.messages_panel),
            _ => None,
        }
    }

    /// A floating tool pane, for View → Dock Active Pane.
    fn floating_tool_panel(&self, ui: &Ui<Msg>) -> Option<Handle<DockPanel>> {
        for (id, panel) in [
            ("inspector", self.inspector_panel),
            ("project", self.project_panel),
            ("messages", self.messages_panel),
        ] {
            if ui[self.dock].panel_state(id) == Some(bevel::DockPanelState::Floating) {
                return Some(panel);
            }
        }
        None
    }

    /// Logs the pushpin of every docked tool pane, in window pixels, for `desktop-drive`
    /// (docs/testing.md): with `BEVEL_DOCK_PIN=1` the driver clicks the pin's real centre
    /// instead of guessing the layout. Off by default so the log stays the test's own.
    fn log_dock_pins(&self, ui: &Ui<Msg>) {
        if std::env::var_os("BEVEL_DOCK_PIN").is_none() {
            return;
        }
        for (id, x, y) in dock_pins(ui, self.dock) {
            log::info!(target: "ide", "dock pin {id} {x} {y}");
        }
    }
}

/// Every docked left pane's pushpin centre, in window logical pixels. The active pane of the
/// left zone is the one whose caption (and pin) is drawn, so at most one is returned.
fn dock_pins(ui: &Ui<Msg>, dock: Handle<DockHost<Msg>>) -> Vec<(&'static str, i32, i32)> {
    let Some(host) = ui.widget_rect(dock) else {
        return Vec::new();
    };
    let mut pins = Vec::new();
    for id in ["inspector", "project", "messages"] {
        if ui[dock].panel_state(id) != Some(DockPanelState::Docked)
            || ui[dock].panel_side(id) != Some(DockSide::Left)
        {
            continue;
        }
        let Some(pin) = ui[dock].pin_rect(id) else {
            continue;
        };
        pins.push((
            id,
            host.x + pin.x + pin.width / 2,
            host.y + pin.y + pin.height / 2,
        ));
    }
    pins
}

impl Application for Ide {
    type Message = Msg;

    fn init(ui: &mut Ui<Msg>) -> Self {
        ui.set_font(Font::from_bytes(FONT).expect("the bundled font is valid"));
        let missing_fonts = theme_fonts::register(ui);
        let mono = theme_fonts::mono();
        if !missing_fonts.is_empty() {
            log::warn!(
                "theme fonts not found ({}); falling back to MS Sans Serif (assets/fonts)",
                missing_fonts.join(", ")
            );
        }
        let images = glyphs::images();
        let scheme = ui.scheme().clone();

        let mut form = ui
            .form()
            .caption("Bevel Studio - Project1")
            .size(WINDOW.0, WINDOW.1)
            .menu(main_menu(ThemeChoice::Classic))
            .on_close(Msg::Exit);

        // The main toolbar.
        let toolbar = form.add(
            ToolBar::new()
                .images(images.clone())
                .button(
                    ToolButton::new("New Unit")
                        .image(icon::NEW)
                        .on_click(|| Msg::NewUnit),
                )
                .button(
                    ToolButton::new("Open")
                        .image(icon::OPEN)
                        .on_click(|| Msg::Status("Open")),
                )
                .button(
                    ToolButton::new("Save")
                        .image(icon::SAVE)
                        .on_click(|| Msg::Save),
                )
                .button(
                    ToolButton::new("Save All")
                        .image(icon::SAVE_ALL)
                        .on_click(|| Msg::Status("Save All")),
                )
                .button(ToolButton::separator())
                .button(
                    ToolButton::new("Cut")
                        .image(icon::CUT)
                        .on_click(|| Msg::Status("Cut")),
                )
                .button(
                    ToolButton::new("Copy")
                        .image(icon::COPY)
                        .on_click(|| Msg::Status("Copy")),
                )
                .button(
                    ToolButton::new("Paste")
                        .image(icon::PASTE)
                        .on_click(|| Msg::Status("Paste")),
                )
                .button(ToolButton::separator())
                .button(
                    ToolButton::new("Undo")
                        .image(icon::UNDO)
                        .enabled(false)
                        .on_click(|| Msg::Status("Undo")),
                )
                .button(
                    ToolButton::new("Redo")
                        .image(icon::REDO)
                        .enabled(false)
                        .on_click(|| Msg::Status("Redo")),
                )
                .button(ToolButton::separator())
                .button(
                    ToolButton::new("Run")
                        .image(icon::RUN)
                        .on_click(|| Msg::Run),
                )
                .button(
                    ToolButton::new("Pause")
                        .image(icon::PAUSE)
                        .enabled(false)
                        .on_click(|| Msg::Pause),
                )
                .button(
                    ToolButton::new("Step Over")
                        .image(icon::STEP)
                        .on_click(|| Msg::Step),
                )
                .button(
                    ToolButton::new("Stop")
                        .image(icon::STOP)
                        .enabled(false)
                        .on_click(|| Msg::Stop),
                )
                .button(ToolButton::separator())
                .button(
                    ToolButton::new("Toggle Form/Unit")
                        .image(icon::FORM)
                        .on_click(|| Msg::Status("Toggle Form/Unit")),
                )
                .button(
                    ToolButton::new("View Unit")
                        .image(icon::UNIT)
                        .on_click(|| Msg::Status("View Unit")),
                )
                .button(
                    ToolButton::new("View Object")
                        .image(icon::OBJECT)
                        .on_click(|| Msg::Status("View Object")),
                ),
        );

        // The component palette: a page control with one flat toolbar per category.
        let palette = form.add(PageControl::new().align(Align::Top).bounds(0, 0, 0, 64));
        for (caption, buttons) in PALETTE_PAGES {
            let sheet = form.add_to(palette, TabSheet::new(caption));
            form.add_to(sheet, palette_toolbar(&images, buttons));
        }

        let status = form.add(
            StatusBar::new()
                .panel(StatusPanel::new("Ln 8, Col 1").width(96))
                .panel(StatusPanel::new("Modified").width(68))
                .panel(StatusPanel::new("Insert").width(58))
                .panel(StatusPanel::new("Theme: Classic")),
        );

        // The docking host: the Object Inspector and Project Manager share the left tool
        // zone as bottom tabs, Messages sits at the bottom, and the designer and the two
        // source files are document tabs in the centre.
        let dock = form.add(
            DockHost::new()
                .sizes(DockSizes {
                    left: 270,
                    right: 220,
                    top: 160,
                    bottom: 150,
                })
                .on_close(|id| Msg::DockClose(id.to_owned()))
                .on_activate(|id| Msg::DockActivate(id.to_owned()))
                .on_state_changed(|id, state| Msg::DockState(id.to_owned(), state))
                .on_layout_changed(|| Msg::DockLayoutChanged),
        );

        let (inspector_panel, inspector) = form.ui().dock_tool(
            dock,
            DockPanel::new("Object Inspector").id("inspector"),
            DockSide::Left,
            Panel::new().bevel_outer(Bevel::None),
        );
        let inspector_header = form.add_to(
            inspector,
            Panel::new()
                .bevel_outer(Bevel::None)
                .align(Align::Top)
                .bounds(0, 0, 0, 44),
        );
        form.add_to(inspector_header, Label::new("Object:").bounds(8, 8, 60, 13));
        let inspector_box = form.add_to(
            inspector_header,
            ComboBox::new()
                .style(ComboStyle::DropDownList)
                .bounds(8, 22, 252, 21)
                .anchors(Anchors::LEFT | Anchors::RIGHT)
                .on_change(Msg::SelectComponent),
        );
        let inspector_pages = form.add_to(inspector, PageControl::new().align(Align::Client));
        let properties_sheet = form.add_to(inspector_pages, TabSheet::new("Properties"));
        let properties = form.add_to(
            properties_sheet,
            PropertyGrid::new()
                .name("Properties")
                .align(Align::Client)
                .on_change(Msg::PropertyChanged)
                .on_select(Msg::PropertySelected)
                .on_activate(Msg::PropertyActivated),
        );
        let events_sheet = form.add_to(inspector_pages, TabSheet::new("Events"));
        let events = form.add_to(
            events_sheet,
            PropertyGrid::new()
                .name("Events")
                .align(Align::Client)
                .on_activate(Msg::EventActivated),
        );

        let (project_panel, project) = form.ui().dock_tool(
            dock,
            DockPanel::new("Project Manager").id("project"),
            DockSide::Left,
            TreeView::new()
                .images(images.clone())
                .on_change(Msg::Project),
        );

        let mut messages_view = ListView::new().row_select(true);
        for (caption, width) in [
            ("Type", 70),
            ("Description", 390),
            ("File", 110),
            ("Line", 60),
        ] {
            messages_view = messages_view.column(Column::new(caption).width(width));
        }
        let (messages_panel, messages) = form.ui().dock_tool(
            dock,
            DockPanel::new("Messages").id("messages"),
            DockSide::Bottom,
            messages_view,
        );

        let (form_doc, surface) = form.ui().dock_document(
            dock,
            DockPanel::new("Form1").id("form"),
            Canvas::new()
                .color(scheme.app_workspace)
                .on_mouse(|event| match event {
                    MouseEvent {
                        kind: MouseKind::Down(MouseButton::Left),
                        ..
                    } => Some(Msg::DesignClick(event.position)),
                    _ => None,
                }),
        );

        let (cpp_doc, cpp_page) = form.ui().dock_document(
            dock,
            DockPanel::new("Unit1.cpp").id("cpp"),
            Panel::new().bevel_outer(Bevel::None),
        );
        let mut gutter = Canvas::new()
            .align(Align::Left)
            .bounds(0, 0, GUTTER_WIDTH, 0)
            .color(scheme.window)
            .on_resize(|_| Msg::EditorScrolled);
        if let Some(font) = &mono {
            gutter = gutter.font(font.clone()).font_size(10);
        }
        let code_gutter_cpp = form.add_to(cpp_page, gutter);
        let mut editor = Memo::new(CPP_SOURCE.join("\r\n"))
            .align(Align::Client)
            .word_wrap(false)
            .scroll_bars(ScrollBars::Both)
            .want_tab(true)
            .on_scroll(|| Msg::EditorScrolled)
            .highlighter(cpp_highlighter);
        if let Some(font) = &mono {
            editor = editor.font(font.clone()).font_size(10);
        }
        let code_cpp = form.add_to(cpp_page, editor);

        let (header_doc, header_page) = form.ui().dock_document(
            dock,
            DockPanel::new("Unit1.h").id("header"),
            Panel::new().bevel_outer(Bevel::None),
        );
        let mut gutter = Canvas::new()
            .align(Align::Left)
            .bounds(0, 0, GUTTER_WIDTH, 0)
            .color(scheme.window)
            .on_resize(|_| Msg::EditorScrolled);
        if let Some(font) = &mono {
            gutter = gutter.font(font.clone()).font_size(10);
        }
        let code_gutter_h = form.add_to(header_page, gutter);
        let mut editor = Memo::new(HEADER_SOURCE.join("\r\n"))
            .align(Align::Client)
            .word_wrap(false)
            .scroll_bars(ScrollBars::Both)
            .want_tab(true)
            .on_scroll(|| Msg::EditorScrolled)
            .highlighter(cpp_highlighter);
        if let Some(font) = &mono {
            editor = editor.font(font.clone()).font_size(10);
        }
        let code_h = form.add_to(header_page, editor);

        let form_id = form.id();
        let components = vec![
            Component::new(Kind::Form, "Form1", "Form1", 0, 0, 420, 220),
            Component::new(Kind::Button, "Button1", "&OK", 16, 18, 104, 27),
            Component::new(Kind::Edit, "Edit1", "Design me", 16, 56, 160, 21),
            Component::new(Kind::Label, "Label1", "Name:", 16, 88, 90, 14),
            Component::new(Kind::CheckBox, "CheckBox1", "Show &grid", 16, 108, 130, 17),
        ];
        let output = vec![
            [
                "Build".to_owned(),
                "Compiling Unit1.cpp".to_owned(),
                "Unit1.cpp".to_owned(),
                "1".to_owned(),
            ],
            [
                "Build".to_owned(),
                "Linking Project1.exe".to_owned(),
                "Project1".to_owned(),
                "1".to_owned(),
            ],
            [
                "Hint".to_owned(),
                "Project1.exe built successfully.".to_owned(),
                "Project1".to_owned(),
                "1".to_owned(),
            ],
            [
                "Hint".to_owned(),
                "The designer is a stand-in; the editor is a live Memo.".to_owned(),
                "Unit1.cpp".to_owned(),
                "4".to_owned(),
            ],
        ];

        let mut ide = Ide {
            form: form_id,
            theme: ThemeChoice::Classic,
            toolbar,
            palette,
            dock,
            inspector_panel,
            project_panel,
            messages_panel,
            form_doc,
            cpp_doc,
            header_doc,
            project,
            messages,
            status,
            inspector_box,
            inspector_pages,
            properties,
            events,
            surface,
            code_gutter_cpp,
            code_gutter_h,
            code_cpp,
            code_h,
            gutter_first: [0; 2],
            gutter_rows: [0; 2],
            components,
            selected: 0,
            output,
            mono_font: mono,
        };

        // The project tree: a form and the unit pair, with generic folder/file glyphs.
        let root = TreeNode::new("Project1").key("root").image(icon::FOLDER);
        let root = ui[project].add_root(root);
        let forms = ui[project].add_child(
            root,
            TreeNode::new("Forms").key("forms").image(icon::FOLDER),
        );
        let units = ui[project].add_child(
            root,
            TreeNode::new("Units").key("units").image(icon::FOLDER),
        );
        if let Some(forms) = forms {
            let form_node = ui[project].add_child(
                forms,
                TreeNode::new("Form1")
                    .key("form")
                    .image(icon::FORM)
                    .selected_image(icon::OBJECT),
            );
            if let Some(form_node) = form_node {
                ui[project].select(Some(form_node));
            }
        }
        if let Some(units) = units {
            ui[project].add_child(
                units,
                TreeNode::new("Unit1.cpp").key("cpp").image(icon::CPP),
            );
            ui[project].add_child(
                units,
                TreeNode::new("Unit1.h").key("header").image(icon::HEADER),
            );
        }
        ui[project].expand(root);
        if let Some(forms) = forms {
            ui[project].expand(forms);
        }
        if let Some(units) = units {
            ui[project].expand(units);
        }

        ide.refresh_inspector(ui);
        let messages = ide.output.clone();
        ide.output.clear();
        for [kind, text, file, line] in messages {
            ide.log_message(ui, &kind, &text, &file, &line);
        }
        ide.redraw_design(ui);
        ide.redraw_gutters(ui);
        ide.refresh_theme_menu(ui);
        ide
    }

    fn update(&mut self, message: Msg, ui: &mut Ui<Msg>) {
        // Every message at debug: layout-driven traffic such as the gutter resize sync is
        // not a user action and would otherwise flood the info log (the tests' log filters
        // only enable `ide=info`). The lines tests rely on are logged explicitly below.
        log::debug!(target: "ide", "{message:?}");
        match message {
            Msg::Status(what) => {
                ui[self.status].set_text(3, format!("{what}: not available in the demo"));
            }
            Msg::Theme(choice) => self.apply_theme(ui, choice),
            Msg::Exit => ui.close(self.form),
            Msg::About => {
                let text = format!(
                    "Bevel Studio\nA 2002-era IDE shell built from bevel {} widgets.\n\n\
                     The toolbar glyphs and form designer are original stand-ins; the code \
                     pages are live Memo widgets.",
                    bevel::VERSION
                );
                ui.message_box(
                    self.form,
                    &text,
                    "About Bevel Studio",
                    bevel::MessageIcon::Information,
                    bevel::MessageButtons::Ok,
                    |_| Msg::Status("About"),
                );
            }
            Msg::NewUnit => {
                self.log_message(
                    ui,
                    "Hint",
                    "New Unit: the demo keeps its single Unit1 pair.",
                    "Unit1.cpp",
                    "1",
                );
                ui[self.status].set_text(3, "New Unit");
            }
            Msg::Save => {
                self.log_message(ui, "Hint", "Saved Unit1.cpp and Unit1.h.", "Unit1.cpp", "1");
                ui[self.status].set_text(3, "Saved");
            }
            Msg::Run => {
                self.log_message(ui, "Run", "Project1.exe is running.", "Project1", "1");
                ui[self.status].set_text(3, "Running Project1...");
            }
            Msg::Pause => {
                self.log_message(ui, "Run", "Paused at Unit1.cpp(12).", "Unit1.cpp", "12");
                ui[self.status].set_text(3, "Paused");
            }
            Msg::Step => {
                self.log_message(ui, "Run", "Stepped to Unit1.cpp(13).", "Unit1.cpp", "13");
                ui[self.status].set_text(3, "Stepped");
            }
            Msg::Stop => {
                self.log_message(ui, "Run", "Program reset.", "Project1", "1");
                ui[self.status].set_text(3, "Program reset");
            }
            Msg::ToggleToolbar => self.toggle_toolbar(ui),
            Msg::TogglePalette => self.toggle_palette(ui),
            Msg::ToggleInspector => self.toggle_inspector(ui),
            Msg::ToggleProject => self.toggle_project(ui),
            Msg::ToggleMessages => self.toggle_messages(ui),
            Msg::DockClose(id) => {
                ui[self.status].set_text(3, format!("{id} closed"));
                self.refresh_view_checks(ui);
            }
            Msg::DockActivate(id) => {
                if id == "cpp" || id == "header" {
                    self.redraw_gutters(ui);
                }
                ui[self.status].set_text(3, id);
            }
            Msg::DockState(id, state) => {
                ui[self.status].set_text(3, format!("{id} {}", state.name()));
                log::info!(target: "ide", "dock pane {id}: {}", state.name());
                self.log_dock_pins(ui);
            }
            Msg::FloatActive => {
                if let Some(panel) = self.active_tool_panel(ui) {
                    ui.float(panel, bevel::Rect::new(160, 70, 260, 280));
                    ui[self.status].set_text(3, "Pane floated");
                    log::info!(target: "ide", "Pane floated");
                    if let Some(form) = ui.form_of(panel)
                        && let Some(rect) = ui.form_rect(form)
                    {
                        log::info!(
                            target: "ide",
                            "Pane floated at {},{} {}x{} (outer window rect)",
                            rect.x,
                            rect.y,
                            rect.width,
                            rect.height
                        );
                    }
                }
            }
            Msg::DockActive => {
                if let Some(panel) = self.floating_tool_panel(ui) {
                    ui.redock(panel);
                    ui[self.status].set_text(3, "Pane docked");
                    log::info!(target: "ide", "Pane docked");
                }
            }
            Msg::DockLayoutChanged => {
                #[cfg(not(target_arch = "wasm32"))]
                if std::env::var_os("BEVEL_DUMP_LAYOUT").is_some()
                    && let Some(text) = ui.save_dock_layout(self.dock)
                {
                    log::info!(target: "ide", "dock layout:\n{text}");
                }
                ui[self.status].set_text(3, "Layout changed");
            }
            Msg::ResetLayout => self.reset_layout(ui),
            Msg::SelectComponent(index) => {
                if let Some(index) = index {
                    self.select_component(ui, index);
                }
            }
            Msg::PropertyChanged(id, value) => self.apply_property(ui, id, &value),
            Msg::PropertySelected(id) => self.show_property(ui, id),
            Msg::PropertyActivated(id) => {
                let what = if id == prop::FONT {
                    "would open the font dialog"
                } else {
                    "would open a dialog"
                };
                ui[self.status].set_text(3, what);
            }
            Msg::EventActivated(id) => self.activate_event(ui, id),
            Msg::DesignClick(point) => {
                // Topmost first, as the designer would.
                let hit = self
                    .components
                    .iter()
                    .enumerate()
                    .skip(1)
                    .rev()
                    .find(|(_, component)| component.visible && component.rect().contains(point))
                    .map(|(index, _)| index)
                    .unwrap_or(0);
                self.select_component(ui, hit);
            }
            Msg::Project(node) => {
                // The tree's keys carry the app's own meaning.
                let key = node.and_then(|node| ui[self.project].key(node).map(str::to_owned));
                if let Some(key) = key {
                    match key.as_str() {
                        "form" => {
                            ui.activate_panel(self.form_doc);
                            self.select_component(ui, 0);
                        }
                        "cpp" => {
                            ui.activate_panel(self.cpp_doc);
                            self.redraw_gutters(ui);
                            ui[self.status].set_text(3, "Unit1.cpp");
                        }
                        "header" => {
                            ui.activate_panel(self.header_doc);
                            self.redraw_gutters(ui);
                            ui[self.status].set_text(3, "Unit1.h");
                        }
                        _ => ui[self.status].set_text(3, "Project Manager"),
                    }
                }
            }
            Msg::EditorScrolled => self.redraw_gutters(ui),
            Msg::PaletteClick(name) => {
                ui[self.status].set_text(3, format!("Component palette: {name}"));
            }
        }
    }
}

fn property_label(id: PropertyId) -> &'static str {
    match id {
        prop::NAME => "Name",
        prop::CAPTION => "Caption",
        prop::LEFT => "Left",
        prop::TOP => "Top",
        prop::WIDTH => "Width",
        prop::HEIGHT => "Height",
        prop::ENABLED => "Enabled",
        prop::VISIBLE => "Visible",
        prop::COLOR => "Color",
        prop::FONT => "Font",
        prop::FONT_NAME => "Font.Name",
        prop::FONT_SIZE => "Font.Size",
        prop::FONT_STYLE => "Font.Style",
        prop::ALIGN => "Align",
        prop::CURSOR => "Cursor",
        _ => "Property",
    }
}

fn event_name(id: PropertyId) -> &'static str {
    EVENTS.get(id.get() as usize).copied().unwrap_or("Event")
}

/// Eight small solid black sizing handles: four corners and four edge midpoints, never the
/// centre, so a control's caption stays readable while it is selected.
fn draw_handles(d: &mut Drawing, rect: bevel::Rect) {
    let black = Color::rgb(0x000000);
    let xs = [rect.x, rect.x + rect.width / 2, rect.right() - 1];
    let ys = [rect.y, rect.y + rect.height / 2, rect.bottom() - 1];
    for (x_index, x) in xs.into_iter().enumerate() {
        for (y_index, y) in ys.into_iter().enumerate() {
            if x_index == 1 && y_index == 1 {
                continue;
            }
            d.fill_rect(bevel::Rect::new(x - 2, y - 2, 5, 5), black);
        }
    }
}

#[cfg(not(target_arch = "wasm32"))]
fn main() -> Result<(), bevel::Error> {
    env_logger::Builder::from_env(env_logger::Env::default().default_filter_or("info,wgpu=warn"))
        .init();
    bevel::run::<Ide>()
}

/// Sends `log` output to the browser console.
#[cfg(target_arch = "wasm32")]
struct ConsoleLogger;

#[cfg(target_arch = "wasm32")]
impl log::Log for ConsoleLogger {
    fn enabled(&self, metadata: &log::Metadata<'_>) -> bool {
        metadata.level() <= log::Level::Info
    }

    fn log(&self, record: &log::Record<'_>) {
        if !self.enabled(record.metadata()) {
            return;
        }
        let text = format!("{}: {}", record.target(), record.args()).into();
        match record.level() {
            log::Level::Error => web_sys::console::error_1(&text),
            log::Level::Warn => web_sys::console::warn_1(&text),
            _ => web_sys::console::log_1(&text),
        }
    }

    fn flush(&self) {}
}

#[cfg(target_arch = "wasm32")]
fn main() {
    use wasm_bindgen::JsCast;

    static LOGGER: ConsoleLogger = ConsoleLogger;
    if log::set_logger(&LOGGER).is_ok() {
        log::set_max_level(log::LevelFilter::Info);
    }

    let element = web_sys::window()
        .and_then(|window| window.document())
        .and_then(|document| document.get_element_by_id("app"))
        .and_then(|element| element.dyn_into::<web_sys::HtmlElement>().ok())
        .expect("the page has a #app element");
    if let Err(error) = bevel::run_in::<Ide>(element) {
        web_sys::console::error_1(&format!("{error}").into());
    }
}

#[cfg(all(test, not(target_arch = "wasm32")))]
mod tests;
