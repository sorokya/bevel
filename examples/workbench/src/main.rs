//! Bevel Workbench: a 2002-era .NET-style IDE shell built from bevel's widgets.
//!
//! The window recreates the *shape* of Visual Studio .NET 2002 — flat menus and toolbars, an
//! auto-hidden Toolbox and Server Explorer on the left, a Start Page and C# designer/code
//! documents in the center, a tabbed Solution Explorer and Class View above a categorized
//! Properties window on the right, and Output, Task List and Find Results 1 at the bottom —
//! without any product art or product names. It is deliberately a showcase and a gap finder:
//! `README.md` records the measurements behind the layout and the demo's limits.
//!
//! The toolbar glyphs and Start Page are original drawings. The form designer is a real
//! [`DesignSurface`] hosting VS.NET-style white handles, a component tray and Toolbox-armed
//! creation; its controls are live bevel widgets painted at design size. The code pages are
//! live widgets (a [`Memo`] with a line-number gutter, the fixed-width bevel Mono face and C#
//! coloring). Classic is the default theme; View → Theme switches the window to XP or Vista
//! and back.

mod browser;
mod command_window;
#[path = "../../shared/cpu.rs"]
mod cpu;
mod debug;
mod disasm;
mod dynamic_help;
#[path = "../../shared/eval.rs"]
mod eval;
mod find_files;
mod glyphs;
mod layout_tools;
mod macro_explorer;
mod new_project;
mod options;
#[path = "../../shared/outline.rs"]
mod outline;
mod quick_watch;
mod server_explorer;
mod solution;

#[path = "../../shared/check.rs"]
mod check;
#[path = "../../shared/search.rs"]
mod search;

use bevel::{
    FileDialog, FileDialogAction, FileDialogOptions, FileDialogResult, FileFilter, FileSystem,
    FileView, FindAction, FindDialog, FindDialogOptions, FindDirection, FindRequest,
    MemoryFileSystem, MessageButtons, MessageIcon, find_next, replace_all,
};

use std::time::Duration;

use bevel::{
    Align, Anchors, Application, Bevel, Button, Canvas, CheckBox, Color, Column, ComboBox,
    ComboStyle, CommandBarStyle, CompletionContext, CompletionItem, CompletionKind,
    CompletionStyle, CompletionTrigger, Decoration, DecorationStyle, DesignEvent, DesignId,
    DesignItem, DesignKeyboard, DesignSurface, DirtyMarker, DockHost, DockLayout, DockPanel,
    DockPanelState, DockSide, DockSizes, EdgeStyle, Edit, Font, FontChoice, FormId, Grid,
    GridColumn, Handle, ImageList, Key, Label, ListBox, ListItem, ListView, Memo, Menu, MenuItem,
    MenuPreviewEvent, Modifiers, MouseButton, MouseEvent, MouseKind, NodeId, Panel, Point,
    PropertyGrid, PropertyId, PropertyRow, Rect, ScrollBars, ScrollBox, Shortcut, Signature,
    SignatureContext, Size, Span, StatusBar, StatusPanel, Theme, TimerId, ToolBand,
    ToolBandCommand, ToolBandCustomizeResult, ToolBandLayout, ToolBar, ToolButton, TreeNode,
    TreeView, Ui, Value,
};

use check::{Diagnostic, Severity};
use find_files::{FindFilesDialog, FindFilesState, LookIn};
use quick_watch::{QuickWatchAction, QuickWatchDialog, WatchRow};

use dynamic_help::{HelpMsg, HelpSystem, HelpWindow};
use new_project::{Mode as NewItemMode, NewProjectAction, NewProjectDialog};
use options::{OptionsAction, OptionsDialog, WorkbenchOptionsState};
use solution::{
    AddReferenceDialog, ProjectCommand as SolutionCommand, ReferenceAction, SolutionFile,
    SolutionModel,
};

use glyphs::icon;

#[path = "../../shared/app_icons.rs"]
mod app_icons;

const FONT: &[u8] = include_bytes!("../../../assets/fonts/wine-ms-sans-serif.bvf");

/// The window's outer size. The snapshot harness and the browser test viewport match it.
pub const WINDOW: (i32, i32) = (1120, 760);

/// The right column's width (Solution Explorer above, Properties below).
const RIGHT_WIDTH: i32 = 288;

/// The Start Page's fixed hit rectangles, in canvas coordinates: (x, y, width, height, key).
const START_HITS: [(i32, i32, i32, i32, &str); 13] = [
    (212, 196, 400, 22, "project"),
    (212, 220, 400, 22, "project2"),
    (212, 246, 110, 24, "open"),
    (330, 246, 110, 24, "new"),
    (14, 128, 160, 18, "link:Get Started"),
    (14, 150, 160, 18, "link:What's New"),
    (14, 172, 160, 18, "link:Online Community"),
    (14, 194, 160, 18, "link:Headlines"),
    (14, 216, 160, 18, "link:Search Online"),
    (14, 238, 160, 18, "link:Downloads"),
    (14, 260, 160, 18, "link:XML Web Services"),
    (14, 282, 160, 18, "link:Web Hosting"),
    (14, 304, 160, 18, "link:My Profile"),
];

/// The property rows the Properties window shows, by id.
mod prop {
    use bevel::PropertyId;

    pub const NAME: PropertyId = PropertyId::new(0);
    pub const LOCKED: PropertyId = PropertyId::new(1);
    pub const GENERATE_MEMBER: PropertyId = PropertyId::new(2);
    pub const LOCATION: PropertyId = PropertyId::new(3);
    pub const X: PropertyId = PropertyId::new(4);
    pub const Y: PropertyId = PropertyId::new(5);
    pub const SIZE: PropertyId = PropertyId::new(6);
    pub const WIDTH: PropertyId = PropertyId::new(7);
    pub const HEIGHT: PropertyId = PropertyId::new(8);
    pub const BACK_COLOR: PropertyId = PropertyId::new(9);
    pub const BORDER: PropertyId = PropertyId::new(10);
    pub const FONT: PropertyId = PropertyId::new(11);
    pub const FONT_NAME: PropertyId = PropertyId::new(12);
    pub const FONT_SIZE: PropertyId = PropertyId::new(13);
    pub const FONT_STYLE: PropertyId = PropertyId::new(14);
    pub const FORE_COLOR: PropertyId = PropertyId::new(15);
    pub const TEXT: PropertyId = PropertyId::new(16);
    pub const ENABLED: PropertyId = PropertyId::new(17);
    pub const VISIBLE: PropertyId = PropertyId::new(18);
    pub const TAB_INDEX: PropertyId = PropertyId::new(19);
    pub const DOCK: PropertyId = PropertyId::new(20);
    pub const DATA_BINDINGS: PropertyId = PropertyId::new(21);
    pub const TAG: PropertyId = PropertyId::new(22);
    // The selected menu item's rows (a separate range from the component rows).
    pub const MENU_TEXT: PropertyId = PropertyId::new(40);
    pub const MENU_NAME: PropertyId = PropertyId::new(41);
    pub const MENU_CHECKED: PropertyId = PropertyId::new(42);
    pub const MENU_ENABLED: PropertyId = PropertyId::new(43);
    pub const MENU_SHORTCUT: PropertyId = PropertyId::new(44);
    pub const MENU_VISIBLE: PropertyId = PropertyId::new(45);
    // A Class View member's read-only attributes.
    pub const CLASS_NAME: PropertyId = PropertyId::new(60);
    pub const CLASS_ACCESS: PropertyId = PropertyId::new(61);
    pub const CLASS_TYPE: PropertyId = PropertyId::new(62);
    pub const CLASS_LINE: PropertyId = PropertyId::new(63);
    // A Solution Explorer file's read-only attributes.
    pub const FILE_ACTION: PropertyId = PropertyId::new(70);
    pub const FILE_TOOL: PropertyId = PropertyId::new(71);
    pub const FILE_NAME: PropertyId = PropertyId::new(72);
    pub const FILE_PATH: PropertyId = PropertyId::new(73);
}

/// Edit menu item indices (separators count), for Undo/Redo/Delete state.
mod edit {
    pub const MENU: usize = 1;
    pub const UNDO: usize = 0;
    pub const REDO: usize = 1;
    pub const DELETE: usize = 6;
}

/// View menu item indices, for keeping check marks in step.
mod view {
    pub const TOOLBOX: usize = 0;
    pub const SERVER: usize = 1;
    pub const SOLUTION: usize = 2;
    pub const CLASS: usize = 3;
    pub const PROPERTIES: usize = 4;
    pub const OUTPUT: usize = 5;
    pub const TASK: usize = 6;
    pub const FIND: usize = 7;
    pub const TOOLBARS: usize = 10;
    pub const THEME: usize = 11;
    pub const TAB_ORDER: usize = 12;
}

const BORDERS: [&str; 3] = ["None", "FixedSingle", "Fixed3D"];
const DOCKS: [&str; 6] = ["None", "Top", "Bottom", "Left", "Right", "Fill"];

/// The component model before a change, for the demo's app-side undo stack.
#[derive(Debug, Clone)]
struct Snapshot {
    components: Vec<Component>,
    selected: u32,
}

/// The themes the workbench can wear. Classic is the default.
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

/// How the Class View orders a type's members.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ClassSort {
    /// Bases and Interfaces first, then members grouped by kind (VS.NET's default).
    Type,
    /// Members in alphabetical order.
    Alphabetic,
    /// Members under Public/Protected/Private group nodes.
    Access,
}

impl ClassSort {
    fn name(self) -> &'static str {
        match self {
            ClassSort::Type => "Sort By Type",
            ClassSort::Alphabetic => "Alphabetically",
            ClassSort::Access => "By Access",
        }
    }
}

/// The Class View member whose read-only attributes the Properties window shows.
#[derive(Clone)]
struct ClassSelection {
    owner: String,
    name: String,
    kind: outline::Kind,
    access: outline::Access,
    type_name: String,
    line: usize,
}

/// The Object Browser's widgets, created the first time the document is opened.
struct ObjectBrowser {
    doc: Handle<DockPanel>,
    browse: Handle<ComboBox<Msg>>,
    tree: Handle<TreeView<Msg>>,
    members: Handle<ListView<Msg>>,
    description: Handle<Memo<Msg>>,
}

/// The modal Find Symbol dialog's widgets.
struct FindSymbolDialog {
    form: FormId,
    what: Handle<ComboBox<Msg>>,
    look_in: Handle<ComboBox<Msg>>,
    match_case: Handle<CheckBox<Msg>>,
    whole_word: Handle<CheckBox<Msg>>,
}

/// How long after the last keystroke the C# outline rescans.
const OUTLINE_DELAY: Duration = Duration::from_millis(250);

/// What a placed design control is. `Form` is the designed form itself (index 0).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Form,
    Button,
    Label,
    TextBox,
    CheckBox,
    /// A non-visual component, shown in the VS.NET component tray.
    Timer,
    /// The form's main menu, shown in the tray and edited in the form's menu strip.
    MainMenu,
}

impl Kind {
    fn type_name(self) -> &'static str {
        match self {
            Kind::Form => "System.Windows.Forms.Form",
            Kind::Button => "System.Windows.Forms.Button",
            Kind::Label => "System.Windows.Forms.Label",
            Kind::TextBox => "System.Windows.Forms.TextBox",
            Kind::CheckBox => "System.Windows.Forms.CheckBox",
            Kind::Timer => "System.Windows.Forms.Timer",
            Kind::MainMenu => "System.Windows.Forms.MainMenu",
        }
    }

    /// The Dynamic Help component name for this kind.
    fn help_key(self) -> &'static str {
        match self {
            Kind::Form => "Form",
            Kind::Button => "Button",
            Kind::Label => "Label",
            Kind::TextBox => "TextBox",
            Kind::CheckBox => "CheckBox",
            Kind::Timer => "Timer",
            Kind::MainMenu => "MainMenu",
        }
    }
}

/// One item of the designed main menu. The menu is a tree of these; the designer and the
/// runtime [`Menu`] are both built from it.
#[derive(Debug, Clone, Default)]
pub struct MenuItemModel {
    pub text: String,
    pub name: String,
    pub checked: bool,
    pub enabled: bool,
    pub visible: bool,
    pub shortcut: Option<Shortcut>,
    pub children: Vec<MenuItemModel>,
}

impl MenuItemModel {
    fn new(text: impl Into<String>, name: impl Into<String>) -> Self {
        Self {
            text: text.into(),
            name: name.into(),
            checked: false,
            enabled: true,
            visible: true,
            shortcut: None,
            children: Vec::new(),
        }
    }
}

/// Builds the runtime menu the designer paints from the app's tree.
fn build_menu(items: &[MenuItemModel]) -> Menu<Msg> {
    let mut menu = Menu::new();
    for item in items {
        if item.text == "-" {
            menu = menu.separator();
            continue;
        }
        let mut entry = MenuItem::new(item.text.clone())
            .checked(item.checked)
            .enabled(item.enabled);
        if let Some(shortcut) = item.shortcut {
            entry = entry.with_shortcut(shortcut);
        }
        if !item.children.is_empty() {
            entry.set_submenu(build_menu(&item.children));
        }
        menu = menu.item(entry);
    }
    menu
}

/// The item at `path`, or `None` when an edit removed it.
fn menu_item_at<'a>(items: &'a [MenuItemModel], path: &[usize]) -> Option<&'a MenuItemModel> {
    let (last, parent) = path.split_last()?;
    let mut current = items;
    for &index in parent {
        current = &current.get(index)?.children;
    }
    current.get(*last)
}

fn menu_item_at_mut<'a>(
    items: &'a mut Vec<MenuItemModel>,
    path: &[usize],
) -> Option<&'a mut MenuItemModel> {
    let (last, parent) = path.split_last()?;
    menu_children_at(items, parent)?.get_mut(*last)
}

/// The children list at `path` (an empty path is the menu bar).
fn menu_children_at<'a>(
    items: &'a mut Vec<MenuItemModel>,
    parent: &[usize],
) -> Option<&'a mut Vec<MenuItemModel>> {
    let mut current = items;
    for &index in parent {
        current = &mut current.get_mut(index)?.children;
    }
    Some(current)
}

/// A VS.NET-style member name derived from the item's caption (`&File` → `menuItem1`).
fn menu_name(_text: &str, number: usize) -> String {
    format!("menuItem{number}")
}

/// Emits the C# constructor and field lines for a list of menu items, in order. `roots`
/// receives the member references of this level.
fn menu_code_items(
    items: &[MenuItemModel],
    fields: &mut Vec<String>,
    init: &mut Vec<String>,
    roots: &mut Vec<String>,
) {
    for item in items {
        let name = if item.name.is_empty() {
            "menuItem".to_owned()
        } else {
            item.name.clone()
        };
        if item.text == "-" {
            fields.push(format!("        private MenuItem {name};"));
            init.push(format!("            this.{name} = new MenuItem(\"-\");"));
        } else {
            fields.push(format!("        private MenuItem {name};"));
            init.push(format!("            this.{name} = new MenuItem();"));
            init.push(format!(
                "            this.{name}.Text = \"{}\";",
                escape_cs(&item.text)
            ));
            if item.checked {
                init.push(format!("            this.{name}.Checked = true;"));
            }
            if !item.enabled {
                init.push(format!("            this.{name}.Enabled = false;"));
            }
            if let Some(shortcut) = item.shortcut {
                let shortcut = shortcut_cs(shortcut);
                init.push(format!(
                    "            this.{name}.Shortcut = Shortcut.{shortcut};"
                ));
            }
        }
        if !item.children.is_empty() {
            let mut children = Vec::new();
            menu_code_items(&item.children, fields, init, &mut children);
            if !children.is_empty() {
                init.push(format!(
                    "            this.{name}.MenuItems.AddRange(new MenuItem[] {{ {} }});",
                    children.join(", ")
                ));
            }
        }
        roots.push(format!("this.{name}"));
    }
}

fn escape_cs(text: &str) -> String {
    text.replace('\\', "\\\\").replace('"', "\\\"")
}

fn shortcut_cs(shortcut: Shortcut) -> String {
    let mut out = String::new();
    if shortcut.modifiers.ctrl {
        out.push_str("Ctrl");
    }
    if shortcut.modifiers.shift {
        out.push_str("Shift");
    }
    if shortcut.modifiers.alt {
        out.push_str("Alt");
    }
    match shortcut.key {
        Key::Char(c) => out.push(c.to_ascii_uppercase()),
        Key::F(n) => out.push_str(&format!("F{n}")),
        _ => out.push_str("F2"),
    }
    out
}

/// The ShortCut list's text as a shortcut. The list is deliberately small, as the
/// Properties window's drop-down is in this demo.
fn parse_shortcut(text: &str) -> Option<Shortcut> {
    match text {
        "Ctrl+N" => Some(Shortcut::ctrl('n')),
        "Ctrl+O" => Some(Shortcut::ctrl('o')),
        "Ctrl+S" => Some(Shortcut::ctrl('s')),
        "Ctrl+P" => Some(Shortcut::ctrl('p')),
        "Ctrl+X" => Some(Shortcut::ctrl('x')),
        "Ctrl+C" => Some(Shortcut::ctrl('c')),
        "Ctrl+V" => Some(Shortcut::ctrl('v')),
        "F2" => Some(Shortcut::key(Key::F(2))),
        _ => None,
    }
}

/// The `ShortCut` property's choices, as the VS.NET Properties window lists them.
const SHORTCUTS: [&str; 9] = [
    "(none)", "Ctrl+N", "Ctrl+O", "Ctrl+S", "Ctrl+P", "Ctrl+X", "Ctrl+C", "Ctrl+V", "F2",
];

/// One component the designer and Properties window can edit.
#[derive(Debug, Clone)]
pub struct Component {
    /// A stable id shared with the `DesignSurface`; the form is 0.
    pub id: u32,
    pub name: String,
    pub text: String,
    pub kind: Kind,
    pub left: i32,
    pub top: i32,
    pub width: i32,
    pub height: i32,
    pub visible: bool,
    pub enabled: bool,
    pub locked: bool,
    pub back_color: Color,
    pub fore_color: Color,
    pub font_name: String,
    pub font_size: i32,
    pub font_style: Vec<String>,
    pub border: usize,
    pub dock: usize,
    pub tab_index: i32,
    pub tag: String,
}

impl Component {
    fn new(kind: Kind, name: &str, text: &str, x: i32, y: i32, w: i32, h: i32) -> Self {
        Self {
            id: 0,
            name: name.to_owned(),
            text: text.to_owned(),
            kind,
            left: x,
            top: y,
            width: w,
            height: h,
            visible: true,
            enabled: true,
            locked: false,
            back_color: Color::rgb(0xf0f0f0),
            fore_color: Color::rgb(0x000000),
            font_name: "Bevel UI Sans".to_owned(),
            font_size: 8,
            font_style: Vec::new(),
            border: 0,
            dock: 0,
            tab_index: 0,
            tag: String::new(),
        }
    }

    fn with_id(mut self, id: u32) -> Self {
        self.id = id;
        self
    }

    /// The rectangle in the designed form's client coordinates.
    fn rect(&self) -> Rect {
        Rect::new(self.left, self.top, self.width, self.height)
    }

    fn default_size(kind: Kind) -> Size {
        match kind {
            Kind::Form => Size::new(460, 300),
            Kind::Button => Size::new(75, 23),
            Kind::Label => Size::new(60, 15),
            Kind::TextBox => Size::new(121, 20),
            Kind::CheckBox => Size::new(100, 17),
            Kind::Timer => Size::new(16, 16),
            Kind::MainMenu => Size::new(16, 16),
        }
    }

    /// What the designer draws (`&` marks an accelerator, as in the real designer).
    fn display_text(&self) -> String {
        self.text.replace('&', "")
    }
}

/// One row of the Task List.
#[derive(Debug, Clone)]
pub struct Task {
    pub kind: &'static str,
    pub description: String,
    pub file: String,
    pub line: usize,
    pub column: usize,
    /// A row produced by the last build, cleared by the next one.
    pub build: bool,
}

/// One result line in the Find Results 1 window: a matching source line, with the position
/// of its first match (F4 selects that one) and how many matches the line holds.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FindHit {
    pub file: String,
    pub line: usize,
    pub column: usize,
    pub length: usize,
    pub text: String,
    /// Every match on this line; the totals count these, not the rows.
    pub matches: usize,
}

/// A project file that is only opened when a Find in Files result points at it.
pub struct CompanionDoc {
    pub name: String,
    pub panel: Handle<DockPanel>,
    pub memo: Handle<Memo<Msg>>,
}

/// The fake solution root the result lines show.
pub const FIND_ROOT: &str = r"C:\Projects\BevelApp1\";

