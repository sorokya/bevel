//! Bevel Reports: an original 2002-era banded report designer and print previewer in the
//! spirit of the report components that shipped with the rapid-application tools of the time.
//! The name, dataset, report, artwork and every glyph are original.
//!
//! The main window has the menus, a standard toolbar, a component toolbar, a report tree at
//! the left, the Object Inspector below it and the design page in the center. The page is a
//! white sheet on a `#808080` workspace: rulers, seven stacked bands with colored label tabs
//! and a dotted grid, movable/resizable components with eight black handles, and a splitter at
//! every band's bottom edge. Components are placed by clicking a component-toolbar button and
//! then a band.
//!
//! Report → Preview (F9) opens the print preview: a page at Zoom to fit, 100% or Zoom width,
//! First/Prior/Next/Last navigation, Print and Close, with the page count in the status bar.
//! The fake Orders dataset (40 deterministic rows in four customer groups) is paginated from
//! the bands: the title once, the page header and footer on every page, a group header and
//! footer per customer, the detail rows across pages and the summary on the last page.
//!
//! Report → Report Settings opens the tabbed paper dialog. The theme cycles through the View
//! menu (Classic → XP → Vista) or `--theme=` / `BEVEL_REPORTS_THEME` / `?theme=`.

mod glyphs;
mod page_renderer;

use bevel::{
    Align, Alignment, Application, Bevel, BorderStyle, Button, Canvas, Color, ComboBox, ComboStyle,
    Date, Drawing, Edit, FormId, GroupBox, Handle, Image, Key, Label, Menu, MenuItem,
    MessageButtons, MessageIcon, Modifiers, MouseButton, MouseKind, NodeId, PageControl, Panel,
    Point, PropertyGrid, PropertyId, PropertyRow, RadioButton, Rect, ScrollBox, Shortcut, Size,
    SpinEdit, Splitter, StatusBar, StatusPanel, TabSheet, Theme, ToolBar, ToolButton, TreeNode,
    TreeView, Ui, Value, Viewport, month_name,
};

use glyphs::{icon, tree_icon};
use page_renderer::PageRenderer;

const FONT: &[u8] = include_bytes!("../../../assets/fonts/wine-ms-sans-serif.bvf");

/// The main window's outer size at 96 DPI.
const OUTER: (i32, i32) = (1120, 720);
/// The report tree's fixed pane width.
const TREE_WIDTH: i32 = 220;
/// The Object Inspector pane's height at the bottom of the left column.
const PROPS_HEIGHT: i32 = 268;
/// The ruler's thickness along the top and left of the design page.
const RULER: i32 = 28;
/// The gap between the ruler and the paper.
const RULER_GAP: i32 = 2;
/// The paper's origin inside the design canvas.
const PAGE_X: i32 = 36;
const PAGE_Y: i32 = 50;
/// Room to the right of and below the paper for its shadow and the workspace.
const PAGE_RIGHT: i32 = 24;
const PAGE_BOTTOM: i32 = 36;

/// A4 and US Letter at 96 DPI, portrait.
const A4: Size = Size::new(794, 1123);
const LETTER: Size = Size::new(816, 1056);
/// One millimetre at 96 DPI.
const MM: f32 = 96.0 / 25.4;
/// The design grid's step and the snap step (C++Builder 5's and the 2002 designers' 8 px).
const GRID: i32 = 8;
/// The eight sizing-handle squares' side.
const HANDLE: i32 = 5;

const INK: Color = Color::rgb(0x000000);
const WHITE: Color = Color::rgb(0xffffff);
const NAVY: Color = Color::rgb(0x000080);
const WORKSPACE: Color = Color::rgb(0x808080);
const PREVIEW_BACK: Color = Color::rgb(0x6e6e6e);
const SHADOW: Color = Color::rgb(0x4a4a4a);
const PAGE_FRAME: Color = Color::rgb(0xa0a0a0);
const GRID_DOT: Color = Color::rgb(0xd8d8d8);
const RULER_FACE: Color = Color::rgb(0xd4d0c8);
const RULER_LINE: Color = Color::rgb(0x707070);
const GUIDE: Color = Color::rgb(0x8ea6d8);
const SELECT: Color = Color::rgb(0x0000c0);

/// The fixed report clock: the dates in the demo report and preview are deterministic.
const REPORT_DATE: Date = Date::new(2002, 5, 17);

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

    pub fn load(file: &str) -> Option<Font> {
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
        dirs.into_iter().find_map(|dir| {
            let bytes = std::fs::read(dir.join(file)).ok()?;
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
            _ => return None,
        };
        Font::from_bytes(bytes).ok()
    }

    pub fn register<M: Send + 'static>(ui: &mut bevel::Ui<M>) -> Vec<&'static str> {
        let families = [
            ("bevel XP Sans", "bevel-xp-sans.bvf"),
            ("bevel UI Sans", "bevel-ui-sans.bvf"),
            ("bevel Vista UI Sans", "bevel-vista-sans.bvf"),
            ("bevel Caption Sans", "bevel-caption-sans.bvf"),
        ];
        for (family, file) in families {
            if let Some(font) = load(file) {
                ui.set_theme_font(family, font);
            }
        }
        Vec::new()
    }
}

/// The report designer's paper stock.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Paper {
    A4,
    Letter,
}

impl Paper {
    const ALL: [Paper; 2] = [Paper::A4, Paper::Letter];

    fn name(self) -> &'static str {
        match self {
            Paper::A4 => "A4 (210 × 297 mm)",
            Paper::Letter => "Letter (8.5 × 11 in)",
        }
    }

    fn portrait(self) -> Size {
        match self {
            Paper::A4 => A4,
            Paper::Letter => LETTER,
        }
    }
}

/// The four page margins, in millimetres.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Margins {
    left: i32,
    top: i32,
    right: i32,
    bottom: i32,
}

impl Default for Margins {
    fn default() -> Self {
        Self {
            left: 15,
            top: 12,
            right: 15,
            bottom: 12,
        }
    }
}

/// How the page footer writes the page number.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Numbering {
    PageNo,
    PageNofM,
    NofM,
    None,
}

impl Numbering {
    const ALL: [Numbering; 4] = [
        Numbering::PageNo,
        Numbering::PageNofM,
        Numbering::NofM,
        Numbering::None,
    ];

    fn name(self) -> &'static str {
        match self {
            Numbering::PageNo => "Page n",
            Numbering::PageNofM => "Page n of m",
            Numbering::NofM => "n of m",
            Numbering::None => "None",
        }
    }

    fn index(self) -> usize {
        Self::ALL.iter().position(|n| *n == self).unwrap_or(1)
    }

    fn from_index(index: usize) -> Self {
        Self::ALL.get(index).copied().unwrap_or(Numbering::PageNofM)
    }
}

/// The report's page setup; `Report → Report Settings` edits a draft of this.
#[derive(Debug, Clone)]
struct Settings {
    paper: Paper,
    landscape: bool,
    margins: Margins,
    columns: i32,
    column_gap: i32,
    title: String,
    numbering: Numbering,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            paper: Paper::A4,
            landscape: false,
            margins: Margins::default(),
            columns: 1,
            column_gap: 6,
            title: "Orders by Customer".into(),
            numbering: Numbering::PageNofM,
        }
    }
}

impl Settings {
    fn page_size(&self) -> Size {
        let portrait = self.paper.portrait();
        if self.landscape {
            Size::new(portrait.height, portrait.width)
        } else {
            portrait
        }
    }

    fn margin_px(&self) -> (i32, i32, i32, i32) {
        let px = |mm: i32| ((mm as f32) * MM).round() as i32;
        (
            px(self.margins.left),
            px(self.margins.top),
            px(self.margins.right),
            px(self.margins.bottom),
        )
    }

    fn printable(&self) -> Size {
        let page = self.page_size();
        let (left, top, right, bottom) = self.margin_px();
        Size::new(page.width - left - right, page.height - top - bottom)
    }
}

/// The seven bands the designer stacks down the page.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum BandKind {
    PageHeader,
    Title,
    ColumnHeader,
    Detail,
    GroupFooter,
    Summary,
    PageFooter,
}

impl BandKind {
    const ALL: [BandKind; 7] = [
        BandKind::PageHeader,
        BandKind::Title,
        BandKind::ColumnHeader,
        BandKind::Detail,
        BandKind::GroupFooter,
        BandKind::Summary,
        BandKind::PageFooter,
    ];

    fn index(self) -> usize {
        Self::ALL.iter().position(|k| *k == self).unwrap_or(0)
    }

    fn name(self) -> &'static str {
        match self {
            BandKind::PageHeader => "Page Header",
            BandKind::Title => "Title",
            BandKind::ColumnHeader => "Column Header",
            BandKind::Detail => "Detail",
            BandKind::GroupFooter => "Group Footer",
            BandKind::Summary => "Summary",
            BandKind::PageFooter => "Page Footer",
        }
    }

    /// The two letters drawn down the band's colored label tab.
    fn tab(self) -> &'static str {
        match self {
            BandKind::PageHeader => "PH",
            BandKind::Title => "TI",
            BandKind::ColumnHeader => "CH",
            BandKind::Detail => "DE",
            BandKind::GroupFooter => "GF",
            BandKind::Summary => "SU",
            BandKind::PageFooter => "PF",
        }
    }

    /// The label tab's color; each band has its own, as the 2002 designers did.
    fn color(self) -> Color {
        match self {
            BandKind::PageHeader => Color::rgb(0x3f67a8),
            BandKind::Title => Color::rgb(0x8350a0),
            BandKind::ColumnHeader => Color::rgb(0x2f7d52),
            BandKind::Detail => Color::rgb(0xb08018),
            BandKind::GroupFooter => Color::rgb(0xa84c44),
            BandKind::Summary => Color::rgb(0x4f6c7a),
            BandKind::PageFooter => Color::rgb(0x606060),
        }
    }

    fn height(self) -> i32 {
        match self {
            BandKind::PageHeader => 40,
            BandKind::Title => 60,
            BandKind::ColumnHeader => 26,
            BandKind::Detail => 44,
            BandKind::GroupFooter => 36,
            BandKind::Summary => 72,
            BandKind::PageFooter => 32,
        }
    }
}

/// One band of the report; components are positioned inside it.
#[derive(Debug, Clone)]
struct Band {
    kind: BandKind,
    name: String,
    height: i32,
    components: Vec<Component>,
}

/// What a component does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Label,
    DbField,
    Expression,
    SystemData,
    Shape,
    Image,
    RichText,
    ChildBand,
    GroupBand,
}

impl Kind {
    const ALL: [Kind; 9] = [
        Kind::Label,
        Kind::DbField,
        Kind::Expression,
        Kind::SystemData,
        Kind::Shape,
        Kind::Image,
        Kind::RichText,
        Kind::ChildBand,
        Kind::GroupBand,
    ];

    fn index(self) -> usize {
        Self::ALL.iter().position(|k| *k == self).unwrap_or(0)
    }

    fn name(self) -> &'static str {
        match self {
            Kind::Label => "Label",
            Kind::DbField => "DB Field",
            Kind::Expression => "Expression",
            Kind::SystemData => "System Data",
            Kind::Shape => "Shape",
            Kind::Image => "Image",
            Kind::RichText => "Rich Text",
            Kind::ChildBand => "Child Band",
            Kind::GroupBand => "Group Band",
        }
    }

    fn prefix(self) -> &'static str {
        match self {
            Kind::Label => "Label",
            Kind::DbField => "DBField",
            Kind::Expression => "Expression",
            Kind::SystemData => "SystemData",
            Kind::Shape => "Shape",
            Kind::Image => "Image",
            Kind::RichText => "RichText",
            Kind::ChildBand => "ChildBand",
            Kind::GroupBand => "GroupBand",
        }
    }

    fn icon(self) -> usize {
        match self {
            Kind::Label => icon::LABEL,
            Kind::DbField => icon::DBFIELD,
            Kind::Expression => icon::EXPRESSION,
            Kind::SystemData => icon::SYSDATA,
            Kind::Shape => icon::SHAPE,
            Kind::Image => icon::IMAGE,
            Kind::RichText => icon::RICHTEXT,
            Kind::ChildBand => icon::CHILD,
            Kind::GroupBand => icon::GROUP,
        }
    }

    fn default_size(self) -> Size {
        match self {
            Kind::Label | Kind::DbField | Kind::Expression | Kind::SystemData => Size::new(120, 16),
            Kind::Shape => Size::new(120, 8),
            Kind::Image => Size::new(48, 48),
            Kind::RichText => Size::new(140, 40),
            Kind::ChildBand | Kind::GroupBand => Size::new(140, 16),
        }
    }
}

/// A drawn frame around a component.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Frame {
    None,
    Box,
    Top,
    Bottom,
}

impl Frame {
    const ALL: [Frame; 4] = [Frame::None, Frame::Box, Frame::Top, Frame::Bottom];

    fn name(self) -> &'static str {
        match self {
            Frame::None => "None",
            Frame::Box => "Box",
            Frame::Top => "Top line",
            Frame::Bottom => "Bottom line",
        }
    }

    fn index(self) -> usize {
        Self::ALL.iter().position(|f| *f == self).unwrap_or(0)
    }

    fn from_index(index: usize) -> Self {
        Self::ALL.get(index).copied().unwrap_or(Frame::None)
    }
}

/// The system data a `System Data` component prints.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum SystemKind {
    PageNo,
    PageNofM,
    Date,
    Title,
}

impl SystemKind {
    const ALL: [SystemKind; 4] = [
        SystemKind::PageNo,
        SystemKind::PageNofM,
        SystemKind::Date,
        SystemKind::Title,
    ];

    fn name(self) -> &'static str {
        match self {
            SystemKind::PageNo => "Page number",
            SystemKind::PageNofM => "Page n of m",
            SystemKind::Date => "Print date",
            SystemKind::Title => "Report title",
        }
    }

    fn design_text(self) -> &'static str {
        match self {
            SystemKind::PageNo => "[PageNo]",
            SystemKind::PageNofM => "[Page n of m]",
            SystemKind::Date => "[Date]",
            SystemKind::Title => "[Title]",
        }
    }
}

