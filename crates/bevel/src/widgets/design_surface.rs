//! A form-design surface (C++Builder 5's Form Designer / VS.NET 2002's Windows Forms
//! designer): a designed form drawn with live bevel widget painting, a dotted 8 px grid,
//! selection handles, dragging, resizing, rubber-band selection, keyboard nudges, snapping
//! and an optional component tray.
//!
//! The surface does not put the designed controls into the widget tree: the app owns its
//! component model and hands the surface a fresh list of [`DesignItem`]s whenever the model
//! changes. Each visual item carries a real widget instance ([`DesignItem::control`]), which
//! the surface paints through the normal widget paint path with
//! [`PaintCx`](crate::paint::PaintCx), at the item's rectangle, without focus and without
//! input. A designed button therefore looks exactly like a live button in the active theme,
//! but cannot be clicked, focused or tabbed to; the surface itself gets every pointer and key
//! event. This is the "non-interactive design-time children" model without adding a second
//! geometry model to the retained tree.
//!
//! ```no_run
//! # use bevel::{Button, DesignEvent, DesignItem, DesignSurface, Rect, Ui};
//! # struct App;
//! # impl bevel::Application for App {
//! #     type Message = DesignEvent;
//! #     fn init(ui: &mut Ui<DesignEvent>) -> Self {
//! let surface = ui.form().add(
//!     DesignSurface::new()
//!         .align(bevel::Align::Client)
//!         .form_caption("Form1")
//!         .form_bounds(320, 200)
//!         .on_event(|event| event),
//! );
//! ui[surface].set_items(vec![
//!     DesignItem::control(1, Rect::new(36, 72, 75, 25), Button::new("OK")),
//! ]);
//! # App
//! #     }
//! #     fn update(&mut self, _: DesignEvent, _: &mut Ui<DesignEvent>) {}
//! # };
//! ```
//!
//! Measurements (archived 2002-era screenshots, used as guidance only; the drawing itself is
//! original):
//!
//! - **Grid**: 8 px in both tools (C++Builder 5's `Designer | Grid size`, Delphi/C++Builder
//!   documentation and the VS.NET 2002 designer's default). C++Builder's screenshots show a
//!   single black pixel at every grid point, the first about 4 px inside the form client (the
//!   archived GIF quantises it to a near-black `#1a0837`); the dots here use the scheme's
//!   black `button_text` at 8 px intervals from a 4 px inset, so they stay visible on the
//!   face-coloured client.
//! - **Client colour**: a new form is `clBtnFace` in C++Builder and `Control` in VS.NET, not
//!   white. The surface therefore fills the client with the theme's `button_face` unless the
//!   app sets [`DesignSurface::form_color`] (the Object Inspector's `Color`/`BackColor`).
//! - **Handles**: C++Builder 5 draws eight small solid black squares around the selected
//!   control (Delphi 4/5 documentation: "eight black sizing handles"; multi-selection uses
//!   four gray squares instead and cannot be resized by dragging). VS.NET 2002 draws eight
//!   5×5 white squares with a 1 px black border (measured on the archived
//!   `mvs_0711.gif`/`winf_0903.gif` figures); in a multi-selection the primary control's
//!   handles are filled black and the other controls keep hollow white handles (the archived
//!   multi-selection figure and FunctionX's WinForms designer lesson). A locked control
//!   shows one small padlock at its north-west handle.
//! - **Tab Order view**: VS.NET 2002's View → Tab Order replaces the handles with a small
//!   numbered box at each control's top-left corner. The box is blue (the selection
//!   highlight) with a white number until a click assigns that control the next index; it
//!   then turns white with a black number and border. The pack's measurements are the
//!   `taborder*.gif` figures listed in the milestone notes; the 13 px box and 1 px inset
//!   are derived from them.
//! - **Rubber band**: a one-pixel broken/dotted rectangle that includes every control it
//!   touches (Delphi/C++Builder documentation and the archived `design8.gif`).
//! - **Component tray**: VS.NET 2002 puts non-visual components in a strip below the form;
//!   C++Builder shows a 32×32 component glyph with its name underneath on the form itself
//!   (Delphi documentation and `selection5.gif`). The tray strip's 24 px height is derived.
//!
//! The designed form is not a mock title bar: its frame, gradient/themed caption, caption
//! buttons and border are painted by [`crate::frame`], the same code a real bevel window
//! uses, in the active Classic/XP/Vista theme. The client area is kept at a fixed place in
//! the surface so the app's Left/Top values do not move when the theme's frame thickness
//! changes; the outer frame grows around it.
//!
//! For a form smaller than its pane, put the surface in
//! [`ScrollBox::new().fill_viewport(true)`](crate::ScrollBox::fill_viewport) with
//! `auto_size(true)`: the scroll box then stretches it to at least the viewport, so the
//! workspace colour fills the pane and clicks on the empty workspace still reach the
//! surface.
//!
//! Snapping is to the visible grid; Alt bypasses snapping (C++Builder and VS documentation).
//! Alignment snaplines did not exist in 2002 (VS2005 introduced them), so [`DesignSurface::guides`]
//! defaults to off. The keyboard mapping follows the tool's style
//! ([`DesignKeyboard`]): VCL arrows move one pixel and Ctrl+Shift+arrows move one grid step;
//! Windows Forms arrows move one pixel, Ctrl+arrows move one grid step and Ctrl+Shift+arrows
//! resize one grid step.

use std::cell::RefCell;
use std::fmt;

use super::menu_preview::{MenuBarPreview, MenuPreviewEvent, MenuPreviewStyle};
use crate::{
    color::Color,
    frame::{self, BorderStyle, FrameLayout, FrameLook, FrameSizes, WindowState},
    geometry::{Point, Rect, Size},
    image::Image,
    input::{Key, KeyEvent},
    menu::Menu,
    paint::PaintCx,
    theme::classic::Edge,
    widget::{
        Accessible, Base, Cursor, EventCx, PointerEvent, PointerKind, Role, Wants, Widget,
        common_widget_methods, sealed::WidgetImpl,
    },
};

/// The gap between the surface's edge and the designed form's frame.
const MARGIN: i32 = 16;
/// Room for the widest built-in frame beside the fixed client area (Vista's frame is 8 px
/// wide).
const FRAME_SIDE: i32 = 10;
/// Room above the fixed client area for the tallest built-in caption (XP's is 30 px).
const FRAME_TOP: i32 = 32;
/// Room below the fixed client area for the frame's bottom border.
const FRAME_BOTTOM: i32 = 12;
/// How far the first grid point sits inside the form's client area.
const GRID_INSET: i32 = 4;
/// The default grid step in pixels (C++Builder 5 and VS.NET 2002 default).
const GRID_STEP: i32 = 8;
/// The side of a sizing handle in pixels (C++Builder 5's small squares and VS.NET 2002's
/// measured 5×5 boxes).
const HANDLE: i32 = 5;
/// How far outside a handle a press still counts as the handle.
const HANDLE_SLOP: i32 = 2;
/// The smallest control the surface will resize to.
const MIN_SIZE: i32 = 8;
/// The default VS.NET 2002 component tray's strip height (derived: a 16 px icon plus 4 px
/// above and below).
const TRAY_HEIGHT: i32 = 24;
/// The space between the form's frame and the tray strip.
const TRAY_GAP: i32 = 12;
/// How far the VS.NET tray strip reaches past the designed form's client area on each side.
const TRAY_SIDE: i32 = 8;
/// The smallest and largest whole-number zoom.
const MIN_ZOOM: i32 = 1;
const MAX_ZOOM: i32 = 8;
/// The zoom from which the optional one-pixel grid shows over the surface.
const PIXEL_GRID_ZOOM: i32 = 6;

/// A stable identity for a designed item, chosen by the app (its component id).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct DesignId(u32);

impl DesignId {
    /// An id from an app-chosen number.
    pub const fn new(value: u32) -> Self {
        Self(value)
    }

    /// The app-chosen number.
    pub const fn get(self) -> u32 {
        self.0
    }
}

impl From<u32> for DesignId {
    fn from(value: u32) -> Self {
        Self(value)
    }
}

/// How the surface draws selection handles.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub enum HandleStyle {
    /// Eight solid black squares, C++Builder 5's classic look; multiple selected controls get
    /// four gray corner squares and cannot be resized by dragging.
    #[default]
    Solid,
    /// Eight 5×5 white squares with a 1 px black border, VS.NET 2002's look; in a
    /// multi-selection the primary (last selected) control's handles are filled black and
    /// the others stay hollow.
    Outline,
}

/// How a [`DesignItem::outline`] paints. A thin outline appears only while hovered or
/// selected; an area (a click area overlay) always shows a translucent fill, a dashed
/// border and its label.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub enum OutlineStyle {
    /// Nothing painted but a thin one-pixel outline when hovered or selected.
    #[default]
    Thin,
    /// A translucent fill with a dashed border and a label, used for click areas.
    Area,
}

/// The tools' keyboard conventions for moving and resizing a selection.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub enum DesignKeyboard {
    /// C++Builder 5/Delphi: a plain arrow moves one pixel, Shift+arrow resizes one pixel,
    /// Ctrl+Shift+arrow moves one grid step. (Delphi's own designer uses Ctrl+arrow for the
    /// one-pixel move; plain arrows also nudge here because a general surface has no other
    /// use for them.)
    #[default]
    Vcl,
    /// VS.NET 2002/2003: a plain arrow moves one pixel, Shift+arrow resizes one pixel,
    /// Ctrl+arrow moves one grid step (the "more precise" move is Ctrl+arrow in the real
    /// designer because plain arrows move a grid step there; the surface keeps the one-pixel
    /// arrow and uses Ctrl for the grid step).
    Windows,
}

/// An edge or corner handle around a selection.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Handle {
    NorthWest,
    North,
    NorthEast,
    West,
    East,
    SouthWest,
    South,
    SouthEast,
}

/// One item the app has designed. Build controls with [`DesignItem::control`], non-visual
/// components drawn on the form with [`DesignItem::component`], and tray components with
/// [`DesignItem::tray`].
pub struct DesignItem<M> {
    id: DesignId,
    rect: Rect,
    min: Size,
    parent: Option<DesignId>,
    hidden: bool,
    locked: bool,
    handles: bool,
    movable: bool,
    resizable: bool,
    tab_index: i32,
    tab_assigned: bool,
    content: Content<M>,
}

enum Content<M> {
    Control(Box<dyn Widget<M>>),
    Component { name: String, glyph: Option<Image> },
    Tray { name: String, glyph: Option<Image> },
    Outline { style: OutlineStyle, label: String },
}

impl<M: 'static> fmt::Debug for DesignItem<M> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("DesignItem")
            .field("id", &self.id)
            .field("rect", &self.rect)
            .field("locked", &self.locked)
            .field("kind", &self.kind_name())
            .finish()
    }
}

impl<M: 'static> DesignItem<M> {
    /// A visual control painted with `widget` (any bevel widget) at `rect`, in surface
    /// coordinates. Use [`DesignSurface::form_client_origin`] to turn the app's form-relative
    /// Left/Top into the surface's coordinates.
    pub fn control(id: impl Into<DesignId>, rect: Rect, widget: impl Widget<M> + 'static) -> Self {
        Self {
            id: id.into(),
            rect,
            min: Size::new(MIN_SIZE, MIN_SIZE),
            parent: None,
            hidden: false,
            locked: false,
            handles: true,
            movable: true,
            resizable: true,
            tab_index: 0,
            tab_assigned: false,
            content: Content::Control(Box::new(widget)),
        }
    }

    /// A non-visual component drawn on the form as C++Builder draws it: a 32×32 glyph with
    /// the component's name underneath. It can be selected and moved but not resized.
    pub fn component(id: impl Into<DesignId>, rect: Rect, name: impl Into<String>) -> Self {
        Self {
            id: id.into(),
            rect,
            min: Size::new(32, 32),
            parent: None,
            hidden: false,
            locked: false,
            handles: true,
            movable: true,
            resizable: false,
            tab_index: 0,
            tab_assigned: false,
            content: Content::Component {
                name: name.into(),
                glyph: None,
            },
        }
    }

    /// A non-visual component for the VS.NET 2002 component tray. The surface lays tray
    /// items out in its strip below the form; the rect passed here is replaced.
    pub fn tray(id: impl Into<DesignId>, name: impl Into<String>) -> Self {
        Self {
            id: id.into(),
            rect: Rect::default(),
            min: Size::new(16, 16),
            parent: None,
            hidden: false,
            locked: false,
            handles: true,
            movable: false,
            resizable: false,
            tab_index: 0,
            tab_assigned: false,
            content: Content::Tray {
                name: name.into(),
                glyph: None,
            },
        }
    }

    /// An outline item: nothing is painted but a thin outline when it is hovered or
    /// selected (the app paints the picture into the surface background). Use
    /// [`outline_style`](Self::outline_style) or [`area`](Self::area) for click-area
    /// overlays.
    pub fn outline(id: impl Into<DesignId>, rect: Rect) -> Self {
        let mut item = Self::control(id, rect, crate::widgets::Label::new(""));
        item.min = Size::new(MIN_SIZE, MIN_SIZE);
        item.resizable = true;
        item.movable = true;
        item.content = Content::Outline {
            style: OutlineStyle::Thin,
            label: String::new(),
        };
        item
    }

    /// A click-area overlay: a translucent fill, a dashed border and a label.
    pub fn area(id: impl Into<DesignId>, rect: Rect, label: impl Into<String>) -> Self {
        let mut item = Self::outline(id, rect);
        item.content = Content::Outline {
            style: OutlineStyle::Area,
            label: label.into(),
        };
        item
    }

    /// Chooses the thin or area outline style.
    pub fn outline_style(mut self, style: OutlineStyle) -> Self {
        if let Content::Outline { style: current, .. } = &mut self.content {
            *current = style;
        }
        self
    }

    /// The label shown on an area outline.
    pub fn label(mut self, label: impl Into<String>) -> Self {
        if let Content::Outline { label: current, .. } = &mut self.content {
            *current = label.into();
        }
        self
    }

    /// The item's outline style, if it is an outline item.
    pub fn outline_kind(&self) -> Option<OutlineStyle> {
        match &self.content {
            Content::Outline { style, .. } => Some(*style),
            _ => None,
        }
    }

    /// Makes this item a child of `parent`: the parent's moves carry it, Esc selects the
    /// parent, and nested hit testing picks the smallest item first.
    pub fn parent(mut self, parent: impl Into<DesignId>) -> Self {
        self.parent = Some(parent.into());
        self
    }

    /// The parent item's id, if any.
    pub fn parent_id(&self) -> Option<DesignId> {
        self.parent
    }

    /// Hides the item: it is not painted or hit tested. It stays in the model.
    pub fn hidden(mut self, hidden: bool) -> Self {
        self.hidden = hidden;
        self
    }

    /// Whether the item is hidden.
    pub fn is_hidden(&self) -> bool {
        self.hidden
    }

    /// Whether the item shows sizing handles when selected. `false` keeps only the
    /// selection outline, for overlay parts such as click areas.
    pub fn handles(mut self, handles: bool) -> Self {
        self.handles = handles;
        self
    }

    /// Whether the item shows handles when selected.
    pub fn shows_handles(&self) -> bool {
        self.handles
    }

    /// Whether the item is locked.
    pub fn is_locked(&self) -> bool {
        self.locked
    }

    /// The small picture a component glyph or tray item shows.
    pub fn image(mut self, image: Image) -> Self {
        match &mut self.content {
            Content::Control(_) | Content::Outline { .. } => {}
            Content::Component { glyph, .. } | Content::Tray { glyph, .. } => {
                *glyph = Some(image);
            }
        }
        self
    }

    /// The smallest size a resize may produce.
    pub fn min_size(mut self, width: i32, height: i32) -> Self {
        self.min = Size::new(width.max(1), height.max(1));
        self
    }

    /// A locked item can be selected but not moved or resized.
    pub fn locked(mut self, locked: bool) -> Self {
        self.locked = locked;
        self
    }

    /// The control's `TabIndex`, shown in the Tab Order view's numbered box.
    pub fn with_tab_order(mut self, order: i32) -> Self {
        self.tab_index = order;
        self
    }

    /// Whether this pass of the Tab Order view has assigned the control's index yet. An
    /// assigned control's box is white; an unassigned one keeps the blue box.
    pub fn tab_assigned(mut self, assigned: bool) -> Self {
        self.tab_assigned = assigned;
        self
    }

    /// The control's `TabIndex` as last set.
    pub fn tab_order(&self) -> i32 {
        self.tab_index
    }

    /// The item's stable id.
    pub fn id(&self) -> DesignId {
        self.id
    }

    /// The item's rectangle in surface coordinates. Tray items' rectangles are filled in by
    /// [`DesignSurface::set_items`].
    pub fn rect(&self) -> Rect {
        self.rect
    }

    fn is_tray(&self) -> bool {
        matches!(self.content, Content::Tray { .. })
    }

    fn kind_name(&self) -> &'static str {
        match self.content {
            Content::Control(_) => "control",
            Content::Component { .. } => "component",
            Content::Tray { .. } => "tray",
            Content::Outline { style, .. } => match style {
                OutlineStyle::Thin => "outline",
                OutlineStyle::Area => "area",
            },
        }
    }
}

