//! Bevel Studio: a 2002-era IDE shell built from bevel's existing widgets.
//!
//! The window recreates the *shape* of a classic C++ IDE — menu bar, toolbar, component
//! palette, Object Inspector, form designer, code editor, project tree and message pane —
//! without any product art or product names. It is deliberately a showcase and a gap finder:
//! the panes are real `DockHost`/`DockPanel`s. The example shows what bevel can express
//! today; see `README.md` for its limits.
//!
//! Classic is the default theme; View → Theme switches the whole app to XP or Vista and back,
//! using the same font strikes as the gallery. The form designer is a real
//! [`DesignSurface`]: the placed controls are live bevel widgets painted at design size, so
//! they look exactly as they will at run time. Clicking selects, dragging and the eight
//! handles move/resize with grid snapping, the keyboard nudges, and the palette places new
//! components. The Object Inspector edits the same model and the two stay in sync. The two
//! code pages are live [`Memo`] widgets with the sample source, a line-number gutter and simple
//! C++ coloring through [`Memo::highlighter`], in the fixed-width bevel Mono face.

mod build;
mod comp_editors;
#[path = "../../shared/cpu.rs"]
mod cpu;
mod cpu_view;
mod data_access;
mod debug;
mod env_options;
#[path = "../../shared/eval.rs"]
mod eval;
mod eval_dialog;
mod find_text;
mod glyphs;
mod new_items;
#[path = "../../shared/outline.rs"]
mod outline;
mod project;

#[path = "../../shared/check.rs"]
mod check;
mod project_options;
#[path = "../../shared/search.rs"]
mod search;

use bevel::{
    Align, Anchors, Application, Bevel, Button, CheckBox, Color, Column, ComboBox, ComboStyle,
    CompletionContext, CompletionItem, CompletionKind, CompletionStyle, CompletionTrigger,
    ComponentPalette, DesignEvent, DesignId, DesignItem, DesignKeyboard, DesignSurface, DockHost,
    DockPanel, DockPanelState, DockSide, DockSizes, Edit, Font, FontChoice, FormId, Grid,
    GridColumn, Handle, Key, Label, ListItem, ListView, ListViewStyle, Memo, Menu, MenuItem,
    MenuPreviewEvent, Modifiers, NodeId, PageControl, PaletteItem, PaletteLayout, PalettePage,
    PalettePropertiesEvent, Panel, Point, PropertyGrid, PropertyId, PropertyRow, Rect, ScrollBars,
    ScrollBox, Shortcut, Signature, SignatureContext, Size, Span, StatusBar, StatusPanel, TabSheet,
    Theme, TimerId, ToolBand, ToolBandCommand, ToolBandCustomizeResult, ToolBar, ToolButton,
    TreeNode, TreeView, Ui, Value,
};

use build::BuildProgress;
use check::{Diagnostic, Severity};
use env_options::{EditorOptionsAction, EditorOptionsState, EnvironmentOptionsDialog};
use eval_dialog::{EvalAction, EvalDialog, InspectorWindow};
use find_text::{FindTextAction, FindTextDialog, FindTextRequest, FindTextState, Where};
use new_items::{ItemKind, NewItemsAction, NewItemsDialog};
use project::{ProjectCommand, ProjectFile, ProjectModel, ProjectUnit, RemoveDialog};
use project_options::{ProjectOptionsAction, ProjectOptionsDialog, ProjectOptionsState};
use std::time::Duration;

use std::sync::{Arc, Mutex};

use bevel::{
    FileDialog, FileDialogAction, FileDialogOptions, FileDialogResult, FileFilter, FileSystem,
    FileView, FindAction, FindDialog, FindDialogOptions, FindDirection, FindRequest,
    MemoryFileSystem, MessageButtons, MessageIcon, find_next, replace_all,
};

use glyphs::icon;

#[path = "../../shared/app_icons.rs"]
mod app_icons;

const FONT: &[u8] = include_bytes!("../../../assets/fonts/wine-ms-sans-serif.bvf");

/// The window's outer size. The snapshot harness and the browser test viewport match it.
pub const WINDOW: (i32, i32) = (1040, 760);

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
    pub const HINT: PropertyId = PropertyId::new(15);
    /// The VCL `Action` link every control has.
    pub const ACTION: PropertyId = PropertyId::new(16);
    /// The selected `TImageList`'s rows.
    pub const IMAGE_COUNT: PropertyId = PropertyId::new(20);
    pub const IMAGE_HEIGHT: PropertyId = PropertyId::new(21);
    pub const IMAGE_WIDTH: PropertyId = PropertyId::new(22);
    pub const IMAGE_MASKED: PropertyId = PropertyId::new(23);
    pub const IMAGE_BKCOLOR: PropertyId = PropertyId::new(24);
    /// The selected `TActionList`'s `Images` link.
    pub const ACTION_IMAGES: PropertyId = PropertyId::new(25);
    /// The selected action's rows, in VCL order.
    pub const ACTION_CAPTION: PropertyId = PropertyId::new(60);
    pub const ACTION_CATEGORY: PropertyId = PropertyId::new(61);
    pub const ACTION_CHECKED: PropertyId = PropertyId::new(62);
    pub const ACTION_ENABLED: PropertyId = PropertyId::new(63);
    pub const ACTION_HINT: PropertyId = PropertyId::new(64);
    pub const ACTION_IMAGE_INDEX: PropertyId = PropertyId::new(65);
    pub const ACTION_SHORTCUT: PropertyId = PropertyId::new(66);
    pub const ACTION_VISIBLE: PropertyId = PropertyId::new(67);
    pub const ACTION_ON_EXECUTE: PropertyId = PropertyId::new(68);
    // The selected menu item's rows (C++Builder's Caption/Name/Checked/Enabled/ShortCut/
    // Visible).
    pub const MENU_CAPTION: PropertyId = PropertyId::new(40);
    pub const MENU_NAME: PropertyId = PropertyId::new(41);
    pub const MENU_CHECKED: PropertyId = PropertyId::new(42);
    pub const MENU_ENABLED: PropertyId = PropertyId::new(43);
    pub const MENU_SHORTCUT: PropertyId = PropertyId::new(44);
    pub const MENU_VISIBLE: PropertyId = PropertyId::new(45);
    // The Data Access/Data Controls rows and a persistent TField's rows.
    pub const DATA_DATABASE: PropertyId = PropertyId::new(80);
    pub const DATA_TABLE: PropertyId = PropertyId::new(81);
    pub const DATA_ACTIVE: PropertyId = PropertyId::new(82);
    pub const DATA_DATASET: PropertyId = PropertyId::new(83);
    pub const DATA_DATASOURCE: PropertyId = PropertyId::new(84);
    pub const DATA_FIELD: PropertyId = PropertyId::new(85);
    pub const FIELD_NAME: PropertyId = PropertyId::new(90);
    pub const FIELD_LABEL: PropertyId = PropertyId::new(91);
    pub const FIELD_WIDTH: PropertyId = PropertyId::new(92);
    pub const FIELD_ALIGN: PropertyId = PropertyId::new(93);
    pub const FIELD_READONLY: PropertyId = PropertyId::new(94);
    pub const FIELD_VISIBLE: PropertyId = PropertyId::new(95);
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

/// Edit menu item indices (separators count), for the Undo/Redo/Delete state.
mod edit {
    pub const MENU: usize = 1;
    pub const UNDO: usize = 0;
    pub const REDO: usize = 1;
    pub const DELETE: usize = 6;
}

/// The Debug band's button indices, for the debugger's Run/Pause/Step/Reset state.
mod runbar {
    pub const RUN: usize = 1;
    pub const PAUSE: usize = 2;
    pub const STEP: usize = 3;
    pub const STOP: usize = 4;
}

/// View menu item indices, for keeping check marks and themes in step.
mod view {
    pub const INSPECTOR: usize = 0;
    pub const PROJECT: usize = 1;
    pub const PALETTE: usize = 2;
    pub const MESSAGES: usize = 3;
    pub const TOOLBARS: usize = 5;
    pub const THEME: usize = 6;
}

/// The little modal Run → Add Watch dialog: its form and the edit that holds the expression.
struct WatchDialog {
    form: FormId,
    edit: Handle<Edit<Msg>>,
}

/// The Code Explorer's Rename dialog and the identifier it is renaming.
struct RenameDialog {
    form: FormId,
    edit: Handle<Edit<Msg>>,
    old: String,
}

/// How long after the last keystroke the outline rescans, like the 2002 explorers' idle
/// refresh.
const OUTLINE_DELAY: Duration = Duration::from_millis(250);

/// The component model before a change, for the demo's app-side undo stack.
#[derive(Debug, Clone)]
struct Snapshot {
    components: Vec<Component>,
    selected: u32,
    header: String,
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
            ThemeChoice::Xp => Theme::try_xp().expect("the embedded XP theme loads"),
            ThemeChoice::Vista => Theme::try_vista().expect("the embedded Vista theme loads"),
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
    /// A non-visual component drawn as a glyph on the form (CB5), not a widget.
    Timer,
    /// The form's main menu; double-clicking its glyph opens the Menu Designer.
    MainMenu,
    /// A non-visual `TImageList`; double-clicking its glyph opens its editor.
    ImageList,
    /// A non-visual `TActionList`; double-clicking its glyph opens its editor.
    ActionList,
    /// The fake database's `TTable`; double-clicking its glyph opens the Fields Editor.
    Table,
    Query,
    DataSource,
    DBGrid,
    DBNavigator,
    DBEdit,
    DBText,
}

/// One item of the designed `TMainMenu`, a tree the Menu Designer and Object Inspector edit.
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

/// `TMenuItem *Name;` lines for an item and its children.
fn menu_declarations(item: &MenuItemModel) -> Vec<String> {
    let mut lines = Vec::new();
    if !item.name.is_empty() {
        lines.push(format!("    TMenuItem *{};", item.name));
    }
    for child in &item.children {
        lines.extend(menu_declarations(child));
    }
    lines
}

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

/// C++Builder derives a member name from the caption (`&File` → `File1`).
fn menu_name(text: &str, number: usize) -> String {
    let mut base: String = text.chars().filter(|c| c.is_ascii_alphanumeric()).collect();
    if base.is_empty() || base.chars().next().is_some_and(|c| c.is_ascii_digit()) {
        base = "MenuItem".to_owned();
    }
    let mut chars = base.chars();
    if let Some(first) = chars.next() {
        base = first.to_uppercase().chain(chars).collect();
    }
    format!("{base}{number}")
}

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

/// The `ShortCut` property's choices (the common part of C++Builder's shortcut editor).
const SHORTCUTS: [&str; 9] = [
    "(none)", "Ctrl+N", "Ctrl+O", "Ctrl+S", "Ctrl+P", "Ctrl+X", "Ctrl+C", "Ctrl+V", "F2",
];

/// One component the inspector can edit.
#[derive(Debug, Clone)]
pub struct Component {
    /// A stable id shared with the `DesignSurface`; the form is 0.
    pub id: u32,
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
    /// The `TAction` linked to this control (its Name), as VCL's `Action` property.
    pub action: Option<String>,
    /// The control's hint; a linked action copies it on assignment.
    pub hint: String,
    /// `TDataSource.DataSet`: the table component's name.
    pub data_set: String,
    /// `DBGrid`/`DBNavigator`/`DBEdit`/`DBText`'s `DataSource` link.
    pub data_source: String,
    /// `DBEdit`/`DBText`'s `DataField`.
    pub data_field: String,
}

impl Component {
    fn new(kind: Kind, name: &str, caption: &str, x: i32, y: i32, w: i32, h: i32) -> Self {
        Self {
            id: 0,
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
            action: None,
            hint: String::new(),
            data_set: String::new(),
            data_source: String::new(),
            data_field: String::new(),
        }
    }

    fn with_id(mut self, id: u32) -> Self {
        self.id = id;
        self
    }

    /// The rectangle in the designed form's client coordinates (the `Left`, `Top`, `Width`
    /// and `Height` properties).
    fn rect(&self) -> Rect {
        Rect::new(self.left, self.top, self.width, self.height)
    }

    /// The size a new component of this kind starts with (VCL's default sizes).
    fn default_size(kind: Kind) -> Size {
        match kind {
            Kind::Form => Size::new(420, 220),
            Kind::Button => Size::new(75, 25),
            Kind::Edit => Size::new(121, 21),
            Kind::Label => Size::new(60, 14),
            Kind::CheckBox => Size::new(100, 17),
            Kind::Timer => Size::new(32, 32),
            Kind::MainMenu => Size::new(32, 32),
            Kind::ImageList => Size::new(32, 32),
            Kind::ActionList => Size::new(32, 32),
            Kind::Table | Kind::Query | Kind::DataSource => Size::new(32, 32),
            Kind::DBGrid => Size::new(200, 80),
            Kind::DBNavigator => Size::new(250, 25),
            Kind::DBEdit => Size::new(120, 21),
            Kind::DBText => Size::new(100, 14),
        }
    }

    /// The VCL class name, for the generated header declaration.
    fn type_name(kind: Kind) -> &'static str {
        match kind {
            Kind::Form => "Form",
            Kind::Button => "Button",
            Kind::Edit => "Edit",
            Kind::Label => "Label",
            Kind::CheckBox => "CheckBox",
            Kind::Timer => "Timer",
            Kind::MainMenu => "TMainMenu",
            Kind::ImageList => "TImageList",
            Kind::ActionList => "TActionList",
            Kind::Table => "TTable",
            Kind::Query => "TQuery",
            Kind::DataSource => "TDataSource",
            Kind::DBGrid => "TDBGrid",
            Kind::DBNavigator => "TDBNavigator",
            Kind::DBEdit => "TDBEdit",
            Kind::DBText => "TDBText",
        }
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
    /// File → New Data Module: a DataModule2 design surface in Unit2.
    NewDataModule,
    /// File → New Items opened the object repository.
    ShowNewItems,
    /// A user action in the New Items dialog.
    NewItems(NewItemsAction),
    /// The New Items dialog closed with OK or Cancel.
    NewItemsResult(bevel::ModalResult),
    /// Project → Options opened the Project Options dialog.
    ShowProjectOptions,
    /// A user action in the Project Options dialog.
    ProjectOptions(ProjectOptionsAction),
    /// The Project Options dialog closed with OK or Cancel.
    ProjectOptionsResult(bevel::ModalResult),
    /// Tools → Environment Options opened the Editor page.
    ShowEditorOptions,
    /// A user action in the Environment Options dialog.
    EditorOptions(EditorOptionsAction),
    /// The Environment Options dialog closed with OK or Cancel.
    EditorOptionsResult(bevel::ModalResult),
    Save,
    ShowFind,
    ShowFindInFiles,
    ShowReplace,
    /// A user action in the tabbed Find Text dialog.
    FindText(FindTextAction),
    Replace(FindAction),
    ShowOpen,
    ShowSaveAs,
    FileDialog(FileDialogAction),
    FileResult(FileDialogResult),
    Run,
    Pause,
    Step,
    StepInto,
    Stop,
    /// View → Debug Windows → CPU (Ctrl+Alt+C).
    ShowCpu,
    /// A right-click in the CPU window at this client point.
    CpuContext(Point),
    /// A CPU pane's context-menu command.
    CpuCommand(cpu_view::Command),
    /// The CPU window's Go to Address dialog closed.
    CpuGotoResult(bevel::ModalResult),
    /// The CPU window's Change Register dialog closed.
    CpuChangeResult(bevel::ModalResult),
    /// The CPU tool window closed.
    CpuClosed,
    /// F5: add or remove a breakpoint on the active code pane's caret line.
    ToggleBreakpoint,
    /// A click in a code pane's gutter: 0 `.cpp`, 1 `.h`, and the zero-based line.
    GutterClick(u8, usize),
    /// Run → Add Watch (Ctrl+F5) opened the dialog.
    AddWatch,
    /// Run → Evaluate/Modify (Ctrl+F7) opened its modeless window.
    ShowEvaluate,
    /// A button or the close box in the Evaluate/Modify window.
    EvalAction(EvalAction),
    /// Run → Inspect (Alt+F5): inspect the selected text or the word at the caret.
    ShowInspect,
    /// A Debug Inspector window closed.
    InspectorClosed(String),
    /// A row in an inspector's Data/Methods/Properties grid was double-clicked:
    /// `(form, page, row)`.
    InspectRow(FormId, usize, usize),
    /// A watch value committed in the Add Watch dialog.
    WatchResult(bevel::ModalResult),
    /// The Breakpoint List's enabled check box changed.
    BreakpointEnabled(usize, bool),
    /// The Breakpoint List selected a row.
    BreakpointSelected(usize),
    /// The Breakpoint List row was double-clicked.
    BreakpointActivated(usize),
    ToggleToolbar,
    /// A user dragged, floated, hid or re-buttoned a toolbar band.
    ToolBandLayoutChanged,
    /// Toolbar context menu → Customize...
    CustomizeToolBands,
    /// The Customize dialog closed with edits.
    ToolBandCustomized(ToolBandCustomizeResult),
    TogglePalette,
    ToggleInspector,
    ToggleProject,
    ToggleMessages,
    /// Project → Make / Build Project (Ctrl+F9): run the simulated compiler.
    Make,
    /// One step of the compile progress box, from an app timer.
    BuildTick,
    /// The compile progress box closed (OK after errors, or its close box).
    BuildProgressResult(bevel::ModalResult),
    /// A Messages row was double-clicked.
    MessageActivated(usize),
    /// View → Next Error (Alt+F8).
    NextBuildError,
    /// View → Previous Error (Alt+F7).
    PreviousBuildError,
    /// Tools/Help → Introduce Errors (demo).
    IntroduceErrors,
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
    /// The font dialog picked a face.
    FontPicked(FontChoice),
    /// The color dialog picked a color for the row stored in `color_target`.
    ColorPicked(Color),
    /// An event row activated (double-clicked, or Ctrl+Enter).
    EventActivated(PropertyId),
    /// A user action on the design surface.
    Design(DesignEvent),
    /// Open the component editor for this component id (double-click or context verb).
    EditComponent(u32),
    /// A user action in the ImageList editor.
    ImageList(comp_editors::ImageListAction),
    /// The ImageList editor closed with OK, Cancel or its close box.
    ImageListResult(bevel::ModalResult),
    /// A user action in the ActionList editor.
    ActionList(comp_editors::ActionListAction),
    /// The Standard Action Classes dialog closed with OK or Cancel.
    StandardActionResult(bevel::ModalResult),
    /// One of the DBNavigator's ten buttons (0 First … 9 Refresh).
    DataNav(u8),
    /// The design-time or running DBGrid selected a row.
    DataGridSelect(usize),
    /// A cell edited in the design-time or running DBGrid.
    DataCellEdited(usize, usize, String),
    /// The running form's DBEdit changed: post the current field's value.
    DataDbEditChanged(String),
    /// The Fields Editor's floating window: right-click.
    FieldContext(Point),
    /// Add fields.../New field.../Add all fields/Select All/Delete.
    FieldAction(u8),
    /// The Fields Editor's navigator (0 First … 3 Last).
    FieldNav(u8),
    /// The Fields Editor's field list selection.
    FieldSelected(Option<usize>),
    /// The Add Fields dialog closed with OK or Cancel.
    AddFieldsResult(bevel::ModalResult),
    /// The running data form closed.
    RuntimeClosed,
    /// A user edit in the Menu Designer window.
    Menu(MenuPreviewEvent),
    /// Right-click in the Menu Designer window.
    MenuDesignerContext(Point),
    /// Insert, Delete or Create Submenu from the Menu Designer's context menu.
    MenuDesignerCommand(u8),
    /// A project tree selection.
    Project(Option<NodeId>),
    /// A Project Manager context-menu command on the node with this key.
    ProjectMenu(ProjectCommand, String),
    /// A committed in-place label edit in the Project Manager.
    ProjectRenamed(NodeId, String),
    /// The Remove From Project dialog closed.
    RemoveResult(bevel::ModalResult),
    /// A Code Explorer selection.
    CodeExplorer(Option<NodeId>),
    /// A Code Explorer node was opened with Enter or a double-click.
    CodeExplorerActivated,
    /// The idle debounce elapsed: re-read both code pages into the outline tree.
    OutlineRefresh,
    /// Code Explorer → New Method.
    NewMethod,
    /// Code Explorer → Rename opened its small modal dialog.
    ShowRename,
    /// The Rename dialog closed with OK or Cancel.
    RenameResult(bevel::ModalResult),
    /// A right-click at this client point (the Code Explorer shows its menu there).
    ContextMenu(Point),
    /// A code pane scrolled from a key, the wheel or its scroll bars.
    EditorScrolled,
    /// A user action moved a code pane's caret: which pane (0 `.cpp`, 1 `.h`) and where.
    EditorCaret(u8, usize),
    /// The user typed in a code pane: which pane (0 `.cpp`, 1 `.h`).
    CodeChanged(u8),
    /// A component palette button chose `(page, component)`.
    PalettePick(usize, usize),
    /// The component palette's pointer cleared the pick.
    PaletteCleared,
    /// The palette's context menu asked for its Properties dialog.
    ShowPaletteProperties,
    /// The Palette Properties dialog changed the arrangement.
    PaletteProperties(PalettePropertiesEvent),
    /// The palette hid itself from its context menu.
    PaletteHidden,
    /// A user changed the palette's pages, rows or hints.
    PaletteLayoutChanged(PaletteLayout),
    /// Edit → Undo.
    Undo,
    /// Edit → Redo.
    Redo,
    /// Edit → Delete, with no message from a focused grid.
    DeleteSelection,
}

/// A jump target for a build's Messages row; other rows (find, save log lines) have none.
#[derive(Debug, Clone)]
pub struct MessageTarget {
    pub line: usize,
    pub column: usize,
}

/// One file the Find in Files page can search, in the project's order.
pub struct SearchDoc {
    pub name: String,
    /// The dock panel's id, for "search all open files".
    pub id: String,
    pub memo: Handle<Memo<Msg>>,
    pub doc: Handle<DockPanel>,
}

/// The jump target for one `[Grep]` Messages row.
#[derive(Debug, Clone)]
pub struct GrepTarget {
    /// An index into `Ide::search_docs`.
    pub doc: usize,
    pub start: usize,
    pub length: usize,
    pub line: usize,
    pub column: usize,
}