/// One component on a band.
#[derive(Debug, Clone)]
struct Component {
    kind: Kind,
    name: String,
    left: i32,
    top: i32,
    width: i32,
    height: i32,
    caption: String,
    data: String,
    system: SystemKind,
    font: String,
    font_size: i32,
    bold: bool,
    italic: bool,
    align: Alignment,
    autosize: bool,
    frame: Frame,
}

impl Component {
    fn new(kind: Kind, name: impl Into<String>) -> Self {
        Self {
            kind,
            name: name.into(),
            left: 0,
            top: 0,
            width: kind.default_size().width,
            height: kind.default_size().height,
            caption: if kind == Kind::Label {
                "Label".into()
            } else if kind == Kind::RichText {
                "Rich text".into()
            } else {
                String::new()
            },
            data: match kind {
                Kind::DbField => "OrderNo".into(),
                Kind::Expression => "SUM(Amount)".into(),
                Kind::GroupBand => "Customer".into(),
                _ => String::new(),
            },
            system: SystemKind::PageNo,
            font: "MS Sans Serif".into(),
            font_size: 8,
            bold: false,
            italic: false,
            align: Alignment::Left,
            autosize: false,
            frame: Frame::None,
        }
    }

    fn shown_text(&self) -> String {
        match self.kind {
            Kind::Label | Kind::RichText => self.caption.clone(),
            Kind::DbField => format!("[{}]", self.data),
            Kind::Expression => format!("[={}]", self.data),
            Kind::SystemData => self.system.design_text().to_string(),
            Kind::GroupBand => format!("Group: {}", self.data),
            Kind::ChildBand => "Child band".into(),
            Kind::Shape | Kind::Image => String::new(),
        }
    }
}

/// The selected band or component.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Selection {
    None,
    Band(usize),
    Component(usize, usize),
}

/// Ruler units.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Units {
    Cm,
    In,
}

/// One flow entry for pagination.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum FlowKind {
    PageHeader,
    Title,
    ColumnHeader,
    GroupHeader(usize),
    Detail(usize),
    GroupFooter(usize),
    Summary,
    PageFooter,
}

/// One placed item on a preview page.
#[derive(Debug, Clone, Copy)]
struct PageItem {
    kind: FlowKind,
    y: i32,
    #[allow(dead_code)] // records the flow height for tests and future layout work
    height: i32,
}

/// One printed page: items in printable-area coordinates.
#[derive(Debug, Clone)]
struct PreviewPage {
    items: Vec<PageItem>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Zoom {
    Fit,
    OneToOne,
    Width,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PreviewNav {
    First,
    Prior,
    Next,
    Last,
}

/// The print-preview window.
struct Preview {
    #[allow(dead_code)] // read by the harness tests
    form: FormId,
    workspace: Handle<Canvas<Msg>>,
    page_view: Handle<Viewport<Msg, PageRenderer>>,
    status: Handle<StatusBar<Msg>>,
    page: usize,
    zoom: Zoom,
    /// The scroll box's viewport at opening; Zoom to fit uses it.
    viewport: Size,
    cache: Option<PageCache>,
}

/// One 100% page's drawing, in page pixels: the preview rasterizes it once and scales the
/// resulting image for the zoom.
struct PageScene {
    width: i32,
    height: i32,
    ops: Vec<SceneOp>,
}

enum SceneOp {
    Line {
        from: Point,
        to: Point,
    },
    Text {
        rect: Rect,
        text: String,
        bold: bool,
    },
}

/// A rendered 100% page and the zoomed layout, cached until the page or the report changes.
struct PageCache {
    page: usize,
    revision: u64,
    scale_milli: i32,
    #[allow(dead_code)] // the preview tests compare the source raster across zooms
    source: Image,
    display: Size,
    page_rect: Rect,
    canvas: Size,
}

/// Which margin a settings spin edits.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Margin {
    Left,
    Top,
    Right,
    Bottom,
}

/// The modal Report Settings dialog's live handles and draft.
struct SettingsDialog {
    #[allow(dead_code)] // the harness tests read the dialog's handles
    form: FormId,
    #[allow(dead_code)]
    paper: Handle<ComboBox<Msg>>,
    #[allow(dead_code)]
    portrait: Handle<RadioButton<Msg>>,
    #[allow(dead_code)] // clicked by the harness tests
    landscape: Handle<RadioButton<Msg>>,
    #[allow(dead_code)]
    left: Handle<SpinEdit<Msg>>,
    #[allow(dead_code)]
    top: Handle<SpinEdit<Msg>>,
    #[allow(dead_code)]
    right: Handle<SpinEdit<Msg>>,
    #[allow(dead_code)]
    bottom: Handle<SpinEdit<Msg>>,
    #[allow(dead_code)]
    columns: Handle<SpinEdit<Msg>>,
    #[allow(dead_code)]
    gap: Handle<SpinEdit<Msg>>,
    #[allow(dead_code)]
    title: Handle<Edit<Msg>>,
    #[allow(dead_code)]
    numbering: Handle<ComboBox<Msg>>,
    draft: Settings,
}

/// A user action. Only input and menu commands send these; setters never do.
#[derive(Clone, Debug)]
pub enum Msg {
    Ignore,
    Status(&'static str),
    Exit,
    Theme(ThemeChoice),
    Tool(Tool),
    PickTool(Option<Kind>),
    TreeSelect(Option<NodeId>),
    PropertyChanged(PropertyId, Value),
    PropertySelected(PropertyId),
    CanvasDown(Point, Modifiers),
    CanvasMove(Point, bool, bool),
    CanvasUp(Point, bool),
    DeleteSelection,
    AlignSelection(Alignment),
    ToggleUnits(Units),
    Preview,
    PreviewGo(PreviewNav),
    PreviewZoom(Zoom),
    PreviewPrint,
    PreviewClose,
    PreviewViewport(Size),
    SettingsOpen,
    SettingsPaper(usize),
    SettingsOrientation(bool),
    SettingsMargin(Margin, i32),
    SettingsColumns(i32),
    SettingsGap(i32),
    SettingsTitle(String),
    SettingsNumbering(usize),
    SettingsOk,
    SettingsCancel,
    About,
}

/// Standard-toolbar commands.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tool {
    New,
    Open,
    Save,
    Print,
    Preview,
    Cut,
    Copy,
    Paste,
    Undo,
    Redo,
}

/// Button indices in the standard toolbar (separators count).
#[allow(dead_code)] // the browser spec uses these measured button indices
mod tool_button {
    pub const NEW: usize = 0;
    pub const OPEN: usize = 1;
    pub const SAVE: usize = 2;
    pub const PRINT: usize = 3;
    pub const PREVIEW: usize = 5;
}

/// Button indices in the component toolbar (Pointer then the nine kinds).
#[allow(dead_code)] // the harness tests use these indices
mod kind_button {
    pub const POINTER: usize = 0;
    pub const LABEL: usize = 1;
}

/// Property-row ids, stable across rebuilds.
mod prop {
    use bevel::PropertyId;

    pub const NAME: PropertyId = PropertyId::new(1);
    pub const LEFT: PropertyId = PropertyId::new(2);
    pub const TOP: PropertyId = PropertyId::new(3);
    pub const WIDTH: PropertyId = PropertyId::new(4);
    pub const HEIGHT: PropertyId = PropertyId::new(5);
    pub const GROUP: PropertyId = PropertyId::new(6);
    pub const CAPTION: PropertyId = PropertyId::new(7);
    pub const DATA_FIELD: PropertyId = PropertyId::new(8);
    pub const EXPRESSION: PropertyId = PropertyId::new(9);
    pub const SYSTEM: PropertyId = PropertyId::new(10);
    pub const FONT: PropertyId = PropertyId::new(11);
    pub const SIZE: PropertyId = PropertyId::new(12);
    pub const BOLD: PropertyId = PropertyId::new(13);
    pub const ITALIC: PropertyId = PropertyId::new(14);
    pub const ALIGN: PropertyId = PropertyId::new(15);
    pub const AUTOSIZE: PropertyId = PropertyId::new(16);
    pub const FRAME: PropertyId = PropertyId::new(17);
}

const FONTS: [&str; 4] = ["MS Sans Serif", "Arial", "Times New Roman", "Courier New"];
const ALIGNS: [&str; 3] = ["Left", "Center", "Right"];

/// The fake `Orders` table.
#[derive(Debug, Clone)]
struct Order {
    no: String,
    customer: &'static str,
    date: &'static str,
    amount: i64,
}

const CUSTOMERS: [&str; 4] = [
    "Aurora Supply",
    "Bluewave Ltd",
    "Cedar & Pine",
    "Delta Systems",
];
const ORDER_DATES: [&str; 12] = [
    "2002-01-07",
    "2002-01-15",
    "2002-01-23",
    "2002-02-04",
    "2002-02-12",
    "2002-02-20",
    "2002-03-05",
    "2002-03-13",
    "2002-03-21",
    "2002-04-02",
    "2002-04-10",
    "2002-04-18",
];

/// Forty deterministic order rows in four ten-row customer groups.
fn orders() -> Vec<Order> {
    (0..40)
        .map(|i| Order {
            no: format!("SO-{:04}", 1041 + i),
            customer: CUSTOMERS[i / 10],
            date: ORDER_DATES[i % ORDER_DATES.len()],
            amount: 12_500 + (i as i64 * 7919) % 58_000,
        })
        .collect()
}

fn group_ranges(rows: &[Order]) -> Vec<(usize, usize)> {
    let mut groups = Vec::new();
    let mut start = 0;
    for i in 1..=rows.len() {
        if i == rows.len() || rows[i].customer != rows[start].customer {
            groups.push((start, i));
            start = i;
        }
    }
    groups
}

fn money(cents: i64) -> String {
    let whole = cents / 100;
    let rest = (cents % 100).abs();
    let mut digits = whole.abs().to_string();
    let mut grouped = String::new();
    while digits.len() > 3 {
        let split = digits.len() - 3;
        grouped.insert_str(0, &format!(",{}", &digits[split..]));
        digits.truncate(split);
    }
    grouped.insert_str(0, &digits);
    format!(
        "{}{}.{:02}",
        if cents < 0 { "-" } else { "" },
        grouped,
        rest
    )
}

fn field_value(order: &Order, field: &str) -> String {
    match field {
        "OrderNo" => order.no.clone(),
        "Customer" => order.customer.to_string(),
        "Date" => order.date.to_string(),
        "Amount" => money(order.amount),
        _ => String::new(),
    }
}

fn report_date() -> String {
    format!(
        "{} {} {}",
        REPORT_DATE.day,
        month_name(REPORT_DATE.month),
        REPORT_DATE.year
    )
}

fn snap(value: i32, free: bool) -> i32 {
    if free {
        value
    } else {
        ((value as f32) / GRID as f32).round() as i32 * GRID
    }
}

/// The design page's drawing, precomputed from the model and `Ui` measurements.
struct DesignPaint {
    size: Size,
    page: Rect,
    printable: Rect,
    columns: i32,
    bands: Vec<DesignBand>,
    selection: Option<Rect>,
}

struct DesignBand {
    rect: Rect,
    kind: BandKind,
    tab: Rect,
    comps: Vec<DesignComp>,
}

struct DesignComp {
    rect: Rect,
    kind: Kind,
    text: String,
    text_x: i32,
    bold: bool,
    color: Color,
    frame: Frame,
}

/// The app's state.
pub struct Reports {
    main: FormId,
    #[allow(dead_code)] // the browser spec and tests measure its buttons
    std_toolbar: Handle<ToolBar<Msg>>,
    comp_toolbar: Handle<ToolBar<Msg>>,
    tree: Handle<TreeView<Msg>>,
    properties: Handle<PropertyGrid<Msg>>,
    page: Handle<Canvas<Msg>>,
    status: Handle<StatusBar<Msg>>,
    theme: ThemeChoice,
    report_font: bevel::Font,
    revision: u64,
    settings: Settings,
    bands: Vec<Band>,
    selection: Selection,
    pending_tool: Option<Kind>,
    drag: Option<Drag>,
    units: Units,
    pages: Vec<PreviewPage>,
    preview: Option<Preview>,
    settings_dialog: Option<SettingsDialog>,
    message: String,
}

/// A mouse drag in progress.
#[derive(Debug, Clone, Copy)]
enum Drag {
    Component {
        band: usize,
        comp: usize,
        resize: bool,
        start: Point,
        original: Rect,
        moved: bool,
    },
    Band {
        band: usize,
        start: Point,
        original: i32,
        moved: bool,
    },
}

impl Reports {
    fn new_report(&mut self) {
        let width = self.settings.printable().width;
        let mut bands = Vec::new();
        for kind in BandKind::ALL {
            bands.push(Band {
                kind,
                name: kind.name().replace(' ', ""),
                height: kind.height(),
                components: Vec::new(),
            });
        }
        let title = self.settings.title.clone();
        let component = |kind: Kind, name: &str| Component::new(kind, name);
        let header = &mut bands[BandKind::PageHeader.index()];
        let mut company = component(Kind::Label, "Company");
        company.caption = "Bevel Reports".into();
        company.top = 8;
        company.width = 200;
        company.bold = true;
        header.components.push(company);
        let mut date = component(Kind::SystemData, "PrintDate");
        date.system = SystemKind::Date;
        date.left = width - 180;
        date.top = 8;
        date.width = 180;
        date.align = Alignment::Right;
        header.components.push(date);

        let title_band = &mut bands[BandKind::Title.index()];
        let mut heading = component(Kind::Label, "ReportTitle");
        heading.caption = title;
        heading.top = 8;
        heading.width = width;
        heading.height = 24;
        heading.bold = true;
        heading.font_size = 12;
        heading.align = Alignment::Center;
        title_band.components.push(heading);

        let column = &mut bands[BandKind::ColumnHeader.index()];
        let mut x = 0;
        for (name, caption, field_width, align) in [
            ("OrderNoCaption", "Order No.", 140, Alignment::Left),
            ("CustomerCaption", "Customer", 200, Alignment::Left),
            ("DateCaption", "Date", 200, Alignment::Left),
            ("AmountCaption", "Amount", width - 540, Alignment::Right),
        ] {
            let mut c = component(Kind::Label, name);
            c.caption = caption.into();
            c.left = if x == 0 { 0 } else { x };
            c.top = 3;
            c.width = field_width;
            c.height = 18;
            c.bold = true;
            c.align = align;
            c.frame = Frame::Bottom;
            column.components.push(c);
            x += field_width;
        }

        let detail = &mut bands[BandKind::Detail.index()];
        for (kind, name, field, left, field_width, align) in [
            (
                Kind::DbField,
                "OrderNoField",
                "OrderNo",
                0,
                140,
                Alignment::Left,
            ),
            (
                Kind::DbField,
                "CustomerField",
                "Customer",
                140,
                200,
                Alignment::Left,
            ),
            (
                Kind::DbField,
                "DateField",
                "Date",
                340,
                200,
                Alignment::Left,
            ),
            (
                Kind::DbField,
                "AmountField",
                "Amount",
                width - 140,
                140,
                Alignment::Right,
            ),
        ] {
            let mut c = component(kind, name);
            c.data = field.into();
            c.left = left;
            c.top = 12;
            c.width = field_width;
            c.height = 16;
            c.align = align;
            detail.components.push(c);
        }
        let mut rule = component(Kind::Shape, "DetailRule");
        rule.top = 40;
        rule.width = width;
        rule.height = 1;
        detail.components.push(rule);

        let group = &mut bands[BandKind::GroupFooter.index()];
        let mut subtotal = component(Kind::Label, "SubtotalCaption");
        subtotal.caption = "Subtotal for group:".into();
        subtotal.left = width - 320;
        subtotal.top = 10;
        subtotal.width = 150;
        subtotal.height = 16;
        subtotal.align = Alignment::Right;
        subtotal.frame = Frame::Top;
        group.components.push(subtotal);
        let mut total = component(Kind::Expression, "GroupTotal");
        total.data = "SUM(Amount)".into();
        total.left = width - 160;
        total.top = 10;
        total.width = 160;
        total.height = 16;
        total.bold = true;
        total.align = Alignment::Right;
        total.frame = Frame::Top;
        group.components.push(total);

        let summary = &mut bands[BandKind::Summary.index()];
        let mut grand_caption = component(Kind::Label, "GrandTotalCaption");
        grand_caption.caption = "Grand total:".into();
        grand_caption.left = width - 320;
        grand_caption.top = 12;
        grand_caption.width = 150;
        grand_caption.height = 16;
        grand_caption.align = Alignment::Right;
        summary.components.push(grand_caption);
        let mut grand = component(Kind::Expression, "GrandTotal");
        grand.data = "SUM(Amount)".into();
        grand.left = width - 160;
        grand.top = 12;
        grand.width = 160;
        grand.height = 16;
        grand.bold = true;
        grand.align = Alignment::Right;
        summary.components.push(grand);
        let mut count_caption = component(Kind::Label, "OrderCountCaption");
        count_caption.caption = "Orders:".into();
        count_caption.left = width - 320;
        count_caption.top = 38;
        count_caption.width = 150;
        count_caption.height = 16;
        count_caption.align = Alignment::Right;
        summary.components.push(count_caption);
        let mut count = component(Kind::Expression, "OrderCount");
        count.data = "COUNT".into();
        count.left = width - 160;
        count.top = 38;
        count.width = 160;
        count.height = 16;
        count.align = Alignment::Right;
        summary.components.push(count);

        let footer = &mut bands[BandKind::PageFooter.index()];
        let mut page_no = component(Kind::SystemData, "PageNumber");
        page_no.system = SystemKind::PageNo;
        page_no.top = 8;
        page_no.width = 120;
        footer.components.push(page_no);
        let mut page_of = component(Kind::SystemData, "PageNofM");
        page_of.system = SystemKind::PageNofM;
        page_of.left = width - 180;
        page_of.top = 8;
        page_of.width = 180;
        page_of.align = Alignment::Right;
        footer.components.push(page_of);

        self.bands = bands;
        self.selection = Selection::Band(BandKind::Detail.index());
    }