/// One item's before and after rectangle for a [`DesignEvent::Move`] or
/// [`DesignEvent::Resize`], in the designed form's client coordinates.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DesignChange {
    /// The item that changed.
    pub id: DesignId,
    /// Its rectangle before the change.
    pub before: Rect,
    /// Its rectangle after the change.
    pub after: Rect,
}

/// A component dropped on the form from the palette, in the designed form's client
/// coordinates.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DesignCreate {
    /// The new item's rectangle.
    pub rect: Rect,
    /// True when the user clicked instead of dragging: `rect` is then the app's
    /// [`creation_bounds`](DesignSurface::creation_bounds).
    pub clicked: bool,
}

/// A user action on a [`DesignSurface`]. The surface sends these; programmatic setters
/// (`set_items`, `set_selection`, …) never do.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum DesignEvent {
    /// The selection changed. The ids are in selection order; the last is the primary item.
    /// An empty list means the form itself is selected.
    Select(Vec<DesignId>),
    /// Selected controls moved, after the mouse button came up (or a keyboard nudge). The
    /// live preview during the drag is painted by the surface and sends nothing.
    Move(Vec<DesignChange>),
    /// Selected controls were resized, after the mouse button came up (or a key press).
    Resize(Vec<DesignChange>),
    /// Delete was pressed for these items. The app removes them.
    Delete(Vec<DesignId>),
    /// A click or drag on the form with a creation tool armed.
    Create(DesignCreate),
    /// An item was double-clicked (C++Builder opens its editor, a menu's designer or a
    /// button's event handler).
    Activate(Vec<DesignId>),
    /// A click in the Tab Order view chose this control: the app assigns it the next
    /// `TabIndex` and pushes the items back in.
    TabOrder(DesignId),
    /// Esc left the Tab Order view (the app also leaves it from the menu command).
    TabOrderDone,
    /// The user changed the zoom with the wheel, Ctrl+plus/minus/0, a pinch, or a zoom
    /// command. Carries the new whole-number zoom (1 to 8).
    Zoom(i32),
    /// A right click without a drag asked for a context menu. The point is in the designed
    /// form's client coordinates, and the item is the one under the pointer, if any.
    ContextMenu(Point, Option<DesignId>),
}

type EventHandler<M> = Box<dyn Fn(DesignEvent) -> M>;

/// A form-design surface: see the module documentation.
pub struct DesignSurface<M> {
    base: Base,
    form: Size,
    caption: String,
    frame_style: BorderStyle,
    caption_buttons: Option<frame::CaptionButtons>,
    form_color: Option<Color>,
    grid: i32,
    show_grid: bool,
    /// Whether the one-pixel grid is drawn at high zoom (off by default: it is busy).
    pixel_grid: bool,
    snap: bool,
    guides: bool,
    handle_style: HandleStyle,
    keyboard: DesignKeyboard,
    tray_visible: bool,
    creation_size: Size,
    creating: bool,
    /// The VS.NET Tab Order view: numbered boxes instead of handles, clicks assign order.
    tab_order: bool,
    items: Vec<DesignItem<M>>,
    selection: Vec<DesignId>,
    drag: Option<DragState>,
    on_event: Option<EventHandler<M>>,
    /// A design-time menu bar drawn inside the form client, with its in-place editor.
    menu: Option<MenuBarPreview>,
    menu_style: MenuPreviewStyle,
    /// The menu bar's height: the form's content (grid and controls) starts below it.
    menu_bar_height: i32,
    /// Show only the real menu bar, without designer slots or panels (C++Builder's form).
    menu_display_only: bool,
    /// The menu preview had the last press inside its bar or an open panel.
    menu_focus: bool,
    on_menu_event: Option<std::rc::Rc<dyn Fn(MenuPreviewEvent) -> M>>,
    /// A bare form has no frame or caption: the form is just its client area.
    bare: bool,
    /// A picture painted behind the designed items, at whole zoom with hard pixels
    /// and at fractional fit zooms with area averaging.
    background: Option<Image>,
    /// The area-averaged background for the current fractional zoom (width, height, image).
    scaled_background: RefCell<Option<(i32, i32, Image)>>,
    /// Whole-number zoom, 1 to 8 (the legacy zoom API).
    zoom: i32,
    /// Actual scale in percent (25 to 800); whole zooms use 100, 200, ...
    zoom_percent: i32,
    /// Whether zoom interactions (wheel, keys, pinch) are enabled. Off until `zoom` or
    /// `set_zoom` is called, so an existing surface still lets its scroll box take the wheel.
    zoom_enabled: bool,
    /// Whether pan interactions and two-finger scrolling are enabled.
    pan_enabled: bool,
    /// The view transform's top-left: where logical (0, 0) appears in the widget.
    view_origin: Point,
    /// The pointer's last position in widget coordinates, for zooming at the pointer.
    pointer: Option<Point>,
    /// Fractional two-finger scroll left after panning.
    scroll_rest: (f64, f64),
    /// A right or middle button drag panning the view.
    pan_drag: Option<PanDrag>,
    /// The outline/area item under the pointer.
    hovered: Option<DesignId>,
    /// The click cycle through overlapping items at one place.
    click_cycle: Option<ClickCycle>,
}

#[derive(Debug, Clone)]
struct ClickCycle {
    point: Point,
    stack: Vec<DesignId>,
    index: usize,
}

#[derive(Debug, Clone, Copy)]
struct PanDrag {
    last: Point,
    moved: bool,
}

/// The surface's view transform: logical surface coordinates to widget coordinates.
#[derive(Debug, Clone, Copy)]
struct View {
    origin: Point,
    zoom: f32,
}

impl View {
    fn point(self, point: Point) -> Point {
        Point::new(
            self.origin.x + (point.x as f32 * self.zoom).round() as i32,
            self.origin.y + (point.y as f32 * self.zoom).round() as i32,
        )
    }

    fn rect(self, rect: Rect) -> Rect {
        let left = self.origin.x + (rect.x as f32 * self.zoom).round() as i32;
        let top = self.origin.y + (rect.y as f32 * self.zoom).round() as i32;
        let right = self.origin.x + ((rect.x + rect.width) as f32 * self.zoom).round() as i32;
        let bottom = self.origin.y + ((rect.y + rect.height) as f32 * self.zoom).round() as i32;
        Rect::new(left, top, (right - left).max(0), (bottom - top).max(0))
    }

    fn logical_point(self, point: Point) -> Point {
        let zoom = self.zoom.max(0.01);
        Point::new(
            ((point.x - self.origin.x) as f32 / zoom).floor() as i32,
            ((point.y - self.origin.y) as f32 / zoom).floor() as i32,
        )
    }
}

struct DragState {
    kind: DragKind,
    start: Point,
    last: Point,
    origin: Vec<(DesignId, Rect)>,
    primary: DesignId,
    base: Vec<DesignId>,
    preview: Vec<(DesignId, Rect)>,
    preview_rect: Rect,
    guide_x: Option<i32>,
    guide_y: Option<i32>,
}

enum DragKind {
    Move,
    Resize(Handle),
    Band,
    Create,
}

impl<M> fmt::Debug for DesignSurface<M> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("DesignSurface")
            .field("form", &self.form)
            .field("items", &self.items.len())
            .field("selection", &self.selection)
            .field("dragging", &self.drag.is_some())
            .finish()
    }
}

impl<M: 'static> Default for DesignSurface<M> {
    fn default() -> Self {
        Self::new()
    }
}

/// Scales a picture down with exact area averaging (box filter), so text and
/// thin lines remain readable at fractional fit zooms.
pub fn area_downscale(image: &Image, width: u32, height: u32) -> Option<Image> {
    let (sw, sh) = (image.width(), image.height());
    if width == 0 || height == 0 || sw == 0 || sh == 0 {
        return None;
    }
    if width >= sw && height >= sh {
        return Some(image.clone());
    }
    let src = image.rgba();
    let mut dst = vec![0u8; (width as usize) * (height as usize) * 4];
    let sx_scale = sw as f64 / width as f64;
    let sy_scale = sh as f64 / height as f64;
    for dy in 0..height {
        let y0 = dy as f64 * sy_scale;
        let y1 = (dy + 1) as f64 * sy_scale;
        let sy0 = y0.floor() as u32;
        let sy1 = (y1.ceil() as u32).min(sh);
        for dx in 0..width {
            let x0 = dx as f64 * sx_scale;
            let x1 = (dx + 1) as f64 * sx_scale;
            let sx0 = x0.floor() as u32;
            let sx1 = (x1.ceil() as u32).min(sw);
            let mut total = 0.0f64;
            let mut sum_a = 0.0f64;
            let mut sum_r = 0.0f64;
            let mut sum_g = 0.0f64;
            let mut sum_b = 0.0f64;
            for sy in sy0..sy1 {
                let wy = (y1.min((sy + 1) as f64) - y0.max(sy as f64)).max(0.0);
                if wy <= 0.0 {
                    continue;
                }
                for sx in sx0..sx1 {
                    let wx = (x1.min((sx + 1) as f64) - x0.max(sx as f64)).max(0.0);
                    if wx <= 0.0 {
                        continue;
                    }
                    let at = ((sy as usize * sw as usize) + sx as usize) * 4;
                    let Some(pixel) = src.get(at..at + 4) else {
                        continue;
                    };
                    let weight = wx * wy;
                    let alpha = f64::from(pixel[3]) / 255.0;
                    total += weight;
                    sum_a += alpha * weight;
                    sum_r += f64::from(pixel[0]) * alpha * weight;
                    sum_g += f64::from(pixel[1]) * alpha * weight;
                    sum_b += f64::from(pixel[2]) * alpha * weight;
                }
            }
            let out = ((dy as usize * width as usize) + dx as usize) * 4;
            if total > 0.0 && sum_a > 0.0 {
                dst[out] = (sum_r / sum_a).round().clamp(0.0, 255.0) as u8;
                dst[out + 1] = (sum_g / sum_a).round().clamp(0.0, 255.0) as u8;
                dst[out + 2] = (sum_b / sum_a).round().clamp(0.0, 255.0) as u8;
                dst[out + 3] = (sum_a / total * 255.0).round().clamp(0.0, 255.0) as u8;
            }
        }
    }
    Image::from_rgba(width, height, dst).ok()
}