pub struct Ide {
    form: FormId,
    theme: ThemeChoice,
    bands: Handle<ToolBand<Msg>>,
    standard_bar: Handle<ToolBar<Msg>>,
    #[allow(dead_code)]
    view_bar: Handle<ToolBar<Msg>>,
    debug_bar: Handle<ToolBar<Msg>>,
    #[allow(dead_code)]
    custom_bar: Handle<ToolBar<Msg>>,
    palette: Handle<ComponentPalette<Msg>>,
    /// The palette's pages as built, for View → Reset Layout and Cancel.
    palette_default: PaletteLayout,
    /// The palette arrangement when its Properties dialog opened (useful for Cancel).
    palette_before: Option<PaletteLayout>,
    dock: Handle<DockHost<Msg>>,
    inspector_panel: Handle<DockPanel>,
    project_panel: Handle<DockPanel>,
    messages_panel: Handle<DockPanel>,
    cpp_doc: Handle<DockPanel>,
    header_doc: Handle<DockPanel>,
    project: Handle<TreeView<Msg>>,
    code_explorer_panel: Handle<DockPanel>,
    code_explorer: Handle<TreeView<Msg>>,
    header_outline: outline::Outline,
    cpp_outline: outline::Outline,
    outline_timer: Option<TimerId>,
    rename_dialog: Option<RenameDialog>,
    messages: Handle<ListView<Msg>>,
    status: Handle<StatusBar<Msg>>,
    inspector_box: Handle<ComboBox<Msg>>,
    inspector_pages: Handle<PageControl<Msg>>,
    properties: Handle<PropertyGrid<Msg>>,
    events: Handle<PropertyGrid<Msg>>,
    /// The row whose color dialog is open.
    color_target: Option<PropertyId>,
    surface: Handle<DesignSurface<Msg>>,
    /// The fake dataset, its Fields Editor and the running form.
    data: data_access::DataModel,
    /// The shared 16×16 glyph list, for the navigators and data-module glyphs.
    images: bevel::ImageList,
    /// The DataModule2 document tab, once File → New Data Module has created it.
    data_module: Option<Handle<DockPanel>>,
    /// The designed form's main menu tree, and the Menu Designer's open/selected paths.
    menu_items: Vec<MenuItemModel>,
    menu_selection: Option<Vec<usize>>,
    menu_open: Vec<usize>,
    menu_item_count: usize,
    menu_glyph: Option<bevel::Image>,
    /// The separate "Form1->MainMenu1" Menu Designer tool window and its preview, created
    /// the first time the menu component is opened.
    menu_designer: Option<Handle<DockPanel>>,
    menu_preview: Option<Handle<bevel::MenuBarPreview>>,
    /// The selected components' ids, in selection order (the last is the primary).
    selection: Vec<u32>,
    /// The component the palette has armed for the next drop.
    pending: Option<Kind>,
    /// App-side undo and redo: a snapshot of the component model before each change.
    undo: Vec<Snapshot>,
    redo: Vec<Snapshot>,
    next_id: u32,
    /// The non-visual component glyph.
    timer_glyph: Option<bevel::Image>,
    /// The non-visual ImageList and ActionList glyphs.
    image_list_glyph: Option<bevel::Image>,
    action_list_glyph: Option<bevel::Image>,
    /// The component editors' models and open dialogs.
    editors: comp_editors::ComponentEditors,
    code_cpp: Handle<Memo<Msg>>,
    code_h: Handle<Memo<Msg>>,
    /// The simulated run and its breakpoints, watches and event log.
    debugger: debug::Debugger,
    /// View → Debug Windows → CPU, while the tool window is open.
    cpu: Option<cpu_view::CpuWindow>,
    watch_panel: Handle<DockPanel>,
    locals_panel: Handle<DockPanel>,
    stack_panel: Handle<DockPanel>,
    breakpoints_panel: Handle<DockPanel>,
    events_panel: Handle<DockPanel>,
    watch_view: Handle<ListView<Msg>>,
    locals_view: Handle<ListView<Msg>>,
    stack_view: Handle<ListView<Msg>>,
    breakpoints_grid: Handle<Grid<Msg>>,
    events_view: Handle<ListView<Msg>>,
    /// The selected Breakpoint List row, for Delete and the check box.
    breakpoint_selected: usize,
    /// The Add Watch dialog, while it is open.
    watch_dialog: Option<WatchDialog>,
    /// The modeless Evaluate/Modify window and its expression history.
    eval_dialog: Option<EvalDialog>,
    eval_history: Vec<String>,
    /// The open Debug Inspector windows, one per inspected object.
    inspectors: Vec<InspectorWindow>,
    /// The names and values the editor's hover hint can offer, kept in step with the debugger.
    hover_values: Arc<Mutex<Vec<(String, String)>>>,
    /// What each gutter last drew, for the harness: its first display line and row count.
    components: Vec<Component>,
    selected: usize,
    output: Vec<[String; 4]>,
    /// A jump target for each build Messages row, in the same order as `output`.
    message_targets: Vec<Option<MessageTarget>>,
    /// A jump target for each `[Grep]` result row, in the same order as `output`.
    grep_targets: Vec<Option<GrepTarget>>,
    /// The source files Find in Files searches: Unit1.cpp, Unit1.h and every unit the New
    /// Items dialog has created.
    search_docs: Vec<SearchDoc>,
    /// The Find Text dialog's remembered text, options and history.
    find_state: FindTextState,
    /// The last build's diagnostics, their Messages rows and the compiler progress box.
    build_diagnostics: Vec<Diagnostic>,
    build_message_rows: Vec<usize>,
    build_progress: Option<BuildProgress>,
    build_timer: Option<TimerId>,
    /// The diagnostic the next/previous error commands are anchored on.
    current_error: Option<usize>,
    /// The editor line carrying the last jump's red build-error highlight.
    build_highlight: Option<usize>,
    /// The code editor's fixed-width face, when the app found it. Fonts are not part of the
    /// MIT crate; the gutter measures its numbers with the same face.
    mono_font: Option<Font>,
    /// The modeless Find Text dialog, the Replace dialog and the modal file dialog.
    find_text: Option<FindTextDialog>,
    replace: Option<FindDialog<Msg>>,
    file: Option<FileDialog<Msg>>,
    /// File → New Items, while it is open.
    new_items: Option<NewItemsDialog>,
    /// The committed project settings and the modal dialog editing a copy.
    project_state: ProjectOptionsState,
    project_options: Option<ProjectOptionsDialog>,
    /// The committed editor colors/face and the modal dialog editing a copy.
    editor_state: EditorOptionsState,
    editor_options: Option<EnvironmentOptionsDialog>,
    /// Documents created by the New Items dialog, for the harness and the project tree.
    created_docs: Vec<Handle<DockPanel>>,
    next_unit: u32,
    next_form: u32,
    /// The demo's virtual file system, shared by Open and Save As.
    files: MemoryFileSystem,
    /// The Project Manager's group, executable, units and loose files.
    project_model: ProjectModel,
    /// The Remove From Project dialog, while it is open.
    remove_dialog: Option<RemoveDialog>,
    /// What the next FileDialog result means.
    file_purpose: FilePurpose,
}

/// Why the shared Open/Save As dialog is showing.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum FilePurpose {
    Open,
    SaveAs,
    AddToProject,
    AddImage,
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

/// The component palette's pages and their stand-in buttons. Real palettes have dozens of
/// components per page and scroll arrows; these rows are representative, not exhaustive.
const PALETTE_PAGES: [(&str, &[(&str, usize)]); 7] = [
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
            ("ActionList", icon::ACTIONLIST),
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
            ("ImageList", icon::IMAGELIST),
        ],
    ),
    (
        "System",
        &[
            ("Pointer", icon::POINTER),
            ("Timer", icon::TIMER),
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
            ("DataSource", icon::DATA_SOURCE),
            ("Table", icon::DATA_TABLE),
            ("Query", icon::DATA_QUERY),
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
        "Data Controls",
        &[
            ("Pointer", icon::POINTER),
            ("DBGrid", icon::DBGRID),
            ("DBNavigator", icon::NAVIGATOR),
            ("DBEdit", icon::DBEDIT),
            ("DBText", icon::DBTEXT),
            ("DBComboBox", icon::COMBO),
            ("DBListBox", icon::LIST),
            ("DBCheckBox", icon::CHECK),
            ("DBMemo", icon::MEMO),
            ("DBImage", icon::IMAGE),
            ("DBLookupList", icon::TREE),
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

/// The palette's pages for [`ComponentPalette`]: the pointer is the widget's fixed first
/// button, so it is not one of a page's components.
fn palette_pages() -> Vec<PalettePage> {
    PALETTE_PAGES
        .iter()
        .map(|(caption, buttons)| {
            PalettePage::new(*caption).components(
                buttons
                    .iter()
                    .filter(|(name, _)| *name != "Pointer")
                    .map(|(name, image)| PaletteItem::new(*name).image(*image).hint(*name)),
            )
        })
        .collect()
}

/// The palette arrangement Bevel Studio starts with.
fn default_palette_layout() -> PaletteLayout {
    PaletteLayout::new(palette_pages())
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
                    item("&New Items...", Msg::ShowNewItems)
                        .with_shortcut(Shortcut::ctrl('n'))
                        .default(true),
                )
                .item(item("New &Unit", Msg::NewUnit))
                .item(item("New &Data Module", Msg::NewDataModule))
                .item(item("New &Form", Msg::Status("New Form")))
                .item(item("New &Application", Msg::Status("New Application")))
                .separator()
                .item(item("&Open...", Msg::ShowOpen).with_shortcut(Shortcut::ctrl('o')))
                .item(item("&Reopen", Msg::Status("Reopen")))
                .separator()
                .item(item("&Save", Msg::Save).with_shortcut(Shortcut::ctrl('s')))
                .item(item("Save &As...", Msg::ShowSaveAs))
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
                .item(item("Cu&t", Msg::Status("Cut")).with_shortcut(Shortcut::ctrl('x')))
                .item(item("&Copy", Msg::Status("Copy")).with_shortcut(Shortcut::ctrl('c')))
                .item(item("&Paste", Msg::Status("Paste")).with_shortcut(Shortcut::ctrl('v')))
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
                .item(item("Align to &Grid", Msg::Status("Align to Grid")))
                .item(item("Bring to &Front", Msg::Status("Bring to Front")))
                .item(item("Send to &Back", Msg::Status("Send to Back"))),
        )
        .submenu(
            "&Search",
            Menu::new()
                .item(item("&Find...", Msg::ShowFind).with_shortcut(Shortcut::ctrl('f')))
                // CB5's Ctrl+Shift+F is already the demo's Float Active Pane shortcut;
                // the command stays on the menu without a conflicting binding.
                .item(item("Find in &Files...", Msg::ShowFindInFiles))
                .item(item("&Replace...", Msg::ShowReplace).with_shortcut(Shortcut::ctrl('r')))
                .item(
                    item("Search A&gain", Msg::Status("Search Again"))
                        .with_shortcut(Shortcut::key(Key::F(3))),
                )
                .separator()
                .item(
                    item("&Go to Line...", Msg::Status("Go to Line"))
                        .with_shortcut(Shortcut::ctrl('g')),
                ),
        )
        .submenu(
            "&View",
            Menu::new()
                .item(
                    MenuItem::new("&Object Inspector")
                        .with_shortcut(Shortcut::key(Key::F(11)))
                        .checked(true)
                        .on_click(Msg::ToggleInspector),
                )
                .item(
                    MenuItem::new("&Project Manager")
                        .with_shortcut(Shortcut::new(Key::F(11), Modifiers::CTRL))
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
                .submenu(
                    "&Debug Windows",
                    Menu::new()
                        .item(item("&CPU", Msg::ShowCpu).with_shortcut(Shortcut::new(
                            Key::Char('c'),
                            Modifiers {
                                ctrl: true,
                                alt: true,
                                ..Modifiers::NONE
                            },
                        )))
                        .item(disabled("&Watch List"))
                        .item(disabled("&Local Variables"))
                        .item(disabled("&Call Stack"))
                        .item(disabled("&Breakpoints"))
                        .item(disabled("&Event Log")),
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
                        .item(item("&Customize...", Msg::CustomizeToolBands)),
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
                    item("&Float Active Pane", Msg::FloatActive).with_shortcut(Shortcut::new(
                        Key::Char('f'),
                        Modifiers {
                            ctrl: true,
                            shift: true,
                            ..Modifiers::NONE
                        },
                    )),
                )
                .item(
                    item("&Dock Active Pane", Msg::DockActive).with_shortcut(Shortcut::new(
                        Key::Char('d'),
                        Modifiers {
                            ctrl: true,
                            shift: true,
                            ..Modifiers::NONE
                        },
                    )),
                )
                .item(item("&Next Tab", Msg::Status("Next Tab")))
                .item(item("&Previous Tab", Msg::Status("Previous Tab")))
                .separator()
                .item(
                    item("&Next Error", Msg::NextBuildError)
                        .with_shortcut(Shortcut::new(Key::F(8), Modifiers::ALT)),
                )
                .item(
                    item("&Previous Error", Msg::PreviousBuildError)
                        .with_shortcut(Shortcut::new(Key::F(7), Modifiers::ALT)),
                ),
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
                    item("&Make Unit1.cpp", Msg::Make)
                        .with_shortcut(Shortcut::new(Key::F(9), Modifiers::CTRL)),
                )
                .item(
                    item("&Build Project", Msg::Make)
                        .with_shortcut(Shortcut::new(Key::F(9), Modifiers::SHIFT)),
                )
                .item(item("&Syntax Check", Msg::Status("Syntax Check")))
                .item(item("&Information", Msg::Status("Project Information")))
                .separator()
                .item(item("&Options...", Msg::ShowProjectOptions)),
        )
        .submenu(
            "&Run",
            Menu::new()
                .item(item("&Run", Msg::Run).with_shortcut(Shortcut::key(Key::F(9))))
                .item(
                    item("&Pause", Msg::Pause)
                        .with_shortcut(Shortcut::new(Key::F(9), Modifiers::CTRL)),
                )
                .separator()
                .item(item("&Step Over", Msg::Step).with_shortcut(Shortcut::key(Key::F(8))))
                .item(item("&Trace Into", Msg::StepInto).with_shortcut(Shortcut::key(Key::F(7))))
                .item(item("Run to &Cursor", Msg::Step).with_shortcut(Shortcut::key(Key::F(4))))
                .separator()
                .item(
                    item("&Toggle Breakpoint", Msg::ToggleBreakpoint)
                        .with_shortcut(Shortcut::key(Key::F(5))),
                )
                .item(
                    item("&Add Watch...", Msg::AddWatch)
                        .with_shortcut(Shortcut::new(Key::F(5), Modifiers::CTRL)),
                )
                .separator()
                .item(
                    item("&Evaluate/Modify...", Msg::ShowEvaluate)
                        .with_shortcut(Shortcut::new(Key::F(7), Modifiers::CTRL)),
                )
                .item(
                    item("&Inspect...", Msg::ShowInspect)
                        .with_shortcut(Shortcut::new(Key::F(5), Modifiers::ALT)),
                )
                .separator()
                .item(item("&Parameters...", Msg::Status("Run Parameters")))
                .item(
                    item("Program &Reset", Msg::Stop)
                        .with_shortcut(Shortcut::new(Key::F(2), Modifiers::CTRL)),
                ),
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
                .item(item("&Environment Options...", Msg::ShowEditorOptions))
                .item(item("&Editor Options...", Msg::ShowEditorOptions))
                .item(item(
                    "&Debugger Options...",
                    Msg::Status("Debugger Options"),
                ))
                .item(item("&Repository...", Msg::Status("Repository")))
                .separator()
                .item(item("Introduce Errors (demo)", Msg::IntroduceErrors))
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
                        .with_shortcut(Shortcut::key(Key::F(1))),
                )
                .item(item("&Keyboard Map", Msg::Status("Keyboard Map")))
                .separator()
                .item(item("&About Bevel Studio", Msg::About)),
        )
}

/// The `.cpp` page of the editor.
const CPP_SOURCE: &[&str] = &[
    "// Unit1.cpp",
    "#include \"Unit1.h\"",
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
    "",
    "__published:",
    "    TMainMenu* MainMenu1;",
    "    Button*   Button1;",
    "    Edit*     Edit1;",
    "    Label*    Label1;",
    "    CheckBox* CheckBox1;",
    "",
    "private:",
    "    void Button1Click();",
    "    void FormCreate();",
    "    void Edit1Change();",
    "    void CheckBox1Click();",
    "    void Label1Click();",
    "    void FormResize();",
    "};",
    "",
    "#endif",
];

/// C++ keyword list for the editor's simple coloring. Not a parser: it covers the sample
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

/// C++Builder 5's default editor colors, as used by the demo: keywords navy and bold,
/// comments green, strings navy. **Derived**, not measured from a capture: CB5's editor
/// defaults are white paper, black text, navy reserved words, green comments and navy
/// strings, with comments italic. bevel has no italic strike, so comments are green only.
const CPP_KEYWORD: Color = Color::rgb(0x000080);
const CPP_COMMENT: Color = Color::rgb(0x008000);
const CPP_STRING: Color = Color::rgb(0x000080);

/// The code pane's highlighter: one logical line at a time, character offsets. It skips
/// identifiers, comments and strings in a single left-to-right pass, so a quote in a
/// comment is not a string and a keyword in a string is not a keyword. Block comments are
/// colored within one line only (the sample has none that span lines).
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

/// A member of the example's fake VCL-ish symbol table: the kind and the type the
/// VS-style detail column shows.
struct CppMember {
    name: &'static str,
    kind: CompletionKind,
    detail: &'static str,
}

const fn member(name: &'static str, kind: CompletionKind, detail: &'static str) -> CppMember {
    CppMember { name, kind, detail }
}

/// The members of `Button1`.
const BUTTON_MEMBERS: &[CppMember] = &[
    member("Caption", CompletionKind::Property, "String"),
    member("Enabled", CompletionKind::Property, "bool"),
    member("Visible", CompletionKind::Property, "bool"),
    member("Left", CompletionKind::Property, "int"),
    member("Top", CompletionKind::Property, "int"),
    member("Width", CompletionKind::Property, "int"),
    member("Height", CompletionKind::Property, "int"),
    member("Parent", CompletionKind::Property, "Widget*"),
    member("OnClick", CompletionKind::Property, "TNotifyEvent"),
    member("Click", CompletionKind::Method, "void"),
    member("SetFocus", CompletionKind::Method, "void"),
];

const EDIT_MEMBERS: &[CppMember] = &[
    member("Text", CompletionKind::Property, "String"),
    member("ReadOnly", CompletionKind::Property, "bool"),
    member("MaxLength", CompletionKind::Property, "int"),
    member("SelStart", CompletionKind::Property, "int"),
    member("SelLength", CompletionKind::Property, "int"),
    member("OnChange", CompletionKind::Property, "TNotifyEvent"),
    member("Clear", CompletionKind::Method, "void"),
    member("SelectAll", CompletionKind::Method, "void"),
    member("SetFocus", CompletionKind::Method, "void"),
];

const LABEL_MEMBERS: &[CppMember] = &[
    member("Caption", CompletionKind::Property, "String"),
    member("AutoSize", CompletionKind::Property, "bool"),
    member("Alignment", CompletionKind::Property, "TAlignment"),
    member("Font", CompletionKind::Property, "TFont*"),
];

const CHECK_BOX_MEMBERS: &[CppMember] = &[
    member("Caption", CompletionKind::Property, "String"),
    member("Checked", CompletionKind::Property, "bool"),
    member("State", CompletionKind::Property, "TCheckBoxState"),
    member("OnClick", CompletionKind::Property, "TNotifyEvent"),
    member("Toggle", CompletionKind::Method, "void"),
];

const TIMER_MEMBERS: &[CppMember] = &[
    member("Enabled", CompletionKind::Property, "bool"),
    member("Interval", CompletionKind::Property, "int"),
    member("OnTimer", CompletionKind::Property, "TNotifyEvent"),
];

/// The members of the example's `Form1` (and `this`).
const FORM_MEMBERS: &[CppMember] = &[
    member("Caption", CompletionKind::Property, "String"),
    member("ClientWidth", CompletionKind::Property, "int"),
    member("ClientHeight", CompletionKind::Property, "int"),
    member("ActiveControl", CompletionKind::Property, "Widget*"),
    member("OnCreate", CompletionKind::Property, "TNotifyEvent"),
    member("OnResize", CompletionKind::Property, "TNotifyEvent"),
    member("Repaint", CompletionKind::Method, "void"),
    member("Refresh", CompletionKind::Method, "void"),
    member("Close", CompletionKind::Method, "void"),
    member("SetFocus", CompletionKind::Method, "void"),
    member("Button1Click", CompletionKind::Method, "void"),
    member("FormCreate", CompletionKind::Method, "void"),
    member("Edit1Change", CompletionKind::Method, "void"),
    member("CheckBox1Click", CompletionKind::Method, "void"),
    member("Label1Click", CompletionKind::Method, "void"),
    member("FormResize", CompletionKind::Method, "void"),
];

/// The members of a known receiver, if the table has it.
fn cpp_members(receiver: &str) -> Option<&'static [CppMember]> {
    match receiver {
        "Button1" => Some(BUTTON_MEMBERS),
        "Edit1" => Some(EDIT_MEMBERS),
        "Label1" => Some(LABEL_MEMBERS),
        "CheckBox1" => Some(CHECK_BOX_MEMBERS),
        "Timer1" => Some(TIMER_MEMBERS),
        "Form1" | "this" => Some(FORM_MEMBERS),
        _ => None,
    }
}

/// The symbols a bare Ctrl+Space offers: the unit's components, its types and the language
/// keywords, as the 2002 editor's list mixes them.
fn cpp_globals() -> Vec<CompletionItem> {
    let mut items = Vec::new();
    for (name, detail) in [
        ("Form1", "Form1*"),
        ("Button1", "Button*"),
        ("Edit1", "Edit*"),
        ("Label1", "Label*"),
        ("CheckBox1", "CheckBox*"),
        ("Timer1", "Timer*"),
    ] {
        items.push(CompletionItem::new(name, CompletionKind::Field).detail(detail));
    }
    for name in [
        "Form", "Button", "Edit", "Label", "CheckBox", "Timer", "Point", "Rect", "String",
    ] {
        items.push(CompletionItem::new(name, CompletionKind::Type));
    }
    for name in ["Message", "Repaint", "SetBounds", "TextOut"] {
        items.push(CompletionItem::new(name, CompletionKind::Method).detail("void"));
    }
    for name in [
        "class", "void", "int", "bool", "if", "else", "for", "while", "return", "new", "delete",
        "public", "private", "true", "false",
    ] {
        items.push(CompletionItem::new(name, CompletionKind::Keyword));
    }
    items
}

/// Ctrl+J's templates. The `insert` text is the whole block; `caret` puts the caret at the
/// first empty body line.
fn cpp_templates() -> Vec<CompletionItem> {
    vec![
        CompletionItem::new("for", CompletionKind::Template)
            .detail("for loop")
            .insert("for (int i = 0; i < count; i++) {\n    \n}")
            .caret(38),
        CompletionItem::new("if", CompletionKind::Template)
            .detail("if block")
            .insert("if (condition) {\n    \n}")
            .caret(21),
        CompletionItem::new("try", CompletionKind::Template)
            .detail("try/catch")
            .insert("try {\n    \n}\ncatch (...) {\n    \n}")
            .caret(10),
    ]
}

/// The code pane's completion source: the members after `.`/`->`, the unit's globals for
/// Ctrl+Space, and the templates for Ctrl+J. An unknown receiver gets nothing, as the real
/// Code Insight does in a comment or on a non-object.
fn cpp_completion(context: &CompletionContext<'_>) -> Vec<CompletionItem> {
    if context.trigger == CompletionTrigger::Template {
        return cpp_templates();
    }
    match context.receiver {
        Some(receiver) => cpp_members(receiver)
            .map(|members| {
                members
                    .iter()
                    .map(|member| {
                        CompletionItem::new(member.name, member.kind).detail(member.detail)
                    })
                    .collect()
            })
            .unwrap_or_default(),
        None => cpp_globals(),
    }
}

/// The last segment of a qualified name: `Form1::SetBounds` and `Button1->SetBounds` both
/// become `SetBounds`.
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