    fn page_size(&self) -> Size {
        self.settings.page_size()
    }

    fn canvas_size(&self) -> Size {
        let page = self.page_size();
        Size::new(
            PAGE_X + page.width + PAGE_RIGHT,
            PAGE_Y + page.height + PAGE_BOTTOM,
        )
    }

    fn band_tops(&self) -> Vec<i32> {
        let mut y = self.settings.margin_px().1;
        let mut tops = Vec::with_capacity(self.bands.len());
        for band in &self.bands {
            tops.push(y);
            y += band.height;
        }
        tops
    }

    fn band_rect(&self, index: usize) -> Rect {
        let tops = self.band_tops();
        let (left, _, _, _) = self.settings.margin_px();
        Rect::new(
            PAGE_X + left,
            PAGE_Y + tops[index],
            self.settings.printable().width,
            self.bands[index].height,
        )
    }

    fn comp_rect(&self, band: usize, comp: usize) -> Rect {
        let b = self.band_rect(band);
        let c = &self.bands[band].components[comp];
        Rect::new(b.x + c.left, b.y + c.top, c.width, c.height)
    }

    fn find_component(&self, band: usize, name: &str) -> Option<usize> {
        self.bands[band]
            .components
            .iter()
            .position(|c| c.name == name)
    }

    fn hit(&self, point: Point) -> Hit {
        for (b, band) in self.bands.iter().enumerate() {
            let rect = self.band_rect(b);
            let tab = Rect::new(rect.x - 18, rect.y, 12, rect.height);
            if tab.contains(point) {
                return Hit::Band(b, false);
            }
            if point.x >= rect.x
                && point.x < rect.right()
                && point.y >= rect.bottom() - 5
                && point.y < rect.bottom() + 2
            {
                return Hit::Band(b, true);
            }
            let _ = band;
        }
        for (b, band) in self.bands.iter().enumerate() {
            for (c, component) in band.components.iter().enumerate().rev() {
                let rect = self.comp_rect(b, c);
                let slop = 3;
                if point.x >= rect.x - slop
                    && point.x < rect.right() + slop
                    && point.y >= rect.y - slop
                    && point.y < rect.bottom() + slop
                {
                    let resize = point.x >= rect.right() - HANDLE - 1
                        || point.y >= rect.bottom() - HANDLE - 1;
                    return Hit::Component(b, c, resize && component.kind != Kind::Shape);
                }
            }
        }
        for (b, _band) in self.bands.iter().enumerate() {
            if self.band_rect(b).contains(point) {
                return Hit::Band(b, false);
            }
        }
        Hit::None
    }

    // --- Pagination ---------------------------------------------------------------------

    fn flows(&self) -> Vec<(FlowKind, i32)> {
        let rows = orders();
        let groups = group_ranges(&rows);
        let mut flows = Vec::new();
        for (group, _) in groups.iter().enumerate() {
            flows.push((FlowKind::GroupHeader(group), 24));
            for row in groups[group].0..groups[group].1 {
                flows.push((
                    FlowKind::Detail(row),
                    self.bands[BandKind::Detail.index()].height,
                ));
            }
            flows.push((
                FlowKind::GroupFooter(group),
                self.bands[BandKind::GroupFooter.index()].height,
            ));
        }
        flows.push((
            FlowKind::Summary,
            self.bands[BandKind::Summary.index()].height,
        ));
        flows
    }

    fn paginate(&self) -> Vec<PreviewPage> {
        let printable = self.settings.printable();
        let footer_height = self.bands[BandKind::PageFooter.index()].height;
        let flow_limit = printable.height - footer_height;
        let flows = self.flows();
        let mut pages = Vec::new();
        let mut next = 0;
        let mut first = true;
        loop {
            let mut items = Vec::new();
            let mut y = 0;
            let header = |kind: FlowKind, height: i32, items: &mut Vec<PageItem>, y: &mut i32| {
                items.push(PageItem {
                    kind,
                    y: *y,
                    height,
                });
                *y += height;
            };
            header(
                FlowKind::PageHeader,
                self.bands[BandKind::PageHeader.index()].height,
                &mut items,
                &mut y,
            );
            if first {
                header(
                    FlowKind::Title,
                    self.bands[BandKind::Title.index()].height,
                    &mut items,
                    &mut y,
                );
            }
            header(
                FlowKind::ColumnHeader,
                self.bands[BandKind::ColumnHeader.index()].height,
                &mut items,
                &mut y,
            );
            let mut added = 0;
            while next < flows.len() {
                let (kind, height) = flows[next];
                if y + height > flow_limit {
                    break;
                }
                items.push(PageItem { kind, y, height });
                y += height;
                next += 1;
                added += 1;
            }
            if added == 0 && next < flows.len() {
                let (kind, height) = flows[next];
                items.push(PageItem { kind, y, height });
                next += 1;
            }
            items.push(PageItem {
                kind: FlowKind::PageFooter,
                y: flow_limit,
                height: footer_height,
            });
            pages.push(PreviewPage { items });
            first = false;
            if next >= flows.len() {
                break;
            }
        }
        pages
    }

    fn rebuild_pages(&mut self) {
        self.pages = self.paginate();
        self.revision = self.revision.wrapping_add(1);
    }

    // --- Design surface input -----------------------------------------------------------

    fn select(&mut self, ui: &mut Ui<Msg>, selection: Selection) {
        if self.selection == selection {
            return;
        }
        self.selection = selection;
        self.sync_properties(ui);
        self.sync_tree(ui);
        self.describe_selection(ui);
    }

    fn canvas_down(&mut self, ui: &mut Ui<Msg>, point: Point, modifiers: Modifiers) {
        if let Some(kind) = self.pending_tool.take() {
            self.create_component(ui, kind, point, modifiers.alt);
            return;
        }
        match self.hit(point) {
            Hit::Component(b, c, resize) => {
                self.select(ui, Selection::Component(b, c));
                self.drag = Some(Drag::Component {
                    band: b,
                    comp: c,
                    resize,
                    start: point,
                    original: self.comp_rect(b, c),
                    moved: false,
                });
            }
            Hit::Band(b, splitter) => {
                self.select(ui, Selection::Band(b));
                if splitter {
                    self.drag = Some(Drag::Band {
                        band: b,
                        start: point,
                        original: self.bands[b].height,
                        moved: false,
                    });
                }
            }
            Hit::None => {
                self.drag = None;
                self.select(ui, Selection::None);
            }
        }
        self.paint_design(ui);
    }

    fn canvas_move(&mut self, ui: &mut Ui<Msg>, point: Point, left: bool, alt: bool) {
        if !left {
            return;
        }
        let Some(drag) = self.drag else {
            return;
        };
        match drag {
            Drag::Component {
                band,
                comp,
                resize,
                start,
                original,
                moved: _,
            } => {
                let dx = point.x - start.x;
                let dy = point.y - start.y;
                let width = self.settings.printable().width;
                let band_height = self.bands[band].height;
                let band_origin = self.band_rect(band).origin();
                let c = &mut self.bands[band].components[comp];
                if resize {
                    c.width = snap(original.width + dx, alt).max(8).min(width - c.left);
                    c.height = snap(original.height + dy, alt)
                        .max(4)
                        .min(band_height - c.top);
                } else {
                    c.left = snap(original.x - band_origin.x + dx, alt)
                        .max(0)
                        .min(width - c.width);
                    c.top = snap(original.y - band_origin.y + dy, alt)
                        .max(0)
                        .min(band_height - c.height);
                }
                self.drag = Some(Drag::Component {
                    band,
                    comp,
                    resize,
                    start,
                    original,
                    moved: true,
                });
                self.paint_design(ui);
            }
            Drag::Band {
                band,
                start,
                original,
                moved: _,
            } => {
                let dy = point.y - start.y;
                self.bands[band].height = snap(original + dy, alt).clamp(24, 320);
                self.drag = Some(Drag::Band {
                    band,
                    start,
                    original,
                    moved: true,
                });
                self.paint_design(ui);
            }
        }
    }

    fn canvas_up(&mut self, ui: &mut Ui<Msg>, point: Point, alt: bool) {
        let Some(drag) = self.drag.take() else {
            return;
        };
        let moved = match drag {
            Drag::Component { moved, .. } | Drag::Band { moved, .. } => moved,
        };
        if moved {
            let _ = (point, alt);
            self.rebuild_pages();
            self.sync_properties(ui);
            self.sync_tree(ui);
            self.describe_selection(ui);
        }
        self.paint_design(ui);
    }

    fn create_component(&mut self, ui: &mut Ui<Msg>, kind: Kind, point: Point, alt: bool) {
        let Some(b) = self.bands.iter().position(|band| {
            let rect = self.band_rect(band.kind.index());
            point.x >= rect.x
                && point.x < rect.right()
                && point.y >= rect.y
                && point.y < rect.bottom()
        }) else {
            self.sync_toolbar(ui);
            return;
        };
        let rect = self.band_rect(b);
        let count = self
            .bands
            .iter()
            .flat_map(|band| &band.components)
            .filter(|c| c.kind == kind)
            .count();
        let name = format!("{}{}", kind.prefix(), count + 1);
        let mut c = Component::new(kind, name);
        c.left = snap(point.x - rect.x, alt).clamp(0, rect.width - c.width);
        c.top = snap(point.y - rect.y, alt).clamp(0, self.bands[b].height - c.height);
        if kind == Kind::Label {
            c.caption = "Label".into();
        }
        self.bands[b].components.push(c);
        self.selection = Selection::Component(b, self.bands[b].components.len() - 1);
        self.rebuild_pages();
        self.sync_toolbar(ui);
        self.sync_properties(ui);
        self.sync_tree(ui);
        self.describe_selection(ui);
        self.paint_design(ui);
    }

