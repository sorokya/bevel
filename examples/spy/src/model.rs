//! The fake desktop the inspector browses.
//!
//! Everything here is invented: four processes, five threads and forty-odd windows with
//! original class names and captions, arranged like a small 2002 desktop. The data is fixed so
//! the tree, the finder preview, the property pages and the message log are all deterministic
//! in tests and snapshots.

use bevel::Rect;

/// The desktop window at the root of the tree.
pub const DESKTOP: u32 = 0x0001_0010;
/// The editor frame, the handle the README and the examples use.
pub const EDITOR_FRAME: u32 = 0x000a_01f2;

/// What a window is, for the tree's original 16×16 glyphs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Desktop,
    Frame,
    Client,
    Edit,
    Button,
    Static,
    Toolbar,
    Status,
    Menu,
    Tree,
    ScrollBar,
    Combo,
    Dialog,
    Console,
}

/// One fake window.
#[derive(Debug, Clone)]
pub struct FakeWindow {
    pub hwnd: u32,
    pub parent: Option<u32>,
    pub kind: Kind,
    pub class: &'static str,
    pub caption: &'static str,
    pub style: u32,
    pub ex_style: u32,
    pub rect: Rect,
    pub thread: u32,
    pub process: u32,
    /// The module that registered the class.
    pub module: &'static str,
}

impl FakeWindow {
    /// The tree label: `Window 000A01F2 "Caption" ClassName`.
    pub fn label(&self) -> String {
        format!(
            "Window {:08X} \"{}\" {}",
            self.hwnd, self.caption, self.class
        )
    }

    /// The handle as the fields and log show it.
    pub fn handle(&self) -> String {
        format!("{:08X}", self.hwnd)
    }

    /// The rectangle as Win32's `GetWindowRect` reports it.
    pub fn rect_text(&self) -> String {
        format!(
            "({},{})-({},{}) {}x{}",
            self.rect.x,
            self.rect.y,
            self.rect.right(),
            self.rect.bottom(),
            self.rect.width,
            self.rect.height
        )
    }
}

/// One fake thread.
#[derive(Debug, Clone)]
pub struct FakeThread {
    pub id: u32,
    pub windows: Vec<u32>,
}

/// One fake process.
#[derive(Debug, Clone)]
pub struct FakeProcess {
    pub id: u32,
    pub name: &'static str,
    pub module: &'static str,
    pub threads: Vec<FakeThread>,
}

/// The whole fake desktop.
#[derive(Debug, Clone)]
pub struct DesktopModel {
    pub windows: Vec<FakeWindow>,
    pub processes: Vec<FakeProcess>,
}

/// Win32 style bits the demo names (facts of the platform, not product names).
pub const STYLES: &[(u32, &str)] = &[
    (0x4000_0000, "WS_CHILD"),
    (0x1000_0000, "WS_VISIBLE"),
    (0x0800_0000, "WS_DISABLED"),
    (0x0400_0000, "WS_CLIPSIBLINGS"),
    (0x0200_0000, "WS_CLIPCHILDREN"),
    (0x0100_0000, "WS_MAXIMIZE"),
    (0x2000_0000, "WS_MINIMIZE"),
    (0x0080_0000, "WS_BORDER"),
    (0x00c0_0000, "WS_CAPTION"),
    (0x0008_0000, "WS_SYSMENU"),
    (0x0004_0000, "WS_THICKFRAME"),
    (0x0001_0000, "WS_TABSTOP"),
    (0x0020_0000, "WS_VSCROLL"),
    (0x0010_0000, "WS_HSCROLL"),
    (0x0002_0000, "WS_GROUP"),
];

/// Extended style bits.
pub const EX_STYLES: &[(u32, &str)] = &[
    (0x0004_0000, "WS_EX_APPWINDOW"),
    (0x0001_0000, "WS_EX_CONTROLPARENT"),
    (0x0000_0200, "WS_EX_CLIENTEDGE"),
    (0x0000_0080, "WS_EX_TOOLWINDOW"),
    (0x0000_0040, "WS_EX_MDICHILD"),
    (0x0000_0008, "WS_EX_TOPMOST"),
];