impl<M: 'static> DesignSurface<M> {
    /// A 480 × 360 surface with a 320 × 200 form, an 8 px grid, snapping on, C++Builder's
    /// black handles and no component tray.
    pub fn new() -> Self {
        Self {
            base: Base::with_size(480, 360),
            form: Size::new(320, 200),
            caption: String::new(),
            frame_style: BorderStyle::Sizeable,
            caption_buttons: None,
            form_color: None,
            grid: GRID_STEP,
            show_grid: true,
            pixel_grid: false,
            snap: true,
            guides: false,
            handle_style: HandleStyle::Solid,
            keyboard: DesignKeyboard::Vcl,
            tray_visible: false,
            creation_size: Size::new(75, 25),
            creating: false,
            tab_order: false,
            items: Vec::new(),
            selection: Vec::new(),
            drag: None,
            on_event: None,
            menu: None,
            menu_style: MenuPreviewStyle::Windows,
            menu_bar_height: 0,
            menu_display_only: false,
            menu_focus: false,
            on_menu_event: None,
            bare: false,
            background: None,
            scaled_background: RefCell::new(None),
            zoom: MIN_ZOOM,
            zoom_percent: 100,
            zoom_enabled: false,
            pan_enabled: false,
            view_origin: Point::default(),
            pointer: None,
            scroll_rest: (0.0, 0.0),
            pan_drag: None,
            hovered: None,
            click_cycle: None,
        }
    }

    common_widget_methods!();

    /// The designed form's caption.
    pub fn form_caption(mut self, caption: impl Into<String>) -> Self {
        self.caption = caption.into();
        self
    }

    /// Sets the designed form's caption, silently.
    pub fn set_form_caption(&mut self, caption: impl Into<String>) {
        self.caption = caption.into();
    }

    /// The frame a designed dialog wears: a fixed dialog frame for a `DS_MODALFRAME`
    /// template, sizeable for a form.
    pub fn frame_style(mut self, style: BorderStyle) -> Self {
        self.frame_style = style;
        self
    }

    /// Sets the frame a designed dialog wears.
    pub fn set_frame_style(&mut self, style: BorderStyle) {
        self.frame_style = style;
    }

    /// The caption buttons a designed dialog's style bits request. `None` keeps the frame
    /// style's default set.
    pub fn caption_buttons(
        mut self,
        system_menu: bool,
        minimize: bool,
        maximize: bool,
        context_help: bool,
    ) -> Self {
        self.caption_buttons = Some(frame::CaptionButtons {
            system_menu,
            minimize,
            maximize,
            context_help,
        });
        self
    }

    /// Sets which caption buttons a designed dialog requests, silently.
    pub fn set_caption_buttons(
        &mut self,
        system_menu: bool,
        minimize: bool,
        maximize: bool,
        context_help: bool,
    ) {
        self.caption_buttons = Some(frame::CaptionButtons {
            system_menu,
            minimize,
            maximize,
            context_help,
        });
    }

    /// The designed form's client size in logical pixels; the frame is drawn around it.
    pub fn form_bounds(mut self, width: i32, height: i32) -> Self {
        self.form = Size::new(width.max(16), height.max(16));
        self
    }

    /// Sets the designed form's client size, silently.
    pub fn set_form_bounds(&mut self, width: i32, height: i32) {
        self.form = Size::new(width.max(16), height.max(16));
        self.reflow_tray();
    }

    /// The designed form's client colour (`TForm::Color` / `Control.BackColor`). `None`
    /// keeps the active theme's face colour, which is what a new form uses: `clBtnFace`
    /// (`#d4d0c8` in Classic Standard), Luna Blue's `#ece9d8`, or Vista's face.
    pub fn with_form_color(mut self, color: Option<Color>) -> Self {
        self.form_color = color;
        self
    }

    /// Sets the designed form's client colour, silently.
    pub fn set_form_color(&mut self, color: Option<Color>) {
        self.form_color = color;
    }

    /// The designed form's client colour: the app's choice, or the theme's face colour.
    pub fn form_color(&self) -> Option<Color> {
        self.form_color
    }

    /// A bare form has no frame or caption: the form is just its client area at the
    /// surface's top-left corner. Use it for picture-based screens where the app paints a
    /// background picture and overlays items and click-area outlines.
    pub fn bare(mut self, bare: bool) -> Self {
        self.bare = bare;
        self
    }

    /// Sets whether the form is bare (no frame or caption).
    pub fn set_bare(&mut self, bare: bool) {
        self.bare = bare;
    }

    /// Whether the form is bare.
    pub fn is_bare(&self) -> bool {
        self.bare
    }

    /// A picture painted behind the items at the current zoom with hard (nearest) pixels.
    pub fn with_background(mut self, image: Image) -> Self {
        self.background = Some(image);
        self.scaled_background.replace(None);
        self
    }

    /// Replaces or clears the background picture without sending a message.
    pub fn set_background(&mut self, image: Option<Image>) {
        self.background = image;
        self.scaled_background.replace(None);
    }

    /// The background picture, if one was set.
    pub fn background(&self) -> Option<&Image> {
        self.background.as_ref()
    }

    /// The whole-number zoom (1 to 8) and enables zoom and pan interactions.
    pub fn with_zoom(mut self, zoom: i32) -> Self {
        self.set_zoom(zoom);
        self
    }

    /// Sets the whole-number zoom (1 to 8), silently, enabling zoom and pan interactions.
    pub fn set_zoom(&mut self, zoom: i32) {
        self.zoom = zoom.clamp(MIN_ZOOM, MAX_ZOOM);
        self.zoom_percent = self.zoom * 100;
        self.zoom_enabled = true;
    }

    /// The current whole-number zoom (1 to 8).
    pub fn zoom(&self) -> i32 {
        self.zoom
    }

    /// Sets a fractional zoom in percent (25 to 800), enabling zoom and pan interactions.
    /// Whole-number values keep the legacy [`zoom`](Self::zoom) in step.
    pub fn set_zoom_percent(&mut self, percent: i32) {
        self.zoom_percent = percent.clamp(25, 800);
        let whole = (self.zoom_percent / 100).clamp(MIN_ZOOM, MAX_ZOOM);
        self.zoom = whole;
        self.zoom_enabled = true;
    }

    /// The current zoom in percent (100 is 1×; 75 and 50 are the smooth fit zooms).
    pub fn zoom_percent(&self) -> i32 {
        self.zoom_percent
    }

    fn scale(&self) -> f32 {
        self.zoom_percent as f32 / 100.0
    }

    /// Enables or disables wheel, keyboard and pinch zooming. It is enabled by
    /// [`zoom`](Self::zoom), [`set_zoom`](Self::set_zoom) and [`fit`](Self::fit).
    pub fn zooming(mut self, enabled: bool) -> Self {
        self.zoom_enabled = enabled;
        self
    }

    /// Enables or disables wheel, keyboard and pinch zooming.
    pub fn set_zooming(&mut self, enabled: bool) {
        self.zoom_enabled = enabled;
    }

    /// Whether zoom interactions are enabled.
    pub fn is_zooming(&self) -> bool {
        self.zoom_enabled
    }

    /// Enables or disables panning with the right or middle button and two-finger scroll.
    /// Zooming also enables panning.
    pub fn pan(mut self, enabled: bool) -> Self {
        self.pan_enabled = enabled;
        self
    }

    /// Enables or disables panning.
    pub fn set_pan(&mut self, enabled: bool) {
        self.pan_enabled = enabled;
    }

    /// Whether panning is enabled.
    pub fn is_panning(&self) -> bool {
        self.pan_enabled || self.zoom_enabled
    }

    /// The view offset in widget pixels: where logical (0, 0) appears.
    pub fn view_offset(&self) -> Point {
        self.view_origin
    }

    /// Sets the view offset in widget pixels, without sending a message.
    pub fn set_view_offset(&mut self, offset: Point) {
        self.view_origin = offset;
    }

    /// Chooses the largest whole-number zoom (1 to 8) that fits the whole designed content
    /// in the surface's current size, and centres it. Returns the new zoom. Sends nothing.
    pub fn fit(&mut self) -> i32 {
        let size = self.base.size();
        let content = self.logical_content_size();
        let zoom = (size.width / content.width.max(1))
            .min(size.height / content.height.max(1))
            .clamp(MIN_ZOOM, MAX_ZOOM);
        self.zoom = zoom;
        self.zoom_percent = zoom * 100;
        self.zoom_enabled = true;
        let logical = self.logical_content_rect();
        let scale = self.scale();
        self.view_origin = Point::new(
            (size.width - (logical.width as f32 * scale).round() as i32) / 2
                - (logical.x as f32 * scale).round() as i32,
            (size.height - (logical.height as f32 * scale).round() as i32) / 2
                - (logical.y as f32 * scale).round() as i32,
        );
        zoom
    }

    /// The zoom [`fit`](Self::fit) would choose for the current size, without changing
    /// anything.
    pub fn fit_zoom(&self) -> i32 {
        let size = self.base.size();
        let content = self.logical_content_size();
        (size.width / content.width.max(1))
            .min(size.height / content.height.max(1))
            .clamp(MIN_ZOOM, MAX_ZOOM)
    }

    /// Scrolls the view so `item` is centred in the surface, without sending a message.
    /// Returns whether the item exists.
    pub fn scroll_to(&mut self, item: impl Into<DesignId>) -> bool {
        let id = item.into();
        let Some(rect) = self.items.iter().find(|item| item.id == id).map(|i| i.rect) else {
            return false;
        };
        let size = self.base.size();
        let center = Point::new(rect.x + rect.width / 2, rect.y + rect.height / 2);
        let scale = self.scale();
        self.view_origin = Point::new(
            size.width / 2 - (center.x as f32 * scale).round() as i32,
            size.height / 2 - (center.y as f32 * scale).round() as i32,
        );
        true
    }

    /// Runs an alignment operation on the current visible, unlocked selection, returning
    /// changes in the designed form's client coordinates without modifying the surface.
    pub fn align_selection(&self, op: DesignAlignment) -> Vec<DesignChange> {
        let content = self.form_content_rect();
        let pairs: Vec<(DesignId, Rect)> = self
            .items
            .iter()
            .filter(|item| {
                !item.hidden && !item.locked && !item.is_tray() && self.selection.contains(&item.id)
            })
            .map(|item| (item.id, form_rect(item.rect, content)))
            .collect();
        let selection: Vec<DesignId> = self
            .selection
            .iter()
            .copied()
            .filter(|id| pairs.iter().any(|(item, _)| item == id))
            .collect();
        align_items(&pairs, &selection, op)
    }

    fn cycle_selection(&mut self, forward: bool, cx: &mut EventCx<'_, M>) {
        let ids: Vec<DesignId> = self
            .items
            .iter()
            .filter(|item| !item.hidden && !item.is_tray())
            .map(|item| item.id)
            .collect();
        if ids.is_empty() {
            return;
        }
        let current = self
            .selection
            .last()
            .and_then(|id| ids.iter().position(|candidate| candidate == id));
        let next = match (current, forward) {
            (Some(index), true) => (index + 1) % ids.len(),
            (Some(index), false) => (index + ids.len() - 1) % ids.len(),
            (None, true) => 0,
            (None, false) => ids.len() - 1,
        };
        self.selection = vec![ids[next]];
        self.click_cycle = None;
        let selection = self.selection.clone();
        self.emit(DesignEvent::Select(selection), cx);
        cx.request_redraw();
    }

    fn view(&self) -> View {
        View {
            origin: self.view_origin,
            zoom: self.scale(),
        }
    }

    /// The logical extent of the designed content before zoom: the form and frame with
    /// margins, or a bare form's client area.
    fn logical_content_rect(&self) -> Rect {
        let size = self.logical_content_size();
        Rect::new(0, 0, size.width, size.height)
    }

    fn logical_content_size(&self) -> Size {
        if self.bare {
            return Size::new(self.form.width.max(1), self.form.height.max(1));
        }
        let client = self.form_client_rect();
        let tray = if self.tray_shown() {
            TRAY_GAP + TRAY_HEIGHT
        } else {
            0
        };
        Size::new(
            client.right() + MARGIN + FRAME_SIDE,
            client.bottom() + MARGIN + FRAME_BOTTOM + tray,
        )
    }

    fn zoom_at(&mut self, zoom: i32, anchor: Point) -> bool {
        let next = zoom.clamp(MIN_ZOOM, MAX_ZOOM);
        if next == self.zoom && self.zoom_percent == next * 100 {
            return false;
        }
        // Keep the logical point under `anchor` fixed.
        let old = self.view();
        let logical = old.logical_point(anchor);
        self.zoom = next;
        self.zoom_percent = next * 100;
        self.zoom_enabled = true;
        let scale = self.scale();
        self.view_origin = Point::new(
            anchor.x - (logical.x as f32 * scale).round() as i32,
            anchor.y - (logical.y as f32 * scale).round() as i32,
        );
        true
    }

    fn zoom_by_user(&mut self, zoom: i32, anchor: Point, cx: &mut EventCx<'_, M>) {
        if self.zoom_at(zoom, anchor) {
            self.emit(DesignEvent::Zoom(self.zoom), cx);
            cx.request_redraw();
        }
    }

    fn pan_by_user(&mut self, dx: i32, dy: i32, cx: &mut EventCx<'_, M>) {
        if dx == 0 && dy == 0 {
            return;
        }
        if cx.can_scroll_parent() {
            cx.scroll_parent_by(dx, dy);
        } else {
            self.view_origin = self.view_origin + Point::new(dx, dy);
        }
        cx.request_redraw();
    }

    /// The grid step in pixels; `None` hides the dots (snapping still uses the last step).
    pub fn with_grid(mut self, step: Option<i32>) -> Self {
        match step {
            Some(step) => {
                self.grid = step.max(2);
                self.show_grid = true;
            }
            None => self.show_grid = false,
        }
        self
    }

    /// Sets the grid step, or hides the dots with `None`.
    pub fn set_grid(&mut self, step: Option<i32>) {
        match step {
            Some(step) => {
                self.grid = step.max(2);
                self.show_grid = true;
            }
            None => self.show_grid = false,
        }
    }

    /// Shows or hides the one-pixel grid at 6× and above (off by default). The grid
    /// dots are unaffected.
    pub fn pixel_grid(mut self, show: bool) -> Self {
        self.pixel_grid = show;
        self
    }

    /// Sets whether the one-pixel grid is drawn at 6× and above.
    pub fn set_pixel_grid(&mut self, show: bool) {
        self.pixel_grid = show;
    }

    /// Whether the one-pixel grid is enabled.
    pub fn is_pixel_grid(&self) -> bool {
        self.pixel_grid
    }

    /// Whether dragging snaps to the grid (Alt always bypasses it).
    pub fn snap(mut self, snap: bool) -> Self {
        self.snap = snap;
        self
    }

    /// Chooses whether dragging snaps to the grid.
    pub fn set_snap(&mut self, snap: bool) {
        self.snap = snap;
    }

    /// The grid step in logical pixels.
    pub fn grid(&self) -> i32 {
        self.grid
    }

    /// Whether dragging and resizing round to the grid.
    pub fn is_snap(&self) -> bool {
        self.snap
    }

    /// VS2005-style alignment guides against the other controls. Off by default: snaplines
    /// did not exist in 2002.
    pub fn guides(mut self, guides: bool) -> Self {
        self.guides = guides;
        self
    }

    /// Shows or hides the alignment guides.
    pub fn set_guides(&mut self, guides: bool) {
        self.guides = guides;
    }

    /// Black C++Builder handles or white-outlined VS.NET handles.
    pub fn handle_style(mut self, style: HandleStyle) -> Self {
        self.handle_style = style;
        self
    }

    /// Sets the selection handles' C++Builder or VS.NET look.
    pub fn set_handle_style(&mut self, style: HandleStyle) {
        self.handle_style = style;
    }

    /// The tool's keyboard conventions for nudging and resizing.
    pub fn keyboard_style(mut self, keyboard: DesignKeyboard) -> Self {
        self.keyboard = keyboard;
        self
    }

    /// Sets the tool's keyboard conventions for nudging and resizing.
    pub fn set_keyboard_style(&mut self, keyboard: DesignKeyboard) {
        self.keyboard = keyboard;
    }

    /// Shows the VS.NET 2002 component tray strip when there are tray items.
    pub fn tray(mut self, visible: bool) -> Self {
        self.tray_visible = visible;
        self
    }

    /// Shows or hides the component tray strip.
    pub fn set_tray(&mut self, visible: bool) {
        self.tray_visible = visible;
        self.reflow_tray();
    }

    /// The size a click (rather than a drag) gives a new component.
    pub fn creation_bounds(mut self, width: i32, height: i32) -> Self {
        self.creation_size = Size::new(width.max(1), height.max(1));
        self
    }

    /// Sets the size a click (rather than a drag) gives a new component.
    pub fn set_creation_bounds(&mut self, width: i32, height: i32) {
        self.creation_size = Size::new(width.max(1), height.max(1));
    }

    /// Arms the creation tool: the next click or drag on the form sends
    /// [`DesignEvent::Create`] and disarms it. The app remembers which component the palette
    /// chose.
    pub fn creating(mut self, creating: bool) -> Self {
        self.creating = creating;
        self
    }

    /// Arms or disarms the creation tool.
    pub fn set_creating(&mut self, creating: bool) {
        self.creating = creating;
    }

    /// Whether the creation tool is armed.
    pub fn is_creating(&self) -> bool {
        self.creating
    }

    /// Shows VS.NET 2002's Tab Order view: each control gets a blue numbered box, a click
    /// sends [`DesignEvent::TabOrder`] for that control, and Esc sends
    /// [`DesignEvent::TabOrderDone`]. The app assigns the next `TabIndex` and pushes items
    /// back with [`DesignItem::with_tab_order`]/[`DesignItem::tab_assigned`].
    pub fn tab_order_view(mut self, on: bool) -> Self {
        self.tab_order = on;
        self
    }

    /// Shows or hides the numbered Tab Order view.
    pub fn set_tab_order_view(&mut self, on: bool) {
        self.tab_order = on;
    }

    /// Whether the numbered Tab Order view shows.
    pub fn is_tab_order_view(&self) -> bool {
        self.tab_order
    }

    /// Replaces the items. This is the app's model being pushed in; it sends no message.
    pub fn set_items(&mut self, items: Vec<DesignItem<M>>) {
        self.items = items;
        self.reflow_tray();
    }

    /// The items as last set.
    pub fn items(&self) -> &[DesignItem<M>] {
        &self.items
    }

    /// The current selection, in selection order (last is primary).
    pub fn selection(&self) -> &[DesignId] {
        &self.selection
    }

    /// Sets the selection without sending a message.
    pub fn set_selection(&mut self, selection: Vec<DesignId>) {
        self.selection = selection;
    }

    /// An item's rectangle in surface coordinates (tray items get their computed strip
    /// rectangle).
    pub fn item_rect(&self, id: DesignId) -> Option<Rect> {
        self.items.iter().find(|item| item.id == id).map(|i| i.rect)
    }

    /// Where the designed form's content starts, in surface coordinates: the client area
    /// below its menu bar. Add a component's Left/Top to this to get an item rectangle. It is
    /// fixed across themes so the app's Left/Top values never move when the theme changes;
    /// the real frame is drawn around it.
    pub fn form_client_origin(&self) -> Point {
        if self.bare {
            return Point::new(0, self.effective_menu_bar_height());
        }
        Point::new(
            MARGIN + FRAME_SIDE,
            MARGIN + FRAME_TOP + self.effective_menu_bar_height(),
        )
    }

    /// The designed form's frame client rectangle, in surface coordinates. It includes the
    /// menu bar; controls live in [`form_content_rect`](Self::form_content_rect).
    pub fn form_client_rect(&self) -> Rect {
        if self.bare {
            return Rect::new(0, 0, self.form.width.max(1), self.form.height.max(1));
        }
        Rect::new(
            MARGIN + FRAME_SIDE,
            MARGIN + FRAME_TOP,
            self.form.width.max(1),
            self.form.height.max(1),
        )
    }

    /// The area controls and the grid occupy: the client below the menu bar.
    pub fn form_content_rect(&self) -> Rect {
        let client = self.form_client_rect();
        let bar = self.effective_menu_bar_height().min(client.height);
        Rect::new(
            client.x,
            client.y + bar,
            client.width,
            (client.height - bar).max(1),
        )
    }

    /// The component-tray strip, when it is shown.
    pub fn tray_rect(&self) -> Option<Rect> {
        if self.bare || !self.tray_shown() {
            return None;
        }
        let client = self.form_client_rect();
        Some(Rect::new(
            client.x - TRAY_SIDE,
            client.bottom() + TRAY_GAP,
            client.width + 2 * TRAY_SIDE,
            TRAY_HEIGHT,
        ))
    }

    /// The logical point in the designed form under `point` (surface coordinates), after
    /// zoom and pan; compare with [`form_content_rect`](Self::form_content_rect) for controls.
    pub fn logical_point_at(&self, point: Point) -> Point {
        self.logical_point(point)
    }

    /// The size the surface wants for its form, margins and tray; `auto_size(true)` gives the
    /// surface this size.
    pub fn content_size(&self) -> Size {
        let size = self.logical_content_size();
        let scale = self.scale();
        Size::new(
            (size.width as f32 * scale).round().max(1.0) as i32,
            (size.height as f32 * scale).round().max(1.0) as i32,
        )
    }

    /// Sends every user action as a [`DesignEvent`].
    pub fn on_event(mut self, handler: impl Fn(DesignEvent) -> M + 'static) -> Self {
        self.on_event = Some(Box::new(handler));
        self
    }

    /// Shows a design-time menu bar inside the form client, with its open panels and empty
    /// slots. The bar is painted with the runtime menu code.
    pub fn menu(mut self, menu: Menu<M>) -> Self {
        self.set_menu(menu);
        self
    }

    /// Replaces the design-time menu, keeping the open panel and selection.
    pub fn set_menu(&mut self, menu: Menu<M>) {
        match &mut self.menu {
            Some(preview) => preview.set_menu(menu),
            None => {
                let mut preview = MenuBarPreview::new().with_style(self.menu_style);
                preview.set_menu(menu);
                preview.set_slots_and_panels(!self.menu_display_only, !self.menu_display_only);
                self.menu = Some(preview);
                self.install_menu_handler();
            }
        }
    }

    fn install_menu_handler(&mut self) {
        let Some(handler) = self.on_menu_event.clone() else {
            return;
        };
        if let Some(preview) = &mut self.menu {
            preview.set_on_event(move |event| handler(event));
        }
    }

    /// Removes the design-time menu bar.
    pub fn clear_menu(&mut self) {
        self.menu = None;
        self.menu_focus = false;
    }

    /// The design-time menu bar, if the surface has one.
    pub fn menu_preview(&self) -> Option<&MenuBarPreview> {
        self.menu.as_ref()
    }

    /// The design-time menu bar, to change it.
    pub fn menu_preview_mut(&mut self) -> Option<&mut MenuBarPreview> {
        self.menu.as_mut()
    }

    /// The open panel path and selected item path.
    pub fn set_menu_state(&mut self, open: Vec<usize>, selection: Option<Vec<usize>>) {
        if let Some(preview) = &mut self.menu {
            preview.set_state(open, selection);
        }
    }

    /// Whether the menu preview took the last press, so keys go to it.
    pub fn menu_has_focus(&self) -> bool {
        self.menu_focus
    }

    /// The menu bar's height. Set it before `set_items` so `form_client_origin` can put the
    /// controls below the bar.
    pub fn set_menu_bar_height(&mut self, height: i32) {
        self.menu_bar_height = height.max(0);
    }

    /// The bar's effective height: zero when the menu has no top-level items and the preview
    /// shows no designer slots, even if the app supplied the normal row height.
    pub fn menu_bar_height(&self) -> i32 {
        self.effective_menu_bar_height()
    }

    fn effective_menu_bar_height(&self) -> i32 {
        if self.menu.as_ref().is_some_and(MenuBarPreview::wants_bar) {
            self.menu_bar_height
        } else {
            0
        }
    }

    /// Show only the real menu bar (C++Builder's designed form), with no designer slots or
    /// drop panels.
    pub fn set_menu_display_only(&mut self, display_only: bool) {
        self.menu_display_only = display_only;
        if let Some(preview) = &mut self.menu {
            preview.set_slots_and_panels(!display_only, !display_only);
        }
    }

    /// The empty-slot drawing style.
    pub fn set_menu_style(&mut self, style: MenuPreviewStyle) {
        self.menu_style = style;
        if let Some(preview) = &mut self.menu {
            preview.set_style(style);
        }
    }

    /// Sends menu edits as [`MenuPreviewEvent`]s.
    pub fn on_menu_event(mut self, handler: impl Fn(MenuPreviewEvent) -> M + 'static) -> Self {
        self.on_menu_event = Some(std::rc::Rc::new(handler));
        self.install_menu_handler();
        self
    }

    fn tray_shown(&self) -> bool {
        self.tray_visible && self.items.iter().any(DesignItem::is_tray)
    }

    /// Lays tray items out in the strip in item order. Called after `set_items`.
    fn reflow_tray(&mut self) {
        let Some(tray) = self.tray_rect() else {
            return;
        };
        let mut x = tray.x + GRID_INSET;
        for item in self.items.iter_mut().filter(|i| i.is_tray()) {
            item.rect = Rect::new(x, tray.y + (TRAY_HEIGHT - 16) / 2, 16, 16);
            x += 16 + 6;
        }
    }

    fn emit(&self, event: DesignEvent, cx: &mut EventCx<'_, M>) {
        if let Some(handler) = &self.on_event {
            cx.emit(handler(event));
        }
    }

    fn logical_point(&self, point: Point) -> Point {
        self.view().logical_point(point)
    }

    fn screen_rect(&self, rect: Rect) -> Rect {
        self.view().rect(rect)
    }

    fn form_point(&self, logical: Point) -> Point {
        let content = self.form_content_rect();
        Point::new(logical.x - content.x, logical.y - content.y)
    }

    fn grid_origin(&self) -> Point {
        let client = self.form_content_rect();
        Point::new(client.x + GRID_INSET, client.y + GRID_INSET)
    }

    /// The nearest grid point on one axis.
    fn snap_value(&self, value: i32) -> i32 {
        let origin = self.grid_origin().x;
        origin + ((value - origin) as f64 / self.grid as f64).round() as i32 * self.grid
    }

    fn snap_value_y(&self, value: i32) -> i32 {
        let origin = self.grid_origin().y;
        origin + ((value - origin) as f64 / self.grid as f64).round() as i32 * self.grid
    }

    /// Every visible item under `point`, topmost smallest first: nested children beat their
    /// parents, and later items beat earlier ones of the same size.
    fn items_at(&self, point: Point) -> Vec<&DesignItem<M>> {
        let mut hits: Vec<(usize, &DesignItem<M>)> = self
            .items
            .iter()
            .enumerate()
            .filter(|(_, item)| !item.hidden && self.hit_rect(item).contains(point))
            .collect();
        hits.sort_by_key(|(index, item)| {
            let area = i64::from(item.rect.width.max(1)) * i64::from(item.rect.height.max(1));
            (area, usize::MAX - *index)
        });
        hits.into_iter().map(|(_, item)| item).collect()
    }

    /// The rectangle an item is hit tested by: components are their 32×32 glyph.
    fn hit_rect(&self, item: &DesignItem<M>) -> Rect {
        if matches!(item.content, Content::Component { .. }) {
            Rect::new(item.rect.x, item.rect.y, 32, 32)
        } else {
            item.rect
        }
    }

    fn item_at(&self, point: Point) -> Option<&DesignItem<M>> {
        self.items_at(point).into_iter().next()
    }

    fn descendant_ids(&self, id: DesignId) -> Vec<DesignId> {
        let mut out = Vec::new();
        let mut queue = vec![id];
        while let Some(current) = queue.pop() {
            for item in &self.items {
                if item.parent == Some(current) && !out.contains(&item.id) && item.id != id {
                    out.push(item.id);
                    queue.push(item.id);
                }
            }
        }
        out
    }

    /// The ids moved with a drag of the selected items: each selected item and its
    /// descendants, in item order, skipping locked and tray items.
    fn drag_origin_ids(&self) -> Vec<DesignId> {
        let mut ids = Vec::new();
        for item in &self.items {
            if self.selection.contains(&item.id) && item.movable && !item.locked && !item.is_tray()
            {
                if !ids.contains(&item.id) {
                    ids.push(item.id);
                }
                for child in self.descendant_ids(item.id) {
                    if !ids.contains(&child) {
                        ids.push(child);
                    }
                }
            }
        }
        ids.into_iter()
            .filter(|id| {
                self.items
                    .iter()
                    .find(|item| item.id == *id)
                    .is_some_and(|item| item.movable && !item.locked && !item.is_tray())
            })
            .collect()
    }

    /// The eight handle rectangles of `rect`, in painting order.
    fn handle_rects(rect: Rect) -> [(Handle, Rect); 8] {
        let xs = [rect.x, rect.x + rect.width / 2, rect.right() - 1];
        let ys = [rect.y, rect.y + rect.height / 2, rect.bottom() - 1];
        let handles = [
            Handle::NorthWest,
            Handle::North,
            Handle::NorthEast,
            Handle::West,
            Handle::East,
            Handle::SouthWest,
            Handle::South,
            Handle::SouthEast,
        ];
        let mut out = [(Handle::NorthWest, Rect::default()); 8];
        let mut i = 0;
        for (y_index, y) in ys.into_iter().enumerate() {
            for (x_index, x) in xs.into_iter().enumerate() {
                if x_index == 1 && y_index == 1 {
                    continue;
                }
                out[i] = (
                    handles[i],
                    Rect::new(x - HANDLE / 2, y - HANDLE / 2, HANDLE, HANDLE),
                );
                i += 1;
            }
        }
        out
    }

    fn corner_rects(rect: Rect) -> [Rect; 4] {
        [
            Rect::new(rect.x - HANDLE / 2, rect.y - HANDLE / 2, HANDLE, HANDLE),
            Rect::new(
                rect.right() - 1 - HANDLE / 2,
                rect.y - HANDLE / 2,
                HANDLE,
                HANDLE,
            ),
            Rect::new(
                rect.x - HANDLE / 2,
                rect.bottom() - 1 - HANDLE / 2,
                HANDLE,
                HANDLE,
            ),
            Rect::new(
                rect.right() - 1 - HANDLE / 2,
                rect.bottom() - 1 - HANDLE / 2,
                HANDLE,
                HANDLE,
            ),
        ]
    }

    /// A handle under `point` (widget coordinates), when exactly one resizable item is
    /// selected. Handles keep their screen size at every zoom.
    fn handle_at(&self, point: Point) -> Option<(DesignId, Handle)> {
        if self.selection.len() != 1 {
            return None;
        }
        let id = self.selection[0];
        let item = self.items.iter().find(|item| item.id == id)?;
        if !item.resizable || item.locked || item.is_tray() {
            return None;
        }
        let rect = self.screen_rect(item.rect);
        Self::handle_rects(rect)
            .into_iter()
            .find(|(_, rect)| rect.inset(-HANDLE_SLOP).contains(point))
            .map(|(handle, _)| (id, handle))
    }

    fn selected_items(&self) -> impl Iterator<Item = &DesignItem<M>> {
        self.items
            .iter()
            .filter(|item| !item.hidden && self.selection.contains(&item.id))
    }

    fn pointer_down(&mut self, event: &PointerEvent, cx: &mut EventCx<'_, M>) {
        let screen = event.position;
        self.pointer = Some(screen);
        if matches!(
            event.button,
            crate::input::MouseButton::Right | crate::input::MouseButton::Middle
        ) {
            self.pan_drag = Some(PanDrag {
                last: screen,
                moved: false,
            });
            return;
        }
        let point = self.logical_point(screen);
        let client = self.form_content_rect();
        let frame_client = self.form_client_rect();
        let modifiers = event.shift || event.command();

        // The design-time menu bar and its panels sit over the form's client. They take the
        // press first; anything outside them still selects and drags controls.
        if let Some(preview) = &mut self.menu {
            let local = Point::new(point.x - frame_client.x, point.y - frame_client.y);
            let font = cx.font().cloned();
            if local.x >= 0
                && local.y >= 0
                && preview.interactive(local, font.as_ref(), cx.menu_style(), &cx.metrics)
            {
                self.menu_focus = true;
                let local_event = PointerEvent {
                    position: local,
                    ..*event
                };
                preview.pointer(local_event, cx);
                cx.request_redraw();
                return;
            }
        }
        self.menu_focus = false;

        if self.tab_order {
            if client.contains(point)
                && let Some(id) = self
                    .item_at(point)
                    .filter(|item| matches!(item.content, Content::Control(_)))
                    .map(|item| item.id)
            {
                self.emit(DesignEvent::TabOrder(id), cx);
            }
            return;
        }

        if self.creating && client.contains(point) {
            self.drag = Some(DragState {
                kind: DragKind::Create,
                start: point,
                last: point,
                origin: Vec::new(),
                primary: DesignId::default(),
                base: Vec::new(),
                preview: Vec::new(),
                preview_rect: Rect::new(point.x, point.y, 0, 0),
                guide_x: None,
                guide_y: None,
            });
            return;
        }

        if let Some((id, handle)) = self.handle_at(screen) {
            let rect = self
                .items
                .iter()
                .find(|i| i.id == id)
                .map_or(Rect::default(), |i| i.rect);
            self.drag = Some(DragState {
                kind: DragKind::Resize(handle),
                start: point,
                last: point,
                origin: vec![(id, rect)],
                primary: id,
                base: Vec::new(),
                preview: Vec::new(),
                preview_rect: rect,
                guide_x: None,
                guide_y: None,
            });
            return;
        }

        // Nested items: the topmost smallest item is hit first. A second single click at
        // the same place (or Alt+click) cycles to the item below it.
        let stack: Vec<DesignId> = self.items_at(point).iter().map(|item| item.id).collect();
        if !stack.is_empty() {
            let id = if event.clicks >= 2 {
                self.click_cycle = None;
                stack[0]
            } else {
                let same_place = self.click_cycle.as_ref().is_some_and(|cycle| {
                    (screen.x - cycle.point.x).abs() <= 2
                        && (screen.y - cycle.point.y).abs() <= 2
                        && cycle.stack == stack
                });
                let index = if event.alt {
                    stack
                        .iter()
                        .rposition(|id| self.selection.contains(id))
                        .map_or(1.min(stack.len() - 1), |index| {
                            (index + 1).min(stack.len() - 1)
                        })
                } else if same_place {
                    let next = self.click_cycle.as_ref().map_or(0, |cycle| cycle.index + 1);
                    next.min(stack.len() - 1)
                } else {
                    0
                };
                self.click_cycle = Some(ClickCycle {
                    point: screen,
                    stack: stack.clone(),
                    index,
                });
                stack[index]
            };
            if event.clicks >= 2 {
                self.emit(DesignEvent::Activate(vec![id]), cx);
            }
            let mut changed = false;
            if modifiers {
                if let Some(index) = self.selection.iter().position(|s| *s == id) {
                    self.selection.remove(index);
                    changed = true;
                } else {
                    self.selection.push(id);
                    changed = true;
                }
            } else if !self.selection.contains(&id) || event.alt {
                self.selection = vec![id];
                changed = true;
            }
            if changed {
                let selection = self.selection.clone();
                self.emit(DesignEvent::Select(selection), cx);
            }
            if self.selection.contains(&id) {
                let origin: Vec<(DesignId, Rect)> = self
                    .drag_origin_ids()
                    .into_iter()
                    .filter_map(|id| {
                        self.items
                            .iter()
                            .find(|item| item.id == id)
                            .map(|item| (id, item.rect))
                    })
                    .collect();
                if !origin.is_empty() {
                    self.drag = Some(DragState {
                        kind: DragKind::Move,
                        start: point,
                        last: point,
                        origin,
                        primary: id,
                        base: Vec::new(),
                        preview: Vec::new(),
                        preview_rect: Rect::default(),
                        guide_x: None,
                        guide_y: None,
                    });
                }
            }
            return;
        }
        self.click_cycle = None;

        // The workspace around the form is part of the surface too: a click there selects
        // the form (an empty selection), and a drag from it can marquee across the form.
        let base = if modifiers {
            self.selection.clone()
        } else {
            if !self.selection.is_empty() {
                self.selection.clear();
                self.emit(DesignEvent::Select(Vec::new()), cx);
            }
            Vec::new()
        };
        self.drag = Some(DragState {
            kind: DragKind::Band,
            start: point,
            last: point,
            origin: Vec::new(),
            primary: DesignId::default(),
            base,
            preview: Vec::new(),
            preview_rect: Rect::new(point.x, point.y, 0, 0),
            guide_x: None,
            guide_y: None,
        });
        cx.request_redraw();
    }

    fn pointer_move(&mut self, event: &PointerEvent, cx: &mut EventCx<'_, M>) {
        let screen = event.position;
        self.pointer = Some(screen);
        let logical_hover = self.logical_point(screen);
        let hovered = self.item_at(logical_hover).map(|item| item.id);
        if hovered != self.hovered {
            self.hovered = hovered;
            cx.request_redraw();
        }
        if let Some(mut pan) = self.pan_drag.take() {
            let delta = screen - pan.last;
            pan.last = screen;
            if delta != Point::default() {
                pan.moved = true;
                if cx.can_scroll_parent() {
                    cx.scroll_parent_by(delta.x, delta.y);
                } else {
                    self.view_origin = self.view_origin + delta;
                }
                cx.request_redraw();
            }
            self.pan_drag = Some(pan);
            return;
        }
        let point = self.logical_point(screen);
        let Some(mut drag) = self.drag.take() else {
            return;
        };
        drag.last = point;
        match drag.kind {
            DragKind::Create | DragKind::Band => {
                drag.preview_rect = normalized(drag.start, point);
            }
            DragKind::Move => {
                let (mut dx, mut dy) = (point.x - drag.start.x, point.y - drag.start.y);
                let primary_rect = drag
                    .origin
                    .iter()
                    .find(|(id, _)| *id == drag.primary)
                    .map_or(Rect::default(), |(_, rect)| *rect);
                if self.snap && !event.alt {
                    dx = self.snap_value(primary_rect.x + dx) - primary_rect.x;
                    dy = self.snap_value_y(primary_rect.y + dy) - primary_rect.y;
                }
                drag.guide_x = None;
                drag.guide_y = None;
                if self.guides && !event.alt {
                    let others: Vec<Rect> = self
                        .items
                        .iter()
                        .filter(|item| {
                            !item.hidden && !self.selection.contains(&item.id) && !item.is_tray()
                        })
                        .map(|item| item.rect)
                        .collect();
                    let moved = primary_rect.translate(Point::new(dx, dy));
                    if let Some((snap, guide)) = Self::align_x(&others, moved) {
                        dx += snap;
                        drag.guide_x = Some(guide);
                    }
                    if let Some((snap, guide)) = Self::align_y(&others, moved) {
                        dy += snap;
                        drag.guide_y = Some(guide);
                    }
                }
                let client = self.form_content_rect();
                if primary_rect.x + dx < client.x {
                    dx += client.x - (primary_rect.x + dx);
                }
                if primary_rect.y + dy < client.y {
                    dy += client.y - (primary_rect.y + dy);
                }
                drag.preview = drag
                    .origin
                    .iter()
                    .map(|(id, rect)| (*id, rect.translate(Point::new(dx, dy))))
                    .collect();
            }
            DragKind::Resize(handle) => {
                let (_, origin) = drag.origin[0];
                let mut rect = origin;
                let (dx, dy) = (point.x - drag.start.x, point.y - drag.start.y);
                let snap = self.snap && !event.alt;
                let min = self
                    .items
                    .iter()
                    .find(|item| item.id == drag.primary)
                    .map_or(Size::new(MIN_SIZE, MIN_SIZE), |item| item.min);
                if matches!(handle, Handle::West | Handle::NorthWest | Handle::SouthWest) {
                    let mut left = origin.x + dx;
                    if snap {
                        left = self.snap_value(left);
                    }
                    rect.x = left.min(origin.right() - min.width);
                    rect.width = origin.right() - rect.x;
                }
                if matches!(handle, Handle::East | Handle::NorthEast | Handle::SouthEast) {
                    let mut right = origin.right() + dx;
                    if snap {
                        right = self.snap_value(right);
                    }
                    rect.width = (right - origin.x).max(min.width);
                }
                if matches!(
                    handle,
                    Handle::North | Handle::NorthWest | Handle::NorthEast
                ) {
                    let mut top = origin.y + dy;
                    if snap {
                        top = self.snap_value_y(top);
                    }
                    rect.y = top.min(origin.bottom() - min.height);
                    rect.height = origin.bottom() - rect.y;
                }
                if matches!(
                    handle,
                    Handle::South | Handle::SouthWest | Handle::SouthEast
                ) {
                    let mut bottom = origin.bottom() + dy;
                    if snap {
                        bottom = self.snap_value_y(bottom);
                    }
                    rect.height = (bottom - origin.y).max(min.height);
                }
                drag.preview_rect = rect;
            }
        }
        self.drag = Some(drag);
        cx.request_redraw();
    }

    fn pointer_up(&mut self, event: &PointerEvent, cx: &mut EventCx<'_, M>) {
        self.pointer = Some(event.position);
        if let Some(pan) = self.pan_drag.take() {
            if pan.moved {
                cx.request_redraw();
            }
            return;
        }
        let screen = event.position;
        let logical = self.logical_point(screen);
        let Some(drag) = self.drag.take() else {
            return;
        };
        let client = self.form_content_rect();
        match drag.kind {
            DragKind::Create => {
                let mut rect = drag.preview_rect;
                let clicked = rect.width <= 2 && rect.height <= 2;
                if clicked {
                    let at = self.snap_point(logical);
                    rect = Rect::new(
                        at.x,
                        at.y,
                        self.creation_size.width,
                        self.creation_size.height,
                    );
                } else {
                    let snapped = self.snap_rect(rect, event.alt);
                    let size = Size::new(
                        snapped.width.max(self.creation_size.width.min(MIN_SIZE)),
                        snapped.height.max(self.creation_size.height.min(MIN_SIZE)),
                    );
                    rect = Rect::from_origin_size(snapped.origin(), size);
                }
                rect = clamp_to(rect, client);
                self.creating = false;
                self.emit(
                    DesignEvent::Create(DesignCreate {
                        rect: rect.translate(Point::new(-client.x, -client.y)),
                        clicked,
                    }),
                    cx,
                );
            }
            DragKind::Band => {
                let band = drag.preview_rect;
                let mut selection = drag.base;
                for item in &self.items {
                    let rect = item.rect;
                    let fully_inside = !item.hidden
                        && band.x <= rect.x
                        && band.y <= rect.y
                        && rect.right() <= band.right()
                        && rect.bottom() <= band.bottom();
                    if fully_inside && !selection.contains(&item.id) {
                        selection.push(item.id);
                    }
                }
                if selection != self.selection {
                    self.selection = selection.clone();
                    self.emit(DesignEvent::Select(selection), cx);
                }
            }
            DragKind::Move => {
                let changes: Vec<DesignChange> = drag
                    .preview
                    .iter()
                    .filter_map(|(id, after)| {
                        let before = drag
                            .origin
                            .iter()
                            .find(|(origin, _)| origin == id)
                            .map(|(_, rect)| *rect)?;
                        (*after != before).then_some(DesignChange {
                            id: *id,
                            before: form_rect(before, client),
                            after: form_rect(*after, client),
                        })
                    })
                    .collect();
                if !changes.is_empty() {
                    for (id, rect) in &drag.preview {
                        if let Some(item) = self.items.iter_mut().find(|item| item.id == *id) {
                            item.rect = *rect;
                        }
                    }
                    self.emit(DesignEvent::Move(changes), cx);
                }
            }
            DragKind::Resize(_) => {
                let after = drag.preview_rect;
                let before = drag.origin[0].1;
                if after != before {
                    if let Some(item) = self.items.iter_mut().find(|item| item.id == drag.primary) {
                        item.rect = after;
                    }
                    self.emit(
                        DesignEvent::Resize(vec![DesignChange {
                            id: drag.primary,
                            before: form_rect(before, client),
                            after: form_rect(after, client),
                        }]),
                        cx,
                    );
                }
            }
        }
        cx.request_redraw();
    }

    fn snap_point(&self, point: Point) -> Point {
        if self.snap {
            Point::new(self.snap_value(point.x), self.snap_value_y(point.y))
        } else {
            point
        }
    }

    fn snap_rect(&self, rect: Rect, alt: bool) -> Rect {
        if !self.snap || alt {
            return rect;
        }
        let left = self.snap_value(rect.x);
        let top = self.snap_value_y(rect.y);
        let right = self.snap_value(rect.right());
        let bottom = self.snap_value_y(rect.bottom());
        Rect::new(
            left,
            top,
            (right - left).max(MIN_SIZE),
            (bottom - top).max(MIN_SIZE),
        )
    }

    fn align_x(others: &[Rect], moved: Rect) -> Option<(i32, i32)> {
        let mut best: Option<(i32, i32)> = None;
        for other in others {
            for (mine, theirs) in [
                (moved.x, other.x),
                (moved.x + moved.width / 2, other.x + other.width / 2),
                (moved.right(), other.right()),
            ] {
                let delta = theirs - mine;
                if delta.abs() <= 4 && best.is_none_or(|(d, _)| delta.abs() < d.abs()) {
                    best = Some((delta, theirs));
                }
            }
        }
        best
    }

    fn align_y(others: &[Rect], moved: Rect) -> Option<(i32, i32)> {
        let mut best: Option<(i32, i32)> = None;
        for other in others {
            for (mine, theirs) in [
                (moved.y, other.y),
                (moved.y + moved.height / 2, other.y + other.height / 2),
                (moved.bottom(), other.bottom()),
            ] {
                let delta = theirs - mine;
                if delta.abs() <= 4 && best.is_none_or(|(d, _)| delta.abs() < d.abs()) {
                    best = Some((delta, theirs));
                }
            }
        }
        best
    }

    fn move_selection(&mut self, dx: i32, dy: i32, cx: &mut EventCx<'_, M>) {
        let client = self.form_content_rect();
        let ids = self.drag_origin_ids();
        let mut changes = Vec::new();
        for item in self.items.iter_mut().filter(|item| ids.contains(&item.id)) {
            if !item.movable || item.locked || item.is_tray() {
                continue;
            }
            let before = item.rect;
            let mut after = before.translate(Point::new(dx, dy));
            if after.x < client.x {
                after.x = client.x;
            }
            if after.y < client.y {
                after.y = client.y;
            }
            if after != before {
                item.rect = after;
                changes.push(DesignChange {
                    id: item.id,
                    before: form_rect(before, client),
                    after: form_rect(after, client),
                });
            }
        }
        if !changes.is_empty() {
            self.emit(DesignEvent::Move(changes), cx);
            cx.request_redraw();
        }
    }

    fn resize_selection(&mut self, dx: i32, dy: i32, cx: &mut EventCx<'_, M>) {
        let client = self.form_content_rect();
        let mut changes = Vec::new();
        for item in self
            .items
            .iter_mut()
            .filter(|item| self.selection.contains(&item.id))
        {
            if !item.resizable || item.locked || item.is_tray() {
                continue;
            }
            let before = item.rect;
            let after = Rect::new(
                before.x,
                before.y,
                (before.width + dx).max(item.min.width),
                (before.height + dy).max(item.min.height),
            );
            if after != before {
                item.rect = after;
                changes.push(DesignChange {
                    id: item.id,
                    before: form_rect(before, client),
                    after: form_rect(after, client),
                });
            }
        }
        if !changes.is_empty() {
            self.emit(DesignEvent::Resize(changes), cx);
            cx.request_redraw();
        }
    }

    fn key_edit(&mut self, event: &KeyEvent, cx: &mut EventCx<'_, M>) -> bool {
        if !event.pressed {
            return true;
        }
        if event.key == Key::Tab {
            self.cycle_selection(!event.modifiers.shift, cx);
            return true;
        }
        if event.key == Key::Escape {
            if self.tab_order {
                self.tab_order = false;
                self.emit(DesignEvent::TabOrderDone, cx);
                cx.request_redraw();
                return true;
            }
            if self.drag.take().is_some() {
                cx.request_redraw();
                return true;
            }
            if let Some(primary) = self.selection.last().copied() {
                let parent = self
                    .items
                    .iter()
                    .find(|item| item.id == primary)
                    .and_then(|item| item.parent);
                self.selection = parent
                    .filter(|id| self.items.iter().any(|item| item.id == *id))
                    .map_or_else(Vec::new, |id| vec![id]);
                self.click_cycle = None;
                let selection = self.selection.clone();
                self.emit(DesignEvent::Select(selection), cx);
                cx.request_redraw();
                return true;
            }
            // Nothing to cancel: leave Esc to the form's on_key handler and cancel button.
            return false;
        }
        if event.key == Key::Delete {
            if !self.selection.is_empty() {
                let ids = self.selection.clone();
                self.selection.clear();
                self.emit(DesignEvent::Delete(ids), cx);
                cx.request_redraw();
            }
            return true;
        }
        let m = event.modifiers;
        if m.command() && !m.alt {
            let size = self.base.size();
            let anchor = Point::new(size.width / 2, size.height / 2);
            match event.key {
                Key::Char('+' | '=') => {
                    self.zoom_by_user(self.zoom + 1, anchor, cx);
                    return true;
                }
                Key::Char('-') => {
                    self.zoom_by_user(self.zoom - 1, anchor, cx);
                    return true;
                }
                Key::Char('0') => {
                    self.zoom_by_user(MIN_ZOOM, anchor, cx);
                    return true;
                }
                _ => {}
            }
        }
        let (dx, dy) = match event.key {
            Key::Left => (-1, 0),
            Key::Right => (1, 0),
            Key::Up => (0, -1),
            Key::Down => (0, 1),
            _ => return false,
        };
        let step = match self.keyboard {
            DesignKeyboard::Vcl => {
                if m.command() && m.shift {
                    self.grid
                } else {
                    1
                }
            }
            DesignKeyboard::Windows => {
                if m.command() && m.shift {
                    1
                } else if m.command() {
                    self.grid
                } else {
                    1
                }
            }
        };
        let resizes = if self.keyboard == DesignKeyboard::Windows {
            m.shift
        } else {
            m.shift && !m.command()
        };
        if resizes {
            self.resize_selection(dx * step, dy * step, cx);
        } else {
            self.move_selection(dx * step, dy * step, cx);
        }
        true
    }

    fn paint_form(&self, cx: &mut PaintCx<'_>) {
        let client_rect = self.form_client_rect();
        if self.bare {
            let face = self.form_color.unwrap_or(cx.scheme.button_face);
            cx.list().fill_rect(client_rect, face);
            self.paint_background(cx);
            return;
        }
        // The designed form is painted with the same frame as a real window in the active
        // theme: the client stays at a fixed place, so the outer frame grows around it with
        // Classic's 3 px/18 px frame or XP/Vista's measured caption and border.
        let sizes = FrameSizes::resolve(cx.scheme, cx.theme);
        let outer = sizes.outer_for_client(client_rect);
        let mut layout = FrameLayout::new(outer, WindowState::Normal, &sizes, self.frame_style);
        if let Some(buttons) = self.caption_buttons {
            layout.set_caption_buttons(&sizes, buttons);
        }
        frame::paint(
            cx,
            &layout,
            &FrameLook {
                active: true,
                pressed: None,
                hot: None,
                icon: None,
                default_icon: false,
                scheme: cx.scheme,
            },
            &self.caption,
        );
        let client = layout.client;
        let face = self.form_color.unwrap_or(cx.scheme.button_face);
        cx.list().fill_rect(client, face);
        self.paint_background(cx);
    }

    fn smooth_background(&self) -> bool {
        self.zoom_percent > 0 && self.zoom_percent < 100 && self.zoom_percent % 100 != 0
    }

    fn paint_background(&self, cx: &mut PaintCx<'_>) {
        if self.smooth_background() {
            // Painted unscaled after the view transform, with area averaging.
            return;
        }
        let Some(image) = &self.background else {
            return;
        };
        let client = self.form_client_rect();
        let source = Rect::from_origin_size(Point::default(), image.size());
        let dest = Rect::from_origin_size(client.origin(), image.size());
        cx.list().push_clip(client);
        cx.image_part(dest, image, source, Color::rgb(0xffffff));
        cx.list().pop_clip();
    }

    fn paint_smooth_background(&self, cx: &mut PaintCx<'_>, view: View) {
        if !self.smooth_background() {
            return;
        }
        let Some(image) = &self.background else {
            return;
        };
        let client = self.form_client_rect();
        let clip = view.rect(client);
        if clip.width <= 0 || clip.height <= 0 {
            return;
        }
        let dest_x = view.origin.x + (client.x as f32 * view.zoom).round() as i32;
        let dest_y = view.origin.y + (client.y as f32 * view.zoom).round() as i32;
        let dest_w = (image.width() as f32 * view.zoom).round().max(1.0) as i32;
        let dest_h = (image.height() as f32 * view.zoom).round().max(1.0) as i32;
        let scaled = {
            let mut cache = self.scaled_background.borrow_mut();
            if let Some((w, h, cached)) = cache.as_ref()
                && *w == dest_w
                && *h == dest_h
            {
                cached.clone()
            } else {
                let Some(image) = area_downscale(image, dest_w as u32, dest_h as u32) else {
                    return;
                };
                *cache = Some((dest_w, dest_h, image.clone()));
                image
            }
        };
        let dest = Rect::new(dest_x, dest_y, dest_w, dest_h);
        cx.list().push_clip(clip);
        cx.image(dest, &scaled);
        cx.list().pop_clip();
    }

    fn paint_grid(&self, cx: &mut PaintCx<'_>, view: View) {
        if !self.show_grid || self.grid <= 0 {
            return;
        }
        let content = view.rect(self.form_content_rect());
        let face = self.form_color.unwrap_or(cx.scheme.button_face);
        // The design dots stay one screen pixel at every zoom, spaced by the grid times
        // the zoom.
        let origin = view.point(self.grid_origin());
        let step = ((self.grid as f32 * view.zoom).max(1.0)) as i32;
        let dot = cx.scheme.button_text;
        cx.list().push_clip(content);
        if self.pixel_grid && view.zoom >= PIXEL_GRID_ZOOM as f32 {
            // The one-pixel grid: one thin screen-pixel line at every logical pixel boundary.
            let line = Color::new(
                face.r / 4 + dot.r / 4,
                face.g / 4 + dot.g / 4,
                face.b / 4 + dot.b / 4,
                40,
            );
            let mut y = content.y;
            while y < content.bottom() {
                cx.list()
                    .fill_rect(Rect::new(content.x, y, content.width, 1), line);
                y += (view.zoom.max(1.0)) as i32;
            }
            let mut x = content.x;
            while x < content.right() {
                cx.list()
                    .fill_rect(Rect::new(x, content.y, 1, content.height), line);
                x += (view.zoom.max(1.0)) as i32;
            }
        }
        let mut y = origin.y;
        while y < content.bottom() {
            let mut x = origin.x;
            while x < content.right() {
                cx.list().fill_rect(Rect::new(x, y, 1, 1), dot);
                x += step;
            }
            y += step;
        }
        cx.list().pop_clip();
    }

    fn paint_generic_glyph(&self, cx: &mut PaintCx<'_>, rect: Rect) {
        let s = cx.scheme;
        cx.list().fill_rect(rect, s.window);
        cx.edge(rect, Edge::Raised);
        let inset = rect.inset(4);
        cx.list().fill_rect(inset, s.button_face);
        cx.frame_rect(inset, s.button_shadow);
        cx.list()
            .fill_rect(Rect::new(inset.x + 2, inset.y + 2, 3, 3), s.highlight);
    }

    fn paint_item(&self, cx: &mut PaintCx<'_>, item: &DesignItem<M>) {
        match &item.content {
            Content::Control(widget) => {
                let rect = item.rect;
                cx.rect = rect;
                cx.focused = false;
                cx.is_default = false;
                cx.size_grip = false;
                cx.window_resizable = false;
                let base = widget.base();
                cx.list().push_clip(rect);
                cx.with_widget_font(base.font.as_ref(), base.font_size, |cx| {
                    widget.paint(cx);
                });
                cx.list().pop_clip();
            }
            Content::Component { name, glyph } => {
                let base = item.rect;
                let icon = Rect::new(base.x, base.y, 32, 32);
                match glyph {
                    Some(image) => {
                        let source = Rect::from_origin_size(Point::default(), image.size());
                        cx.image_part(icon, image, source, Color::rgb(0xffffff));
                    }
                    None => self.paint_generic_glyph(cx, icon),
                }
                let style = cx.ui_style();
                let width = cx.measure(name, style).width;
                let color = cx.scheme.window_text;
                cx.text(
                    Point::new(icon.x + (32 - width) / 2, icon.bottom() + 1),
                    name,
                    color,
                    style,
                    None,
                );
            }
            Content::Tray { glyph, .. } => {
                let rect = item.rect;
                match glyph {
                    Some(image) => {
                        let source = Rect::from_origin_size(Point::default(), image.size());
                        cx.image_part(rect, image, source, Color::rgb(0xffffff));
                    }
                    None => self.paint_generic_glyph(cx, rect),
                }
            }
            Content::Outline { .. } => {}
        }
    }

    /// Outlines and click-area overlays, drawn in screen pixels after the zoomed content
    /// so borders, dashes and labels keep their size at every zoom.
    fn paint_outlines(&self, cx: &mut PaintCx<'_>, view: View) {
        let style = cx.ui_style();
        for item in &self.items {
            if item.hidden {
                continue;
            }
            let Content::Outline { style: kind, label } = &item.content else {
                continue;
            };
            let rect = view.rect(item.rect);
            match kind {
                OutlineStyle::Thin => {
                    if self.hovered == Some(item.id) || self.selection.contains(&item.id) {
                        cx.frame_rect(rect, cx.scheme.highlight);
                    }
                }
                OutlineStyle::Area => {
                    let highlight = cx.scheme.highlight;
                    cx.list()
                        .fill_rect(rect, Color::new(highlight.r, highlight.g, highlight.b, 48));
                    dashed_frame(cx, rect, cx.scheme.highlight);
                    if !label.is_empty() {
                        let line = crate::text::measure(cx.text.font, "Ag", style)
                            .height
                            .max(1);
                        let font = cx.text.font;
                        let text =
                            crate::text::ellipsize(font, label, (rect.width - 4).max(0), style);
                        let width = cx.measure(&text, style).width;
                        let label_rect = Rect::new(
                            rect.x + 1,
                            rect.y + 1,
                            (width + 4).min((rect.width - 2).max(1)),
                            line + 2,
                        );
                        let back = cx.scheme.info_background;
                        cx.list().fill_rect(label_rect, back);
                        cx.list().push_clip(label_rect);
                        cx.text(
                            Point::new(label_rect.x + 2, label_rect.y + 1),
                            &text,
                            cx.scheme.info_text,
                            style,
                            None,
                        );
                        cx.list().pop_clip();
                    }
                }
            }
        }
    }

    fn paint_selection(&self, cx: &mut PaintCx<'_>, view: View) {
        let multiple = self.selection.len() > 1;
        let primary = self.selection.last().copied();
        for item in self.selected_items() {
            let is_primary = primary == Some(item.id);
            let rect = if matches!(item.content, Content::Component { .. }) {
                view.rect(Rect::new(item.rect.x, item.rect.y, 32, 32))
            } else {
                view.rect(item.rect)
            };
            dotted_rect(cx, rect.inset(-1), cx.scheme.highlight);
            if !item.handles {
                continue;
            }
            if item.is_tray() {
                for corner in Self::corner_rects(rect) {
                    self.paint_handle(cx, corner, is_primary, true);
                }
                continue;
            }
            if item.locked {
                // A locked control keeps its dotted outline but shows one small padlock at
                // the north-west handle instead of sizing handles (VS.NET 2002).
                self.paint_lock(cx, rect);
            } else if item.resizable {
                if !multiple {
                    for (_, handle) in Self::handle_rects(rect) {
                        self.paint_handle(cx, handle, true, false);
                    }
                } else if self.handle_style == HandleStyle::Outline {
                    // VS.NET 2002: the primary control's handles are filled black and the
                    // others are hollow (white with a black border).
                    for (_, handle) in Self::handle_rects(rect) {
                        self.paint_handle(cx, handle, is_primary, false);
                    }
                } else {
                    for corner in Self::corner_rects(rect) {
                        self.paint_handle(cx, corner, false, true);
                    }
                }
            } else {
                for corner in Self::corner_rects(rect) {
                    self.paint_handle(cx, corner, is_primary, !is_primary);
                }
            }
        }
    }

    /// The VS.NET Tab Order view: a small box in each control's top-left corner with its
    /// `TabIndex`. An unassigned control keeps the blue box and white number; an assigned one
    /// turns white with a black number and border.
    fn paint_tab_order(&self, cx: &mut PaintCx<'_>, view: View) {
        let style = cx.ui_style();
        let content = view.rect(self.form_content_rect());
        // Two digits stay readable: the minimum width is "00" plus ~2 px of padding on each
        // side. A box near the form's right or bottom edge slides inside the client.
        let two_digits = cx.measure("00", style).width + 4;
        for item in self.items.iter().filter(|item| !item.is_tray()) {
            if !matches!(item.content, Content::Control(_)) {
                continue;
            }
            let rect = view.rect(item.rect);
            let label = item.tab_index.to_string();
            let text_width = cx.measure(&label, style).width;
            let box_rect = tab_box_rect(rect, text_width, two_digits, content);
            let (fill, border, text) = if item.tab_assigned {
                (
                    cx.scheme.window,
                    cx.scheme.window_text,
                    cx.scheme.window_text,
                )
            } else {
                (
                    cx.scheme.highlight,
                    cx.scheme.highlight,
                    cx.scheme.highlight_text,
                )
            };
            cx.list().fill_rect(box_rect, fill);
            cx.frame_rect(box_rect, border);
            cx.text(
                Point::new(
                    box_rect.x + (box_rect.width - text_width) / 2,
                    box_rect.y + 2,
                ),
                &label,
                text,
                style,
                None,
            );
        }
    }

    /// A small padlock centred on the north-west handle, drawn from primitives.
    fn paint_lock(&self, cx: &mut PaintCx<'_>, rect: Rect) {
        let black = cx.scheme.window_text;
        let white = cx.scheme.window;
        let x = rect.x - HANDLE / 2;
        let y = rect.y - HANDLE / 2;
        // The shackle: a 5×3 hollow arch above the body.
        let shackle = Rect::new(x + 1, y, 5, 3);
        cx.list().fill_rect(shackle, white);
        cx.frame_rect(shackle, black);
        // The body: a 7×5 white box with a black border and a keyhole.
        let body = Rect::new(x, y + 3, 7, 5);
        cx.list().fill_rect(body, white);
        cx.frame_rect(body, black);
        cx.list().fill_rect(Rect::new(x + 3, y + 5, 1, 2), black);
    }

    fn paint_handle(&self, cx: &mut PaintCx<'_>, rect: Rect, primary: bool, gray: bool) {
        let s = cx.scheme;
        match self.handle_style {
            HandleStyle::Solid => {
                let color = if gray { s.button_shadow } else { s.window_text };
                cx.list().fill_rect(rect, color);
            }
            HandleStyle::Outline => {
                if primary && !gray {
                    cx.list().fill_rect(rect, s.window_text);
                } else {
                    cx.list().fill_rect(rect, s.window);
                    cx.frame_rect(rect, s.window_text);
                }
            }
        }
    }

    fn paint_drag(&self, cx: &mut PaintCx<'_>, view: View) {
        let Some(drag) = &self.drag else {
            return;
        };
        match drag.kind {
            DragKind::Band | DragKind::Create => {
                dotted_rect(cx, view.rect(drag.preview_rect), cx.scheme.window_text);
            }
            DragKind::Move => {
                for (_, rect) in &drag.preview {
                    dotted_rect(cx, view.rect(*rect), cx.scheme.window_text);
                }
            }
            DragKind::Resize(_) => {
                dotted_rect(cx, view.rect(drag.preview_rect), cx.scheme.window_text);
            }
        }
        if self.guides {
            let client = view.rect(self.form_content_rect());
            if let Some(x) = drag.guide_x {
                let at = view.point(Point::new(x, 0)).x;
                dotted_line(
                    cx,
                    Point::new(at, client.y),
                    Point::new(at, client.bottom()),
                );
            }
            if let Some(y) = drag.guide_y {
                let at = view.point(Point::new(0, y)).y;
                dotted_line(cx, Point::new(client.x, at), Point::new(client.right(), at));
            }
        }
        let rect = match drag.kind {
            DragKind::Band => return,
            DragKind::Move => drag
                .preview
                .iter()
                .find(|(id, _)| *id == drag.primary)
                .map_or(drag.preview_rect, |(_, rect)| *rect),
            DragKind::Resize(_) | DragKind::Create => drag.preview_rect,
        };
        let content = self.form_content_rect();
        let local = Rect::new(
            rect.x - content.x,
            rect.y - content.y,
            rect.width,
            rect.height,
        );
        let text = format!(
            "{}, {}   {} x {}",
            local.x, local.y, local.width, local.height
        );
        let style = cx.ui_style();
        let line = cx.measure(&text, style);
        let screen_origin = view.origin - self.view_origin;
        let pointer = self
            .pointer
            .unwrap_or_else(|| view.point(drag.last) - screen_origin);
        let size = self.base.size();
        let local_box = Rect::new(
            pointer.x + 14,
            pointer.y + 18,
            line.width + 8,
            line.height + 4,
        );
        let local_box = Rect::new(
            local_box
                .x
                .min((size.width - local_box.width - 2).max(0))
                .max(0),
            local_box
                .y
                .min((size.height - local_box.height - 2).max(0))
                .max(0),
            local_box.width,
            local_box.height,
        );
        let box_rect = local_box.translate(screen_origin);
        let back = cx.scheme.info_background;
        let frame_color = cx.scheme.window_frame;
        cx.list().fill_rect(box_rect, back);
        cx.frame_rect(box_rect, frame_color);
        cx.text(
            Point::new(box_rect.x + 4, box_rect.y + 2),
            &text,
            cx.scheme.info_text,
            style,
            None,
        );
    }
}