    fn delete_selection(&mut self, ui: &mut Ui<Msg>) {
        if let Selection::Component(b, c) = self.selection
            && c < self.bands[b].components.len()
        {
            self.bands[b].components.remove(c);
            self.selection = Selection::Band(b);
            self.rebuild_pages();
            self.sync_properties(ui);
            self.sync_tree(ui);
            self.describe_selection(ui);
            self.paint_design(ui);
        }
    }

    fn align_selection(&mut self, ui: &mut Ui<Msg>, alignment: Alignment) {
        if let Selection::Component(b, c) = self.selection {
            self.bands[b].components[c].align = alignment;
            self.rebuild_pages();
            self.sync_properties(ui);
            self.paint_design(ui);
        }
    }

    // --- Panels -------------------------------------------------------------------------

    fn sync_toolbar(&mut self, ui: &mut Ui<Msg>) {
        let toolbar = self.comp_toolbar;
        ui[toolbar].set_down(kind_button::POINTER, self.pending_tool.is_none());
        for (index, kind) in Kind::ALL.iter().enumerate() {
            ui[toolbar].set_down(index + 1, self.pending_tool == Some(*kind));
        }
    }

    fn sync_tree(&mut self, ui: &mut Ui<Msg>) {
        let tree = self.tree;
        ui[tree].clear();
        let root = ui[tree].add_root(
            TreeNode::new("Report1")
                .key("report")
                .image(tree_icon::REPORT)
                .has_children(true),
        );
        let mut selected = None;
        for (b, band) in self.bands.iter().enumerate() {
            let node = ui[tree].add_child(
                root,
                TreeNode::new(band.name.as_str())
                    .key(format!("band-{b}"))
                    .image(tree_icon::BAND)
                    .has_children(!band.components.is_empty()),
            );
            let Some(node) = node else { continue };
            for (c, component) in band.components.iter().enumerate() {
                let child = ui[tree].add_child(
                    node,
                    TreeNode::new(component.name.as_str())
                        .key(format!("comp-{b}-{c}"))
                        .image(tree_icon::kind(component.kind.index())),
                );
                if self.selection == Selection::Component(b, c) {
                    selected = child;
                }
            }
            ui[tree].expand(node);
        }
        ui[tree].expand(root);
        if selected.is_none()
            && let Selection::Band(b) = self.selection
        {
            selected = ui[tree].find(&format!("band-{b}"));
        }
        ui[tree].set_selected(selected);
    }

    fn sync_properties(&mut self, ui: &mut Ui<Msg>) {
        let rows = self.property_rows();
        ui[self.properties].set_rows(rows);
    }

    fn property_rows(&self) -> Vec<PropertyRow> {
        match self.selection {
            Selection::None => {
                vec![
                    PropertyRow::read_only("Name", "Report1"),
                    PropertyRow::read_only("Title", self.settings.title.clone()),
                    PropertyRow::read_only("Paper", self.settings.paper.name()),
                    PropertyRow::read_only(
                        "Orientation",
                        if self.settings.landscape {
                            "Landscape"
                        } else {
                            "Portrait"
                        },
                    ),
                ]
            }
            Selection::Band(b) => {
                let band = &self.bands[b];
                let rect = self.band_rect(b);
                let mut rows = vec![
                    PropertyRow::text("Name", band.name.clone()).id(prop::NAME),
                    PropertyRow::read_only("Left", rect.x.to_string()).id(prop::LEFT),
                    PropertyRow::read_only("Top", rect.y.to_string()).id(prop::TOP),
                    PropertyRow::read_only("Width", rect.width.to_string()).id(prop::WIDTH),
                    PropertyRow::integer("Height", band.height, 24, 320)
                        .id(prop::HEIGHT)
                        .spin(),
                ];
                if band.kind == BandKind::GroupFooter {
                    rows.push(PropertyRow::read_only("Group field", "Customer").id(prop::GROUP));
                }
                rows.push(PropertyRow::read_only("Band", band.kind.name()));
                rows
            }
            Selection::Component(b, c) => {
                let component = &self.bands[b].components[c];
                let mut rows = vec![
                    PropertyRow::text("Name", component.name.clone()).id(prop::NAME),
                    PropertyRow::integer("Left", component.left, 0, 4000)
                        .id(prop::LEFT)
                        .spin(),
                    PropertyRow::integer("Top", component.top, 0, 4000)
                        .id(prop::TOP)
                        .spin(),
                    PropertyRow::integer("Width", component.width, 8, 4000)
                        .id(prop::WIDTH)
                        .spin(),
                    PropertyRow::integer("Height", component.height, 4, 4000)
                        .id(prop::HEIGHT)
                        .spin(),
                ];
                match component.kind {
                    Kind::Label | Kind::RichText => rows.push(
                        PropertyRow::text("Caption", component.caption.clone()).id(prop::CAPTION),
                    ),
                    Kind::DbField => rows.push(
                        PropertyRow::text("DataField", component.data.clone()).id(prop::DATA_FIELD),
                    ),
                    Kind::Expression => rows.push(
                        PropertyRow::text("Expression", component.data.clone())
                            .id(prop::EXPRESSION),
                    ),
                    Kind::SystemData => rows.push(
                        PropertyRow::choice(
                            "SystemData",
                            SystemKind::ALL.iter().map(|s| s.name()),
                            SystemKind::ALL
                                .iter()
                                .position(|s| *s == component.system)
                                .unwrap_or(0),
                        )
                        .id(prop::SYSTEM),
                    ),
                    Kind::GroupBand => rows.push(
                        PropertyRow::text("DataField", component.data.clone()).id(prop::DATA_FIELD),
                    ),
                    Kind::Shape | Kind::Image | Kind::ChildBand => {}
                }
                rows.push(
                    PropertyRow::choice(
                        "Font",
                        FONTS,
                        FONTS.iter().position(|f| *f == component.font).unwrap_or(0),
                    )
                    .id(prop::FONT),
                );
                rows.push(
                    PropertyRow::integer("Font size", component.font_size, 6, 24)
                        .id(prop::SIZE)
                        .spin(),
                );
                rows.push(PropertyRow::bool("Bold", component.bold).id(prop::BOLD));
                rows.push(PropertyRow::bool("Italic", component.italic).id(prop::ITALIC));
                rows.push(
                    PropertyRow::choice(
                        "Alignment",
                        ALIGNS,
                        match component.align {
                            Alignment::Left => 0,
                            Alignment::Center => 1,
                            Alignment::Right => 2,
                        },
                    )
                    .id(prop::ALIGN),
                );
                rows.push(PropertyRow::bool("AutoSize", component.autosize).id(prop::AUTOSIZE));
                rows.push(
                    PropertyRow::choice(
                        "Frame",
                        Frame::ALL.iter().map(|f| f.name()),
                        component.frame.index(),
                    )
                    .id(prop::FRAME),
                );
                rows
            }
        }
    }

    fn apply_property(&mut self, ui: &mut Ui<Msg>, id: PropertyId, value: &Value) {
        match self.selection {
            Selection::Band(b) => {
                let band = &mut self.bands[b];
                match id {
                    prop::NAME => {
                        if let Some(text) = value.as_text()
                            && !text.trim().is_empty()
                        {
                            band.name = text.trim().to_owned();
                        }
                    }
                    prop::HEIGHT => {
                        if let Some(height) = value.as_integer() {
                            band.height = height.clamp(24, 320);
                        }
                    }
                    _ => {}
                }
            }
            Selection::Component(b, c) => {
                if c >= self.bands[b].components.len() {
                    return;
                }
                let band_width = self.settings.printable().width;
                let band_height = self.bands[b].height;
                let component = &mut self.bands[b].components[c];
                match id {
                    prop::NAME => {
                        if let Some(text) = value.as_text()
                            && !text.trim().is_empty()
                        {
                            component.name = text.trim().to_owned();
                        }
                    }
                    prop::LEFT => {
                        if let Some(left) = value.as_integer() {
                            component.left = left.clamp(0, band_width - component.width);
                        }
                    }
                    prop::TOP => {
                        if let Some(top) = value.as_integer() {
                            component.top = top.clamp(0, band_height - component.height);
                        }
                    }
                    prop::WIDTH => {
                        if let Some(width) = value.as_integer() {
                            component.width = width.clamp(8, band_width - component.left);
                        }
                    }
                    prop::HEIGHT => {
                        if let Some(height) = value.as_integer() {
                            component.height = height.clamp(4, band_height - component.top);
                        }
                    }
                    prop::CAPTION => {
                        if let Some(text) = value.as_text() {
                            component.caption = text.to_owned();
                        }
                    }
                    prop::DATA_FIELD => {
                        if let Some(text) = value.as_text() {
                            component.data = text.to_owned();
                        }
                    }
                    prop::EXPRESSION => {
                        if let Some(text) = value.as_text() {
                            component.data = text.to_owned();
                        }
                    }
                    prop::SYSTEM => {
                        if let Some(index) = value.as_index()
                            && let Some(system) = SystemKind::ALL.get(index)
                        {
                            component.system = *system;
                        }
                    }
                    prop::FONT => {
                        if let Some(index) = value.as_index()
                            && let Some(font) = FONTS.get(index)
                        {
                            component.font = (*font).to_owned();
                        }
                    }
                    prop::SIZE => {
                        if let Some(size) = value.as_integer() {
                            component.font_size = size.clamp(6, 24);
                        }
                    }
                    prop::BOLD => {
                        if let Some(on) = value.as_bool() {
                            component.bold = on;
                        }
                    }
                    prop::ITALIC => {
                        if let Some(on) = value.as_bool() {
                            component.italic = on;
                        }
                    }
                    prop::ALIGN => {
                        if let Some(index) = value.as_index() {
                            component.align = match index {
                                1 => Alignment::Center,
                                2 => Alignment::Right,
                                _ => Alignment::Left,
                            };
                        }
                    }
                    prop::AUTOSIZE => {
                        if let Some(on) = value.as_bool() {
                            component.autosize = on;
                        }
                    }
                    prop::FRAME => {
                        if let Some(index) = value.as_index() {
                            component.frame = Frame::from_index(index);
                        }
                    }
                    _ => {}
                }
                if component.autosize
                    && matches!(
                        component.kind,
                        Kind::Label | Kind::DbField | Kind::Expression
                    )
                {
                    let text = component.shown_text();
                    let measured = ui.text_size(&text, component.bold).width;
                    component.width = (measured + 6).clamp(8, band_width - component.left);
                }
            }
            Selection::None => {}
        }
        self.rebuild_pages();
        self.sync_properties(ui);
        self.sync_tree(ui);
        self.describe_selection(ui);
        self.paint_design(ui);
    }

    fn tree_select(&mut self, ui: &mut Ui<Msg>, node: Option<NodeId>) {
        let key = node.and_then(|node| ui[self.tree].key(node).map(str::to_owned));
        let selection = match key.as_deref() {
            Some("report") => Some(Selection::None),
            Some(key) if key.starts_with("band-") => key[5..].parse().ok().map(Selection::Band),
            Some(key) if key.starts_with("comp-") => {
                let mut parts = key[5..].split('-');
                let b = parts.next().and_then(|v| v.parse().ok());
                let c = parts.next().and_then(|v| v.parse().ok());
                b.zip(c).map(|(b, c)| Selection::Component(b, c))
            }
            _ => None,
        };
        if let Some(selection) = selection {
            self.selection = selection;
            self.sync_properties(ui);
            self.describe_selection(ui);
            self.paint_design(ui);
        }
    }

    fn describe_selection(&mut self, ui: &mut Ui<Msg>) {
        let text = match self.selection {
            Selection::None => "Report selected".to_owned(),
            Selection::Band(b) => format!("{} band selected", self.bands[b].kind.name()),
            Selection::Component(b, c) => format!("{} selected", self.bands[b].components[c].name),
        };
        self.message = text;
        self.sync_status(ui);
    }

    fn sync_status(&mut self, ui: &mut Ui<Msg>) {
        let status = self.status;
        let page = self.page_size();
        ui[status].set_text(0, self.message.clone());
        ui[status].set_text(
            1,
            format!(
                "{} {} · {} × {} px",
                self.settings.paper.name().split(' ').next().unwrap_or("A4"),
                if self.settings.landscape {
                    "landscape"
                } else {
                    "portrait"
                },
                page.width,
                page.height
            ),
        );
        ui[status].set_text(
            2,
            format!(
                "100% · {}",
                match self.units {
                    Units::Cm => "centimetres",
                    Units::In => "inches",
                }
            ),
        );
    }

    fn set_message(&mut self, ui: &mut Ui<Msg>, text: impl Into<String>) {
        self.message = text.into();
        self.sync_status(ui);
    }

    // --- Drawing ------------------------------------------------------------------------

    fn paint_design(&mut self, ui: &mut Ui<Msg>) {
        let size = self.canvas_size();
        let page = Rect::new(
            PAGE_X,
            PAGE_Y,
            self.page_size().width,
            self.page_size().height,
        );
        let (left, top, right, bottom) = self.settings.margin_px();
        let printable = Rect::new(
            page.x + left,
            page.y + top,
            page.width - left - right,
            page.height - top - bottom,
        );
        let mut bands = Vec::new();
        for (index, band) in self.bands.iter().enumerate() {
            let rect = self.band_rect(index);
            let tab = Rect::new(rect.x - 18, rect.y, 12, rect.height);
            let mut comps = Vec::new();
            for component in &band.components {
                let rect = Rect::new(
                    rect.x + component.left,
                    rect.y + component.top,
                    component.width,
                    component.height,
                );
                let text = component.shown_text();
                let bold = component.bold;
                let width = if text.is_empty() {
                    0
                } else {
                    ui.text_size(&text, bold).width
                };
                let text_x = match component.align {
                    Alignment::Left => rect.x + 2,
                    Alignment::Center => rect.x + (rect.width - width) / 2,
                    Alignment::Right => rect.right() - width - 2,
                };
                let color = match component.kind {
                    Kind::DbField | Kind::Expression | Kind::SystemData => NAVY,
                    Kind::RichText => Color::rgb(0x606060),
                    Kind::ChildBand | Kind::GroupBand => Color::rgb(0x204080),
                    _ => INK,
                };
                comps.push(DesignComp {
                    rect,
                    kind: component.kind,
                    text,
                    text_x,
                    bold,
                    color,
                    frame: component.frame,
                });
            }
            bands.push(DesignBand {
                rect,
                kind: band.kind,
                tab,
                comps,
            });
        }
        let selection = match self.selection {
            Selection::Component(b, c) => Some(self.comp_rect(b, c)),
            Selection::Band(b) => Some(self.band_rect(b)),
            Selection::None => None,
        };
        let paint = DesignPaint {
            size,
            page,
            printable,
            columns: self.settings.columns,
            bands,
            selection,
        };
        let units = self.units;
        ui[self.page].draw(move |d| draw_design(d, &paint, units));
    }

