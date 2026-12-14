//! The resource model: the project's resources, their editors' data and the `.rc` dump.
//!
//! Everything is plain data owned by the app; the widgets are rebuilt from it whenever the
//! model changes. The resource script is the same model written in the 2002 resource-script
//! shape (dialogs as `DIALOGEX`, menus as `MENU`, string tables, accelerator tables, version
//! blocks), which is what File > Save writes through the in-memory file system.

use bevel::{Color, Key, Modifiers, Rect};

/// The resource kinds the tree groups by, in Resource View order.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Accelerator,
    Dialog,
    Icon,
    Menu,
    StringTable,
    Version,
}

impl Kind {
    pub const ALL: [Kind; 6] = [
        Kind::Accelerator,
        Kind::Dialog,
        Kind::Icon,
        Kind::Menu,
        Kind::StringTable,
        Kind::Version,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Kind::Accelerator => "Accelerator",
            Kind::Dialog => "Dialog",
            Kind::Icon => "Icon",
            Kind::Menu => "Menu",
            Kind::StringTable => "String Table",
            Kind::Version => "Version",
        }
    }
}

/// One item in Resource View.
#[derive(Debug, Clone)]
pub struct Resource {
    pub id: String,
    pub kind: Kind,
    pub value: Value,
}

#[derive(Debug, Clone)]
pub enum Value {
    Dialog(Dialog),
    Strings(Vec<StringRow>),
    Accelerators(Vec<AccelRow>),
    Menu(MenuTree),
    Version(Vec<(String, String)>),
    Icon(Icon),
}

/// A designed dialog, in the surface's form-client coordinates.
#[derive(Debug, Clone)]
pub struct Dialog {
    pub id: String,
    pub caption: String,
    pub width: i32,
    pub height: i32,
    /// `DS_MODALFRAME`'s `WS_SYSMENU` bit: the close button and system menu.
    pub system_menu: bool,
    /// `WS_MINIMIZEBOX`.
    pub minimize_box: bool,
    /// `WS_MAXIMIZEBOX`.
    pub maximize_box: bool,
    /// `DS_CONTEXTHELP`: the caption's "?" button.
    pub context_help: bool,
    pub controls: Vec<Control>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ControlKind {
    Button,
    Edit,
    Static,
    Group,
    Check,
    Radio,
    Combo,
    List,
    Scroll,
    Picture,
}

impl ControlKind {
    pub const PALETTE: [ControlKind; 10] = [
        ControlKind::Button,
        ControlKind::Edit,
        ControlKind::Static,
        ControlKind::Group,
        ControlKind::Check,
        ControlKind::Radio,
        ControlKind::Combo,
        ControlKind::List,
        ControlKind::Scroll,
        ControlKind::Picture,
    ];

    pub fn name(self) -> &'static str {
        match self {
            ControlKind::Button => "Button",
            ControlKind::Edit => "Edit",
            ControlKind::Static => "Static",
            ControlKind::Group => "Group",
            ControlKind::Check => "Check",
            ControlKind::Radio => "Radio",
            ControlKind::Combo => "Combo",
            ControlKind::List => "List",
            ControlKind::Scroll => "Scroll",
            ControlKind::Picture => "Picture",
        }
    }

    /// The resource-script keyword and the class the editor gives a new control.
    pub fn class(self) -> &'static str {
        match self {
            ControlKind::Button => "BUTTON",
            ControlKind::Edit => "EDITTEXT",
            ControlKind::Static => "LTEXT",
            ControlKind::Group => "GROUPBOX",
            ControlKind::Check => "CONTROL",
            ControlKind::Radio => "CONTROL",
            ControlKind::Combo => "COMBOBOX",
            ControlKind::List => "LISTBOX",
            ControlKind::Scroll => "SCROLLBAR",
            ControlKind::Picture => "CONTROL",
        }
    }

    pub fn creation_size(self) -> (i32, i32) {
        match self {
            ControlKind::Button => (75, 23),
            ControlKind::Edit => (121, 21),
            ControlKind::Static => (75, 17),
            ControlKind::Group => (145, 89),
            ControlKind::Check | ControlKind::Radio => (97, 17),
            ControlKind::Combo => (145, 21),
            ControlKind::List => (121, 97),
            ControlKind::Scroll => (17, 97),
            ControlKind::Picture => (32, 32),
        }
    }

    fn default_caption(self) -> &'static str {
        match self {
            ControlKind::Button => "Button",
            ControlKind::Edit => "Edit1",
            ControlKind::Static => "Static",
            ControlKind::Group => "Group",
            ControlKind::Check => "Check Box",
            ControlKind::Radio => "Radio Button",
            ControlKind::Combo => "",
            ControlKind::List => "",
            ControlKind::Scroll => "",
            ControlKind::Picture => "",
        }
    }
}