#[derive(Debug, Clone, PartialEq)]
pub enum Msg {
    /// A menu or toolbar command the showcase acknowledges but does not implement.
    Status(&'static str),
    Theme(ThemeChoice),
    Exit,
    About,
    NewProject,
    NewFile,
    /// A user action in the New Project or New File dialog.
    NewItemAction(NewProjectAction),
    /// The New Project or New File dialog closed.
    NewItemResult(bevel::ModalResult),
    /// Tools → Options opened the Options dialog.
    ShowOptions,
    /// A user action in the Options dialog.
    Options(OptionsAction),
    /// The Options dialog closed with OK or Cancel.
    OptionsResult(bevel::ModalResult),
    /// The nested Color dialog picked a color for the Options dialog.
    OptionsColorPicked(Color),
    OpenProject,
    Save,
    ShowFind,
    ShowFindInFiles,
    /// The Find in Files dialog's Find button.
    FindFilesSubmit,
    /// The Find in Files dialog's Close button or Esc.
    FindFilesCancel,
    /// Next (F4) or previous (Shift+F4) Find Results line.
    NextFindResult(bool),
    ShowReplace,
    Find(FindAction),
    Replace(FindAction),
    ShowOpen,
    ShowSaveAs,
    FileDialog(FileDialogAction),
    FileResult(FileDialogResult),
    SaveAll,
    TogglePane(&'static str),
    ToggleStandard,
    ToggleBuildBar,
    ToggleLayoutBar,
    /// View → Tab Order.
    ToggleTabOrder,
    /// A Format menu or Layout toolbar command.
    Layout(layout_tools::Command),
    /// A user dragged, floated, hid or re-buttoned a toolbar band.
    ToolBandLayoutChanged,
    /// Toolbar context menu → Customize...
    CustomizeToolBands,
    /// The Customize dialog closed with edits.
    ToolBandCustomized(ToolBandCustomizeResult),
    ResetLayout,
    CloseAllDocuments,
    FloatActive,
    DockActive,
    NextDocument,
    PreviousDocument,
    /// A user closed a dock panel.
    DockClose(String),
    /// A user activated a tool panel or document tab.
    DockActivate(String),
    /// A user floated, re-docked or auto-hid a pane.
    DockState(String, bevel::DockPanelState),
    /// A user changed the dock layout.
    DockLayoutChanged,
    /// The Properties window's object box.
    SelectObject(Option<usize>),
    /// A property edit committed in the Properties grid.
    PropertyChanged(PropertyId, Value),
    /// A new row selected in the Properties grid.
    PropertySelected(PropertyId),
    /// An ellipsis row activated in the Properties grid.
    PropertyActivated(PropertyId),
    /// The font dialog picked a face.
    FontPicked(FontChoice),
    /// The color dialog picked a color for the row stored in `color_target`.
    ColorPicked(Color),
    /// The Categorized/Alphabetic toolbar chose a sort order.
    Sort(bool),
    /// A user action on the design surface.
    Design(DesignEvent),
    /// A user edit in the designed form's menu strip.
    Menu(MenuPreviewEvent),
    /// A Toolbox item was selected.
    ToolboxPick(Option<NodeId>),
    /// Edit → Undo.
    Undo,
    /// Edit → Redo.
    Redo,
    /// Edit → Delete.
    DeleteSelection,
    /// A click on the Start Page.
    StartClick(Point),
    /// The Start Page was laid out (its drawing uses the canvas's size).
    StartResize,
    /// A Solution Explorer selection.
    Project(Option<NodeId>),
    /// A right-click at this client point (the Solution Explorer shows its menu there).
    ContextMenu(Point),
    /// A Solution Explorer context-menu command on the node with this key.
    ProjectMenu(SolutionCommand, String),
    /// The toolbar's Show All Files toggle.
    ShowAllFiles,
    /// An in-place label edit committed in the Solution Explorer.
    ProjectRenamed(NodeId, String),
    /// The Add Reference dialog's user actions.
    Reference(ReferenceAction),
    /// The Add Reference dialog closed.
    ReferenceResult(bevel::ModalResult),
    /// A Class View selection.
    Class(Option<NodeId>),
    /// A Class View node opened with Enter or a double-click.
    ClassActivated,
    /// The Class View toolbar's sort choice.
    ClassSort(ClassSort),
    /// The Class View toolbar's New Folder button.
    ClassNewFolder,
    /// The idle debounce elapsed: re-read Form1.cs and rebuild the Class View.
    OutlineRefresh,
    /// View → Other Windows → Object Browser.
    ShowObjectBrowser,
    /// View → Other Windows → Command Window.
    ShowCommandWindow,
    /// Tools → Macros → Macro Explorer.
    ShowMacroExplorer,
    /// The Object Browser's Browse combo changed.
    BrowserScope(Option<usize>),
    /// The Object Browser's tree selected an assembly or type.
    BrowserTree(Option<NodeId>),
    /// The Object Browser's member list selected a row.
    BrowserMember(Option<usize>),
    /// Edit → Find Symbol (Alt+F12).
    ShowFindSymbol,
    /// The Find Symbol dialog closed with OK or Cancel.
    FindSymbolResult(bevel::ModalResult),
    /// A Find Symbol Results row was activated.
    SymbolActivated(usize),
    /// A Task List row activated.
    TaskActivated(usize),
    /// A Find Results row activated (double-click or Enter).
    FindActivated(usize),
    /// Build → Build Solution.
    BuildSolution,
    /// One step of the build's output, from a timer.
    BuildTick,
    /// View → Next Error (F8).
    NextBuildError,
    /// View → Previous Error (Shift+F8).
    PreviousBuildError,
    /// Tools/Help → Introduce Errors (demo).
    IntroduceErrors,
    /// The Task List's filter combo chose a row.
    TaskFilter(usize),
    /// F5: start or continue the simulated run.
    StartDebugging,
    /// F9: add or remove a breakpoint on the code editor's caret line.
    ToggleBreakpoint,
    /// A click in the code editor's gutter, with the zero-based line.
    GutterClick(usize),
    /// F11: step into.
    StepInto,
    /// F10: step over.
    StepOver,
    /// Shift+F11: step out.
    StepOut,
    /// Shift+F5: stop debugging.
    StopDebugging,
    /// Debug → Show Next Statement: the caret returns to the stopped line.
    NextStatement,
    /// Debug → Restart: reset and run again.
    RestartDebugging,
    /// Debug → Break All: stop at the current script point.
    BreakAll,
    /// The Breakpoints grid's enabled check box changed.
    BreakpointEnabled(usize, bool),
    /// The Breakpoints grid selected a row.
    BreakpointSelected(usize),
    /// The Breakpoints grid row was double-clicked.
    BreakpointActivated(usize),
    /// A Watch 1 cell was edited: `(row, column, text)`.
    WatchEdited(usize, usize, String),
    /// Debug → QuickWatch (Shift+F9) opened its window.
    ShowQuickWatch,
    /// A QuickWatch control asked for something.
    QuickWatch(QuickWatchAction),
    /// Debug → Windows → Disassembly (Alt+8).
    ShowDisassembly,
    /// Debug → Windows → Registers (Alt+5).
    ShowRegisters,
    /// Debug → Windows → Memory → Memory 1 (Alt+6).
    ShowMemory,
    /// The Disassembly Address combo chose a step.
    DisasmAddress(usize),
    /// The Memory 1 Address combo chose a row.
    MemoryAddress(usize),
    /// A Disassembly or Memory context-menu command.
    CpuCommand(disasm::Command),
    /// The debug windows' Go to Address dialog closed.
    CpuGotoResult(bevel::ModalResult),
    /// The code editor's context menu at this client point.
    EditorContextMenu(Point),
    /// The code editor's text changed.
    CodeChanged,
    /// The code editor scrolled.
    CodeScrolled,
    /// A user action moved the code editor's caret.
    CodeCaret(usize),
    /// A user action in the Command Window.
    Command(command_window::Event),
    /// A user action in the Server Explorer or its Data Link dialog.
    Server(server_explorer::Event),
    /// A user action in the Macro Explorer.
    Macro(macro_explorer::Event),
    /// A help window action: Dynamic Help, Contents/Index/Search, topic tabs or history.
    Help(HelpMsg),
}

pub struct Workbench {
    form: FormId,
    theme: ThemeChoice,
    bands: Handle<ToolBand<Msg>>,
    standard: Handle<ToolBar<Msg>>,
    build_bar: Handle<ToolBar<Msg>>,
    /// The Layout toolbar, shown with the designer (View → Toolbars → Layout).
    layout_bar: Handle<ToolBar<Msg>>,
    /// Whether the user's View → Toolbars → Layout choice is on.
    layout_bar_enabled: bool,
    /// Whether the designer document is the active one (the Format menu is shown then).
    designer_active: bool,
    /// View → Tab Order is on.
    tab_order: bool,
    /// The controls this Tab Order pass has assigned and the next index.
    tab_assigned: Vec<u32>,
    tab_next: i32,
    /// The Debug toolbar, shown only while a simulated run is broken into the debugger.
    debug_bar: Handle<ToolBar<Msg>>,
    outer: Handle<DockHost<Msg>>,
    toolbox_panel: Handle<DockPanel>,
    server_panel: Handle<DockPanel>,
    solution_panel: Handle<DockPanel>,
    class_panel: Handle<DockPanel>,
    properties_panel: Handle<DockPanel>,
    output_panel: Handle<DockPanel>,
    task_panel: Handle<DockPanel>,
    find_panel: Handle<DockPanel>,
    start_doc: Handle<DockPanel>,
    designer_doc: Handle<DockPanel>,
    code_doc: Handle<DockPanel>,
    start: Handle<Canvas<Msg>>,
    surface: Handle<DesignSurface<Msg>>,
    /// The selected components' ids, in selection order (the last is primary).
    selection: Vec<u32>,
    /// The component the Toolbox has armed for the next drop.
    pending: Option<Kind>,
    /// App-side undo/redo: a snapshot of the component model before each change.
    undo: Vec<Snapshot>,
    redo: Vec<Snapshot>,
    next_id: u32,
    /// The toolbar and tray glyph for a non-visual component.
    timer_glyph: Option<bevel::Image>,
    code: Handle<Memo<Msg>>,
    toolbox: Handle<TreeView<Msg>>,
    solution: Handle<TreeView<Msg>>,
    class_view: Handle<TreeView<Msg>>,
    class_sort: ClassSort,
    class_selection: Option<ClassSelection>,
    class_folders: Vec<String>,
    outline: outline::Outline,
    outline_timer: Option<TimerId>,
    object_browser: Option<ObjectBrowser>,
    browser_type: Option<&'static browser::Type>,
    browser_scope: usize,
    find_symbol_dialog: Option<FindSymbolDialog>,
    symbol_panel: Option<Handle<DockPanel>>,
    symbol_list: Option<Handle<ListView<Msg>>>,
    symbol_hits: Vec<browser::Hit>,
    task_list: Handle<ListView<Msg>>,
    task_filter: Option<Handle<ComboBox<Msg>>>,
    task_filter_index: usize,
    /// The indices in `tasks` the current filter shows, in ListView row order.
    task_rows: Vec<usize>,
    find_list: Handle<ListBox<Msg>>,
    /// A result row's index into `finds`, or None for the header and total rows.
    find_rows: Vec<Option<usize>>,
    /// The hit F4/Shift+F4 is anchored on.
    find_index: Option<usize>,
    /// The criteria and totals lines Find Results 1 starts and ends with.
    find_header: String,
    find_total: String,
    output: Handle<Memo<Msg>>,
    /// The simulated run and its breakpoints and watches.
    debugger: debug::Debugger,
    /// Debug → Windows: the Disassembly document and the Registers and Memory 1 tool tabs.
    cpu: disasm::CpuWindows,
    autos_panel: Handle<DockPanel>,
    locals_panel: Handle<DockPanel>,
    watch_panel: Handle<DockPanel>,
    callstack_panel: Handle<DockPanel>,
    breakpoints_panel: Handle<DockPanel>,
    autos_view: Handle<ListView<Msg>>,
    locals_view: Handle<ListView<Msg>>,
    watch_grid: Handle<Grid<Msg>>,
    callstack_view: Handle<ListView<Msg>>,
    breakpoints_grid: Handle<Grid<Msg>>,
    breakpoint_selected: usize,
    /// The modeless QuickWatch window, its remembered expressions and the editor hover table.
    quick_watch: Option<QuickWatchDialog>,
    quick_history: Vec<String>,
    hover_values: std::sync::Arc<std::sync::Mutex<Vec<(String, String)>>>,
    properties: Handle<PropertyGrid<Msg>>,
    object_box: Handle<ComboBox<Msg>>,
    sort_bar: Handle<ToolBar<Msg>>,
    status: Handle<StatusBar<Msg>>,
    components: Vec<Component>,
    /// The component model as created, for the "changed" bold attributes.
    defaults: Vec<Component>,
    /// The designed form's main menu, a tree of items with the selection path and open path.
    menu_items: Vec<MenuItemModel>,
    menu_selection: Option<Vec<usize>>,
    menu_open: Vec<usize>,
    menu_item_count: usize,
    menu_glyph: Option<bevel::Image>,
    selected: usize,
    /// The row whose color dialog is open.
    color_target: Option<PropertyId>,
    categorized: bool,
    output_lines: Vec<String>,
    tasks: Vec<Task>,
    finds: Vec<FindHit>,
    /// Project files a result can open on demand: Form1.Designer.cs and AssemblyInfo.cs.
    companion_docs: Vec<CompanionDoc>,
    /// Find in Files' remembered fields and the dialog while it is open.
    find_files_state: FindFilesState,
    find_files: Option<FindFilesDialog>,
    build_timer: Option<TimerId>,
    build_step: usize,
    /// The last build's diagnostics and the exact output lines its timer feeds, in order.
    build_diagnostics: Vec<Diagnostic>,
    build_output: Vec<String>,
    /// The diagnostic the next/previous error commands are anchored on.
    current_error: Option<usize>,
    /// The arrangement Window → Reset Layout returns to.
    default_outer: Option<DockLayout>,
    /// The toolbar band arrangement at the first layout.
    default_bands: Option<ToolBandLayout>,
    /// What the gutter last drew, for the harness: its first display line and row count.
    /// The code editor's fixed-width face, when the app found it.
    mono_font: Option<Font>,
    find: Option<FindDialog<Msg>>,
    replace: Option<FindDialog<Msg>>,
    file: Option<FileDialog<Msg>>,
    /// File → New → Project/File, while it is open.
    new_item: Option<NewProjectDialog>,
    /// The committed Options settings and the modal dialog editing a copy.
    options_state: WorkbenchOptionsState,
    options: Option<OptionsDialog>,
    /// The Options color target: true for the foreground, false for the background.
    options_color: Option<bool>,
    created_docs: Vec<Handle<DockPanel>>,
    next_project: u32,
    next_file: u32,
    files: MemoryFileSystem,
    /// The Solution Explorer's solution, project, files, references and Show All Files.
    solution_model: SolutionModel,
    /// The Add Reference dialog, while it is open.
    reference_dialog: Option<AddReferenceDialog>,
    /// The VS2002 help system: Dynamic Help, Contents/Index/Search and topic tabs.
    help: HelpSystem,
    /// The file the Properties window describes, when a file is selected.
    property_file: Option<String>,
    /// A file dialog opened by Add Reference's Browse button.
    reference_browse: bool,
    /// The next FileDialog result is a browsed assembly for Add Reference.
    reference_file: bool,
    /// The next FileDialog result is an Add → Add Existing Item file.
    add_item_file: bool,
    /// The Command Window's text, mode and history.
    command: command_window::CommandWindow,
    /// The Server Explorer's fake database/machine model and Data Link dialog.
    server: server_explorer::ServerExplorer,
    /// The Macro Explorer tree and its sample macros.
    macro_explorer: macro_explorer::MacroExplorer,
}

/// The theme faces are not part of the MIT `bevel` crate. Native builds read the strikes
/// from `crates/bevel-fonts/fonts`; the browser embeds them. See `README.md` for the license duty.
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

    const XP: &[u8] = include_bytes!("../../../crates/bevel-fonts/fonts/bevel-xp-sans.bvf");
    const UI: &[u8] = include_bytes!("../../../crates/bevel-fonts/fonts/bevel-ui-sans.bvf");
    const VISTA: &[u8] = include_bytes!("../../../crates/bevel-fonts/fonts/bevel-vista-sans.bvf");
    const CAPTION: &[u8] =
        include_bytes!("../../../crates/bevel-fonts/fonts/bevel-caption-sans.bvf");
    const MONO: &[u8] = include_bytes!("../../../crates/bevel-fonts/fonts/bevel-mono.bvf");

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

fn main_menu(theme: ThemeChoice, designer: bool) -> Menu<Msg> {
    let item = |caption: &str, message: Msg| MenuItem::new(caption).on_click(message);
    let theme_item = |caption: &str, choice: ThemeChoice| {
        MenuItem::new(caption)
            .radio(true)
            .checked(theme == choice)
            .on_click(Msg::Theme(choice))
    };
    let menu = Menu::new()
        .submenu(
            "&File",
            Menu::new()
                .submenu(
                    "&New",
                    Menu::new()
                        .item(
                            item("&Project...", Msg::NewProject)
                                .image(icon::NEW_PROJECT)
                                .with_shortcut(Shortcut::new(
                                    Key::Char('n'),
                                    Modifiers {
                                        ctrl: true,
                                        shift: true,
                                        ..Modifiers::NONE
                                    },
                                )),
                        )
                        .item(
                            item("&File...", Msg::NewFile)
                                .image(icon::NEW_FILE)
                                .with_shortcut(Shortcut::ctrl('n')),
                        ),
                )
                .submenu(
                    "&Open",
                    Menu::new()
                        .item(
                            item("&Project...", Msg::OpenProject)
                                .image(icon::OPEN)
                                .with_shortcut(Shortcut::new(
                                    Key::Char('o'),
                                    Modifiers {
                                        ctrl: true,
                                        shift: true,
                                        ..Modifiers::NONE
                                    },
                                )),
                        )
                        .item(
                            item("&File...", Msg::ShowOpen)
                                .image(icon::OPEN)
                                .with_shortcut(Shortcut::ctrl('o')),
                        ),
                )
                .separator()
                .item(item("&Close", Msg::Status("Close")))
                .item(item("Close A&ll", Msg::CloseAllDocuments))
                .separator()
                .item(
                    item("&Save Form1.cs", Msg::Save)
                        .image(icon::SAVE)
                        .with_shortcut(Shortcut::ctrl('s')),
                )
                .item(
                    item("Save A&ll", Msg::SaveAll)
                        .image(icon::SAVE_ALL)
                        .with_shortcut(Shortcut::new(
                            Key::Char('s'),
                            Modifiers {
                                ctrl: true,
                                shift: true,
                                ..Modifiers::NONE
                            },
                        )),
                )
                .separator()
                .item(item("Save Form1.cs &As...", Msg::ShowSaveAs))
                .separator()
                .item(item("E&xit", Msg::Exit)),
        )
        .submenu(
            "&Edit",
            Menu::new()
                .item(
                    MenuItem::new("&Undo")
                        .image(icon::UNDO)
                        .with_shortcut(Shortcut::ctrl('z'))
                        .on_click(Msg::Undo),
                )
                .item(
                    MenuItem::new("&Redo")
                        .image(icon::REDO)
                        .with_shortcut(Shortcut::ctrl('y'))
                        .on_click(Msg::Redo),
                )
                .separator()
                .item(
                    item("Cu&t", Msg::Status("Cut"))
                        .image(icon::CUT)
                        .with_shortcut(Shortcut::ctrl('x')),
                )
                .item(
                    item("&Copy", Msg::Status("Copy"))
                        .image(icon::COPY)
                        .with_shortcut(Shortcut::ctrl('c')),
                )
                .item(
                    item("&Paste", Msg::Status("Paste"))
                        .image(icon::PASTE)
                        .with_shortcut(Shortcut::ctrl('v')),
                )
                .item(
                    MenuItem::new("&Delete")
                        .with_shortcut(Shortcut::key(Key::Delete))
                        .on_click(Msg::DeleteSelection),
                )
                .separator()
                .item(
                    item("Select &All", Msg::Status("Select All"))
                        .with_shortcut(Shortcut::ctrl('a')),
                )
                .separator()
                .item(item("&Go To...", Msg::Status("Go To")).with_shortcut(Shortcut::ctrl('g')))
                .separator()
                .submenu(
                    "Find and &Replace",
                    Menu::new()
                        .item(
                            item("&Find...", Msg::ShowFind)
                                .image(icon::FIND)
                                .with_shortcut(Shortcut::ctrl('f')),
                        )
                        .item(
                            item("Find in &Files...", Msg::ShowFindInFiles).with_shortcut(
                                Shortcut::new(
                                    Key::Char('f'),
                                    Modifiers {
                                        ctrl: true,
                                        shift: true,
                                        ..Modifiers::NONE
                                    },
                                ),
                            ),
                        )
                        .item(
                            item("&Replace...", Msg::ShowReplace)
                                .with_shortcut(Shortcut::ctrl('h')),
                        )
                        .separator()
                        .item(
                            MenuItem::new("Find &Symbol...")
                                .with_shortcut(Shortcut::new(Key::F(12), Modifiers::ALT))
                                .on_click(Msg::ShowFindSymbol),
                        ),
                )
                .item(
                    item("Next Find &Result", Msg::NextFindResult(true))
                        .with_shortcut(Shortcut::key(Key::F(4))),
                )
                .item(
                    item("Previous Find Res&ult", Msg::NextFindResult(false))
                        .with_shortcut(Shortcut::new(Key::F(4), Modifiers::SHIFT)),
                ),
        )
        .submenu(
            "&View",
            Menu::new()
                .item(
                    MenuItem::new("&Toolbox")
                        .image(icon::TOOLBOX)
                        .with_shortcut(Shortcut::new(Key::F(12), Modifiers::NONE))
                        .checked(true)
                        .on_click(Msg::TogglePane("toolbox")),
                )
                .item(
                    MenuItem::new("&Server Explorer")
                        .image(icon::SERVER)
                        .with_shortcut(Shortcut::new(
                            Key::Char('s'),
                            Modifiers {
                                ctrl: true,
                                alt: true,
                                ..Modifiers::NONE
                            },
                        ))
                        .checked(true)
                        .on_click(Msg::TogglePane("server")),
                )
                .item(
                    MenuItem::new("&Solution Explorer")
                        .image(icon::SOLUTION)
                        .with_shortcut(Shortcut::new(
                            Key::F(11),
                            Modifiers {
                                ctrl: true,
                                alt: true,
                                shift: true,
                                ..Modifiers::NONE
                            },
                        ))
                        .checked(true)
                        .on_click(Msg::TogglePane("solution")),
                )
                .item(
                    MenuItem::new("&Class View")
                        .image(icon::CLASS)
                        .with_shortcut(Shortcut::new(
                            Key::F(11),
                            Modifiers {
                                ctrl: true,
                                alt: true,
                                shift: true,
                                ..Modifiers::NONE
                            },
                        ))
                        .on_click(Msg::TogglePane("class")),
                )
                .item(
                    MenuItem::new("&Properties Window")
                        .image(icon::PROPERTIES)
                        .checked(true)
                        .on_click(Msg::TogglePane("properties")),
                )
                .item(
                    MenuItem::new("&Output")
                        .image(icon::OUTPUT)
                        .with_shortcut(Shortcut::new(
                            Key::Char('o'),
                            Modifiers {
                                ctrl: true,
                                alt: true,
                                ..Modifiers::NONE
                            },
                        ))
                        .checked(true)
                        .on_click(Msg::TogglePane("output")),
                )
                .item(
                    MenuItem::new("&Task List")
                        .image(icon::TASK)
                        .with_shortcut(Shortcut::new(
                            Key::F(2),
                            Modifiers {
                                ctrl: true,
                                alt: true,
                                ..Modifiers::NONE
                            },
                        ))
                        .checked(true)
                        .on_click(Msg::TogglePane("task")),
                )
                .item(
                    MenuItem::new("&Find Results")
                        .image(icon::FIND)
                        .with_shortcut(Shortcut::new(
                            Key::F(2),
                            Modifiers {
                                ctrl: true,
                                alt: true,
                                shift: true,
                                ..Modifiers::NONE
                            },
                        ))
                        .on_click(Msg::TogglePane("find")),
                )
                .submenu(
                    "&Other Windows",
                    Menu::new()
                        .item(
                            MenuItem::new("&Object Browser")
                                .with_shortcut(Shortcut::new(
                                    Key::Char('j'),
                                    Modifiers {
                                        ctrl: true,
                                        alt: true,
                                        ..Modifiers::NONE
                                    },
                                ))
                                .on_click(Msg::ShowObjectBrowser),
                        )
                        .item(
                            MenuItem::new("&Command Window")
                                .with_shortcut(Shortcut::new(
                                    Key::Char('a'),
                                    Modifiers {
                                        ctrl: true,
                                        alt: true,
                                        ..Modifiers::NONE
                                    },
                                ))
                                .on_click(Msg::ShowCommandWindow),
                        ),
                )
                .separator()
                .submenu(
                    "&Toolbars",
                    Menu::new()
                        .item(
                            MenuItem::new("&Standard")
                                .checked(true)
                                .on_click(Msg::ToggleStandard),
                        )
                        .item(
                            MenuItem::new("&Build")
                                .checked(true)
                                .on_click(Msg::ToggleBuildBar),
                        )
                        .item(
                            MenuItem::new("&Layout")
                                .checked(false)
                                .on_click(Msg::ToggleLayoutBar),
                        )
                        .separator()
                        .item(item("&Customize...", Msg::CustomizeToolBands)),
                )
                .submenu(
                    "&Theme",
                    Menu::new()
                        .item(theme_item("&Classic", ThemeChoice::Classic))
                        .item(theme_item("&XP", ThemeChoice::Xp))
                        .item(theme_item("&Vista", ThemeChoice::Vista)),
                )
                .item(
                    MenuItem::new("Tab Or&der")
                        .enabled(false)
                        .on_click(Msg::ToggleTabOrder),
                )
                .separator()
                .item(
                    MenuItem::new("&Next Error")
                        .with_shortcut(Shortcut::key(Key::F(8)))
                        .on_click(Msg::NextBuildError),
                )
                .item(
                    MenuItem::new("&Previous Error")
                        .with_shortcut(Shortcut::new(Key::F(8), Modifiers::SHIFT))
                        .on_click(Msg::PreviousBuildError),
                ),
        )
        .submenu(
            "&Project",
            Menu::new()
                .item(item("&Add Class...", Msg::Status("Add Class")))
                .item(item(
                    "Add &Windows Form...",
                    Msg::Status("Add Windows Form"),
                ))
                .item(item(
                    "Add &User Control...",
                    Msg::Status("Add User Control"),
                ))
                .separator()
                .item(item("Add &New Item...", Msg::Status("Add New Item")))
                .item(item(
                    "Add E&xisting Item...",
                    Msg::Status("Add Existing Item"),
                ))
                .separator()
                .item(item("Add &Reference...", Msg::Status("Add Reference")))
                .item(item(
                    "Add &Web Reference...",
                    Msg::Status("Add Web Reference"),
                ))
                .separator()
                .item(item("Show &All Files", Msg::Status("Show All Files")))
                .item(item(
                    "Set as StartUp &Project",
                    Msg::Status("Set as StartUp Project"),
                ))
                .separator()
                .item(item("&Properties...", Msg::Status("Project Properties"))),
        )
        .submenu(
            "&Build",
            Menu::new()
                .item(
                    item("&Build Solution", Msg::BuildSolution)
                        .image(icon::BUILD)
                        .with_shortcut(Shortcut::new(
                            Key::Char('b'),
                            Modifiers {
                                ctrl: true,
                                shift: true,
                                ..Modifiers::NONE
                            },
                        ))
                        .default(true),
                )
                .item(item("&Rebuild Solution", Msg::BuildSolution).image(icon::BUILD))
                .item(
                    item("&Clean Solution", Msg::Status("Clean Solution"))
                        .image(icon::CANCEL_BUILD),
                )
                .separator()
                .item(
                    item("Build &Selection", Msg::BuildSolution)
                        .image(icon::BUILD_SELECTION)
                        .with_shortcut(Shortcut::new(Key::F(6), Modifiers::SHIFT)),
                )
                .item(
                    item("&Cancel Build", Msg::Status("Cancel Build"))
                        .image(icon::CANCEL_BUILD)
                        .with_shortcut(Shortcut::new(
                            Key::Char('c'),
                            Modifiers {
                                ctrl: true,
                                shift: true,
                                ..Modifiers::NONE
                            },
                        )),
                )
                .separator()
                .item(item(
                    "&Configuration Manager...",
                    Msg::Status("Configuration Manager"),
                )),
        )
        .submenu(
            "&Debug",
            Menu::new()
                .item(
                    item("&Start", Msg::StartDebugging)
                        .image(icon::START)
                        .with_shortcut(Shortcut::key(Key::F(5)))
                        .default(true),
                )
                .item(
                    item(
                        "Start &Without Debugging",
                        Msg::Status("Start Without Debugging"),
                    )
                    .image(icon::START)
                    .with_shortcut(Shortcut::new(Key::F(5), Modifiers::CTRL)),
                )
                .separator()
                .item(item("&Processes...", Msg::Status("Processes")).image(icon::SERVER))
                .separator()
                .item(
                    item("&Step Into", Msg::StepInto)
                        .image(icon::START)
                        .with_shortcut(Shortcut::key(Key::F(11))),
                )
                .item(
                    item("Step &Over", Msg::StepOver)
                        .image(icon::START)
                        .with_shortcut(Shortcut::key(Key::F(10))),
                )
                .item(
                    item("Step &Out", Msg::StepOut)
                        .image(icon::START)
                        .with_shortcut(Shortcut::new(Key::F(11), Modifiers::SHIFT)),
                )
                .separator()
                .item(
                    item("Toggle &Breakpoint", Msg::ToggleBreakpoint)
                        .image(icon::BREAK)
                        .with_shortcut(Shortcut::key(Key::F(9))),
                )
                .item(
                    item("&Stop Debugging", Msg::StopDebugging)
                        .image(icon::STOP)
                        .with_shortcut(Shortcut::new(Key::F(5), Modifiers::SHIFT)),
                )
                .separator()
                .item(
                    item("&QuickWatch...", Msg::ShowQuickWatch)
                        .with_shortcut(Shortcut::new(Key::F(9), Modifiers::SHIFT)),
                )
                .separator()
                .submenu(
                    "&Windows",
                    Menu::new()
                        .item(
                            item("&Disassembly", Msg::ShowDisassembly)
                                .with_shortcut(Shortcut::new(Key::Char('8'), Modifiers::ALT)),
                        )
                        .item(
                            item("&Registers", Msg::ShowRegisters)
                                .with_shortcut(Shortcut::new(Key::Char('5'), Modifiers::ALT)),
                        )
                        .submenu(
                            "&Memory",
                            Menu::new().item(
                                item("Memory &1", Msg::ShowMemory)
                                    .with_shortcut(Shortcut::new(Key::Char('6'), Modifiers::ALT)),
                            ),
                        ),
                )
                .separator()
                .item(item("&Exceptions...", Msg::Status("Exceptions"))),
        );
    // VS.NET 2002 shows Format between Debug and Tools while a designer is active.
    let menu = if designer {
        menu.submenu("F&ormat", layout_tools::format_menu())
    } else {
        menu
    };
    menu.submenu(
        "&Tools",
        Menu::new()
            .item(item("&Options...", Msg::ShowOptions))
            .item(item("&Debug Processes...", Msg::Status("Debug Processes")))
            .separator()
            .item(item(
                "&Customize Toolbox...",
                Msg::Status("Customize Toolbox"),
            ))
            .submenu(
                "&Macros",
                Menu::new()
                    .item(
                        MenuItem::new("&Macro Explorer")
                            .with_shortcut(Shortcut::new(Key::F(8), Modifiers::ALT))
                            .on_click(Msg::ShowMacroExplorer),
                    )
                    .separator()
                    .item(item("&Record Temporary Macro", Msg::Status("Record Macro")))
                    .item(item("&Stop Recording", Msg::Status("Stop Recording")))
                    .item(item("&Run Macro...", Msg::Status("Run Macro"))),
            )
            .separator()
            .item(item("Introduce Errors (demo)", Msg::IntroduceErrors))
            .item(item("&External Tools...", Msg::Status("External Tools"))),
    )
    .submenu(
        "&Window",
        Menu::new()
            .item(item("&Reset Layout", Msg::ResetLayout))
            .item(item("&Close All Documents", Msg::CloseAllDocuments))
            .separator()
            .item(item("&Next Document Window", Msg::NextDocument))
            .item(item("&Previous Document Window", Msg::PreviousDocument)),
    )
    .submenu(
        "&Help",
        Menu::new()
            .item(
                item("&Contents", Msg::Help(HelpMsg::Show(HelpWindow::Contents)))
                    .with_shortcut(Shortcut::key(Key::F(1))),
            )
            .item(item("&Index", Msg::Help(HelpMsg::Show(HelpWindow::Index))))
            .item(item(
                "&Search",
                Msg::Help(HelpMsg::Show(HelpWindow::Search)),
            ))
            .item(
                item(
                    "&Dynamic Help",
                    Msg::Help(HelpMsg::Show(HelpWindow::Dynamic)),
                )
                .with_shortcut(Shortcut::new(Key::F(1), Modifiers::CTRL)),
            )
            .separator()
            .item(item("&About Bevel Workbench", Msg::About).image(icon::HELP)),
    )
}

/// The C# page of the editor.
const CODE_SOURCE: &[&str] = &[
    "// Form1.cs",
    "using System;",
    "using System.Drawing;",
    "using System.Windows.Forms;",
    "",
    "namespace BevelApp1",
    "{",
    "    public class Form1 : Form",
    "    {",
    "        private Button button1;",
    "        private Label label1;",
    "        private TextBox textBox1;",
    "        private CheckBox checkBox1;",
    "        private System.ComponentModel.IContainer components;",
    "",
    "        public Form1()",
    "        {",
    "            InitializeComponent();",
    "        }",
    "",
    "        private void InitializeComponent()",
    "        {",
    "            this.button1 = new Button();",
    "            this.label1 = new Label();",
    "            this.textBox1 = new TextBox();",
    "            this.checkBox1 = new CheckBox();",
    "            this.SuspendLayout();",
    "            // button1",
    "            this.button1.Location = new Point(24, 24);",
    "            this.button1.Name = \"button1\";",
    "            this.button1.Size = new Size(120, 27);",
    "            this.button1.Text = \"button1\";",
    "            this.button1.Click += new EventHandler(this.button1_Click);",
    "            // checkBox1",
    "            this.checkBox1.Location = new Point(24, 120);",
    "            this.checkBox1.Name = \"checkBox1\";",
    "            this.checkBox1.Text = \"checkBox1\";",
    "            this.checkBox1.CheckedChanged += new EventHandler(this.checkBox1_CheckedChanged);",
    "            // Form1",
    "            this.ClientSize = new Size(460, 300);",
    "            this.Controls.AddRange(new Control[] {",
    "                this.button1, this.label1, this.textBox1, this.checkBox1 });",
    "            this.Name = \"Form1\";",
    "            this.Text = \"Form1\";",
    "            this.ResumeLayout(false);",
    "        }",
    "",
    "        private void button1_Click(object sender, EventArgs e)",
    "        {",
    "            MessageBox.Show(\"Hello from Bevel Workbench.\");",
    "        }",
    "",
    "        private void checkBox1_CheckedChanged(object sender, EventArgs e)",
    "        {",
    "            label1.Text = checkBox1.Checked ? \"Checked\" : \"Unchecked\";",
    "        }",
    "    }",
    "}",
];

/// The generated designer half of the demo's form. It is not an open document until a Find
/// in Files result points into it; then the demo opens a read-only tab.
const DESIGNER_SOURCE: &[&str] = &[
    "namespace BevelApp1",
    "{",
    "    partial class Form1",
    "    {",
    "        private System.ComponentModel.IContainer components = null;",
    "",
    "        protected override void Dispose(bool disposing)",
    "        {",
    "            if (disposing && (components != null))",
    "            {",
    "                components.Dispose();",
    "            }",
    "            base.Dispose(disposing);",
    "        }",
    "    }",
    "}",
];

/// The demo's assembly attributes.
const ASSEMBLY_SOURCE: &[&str] = &[
    "using System.Reflection;",
    "using System.Runtime.CompilerServices;",
    "",
    "[assembly: AssemblyTitle(\"BevelApp1\")]",
    "[assembly: AssemblyDescription(\"A 2002-style form demo.\")]",
    "[assembly: AssemblyCompany(\"Bevel\")]",
    "[assembly: AssemblyProduct(\"BevelApp1\")]",
    "[assembly: AssemblyCopyright(\"Original demo source\")]",
    "[assembly: AssemblyVersion(\"1.0.0.0\")]",
];

/// C# words for the editor's simple coloring. Not a parser: it covers the sample source
/// and the common language words, which is all a 2002 editor's basic token pass did.
const CS_KEYWORDS: &[&str] = &[
    "abstract",
    "as",
    "base",
    "bool",
    "break",
    "byte",
    "case",
    "catch",
    "char",
    "checked",
    "class",
    "const",
    "continue",
    "decimal",
    "default",
    "delegate",
    "do",
    "double",
    "else",
    "enum",
    "event",
    "explicit",
    "extern",
    "false",
    "finally",
    "fixed",
    "float",
    "for",
    "foreach",
    "goto",
    "if",
    "implicit",
    "in",
    "int",
    "interface",
    "internal",
    "is",
    "lock",
    "long",
    "namespace",
    "new",
    "null",
    "object",
    "operator",
    "out",
    "override",
    "params",
    "private",
    "protected",
    "public",
    "readonly",
    "ref",
    "return",
    "sealed",
    "short",
    "sizeof",
    "stackalloc",
    "static",
    "string",
    "struct",
    "switch",
    "this",
    "throw",
    "true",
    "try",
    "typeof",
    "uint",
    "ulong",
    "unchecked",
    "unsafe",
    "ushort",
    "using",
    "virtual",
    "void",
    "volatile",
    "while",
];

/// VS2002's default C# editor colors: keywords blue, comments green and strings dark red,
/// on white paper. **Derived**, not measured from a capture: the 2002 defaults are the ones
/// every Visual Studio C# editor shipped with, and bevel has no italic strike for comments.
const CS_KEYWORD: Color = Color::rgb(0x0000ff);
const CS_COMMENT: Color = Color::rgb(0x008000);
const CS_STRING: Color = Color::rgb(0x800000);

/// The code pane's highlighter: one logical line at a time, character offsets. It skips
/// comments and strings in a single left-to-right pass, so a quote in a comment is not a
/// string and a keyword in a string is not a keyword.
fn cs_highlighter(line: &str, spans: &mut Vec<Span>) {
    let chars: Vec<char> = line.chars().collect();
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        if c == '/' && chars.get(i + 1) == Some(&'/') {
            spans.push(Span::new(i, chars.len(), CS_COMMENT));
            break;
        }
        if c == '/' && chars.get(i + 1) == Some(&'*') {
            let start = i;
            i += 2;
            while i + 1 < chars.len() && !(chars[i] == '*' && chars[i + 1] == '/') {
                i += 1;
            }
            i = (i + 2).min(chars.len());
            spans.push(Span::new(start, i, CS_COMMENT));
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
            spans.push(Span::new(start, i.min(chars.len()), CS_STRING));
            continue;
        }
        if c.is_ascii_alphabetic() || c == '_' {
            let start = i;
            while i < chars.len() && (chars[i].is_ascii_alphanumeric() || chars[i] == '_') {
                i += 1;
            }
            let word: String = chars[start..i].iter().collect();
            if CS_KEYWORDS.contains(&word.as_str()) {
                spans.push(Span::new(start, i, CS_KEYWORD));
            }
            continue;
        }
        i += 1;
    }
}

/// A member of the example's fake .NET symbol table.
struct CsMember {
    name: &'static str,
    kind: CompletionKind,
    detail: &'static str,
}

const fn cs_member(name: &'static str, kind: CompletionKind, detail: &'static str) -> CsMember {
    CsMember { name, kind, detail }
}

const CS_FORM_MEMBERS: &[CsMember] = &[
    cs_member("button1", CompletionKind::Field, "Button"),
    cs_member("label1", CompletionKind::Field, "Label"),
    cs_member("textBox1", CompletionKind::Field, "TextBox"),
    cs_member("checkBox1", CompletionKind::Field, "CheckBox"),
    cs_member("components", CompletionKind::Field, "IContainer"),
    cs_member("ClientSize", CompletionKind::Property, "Size"),
    cs_member("Controls", CompletionKind::Property, "ControlCollection"),
    cs_member("Text", CompletionKind::Property, "string"),
    cs_member("Name", CompletionKind::Property, "string"),
    cs_member("InitializeComponent", CompletionKind::Method, "void"),
    cs_member("SuspendLayout", CompletionKind::Method, "void"),
    cs_member("ResumeLayout", CompletionKind::Method, "void"),
    cs_member("Show", CompletionKind::Method, "void"),
    cs_member("Hide", CompletionKind::Method, "void"),
];

const CS_BUTTON_MEMBERS: &[CsMember] = &[
    cs_member("Text", CompletionKind::Property, "string"),
    cs_member("Name", CompletionKind::Property, "string"),
    cs_member("Location", CompletionKind::Property, "Point"),
    cs_member("Size", CompletionKind::Property, "Size"),
    cs_member("Enabled", CompletionKind::Property, "bool"),
    cs_member("Visible", CompletionKind::Property, "bool"),
    cs_member("Click", CompletionKind::Property, "EventHandler"),
    cs_member("Focus", CompletionKind::Method, "void"),
    cs_member("PerformClick", CompletionKind::Method, "void"),
];

const CS_LABEL_MEMBERS: &[CsMember] = &[
    cs_member("Text", CompletionKind::Property, "string"),
    cs_member("Name", CompletionKind::Property, "string"),
    cs_member("AutoSize", CompletionKind::Property, "bool"),
    cs_member("Location", CompletionKind::Property, "Point"),
    cs_member("Visible", CompletionKind::Property, "bool"),
];

const CS_TEXTBOX_MEMBERS: &[CsMember] = &[
    cs_member("Text", CompletionKind::Property, "string"),
    cs_member("ReadOnly", CompletionKind::Property, "bool"),
    cs_member("MaxLength", CompletionKind::Property, "int"),
    cs_member("Location", CompletionKind::Property, "Point"),
    cs_member("Size", CompletionKind::Property, "Size"),
    cs_member("Clear", CompletionKind::Method, "void"),
    cs_member("SelectAll", CompletionKind::Method, "void"),
];

const CS_CHECKBOX_MEMBERS: &[CsMember] = &[
    cs_member("Text", CompletionKind::Property, "string"),
    cs_member("Checked", CompletionKind::Property, "bool"),
    cs_member("ThreeState", CompletionKind::Property, "bool"),
    cs_member("Click", CompletionKind::Property, "EventHandler"),
];

const CS_MESSAGEBOX_MEMBERS: &[CsMember] = &[
    cs_member("Show", CompletionKind::Method, "DialogResult"),
    cs_member("ShowError", CompletionKind::Method, "void"),
];

const CS_CONSOLE_MEMBERS: &[CsMember] = &[
    cs_member("WriteLine", CompletionKind::Method, "void"),
    cs_member("Write", CompletionKind::Method, "void"),
    cs_member("ReadLine", CompletionKind::Method, "string"),
];

/// The members of a known receiver, if the table has it.
fn cs_members(receiver: &str) -> Option<&'static [CsMember]> {
    match receiver {
        "this" | "Form1" | "base" => Some(CS_FORM_MEMBERS),
        "button1" => Some(CS_BUTTON_MEMBERS),
        "label1" => Some(CS_LABEL_MEMBERS),
        "textBox1" => Some(CS_TEXTBOX_MEMBERS),
        "checkBox1" => Some(CS_CHECKBOX_MEMBERS),
        "MessageBox" => Some(CS_MESSAGEBOX_MEMBERS),
        "Console" => Some(CS_CONSOLE_MEMBERS),
        _ => None,
    }
}

/// The C# member list: VS.NET's icon-and-type style. A bare Ctrl+Space offers the types
/// and keywords the sample uses.
fn cs_completion(context: &CompletionContext<'_>) -> Vec<CompletionItem> {
    if context.trigger == CompletionTrigger::Template {
        return Vec::new();
    }
    if let Some(receiver) = context.receiver {
        return cs_members(receiver)
            .map(|members| {
                members
                    .iter()
                    .map(|member| {
                        CompletionItem::new(member.name, member.kind).detail(member.detail)
                    })
                    .collect()
            })
            .unwrap_or_default();
    }
    let mut items = Vec::new();
    for (name, detail) in [
        ("button1", "Button"),
        ("label1", "Label"),
        ("textBox1", "TextBox"),
        ("checkBox1", "CheckBox"),
    ] {
        items.push(CompletionItem::new(name, CompletionKind::Field).detail(detail));
    }
    for name in [
        "System",
        "String",
        "Int32",
        "Boolean",
        "Point",
        "Size",
        "EventArgs",
        "EventHandler",
    ] {
        items.push(CompletionItem::new(name, CompletionKind::Type));
    }
    for name in [
        "public", "private", "class", "void", "int", "bool", "string", "if", "else", "for",
        "foreach", "while", "return", "new", "true", "false", "null", "this",
    ] {
        items.push(CompletionItem::new(name, CompletionKind::Keyword));
    }
    items
}