    fn preview_scale(&self) -> f32 {
        let page = self.page_size();
        let viewport = self
            .preview
            .as_ref()
            .map(|p| p.viewport)
            .unwrap_or(Size::new(820, 580));
        match self.preview.as_ref().map(|p| p.zoom) {
            Some(Zoom::Fit) | None => ((viewport.width - 40) as f32 / page.width as f32)
                .min((viewport.height - 40) as f32 / page.height as f32),
            Some(Zoom::Width) => (viewport.width - 40) as f32 / page.width as f32,
            Some(Zoom::OneToOne) => 1.0,
        }
        .max(0.05)
    }

    /// Builds one page at 100% in page pixels: every line, frame and text cell the preview
    /// draws. The rasterizer renders this once and the zoom scales the image.
    fn page_scene(&self, page_index: usize) -> PageScene {
        let page = self.page_size();
        let (left, top, _, _) = self.settings.margin_px();
        let printable = self.settings.printable().width;
        let rows = orders();
        let groups = group_ranges(&rows);
        let total = self.pages.len();
        let number = page_index + 1;
        let mut ops = Vec::new();
        let Some(current) = self.pages.get(page_index) else {
            return PageScene {
                width: page.width,
                height: page.height,
                ops,
            };
        };
        let text = |ops: &mut Vec<SceneOp>, value: &str, x: i32, y: i32, bold: bool| {
            if value.is_empty() {
                return;
            }
            let size = self.report_font.line_size(value, 8, bold);
            ops.push(SceneOp::Text {
                rect: Rect::new(x, y, size.width, size.height),
                text: value.to_owned(),
                bold,
            });
        };
        for item in &current.items {
            if let FlowKind::GroupHeader(group) = item.kind {
                let (start, end) = groups[group];
                let x = left;
                let y = top + item.y + 2;
                let name = rows[start].customer;
                text(&mut ops, name, x + 2, y, true);
                let count = format!("{} orders", end - start);
                let width = self.report_font.line_size(&count, 8, false).width;
                text(&mut ops, &count, x + printable - width - 2, y, false);
                ops.push(SceneOp::Line {
                    from: Point::new(x, y + 20),
                    to: Point::new(x + printable, y + 20),
                });
                continue;
            }
            let band = match item.kind {
                FlowKind::PageHeader => Some(BandKind::PageHeader),
                FlowKind::Title => Some(BandKind::Title),
                FlowKind::ColumnHeader => Some(BandKind::ColumnHeader),
                FlowKind::Detail(_) => Some(BandKind::Detail),
                FlowKind::GroupFooter(_) => Some(BandKind::GroupFooter),
                FlowKind::Summary => Some(BandKind::Summary),
                FlowKind::PageFooter => Some(BandKind::PageFooter),
                FlowKind::GroupHeader(_) => None,
            };
            let Some(band) = band else { continue };
            for component in &self.bands[band.index()].components {
                let rect = Rect::new(
                    left + component.left,
                    top + item.y + component.top,
                    component.width,
                    component.height,
                );
                if component.kind == Kind::Shape {
                    if component.height <= 2 {
                        ops.push(SceneOp::Line {
                            from: Point::new(rect.x, rect.y),
                            to: Point::new(rect.right(), rect.y),
                        });
                    } else {
                        frame_lines(&mut ops, rect);
                    }
                } else {
                    let value = self.preview_text(component, item, number, total, &rows, &groups);
                    let width = self.report_font.line_size(&value, 8, component.bold).width;
                    let x = match component.align {
                        Alignment::Left => rect.x + 2,
                        Alignment::Center => rect.x + (rect.width - width) / 2,
                        Alignment::Right => rect.right() - width - 2,
                    };
                    text(&mut ops, &value, x, rect.y + 1, component.bold);
                }
                match component.frame {
                    Frame::Box => frame_lines(&mut ops, rect),
                    Frame::Top => ops.push(SceneOp::Line {
                        from: Point::new(rect.x, rect.y),
                        to: Point::new(rect.right(), rect.y),
                    }),
                    Frame::Bottom => ops.push(SceneOp::Line {
                        from: Point::new(rect.x, rect.bottom() - 1),
                        to: Point::new(rect.right(), rect.bottom() - 1),
                    }),
                    Frame::None => {}
                }
            }
        }
        PageScene {
            width: page.width,
            height: page.height,
            ops,
        }
    }

    /// Renders a 100% page scene into an opaque white RGBA image.
    fn rasterize_page(&self, scene: &PageScene) -> Image {
        let mut raster = Raster::new(scene.width, scene.height);
        for op in &scene.ops {
            match op {
                SceneOp::Line { from, to } => raster.line(*from, *to),
                SceneOp::Text { rect, text, bold } => {
                    let image = self.report_font.render_line(text, 8, *bold, INK);
                    raster.blit(rect.x, rect.y, &image);
                }
            }
        }
        raster.image()
    }

    fn paint_preview(&mut self, ui: &mut Ui<Msg>) {
        let Some(preview) = &self.preview else {
            return;
        };
        let page_index = preview.page;
        let zoom = preview.zoom;
        let scale = self.preview_scale();
        let scale_milli = (scale * 1000.0).round() as i32;
        let page_size = self.page_size();
        let display = Size::new(
            ((page_size.width as f32 * scale).round() as i32).max(1),
            ((page_size.height as f32 * scale).round() as i32).max(1),
        );
        let (canvas, page_rect) = if zoom == Zoom::Fit {
            let canvas = preview.viewport;
            (
                canvas,
                Rect::new(
                    ((canvas.width - display.width) / 2).max(0),
                    ((canvas.height - display.height) / 2).max(0),
                    display.width,
                    display.height,
                ),
            )
        } else {
            let canvas = Size::new(
                (display.width + 80).max(preview.viewport.width),
                (display.height + 80).max(preview.viewport.height),
            );
            (
                canvas,
                Rect::new(
                    ((canvas.width - display.width) / 2).max(20),
                    40,
                    display.width,
                    display.height,
                ),
            )
        };
        let stale = preview
            .cache
            .as_ref()
            .is_none_or(|cache| cache.page != page_index || cache.revision != self.revision);
        if stale {
            let scene = self.page_scene(page_index);
            let source = self.rasterize_page(&scene);
            let preview = self.preview.as_mut().expect("the preview is open");
            preview.cache = Some(PageCache {
                page: page_index,
                revision: self.revision,
                scale_milli,
                source: source.clone(),
                display,
                page_rect,
                canvas,
            });
            let view = preview.page_view;
            ui[view].renderer_mut().set_page(source);
        } else if let Some(cache) = &mut self.preview.as_mut().expect("the preview is open").cache {
            cache.scale_milli = scale_milli;
            cache.display = display;
            cache.page_rect = page_rect;
            cache.canvas = canvas;
        }
        let preview = self.preview.as_ref().expect("the preview is open");
        let workspace = preview.workspace;
        let view = preview.page_view;
        ui[workspace].set_bounds(0, 0, canvas.width, canvas.height);
        ui[workspace].draw(move |d| {
            d.fill_rect(Rect::new(0, 0, canvas.width, canvas.height), PREVIEW_BACK);
            d.fill_rect(page_rect.translate(Point::new(3, 3)), SHADOW);
            d.fill_rect(page_rect, WHITE);
            d.frame_rect(
                Rect::new(
                    page_rect.x - 1,
                    page_rect.y - 1,
                    page_rect.width + 2,
                    page_rect.height + 2,
                ),
                PAGE_FRAME,
            );
        });
        ui[view].set_bounds(page_rect.x, page_rect.y, display.width, display.height);
        self.sync_preview_status(ui);
    }

    fn preview_text(
        &self,
        component: &Component,
        item: &PageItem,
        page: usize,
        total: usize,
        rows: &[Order],
        groups: &[(usize, usize)],
    ) -> String {
        match component.kind {
            Kind::Label | Kind::RichText => component.caption.clone(),
            Kind::DbField => match item.kind {
                FlowKind::Detail(row) => rows
                    .get(row)
                    .map(|order| field_value(order, &component.data))
                    .unwrap_or_default(),
                _ => String::new(),
            },
            Kind::Expression => {
                let (group, row) = match item.kind {
                    FlowKind::GroupFooter(group) => (Some(group), None),
                    FlowKind::Detail(row) => (None, Some(row)),
                    _ => (None, None),
                };
                self.expression_value(&component.data, group, row, rows, groups)
            }
            Kind::SystemData => self.system_text(component.system, page, total),
            Kind::Shape | Kind::Image | Kind::ChildBand | Kind::GroupBand => String::new(),
        }
    }

    fn expression_value(
        &self,
        expression: &str,
        group: Option<usize>,
        row: Option<usize>,
        rows: &[Order],
        groups: &[(usize, usize)],
    ) -> String {
        let upper = expression.to_ascii_uppercase();
        if upper.contains("COUNT") {
            let count = match group {
                Some(group) => groups[group].1 - groups[group].0,
                None => rows.len(),
            };
            return count.to_string();
        }
        if upper.contains("SUM") {
            let cents: i64 = match group {
                Some(group) => rows[groups[group].0..groups[group].1]
                    .iter()
                    .map(|o| o.amount)
                    .sum(),
                None => rows.iter().map(|o| o.amount).sum(),
            };
            return money(cents);
        }
        if let Some(row) = row {
            if upper.contains("AMOUNT") {
                return money(rows[row].amount);
            }
            return field_value(&rows[row], expression);
        }
        String::new()
    }

    fn system_text(&self, system: SystemKind, page: usize, total: usize) -> String {
        match system {
            SystemKind::PageNo => match self.settings.numbering {
                Numbering::None => String::new(),
                _ => format!("Page {page}"),
            },
            SystemKind::PageNofM => match self.settings.numbering {
                Numbering::PageNofM => format!("Page {page} of {total}"),
                Numbering::NofM => format!("{page} of {total}"),
                Numbering::PageNo => format!("Page {page}"),
                Numbering::None => String::new(),
            },
            SystemKind::Date => report_date(),
            SystemKind::Title => self.settings.title.clone(),
        }
    }

    // --- Preview window -----------------------------------------------------------------

    fn open_preview(&mut self, ui: &mut Ui<Msg>) {
        if self.preview.is_some() {
            return;
        }
        let mut form = ui
            .form()
            .caption("Print Preview - Report1")
            .icon(glyphs::app_icon())
            .size(880, 680)
            .modal(self.main)
            .maximized()
            .on_close(Msg::PreviewClose);
        let form_id = form.id();
        let toolbar = form.add(preview_toolbar());
        let status = form.add(
            StatusBar::new()
                .panel(StatusPanel::new("Page 1 of 1").spring())
                .panel(StatusPanel::new("Fit").width(150))
                .panel(StatusPanel::new("Report1").width(160)),
        );
        let scroll = form.add(ScrollBox::new().align(Align::Client));
        // An invisible client-aligned probe reports the scroll box's real viewport, so Zoom
        // to fit fills a preview window that opens maximized on any monitor.
        form.add_to(
            scroll,
            Canvas::new()
                .align(Align::Client)
                .on_resize(Msg::PreviewViewport),
        );
        let workspace = form.add_to(scroll, Canvas::new().bounds(0, 0, 820, 580));
        let page_view = form.add_to(
            scroll,
            Viewport::new(PageRenderer::new()).bounds(0, 0, 794, 1123),
        );
        let outer = ui
            .form_rect(self.main)
            .map(|rect| rect.size())
            .unwrap_or(Size::new(1120, 720));
        let viewport = Size::new((outer.width - 8).max(200), (outer.height - 70).max(160));
        self.preview = Some(Preview {
            form: form_id,
            workspace,
            page_view,
            status,
            page: 0,
            zoom: Zoom::Fit,
            viewport,
            cache: None,
        });
        let _ = toolbar;
        self.paint_preview(ui);
        self.sync_preview_status(ui);
    }

    fn close_preview(&mut self, ui: &mut Ui<Msg>) {
        if let Some(preview) = self.preview.take() {
            ui.close(preview.form);
        }
    }

    fn preview_nav(&mut self, ui: &mut Ui<Msg>, nav: PreviewNav) {
        let total = self.pages.len();
        let Some(preview) = &mut self.preview else {
            return;
        };
        preview.page = match nav {
            PreviewNav::First => 0,
            PreviewNav::Prior => preview.page.saturating_sub(1),
            PreviewNav::Next => (preview.page + 1).min(total.saturating_sub(1)),
            PreviewNav::Last => total.saturating_sub(1),
        };
        self.paint_preview(ui);
    }

    fn preview_zoom(&mut self, ui: &mut Ui<Msg>, zoom: Zoom) {
        let Some(preview) = &mut self.preview else {
            return;
        };
        preview.zoom = zoom;
        self.paint_preview(ui);
    }