/// Class styles every registered class has; the Class page lists them.
pub const CLASS_STYLES: &[&str] = &[
    "CS_DBLCLKS",
    "CS_HREDRAW",
    "CS_VREDRAW",
    "CS_PARENTDC",
    "CS_OWNDC",
];

impl DesktopModel {
    /// The hand-built demo desktop.
    pub fn new() -> Self {
        let mut windows = Vec::new();
        let mut add = |window: FakeWindow| windows.push(window);

        // The desktop process: the root, its task bar and a couple of panes.
        let d = 0x0000_01a4;
        let dt = 0x0000_01a8;
        let dmod = "deskwin.exe";
        add(win(
            DESKTOP,
            None,
            Kind::Desktop,
            "Desktop",
            "Bevel Desktop",
            0x9000_0000,
            0,
            0,
            0,
            1024,
            768,
            dt,
            d,
            dmod,
        ));
        add(win(
            0x0001_0012,
            Some(DESKTOP),
            Kind::Toolbar,
            "TaskBar",
            "TaskBar",
            0x5004_0000,
            0x0000_0080,
            0,
            740,
            1024,
            28,
            dt,
            d,
            dmod,
        ));
        add(win(
            0x0001_0014,
            Some(0x0001_0012),
            Kind::Static,
            "TrayClock",
            "4:20 PM",
            0x5000_0100,
            0,
            940,
            745,
            70,
            18,
            dt,
            d,
            dmod,
        ));
        add(win(
            0x0001_0016,
            Some(0x0001_0012),
            Kind::Button,
            "StartButton",
            "Start",
            0x5001_0000,
            0,
            2,
            742,
            58,
            24,
            dt,
            d,
            dmod,
        ));
        add(win(
            0x0001_0018,
            Some(DESKTOP),
            Kind::Client,
            "ProgramsPane",
            "Programs",
            0x5000_0000,
            0,
            0,
            0,
            1024,
            740,
            dt,
            d,
            dmod,
        ));
        add(win(
            0x0001_001a,
            Some(0x0001_0018),
            Kind::Static,
            "Wallpaper",
            "Bevel",
            0x5000_0100,
            0,
            0,
            0,
            1024,
            740,
            dt,
            d,
            dmod,
        ));

        // Lumen Editor: a frame with a toolbar, an edit area, a project tree, a status bar,
        // a find dialog and a message box.
        let e = 0x0000_04a0;
        let et = 0x0000_04a4;
        let emod = "lumen.exe";
        add(win(
            EDITOR_FRAME,
            Some(DESKTOP),
            Kind::Frame,
            "LumenFrame",
            "Document1 - Lumen Editor",
            0x00cf_0000,
            0x0004_0000,
            64,
            48,
            700,
            520,
            et,
            e,
            emod,
        ));
        add(win(
            0x000a_01f4,
            Some(EDITOR_FRAME),
            Kind::Client,
            "LumenClient",
            "",
            0x5000_0000,
            0,
            68,
            71,
            692,
            472,
            et,
            e,
            emod,
        ));
        add(win(
            0x000a_01f6,
            Some(0x000a_01f4),
            Kind::Toolbar,
            "LumenToolbar",
            "",
            0x5000_0000,
            0x0000_0000,
            68,
            71,
            692,
            28,
            et,
            e,
            emod,
        ));
        add(win(
            0x000a_01f8,
            Some(0x000a_01f4),
            Kind::Button,
            "LumenButton",
            "Open",
            0x5001_0000,
            0,
            72,
            74,
            24,
            22,
            et,
            e,
            emod,
        ));
        add(win(
            0x000a_01fa,
            Some(0x000a_01f4),
            Kind::Button,
            "LumenButton",
            "Save",
            0x5001_0000,
            0,
            98,
            74,
            24,
            22,
            et,
            e,
            emod,
        ));
        add(win(
            0x000a_01fc,
            Some(0x000a_01f4),
            Kind::Tree,
            "LumenProject",
            "Project",
            0x5000_0000,
            0x0000_0200,
            68,
            99,
            180,
            444,
            et,
            e,
            emod,
        ));
        add(win(
            0x000a_01fe,
            Some(0x000a_01f4),
            Kind::Edit,
            "LumenEdit",
            "untitled.txt",
            0x5031_0044,
            0x0000_0200,
            252,
            99,
            508,
            424,
            et,
            e,
            emod,
        ));
        add(win(
            0x000a_0200,
            Some(0x000a_01f4),
            Kind::Status,
            "LumenStatus",
            "Ready",
            0x5000_0000,
            0,
            68,
            523,
            692,
            20,
            et,
            e,
            emod,
        ));
        add(win(
            0x000a_0202,
            Some(EDITOR_FRAME),
            Kind::Dialog,
            "LumenDialog",
            "Find and Replace",
            0x00c8_00c4,
            0x0001_0000,
            300,
            220,
            380,
            180,
            et,
            e,
            emod,
        ));
        add(win(
            0x000a_0204,
            Some(0x000a_0202),
            Kind::Edit,
            "LumenEdit",
            "draft",
            0x5001_0080,
            0x0000_0200,
            310,
            248,
            360,
            22,
            et,
            e,
            emod,
        ));
        add(win(
            0x000a_0206,
            Some(0x000a_0202),
            Kind::Button,
            "LumenButton",
            "Replace All",
            0x5001_0000,
            0,
            584,
            336,
            96,
            24,
            et,
            e,
            emod,
        ));
        add(win(
            0x000a_0208,
            Some(EDITOR_FRAME),
            Kind::Dialog,
            "LumenDialog",
            "Save changes?",
            0x00c8_0084,
            0x0001_0000,
            280,
            300,
            300,
            140,
            et,
            e,
            emod,
        ));
        add(win(
            0x000a_020a,
            Some(0x000a_0208),
            Kind::Static,
            "LumenStatic",
            "Save changes to untitled.txt?",
            0x5000_0100,
            0,
            294,
            330,
            272,
            32,
            et,
            e,
            emod,
        ));
        add(win(
            0x000a_020c,
            Some(0x000a_0208),
            Kind::Button,
            "LumenButton",
            "Yes",
            0x5001_0000,
            0,
            334,
            392,
            75,
            23,
            et,
            e,
            emod,
        ));
        add(win(
            0x000a_020e,
            Some(0x000a_0208),
            Kind::Button,
            "LumenButton",
            "No",
            0x5001_0000,
            0,
            415,
            392,
            75,
            23,
            et,
            e,
            emod,
        ));

        // A small console host.
        let s = 0x0000_05b0;
        let st = 0x0000_05b4;
        let sb = 0x0000_05b8;
        let smod = "shellwin.exe";
        add(win(
            0x000b_0302,
            Some(DESKTOP),
            Kind::Frame,
            "ShellFrame",
            "Shell Window",
            0x00cf_0000,
            0,
            420,
            300,
            420,
            300,
            st,
            s,
            smod,
        ));
        add(win(
            0x000b_0304,
            Some(0x000b_0302),
            Kind::Client,
            "ShellClient",
            "",
            0x4000_0000,
            0,
            424,
            323,
            412,
            252,
            st,
            s,
            smod,
        ));
        add(win(
            0x000b_0306,
            Some(0x000b_0304),
            Kind::Console,
            "ShellConsole",
            "Command output",
            0x5020_0044,
            0x0000_0200,
            424,
            323,
            392,
            252,
            st,
            s,
            smod,
        ));
        add(win(
            0x000b_0308,
            Some(0x000b_0304),
            Kind::ScrollBar,
            "ShellScroll",
            "",
            0x5000_0000,
            0,
            816,
            323,
            20,
            252,
            st,
            s,
            smod,
        ));
        add(win(
            0x000b_030a,
            Some(0x000b_0302),
            Kind::Status,
            "ShellStatus",
            "0:00",
            0x5000_0000,
            0,
            424,
            575,
            412,
            20,
            st,
            s,
            smod,
        ));
        add(win(
            0x000b_030c,
            Some(0x000b_0302),
            Kind::Menu,
            "ShellMenu",
            "",
            0x5000_0000,
            0,
            424,
            300,
            412,
            20,
            st,
            sb,
            smod,
        ));
        add(win(
            0x000b_030e,
            Some(DESKTOP),
            Kind::Combo,
            "ShellLaunch",
            "Shell Window",
            0x5021_0043,
            0,
            80,
            744,
            150,
            22,
            st,
            s,
            smod,
        ));
        add(win(
            0x000b_0310,
            Some(0x000b_030e),
            Kind::Static,
            "Tooltip",
            "Shell Window",
            0x5000_0000,
            0x0000_0080,
            82,
            746,
            146,
            18,
            st,
            s,
            smod,
        ));

        // The calculator-like tool: a display, sixteen buttons and a menu.
        let c = 0x0000_06c0;
        let ct = 0x0000_06c4;
        let cmod = "figure.exe";
        add(win(
            0x000c_0402,
            Some(DESKTOP),
            Kind::Frame,
            "FigureFrame",
            "Figure Calculator",
            0x00cf_0000,
            0,
            740,
            380,
            220,
            280,
            ct,
            c,
            cmod,
        ));
        add(win(
            0x000c_0404,
            Some(0x000c_0402),
            Kind::Menu,
            "FigureMenu",
            "",
            0x5000_0000,
            0,
            744,
            400,
            212,
            20,
            ct,
            c,
            cmod,
        ));
        add(win(
            0x000c_0406,
            Some(0x000c_0402),
            Kind::Edit,
            "FigureDisplay",
            "0.",
            0x5001_0080,
            0x0000_0200,
            748,
            424,
            204,
            28,
            ct,
            c,
            cmod,
        ));
        add(win(
            0x000c_0408,
            Some(0x000c_0402),
            Kind::Static,
            "FigureStatic",
            "Memory: 0",
            0x5000_0100,
            0,
            748,
            458,
            100,
            16,
            ct,
            c,
            cmod,
        ));
        let buttons = [
            ("7", 748, 480),
            ("8", 799, 480),
            ("9", 850, 480),
            ("/", 901, 480),
            ("4", 748, 510),
            ("5", 799, 510),
            ("6", 850, 510),
            ("*", 901, 510),
            ("1", 748, 540),
            ("2", 799, 540),
            ("3", 850, 540),
            ("-", 901, 540),
            ("0", 748, 570),
            (".", 799, 570),
            ("=", 850, 570),
            ("+", 901, 570),
        ];
        for (index, (caption, x, y)) in buttons.iter().enumerate() {
            add(win(
                0x000c_0410 + index as u32 * 2,
                Some(0x000c_0402),
                Kind::Button,
                "FigureButton",
                caption,
                0x5001_0000,
                0,
                *x,
                *y,
                45,
                25,
                ct,
                c,
                cmod,
            ));
        }

        // The process list is derived from the windows' thread and process ids.
        let process_data = [
            (d, "Bevel Desktop", dmod),
            (e, "Lumen Editor", emod),
            (s, "Shell Window", smod),
            (c, "Figure Calculator", cmod),
        ];
        let processes = process_data
            .iter()
            .map(|(id, name, module)| {
                let mut threads: Vec<FakeThread> = Vec::new();
                for window in windows.iter().filter(|window| window.process == *id) {
                    match threads.iter_mut().find(|thread| thread.id == window.thread) {
                        Some(thread) => thread.windows.push(window.hwnd),
                        None => threads.push(FakeThread {
                            id: window.thread,
                            windows: vec![window.hwnd],
                        }),
                    }
                }
                FakeProcess {
                    id: *id,
                    name,
                    module,
                    threads,
                }
            })
            .collect();

        Self { windows, processes }
    }

