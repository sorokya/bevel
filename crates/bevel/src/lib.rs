//! # bevel
//!
//! A cross-platform (desktop + WASM) GUI library for building apps that look and feel like
//! classic 2002-era Win32 applications, with Classic, XP and Vista themes.
//!
//! **Early development:** the API is incomplete and will change. See the
//! [repository](https://github.com/sorokya/bevel) for the design and progress.
//!
//! ```no_run
//! use bevel::{Application, Ui};
//!
//! struct Hello;
//!
//! impl Application for Hello {
//!     type Message = ();
//!
//!     fn init(ui: &mut Ui<()>) -> Self {
//!         ui.form().caption("Hello").size(300, 200);
//!         Hello
//!     }
//!
//!     fn update(&mut self, _message: (), _ui: &mut Ui<()>) {}
//! }
//!
//! fn main() -> Result<(), bevel::Error> {
//!     bevel::run::<Hello>()
//! }
//! ```

mod app;
mod color;
mod color_dialog;
mod command_bar;
mod commdlg;
mod date;
mod dialog;
mod dnd;
mod error;
mod font_dialog;
mod frame;
mod geometry;
mod image;
mod input;
mod keyboard;
mod layout;
mod menu;
mod paint;
mod platform;
mod popup;
mod render;
mod scroll;
mod task;
mod text;
pub mod theme;
mod tooltip;
mod widget;
pub mod widgets;

pub use app::{Application, FormBuilder, FormId, KeyboardCues, Parent, Sender, TimerId, Ui};
pub use color::Color;
pub use color::{color_to_hsl, hsl_to_color};
pub use color_dialog::ColorDialog;
pub use command_bar::CommandBarStyle;
#[cfg(not(target_arch = "wasm32"))]
pub use commdlg::StdFileSystem;
pub use commdlg::{
    FileDialog, FileDialogAction, FileDialogMode, FileDialogOptions, FileDialogResult, FileEntry,
    FileFilter, FileSystem, FileView, FindAction, FindDialog, FindDialogOptions, FindDirection,
    FindMatch, FindRequest, MemoryFileSystem, Place, PlacesBar, find_next, replace_all,
};
pub use date::{Date, Time, Weekday, days_in_month, is_leap_year, month_name};
pub use dialog::{MessageButtons, MessageIcon, ModalResult};
pub use dnd::{DRAG_THRESHOLD, DragData, DropEffect, DroppedFile, ListViewDrag, TextDrag};
pub use error::{Error, ErrorKind};
pub use font_dialog::{FontChoice, FontDialog, FontFamily};
pub use frame::BorderStyle;
pub use geometry::{Point, Rect, Size};
pub use image::{Image, ImageList};
pub use input::{
    Key, KeyEvent, LockKeyState, LockKeys, Modifiers, MouseButton, MouseButtons, MouseEvent,
    MouseKind,
};
pub use menu::{Menu, MenuBarButton, MenuBarButtonKind, MenuItem, Shortcut};
pub use platform::run;
#[cfg(target_arch = "wasm32")]
pub use platform::run_in;
pub use scroll::Orientation;
pub use task::{MaybeSend, Task};
pub use text::{Font, StrikeInfo, TextRole, TextRotation, TextStyle};
pub use theme::classic::{Metrics, Scheme};
pub use theme::{FontRole, FontRoles, PartMargins, PartState, Theme, ThemeMetrics, ThemePart};
pub use tooltip::TooltipOptions;
/// The wgpu version bevel draws with, for [`ViewportRenderer`]s.
pub use wgpu;
pub use widget::{Accessible, Align, Anchors, Constraints, Container, Handle, Role, Widget};
pub use widgets::{
    Alignment, Bevel, Button, Canvas, CheckBox, CheckState, Column, ComboBox, ComboStyle,
    CompletionContext, CompletionItem, CompletionKind, CompletionStyle, CompletionTrigger,
    ComponentPalette, DateTimePicker, DateTimeValue, Decoration, DecorationStyle, DesignChange,
    DesignCreate, DesignEvent, DesignId, DesignItem, DesignKeyboard, DesignSurface, DirtyMarker,
    DockGroupLayout, DockHost, DockLayout, DockPanel, DockPanelLayout, DockPanelState, DockRect,
    DockSide, DockSizes, Drawing, DropPosition, DtpStyle, EdgeStyle, Edit, Grid, GridColumn,
    GridEdit, GridRowDetail, GroupBox, HandleStyle, Header, Highlighter, HoverHint, ImageView,
    Label, ListBox, ListGroup, ListItem, ListView, ListViewStyle, MarkId, MdiChild, MdiHost,
    MdiWindowId, MdiWindowInfo, MdiWindowState, Memo, MenuBarPreview, MenuPreviewEvent,
    MenuPreviewStyle, MonthCalendar, NodeId, PageControl, PaletteItem, PaletteLayout, PalettePage,
    PaletteProperties, PalettePropertiesEvent, Panel, PanelBevel, PanelWidth, PointerStyle,
    ProgressBar, ProgressStyle, PropertyGrid, PropertyId, PropertyKind, PropertyRow, PropertySort,
    RadioButton, ScrollBar, ScrollBars, ScrollBox, Signature, SignatureContext, Span, SpinEdit,
    Splitter, StatusBar, StatusPanel, TabControl, TabSheet, TickMarks, ToolBand, ToolBandCommand,
    ToolBandCustomize, ToolBandCustomizeModel, ToolBandCustomizeResult, ToolBandEntry,
    ToolBandLayout, ToolBar, ToolButton, ToolButtonStyle, TrackBar, TreeNode, TreeNodeDrag,
    TreeView, Value, Viewport, ViewportCx, ViewportRenderer,
};

/// Testing apps without a display: simulated input and snapshot tests.
#[cfg(not(target_arch = "wasm32"))]
pub mod testing {
    pub use crate::platform::headless::{Harness, Image};
    pub use crate::theme::coverage::record_requests;
}

/// The version of bevel this app was built with.
pub const VERSION: &str = env!("CARGO_PKG_VERSION");