    fn sync_preview_status(&mut self, ui: &mut Ui<Msg>) {
        let Some(preview) = &self.preview else {
            return;
        };
        let status = preview.status;
        let page = preview.page + 1;
        let total = self.pages.len();
        ui[status].set_text(0, format!("Page {page} of {total}"));
        let scale = (self.preview_scale() * 100.0).round() as i32;
        ui[status].set_text(
            1,
            match preview.zoom {
                Zoom::Fit => format!("Fit ({scale}%)"),
                Zoom::OneToOne => "100%".to_owned(),
                Zoom::Width => format!("Zoom width ({scale}%)"),
            },
        );
        ui[status].set_text(2, self.settings.title.clone());
    }

    // --- Settings dialog ----------------------------------------------------------------

    fn open_settings(&mut self, ui: &mut Ui<Msg>) {
        if self.settings_dialog.is_some() {
            return;
        }
        let draft = self.settings.clone();
        let mut form = ui
            .form()
            .caption("Report Settings")
            .icon(glyphs::app_icon())
            .size(350, 342)
            .border(BorderStyle::Dialog)
            .modal(self.main)
            .centered()
            .on_close(Msg::SettingsCancel);
        let form_id = form.id();
        let pages = form.add(PageControl::new().bounds(8, 8, 334, 250));

        // --- Paper ---------------------------------------------------------------------
        let paper_page = form.add_to(pages, TabSheet::new("Paper"));
        let paper_box = form.add_to(
            paper_page,
            GroupBox::new("Paper size").bounds(12, 12, 200, 74),
        );
        let paper = form.add_to(
            paper_box,
            ComboBox::new()
                .style(ComboStyle::DropDownList)
                .items(Paper::ALL.iter().map(|p| p.name()))
                .with_selected(
                    Paper::ALL
                        .iter()
                        .position(|p| *p == draft.paper)
                        .unwrap_or(0),
                )
                .bounds(10, 22, 180, 21)
                .on_change(|row| Msg::SettingsPaper(row.unwrap_or(0))),
        );
        let orientation = form.add_to(
            paper_page,
            GroupBox::new("Orientation").bounds(12, 96, 200, 74),
        );
        let portrait = form.add_to(
            orientation,
            RadioButton::new("&Portrait")
                .checked(!draft.landscape)
                .bounds(12, 22, 170, 17)
                .on_select(Msg::SettingsOrientation(false)),
        );
        let landscape = form.add_to(
            orientation,
            RadioButton::new("&Landscape")
                .checked(draft.landscape)
                .bounds(12, 44, 170, 17)
                .on_select(Msg::SettingsOrientation(true)),
        );
        form.add_to(
            paper_page,
            Label::new(
                "The page is measured at 96 DPI. Landscape swaps the paper's width and height \
                 and moves every band to the new printable area.",
            )
            .word_wrap(true)
            .bounds(224, 12, 100, 158),
        );

        // --- Margins -------------------------------------------------------------------
        let margin_page = form.add_to(pages, TabSheet::new("Margins"));
        let mut spins = Vec::new();
        for (index, (label, value)) in [
            ("&Left:", draft.margins.left),
            ("&Top:", draft.margins.top),
            ("&Right:", draft.margins.right),
            ("&Bottom:", draft.margins.bottom),
        ]
        .into_iter()
        .enumerate()
        {
            form.add_to(
                margin_page,
                Label::new(label).bounds(20, 24 + index as i32 * 30, 80, 14),
            );
            let handle = form.add_to(
                margin_page,
                SpinEdit::new()
                    .range(5, 50)
                    .with_value(value)
                    .bounds(104, 21 + index as i32 * 30, 64, 21)
                    .on_change(move |value| {
                        let margin = [Margin::Left, Margin::Top, Margin::Right, Margin::Bottom]
                            [index.min(3)];
                        Msg::SettingsMargin(margin, value)
                    }),
            );
            spins.push(handle);
        }
        form.add_to(
            margin_page,
            Label::new("All margins are in millimetres; the printable area shown on the design page follows them.")
                .word_wrap(true)
                .bounds(196, 24, 128, 120),
        );

        // --- Columns -------------------------------------------------------------------
        let columns_page = form.add_to(pages, TabSheet::new("Columns"));
        form.add_to(columns_page, Label::new("&Columns:").bounds(20, 24, 80, 14));
        let columns = form.add_to(
            columns_page,
            SpinEdit::new()
                .range(1, 3)
                .with_value(draft.columns)
                .bounds(104, 21, 64, 21)
                .on_change(Msg::SettingsColumns),
        );
        form.add_to(
            columns_page,
            Label::new("Column &gap:").bounds(20, 54, 80, 14),
        );
        let gap = form.add_to(
            columns_page,
            SpinEdit::new()
                .range(2, 20)
                .with_value(draft.column_gap)
                .bounds(104, 51, 64, 21)
                .on_change(Msg::SettingsGap),
        );
        form.add_to(
            columns_page,
            Label::new("The demo draws the column guides on the page; detail rows stay in the first column.")
                .word_wrap(true)
                .bounds(196, 24, 128, 120),
        );

        // --- Title and page numbering --------------------------------------------------
        let title_page = form.add_to(pages, TabSheet::new("Title"));
        form.add_to(
            title_page,
            Label::new("Report &title:").bounds(20, 24, 90, 14),
        );
        let title = form.add_to(
            title_page,
            Edit::new(draft.title.as_str())
                .bounds(20, 42, 290, 21)
                .on_change(Msg::SettingsTitle),
        );
        form.add_to(
            title_page,
            Label::new("Page &numbering:").bounds(20, 76, 90, 14),
        );
        let numbering = form.add_to(
            title_page,
            ComboBox::new()
                .style(ComboStyle::DropDownList)
                .items(Numbering::ALL.iter().map(|n| n.name()))
                .with_selected(draft.numbering.index())
                .bounds(20, 94, 150, 21)
                .on_change(|row| Msg::SettingsNumbering(row.unwrap_or(1))),
        );

        form.add(
            Button::new("OK")
                .bounds(182, 268, 75, 23)
                .default(true)
                .on_click(Msg::SettingsOk),
        );
        form.add(
            Button::new("Cancel")
                .bounds(263, 268, 75, 23)
                .cancel(true)
                .on_click(Msg::SettingsCancel),
        );

        self.settings_dialog = Some(SettingsDialog {
            form: form_id,
            paper,
            portrait,
            landscape,
            left: spins[0],
            top: spins[1],
            right: spins[2],
            bottom: spins[3],
            columns,
            gap,
            title,
            numbering,
            draft,
        });
    }

    fn settings_mut(&mut self) -> Option<&mut SettingsDialog> {
        self.settings_dialog.as_mut()
    }

    fn apply_settings(&mut self, ui: &mut Ui<Msg>, settings: Settings) {
        self.settings = settings;
        let title = self.settings.title.clone();
        if let Some(c) = self.find_component(BandKind::Title.index(), "ReportTitle") {
            self.bands[BandKind::Title.index()].components[c].caption = title;
        }
        let printable = self.settings.printable().width;
        for band in &mut self.bands {
            for component in &mut band.components {
                component.width = component.width.min(printable);
                component.left = component.left.clamp(0, printable - component.width);
            }
        }
        self.rebuild_pages();
        let size = self.canvas_size();
        ui[self.page].set_bounds(0, 0, size.width, size.height);
        if let Some(preview) = &mut self.preview {
            preview.page = preview.page.min(self.pages.len().saturating_sub(1));
        }
        self.sync_properties(ui);
        self.paint_design(ui);
        if self.preview.is_some() {
            self.paint_preview(ui);
        }
        self.sync_status(ui);
    }

    fn close_settings(&mut self, ui: &mut Ui<Msg>) {
        if let Some(dialog) = self.settings_dialog.take() {
            ui.close(dialog.form);
        }
    }

    // --- Themes and menus ---------------------------------------------------------------