    pub fn window(&self, hwnd: u32) -> Option<&FakeWindow> {
        self.windows.iter().find(|window| window.hwnd == hwnd)
    }

    pub fn index_of(&self, hwnd: u32) -> Option<usize> {
        self.windows.iter().position(|window| window.hwnd == hwnd)
    }

    /// Direct children in creation order.
    pub fn children(&self, hwnd: u32) -> impl Iterator<Item = &FakeWindow> {
        self.windows
            .iter()
            .filter(move |window| window.parent == Some(hwnd))
    }

    pub fn process(&self, id: u32) -> Option<&FakeProcess> {
        self.processes.iter().find(|process| process.id == id)
    }

    pub fn thread(&self, id: u32) -> Option<(&FakeProcess, &FakeThread)> {
        self.processes.iter().find_map(|process| {
            process
                .threads
                .iter()
                .find(|thread| thread.id == id)
                .map(|thread| (process, thread))
        })
    }

    /// The style names set on `window`, in the order Win32 documents them.
    pub fn style_names(window: &FakeWindow) -> Vec<String> {
        STYLES
            .iter()
            .filter(|(bit, _)| window.style & bit != 0)
            .map(|(_, name)| format!("{name}  0x{:08X}", window.style))
            .collect()
    }

    pub fn ex_style_names(window: &FakeWindow) -> Vec<String> {
        EX_STYLES
            .iter()
            .filter(|(bit, _)| window.ex_style & bit != 0)
            .map(|(_, name)| format!("{name}  0x{:08X}", window.ex_style))
            .collect()
    }