/// The parameter info for the example's calls: `MessageBox.Show` has three overloads and
/// `Console.WriteLine` two, so the counter and Up/Down cycling are exercised.
fn cs_signatures(context: &SignatureContext<'_>) -> Vec<Signature> {
    let name = context
        .name
        .rsplit([':', '.', '>', '~'])
        .next()
        .unwrap_or(context.name);
    match name {
        "Show" => vec![
            Signature::new("MessageBox.Show").parameter("string text"),
            Signature::new("MessageBox.Show")
                .parameter("string text")
                .parameter("string caption"),
            Signature::new("MessageBox.Show")
                .parameter("string text")
                .parameter("string caption")
                .parameter("MessageBoxButtons buttons"),
        ],
        "WriteLine" => vec![
            Signature::new("Console.WriteLine").parameter("string value"),
            Signature::new("Console.WriteLine").parameter("int value"),
        ],
        "ResumeLayout" => {
            vec![Signature::new("ResumeLayout").parameter("bool performLayout")]
        }
        "AddRange" => vec![Signature::new("AddRange").parameter("Control[] controls")],
        "Select" => vec![
            Signature::new("Select")
                .parameter("int start")
                .parameter("int length"),
        ],
        _ => Vec::new(),
    }
}

fn class_kind_rank(kind: outline::Kind) -> u8 {
    match kind {
        outline::Kind::Class => 0,
        outline::Kind::Namespace => 1,
        outline::Kind::Method => 2,
        outline::Kind::Property => 3,
        outline::Kind::Field => 4,
        outline::Kind::Event => 5,
    }
}

/// Class View's caption for a member: a method shows its parameter list, a field/property
/// its type. The node key carries the owner and name for navigation.
fn add_class_member(
    tree: &mut TreeView<Msg>,
    parent: NodeId,
    ty: &outline::Type,
    member: &outline::Member,
) {
    let signature = &member.signature;
    let caption = if member.kind == outline::Kind::Method {
        signature
            .find('(')
            .map(|open| format!("{}{}", member.name, &signature[open..]))
            .unwrap_or_else(|| member.name.clone())
    } else if member.kind == outline::Kind::Field || member.kind == outline::Kind::Property {
        format!("{} : {}", member.name, member.type_name)
    } else {
        member.name.clone()
    };
    tree.add_child(
        parent,
        TreeNode::new(caption)
            .key(format!("member:{}:{}", ty.name, member.name))
            .image(glyphs::member_image(member.kind, member.access)),
    );
}

fn browser_kind(name: &str) -> outline::Kind {
    match name {
        "Field" => outline::Kind::Field,
        "Property" => outline::Kind::Property,
        "Event" => outline::Kind::Event,
        "Class" => outline::Kind::Class,
        "Namespace" => outline::Kind::Namespace,
        _ => outline::Kind::Method,
    }
}

fn browser_access(name: &str) -> outline::Access {
    match name {
        "Protected" => outline::Access::Protected,
        "Private" => outline::Access::Private,
        "Published" => outline::Access::Published,
        _ => outline::Access::Public,
    }
}

/// Bold signatures, ordinary summaries: the Object Browser indents the summary line, so
/// the highlighter can tell the two apart without keeping state.
fn browser_highlighter(line: &str, spans: &mut Vec<Span>) {
    if !line.is_empty() && !line.starts_with(' ') {
        spans.push(Span::new(0, line.chars().count(), Color::rgb(0x000080)).bold());
    }
}

/// The line (1-based) containing `needle`, for the Task List's jumps.
fn line_of(needle: &str) -> usize {
    CODE_SOURCE
        .iter()
        .position(|line| line.contains(needle))
        .map_or(1, |index| index + 1)
}

/// The byte offset of the start of a 1-based line in the CRLF-joined source.
fn line_offset(line: usize) -> usize {
    CODE_SOURCE
        .iter()
        .take(line.saturating_sub(1))
        .map(|text| text.len() + 1)
        .sum()
}

/// Whether a file name matches a VS.NET File types string such as `*.*; *.cs`.
fn file_matches_types(name: &str, types: &str) -> bool {
    let name = name.to_lowercase();
    types.split(';').any(|pattern| {
        let pattern = pattern.trim().to_lowercase();
        if pattern.is_empty() {
            return false;
        }
        if pattern == "*" || pattern == "*.*" {
            return true;
        }
        match pattern.strip_prefix('*') {
            Some(suffix) => name.ends_with(suffix),
            None => name == pattern,
        }
    })
}

/// The character offset of a one-based line and zero-based column in arbitrary text.
fn offset_of(text: &str, line: usize, column: usize) -> usize {
    text.split('\n')
        .take(line.saturating_sub(1))
        .map(|source| source.chars().count() + 1)
        .sum::<usize>()
        + column
}

/// The identifier at a character index, or an empty string.
fn word_at(text: &str, index: usize) -> String {
    let chars: Vec<char> = text.chars().collect();
    let mut start = index.min(chars.len());
    while start > 0 && (chars[start - 1].is_alphanumeric() || chars[start - 1] == '_') {
        start -= 1;
    }
    let mut end = index.min(chars.len());
    while end < chars.len() && (chars[end].is_alphanumeric() || chars[end] == '_') {
        end += 1;
    }
    chars[start..end].iter().collect()
}

/// VS.NET's data tip: the value of the identifier under the pointer while the run is broken.
fn debug_hover(
    values: &std::sync::Mutex<Vec<(String, String)>>,
    text: &str,
    index: usize,
) -> Option<String> {
    let word = word_at(text, index);
    if word.is_empty() {
        return None;
    }
    let values = values.lock().ok()?;
    values
        .iter()
        .find(|(name, _)| name.eq_ignore_ascii_case(&word) || name.ends_with(&word))
        .map(|(name, value)| format!("{name} = {value}"))
}

impl Workbench {
    /// Rebuilds the Class View from the live Form1.cs outline, keeping the selected key.
    fn refresh_class_view(&mut self, ui: &mut Ui<Msg>) {
        let selected = ui[self.class_view]
            .selected()
            .and_then(|node| ui[self.class_view].key(node).map(str::to_owned));
        let tree = &mut ui[self.class_view];
        tree.clear();
        let project = tree.add_root(
            TreeNode::new("BevelApp1")
                .key("project")
                .image(icon::SOLUTION),
        );
        for namespace in &self.outline.namespaces {
            let namespace_node = tree.add_child(
                project,
                TreeNode::new(format!("{{}} {namespace}"))
                    .key("namespace")
                    .image(glyphs::member_image(
                        outline::Kind::Namespace,
                        outline::Access::Public,
                    )),
            );
            if let Some(namespace_node) = namespace_node {
                for ty in self
                    .outline
                    .types
                    .iter()
                    .filter(|ty| ty.namespace.as_deref() == Some(namespace.as_str()))
                {
                    let Some(class) = tree.add_child(
                        namespace_node,
                        TreeNode::new(&ty.name)
                            .key(format!("type:{}", ty.name))
                            .image(glyphs::member_image(outline::Kind::Class, ty.access)),
                    ) else {
                        continue;
                    };
                    if let Some(base) = &ty.base
                        && let Some(bases) = tree.add_child(
                            class,
                            TreeNode::new("Bases and Interfaces")
                                .key(format!("bases:{}", ty.name))
                                .image(glyphs::icon::CLASS),
                        )
                    {
                        tree.add_child(
                            bases,
                            TreeNode::new(base)
                                .key(format!("base:{}:{}", ty.name, base))
                                .image(glyphs::member_image(
                                    outline::Kind::Class,
                                    outline::Access::Public,
                                )),
                        );
                        tree.expand(bases);
                    }
                    self.add_class_members(tree, class, ty);
                    tree.expand(class);
                }
                for folder in &self.class_folders {
                    tree.add_child(
                        namespace_node,
                        TreeNode::new(folder)
                            .key(format!("folder:{folder}"))
                            .image(icon::FOLDER),
                    );
                }
                tree.expand(namespace_node);
            }
        }
        tree.expand(project);
        if let Some(key) = selected
            && let Some(node) = tree.find(&key)
        {
            tree.set_selected(Some(node));
        }
    }

    /// Adds a type's members in the current Class View order.
    fn add_class_members(&self, tree: &mut TreeView<Msg>, class: NodeId, ty: &outline::Type) {
        let mut members: Vec<&outline::Member> = ty.members.iter().collect();
        match self.class_sort {
            ClassSort::Type => members.sort_by(|a, b| {
                class_kind_rank(a.kind)
                    .cmp(&class_kind_rank(b.kind))
                    .then_with(|| a.name.cmp(&b.name))
            }),
            ClassSort::Alphabetic => members.sort_by(|a, b| a.name.cmp(&b.name)),
            ClassSort::Access => {
                for access in [
                    outline::Access::Public,
                    outline::Access::Protected,
                    outline::Access::Private,
                ] {
                    let group_members: Vec<&outline::Member> = ty
                        .members
                        .iter()
                        .filter(|member| member.access == access)
                        .collect();
                    if group_members.is_empty() {
                        continue;
                    }
                    let Some(group) = tree.add_child(
                        class,
                        TreeNode::new(access.name())
                            .key(format!("access:{}:{}", ty.name, access.name()))
                            .image(icon::FOLDER),
                    ) else {
                        continue;
                    };
                    for member in group_members {
                        add_class_member(tree, group, ty, member);
                    }
                    tree.expand(group);
                }
                return;
            }
        }
        for member in members {
            add_class_member(tree, class, ty, member);
        }
    }

    /// The Class View selection: a member becomes the Properties window's read-only subject.
    fn class_changed(&mut self, ui: &mut Ui<Msg>, node: Option<NodeId>) {
        let key = node.and_then(|node| ui[self.class_view].key(node).map(str::to_owned));
        let Some(key) = key else {
            self.class_selection = None;
            self.refresh_inspector(ui);
            return;
        };
        if let Some(rest) = key.strip_prefix("member:")
            && let Some((owner, name)) = rest.split_once(':')
            && let Some(member) = self.outline.member(owner, name)
        {
            self.class_selection = Some(ClassSelection {
                owner: owner.to_owned(),
                name: member.name.clone(),
                kind: member.kind,
                access: member.access,
                type_name: member.type_name.clone(),
                line: member.line,
            });
        } else if let Some(name) = key.strip_prefix("type:")
            && let Some(ty) = self.outline.type_named(name)
        {
            self.class_selection = Some(ClassSelection {
                owner: ty.name.clone(),
                name: ty.name.clone(),
                kind: outline::Kind::Class,
                access: ty.access,
                type_name: ty.base.clone().unwrap_or_else(|| "Class".to_owned()),
                line: ty.line,
            });
        } else {
            self.class_selection = None;
        }
        self.refresh_inspector(ui);
        if self.class_selection.is_some() {
            ui[self.properties].set_selected(prop::CLASS_NAME);
        }
        ui[self.status].set_text(
            0,
            self.class_selection
                .as_ref()
                .map_or_else(|| "Class View".to_owned(), |sel| sel.name.clone()),
        );
    }

    /// Opens the selected Class View member in Form1.cs.
    fn open_class_node(&mut self, ui: &mut Ui<Msg>) {
        let Some(sel) = self.class_selection.clone() else {
            return;
        };
        if sel.kind == outline::Kind::Class {
            if let Some(ty) = self.outline.type_named(&sel.name) {
                self.jump_code(ui, ty.line, ty.column, ty.name.chars().count());
            }
            return;
        }
        let Some(member) = self.outline.member(&sel.owner, &sel.name) else {
            return;
        };
        self.jump_code(ui, member.line, member.column, member.name.chars().count());
    }

    /// Moves the code caret to a one-based line and selects the name there.
    fn jump_code(&mut self, ui: &mut Ui<Msg>, line: usize, column: usize, length: usize) {
        let text = ui[self.code].text().to_owned();
        let offset: usize = text
            .split('\n')
            .take(line.saturating_sub(1))
            .map(|source| source.chars().count() + 1)
            .sum::<usize>()
            + column;
        ui.activate_panel(self.code_doc);
        ui[self.code].set_caret(offset);
        ui[self.code].set_selection(offset, offset + length);
        ui.focus(self.code);
        self.update_position(ui);
        ui[self.status].set_text(0, format!("Form1.cs ({line}, {})", column + 1));
    }

    fn schedule_outline(&mut self, ui: &mut Ui<Msg>) {
        if let Some(timer) = self.outline_timer.take() {
            ui.kill_timer(timer);
        }
        self.outline_timer = Some(ui.set_timer(OUTLINE_DELAY, Msg::OutlineRefresh));
    }

    /// Creates the Object Browser document on first use.
    fn show_object_browser(&mut self, ui: &mut Ui<Msg>) {
        if let Some(browser) = &self.object_browser {
            ui.show_panel(browser.doc);
            ui.activate_panel(browser.doc);
            return;
        }
        let (doc, body) = ui.dock_document(
            self.outer,
            DockPanel::new("Object Browser").id("object_browser"),
            Panel::new().bevel_outer(Bevel::None),
        );
        let browse_bar = ui.add(
            body,
            Panel::new()
                .align(Align::Top)
                .bounds(0, 0, 0, 28)
                .bevel_outer(Bevel::None),
        );
        ui.add(browse_bar, Label::new("&Browse:").bounds(6, 7, 52, 14));
        let browse = ui.add(
            browse_bar,
            ComboBox::new()
                .style(ComboStyle::DropDownList)
                .items(["Active Project", "Selected Components"])
                .with_selected(self.browser_scope.min(1))
                .bounds(62, 4, 190, 21)
                .on_change(Msg::BrowserScope),
        );
        let description_bar = ui.add(
            body,
            Panel::new()
                .align(Align::Bottom)
                .bounds(0, 0, 0, 66)
                .bevel_outer(Bevel::None),
        );
        let description = ui.add(
            description_bar,
            Memo::new("")
                .read_only(true)
                .align(Align::Client)
                .word_wrap(true)
                .with_scroll_bars(ScrollBars::Vertical)
                .highlighter(browser_highlighter),
        );
        let split = ui.add(
            body,
            Panel::new().align(Align::Client).bevel_outer(Bevel::None),
        );
        let tree = ui.add(
            split,
            TreeView::new()
                .align(Align::Left)
                .bounds(0, 0, 210, 0)
                .with_images(glyphs::images())
                .hide_selection(false)
                .on_change(Msg::BrowserTree),
        );
        let members = ui.add(
            split,
            ListView::new()
                .align(Align::Client)
                .with_images(glyphs::images())
                .column(Column::new("Name").with_width(170))
                .column(Column::new("Type").with_width(130))
                .column(Column::new("Access").with_width(80))
                .on_change(Msg::BrowserMember),
        );
        self.object_browser = Some(ObjectBrowser {
            doc,
            browse,
            tree,
            members,
            description,
        });
        self.populate_browser_tree(ui);
        ui.activate_panel(doc);
        ui[self.status].set_text(0, "Object Browser");
    }

    fn populate_browser_tree(&mut self, ui: &mut Ui<Msg>) {
        let Some(browser) = &self.object_browser else {
            return;
        };
        let selected = ui[browser.tree]
            .selected()
            .and_then(|node| ui[browser.tree].key(node).map(str::to_owned));
        let tree = &mut ui[browser.tree];
        tree.clear();
        for assembly in browser::ASSEMBLIES {
            if self.browser_scope == 0 && assembly.name != "BevelApp1" {
                continue;
            }
            let root = tree.add_root(
                TreeNode::new(assembly.name)
                    .key(format!("assembly:{}", assembly.name))
                    .image(icon::SOLUTION),
            );
            for ty in assembly.types {
                tree.add_child(
                    root,
                    TreeNode::new(ty.name)
                        .key(format!("type:{}:{}", assembly.name, ty.full_name))
                        .image(glyphs::member_image(
                            outline::Kind::Class,
                            outline::Access::Public,
                        )),
                );
            }
            tree.expand(root);
        }
        if let Some(key) = selected
            && let Some(node) = tree.find(&key)
        {
            tree.set_selected(Some(node));
        }
    }

    fn browser_selected(&mut self, ui: &mut Ui<Msg>) {
        let Some(browser) = &self.object_browser else {
            return;
        };
        let key = ui[browser.tree]
            .selected()
            .and_then(|node| ui[browser.tree].key(node).map(str::to_owned));
        let Some(key) = key else {
            return;
        };
        let Some(rest) = key.strip_prefix("type:") else {
            self.browser_type = None;
            ui[browser.members].set_items(Vec::<ListItem>::new());
            return;
        };
        let Some((assembly, full_name)) = rest.split_once(':') else {
            return;
        };
        let ty = browser::ASSEMBLIES
            .iter()
            .find(|item| item.name == assembly)
            .and_then(|item| item.types.iter().find(|ty| ty.full_name == full_name));
        let Some(ty) = ty else {
            return;
        };
        self.browser_type = Some(ty);
        let items: Vec<ListItem> = ty
            .members
            .iter()
            .map(|member| {
                ListItem::new(member.name)
                    .image(glyphs::member_image(
                        browser_kind(member.kind),
                        browser_access(member.access),
                    ))
                    .subitem(member.type_name)
                    .subitem(member.access)
            })
            .collect();
        ui[browser.members].set_items(items);
        ui[browser.members].set_selected(None);
        self.show_browser_description(ui, ty.signature, ty.summary);
        ui[self.status].set_text(0, ty.full_name);
    }

    fn browser_member_selected(&mut self, ui: &mut Ui<Msg>, row: Option<usize>) {
        let (Some(ty), Some(row)) = (self.browser_type, row) else {
            return;
        };
        let Some(member) = ty.members.get(row) else {
            return;
        };
        self.show_browser_description(ui, member.signature, member.summary);
        ui[self.status].set_text(0, format!("{}::{}", ty.full_name, member.name));
    }

    fn show_browser_description(&self, ui: &mut Ui<Msg>, signature: &str, summary: &str) {
        let Some(browser) = &self.object_browser else {
            return;
        };
        // The summary is indented so the description highlighter can tell it from the
        // signature line without keeping any state.
        ui[browser.description].set_text(format!("{signature}\r\n    {summary}"));
        ui[browser.description].set_caret(0);
    }

    fn show_find_symbol(&mut self, ui: &mut Ui<Msg>) {
        if self
            .find_symbol_dialog
            .as_ref()
            .is_some_and(|dialog| ui.form_rect(dialog.form).is_some())
        {
            return;
        }
        let mut form = ui
            .form()
            .caption("Find Symbol")
            .size(430, 210)
            .border(bevel::BorderStyle::Dialog)
            .modal(self.form)
            .centered()
            .on_result(Msg::FindSymbolResult);
        form.add(Label::new("Find &what:").bounds(12, 12, 80, 14));
        let what = form.add(
            ComboBox::new()
                .items(["Button", "Form", "Show", "Click"])
                .bounds(12, 30, 396, 21),
        );
        form.add(Label::new("&Look in:").bounds(12, 60, 80, 14));
        let look_in = form.add(
            ComboBox::new()
                .style(ComboStyle::DropDownList)
                .items(["Active Project", "Selected Components", "All Components"])
                .with_selected(2)
                .bounds(12, 78, 396, 21),
        );
        let match_case = form.add(CheckBox::new("Match &case").bounds(12, 110, 120, 17));
        let whole_word = form.add(CheckBox::new("Match &whole word").bounds(150, 110, 140, 17));
        form.add(
            Button::new("&Find")
                .default(true)
                .modal_result(bevel::ModalResult::Ok)
                .bounds(250, 140, 75, 25),
        );
        form.add(
            Button::new("Cancel")
                .cancel(true)
                .modal_result(bevel::ModalResult::Cancel)
                .bounds(333, 140, 75, 25),
        );
        let form = form.id();
        ui.focus(what);
        self.find_symbol_dialog = Some(FindSymbolDialog {
            form,
            what,
            look_in,
            match_case,
            whole_word,
        });
    }

    fn run_find_symbol(&mut self, ui: &mut Ui<Msg>) {
        let Some(dialog) = self.find_symbol_dialog.take() else {
            return;
        };
        let query = ui[dialog.what].text().trim().to_owned();
        let scope = ui[dialog.look_in].selected().unwrap_or(2);
        let match_case = ui[dialog.match_case].is_checked();
        let whole_word = ui[dialog.whole_word].is_checked();
        if query.is_empty() {
            ui[self.status].set_text(0, "Find Symbol: enter a name");
            return;
        }
        self.symbol_hits = browser::find_symbols(&query, scope, match_case, whole_word);
        if self.symbol_panel.is_none() {
            let (panel, list) = ui.dock_tool(
                self.outer,
                DockPanel::new("Find Symbol Results").id("find_symbol"),
                DockSide::Bottom,
                ListView::new()
                    .with_images(glyphs::images())
                    .column(Column::new("Name").with_width(180))
                    .column(Column::new("Kind").with_width(80))
                    .column(Column::new("Assembly").with_width(130))
                    .column(Column::new("Type").with_width(160))
                    .on_activate(Msg::SymbolActivated),
            );
            self.symbol_panel = Some(panel);
            self.symbol_list = Some(list);
        }
        let items: Vec<ListItem> = self
            .symbol_hits
            .iter()
            .map(|hit| {
                ListItem::new(hit.name)
                    .image(glyphs::member_image(
                        browser_kind(hit.kind),
                        outline::Access::Public,
                    ))
                    .subitem(hit.kind)
                    .subitem(hit.assembly)
                    .subitem(hit.container)
            })
            .collect();
        let count = items.len();
        if let Some(list) = self.symbol_list {
            ui[list].set_items(items);
        }
        if let Some(panel) = self.symbol_panel {
            ui.show_panel(panel);
            ui.activate_panel(panel);
        }
        ui[self.status].set_text(
            0,
            if count == 0 {
                format!("Find Symbol: no matches for {query}")
            } else {
                format!("Find Symbol: {count} match(es)")
            },
        );
    }

    fn symbol_activated(&mut self, ui: &mut Ui<Msg>, index: usize) {
        let Some(hit) = self.symbol_hits.get(index).cloned() else {
            return;
        };
        if hit.assembly != "BevelApp1" {
            ui[self.status].set_text(0, format!("{} - {}", hit.signature, hit.summary));
            return;
        }
        if let Some(ty) = self.outline.type_named(hit.container) {
            if let Some(member) = ty.members.iter().find(|member| member.name == hit.name) {
                self.jump_code(ui, member.line, member.column, member.name.chars().count());
                return;
            }
            self.jump_code(ui, ty.line, ty.column, ty.name.chars().count());
        }
    }

    fn component_names(&self) -> Vec<String> {
        self.components
            .iter()
            .map(|component| format!("{} - {}", component.name, component.kind.type_name()))
            .collect()
    }

    /// The selected menu item's rows (VS.NET's Properties window shows Text, (Name),
    /// Checked, Enabled, Shortcut and Visible).
    fn menu_property_rows(&self) -> Vec<PropertyRow> {
        let Some(path) = &self.menu_selection else {
            return Vec::new();
        };
        let Some(item) = menu_item_at(&self.menu_items, path) else {
            return Vec::new();
        };
        vec![
            PropertyRow::text("Text", item.text.clone())
                .id(prop::MENU_TEXT)
                .category_of("Design")
                .with_description("The caption shown on the menu item."),
            PropertyRow::text("(Name)", item.name.clone())
                .id(prop::MENU_NAME)
                .category_of("Design")
                .with_description("The name used in code to refer to the menu item."),
            PropertyRow::bool("Checked", item.checked)
                .id(prop::MENU_CHECKED)
                .category_of("Appearance")
                .with_description("Determines whether a check mark appears beside the item."),
            PropertyRow::bool("Enabled", item.enabled)
                .id(prop::MENU_ENABLED)
                .category_of("Behavior")
                .with_description("Determines whether the item can be chosen."),
            PropertyRow::choice(
                "Shortcut",
                SHORTCUTS,
                SHORTCUTS
                    .iter()
                    .position(|text| {
                        let value = if *text == "(none)" {
                            None
                        } else {
                            parse_shortcut(text)
                        };
                        value == item.shortcut
                    })
                    .unwrap_or(0),
            )
            .id(prop::MENU_SHORTCUT)
            .category_of("Misc")
            .with_description("The key combination that chooses the item."),
            PropertyRow::bool("Visible", item.visible)
                .id(prop::MENU_VISIBLE)
                .category_of("Behavior")
                .with_description("Determines whether the item is shown."),
        ]
    }

    fn property_rows(&self) -> Vec<PropertyRow> {
        if let Some(key) = &self.property_file
            && let Some([(_, action), (_, tool), (_, name), (_, path)]) =
                self.solution_model.file_properties(key)
        {
            return vec![
                PropertyRow::read_only("Build Action", action)
                    .id(prop::FILE_ACTION)
                    .category_of("Misc")
                    .with_description("How the file is used by the build."),
                PropertyRow::read_only("Custom Tool", tool)
                    .id(prop::FILE_TOOL)
                    .category_of("Misc")
                    .with_description("The tool that runs on the file before it is compiled."),
                PropertyRow::read_only("File Name", name)
                    .id(prop::FILE_NAME)
                    .category_of("Misc")
                    .with_description("The file's name in the project."),
                PropertyRow::read_only("Full Path", path)
                    .id(prop::FILE_PATH)
                    .category_of("Misc")
                    .with_description("The file's full path."),
            ];
        }
        if let Some(selection) = &self.class_selection {
            return vec![
                PropertyRow::read_only("Name", selection.name.clone())
                    .id(prop::CLASS_NAME)
                    .category_of("Class View")
                    .with_description(format!("The {} name in Form1.cs.", selection.kind.name())),
                PropertyRow::read_only("Access", selection.access.name())
                    .id(prop::CLASS_ACCESS)
                    .category_of("Class View")
                    .with_description("The declared access."),
                PropertyRow::read_only("Type", selection.type_name.clone())
                    .id(prop::CLASS_TYPE)
                    .category_of("Class View")
                    .with_description("The declared type or return type."),
                PropertyRow::read_only("Line", selection.line.to_string())
                    .id(prop::CLASS_LINE)
                    .category_of("Class View")
                    .with_description("The one-based line in Form1.cs."),
            ];
        }
        if self.menu_selection.is_some() {
            return self.menu_property_rows();
        }
        let c = &self.components[self.selected];
        let d = self.defaults.iter().find(|d| d.id == c.id).unwrap_or(c);
        let mut rows = vec![
            PropertyRow::text("(Name)", c.name.clone())
                .id(prop::NAME)
                .category_of("Design")
                .default_value(Value::Text(d.name.clone()))
                .with_description("The name used in code to refer to the object."),
            PropertyRow::bool("Locked", c.locked)
                .id(prop::LOCKED)
                .category_of("Design")
                .default_value(Value::Bool(d.locked))
                .with_description(
                    "Determines whether the object can be moved or resized in the designer.",
                ),
            PropertyRow::read_only("GenerateMember", "True")
                .id(prop::GENERATE_MEMBER)
                .category_of("Design")
                .with_description(
                    "Determines whether a member variable is generated for this object.",
                ),
            PropertyRow::ellipsis("Location", format!("{}, {}", c.left, c.top))
                .id(prop::LOCATION)
                .category_of("Layout")
                .default_value(Value::Text(format!("{}, {}", d.left, d.top)))
                .with_description(
                    "The upper-left corner of the object, in pixels, relative to its container.",
                )
                .child(
                    PropertyRow::integer("X", c.left, 0, 4000)
                        .id(prop::X)
                        .default_value(Value::Integer(d.left))
                        .with_description("The horizontal position of the object's left edge."),
                )
                .child(
                    PropertyRow::integer("Y", c.top, 0, 4000)
                        .id(prop::Y)
                        .default_value(Value::Integer(d.top))
                        .with_description("The vertical position of the object's top edge."),
                ),
            PropertyRow::ellipsis("Size", format!("{}, {}", c.width, c.height))
                .id(prop::SIZE)
                .category_of("Layout")
                .default_value(Value::Text(format!("{}, {}", d.width, d.height)))
                .with_description("The width and height of the object, in pixels.")
                .child(
                    PropertyRow::integer("Width", c.width, 8, 4000)
                        .id(prop::WIDTH)
                        .default_value(Value::Integer(d.width))
                        .with_description("The width of the object, in pixels."),
                )
                .child(
                    PropertyRow::integer("Height", c.height, 8, 4000)
                        .id(prop::HEIGHT)
                        .default_value(Value::Integer(d.height))
                        .with_description("The height of the object, in pixels."),
                ),
            PropertyRow::choice("Dock", DOCKS, c.dock)
                .id(prop::DOCK)
                .category_of("Layout")
                .default_value(Value::Enum(d.dock))
                .with_description("The edges of the container the object is docked to."),
            PropertyRow::integer("TabIndex", c.tab_index, 0, 999)
                .id(prop::TAB_INDEX)
                .category_of("Layout")
                .default_value(Value::Integer(d.tab_index))
                .with_description("The position of the object in the container's tab order."),
            PropertyRow::color("BackColor", c.back_color)
                .id(prop::BACK_COLOR)
                .category_of("Appearance")
                .dialog()
                .default_value(Value::Color(d.back_color))
                .with_description("The background color of the object."),
            PropertyRow::choice("BorderStyle", BORDERS, c.border)
                .id(prop::BORDER)
                .category_of("Appearance")
                .default_value(Value::Enum(d.border))
                .with_description("The border style of the object."),
            PropertyRow::ellipsis("Font", format!("{}, {}pt", c.font_name, c.font_size))
                .id(prop::FONT)
                .category_of("Appearance")
                .default_value(Value::Text(format!("{}, {}pt", d.font_name, d.font_size)))
                .with_description("The font used to display text in the object.")
                .child(
                    PropertyRow::text("Name", c.font_name.clone())
                        .id(prop::FONT_NAME)
                        .default_value(Value::Text(d.font_name.clone()))
                        .with_description("The typeface name."),
                )
                .child(
                    PropertyRow::integer("Size", c.font_size, 1, 1638)
                        .id(prop::FONT_SIZE)
                        .default_value(Value::Integer(d.font_size))
                        .with_description("The size of the face, in points."),
                )
                .child(
                    PropertyRow::set("Style", c.font_style.clone())
                        .id(prop::FONT_STYLE)
                        .default_value(Value::Set(d.font_style.clone()))
                        .with_description("The style of the face, such as Bold or Italic."),
                ),
            PropertyRow::color("ForeColor", c.fore_color)
                .id(prop::FORE_COLOR)
                .category_of("Appearance")
                .dialog()
                .default_value(Value::Color(d.fore_color))
                .with_description("The foreground color of the object's text."),
            PropertyRow::text("Text", c.text.clone())
                .id(prop::TEXT)
                .category_of("Appearance")
                .default_value(Value::Text(d.text.clone()))
                .with_description("The text associated with the object."),
            PropertyRow::bool("Enabled", c.enabled)
                .id(prop::ENABLED)
                .category_of("Behavior")
                .default_value(Value::Bool(d.enabled))
                .with_description("Determines whether the object can respond to user input."),
            PropertyRow::bool("Visible", c.visible)
                .id(prop::VISIBLE)
                .category_of("Behavior")
                .default_value(Value::Bool(d.visible))
                .with_description("Determines whether the object is displayed."),
            PropertyRow::read_only("(DataBindings)", "(none)")
                .id(prop::DATA_BINDINGS)
                .category_of("Misc")
                .with_description("The data bindings for the object."),
            PropertyRow::text("Tag", c.tag.clone())
                .id(prop::TAG)
                .category_of("Misc")
                .default_value(Value::Text(d.tag.clone()))
                .with_description("A user-defined value associated with the object."),
        ];
        // The grid owns the order: category metadata groups and sorts these rows.
        rows.shrink_to_fit();
        rows
    }