#[derive(Debug, Clone)]
pub struct Control {
    pub id: String,
    pub kind: ControlKind,
    pub rect: Rect,
    pub caption: String,
    pub visible: bool,
    pub disabled: bool,
    pub tabstop: bool,
    pub group: bool,
    /// The tab order shown by Ctrl+D; lower stops first.
    pub order: i32,
}

impl Control {
    fn new(id: &str, kind: ControlKind, x: i32, y: i32, w: i32, h: i32) -> Self {
        Self {
            id: id.to_owned(),
            kind,
            rect: Rect::new(x, y, w, h),
            caption: kind.default_caption().to_owned(),
            visible: true,
            disabled: false,
            tabstop: true,
            group: false,
            order: 0,
        }
    }

    fn caption(mut self, caption: &str) -> Self {
        self.caption = caption.to_owned();
        self
    }
}

#[derive(Debug, Clone)]
pub struct StringRow {
    /// The resource symbol (`IDS_APP_TITLE`), shown in the ID column.
    pub symbol: String,
    /// The numeric string ID in the Value column.
    pub value: u32,
    pub caption: String,
}

#[derive(Debug, Clone)]
pub struct AccelRow {
    pub id: u32,
    pub modifiers: String,
    pub key: String,
    pub kind: String,
}

/// A menu item in the menu designer. The app's own menu bar is separate: this is the
/// designed `IDR_MAINFRAME` menu, so edits are visible in the document and the dump.
#[derive(Debug, Clone, Default)]
pub struct MenuTree {
    pub nodes: Vec<MenuNode>,
}

#[derive(Debug, Clone)]
pub struct MenuNode {
    pub caption: String,
    pub id: Option<u32>,
    pub children: Vec<MenuNode>,
}

impl MenuNode {
    fn item(caption: &str, id: u32) -> Self {
        Self {
            caption: caption.to_owned(),
            id: Some(id),
            children: Vec::new(),
        }
    }

    fn popup(caption: &str, children: Vec<MenuNode>) -> Self {
        Self {
            caption: caption.to_owned(),
            id: None,
            children,
        }
    }
}

impl MenuTree {
    /// The document's starting menu, a small 2002 file-style menu.
    pub fn demo() -> Self {
        Self {
            nodes: vec![
                MenuNode::popup(
                    "&File",
                    vec![
                        MenuNode::item("&New...", 40001),
                        MenuNode::item("&Open...", 40002),
                        MenuNode::item("&Save", 40003),
                        MenuNode::item("Save &As...", 40004),
                        MenuNode::item("E&xit", 40005),
                    ],
                ),
                MenuNode::popup(
                    "&Edit",
                    vec![
                        MenuNode::item("&Undo", 40010),
                        MenuNode::item("Cu&t", 40011),
                        MenuNode::item("&Copy", 40012),
                        MenuNode::item("&Paste", 40013),
                    ],
                ),
                MenuNode::popup(
                    "&View",
                    vec![
                        MenuNode::item("&Resource View", 40020),
                        MenuNode::item("&Properties", 40021),
                    ],
                ),
                MenuNode::popup("&Help", vec![MenuNode::item("&About...", 40030)]),
            ],
        }
    }

    pub fn nodes_at_mut(&mut self, parent: &[usize]) -> Option<&mut Vec<MenuNode>> {
        let mut nodes = &mut self.nodes;
        for index in parent {
            nodes = &mut nodes.get_mut(*index)?.children;
        }
        Some(nodes)
    }

    /// The caption shown in the document's generated script.
    pub fn dump(&self) -> String {
        let mut text = String::from("IDR_MAINFRAME MENU\nBEGIN\n");
        dump_menu_nodes(&self.nodes, 1, &mut text);
        text.push_str("END\n");
        text
    }
}