    /// The class styles the window's class was registered with. The demo varies the set a
    /// little by kind so the Class page is not the same four lines everywhere.
    pub fn class_styles(window: &FakeWindow) -> Vec<String> {
        let mut styles: Vec<&str> = CLASS_STYLES.to_vec();
        match window.kind {
            Kind::Button | Kind::Edit | Kind::Combo => styles.push("CS_SAVEBITS"),
            Kind::Frame | Kind::Dialog => styles.push("CS_DROPSHADOW"),
            _ => {}
        }
        styles.into_iter().map(str::to_owned).collect()
    }

    /// The top-level windows the finder's preview draws, in z order (last is on top).
    pub fn preview_windows(&self) -> Vec<&FakeWindow> {
        self.windows
            .iter()
            .filter(|window| window.parent == Some(DESKTOP) && window.kind == Kind::Frame)
            .collect()
    }

    /// The deepest previewed frame under a point in desktop coordinates.
    pub fn preview_hit(&self, point: bevel::Point) -> Option<&FakeWindow> {
        self.preview_windows()
            .into_iter()
            .rev()
            .find(|window| window.rect.contains(point))
    }
}

#[allow(clippy::too_many_arguments)]
fn win(
    hwnd: u32,
    parent: Option<u32>,
    kind: Kind,
    class: &'static str,
    caption: &'static str,
    style: u32,
    ex_style: u32,
    x: i32,
    y: i32,
    width: i32,
    height: i32,
    thread: u32,
    process: u32,
    module: &'static str,
) -> FakeWindow {
    FakeWindow {
        hwnd,
        parent,
        kind,
        class,
        caption,
        style,
        ex_style,
        rect: Rect::new(x, y, width, height),
        thread,
        process,
        module,
    }
}