    fn apply_theme(&mut self, ui: &mut Ui<Msg>, choice: ThemeChoice) {
        self.theme = choice;
        ui.set_theme(choice.build());
        if let Some(menu) = ui.menu_mut(self.main) {
            check_theme(menu, choice);
        }
        self.paint_design(ui);
        if self.preview.is_some() {
            self.paint_preview(ui);
        }
        self.sync_status(ui);
    }
}

enum Hit {
    Component(usize, usize, bool),
    Band(usize, bool),
    None,
}

// --- Menus, toolbars and glyph painting -------------------------------------------------

fn main_menu() -> Menu<Msg> {
    Menu::new()
        .submenu(
            "&File",
            Menu::new()
                .item(
                    MenuItem::new("&New")
                        .with_shortcut(Shortcut::ctrl('n'))
                        .on_click(Msg::Tool(Tool::New)),
                )
                .item(
                    MenuItem::new("&Open...")
                        .with_shortcut(Shortcut::ctrl('o'))
                        .enabled(false),
                )
                .item(
                    MenuItem::new("&Save")
                        .with_shortcut(Shortcut::ctrl('s'))
                        .enabled(false),
                )
                .separator()
                .item(
                    MenuItem::new("&Print...")
                        .with_shortcut(Shortcut::ctrl('p'))
                        .on_click(Msg::Tool(Tool::Print)),
                )
                .item(
                    MenuItem::new("Pre&view")
                        .with_shortcut(Shortcut::key(Key::F(9)))
                        .on_click(Msg::Preview),
                )
                .item(MenuItem::new("Report &Settings...").on_click(Msg::SettingsOpen))
                .separator()
                .item(MenuItem::new("E&xit").on_click(Msg::Exit)),
        )
        .submenu(
            "&Edit",
            Menu::new()
                .item(
                    MenuItem::new("&Undo")
                        .with_shortcut(Shortcut::ctrl('z'))
                        .enabled(false),
                )
                .item(MenuItem::new("&Redo").enabled(false))
                .separator()
                .item(MenuItem::new("Cu&t").enabled(false))
                .item(MenuItem::new("&Copy").enabled(false))
                .item(MenuItem::new("&Paste").enabled(false))
                .separator()
                .item(
                    MenuItem::new("&Delete")
                        .with_shortcut(Shortcut::key(Key::Delete))
                        .on_click(Msg::DeleteSelection),
                ),
        )
        .submenu(
            "&View",
            Menu::new()
                .submenu(
                    "&Toolbars",
                    Menu::new()
                        .item(MenuItem::new("&Standard").checked(true).enabled(false))
                        .item(MenuItem::new("&Component").checked(true).enabled(false)),
                )
                .item(MenuItem::new("Report &Tree").checked(true).enabled(false))
                .item(MenuItem::new("&Properties").checked(true).enabled(false))
                .separator()
                .submenu(
                    "&Ruler",
                    Menu::new()
                        .item(
                            MenuItem::new("&Centimetres")
                                .radio(true)
                                .checked(true)
                                .on_click(Msg::ToggleUnits(Units::Cm)),
                        )
                        .item(
                            MenuItem::new("&Inches")
                                .radio(true)
                                .on_click(Msg::ToggleUnits(Units::In)),
                        ),
                )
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
                .item(MenuItem::new("&Label").on_click(Msg::PickTool(Some(Kind::Label))))
                .item(MenuItem::new("&DB Field").on_click(Msg::PickTool(Some(Kind::DbField))))
                .item(MenuItem::new("&Expression").on_click(Msg::PickTool(Some(Kind::Expression))))
                .item(MenuItem::new("&System Data").on_click(Msg::PickTool(Some(Kind::SystemData))))
                .separator()
                .item(MenuItem::new("&Shape").on_click(Msg::PickTool(Some(Kind::Shape))))
                .item(MenuItem::new("&Image").on_click(Msg::PickTool(Some(Kind::Image))))
                .item(MenuItem::new("&Rich Text").on_click(Msg::PickTool(Some(Kind::RichText))))
                .separator()
                .item(MenuItem::new("&Child Band").on_click(Msg::PickTool(Some(Kind::ChildBand))))
                .item(MenuItem::new("&Group Band").on_click(Msg::PickTool(Some(Kind::GroupBand)))),
        )
        .submenu(
            "F&ormat",
            Menu::new()
                .submenu(
                    "&Align",
                    Menu::new()
                        .item(MenuItem::new("&Left").on_click(Msg::AlignSelection(Alignment::Left)))
                        .item(
                            MenuItem::new("&Center")
                                .on_click(Msg::AlignSelection(Alignment::Center)),
                        )
                        .item(
                            MenuItem::new("&Right").on_click(Msg::AlignSelection(Alignment::Right)),
                        ),
                )
                .item(MenuItem::new("&Font...").enabled(false))
                .separator()
                .item(MenuItem::new("Bring to &Front").enabled(false))
                .item(MenuItem::new("Send to &Back").enabled(false)),
        )
        .submenu(
            "&Report",
            Menu::new()
                .item(
                    MenuItem::new("&Preview")
                        .with_shortcut(Shortcut::key(Key::F(9)))
                        .on_click(Msg::Preview),
                )
                .item(MenuItem::new("Report Se&ttings...").on_click(Msg::SettingsOpen))
                .separator()
                .item(
                    MenuItem::new("&Group by Customer")
                        .checked(true)
                        .enabled(false),
                )
                .item(MenuItem::new("&Data Source...").enabled(false)),
        )
        .submenu(
            "&Help",
            Menu::new().item(MenuItem::new("&About Bevel Reports").on_click(Msg::About)),
        )
}

fn standard_toolbar() -> ToolBar<Msg> {
    let mut bar = ToolBar::new()
        .with_images(glyphs::images())
        .button_size(24, 22);
    for (tool, caption, image, enabled) in [
        (Tool::New, "New", icon::NEW, true),
        (Tool::Open, "Open", icon::OPEN, false),
        (Tool::Save, "Save", icon::SAVE, false),
        (Tool::Print, "Print", icon::PRINT, true),
    ] {
        bar = bar.button(
            ToolButton::new(caption)
                .image(image)
                .enabled(enabled)
                .hint(caption)
                .on_click_with(move || Msg::Tool(tool)),
        );
    }
    bar = bar.button(ToolButton::separator());
    bar = bar.button(
        ToolButton::new("Preview")
            .image(icon::PREVIEW)
            .hint("Print preview (F9)")
            .on_click(Msg::Preview),
    );
    bar = bar.button(ToolButton::separator());
    for (tool, caption, image, enabled) in [
        (Tool::Cut, "Cut", icon::CUT, false),
        (Tool::Copy, "Copy", icon::COPY, false),
        (Tool::Paste, "Paste", icon::PASTE, false),
    ] {
        bar = bar.button(
            ToolButton::new(caption)
                .image(image)
                .enabled(enabled)
                .hint(caption)
                .on_click_with(move || Msg::Tool(tool)),
        );
    }
    bar = bar.button(ToolButton::separator());
    for (tool, caption, image, enabled) in [
        (Tool::Undo, "Undo", icon::UNDO, false),
        (Tool::Redo, "Redo", icon::REDO, false),
    ] {
        bar = bar.button(
            ToolButton::new(caption)
                .image(image)
                .enabled(enabled)
                .hint(caption)
                .on_click_with(move || Msg::Tool(tool)),
        );
    }
    bar
}

fn component_toolbar() -> ToolBar<Msg> {
    let mut bar = ToolBar::new()
        .with_images(glyphs::images())
        .button_size(24, 22);
    bar = bar.button(
        ToolButton::check("Pointer")
            .image(icon::POINTER)
            .down(true)
            .grouped(true)
            .hint("Select objects")
            .on_click(Msg::PickTool(None)),
    );
    for kind in Kind::ALL {
        bar = bar.button(
            ToolButton::check(kind.name())
                .image(kind.icon())
                .grouped(true)
                .hint(format!("Place a {}", kind.name()))
                .on_click_with(move || Msg::PickTool(Some(kind))),
        );
    }
    bar
}

fn preview_toolbar() -> ToolBar<Msg> {
    let mut bar = ToolBar::new()
        .with_images(glyphs::images())
        .flat(true)
        .show_captions(true)
        .button_size(58, 38);
    for (caption, image, message) in [
        ("Fit", icon::FIT, Msg::PreviewZoom(Zoom::Fit)),
        ("100%", icon::ONE_TO_ONE, Msg::PreviewZoom(Zoom::OneToOne)),
        ("Width", icon::WIDTH, Msg::PreviewZoom(Zoom::Width)),
    ] {
        bar = bar.button(
            ToolButton::new(caption)
                .image(image)
                .hint(caption)
                .on_click_with(move || message.clone()),
        );
    }
    bar = bar.button(ToolButton::separator());
    for (caption, image, nav) in [
        ("First", icon::FIRST, PreviewNav::First),
        ("Prior", icon::PRIOR, PreviewNav::Prior),
        ("Next", icon::NEXT, PreviewNav::Next),
        ("Last", icon::LAST, PreviewNav::Last),
    ] {
        bar = bar.button(
            ToolButton::new(caption)
                .image(image)
                .hint(caption)
                .on_click_with(move || Msg::PreviewGo(nav)),
        );
    }
    bar = bar.button(ToolButton::separator());
    bar = bar.button(
        ToolButton::new("Print")
            .image(icon::PRINT)
            .hint("Print the report")
            .on_click(Msg::PreviewPrint),
    );
    bar = bar.button(
        ToolButton::new("Close")
            .image(icon::CLOSE)
            .hint("Close the preview")
            .on_click(Msg::PreviewClose),
    );
    bar
}

fn check_theme(menu: &mut Menu<Msg>, choice: ThemeChoice) {
    for item in menu.items_mut() {
        if let Some(submenu) = item.submenu_mut() {
            check_theme(submenu, choice);
        } else if let Some(theme) = match item.caption() {
            "&Classic" => Some(ThemeChoice::Classic),
            "&XP Luna" => Some(ThemeChoice::Xp),
            "&Vista" => Some(ThemeChoice::Vista),
            _ => None,
        } {
            item.set_checked(theme == choice);
        }
    }
}

fn draw_design(d: &mut Drawing, paint: &DesignPaint, units: Units) {
    d.fill_rect(
        Rect::new(0, 0, paint.size.width, paint.size.height),
        WORKSPACE,
    );
    let shadow = paint.page.translate(Point::new(4, 4));
    d.fill_rect(shadow, SHADOW);
    d.fill_rect(paint.page, WHITE);
    d.frame_rect(paint.page, PAGE_FRAME);

    // Margin guides: dotted through the printable area's four edges.
    dotted_line(
        d,
        paint.printable.x,
        paint.printable.y,
        paint.printable.x,
        paint.printable.bottom(),
    );
    dotted_line(
        d,
        paint.printable.right() - 1,
        paint.printable.y,
        paint.printable.right() - 1,
        paint.printable.bottom(),
    );
    dotted_line(
        d,
        paint.printable.x,
        paint.printable.y,
        paint.printable.right(),
        paint.printable.y,
    );
    dotted_line(
        d,
        paint.printable.x,
        paint.printable.bottom() - 1,
        paint.printable.right(),
        paint.printable.bottom() - 1,
    );

    // Column guides for a multi-column report.
    if paint.columns > 1 {
        for column in 1..paint.columns {
            let x = paint.printable.x + paint.printable.width * column / paint.columns;
            dotted_line(d, x, paint.printable.y, x, paint.printable.bottom());
        }
    }

    for band in &paint.bands {
        d.fill_rect(band.rect, WHITE);
        for y in (band.rect.y + 4..band.rect.bottom()).step_by(GRID as usize) {
            for x in (band.rect.x + 4..band.rect.right()).step_by(GRID as usize) {
                d.pixel(Point::new(x, y), GRID_DOT);
            }
        }
        d.line(
            Point::new(band.rect.x, band.rect.y),
            Point::new(band.rect.right(), band.rect.y),
            Color::rgb(0xb8b8b8),
        );
        d.fill_rect(band.tab, band.kind.color());
        d.frame_rect(band.tab, Color::rgb(0x303030));
        for (index, c) in band.kind.tab().chars().enumerate() {
            let y = band.tab.y + 2 + index as i32 * 10;
            if y + 12 < band.tab.bottom() {
                d.text(Point::new(band.tab.x + 3, y), c.to_string(), WHITE);
            }
        }
        // The bottom-edge resize splitter.
        let split = Rect::new(band.rect.x, band.rect.bottom() - 3, band.rect.width, 3);
        d.fill_rect(split, Color::rgb(0xe8e8e8));
        d.line(
            Point::new(split.x, split.y),
            Point::new(split.right(), split.y),
            Color::rgb(0xc0c0c0),
        );
        for dot in 0..3 {
            d.fill_rect(
                Rect::new(split.x + split.width / 2 - 6 + dot * 4, split.y + 1, 2, 1),
                Color::rgb(0x808080),
            );
        }
        for comp in &band.comps {
            match comp.kind {
                Kind::Shape => {
                    if comp.rect.height <= 2 {
                        d.line(
                            Point::new(comp.rect.x, comp.rect.y),
                            Point::new(comp.rect.right(), comp.rect.y),
                            Color::rgb(0x404040),
                        );
                    } else {
                        d.frame_rect(comp.rect, Color::rgb(0x404040));
                    }
                }
                Kind::Image => {
                    d.fill_rect(comp.rect, Color::rgb(0xf0f0f0));
                    d.frame_rect(comp.rect, Color::rgb(0x808080));
                    d.line(
                        Point::new(comp.rect.x, comp.rect.bottom() - 1),
                        Point::new(comp.rect.right(), comp.rect.y),
                        Color::rgb(0x909090),
                    );
                    d.text(
                        Point::new(comp.rect.x + 3, comp.rect.y + 3),
                        "Image",
                        Color::rgb(0x606060),
                    );
                }
                Kind::RichText | Kind::ChildBand | Kind::GroupBand => {
                    d.fill_rect(comp.rect, Color::rgb(0xeef2f8));
                    d.frame_rect(comp.rect, Color::rgb(0x808080));
                    if !comp.text.is_empty() {
                        d.push_clip(comp.rect);
                        if comp.bold {
                            d.bold_text(
                                Point::new(comp.text_x, comp.rect.y + 2),
                                &comp.text,
                                comp.color,
                            );
                        } else {
                            d.text(
                                Point::new(comp.text_x, comp.rect.y + 2),
                                &comp.text,
                                comp.color,
                            );
                        }
                        d.pop_clip();
                    }
                }
                _ => {
                    if !comp.text.is_empty() {
                        d.push_clip(comp.rect);
                        if comp.bold {
                            d.bold_text(
                                Point::new(comp.text_x, comp.rect.y + 2),
                                &comp.text,
                                comp.color,
                            );
                        } else {
                            d.text(
                                Point::new(comp.text_x, comp.rect.y + 2),
                                &comp.text,
                                comp.color,
                            );
                        }
                        d.pop_clip();
                    }
                }
            }
            match comp.frame {
                Frame::Box => {
                    d.frame_rect(comp.rect, INK);
                }
                Frame::Top => {
                    d.line(
                        Point::new(comp.rect.x, comp.rect.y),
                        Point::new(comp.rect.right(), comp.rect.y),
                        INK,
                    );
                }
                Frame::Bottom => {
                    d.line(
                        Point::new(comp.rect.x, comp.rect.bottom() - 1),
                        Point::new(comp.rect.right(), comp.rect.bottom() - 1),
                        INK,
                    );
                }
                Frame::None => {}
            }
        }
    }

    draw_rulers(d, paint, units);

    if let Some(rect) = paint.selection {
        d.frame_rect(rect, SELECT);
        for (x, y) in [
            (rect.x - 2, rect.y - 2),
            (rect.right() - 2, rect.y - 2),
            (rect.x - 2, rect.bottom() - 2),
            (rect.right() - 2, rect.bottom() - 2),
            (rect.x + rect.width / 2 - 2, rect.y - 2),
            (rect.x + rect.width / 2 - 2, rect.bottom() - 2),
            (rect.x - 2, rect.y + rect.height / 2 - 2),
            (rect.right() - 2, rect.y + rect.height / 2 - 2),
        ] {
            d.fill_rect(Rect::new(x, y, HANDLE, HANDLE), INK);
        }
    }
}

fn dotted_line(d: &mut Drawing, x0: i32, y0: i32, x1: i32, y1: i32) {
    let dx = x1 - x0;
    let dy = y1 - y0;
    let steps = dx.abs().max(dy.abs());
    if steps == 0 {
        return;
    }
    for i in (0..steps).step_by(4) {
        let x = x0 + dx * i / steps;
        let y = y0 + dy * i / steps;
        d.fill_rect(Rect::new(x, y, 1, 2), GUIDE);
    }
}

fn draw_rulers(d: &mut Drawing, paint: &DesignPaint, units: Units) {
    let top = Rect::new(
        paint.page.x,
        PAGE_Y - RULER - RULER_GAP,
        paint.page.width,
        RULER,
    );
    let left = Rect::new(
        PAGE_X - RULER - RULER_GAP,
        paint.page.y,
        RULER,
        paint.page.height,
    );
    d.fill_rect(top, RULER_FACE);
    d.fill_rect(left, RULER_FACE);
    d.fill_rect(Rect::new(left.x, top.y, RULER, RULER), RULER_FACE);
    d.frame_rect(top, RULER_LINE);
    d.frame_rect(left, RULER_LINE);
    let (step, minor, label) = match units {
        Units::Cm => (MM * 10.0, MM * 5.0, "cm"),
        Units::In => (96.0, 48.0, "in"),
    };
    d.text(
        Point::new(left.x + 3, top.y + 6),
        label,
        Color::rgb(0x303030),
    );
    let count = (paint.page.width as f32 / step).floor() as i32;
    for i in 0..=count * 2 {
        let x = paint.page.x + (i as f32 * minor).round() as i32;
        let major = i % 2 == 0;
        d.line(
            Point::new(x, top.bottom() - if major { 9 } else { 5 }),
            Point::new(x, top.bottom()),
            RULER_LINE,
        );
        if major {
            d.text(
                Point::new(x + 1, top.y + 6),
                (i / 2).to_string(),
                Color::rgb(0x303030),
            );
        }
    }
    let count = (paint.page.height as f32 / step).floor() as i32;
    for i in 0..=count * 2 {
        let y = paint.page.y + (i as f32 * minor).round() as i32;
        let major = i % 2 == 0;
        d.line(
            Point::new(left.right() - if major { 9 } else { 5 }, y),
            Point::new(left.right(), y),
            RULER_LINE,
        );
        if major && i > 0 {
            d.text(
                Point::new(left.x + 3, y - 6),
                (i / 2).to_string(),
                Color::rgb(0x303030),
            );
        }
    }
}

/// The four one-pixel sides of a frame.
fn frame_lines(ops: &mut Vec<SceneOp>, rect: Rect) {
    ops.push(SceneOp::Line {
        from: Point::new(rect.x, rect.y),
        to: Point::new(rect.right(), rect.y),
    });
    ops.push(SceneOp::Line {
        from: Point::new(rect.x, rect.bottom() - 1),
        to: Point::new(rect.right(), rect.bottom() - 1),
    });
    ops.push(SceneOp::Line {
        from: Point::new(rect.x, rect.y),
        to: Point::new(rect.x, rect.bottom()),
    });
    ops.push(SceneOp::Line {
        from: Point::new(rect.right() - 1, rect.y),
        to: Point::new(rect.right() - 1, rect.bottom()),
    });
}

/// The rule color every report frame and separator uses.
const RULE: Color = Color::rgb(0x404040);

/// A 100%-page RGBA raster the preview composites into.
struct Raster {
    width: i32,
    height: i32,
    pixels: Vec<u8>,
}

impl Raster {
    fn new(width: i32, height: i32) -> Self {
        Self {
            width,
            height,
            pixels: vec![0xff; (width * height * 4) as usize],
        }
    }