fn dump_menu_nodes(nodes: &[MenuNode], indent: usize, text: &mut String) {
    let pad = "    ".repeat(indent);
    for node in nodes {
        if node.children.is_empty() {
            let id = node.id.unwrap_or(0);
            text.push_str(&format!("{pad}MENUITEM \"{}\", {id}\n", node.caption));
        } else {
            text.push_str(&format!("{pad}POPUP \"{}\"\n{pad}BEGIN\n", node.caption));
            dump_menu_nodes(&node.children, indent + 1, text);
            text.push_str(&format!("{pad}END\n"));
        }
    }
}

/// A 32 × 32 icon whose pixels the icon editor paints.
#[derive(Debug, Clone)]
pub struct Icon {
    pub pixels: Vec<Color>,
}

impl Icon {
    pub fn demo() -> Self {
        let mut pixels = vec![Color::new(0, 0, 0, 0); 32 * 32];
        let face = Color::rgb(0x2050a0);
        let light = Color::rgb(0x80b0f0);
        let dark = Color::rgb(0x102860);
        for y in 4..28 {
            for x in 4..28 {
                let edge = x == 4 || y == 4 || x == 27 || y == 27;
                let corner = (x < 7 && y < 7) || (x > 24 && y > 24);
                let color = if edge {
                    dark
                } else if corner {
                    light
                } else {
                    face
                };
                pixels[(y * 32 + x) as usize] = color;
            }
        }
        // An original white diagonal mark, like a page corner.
        for i in 0..12 {
            pixels[((10 + i) * 32 + (8 + i)) as usize] = Color::rgb(0xffffff);
            pixels[((10 + i) * 32 + (9 + i)) as usize] = Color::rgb(0xd0e0ff);
        }
        Self { pixels }
    }

    pub fn pixel(&self, x: i32, y: i32) -> Color {
        self.pixels[(y * 32 + x) as usize]
    }

    pub fn set_pixel(&mut self, x: i32, y: i32, color: Color) {
        if (0..32).contains(&x) && (0..32).contains(&y) {
            self.pixels[(y * 32 + x) as usize] = color;
        }
    }
}

/// The icon palette: sixteen original colours, in two rows of eight.
pub const PALETTE: [Color; 16] = [
    Color::rgb(0x000000),
    Color::rgb(0xffffff),
    Color::rgb(0x800000),
    Color::rgb(0x008000),
    Color::rgb(0x000080),
    Color::rgb(0x808000),
    Color::rgb(0x008080),
    Color::rgb(0x800080),
    Color::rgb(0xc0c0c0),
    Color::rgb(0x808080),
    Color::rgb(0xff0000),
    Color::rgb(0x00ff00),
    Color::rgb(0x0000ff),
    Color::rgb(0xffff00),
    Color::rgb(0x00ffff),
    Color::rgb(0xff00ff),
];