impl<M: 'static> WidgetImpl<M> for DesignSurface<M> {
    fn base(&self) -> &Base {
        &self.base
    }

    fn base_mut(&mut self) -> &mut Base {
        &mut self.base
    }

    fn accessible(&self) -> Accessible {
        let names: Vec<String> = self
            .selection
            .iter()
            .filter_map(|id| self.items.iter().find(|item| item.id == *id))
            .map(|item| match &item.content {
                Content::Component { name, .. } | Content::Tray { name, .. } => name.clone(),
                Content::Control(widget) => {
                    let info = widget.accessible_info();
                    if info.name.is_empty() {
                        widget.base().hint.clone()
                    } else {
                        info.name
                    }
                }
                Content::Outline { label, .. } => {
                    if label.is_empty() {
                        "Outline".to_owned()
                    } else {
                        label.clone()
                    }
                }
            })
            .collect();
        let value = if names.is_empty() {
            format!("{} selected", self.selection.len())
        } else {
            format!("{} selected: {}", self.selection.len(), names.join(", "))
        };
        Accessible {
            role: Role::DesignSurface,
            name: if self.caption.is_empty() {
                "Design surface".to_owned()
            } else {
                self.caption.clone()
            },
            value: Some(value),
            checked: None,
            description: None,
        }
    }

    fn focusable(&self) -> bool {
        true
    }

    fn takes_tab(&self, _shift: bool) -> bool {
        true
    }

    fn wants(&self) -> Wants {
        Wants {
            arrows: true,
            tabs: true,
            chars: self.menu_focus,
            // The surface handles Esc itself (cancelling a drag, leaving the Tab Order
            // view) instead of a dialog's cancel button taking it, and keeps default-button
            // Enter suppressed. An idle Esc returns false from `key` so the form's `on_key`
            // handler can see it, while `all_keys` still keeps it from clicking Cancel.
            all_keys: true,
            ..Wants::default()
        }
    }

    fn context_menu(&mut self, at: Point, cx: &mut EventCx<'_, M>) -> bool {
        let logical = self.logical_point(at);
        let item = self.item_at(logical).map(|item| item.id);
        let point = self.form_point(logical);
        if self.on_event.is_none() {
            return false;
        }
        self.emit(DesignEvent::ContextMenu(point, item), cx);
        true
    }

    fn hint_at(
        &self,
        point: Point,
        _font: Option<&crate::text::Font>,
        _style: crate::text::TextStyle,
        _metrics: &crate::theme::ThemeMetrics,
        _command_bar: crate::command_bar::CommandBarStyle,
    ) -> Option<&str> {
        let point = self.logical_point(point);
        let item = self
            .items
            .iter()
            .rev()
            .find(|item| item.rect.contains(point))?;
        match &item.content {
            Content::Component { name, .. } | Content::Tray { name, .. } => Some(name),
            Content::Control(widget) => {
                let hint = &widget.base().hint;
                (!hint.is_empty()).then_some(hint.as_str())
            }
            Content::Outline { label, .. } => (!label.is_empty()).then_some(label.as_str()),
        }
    }

    fn tooltip_part_at(
        &self,
        point: Point,
        _font: Option<&crate::text::Font>,
        _style: crate::text::TextStyle,
        _metrics: &crate::theme::ThemeMetrics,
        _command_bar: crate::command_bar::CommandBarStyle,
    ) -> Option<Rect> {
        let logical = self.logical_point(point);
        let item = self
            .items
            .iter()
            .rev()
            .find(|item| item.rect.contains(logical))?;
        Some(self.screen_rect(item.rect))
    }

    fn cursor(&self, point: Point) -> Cursor {
        match self.handle_at(point).map(|(_, handle)| handle) {
            Some(Handle::West | Handle::East) => Cursor::ResizeHorizontal,
            Some(Handle::North | Handle::South) => Cursor::ResizeVertical,
            Some(Handle::NorthWest | Handle::SouthEast) => Cursor::ResizeNorthWestSouthEast,
            Some(Handle::NorthEast | Handle::SouthWest) => Cursor::ResizeNorthEastSouthWest,
            None => Cursor::Arrow,
        }
    }

    fn preferred_size(
        &self,
        _font: Option<&crate::text::Font>,
        _style: crate::text::TextStyle,
    ) -> Option<Size> {
        Some(self.content_size())
    }

    fn paint(&self, cx: &mut PaintCx<'_>) {
        let area = cx.rect;
        let origin = area.origin();
        let view = View {
            origin: origin + self.view_origin,
            zoom: self.scale(),
        };
        cx.list().push_clip(area);
        let workspace = cx.scheme.app_workspace;
        cx.list().fill_rect(area, workspace);
        cx.list().push_zoom_scaled(view.origin, view.zoom);
        self.paint_form(cx);
        cx.list().pop_zoom();
        self.paint_smooth_background(cx, view);
        self.paint_grid(cx, view);
        // An empty selection shows the form's blue border before the controls are
        // painted, so icons at the client edge stay on top (the original order).
        if self.selection.is_empty() {
            let client = view.rect(self.form_client_rect());
            cx.frame_rect(client.inset(1), cx.scheme.highlight);
        }
        cx.list().push_zoom_scaled(view.origin, view.zoom);
        let content = self.form_content_rect();
        cx.list().push_clip(content);
        for item in &self.items {
            if !item.is_tray() {
                self.paint_item(cx, item);
            }
        }
        cx.list().pop_clip();
        if let Some(tray) = self.tray_rect() {
            let face = cx.scheme.button_face;
            let shadow = cx.scheme.button_shadow;
            let highlight = cx.scheme.button_highlight;
            cx.list().fill_rect(tray, face);
            cx.list()
                .fill_rect(Rect::new(tray.x, tray.y, tray.width, 1), shadow);
            cx.list()
                .fill_rect(Rect::new(tray.x, tray.y + 1, tray.width, 1), highlight);
        }
        for item in self.items.iter().filter(|item| item.is_tray()) {
            self.paint_item(cx, item);
        }
        if let Some(preview) = &self.menu {
            let client = self.form_client_rect();
            cx.list().push_clip(client);
            let widget_rect = cx.rect;
            cx.rect = client;
            cx.focused = self.menu_focus;
            WidgetImpl::<M>::paint(preview, cx);
            cx.rect = widget_rect;
            cx.list().pop_clip();
        }
        cx.list().pop_zoom();
        self.paint_outlines(cx, view);
        if self.tab_order {
            self.paint_tab_order(cx, view);
        } else {
            self.paint_selection(cx, view);
        }
        self.paint_drag(cx, view);
        if cx.focused && cx.show_focus {
            cx.focus_rect(area.inset(1));
        }
        cx.list().pop_clip();
    }

    fn wheel(&mut self, event: crate::widget::WheelEvent, cx: &mut EventCx<'_, M>) -> bool {
        if !self.zoom_enabled {
            return false;
        }
        if event.horizontal {
            let step = event.lines * 24;
            self.pan_by_user(-step, 0, cx);
            return true;
        }
        if event.lines == 0 {
            return true;
        }
        let anchor = self.pointer.unwrap_or_else(|| {
            let size = self.base.size();
            Point::new(size.width / 2, size.height / 2)
        });
        self.zoom_by_user(self.zoom + event.lines.signum(), anchor, cx);
        true
    }

    fn pixel_scroll(
        &mut self,
        dx: f64,
        dy: f64,
        _source: crate::input::ScrollSource,
        _modifiers: crate::input::Modifiers,
        cx: &mut EventCx<'_, M>,
    ) -> bool {
        if !self.is_panning() {
            return false;
        }
        self.scroll_rest.0 += dx;
        self.scroll_rest.1 += dy;
        let step_x = self.scroll_rest.0.round() as i32;
        let step_y = self.scroll_rest.1.round() as i32;
        if step_x != 0 || step_y != 0 {
            self.scroll_rest.0 -= step_x as f64;
            self.scroll_rest.1 -= step_y as f64;
            self.pan_by_user(-step_x, -step_y, cx);
        }
        true
    }

    fn zoom(
        &mut self,
        delta: f64,
        _phase: crate::input::GesturePhase,
        _modifiers: crate::input::Modifiers,
        cx: &mut EventCx<'_, M>,
    ) -> bool {
        if !self.zoom_enabled {
            return false;
        }
        if delta != 0.0 {
            let anchor = self.pointer.unwrap_or_else(|| {
                let size = self.base.size();
                Point::new(size.width / 2, size.height / 2)
            });
            let step = if delta > 0.0 { 1 } else { -1 };
            self.zoom_by_user(self.zoom + step, anchor, cx);
        }
        true
    }

    fn pointer(&mut self, event: PointerEvent, cx: &mut EventCx<'_, M>) {
        match event.kind {
            PointerKind::Down => self.pointer_down(&event, cx),
            PointerKind::Move => self.pointer_move(&event, cx),
            PointerKind::Up => self.pointer_up(&event, cx),
            PointerKind::Enter => self.pointer = Some(event.position),
            PointerKind::Leave => {
                if self.hovered.take().is_some() {
                    cx.request_redraw();
                }
            }
        }
    }

    fn wants_all_buttons(&self) -> bool {
        true
    }

    fn key(&mut self, event: &KeyEvent, cx: &mut EventCx<'_, M>) -> bool {
        if self.menu_focus
            && let Some(preview) = &mut self.menu
            && preview.key(event, cx)
        {
            cx.request_redraw();
            return true;
        }
        self.key_edit(event, cx)
    }

    fn text(&mut self, text: &str, cx: &mut EventCx<'_, M>) {
        if self.menu_focus
            && let Some(preview) = &mut self.menu
        {
            preview.text(text, cx);
            cx.request_redraw();
        }
    }
}