/// The editor's hover tooltip: the value of the identifier under the pointer, while the
/// simulated run is stopped.
fn debug_hover(values: &Mutex<Vec<(String, String)>>, text: &str, index: usize) -> Option<String> {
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

fn last_segment(name: &str) -> &str {
    name.rsplit([':', '.', '>', '~']).next().unwrap_or(name)
}

/// The fake overload table for Code Parameters.
fn cpp_signatures(context: &SignatureContext<'_>) -> Vec<Signature> {
    match last_segment(context.name) {
        "Message" => vec![Signature::new("Message").parameter("const char* text")],
        "SetBounds" => vec![
            Signature::new("SetBounds")
                .parameter("int left")
                .parameter("int top")
                .parameter("int width")
                .parameter("int height"),
        ],
        "TextOut" => vec![
            Signature::new("TextOut")
                .parameter("int x")
                .parameter("int y")
                .parameter("const char* text"),
            Signature::new("TextOut")
                .parameter("const Point& point")
                .parameter("const char* text"),
        ],
        "Repaint" | "Refresh" => vec![Signature::new(last_segment(context.name))],
        _ => Vec::new(),
    }
}

impl Ide {
    /// Re-reads both code pages and rebuilds the Code Explorer. The tree shows the header's
    /// classes (grouped by access) and its includes, then the .cpp's out-of-line definitions
    /// and its includes. It runs at start-up, after the idle debounce, and after New/Rename.
    fn refresh_code_explorer(&mut self, ui: &mut Ui<Msg>) {
        self.header_outline = outline::scan(outline::Language::Cpp, ui[self.code_h].text());
        self.cpp_outline = outline::scan(outline::Language::Cpp, ui[self.code_cpp].text());
        let selected = ui[self.code_explorer]
            .selected()
            .and_then(|node| ui[self.code_explorer].key(node).map(str::to_owned));
        let tree = &mut ui[self.code_explorer];
        tree.clear();

        let header = tree.add_root(
            TreeNode::new("Unit1.h")
                .key("h")
                .image(glyphs::icon::HEADER),
        );
        let classes = tree.add_child(
            header,
            TreeNode::new("Classes")
                .key("h:classes")
                .image(glyphs::icon::FOLDER),
        );
        if let Some(classes) = classes {
            for ty in &self.header_outline.types {
                let Some(type_node) = tree.add_child(
                    classes,
                    TreeNode::new(&ty.name)
                        .key(format!("h:type:{}", ty.name))
                        .image(glyphs::member_image(outline::Kind::Class, ty.access)),
                ) else {
                    continue;
                };
                for access in [
                    outline::Access::Published,
                    outline::Access::Public,
                    outline::Access::Protected,
                    outline::Access::Private,
                ] {
                    let members: Vec<&outline::Member> = ty
                        .members
                        .iter()
                        .filter(|member| member.access == access)
                        .collect();
                    if members.is_empty() {
                        continue;
                    }
                    let Some(group) = tree.add_child(
                        type_node,
                        TreeNode::new(access.name())
                            .key(format!("h:access:{}:{}", ty.name, access.name()))
                            .image(glyphs::icon::FOLDER),
                    ) else {
                        continue;
                    };
                    for member in members {
                        tree.add_child(
                            group,
                            TreeNode::new(&member.name)
                                .key(format!("h:member:{}:{}", ty.name, member.name))
                                .image(glyphs::member_image(member.kind, member.access)),
                        );
                    }
                    tree.expand(group);
                }
                tree.expand(type_node);
            }
            tree.expand(classes);
        }
        let includes = tree.add_child(
            header,
            TreeNode::new("Includes")
                .key("h:includes")
                .image(glyphs::icon::FOLDER),
        );
        if let Some(includes) = includes {
            for (index, include) in self.header_outline.includes.iter().enumerate() {
                tree.add_child(
                    includes,
                    TreeNode::new(&include.text)
                        .key(format!("h:include:{index}"))
                        .image(glyphs::icon::HEADER),
                );
            }
            tree.expand(includes);
        }
        tree.expand(header);

        let cpp = tree.add_root(TreeNode::new("Unit1.cpp").key("c").image(glyphs::icon::CPP));
        let mut owners: Vec<&str> = Vec::new();
        for member in &self.cpp_outline.functions {
            if let Some(owner) = member.owner.as_deref()
                && !owners.contains(&owner)
            {
                owners.push(owner);
            }
        }
        for owner in owners {
            let access = self
                .header_outline
                .type_named(owner)
                .map_or(outline::Access::Public, |ty| ty.access);
            let Some(type_node) = tree.add_child(
                cpp,
                TreeNode::new(owner)
                    .key(format!("c:type:{owner}"))
                    .image(glyphs::member_image(outline::Kind::Class, access)),
            ) else {
                continue;
            };
            for member in self
                .cpp_outline
                .functions
                .iter()
                .filter(|member| member.owner.as_deref() == Some(owner))
            {
                let access = self
                    .header_outline
                    .member(owner, &member.name)
                    .map_or(outline::Access::Public, |member| member.access);
                tree.add_child(
                    type_node,
                    TreeNode::new(&member.name)
                        .key(format!("c:member:{owner}:{}", member.name))
                        .image(glyphs::member_image(member.kind, access)),
                );
            }
            tree.expand(type_node);
        }
        let free: Vec<&outline::Member> = self
            .cpp_outline
            .functions
            .iter()
            .filter(|member| member.owner.is_none())
            .collect();
        if !free.is_empty()
            && let Some(functions) = tree.add_child(
                cpp,
                TreeNode::new("Functions")
                    .key("c:functions")
                    .image(glyphs::icon::FOLDER),
            )
        {
            for member in free {
                tree.add_child(
                    functions,
                    TreeNode::new(&member.name)
                        .key(format!("c:func:{}", member.name))
                        .image(glyphs::member_image(member.kind, member.access)),
                );
            }
            tree.expand(functions);
        }
        let includes = tree.add_child(
            cpp,
            TreeNode::new("Includes")
                .key("c:includes")
                .image(glyphs::icon::FOLDER),
        );
        if let Some(includes) = includes {
            for (index, include) in self.cpp_outline.includes.iter().enumerate() {
                tree.add_child(
                    includes,
                    TreeNode::new(&include.text)
                        .key(format!("c:include:{index}"))
                        .image(glyphs::icon::CPP),
                );
            }
            tree.expand(includes);
        }
        tree.expand(cpp);

        // Re-select the node with the same key after the rebuild, so an idle refresh does
        // not move the user's place.
        if let Some(key) = selected
            && let Some(node) = tree.find(&key)
        {
            tree.set_selected(Some(node));
        }
    }

    /// Starts (or restarts) the idle debounce that lets a burst of typing settle before the
    /// outline rescans.
    fn schedule_outline(&mut self, ui: &mut Ui<Msg>) {
        if let Some(timer) = self.outline_timer.take() {
            ui.kill_timer(timer);
        }
        self.outline_timer = Some(ui.set_timer(OUTLINE_DELAY, Msg::OutlineRefresh));
    }

    /// The character index of the start of `line` (one-based) in `text`.
    fn line_start(text: &str, line: usize) -> usize {
        text.split('\n')
            .take(line.saturating_sub(1))
            .map(|source| source.chars().count() + 1)
            .sum()
    }

    /// Opens the node under the Code Explorer's selection.
    fn open_code_explorer_node(&mut self, ui: &mut Ui<Msg>) {
        let Some(key) = ui[self.code_explorer]
            .selected()
            .and_then(|node| ui[self.code_explorer].key(node).map(str::to_owned))
        else {
            return;
        };
        self.open_outline_key(ui, &key);
    }

    /// Navigates to a tree key: a member's declaration/definition line and name, a type's
    /// line, or an include's line.
    fn open_outline_key(&mut self, ui: &mut Ui<Msg>, key: &str) {
        let (header, rest) = if let Some(rest) = key.strip_prefix("h:") {
            (true, rest.to_owned())
        } else if let Some(rest) = key.strip_prefix("c:") {
            (false, rest.to_owned())
        } else {
            return;
        };
        let outline = if header {
            &self.header_outline
        } else {
            &self.cpp_outline
        };
        let target = if let Some(rest) = rest.strip_prefix("member:") {
            let Some((owner, name)) = rest.split_once(':') else {
                return;
            };
            if header {
                outline
                    .types
                    .iter()
                    .find(|ty| ty.name == owner)
                    .and_then(|ty| ty.members.iter().find(|member| member.name == name))
                    .map(|member| (member.line, member.column, member.name.chars().count()))
            } else {
                outline
                    .functions
                    .iter()
                    .find(|member| member.owner.as_deref() == Some(owner) && member.name == name)
                    .map(|member| (member.line, member.column, member.name.chars().count()))
            }
        } else if let Some(name) = rest.strip_prefix("type:") {
            outline
                .types
                .iter()
                .find(|ty| ty.name == name)
                .map(|ty| (ty.line, ty.column, ty.name.chars().count()))
                .or_else(|| {
                    outline.functions.iter().find_map(|member| {
                        (member.owner.as_deref() == Some(name))
                            .then(|| (member.line, member.column, name.chars().count()))
                    })
                })
        } else if let Some(index) = rest.strip_prefix("include:") {
            index
                .parse::<usize>()
                .ok()
                .and_then(|index| outline.includes.get(index))
                .map(|include| (include.line, 0, include.text.chars().count()))
        } else if let Some(name) = rest.strip_prefix("func:") {
            outline
                .functions
                .iter()
                .find(|member| member.name == name && member.owner.is_none())
                .map(|member| (member.line, member.column, member.name.chars().count()))
        } else {
            None
        };
        let Some((line, column, length)) = target else {
            return;
        };
        let (doc, memo) = if header {
            (self.header_doc, self.code_h)
        } else {
            (self.cpp_doc, self.code_cpp)
        };
        ui.activate_panel(doc);
        let text = ui[memo].text().to_owned();
        let offset = Self::line_start(&text, line) + column;
        ui[memo].set_caret(offset);
        ui[memo].set_selection(offset + length, offset);
        ui.focus(memo);
        self.update_editor_position(ui, header);
        ui[self.status].set_text(
            3,
            format!(
                "{} line {}",
                if header { "Unit1.h" } else { "Unit1.cpp" },
                line
            ),
        );
    }

    /// Selects the Code Explorer node for the caret's line in the active code page.
    fn sync_code_explorer_caret(&mut self, ui: &mut Ui<Msg>, header: bool) {
        let memo = if header { self.code_h } else { self.code_cpp };
        let text = ui[memo].text().to_owned();
        let line = text
            .chars()
            .take(ui[memo].caret())
            .filter(|c| *c == '\n')
            .count()
            + 1;
        let outline = if header {
            &self.header_outline
        } else {
            &self.cpp_outline
        };
        let mut key = None;
        if header {
            'outer: for ty in &outline.types {
                for member in &ty.members {
                    if member.line <= line && line <= member.end_line {
                        key = Some(format!("h:member:{}:{}", ty.name, member.name));
                        break 'outer;
                    }
                }
            }
            if key.is_none()
                && let Some(ty) = outline.type_at(line)
            {
                key = Some(format!("h:type:{}", ty.name));
            }
        } else {
            if let Some(member) = outline.member_at(line)
                && let Some(owner) = member.owner.as_deref()
            {
                key = Some(format!("c:member:{owner}:{}", member.name));
            }
            if key.is_none()
                && let Some(member) = outline
                    .functions
                    .iter()
                    .find(|member| member.line <= line && line <= member.end_line)
            {
                key = Some(format!("c:func:{}", member.name));
            }
        }
        if let Some(key) = key
            && let Some(node) = ui[self.code_explorer].find(&key)
            && ui[self.code_explorer].selected() != Some(node)
        {
            ui[self.code_explorer].set_selected(Some(node));
        }
    }

    /// Code Explorer → New Method: inserts a declaration in the header and an empty body in
    /// the .cpp, as C++Builder's class completion does.
    fn new_method(&mut self, ui: &mut Ui<Msg>) {
        let Some(ty) = self
            .header_outline
            .types
            .iter()
            .find(|ty| ty.kind == outline::Kind::Class)
        else {
            ui[self.status].set_text(3, "Open a class in Unit1.h first");
            return;
        };
        let owner = ty.name.clone();
        let mut name = "NewMethod".to_owned();
        let mut counter = 2;
        while self.header_outline.member(&owner, &name).is_some()
            || self
                .cpp_outline
                .functions
                .iter()
                .any(|member| member.name == name)
        {
            name = format!("NewMethod{counter}");
            counter += 1;
        }
        let mut lines: Vec<String> = ui[self.code_h].text().lines().map(str::to_owned).collect();
        let at = lines
            .iter()
            .rposition(|line| line.trim() == "};")
            .unwrap_or(lines.len());
        lines.insert(at, format!("    void {name}();"));
        ui[self.code_h].set_text(lines.join("\n"));
        let cpp = ui[self.code_cpp].text().trim_end().to_owned();
        ui[self.code_cpp].set_text(format!("{cpp}\r\n\r\nvoid {owner}::{name}() {{\r\n}}\r\n"));
        ui.set_dirty(self.header_doc, true);
        ui.set_dirty(self.cpp_doc, true);
        self.refresh_code_explorer(ui);
        if let Some(node) = ui[self.code_explorer].find(&format!("h:member:{owner}:{name}")) {
            ui[self.code_explorer].set_selected(Some(node));
        }
        ui[self.status].set_text(3, format!("Added {owner}::{name} to Unit1.h and Unit1.cpp"));
    }

    /// The identifier the Code Explorer would rename: a header declaration or a .cpp
    /// definition.
    fn selected_identifier(&self, ui: &Ui<Msg>) -> Option<(String, String)> {
        let key = ui[self.code_explorer]
            .selected()
            .and_then(|node| ui[self.code_explorer].key(node))?;
        let rest = key
            .strip_prefix("h:member:")
            .or_else(|| key.strip_prefix("c:member:"))?;
        let (owner, name) = rest.split_once(':')?;
        Some((owner.to_owned(), name.to_owned()))
    }

    /// Code Explorer → Rename: a small modal name editor.
    fn show_rename(&mut self, ui: &mut Ui<Msg>) {
        if self
            .rename_dialog
            .as_ref()
            .is_some_and(|dialog| ui.form_rect(dialog.form).is_some())
        {
            return;
        }
        let Some((owner, old)) = self.selected_identifier(ui) else {
            ui[self.status].set_text(3, "Select a member to rename");
            return;
        };
        let mut form = ui
            .form()
            .caption(format!("Rename {owner}::{old}"))
            .size(340, 124)
            .border(bevel::BorderStyle::Dialog)
            .modal(self.form)
            .centered()
            .on_result(Msg::RenameResult);
        form.add(Label::new("New &name:").bounds(12, 12, 80, 14));
        let edit = form.add(Edit::new(old.clone()).bounds(12, 30, 312, 21));
        form.add(
            Button::new("OK")
                .default(true)
                .modal_result(bevel::ModalResult::Ok)
                .bounds(160, 64, 75, 25),
        );
        form.add(
            Button::new("Cancel")
                .cancel(true)
                .modal_result(bevel::ModalResult::Cancel)
                .bounds(243, 64, 75, 25),
        );
        let form = form.id();
        ui.focus(edit);
        self.rename_dialog = Some(RenameDialog { form, edit, old });
    }

    /// Applies a committed Rename to both code pages.
    fn rename_selected(&mut self, ui: &mut Ui<Msg>, old: &str) {
        let Some(dialog) = self.rename_dialog.take() else {
            return;
        };
        let new = ui[dialog.edit].text().trim().to_owned();
        if new.is_empty()
            || !new
                .chars()
                .next()
                .is_some_and(|c| c.is_alphabetic() || c == '_')
            || !new.chars().all(|c| c.is_alphanumeric() || c == '_')
        {
            ui[self.status].set_text(3, "The new name is not an identifier");
            return;
        }
        if new == old {
            ui[self.status].set_text(3, "The name is unchanged");
            return;
        }
        let header = outline::rename_identifier(ui[self.code_h].text(), old, &new);
        let cpp = outline::rename_identifier(ui[self.code_cpp].text(), old, &new);
        ui[self.code_h].set_text(header);
        ui[self.code_cpp].set_text(cpp);
        ui.set_dirty(self.header_doc, true);
        ui.set_dirty(self.cpp_doc, true);
        self.refresh_code_explorer(ui);
        ui[self.status].set_text(3, format!("Renamed {old} to {new} in both files"));
    }

    /// The Code Explorer's right-click menu.
    fn code_explorer_menu(&mut self, ui: &mut Ui<Msg>, point: Point) {
        let (Some(rect), Some(origin)) = (
            ui.widget_rect(self.code_explorer),
            ui.form_client_origin(self.form),
        ) else {
            return;
        };
        let rect = rect.translate(Point::new(-origin.x, -origin.y));
        if ui[self.dock].panel_state("code_explorer").is_none() || !rect.contains(point) {
            return;
        }
        let title = ui[self.code_explorer_panel].caption().to_owned();
        ui[self.status].set_text(3, title);
        let menu = Menu::new()
            .item(MenuItem::new("&New Method").on_click(Msg::NewMethod))
            .item(MenuItem::new("&Rename...").on_click(Msg::ShowRename))
            .separator()
            .item(MenuItem::new("&Refresh").on_click(Msg::OutlineRefresh));
        ui.popup_menu(self.form, menu, point);
    }

    /// The Project Manager's right-click menu, or the Code Explorer's when the click is
    /// outside the project tree.
    fn context_menu(&mut self, ui: &mut Ui<Msg>, point: Point) {
        if self.designer_context_menu(ui, point) {
            return;
        }
        if self.project_context_menu(ui, point) {
            return;
        }
        self.code_explorer_menu(ui, point);
    }

    /// Selects and opens a Project Manager entry by key.
    fn open_project_entry(&mut self, ui: &mut Ui<Msg>, key: &str, report: bool) {
        if let Some(unit) = self.project_model.unit(key).cloned() {
            if unit.cpp_key == key {
                ui.activate_panel(unit.cpp_doc);
                if report {
                    ui[self.status].set_text(3, unit.cpp.clone());
                }
            } else if unit.header_key == key {
                ui.activate_panel(unit.header_doc);
                if report {
                    ui[self.status].set_text(3, unit.header.clone());
                }
            } else if let Some(doc) = unit.form_doc {
                ui.activate_panel(doc);
                if unit.number == 1 {
                    self.select_component(ui, 0);
                }
                if report {
                    ui[self.status].set_text(3, unit.form.clone());
                }
            }
            return;
        }
        if let Some(file) = self.project_model.file(key) {
            if let Some(doc) = file.doc {
                ui.activate_panel(doc);
            }
            if report {
                ui[self.status].set_text(3, file.name.clone());
            }
            return;
        }
        if report {
            ui[self.status].set_text(3, "Project Manager");
        }
    }

    /// Shows the Project Manager's context menu for the node under `point`. Returns whether
    /// the click was inside the tree.
    fn project_context_menu(&mut self, ui: &mut Ui<Msg>, point: Point) -> bool {
        let (Some(rect), Some(origin)) = (
            ui.widget_rect(self.project),
            ui.form_client_origin(self.form),
        ) else {
            return false;
        };
        // Context-menu points are form-client coordinates.
        let rect = rect.translate(Point::new(-origin.x, -origin.y));
        if ui[self.dock].panel_state("project").is_none() || !rect.contains(point) {
            return false;
        }
        let local = Point::new(point.x - rect.x, point.y - rect.y);
        let font = ui.font().cloned();
        let metrics = ui.theme_metrics();
        let Some(node) = ui[self.project].hit_test(local, font.as_ref(), &metrics) else {
            return true;
        };
        let Some(key) = ui[self.project].key(node).map(str::to_owned) else {
            return true;
        };
        ui[self.project].set_selected(Some(node));
        self.project_model.selected = Some(key.clone());
        let Some(kind) = self.project_model.kind(&key) else {
            return true;
        };
        let mut menu = Menu::new();
        let command = |command: ProjectCommand, key: &str| {
            MenuItem::new(command.label()).on_click(Msg::ProjectMenu(command, key.to_owned()))
        };
        match kind {
            project::EntryKind::Group | project::EntryKind::Project => {
                menu = menu
                    .item(command(ProjectCommand::Add, &key))
                    .item(command(ProjectCommand::RemoveDialog, &key))
                    .separator()
                    .item(command(ProjectCommand::Save, &key))
                    .item(command(ProjectCommand::Options, &key))
                    .separator()
                    .item(command(ProjectCommand::Compile, &key))
                    .item(command(ProjectCommand::Make, &key))
                    .item(command(ProjectCommand::Build, &key));
            }
            project::EntryKind::Unit
            | project::EntryKind::Header
            | project::EntryKind::Form
            | project::EntryKind::File => {
                menu = menu
                    .item(command(ProjectCommand::Open, &key))
                    .item(command(ProjectCommand::Remove, &key))
                    .separator()
                    .item(command(ProjectCommand::Save, &key))
                    .item(command(ProjectCommand::SaveAs, &key))
                    .item(command(ProjectCommand::Rename, &key));
            }
        }
        ui.popup_menu(self.form, menu, point);
        true
    }

    fn project_menu_command(&mut self, ui: &mut Ui<Msg>, command: ProjectCommand, key: &str) {
        let key = if key.is_empty() {
            self.project_model
                .selected
                .clone()
                .or_else(|| {
                    ui[self.project]
                        .selected()
                        .and_then(|node| ui[self.project].key(node).map(str::to_owned))
                })
                .unwrap_or_default()
        } else {
            key.to_owned()
        };
        match command {
            ProjectCommand::Add => self.show_add_file(ui),
            ProjectCommand::RemoveDialog => self.show_remove_dialog(ui),
            ProjectCommand::Save => {
                ui.set_dirty(self.cpp_doc, false);
                ui.set_dirty(self.header_doc, false);
                if let Some(unit) = self.project_model.unit_mut(&key) {
                    unit.modified = false;
                }
                self.project_model.refresh(&mut ui[self.project]);
                self.log_message(ui, "Hint", "Project files saved.", "Project1", "1");
                ui[self.status].set_text(3, "Saved");
            }
            ProjectCommand::Options => self.open_project_options(ui),
            ProjectCommand::Compile | ProjectCommand::Make | ProjectCommand::Build => {
                ui[self.status].set_text(3, command.label());
                self.start_build(ui);
            }
            ProjectCommand::Open => self.open_project_entry(ui, &key, true),
            ProjectCommand::Remove => {
                if let Some(name) = self.project_model.remove(&key) {
                    self.project_model.refresh(&mut ui[self.project]);
                    ui[self.status].set_text(3, format!("Removed {name} from the project"));
                }
            }
            ProjectCommand::SaveAs => self.show_save_as(ui),
            ProjectCommand::Rename => {
                if let Some(node) = ui[self.project].find(&key) {
                    ui[self.project].begin_edit(node);
                    ui.focus(self.project);
                }
            }
        }
    }

    /// Renames a unit or file: the model, the tree, the editor tab and the .cpp's include.
    fn rename_project_entry(&mut self, ui: &mut Ui<Msg>, key: &str, new: &str) {
        let new = new.trim();
        if new.is_empty()
            || !new
                .chars()
                .all(|c| c.is_alphanumeric() || "._-".contains(c))
        {
            ui[self.status].set_text(3, "The new name is not a file name");
            self.project_model.refresh(&mut ui[self.project]);
            return;
        }
        let Some((old, new)) = self.project_model.rename(key, new) else {
            return;
        };
        if old == new {
            return;
        }
        if let Some(unit) = self.project_model.unit(key).cloned() {
            if key == unit.header_key {
                // The .cpp includes its header by name; keep the include in step.
                let cpp_text = ui[self.code_cpp].text().to_owned();
                let replaced = cpp_text.replace(
                    &format!("#include \"{old}\""),
                    &format!("#include \"{new}\""),
                );
                if replaced != cpp_text {
                    ui[self.code_cpp].set_text(replaced);
                    ui.set_dirty(self.cpp_doc, true);
                }
            }
            let doc = if key == unit.cpp_key {
                Some(unit.cpp_doc)
            } else if key == unit.header_key {
                Some(unit.header_doc)
            } else {
                unit.form_doc
            };
            if let Some(doc) = doc {
                ui[doc].set_caption(new.clone());
            }
        } else if let Some(file) = self.project_model.file(key).cloned()
            && let Some(doc) = file.doc
        {
            ui[doc].set_caption(new.clone());
        }
        self.project_model.refresh(&mut ui[self.project]);
        self.refresh_code_explorer(ui);
        self.log_message(ui, "Hint", &format!("Renamed {old} to {new}"), &new, "1");
        ui[self.status].set_text(3, format!("Renamed {old} to {new}"));
    }

    fn show_remove_dialog(&mut self, ui: &mut Ui<Msg>) {
        if self.remove_dialog.is_some() {
            return;
        }
        self.remove_dialog = Some(RemoveDialog::show(ui, self.form, &self.project_model));
    }

    /// Add... opens the common Open dialog; its result adds the file to the project.
    fn show_add_file(&mut self, ui: &mut Ui<Msg>) {
        self.file_purpose = FilePurpose::AddToProject;
        self.show_file_dialog(false, ui);
    }

    fn show_save_as(&mut self, ui: &mut Ui<Msg>) {
        self.file_purpose = FilePurpose::SaveAs;
        self.show_file_dialog(true, ui);
    }

    /// Marks the unit that owns a code page as modified and redraws the bold caption once.
    fn mark_document_modified(&mut self, ui: &mut Ui<Msg>, doc: Handle<DockPanel>) {
        let mut changed = false;
        for unit in &mut self.project_model.units {
            if (unit.cpp_doc == doc || unit.header_doc == doc) && !unit.modified {
                unit.modified = true;
                changed = true;
            }
        }
        if changed {
            self.project_model.refresh(&mut ui[self.project]);
        }
    }

    /// The active code page: 0 `.cpp`, 1 `.h`.
    fn active_code(&self, ui: &Ui<Msg>) -> u8 {
        if ui[self.dock].active_document_id() == Some("header") {
            1
        } else {
            0
        }
    }

    /// F5 or a gutter click on the given source line.
    fn toggle_breakpoint(&mut self, ui: &mut Ui<Msg>, source: u8, line: usize) {
        self.debugger.toggle_breakpoint(source, line);
        self.sync_debug(ui);
        ui[self.status].set_text(
            3,
            format!(
                "Breakpoint {} at {} line {}",
                if self.debugger.breakpoint(source, line).is_some() {
                    "set"
                } else {
                    "removed"
                },
                debug::file_name(source),
                line + 1
            ),
        );
    }

    /// The color C++Builder gives the source line of a compiler error. Derived from the
    /// archived screenshots' pale red band (the text stays black and readable).
    const BUILD_ERROR_BG: Color = Color::rgb(0xff_c8_c8);

    /// Starts the simulated C++ compile: checks the real Unit1.cpp text and opens the
    /// progress box. Every later step is driven by `BuildTick` on the app timer.
    fn start_build(&mut self, ui: &mut Ui<Msg>) {
        if self.build_progress.is_some() || self.build_timer.is_some() {
            return;
        }
        let text = ui[self.code_cpp].text().to_owned();
        self.build_diagnostics = check::check(outline::Language::Cpp, &text);
        // C++Builder's Messages pane shows only the current Make's lines.
        self.output.clear();
        self.message_targets.clear();
        self.grep_targets.clear();
        self.build_message_rows.clear();
        self.current_error = None;
        self.highlight_build_line(ui, None);
        ui[self.code_cpp].clear_decorations();
        ui[self.code_h].clear_decorations();
        self.refresh_messages(ui);
        let total = text.split('\n').count().max(1);
        self.build_progress = Some(BuildProgress::show(ui, self.form, "Project1", total));
        self.build_timer = Some(ui.set_timer(Duration::from_millis(30), Msg::BuildTick));
        ui[self.status].set_text(3, "Compiling Project1...");
    }

    /// Puts the build's diagnostics into the Messages pane and draws their squiggles.
    fn finish_build(&mut self, ui: &mut Ui<Msg>) {
        for diagnostic in self.build_diagnostics.clone().iter() {
            let kind = if diagnostic.severity == Severity::Error {
                "[C++ Error]"
            } else {
                "[C++ Warning]"
            };
            let row = self.output.len();
            self.output.push([
                kind.to_owned(),
                format!("Unit1.cpp({}): {}", diagnostic.line, diagnostic.text()),
                "Unit1.cpp".to_owned(),
                diagnostic.line.to_string(),
            ]);
            self.message_targets.push(Some(MessageTarget {
                line: diagnostic.line,
                column: diagnostic.column,
            }));
            self.grep_targets.push(None);
            self.build_message_rows.push(row);
        }
        self.refresh_messages(ui);
        if self.build_diagnostics.is_empty() {
            // A clean Make still leaves its own line in the pane, as CB5 does.
            self.output.push([
                "[C++ Hint]".to_owned(),
                "Unit1.cpp(1): Compilation successful: 0 errors, 0 warnings".to_owned(),
                "Unit1.cpp".to_owned(),
                "1".to_owned(),
            ]);
            self.message_targets.push(None);
            self.grep_targets.push(None);
            self.refresh_messages(ui);
            ui[self.status].set_text(3, "Compilation successful: 0 errors, 0 warnings");
        } else if let Some(index) = self.first_error() {
            self.jump_to_build_diagnostic(ui, index);
        } else {
            self.jump_to_build_diagnostic(ui, 0);
        }
    }

    /// The first error's index in `build_diagnostics`, or the first warning when there is no
    /// error.
    fn first_error(&self) -> Option<usize> {
        self.build_diagnostics
            .iter()
            .position(|diagnostic| diagnostic.severity == Severity::Error)
            .or(if self.build_diagnostics.is_empty() {
                None
            } else {
                Some(0)
            })
    }

    /// Activates the Messages row, the editor line and the red build highlight for a
    /// diagnostic.
    fn jump_to_build_diagnostic(&mut self, ui: &mut Ui<Msg>, diagnostic: usize) {
        let Some(item) = self.build_diagnostics.get(diagnostic).cloned() else {
            return;
        };
        ui.show_panel(self.messages_panel);
        ui.activate_panel(self.messages_panel);
        if let Some(&row) = self.build_message_rows.get(diagnostic) {
            ui[self.messages].set_selected(Some(row));
        }
        ui.activate_panel(self.cpp_doc);
        let index: usize = ui[self.code_cpp]
            .text()
            .split('\n')
            .take(item.line.saturating_sub(1))
            .map(|source| source.chars().count() + 1)
            .sum::<usize>()
            + item.column;
        ui[self.code_cpp].set_caret(index);
        ui[self.code_cpp].set_selection(index + item.length.max(1), index);
        ui.focus(self.code_cpp);
        self.update_editor_position(ui, false);
        self.highlight_build_line(ui, Some(item.line.saturating_sub(1)));
        if item.severity == Severity::Error {
            self.current_error = Some(diagnostic);
        }
        ui[self.status].set_text(3, format!("Unit1.cpp({}): {}", item.line, item.text()));
    }

    /// Clears the previous error row and puts the pale red band on `line`, after the
    /// debugger's breakpoint rows have been restored.
    fn highlight_build_line(&mut self, ui: &mut Ui<Msg>, line: Option<usize>) {
        if let Some(old) = self.build_highlight.take() {
            ui[self.code_cpp].set_line_highlight(old, None);
        }
        self.sync_debug(ui);
        if let Some(line) = line {
            ui[self.code_cpp]
                .set_line_highlight(line, Some((Self::BUILD_ERROR_BG, Color::rgb(0x00_00_00))));
            self.build_highlight = Some(line);
        }
    }

    /// Cycles the build's errors (F8/Alt+F8 forward, Shift+F8/Alt+F7 back).
    fn cycle_build_error(&mut self, ui: &mut Ui<Msg>, forward: bool) {
        let errors: Vec<usize> = self
            .build_diagnostics
            .iter()
            .enumerate()
            .filter(|(_, diagnostic)| diagnostic.severity == Severity::Error)
            .map(|(index, _)| index)
            .collect();
        if errors.is_empty() {
            ui[self.status].set_text(3, "No build errors");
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
        self.jump_to_build_diagnostic(ui, next);
    }

    /// The demo command under Tools: puts one undefined call and one unused variable into
    /// `Button1Click`, so the first build has an error and a warning.
    fn introduce_errors(&mut self, ui: &mut Ui<Msg>) {
        let text = ui[self.code_cpp].text().to_owned();
        if text.contains("this->MissingMethod();") {
            ui[self.status].set_text(3, "Demo errors are already in Unit1.cpp");
            return;
        }
        let marker = "void Form1::Button1Click() {";
        let Some(at) = text.find(marker) else {
            ui[self.status].set_text(3, "Button1Click was not found in Unit1.cpp");
            return;
        };
        let mut text = text;
        text.insert_str(
            at + marker.len(),
            "\r\n    this->MissingMethod();\r\n    int unused = 42;",
        );
        ui[self.code_cpp].set_text(text);
        ui.focus(self.code_cpp);
        ui.activate_panel(self.cpp_doc);
        ui.set_dirty(self.cpp_doc, true);
        self.schedule_outline(ui);
        ui[self.status].set_text(3, "Demo errors introduced: Make (Ctrl+F9) to compile");
    }

    /// Updates the Ln/Col status panel from a code page's caret, for both user moves and
    /// programmatic jumps.
    fn update_editor_position(&self, ui: &mut Ui<Msg>, header: bool) {
        let memo = if header { self.code_h } else { self.code_cpp };
        let caret = ui[memo].caret();
        let prefix: String = ui[memo].text().chars().take(caret).collect();
        let line = prefix.matches('\n').count() + 1;
        let column = prefix
            .rsplit('\n')
            .next()
            .map_or(0, |line| line.chars().count())
            + 1;
        ui[self.status].set_text(0, format!("Ln {line}, Col {column}"));
    }

    /// Activates the line's document and puts the caret there, as a Breakpoint List
    /// double-click does.
    fn jump_to_breakpoint(&mut self, ui: &mut Ui<Msg>, source: u8, line: usize) {
        let (doc, memo) = if source == 1 {
            (self.header_doc, self.code_h)
        } else {
            (self.cpp_doc, self.code_cpp)
        };
        ui.activate_panel(doc);
        let index: usize = ui[memo]
            .text()
            .split('\n')
            .take(line)
            .map(|source| source.chars().count() + 1)
            .sum();
        ui[memo].set_caret(index);
        ui[memo].set_selection(index, index);
        ui.focus(memo);
        self.update_editor_position(ui, source == 1);
        ui[self.status].set_text(3, format!("{} line {}", debug::file_name(source), line + 1));
    }

    fn toggle_breakpoint_at_caret(&mut self, ui: &mut Ui<Msg>) {
        let source = self.active_code(ui);
        let memo = if source == 1 {
            self.code_h
        } else {
            self.code_cpp
        };
        let caret = ui[memo].caret();
        let prefix: String = ui[memo].text().chars().take(caret).collect();
        let line = prefix.matches('\n').count();
        self.toggle_breakpoint(ui, source, line);
    }

    /// Pushes the simulated run into the caption, the toolbar, the code gutters and the five
    /// debug windows.
    fn sync_debug(&mut self, ui: &mut Ui<Msg>) {
        let current = self
            .debugger
            .current_line()
            .filter(|_| self.debugger.is_stopped());
        for (source, memo) in [(0u8, self.code_cpp), (1u8, self.code_h)] {
            let code = &mut ui[memo];
            code.clear_line_marks();
            code.clear_line_highlights();
            for bp in self
                .debugger
                .breakpoints
                .iter()
                .filter(|bp| bp.source == source)
            {
                if bp.enabled {
                    code.set_line_mark(bp.line, Some(debug::BREAK_MARK));
                } else {
                    code.set_line_mark(bp.line, Some(debug::DISABLED_MARK));
                }
                if bp.enabled {
                    code.set_line_highlight(bp.line, Some((debug::BREAK_BG, debug::BREAK_FG)));
                }
            }
            if source == 0
                && let Some(line) = current
            {
                // The arrow draws over a breakpoint dot, and the execution color wins the
                // row, as C++Builder's stopped line does.
                code.add_line_mark(line, debug::EXEC_MARK);
                code.set_line_highlight(line, Some((debug::EXEC_BG, debug::EXEC_FG)));
            }
        }
        let caption = format!("Bevel Studio - Project1{}", self.debugger.caption_suffix());
        ui.set_caption(self.form, caption);
        let debug = self.debugger.is_debugging();
        let stopped = self.debugger.is_stopped();
        let bar = &mut ui[self.debug_bar];
        // Run starts when idle and continues when stopped; Pause needs a running program,
        // which this synchronous simulation never leaves visible; Step and Program Reset
        // need a stopped program.
        bar.set_button_enabled(runbar::RUN, true);
        bar.set_button_enabled(runbar::PAUSE, false);
        bar.set_button_enabled(runbar::STEP, stopped);
        bar.set_button_enabled(runbar::STOP, debug);
        self.refresh_debug_views(ui);
        if let Some(cpu) = &mut self.cpu {
            cpu.refresh(ui, &self.debugger);
        }
    }

    fn refresh_debug_views(&mut self, ui: &mut Ui<Msg>) {
        let watches: Vec<ListItem> = self
            .debugger
            .watches
            .iter()
            .map(|watch| ListItem::new(watch.clone()).subitem(self.debugger.value(watch)))
            .collect();
        ui[self.watch_view].set_items(watches);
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
            .map(|(name, line)| ListItem::new(*name).subitem((line + 1).to_string()))
            .collect();
        ui[self.stack_view].set_items(stack);

        let cells: Vec<Vec<String>> = self
            .debugger
            .breakpoints
            .iter()
            .map(|bp| {
                vec![
                    if bp.enabled { "True" } else { "False" }.to_owned(),
                    bp.file().to_owned(),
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
        if !self.debugger.breakpoints.is_empty() {
            ui[self.breakpoints_grid].set_selected(Some((self.breakpoint_selected, 0)));
        } else {
            ui[self.breakpoints_grid].set_selected(None);
        }

        let events: Vec<ListItem> = self
            .debugger
            .events
            .iter()
            .map(|event| ListItem::new(event.clone()))
            .collect();
        ui[self.events_view].set_items(events);

        if let Ok(mut values) = self.hover_values.lock() {
            values.clear();
            if self.debugger.is_stopped() {
                for (name, value) in self.debugger.local_rows().into_iter().chain(
                    self.debugger
                        .watches
                        .iter()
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

    fn open_watch(&mut self, ui: &mut Ui<Msg>) {
        if self
            .watch_dialog
            .as_ref()
            .is_some_and(|dialog| ui.form_rect(dialog.form).is_some())
        {
            return;
        }
        let selected = ui[self.code_cpp].selected_text();
        let initial = if selected.trim().is_empty() {
            "Caption".to_owned()
        } else {
            selected
        };
        let mut form = ui
            .form()
            .caption("Add Watch")
            .size(320, 132)
            .border(bevel::BorderStyle::Dialog)
            .modal(self.form)
            .centered()
            .on_result(Msg::WatchResult);
        form.add(Label::new("&Expression:").bounds(12, 12, 70, 14));
        let edit = form.add(Edit::new(initial).bounds(12, 30, 294, 21));
        form.add(
            Button::new("OK")
                .default(true)
                .modal_result(bevel::ModalResult::Ok)
                .bounds(140, 64, 75, 25),
        );
        form.add(
            Button::new("Cancel")
                .cancel(true)
                .modal_result(bevel::ModalResult::Cancel)
                .bounds(223, 64, 75, 25),
        );
        let form = form.id();
        ui.focus(edit);
        self.watch_dialog = Some(WatchDialog { form, edit });
    }

    /// The selected text, else the identifier at the active pane's caret. The Inspect and
    /// Evaluate commands use it when they open.
    fn current_expression(&self, ui: &Ui<Msg>) -> String {
        let memo = if self.active_code(ui) == 1 {
            self.code_h
        } else {
            self.code_cpp
        };
        let selected = ui[memo].selected_text();
        if !selected.trim().is_empty() {
            return selected;
        }
        let text = ui[memo].text().to_owned();
        let word = word_at(&text, ui[memo].caret());
        if word.is_empty() {
            "this".to_owned()
        } else {
            word
        }
    }

    /// Opens (or brings forward) the modeless Evaluate/Modify window.
    fn open_evaluate(&mut self, ui: &mut Ui<Msg>) {
        if let Some(dialog) = &self.eval_dialog
            && ui.form_rect(dialog.form()).is_some()
        {
            dialog.focus_expression(ui);
            return;
        }
        let expression = self.current_expression(ui);
        let dialog = EvalDialog::show(ui, self.form, &self.eval_history, &expression);
        if !self.debugger.is_stopped() {
            dialog.set_result(ui, "Process not accessible");
        }
        self.eval_dialog = Some(dialog);
    }

    fn push_eval_history(&mut self, expression: &str) {
        let expression = expression.trim();
        if expression.is_empty() {
            return;
        }
        self.eval_history.retain(|entry| entry != expression);
        self.eval_history.insert(0, expression.to_owned());
        self.eval_history.truncate(12);
    }

    /// Runs one Evaluate/Modify command against the simulated program.
    fn eval_action(&mut self, action: EvalAction, ui: &mut Ui<Msg>) {
        let Some(dialog) = self.eval_dialog else {
            return;
        };
        let expression = dialog.expression_text(ui);
        match action {
            EvalAction::Close => {
                if let Some(dialog) = self.eval_dialog.take() {
                    ui.close(dialog.form());
                }
            }
            EvalAction::Evaluate => {
                if !self.debugger.is_stopped() {
                    dialog.set_result(ui, "Process not accessible");
                    return;
                }
                let result = self.debugger.evaluate(&expression);
                dialog.set_result(ui, result);
                self.push_eval_history(&expression);
                let history = self.eval_history.clone();
                dialog.set_history(ui, &history);
                ui[self.status].set_text(3, format!("Evaluate: {expression}"));
            }
            EvalAction::Modify => {
                let value = dialog.new_value_text(ui);
                if !self.debugger.is_stopped() {
                    dialog.set_result(ui, "Process not accessible");
                    return;
                }
                match self.debugger.modify(&expression, &value) {
                    Ok((path, display)) => {
                        dialog.set_result(ui, format!("{path} = {display}"));
                        ui[self.status].set_text(3, format!("Modified {path}"));
                    }
                    Err(error) => dialog.set_result(ui, error),
                }
                self.push_eval_history(&expression);
                let history = self.eval_history.clone();
                dialog.set_history(ui, &history);
                self.sync_debug(ui);
            }
            EvalAction::Watch => {
                self.debugger.add_watch(expression.clone());
                dialog.set_result(ui, format!("Watch added: {expression}"));
                self.push_eval_history(&expression);
                let history = self.eval_history.clone();
                dialog.set_history(ui, &history);
                self.sync_debug(ui);
            }
            EvalAction::Inspect => self.open_inspector(ui, &expression),
            EvalAction::Help => {
                ui[self.status].set_text(
                    3,
                    "Evaluate/Modify: evaluate and change a value while stopped",
                );
            }
        }
    }

    /// Opens a Debug Inspector for the object `expression` names, or the object that owns its
    /// last member. One window per object: asking again replaces the existing window.
    fn open_inspector(&mut self, ui: &mut Ui<Msg>, expression: &str) {
        if !self.debugger.is_stopped() {
            ui[self.status].set_text(3, "Process not accessible");
            return;
        }
        let expression = expression.trim();
        let path = if expression.is_empty() {
            "this".to_owned()
        } else {
            expression.to_owned()
        };
        let object = self.debugger.inspect(&path).or_else(|| {
            let parent = path
                .rsplit_once('.')
                .or_else(|| path.rsplit_once("->"))
                .map(|(parent, _)| parent)?;
            self.debugger.inspect(parent)
        });
        let Some(object) = object else {
            ui[self.status].set_text(3, format!("Inspect: {path} is not an object"));
            return;
        };
        if let Some(index) = self
            .inspectors
            .iter()
            .position(|window| window.path == object.path)
        {
            let old = self.inspectors.remove(index);
            ui.close(old.form());
        }
        let cascade = self.inspectors.len();
        let window = InspectorWindow::show(ui, &object, cascade);
        ui[self.status].set_text(
            3,
            format!("Inspecting {} ({})", object.path, object.type_name),
        );
        self.inspectors.push(window);
    }

    fn inspector_closed(&mut self, path: &str, ui: &mut Ui<Msg>) {
        if let Some(index) = self
            .inspectors
            .iter()
            .position(|window| window.path == path)
        {
            let window = self.inspectors.remove(index);
            ui.close(window.form());
        }
    }

    fn component_names(&self) -> Vec<String> {
        self.components.iter().map(|c| c.name.clone()).collect()
    }

    /// The selected menu item's Object Inspector rows (C++Builder's Caption, Name, Checked,
    /// Enabled, ShortCut and Visible).
    fn menu_property_rows(&self) -> Vec<PropertyRow> {
        let Some(path) = &self.menu_selection else {
            return Vec::new();
        };
        let Some(item) = menu_item_at(&self.menu_items, path) else {
            return Vec::new();
        };
        vec![
            PropertyRow::text("Caption", item.text.clone()).id(prop::MENU_CAPTION),
            PropertyRow::text("Name", item.name.clone()).id(prop::MENU_NAME),
            PropertyRow::bool("Checked", item.checked).id(prop::MENU_CHECKED),
            PropertyRow::bool("Enabled", item.enabled).id(prop::MENU_ENABLED),
            PropertyRow::choice(
                "ShortCut",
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
            .id(prop::MENU_SHORTCUT),
            PropertyRow::bool("Visible", item.visible).id(prop::MENU_VISIBLE),
        ]
    }

    fn property_rows(&self) -> Vec<PropertyRow> {
        if self.menu_selection.is_some() {
            return self.menu_property_rows();
        }
        if let Some(action) = self
            .editors
            .selected_action
            .and_then(|index| self.editors.action_list.actions.get(index))
        {
            return comp_editors::action_rows(action);
        }
        let c = &self.components[self.selected];
        if c.kind == Kind::ImageList {
            return comp_editors::image_list_rows(c, &self.editors.image_list);
        }
        if c.kind == Kind::ActionList {
            return comp_editors::action_list_rows(c, &self.editors.action_list);
        }
        if let Some(rows) = data_access::property_rows(&self.data, c.kind, c) {
            return rows;
        }
        let mut rows = vec![
            PropertyRow::text("Name", c.name.clone()).id(prop::NAME),
            PropertyRow::text("Caption", c.caption.clone()).id(prop::CAPTION),
        ];
        if matches!(
            c.kind,
            Kind::Button | Kind::Edit | Kind::Label | Kind::CheckBox
        ) {
            let mut choices = vec!["(none)".to_owned()];
            choices.extend(
                self.editors
                    .action_list
                    .actions
                    .iter()
                    .map(|action| action.name.clone()),
            );
            let selected = c
                .action
                .as_ref()
                .and_then(|name| {
                    self.editors
                        .action_list
                        .actions
                        .iter()
                        .position(|action| &action.name == name)
                })
                .map_or(0, |index| index + 1);
            rows.push(PropertyRow::choice("Action", choices, selected).id(prop::ACTION));
        }
        rows.extend([
            PropertyRow::integer("Left", c.left, 0, 4000).id(prop::LEFT),
            PropertyRow::integer("Top", c.top, 0, 4000).id(prop::TOP),
            PropertyRow::integer("Width", c.width, 8, 4000).id(prop::WIDTH),
            PropertyRow::integer("Height", c.height, 8, 4000).id(prop::HEIGHT),
            PropertyRow::bool("Enabled", c.enabled).id(prop::ENABLED),
            PropertyRow::bool("Visible", c.visible).id(prop::VISIBLE),
            PropertyRow::color("Color", c.color)
                .id(prop::COLOR)
                .dialog(),
            PropertyRow::ellipsis("Font", c.font_name.clone())
                .id(prop::FONT)
                .child(PropertyRow::text("Name", c.font_name.clone()).id(prop::FONT_NAME))
                .child(PropertyRow::integer("Size", c.font_size, 1, 1638).id(prop::FONT_SIZE))
                .child(PropertyRow::set("Style", c.font_style.clone()).id(prop::FONT_STYLE)),
            PropertyRow::choice("Align", ALIGNMENTS, c.align).id(prop::ALIGN),
            PropertyRow::choice("Cursor", CURSORS, c.cursor).id(prop::CURSOR),
        ]);
        rows
    }

    fn event_rows(&self) -> Vec<PropertyRow> {
        let (click, change, create) = match self.components[self.selected].kind {
            Kind::Form => ("(none)", "(none)", "FormCreate"),
            Kind::Button => ("Button1Click", "(none)", "(none)"),
            Kind::Edit => ("(none)", "Edit1Change", "(none)"),
            Kind::Label => ("Label1Click", "(none)", "(none)"),
            Kind::CheckBox => ("CheckBox1Click", "CheckBox1Change", "(none)"),
            Kind::Timer => ("(none)", "Timer1Timer", "(none)"),
            Kind::MainMenu => ("(none)", "(none)", "(none)"),
            Kind::ImageList | Kind::ActionList => ("(none)", "(none)", "(none)"),
            Kind::Table | Kind::Query | Kind::DataSource => ("(none)", "(none)", "(none)"),
            Kind::DBGrid | Kind::DBNavigator | Kind::DBEdit | Kind::DBText => {
                ("(none)", "(none)", "(none)")
            }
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
        let menu_component = self
            .components
            .iter()
            .position(|component| component.kind == Kind::MainMenu);
        let action_component = self
            .components
            .iter()
            .position(|component| component.kind == Kind::ActionList);
        ui[self.inspector_box].set_selected(if self.editors.selected_action.is_some() {
            action_component
        } else if self.menu_selection.is_some() {
            menu_component
        } else {
            Some(self.selected)
        });
        ui[self.properties].set_rows(self.property_rows());
        if self.menu_selection.is_none() {
            ui[self.events].set_rows(self.event_rows());
        }
    }

    fn select_component(&mut self, ui: &mut Ui<Msg>, index: usize) {
        if index >= self.components.len() {
            return;
        }
        if index != self.selected {
            self.selected = index;
            // A new component shows its properties; the Events page is one tab away.
            ui[self.inspector_pages].set_selected_index(0);
        }
        self.menu_selection = None;
        self.editors.selected_action = None;
        self.data.selected_field = None;
        self.selection = if self.components[index].kind == Kind::Form {
            Vec::new()
        } else {
            vec![self.components[index].id]
        };
        self.refresh_inspector(ui);
        ui[self.properties].set_selected(prop::NAME);
        self.sync_selection(ui);
        self.refresh_edit_menu(ui);
        let name = self.components[self.selected].name.clone();
        ui[self.status].set_text(3, format!("Selected: {name}"));
    }

    /// Applies a value committed in the Properties grid to the selected component.
    fn apply_property(&mut self, ui: &mut Ui<Msg>, id: PropertyId, value: &Value) {
        if self.menu_selection.is_some() {
            self.apply_menu_property(ui, id, value);
            return;
        }
        if self.editors.selected_action.is_some() {
            self.apply_action_property(ui, id, value);
            return;
        }
        if self.selected >= self.components.len() {
            return;
        }
        if matches!(
            id,
            prop::IMAGE_COUNT
                | prop::IMAGE_HEIGHT
                | prop::IMAGE_WIDTH
                | prop::IMAGE_MASKED
                | prop::IMAGE_BKCOLOR
        ) {
            self.apply_image_list_property(ui, id, value);
            return;
        }
        if id == prop::ACTION_IMAGES {
            self.apply_action_list_images(ui, value);
            return;
        }
        if matches!(
            id,
            prop::DATA_DATABASE
                | prop::DATA_TABLE
                | prop::DATA_ACTIVE
                | prop::DATA_DATASET
                | prop::DATA_DATASOURCE
                | prop::DATA_FIELD
        ) || matches!(
            id,
            prop::FIELD_NAME
                | prop::FIELD_LABEL
                | prop::FIELD_WIDTH
                | prop::FIELD_ALIGN
                | prop::FIELD_READONLY
                | prop::FIELD_VISIBLE
        ) || id.get() >= 100
        {
            self.apply_data_property(ui, id, value);
            return;
        }
        self.push_undo(ui);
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
            prop::ACTION => {
                if let Some(index) = value.as_index() {
                    let action = index
                        .checked_sub(1)
                        .and_then(|index| self.editors.action_list.actions.get(index).cloned());
                    c.action = action.as_ref().map(|action| action.name.clone());
                    if let Some(action) = action {
                        c.caption = action.caption;
                        c.enabled = action.enabled;
                        c.hint = action.hint;
                    }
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
        self.sync_design(ui);
        self.refresh_edit_menu(ui);
        let name = self.components[selected].name.clone();
        let display = ui[self.properties]
            .row_by_id(id)
            .map(|row| row.display_text().to_owned())
            .unwrap_or_default();
        ui[self.status].set_text(3, format!("{name}.{} = {display}", property_label(id)));
    }

    fn open_font_dialog(&mut self, ui: &mut Ui<Msg>) {
        let c = &self.components[self.selected];
        let mut choice = FontChoice::new(c.font_name.clone(), c.font_size.clamp(1, 1638) as u16);
        choice.bold = c.font_style.iter().any(|style| style == "fsBold");
        choice.color = c.color;
        ui.font_dialog(self.form, choice, Msg::FontPicked);
    }

    fn apply_font(&mut self, ui: &mut Ui<Msg>, choice: FontChoice) {
        let c = &mut self.components[self.selected];
        c.font_name = choice.family;
        c.font_size = i32::from(choice.point_size);
        c.font_style.clear();
        if choice.bold {
            c.font_style.push("fsBold".to_owned());
        }
        if choice.underline {
            c.font_style.push("fsUnderline".to_owned());
        }
        if choice.strikeout {
            c.font_style.push("fsStrikeOut".to_owned());
        }
        // The CB5 model's one color is the control's background; the font dialog's color is
        // kept out of it. Text color has no DesignItem override yet.
        let name = c.name.clone();
        let detail = format!("{}, {}pt", c.font_name, c.font_size);
        self.refresh_inspector(ui);
        self.sync_design(ui);
        ui[self.status].set_text(3, format!("{name}.Font = {detail}"));
    }

    /// Applies an Object Inspector edit to a data component or a persistent field, then
    /// repaints the designer's DBGrid and the running form so they change live.
    fn apply_data_property(&mut self, ui: &mut Ui<Msg>, id: PropertyId, value: &Value) {
        self.push_undo(ui);
        if id.get() >= 100 {
            let component = self.components[self.selected].id;
            self.data.set_extra(component, id, value.clone());
        } else {
            match id {
                prop::DATA_DATABASE => {
                    if let Some(index) = value.as_index() {
                        self.data.database = index.min(data_access::ALIASES.len() - 1);
                    }
                }
                prop::DATA_TABLE => {
                    if let Some(index) = value.as_index() {
                        self.data.select_table(index);
                    }
                }
                prop::DATA_ACTIVE => {
                    if let Some(active) = value.as_bool() {
                        self.data.set_active(active);
                    }
                }
                prop::DATA_DATASET => {
                    if let Some(index) = value.as_index()
                        && let Some(name) = self.data.table_names().get(index).cloned()
                        && let Some(component) = self.components.get_mut(self.selected)
                    {
                        component.data_set = name;
                    }
                }
                prop::DATA_DATASOURCE => {
                    if let Some(index) = value.as_index()
                        && let Some(component) = self.components.get_mut(self.selected)
                    {
                        component.data_source = if index == 0 {
                            component.data_source.clone()
                        } else {
                            "DataSource1".to_owned()
                        };
                    }
                }
                prop::DATA_FIELD => {
                    if let Some(index) = value.as_index()
                        && let Some(name) = self.data.column_names().get(index).cloned()
                        && let Some(component) = self.components.get_mut(self.selected)
                    {
                        component.data_field = name;
                    }
                }
                _ => {
                    if !data_access::apply_field_property(&mut self.data, id, value) {
                        return;
                    }
                }
            }
        }
        self.data.refresh_editor(ui);
        self.refresh_inspector(ui);
        self.sync_design(ui);
        self.data.sync_running(ui);
        let name = self.components[self.selected].name.clone();
        let label = if matches!(
            id,
            prop::FIELD_NAME
                | prop::FIELD_LABEL
                | prop::FIELD_WIDTH
                | prop::FIELD_ALIGN
                | prop::FIELD_READONLY
                | prop::FIELD_VISIBLE
        ) {
            format!("Table1.{}", data_access::field_label(id))
        } else {
            format!("{name}.{}", property_label(id))
        };
        ui[self.status].set_text(3, format!("{label} changed"));
    }

    fn apply_color(&mut self, ui: &mut Ui<Msg>, color: Color) {
        let Some(target) = self.color_target.take() else {
            return;
        };
        if target == prop::IMAGE_BKCOLOR {
            self.editors.image_list.bk_color = color;
            self.refresh_inspector(ui);
            ui[self.status].set_text(3, format!("ImageList1.BkColor = {}", color.to_hex()));
            return;
        }
        if target.get() >= 100 {
            let component = self.components[self.selected].id;
            self.data.set_extra(component, target, Value::Color(color));
            self.refresh_inspector(ui);
            self.sync_design(ui);
            let name = self.components[self.selected].name.clone();
            let label = data_access::extra_name(target).unwrap_or("Color");
            ui[self.status].set_text(3, format!("{name}.{label} = {}", color.to_hex()));
            return;
        }
        let c = &mut self.components[self.selected];
        if target == prop::COLOR {
            c.color = color;
        }
        let name = c.name.clone();
        self.refresh_inspector(ui);
        self.sync_design(ui);
        ui[self.status].set_text(3, format!("{name}.Color = {}", color.to_hex()));
    }

    /// Applies an Object Inspector edit to the selected menu item, then repaints the form's
    /// live menu bar, the Menu Designer and the generated `Unit1.h` declarations.
    fn apply_menu_property(&mut self, ui: &mut Ui<Msg>, id: PropertyId, value: &Value) {
        let Some(path) = self.menu_selection.clone() else {
            return;
        };
        let Some(mut item) = menu_item_at(&self.menu_items, &path).cloned() else {
            return;
        };
        match id {
            prop::MENU_CAPTION => {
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
        self.sync_menu_header(ui);
        ui[self.status].set_text(3, format!("{} changed", menu_property_label(id)));
    }

    /// A user edit in the Menu Designer.
    fn apply_menu_event(&mut self, ui: &mut Ui<Msg>, event: MenuPreviewEvent) {
        match event {
            MenuPreviewEvent::Select(path) => {
                self.menu_selection = path.clone();
                if let Some(path) = path {
                    self.menu_open = if path.len() == 1 {
                        path.clone()
                    } else {
                        path[..path.len() - 1].to_vec()
                    };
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
                        path
                    } else {
                        path[..path.len() - 1].to_vec()
                    };
                }
                self.refresh_inspector(ui);
                self.sync_design(ui);
                self.sync_menu_header(ui);
                if let Some(item) = self
                    .menu_selection
                    .as_ref()
                    .and_then(|path| menu_item_at(&self.menu_items, path))
                {
                    ui[self.status].set_text(3, format!("{} added", item.name));
                }
            }
            MenuPreviewEvent::Rename { path, text } => {
                if let Some(item) = menu_item_at_mut(&mut self.menu_items, &path) {
                    item.text = text;
                    if item.name.is_empty() {
                        self.menu_item_count += 1;
                        item.name = menu_name(&item.text, self.menu_item_count);
                    }
                }
                self.refresh_inspector(ui);
                self.sync_design(ui);
                self.sync_menu_header(ui);
            }
            MenuPreviewEvent::Insert(path) => {
                self.menu_item_count += 1;
                let name = menu_name("", self.menu_item_count);
                let parent = &path[..path.len().saturating_sub(1)];
                let index = path.last().copied().unwrap_or(0);
                if let Some(children) = menu_children_at(&mut self.menu_items, parent) {
                    children.insert(index.min(children.len()), MenuItemModel::new("", name));
                    self.menu_selection = Some(path.clone());
                }
                self.refresh_inspector(ui);
                self.sync_design(ui);
                self.sync_menu_header(ui);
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
                self.sync_menu_header(ui);
            }
            MenuPreviewEvent::SelectEmpty { parent, index } => {
                // C++Builder creates the blank item and puts the caret in the Object
                // Inspector's Caption row; the Name is derived from the caption then.
                if let Some(children) = menu_children_at(&mut self.menu_items, &parent) {
                    let index = index.min(children.len());
                    children.insert(index, MenuItemModel::new("", ""));
                    let mut path = parent.clone();
                    path.push(index);
                    self.menu_open = if parent.is_empty() {
                        path.clone()
                    } else {
                        parent.clone()
                    };
                    self.menu_selection = Some(path);
                }
                self.refresh_inspector(ui);
                self.sync_design(ui);
                ui[self.properties].set_selected(prop::MENU_CAPTION);
                ui[self.status].set_text(3, "Menu item placeholder: type its Caption");
            }
            MenuPreviewEvent::Activate(_) => {}
            _ => {}
        }
        if let Some(preview) = self.menu_preview {
            ui[preview].set_state(self.menu_open.clone(), self.menu_selection.clone());
        }
    }

    /// The Menu Designer's context-menu commands: Insert, Delete, Create Submenu.
    fn menu_designer_command(&mut self, ui: &mut Ui<Msg>, command: u8) {
        let Some(path) = self.menu_selection.clone() else {
            return;
        };
        match command {
            0 => self.apply_menu_event(ui, MenuPreviewEvent::Insert(path)),
            1 => self.apply_menu_event(ui, MenuPreviewEvent::Delete(path)),
            2 => {
                if let Some(item) = menu_item_at_mut(&mut self.menu_items, &path) {
                    item.children.insert(0, MenuItemModel::new("", ""));
                    let mut child = path.clone();
                    child.push(0);
                    self.menu_selection = Some(child);
                    self.menu_open = path;
                }
                self.refresh_inspector(ui);
                self.sync_design(ui);
                self.sync_menu_header(ui);
                ui[self.properties].set_selected(prop::MENU_CAPTION);
                ui.focus(self.properties);
                ui[self.status].set_text(3, "Create Submenu: type the Caption");
            }
            _ => {}
        }
    }

    /// Opens (or brings forward) Table1's Fields Editor, a floating tool window with a
    /// navigator bar and a field list.
    fn open_fields_editor(&mut self, ui: &mut Ui<Msg>) {
        if let Some(editor) = &self.data.editor {
            ui.show_panel(editor.panel);
            ui.activate_panel(editor.panel);
            self.data.refresh_editor(ui);
            ui[self.status].set_text(3, "Form1->Table1");
            return;
        }
        let editor = data_access::show_fields_editor(ui, self.dock, &self.images, &self.data);
        self.data.editor = Some(editor);
        self.data.refresh_editor(ui);
        ui[self.status].set_text(3, "Form1->Table1");
    }

    /// Handles the Fields Editor's context menu and its Add Fields dialog.
    fn field_action(&mut self, action: u8, ui: &mut Ui<Msg>) {
        match action {
            0 => {
                if self.data.add_fields.is_none() {
                    self.data.add_fields =
                        Some(data_access::show_add_fields(ui, self.form, &self.data));
                }
            }
            1 => {
                self.data.new_field();
                self.data.refresh_editor(ui);
                self.refresh_inspector(ui);
                self.sync_design(ui);
                ui[self.status].set_text(3, "New field added");
            }
            2 => {
                self.data.add_all_fields();
                self.data.refresh_editor(ui);
                self.refresh_inspector(ui);
                self.sync_design(ui);
                ui[self.status].set_text(3, "All fields added");
            }
            3 => {
                if let Some(editor) = &self.data.editor {
                    let rows = self.data.fields.len();
                    for row in 0..rows {
                        ui[editor.list].set_selected_row(row, true);
                    }
                }
            }
            _ => {
                let selected = self
                    .data
                    .editor
                    .as_ref()
                    .map(|editor| ui[editor.list].selected_rows())
                    .unwrap_or_default();
                self.data.delete_fields(&selected);
                self.data.refresh_editor(ui);
                self.refresh_inspector(ui);
                self.sync_design(ui);
                ui[self.status].set_text(3, "Fields deleted");
            }
        }
    }

    /// The Fields Editor's navigator buttons select a field row.
    fn field_nav(&mut self, command: u8, ui: &mut Ui<Msg>) {
        let Some(editor) = &mut self.data.editor else {
            return;
        };
        if self.data.fields.is_empty() {
            return;
        }
        let last = self.data.fields.len() - 1;
        let current = editor.selected.unwrap_or(0);
        editor.selected = Some(match command {
            0 => 0,
            1 => current.saturating_sub(1),
            2 => (current + 1).min(last),
            _ => last,
        });
        let row = editor.selected.unwrap_or(0);
        ui[editor.list].set_selected(Some(row));
        ui[editor.list].set_selected_row(row, true);
        self.data.selected_field = Some(row);
        self.refresh_inspector(ui);
    }

    /// Applies one DBNavigator button at design time or on the running form.
    fn data_navigate(&mut self, command: u8, ui: &mut Ui<Msg>) {
        self.data.navigate(command);
        self.data.refresh_editor(ui);
        self.sync_design(ui);
        self.data.sync_running(ui);
        let name = data_access::NAV_BUTTONS
            .get(command as usize)
            .map_or("Refresh", |(label, _)| *label);
        ui[self.status].set_text(
            3,
            format!("DBNavigator1: {name} (row {})", self.data.row + 1),
        );
    }

    /// Shows and activates the separate Menu Designer tool window.
    fn show_menu_designer(&mut self, ui: &mut Ui<Msg>) {
        let designer = match self.menu_designer {
            Some(designer) => {
                ui.show_panel(designer);
                designer
            }
            None => {
                let (designer, preview) = ui.dock_tool(
                    self.dock,
                    DockPanel::new("Form1->MainMenu1").id("menu_designer"),
                    DockSide::Bottom,
                    bevel::MenuBarPreview::new()
                        .with_style(bevel::MenuPreviewStyle::Vcl)
                        .on_event(Msg::Menu),
                );
                ui[preview].set_menu(build_menu(&self.menu_items));
                ui[preview].set_state(self.menu_open.clone(), self.menu_selection.clone());
                self.menu_designer = Some(designer);
                self.menu_preview = Some(preview);
                designer
            }
        };
        ui.float(designer, Rect::new(220, 120, 300, 200));
        ui.activate_panel(designer);
        if let Some(form) = ui.floating_form(designer) {
            ui.set_form_context_menu(form, Msg::MenuDesignerContext);
        }
        ui[self.status].set_text(3, "Menu Designer: Form1->MainMenu1");
    }

    /// Inserts the menu items' `TMenuItem *Name;` declarations in Unit1.h.
    fn sync_menu_header(&self, ui: &mut Ui<Msg>) {
        let text = ui[self.code_h].text().to_owned();
        let mut lines: Vec<String> = text
            .lines()
            .filter(|line| !line.trim_start().starts_with("TMenuItem *"))
            .map(str::to_owned)
            .collect();
        let mut declarations: Vec<String> =
            self.menu_items.iter().flat_map(menu_declarations).collect();
        if !lines.iter().any(|line| line.contains("MainMenu1;")) {
            declarations.insert(0, "    TMainMenu *MainMenu1;".to_owned());
        }
        if let Some(at) = lines.iter().rposition(|line| line.trim() == "};") {
            lines.splice(at..at, declarations);
        } else {
            lines.extend(declarations);
        }
        ui[self.code_h].set_text(lines.join("\n"));
    }

    fn show_property(&mut self, ui: &mut Ui<Msg>, id: PropertyId) {
        if self.menu_selection.is_some() {
            ui[self.status].set_text(3, menu_property_label(id).to_owned());
            return;
        }
        if self.editors.selected_action.is_some() {
            ui[self.status].set_text(3, comp_editors::action_property_label(id).to_owned());
            return;
        }
        if self.data.selected_field.is_some() {
            ui[self.status].set_text(3, format!("Table1.{}", data_access::field_label(id)));
            return;
        }
        let name = self.components[self.selected].name.clone();
        ui[self.status].set_text(3, format!("{name}.{}", property_label(id)));
    }

    fn activate_event(&mut self, ui: &mut Ui<Msg>, id: PropertyId) {
        ui[self.status].set_text(3, format!("would create handler for {}", event_name(id)));
    }

    /// Opens (or brings forward) the tabbed Find Text dialog on `page`.
    fn open_find_text(&mut self, page: usize, ui: &mut Ui<Msg>) {
        if let Some(dialog) = &mut self.find_text {
            if ui.form_rect(dialog.form()).is_some() {
                dialog.select_page(page, ui);
                return;
            }
            self.find_text = None;
        }
        let mut state = self.find_state.clone();
        let source = self.active_code(ui);
        let selected = if source == 1 {
            ui[self.code_h].selected_text()
        } else {
            ui[self.code_cpp].selected_text()
        };
        if !selected.is_empty() {
            state.text = selected;
        }
        let mut dialog = FindTextDialog::show(ui, self.form, &state);
        if page == 1 {
            dialog.select_page(1, ui);
        }
        self.find_text = Some(dialog);
    }

    /// Runs whichever button the Find Text dialog sent and remembers its fields.
    fn run_find_text(&mut self, action: FindTextAction, ui: &mut Ui<Msg>) {
        let Some(request) = self.find_text.as_ref().map(|dialog| dialog.request(ui)) else {
            return;
        };
        self.find_state.text = request.text.clone();
        self.find_state.options = request.options;
        self.find_state.where_to = request.where_to;
        self.find_state.direction = request.direction;
        if !request.text.is_empty() {
            let history = &mut self.find_state.history;
            history.retain(|entry| entry != &request.text);
            history.insert(0, request.text.clone());
            history.truncate(10);
        }
        if request.text.is_empty() {
            ui[self.status].set_text(3, "Find Text: enter text to find");
            return;
        }
        match action {
            FindTextAction::FindNext => self.find_in_editor(&request, ui),
            FindTextAction::FindInFiles => self.find_in_files(&request, ui),
            _ => {}
        }
    }

    /// The Find page: selects the next (or previous) match in the active code page.
    fn find_in_editor(&mut self, request: &FindTextRequest, ui: &mut Ui<Msg>) {
        let source = self.active_code(ui);
        let (doc, memo) = if source == 1 {
            (self.header_doc, self.code_h)
        } else {
            (self.cpp_doc, self.code_cpp)
        };
        let text = ui[memo].text().to_owned();
        let hits = match search::find_all(&text, &request.text, request.options) {
            Ok(hits) => hits,
            Err(error) => {
                ui[self.status].set_text(3, error.text());
                return;
            }
        };
        let (start, end) = ui[memo].selection();
        let (hit, wrapped) = match request.direction {
            FindDirection::Down => {
                let from = if end > start { end } else { start };
                match hits.iter().find(|hit| hit.start >= from) {
                    Some(hit) => (hit.clone(), false),
                    None => match hits.first() {
                        Some(hit) => (hit.clone(), true),
                        None => {
                            ui[self.status]
                                .set_text(3, format!("Cannot find \"{}\"", request.text));
                            return;
                        }
                    },
                }
            }
            FindDirection::Up => match hits.iter().rev().find(|hit| hit.end <= start) {
                Some(hit) => (hit.clone(), false),
                None => match hits.last() {
                    Some(hit) => (hit.clone(), true),
                    None => {
                        ui[self.status].set_text(3, format!("Cannot find \"{}\"", request.text));
                        return;
                    }
                },
            },
        };
        ui.activate_panel(doc);
        ui[memo].set_caret(hit.start);
        ui[memo].set_selection(hit.start + hit.length, hit.start);
        ui.focus(memo);
        self.update_editor_position(ui, source == 1);
        let message = if wrapped {
            "Find: search wrapped"
        } else {
            "Find: match selected"
        };
        ui[self.status].set_text(3, message);
    }

    /// The Find in Files page: searches the project's (or open documents') source text and
    /// appends one `[Grep]` Messages row per matching line.
    fn find_in_files(&mut self, request: &FindTextRequest, ui: &mut Ui<Msg>) {
        if request.where_to == Where::Directories {
            ui[self.status].set_text(
                3,
                format!(
                    "Find in Files: {} is not simulated",
                    request.where_to.name()
                ),
            );
            return;
        }
        let open_only = request.where_to == Where::OpenFiles;
        let mut results = Vec::new();
        let mut matching_files = 0;
        for (index, doc) in self.search_docs.iter().enumerate() {
            if open_only && ui[self.dock].is_panel_closed(&doc.id).unwrap_or(false) {
                continue;
            }
            let text = ui[doc.memo].text().to_owned();
            match search::find_all(&text, &request.text, request.options) {
                Ok(hits) => {
                    if !hits.is_empty() {
                        matching_files += 1;
                    }
                    for hit in hits {
                        results.push((index, doc.name.clone(), hit));
                    }
                }
                Err(error) => {
                    ui[self.status].set_text(3, error.text());
                    return;
                }
            }
        }
        self.log_message(
            ui,
            "Grep",
            &format!("Searching for '{}'...", request.text),
            "Project1",
            "1",
        );
        for (index, name, hit) in &results {
            self.output.push([
                "Grep".to_owned(),
                format!("{name}({}): {}", hit.line, hit.text),
                name.clone(),
                hit.line.to_string(),
            ]);
            self.message_targets.push(None);
            self.grep_targets.push(Some(GrepTarget {
                doc: *index,
                start: hit.start,
                length: hit.length,
                line: hit.line,
                column: hit.column,
            }));
        }
        let summary = format!(
            "{} matching line(s) in {} file(s)",
            results.len(),
            matching_files
        );
        self.log_message(ui, "Grep", &summary, "Project1", "1");
        self.refresh_messages(ui);
        ui.show_panel(self.messages_panel);
        ui.activate_panel(self.messages_panel);
        ui[self.status].set_text(3, summary);
        if let Some(dialog) = &self.find_text {
            ui.close(dialog.form());
        }
        self.find_text = None;
    }

    /// Activates the document and selection behind a `[Grep]` row.
    fn jump_to_grep(&mut self, row: usize, ui: &mut Ui<Msg>) {
        let Some(target) = self.grep_targets.get(row).cloned().flatten() else {
            return;
        };
        let Some(doc) = self.search_docs.get(target.doc) else {
            return;
        };
        let (name, panel, memo) = (doc.name.clone(), doc.doc, doc.memo);
        ui.activate_panel(panel);
        ui[memo].set_caret(target.start);
        ui[memo].set_selection(target.start + target.length, target.start);
        ui.focus(memo);
        ui[self.status].set_text(0, format!("Ln {}, Col {}", target.line, target.column + 1));
        ui[self.status].set_text(3, format!("{name}({}): match selected", target.line));
    }

    /// Search → Find: selects the match, wraps and says so, or shows the not-found box.
    fn find_request(&mut self, request: FindRequest, ui: &mut Ui<Msg>) {
        let text = ui[self.code_cpp].text().to_owned();
        let (start, end) = ui[self.code_cpp].selection();
        let from = match request.direction {
            FindDirection::Down => end.max(start),
            FindDirection::Up => start,
        };
        match find_next(&text, from, &request) {
            Some(found) => {
                ui[self.code_cpp].set_selection(found.start, found.end);
                ui.focus(self.code_cpp);
                let message = if found.wrapped {
                    "Find: search wrapped"
                } else {
                    "Find: match selected"
                };
                self.log_message(ui, "Find", message, "Unit1.cpp", "1");
                ui[self.status].set_text(3, message);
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

    /// Search → Replace: replaces the selection when it is a match, then finds the next.
    fn replace_request(&mut self, request: FindRequest, action: FindAction, ui: &mut Ui<Msg>) {
        if request.what.is_empty() {
            return;
        }
        if action == FindAction::ReplaceAll {
            let text = ui[self.code_cpp].text().to_owned();
            let (replaced, count) = replace_all(&text, &request);
            ui[self.code_cpp].set_text(replaced);
            let message = format!("Replace All: {count} occurrence(s) replaced");
            self.log_message(ui, "Replace", &message, "Unit1.cpp", "1");
            ui[self.status].set_text(3, &message);
            return;
        }
        let text = ui[self.code_cpp].text().to_owned();
        let (start, end) = ui[self.code_cpp].selection();
        let selected_match = find_next(&text, start, &request)
            .is_some_and(|found| found.start == start && found.end == end);
        if selected_match {
            let mut replaced = String::with_capacity(text.len());
            replaced.push_str(&text[..start]);
            replaced.push_str(&request.replace);
            replaced.push_str(&text[end..]);
            ui[self.code_cpp].set_text(replaced);
            let caret = start + request.replace.len();
            ui[self.code_cpp].set_selection(caret, caret);
            self.replace_request(request, FindAction::FindNext, ui);
            return;
        }
        self.find_request(request, ui);
    }

    fn show_file_dialog(&mut self, save: bool, ui: &mut Ui<Msg>) {
        if self.file.is_some() {
            return;
        }
        let filters = [
            FileFilter::new("Text Documents (*.txt)", ["*.txt"]),
            FileFilter::new("C++ Source (*.cpp; *.h)", ["*.cpp", "*.h"]),
            FileFilter::new("All Files (*.*)", ["*.*"]),
        ];
        let options = if save {
            FileDialogOptions::new()
                .caption("Save As")
                .initial_dir("/Documents/Projects")
                .initial_name("Unit1.cpp")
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
        match result {
            FileDialogResult::Open { path, .. } if self.file_purpose == FilePurpose::AddImage => {
                self.file_purpose = FilePurpose::Open;
                self.add_image_from_file(&path, ui);
            }
            FileDialogResult::Open { path, .. }
                if self.file_purpose == FilePurpose::AddToProject =>
            {
                let name = path.rsplit('/').next().unwrap_or(&path).to_owned();
                let number = self.project_model.files.len() + 1;
                self.project_model.add_file(ProjectFile {
                    name: name.clone(),
                    key: format!("file{number}"),
                    path: path.clone(),
                    doc: None,
                    modified: false,
                    form: name.ends_with(".dfm"),
                });
                self.project_model.refresh(&mut ui[self.project]);
                let message = format!("Added {name} to the project");
                self.log_message(ui, "Hint", &message, &name, "1");
                ui[self.status].set_text(3, &message);
            }
            FileDialogResult::Open { path, .. } => match self.files.read(&path) {
                Ok(text) => {
                    ui[self.code_cpp].set_text(text);
                    let message = format!("Opened {path}");
                    self.log_message(ui, "Open", &message, &path, "1");
                    ui[self.status].set_text(3, &message);
                }
                Err(error) => {
                    ui[self.status].set_text(3, format!("Cannot read {path}: {error}"));
                }
            },
            FileDialogResult::Save { path, .. } => {
                let text = ui[self.code_cpp].text().to_owned();
                match self.files.write(&path, &text) {
                    Ok(()) => {
                        let message = format!("Saved {path}");
                        self.log_message(ui, "Save", &message, &path, "1");
                        ui[self.status].set_text(3, &message);
                    }
                    Err(error) => {
                        ui[self.status].set_text(3, format!("Cannot save {path}: {error}"));
                    }
                }
            }
            FileDialogResult::Canceled => {
                ui[self.status].set_text(3, "File dialog canceled");
            }
            FileDialogResult::Failed { message } => {
                ui[self.status].set_text(3, &message);
            }
            _ => {}
        }
    }

    fn log_message(&mut self, ui: &mut Ui<Msg>, kind: &str, text: &str, file: &str, line: &str) {
        self.output.push([
            kind.to_owned(),
            text.to_owned(),
            file.to_owned(),
            line.to_owned(),
        ]);
        self.message_targets.push(None);
        self.grep_targets.push(None);
        self.refresh_messages(ui);
    }

    /// Rebuilds the Messages ListView from `output`.
    fn refresh_messages(&mut self, ui: &mut Ui<Msg>) {
        let items: Vec<ListItem> = self
            .output
            .iter()
            .map(|[kind, text, _file, _line]| {
                let tag = if kind.starts_with('[') {
                    kind.clone()
                } else {
                    format!("[{kind}]")
                };
                ListItem::new(format!("{tag} {text}"))
            })
            .collect();
        ui[self.messages].set_items(items);
    }

    /// Opens File → New Items unless it is already up.
    fn open_new_items(&mut self, ui: &mut Ui<Msg>) {
        if let Some(dialog) = &self.new_items
            && ui.form_rect(dialog.form()).is_some()
        {
            return;
        }
        self.new_items = Some(NewItemsDialog::show(ui, self.form));
    }

    /// Opens Project → Options unless it is already up.
    fn open_project_options(&mut self, ui: &mut Ui<Msg>) {
        if let Some(dialog) = &self.project_options
            && ui.form_rect(dialog.form()).is_some()
        {
            return;
        }
        self.project_options = Some(ProjectOptionsDialog::show(
            ui,
            self.form,
            &self.project_state,
        ));
    }

    /// Opens Tools → Environment Options on the Editor page unless it is already up.
    fn open_editor_options(&mut self, ui: &mut Ui<Msg>) {
        if let Some(dialog) = &self.editor_options
            && ui.form_rect(dialog.form()).is_some()
        {
            return;
        }
        self.editor_options = Some(EnvironmentOptionsDialog::show(
            ui,
            self.form,
            &self.editor_state,
            self.mono_font.clone(),
        ));
    }

    /// Applies the pending editor face, gutter and element colors to both live code panes.
    fn apply_editor_options(
        &mut self,
        ui: &mut Ui<Msg>,
        state: EditorOptionsState,
        font: Option<Font>,
    ) {
        self.editor_state = state.clone();
        for handle in [self.code_cpp, self.code_h] {
            if let Some(memo) = ui.get(handle) {
                if let Some(font) = &font {
                    memo.set_font(font.clone());
                }
                memo.set_font_size(state.font_size);
                memo.set_line_numbers(state.gutter);
                memo.set_highlighter(Some(env_options::highlighter(&state)));
            }
        }
        ui[self.status].set_text(3, "Editor options applied");
    }

    /// Runs an object-repository item: design items add a document tab, code items add a
    /// `UnitN.cpp`/`UnitN.h` pair, and the wizards only report a status line.
    fn run_new_item(&mut self, item: new_items::Item, ui: &mut Ui<Msg>) {
        match item.kind {
            ItemKind::Form | ItemKind::Frame => self.add_form_document(item.kind, ui),
            ItemKind::DataModule => self.add_data_module(ui),
            ItemKind::Unit | ItemKind::Thread => self.add_unit_document(item.kind, ui),
            _ => {
                let text = format!("{}: the demo does not build this item", item.description);
                self.log_message(ui, "Hint", &text, "Project1", "1");
                ui[self.status].set_text(3, &text);
            }
        }
    }

    fn add_unit_document(&mut self, kind: ItemKind, ui: &mut Ui<Msg>) {
        let number = self.next_unit;
        self.next_unit += 1;
        let cpp = format!("Unit{number}.cpp");
        let header = format!("Unit{number}.h");
        let cpp_id = format!("unit{number}cpp");
        let header_id = format!("unit{number}h");
        let source = format!(
            "//---------------------------------------------------------------------------\r\n\
             #include <vcl.h>\r\n\
             #pragma hdrstop\r\n\
             #include \"{header}\"\r\n\
             //---------------------------------------------------------------------------\r\n\
             #pragma package(smart_init)\r\n\
             \r\n\
             // {kind:?} created from the Object Repository.\r\n"
        );
        let (cpp_doc, cpp_page) = ui.dock_document(
            self.dock,
            DockPanel::new(cpp.clone()).id(cpp_id.clone()),
            Panel::new().bevel_outer(Bevel::None),
        );
        let mut cpp_editor = Memo::new(source)
            .align(Align::Client)
            .word_wrap(false)
            .with_scroll_bars(ScrollBars::Both)
            .want_tab(true)
            .highlighter(cpp_highlighter);
        if let Some(font) = &self.mono_font {
            cpp_editor = cpp_editor.font(font.clone()).font_size(10);
        }
        let cpp_memo = ui.add(cpp_page, cpp_editor);

        let (header_doc, header_page) = ui.dock_document(
            self.dock,
            DockPanel::new(header.clone()).id(header_id.clone()),
            Panel::new().bevel_outer(Bevel::None),
        );
        let mut header_editor = Memo::new(format!(
            "//---------------------------------------------------------------------------\r\n\
             #ifndef {header_id}_H\r\n\
             #define {header_id}_H\r\n\
             //---------------------------------------------------------------------------\r\n\
             #endif\r\n"
        ))
        .align(Align::Client)
        .word_wrap(false)
        .with_scroll_bars(ScrollBars::Both)
        .want_tab(true)
        .highlighter(cpp_highlighter);
        if let Some(font) = &self.mono_font {
            header_editor = header_editor.font(font.clone()).font_size(10);
        }
        let header_memo = ui.add(header_page, header_editor);
        self.search_docs.push(SearchDoc {
            name: cpp.clone(),
            id: cpp_id,
            memo: cpp_memo,
            doc: cpp_doc,
        });
        self.search_docs.push(SearchDoc {
            name: header.clone(),
            id: header_id,
            memo: header_memo,
            doc: header_doc,
        });

        self.project_model.add_unit(ProjectUnit {
            number,
            cpp: cpp.clone(),
            header: header.clone(),
            form: String::new(),
            cpp_key: format!("unit{number}cpp"),
            header_key: format!("unit{number}h"),
            form_key: format!("unit{number}form"),
            cpp_doc,
            header_doc,
            form_doc: None,
            path: format!("/Documents/Projects/{cpp}"),
            modified: false,
        });
        self.project_model.refresh(&mut ui[self.project]);
        self.created_docs.push(cpp_doc);
        self.created_docs.push(header_doc);
        ui.activate_panel(cpp_doc);
        let text = format!("Created {cpp} and {header} ({})", kind.description());
        self.log_message(ui, "Hint", &text, &cpp, "1");
        ui[self.status].set_text(3, &text);
    }

    /// File → New Data Module: Unit2's DataModule2 design surface (a white form with CB5
    /// non-visual component glyphs and their captions), its own document tab and a Project
    /// Manager entry under Unit2.cpp.
    fn add_data_module(&mut self, ui: &mut Ui<Msg>) {
        if let Some(panel) = self.data_module {
            ui.show_panel(panel);
            ui.activate_panel(panel);
            ui[self.status].set_text(3, "DataModule2");
            return;
        }
        self.add_unit_document(ItemKind::DataModule, ui);
        let (doc, scroll) = ui.dock_document(
            self.dock,
            DockPanel::new("DataModule2").id("datamodule2"),
            ScrollBox::new().fill_viewport(true),
        );
        let surface = ui.add(
            scroll,
            DesignSurface::new()
                .auto_size(true)
                .form_caption("DataModule2")
                .form_size(280, 160)
                .with_grid(Some(8))
                .snap(true)
                .guides(false)
                .keyboard_style(DesignKeyboard::Vcl)
                .handle_style(bevel::HandleStyle::Solid)
                .with_form_color(Some(data_access::data_module_color()))
                .on_event(|_| Msg::Status("DataModule2")),
        );
        ui[surface].set_items(data_access::data_module_items(&self.images));
        if let Some(unit) = self.project_model.units.last_mut() {
            unit.form = "DataModule2".to_owned();
            unit.form_key = "datamodule2".to_owned();
            unit.form_doc = Some(doc);
        }
        self.project_model.refresh(&mut ui[self.project]);
        self.data_module = Some(doc);
        ui.activate_panel(doc);
        let text = "Created DataModule2 in Unit2".to_owned();
        self.log_message(ui, "Hint", &text, "Unit2.cpp", "1");
        ui[self.status].set_text(3, &text);
    }

    fn add_form_document(&mut self, kind: ItemKind, ui: &mut Ui<Msg>) {
        let number = self.next_form;
        self.next_form += 1;
        let caption = match kind {
            ItemKind::Frame => format!("Frame{number}"),
            _ => format!("Form{number}"),
        };
        let id = format!("newform{number}");
        let (doc, scroll) = ui.dock_document(
            self.dock,
            DockPanel::new(caption.clone()).id(id),
            ScrollBox::new().fill_viewport(true),
        );
        ui.add(
            scroll,
            DesignSurface::new()
                .auto_size(true)
                .form_caption(caption.clone())
                .form_size(560, 360)
                .with_grid(Some(8))
                .snap(true)
                .guides(false)
                .keyboard_style(DesignKeyboard::Vcl)
                .handle_style(bevel::HandleStyle::Solid)
                .on_event(Msg::Design),
        );
        self.project_model.add_file(ProjectFile {
            name: format!("{caption}.dfm"),
            key: format!("newform{number}"),
            path: format!("/Documents/Projects/{caption}.dfm"),
            doc: Some(doc),
            modified: false,
            form: true,
        });
        self.project_model.refresh(&mut ui[self.project]);
        self.created_docs.push(doc);
        ui.activate_panel(doc);
        let text = format!("Created {caption} ({})", kind.description());
        self.log_message(ui, "Hint", &text, "Project1", "1");
        ui[self.status].set_text(3, &text);
    }

    /// Pushes the component model into the design surface: the form's caption and size, one
    /// item per component (a live widget for a control, a glyph for a non-visual component),
    /// the selection and the armed palette tool.
    fn sync_design(&self, ui: &mut Ui<Msg>) {
        let Some(form) = self.components.first() else {
            return;
        };
        let has_menu = self
            .components
            .iter()
            .any(|component| component.kind == Kind::MainMenu);
        let bar_height = if has_menu && !self.menu_items.is_empty() {
            ui.menu_bar_height()
        } else {
            0
        };
        ui[self.surface].set_menu_bar_height(bar_height);
        ui[self.surface].set_menu_display_only(true);
        let origin = ui[self.surface].form_client_origin();
        let families = ui.font_families();
        let mut items = Vec::new();
        for component in self.components.iter().skip(1) {
            let rect = Rect::from_origin_size(
                Point::new(origin.x + component.left, origin.y + component.top),
                component.rect().size(),
            );
            let caption = component.display_caption();
            let font = families
                .iter()
                .find(|family| family.name == component.font_name)
                .map(|family| family.font.clone());
            let size = u16::try_from(component.font_size.clamp(1, 1638)).ok();
            let item = match component.kind {
                Kind::Form => continue,
                Kind::Button => {
                    let mut widget = Button::new(caption).enabled(component.enabled);
                    if let Some(font) = &font {
                        widget = widget.font(font.clone());
                    }
                    if let Some(size) = size {
                        widget = widget.font_size(size);
                    }
                    DesignItem::control(component.id, rect, widget)
                }
                Kind::Edit => {
                    let mut widget = Edit::new(caption).enabled(component.enabled);
                    if let Some(font) = &font {
                        widget = widget.font(font.clone());
                    }
                    if let Some(size) = size {
                        widget = widget.font_size(size);
                    }
                    DesignItem::control(component.id, rect, widget)
                }
                Kind::Label => {
                    let mut widget = Label::new(caption).enabled(component.enabled);
                    if let Some(font) = &font {
                        widget = widget.font(font.clone());
                    }
                    if let Some(size) = size {
                        widget = widget.font_size(size);
                    }
                    DesignItem::control(component.id, rect, widget)
                }
                Kind::CheckBox => {
                    let mut widget = CheckBox::new(caption).enabled(component.enabled);
                    if let Some(font) = &font {
                        widget = widget.font(font.clone());
                    }
                    if let Some(size) = size {
                        widget = widget.font_size(size);
                    }
                    DesignItem::control(component.id, rect, widget)
                }
                Kind::DBGrid => DesignItem::control(
                    component.id,
                    rect,
                    self.data
                        .grid()
                        .bounds(0, 0, component.width, component.height),
                ),
                Kind::DBNavigator => {
                    DesignItem::control(component.id, rect, self.data.navigator(&self.images))
                }
                Kind::DBEdit => DesignItem::control(
                    component.id,
                    rect,
                    Edit::new(self.data.current_field(&component.data_field))
                        .enabled(component.enabled),
                ),
                Kind::DBText => DesignItem::control(
                    component.id,
                    rect,
                    Label::new(self.data.current_field(&component.data_field))
                        .enabled(component.enabled),
                ),
                Kind::Timer
                | Kind::MainMenu
                | Kind::ImageList
                | Kind::ActionList
                | Kind::Table
                | Kind::Query
                | Kind::DataSource => {
                    let mut item =
                        DesignItem::component(component.id, rect, component.name.clone());
                    let glyph = match component.kind {
                        Kind::MainMenu => self.menu_glyph.clone(),
                        Kind::ImageList => self.image_list_glyph.clone(),
                        Kind::ActionList => self.action_list_glyph.clone(),
                        Kind::Table | Kind::Query | Kind::DataSource => {
                            data_access::glyph_for(component.kind)
                                .and_then(|glyph| self.images.get(glyph))
                                .cloned()
                        }
                        _ => self.timer_glyph.clone(),
                    };
                    if let Some(glyph) = glyph {
                        item = item.image(glyph);
                    }
                    item
                }
            };
            items.push(item);
        }
        ui[self.surface].set_form_caption(form.display_caption());
        ui[self.surface].set_form_size(form.width, form.height);
        ui[self.surface].set_form_color(Some(form.color));
        ui[self.surface].set_items(items);
        if self
            .components
            .iter()
            .any(|component| component.kind == Kind::MainMenu)
        {
            ui[self.surface].set_menu(build_menu(&self.menu_items));
            ui[self.surface].set_menu_state(self.menu_open.clone(), self.menu_selection.clone());
            if let Some(preview) = self.menu_preview {
                ui[preview].set_menu(build_menu(&self.menu_items));
                ui[preview].set_state(self.menu_open.clone(), self.menu_selection.clone());
            }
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

    /// The model before a change, for the demo's undo stack.
    fn snapshot(&self, ui: &Ui<Msg>) -> Snapshot {
        Snapshot {
            components: self.components.clone(),
            selected: self
                .components
                .get(self.selected)
                .map_or(0, |component| component.id),
            header: ui[self.code_h].text().to_owned(),
        }
    }

    fn push_undo(&mut self, ui: &mut Ui<Msg>) {
        self.undo.push(self.snapshot(ui));
        self.redo.clear();
        self.refresh_edit_menu(ui);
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

    /// Changes from the surface carry the designed form's client coordinates.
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
        ui[self.status].set_text(3, format!("{action} {name}"));
        log::info!(target: "ide", "{action} {name}");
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
        self.refresh_edit_menu(ui);
        if self.selected == 0 {
            ui[self.status].set_text(3, "Selected: Form1");
        } else if self.selection.len() > 1 {
            ui[self.status].set_text(3, format!("{} components selected", self.selection.len()));
        } else {
            let name = self.components[self.selected].name.clone();
            ui[self.status].set_text(3, format!("Selected: {name}"));
        }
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
        for name in &names {
            self.remove_declaration(ui, name);
        }
        self.components
            .retain(|component| component.kind == Kind::Form || !ids.contains(&component.id));
        self.selection.clear();
        self.selected = 0;
        self.editors.selected_action = None;
        self.sync_design(ui);
        self.refresh_inspector(ui);
        self.refresh_edit_menu(ui);
        let what = names.join(", ");
        ui[self.status].set_text(3, format!("Deleted {what}"));
        log::info!(target: "ide", "Deleted {what}");
    }

    /// The next free `Button1`-style name for a kind.
    fn next_name(&self, kind: Kind) -> String {
        let base = match kind {
            Kind::MainMenu => "MainMenu",
            Kind::ImageList => "ImageList",
            Kind::ActionList => "ActionList",
            Kind::Table => "Table",
            Kind::Query => "Query",
            Kind::DataSource => "DataSource",
            Kind::DBGrid => "DBGrid",
            Kind::DBNavigator => "DBNavigator",
            Kind::DBEdit => "DBEdit",
            Kind::DBText => "DBText",
            _ => Component::type_name(kind),
        };
        let count = self
            .components
            .iter()
            .filter(|component| component.kind == kind)
            .count();
        format!("{base}{}", count + 1)
    }

    fn create_component(&mut self, ui: &mut Ui<Msg>, rect: Rect) {
        let Some(kind) = self.pending.take() else {
            return;
        };
        self.push_undo(ui);
        let name = self.next_name(kind);
        let size = if matches!(
            kind,
            Kind::Timer
                | Kind::MainMenu
                | Kind::ImageList
                | Kind::ActionList
                | Kind::Table
                | Kind::Query
                | Kind::DataSource
        ) {
            Component::default_size(kind)
        } else {
            rect.size()
        };
        let mut component = Component::new(
            kind,
            &name,
            match kind {
                Kind::Edit
                | Kind::Timer
                | Kind::MainMenu
                | Kind::ImageList
                | Kind::ActionList
                | Kind::Table
                | Kind::Query
                | Kind::DataSource => "",
                _ => &name,
            },
            rect.x.max(0),
            rect.y.max(0),
            size.width.max(8),
            size.height.max(8),
        );
        component.id = self.next_id;
        match kind {
            Kind::DataSource => component.data_set = "Table1".to_owned(),
            Kind::DBGrid | Kind::DBNavigator | Kind::DBEdit | Kind::DBText => {
                component.data_source = "DataSource1".to_owned();
                component.data_field = "CustNo".to_owned();
            }
            _ => {}
        }
        self.next_id += 1;
        let id = component.id;
        self.components.push(component);
        self.selection = vec![id];
        self.selected = self.components.len() - 1;
        self.sync_design(ui);
        self.refresh_inspector(ui);
        self.refresh_edit_menu(ui);
        self.declare_component(ui, kind, &name);
        ui[self.status].set_text(3, format!("Placed {name} on Form1"));
        log::info!(target: "ide", "Placed {name}");
        // A Shift+click keeps the palette's pick and the tool armed for repeated placement;
        // any other pick is spent, so the palette returns to the pointer.
        if ui[self.palette].sticky() {
            self.pending = Some(kind);
        } else {
            ui[self.palette].clear_pick();
        }
        self.sync_design(ui);
    }

    /// Adds the new component's declaration to the header page, as the two-way tools do.
    fn declare_component(&mut self, ui: &mut Ui<Msg>, kind: Kind, name: &str) {
        let text = ui[self.code_h].text().to_owned();
        let line = format!("    {}* {};", Component::type_name(kind), name);
        let new = match text.rfind("};") {
            Some(at) => {
                let (before, after) = text.split_at(at);
                format!("{before}{line}\n{after}")
            }
            None => format!("{text}\n{line}"),
        };
        ui[self.code_h].set_text(new);
    }

    fn remove_declaration(&mut self, ui: &mut Ui<Msg>, name: &str) {
        let text = ui[self.code_h].text().to_owned();
        let needle = format!("* {name};");
        if !text.lines().any(|line| line.contains(&needle)) {
            return;
        }
        let new: Vec<&str> = text
            .lines()
            .filter(|line| !line.contains(&needle))
            .collect();
        ui[self.code_h].set_text(new.join("\r\n"));
    }

    fn restore(&mut self, ui: &mut Ui<Msg>, snapshot: Snapshot) {
        self.components = snapshot.components;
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
        ui[self.code_h].set_text(snapshot.header);
        self.sync_design(ui);
        self.refresh_inspector(ui);
        self.refresh_edit_menu(ui);
    }

    fn undo(&mut self, ui: &mut Ui<Msg>) {
        let Some(previous) = self.undo.pop() else {
            return;
        };
        let current = self.snapshot(ui);
        self.redo.push(current);
        self.restore(ui, previous);
        ui[self.status].set_text(3, "Undo");
    }

    fn redo(&mut self, ui: &mut Ui<Msg>) {
        let Some(next) = self.redo.pop() else {
            return;
        };
        let current = self.snapshot(ui);
        self.undo.push(current);
        self.restore(ui, next);
        ui[self.status].set_text(3, "Redo");
    }

    fn apply_theme(&mut self, ui: &mut Ui<Msg>, choice: ThemeChoice) {
        self.theme = choice;
        let old_face = ui.scheme().button_face;
        ui.set_theme(choice.build());
        let scheme = ui.scheme().clone();
        if self
            .components
            .first()
            .is_some_and(|form| form.color == old_face)
        {
            self.components[0].color = scheme.button_face;
        }
        self.refresh_inspector(ui);
        self.sync_design(ui);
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
        let shown = !ui[self.standard_bar].is_visible();
        ui.set_band_visible(self.standard_bar, shown);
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
        ui.reset_tool_band_layout(self.bands);
        let palette = self.palette_default.clone();
        ui.apply_palette_layout(self.palette, &palette);
        self.refresh_view_checks(ui);
        ui[self.status].set_text(3, "Layout reset");
    }

    /// The tool pane `View → Float/Dock Active Pane` acts on.
    fn active_tool_panel(&self, ui: &Ui<Msg>) -> Option<Handle<DockPanel>> {
        match ui[self.dock].active_panel_id()? {
            "inspector" => Some(self.inspector_panel),
            "project" => Some(self.project_panel),
            "messages" => Some(self.messages_panel),
            "watch" => Some(self.watch_panel),
            "locals" => Some(self.locals_panel),
            "stack" => Some(self.stack_panel),
            "breakpoints" => Some(self.breakpoints_panel),
            "events" => Some(self.events_panel),
            _ => None,
        }
    }

    /// A floating tool pane, for View → Dock Active Pane.
    fn floating_tool_panel(&self, ui: &Ui<Msg>) -> Option<Handle<DockPanel>> {
        for (id, panel) in [
            ("inspector", self.inspector_panel),
            ("project", self.project_panel),
            ("messages", self.messages_panel),
            ("watch", self.watch_panel),
            ("locals", self.locals_panel),
            ("stack", self.stack_panel),
            ("breakpoints", self.breakpoints_panel),
            ("events", self.events_panel),
        ] {
            if ui[self.dock].panel_state(id) == Some(bevel::DockPanelState::Floating) {
                return Some(panel);
            }
        }
        None
    }

    /// Logs the pushpin of every docked tool pane, in window pixels, for `desktop-drive`
    /// (docs/testing.md): with `BEVEL_DOCK_PIN=1` the driver clicks the pin's real center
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

/// Every docked left pane's pushpin center, in window logical pixels. The active pane of the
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
                "theme fonts not found ({}); falling back to MS Sans Serif (crates/bevel-fonts/fonts)",
                missing_fonts.join(", ")
            );
        }
        let theme = initial_theme();
        ui.set_theme(theme.build());
        let images = glyphs::images();
        let scheme = ui.scheme().clone();

        let mut form = ui
            .form()
            .caption("Bevel Studio - Project1")
            .icon(app_icons::ide())
            .size(WINDOW.0, WINDOW.1)
            .menu(main_menu(theme))
            .on_context_menu(Msg::ContextMenu)
            .on_close(Msg::Exit);

        // The C++Builder-style top-left band area: Standard, View, Debug and Custom on one
        // row. Adjacent bands and the host's row background continue the same 2002 toolbar
        // pixels, so the default frame is unchanged from the single toolbar.
        let bands = form.add(
            ToolBand::new()
                .align(Align::Top)
                .images(images.clone())
                .on_layout_change(Msg::ToolBandLayoutChanged)
                .on_customize(Msg::CustomizeToolBands)
                .command(
                    ToolBandCommand::new("new-unit", "New Unit", "Standard").image(icon::NEW),
                    || {
                        ToolButton::new("New Unit")
                            .image(icon::NEW)
                            .on_click(Msg::NewUnit)
                    },
                )
                .command(
                    ToolBandCommand::new("open", "Open", "Standard").image(icon::OPEN),
                    || {
                        ToolButton::new("Open")
                            .image(icon::OPEN)
                            .on_click(Msg::Status("Open"))
                    },
                )
                .command(
                    ToolBandCommand::new("save", "Save", "Standard").image(icon::SAVE),
                    || {
                        ToolButton::new("Save")
                            .image(icon::SAVE)
                            .on_click(Msg::Save)
                    },
                )
                .command(
                    ToolBandCommand::new("cut", "Cut", "Standard").image(icon::CUT),
                    || {
                        ToolButton::new("Cut")
                            .image(icon::CUT)
                            .on_click(Msg::Status("Cut"))
                    },
                )
                .command(
                    ToolBandCommand::new("copy", "Copy", "Standard").image(icon::COPY),
                    || {
                        ToolButton::new("Copy")
                            .image(icon::COPY)
                            .on_click(Msg::Status("Copy"))
                    },
                )
                .command(
                    ToolBandCommand::new("paste", "Paste", "Standard").image(icon::PASTE),
                    || {
                        ToolButton::new("Paste")
                            .image(icon::PASTE)
                            .on_click(Msg::Status("Paste"))
                    },
                )
                .command(
                    ToolBandCommand::new("undo", "Undo", "Standard").image(icon::UNDO),
                    || {
                        ToolButton::new("Undo")
                            .image(icon::UNDO)
                            .on_click(Msg::Status("Undo"))
                    },
                )
                .command(
                    ToolBandCommand::new("redo", "Redo", "Standard").image(icon::REDO),
                    || {
                        ToolButton::new("Redo")
                            .image(icon::REDO)
                            .on_click(Msg::Status("Redo"))
                    },
                )
                .command(
                    ToolBandCommand::new("run", "Run", "Debug").image(icon::RUN),
                    || ToolButton::new("Run").image(icon::RUN).on_click(Msg::Run),
                )
                .command(
                    ToolBandCommand::new("pause", "Pause", "Debug").image(icon::PAUSE),
                    || {
                        ToolButton::new("Pause")
                            .image(icon::PAUSE)
                            .on_click(Msg::Pause)
                    },
                )
                .command(
                    ToolBandCommand::new("step-over", "Step Over", "Debug").image(icon::STEP),
                    || {
                        ToolButton::new("Step Over")
                            .image(icon::STEP)
                            .on_click(Msg::Step)
                    },
                )
                .command(
                    ToolBandCommand::new("stop", "Stop", "Debug").image(icon::STOP),
                    || {
                        ToolButton::new("Stop")
                            .image(icon::STOP)
                            .on_click(Msg::Stop)
                    },
                )
                .command(
                    ToolBandCommand::new("toggle-form", "Toggle Form/Unit", "View")
                        .image(icon::FORM),
                    || {
                        ToolButton::new("Toggle Form/Unit")
                            .image(icon::FORM)
                            .on_click(Msg::Status("Toggle Form/Unit"))
                    },
                )
                .command(
                    ToolBandCommand::new("view-unit", "View Unit", "View").image(icon::UNIT),
                    || {
                        ToolButton::new("View Unit")
                            .image(icon::UNIT)
                            .on_click(Msg::Status("View Unit"))
                    },
                )
                .command(
                    ToolBandCommand::new("view-object", "View Object", "View").image(icon::OBJECT),
                    || {
                        ToolButton::new("View Object")
                            .image(icon::OBJECT)
                            .on_click(Msg::Status("View Object"))
                    },
                ),
        );
        let standard_bar = form.add_to(
            bands,
            ToolBar::new()
                .band("standard", "Standard")
                .band_row(0)
                .with_images(images.clone())
                .button(
                    ToolButton::new("New Unit")
                        .image(icon::NEW)
                        .on_click(Msg::NewUnit),
                )
                .button(
                    ToolButton::new("Open")
                        .image(icon::OPEN)
                        .on_click(Msg::Status("Open")),
                )
                .button(
                    ToolButton::new("Save")
                        .image(icon::SAVE)
                        .on_click(Msg::Save),
                )
                .button(
                    ToolButton::new("Save All")
                        .image(icon::SAVE_ALL)
                        .on_click(Msg::Status("Save All")),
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
                        .enabled(false)
                        .on_click(Msg::Status("Undo")),
                )
                .button(
                    ToolButton::new("Redo")
                        .image(icon::REDO)
                        .enabled(false)
                        .on_click(Msg::Status("Redo")),
                ),
        );
        let debug_bar = form.add_to(
            bands,
            ToolBar::new()
                .band("debug", "Debug")
                .band_row(0)
                .with_images(images.clone())
                .button(ToolButton::separator())
                .button(ToolButton::new("Run").image(icon::RUN).on_click(Msg::Run))
                .button(
                    ToolButton::new("Pause")
                        .image(icon::PAUSE)
                        .enabled(false)
                        .on_click(Msg::Pause),
                )
                .button(
                    ToolButton::new("Step Over")
                        .image(icon::STEP)
                        .on_click(Msg::Step),
                )
                .button(
                    ToolButton::new("Stop")
                        .image(icon::STOP)
                        .enabled(false)
                        .on_click(Msg::Stop),
                ),
        );
        let view_bar = form.add_to(
            bands,
            ToolBar::new()
                .band("view", "View")
                .band_row(0)
                .with_images(images.clone())
                .button(ToolButton::separator())
                .button(
                    ToolButton::new("Toggle Form/Unit")
                        .image(icon::FORM)
                        .on_click(Msg::Status("Toggle Form/Unit")),
                )
                .button(
                    ToolButton::new("View Unit")
                        .image(icon::UNIT)
                        .on_click(Msg::Status("View Unit")),
                )
                .button(
                    ToolButton::new("View Object")
                        .image(icon::OBJECT)
                        .on_click(Msg::Status("View Object")),
                ),
        );
        let custom_bar = form.add_to(
            bands,
            ToolBar::new()
                .band("custom", "Custom")
                .band_row(0)
                .with_images(images.clone()),
        );

        // The component palette: C++Builder 5's tabbed strip of flat component buttons.
        let palette = form.add(
            ComponentPalette::new()
                .align(Align::Top)
                .bounds(0, 0, 0, 64)
                .pointer_image(icon::POINTER)
                .pointer_style(bevel::PointerStyle::Flat)
                .with_images(images.clone())
                .pages(palette_pages())
                .on_pick(Msg::PalettePick)
                .on_clear(Msg::PaletteCleared)
                .on_properties(Msg::ShowPaletteProperties)
                .on_hide(Msg::PaletteHidden)
                .on_changed(Msg::PaletteLayoutChanged),
        );

        let status = form.add(
            StatusBar::new()
                .panel(StatusPanel::new("Ln 8, Col 1").width(96))
                .panel(StatusPanel::new("Modified").width(68))
                .panel(StatusPanel::new("Insert").width(58))
                .panel(StatusPanel::new("Theme: Classic")),
        );

        // The docking host: the Object Inspector and Project Manager share the left tool
        // zone as bottom tabs, Messages sits at the bottom, and the designer and the two
        // source files are document tabs in the center.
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
                .on_layout_changed(Msg::DockLayoutChanged),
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

        let (project_panel, project_body) = form.ui().dock_tool(
            dock,
            DockPanel::new("Project Manager").id("project"),
            DockSide::Left,
            Panel::new().bevel_outer(Bevel::None),
        );
        form.add_to(
            project_body,
            ToolBar::new()
                .flat(true)
                .align(Align::Top)
                .with_images(images.clone())
                .button(
                    ToolButton::new("New")
                        .image(icon::NEW)
                        .hint("New unit")
                        .on_click(Msg::NewUnit),
                )
                .button(
                    ToolButton::new("Remove")
                        .image(icon::CUT)
                        .hint("Remove File...")
                        .on_click(Msg::ProjectMenu(
                            ProjectCommand::RemoveDialog,
                            String::new(),
                        )),
                )
                .button(
                    ToolButton::new("Activate")
                        .image(icon::OPEN)
                        .hint("Open the selected item")
                        .on_click(Msg::ProjectMenu(ProjectCommand::Open, String::new())),
                ),
        );
        form.add_to(
            project_body,
            Label::new("&Target:")
                .bounds(4, 30, 42, 15)
                .align(Align::Top),
        );
        form.add_to(
            project_body,
            ComboBox::new()
                .style(ComboStyle::DropDownList)
                .items(["Project1.exe"])
                .with_selected(0)
                .bounds(46, 28, 140, 21)
                .align(Align::Top)
                .on_change(|_| Msg::Status("Project target")),
        );
        let project = form.add_to(
            project_body,
            TreeView::new()
                .with_images(images.clone())
                .align(Align::Client)
                .editable_labels(true)
                .on_change(Msg::Project)
                .on_label_edit(Msg::ProjectRenamed),
        );

        // C++Builder's Code Explorer: a left tool pane beside the editor, showing the
        // classes and their Published/Public/Private members, the file's includes and the
        // .cpp's out-of-line definitions.
        let (code_explorer_panel, code_explorer) = form.ui().dock_tool(
            dock,
            DockPanel::new("Code Explorer").id("code_explorer"),
            DockSide::Left,
            TreeView::new()
                .with_images(images.clone())
                .hide_selection(false)
                .on_change(Msg::CodeExplorer)
                .on_activate(|_| Msg::CodeExplorerActivated),
        );

        let messages_view = ListView::new()
            .row_select(true)
            .show_header(false)
            .column(Column::new("Messages").with_width(720))
            .on_activate(Msg::MessageActivated);
        let (messages_panel, messages) = form.ui().dock_tool(
            dock,
            DockPanel::new("Messages").id("messages"),
            DockSide::Bottom,
            messages_view,
        );

        // The debugger windows are ordinary bottom tool tabs: Watch List, Local Variables,
        // Call Stack, Breakpoints and Event Log, as C++Builder's debug desktop had.
        let watch_view = ListView::new()
            .column(Column::new("Expression").with_width(160))
            .column(Column::new("Value").with_width(220));
        let (watch_panel, watch_view) = form.ui().dock_tool(
            dock,
            DockPanel::new("Watch List").id("watch"),
            DockSide::Bottom,
            watch_view,
        );
        let locals_view = ListView::new()
            .column(Column::new("Name").with_width(170))
            .column(Column::new("Value").with_width(210));
        let (locals_panel, locals_view) = form.ui().dock_tool(
            dock,
            DockPanel::new("Local Variables").id("locals"),
            DockSide::Bottom,
            locals_view,
        );
        let stack_view = ListView::new()
            .column(Column::new("Function").with_width(230))
            .column(Column::new("Line").with_width(90));
        let (stack_panel, stack_view) = form.ui().dock_tool(
            dock,
            DockPanel::new("Call Stack").id("stack"),
            DockSide::Bottom,
            stack_view,
        );
        let breakpoints_grid = Grid::new()
            .column(GridColumn::new("Enabled").with_width(58).check())
            .column(GridColumn::new("Filename").with_width(110).read_only())
            .column(GridColumn::new("Line").with_width(56).read_only())
            .column(GridColumn::new("Condition").with_width(150).read_only())
            .column(GridColumn::new("Pass Count").with_width(80).read_only())
            .row_select(true)
            .on_select(|row, _| Msg::BreakpointSelected(row))
            .on_edit(|row, col, text| Msg::BreakpointEnabled(row, col == 0 && text != "False"))
            .on_activate(|row, _| Msg::BreakpointActivated(row));
        let (breakpoints_panel, breakpoints_grid) = form.ui().dock_tool(
            dock,
            DockPanel::new("Breakpoints").id("breakpoints"),
            DockSide::Bottom,
            breakpoints_grid,
        );
        let events_view = ListView::new().column(Column::new("Event").with_width(480));
        let (events_panel, events_view) = form.ui().dock_tool(
            dock,
            DockPanel::new("Event Log").id("events"),
            DockSide::Bottom,
            events_view,
        );

        let (form_doc, design_view) = form.ui().dock_document(
            dock,
            DockPanel::new("Form1").id("form"),
            ScrollBox::new().fill_viewport(true),
        );
        let surface = form.add_to(
            design_view,
            DesignSurface::new()
                .auto_size(true)
                .form_caption("Form1")
                .form_size(420, 220)
                .with_grid(Some(8))
                .snap(true)
                .guides(false)
                .keyboard_style(DesignKeyboard::Vcl)
                .handle_style(bevel::HandleStyle::Solid)
                .on_event(Msg::Design)
                .on_menu_event(Msg::Menu),
        );
        let hover_values: Arc<Mutex<Vec<(String, String)>>> = Arc::new(Mutex::new(Vec::new()));
        let (cpp_doc, cpp_page) = form.ui().dock_document(
            dock,
            DockPanel::new("Unit1.cpp").id("cpp"),
            Panel::new().bevel_outer(Bevel::None),
        );
        let hover = hover_values.clone();
        let mut editor = Memo::new(CPP_SOURCE.join("\r\n"))
            .align(Align::Client)
            .word_wrap(false)
            .mark_margin(26)
            .line_numbers(false)
            .with_tab_stops(8)
            .with_scroll_bars(ScrollBars::Both)
            .want_tab(true)
            .on_scroll(Msg::EditorScrolled)
            .on_caret(|caret| Msg::EditorCaret(0, caret))
            .on_change(|_| Msg::CodeChanged(0))
            .on_gutter_click(|line| Msg::GutterClick(0, line))
            .hover_hint(move |text, index| debug_hover(&hover, text, index))
            .highlighter(cpp_highlighter)
            .completion_style(CompletionStyle::CodeInsight)
            .completion_source(cpp_completion)
            .signature_source(cpp_signatures);
        if let Some(font) = &mono {
            editor = editor.font(font.clone()).font_size(10);
        }
        let code_cpp = form.add_to(cpp_page, editor);

        let (header_doc, header_page) = form.ui().dock_document(
            dock,
            DockPanel::new("Unit1.h").id("header"),
            Panel::new().bevel_outer(Bevel::None),
        );
        let mut editor = Memo::new(HEADER_SOURCE.join("\r\n"))
            .align(Align::Client)
            .word_wrap(false)
            .mark_margin(26)
            .line_numbers(false)
            .with_tab_stops(8)
            .with_scroll_bars(ScrollBars::Both)
            .want_tab(true)
            .on_scroll(Msg::EditorScrolled)
            .on_caret(|caret| Msg::EditorCaret(1, caret))
            .on_change(|_| Msg::CodeChanged(1))
            .on_gutter_click(|line| Msg::GutterClick(1, line))
            .hover_hint({
                let hover = hover_values.clone();
                move |text, index| debug_hover(&hover, text, index)
            })
            .highlighter(cpp_highlighter)
            .completion_style(CompletionStyle::CodeInsight)
            .completion_source(cpp_completion)
            .signature_source(cpp_signatures);
        if let Some(font) = &mono {
            editor = editor.font(font.clone()).font_size(10);
        }
        let code_h = form.add_to(header_page, editor);
        let form_id = form.id();
        for memo in [code_cpp, code_h] {
            let memos = &mut ui[memo];
            memos.set_mark_image(debug::BREAK_MARK, Some(debug::breakpoint_image()));
            memos.set_mark_image(debug::EXEC_MARK, Some(debug::execution_image()));
            memos.set_mark_image(debug::DISABLED_MARK, Some(debug::disabled_image()));
        }
        let mut components = vec![
            Component::new(Kind::Form, "Form1", "Form1", 0, 0, 560, 360).with_id(0),
            Component::new(Kind::Button, "Button1", "&OK", 16, 18, 104, 27).with_id(1),
            Component::new(Kind::Edit, "Edit1", "Design me", 16, 56, 160, 21).with_id(2),
            Component::new(Kind::Label, "Label1", "Name:", 16, 88, 90, 14).with_id(3),
            Component::new(Kind::CheckBox, "CheckBox1", "Show &grid", 16, 108, 130, 17).with_id(4),
            Component::new(Kind::Timer, "Timer1", "", 340, 176, 32, 32).with_id(5),
            Component::new(Kind::MainMenu, "MainMenu1", "", 420, 176, 32, 32).with_id(6),
            Component::new(Kind::ImageList, "ImageList1", "", 500, 176, 32, 32).with_id(7),
            Component::new(Kind::ActionList, "ActionList1", "", 340, 248, 32, 32).with_id(8),
            Component::new(Kind::Table, "Table1", "", 420, 248, 32, 32).with_id(9),
            Component::new(Kind::DataSource, "DataSource1", "", 500, 248, 32, 32).with_id(10),
            Component::new(Kind::DBGrid, "DBGrid1", "", 16, 164, 300, 150).with_id(11),
            Component::new(Kind::DBNavigator, "DBNavigator1", "", 16, 132, 250, 25).with_id(12),
            Component::new(Kind::DBEdit, "DBEdit1", "", 276, 18, 128, 21).with_id(13),
            Component::new(Kind::DBText, "DBText1", "", 276, 46, 128, 14).with_id(14),
        ];
        // A new form's Color is clBtnFace.
        components[0].color = scheme.button_face;
        components[9].data_set = String::new();
        components[10].data_set = "Table1".to_owned();
        for component in &mut components[11..=12] {
            component.data_source = "DataSource1".to_owned();
        }
        components[13].data_source = "DataSource1".to_owned();
        components[13].data_field = "CustNo".to_owned();
        components[14].data_source = "DataSource1".to_owned();
        components[14].data_field = "Company".to_owned();
        // C++Builder shows compile and link progress in its progress box, not in Messages.
        // A fresh project's pane holds only the demo's own hint.
        let output = vec![[
            "Hint".to_owned(),
            "The designer is a real DesignSurface; the editor is a live Memo.".to_owned(),
            "Unit1.cpp".to_owned(),
            "1".to_owned(),
        ]];
        let message_targets = vec![None; output.len()];
        let output_len = output.len();

        let mut ide = Ide {
            form: form_id,
            theme,
            bands,
            standard_bar,
            view_bar,
            debug_bar,
            custom_bar,
            palette,
            palette_default: default_palette_layout(),
            palette_before: None,
            dock,
            inspector_panel,
            project_panel,
            messages_panel,
            cpp_doc,
            header_doc,
            project,
            code_explorer_panel,
            code_explorer,
            header_outline: outline::Outline::default(),
            cpp_outline: outline::Outline::default(),
            outline_timer: None,
            rename_dialog: None,
            messages,
            status,
            inspector_box,
            inspector_pages,
            properties,
            events,
            color_target: None,
            surface,
            data: data_access::DataModel::new(),
            images: images.clone(),
            data_module: None,
            menu_items: Vec::new(),
            menu_selection: None,
            menu_open: Vec::new(),
            menu_item_count: 0,
            menu_glyph: images.get(icon::MENU).cloned(),
            menu_designer: None,
            menu_preview: None,
            selection: Vec::new(),
            pending: None,
            undo: Vec::new(),
            redo: Vec::new(),
            next_id: 15,
            timer_glyph: images.get(icon::TIMER).cloned(),
            image_list_glyph: images.get(icon::IMAGELIST).cloned(),
            action_list_glyph: images.get(icon::ACTIONLIST).cloned(),
            editors: comp_editors::ComponentEditors::default(),
            code_cpp,
            code_h,
            debugger: debug::Debugger::default(),
            cpu: None,
            watch_panel,
            locals_panel,
            stack_panel,
            breakpoints_panel,
            events_panel,
            watch_view,
            locals_view,
            stack_view,
            breakpoints_grid,
            events_view,
            breakpoint_selected: 0,
            watch_dialog: None,
            eval_dialog: None,
            eval_history: Vec::new(),
            inspectors: Vec::new(),
            hover_values,
            components,
            selected: 0,
            output,
            message_targets,
            grep_targets: vec![None; output_len],
            search_docs: vec![
                SearchDoc {
                    name: "Unit1.cpp".to_owned(),
                    id: "cpp".to_owned(),
                    memo: code_cpp,
                    doc: cpp_doc,
                },
                SearchDoc {
                    name: "Unit1.h".to_owned(),
                    id: "header".to_owned(),
                    memo: code_h,
                    doc: header_doc,
                },
            ],
            find_state: FindTextState::default(),
            build_diagnostics: Vec::new(),
            build_message_rows: Vec::new(),
            build_progress: None,
            build_timer: None,
            current_error: None,
            build_highlight: None,
            mono_font: mono,
            find_text: None,
            replace: None,
            file: None,
            new_items: None,
            project_state: ProjectOptionsState::default(),
            project_options: None,
            editor_state: EditorOptionsState::default(),
            editor_options: None,
            created_docs: Vec::new(),
            next_unit: 2,
            next_form: 2,
            files: MemoryFileSystem::demo(),
            project_model: ProjectModel::new(),
            remove_dialog: None,
            file_purpose: FilePurpose::Open,
        };

        // The Project Manager tree: ProjectGroup1 → Project1.exe → Unit1.cpp with the
        // header and form under it (CB5's shape).
        ide.project_model.add_unit(ProjectUnit {
            number: 1,
            cpp: "Unit1.cpp".to_owned(),
            header: "Unit1.h".to_owned(),
            form: "Form1".to_owned(),
            cpp_key: "cpp".to_owned(),
            header_key: "header".to_owned(),
            form_key: "form".to_owned(),
            cpp_doc,
            header_doc,
            form_doc: Some(form_doc),
            path: "/Documents/Projects/Unit1.cpp".to_owned(),
            modified: false,
        });
        ide.project_model.selected = Some("form".to_owned());
        ide.project_model.refresh(&mut ui[project]);

        ide.refresh_inspector(ui);
        let messages = ide.output.clone();
        ide.output.clear();
        ide.message_targets.clear();
        for [kind, text, file, line] in messages {
            ide.log_message(ui, &kind, &text, &file, &line);
        }
        ide.sync_design(ui);
        ide.refresh_edit_menu(ui);
        ide.refresh_theme_menu(ui);
        ide.sync_debug(ui);
        ide.refresh_code_explorer(ui);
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
                ui.message_dialog(
                    self.form,
                    &text,
                    "About Bevel Studio",
                    bevel::MessageIcon::Information,
                    bevel::MessageButtons::Ok,
                    |_| Msg::Status("About"),
                );
            }
            Msg::NewUnit => self.add_unit_document(ItemKind::Unit, ui),
            Msg::NewDataModule => self.add_data_module(ui),
            Msg::ShowNewItems => self.open_new_items(ui),
            Msg::ShowProjectOptions => self.open_project_options(ui),
            Msg::ProjectOptions(action) => {
                if let Some(dialog) = &mut self.project_options {
                    dialog.handle(action, ui);
                    if let Some(message) = dialog.message.take() {
                        ui[self.status].set_text(3, message);
                    }
                }
            }
            Msg::ProjectOptionsResult(result) => {
                let Some(dialog) = self.project_options.take() else {
                    return;
                };
                if result == bevel::ModalResult::Ok {
                    let state = dialog.state().clone();
                    let summary = project_options::summary(&state);
                    self.project_state = state;
                    ui[self.status].set_text(3, summary);
                }
            }
            Msg::ShowEditorOptions => self.open_editor_options(ui),
            Msg::EditorOptions(action) => {
                if let Some(dialog) = &mut self.editor_options {
                    dialog.handle(action, ui);
                }
            }
            Msg::EditorOptionsResult(result) => {
                let Some(dialog) = self.editor_options.take() else {
                    return;
                };
                if result == bevel::ModalResult::Ok {
                    let state = dialog.state().clone();
                    let font = dialog.chosen_font();
                    self.apply_editor_options(ui, state, font);
                }
            }
            Msg::NewItems(action) => {
                let Some(dialog) = &mut self.new_items else {
                    return;
                };
                match action {
                    NewItemsAction::Page(page) => dialog.set_page(page, ui),
                    NewItemsAction::Style(style) => dialog.set_style(style, ui),
                    NewItemsAction::Select(page, row) => dialog.select(page, row),
                    NewItemsAction::Activate(page, row) => {
                        if let Some(item) = dialog.item(page, row) {
                            let form = dialog.form();
                            self.run_new_item(item, ui);
                            ui.close(form);
                            self.new_items = None;
                        }
                    }
                    NewItemsAction::Context(point) => {
                        let form = dialog.form();
                        let current = dialog.view();
                        let menu = Menu::new()
                            .item(
                                MenuItem::new(new_items::view_label(ListViewStyle::LargeIcon))
                                    .radio(true)
                                    .checked(current == ListViewStyle::LargeIcon)
                                    .on_click(Msg::NewItems(NewItemsAction::Style(
                                        ListViewStyle::LargeIcon,
                                    ))),
                            )
                            .item(
                                MenuItem::new(new_items::view_label(ListViewStyle::SmallIcon))
                                    .radio(true)
                                    .checked(current == ListViewStyle::SmallIcon)
                                    .on_click(Msg::NewItems(NewItemsAction::Style(
                                        ListViewStyle::SmallIcon,
                                    ))),
                            )
                            .item(
                                MenuItem::new(new_items::view_label(ListViewStyle::List))
                                    .radio(true)
                                    .checked(current == ListViewStyle::List)
                                    .on_click(Msg::NewItems(NewItemsAction::Style(
                                        ListViewStyle::List,
                                    ))),
                            )
                            .item(
                                MenuItem::new(new_items::view_label(ListViewStyle::Report))
                                    .radio(true)
                                    .checked(current == ListViewStyle::Report)
                                    .on_click(Msg::NewItems(NewItemsAction::Style(
                                        ListViewStyle::Report,
                                    ))),
                            );
                        ui.popup_menu(form, menu, point);
                    }
                }
            }
            Msg::NewItemsResult(result) => {
                let item = self.new_items.as_ref().and_then(|dialog| dialog.selected());
                if let Some(dialog) = &self.new_items {
                    ui.close(dialog.form());
                }
                self.new_items = None;
                if result == bevel::ModalResult::Ok
                    && let Some(item) = item
                {
                    self.run_new_item(item, ui);
                }
            }
            Msg::ShowFind => self.open_find_text(0, ui),
            Msg::ShowFindInFiles => self.open_find_text(1, ui),
            Msg::FindText(action) => {
                if let Some(dialog) = &mut self.find_text {
                    dialog.handle(action, ui);
                }
                match action {
                    FindTextAction::FindNext | FindTextAction::FindInFiles => {
                        self.run_find_text(action, ui);
                    }
                    FindTextAction::Help => {
                        ui[self.status].set_text(3, "Find Text Help");
                    }
                    FindTextAction::Close => self.find_text = None,
                    FindTextAction::Page(_) | FindTextAction::Changed => {}
                }
            }
            Msg::ShowReplace => {
                if self
                    .replace
                    .as_ref()
                    .is_some_and(|dialog| ui.form_rect(dialog.form()).is_none())
                {
                    self.replace = None;
                }
                if self.replace.is_none() {
                    let selected = ui[self.code_cpp].selected_text();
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
            Msg::Replace(action) => {
                let mut dialog = self.replace.take();
                let request = dialog.as_mut().and_then(|dialog| dialog.handle(action, ui));
                if action != FindAction::Close {
                    self.replace = dialog;
                } else {
                    self.replace = None;
                }
                if let Some(request) = request {
                    self.replace_request(request, action, ui);
                }
            }
            Msg::ShowOpen => {
                self.file_purpose = FilePurpose::Open;
                self.show_file_dialog(false, ui);
            }
            Msg::ShowSaveAs => {
                self.file_purpose = FilePurpose::SaveAs;
                self.show_file_dialog(true, ui);
            }
            Msg::FileDialog(action) => {
                if let Some(dialog) = &mut self.file {
                    dialog.handle(action, ui);
                }
            }
            Msg::FileResult(result) => {
                if let Some(dialog) = self.file.take()
                    && let Some(form) = dialog.form()
                {
                    ui.close(form);
                }
                self.file_result(result, ui);
            }
            Msg::Save => {
                ui.set_dirty(self.cpp_doc, false);
                ui.set_dirty(self.header_doc, false);
                self.log_message(ui, "Hint", "Saved Unit1.cpp and Unit1.h.", "Unit1.cpp", "1");
                ui[self.status].set_text(3, "Saved");
            }
            Msg::Run => {
                // Running from the form designer shows the live data form, as CB5 ran the
                // designed form. Running from a code page keeps the simulated debugger.
                if ui[self.dock].active_document_id() == Some("form") {
                    if let Some(running) = self.data.running.take() {
                        ui.close(running.form);
                    }
                    let running =
                        data_access::show_runtime(ui, &self.data, self.form, &self.images);
                    self.data.running = Some(running);
                    self.data.sync_running(ui);
                    self.sync_design(ui);
                }
                let title = self.project_state.title.clone();
                self.debugger
                    .events
                    .push(format!("{title}.exe is running."));
                let stopped = self.debugger.run();
                self.sync_debug(ui);
                if stopped {
                    let line = self.debugger.current_line().map_or(1, |line| line + 1);
                    self.log_message(
                        ui,
                        "Run",
                        &format!("Breakpoint hit at Unit1.cpp({line})."),
                        "Unit1.cpp",
                        &line.to_string(),
                    );
                    ui[self.status].set_text(3, format!("Stopped at Unit1.cpp({line})"));
                } else {
                    self.log_message(ui, "Run", "Program complete.", &title, "1");
                    ui[self.status].set_text(3, format!("{title} exited with code 0"));
                }
            }
            Msg::Pause => {
                if self.debugger.is_stopped() {
                    self.log_message(ui, "Run", "Paused.", "Unit1.cpp", "1");
                    ui[self.status].set_text(3, "Paused");
                } else {
                    ui[self.status].set_text(3, "Nothing to pause");
                }
            }
            Msg::Step => {
                if self.debugger.is_stopped() || !self.debugger.is_debugging() {
                    self.debugger.step_over();
                    self.sync_debug(ui);
                    let line = self.debugger.current_line().map_or(1, |line| line + 1);
                    self.log_message(
                        ui,
                        "Run",
                        &format!("Stepped to Unit1.cpp({line})."),
                        "Unit1.cpp",
                        &line.to_string(),
                    );
                    ui[self.status].set_text(3, format!("Stepped to Unit1.cpp({line})"));
                }
            }
            Msg::StepInto => {
                if self.debugger.is_stopped() || !self.debugger.is_debugging() {
                    self.debugger.step_into();
                    self.sync_debug(ui);
                    let line = self.debugger.current_line().map_or(1, |line| line + 1);
                    self.log_message(
                        ui,
                        "Run",
                        &format!("Traced to Unit1.cpp({line})."),
                        "Unit1.cpp",
                        &line.to_string(),
                    );
                    ui[self.status].set_text(3, format!("Traced to Unit1.cpp({line})"));
                }
            }
            Msg::Stop => {
                self.debugger.reset();
                self.sync_debug(ui);
                self.log_message(ui, "Run", "Program reset.", "Project1", "1");
                ui[self.status].set_text(3, "Program reset");
            }
            Msg::ShowCpu => {
                cpu_view::open(
                    ui,
                    &mut self.cpu,
                    self.form,
                    self.mono_font.as_ref(),
                    &self.debugger,
                );
                ui[self.status].set_text(3, "CPU");
            }
            Msg::CpuContext(point) => {
                let Some(cpu) = &self.cpu else {
                    return;
                };
                let Some(pane) = cpu.pane_at(ui, point) else {
                    return;
                };
                if let Some(menu) = cpu_view::CpuWindow::menu(pane) {
                    ui.popup_menu(cpu.form, menu, point);
                }
            }
            Msg::CpuCommand(command) => {
                let Some(window) = &mut self.cpu else {
                    return;
                };
                let (changed, status) = cpu_view::apply(ui, window, &mut self.debugger, command);
                if let Some(status) = status {
                    ui[self.status].set_text(3, status);
                }
                if changed {
                    self.sync_debug(ui);
                }
            }
            Msg::CpuGotoResult(result) => {
                if let Some(cpu) = &mut self.cpu {
                    cpu.goto_result(ui, result, &self.debugger);
                }
            }
            Msg::CpuChangeResult(result) => {
                if let Some(cpu) = &mut self.cpu {
                    cpu.change_result(ui, result, &self.debugger);
                }
            }
            Msg::CpuClosed => self.cpu = None,
            Msg::ToggleBreakpoint => self.toggle_breakpoint_at_caret(ui),
            Msg::GutterClick(source, line) => {
                self.toggle_breakpoint(ui, source, line);
            }
            Msg::AddWatch => self.open_watch(ui),
            Msg::ShowEvaluate => self.open_evaluate(ui),
            Msg::EvalAction(action) => self.eval_action(action, ui),
            Msg::ShowInspect => {
                let expression = self.current_expression(ui);
                self.open_inspector(ui, &expression);
            }
            Msg::InspectorClosed(path) => self.inspector_closed(&path, ui),
            Msg::InspectRow(form, page, row) => {
                let object = self
                    .inspectors
                    .iter()
                    .find(|window| window.form == form)
                    .and_then(|window| window.object_at(page, row).map(str::to_owned));
                if let Some(path) = object {
                    self.open_inspector(ui, &path);
                }
            }
            Msg::WatchResult(result) => {
                let Some(dialog) = self.watch_dialog.take() else {
                    return;
                };
                if result == bevel::ModalResult::Ok {
                    let text = ui[dialog.edit].text().to_owned();
                    self.debugger.add_watch(text);
                    self.sync_debug(ui);
                }
                ui.close(dialog.form);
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
                let (source, line) = (bp.source, bp.line);
                self.breakpoint_selected = index;
                self.jump_to_breakpoint(ui, source, line);
            }
            Msg::ToggleToolbar => self.toggle_toolbar(ui),
            Msg::TogglePalette => self.toggle_palette(ui),
            Msg::ToggleInspector => self.toggle_inspector(ui),
            Msg::ToggleProject => self.toggle_project(ui),
            Msg::ToggleMessages => self.toggle_messages(ui),
            Msg::Make => self.start_build(ui),
            Msg::BuildTick => {
                let Some(mut progress) = self.build_progress.take() else {
                    if let Some(timer) = self.build_timer.take() {
                        ui.kill_timer(timer);
                    }
                    return;
                };
                let total = progress.total_lines.max(1);
                let step = (total / 4).max(1);
                let next = (progress.progress_line + step).min(total);
                progress.progress_line = next;
                let warnings = self
                    .build_diagnostics
                    .iter()
                    .filter(|item| item.severity == Severity::Warning && item.line <= next)
                    .count();
                let errors = self
                    .build_diagnostics
                    .iter()
                    .filter(|item| item.severity == Severity::Error && item.line <= next)
                    .count();
                progress.advance(ui, next, 0, warnings, errors);
                if next < total {
                    self.build_progress = Some(progress);
                    return;
                }
                let warnings = self
                    .build_diagnostics
                    .iter()
                    .filter(|item| item.severity == Severity::Warning)
                    .count();
                let errors = self
                    .build_diagnostics
                    .iter()
                    .filter(|item| item.severity == Severity::Error)
                    .count();
                progress.finish(ui, 0, warnings, errors);
                self.finish_build(ui);
                if let Some(timer) = self.build_timer.take() {
                    ui.kill_timer(timer);
                }
                if errors == 0 {
                    ui.close(progress.form);
                    self.build_progress = None;
                } else {
                    self.build_progress = Some(progress);
                }
            }
            Msg::BuildProgressResult(_) => {
                if let Some(progress) = self.build_progress.take() {
                    // A raw message (the harness's OK) closes it too; the button path has
                    // already ended the modal form.
                    ui.close(progress.form);
                }
                if let Some(timer) = self.build_timer.take() {
                    ui.kill_timer(timer);
                }
            }
            Msg::MessageActivated(row) => {
                if self
                    .grep_targets
                    .get(row)
                    .is_some_and(|target| target.is_some())
                {
                    self.jump_to_grep(row, ui);
                } else if let Some(index) = self
                    .build_message_rows
                    .iter()
                    .position(|&build_row| build_row == row)
                {
                    self.jump_to_build_diagnostic(ui, index);
                }
            }
            Msg::NextBuildError => self.cycle_build_error(ui, true),
            Msg::PreviousBuildError => self.cycle_build_error(ui, false),
            Msg::IntroduceErrors => self.introduce_errors(ui),
            Msg::DockClose(id) => {
                ui[self.status].set_text(3, format!("{id} closed"));
                self.refresh_view_checks(ui);
            }
            Msg::DockActivate(id) => {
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
            Msg::ToolBandLayoutChanged => {
                #[cfg(not(target_arch = "wasm32"))]
                if std::env::var_os("BEVEL_DUMP_LAYOUT").is_some()
                    && let Some(text) = ui.save_tool_band_layout(self.bands)
                {
                    log::info!(target: "ide", "tool bar layout:\n{text}");
                }
                ui[self.status].set_text(3, "Toolbar layout changed");
            }
            Msg::CustomizeToolBands => {
                ui.customize_tool_band(self.form, self.bands, Msg::ToolBandCustomized);
            }
            Msg::ToolBandCustomized(result) => {
                ui.apply_tool_band_customization(self.bands, result);
                ui[self.status].set_text(3, "Toolbars customized");
            }
            Msg::ResetLayout => self.reset_layout(ui),
            Msg::SelectComponent(index) => {
                if let Some(index) = index {
                    self.select_component(ui, index);
                }
            }
            Msg::PropertyChanged(id, value) => self.apply_property(ui, id, &value),
            Msg::PropertySelected(id) => self.show_property(ui, id),
            Msg::PropertyActivated(prop::FONT) => self.open_font_dialog(ui),
            Msg::PropertyActivated(prop::COLOR) => {
                self.color_target = Some(prop::COLOR);
                ui.color_dialog(
                    self.form,
                    self.components[self.selected].color,
                    Msg::ColorPicked,
                );
            }
            Msg::PropertyActivated(prop::IMAGE_BKCOLOR) => {
                self.color_target = Some(prop::IMAGE_BKCOLOR);
                ui.color_dialog(
                    self.form,
                    self.editors.image_list.bk_color,
                    Msg::ColorPicked,
                );
            }
            Msg::PropertyActivated(id) if data_access::extra_is_color(id) => {
                let component = self.components[self.selected].id;
                let color = self
                    .data
                    .extra(component, id)
                    .and_then(Value::as_color)
                    .unwrap_or(Color::rgb(0xffffff));
                self.color_target = Some(id);
                ui.color_dialog(self.form, color, Msg::ColorPicked);
            }
            Msg::PropertyActivated(_) => {
                ui[self.status].set_text(3, "would open a dialog");
            }
            Msg::FontPicked(choice) => self.apply_font(ui, choice),
            Msg::ColorPicked(color) => self.apply_color(ui, color),
            Msg::EventActivated(id) => self.activate_event(ui, id),
            Msg::Design(event) => match event {
                DesignEvent::Select(ids) => self.select_from_surface(ui, &ids),
                DesignEvent::Move(changes) => self.apply_design_changes(ui, changes, true),
                DesignEvent::Resize(changes) => self.apply_design_changes(ui, changes, false),
                DesignEvent::Delete(_) => self.delete_selection(ui),
                DesignEvent::Create(create) => self.create_component(ui, create.rect),
                DesignEvent::Activate(ids) => {
                    let menu = self.components.iter().any(|component| {
                        component.kind == Kind::MainMenu
                            && ids.iter().any(|id| id.get() == component.id)
                    });
                    if menu {
                        self.show_menu_designer(ui);
                    } else if let Some(id) = ids.last() {
                        self.edit_component(id.get(), ui);
                    }
                }
                // The C++Builder-style studio has no Tab Order view.
                DesignEvent::TabOrder(_) | DesignEvent::TabOrderDone => {}
                DesignEvent::Zoom(_) | DesignEvent::ContextMenu(..) => {}
                _ => {}
            },
            Msg::EditComponent(id) => self.edit_component(id, ui),
            Msg::DataNav(command) => self.data_navigate(command, ui),
            Msg::DataGridSelect(row) => {
                self.data.set_row(row);
                self.sync_design(ui);
                self.data.sync_running(ui);
            }
            Msg::DataCellEdited(row, col, text) => {
                if self.data.set_cell(row, col, text) {
                    self.sync_design(ui);
                    self.data.sync_running(ui);
                }
            }
            Msg::DataDbEditChanged(text) => {
                let field = self
                    .components
                    .iter()
                    .find(|component| component.kind == Kind::DBEdit)
                    .map(|component| component.data_field.clone())
                    .unwrap_or_else(|| "CustNo".to_owned());
                let column = self
                    .data
                    .columns()
                    .iter()
                    .position(|column| column.name == field);
                if let Some(column) = column {
                    let row = self.data.row;
                    if self.data.set_cell(row, column, text) {
                        self.sync_design(ui);
                        self.data.sync_running(ui);
                    }
                }
            }
            Msg::FieldContext(point) => {
                if let Some(editor) = &self.data.editor
                    && let Some(form) = ui.floating_form(editor.panel)
                {
                    ui.popup_menu(form, data_access::context_menu(), point);
                }
            }
            Msg::FieldAction(action) => self.field_action(action, ui),
            Msg::FieldNav(command) => self.field_nav(command, ui),
            Msg::FieldSelected(row) => {
                let row = row.filter(|index| *index < self.data.fields.len());
                if let Some(editor) = &mut self.data.editor {
                    editor.selected = row;
                }
                if let Some(row) = row {
                    self.data.selected_field = Some(row);
                }
                self.refresh_inspector(ui);
            }
            Msg::AddFieldsResult(result) => {
                let Some(dialog) = self.data.add_fields.take() else {
                    return;
                };
                if result == bevel::ModalResult::Ok {
                    let names: Vec<String> = ui[dialog.list]
                        .selected_rows()
                        .into_iter()
                        .filter_map(|row| dialog.candidates.get(row).cloned())
                        .collect();
                    self.data.add_fields(&names);
                    self.data.refresh_editor(ui);
                    self.refresh_inspector(ui);
                    self.sync_design(ui);
                    self.data.sync_running(ui);
                    ui[self.status].set_text(3, format!("Added {} persistent fields", names.len()));
                }
                ui.close(dialog.form);
            }
            Msg::RuntimeClosed => {
                self.data.running = None;
            }
            Msg::ImageList(action) => self.handle_image_list_action(action, ui),
            Msg::ImageListResult(result) => self.finish_image_list_editor(result, ui),
            Msg::ActionList(action) => self.handle_action_list_action(action, ui),
            Msg::StandardActionResult(result) => {
                self.finish_standard_actions(result, ui);
            }
            Msg::Menu(event) => self.apply_menu_event(ui, event),
            Msg::MenuDesignerContext(point) => {
                let menu = Menu::new()
                    .item(MenuItem::new("&Insert").on_click(Msg::MenuDesignerCommand(0)))
                    .item(MenuItem::new("&Delete").on_click(Msg::MenuDesignerCommand(1)))
                    .separator()
                    .item(MenuItem::new("&Create Submenu").on_click(Msg::MenuDesignerCommand(2)));
                if let Some(form) = self.menu_designer.and_then(|panel| ui.floating_form(panel)) {
                    ui.popup_menu(form, menu, point);
                }
            }
            Msg::MenuDesignerCommand(command) => self.menu_designer_command(ui, command),
            Msg::Undo => self.undo(ui),
            Msg::Redo => self.redo(ui),
            Msg::DeleteSelection => {
                if ui[self.dock].active_panel_id() == Some("breakpoints") {
                    if self
                        .debugger
                        .remove_breakpoint(self.breakpoint_selected)
                        .is_some()
                    {
                        self.sync_debug(ui);
                        ui[self.status].set_text(3, "Breakpoint deleted");
                    }
                } else {
                    self.delete_selection(ui);
                }
            }
            Msg::Project(node) => {
                let key = node.and_then(|node| ui[self.project].key(node).map(str::to_owned));
                if let Some(key) = key {
                    self.project_model.selected = Some(key.clone());
                    self.open_project_entry(ui, &key, true);
                }
            }
            Msg::ProjectMenu(command, key) => self.project_menu_command(ui, command, &key),
            Msg::ProjectRenamed(node, text) => {
                let Some(key) = ui[self.project].key(node).map(str::to_owned) else {
                    return;
                };
                self.rename_project_entry(ui, &key, &text);
            }
            Msg::RemoveResult(result) => {
                let Some(dialog) = self.remove_dialog.take() else {
                    return;
                };
                if result == bevel::ModalResult::Ok {
                    let keys = dialog.selected_keys(ui);
                    let mut removed = Vec::new();
                    for key in keys {
                        if let Some(name) = self.project_model.remove(&key) {
                            removed.push(name);
                        }
                    }
                    ui.close(dialog.form());
                    self.project_model.refresh(&mut ui[self.project]);
                    let text = if removed.is_empty() {
                        "Nothing removed from the project".to_owned()
                    } else {
                        format!("Removed {} from the project", removed.join(", "))
                    };
                    self.log_message(ui, "Hint", &text, "Project1", "1");
                    ui[self.status].set_text(3, text);
                } else {
                    ui.close(dialog.form());
                }
            }
            Msg::CodeExplorer(node) => {
                let key = node.and_then(|node| ui[self.code_explorer].key(node).map(str::to_owned));
                if let Some(key) = key {
                    ui[self.status].set_text(3, key);
                }
            }
            Msg::CodeExplorerActivated => self.open_code_explorer_node(ui),
            Msg::OutlineRefresh => {
                self.outline_timer = None;
                self.refresh_code_explorer(ui);
            }
            Msg::NewMethod => self.new_method(ui),
            Msg::ShowRename => self.show_rename(ui),
            Msg::RenameResult(result) => {
                if result == bevel::ModalResult::Ok {
                    let old = self.rename_dialog.as_ref().map(|dialog| dialog.old.clone());
                    if let Some(old) = old {
                        self.rename_selected(ui, &old);
                    }
                } else {
                    self.rename_dialog = None;
                }
            }
            Msg::ContextMenu(point) => self.context_menu(ui, point),
            Msg::EditorCaret(header, _) => {
                self.update_editor_position(ui, header == 1);
                self.sync_code_explorer_caret(ui, header == 1);
            }
            Msg::EditorScrolled => {}
            Msg::CodeChanged(header) => {
                let doc = if header == 1 {
                    self.header_doc
                } else {
                    self.cpp_doc
                };
                ui.set_dirty(doc, true);
                self.mark_document_modified(ui, doc);
                self.schedule_outline(ui);
            }
            Msg::PalettePick(page, index) => {
                let name = ui[self.palette]
                    .page(page)
                    .and_then(|page| page.components.get(index))
                    .map(|item| item.name.clone());
                let Some(name) = name else {
                    return;
                };
                let kind = match name.as_str() {
                    "Button" => Some(Kind::Button),
                    "Label" => Some(Kind::Label),
                    "Edit" => Some(Kind::Edit),
                    "CheckBox" => Some(Kind::CheckBox),
                    "Timer" => Some(Kind::Timer),
                    "MainMenu" => Some(Kind::MainMenu),
                    "ImageList" => Some(Kind::ImageList),
                    "ActionList" => Some(Kind::ActionList),
                    "Table" => Some(Kind::Table),
                    "Query" => Some(Kind::Query),
                    "DataSource" => Some(Kind::DataSource),
                    "DBGrid" => Some(Kind::DBGrid),
                    "DBNavigator" => Some(Kind::DBNavigator),
                    "DBEdit" => Some(Kind::DBEdit),
                    "DBText" => Some(Kind::DBText),
                    _ => None,
                };
                if let Some(kind) = kind {
                    self.pending = Some(kind);
                    self.sync_design(ui);
                    ui[self.status].set_text(3, format!("Click the form to place a {name}"));
                } else {
                    self.pending = None;
                    self.sync_design(ui);
                    ui[self.status].set_text(3, format!("{name} is not in the demo palette"));
                }
            }
            Msg::PaletteCleared => {
                self.pending = None;
                self.sync_design(ui);
                ui[self.status].set_text(3, "Cursor tool");
            }
            Msg::ShowPaletteProperties => {
                self.palette_before = Some(ui[self.palette].layout());
                ui.palette_properties(self.form, self.palette, Msg::PaletteProperties);
            }
            Msg::PaletteProperties(event) => {
                match &event {
                    PalettePropertiesEvent::Changed(layout)
                    | PalettePropertiesEvent::Applied(layout) => {
                        ui.apply_palette_layout(self.palette, layout);
                    }
                    PalettePropertiesEvent::Canceled => {
                        if let Some(layout) = self.palette_before.take() {
                            ui.apply_palette_layout(self.palette, &layout);
                        }
                        ui[self.status].set_text(3, "Palette properties canceled");
                    }
                    _ => {}
                }
                if matches!(event, PalettePropertiesEvent::Applied(_)) {
                    self.palette_before = None;
                    #[cfg(not(target_arch = "wasm32"))]
                    if std::env::var_os("BEVEL_DUMP_LAYOUT").is_some()
                        && let Some(text) = ui.save_palette_layout(self.palette)
                    {
                        log::info!(target: "ide", "palette layout:\n{text}");
                    }
                    ui[self.status].set_text(3, "Palette properties applied");
                }
            }
            Msg::PaletteHidden => {
                self.pending = None;
                self.sync_design(ui);
                Self::set_view_check(ui, self.form, view::PALETTE, false);
                ui[self.status].set_text(3, "Palette hidden");
            }
            Msg::PaletteLayoutChanged(layout) => {
                ui.apply_palette_layout(self.palette, &layout);
                #[cfg(not(target_arch = "wasm32"))]
                if std::env::var_os("BEVEL_DUMP_LAYOUT").is_some()
                    && let Some(text) = ui.save_palette_layout(self.palette)
                {
                    log::info!(target: "ide", "palette layout:\n{text}");
                }
                ui[self.status].set_text(3, "Palette layout changed");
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
        prop::HINT => "Hint",
        prop::ACTION => "Action",
        prop::IMAGE_COUNT => "Count",
        prop::IMAGE_HEIGHT => "Height",
        prop::IMAGE_WIDTH => "Width",
        prop::IMAGE_MASKED => "Masked",
        prop::IMAGE_BKCOLOR => "BkColor",
        prop::ACTION_IMAGES => "Images",
        prop::MENU_CAPTION => "Caption",
        prop::MENU_NAME => "Name",
        prop::MENU_CHECKED => "Checked",
        prop::MENU_ENABLED => "Enabled",
        prop::MENU_SHORTCUT => "ShortCut",
        prop::MENU_VISIBLE => "Visible",
        prop::DATA_DATABASE => "DatabaseName",
        prop::DATA_TABLE => "TableName",
        prop::DATA_ACTIVE => "Active",
        prop::DATA_DATASET => "DataSet",
        prop::DATA_DATASOURCE => "DataSource",
        prop::DATA_FIELD => "DataField",
        prop::FIELD_NAME => "FieldName",
        prop::FIELD_LABEL => "DisplayLabel",
        prop::FIELD_WIDTH => "DisplayWidth",
        prop::FIELD_ALIGN => "Alignment",
        prop::FIELD_READONLY => "ReadOnly",
        prop::FIELD_VISIBLE => "Visible",
        _ => data_access::extra_name(id).unwrap_or("Property"),
    }
}

fn menu_property_label(id: PropertyId) -> &'static str {
    match id {
        prop::MENU_CAPTION => "Caption",
        prop::MENU_NAME => "Name",
        prop::MENU_CHECKED => "Checked",
        prop::MENU_ENABLED => "Enabled",
        prop::MENU_SHORTCUT => "ShortCut",
        prop::MENU_VISIBLE => "Visible",
        _ => "Property",
    }
}

fn event_name(id: PropertyId) -> &'static str {
    EVENTS.get(id.get() as usize).copied().unwrap_or("Event")
}

fn theme_named(name: &str) -> Option<ThemeChoice> {
    match name.trim().to_ascii_lowercase().as_str() {
        "classic" | "98" | "2000" => Some(ThemeChoice::Classic),
        "xp" | "luna" => Some(ThemeChoice::Xp),
        "vista" | "aero" => Some(ThemeChoice::Vista),
        _ => None,
    }
}

/// The theme named by `BEVEL_IDE_THEME` or `--theme=<name>`.
fn initial_theme() -> ThemeChoice {
    if let Ok(name) = std::env::var("BEVEL_IDE_THEME")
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

#[cfg(all(test, not(target_arch = "wasm32")))]
mod site;