/// The sample project: one resource of each kind plus a second dialog.
pub fn demo() -> Vec<Resource> {
    let about = Dialog {
        id: "IDD_ABOUTBOX".into(),
        caption: "About Project1".into(),
        width: 220,
        height: 120,
        system_menu: true,
        minimize_box: false,
        maximize_box: false,
        context_help: false,
        controls: vec![
            Control::new("IDC_STATIC_ICON", ControlKind::Picture, 12, 12, 32, 32),
            Control::new("IDC_STATIC_TITLE", ControlKind::Static, 56, 12, 150, 14)
                .caption("Bevel Resource"),
            Control::new("IDC_STATIC_VERSION", ControlKind::Static, 56, 30, 150, 12)
                .caption("Version 1.0"),
            Control::new("IDC_STATIC_COPY", ControlKind::Static, 12, 54, 196, 24)
                .caption("An original resource editor."),
            Control::new("IDOK", ControlKind::Button, 84, 92, 50, 16).caption("OK"),
        ],
    };
    let settings = Dialog {
        id: "IDD_SETTINGS".into(),
        caption: "Settings".into(),
        width: 240,
        height: 160,
        system_menu: true,
        minimize_box: false,
        maximize_box: false,
        context_help: false,
        controls: vec![
            Control::new("IDC_STATIC_OPTIONS", ControlKind::Group, 10, 10, 220, 100)
                .caption("Options"),
            Control::new("IDC_CHECK_GRID", ControlKind::Check, 22, 28, 100, 16)
                .caption("Show grid"),
            Control::new("IDC_RADIO_SNAP", ControlKind::Radio, 22, 50, 100, 16)
                .caption("Snap to grid"),
            Control::new("IDC_EDIT_NAME", ControlKind::Edit, 22, 74, 120, 16).caption("Project1"),
            Control::new("IDC_LIST_THEMES", ControlKind::List, 140, 24, 80, 60).caption(""),
            Control::new("IDC_SCROLL_SIZE", ControlKind::Scroll, 222, 24, 16, 60).caption(""),
            Control::new("IDOK", ControlKind::Button, 120, 128, 50, 16).caption("OK"),
            Control::new("IDCANCEL", ControlKind::Button, 176, 128, 50, 16).caption("Cancel"),
        ],
    };
    let mut resources = vec![
        Resource {
            id: "IDR_MAINFRAME".into(),
            kind: Kind::Accelerator,
            value: Value::Accelerators(vec![
                AccelRow {
                    id: 40003,
                    modifiers: "Ctrl".into(),
                    key: "S".into(),
                    kind: "VIRTKEY".into(),
                },
                AccelRow {
                    id: 40002,
                    modifiers: "Ctrl".into(),
                    key: "O".into(),
                    kind: "VIRTKEY".into(),
                },
                AccelRow {
                    id: 40004,
                    modifiers: "Ctrl+Shift".into(),
                    key: "S".into(),
                    kind: "VIRTKEY".into(),
                },
            ]),
        },
        Resource {
            id: "IDD_ABOUTBOX".into(),
            kind: Kind::Dialog,
            value: Value::Dialog(about),
        },
        Resource {
            id: "IDD_SETTINGS".into(),
            kind: Kind::Dialog,
            value: Value::Dialog(settings),
        },
        Resource {
            id: "IDI_APP".into(),
            kind: Kind::Icon,
            value: Value::Icon(Icon::demo()),
        },
        Resource {
            id: "IDR_MAINFRAME".into(),
            kind: Kind::Menu,
            value: Value::Menu(MenuTree::demo()),
        },
        Resource {
            id: "STRINGTABLE".into(),
            kind: Kind::StringTable,
            value: Value::Strings(vec![
                StringRow {
                    symbol: "IDS_APP_TITLE".into(),
                    value: 103,
                    caption: "Bevel Resource Editor".into(),
                },
                StringRow {
                    symbol: "IDS_ABOUT_TEXT".into(),
                    value: 104,
                    caption: "A 2002-era resource editor".into(),
                },
                StringRow {
                    symbol: "IDS_FILE_NAME".into(),
                    value: 105,
                    caption: "Project1.rc".into(),
                },
            ]),
        },
        Resource {
            id: "VS_VERSION_INFO".into(),
            kind: Kind::Version,
            value: Value::Version(vec![
                ("FILEVERSION".into(), "1,0,0,1".into()),
                ("PRODUCTVERSION".into(), "1,0,0,1".into()),
                ("FILEFLAGSMASK".into(), "0x3f".into()),
                ("FILEOS".into(), "0x40004".into()),
                ("FILETYPE".into(), "0x1".into()),
                ("ProductName".into(), "Bevel Resource Editor".into()),
                ("FileDescription".into(), "Bevel Resource Editor".into()),
                ("CompanyName".into(), "Original Software".into()),
                ("LegalCopyright".into(), "MIT".into()),
            ]),
        },
    ];
    for resource in &mut resources {
        if let Value::Dialog(dialog) = &mut resource.value {
            for (order, control) in dialog.controls.iter_mut().enumerate() {
                control.order = order as i32;
            }
        }
    }
    resources
}

/// The resource symbols listed by View > Resource Symbols and used by the dump.
pub fn symbols(resources: &[Resource]) -> Vec<(String, u32)> {
    let mut symbols = vec![
        ("IDOK".to_owned(), 1),
        ("IDCANCEL".to_owned(), 2),
        ("IDC_STATIC".to_owned(), -1i32 as u32),
    ];
    for (index, resource) in resources.iter().enumerate() {
        symbols.push((resource.id.clone(), 100 + index as u32));
        match &resource.value {
            Value::Dialog(dialog) => {
                for (control, control_index) in dialog.controls.iter().zip(0u32..) {
                    if !symbols.iter().any(|(id, _)| id == &control.id) {
                        symbols.push((
                            control.id.clone(),
                            1000 + index as u32 * 100 + control_index,
                        ));
                    }
                }
            }
            Value::Strings(rows) => {
                for row in rows {
                    if let Some(found) = symbols.iter_mut().find(|(id, _)| id == &row.symbol) {
                        found.1 = row.value;
                    } else {
                        symbols.push((row.symbol.clone(), row.value));
                    }
                }
            }
            _ => {}
        }
    }
    symbols.sort_by_key(|symbol| symbol.0.to_lowercase());
    symbols.dedup_by(|a, b| a.0 == b.0);
    symbols
}