/// One group of logged messages, as the Message Options dialog lists them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MessageGroup {
    Dde,
    Clipboard,
    Mouse,
    Keyboard,
    NonClient,
    Window,
    System,
    Timer,
}

impl MessageGroup {
    pub const ALL: [MessageGroup; 8] = [
        MessageGroup::Dde,
        MessageGroup::Clipboard,
        MessageGroup::Mouse,
        MessageGroup::Keyboard,
        MessageGroup::NonClient,
        MessageGroup::Window,
        MessageGroup::System,
        MessageGroup::Timer,
    ];

    pub fn caption(self) -> &'static str {
        match self {
            MessageGroup::Dde => "DDE",
            MessageGroup::Clipboard => "Clipboard",
            MessageGroup::Mouse => "Mouse",
            MessageGroup::Keyboard => "Keyboard",
            MessageGroup::NonClient => "Non-Client",
            MessageGroup::Window => "Window",
            MessageGroup::System => "System",
            MessageGroup::Timer => "Timer",
        }
    }

    pub fn index(self) -> usize {
        MessageGroup::ALL
            .iter()
            .position(|group| *group == self)
            .expect("a listed group")
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Param {
    Keys,
    X,
    Y,
    VirtualKey,
    CharCode,
    Hwnd,
    Width,
    Height,
    Timer,
    Format,
    Count,
    HitCode,
}

impl Param {
    fn name(self) -> &'static str {
        match self {
            Param::Keys => "fwKeys",
            Param::X => "xPos",
            Param::Y => "yPos",
            Param::VirtualKey => "vKey",
            Param::CharCode => "chChar",
            Param::Hwnd => "hwnd",
            Param::Width => "cx",
            Param::Height => "cy",
            Param::Timer => "idTimer",
            Param::Format => "wFormat",
            Param::Count => "count",
            Param::HitCode => "code",
        }
    }

    /// `true` when the value reads better in hex.
    fn hex(self) -> bool {
        matches!(
            self,
            Param::Keys | Param::VirtualKey | Param::CharCode | Param::Hwnd | Param::Format
        )
    }

    fn range(self) -> (u32, u32) {
        match self {
            Param::Keys => (0, 0x0009),
            Param::X => (0, 900),
            Param::Y => (0, 700),
            Param::VirtualKey => (0x20, 0x5a),
            Param::CharCode => (0x20, 0x7a),
            Param::Hwnd => (0x0001_0000, 0x000c_0500),
            Param::Width => (0, 900),
            Param::Height => (0, 700),
            Param::Timer => (0, 12),
            Param::Format => (1, 0x0010),
            Param::Count => (0, 24),
            Param::HitCode => (1, 0x0012),
        }
    }
}