    /// Rewrites the object box and the Properties grid, keeping the selected row by id.
    /// Opens a Solution Explorer entry: the designer for the form files, the code page for
    /// the rest.
    fn open_solution_entry(&mut self, ui: &mut Ui<Msg>, key: &str, report: bool) {
        self.property_file = None;
        if key == "form1" || key == "designer" {
            ui.activate_panel(self.designer_doc);
            self.select_component(ui, 0);
            if report {
                ui[self.status].set_text(
                    0,
                    if key == "form1" {
                        "Form1.cs [Design]"
                    } else {
                        key
                    },
                );
            }
            return;
        }
        if let Some(file) = self.solution_model.file(key).cloned() {
            match file.doc {
                Some(doc) if key == "assembly" || key == "config" => ui.activate_panel(doc),
                Some(doc) => ui.activate_panel(doc),
                None => ui.activate_panel(self.code_doc),
            }
            if report {
                ui[self.status].set_text(0, file.name);
            }
            return;
        }
        if let Some(reference) = self.solution_model.reference(key) {
            if report {
                ui[self.status].set_text(0, reference.name.clone());
            }
            return;
        }
        if report {
            ui[self.status].set_text(0, "Solution Explorer");
        }
    }

    /// The Solution Explorer's context menu for the node under `point`.
    fn solution_context_menu(&mut self, ui: &mut Ui<Msg>, point: Point) -> bool {
        let (Some(rect), Some(origin)) = (
            ui.widget_rect(self.solution),
            ui.form_client_origin(self.form),
        ) else {
            return false;
        };
        // Context-menu points are form-client coordinates.
        let rect = rect.translate(Point::new(-origin.x, -origin.y));
        if !rect.contains(point) {
            return false;
        }
        let local = Point::new(point.x - rect.x, point.y - rect.y);
        let font = ui.font().cloned();
        let metrics = ui.theme_metrics();
        let Some(node) = ui[self.solution].hit_test(local, font.as_ref(), &metrics) else {
            return false;
        };
        let Some(key) = ui[self.solution].key(node).map(str::to_owned) else {
            return false;
        };
        ui[self.solution].set_selected(Some(node));
        self.solution_model.selected = Some(key.clone());
        let Some(kind) = self.solution_model.kind(&key) else {
            return false;
        };
        let command = |command: SolutionCommand, key: &str| {
            MenuItem::new(command.label()).on_click(Msg::ProjectMenu(command, key.to_owned()))
        };
        let mut menu = Menu::new();
        match kind {
            solution::NodeKind::Solution => {
                menu = menu
                    .item(command(SolutionCommand::BuildSolution, &key))
                    .separator()
                    .item(command(SolutionCommand::Add(0), &key))
                    .item(command(SolutionCommand::Add(1), &key))
                    .separator()
                    .item(command(SolutionCommand::Properties, &key));
            }
            solution::NodeKind::Project => {
                menu = menu
                    .item(command(SolutionCommand::Build, &key))
                    .separator()
                    .submenu(
                        "Add",
                        Menu::new()
                            .item(command(SolutionCommand::Add(0), &key))
                            .item(command(SolutionCommand::Add(1), &key))
                            .separator()
                            .item(command(SolutionCommand::Add(2), &key))
                            .item(command(SolutionCommand::Add(3), &key)),
                    )
                    .item(command(SolutionCommand::AddReference, &key))
                    .separator()
                    .item(command(SolutionCommand::SetStartup, &key))
                    .item(command(SolutionCommand::Remove, &key))
                    .item(command(SolutionCommand::Rename, &key))
                    .separator()
                    .item(command(SolutionCommand::Properties, &key));
            }
            solution::NodeKind::Folder => {
                menu = menu
                    .submenu(
                        "Add",
                        Menu::new()
                            .item(command(SolutionCommand::Add(0), &key))
                            .item(command(SolutionCommand::Add(1), &key))
                            .item(command(SolutionCommand::Add(2), &key)),
                    )
                    .item(command(SolutionCommand::Remove, &key))
                    .item(command(SolutionCommand::Rename, &key));
            }
            solution::NodeKind::References | solution::NodeKind::Reference => {
                menu = menu.item(command(SolutionCommand::AddReference, &key));
            }
            solution::NodeKind::File => {
                menu = menu
                    .item(command(SolutionCommand::Open, &key))
                    .item(command(SolutionCommand::OpenWith, &key))
                    .separator()
                    .item(command(SolutionCommand::ViewCode, &key))
                    .item(command(SolutionCommand::ViewDesigner, &key))
                    .separator()
                    .item(command(SolutionCommand::Exclude, &key))
                    .item(command(SolutionCommand::Delete, &key))
                    .item(command(SolutionCommand::Rename, &key))
                    .separator()
                    .item(command(SolutionCommand::Properties, &key));
            }
        }
        ui.popup_menu(self.form, menu, point);
        true
    }

    fn solution_menu_command(&mut self, ui: &mut Ui<Msg>, command: SolutionCommand, key: &str) {
        let key = if key.is_empty() {
            self.solution_model
                .selected
                .clone()
                .or_else(|| {
                    ui[self.solution]
                        .selected()
                        .and_then(|node| ui[self.solution].key(node).map(str::to_owned))
                })
                .unwrap_or_default()
        } else {
            key.to_owned()
        };
        match command {
            SolutionCommand::BuildSolution | SolutionCommand::Build => self.start_build(ui),
            SolutionCommand::Add(0) => {
                if key == "solution" {
                    self.show_new_item(ui, NewItemMode::Project);
                } else {
                    self.show_new_item(ui, NewItemMode::File);
                }
            }
            SolutionCommand::Add(1) => {
                if key == "solution" {
                    self.update_inner(Msg::OpenProject, ui);
                } else {
                    self.add_item_file = true;
                    self.show_file_dialog(false, ui);
                }
            }
            SolutionCommand::Add(2) => {
                let name = format!("New Folder {}", self.solution_model.folders.len() + 1);
                self.solution_model.add_folder(&name);
                self.solution_model.refresh(&mut ui[self.solution]);
                ui[self.status].set_text(0, format!("Added {name}"));
            }
            SolutionCommand::Add(3) => self.add_class(ui),
            SolutionCommand::AddReference => self.show_reference_dialog(ui),
            SolutionCommand::SetStartup => {
                if let Some(project) = self.solution_model.project.rsplit('.').next() {
                    self.solution_model.startup = project.to_owned();
                }
                self.solution_model.refresh(&mut ui[self.solution]);
                let text = format!("{} is the startup project", self.solution_model.project);
                ui[self.status].set_text(0, text);
            }
            SolutionCommand::Remove => {
                self.solution_model.files.clear();
                self.solution_model.folders.clear();
                self.solution_model.refresh(&mut ui[self.solution]);
                ui[self.status].set_text(0, "Removed the project from the solution");
            }
            SolutionCommand::Rename => {
                if let Some(node) = ui[self.solution].find(&key) {
                    ui[self.solution].begin_edit(node);
                    ui.focus(self.solution);
                }
            }
            SolutionCommand::Properties => {
                if self.solution_model.file(&key).is_some() {
                    self.property_file = Some(key.clone());
                    self.refresh_inspector(ui);
                    ui[self.status].set_text(0, "Properties");
                } else {
                    ui[self.status].set_text(0, "Properties");
                }
            }
            SolutionCommand::Open => self.open_solution_entry(ui, &key, true),
            SolutionCommand::OpenWith => {
                ui[self.status].set_text(0, "Open With...: the demo opens the editor");
                self.open_solution_entry(ui, &key, false);
            }
            SolutionCommand::ViewCode => {
                ui.activate_panel(self.code_doc);
                ui[self.status].set_text(0, "Form1.cs");
            }
            SolutionCommand::ViewDesigner => {
                ui.activate_panel(self.designer_doc);
                self.select_component(ui, 0);
                ui[self.status].set_text(0, "Form1.cs [Design]");
            }
            SolutionCommand::Exclude => {
                if let Some(name) = self.solution_model.exclude(&key) {
                    self.solution_model.refresh(&mut ui[self.solution]);
                    ui[self.status].set_text(0, format!("Excluded {name} from the project"));
                }
            }
            SolutionCommand::Delete => {
                if let Some(name) = self.solution_model.remove(&key) {
                    self.solution_model.refresh(&mut ui[self.solution]);
                    ui[self.status].set_text(0, format!("Deleted {name}"));
                }
            }
            SolutionCommand::Refresh => {
                self.solution_model.refresh(&mut ui[self.solution]);
                ui[self.status].set_text(0, "Solution Explorer refreshed");
            }
            SolutionCommand::Add(_) => {}
        }
    }

    fn rename_solution_entry(&mut self, ui: &mut Ui<Msg>, key: &str, new: &str) {
        let Some((old, new)) = self.solution_model.rename(key, new) else {
            return;
        };
        if old == new {
            return;
        }
        if let Some(file) = self.solution_model.file(key).cloned()
            && let Some(doc) = file.doc
        {
            ui[doc].set_caption(file.name.clone());
        }
        ui.set_caption(
            self.form,
            format!("Bevel Workbench - {}", self.solution_model.project),
        );
        self.solution_model.refresh(&mut ui[self.solution]);
        self.refresh_class_view(ui);
        ui[self.status].set_text(0, format!("Renamed {old} to {new}"));
    }

    fn add_class(&mut self, ui: &mut Ui<Msg>) {
        let number = self.solution_model.files.len() + 1;
        let name = format!("Class{number}.cs");
        let source = format!(
            "using System;\r\n\r\npublic class Class{number}\r\n{{\r\n    public Class{number}()\r\n    {{\r\n    }}\r\n}}\r\n"
        );
        self.add_code_document(&name, &source, ui);
        let doc = self.created_docs.last().copied();
        let key = format!("class{number}");
        let mut file = SolutionFile::code(&key, &name, &format!("C:\\Projects\\BevelApp1\\{name}"));
        file.doc = doc;
        self.solution_model.add_file(file);
        self.solution_model.refresh(&mut ui[self.solution]);
        ui[self.status].set_text(0, format!("Added {name}"));
    }

    fn show_reference_dialog(&mut self, ui: &mut Ui<Msg>) {
        if self.reference_dialog.is_some() {
            return;
        }
        self.reference_dialog = Some(AddReferenceDialog::show(ui, self.form));
    }

    fn show_reference_browse(&mut self, ui: &mut Ui<Msg>) {
        self.reference_file = true;
        self.show_file_dialog(false, ui);
        if self.file.is_none() {
            self.reference_file = false;
        }
    }

    fn refresh_inspector(&mut self, ui: &mut Ui<Msg>) {
        if let Some(key) = &self.property_file
            && let Some(file) = self.solution_model.file(key)
        {
            let name = file.name.clone();
            ui[self.object_box].set_items([name]);
            ui[self.object_box].set_selected(Some(0));
            ui[self.properties].set_sort(bevel::PropertySort::Category);
            ui[self.properties].set_rows(self.property_rows());
            return;
        }
        let names = self.component_names();
        ui[self.object_box].set_items(names);
        let menu_component = self
            .components
            .iter()
            .position(|component| component.kind == Kind::MainMenu);
        ui[self.object_box].set_selected(if self.class_selection.is_some() {
            None
        } else if self.menu_selection.is_some() {
            menu_component
        } else {
            Some(self.selected)
        });
        ui[self.properties].set_sort(if self.categorized {
            bevel::PropertySort::Category
        } else {
            bevel::PropertySort::Name
        });
        ui[self.properties].set_rows(self.property_rows());
    }

    fn select_component(&mut self, ui: &mut Ui<Msg>, index: usize) {
        if index >= self.components.len() {
            return;
        }
        if index != self.selected {
            self.selected = index;
        }
        self.menu_selection = None;
        self.class_selection = None;
        self.property_file = None;
        self.selection = if self.components[index].kind == Kind::Form {
            Vec::new()
        } else {
            vec![self.components[index].id]
        };
        self.refresh_inspector(ui);
        ui[self.properties].set_selected(prop::NAME);
        self.sync_selection(ui);
        self.sync_design(ui);
        self.refresh_edit_menu(ui);
        self.redraw_start(ui);
        let name = self.components[self.selected].name.clone();
        ui[self.status].set_text(0, format!("Selected: {name}"));
        let kind = self.components[self.selected].kind.help_key();
        self.help.set_component(ui, kind);
    }