/// The complete `.rc` text: a deterministic dump of the model, in the 2002 script shape.
pub fn rc_text(resources: &[Resource]) -> String {
    let mut text = String::from(
        "// Bevel Resource Editor resource script\r\n\
         // Generated from the project's resources; original art and data.\r\n\
         #include \"resource.h\"\r\n",
    );
    for resource in resources {
        text.push_str("\r\n");
        match &resource.value {
            Value::Dialog(dialog) => dump_dialog(dialog, &mut text),
            Value::Strings(rows) => dump_strings(rows, &mut text),
            Value::Accelerators(rows) => dump_accelerators(&resource.id, rows, &mut text),
            Value::Menu(menu) => {
                text.push_str(&menu.dump().replace('\n', "\r\n"));
            }
            Value::Version(rows) => dump_version(&resource.id, rows, &mut text),
            Value::Icon(_) => {
                text.push_str(&format!("{}\r\n", resource.id));
                if resource.id == "IDI_APP" {
                    text.push_str("ICON \"app.ico\"\r\n");
                } else {
                    text.push_str("ICON \"icon.ico\"\r\n");
                }
            }
        }
    }
    text
}

fn dump_dialog(dialog: &Dialog, text: &mut String) {
    text.push_str(&format!(
        "{} DIALOGEX 0, 0, {}, {}\r\n",
        dialog.id, dialog.width, dialog.height
    ));
    let mut style = String::from("STYLE DS_MODALFRAME | WS_POPUP | WS_CAPTION");
    if dialog.system_menu {
        style.push_str(" | WS_SYSMENU");
    }
    if dialog.minimize_box {
        style.push_str(" | WS_MINIMIZEBOX");
    }
    if dialog.maximize_box {
        style.push_str(" | WS_MAXIMIZEBOX");
    }
    if dialog.context_help {
        style.push_str(" | DS_CONTEXTHELP");
    }
    text.push_str(&style);
    text.push_str("\r\n");
    text.push_str(&format!("CAPTION \"{}\"\r\n", dialog.caption));
    text.push_str("FONT 8, \"MS Sans Serif\"\r\nBEGIN\r\n");
    let mut controls: Vec<&Control> = dialog.controls.iter().collect();
    controls.sort_by_key(|control| control.order);
    for control in controls {
        let r = control.rect;
        let flags = dialog_flags(control);
        let keyword = match control.kind {
            ControlKind::Button => "PUSHBUTTON",
            ControlKind::Edit => "EDITTEXT",
            ControlKind::Static => "LTEXT",
            ControlKind::Group => "GROUPBOX",
            ControlKind::Check => "CONTROL",
            ControlKind::Radio => "CONTROL",
            ControlKind::Combo => "COMBOBOX",
            ControlKind::List => "LISTBOX",
            ControlKind::Scroll => "SCROLLBAR",
            ControlKind::Picture => "CONTROL",
        };
        if matches!(
            control.kind,
            ControlKind::Check | ControlKind::Radio | ControlKind::Picture
        ) {
            let class = match control.kind {
                ControlKind::Check => "BUTTON",
                ControlKind::Radio => "BUTTON",
                _ => "STATIC",
            };
            let style = match control.kind {
                ControlKind::Check => format!("BS_AUTOCHECKBOX | {flags}"),
                ControlKind::Radio => format!("BS_AUTORADIOBUTTON | {flags}"),
                _ => format!("SS_ICON | {flags}"),
            };
            text.push_str(&format!(
                "    CONTROL \"{}\", {}, \"{}\", {}, {}, {}, {}, {}\r\n",
                control.caption, control.id, class, style, r.x, r.y, r.width, r.height
            ));
        } else {
            text.push_str(&format!(
                "    {keyword} \"{}\", {}, {}, {}, {}, {}\r\n",
                control.caption, control.id, r.x, r.y, r.width, r.height
            ));
        }
    }
    text.push_str("END\r\n");
}