/// One logged message.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LogEntry {
    pub sequence: u32,
    pub hwnd: u32,
    pub delivery: char,
    pub name: &'static str,
    pub values: [u32; 3],
    pub params: [Option<Param>; 3],
    pub group: MessageGroup,
}

impl LogEntry {
    /// The log line. `decoded` names the parameters; otherwise they are a hex dump.
    pub fn format(&self, decoded: bool) -> String {
        let mut line = format!(
            "<{:05}> {:08X} {} {}",
            self.sequence, self.hwnd, self.delivery, self.name
        );
        for (value, param) in self.values.iter().zip(self.params) {
            let Some(param) = param else {
                break;
            };
            match decoded {
                true if param.hex() => {
                    line.push_str(&format!(" {}:{:04X}", param.name(), value));
                }
                true => {
                    line.push_str(&format!(" {}:{}", param.name(), value));
                }
                false => line.push_str(&format!(" {value:04X}")),
            }
        }
        line
    }
}

struct MessageDef {
    name: &'static str,
    group: MessageGroup,
    params: &'static [Param],
    /// How it usually arrives: P posted, S sent, R returned.
    delivery: char,
}

const MESSAGES: &[MessageDef] = &[
    MessageDef {
        name: "WM_MOUSEMOVE",
        group: MessageGroup::Mouse,
        params: &[Param::Keys, Param::X, Param::Y],
        delivery: 'P',
    },
    MessageDef {
        name: "WM_LBUTTONDOWN",
        group: MessageGroup::Mouse,
        params: &[Param::Keys, Param::X, Param::Y],
        delivery: 'P',
    },
    MessageDef {
        name: "WM_LBUTTONUP",
        group: MessageGroup::Mouse,
        params: &[Param::Keys, Param::X, Param::Y],
        delivery: 'P',
    },
    MessageDef {
        name: "WM_RBUTTONDOWN",
        group: MessageGroup::Mouse,
        params: &[Param::Keys, Param::X, Param::Y],
        delivery: 'P',
    },
    MessageDef {
        name: "WM_KEYDOWN",
        group: MessageGroup::Keyboard,
        params: &[Param::VirtualKey],
        delivery: 'P',
    },
    MessageDef {
        name: "WM_KEYUP",
        group: MessageGroup::Keyboard,
        params: &[Param::VirtualKey],
        delivery: 'P',
    },
    MessageDef {
        name: "WM_CHAR",
        group: MessageGroup::Keyboard,
        params: &[Param::CharCode],
        delivery: 'P',
    },
    MessageDef {
        name: "WM_NCHITTEST",
        group: MessageGroup::NonClient,
        params: &[Param::X, Param::Y],
        delivery: 'R',
    },
    MessageDef {
        name: "WM_NCPAINT",
        group: MessageGroup::NonClient,
        params: &[Param::Hwnd],
        delivery: 'S',
    },
    MessageDef {
        name: "WM_PAINT",
        group: MessageGroup::Window,
        params: &[Param::Hwnd],
        delivery: 'S',
    },
    MessageDef {
        name: "WM_SIZE",
        group: MessageGroup::Window,
        params: &[Param::HitCode, Param::Width, Param::Height],
        delivery: 'S',
    },
    MessageDef {
        name: "WM_SETFOCUS",
        group: MessageGroup::Window,
        params: &[Param::Hwnd],
        delivery: 'S',
    },
    MessageDef {
        name: "WM_CLOSE",
        group: MessageGroup::Window,
        params: &[],
        delivery: 'S',
    },
    MessageDef {
        name: "WM_TIMER",
        group: MessageGroup::Timer,
        params: &[Param::Timer],
        delivery: 'P',
    },
    MessageDef {
        name: "WM_CLIPBOARDUPDATE",
        group: MessageGroup::Clipboard,
        params: &[],
        delivery: 'P',
    },
    MessageDef {
        name: "WM_DDE_INITIATE",
        group: MessageGroup::Dde,
        params: &[Param::Hwnd, Param::Format],
        delivery: 'S',
    },
    MessageDef {
        name: "WM_DDE_ACK",
        group: MessageGroup::Dde,
        params: &[Param::Hwnd, Param::Format],
        delivery: 'P',
    },
    MessageDef {
        name: "WM_SYSCOMMAND",
        group: MessageGroup::System,
        params: &[Param::HitCode],
        delivery: 'S',
    },
    MessageDef {
        name: "WM_SETTINGCHANGE",
        group: MessageGroup::System,
        params: &[Param::Count],
        delivery: 'P',
    },
    MessageDef {
        name: "WM_DISPLAYCHANGE",
        group: MessageGroup::System,
        params: &[Param::Width, Param::Height],
        delivery: 'P',
    },
];