    fn set(&mut self, x: i32, y: i32, color: Color) {
        if x < 0 || y < 0 || x >= self.width || y >= self.height {
            return;
        }
        let at = ((y * self.width + x) * 4) as usize;
        self.pixels[at..at + 4].copy_from_slice(&[color.r, color.g, color.b, 0xff]);
    }

    fn line(&mut self, from: Point, to: Point) {
        let (mut x, mut y) = (from.x, from.y);
        let (dx, dy) = ((to.x - x).abs(), -(to.y - y).abs());
        let (sx, sy) = (if x < to.x { 1 } else { -1 }, if y < to.y { 1 } else { -1 });
        let mut error = dx + dy;
        loop {
            self.set(x, y, RULE);
            if x == to.x && y == to.y {
                break;
            }
            let e2 = 2 * error;
            if e2 >= dy {
                error += dy;
                x += sx;
            }
            if e2 <= dx {
                error += dx;
                y += sy;
            }
        }
    }

    /// Alpha-composites a line image (transparent outside its glyphs) over the white page.
    fn blit(&mut self, x: i32, y: i32, image: &Image) {
        for py in 0..image.height() as i32 {
            for px in 0..image.width() as i32 {
                let color = image.pixel(px as u32, py as u32);
                let alpha = u32::from(color.a);
                if alpha == 0 {
                    continue;
                }
                let (dx, dy) = (x + px, y + py);
                if dx < 0 || dy < 0 || dx >= self.width || dy >= self.height {
                    continue;
                }
                let at = ((dy * self.width + dx) * 4) as usize;
                let mix = |foreground: u8, background: u8| {
                    ((u32::from(foreground) * alpha + u32::from(background) * (255 - alpha) + 127)
                        / 255) as u8
                };
                self.pixels[at] = mix(color.r, self.pixels[at]);
                self.pixels[at + 1] = mix(color.g, self.pixels[at + 1]);
                self.pixels[at + 2] = mix(color.b, self.pixels[at + 2]);
                self.pixels[at + 3] = 0xff;
            }
        }
    }

    fn image(self) -> Image {
        Image::from_rgba(self.width as u32, self.height as u32, self.pixels)
            .expect("the page raster's pixel count")
    }
}

impl Application for Reports {
    type Message = Msg;

    fn init(ui: &mut Ui<Msg>) -> Self {
        let report_font = bevel::Font::from_bytes(FONT).expect("the bundled font is valid");
        ui.set_font(report_font.clone());
        let missing = theme_fonts::register(ui);
        if !missing.is_empty() {
            log::warn!(
                "theme fonts not found ({}); falling back to MS Sans Serif",
                missing.join(", ")
            );
        }
        let theme = initial_theme();
        ui.set_theme(theme.build());

        let mut form = ui
            .form()
            .caption("Bevel Reports - Orders.rpt")
            .icon(glyphs::app_icon())
            .size(OUTER.0, OUTER.1)
            .menu(main_menu())
            .on_key(|event| {
                if !event.pressed {
                    return None;
                }
                match event.key {
                    Key::F(9) => Some(Msg::Preview),
                    Key::Delete => Some(Msg::DeleteSelection),
                    _ => None,
                }
            })
            .on_close(Msg::Exit);
        let main = form.id();

        let std_toolbar = form.add(standard_toolbar().align(Align::Top));
        let comp_toolbar = form.add(component_toolbar().align(Align::Top));
        let status = form.add(
            StatusBar::new()
                .panel(StatusPanel::new("Ready").spring())
                .panel(StatusPanel::new("A4 portrait").width(190))
                .panel(StatusPanel::new("100%").width(150)),
        );

        let left = form.add(
            Panel::new()
                .align(Align::Left)
                .bounds(0, 0, TREE_WIDTH, 100)
                .bevel_outer(Bevel::None),
        );
        let props_panel = form.add_to(
            left,
            Panel::new()
                .align(Align::Bottom)
                .bounds(0, 0, TREE_WIDTH, PROPS_HEIGHT)
                .bevel_outer(Bevel::None),
        );
        let props_bar = form.add_to(
            props_panel,
            ToolBar::new()
                .flat(true)
                .show_captions(true)
                .button_size(66, 20)
                .button(
                    ToolButton::check("Properties")
                        .down(true)
                        .grouped(true)
                        .on_click(Msg::Status("Properties")),
                )
                .button(
                    ToolButton::new("Events")
                        .grouped(true)
                        .on_click(Msg::Status("No events in this demo")),
                )
                .align(Align::Top),
        );
        let properties = form.add_to(
            props_panel,
            PropertyGrid::new()
                .name("Properties")
                .align(Align::Client)
                .on_change(Msg::PropertyChanged)
                .on_select(Msg::PropertySelected)
                .on_activate(Msg::PropertySelected),
        );
        let _ = props_bar;
        let props_splitter = form.add_to(
            left,
            Splitter::new()
                .align(Align::Bottom)
                .bounds(0, 0, TREE_WIDTH, 4),
        );
        let _ = props_splitter;
        let tree = form.add_to(
            left,
            TreeView::new()
                .align(Align::Client)
                .with_images(glyphs::tree_images())
                .show_lines(true)
                .on_change(Msg::TreeSelect),
        );

        let splitter = form.add(Splitter::new().align(Align::Left));
        let _ = splitter;
        let page_panel = form.add(Panel::new().align(Align::Client).bevel_outer(Bevel::None));
        let scroll = form.add_to(
            page_panel,
            ScrollBox::new().align(Align::Client).fill_viewport(true),
        );
        let page = form.add_to(
            scroll,
            Canvas::new()
                .bounds(0, 0, 854, 1209)
                .on_mouse(|event| match event.kind {
                    MouseKind::Down(MouseButton::Left) => {
                        Some(Msg::CanvasDown(event.position, event.modifiers))
                    }
                    MouseKind::Move => Some(Msg::CanvasMove(
                        event.position,
                        event.buttons.left,
                        event.modifiers.alt,
                    )),
                    MouseKind::Up(MouseButton::Left) => {
                        Some(Msg::CanvasUp(event.position, event.modifiers.alt))
                    }
                    _ => None,
                }),
        );

        let mut app = Reports {
            main,
            std_toolbar,
            comp_toolbar,
            tree,
            properties,
            page,
            status,
            theme,
            report_font,
            revision: 0,
            settings: Settings::default(),
            bands: Vec::new(),
            selection: Selection::Band(BandKind::Detail.index()),
            pending_tool: None,
            drag: None,
            units: Units::Cm,
            pages: Vec::new(),
            preview: None,
            settings_dialog: None,
            message: "Ready".into(),
        };
        app.new_report();
        app.rebuild_pages();
        let size = app.canvas_size();
        ui[page].set_bounds(0, 0, size.width, size.height);
        app.sync_toolbar(ui);
        app.sync_tree(ui);
        app.sync_properties(ui);
        app.paint_design(ui);
        app.sync_status(ui);
        app
    }

    fn update(&mut self, message: Msg, ui: &mut Ui<Msg>) {
        match message {
            Msg::Ignore => {}
            Msg::Status(text) => self.set_message(ui, text),
            Msg::Exit => ui.close(self.main),
            Msg::Theme(choice) => self.apply_theme(ui, choice),
            Msg::Tool(tool) => match tool {
                Tool::New => {
                    self.settings = Settings::default();
                    self.new_report();
                    self.rebuild_pages();
                    let size = self.canvas_size();
                    ui[self.page].set_bounds(0, 0, size.width, size.height);
                    self.sync_toolbar(ui);
                    self.sync_tree(ui);
                    self.sync_properties(ui);
                    self.paint_design(ui);
                    self.set_message(ui, "New report");
                }
                Tool::Preview => self.open_preview(ui),
                Tool::Open
                | Tool::Save
                | Tool::Cut
                | Tool::Copy
                | Tool::Paste
                | Tool::Undo
                | Tool::Redo => self.set_message(ui, "This demo keeps its report in memory"),
                Tool::Print => self.open_preview(ui),
            },
            Msg::PickTool(kind) => {
                self.pending_tool = kind;
                self.sync_toolbar(ui);
                self.set_message(
                    ui,
                    match kind {
                        Some(kind) => format!("Click a band to place a {}", kind.name()),
                        None => "Select objects".into(),
                    },
                );
            }
            Msg::TreeSelect(node) => self.tree_select(ui, node),
            Msg::PropertyChanged(id, value) => self.apply_property(ui, id, &value),
            Msg::PropertySelected(_id) => {}
            Msg::CanvasDown(point, modifiers) => self.canvas_down(ui, point, modifiers),
            Msg::CanvasMove(point, left, alt) => self.canvas_move(ui, point, left, alt),
            Msg::CanvasUp(point, alt) => self.canvas_up(ui, point, alt),
            Msg::DeleteSelection => self.delete_selection(ui),
            Msg::AlignSelection(alignment) => self.align_selection(ui, alignment),
            Msg::ToggleUnits(units) => {
                self.units = units;
                if let Some(menu) = ui.menu_mut(self.main) {
                    check_units(menu, units);
                }
                self.paint_design(ui);
                self.sync_status(ui);
            }
            Msg::Preview => self.open_preview(ui),
            Msg::PreviewGo(nav) => self.preview_nav(ui, nav),
            Msg::PreviewZoom(zoom) => self.preview_zoom(ui, zoom),
            Msg::PreviewPrint => {
                if let Some(preview) = &self.preview {
                    let status = preview.status;
                    ui[status].set_text(2, format!("Printing {} pages", self.pages.len()));
                }
                log::info!("Bevel Reports printed {} pages", self.pages.len());
            }
            Msg::PreviewClose => self.close_preview(ui),
            Msg::PreviewViewport(size) => {
                if let Some(preview) = &mut self.preview
                    && preview.viewport != size
                {
                    preview.viewport = size;
                    self.paint_preview(ui);
                }
            }
            Msg::SettingsOpen => self.open_settings(ui),
            Msg::SettingsPaper(index) => {
                if let Some(dialog) = self.settings_mut() {
                    dialog.draft.paper = Paper::ALL.get(index).copied().unwrap_or(Paper::A4);
                }
            }
            Msg::SettingsOrientation(landscape) => {
                if let Some(dialog) = self.settings_mut() {
                    dialog.draft.landscape = landscape;
                }
            }
            Msg::SettingsMargin(margin, value) => {
                if let Some(dialog) = self.settings_mut() {
                    match margin {
                        Margin::Left => dialog.draft.margins.left = value,
                        Margin::Top => dialog.draft.margins.top = value,
                        Margin::Right => dialog.draft.margins.right = value,
                        Margin::Bottom => dialog.draft.margins.bottom = value,
                    }
                }
            }
            Msg::SettingsColumns(value) => {
                if let Some(dialog) = self.settings_mut() {
                    dialog.draft.columns = value;
                }
            }
            Msg::SettingsGap(value) => {
                if let Some(dialog) = self.settings_mut() {
                    dialog.draft.column_gap = value;
                }
            }
            Msg::SettingsTitle(text) => {
                if let Some(dialog) = self.settings_mut() {
                    dialog.draft.title = text;
                }
            }
            Msg::SettingsNumbering(index) => {
                if let Some(dialog) = self.settings_mut() {
                    dialog.draft.numbering = Numbering::from_index(index);
                }
            }
            Msg::SettingsOk => {
                if let Some(dialog) = self.settings_dialog.take() {
                    ui.close(dialog.form);
                    self.apply_settings(ui, dialog.draft);
                    self.set_message(ui, "Report settings applied");
                }
            }
            Msg::SettingsCancel => self.close_settings(ui),
            Msg::About => {
                ui.message_dialog(
                    self.main,
                    "Bevel Reports\n\nAn original banded report designer and print preview \
                     built with bevel.\n\nThe Orders dataset is a deterministic sample: forty \
                     rows in four customer groups. No report product's name, art or sample \
                     report is used.",
                    "About Bevel Reports",
                    MessageIcon::Information,
                    MessageButtons::Ok,
                    |_| Msg::Ignore,
                );
            }
        }
    }
}

fn check_units(menu: &mut Menu<Msg>, units: Units) {
    for item in menu.items_mut() {
        if let Some(submenu) = item.submenu_mut() {
            check_units(submenu, units);
        } else if let Some(unit) = match item.caption() {
            "&Centimetres" => Some(Units::Cm),
            "&Inches" => Some(Units::In),
            _ => None,
        } {
            item.set_checked(unit == units);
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

/// The theme named by `BEVEL_REPORTS_THEME`, `--theme=<name>` or (in the browser) `?theme=`.
fn initial_theme() -> ThemeChoice {
    if let Ok(name) = std::env::var("BEVEL_REPORTS_THEME")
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
    #[cfg(target_arch = "wasm32")]
    {
        if let Some(search) = web_sys::window().and_then(|window| window.location().search().ok()) {
            for pair in search.trim_start_matches('?').split('&') {
                if let Some(name) = pair.strip_prefix("theme=")
                    && let Some(theme) = theme_named(&name.replace("%20", " "))
                {
                    return theme;
                }
            }
        }
    }
    ThemeChoice::Classic
}

#[cfg(not(target_arch = "wasm32"))]
fn main() -> Result<(), bevel::Error> {
    env_logger::Builder::from_env(env_logger::Env::default().default_filter_or("info,wgpu=warn"))
        .init();
    bevel::run::<Reports>()
}

#[cfg(target_arch = "wasm32")]
fn main() {
    use wasm_bindgen::JsCast;
    let element = web_sys::window()
        .and_then(|window| window.document())
        .and_then(|document| document.get_element_by_id("app"))
        .and_then(|element| element.dyn_into::<web_sys::HtmlElement>().ok())
        .expect("the page has a #app element");
    if let Err(error) = bevel::run_in::<Reports>(element) {
        web_sys::console::error_1(&format!("{error}").into());
    }
}

#[cfg(all(test, not(target_arch = "wasm32")))]
mod tests;

#[cfg(all(test, not(target_arch = "wasm32")))]
mod site;
