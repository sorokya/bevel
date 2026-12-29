//! The standard widgets (DESIGN.md §13).

mod button;
mod canvas;
mod check;
mod combo;
mod completion;
mod component_palette;
mod container;
mod datetime;
mod design_surface;
pub(crate) mod dock;
mod dropdown_panel;
mod edit;
mod grid;
mod header;
mod image_view;
mod label;
mod list;
mod list_view;
pub(crate) mod mdi;
mod memo;
mod menu_preview;
mod palette_properties;
mod pick_list;
mod progress;
mod property_grid;
mod scroll_box;
mod scrollbar;
mod spin;
mod splitter;
mod statusbar;
mod tabs;
pub(crate) mod tool_band;
mod tool_band_customize;
mod toolbar;
mod trackbar;
mod tree_view;
mod viewport;

pub use button::Button;
pub use canvas::{Canvas, Drawing, EdgeStyle};
pub use check::{CheckBox, CheckState, RadioButton};
pub use combo::{ComboBox, ComboStyle};
pub use completion::{
    CompletionContext, CompletionItem, CompletionKind, CompletionStyle, CompletionTrigger,
    Signature, SignatureContext,
};
pub use component_palette::{
    ComponentPalette, PaletteItem, PaletteLayout, PalettePage, PointerStyle,
};
pub use container::{Bevel, GroupBox, Panel};
pub use datetime::{DateTimePicker, DateTimeValue, DtpStyle, MonthCalendar};
pub use design_surface::{
    DesignAlignment, DesignChange, DesignCreate, DesignEvent, DesignId, DesignItem, DesignKeyboard,
    DesignSurface, HandleStyle, OutlineStyle, align_bottom, align_center, align_items, align_left,
    align_middle, align_right, align_top, area_downscale, same_height, same_size, same_width,
    space_horizontally, space_vertically,
};
pub use dock::{
    BadgeKind, DirtyMarker, DockBadge, DockGroupLayout, DockHost, DockLayout, DockPanel,
    DockPanelLayout, DockPanelState, DockRect, DockSide, DockSizes,
};
pub use dropdown_panel::DropDownPanel;
pub use edit::Edit;
pub use grid::{Grid, GridColumn, GridEdit, GridRowDetail};
pub use header::{Column, Header};
pub use image_view::ImageView;
pub use label::{Alignment, Label, LinkLabel};
pub use list::ListBox;
pub use list_view::{ListGroup, ListItem, ListView, ListViewStyle};
pub use mdi::{MdiChild, MdiHost, MdiWindowId, MdiWindowInfo, MdiWindowState};
pub use memo::{
    Chip, ChipEvent, Decoration, DecorationStyle, Highlighter, HoverHint, MarkId, Memo,
    MemoMenuInfo, ScrollBars, Span,
};
pub use menu_preview::{MenuBarPreview, MenuPreviewEvent, MenuPreviewStyle};
pub use palette_properties::{PaletteProperties, PalettePropertiesEvent};
pub use pick_list::{PickList, PickRow};
pub use progress::{ProgressBar, ProgressStyle};
pub use property_grid::{PropertyGrid, PropertyId, PropertyKind, PropertyRow, PropertySort, Value};
pub use scroll_box::ScrollBox;
pub use scrollbar::ScrollBar;
pub use spin::SpinEdit;
pub use splitter::Splitter;
pub(crate) use statusbar::grip_area;
pub use statusbar::{PanelBevel, PanelWidth, StatusBar, StatusPanel};
pub use tabs::{PageControl, TabControl, TabSheet};
pub use tool_band::{
    BandDragPhase, BandEvent, ToolBand, ToolBandCommand, ToolBandCustomizeModel,
    ToolBandCustomizeResult, ToolBandEntry, ToolBandLayout,
};
pub use tool_band_customize::ToolBandCustomize;
pub use toolbar::{ToolBar, ToolButton, ToolButtonStyle};
pub use trackbar::{TickMarks, TrackBar};
pub use tree_view::{DropPosition, NodeId, TreeNode, TreeNodeDrag, TreeView};
pub(crate) use viewport::ViewportSlot;
pub use viewport::{Viewport, ViewportCx, ViewportRenderer};