    fn apply_property(&mut self, ui: &mut Ui<Msg>, id: PropertyId, value: &Value) {
        if self.menu_selection.is_some() {
            self.apply_menu_property(ui, id, value);
            return;
        }
        let selected = self.selected;
        self.push_undo(ui);
        let c = &mut self.components[selected];
        match id {
            prop::NAME => {
                if let Some(text) = value.as_text() {
                    c.name = text.trim().to_owned();
                }
            }
            prop::LOCKED => {
                if let Some(value) = value.as_bool() {
                    c.locked = value;
                }
            }
            prop::X => {
                if let Some(value) = value.as_integer() {
                    c.left = value.max(0);
                }
            }
            prop::Y => {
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
            prop::BACK_COLOR => {
                if let Some(value) = value.as_color() {
                    c.back_color = value;
                }
            }
            prop::BORDER => {
                if let Some(value) = value.as_index() {
                    c.border = value;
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
            prop::FORE_COLOR => {
                if let Some(value) = value.as_color() {
                    c.fore_color = value;
                }
            }
            prop::TEXT => {
                if let Some(text) = value.as_text() {
                    c.text = text.to_owned();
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
            prop::TAB_INDEX => {
                if let Some(value) = value.as_integer() {
                    c.tab_index = value;
                }
            }
            prop::DOCK => {
                if let Some(value) = value.as_index() {
                    c.dock = value;
                }
            }
            prop::TAG => {
                if let Some(text) = value.as_text() {
                    c.tag = text.to_owned();
                }
            }
            _ => {}
        }
        self.refresh_inspector(ui);
        self.sync_design(ui);
        self.refresh_edit_menu(ui);
        let name = self.components[selected].name.clone();
        let display = ui[self.properties]
            .row_by_id(id)
            .map(|row| row.display_text().to_owned())
            .unwrap_or_default();
        ui[self.status].set_text(0, format!("{name}.{} = {display}", property_label(id)));
    }

    /// Applies a Properties-window edit to the selected menu item, then refreshes the
    /// designer's live menu bar and the generated `InitializeComponent` lines.
    fn apply_menu_property(&mut self, ui: &mut Ui<Msg>, id: PropertyId, value: &Value) {
        let Some(path) = self.menu_selection.clone() else {
            return;
        };
        let Some(item) = menu_item_at(&self.menu_items, &path).cloned() else {
            return;
        };
        let mut item = item;
        match id {
            prop::MENU_TEXT => {
                if let Some(text) = value.as_text() {
                    item.text = text.to_owned();
                    if item.name.is_empty() {
                        self.menu_item_count += 1;
                        item.name = menu_name(&item.text, self.menu_item_count);
                    }
                }
            }
            prop::MENU_NAME => {
                if let Some(text) = value.as_text() {
                    item.name = text.trim().to_owned();
                }
            }
            prop::MENU_CHECKED => {
                if let Some(value) = value.as_bool() {
                    item.checked = value;
                }
            }
            prop::MENU_ENABLED => {
                if let Some(value) = value.as_bool() {
                    item.enabled = value;
                }
            }
            prop::MENU_VISIBLE => {
                if let Some(value) = value.as_bool() {
                    item.visible = value;
                }
            }
            prop::MENU_SHORTCUT => {
                if let Some(index) = value.as_index() {
                    item.shortcut = SHORTCUTS.get(index).and_then(|text| parse_shortcut(text));
                }
            }
            _ => return,
        }
        if let Some(current) = menu_item_at_mut(&mut self.menu_items, &path) {
            *current = item;
        }
        self.refresh_inspector(ui);
        self.sync_design(ui);
        self.sync_menu_code(ui);
        let name = menu_item_at(&self.menu_items, &path)
            .map(|item| item.name.clone())
            .unwrap_or_default();
        let display = ui[self.properties]
            .row_by_id(id)
            .map(|row| row.display_text().to_owned())
            .unwrap_or_default();
        ui[self.status].set_text(0, format!("{name}.{} = {display}", menu_property_label(id)));
    }

    /// A user edit in the live menu strip.
    fn apply_menu_event(&mut self, ui: &mut Ui<Msg>, event: MenuPreviewEvent) {
        match event {
            MenuPreviewEvent::Select(path) => {
                self.menu_selection = path.clone();
                if let Some(path) = path {
                    let depth = path.len();
                    self.menu_open = path[..depth.saturating_sub(1)].to_vec();
                    if depth == 1 {
                        self.menu_open = path.clone();
                    }
                }
                self.refresh_inspector(ui);
                self.sync_design(ui);
            }
            MenuPreviewEvent::Create {
                parent,
                index,
                text,
            } => {
                self.menu_item_count += 1;
                let name = menu_name(&text, self.menu_item_count);
                let item = MenuItemModel::new(text, name);
                if let Some(children) = menu_children_at(&mut self.menu_items, &parent) {
                    let index = index.min(children.len());
                    children.insert(index, item);
                    let mut path = parent.clone();
                    path.push(index);
                    self.menu_selection = Some(path.clone());
                    self.menu_open = if path.len() == 1 {
                        path.clone()
                    } else {
                        path[..path.len() - 1].to_vec()
                    };
                }
                self.refresh_inspector(ui);
                self.sync_design(ui);
                self.sync_menu_code(ui);
                if let Some(path) = &self.menu_selection
                    && let Some(item) = menu_item_at(&self.menu_items, path)
                {
                    ui[self.status].set_text(0, format!("{} added", item.name));
                }
            }
            MenuPreviewEvent::Rename { path, text } => {
                if let Some(item) = menu_item_at_mut(&mut self.menu_items, &path) {
                    item.text = text;
                }
                self.refresh_inspector(ui);
                self.sync_design(ui);
                self.sync_menu_code(ui);
            }
            MenuPreviewEvent::Insert(path) => {
                self.menu_item_count += 1;
                let name = menu_name("", self.menu_item_count);
                let item = MenuItemModel::new("", name);
                let parent = &path[..path.len().saturating_sub(1)];
                let index = path.last().copied().unwrap_or(0);
                if let Some(children) = menu_children_at(&mut self.menu_items, parent) {
                    children.insert(index.min(children.len()), item);
                    self.menu_selection = Some(path.clone());
                }
                self.refresh_inspector(ui);
                self.sync_design(ui);
                self.sync_menu_code(ui);
            }
            MenuPreviewEvent::Delete(path) => {
                let parent = &path[..path.len().saturating_sub(1)];
                let index = path.last().copied().unwrap_or(0);
                if let Some(children) = menu_children_at(&mut self.menu_items, parent)
                    && index < children.len()
                {
                    children.remove(index);
                }
                self.menu_selection = (!parent.is_empty()).then(|| parent.to_vec());
                self.menu_open = parent.to_vec();
                self.refresh_inspector(ui);
                self.sync_design(ui);
                self.sync_menu_code(ui);
            }
            MenuPreviewEvent::SelectEmpty { .. } => {}
            MenuPreviewEvent::Activate(_) => {}
            _ => {}
        }
        // The preview's own state may have opened a new panel; keep it after the model
        // refresh.
        if let Some(preview) = ui[self.surface].menu_preview_mut() {
            preview.set_state(self.menu_open.clone(), self.menu_selection.clone());
        }
    }

    fn show_property(&mut self, ui: &mut Ui<Msg>, id: PropertyId) {
        if let Some(selection) = &self.class_selection {
            let label = match id {
                prop::CLASS_ACCESS => "Access",
                prop::CLASS_TYPE => "Type",
                prop::CLASS_LINE => "Line",
                _ => "Name",
            };
            ui[self.status].set_text(0, format!("{}.{}", selection.name, label));
            return;
        }
        if self.menu_selection.is_some() {
            ui[self.status].set_text(0, menu_property_label(id).to_owned());
            return;
        }
        let name = self.components[self.selected].name.clone();
        ui[self.status].set_text(0, format!("{name}.{}", property_label(id)));
    }

    fn open_font_dialog(&mut self, ui: &mut Ui<Msg>) {
        let c = &self.components[self.selected];
        let mut choice = FontChoice::new(c.font_name.clone(), c.font_size.clamp(1, 1638) as u16);
        choice.bold = c.font_style.iter().any(|style| style == "Bold");
        choice.underline = c.font_style.iter().any(|style| style == "Underline");
        choice.strikeout = c.font_style.iter().any(|style| style == "Strikeout");
        choice.color = c.fore_color;
        ui.font_dialog(self.form, choice, Msg::FontPicked);
    }

    fn apply_font(&mut self, ui: &mut Ui<Msg>, choice: FontChoice) {
        self.push_undo(ui);
        let c = &mut self.components[self.selected];
        c.font_name = choice.family;
        c.font_size = i32::from(choice.point_size);
        c.font_style.clear();
        if choice.bold {
            c.font_style.push("Bold".to_owned());
        }
        if choice.underline {
            c.font_style.push("Underline".to_owned());
        }
        if choice.strikeout {
            c.font_style.push("Strikeout".to_owned());
        }
        c.fore_color = choice.color;
        let detail = format!("{}, {}pt", c.font_name, c.font_size);
        let name = c.name.clone();
        self.refresh_inspector(ui);
        self.sync_design(ui);
        self.refresh_edit_menu(ui);
        ui[self.status].set_text(0, format!("{name}.Font = {detail}"));
    }

    fn apply_color(&mut self, ui: &mut Ui<Msg>, color: Color) {
        let Some(target) = self.color_target.take() else {
            return;
        };
        self.push_undo(ui);
        let c = &mut self.components[self.selected];
        match target {
            prop::BACK_COLOR => c.back_color = color,
            prop::FORE_COLOR => c.fore_color = color,
            _ => return,
        }
        self.refresh_inspector(ui);
        self.sync_design(ui);
        self.refresh_edit_menu(ui);
        let name = self.components[self.selected].name.clone();
        ui[self.status].set_text(
            0,
            format!("{name}.{} = {}", property_label(target), color.to_hex()),
        );
    }

    /// Repaints the Start Page's original illustration and its links.
    fn redraw_start(&self, ui: &mut Ui<Msg>) {
        let scheme = ui.scheme().clone();
        let size = ui
            .widget_rect(self.start)
            .map_or(Size::new(800, 520), |rect| rect.size());
        let caption = scheme.active_caption;
        let caption_text = scheme.caption_text;
        let window = scheme.window;
        let face = scheme.button_face;
        let window_text = scheme.window_text;
        let gray = scheme.gray_text;
        let link = scheme.highlight;
        let shadow = scheme.button_shadow;
        let highlight = scheme.button_highlight;
        let accent = scheme.gradient_active_caption;
        ui[self.start].draw(move |d| {
            let width = size.width.max(1);
            d.fill_rect(Rect::new(0, 0, width, size.height.max(1)), window);
            // The banner: a solid caption band with a lighter rule, original art.
            d.fill_rect(Rect::new(0, 0, width, 88), caption);
            d.fill_rect(Rect::new(0, 84, width, 4), accent);
            d.bold_text(Point::new(18, 22), "Bevel Workbench", caption_text);
            d.text(
                Point::new(18, 44),
                "A 2002-era .NET development environment, drawn with bevel.",
                caption_text,
            );
            d.text(
                Point::new(18, 60),
                "Start a project, open a recent one, or pick a document tab.",
                caption_text,
            );
            // The left link column.
            d.fill_rect(Rect::new(0, 88, 190, size.height.saturating_sub(88)), face);
            d.fill_rect(
                Rect::new(189, 88, 1, size.height.saturating_sub(88)),
                shadow,
            );
            d.fill_rect(
                Rect::new(190, 88, 1, size.height.saturating_sub(88)),
                highlight,
            );
            d.bold_text(Point::new(14, 106), "Get Started", window_text);
            for (_, y, _, _, key) in START_HITS {
                if !key.starts_with("link:") {
                    continue;
                }
                let caption = &key[5..];
                d.text(Point::new(14, y + 2), caption, link);
                d.fill_rect(Rect::new(14, y + 14, caption.len() as i32 * 5, 1), link);
            }
            // The main pane's heading and recent-project table.
            d.bold_text(Point::new(212, 108), "Recent Projects", window_text);
            d.fill_rect(Rect::new(212, 132, 420, 22), face);
            d.text(Point::new(218, 138), "Name", gray);
            d.text(Point::new(512, 138), "Modified", gray);
            d.fill_rect(Rect::new(212, 154, 420, 1), shadow);
            for (row, (name, modified)) in [("BevelApp1", "Today"), ("MyFirstApp", "Yesterday")]
                .into_iter()
                .enumerate()
            {
                let y = 160 + row as i32 * 24;
                d.fill_rect(Rect::new(212, y, 420, 24), window);
                d.text(Point::new(218, y + 6), name, link);
                d.text(Point::new(512, y + 6), modified, window_text);
                d.fill_rect(Rect::new(212, y + 23, 420, 1), shadow);
            }
            // The two command buttons, drawn as flat 2002 buttons.
            for (x, caption) in [(212, "Open Project"), (330, "New Project")] {
                let rect = Rect::new(x, 246, 110, 24);
                d.fill_rect(rect, face);
                d.edge(rect, EdgeStyle::Raised);
                let text_width = caption.len() as i32 * 5;
                d.text(
                    Point::new(x + (110 - text_width) / 2, 251),
                    caption,
                    window_text,
                );
            }
            d.text(
                Point::new(212, 292),
                "The Start Page's project list, banner and links are an original drawing.",
                gray,
            );
        });
    }

    /// Pushes the component model into the design surface: the form, a live widget per
    /// control, a tray item per non-visual component, the selection and the armed tool.
    fn sync_design(&self, ui: &mut Ui<Msg>) {
        let Some(form) = self.components.first() else {
            return;
        };
        let has_menu = self
            .components
            .iter()
            .any(|component| component.kind == Kind::MainMenu);
        let menu_component_selected = has_menu
            && self
                .components
                .get(self.selected)
                .is_some_and(|component| component.kind == Kind::MainMenu);
        let menu_editing = has_menu && (menu_component_selected || self.menu_selection.is_some());
        let bar_height = if has_menu && (!self.menu_items.is_empty() || menu_editing) {
            ui.menu_bar_height()
        } else {
            0
        };
        ui[self.surface].set_menu_bar_height(bar_height);
        ui[self.surface].set_menu_display_only(!menu_editing);
        let origin = ui[self.surface].form_client_origin();
        let families = ui.font_families();
        let mut items = Vec::new();
        for component in self.components.iter().skip(1) {
            if matches!(component.kind, Kind::Timer | Kind::MainMenu) {
                let mut item = DesignItem::tray(component.id, component.name.clone());
                let glyph = if component.kind == Kind::MainMenu {
                    &self.menu_glyph
                } else {
                    &self.timer_glyph
                };
                if let Some(glyph) = glyph {
                    item = item.image(glyph.clone());
                }
                items.push(item);
                continue;
            }
            let rect = Rect::from_origin_size(
                Point::new(origin.x + component.left, origin.y + component.top),
                component.rect().size(),
            );
            let text = component.display_text();
            let font = families
                .iter()
                .find(|family| family.name == component.font_name)
                .map(|family| family.font.clone());
            let size = u16::try_from(component.font_size.clamp(1, 1638)).ok();
            let item = match component.kind {
                Kind::Form | Kind::Timer | Kind::MainMenu => continue,
                Kind::Button => {
                    let mut widget = Button::new(text).enabled(component.enabled);
                    if let Some(font) = &font {
                        widget = widget.font(font.clone());
                    }
                    if let Some(size) = size {
                        widget = widget.font_size(size);
                    }
                    DesignItem::control(component.id, rect, widget)
                }
                Kind::Label => {
                    let mut widget = Label::new(text).enabled(component.enabled);
                    if let Some(font) = &font {
                        widget = widget.font(font.clone());
                    }
                    if let Some(size) = size {
                        widget = widget.font_size(size);
                    }
                    DesignItem::control(component.id, rect, widget)
                }
                Kind::TextBox => {
                    let mut widget = Edit::new(text).enabled(component.enabled);
                    if let Some(font) = &font {
                        widget = widget.font(font.clone());
                    }
                    if let Some(size) = size {
                        widget = widget.font_size(size);
                    }
                    DesignItem::control(component.id, rect, widget)
                }
                Kind::CheckBox => {
                    let mut widget = CheckBox::new(text).enabled(component.enabled);
                    if let Some(font) = &font {
                        widget = widget.font(font.clone());
                    }
                    if let Some(size) = size {
                        widget = widget.font_size(size);
                    }
                    DesignItem::control(component.id, rect, widget)
                }
            }
            .with_tab_order(component.tab_index)
            .tab_assigned(self.tab_assigned.contains(&component.id))
            .locked(component.locked);
            items.push(item);
        }
        ui[self.surface].set_form_caption(form.display_text());
        ui[self.surface].set_form_size(form.width, form.height);
        ui[self.surface].set_form_color(Some(form.back_color));
        ui[self.surface].set_items(items);
        if self
            .components
            .iter()
            .any(|component| component.kind == Kind::MainMenu)
        {
            ui[self.surface].set_menu(build_menu(&self.menu_items));
            ui[self.surface].set_menu_state(self.menu_open.clone(), self.menu_selection.clone());
        } else {
            ui[self.surface].clear_menu();
        }
        self.sync_selection(ui);
        if let Some(kind) = self.pending {
            let size = Component::default_size(kind);
            ui[self.surface].set_creation_size(size.width, size.height);
        }
        ui[self.surface].set_creating(self.pending.is_some());
    }

    fn sync_selection(&self, ui: &mut Ui<Msg>) {
        let ids = self.selection.iter().map(|id| DesignId::new(*id)).collect();
        ui[self.surface].set_selection(ids);
    }

    /// Applies a Format/Layout command as one undo step when it changes the model.
    fn apply_layout(&mut self, ui: &mut Ui<Msg>, command: layout_tools::Command) {
        if !layout_tools::enabled(command, &self.components, &self.selection) {
            ui[self.status].set_text(0, format!("{}: not available", command.label()));
            return;
        }
        let before = self.snapshot();
        let form = self
            .components
            .first()
            .map_or((460, 300), |form| (form.width, form.height));
        let grid = ui[self.surface].grid();
        let outcome =
            layout_tools::apply(command, &mut self.components, &self.selection, form, grid);
        if !outcome.changed {
            ui[self.status].set_text(0, format!("{}: no change", command.label()));
            return;
        }
        self.undo.push(before);
        self.redo.clear();
        if let Some(primary) = self.selection.last() {
            self.selected = self
                .components
                .iter()
                .position(|component| component.id == *primary)
                .unwrap_or(0);
        }
        self.sync_design(ui);
        self.refresh_inspector(ui);
        self.refresh_edit_menu(ui);
        self.refresh_layout_state(ui);
        ui[self.status].set_text(0, outcome.description.clone());
        log::info!(target: "workbench", "{}", outcome.description);
    }

    /// Starts or leaves the Tab Order view.
    fn toggle_tab_order(&mut self, ui: &mut Ui<Msg>, on: bool) {
        self.tab_order = on;
        self.tab_assigned.clear();
        self.tab_next = 0;
        ui[self.surface].set_tab_order_view(on);
        self.sync_design(ui);
        Self::set_view_check(ui, self.form, view::TAB_ORDER, on);
        ui[self.status].set_text(
            0,
            if on {
                "Tab Order: click each control in order; Esc exits"
            } else {
                "Tab Order: off"
            },
        );
        log::info!(
            target: "workbench",
            "Tab Order {}",
            if on { "on" } else { "off" }
        );
    }

    /// A click in the Tab Order view assigns the next index.
    fn assign_tab_order(&mut self, ui: &mut Ui<Msg>, id: DesignId) {
        let Some(index) = self
            .components
            .iter()
            .position(|component| component.id == id.get())
        else {
            return;
        };
        let value = self.tab_next;
        self.tab_next += 1;
        self.components[index].tab_index = value;
        if !self.tab_assigned.contains(&id.get()) {
            self.tab_assigned.push(id.get());
        }
        self.selected = index;
        self.refresh_inspector(ui);
        self.sync_design(ui);
        let name = self.components[index].name.clone();
        ui[self.status].set_text(0, format!("TabIndex {value} = {name}"));
        log::info!(target: "workbench", "TabIndex {value} = {name}");
    }

    /// Keeps the designer-only menu and toolbar (Format, Layout toolbar, Tab Order) in step
    /// with the active document and the selection.
    fn sync_designer_chrome(&mut self, ui: &mut Ui<Msg>) {
        let active = ui[self.outer].active_document_id() == Some("designer");
        if active != self.designer_active {
            self.designer_active = active;
            if !active {
                self.tab_order = false;
                ui[self.surface].set_tab_order_view(false);
            }
            let theme = self.theme;
            ui.set_menu(self.form, Some(main_menu(theme, active)));
            self.refresh_theme_menu(ui);
            self.refresh_edit_menu(ui);
            self.refresh_view_checks(ui);
            let standard = ui[self.standard].is_visible();
            let build = ui[self.build_bar].is_visible();
            Self::set_toolbars_check(ui, self.form, 0, standard);
            Self::set_toolbars_check(ui, self.form, 1, build);
            Self::set_toolbars_check(ui, self.form, 2, active && self.layout_bar_enabled);
        }
        ui.set_band_visible(self.layout_bar, active && self.layout_bar_enabled);
        self.refresh_layout_state(ui);
    }

    /// The menus' and toolbar's enabled/checked states for the current selection.
    fn refresh_layout_state(&self, ui: &mut Ui<Msg>) {
        if !self.designer_active {
            return;
        }
        let components = &self.components;
        let selection = &self.selection;
        if let Some(format) = ui
            .menu_mut(self.form)
            .and_then(|menu| {
                menu.items_mut()
                    .iter_mut()
                    .find(|item| item.caption() == "F&ormat")
            })
            .and_then(MenuItem::submenu_mut)
        {
            layout_tools::refresh_menu(format, components, selection);
        }
        layout_tools::refresh_toolbar(
            &mut ui[self.layout_bar],
            components,
            selection,
            self.tab_order,
        );
        Self::set_toolbars_check(
            ui,
            self.form,
            2,
            self.designer_active && self.layout_bar_enabled,
        );
        if let Some(menu) = ui.menu_mut(self.form)
            && let Some(item) = menu
                .items_mut()
                .get_mut(2)
                .and_then(MenuItem::submenu_mut)
                .and_then(|view| view.items_mut().get_mut(view::TAB_ORDER))
        {
            item.set_enabled(self.designer_active);
            item.set_checked(self.tab_order);
        }
    }

    fn snapshot(&self) -> Snapshot {
        Snapshot {
            components: self.components.clone(),
            selected: self
                .components
                .get(self.selected)
                .map_or(0, |component| component.id),
        }
    }

    fn push_undo(&mut self, ui: &mut Ui<Msg>) {
        self.undo.push(self.snapshot());
        self.redo.clear();
        self.refresh_edit_menu(ui);
    }

    /// Rewrites the generated menu fields and `InitializeComponent` lines in the code page,
    /// keeping the hand-written demo code around them.
    fn sync_menu_code(&self, ui: &mut Ui<Msg>) {
        let text = ui[self.code].text().to_owned();
        let mut lines: Vec<String> = text
            .lines()
            .filter(|line| {
                let trimmed = line.trim_start();
                !(trimmed.starts_with("this.menuItem")
                    || trimmed.starts_with("this.mainMenu1")
                    || trimmed.starts_with("private MenuItem ")
                    || trimmed.starts_with("private MainMenu ")
                    || trimmed == "// menu items")
            })
            .map(str::to_owned)
            .collect();
        let (fields, init) = self.menu_code();
        let mut out = Vec::with_capacity(lines.len() + fields.len() + init.len());
        for line in lines.drain(..) {
            let insert_fields =
                line.trim() == "private System.ComponentModel.IContainer components;";
            let insert_init = line.trim() == "this.SuspendLayout();";
            out.push(line);
            if insert_fields {
                out.extend(fields.iter().cloned());
            }
            if insert_init {
                out.extend(init.iter().cloned());
            }
        }
        ui[self.code].set_text(out.join("\n"));
    }

    /// The C# field and `InitializeComponent` lines for the menu tree, or empty lines when
    /// the menu has no items.
    fn menu_code(&self) -> (Vec<String>, Vec<String>) {
        if self.menu_items.is_empty() {
            return (Vec::new(), Vec::new());
        }
        let mut fields = vec!["        private MainMenu mainMenu1;".to_owned()];
        let mut init = vec![
            "            // menu items".to_owned(),
            "            this.mainMenu1 = new MainMenu();".to_owned(),
        ];
        let mut roots = Vec::new();
        menu_code_items(&self.menu_items, &mut fields, &mut init, &mut roots);
        if !roots.is_empty() {
            init.push(format!(
                "            this.mainMenu1.MenuItems.AddRange(new MenuItem[] {{ {} }});",
                roots.join(", ")
            ));
        }
        init.push("            this.Menu = this.mainMenu1;".to_owned());
        (fields, init)
    }

    fn refresh_edit_menu(&self, ui: &mut Ui<Msg>) {
        if let Some(edit) = ui
            .menu_mut(self.form)
            .and_then(|menu| menu.items_mut().get_mut(edit::MENU))
            .and_then(|item| item.submenu_mut())
        {
            let items = edit.items_mut();
            if let Some(item) = items.get_mut(edit::UNDO) {
                item.set_enabled(!self.undo.is_empty());
            }
            if let Some(item) = items.get_mut(edit::REDO) {
                item.set_enabled(!self.redo.is_empty());
            }
            if let Some(item) = items.get_mut(edit::DELETE) {
                item.set_enabled(!self.selection.is_empty());
            }
        }
    }

    fn apply_design_changes(
        &mut self,
        ui: &mut Ui<Msg>,
        changes: Vec<bevel::DesignChange>,
        moved: bool,
    ) {
        if changes.is_empty() {
            return;
        }
        self.push_undo(ui);
        let mut name = String::new();
        for change in &changes {
            if let Some(component) = self
                .components
                .iter_mut()
                .find(|component| component.id == change.id.get() && component.kind != Kind::Form)
            {
                component.left = change.after.x.max(0);
                component.top = change.after.y.max(0);
                component.width = change.after.width.max(8);
                component.height = change.after.height.max(8);
                name = component.name.clone();
            }
        }
        self.sync_design(ui);
        self.refresh_inspector(ui);
        self.refresh_edit_menu(ui);
        let action = if moved { "Moved" } else { "Resized" };
        ui[self.status].set_text(0, format!("{action} {name}"));
        log::info!(target: "workbench", "{action} {name}");
    }

    fn select_from_surface(&mut self, ui: &mut Ui<Msg>, ids: &[DesignId]) {
        self.menu_selection = None;
        self.selection = ids.iter().map(|id| id.get()).collect();
        let primary = ids.last().map_or(0, |id| id.get());
        self.selected = self
            .components
            .iter()
            .position(|component| component.id == primary)
            .unwrap_or(0);
        self.refresh_inspector(ui);
        self.sync_design(ui);
        self.refresh_edit_menu(ui);
        if self.selected == 0 {
            ui[self.status].set_text(0, "Selected: Form1");
        } else if self.selection.len() > 1 {
            ui[self.status].set_text(0, format!("{} components selected", self.selection.len()));
        } else {
            let name = self.components[self.selected].name.clone();
            ui[self.status].set_text(0, format!("Selected: {name}"));
        }
        let kind = self.components[self.selected].kind.help_key();
        self.help.set_component(ui, kind);
    }

    fn delete_selection(&mut self, ui: &mut Ui<Msg>) {
        if self.selection.is_empty() {
            return;
        }
        self.push_undo(ui);
        let ids = self.selection.clone();
        let names: Vec<String> = self
            .components
            .iter()
            .filter(|component| ids.contains(&component.id))
            .map(|component| component.name.clone())
            .collect();
        self.components
            .retain(|component| component.kind == Kind::Form || !ids.contains(&component.id));
        self.defaults
            .retain(|component| component.kind == Kind::Form || !ids.contains(&component.id));
        self.selection.clear();
        self.selected = 0;
        self.sync_design(ui);
        self.refresh_inspector(ui);
        self.refresh_edit_menu(ui);
        let what = names.join(", ");
        ui[self.status].set_text(0, format!("Deleted {what}"));
        log::info!(target: "workbench", "Deleted {what}");
        let kind = self.components[self.selected].kind.help_key();
        self.help.set_component(ui, kind);
    }

    fn next_name(&self, kind: Kind) -> String {
        let prefix = match kind {
            Kind::Button => "button",
            Kind::Label => "label",
            Kind::TextBox => "textBox",
            Kind::CheckBox => "checkBox",
            Kind::Timer => "timer",
            Kind::MainMenu => "mainMenu",
            Kind::Form => "form",
        };
        let count = self
            .components
            .iter()
            .filter(|component| component.kind == kind)
            .count();
        format!("{prefix}{}", count + 1)
    }

    fn create_component(&mut self, ui: &mut Ui<Msg>, rect: Rect) {
        let Some(kind) = self.pending.take() else {
            return;
        };
        self.push_undo(ui);
        let name = self.next_name(kind);
        let size = if matches!(kind, Kind::Timer | Kind::MainMenu) {
            Component::default_size(kind)
        } else {
            rect.size()
        };
        let text = if matches!(kind, Kind::Timer | Kind::MainMenu) {
            ""
        } else {
            &name
        };
        let mut component = Component::new(
            kind,
            &name,
            text,
            rect.x.max(0),
            rect.y.max(0),
            size.width.max(8),
            size.height.max(8),
        );
        component.id = self.next_id;
        self.next_id += 1;
        if layout_tools::is_visual(kind) {
            component.tab_index = layout_tools::next_tab_index(&self.components);
        }
        let id = component.id;
        self.defaults.push(component.clone());
        self.components.push(component);
        self.selection = vec![id];
        self.selected = self.components.len() - 1;
        self.sync_design(ui);
        self.refresh_inspector(ui);
        self.refresh_edit_menu(ui);
        ui[self.status].set_text(0, format!("Placed {name} on Form1"));
        log::info!(target: "workbench", "Placed {name}");
        let kind = self.components[self.selected].kind.help_key();
        self.help.set_component(ui, kind);
    }

    fn restore(&mut self, ui: &mut Ui<Msg>, snapshot: Snapshot) {
        self.components = snapshot.components;
        let ids: Vec<u32> = self
            .components
            .iter()
            .map(|component| component.id)
            .collect();
        self.defaults
            .retain(|component| ids.contains(&component.id));
        for component in &self.components {
            if !self.defaults.iter().any(|d| d.id == component.id) {
                self.defaults.push(component.clone());
            }
        }
        self.selected = self
            .components
            .iter()
            .position(|component| component.id == snapshot.selected)
            .unwrap_or(0);
        self.selection = if self.components[self.selected].kind == Kind::Form {
            Vec::new()
        } else {
            vec![self.components[self.selected].id]
        };
        self.sync_design(ui);
        self.refresh_inspector(ui);
        self.refresh_edit_menu(ui);
        let kind = self.components[self.selected].kind.help_key();
        self.help.set_component(ui, kind);
    }

    fn undo(&mut self, ui: &mut Ui<Msg>) {
        let Some(previous) = self.undo.pop() else {
            return;
        };
        let current = self.snapshot();
        self.redo.push(current);
        self.restore(ui, previous);
        ui[self.status].set_text(0, "Undo");
    }

    fn redo(&mut self, ui: &mut Ui<Msg>) {
        let Some(next) = self.redo.pop() else {
            return;
        };
        let current = self.snapshot();
        self.undo.push(current);
        self.restore(ui, next);
        ui[self.status].set_text(0, "Redo");
    }

    fn apply_theme(&mut self, ui: &mut Ui<Msg>, choice: ThemeChoice) {
        self.theme = choice;
        let old_face = ui.scheme().button_face;
        ui.set_theme(choice.build());
        self.command.apply_ui_font(ui);
        let scheme = ui.scheme().clone();
        if self
            .components
            .first()
            .is_some_and(|form| form.back_color == old_face)
        {
            self.components[0].back_color = scheme.button_face;
        }
        ui[self.start].set_color(Some(scheme.window));
        self.redraw_start(ui);
        self.sync_design(ui);
        self.refresh_inspector(ui);
        self.refresh_theme_menu(ui);
        self.help.retheme(ui);
        let text = if choice == ThemeChoice::Classic {
            // The fresh window's first status line, so switching back matches it.
            "Ready".to_owned()
        } else {
            format!("Theme: {}, scheme: {}", choice.name(), ui.scheme().name)
        };
        ui[self.status].set_text(0, text.clone());
        log::info!(target: "workbench", "{text}");
    }

    fn refresh_theme_menu(&self, ui: &mut Ui<Msg>) {
        if let Some(items) = ui
            .menu_mut(self.form)
            .and_then(|menu| menu.items_mut().get_mut(2))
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
            .and_then(|menu| menu.items_mut().get_mut(2))
            .and_then(|item| item.submenu_mut())
            && let Some(entry) = view.items_mut().get_mut(item)
        {
            entry.set_checked(checked);
        }
    }

    fn set_toolbars_check(ui: &mut Ui<Msg>, form: FormId, index: usize, checked: bool) {
        if let Some(bar) = ui
            .menu_mut(form)
            .and_then(|menu| menu.items_mut().get_mut(2))
            .and_then(|item| item.submenu_mut())
            .and_then(|view| view.items_mut().get_mut(view::TOOLBARS))
            .and_then(MenuItem::submenu_mut)
            && let Some(entry) = bar.items_mut().get_mut(index)
        {
            entry.set_checked(checked);
        }
    }

    fn pane_host(&self, _id: &str) -> Handle<DockHost<Msg>> {
        self.outer
    }

    fn pane_handle(&self, id: &str) -> Option<Handle<DockPanel>> {
        Some(match id {
            "toolbox" => self.toolbox_panel,
            "server" => self.server_panel,
            "solution" => self.solution_panel,
            "class" => self.class_panel,
            "properties" => self.properties_panel,
            "output" => self.output_panel,
            "task" => self.task_panel,
            "find" => self.find_panel,
            "autos" => self.autos_panel,
            "locals" => self.locals_panel,
            "watch" => self.watch_panel,
            "callstack" => self.callstack_panel,
            "breakpoints" => self.breakpoints_panel,
            "dynamic_help" => self.help.dynamic_panel(),
            "help_contents" => self.help.contents_panel(),
            "help_index" => self.help.index_panel(),
            "help_search" => self.help.search_panel(),
            "help_search_results" => self.help.results_panel(),
            _ => return None,
        })
    }

    fn toggle_pane(&mut self, ui: &mut Ui<Msg>, id: &'static str, menu_item: usize) {
        let host = self.pane_host(id);
        let closed = ui[host].is_panel_closed(id).unwrap_or(false);
        let Some(panel) = self.pane_handle(id) else {
            return;
        };
        if closed {
            ui.show_panel(panel);
            ui.activate_panel(panel);
        } else {
            ui.close_panel(panel);
        }
        Self::set_view_check(ui, self.form, menu_item, closed);
        ui[self.status].set_text(
            0,
            if closed {
                format!("{id} shown")
            } else {
                format!("{id} hidden")
            },
        );
    }

    fn refresh_view_checks(&self, ui: &mut Ui<Msg>) {
        for (id, item) in [
            ("toolbox", view::TOOLBOX),
            ("server", view::SERVER),
            ("solution", view::SOLUTION),
            ("class", view::CLASS),
            ("properties", view::PROPERTIES),
            ("output", view::OUTPUT),
            ("task", view::TASK),
            ("find", view::FIND),
        ] {
            let host = self.pane_host(id);
            let open = !ui[host].is_panel_closed(id).unwrap_or(false);
            Self::set_view_check(ui, self.form, item, open);
        }
    }

    fn reset_layout(&mut self, ui: &mut Ui<Msg>) {
        if let Some(layout) = &self.default_outer {
            ui.apply_dock_layout(self.outer, layout);
        }
        if let Some(layout) = &self.default_bands {
            ui.apply_tool_band_layout(self.bands, layout);
        }
        ui.activate_panel(self.start_doc);
        ui.activate_panel(self.output_panel);
        ui.activate_panel(self.solution_panel);
        self.refresh_view_checks(ui);
        ui[self.status].set_text(0, "Layout reset");
    }

    fn active_tool_pane(&self, ui: &Ui<Msg>) -> Option<Handle<DockPanel>> {
        let active = ui[self.outer].active_panel_id().map(str::to_owned)?;
        self.pane_handle(&active)
    }

    fn floating_tool_pane(&self, ui: &Ui<Msg>) -> Option<Handle<DockPanel>> {
        for id in [
            "toolbox",
            "server",
            "solution",
            "class",
            "properties",
            "output",
            "task",
            "find",
            "autos",
            "locals",
            "watch",
            "callstack",
            "breakpoints",
            "dynamic_help",
            "help_contents",
            "help_index",
            "help_search",
            "help_search_results",
        ] {
            let host = self.pane_host(id);
            if ui[host].panel_state(id) == Some(DockPanelState::Floating)
                && let Some(panel) = self.pane_handle(id)
            {
                return Some(panel);
            }
        }
        None
    }

    fn set_sort(&mut self, ui: &mut Ui<Msg>, categorized: bool) {
        self.categorized = categorized;
        ui[self.sort_bar].set_down(0, categorized);
        ui[self.sort_bar].set_down(1, !categorized);
        self.refresh_inspector(ui);
        ui[self.status].set_text(
            0,
            if categorized {
                "Properties: categorized"
            } else {
                "Properties: alphabetical"
            },
        );
    }

    fn log_output(&mut self, ui: &mut Ui<Msg>, line: impl Into<String>) {
        self.output_lines.push(line.into());
        let text = self.output_lines.join("\r\n");
        ui[self.output].set_text(text);
    }

    /// Rebuilds the Task List from `tasks` and the filter combo. Build Error tasks shows
    /// only the last build's errors and warnings; the other rows are the demo's own tasks.
    fn refresh_task_list(&mut self, ui: &mut Ui<Msg>) {
        let filter = self.task_filter_index;
        self.task_rows = self
            .tasks
            .iter()
            .enumerate()
            .filter(|(_, task)| match filter {
                0 => task.build,
                2 => task.kind == "Comment",
                3 => task.kind == "Task",
                _ => true,
            })
            .map(|(index, _)| index)
            .collect();
        let items: Vec<ListItem> = self
            .task_rows
            .iter()
            .filter_map(|&index| self.tasks.get(index))
            .map(|task| {
                let image = match (task.build, task.kind) {
                    (true, "Error") => icon::ERROR,
                    (true, "Warning") => icon::WARNING,
                    (_, "Warning") => icon::EVENT,
                    _ => icon::TASK,
                };
                ListItem::new("")
                    .image(image)
                    .subitem(task.description.clone())
                    .subitem(task.file.clone())
                    .subitem(task.line.to_string())
            })
            .collect();
        ui[self.task_list].set_items(items);
    }

    /// Build → Build Solution: runs the simulated C# checker over Form1.cs and prepares the
    /// Output lines. The timer appends them one at a time; nothing blocks `update`.
    fn start_build(&mut self, ui: &mut Ui<Msg>) {
        if self.build_timer.is_some() {
            return;
        }
        let text = ui[self.code].text().to_owned();
        self.build_diagnostics = check::check(outline::Language::CSharp, &text);
        self.tasks.retain(|task| !task.build);
        self.current_error = None;
        ui[self.code].clear_decorations();
        let errors = self
            .build_diagnostics
            .iter()
            .filter(|item| item.severity == Severity::Error)
            .count();
        let warnings = self
            .build_diagnostics
            .iter()
            .filter(|item| item.severity == Severity::Warning)
            .count();
        let mut lines = vec![
            "------ Build started: Project: BevelApp1, Configuration: Debug .NET ------".to_owned(),
            "Preparing resources...".to_owned(),
            "Updating references...".to_owned(),
            "Performing main compilation...".to_owned(),
        ];
        for diagnostic in &self.build_diagnostics {
            let level = if diagnostic.severity == Severity::Error {
                "error"
            } else {
                "warning"
            };
            lines.push(format!(
                "Form1.cs({},{}): {level} {}: {}",
                diagnostic.line,
                diagnostic.column + 1,
                diagnostic.code,
                diagnostic.message
            ));
        }
        lines.push(format!(
            "Build complete -- {errors} errors, {warnings} warnings"
        ));
        lines.push("---------------------- Done ----------------------".to_owned());
        let (succeeded, failed) = if errors == 0 { (1, 0) } else { (0, 1) };
        lines.push(format!(
            "Build: {succeeded} succeeded, {failed} failed, 0 skipped"
        ));
        self.build_output = lines;
        self.build_step = 0;
        self.log_output(ui, self.build_output[0].clone());
        self.build_step = 1;
        ui.show_panel(self.output_panel);
        ui.activate_panel(self.output_panel);
        ui[self.status].set_text(0, "Build started...");
        self.build_timer = Some(ui.set_timer(Duration::from_millis(120), Msg::BuildTick));
    }

    /// After the last output line: fills the Task List, draws the editor squiggles and
    /// reports success or failure.
    fn finish_build(&mut self, ui: &mut Ui<Msg>) {
        let errors = self
            .build_diagnostics
            .iter()
            .filter(|item| item.severity == Severity::Error)
            .count();
        let decorations: Vec<Decoration> = self
            .build_diagnostics
            .iter()
            .map(|diagnostic| {
                Decoration::new(
                    (
                        diagnostic.line.saturating_sub(1),
                        diagnostic.column,
                        diagnostic.column + diagnostic.length.max(1),
                    ),
                    DecorationStyle::Squiggle(if diagnostic.severity == Severity::Error {
                        Color::rgb(0xc0_00_00)
                    } else {
                        Color::rgb(0x00_80_00)
                    }),
                )
                .hint(format!("{}: {}", diagnostic.code, diagnostic.message))
            })
            .collect();
        ui[self.code].set_decorations(decorations);
        for diagnostic in self.build_diagnostics.clone() {
            self.tasks.push(Task {
                kind: if diagnostic.severity == Severity::Error {
                    "Error"
                } else {
                    "Warning"
                },
                description: format!("{}: {}", diagnostic.code, diagnostic.message),
                file: "Form1.cs".to_owned(),
                line: diagnostic.line,
                column: diagnostic.column,
                build: true,
            });
        }
        if errors > 0 {
            self.task_filter_index = 0;
            if let Some(filter) = self.task_filter {
                ui[filter].set_selected(Some(0));
            }
        }
        self.refresh_task_list(ui);
        if errors > 0 {
            ui.show_panel(self.task_panel);
            ui.activate_panel(self.task_panel);
            ui.focus(self.task_list);
            if let Some(first) = self.task_rows.iter().position(|&index| {
                self.tasks
                    .get(index)
                    .is_some_and(|task| task.build && task.kind == "Error")
            }) {
                ui[self.task_list].set_selected(Some(first));
            }
            ui[self.status].set_text(0, "Build failed");
            log::info!(target: "workbench", "Build failed");
        } else {
            ui[self.status].set_text(0, "Build succeeded");
            log::info!(target: "workbench", "Build succeeded");
        }
    }

    /// F8/Shift+F8: moves to the next or previous build error and jumps the editor there.
    fn cycle_build_error(&mut self, ui: &mut Ui<Msg>, forward: bool) {
        let errors: Vec<usize> = self
            .build_diagnostics
            .iter()
            .enumerate()
            .filter(|(_, diagnostic)| diagnostic.severity == Severity::Error)
            .map(|(index, _)| index)
            .collect();
        if errors.is_empty() {
            ui[self.status].set_text(0, "No build errors");
            return;
        }
        let position = self
            .current_error
            .and_then(|current| errors.iter().position(|&index| index == current));
        let next = match (position, forward) {
            (Some(position), true) => errors[(position + 1) % errors.len()],
            (Some(position), false) => errors[(position + errors.len() - 1) % errors.len()],
            (None, true) => errors[0],
            (None, false) => *errors.last().unwrap_or(&errors[0]),
        };
        self.current_error = Some(next);
        let diagnostic = self.build_diagnostics[next].clone();
        self.jump_to(ui, "Form1.cs", diagnostic.line, diagnostic.column);
        if let Some(row) = self.task_rows.iter().position(|&index| {
            self.tasks.get(index).is_some_and(|task| {
                task.build && task.line == diagnostic.line && task.column == diagnostic.column
            })
        }) {
            ui[self.task_list].set_selected(Some(row));
        }
        ui[self.status].set_text(
            0,
            format!(
                "Form1.cs ({}, {}): {}",
                diagnostic.line,
                diagnostic.column + 1,
                diagnostic.code
            ),
        );
    }

    /// Tools → Introduce Errors (demo): one undefined call and one unused local in the
    /// demo's click handler, so the first build has an error and a warning.
    fn introduce_errors(&mut self, ui: &mut Ui<Msg>) {
        let text = ui[self.code].text().to_owned();
        if text.contains("this.MissingMethod();") {
            ui[self.status].set_text(0, "Demo errors are already in Form1.cs");
            return;
        }
        let marker = "private void button1_Click(object sender, EventArgs e)";
        let Some(at) = text.find(marker) else {
            ui[self.status].set_text(0, "button1_Click was not found in Form1.cs");
            return;
        };
        let Some(brace) = text[at..].find('{') else {
            ui[self.status].set_text(0, "button1_Click has no body in Form1.cs");
            return;
        };
        let mut text = text;
        text.insert_str(
            at + brace + 1,
            "\r\n            this.MissingMethod();\r\n            int unused = 42;",
        );
        ui[self.code].set_text(text);
        ui.activate_panel(self.code_doc);
        ui.focus(self.code);
        ui.set_dirty(self.code_doc, true);
        self.update_position(ui);
        self.schedule_outline(ui);
        ui[self.status].set_text(0, "Demo errors introduced: Build Solution (Ctrl+Shift+B)");
    }

    /// Edit → Find and Replace → Find in Files.
    fn show_find_files(&mut self, ui: &mut Ui<Msg>) {
        if let Some(dialog) = &self.find_files {
            if ui.form_rect(dialog.form()).is_some() {
                return;
            }
            self.find_files = None;
        }
        let mut state = self.find_files_state.clone();
        let selected = ui[self.code].selected_text();
        if !selected.is_empty() {
            state.what = selected;
        }
        self.find_files = Some(FindFilesDialog::show(ui, self.form, &state));
    }

    /// Runs the search the Find in Files dialog asked for and fills Find Results 1.
    fn run_find_files(&mut self, ui: &mut Ui<Msg>) {
        let Some(dialog) = self.find_files.take() else {
            return;
        };
        let request = dialog.request(ui);
        ui.close(dialog.form());
        self.find_files_state = FindFilesState {
            what: request.what.clone(),
            match_case: request.match_case,
            whole_word: request.whole_word,
            regex: request.regex,
            look_in: request.look_in,
            subfolders: request.subfolders,
            file_types: request.file_types.clone(),
            display_find2: request.display_find2,
            history: self.find_files_state.history.clone(),
        };
        if request.what.is_empty() {
            ui[self.status].set_text(0, "Find in Files: enter text to find");
            return;
        }
        let history = &mut self.find_files_state.history;
        history.retain(|entry| entry != &request.what);
        history.insert(0, request.what.clone());
        history.truncate(10);
        let options = search::Options {
            match_case: request.match_case,
            whole_word: request.whole_word,
            regex: request.regex,
        };
        let files: Vec<(String, String)> = self
            .project_files(ui)
            .into_iter()
            .filter(|(name, _)| request.look_in != LookIn::CurrentDocument || name == "Form1.cs")
            .filter(|(name, _)| file_matches_types(name, &request.file_types))
            .collect();
        let mut finds: Vec<FindHit> = Vec::new();
        let mut matching_files = 0;
        for (name, text) in &files {
            match search::find_all(text, &request.what, options) {
                Ok(hits) => {
                    if !hits.is_empty() {
                        matching_files += 1;
                    }
                    for hit in hits {
                        // VS.NET lists a matching line once even when it holds several
                        // matches; keep the first match's position for the jump.
                        if let Some(last) = finds.last_mut()
                            && last.file == *name
                            && last.line == hit.line
                        {
                            last.matches += 1;
                        } else {
                            finds.push(FindHit {
                                file: name.clone(),
                                line: hit.line,
                                column: hit.column,
                                length: hit.length,
                                text: hit.text,
                                matches: 1,
                            });
                        }
                    }
                }
                Err(error) => {
                    ui[self.status].set_text(0, error.text());
                    return;
                }
            }
        }
        self.finds = finds;
        self.find_index = None;
        let mut header = format!("Find all \"{}\"", request.what);
        for (checked, label) in [
            (request.match_case, "Match case"),
            (request.whole_word, "Match whole word"),
            (request.regex, "Regular expressions"),
            (request.subfolders, "Look in subfolders"),
        ] {
            if checked {
                header.push_str(", ");
                header.push_str(label);
            }
        }
        header.push_str(", ");
        header.push_str(request.look_in.name());
        self.find_header = header;
        let matches: usize = self.finds.iter().map(|hit| hit.matches).sum();
        self.find_total = format!(
            "Total found: {}    Matching files: {}    Total files searched: {}",
            matches,
            matching_files,
            files.len()
        );
        self.refresh_find_results(ui);
        ui.show_panel(self.find_panel);
        ui.activate_panel(self.find_panel);
        ui[self.find_list].set_selected(None);
        // The totals belong to the result pane; the status bar only acknowledges the search.
        ui[self.status].set_text(0, "Search complete");
    }

    /// The project files Find in Files can search: the live Form1.cs plus the two generated
    /// source files the solution lists but does not open by default.
    fn project_files(&self, ui: &Ui<Msg>) -> Vec<(String, String)> {
        vec![
            ("Form1.cs".to_owned(), ui[self.code].text().to_owned()),
            ("Form1.Designer.cs".to_owned(), DESIGNER_SOURCE.join("\r\n")),
            ("AssemblyInfo.cs".to_owned(), ASSEMBLY_SOURCE.join("\r\n")),
        ]
    }

    /// Opens (once) a read-only document for a generated project file a result points into.
    fn companion_document(
        &mut self,
        file: &str,
        ui: &mut Ui<Msg>,
    ) -> Option<(Handle<DockPanel>, Handle<Memo<Msg>>)> {
        if let Some(doc) = self.companion_docs.iter().find(|doc| doc.name == file) {
            return Some((doc.panel, doc.memo));
        }
        let text = match file {
            "Form1.Designer.cs" => DESIGNER_SOURCE.join("\r\n"),
            "AssemblyInfo.cs" => ASSEMBLY_SOURCE.join("\r\n"),
            _ => return None,
        };
        let key = format!("file_{}", file.replace('.', "_").to_lowercase());
        let (panel, page) = ui.dock_document(
            self.outer,
            DockPanel::new(file).id(key),
            Panel::new().bevel_outer(Bevel::None),
        );
        let memo = ui.add(
            page,
            Memo::new(text)
                .read_only(true)
                .align(Align::Client)
                .word_wrap(false)
                .with_scroll_bars(ScrollBars::Both)
                .want_tab(true),
        );
        self.companion_docs.push(CompanionDoc {
            name: file.to_owned(),
            panel,
            memo,
        });
        Some((panel, memo))
    }

    /// Rebuilds Find Results 1: the criteria line, one two-space-indented line per matching
    /// source line and the totals line.
    fn refresh_find_results(&mut self, ui: &mut Ui<Msg>) {
        let mut rows = Vec::new();
        let mut mapping = Vec::new();
        if !self.find_header.is_empty() {
            rows.push(self.find_header.clone());
            mapping.push(None);
        }
        for (index, hit) in self.finds.iter().enumerate() {
            rows.push(format!(
                "  {}{}({}):  {}",
                FIND_ROOT, hit.file, hit.line, hit.text
            ));
            mapping.push(Some(index));
        }
        if !self.find_total.is_empty() {
            rows.push(self.find_total.clone());
            mapping.push(None);
        }
        ui[self.find_list].set_items(rows);
        self.find_rows = mapping;
    }

    /// Activates a result: its row in Find Results 1, then the document and selection.
    fn activate_find(&mut self, index: usize, ui: &mut Ui<Msg>) {
        let Some(hit) = self.finds.get(index).cloned() else {
            return;
        };
        self.find_index = Some(index);
        if let Some(row) = self
            .find_rows
            .iter()
            .position(|mapped| *mapped == Some(index))
        {
            ui[self.find_list].set_selected(Some(row));
        }
        if hit.file == "Form1.cs" {
            let offset = offset_of(ui[self.code].text(), hit.line, hit.column);
            ui.activate_panel(self.code_doc);
            ui[self.code].set_caret(offset);
            ui[self.code].set_selection(offset + hit.length, offset);
            ui.focus(self.code);
            self.update_position(ui);
            ui[self.status].set_text(0, format!("Form1.cs ({}, {})", hit.line, hit.column + 1));
            return;
        }
        let Some((panel, memo)) = self.companion_document(&hit.file, ui) else {
            ui[self.status].set_text(0, format!("{}:{}", hit.file, hit.line));
            return;
        };
        let text = ui[memo].text().to_owned();
        let offset = offset_of(&text, hit.line, hit.column);
        ui.activate_panel(panel);
        ui[memo].set_caret(offset);
        ui[memo].set_selection(offset + hit.length, offset);
        ui.focus(memo);
        ui[self.status].set_text(1, format!("Ln {}, Col {}", hit.line, hit.column + 1));
        ui[self.status].set_text(
            0,
            format!("{} ({}, {})", hit.file, hit.line, hit.column + 1),
        );
    }

    /// F4 / Shift+F4: the next or previous Find Results line, wrapping; each line jumps to
    /// its first match.
    fn cycle_find_result(&mut self, forward: bool, ui: &mut Ui<Msg>) {
        if self.finds.is_empty() {
            ui[self.status].set_text(0, "No find results");
            return;
        }
        let index = match self.find_index {
            None if forward => 0,
            None => self.finds.len() - 1,
            Some(index) if forward => (index + 1) % self.finds.len(),
            Some(index) => (index + self.finds.len() - 1) % self.finds.len(),
        };
        self.activate_find(index, ui);
    }

    fn jump_to(&mut self, ui: &mut Ui<Msg>, file: &str, line: usize, column: usize) {
        if file != "Form1.cs" {
            ui[self.status].set_text(0, format!("{file}:{line}"));
            return;
        }
        let offset = line_offset(line) + column;
        ui.activate_panel(self.code_doc);
        ui[self.code].set_caret(offset);
        ui[self.code].set_selection(offset, offset);
        ui.focus(self.code);
        self.update_position(ui);
        ui[self.status].set_text(0, format!("Form1.cs ({line}, {})", column + 1));
    }

    fn update_position(&self, ui: &mut Ui<Msg>) {
        let caret = ui[self.code].caret();
        let text = ui[self.code].text().to_owned();
        let before = text.get(..caret).unwrap_or(&text);
        let line = before.matches('\n').count() + 1;
        let line_start = before.rfind('\n').map_or(0, |index| index + 1);
        let column = before[line_start..].chars().count() + 1;
        let ch = before[line_start..].chars().count() + 1;
        ui[self.status].set_text(1, format!("Ln {line}, Col {column}, Ch {ch}"));
    }

    /// The Dynamic Help context for a document or tool-window activation.
    fn update_help_context(&mut self, ui: &mut Ui<Msg>, id: &str) {
        match id {
            "designer" => {
                let kind = self.components[self.selected].kind.help_key();
                self.help.set_component(ui, kind);
            }
            "code" => self.update_help_word(ui),
            "start" => self.help.set_page(ui, "start"),
            "solution" => self.help.set_window(ui, "solution"),
            "class" => self.help.set_window(ui, "class"),
            "task" => self.help.set_window(ui, "task"),
            "output" => self.help.set_window(ui, "output"),
            "properties" => self.help.set_window(ui, "properties"),
            _ => {
                if id.starts_with("help_") {
                    self.help.set_page(ui, "help");
                }
            }
        }
    }

    /// Reads the editor's caret word; a caret move is the user action that changes the
    /// Dynamic Help links.
    fn update_help_word(&mut self, ui: &mut Ui<Msg>) {
        let text = ui[self.code].text().to_owned();
        let caret = ui[self.code].caret();
        let word = dynamic_help::word_at(&text, caret);
        self.help.set_word(ui, &word);
    }

    /// Activates the next (or previous) open document, skipping closed ones.
    fn cycle_document(&self, ui: &mut Ui<Msg>, forward: bool) {
        let documents = [
            ("start", self.start_doc),
            ("designer", self.designer_doc),
            ("code", self.code_doc),
        ];
        let active = ui[self.outer].active_document_id().unwrap_or("start");
        let current = documents
            .iter()
            .position(|(id, _)| *id == active)
            .unwrap_or(0);
        for step in 1..=documents.len() {
            let index = if forward {
                (current + step) % documents.len()
            } else {
                (current + documents.len() - step) % documents.len()
            };
            let (id, panel) = documents[index];
            if !ui[self.outer].is_panel_closed(id).unwrap_or(false) {
                ui.activate_panel(panel);
                return;
            }
        }
    }

    fn start_action(start: Point) -> Option<&'static str> {
        START_HITS.iter().find_map(|(x, y, width, height, key)| {
            Rect::new(*x, *y, *width, *height)
                .contains(start)
                .then_some(*key)
        })
    }

    fn handle_start(&mut self, ui: &mut Ui<Msg>, start: Point) {
        let Some(key) = Self::start_action(start) else {
            return;
        };
        match key {
            "project" => {
                ui.activate_panel(self.designer_doc);
                self.select_component(ui, 0);
                ui[self.status].set_text(0, "Opened BevelApp1.sln");
            }
            "project2" => {
                ui.activate_panel(self.code_doc);
                ui[self.status].set_text(0, "Opened MyFirstApp");
            }
            "open" => ui[self.status].set_text(0, "Open Project: not available in the demo"),
            "new" => ui[self.status].set_text(0, "New Project: not available in the demo"),
            key if key.starts_with("link:") => {
                ui[self.status].set_text(0, format!("Start Page: {}", &key[5..]));
            }
            _ => {}
        }
        self.help.set_page(ui, "start");
    }

    /// Logs the pushpin of every docked left pane, in window pixels, for `desktop-drive`
    /// (docs/testing.md). With `BEVEL_DOCK_PIN=1` the driver clicks the pin's real center
    /// instead of guessing the layout.
    fn log_dock_pins(&self, ui: &Ui<Msg>) {
        if std::env::var_os("BEVEL_DOCK_PIN").is_none() {
            return;
        }
        let Some(host) = ui.widget_rect(self.outer) else {
            return;
        };
        for id in ["toolbox", "server"] {
            if ui[self.outer].panel_state(id) != Some(DockPanelState::Docked) {
                continue;
            }
            let Some(pin) = ui[self.outer].pin_rect(id) else {
                continue;
            };
            log::info!(
                target: "workbench",
                "dock pin {id} {} {}",
                host.x + pin.x + pin.width / 2,
                host.y + pin.y + pin.height / 2
            );
        }
    }
}

fn property_label(id: PropertyId) -> &'static str {
    match id {
        prop::NAME => "(Name)",
        prop::LOCKED => "Locked",
        prop::GENERATE_MEMBER => "GenerateMember",
        prop::LOCATION => "Location",
        prop::X => "Location.X",
        prop::Y => "Location.Y",
        prop::SIZE => "Size",
        prop::WIDTH => "Size.Width",
        prop::HEIGHT => "Size.Height",
        prop::BACK_COLOR => "BackColor",
        prop::BORDER => "BorderStyle",
        prop::FONT => "Font",
        prop::FONT_NAME => "Font.Name",
        prop::FONT_SIZE => "Font.Size",
        prop::FONT_STYLE => "Font.Style",
        prop::FORE_COLOR => "ForeColor",
        prop::TEXT => "Text",
        prop::ENABLED => "Enabled",
        prop::VISIBLE => "Visible",
        prop::TAB_INDEX => "TabIndex",
        prop::DOCK => "Dock",
        prop::DATA_BINDINGS => "(DataBindings)",
        prop::TAG => "Tag",
        prop::MENU_TEXT => "Text",
        prop::MENU_NAME => "(Name)",
        prop::MENU_CHECKED => "Checked",
        prop::MENU_ENABLED => "Enabled",
        prop::MENU_SHORTCUT => "Shortcut",
        prop::MENU_VISIBLE => "Visible",
        _ => "Property",
    }
}

fn menu_property_label(id: PropertyId) -> &'static str {
    match id {
        prop::MENU_TEXT => "Text",
        prop::MENU_NAME => "(Name)",
        prop::MENU_CHECKED => "Checked",
        prop::MENU_ENABLED => "Enabled",
        prop::MENU_SHORTCUT => "Shortcut",
        prop::MENU_VISIBLE => "Visible",
        _ => "Property",
    }
}

impl Workbench {
    fn find_request(&mut self, request: FindRequest, ui: &mut Ui<Msg>) {
        let text = ui[self.code].text().to_owned();
        let (start, end) = ui[self.code].selection();
        let from = match request.direction {
            FindDirection::Down => end.max(start),
            FindDirection::Up => start,
        };
        match find_next(&text, from, &request) {
            Some(found) => {
                ui[self.code].set_selection(found.start, found.end);
                ui.focus(self.code);
                let message = if found.wrapped {
                    "Find: search wrapped"
                } else {
                    "Find: match selected"
                };
                self.output_lines.push(message.to_owned());
                ui[self.status].set_text(2, message);
            }
            None => {
                ui.message_dialog(
                    self.form,
                    &format!("Cannot find \"{}\"", request.what),
                    "Find",
                    MessageIcon::Information,
                    MessageButtons::Ok,
                    |_| Msg::Status("Find"),
                );
            }
        }
    }

    fn replace_request(&mut self, request: FindRequest, action: FindAction, ui: &mut Ui<Msg>) {
        if request.what.is_empty() {
            return;
        }
        if action == FindAction::ReplaceAll {
            let text = ui[self.code].text().to_owned();
            let (replaced, count) = replace_all(&text, &request);
            ui[self.code].set_text(replaced);
            let message = format!("Replace All: {count} occurrence(s) replaced");
            self.output_lines.push(message.clone());
            ui[self.status].set_text(2, &message);
            return;
        }
        let text = ui[self.code].text().to_owned();
        let (start, end) = ui[self.code].selection();
        let selected_match = find_next(&text, start, &request)
            .is_some_and(|found| found.start == start && found.end == end);
        if selected_match {
            let mut replaced = String::with_capacity(text.len());
            replaced.push_str(&text[..start]);
            replaced.push_str(&request.replace);
            replaced.push_str(&text[end..]);
            ui[self.code].set_text(replaced);
            let caret = start + request.replace.len();
            ui[self.code].set_selection(caret, caret);
            self.replace_request(request, FindAction::FindNext, ui);
            return;
        }
        self.find_request(request, ui);
    }

    fn show_new_item(&mut self, ui: &mut Ui<Msg>, mode: NewItemMode) {
        if let Some(dialog) = &self.new_item
            && ui.form_rect(dialog.form).is_some()
        {
            return;
        }
        self.new_item = Some(NewProjectDialog::show(ui, self.form, mode));
    }

    fn show_options(&mut self, ui: &mut Ui<Msg>) {
        if let Some(dialog) = &self.options
            && ui.form_rect(dialog.form()).is_some()
        {
            return;
        }
        self.options = Some(OptionsDialog::show(
            ui,
            self.form,
            &self.options_state,
            self.mono_font.clone(),
        ));
    }

    /// Opens the Color dialog for the selected element's foreground or background.
    fn open_options_color(&mut self, ui: &mut Ui<Msg>, foreground: bool) {
        let Some(dialog) = &self.options else {
            return;
        };
        let style = dialog.state().elements[dialog.selected()];
        self.options_color = Some(foreground);
        ui.color_dialog(
            dialog.form(),
            if foreground { style.fg } else { style.bg },
            Msg::OptionsColorPicked,
        );
    }

    /// Applies the Options dialog's committed pages.
    fn apply_options(
        &mut self,
        ui: &mut Ui<Msg>,
        state: WorkbenchOptionsState,
        font: Option<Font>,
    ) {
        self.options_state = state.clone();
        ui[self.status].set_visible(state.show_status);
        if let Some(memo) = ui.get(self.code) {
            if let Some(font) = &font {
                memo.set_font(font.clone());
            }
            memo.set_font_size(state.font_size);
            memo.set_line_numbers(state.line_numbers);
            memo.set_word_wrap(state.word_wrap);
            memo.set_tab_stops(state.tab_size);
            memo.set_highlighter(Some(options::highlighter(&state)));
        }
        if let Some(surface) = ui.get(self.surface) {
            surface.set_grid(Some(state.grid));
            surface.set_snap(state.snap);
        }
        ui[self.status].set_text(0, "Options applied");
    }

    fn create_project(
        &mut self,
        template: new_project::Template,
        name: &str,
        location: &str,
        ui: &mut Ui<Msg>,
    ) {
        let number = self.next_project;
        self.next_project += 1;
        let name = if name.trim().is_empty() {
            format!("Project{number}")
        } else {
            name.trim().to_owned()
        };
        let files = new_project::default_files(template, &name);
        let key = format!("project{number}");
        let entries: Vec<(String, String)> = files
            .iter()
            .enumerate()
            .map(|(index, (file, _, _))| (format!("{key}:file{index}"), file.clone()))
            .collect();
        self.solution_model.add_project(&name, &entries);
        self.solution_model.refresh(&mut ui[self.solution]);
        if let Some((main, source, _)) = files.first() {
            self.add_code_document(main, source, ui);
        }
        let text = format!("Created project {name} at {location}");
        self.log_output(ui, &text);
        ui[self.status].set_text(0, &text);
    }

    fn create_file(&mut self, template: new_project::Template, name: &str, ui: &mut Ui<Msg>) {
        let files = new_project::default_files(template, name);
        if let Some((main, source, _)) = files.first() {
            self.add_code_document(main, source, ui);
            let doc = self.created_docs.last().copied();
            let number = self.solution_model.files.len() + 1;
            let key = format!("newfile{number}");
            let path = format!("C:\\Projects\\BevelApp1\\{main}");
            let mut file = SolutionFile::code(&key, main, &path);
            file.doc = doc;
            self.solution_model.add_file(file);
            self.solution_model.refresh(&mut ui[self.solution]);
            ui[self.status].set_text(0, format!("New File: {main}"));
        }
    }

    fn add_code_document(&mut self, file: &str, source: &str, ui: &mut Ui<Msg>) {
        let number = self.next_file;
        self.next_file += 1;
        let id = format!("newfile{number}");
        let (doc, page) = ui.dock_document(
            self.outer,
            DockPanel::new(file.to_owned()).id(id),
            Panel::new().bevel_outer(Bevel::None),
        );
        let mut editor = Memo::new(source.to_owned())
            .align(Align::Client)
            .word_wrap(false)
            .with_scroll_bars(ScrollBars::Both)
            .want_tab(true)
            .highlighter(cs_highlighter);
        if let Some(font) = &self.mono_font {
            editor = editor.font(font.clone()).font_size(10);
        }
        ui.add(page, editor);
        self.created_docs.push(doc);
        ui.activate_panel(doc);
    }

    fn show_file_dialog(&mut self, save: bool, ui: &mut Ui<Msg>) {
        if self.file.is_some() {
            return;
        }
        let filters = [
            FileFilter::new("C# Source (*.cs)", ["*.cs"]),
            FileFilter::new("Text Documents (*.txt)", ["*.txt"]),
            FileFilter::new("All Files (*.*)", ["*.*"]),
        ];
        let options = if save {
            FileDialogOptions::new()
                .caption("Save As")
                .initial_dir("/Documents/Projects")
                .initial_name("Form1.cs")
                .view(FileView::Details)
                .filters(filters)
        } else {
            FileDialogOptions::new()
                .caption("Open")
                .initial_dir("/Documents/Projects")
                .filters(filters)
        };
        let files = Box::new(self.files.clone());
        self.file = Some(if save {
            FileDialog::save(
                ui,
                self.form,
                options,
                files,
                Msg::FileDialog,
                Msg::FileResult,
            )
        } else {
            FileDialog::open(
                ui,
                self.form,
                options,
                files,
                Msg::FileDialog,
                Msg::FileResult,
            )
        });
    }

    fn file_result(&mut self, result: FileDialogResult, ui: &mut Ui<Msg>) {
        if self.reference_file {
            self.reference_file = false;
            if let FileDialogResult::Open { path, .. } = result
                && let Some(dialog) = &mut self.reference_dialog
            {
                dialog.add_path(&path, ui);
                ui[self.status].set_text(0, format!("Selected {path}"));
            }
            return;
        }
        if self.add_item_file {
            self.add_item_file = false;
            if let FileDialogResult::Open { path, .. } = result {
                let name = path.rsplit(['\\', '/']).next().unwrap_or(&path).to_owned();
                let number = self.solution_model.files.len() + 1;
                let key = format!("item{number}");
                let mut file = SolutionFile::code(&key, &name, &path);
                if name.ends_with(".cs")
                    && let Ok(text) = self.files.read(&path)
                {
                    self.add_code_document(&name, &text, ui);
                    file.doc = self.created_docs.last().copied();
                }
                self.solution_model.add_file(file);
                self.solution_model.refresh(&mut ui[self.solution]);
                ui[self.status].set_text(0, format!("Added {name} to the project"));
            }
            return;
        }
        match result {
            FileDialogResult::Open { path, .. } => match self.files.read(&path) {
                Ok(text) => {
                    ui[self.code].set_text(text);
                    self.output_lines.push(format!("Opened {path}"));
                    ui[self.status].set_text(2, format!("Opened {path}"));
                }
                Err(error) => {
                    ui[self.status].set_text(2, format!("Cannot read {path}: {error}"));
                }
            },
            FileDialogResult::Save { path, .. } => {
                let text = ui[self.code].text().to_owned();
                match self.files.write(&path, &text) {
                    Ok(()) => {
                        self.output_lines.push(format!("Saved {path}"));
                        ui[self.status].set_text(2, format!("Saved {path}"));
                    }
                    Err(error) => {
                        ui[self.status].set_text(2, format!("Cannot save {path}: {error}"));
                    }
                }
            }
            FileDialogResult::Canceled => {
                ui[self.status].set_text(2, "File dialog canceled");
            }
            FileDialogResult::Failed { message } => {
                ui[self.status].set_text(2, &message);
            }
            _ => {}
        }
    }
}

impl Workbench {
    fn toggle_breakpoint(&mut self, ui: &mut Ui<Msg>, line: usize) {
        self.debugger.toggle_breakpoint(line);
        self.sync_debug(ui);
        ui[self.status].set_text(
            0,
            format!(
                "Breakpoint {} at Form1.cs line {}",
                if self.debugger.breakpoint(line).is_some() {
                    "set"
                } else {
                    "removed"
                },
                line + 1
            ),
        );
    }

    fn toggle_breakpoint_at_caret(&mut self, ui: &mut Ui<Msg>) {
        let caret = ui[self.code].caret();
        let prefix: String = ui[self.code].text().chars().take(caret).collect();
        let line = prefix.matches('\n').count();
        self.toggle_breakpoint(ui, line);
    }

    fn jump_to_breakpoint(&mut self, ui: &mut Ui<Msg>, line: usize) {
        ui.activate_panel(self.code_doc);
        self.jump_to(ui, "Form1.cs", line + 1, 0);
        ui.focus(self.code);
        ui[self.status].set_text(0, format!("Form1.cs line {}", line + 1));
    }

    /// Pushes the simulated run into the caption, the Debug toolbar, the gutter and the debug
    /// windows. The status bar is deliberately untouched: VS2002's does not change color or
    /// text just because the app is broken.
    fn sync_debug(&mut self, ui: &mut Ui<Msg>) {
        let current = self
            .debugger
            .current_line()
            .filter(|_| self.debugger.is_stopped());
        {
            let code = &mut ui[self.code];
            code.clear_line_marks();
            code.clear_line_highlights();
            for bp in &self.debugger.breakpoints {
                code.set_line_mark(
                    bp.line,
                    Some(if bp.enabled {
                        debug::BREAK_MARK
                    } else {
                        debug::DISABLED_MARK
                    }),
                );
                if bp.enabled {
                    code.set_line_highlight(bp.line, Some((debug::BREAK_BG, debug::BREAK_FG)));
                }
            }
            if let Some(line) = current {
                // A yellow arrow over the maroon dot; the execution yellow wins the row, as
                // VS.NET's stopped line does.
                code.add_line_mark(line, debug::EXEC_MARK);
                code.set_line_highlight(line, Some((debug::EXEC_BG, debug::EXEC_FG)));
            }
        }
        let caption = format!(
            "Bevel Workbench - BevelApp1{}",
            self.debugger.caption_suffix()
        );
        ui.set_caption(self.form, caption);
        let debugging = self.debugger.is_debugging();
        let stopped = self.debugger.is_stopped();
        ui.set_band_visible(self.debug_bar, stopped);
        let bar = &mut ui[self.debug_bar];
        bar.set_button_enabled(0, stopped);
        bar.set_button_enabled(1, debugging);
        bar.set_button_enabled(3, stopped);
        bar.set_button_enabled(4, stopped);
        bar.set_button_enabled(5, stopped);
        bar.set_button_enabled(7, stopped);
        bar.set_button_enabled(8, debugging);
        bar.set_button_enabled(9, debugging);
        self.refresh_debug_views(ui);
        self.cpu.refresh(ui, &self.debugger);
    }

    fn refresh_debug_views(&mut self, ui: &mut Ui<Msg>) {
        let autos: Vec<ListItem> = self
            .debugger
            .locals()
            .iter()
            .take(5)
            .map(|(name, value)| ListItem::new(*name).subitem(*value))
            .collect();
        ui[self.autos_view].set_items(autos);
        let locals: Vec<ListItem> = self
            .debugger
            .local_rows()
            .into_iter()
            .map(|(name, value)| ListItem::new(name).subitem(value))
            .collect();
        ui[self.locals_view].set_items(locals);
        let stack: Vec<ListItem> = self
            .debugger
            .stack()
            .iter()
            .enumerate()
            .map(|(index, (name, line))| {
                let item = ListItem::new(*name).subitem((line + 1).to_string());
                if index == 0 { item.image(0) } else { item }
            })
            .collect();
        ui[self.callstack_view].set_items(stack);

        let rows = self.debugger.watch_rows();
        let cells: Vec<Vec<String>> = (0..rows)
            .map(|row| {
                let name = self.debugger.watches.get(row).cloned().unwrap_or_default();
                let value = if name.is_empty() {
                    String::new()
                } else {
                    self.debugger.value(&name)
                };
                vec![name, value]
            })
            .collect();
        ui[self.watch_grid].set_cells(cells);

        let cells: Vec<Vec<String>> = self
            .debugger
            .breakpoints
            .iter()
            .map(|bp| {
                vec![
                    if bp.enabled { "True" } else { "False" }.to_owned(),
                    "Form1.cs".to_owned(),
                    bp.display_line().to_string(),
                    if bp.condition.is_empty() {
                        "(none)".to_owned()
                    } else {
                        bp.condition.clone()
                    },
                    bp.pass.to_string(),
                ]
            })
            .collect();
        ui[self.breakpoints_grid].set_cells(cells);
        self.breakpoint_selected = self
            .breakpoint_selected
            .min(self.debugger.breakpoints.len().saturating_sub(1));
        if self.debugger.breakpoints.is_empty() {
            ui[self.breakpoints_grid].set_selected(None);
        } else {
            ui[self.breakpoints_grid].set_selected(Some((self.breakpoint_selected, 0)));
        }

        if let Ok(mut values) = self.hover_values.lock() {
            values.clear();
            if self.debugger.is_stopped() {
                for (name, value) in self.debugger.local_rows().into_iter().chain(
                    self.debugger
                        .watches
                        .iter()
                        .filter(|watch| !watch.is_empty())
                        .map(|watch| (watch.clone(), String::new())),
                ) {
                    let value = if value.is_empty() {
                        self.debugger.value(&name)
                    } else {
                        value
                    };
                    values.push((name, value));
                }
            }
        }
    }

    /// The selected text, else the identifier at the caret, for QuickWatch's opening value.
    fn current_expression(&self, ui: &Ui<Msg>) -> String {
        let selected = ui[self.code].selected_text();
        if !selected.trim().is_empty() {
            return selected;
        }
        let text = ui[self.code].text().to_owned();
        let word = word_at(&text, ui[self.code].caret());
        if word.is_empty() {
            "this".to_owned()
        } else {
            word
        }
    }

    fn open_quick_watch(&mut self, ui: &mut Ui<Msg>) {
        if let Some(dialog) = &self.quick_watch
            && ui.form_rect(dialog.form()).is_some()
        {
            dialog.focus_expression(ui);
            return;
        }
        let expression = self.current_expression(ui);
        let dialog = QuickWatchDialog::show(ui, self.form, &self.quick_history, &expression);
        self.quick_watch = Some(dialog);
        self.refresh_quick_watch(ui);
    }

    fn push_quick_history(&mut self, expression: &str) {
        let expression = expression.trim();
        if expression.is_empty() {
            return;
        }
        self.quick_history.retain(|entry| entry != expression);
        self.quick_history.insert(0, expression.to_owned());
        self.quick_history.truncate(12);
    }

    fn quick_action(&mut self, action: QuickWatchAction, ui: &mut Ui<Msg>) {
        let Some(dialog) = &self.quick_watch else {
            return;
        };
        let expression = dialog.expression_text(ui);
        match action {
            QuickWatchAction::Close => {
                if let Some(dialog) = self.quick_watch.take() {
                    ui.close(dialog.form());
                }
            }
            QuickWatchAction::Recalculate => {
                if let Some(dialog) = &mut self.quick_watch {
                    dialog.reset_expansion();
                }
                self.push_quick_history(&expression);
                let history = self.quick_history.clone();
                if let Some(dialog) = &self.quick_watch {
                    dialog.set_history(ui, &history);
                }
                self.refresh_quick_watch(ui);
                ui[self.status].set_text(0, format!("QuickWatch: {expression}"));
            }
            QuickWatchAction::AddWatch => {
                self.debugger.add_watch(expression.clone());
                self.sync_debug(ui);
                self.push_quick_history(&expression);
                let history = self.quick_history.clone();
                if let Some(dialog) = &self.quick_watch {
                    dialog.set_history(ui, &history);
                }
                ui[self.status].set_text(0, format!("Watch added: {expression}"));
            }
            QuickWatchAction::Help => {
                ui[self.status].set_text(
                    0,
                    "QuickWatch: expand a row with +, edit Value to change it",
                );
            }
            QuickWatchAction::Toggle(row) => {
                let path = self
                    .quick_watch
                    .as_ref()
                    .and_then(|dialog| dialog.rows().get(row))
                    .filter(|row| row.expandable)
                    .map(|row| row.path.clone());
                if let Some(path) = path
                    && let Some(dialog) = &mut self.quick_watch
                {
                    dialog.toggle(&path);
                }
                self.refresh_quick_watch(ui);
            }
            QuickWatchAction::ValueEdited(row, text) => {
                let path = self
                    .quick_watch
                    .as_ref()
                    .and_then(|dialog| dialog.rows().get(row))
                    .map(|row| row.path.clone());
                let Some(path) = path.filter(|path| !path.is_empty()) else {
                    return;
                };
                match self.debugger.modify(&path, &text) {
                    Ok((_, display)) => {
                        ui[self.status].set_text(0, format!("{path} = {display}"));
                    }
                    Err(error) => {
                        ui[self.status].set_text(0, error);
                        return;
                    }
                }
                self.refresh_quick_watch(ui);
                self.sync_debug(ui);
            }
        }
    }

    /// Rebuilds QuickWatch's Current value rows from the stopped program and the dialog's
    /// expanded set. An object row expands into its fields and properties; methods stay out
    /// of the value grid, as VS.NET's QuickWatch does.
    fn refresh_quick_watch(&mut self, ui: &mut Ui<Msg>) {
        let Some(dialog) = &self.quick_watch else {
            return;
        };
        let expression = dialog.expression_text(ui);
        let expanded = dialog.expanded().to_vec();
        let rows = self.quick_rows(&expression, &expanded);
        if let Some(dialog) = &mut self.quick_watch {
            dialog.set_rows(ui, rows);
        }
    }

    fn quick_rows(&self, expression: &str, expanded: &[String]) -> Vec<WatchRow> {
        let expression = expression.trim();
        let mut rows = Vec::new();
        if expression.is_empty() {
            return rows;
        }
        if !self.debugger.is_stopped() {
            rows.push(WatchRow {
                path: String::new(),
                name: expression.to_owned(),
                value: "Unable to evaluate expression.".to_owned(),
                type_name: String::new(),
                expandable: false,
                indent: 0,
                expander: None,
            });
            return rows;
        }
        let context = self.debugger.eval_context();
        if let Some(object) = self.debugger.inspect(expression) {
            let value = context
                .value(expression)
                .map(|value| value.display(eval::Dialect::CSharp))
                .unwrap_or_else(|| format!("{{{}}}", object.type_name));
            self.push_object_rows(
                &context, &object, expression, expression, 0, &value, expanded, &mut rows,
            );
            return rows;
        }
        match context.evaluate(expression) {
            Ok(value) => rows.push(WatchRow {
                path: expression.to_owned(),
                name: expression.to_owned(),
                value: value.display(eval::Dialect::CSharp),
                type_name: value.type_name(eval::Dialect::CSharp),
                expandable: false,
                indent: 0,
                expander: None,
            }),
            Err(error) => rows.push(WatchRow {
                path: expression.to_owned(),
                name: expression.to_owned(),
                value: error.message,
                type_name: String::new(),
                expandable: false,
                indent: 0,
                expander: None,
            }),
        }
        rows
    }

    #[allow(clippy::too_many_arguments)]
    fn push_object_rows(
        &self,
        context: &eval::EvalContext,
        object: &eval::ObjectInfo,
        path: &str,
        label: &str,
        depth: usize,
        value: &str,
        expanded: &[String],
        rows: &mut Vec<WatchRow>,
    ) {
        let open = expanded.iter().any(|entry| entry == path);
        let indent = depth as i32 * 14 + 13;
        rows.push(WatchRow {
            path: path.to_owned(),
            name: label.to_owned(),
            value: value.to_owned(),
            type_name: object.type_name.clone(),
            expandable: true,
            indent,
            expander: Some(open),
        });
        if !open || depth >= 4 {
            return;
        }
        for member in &object.members {
            if !matches!(
                member.kind,
                eval::MemberKind::Data | eval::MemberKind::Property
            ) {
                continue;
            }
            let child_path = format!("{path}.{}", member.name);
            let child = context.object(&child_path);
            let child_value = member.value.display(eval::Dialect::CSharp);
            match child {
                Some(child) => self.push_object_rows(
                    context,
                    child,
                    &child_path,
                    &member.name,
                    depth + 1,
                    &child_value,
                    expanded,
                    rows,
                ),
                None => rows.push(WatchRow {
                    path: child_path,
                    name: member.name.clone(),
                    value: member.value.display(eval::Dialect::CSharp),
                    type_name: member.value.type_name(eval::Dialect::CSharp),
                    expandable: false,
                    indent: (depth as i32 + 1) * 14 + 13,
                    expander: None,
                }),
            }
        }
    }
}

impl Workbench {
    fn show_command_window(&mut self, ui: &mut Ui<Msg>) {
        self.command.apply_ui_font(ui);
        ui.show_panel(self.command.panel);
        ui.activate_panel(self.command.panel);
        ui.focus(self.command.memo);
        ui[self.status].set_text(0, "Command Window");
    }

    fn show_macro_explorer(&mut self, ui: &mut Ui<Msg>) {
        ui.show_panel(self.macro_explorer.panel);
        ui.activate_panel(self.macro_explorer.panel);
        ui.focus(self.macro_explorer.tree);
        ui[self.status].set_text(0, "Macro Explorer");
    }

    fn run_command(&mut self, action: command_window::Action, ui: &mut Ui<Msg>) {
        match action {
            command_window::Action::ShowPane(id) => {
                if let Some(panel) = self.pane_handle(id) {
                    ui.show_panel(panel);
                    ui.activate_panel(panel);
                }
                ui[self.status].set_text(0, id);
            }
            command_window::Action::Run(message) => self.update(message, ui),
        }
    }

    fn handle_command(&mut self, event: command_window::Event, ui: &mut Ui<Msg>) {
        match event {
            command_window::Event::Changed(text) => self.command.changed(ui, text),
            command_window::Event::Submit => {
                let action = self.command.submit(ui, &self.debugger);
                if let Some(action) = action {
                    self.run_command(action, ui);
                }
                ui.focus(self.command.memo);
                ui[self.status].set_text(0, self.command.mode.caption());
            }
            command_window::Event::Recall(forward) => self.command.recall(ui, forward),
        }
    }

    fn handle_server(&mut self, event: server_explorer::Event, ui: &mut Ui<Msg>) {
        match event {
            server_explorer::Event::Select(node) => {
                let key = node.and_then(|node| ui[self.server.tree].key(node).map(str::to_owned));
                let what = key
                    .as_deref()
                    .map_or("Server Explorer", |key| self.server.describe(key));
                ui[self.status].set_text(0, what);
            }
            server_explorer::Event::Activate => self.open_server_table(ui),
            server_explorer::Event::Refresh => {
                self.server.refreshing = true;
                self.server.populate(ui);
                ui[self.status].set_text(0, "Server Explorer refreshed");
            }
            server_explorer::Event::StopRefresh => {
                self.server.refreshing = false;
                ui[self.status].set_text(0, "Server Explorer refresh stopped");
            }
            server_explorer::Event::ConnectDatabase => {
                self.server.open_data_link(ui, self.form);
            }
            server_explorer::Event::ConnectServer => {
                self.server.connect_server(ui);
                ui[self.status].set_text(0, "Connected to server");
            }
            server_explorer::Event::DataLink(action) => {
                if let Some(dialog) = &mut self.server.data_link {
                    dialog.handle(action, ui);
                }
            }
            server_explorer::Event::DataLinkResult(result) => {
                let Some(dialog) = self.server.data_link.take() else {
                    return;
                };
                let server = dialog.server(ui);
                let database = dialog.database(ui);
                let provider = dialog.provider().to_owned();
                let windows_auth = dialog.windows_auth();
                let user = dialog.user(ui);
                ui.close(dialog.form());
                if result == bevel::ModalResult::Ok {
                    let name = if database.trim().is_empty() {
                        "BevelApp1".to_owned()
                    } else {
                        database.trim().to_owned()
                    };
                    self.server.connect_database(
                        ui,
                        server,
                        database,
                        provider,
                        windows_auth,
                        user,
                    );
                    ui[self.status].set_text(0, format!("Connected to {name}"));
                }
            }
        }
    }

    /// Opens the table under the selected Server Explorer node in a read-only grid document.
    fn open_server_table(&mut self, ui: &mut Ui<Msg>) {
        let key = ui[self.server.tree]
            .selected()
            .and_then(|node| ui[self.server.tree].key(node).map(str::to_owned));
        let Some(table) = key
            .as_deref()
            .and_then(|key| self.server.table(key))
            .cloned()
        else {
            return;
        };
        let rows = table.rows.clone();
        let grid = server_explorer::table_grid(&table);
        let id = format!("table:{}", self.created_docs.len());
        let (doc, grid) =
            ui.dock_document(self.outer, DockPanel::new(table.name.clone()).id(id), grid);
        ui[grid].set_cells(rows);
        self.created_docs.push(doc);
        ui.activate_panel(doc);
        ui[self.status].set_text(0, format!("Opened table {}", table.name));
    }

    fn handle_macro(&mut self, event: macro_explorer::Event, ui: &mut Ui<Msg>) {
        match event {
            macro_explorer::Event::Select(_) => {
                ui[self.status].set_text(0, "Macro Explorer");
            }
            macro_explorer::Event::Activate => {
                let Some(node) = ui[self.macro_explorer.tree].selected() else {
                    return;
                };
                if let Some(lines) = self.macro_explorer.run(ui, node) {
                    for line in lines {
                        self.log_output(ui, line);
                    }
                    ui[self.status].set_text(0, "Macro completed");
                }
            }
            macro_explorer::Event::Renamed(node, text) => {
                self.macro_explorer.renamed(ui, node, &text);
            }
            macro_explorer::Event::Command(macro_explorer::Command::Run, key) => {
                if let Some(lines) = self.macro_explorer.run_key(ui, &key) {
                    for line in lines {
                        self.log_output(ui, line);
                    }
                    ui[self.status].set_text(0, "Macro completed");
                }
            }
            macro_explorer::Event::Command(command, key) => {
                if let Some(status) = self.macro_explorer.command(ui, command, &key) {
                    ui[self.status].set_text(0, status);
                }
            }
        }
    }
}

impl Application for Workbench {
    type Message = Msg;

    fn init(ui: &mut Ui<Msg>) -> Self {
        ui.set_font(Font::from_bytes(FONT).expect("the bundled font is valid"));
        let missing_fonts = theme_fonts::register(ui);
        let mono = theme_fonts::mono();
        if !missing_fonts.is_empty() {
            log::warn!(
                target: "workbench",
                "theme fonts not found ({}); falling back to the classic UI face (crates/bevel-fonts/fonts)",
                missing_fonts.join(", ")
            );
        }
        let theme = initial_theme();
        ui.set_theme(theme.build());
        let images = glyphs::images();
        ui.set_command_bar_style(CommandBarStyle::Flat);
        ui.set_menu_images(images.clone());
        let scheme = ui.scheme().clone();
        let code_text = CODE_SOURCE.join("\r\n");

        let mut form = ui
            .form()
            .caption("Bevel Workbench - BevelApp1")
            .icon(app_icons::workbench())
            .size(WINDOW.0, WINDOW.1)
            .menu(main_menu(theme, false))
            .on_context_menu(Msg::ContextMenu)
            .on_key(|event| {
                if !event.pressed {
                    return None;
                }
                if event.modifiers.alt && !event.modifiers.ctrl {
                    return match event.key {
                        Key::Left => Some(Msg::Help(HelpMsg::Back)),
                        Key::Right => Some(Msg::Help(HelpMsg::Forward)),
                        _ => None,
                    };
                }
                if event.key == Key::Enter && !event.modifiers.ctrl {
                    return Some(Msg::Help(HelpMsg::Enter));
                }
                None
            })
            .on_close(Msg::Exit);

        // The standard, build and debug toolbars are bands of one top-edge host, flat like
        // the Office XP-era bars VS2002 used.
        let bands = form.add(
            ToolBand::new()
                .align(Align::Top)
                .images(images.clone())
                .on_layout_change(Msg::ToolBandLayoutChanged)
                .on_customize(Msg::CustomizeToolBands)
                .command(
                    ToolBandCommand::new("new-project", "New Project", "File")
                        .image(icon::NEW_PROJECT),
                    || {
                        ToolButton::new("New Project")
                            .image(icon::NEW_PROJECT)
                            .on_click(Msg::NewProject)
                    },
                )
                .command(
                    ToolBandCommand::new("new-file", "New File", "File").image(icon::NEW_FILE),
                    || {
                        ToolButton::new("New File")
                            .image(icon::NEW_FILE)
                            .on_click(Msg::NewFile)
                    },
                )
                .command(
                    ToolBandCommand::new("save-all", "Save All", "File").image(icon::SAVE_ALL),
                    || {
                        ToolButton::new("Save All")
                            .image(icon::SAVE_ALL)
                            .on_click(Msg::SaveAll)
                    },
                )
                .command(
                    ToolBandCommand::new("cut", "Cut", "Edit").image(icon::CUT),
                    || {
                        ToolButton::new("Cut")
                            .image(icon::CUT)
                            .on_click(Msg::Status("Cut"))
                    },
                )
                .command(
                    ToolBandCommand::new("copy", "Copy", "Edit").image(icon::COPY),
                    || {
                        ToolButton::new("Copy")
                            .image(icon::COPY)
                            .on_click(Msg::Status("Copy"))
                    },
                )
                .command(
                    ToolBandCommand::new("paste", "Paste", "Edit").image(icon::PASTE),
                    || {
                        ToolButton::new("Paste")
                            .image(icon::PASTE)
                            .on_click(Msg::Status("Paste"))
                    },
                )
                .command(
                    ToolBandCommand::new("undo", "Undo", "Edit").image(icon::UNDO),
                    || {
                        ToolButton::new("Undo")
                            .image(icon::UNDO)
                            .on_click(Msg::Status("Undo"))
                    },
                )
                .command(
                    ToolBandCommand::new("redo", "Redo", "Edit").image(icon::REDO),
                    || {
                        ToolButton::new("Redo")
                            .image(icon::REDO)
                            .on_click(Msg::Status("Redo"))
                    },
                )
                .command(
                    ToolBandCommand::new("build", "Build Solution", "Build").image(icon::BUILD),
                    || {
                        ToolButton::new("Build Solution")
                            .image(icon::BUILD)
                            .on_click(Msg::BuildSolution)
                    },
                )
                .command(
                    ToolBandCommand::new("cancel-build", "Cancel Build", "Build")
                        .image(icon::CANCEL_BUILD),
                    || {
                        ToolButton::new("Cancel Build")
                            .image(icon::CANCEL_BUILD)
                            .on_click(Msg::Status("Cancel Build"))
                    },
                )
                .command(
                    ToolBandCommand::new("start", "Start", "Debug").image(icon::START),
                    || {
                        ToolButton::new("Start")
                            .image(icon::START)
                            .on_click(Msg::StartDebugging)
                    },
                )
                .command(
                    ToolBandCommand::new("break-all", "Break All", "Debug").image(icon::BREAK),
                    || {
                        ToolButton::new("Break All")
                            .image(icon::BREAK)
                            .on_click(Msg::BreakAll)
                    },
                )
                .command(
                    ToolBandCommand::new("step-over", "Step Over", "Debug").image(icon::STEP_OVER),
                    || {
                        ToolButton::new("Step Over")
                            .image(icon::STEP_OVER)
                            .on_click(Msg::StepOver)
                    },
                )
                .command(
                    ToolBandCommand::new("solution", "Solution Explorer", "View")
                        .image(icon::SOLUTION),
                    || {
                        ToolButton::new("Solution Explorer")
                            .image(icon::SOLUTION)
                            .on_click(Msg::TogglePane("solution"))
                    },
                )
                .command(
                    ToolBandCommand::new("properties", "Properties", "View")
                        .image(icon::PROPERTIES),
                    || {
                        ToolButton::new("Properties")
                            .image(icon::PROPERTIES)
                            .on_click(Msg::TogglePane("properties"))
                    },
                )
                .command(
                    ToolBandCommand::new("toolbox", "Toolbox", "View").image(icon::TOOLBOX),
                    || {
                        ToolButton::new("Toolbox")
                            .image(icon::TOOLBOX)
                            .on_click(Msg::TogglePane("toolbox"))
                    },
                ),
        );
        let standard = form.add_to(
            bands,
            ToolBar::new()
                .flat(true)
                .band("standard", "Standard")
                .with_images(images.clone())
                .button(
                    ToolButton::new("New Project")
                        .image(icon::NEW_PROJECT)
                        .on_click(Msg::NewProject),
                )
                .button(
                    ToolButton::new("New File")
                        .image(icon::NEW_FILE)
                        .on_click(Msg::NewFile),
                )
                .button(
                    ToolButton::new("Open File")
                        .image(icon::OPEN)
                        .on_click(Msg::Status("Open File")),
                )
                .button(
                    ToolButton::new("Save Form1.cs")
                        .image(icon::SAVE)
                        .on_click(Msg::Save),
                )
                .button(
                    ToolButton::new("Save All")
                        .image(icon::SAVE_ALL)
                        .on_click(Msg::SaveAll),
                )
                .button(ToolButton::separator())
                .button(
                    ToolButton::new("Cut")
                        .image(icon::CUT)
                        .on_click(Msg::Status("Cut")),
                )
                .button(
                    ToolButton::new("Copy")
                        .image(icon::COPY)
                        .on_click(Msg::Status("Copy")),
                )
                .button(
                    ToolButton::new("Paste")
                        .image(icon::PASTE)
                        .on_click(Msg::Status("Paste")),
                )
                .button(ToolButton::separator())
                .button(
                    ToolButton::new("Undo")
                        .image(icon::UNDO)
                        .on_click(Msg::Status("Undo")),
                )
                .button(
                    ToolButton::new("Redo")
                        .image(icon::REDO)
                        .on_click(Msg::Status("Redo")),
                )
                .button(ToolButton::separator())
                .button(
                    ToolButton::new("Help")
                        .image(icon::HELP)
                        .on_click(Msg::Status("Help")),
                )
                .button(ToolButton::separator())
                .button(
                    ToolButton::new("Back")
                        .image(icon::BACK)
                        .hint("Back (Alt+Left)")
                        .on_click(Msg::Help(HelpMsg::Back)),
                )
                .button(
                    ToolButton::new("Forward")
                        .image(icon::FORWARD)
                        .hint("Forward (Alt+Right)")
                        .on_click(Msg::Help(HelpMsg::Forward)),
                ),
        );
        let build_bar = form.add_to(
            bands,
            ToolBar::new()
                .flat(true)
                .band("build", "Build")
                .with_images(images.clone())
                .button(
                    ToolButton::new("Build Solution")
                        .image(icon::BUILD)
                        .on_click(Msg::BuildSolution),
                )
                .button(
                    ToolButton::new("Build Selection")
                        .image(icon::BUILD_SELECTION)
                        .on_click(Msg::BuildSolution),
                )
                .button(
                    ToolButton::new("Cancel Build")
                        .image(icon::CANCEL_BUILD)
                        .on_click(Msg::Status("Cancel Build")),
                )
                .button(ToolButton::separator())
                .button(
                    ToolButton::new("Start")
                        .image(icon::START)
                        .on_click(Msg::Status("Start")),
                )
                .button(
                    ToolButton::new("Break All")
                        .image(icon::BREAK)
                        .on_click(Msg::Status("Break All")),
                )
                .button(
                    ToolButton::new("Stop Debugging")
                        .image(icon::STOP)
                        .on_click(Msg::Status("Stop Debugging")),
                )
                .button(ToolButton::separator())
                .button(
                    ToolButton::new("Find in Files")
                        .image(icon::FIND)
                        .on_click(Msg::Status("Find in Files")),
                ),
        );

        // The Debug toolbar appears when the simulated run breaks, like VS.NET's own.
        let debug_bar = form.add_to(
            bands,
            ToolBar::new()
                .flat(true)
                .band("debug", "Debug")
                .visible(false)
                .with_images(images.clone())
                .button(
                    ToolButton::new("Continue")
                        .image(icon::START)
                        .hint("Continue (F5)")
                        .on_click(Msg::StartDebugging),
                )
                .button(
                    ToolButton::new("Stop Debugging")
                        .image(icon::STOP)
                        .hint("Stop Debugging (Shift+F5)")
                        .on_click(Msg::StopDebugging),
                )
                .button(ToolButton::separator())
                .button(
                    ToolButton::new("Step Into")
                        .image(icon::STEP_INTO)
                        .hint("Step Into (F11)")
                        .on_click(Msg::StepInto),
                )
                .button(
                    ToolButton::new("Step Over")
                        .image(icon::STEP_OVER)
                        .hint("Step Over (F10)")
                        .on_click(Msg::StepOver),
                )
                .button(
                    ToolButton::new("Step Out")
                        .image(icon::STEP_OUT)
                        .hint("Step Out (Shift+F11)")
                        .on_click(Msg::StepOut),
                )
                .button(ToolButton::separator())
                .button(
                    ToolButton::new("Show Next Statement")
                        .image(icon::NEXT_STATEMENT)
                        .hint("Show Next Statement")
                        .on_click(Msg::NextStatement),
                )
                .button(
                    ToolButton::new("Restart")
                        .image(icon::RESTART)
                        .hint("Restart")
                        .on_click(Msg::RestartDebugging),
                )
                .button(
                    ToolButton::new("Break All")
                        .image(icon::BREAK_ALL)
                        .hint("Break All")
                        .on_click(Msg::BreakAll),
                )
                .button(ToolButton::separator())
                .button(
                    ToolButton::new("Toggle Breakpoint")
                        .image(icon::BREAK)
                        .hint("Toggle Breakpoint (F9)")
                        .on_click(Msg::ToggleBreakpoint),
                ),
        );

        // The Layout toolbar: a flat band, hidden until the designer becomes the active
        // document.
        let layout_bar = form.add_to(
            bands,
            layout_tools::toolbar(images.clone())
                .band("layout", "Layout")
                .visible(false)
                .with_hint("Layout"),
        );

        let status = form.add(
            StatusBar::new()
                // The first panel springs to fill the space left by the fixed caret and
                // insert panels, as VS.NET's status bar does.
                .panel(StatusPanel::new("Ready").spring())
                .panel(StatusPanel::new("Ln 1, Col 1, Ch 1").width(150))
                .panel(StatusPanel::new("INS").width(44)),
        );

        // The right column is one right zone with two groups: Solution Explorer/Class View
        // above, Properties below, separated by a splitter (VS2002's default layout).
        let outer = form.add(
            DockHost::new()
                .sizes(DockSizes {
                    left: 250,
                    right: RIGHT_WIDTH,
                    top: 160,
                    bottom: 190,
                })
                .with_dirty_marker(DirtyMarker::Star)
                .active_files_menu(true)
                .on_close(|id| Msg::DockClose(id.to_owned()))
                .on_activate(|id| Msg::DockActivate(id.to_owned()))
                .on_state_changed(|id, state| Msg::DockState(id.to_owned(), state))
                .on_layout_changed(Msg::DockLayoutChanged),
        );

        // Left: the auto-hidden Toolbox and Server Explorer.
        let (toolbox_panel, toolbox_body) = form.ui().dock_tool(
            outer,
            DockPanel::new("Toolbox").id("toolbox"),
            DockSide::Left,
            Panel::new().bevel_outer(Bevel::None),
        );
        let toolbox = form.add_to(
            toolbox_body,
            TreeView::new()
                .align(Align::Client)
                .with_images(images.clone())
                .on_change(Msg::ToolboxPick),
        );
        let server_explorer =
            server_explorer::ServerExplorer::build(&mut form, outer, images.clone());
        let server_panel = server_explorer.panel;
        // Center: Start Page, Form1.cs [Design] and Form1.cs.
        let (start_doc, start) = form.ui().dock_document(
            outer,
            DockPanel::new("Start Page").id("start"),
            Canvas::new()
                .color(scheme.window)
                .on_resize(|_| Msg::StartResize)
                .on_mouse(|event| match event {
                    MouseEvent {
                        kind: MouseKind::Down(MouseButton::Left),
                        ..
                    } => Some(Msg::StartClick(event.position)),
                    _ => None,
                }),
        );
        let (designer_doc, design_view) = form.ui().dock_document(
            outer,
            DockPanel::new("Form1.cs [Design]").id("designer"),
            ScrollBox::new().fill_viewport(true),
        );
        let surface = form.add_to(
            design_view,
            DesignSurface::new()
                .auto_size(true)
                .form_caption("Form1")
                .form_size(460, 300)
                .with_grid(Some(8))
                .snap(true)
                .guides(false)
                .keyboard_style(DesignKeyboard::Windows)
                .handle_style(bevel::HandleStyle::Outline)
                .tray(true)
                .on_event(Msg::Design)
                .on_menu_event(Msg::Menu),
        );
        let (code_doc, code_page) = form.ui().dock_document(
            outer,
            DockPanel::new("Form1.cs").id("code"),
            Panel::new().bevel_outer(Bevel::None),
        );
        let hover_values: std::sync::Arc<std::sync::Mutex<Vec<(String, String)>>> =
            std::sync::Arc::new(std::sync::Mutex::new(Vec::new()));
        let hover = hover_values.clone();
        let mut editor = Memo::new(code_text)
            .align(Align::Client)
            .word_wrap(false)
            .mark_margin(20)
            .line_numbers(true)
            .with_tab_stops(8)
            .with_scroll_bars(ScrollBars::Both)
            .want_tab(true)
            .on_scroll(Msg::CodeScrolled)
            .on_change(|_| Msg::CodeChanged)
            .on_caret(Msg::CodeCaret)
            .on_gutter_click(Msg::GutterClick)
            .hover_hint(move |text, index| debug_hover(&hover, text, index))
            .highlighter(cs_highlighter)
            .completion_style(CompletionStyle::IntelliSense)
            .completion_source(cs_completion)
            .signature_source(cs_signatures);
        if let Some(font) = &mono {
            editor = editor.font(font.clone()).font_size(10);
        }
        let code = form.add_to(code_page, editor);

        // Right top: Solution Explorer (with its toolbar) and Class View.
        let (solution_panel, solution_body) = form.ui().dock_tool(
            outer,
            DockPanel::new("Solution Explorer").id("solution"),
            DockSide::Right,
            Panel::new().bevel_outer(Bevel::None),
        );
        form.add_to(
            solution_body,
            ToolBar::new()
                .flat(true)
                .align(Align::Top)
                .with_images(images.clone())
                .button(
                    ToolButton::new("View Code")
                        .image(icon::CODE)
                        .hint("View Code")
                        .on_click(Msg::ProjectMenu(SolutionCommand::ViewCode, String::new())),
                )
                .button(
                    ToolButton::new("View Designer")
                        .image(icon::DESIGN)
                        .hint("View Designer")
                        .on_click_with(|| {
                            Msg::ProjectMenu(SolutionCommand::ViewDesigner, String::new())
                        }),
                )
                .button(
                    ToolButton::new("Refresh")
                        .image(icon::LINK)
                        .hint("Refresh")
                        .on_click(Msg::ProjectMenu(SolutionCommand::Refresh, String::new())),
                )
                .button(
                    ToolButton::new("Show All Files")
                        .image(icon::FOLDER)
                        .hint("Show All Files")
                        .on_click(Msg::ShowAllFiles),
                )
                .button(
                    ToolButton::new("Properties")
                        .image(icon::PROPERTIES)
                        .hint("Properties")
                        .on_click(Msg::ProjectMenu(SolutionCommand::Properties, String::new())),
                ),
        );
        let solution = form.add_to(
            solution_body,
            TreeView::new()
                .with_images(images.clone())
                .align(Align::Client)
                .editable_labels(true)
                .on_change(Msg::Project)
                .on_label_edit(Msg::ProjectRenamed),
        );
        let (class_panel, class_body) = form.ui().dock_tool(
            outer,
            DockPanel::new("Class View").id("class"),
            DockSide::Right,
            Panel::new().bevel_outer(Bevel::None),
        );
        form.add_to(
            class_body,
            ToolBar::new()
                .flat(true)
                .align(Align::Top)
                .with_images(images.clone())
                .button(
                    ToolButton::drop_down(
                        "Sort By Type",
                        Menu::new()
                            .item(
                                MenuItem::new("Sort By &Type")
                                    .on_click(Msg::ClassSort(ClassSort::Type)),
                            )
                            .item(
                                MenuItem::new("Sort &Alphabetically")
                                    .on_click(Msg::ClassSort(ClassSort::Alphabetic)),
                            )
                            .item(
                                MenuItem::new("Sort By &Access")
                                    .on_click(Msg::ClassSort(ClassSort::Access)),
                            ),
                    )
                    .image(icon::SORT)
                    .hint("Sort By Type"),
                )
                .button(
                    ToolButton::new("New Folder")
                        .image(icon::FOLDER)
                        .hint("New Folder")
                        .on_click(Msg::ClassNewFolder),
                ),
        );
        let class_view = form.add_to(
            class_body,
            TreeView::new()
                .with_images(images.clone())
                .align(Align::Client)
                .hide_selection(false)
                .on_change(Msg::Class)
                .on_activate(|_| Msg::ClassActivated),
        );
        // The Macro Explorer shares the right top group but starts closed, as VS.NET leaves it
        // until Tools → Macros → Macro Explorer is used.
        let macro_explorer = macro_explorer::MacroExplorer::build(&mut form, outer, images.clone());
        form.ui().close_panel(macro_explorer.panel);

        // Right bottom: the Properties window.
        let (properties_panel, properties_body) = form.ui().dock_tool(
            outer,
            DockPanel::new("Properties").id("properties"),
            DockSide::Right,
            Panel::new().bevel_outer(Bevel::None),
        );
        let object_row = form.add_to(
            properties_body,
            Panel::new()
                .align(Align::Top)
                .bounds(0, 0, 0, 28)
                .bevel_outer(Bevel::None),
        );
        let object_box = form.add_to(
            object_row,
            ComboBox::new()
                .style(ComboStyle::DropDownList)
                .bounds(4, 4, RIGHT_WIDTH - 20, 21)
                .anchors(Anchors::LEFT | Anchors::TOP | Anchors::RIGHT)
                .on_change(Msg::SelectObject),
        );
        let sort_bar = form.add_to(
            properties_body,
            ToolBar::new()
                .flat(true)
                .align(Align::Top)
                .with_images(images.clone())
                .button(
                    ToolButton::check("Categorized")
                        .image(icon::CATEGORIZED)
                        .down(true)
                        .grouped(true)
                        .allow_all_up(true)
                        .hint("Categorized")
                        .on_click(Msg::Sort(true)),
                )
                .button(
                    ToolButton::check("Alphabetical")
                        .image(icon::ALPHABETIC)
                        .grouped(true)
                        .allow_all_up(true)
                        .hint("Alphabetical")
                        .on_click(Msg::Sort(false)),
                )
                .button(ToolButton::separator())
                .button(
                    ToolButton::new("Properties")
                        .image(icon::PROPERTIES)
                        .down(true)
                        .hint("Properties")
                        .on_click(Msg::Status("Properties page")),
                )
                .button(
                    ToolButton::new("Events")
                        .image(icon::EVENT)
                        .hint("Events")
                        .on_click(Msg::Status("Events page")),
                ),
        );
        let properties = form.add_to(
            properties_body,
            PropertyGrid::new()
                .name("Properties")
                .description(true)
                .align(Align::Client)
                .on_change(Msg::PropertyChanged)
                .on_select(Msg::PropertySelected)
                .on_activate(Msg::PropertyActivated),
        );
        form.ui().dock_new_group(properties_panel, DockSide::Right);

        // Help: Dynamic Help joins the Properties group; Contents/Index/Search join the
        // top-right group and start closed until the Help menu opens them.
        let help = HelpSystem::build(form.ui(), outer, solution_panel, images.clone());

        // Bottom: Output, Task List and Find Results.
        let (output_panel, output) = form.ui().dock_tool(
            outer,
            DockPanel::new("Output").id("output"),
            DockSide::Bottom,
            Memo::new("")
                .read_only(true)
                .with_scroll_bars(ScrollBars::Both)
                .word_wrap(false),
        );
        let mut task_view = ListView::new()
            .with_images(images.clone())
            .row_select(true)
            .on_activate(Msg::TaskActivated);
        for (caption, width) in [("!", 28), ("Description", 360), ("File", 300), ("Line", 60)] {
            task_view = task_view.column(Column::new(caption).with_width(width));
        }
        // VS.NET's Task List has a filter row above its grid. The demo's own list is the
        // grid; the combo is the "Build Error tasks" filter.
        let (task_panel, task_content) = form.ui().dock_tool(
            outer,
            DockPanel::new("Task List").id("task"),
            DockSide::Bottom,
            Panel::new().bevel_outer(Bevel::None),
        );
        let task_filter = form.add_to(
            task_content,
            ComboBox::new()
                .style(ComboStyle::DropDownList)
                .items(["Build Error tasks", "All Tasks", "Comment", "Task"])
                .with_selected(1)
                .align(Align::Top)
                .on_change(|index| Msg::TaskFilter(index.unwrap_or(0))),
        );
        let task_list = form.add_to(task_content, task_view.align(Align::Client));
        // VS.NET's result pane is a read-only text window, not a grid: one criterion line,
        // one two-space-indented line per hit and a totals line.
        let (find_panel, find_list) = form.ui().dock_tool(
            outer,
            DockPanel::new("Find Results 1").id("find"),
            DockSide::Bottom,
            ListBox::new().on_double_click(Msg::FindActivated),
        );

        // The debug windows are bottom tool tabs, as VS.NET puts them: Autos, Locals,
        // Watch 1 (editable name cells), Call Stack (an arrow on the current frame) and
        // Breakpoints, beside Output.
        let autos_view = ListView::new()
            .column(Column::new("Name").with_width(190))
            .column(Column::new("Value").with_width(220));
        let (autos_panel, autos_view) = form.ui().dock_tool(
            outer,
            DockPanel::new("Autos").id("autos"),
            DockSide::Bottom,
            autos_view,
        );
        let locals_view = ListView::new()
            .column(Column::new("Name").with_width(190))
            .column(Column::new("Value").with_width(220));
        let (locals_panel, locals_view) = form.ui().dock_tool(
            outer,
            DockPanel::new("Locals").id("locals"),
            DockSide::Bottom,
            locals_view,
        );
        let watch_grid = Grid::new()
            .column(GridColumn::new("Name").with_width(190))
            .column(GridColumn::new("Value").with_width(250))
            .row_select(true)
            .on_edit(Msg::WatchEdited);
        let (watch_panel, watch_grid) = form.ui().dock_tool(
            outer,
            DockPanel::new("Watch 1").id("watch"),
            DockSide::Bottom,
            watch_grid,
        );
        let mut frame_images = ImageList::new(16, 16);
        frame_images.add(&debug::current_frame_image());
        let callstack_view = ListView::new()
            .small_images(frame_images)
            .column(Column::new("Function").with_width(250))
            .column(Column::new("Line").with_width(80));
        let (callstack_panel, callstack_view) = form.ui().dock_tool(
            outer,
            DockPanel::new("Call Stack").id("callstack"),
            DockSide::Bottom,
            callstack_view,
        );
        let breakpoints_grid = Grid::new()
            .column(GridColumn::new("Enabled").with_width(58).check())
            .column(GridColumn::new("File").with_width(100).read_only())
            .column(GridColumn::new("Line").with_width(56).read_only())
            .column(GridColumn::new("Condition").with_width(150).read_only())
            .column(GridColumn::new("Pass Count").with_width(80).read_only())
            .row_select(true)
            .on_select(|row, _| Msg::BreakpointSelected(row))
            .on_edit(|row, col, text| Msg::BreakpointEnabled(row, col == 0 && text != "False"))
            .on_activate(|row, _| Msg::BreakpointActivated(row));
        let (breakpoints_panel, breakpoints_grid) = form.ui().dock_tool(
            outer,
            DockPanel::new("Breakpoints").id("breakpoints"),
            DockSide::Bottom,
            breakpoints_grid,
        );
        let cpu = disasm::CpuWindows::build(&mut form, outer, mono.as_ref());
        // The Command Window is another bottom tool tab, next to Output and the debug panes.
        let command = command_window::CommandWindow::build(&mut form, outer, mono.as_ref());

        let mut components = vec![
            Component::new(Kind::Form, "Form1", "Form1", 0, 0, 460, 300).with_id(0),
            Component::new(Kind::Button, "button1", "button1", 24, 24, 120, 27).with_id(1),
            Component::new(Kind::Label, "label1", "label1", 24, 66, 120, 14).with_id(2),
            Component::new(Kind::TextBox, "textBox1", "textBox1", 24, 90, 160, 21).with_id(3),
            Component::new(Kind::CheckBox, "checkBox1", "checkBox1", 24, 122, 160, 17).with_id(4),
            Component::new(Kind::Timer, "timer1", "timer1", 0, 0, 16, 16).with_id(5),
            Component::new(Kind::MainMenu, "mainMenu1", "", 0, 0, 16, 16).with_id(6),
        ];
        // A new form's BackColor is Control (the theme face), and its controls number their
        // TabIndex in creation order (button1 0, label1 1, textBox1 2, checkBox1 3).
        components[0].back_color = scheme.button_face;
        layout_tools::assign_default_tab_order(&mut components);
        let tasks = vec![
            Task {
                kind: "Comment",
                description: "Wire the designer to the form model.".to_owned(),
                file: "Form1.cs".to_owned(),
                line: line_of("private System.ComponentModel"),
                column: 0,
                build: false,
            },
            Task {
                kind: "Task",
                description: "Add an event handler for checkBox1.".to_owned(),
                file: "Form1.cs".to_owned(),
                line: line_of("checkBox1_CheckedChanged"),
                column: 0,
                build: false,
            },
            Task {
                kind: "Warning",
                description: "The Start Page is an original illustration.".to_owned(),
                file: "Start Page".to_owned(),
                line: 1,
                column: 0,
                build: false,
            },
        ];
        let finds = Vec::new();

        let form_id = form.id();
        {
            let editor = &mut ui[code];
            editor.set_mark_image(debug::BREAK_MARK, Some(debug::breakpoint_image()));
            editor.set_mark_image(debug::EXEC_MARK, Some(debug::execution_image()));
            editor.set_mark_image(debug::DISABLED_MARK, Some(debug::disabled_image()));
        }
        let defaults = components.clone();
        let mut app = Workbench {
            form: form_id,
            theme,
            bands,
            standard,
            build_bar,
            layout_bar,
            layout_bar_enabled: true,
            designer_active: false,
            tab_order: false,
            tab_assigned: Vec::new(),
            tab_next: 0,
            debug_bar,
            outer,
            toolbox_panel,
            server_panel,
            solution_panel,
            class_panel,
            properties_panel,
            output_panel,
            task_panel,
            find_panel,
            start_doc,
            designer_doc,
            code_doc,
            start,
            surface,
            selection: Vec::new(),
            pending: None,
            undo: Vec::new(),
            redo: Vec::new(),
            next_id: 7,
            timer_glyph: images.get(icon::TIMER).cloned(),
            menu_glyph: images.get(icon::MENU).cloned(),
            menu_items: Vec::new(),
            menu_selection: None,
            menu_open: Vec::new(),
            menu_item_count: 0,
            code,
            toolbox,
            solution,
            class_view,
            class_sort: ClassSort::Type,
            class_selection: None,
            class_folders: Vec::new(),
            outline: outline::Outline::default(),
            outline_timer: None,
            object_browser: None,
            browser_type: None,
            browser_scope: 1,
            find_symbol_dialog: None,
            symbol_panel: None,
            symbol_list: None,
            symbol_hits: Vec::new(),
            task_list,
            task_filter: Some(task_filter),
            task_filter_index: 1,
            task_rows: Vec::new(),
            find_list,
            find_rows: Vec::new(),
            find_index: None,
            find_header: String::new(),
            find_total: String::new(),
            output,
            debugger: debug::Debugger::default(),
            cpu,
            autos_panel,
            locals_panel,
            watch_panel,
            callstack_panel,
            breakpoints_panel,
            autos_view,
            locals_view,
            watch_grid,
            callstack_view,
            breakpoints_grid,
            breakpoint_selected: 0,
            quick_watch: None,
            quick_history: Vec::new(),
            hover_values,
            properties,
            object_box,
            sort_bar,
            status,
            components,
            defaults,
            selected: 0,
            color_target: None,
            categorized: true,
            output_lines: Vec::new(),
            tasks,
            finds,
            companion_docs: Vec::new(),
            find_files_state: FindFilesState::default(),
            find_files: None,
            build_timer: None,
            build_step: 0,
            build_diagnostics: Vec::new(),
            build_output: Vec::new(),
            current_error: None,
            default_outer: None,
            default_bands: None,
            mono_font: mono,
            find: None,
            replace: None,
            file: None,
            new_item: None,
            options_state: WorkbenchOptionsState::default(),
            options: None,
            options_color: None,
            created_docs: Vec::new(),
            next_project: 2,
            next_file: 2,
            files: MemoryFileSystem::demo(),
            solution_model: SolutionModel::new(),
            reference_dialog: None,
            property_file: None,
            reference_browse: false,
            reference_file: false,
            help,
            add_item_file: false,
            command,
            server: server_explorer,
            macro_explorer,
        };

        let root = ui[toolbox].add_root(
            TreeNode::new("Windows Forms")
                .key("wf")
                .image(icon::TOOLBOX),
        );
        for (key, caption, image) in [
            ("pointer", "Pointer", icon::DESIGN),
            ("button", "Button", icon::FORM),
            ("label", "Label", icon::TASK),
            ("textbox", "TextBox", icon::PROPERTIES),
            ("checkbox", "CheckBox", icon::TASK),
            ("combobox", "ComboBox", icon::FIND),
            ("listbox", "ListBox", icon::OUTPUT),
            ("panel", "Panel", icon::FORM),
            ("timer", "Timer", icon::TIMER),
            ("mainmenu", "MainMenu", icon::MENU),
        ] {
            ui[toolbox].add_child(root, TreeNode::new(caption).key(key).image(image));
        }
        ui[toolbox].expand(root);
        let data = ui[toolbox].add_root(TreeNode::new("Data").key("data").image(icon::SERVER));
        ui[toolbox].add_child(
            data,
            TreeNode::new("DataSet")
                .key("dataset")
                .image(icon::REFERENCE),
        );
        ui[toolbox].add_child(
            data,
            TreeNode::new("DataView")
                .key("dataview")
                .image(icon::PROPERTIES),
        );

        // The Solution Explorer keeps its documents in the model, so Open and View Code
        // activate the same tabs the tree names.
        let designer_doc_for_model = designer_doc;
        let code_doc_for_model = code_doc;
        for file in &mut app.solution_model.files {
            file.doc = match file.key.as_str() {
                "form1" => Some(designer_doc_for_model),
                "designer" => Some(designer_doc_for_model),
                "assembly" => Some(code_doc_for_model),
                "config" => Some(code_doc_for_model),
                _ => None,
            };
        }
        app.solution_model.selected = Some("form1".to_owned());
        app.solution_model.refresh(&mut ui[solution]);

        // The outline comes from the real Form1.cs text, and the Task List follows.
        app.outline = outline::scan(outline::Language::CSharp, ui[app.code].text());
        app.refresh_class_view(ui);

        app.refresh_task_list(ui);
        app.refresh_find_results(ui);

        // The output the IDE shows before the first build.
        for line in [
            "------ Build started: Project: BevelApp1, Configuration: Debug .NET ------",
            "Preparing resources...",
            "Updating references...",
            "Performing main compilation...",
            "Build complete -- 0 errors, 0 warnings",
            "---------------------- Done ----------------------",
            "Build: 1 succeeded, 0 failed, 0 skipped",
        ] {
            app.log_output(ui, line);
        }

        // The default layout collapses both left panes to their edge tabs and gives the
        // right column VS2002's roughly 55/45 split.
        if let Some(mut layout) = ui.dock_layout(outer) {
            for panel in &mut layout.panels {
                if panel.id == "toolbox" || panel.id == "server" {
                    panel.auto_hidden = true;
                }
            }
            for group in &mut layout.groups {
                if group.side == DockSide::Right {
                    group.weight = if group.group == 0 { 55 } else { 45 };
                    group.active = group.group == 0;
                }
            }
            ui.apply_dock_layout(outer, &layout);
            app.default_outer = Some(layout);
        }
        if let Some(layout) = ui.tool_band_layout(bands) {
            app.default_bands = Some(layout);
        }
        ui.activate_panel(solution_panel);

        app.refresh_inspector(ui);
        ui[properties].set_selected(prop::NAME);
        app.redraw_start(ui);
        app.sync_design(ui);
        app.sync_designer_chrome(ui);
        app.refresh_edit_menu(ui);
        app.refresh_theme_menu(ui);
        app.sync_debug(ui);
        app
    }

    fn update(&mut self, message: Msg, ui: &mut Ui<Msg>) {
        self.update_inner(message, ui);
        self.sync_designer_chrome(ui);
    }
}

impl Workbench {
    fn update_inner(&mut self, message: Msg, ui: &mut Ui<Msg>) {
        log::debug!(target: "workbench", "{message:?}");
        match message {
            Msg::Status(what) => {
                ui[self.status].set_text(0, format!("{what}: not available in the demo"));
            }
            Msg::Theme(choice) => self.apply_theme(ui, choice),
            Msg::Exit => ui.close(self.form),
            Msg::About => {
                let text = format!(
                    "Bevel Workbench\nA 2002-era .NET IDE shell built from bevel {} widgets.\n\n\
                     The toolbar glyphs, Start Page and designer are original stand-ins; the \
                     code page is a live Memo widget.",
                    bevel::VERSION
                );
                ui.message_dialog(
                    self.form,
                    &text,
                    "About Bevel Workbench",
                    bevel::MessageIcon::Information,
                    bevel::MessageButtons::Ok,
                    |_| Msg::Status("About"),
                );
            }
            Msg::NewProject => self.show_new_item(ui, NewItemMode::Project),
            Msg::NewFile => self.show_new_item(ui, NewItemMode::File),
            Msg::NewItemAction(action) => {
                if action == NewProjectAction::Browse {
                    ui[self.status].set_text(0, "Browse: the demo uses a fixed project location");
                    return;
                }
                if let Some(dialog) = &mut self.new_item {
                    dialog.handle(action, ui);
                }
            }
            Msg::NewItemResult(result) => {
                let Some(dialog) = self.new_item.take() else {
                    return;
                };
                ui.close(dialog.form);
                if result == bevel::ModalResult::Ok
                    && let Some(template) = dialog.selected_template()
                {
                    let name = dialog.name_text(ui);
                    let location = dialog.location_text(ui);
                    match dialog.mode {
                        NewItemMode::Project => self.create_project(template, &name, &location, ui),
                        NewItemMode::File => self.create_file(template, &name, ui),
                    }
                }
            }
            Msg::ShowOptions => self.show_options(ui),
            Msg::Options(action) => {
                match &action {
                    OptionsAction::CustomForeground => self.open_options_color(ui, true),
                    OptionsAction::CustomBackground => self.open_options_color(ui, false),
                    OptionsAction::Foreground(Some(row)) if *row >= options::PALETTE.len() => {
                        self.open_options_color(ui, true);
                    }
                    OptionsAction::Background(Some(row)) if *row >= options::PALETTE.len() => {
                        self.open_options_color(ui, false);
                    }
                    _ => {}
                }
                if let Some(dialog) = &mut self.options {
                    dialog.handle(action, ui);
                    if let Some(message) = options::take_message(dialog) {
                        ui[self.status].set_text(0, format!("Options: {message}"));
                    }
                }
            }
            Msg::OptionsResult(result) => {
                let Some(dialog) = self.options.take() else {
                    return;
                };
                if result == bevel::ModalResult::Ok {
                    let state = dialog.state().clone();
                    let font = dialog.chosen_font();
                    self.apply_options(ui, state, font);
                }
            }
            Msg::OptionsColorPicked(color) => {
                let target = self.options_color.take();
                if let (Some(dialog), Some(foreground)) = (&mut self.options, target) {
                    dialog.set_custom_color(foreground, color, ui);
                }
            }
            Msg::OpenProject => {
                ui[self.status].set_text(0, "Open Project: the demo has one solution");
            }
            Msg::ShowFind => {
                if self
                    .find
                    .as_ref()
                    .is_some_and(|dialog| ui.form_rect(dialog.form()).is_none())
                {
                    self.find = None;
                }
                if self.find.is_none() {
                    let selected = ui[self.code].selected_text();
                    self.find = Some(
                        ui.find_dialog(
                            self.form,
                            FindDialogOptions::new()
                                .find_what(selected)
                                .show_whole_word(true)
                                .direction(FindDirection::Down),
                            Msg::Find,
                        ),
                    );
                } else if let Some(dialog) = &self.find {
                    dialog.focus_find(ui);
                }
            }
            Msg::ShowFindInFiles => self.show_find_files(ui),
            Msg::FindFilesSubmit => self.run_find_files(ui),
            Msg::FindFilesCancel => {
                if let Some(dialog) = self.find_files.take() {
                    ui.close(dialog.form());
                }
            }
            Msg::NextFindResult(forward) => self.cycle_find_result(forward, ui),
            Msg::ShowReplace => {
                if self
                    .replace
                    .as_ref()
                    .is_some_and(|dialog| ui.form_rect(dialog.form()).is_none())
                {
                    self.replace = None;
                }
                if self.replace.is_none() {
                    let selected = ui[self.code].selected_text();
                    self.replace = Some(
                        ui.replace_dialog(
                            self.form,
                            FindDialogOptions::new()
                                .find_what(selected)
                                .show_whole_word(true)
                                .direction(FindDirection::Down),
                            Msg::Replace,
                        ),
                    );
                } else if let Some(dialog) = &self.replace {
                    dialog.focus_find(ui);
                }
            }
            Msg::Find(action) => {
                let mut dialog = self.find.take();
                let request = dialog.as_mut().and_then(|d| d.handle(action, ui));
                self.find = (action != FindAction::Close).then_some(dialog).flatten();
                if let Some(request) = request {
                    self.find_request(request, ui);
                }
            }
            Msg::Replace(action) => {
                let mut dialog = self.replace.take();
                let request = dialog.as_mut().and_then(|d| d.handle(action, ui));
                self.replace = (action != FindAction::Close).then_some(dialog).flatten();
                if let Some(request) = request {
                    self.replace_request(request, action, ui);
                }
            }
            Msg::ShowOpen => {
                self.reference_file = false;
                self.add_item_file = false;
                self.show_file_dialog(false, ui);
            }
            Msg::ShowSaveAs => {
                self.reference_file = false;
                self.add_item_file = false;
                self.show_file_dialog(true, ui);
            }
            Msg::FileDialog(action) => {
                if let Some(dialog) = &mut self.file {
                    dialog.handle(action, ui);
                }
            }
            Msg::FileResult(result) => {
                self.file = None;
                self.file_result(result, ui);
            }
            Msg::Save => {
                ui.set_dirty(self.code_doc, false);
                self.log_output(ui, "Saved Form1.cs.");
                ui[self.status].set_text(0, "Form1.cs saved");
            }
            Msg::SaveAll => {
                ui.set_dirty(self.code_doc, false);
                ui.set_dirty(self.designer_doc, false);
                self.log_output(ui, "Saved all files.");
                ui[self.status].set_text(0, "All files saved");
            }
            Msg::TogglePane(id) => {
                let item = match id {
                    "toolbox" => view::TOOLBOX,
                    "server" => view::SERVER,
                    "solution" => view::SOLUTION,
                    "class" => view::CLASS,
                    "properties" => view::PROPERTIES,
                    "output" => view::OUTPUT,
                    "task" => view::TASK,
                    "find" => view::FIND,
                    _ => return,
                };
                self.toggle_pane(ui, id, item);
            }
            Msg::ToggleStandard => {
                let shown = !ui[self.standard].is_visible();
                ui.set_band_visible(self.standard, shown);
                if let Some(item) = ui
                    .menu_mut(self.form)
                    .and_then(|menu| menu.items_mut().get_mut(2))
                    .and_then(|item| item.submenu_mut())
                    .and_then(|view| view.items_mut().get_mut(view::TOOLBARS))
                    .and_then(|item| item.submenu_mut())
                    .and_then(|bar| bar.items_mut().first_mut())
                {
                    item.set_checked(shown);
                }
                ui[self.status].set_text(
                    0,
                    if shown {
                        "Standard toolbar shown"
                    } else {
                        "Standard toolbar hidden"
                    },
                );
            }
            Msg::ToggleBuildBar => {
                let shown = !ui[self.build_bar].is_visible();
                ui.set_band_visible(self.build_bar, shown);
                if let Some(item) = ui
                    .menu_mut(self.form)
                    .and_then(|menu| menu.items_mut().get_mut(2))
                    .and_then(|item| item.submenu_mut())
                    .and_then(|view| view.items_mut().get_mut(view::TOOLBARS))
                    .and_then(|item| item.submenu_mut())
                    .and_then(|bar| bar.items_mut().get_mut(1))
                {
                    item.set_checked(shown);
                }
                ui[self.status].set_text(
                    0,
                    if shown {
                        "Build toolbar shown"
                    } else {
                        "Build toolbar hidden"
                    },
                );
            }
            Msg::ToggleLayoutBar => {
                self.layout_bar_enabled = !self.layout_bar_enabled;
                Self::set_toolbars_check(ui, self.form, 2, self.layout_bar_enabled);
                self.refresh_layout_state(ui);
                ui[self.status].set_text(
                    0,
                    if self.layout_bar_enabled {
                        "Layout toolbar shown"
                    } else {
                        "Layout toolbar hidden"
                    },
                );
            }
            Msg::ToggleTabOrder => {
                if !self.designer_active {
                    ui[self.status].set_text(0, "Tab Order: open Form1.cs [Design] first");
                } else {
                    let on = !self.tab_order;
                    self.toggle_tab_order(ui, on);
                }
            }
            Msg::Layout(command) => self.apply_layout(ui, command),
            Msg::ResetLayout => self.reset_layout(ui),
            Msg::CloseAllDocuments => {
                ui.close_panel(self.designer_doc);
                ui.close_panel(self.code_doc);
                ui.activate_panel(self.start_doc);
                ui[self.status].set_text(0, "All documents closed");
            }
            Msg::NextDocument => {
                self.cycle_document(ui, true);
                ui[self.status].set_text(0, "Next document");
            }
            Msg::PreviousDocument => {
                self.cycle_document(ui, false);
                ui[self.status].set_text(0, "Previous document");
            }
            Msg::FloatActive => {
                if let Some(panel) = self.active_tool_pane(ui) {
                    ui.float(panel, Rect::new(180, 90, 300, 330));
                    ui[self.status].set_text(0, "Pane floated");
                    log::info!(target: "workbench", "Pane floated");
                }
            }
            Msg::DockActive => {
                if let Some(panel) = self.floating_tool_pane(ui) {
                    ui.redock(panel);
                    ui[self.status].set_text(0, "Pane docked");
                    log::info!(target: "workbench", "Pane docked");
                }
            }
            Msg::DockClose(id) => {
                ui[self.status].set_text(0, format!("{id} closed"));
                self.refresh_view_checks(ui);
            }
            Msg::DockActivate(id) => {
                ui[self.status].set_text(0, id.clone());
                self.update_help_context(ui, &id);
            }
            Msg::DockState(id, state) => {
                ui[self.status].set_text(0, format!("{id} {}", state.name()));
                log::info!(target: "workbench", "dock pane {id}: {}", state.name());
                self.log_dock_pins(ui);
            }
            Msg::DockLayoutChanged => {
                ui[self.status].set_text(0, "Layout changed");
            }
            Msg::ToolBandLayoutChanged => {
                ui[self.status].set_text(0, "Toolbar layout changed");
            }
            Msg::CustomizeToolBands => {
                ui.customize_tool_band(self.form, self.bands, Msg::ToolBandCustomized);
            }
            Msg::ToolBandCustomized(result) => {
                ui.apply_tool_band_customization(self.bands, result);
                ui[self.status].set_text(0, "Toolbars customized");
            }
            Msg::SelectObject(index) => {
                if let Some(index) = index {
                    self.select_component(ui, index);
                }
            }
            Msg::PropertyChanged(id, value) => self.apply_property(ui, id, &value),
            Msg::PropertySelected(id) => self.show_property(ui, id),
            Msg::PropertyActivated(prop::FONT) => self.open_font_dialog(ui),
            Msg::PropertyActivated(id @ (prop::BACK_COLOR | prop::FORE_COLOR)) => {
                self.color_target = Some(id);
                let color = if id == prop::BACK_COLOR {
                    self.components[self.selected].back_color
                } else {
                    self.components[self.selected].fore_color
                };
                ui.color_dialog(self.form, color, Msg::ColorPicked);
            }
            Msg::PropertyActivated(id) => {
                ui[self.status].set_text(0, format!("{}: would open a dialog", property_label(id)));
            }
            Msg::FontPicked(choice) => self.apply_font(ui, choice),
            Msg::ColorPicked(color) => self.apply_color(ui, color),
            Msg::Sort(categorized) => self.set_sort(ui, categorized),
            Msg::Design(event) => match event {
                DesignEvent::Select(ids) => self.select_from_surface(ui, &ids),
                DesignEvent::Move(changes) => self.apply_design_changes(ui, changes, true),
                DesignEvent::Resize(changes) => self.apply_design_changes(ui, changes, false),
                DesignEvent::Delete(_) => self.delete_selection(ui),
                DesignEvent::Create(create) => self.create_component(ui, create.rect),
                DesignEvent::Activate(_) => {}
                DesignEvent::TabOrder(id) => self.assign_tab_order(ui, id),
                DesignEvent::TabOrderDone => self.toggle_tab_order(ui, false),
                DesignEvent::Zoom(_) | DesignEvent::ContextMenu(..) => {}
                _ => {}
            },
            Msg::Menu(event) => self.apply_menu_event(ui, event),
            Msg::ToolboxPick(node) => {
                let key = node.and_then(|node| ui[self.toolbox].key(node).map(str::to_owned));
                let kind = match key.as_deref() {
                    Some("button") => Some(Kind::Button),
                    Some("label") => Some(Kind::Label),
                    Some("textbox") => Some(Kind::TextBox),
                    Some("checkbox") => Some(Kind::CheckBox),
                    Some("timer") => Some(Kind::Timer),
                    Some("mainmenu") => Some(Kind::MainMenu),
                    _ => None,
                };
                self.pending = kind;
                self.sync_design(ui);
                let what = match key.as_deref() {
                    Some("pointer") => "Pointer".to_owned(),
                    Some(key) => key.to_owned(),
                    None => "Pointer".to_owned(),
                };
                ui[self.status].set_text(
                    0,
                    if kind.is_some() {
                        format!("Click the form to place a {what}")
                    } else {
                        format!("Toolbox: {what}")
                    },
                );
            }
            Msg::Undo => self.undo(ui),
            Msg::Redo => self.redo(ui),
            Msg::DeleteSelection => {
                if ui[self.outer].active_panel_id() == Some("breakpoints") {
                    if self
                        .debugger
                        .remove_breakpoint(self.breakpoint_selected)
                        .is_some()
                    {
                        self.sync_debug(ui);
                        ui[self.status].set_text(0, "Breakpoint removed");
                    }
                } else {
                    self.delete_selection(ui);
                }
            }
            Msg::StartDebugging => {
                self.log_output(ui, "'BevelApp1.exe': Loaded 'BevelApp1.exe'.");
                let stopped = self.debugger.run();
                self.sync_debug(ui);
                if stopped {
                    let line = self.debugger.current_line().map_or(1, |line| line + 1);
                    self.log_output(
                        ui,
                        format!("'BevelApp1.exe': Breakpoint hit at Form1.cs line {line}."),
                    );
                    ui[self.status].set_text(0, format!("Break mode: Form1.cs line {line}"));
                } else {
                    self.log_output(ui, "Thread 'BevelApp1.exe' exited with code 0 (0x0).");
                    ui[self.status].set_text(0, "Program complete");
                }
            }
            Msg::ToggleBreakpoint => self.toggle_breakpoint_at_caret(ui),
            Msg::GutterClick(line) => self.toggle_breakpoint(ui, line),
            Msg::StepInto => {
                self.debugger.step_into();
                self.sync_debug(ui);
                let line = self.debugger.current_line().map_or(1, |line| line + 1);
                self.log_output(ui, format!("'BevelApp1.exe': Stepped to line {line}."));
                ui[self.status].set_text(0, format!("Step into: line {line}"));
            }
            Msg::StepOver => {
                self.debugger.step_over();
                self.sync_debug(ui);
                let line = self.debugger.current_line().map_or(1, |line| line + 1);
                self.log_output(ui, format!("'BevelApp1.exe': Stepped over to line {line}."));
                ui[self.status].set_text(0, format!("Step over: line {line}"));
            }
            Msg::StepOut => {
                self.debugger.step_out();
                self.sync_debug(ui);
                let line = self.debugger.current_line().map_or(1, |line| line + 1);
                self.log_output(ui, format!("'BevelApp1.exe': Stepped out to line {line}."));
                ui[self.status].set_text(0, format!("Step out: line {line}"));
            }
            Msg::StopDebugging => {
                self.debugger.reset();
                self.sync_debug(ui);
                self.log_output(ui, "'BevelApp1.exe': Debugging stopped.");
                ui[self.status].set_text(0, "Debugging stopped");
            }
            Msg::NextStatement => {
                if let Some(line) = self.debugger.current_line() {
                    self.jump_to_breakpoint(ui, line);
                } else {
                    ui[self.status].set_text(0, "No current statement");
                }
            }
            Msg::RestartDebugging => {
                self.debugger.reset();
                self.log_output(ui, "'BevelApp1.exe': Loaded 'BevelApp1.exe'.");
                self.debugger.run();
                self.sync_debug(ui);
                if let Some(line) = self.debugger.current_line() {
                    ui[self.status].set_text(0, format!("Restarted: Form1.cs line {}", line + 1));
                }
            }
            Msg::BreakAll => {
                self.debugger.break_all();
                self.sync_debug(ui);
                let line = self.debugger.current_line().map_or(1, |line| line + 1);
                self.log_output(ui, format!("'BevelApp1.exe': Break all at line {line}."));
                ui[self.status].set_text(0, "Break all");
            }
            Msg::BreakpointEnabled(index, enabled) => {
                self.debugger.set_enabled(index, enabled);
                self.sync_debug(ui);
            }
            Msg::BreakpointSelected(index) => self.breakpoint_selected = index,
            Msg::BreakpointActivated(index) => {
                let Some(bp) = self.debugger.breakpoints.get(index) else {
                    return;
                };
                let line = bp.line;
                self.breakpoint_selected = index;
                self.jump_to_breakpoint(ui, line);
            }
            Msg::WatchEdited(row, col, text) => {
                if col == 0 {
                    self.debugger.set_watch(row, text);
                    self.sync_debug(ui);
                } else if col == 1 {
                    let expression = self.debugger.watches.get(row).cloned().unwrap_or_default();
                    if expression.trim().is_empty() {
                        return;
                    }
                    match self.debugger.modify(&expression, &text) {
                        Ok((path, display)) => {
                            ui[self.status].set_text(0, format!("{path} = {display}"));
                            self.sync_debug(ui);
                        }
                        Err(error) => ui[self.status].set_text(0, error),
                    }
                }
            }
            Msg::ShowQuickWatch => self.open_quick_watch(ui),
            Msg::QuickWatch(action) => self.quick_action(action, ui),
            Msg::ShowDisassembly => {
                ui.show_panel(self.cpu.doc);
                ui.activate_panel(self.cpu.doc);
                ui[self.status].set_text(0, "Disassembly");
            }
            Msg::ShowRegisters => {
                ui.show_panel(self.cpu.registers_panel);
                ui.activate_panel(self.cpu.registers_panel);
                ui[self.status].set_text(0, "Registers");
            }
            Msg::ShowMemory => {
                ui.show_panel(self.cpu.memory_panel);
                ui.activate_panel(self.cpu.memory_panel);
                ui[self.status].set_text(0, "Memory 1");
            }
            Msg::DisasmAddress(step) => self.cpu.disasm_address(ui, step),
            Msg::MemoryAddress(row) => self.cpu.memory_address(ui, row, &self.debugger),
            Msg::CpuCommand(command) => {
                let (changed, status) =
                    disasm::apply(ui, &mut self.cpu, &mut self.debugger, self.form, command);
                if let Some(status) = status {
                    ui[self.status].set_text(0, status);
                }
                if changed {
                    self.sync_debug(ui);
                }
            }
            Msg::CpuGotoResult(result) => self.cpu.goto_result(ui, result, &self.debugger),
            Msg::EditorContextMenu(point) => {
                let origin = ui
                    .widget_rect(self.standard)
                    .map(|rect| rect.origin())
                    .unwrap_or(Point::new(0, 0));
                if let Some(pane) = self.cpu.pane_at(ui, point, origin)
                    && let Some(menu) = disasm::CpuWindows::menu(pane)
                {
                    ui.popup_menu(self.form, menu, point);
                    return;
                }
                let menu = Menu::new()
                    .item(
                        MenuItem::new("&QuickWatch...")
                            .default(true)
                            .on_click(Msg::ShowQuickWatch),
                    )
                    .item(MenuItem::new("&Add Watch").on_click(Msg::Status("Add Watch")));
                ui.popup_menu(self.form, menu, point);
            }
            Msg::StartClick(point) => self.handle_start(ui, point),
            Msg::StartResize => self.redraw_start(ui),
            Msg::Project(node) => {
                let key = node.and_then(|node| ui[self.solution].key(node).map(str::to_owned));
                if let Some(key) = key {
                    self.solution_model.selected = Some(key.clone());
                    self.open_solution_entry(ui, &key, true);
                }
                self.help.set_window(ui, "solution");
            }
            Msg::ProjectMenu(command, key) => self.solution_menu_command(ui, command, &key),
            Msg::ShowAllFiles => {
                self.solution_model.show_all = !self.solution_model.show_all;
                self.solution_model.refresh(&mut ui[self.solution]);
                let text = if self.solution_model.show_all {
                    "Show All Files: hidden files are listed"
                } else {
                    "Show All Files: hidden files are hidden"
                };
                ui[self.status].set_text(0, text);
            }
            Msg::ProjectRenamed(node, text) => {
                let Some(key) = ui[self.solution].key(node).map(str::to_owned) else {
                    return;
                };
                self.rename_solution_entry(ui, &key, &text);
            }
            Msg::Reference(action) => {
                if let Some(dialog) = &mut self.reference_dialog {
                    match action {
                        ReferenceAction::Select => dialog.select_highlighted(ui),
                        ReferenceAction::Remove => dialog.remove_selected(ui),
                        ReferenceAction::Browse => self.reference_browse = true,
                        ReferenceAction::Tab(_)
                        | ReferenceAction::Highlight
                        | ReferenceAction::Help => {}
                    }
                }
                if self.reference_browse {
                    self.reference_browse = false;
                    self.show_reference_browse(ui);
                }
            }
            Msg::ReferenceResult(result) => {
                let Some(dialog) = self.reference_dialog.take() else {
                    return;
                };
                ui.close(dialog.form());
                if result == bevel::ModalResult::Ok {
                    let chosen = dialog.chosen().to_vec();
                    self.solution_model.add_references(&chosen);
                    self.solution_model.selected = Some("references".to_owned());
                    self.solution_model.refresh(&mut ui[self.solution]);
                    let names: Vec<&str> = chosen.iter().map(|r| r.name.as_str()).collect();
                    ui[self.status].set_text(
                        0,
                        if names.is_empty() {
                            "Add Reference: nothing selected".to_owned()
                        } else {
                            format!("Added reference to {}", names.join(", "))
                        },
                    );
                }
            }
            Msg::ContextMenu(point) => {
                // Each explorer takes clicks on its own nodes; anything else gets the editor's
                // debugging menu.
                let macros_open = !ui[self.outer].is_panel_closed("macros").unwrap_or(true);
                if macros_open && self.macro_explorer.context_menu(ui, self.form, point) {
                    return;
                }
                if !self.solution_context_menu(ui, point) {
                    self.update_inner(Msg::EditorContextMenu(point), ui);
                }
            }
            Msg::Class(node) => {
                self.class_changed(ui, node);
                self.help.set_window(ui, "class");
            }
            Msg::ClassActivated => self.open_class_node(ui),
            Msg::ClassSort(sort) => {
                self.class_sort = sort;
                self.refresh_class_view(ui);
                ui[self.status].set_text(0, format!("Class View: {}", sort.name()));
            }
            Msg::ClassNewFolder => {
                let name = format!("New Folder {}", self.class_folders.len() + 1);
                self.class_folders.push(name.clone());
                self.refresh_class_view(ui);
                ui[self.status].set_text(0, format!("Class View: {name}"));
            }
            Msg::OutlineRefresh => {
                self.outline_timer = None;
                self.outline = outline::scan(outline::Language::CSharp, ui[self.code].text());
                if let Some(selection) = self.class_selection.clone()
                    && self
                        .outline
                        .member(&selection.owner, &selection.name)
                        .is_none()
                {
                    self.class_selection = None;
                }
                self.refresh_class_view(ui);
                self.refresh_inspector(ui);
                log::info!(target: "workbench", "Class View re-scanned Form1.cs");
            }
            Msg::ShowObjectBrowser => self.show_object_browser(ui),
            Msg::ShowCommandWindow => self.show_command_window(ui),
            Msg::ShowMacroExplorer => self.show_macro_explorer(ui),
            Msg::Command(event) => self.handle_command(event, ui),
            Msg::Server(event) => self.handle_server(event, ui),
            Msg::Macro(event) => self.handle_macro(event, ui),
            Msg::BrowserScope(scope) => {
                self.browser_scope = scope.unwrap_or(0);
                if let Some(browser) = &self.object_browser {
                    ui[browser.browse].set_selected(Some(self.browser_scope.min(1)));
                }
                self.populate_browser_tree(ui);
                if let Some(browser) = &self.object_browser {
                    ui[browser.members].set_items(Vec::<ListItem>::new());
                    self.show_browser_description(ui, "", "Choose a type in the tree above.");
                }
            }
            Msg::BrowserTree(node) => {
                if let (Some(node), Some(browser)) = (node, &self.object_browser) {
                    ui[browser.tree].set_selected(Some(node));
                }
                self.browser_selected(ui);
            }
            Msg::BrowserMember(row) => self.browser_member_selected(ui, row),
            Msg::ShowFindSymbol => self.show_find_symbol(ui),
            Msg::FindSymbolResult(result) => {
                if result == bevel::ModalResult::Ok {
                    self.run_find_symbol(ui);
                } else {
                    self.find_symbol_dialog = None;
                }
            }
            Msg::SymbolActivated(index) => self.symbol_activated(ui, index),
            Msg::TaskActivated(row) => {
                ui[self.task_list].set_selected(Some(row));
                if let Some(task) = self
                    .task_rows
                    .get(row)
                    .and_then(|&index| self.tasks.get(index))
                    .cloned()
                {
                    self.jump_to(ui, &task.file, task.line, task.column);
                }
            }
            Msg::TaskFilter(index) => {
                self.task_filter_index = index;
                self.refresh_task_list(ui);
            }
            Msg::FindActivated(row) => {
                if let Some(index) = self.find_rows.get(row).copied().flatten() {
                    self.activate_find(index, ui);
                }
            }
            Msg::BuildSolution => self.start_build(ui),
            Msg::BuildTick => {
                if let Some(line) = self.build_output.get(self.build_step).cloned() {
                    self.log_output(ui, line);
                    self.build_step += 1;
                    if self.build_step < self.build_output.len() {
                        return;
                    }
                }
                self.finish_build(ui);
                if let Some(timer) = self.build_timer.take() {
                    ui.kill_timer(timer);
                }
            }
            Msg::NextBuildError => self.cycle_build_error(ui, true),
            Msg::PreviousBuildError => self.cycle_build_error(ui, false),
            Msg::IntroduceErrors => self.introduce_errors(ui),
            Msg::CodeChanged => {
                ui.set_dirty(self.code_doc, true);
                self.update_position(ui);
                self.schedule_outline(ui);
            }
            Msg::CodeScrolled => {}
            Msg::CodeCaret(_) => {
                self.update_position(ui);
                self.update_help_word(ui);
            }
            Msg::Help(message) => self.help.handle(message, ui),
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

/// The theme named by `BEVEL_WORKBENCH_THEME` or `--theme=<name>`.
fn initial_theme() -> ThemeChoice {
    if let Ok(name) = std::env::var("BEVEL_WORKBENCH_THEME")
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
    bevel::run::<Workbench>()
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
    if let Err(error) = bevel::run_in::<Workbench>(element) {
        web_sys::console::error_1(&format!("{error}").into());
    }
}

#[cfg(all(test, not(target_arch = "wasm32")))]
mod tests;

#[cfg(all(test, not(target_arch = "wasm32")))]
mod site;