impl<M: 'static> Widget<M> for DesignSurface<M> {}

/// The alignment and spacing operations on a set of designed items. The primary item (the
/// last in the selection) is the reference and never moves.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum DesignAlignment {
    /// Match the primary's left edge.
    Left,
    /// Match the primary's horizontal centre.
    Center,
    /// Match the primary's right edge.
    Right,
    /// Match the primary's top edge.
    Top,
    /// Match the primary's vertical centre.
    Middle,
    /// Match the primary's bottom edge.
    Bottom,
    /// Match the primary's width.
    SameWidth,
    /// Match the primary's height.
    SameHeight,
    /// Match the primary's width and height.
    SameSize,
    /// Equal gaps horizontally between all selected items, keeping the primary fixed.
    SpaceHorizontally,
    /// Equal gaps vertically between all selected items, keeping the primary fixed.
    SpaceVertically,
}

fn selected_pairs(items: &[(DesignId, Rect)], selection: &[DesignId]) -> Vec<(DesignId, Rect)> {
    let mut out = Vec::new();
    for id in selection {
        if out.iter().any(|(seen, _)| seen == id) {
            continue;
        }
        if let Some((_, rect)) = items.iter().find(|(item, _)| item == id) {
            out.push((*id, *rect));
        }
    }
    out
}