fn dialog_flags(control: &Control) -> String {
    let mut flags = String::from("WS_CHILD | WS_VISIBLE");
    if control.disabled {
        flags.push_str(" | WS_DISABLED");
    }
    if control.tabstop {
        flags.push_str(" | WS_TABSTOP");
    }
    if control.group {
        flags.push_str(" | WS_GROUP");
    }
    flags
}

fn dump_strings(rows: &[StringRow], text: &mut String) {
    text.push_str("STRINGTABLE\r\nBEGIN\r\n");
    for row in rows {
        text.push_str(&format!(
            "    {} \"{}\"\r\n",
            row.symbol,
            row.caption.replace('"', "\"\"")
        ));
    }
    text.push_str("END\r\n");
}

fn dump_accelerators(id: &str, rows: &[AccelRow], text: &mut String) {
    text.push_str(&format!("{id} ACCELERATORS\r\nBEGIN\r\n"));
    for row in rows {
        let modifiers = if row.modifiers == "None" || row.modifiers.is_empty() {
            String::new()
        } else {
            format!(
                ", {}",
                row.modifiers.to_ascii_uppercase().replace('+', ", ")
            )
        };
        let quoted = if row.key.len() == 1 && row.key.chars().all(|c| c.is_ascii_alphanumeric()) {
            format!("\"{}\"", row.key)
        } else {
            row.key.to_ascii_uppercase()
        };
        text.push_str(&format!(
            "    {quoted}, {}{modifiers}, {}\r\n",
            row.id, row.kind
        ));
    }
    text.push_str("END\r\n");
}

fn dump_version(id: &str, rows: &[(String, String)], text: &mut String) {
    text.push_str(&format!("{id} VERSIONINFO\r\n"));
    for (key, value) in rows {
        match key.as_str() {
            "FILEVERSION" | "PRODUCTVERSION" | "FILEFLAGSMASK" | "FILEOS" | "FILETYPE" => {
                text.push_str(&format!("{key} {value}\r\n"));
            }
            _ => {
                text.push_str("BEGIN\r\n    BLOCK \"StringFileInfo\"\r\n    BEGIN\r\n");
                text.push_str("        BLOCK \"040904b0\"\r\n        BEGIN\r\n");
                break;
            }
        }
    }
    for (key, value) in rows {
        if matches!(
            key.as_str(),
            "FILEVERSION" | "PRODUCTVERSION" | "FILEFLAGSMASK" | "FILEOS" | "FILETYPE"
        ) {
            continue;
        }
        text.push_str(&format!("            VALUE \"{key}\", \"{value}\"\r\n"));
    }
    if rows.iter().any(|(key, _)| {
        !matches!(
            key.as_str(),
            "FILEVERSION" | "PRODUCTVERSION" | "FILEFLAGSMASK" | "FILEOS" | "FILETYPE"
        )
    }) {
        text.push_str("        END\r\n    END\r\nEND\r\n");
    }
}

/// The accelerator columns' text for a captured key. The Modifiers column lists the held
/// modifiers and the Key column the key itself, as the resource editor shows them.
pub fn capture_key(key: &Key, modifiers: Modifiers) -> (String, String) {
    let mut held = Vec::new();
    if modifiers.ctrl {
        held.push("Ctrl");
    }
    if modifiers.shift {
        held.push("Shift");
    }
    if modifiers.alt {
        held.push("Alt");
    }
    let modifier_text = if held.is_empty() {
        "None".to_owned()
    } else {
        held.join("+")
    };
    (modifier_text, key_text(key))
}

pub fn key_text(key: &Key) -> String {
    match key {
        Key::Char(c) => c.to_uppercase().to_string(),
        Key::F(n) => format!("F{n}"),
        Key::Tab => "Tab".into(),
        Key::Enter => "Enter".into(),
        Key::Escape => "Esc".into(),
        Key::Space => "Space".into(),
        Key::Backspace => "Backspace".into(),
        Key::Delete => "Delete".into(),
        Key::Insert => "Insert".into(),
        Key::Left => "Left".into(),
        Key::Right => "Right".into(),
        Key::Up => "Up".into(),
        Key::Down => "Down".into(),
        Key::Home => "Home".into(),
        Key::End => "End".into(),
        Key::PageUp => "PageUp".into(),
        Key::PageDown => "PageDown".into(),
        Key::Other => "Other".into(),
        Key::Shift | Key::Control | Key::Alt | Key::Super | Key::ContextMenu => "None".into(),
        _ => "Other".into(),
    }
}