/// The deterministic message generator behind the log. A small xorshift keeps it dependency
/// free and identical on every platform.
#[derive(Debug, Clone)]
pub struct MessageGenerator {
    state: u64,
    sequence: u32,
}

impl MessageGenerator {
    pub fn new(seed: u64) -> Self {
        Self {
            state: seed | 1,
            sequence: 0,
        }
    }

    fn next_u64(&mut self) -> u64 {
        let mut x = self.state;
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        self.state = x;
        x
    }

    fn below(&mut self, bound: u32) -> u32 {
        (self.next_u64() % u64::from(bound.max(1))) as u32
    }

    /// The next entry the enabled groups and optional process allow, or `None` when the
    /// filter hides everything.
    pub fn next(
        &mut self,
        model: &DesktopModel,
        groups: &[bool; 8],
        process: Option<u32>,
    ) -> Option<LogEntry> {
        let candidates: Vec<usize> = MESSAGES
            .iter()
            .enumerate()
            .filter(|(_, def)| groups[def.group.index()])
            .map(|(index, _)| index)
            .collect();
        if candidates.is_empty() {
            return None;
        }
        let windows: Vec<&FakeWindow> = model
            .windows
            .iter()
            .filter(|window| process.is_none_or(|id| window.process == id))
            .collect();
        if windows.is_empty() {
            return None;
        }
        let pick = self.below(candidates.len() as u32) as usize;
        let def = &MESSAGES[candidates[pick]];
        let window = windows[self.below(windows.len() as u32) as usize];
        let mut values = [0; 3];
        let mut params = [None; 3];
        for (index, param) in def.params.iter().enumerate().take(3) {
            let (low, high) = param.range();
            values[index] = low + self.below(high - low + 1);
            params[index] = Some(*param);
        }
        // A few messages come back as sent, and a few return a result.
        let delivery = match self.below(16) {
            0 => 'R',
            1..=3 => 'S',
            _ => def.delivery,
        };
        self.sequence = (self.sequence + 1) % 100_000;
        Some(LogEntry {
            sequence: self.sequence.max(1),
            hwnd: window.hwnd,
            delivery,
            name: def.name,
            values,
            params,
            group: def.group,
        })
    }
}