fn apply_spacing(mut pairs: Vec<(DesignId, Rect)>, horizontal: bool) -> Vec<DesignChange> {
    if pairs.len() < 3 {
        return Vec::new();
    }
    let primary = *pairs.last().expect("at least three");
    let mut order: Vec<usize> = (0..pairs.len()).collect();
    order.sort_by_key(|index| {
        let rect = pairs[*index].1;
        if horizontal {
            (rect.x, rect.y, pairs[*index].0)
        } else {
            (rect.y, rect.x, pairs[*index].0)
        }
    });
    if horizontal {
        order.sort_by_key(|index| (pairs[*index].1.x, pairs[*index].0));
    } else {
        order.sort_by_key(|index| (pairs[*index].1.y, pairs[*index].0));
    }
    let first = pairs[order[0]].1;
    let last = pairs[*order.last().unwrap()].1;
    let (start, end) = if horizontal {
        (first.x, last.right())
    } else {
        (first.y, last.bottom())
    };
    let total: i64 = order
        .iter()
        .map(|index| {
            let rect = pairs[*index].1;
            i64::from(if horizontal { rect.width } else { rect.height })
        })
        .sum();
    let gaps = (order.len() - 1) as i64;
    let gap = ((i64::from(end - start) - total) / gaps) as i32;
    let mut cursor = start;
    let mut placed = pairs.clone();
    for index in order {
        let size = if horizontal {
            placed[index].1.width
        } else {
            placed[index].1.height
        };
        if horizontal {
            placed[index].1.x = cursor;
        } else {
            placed[index].1.y = cursor;
        }
        cursor += size + gap;
    }
    // Shift the whole run so the primary stays where it was.
    let primary_index = pairs
        .iter()
        .position(|(id, _)| *id == primary.0)
        .expect("primary in pairs");
    let shift = if horizontal {
        primary.1.x - placed[primary_index].1.x
    } else {
        primary.1.y - placed[primary_index].1.y
    };
    for (_, rect) in &mut placed {
        if horizontal {
            rect.x += shift;
        } else {
            rect.y += shift;
        }
    }
    let mut changes = Vec::new();
    for ((id, before), (_, after)) in pairs.drain(..).zip(placed) {
        if before != after {
            changes.push(DesignChange { id, before, after });
        }
    }
    changes
}

/// Runs `op` on `items` (rectangles in any one coordinate space) with the last id in
/// `selection` as the primary reference. Returns a [`DesignChange`] for every rectangle that
/// moves or resizes, in selection order.
pub fn align_items(
    items: &[(DesignId, Rect)],
    selection: &[DesignId],
    op: DesignAlignment,
) -> Vec<DesignChange> {
    let pairs = selected_pairs(items, selection);
    if pairs.len() < 2 {
        return Vec::new();
    }
    if matches!(
        op,
        DesignAlignment::SpaceHorizontally | DesignAlignment::SpaceVertically
    ) {
        return apply_spacing(pairs, op == DesignAlignment::SpaceHorizontally);
    }
    let primary = *pairs.last().expect("at least two");
    let anchor = primary.1;
    let mut changes = Vec::new();
    for (id, before) in &pairs[..pairs.len() - 1] {
        let mut after = *before;
        match op {
            DesignAlignment::Left => after.x = anchor.x,
            DesignAlignment::Center => {
                after.x = anchor.x + (anchor.width - before.width).div_euclid(2)
            }
            DesignAlignment::Right => after.x = anchor.right() - before.width,
            DesignAlignment::Top => after.y = anchor.y,
            DesignAlignment::Middle => {
                after.y = anchor.y + (anchor.height - before.height).div_euclid(2)
            }
            DesignAlignment::Bottom => after.y = anchor.bottom() - before.height,
            DesignAlignment::SameWidth => after.width = anchor.width,
            DesignAlignment::SameHeight => after.height = anchor.height,
            DesignAlignment::SameSize => {
                after.width = anchor.width;
                after.height = anchor.height;
            }
            DesignAlignment::SpaceHorizontally | DesignAlignment::SpaceVertically => {}
        }
        if after != *before {
            changes.push(DesignChange {
                id: *id,
                before: *before,
                after,
            });
        }
    }
    changes
}

/// Align selected items' left edges with the primary item.
pub fn align_left(items: &[(DesignId, Rect)], selection: &[DesignId]) -> Vec<DesignChange> {
    align_items(items, selection, DesignAlignment::Left)
}

/// Align selected items' horizontal centres with the primary item.
pub fn align_center(items: &[(DesignId, Rect)], selection: &[DesignId]) -> Vec<DesignChange> {
    align_items(items, selection, DesignAlignment::Center)
}

/// Align selected items' right edges with the primary item.
pub fn align_right(items: &[(DesignId, Rect)], selection: &[DesignId]) -> Vec<DesignChange> {
    align_items(items, selection, DesignAlignment::Right)
}

/// Align selected items' top edges with the primary item.
pub fn align_top(items: &[(DesignId, Rect)], selection: &[DesignId]) -> Vec<DesignChange> {
    align_items(items, selection, DesignAlignment::Top)
}

/// Align selected items' vertical centres with the primary item.
pub fn align_middle(items: &[(DesignId, Rect)], selection: &[DesignId]) -> Vec<DesignChange> {
    align_items(items, selection, DesignAlignment::Middle)
}

/// Align selected items' bottom edges with the primary item.
pub fn align_bottom(items: &[(DesignId, Rect)], selection: &[DesignId]) -> Vec<DesignChange> {
    align_items(items, selection, DesignAlignment::Bottom)
}

/// Give selected items the primary item's width.
pub fn same_width(items: &[(DesignId, Rect)], selection: &[DesignId]) -> Vec<DesignChange> {
    align_items(items, selection, DesignAlignment::SameWidth)
}

/// Give selected items the primary item's height.
pub fn same_height(items: &[(DesignId, Rect)], selection: &[DesignId]) -> Vec<DesignChange> {
    align_items(items, selection, DesignAlignment::SameHeight)
}

/// Give selected items the primary item's width and height.
pub fn same_size(items: &[(DesignId, Rect)], selection: &[DesignId]) -> Vec<DesignChange> {
    align_items(items, selection, DesignAlignment::SameSize)
}

/// Space selected items evenly horizontally, keeping the primary item fixed.
pub fn space_horizontally(items: &[(DesignId, Rect)], selection: &[DesignId]) -> Vec<DesignChange> {
    align_items(items, selection, DesignAlignment::SpaceHorizontally)
}

/// Space selected items evenly vertically, keeping the primary item fixed.
pub fn space_vertically(items: &[(DesignId, Rect)], selection: &[DesignId]) -> Vec<DesignChange> {
    align_items(items, selection, DesignAlignment::SpaceVertically)
}

/// The Tab Order box: at the control's top-left, at least two digits wide, and slid inside
/// `content` when the control sits at the form's right or bottom edge.
fn tab_box_rect(item: Rect, text_width: i32, two_digits: i32, content: Rect) -> Rect {
    let height = 13;
    let width = (text_width + 4)
        .max(two_digits)
        .max(13)
        .min(content.width.max(1));
    let x = (item.x + 1)
        .min((content.right() - width - 1).max(content.x))
        .max(content.x);
    let y = (item.y + 1)
        .min((content.bottom() - height - 1).max(content.y))
        .max(content.y);
    Rect::new(x, y, width, height)
}

/// The rectangle between two points, normalized.
fn normalized(a: Point, b: Point) -> Rect {
    Rect::new(
        a.x.min(b.x),
        a.y.min(b.y),
        (a.x - b.x).abs(),
        (a.y - b.y).abs(),
    )
}

fn form_rect(rect: Rect, client: Rect) -> Rect {
    rect.translate(Point::new(-client.x, -client.y))
}

fn clamp_to(rect: Rect, area: Rect) -> Rect {
    let x = rect.x.clamp(area.x, area.right() - 1);
    let y = rect.y.clamp(area.y, area.bottom() - 1);
    let width = rect.width.min(area.right() - x).max(1);
    let height = rect.height.min(area.bottom() - y).max(1);
    Rect::new(x, y, width, height)
}

/// A one-pixel dotted (1 on, 1 off) rectangle, like the classic designer's rubber band.
fn dotted_rect(cx: &mut PaintCx<'_>, rect: Rect, color: Color) {
    if rect.width <= 0 || rect.height <= 0 {
        return;
    }
    let mut x = rect.x;
    while x < rect.right() {
        cx.list().fill_rect(Rect::new(x, rect.y, 1, 1), color);
        cx.list()
            .fill_rect(Rect::new(x, rect.bottom() - 1, 1, 1), color);
        x += 2;
    }
    let mut y = rect.y;
    while y < rect.bottom() {
        cx.list().fill_rect(Rect::new(rect.x, y, 1, 1), color);
        cx.list()
            .fill_rect(Rect::new(rect.right() - 1, y, 1, 1), color);
        y += 2;
    }
}

/// A one-pixel dashed border just inside `rect`: four pixels on, three off.
fn dashed_frame(cx: &mut PaintCx<'_>, rect: Rect, color: Color) {
    if rect.width <= 1 || rect.height <= 1 {
        cx.frame_rect(rect, color);
        return;
    }
    let mut x = rect.x;
    while x < rect.right() {
        let run = (rect.right() - x).min(4);
        cx.list().fill_rect(Rect::new(x, rect.y, run, 1), color);
        cx.list()
            .fill_rect(Rect::new(x, rect.bottom() - 1, run, 1), color);
        x += 7;
    }
    let mut y = rect.y + 1;
    while y < rect.bottom() - 1 {
        let run = (rect.bottom() - 1 - y).min(4);
        cx.list().fill_rect(Rect::new(rect.x, y, 1, run), color);
        cx.list()
            .fill_rect(Rect::new(rect.right() - 1, y, 1, run), color);
        y += 7;
    }
}

/// A one-pixel dotted line from `from` to `to`.
fn dotted_line(cx: &mut PaintCx<'_>, from: Point, to: Point) {
    let color = cx.scheme.highlight;
    if from.x == to.x {
        let mut y = from.y;
        while y < to.y {
            cx.list().fill_rect(Rect::new(from.x, y, 1, 1), color);
            y += 2;
        }
    } else {
        let mut x = from.x;
        while x < to.x {
            cx.list().fill_rect(Rect::new(x, from.y, 1, 1), color);
            x += 2;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{
        DesignAlignment, align_bottom, align_center, align_items, align_left, align_middle,
        align_right, align_top, same_height, same_size, same_width, space_horizontally,
        space_vertically, tab_box_rect,
    };
    use crate::{DesignId, Rect};

    fn pairs() -> Vec<(DesignId, Rect)> {
        vec![
            (DesignId::new(1), Rect::new(10, 20, 30, 20)),
            (DesignId::new(2), Rect::new(100, 80, 50, 40)),
            (DesignId::new(3), Rect::new(40, 150, 20, 10)),
        ]
    }

    fn selection() -> Vec<DesignId> {
        vec![DesignId::new(1), DesignId::new(2), DesignId::new(3)]
    }

    #[test]
    fn a_tab_order_box_fits_two_digits_and_stays_inside_the_form() {
        let content = Rect::new(0, 0, 200, 100);
        // A one-digit number still reserves room for "00".
        let one = tab_box_rect(Rect::new(10, 20, 50, 20), 5, 14, content);
        assert_eq!(one, Rect::new(11, 21, 14, 13));
        // At the right and bottom edges the box slides inside the client.
        let edge = tab_box_rect(Rect::new(195, 95, 20, 20), 9, 14, content);
        assert_eq!(edge.width, 14);
        assert!(edge.right() <= content.right());
        assert!(edge.bottom() <= content.bottom());
    }

    #[test]
    fn align_edges_and_centres_use_the_primary_item() {
        let items = pairs();
        let selection = selection();
        let primary = Rect::new(40, 150, 20, 10);
        let left = align_left(&items, &selection);
        assert_eq!(left.len(), 2);
        assert!(left.iter().all(|change| change.after.x == 40));
        assert_eq!(left[0].before, Rect::new(10, 20, 30, 20));
        assert_eq!(left[0].after, Rect::new(40, 20, 30, 20));

        let right = align_right(&items, &selection);
        assert!(
            right
                .iter()
                .all(|change| change.after.right() == primary.right())
        );
        let top = align_top(&items, &selection);
        assert!(top.iter().all(|change| change.after.y == primary.y));
        let bottom = align_bottom(&items, &selection);
        assert!(
            bottom
                .iter()
                .all(|change| change.after.bottom() == primary.bottom())
        );
        let center = align_center(&items, &selection);
        for change in &center {
            assert_eq!(
                change.after.x + change.after.width / 2,
                primary.x + primary.width / 2
            );
        }
        let middle = align_middle(&items, &selection);
        for change in &middle {
            assert_eq!(
                change.after.y + change.after.height / 2,
                primary.y + primary.height / 2
            );
        }
        // The primary is never in the returned changes.
        for changes in [&left, &right, &top, &bottom, &center, &middle] {
            assert!(changes.iter().all(|change| change.id != DesignId::new(3)));
        }
    }

    #[test]
    fn same_size_functions_copy_the_primary_dimensions() {
        let items = pairs();
        let selection = selection();
        let width = same_width(&items, &selection);
        assert_eq!(width.len(), 2);
        assert!(width.iter().all(|change| change.after.width == 20));
        let height = same_height(&items, &selection);
        assert!(height.iter().all(|change| change.after.height == 10));
        let size = same_size(&items, &selection);
        assert!(
            size.iter()
                .all(|change| change.after.width == 20 && change.after.height == 10)
        );
        assert_eq!(
            align_items(&items, &selection, DesignAlignment::SameWidth),
            width
        );
    }

    #[test]
    fn equal_spacing_distributes_gaps_and_keeps_the_primary_fixed() {
        let items = vec![
            (DesignId::new(1), Rect::new(0, 0, 20, 10)),
            (DesignId::new(2), Rect::new(30, 0, 20, 10)),
            (DesignId::new(3), Rect::new(120, 0, 20, 10)),
            (DesignId::new(4), Rect::new(200, 0, 30, 10)),
        ];
        // Primary is item 3 in the middle; items span 0..230, total widths 90.
        let selection = vec![
            DesignId::new(1),
            DesignId::new(2),
            DesignId::new(4),
            DesignId::new(3),
        ];
        let changes = space_horizontally(&items, &selection);
        assert_eq!(changes.len(), 3, "primary 3 stays where it was");
        assert!(changes.iter().all(|change| change.id != DesignId::new(3)));
        let mut rects: Vec<Rect> = items.iter().map(|(_, rect)| *rect).collect();
        for change in &changes {
            let index = items
                .iter()
                .position(|(id, _)| *id == change.id)
                .expect("known id");
            rects[index] = change.after;
        }
        assert_eq!(rects[2], Rect::new(120, 0, 20, 10));
        let gaps: Vec<i32> = rects
            .windows(2)
            .map(|pair| pair[1].x - pair[0].right())
            .collect();
        assert!(gaps.windows(2).all(|pair| pair[0] == pair[1]), "{gaps:?}");
        assert!(gaps[0] >= 0, "{gaps:?}");

        // Two items have no spacing to distribute.
        assert!(space_horizontally(&items[..2], &selection[..2]).is_empty());

        // The vertical version does the same on the y axis.
        let vertical = vec![
            (DesignId::new(1), Rect::new(0, 0, 10, 20)),
            (DesignId::new(2), Rect::new(0, 40, 10, 20)),
            (DesignId::new(3), Rect::new(0, 150, 10, 20)),
        ];
        let changes = space_vertically(
            &vertical,
            &[DesignId::new(1), DesignId::new(2), DesignId::new(3)],
        );
        assert_eq!(changes.len(), 1);
        assert_eq!(changes[0].id, DesignId::new(2));
        assert_eq!(changes[0].after.y, 75);
        assert!(changes.iter().all(|change| change.id != DesignId::new(3)));
    }
}
