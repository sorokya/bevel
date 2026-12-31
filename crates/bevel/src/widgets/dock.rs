//! Docking (DESIGN.md §5.3): a [`DockHost`] fills a form's client area with tool-window
//! zones around a central document area. [`DockPanel`]s dock to an edge, share a zone as
//! bottom tabs, open as document tabs, float as their own tool windows, or collapse to
//! auto-hide tabs. Dragging a caption or tab shows the library's drop guides; [`DockLayout`]
//! saves and restores the arrangement as RON.
//!
//! The host owns the in-window state. Floating panes are moved into a small form of their
//! own by [`Ui`](crate::Ui); the host queues a [`DockAction`] and keeps the serializable
//! rectangle. Auto-hide panes stay in the host tree: the host draws their edge tabs and
//! opens a flyout over the client area.

use std::collections::HashMap;

use serde::{Deserialize, Serialize};

use crate::{
    app::{PointerTarget, Ui},
    color::Color,
    command_bar::CommandBarStyle,
    geometry::{Point, Rect, Size},
    input::{Key, KeyEvent, MouseButton},
    menu::{Menu, MenuItem},
    paint::PaintCx,
    popup::{PopupId, PopupOwner},
    text::{Font, TextRotation, TextStyle, measure, measure_rotated},
    theme::{Edge, ThemeMetrics},
    widget::{
        Accessible, Base, ChildPlacement, Container, EventCx, Notify, PointerEvent, PointerKind,
        Role, Widget, WidgetId, common_widget_methods, downcast_mut, downcast_ref,
        sealed::WidgetImpl,
    },
};

/// Which edge of the dock host a panel docks to. `Center` makes it a document; `Tabbed`
/// joins the target panel's group; `Float` makes it a floating tool window.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum DockSide {
    /// The left tool zone.
    #[default]
    Left,
    /// The right tool zone.
    Right,
    /// The top tool zone.
    Top,
    /// The bottom tool zone.
    Bottom,
    /// The central document area.
    #[serde(rename = "Centre")]
    Center,
    /// Join the target panel's tabbed group.
    Tabbed,
    /// Float as its own tool window.
    Float,
}

impl DockSide {
    fn zone(self) -> Option<usize> {
        match self {
            DockSide::Left => Some(0),
            DockSide::Right => Some(1),
            DockSide::Top => Some(2),
            DockSide::Bottom => Some(3),
            _ => None,
        }
    }
}

/// How a panel is currently shown (VS2002's tool-window states).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum DockPanelState {
    /// Docked in a tool zone or the document area.
    #[default]
    Docked,
    /// In its own tool window.
    Floating,
    /// Collapsed to a tab on its edge's auto-hide strip; hovering opens a flyout.
    AutoHidden,
}

impl DockPanelState {
    /// The stable name used in messages and logs.
    pub fn name(self) -> &'static str {
        match self {
            Self::Docked => "docked",
            Self::Floating => "floating",
            Self::AutoHidden => "auto-hidden",
        }
    }
}

/// How a host shows that a document pane is modified. VS2002 appends " *" to the caption;
/// C++Builder 5's editor tabs show no marker at all.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub enum DirtyMarker {
    /// No marker (C++Builder 5 and the default).
    #[default]
    None,
    /// A " *" suffix after the document's name (Visual Studio .NET 2002).
    Star,
}

/// The look of a dock tab's count badge: quiet neutral, error red, or warning amber.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub enum BadgeKind {
    /// A quiet badge in the tab's own colors.
    #[default]
    Neutral,
    /// An error badge (red).
    Error,
    /// A warning badge (amber).
    Warning,
}

/// A small count badge shown after a dock panel's tab caption, on its tool caption and on
/// its auto-hide tab. Zero counts are the app's choice not to set a badge.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DockBadge {
    text: String,
    kind: BadgeKind,
    accessible: Option<String>,
}

impl DockBadge {
    /// A badge showing `text` (usually a count).
    pub fn new(text: impl Into<String>) -> Self {
        Self {
            text: text.into(),
            kind: BadgeKind::Neutral,
            accessible: None,
        }
    }

    /// A badge showing a count; above 99 it shows `99+` when the whole number does not fit.
    pub fn count(count: u32) -> Self {
        Self::new(count.to_string())
    }

    /// Sets the badge color kind.
    pub fn kind(mut self, kind: BadgeKind) -> Self {
        self.kind = kind;
        self
    }

    /// Sets the text added to the panel's accessible name after the title (for example
    /// `22 errors, 59 warnings`). Without it the badge text is used.
    pub fn accessible(mut self, label: impl Into<String>) -> Self {
        self.accessible = Some(label.into());
        self
    }

    /// The badge's text.
    pub fn text(&self) -> &str {
        &self.text
    }

    /// The badge's color kind.
    pub fn badge_kind(&self) -> BadgeKind {
        self.kind
    }

    /// The accessible label, if one was set.
    pub fn accessible_label(&self) -> Option<&str> {
        self.accessible.as_deref()
    }

    /// What the panel's accessible name appends after its title.
    fn accessible_text(&self) -> &str {
        self.accessible.as_deref().unwrap_or(&self.text)
    }
}

/// A floating or otherwise remembered rectangle, in the dock host's client coordinates.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DockRect {
    /// The left edge.
    pub x: i32,
    /// The top edge.
    pub y: i32,
    /// The width.
    pub width: i32,
    /// The height.
    pub height: i32,
}

impl From<Rect> for DockRect {
    fn from(rect: Rect) -> Self {
        Self {
            x: rect.x,
            y: rect.y,
            width: rect.width,
            height: rect.height,
        }
    }
}

impl From<DockRect> for Rect {
    fn from(rect: DockRect) -> Self {
        Self::new(rect.x, rect.y, rect.width, rect.height)
    }
}

/// How a dragged panel was dropped.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum DockDrop {
    Side(DockSide),
    /// Join the tabbed group under the pointer.
    Group {
        zone: usize,
        group: usize,
    },
    /// Insert a new group at `group` (before the group with that index).
    Split {
        zone: usize,
        group: usize,
    },
    /// Join the tabbed document group at this index (0 = left, 1 = right).
    DocumentGroup(usize),
}

/// A panel caption or tab pointer event, sent to the dock host.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[doc(hidden)]
pub struct DockEvent {
    pub kind: DockPointerKind,
    pub point: Point,
    pub clicks: u8,
}

/// The part of a caption or tab drag the UI forwards to the host.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[doc(hidden)]
pub enum DockPointerKind {
    Down,
    Move,
    Up,
    /// The pointer entered the panel (a flyout cancels its hide delay).
    Enter,
    /// The pointer left the panel (a flyout starts its hide delay).
    Leave,
}

/// Something the host needs the UI (or the platform) to do to a floating pane's window.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum DockAction {
    /// Move `panel` into a window at `rect` (host coordinates).
    Float { panel: WidgetId, rect: Rect },
    /// Put `panel` back where it was docked and close its window.
    Redock { panel: WidgetId },
    /// Paint `panel` above its siblings (an open flyout paints over the docked panes).
    Raise { panel: WidgetId },
}

/// One tool window or document tab. Its content is a child widget filling the client area.
#[derive(Debug)]
pub struct DockPanel {
    base: Base,
    title: String,
    panel_id: String,
    closable: bool,
    pinnable: bool,
    document: bool,
    /// The document's content has unsaved changes (shown per the host's [`DirtyMarker`]).
    dirty: bool,
    /// Set by the host while it lays the panel out: the active caption color.
    active: bool,
    /// The host's pin state; the pushpin points down when pinned, left when not.
    pinned: bool,
    /// Whether a tab strip below already shows this panel's title and badge; the tool
    /// caption then omits the badge so it is not drawn twice.
    tabbed: bool,
    /// The user pressed the caption; keep sending moves even outside it.
    dragging: bool,
    /// The click count of the press that started the drag (double-click detection).
    clicks: u8,
    /// The title changed since the host last synced its tab and floating caption.
    title_changed: bool,
    /// Draws the document tab in italics (a preview tab, VS Code-style).
    preview: bool,
    /// The preview flag changed since the host last synced its tab.
    preview_changed: bool,
    /// Pinned document tab: stays left in its group and is never replaced by a
    /// preview. Tool windows ignore it.
    tab_pinned: bool,
    /// The pinned flag changed since the host last synced its tab.
    tab_pinned_changed: bool,
    /// Optional tooltip shown on the panel's tab or caption.
    hint: String,
    /// Optional count badge shown after the tab/caption.
    badge: Option<DockBadge>,
    /// The badge changed since the host last synced its tab.
    badge_changed: bool,
}

impl DockPanel {
    /// A tool window titled `title`; its stable layout id defaults to the title.
    ///
    /// # Examples
    ///
    /// ```no_run
    /// # use bevel::{DockHost, DockPanel, DockSide, TreeView, Ui};
    /// # fn build(ui: &mut Ui<()>) {
    /// let dock = ui.form().add(DockHost::new());
    /// ui.dock_tool(
    ///     dock,
    ///     DockPanel::new("Project").id("project"),
    ///     DockSide::Left,
    ///     TreeView::new(),
    /// );
    /// # }
    /// ```
    pub fn new(title: impl Into<String>) -> Self {
        let title = title.into();
        Self {
            base: Base::with_size(220, 240),
            panel_id: title.clone(),
            title,
            closable: true,
            pinnable: true,
            document: false,
            dirty: false,
            active: false,
            pinned: false,
            tabbed: false,
            dragging: false,
            clicks: 1,
            title_changed: false,
            preview: false,
            preview_changed: false,
            tab_pinned: false,
            tab_pinned_changed: false,
            hint: String::new(),
            badge: None,
            badge_changed: false,
        }
    }

    /// The stable id used by [`DockLayout`] and the callbacks.
    pub fn id(mut self, id: impl Into<String>) -> Self {
        self.panel_id = id.into();
        self
    }

    /// Chooses whether the caption has a close button.
    pub fn closable(mut self, closable: bool) -> Self {
        self.closable = closable;
        self
    }

    /// Chooses whether the caption has a pushpin.
    pub fn pinnable(mut self, pinnable: bool) -> Self {
        self.pinnable = pinnable;
        self
    }

    /// Makes it a document pane: a tab in the central group, without a tool caption.
    pub fn document(mut self, document: bool) -> Self {
        self.document = document;
        self
    }

    /// Marks a document tab as a preview tab: its title is drawn in italics and the
    /// application decides when a single-click preview is replaced or promoted to a
    /// persistent tab. Generic and app-driven; has no effect on a tool window.
    pub fn preview(mut self, preview: bool) -> Self {
        self.preview = preview && !self.tab_pinned;
        self
    }

    /// Whether the document tab is drawn as a preview (italic title).
    pub fn is_preview(&self) -> bool {
        self.preview
    }

    /// Changes the preview flag silently; the host's tab follows on the next UI sync.
    /// A pinned document tab is persistent and never becomes a preview.
    pub fn set_preview(&mut self, preview: bool) {
        let preview = preview && !self.tab_pinned;
        if self.preview != preview {
            self.preview = preview;
            self.preview_changed = true;
        }
    }

    /// Marks a document tab as pinned: pinned tabs stay left in their group, are
    /// drawn with a pin marker and are never replaced by preview navigation.
    pub fn tab_pinned(mut self, pinned: bool) -> Self {
        self.tab_pinned = pinned;
        if pinned {
            self.preview = false;
        }
        self
    }

    /// Whether the document tab is pinned.
    pub fn is_tab_pinned(&self) -> bool {
        self.tab_pinned
    }

    /// Changes the pinned flag silently; pinning promotes a preview tab. The host's
    /// tab order, marker and preview state follow on the next UI sync.
    pub fn set_tab_pinned(&mut self, pinned: bool) {
        if self.tab_pinned != pinned {
            self.tab_pinned = pinned;
            self.tab_pinned_changed = true;
        }
        if pinned && self.preview {
            self.preview = false;
            self.preview_changed = true;
        }
    }

    /// Marks the document modified. The host shows the host's [`DirtyMarker`] style in the
    /// tab; an app usually also calls [`Ui::set_dirty`](crate::Ui::set_dirty).
    pub fn dirty(mut self, dirty: bool) -> Self {
        self.dirty = dirty;
        self
    }

    /// The panel's caption or tab text.
    #[doc(alias = "title")]
    pub fn caption(&self) -> &str {
        &self.title
    }

    /// Sets the tooltip shown when the pointer rests on the panel's tab or caption.
    pub fn with_hint(mut self, hint: impl Into<String>) -> Self {
        self.hint = hint.into();
        self
    }

    /// Changes the tab/caption tooltip without sending a message.
    pub fn set_hint(&mut self, hint: impl Into<String>) {
        self.hint = hint.into();
    }

    /// The panel's optional tab/caption tooltip.
    pub fn hint(&self) -> &str {
        &self.hint
    }

    /// Sets the count badge shown after the panel's tab caption.
    pub fn badge(mut self, badge: DockBadge) -> Self {
        self.badge = Some(badge);
        self
    }

    /// Changes the tab/caption badge silently; the host's tabs follow on the next UI sync.
    pub fn set_badge(&mut self, badge: Option<DockBadge>) {
        if self.badge != badge {
            self.badge = badge;
            self.badge_changed = true;
        }
    }

    /// The panel's optional tab/caption badge.
    pub fn badge_content(&self) -> Option<&DockBadge> {
        self.badge.as_ref()
    }

    /// The panel's stable layout id.
    pub fn panel_id(&self) -> &str {
        &self.panel_id
    }

    /// Sets the caption or tab text, silently. The host's tab, tool caption, auto-hide
    /// label and floating window title follow on the next UI sync; [`Ui::set_panel_caption`]
    /// updates them immediately.
    ///
    /// [`Ui::set_panel_caption`]: crate::Ui::set_panel_caption
    #[doc(alias = "title")]
    pub fn set_caption(&mut self, title: impl Into<String>) {
        let title = title.into();
        if self.title != title {
            self.title = title;
            self.title_changed = true;
        }
    }

    /// Shows or hides the caption's close button.
    pub fn set_closable(&mut self, closable: bool) {
        self.closable = closable;
    }

    /// Shows or hides the caption's pushpin.
    pub fn set_pinnable(&mut self, pinnable: bool) {
        self.pinnable = pinnable;
    }

    /// Whether the panel is a document tab.
    pub fn is_document(&self) -> bool {
        self.document
    }

    /// Whether the document is marked modified.
    pub fn is_dirty(&self) -> bool {
        self.dirty
    }

    /// Marks the document modified or saved, silently.
    pub fn set_dirty(&mut self, dirty: bool) {
        self.dirty = dirty;
    }

    /// Whether the caption has a close button.
    pub fn is_closable(&self) -> bool {
        self.closable
    }

    /// Whether the caption has a pushpin.
    pub fn is_pinnable(&self) -> bool {
        self.pinnable
    }
}

impl Default for DockPanel {
    fn default() -> Self {
        Self::new("Panel")
    }
}

impl Container for DockPanel {}

/// Thickness of the classic 3D frame around every pinned docked pane, frameless document
/// area and auto-hide flyout (measured from VS6/Office 2000 docked tool windows).
pub(crate) const DOCK_FRAME: i32 = 2;

/// The height of a VS2002-style tool-window caption. Measured from the era's 8 pt UI: one
/// line of text with three pixels above and below. Derived, not seen (no reference capture
/// yet); it follows the theme's tab height so HiDPI and Vista's slightly taller face match.
pub(crate) fn tool_caption_height(metrics: &ThemeMetrics) -> i32 {
    metrics.tab_height.clamp(16, 24)
}

/// The close button in a tool caption, in panel coordinates.
pub(crate) fn caption_close_rect(rect: Rect, metrics: &ThemeMetrics) -> Rect {
    let height = tool_caption_height(metrics).min(rect.height).max(0);
    let size = (height - 4).max(8).min(rect.width);
    Rect::new(rect.right() - 2 - size, rect.y + 2, size, size)
}

/// The pin button in a tool caption, in panel coordinates.
pub(crate) fn caption_pin_rect(rect: Rect, metrics: &ThemeMetrics) -> Rect {
    let close = caption_close_rect(rect, metrics);
    Rect::new(
        close.x - close.width - 1,
        close.y,
        close.width,
        close.height,
    )
}

/// Draws a small flat button used by tool captions.
fn paint_caption_button(cx: &mut PaintCx<'_>, rect: Rect, pressed: bool) {
    let scheme = cx.scheme;
    cx.list().fill_rect(rect, scheme.button_face);
    cx.edge(
        rect,
        if pressed {
            Edge::SunkenThin
        } else {
            Edge::RaisedThin
        },
    );
}

/// A 5×5 “×”.
fn paint_close_glyph(cx: &mut PaintCx<'_>, rect: Rect, color: Color) {
    const ROWS: [&str; 5] = ["#...#", ".#.#.", "..#..", ".#.#.", "#...#"];
    let origin = Point::new(
        rect.x + (rect.width - 5) / 2,
        rect.y + (rect.height - 5) / 2,
    );
    cx.list().pattern(origin, &ROWS, color);
}

/// A sideways pushpin: pointing down when pinned, left when unpinned (VS2002's pin).
fn paint_pin_glyph(cx: &mut PaintCx<'_>, rect: Rect, color: Color, pinned: bool) {
    let center = Point::new(rect.x + rect.width / 2, rect.y + rect.height / 2);
    let mut pixel = |x: i32, y: i32, width: i32, height: i32| {
        let r = Rect::new(x, y, width, height);
        if rect.contains(Point::new(x, y)) {
            cx.list().fill_rect(r, color);
        }
    };
    if pinned {
        // Head at the top, a short body and a needle pointing down.
        pixel(center.x - 3, center.y - 5, 7, 2);
        pixel(center.x - 1, center.y - 3, 3, 4);
        pixel(center.x - 2, center.y, 5, 1);
        pixel(center.x, center.y + 1, 1, 4);
    } else {
        // Head at the right, a short body and a needle pointing left.
        pixel(center.x + 2, center.y - 3, 2, 7);
        pixel(center.x - 1, center.y - 1, 4, 3);
        pixel(center.x - 1, center.y - 2, 1, 5);
        pixel(center.x - 5, center.y, 4, 1);
    }
}

impl<M: 'static> WidgetImpl<M> for DockPanel {
    fn base(&self) -> &Base {
        &self.base
    }

    fn base_mut(&mut self) -> &mut Base {
        &mut self.base
    }

    fn accessible(&self) -> Accessible {
        let name = match &self.badge {
            Some(badge) => format!("{}, {}", self.title, badge.accessible_text()),
            None => self.title.clone(),
        };
        Accessible {
            role: Role::DockPanel,
            name,
            value: None,
            checked: None,
            description: {
                let mut states = Vec::new();
                if self.dirty {
                    states.push("modified");
                }
                if self.preview {
                    states.push("preview");
                }
                if self.tab_pinned {
                    states.push("pinned");
                }
                (!states.is_empty()).then(|| states.join(", "))
            },
        }
    }

    fn is_container(&self) -> bool {
        true
    }

    fn take_notify(&mut self) -> Option<Notify> {
        (std::mem::take(&mut self.title_changed)
            | std::mem::take(&mut self.preview_changed)
            | std::mem::take(&mut self.tab_pinned_changed)
            | std::mem::take(&mut self.badge_changed))
        .then_some(Notify::DockTitle)
    }

    fn set_dock_hint(&mut self, active: bool, document: bool, pinned: bool, tabbed: bool) {
        self.active = active;
        self.document = document;
        self.pinned = pinned;
        self.tabbed = tabbed;
    }

    fn align_rect_themed(
        &self,
        size: Size,
        _font: Option<&Font>,
        _style: TextStyle,
        metrics: &ThemeMetrics,
    ) -> Rect {
        if self.document {
            return Rect::new(0, 0, size.width, size.height);
        }
        let caption = tool_caption_height(metrics).min(size.height).max(0);
        Rect::new(0, caption, size.width, (size.height - caption).max(0))
    }

    fn paint(&self, cx: &mut PaintCx<'_>) {
        let rect = cx.rect;
        let scheme = cx.scheme;
        cx.list().fill_rect(rect, scheme.button_face);
        if self.document {
            return;
        }
        let metrics = *cx.metrics();
        let height = tool_caption_height(&metrics).min(rect.height).max(0);
        let bar = Rect::new(rect.x, rect.y, rect.width, height);
        // Active tool captions use the theme's caption colors (a left-to-right ramp, the
        // tool-window shape) or Classic's solid active caption. Inactive captions are the
        // face with a border, as VS2002 drew them.
        if self.active {
            if cx.part_named("Window.Caption.Active").is_some() {
                cx.list().fill_gradient_h(
                    bar,
                    scheme.active_caption,
                    scheme.gradient_active_caption,
                );
            } else {
                cx.list().fill_rect(bar, scheme.active_caption);
            }
            let line = Rect::new(bar.x, bar.bottom().saturating_sub(1), bar.width, 1);
            cx.list().fill_rect(line, scheme.active_border);
        } else {
            cx.list().fill_rect(bar, scheme.button_face);
            let line = Rect::new(bar.x, bar.bottom().saturating_sub(1), bar.width, 1);
            cx.list().fill_rect(line, scheme.button_shadow);
            let top = Rect::new(bar.x, bar.y, bar.width, 1);
            cx.list().fill_rect(top, scheme.button_highlight);
        }
        let text_color = if self.active {
            scheme.caption_text
        } else {
            scheme.button_text
        };
        let close = caption_close_rect(rect, &metrics);
        let pin = caption_pin_rect(rect, &metrics);
        if self.closable {
            paint_caption_button(cx, close, false);
            paint_close_glyph(cx, close, scheme.button_text);
        }
        if self.pinnable {
            paint_caption_button(cx, pin, false);
            paint_pin_glyph(cx, pin, scheme.button_text, self.pinned);
        }
        let right = if self.pinnable {
            pin.x
        } else if self.closable {
            close.x
        } else {
            rect.right()
        };
        let text_area = Rect::new(rect.x + 4, bar.y, (right - rect.x - 8).max(0), height);
        let text = crate::text::parse_mnemonic(&self.title).0;
        let style = cx.ui_style();
        let caption_badge = if self.tabbed {
            None
        } else {
            self.badge.as_ref()
        };
        let badge_space = caption_badge.map_or(0, |badge| {
            let width = badge_size(cx.text.font, style, badge).width;
            if width + BADGE_GAP <= text_area.width {
                width + BADGE_GAP
            } else {
                0
            }
        });
        let title_room = (text_area.width - badge_space).max(0);
        let font = cx.text.font;
        let text = crate::text::ellipsize(font, &text, title_room, style);
        let size = cx.measure(&text, style);
        cx.list().push_clip(text_area);
        let y = text_area.y + (text_area.height - size.height) / 2;
        let text_x = text_area.x;
        cx.caption_text(
            Point::new(text_x, y),
            &text,
            text_color,
            self.base.enabled,
            None,
        );
        if let Some(badge) = caption_badge
            && badge_space > 0
        {
            let badge_size = badge_size(cx.text.font, style, badge);
            let _ = paint_badge(
                cx,
                badge,
                Point::new(
                    text_area.x + title_room + BADGE_GAP,
                    text_area.y + (text_area.height - badge_size.height) / 2,
                ),
                style,
            );
        }
        cx.list().pop_clip();
    }

    fn pointer(&mut self, event: PointerEvent, cx: &mut EventCx<'_, M>) {
        if self.document {
            return;
        }
        // Enter/leave reach the flyout's hide delay even when they are not on the caption.
        if matches!(event.kind, PointerKind::Enter | PointerKind::Leave) {
            let kind = if event.kind == PointerKind::Enter {
                DockPointerKind::Enter
            } else {
                DockPointerKind::Leave
            };
            cx.notify = Some(Notify::Dock(DockEvent {
                kind,
                point: event.position,
                clicks: 0,
            }));
            return;
        }
        let metrics = cx.metrics;
        let height = tool_caption_height(&metrics).min(self.base.size().height);
        if event.position.y > height && !self.dragging {
            return;
        }
        let kind = match event.kind {
            PointerKind::Down => {
                self.dragging = true;
                self.clicks = event.clicks;
                DockPointerKind::Down
            }
            PointerKind::Move => DockPointerKind::Move,
            PointerKind::Up => {
                self.dragging = false;
                DockPointerKind::Up
            }
            _ => return,
        };
        cx.notify = Some(Notify::Dock(DockEvent {
            kind,
            point: event.position,
            clicks: self.clicks,
        }));
    }
}

impl<M: 'static> Widget<M> for DockPanel {}

/// One group of tabbed tool panes inside a zone, in host coordinates.
#[derive(Debug, Clone, Copy, Default)]
struct GroupGeometry {
    /// The index of the group in its zone's `groups` vector.
    group: usize,
    /// The group's whole rectangle, including its bottom tab strip when it has one.
    rect: Rect,
    /// The body the active pane fills (the rectangle less the tab strip).
    content: Rect,
    /// The bottom tab strip, when the group has more than one visible pane.
    tabs: Rect,
    /// The splitter after this group (empty for the last group).
    splitter: Rect,
}

/// The minimum width of a document group when the document area is split. At 1024×768
/// with the default side docks each half gets ~277 px; the splitter keeps both above this.
const DOC_GROUP_MIN_WIDTH: i32 = 160;

/// One document group's geometry: its whole allocation, its tab strip and its content.
#[derive(Debug, Clone, Copy, Default)]
struct DocGroupGeometry {
    rect: Rect,
    tabs: Rect,
    content: Rect,
}

/// Where a paper's docked panes and documents sit, in host coordinates. Recomputed from the
/// host's size, its zone sizes and the members in each group.
#[derive(Debug, Clone, Default)]
struct Geometry {
    zones: [Rect; 4],
    /// The stacked or side-by-side groups of each zone.
    groups: [Vec<GroupGeometry>; 4],
    splitters: [Rect; 4],
    /// The auto-hide tab strip on each edge, if that edge has auto-hidden panes.
    auto_strips: [Rect; 4],
    center: Rect,
    /// The left and right side-by-side document groups.
    doc_groups: [DocGroupGeometry; 2],
    /// The splitter between the two document groups when split.
    doc_splitter: Rect,
}

#[derive(Debug, Clone)]
struct Entry {
    id: WidgetId,
    panel_id: String,
    title: String,
    side: DockSide,
    /// The side a floating pane goes back to.
    return_side: DockSide,
    document: bool,
    closed: bool,
    closable: bool,
    pinnable: bool,
    /// The document's content has unsaved changes (shown by the host's marker style).
    dirty: bool,
    /// Draws the document tab in italics (a preview tab).
    preview: bool,
    /// Pinned document tab (stays left, never a preview).
    tab_pinned: bool,
    /// The pane is collapsed to its edge's auto-hide strip.
    auto_hidden: bool,
    /// Temporarily hidden without changing its docked/auto-hidden/floating
    /// state (used for map-only panels while a non-map document is active).
    hidden: bool,
    /// Where its floating window is, in host coordinates.
    floating: Option<Rect>,
    /// The group it left (or is in), so closing and reopening restores its place.
    return_group: usize,
    order: u32,
    /// Optional tooltip shown when the pointer rests on the tab or caption.
    hint: String,
    /// Optional count badge shown after the tab caption.
    badge: Option<DockBadge>,
}

impl Entry {
    fn state(&self) -> DockPanelState {
        if self.floating.is_some() {
            DockPanelState::Floating
        } else if self.auto_hidden {
            DockPanelState::AutoHidden
        } else {
            DockPanelState::Docked
        }
    }
}

fn zone_side(zone: usize) -> DockSide {
    match zone {
        0 => DockSide::Left,
        1 => DockSide::Right,
        2 => DockSide::Top,
        _ => DockSide::Bottom,
    }
}

/// A group inside a zone: its tabbed members and the size weight it gets along the zone's
/// split axis (height for left/right zones, width for top/bottom zones).
#[derive(Debug, Clone)]
struct Group {
    members: Vec<WidgetId>,
    active: Option<WidgetId>,
    weight: i32,
}

impl Default for Group {
    fn default() -> Self {
        Self {
            members: Vec::new(),
            active: None,
            weight: 1,
        }
    }
}

impl Group {
    fn visible(&self) -> bool {
        !self.members.is_empty()
    }
}

#[derive(Debug, Clone, Default)]
struct Zone {
    groups: Vec<Group>,
}

/// One side-by-side document group: its tabs in canonical order (pinned tabs first),
/// the active tab shown in the group and its share of a split document area.
#[derive(Debug, Clone)]
struct DocGroup {
    docs: Vec<WidgetId>,
    active: Option<WidgetId>,
    weight: i32,
}

impl Default for DocGroup {
    fn default() -> Self {
        Self {
            docs: Vec::new(),
            active: None,
            weight: 1,
        }
    }
}

/// The zone and group a pane belongs to, or the group the user last activated.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct GroupId {
    zone: usize,
    group: usize,
}

#[derive(Debug, Clone)]
struct DockState {
    entries: Vec<Entry>,
    zones: [Zone; 4],
    /// Left and right side-by-side document groups. Group 1 is empty when unsplit.
    doc_groups: [DocGroup; 2],
    /// The globally active document (the active tab of the focused group).
    active_doc: Option<WidgetId>,
    /// Which document group owns the keyboard/focus, 0 (left) or 1 (right).
    active_doc_group: usize,
    sizes: [i32; 4],
}

impl Default for DockState {
    fn default() -> Self {
        Self {
            entries: Vec::new(),
            zones: std::array::from_fn(|_| Zone::default()),
            doc_groups: [DocGroup::default(), DocGroup::default()],
            active_doc: None,
            active_doc_group: 0,
            sizes: [220, 220, 160, 160],
        }
    }
}

impl DockState {
    /// Removes a panel from the host state entirely (used when its widget is destroyed,
    /// unlike [`DockHost::close_panel`], which keeps its entry so it can be shown again).
    fn remove_panel(&mut self, panel: WidgetId) -> bool {
        let Some(index) = self.entries.iter().position(|entry| entry.id == panel) else {
            return false;
        };
        self.entries.remove(index);
        for zone in &mut self.zones {
            for group in &mut zone.groups {
                group.members.retain(|id| *id != panel);
                if group.active == Some(panel) {
                    group.active = group.members.first().copied();
                }
            }
            zone.groups.retain(Group::visible);
        }
        for group in &mut self.doc_groups {
            group.docs.retain(|id| *id != panel);
            if group.active == Some(panel) {
                group.active = group.docs.first().copied();
            }
        }
        if self.active_doc == Some(panel) {
            self.active_doc = None;
        }
        true
    }

    fn all_docs(&self) -> impl Iterator<Item = WidgetId> + '_ {
        self.doc_groups
            .iter()
            .flat_map(|group| group.docs.iter().copied())
    }

    fn doc_count(&self) -> usize {
        self.doc_groups.iter().map(|group| group.docs.len()).sum()
    }

    fn doc_group_of(&self, panel: WidgetId) -> Option<usize> {
        self.doc_groups
            .iter()
            .position(|group| group.docs.contains(&panel))
    }

    fn split_documents(&self) -> bool {
        !self.doc_groups[1].docs.is_empty() && !self.doc_groups[0].docs.is_empty()
    }
}

#[derive(Debug, Clone, Copy, Default)]
struct Drag {
    panel: Option<WidgetId>,
    start: Point,
    point: Point,
    active: bool,
    target: Option<DockDrop>,
    target_rect: Option<Rect>,
    split: Option<SplitId>,
    split_start: Point,
    split_size: i32,
    close: bool,
    pin: bool,
    /// The dragged tab is a document that may be reordered within the strip.
    reorder: bool,
    /// The document group the dragged tab belongs to.
    reorder_group: usize,
    /// The document's index in its group when the drag started (Escape restores it).
    reorder_origin: usize,
    /// At least one live reorder moved the tab.
    reorder_changed: bool,
}

/// The splitter being dragged: a zone's outer edge, or one between two groups.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum SplitId {
    Zone(usize),
    Group {
        zone: usize,
        group: usize,
    },
    /// The splitter between the two side-by-side document groups.
    DocSplit,
}

/// The documents in most-recently-used order while a Ctrl+Tab sequence walks them.
#[derive(Debug, Clone)]
struct DocCycle {
    order: Vec<WidgetId>,
    cursor: usize,
}

#[derive(Debug, Clone, Copy)]
struct DocStrip {
    rect: Rect,
    arrows: [Rect; 2],
    close: Option<Rect>,
    /// The "Active Files" drop-down button, when the host enables it.
    menu: Option<Rect>,
    overflow: bool,
    active_closable: bool,
}

#[derive(Debug, Clone)]
struct TabHit {
    panel: WidgetId,
    title: String,
    rect: Rect,
    close: Option<Rect>,
    /// The pin glyph of a pinned document tab, where the close glyph would sit.
    pin: Option<Rect>,
    zone: Option<usize>,
    group: Option<usize>,
    /// Draws the title in italics (a preview document tab).
    preview: bool,
    /// Optional count badge drawn after the caption.
    badge: Option<DockBadge>,
}

/// One auto-hidden pane's tab on an edge strip.
#[derive(Debug, Clone)]
struct AutoTab {
    panel: WidgetId,
    title: String,
    rect: Rect,
    side: usize,
    /// Optional count badge drawn on the auto-hide tab.
    badge: Option<DockBadge>,
}

/// Horizontal auto-hide tab metrics: left pad, 8 px window glyph, gap and right pad.
const AUTO_ICON_SIZE: i32 = 8;
const AUTO_HORIZONTAL_PAD_LEFT: i32 = 3;
const AUTO_HORIZONTAL_GAP: i32 = 3;
const AUTO_HORIZONTAL_PAD_RIGHT: i32 = 4;
const AUTO_HORIZONTAL_EXTRA: i32 =
    AUTO_HORIZONTAL_PAD_LEFT + AUTO_ICON_SIZE + AUTO_HORIZONTAL_GAP + AUTO_HORIZONTAL_PAD_RIGHT;
/// Vertical auto-hide tab metrics: top pad, 8 px window glyph, gap and bottom pad.
const AUTO_VERTICAL_PAD_TOP: i32 = 3;
const AUTO_VERTICAL_GAP: i32 = 2;
const AUTO_VERTICAL_PAD_BOTTOM: i32 = 1;
const AUTO_VERTICAL_EXTRA: i32 =
    AUTO_VERTICAL_PAD_TOP + AUTO_ICON_SIZE + AUTO_VERTICAL_GAP + AUTO_VERTICAL_PAD_BOTTOM;

/// A pending auto-hide flyout timer: show `panel`'s flyout, or hide it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum FlyoutTimer {
    Show(WidgetId),
    Hide,
}

/// Where the pointer and keyboard focus are relative to one dock host's auto-hide
/// flyout, computed by [`Ui::sync_dock_flyouts`].
#[derive(Debug, Clone, Copy, Default)]
struct FlyoutHover {
    /// The auto-hidden pane whose edge tab is under the pointer.
    tab: Option<WidgetId>,
    /// The pointer is over the open flyout (or any child widget inside it).
    flyout: bool,
    /// The pointer is over a popup or menu opened from the flyout.
    popup: bool,
    /// The keyboard focus is inside the open flyout.
    focus: bool,
}

/// One docked panel's entry in a saved layout.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DockPanelLayout {
    /// The panel's stable id.
    pub id: String,
    /// The zone or the center it docks to.
    pub side: DockSide,
    /// Whether it is a document tab.
    pub document: bool,
    /// Whether it is closed.
    pub closed: bool,
    /// Whether it is the active pane of its group.
    pub active: bool,
    /// Its position within the group.
    pub order: u32,
    /// The zone group the pane belongs to, from top to bottom (left/right zones) or left to
    /// right (top/bottom zones). Old layouts without it are one group.
    #[serde(default)]
    pub group: u32,
    /// The tool window's rectangle when it floats (host client coordinates).
    #[serde(default)]
    pub floating: Option<DockRect>,
    /// The pane is collapsed to its edge's auto-hide strip.
    #[serde(default)]
    pub auto_hidden: bool,
    /// A pinned document tab (kept left; never a preview).
    #[serde(default, skip_serializing_if = "is_false")]
    pub pinned: bool,
}

fn is_false(value: &bool) -> bool {
    !*value
}

/// One group of a zone in a saved layout. A group holds the tabbed panes with the same
/// `group` index on the same side; `weight` is its share of the zone's split axis.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DockGroupLayout {
    /// The zone the group belongs to.
    pub side: DockSide,
    /// The group's index within the zone.
    pub group: u32,
    /// The group's share of the zone's split axis.
    #[serde(default = "default_group_weight")]
    pub weight: i32,
    /// Whether this is the zone group the user last activated.
    #[serde(default)]
    pub active: bool,
}

fn default_group_weight() -> i32 {
    1
}

/// The four zone sizes a layout remembers.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DockSizes {
    /// The left zone's width.
    pub left: i32,
    /// The right zone's width.
    pub right: i32,
    /// The top zone's height.
    pub top: i32,
    /// The bottom zone's height.
    pub bottom: i32,
}

impl Default for DockSizes {
    fn default() -> Self {
        Self {
            left: 220,
            right: 220,
            top: 160,
            bottom: 150,
        }
    }
}

/// A stable, serializable snapshot of a host's arrangement.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DockLayout {
    /// The panels, in host order.
    pub panels: Vec<DockPanelLayout>,
    /// The zone sizes.
    pub sizes: DockSizes,
    /// The zone groups and their weights. Empty in layouts saved before groups existed.
    #[serde(default)]
    pub groups: Vec<DockGroupLayout>,
}

impl DockLayout {
    /// Writes the layout as pretty RON.
    pub fn save(&self) -> String {
        ron::ser::to_string_pretty(self, ron::ser::PrettyConfig::new())
            .expect("a dock layout always serializes")
    }

    /// Reads a layout written by [`save`](Self::save). Errors name the problem.
    pub fn load(text: &str) -> Result<Self, crate::Error> {
        ron::from_str(text).map_err(|error| {
            crate::Error::new(crate::ErrorKind::Layout, format!("dock layout: {error}"))
        })
    }
}

type PanelMessage<M> = Box<dyn Fn(&str) -> M>;
type StateMessage<M> = Box<dyn Fn(&str, DockPanelState) -> M>;
type LayoutMessage<M> = Box<dyn Fn() -> M>;
type OrderMessage<M> = Box<dyn Fn(&[&str]) -> M>;

/// What `Ui::dock_tool`/`dock_document` registers for a new pane.
pub(crate) struct PanelSpec {
    pub id: String,
    pub title: String,
    pub hint: String,
    pub side: DockSide,
    pub document: bool,
    pub closable: bool,
    pub pinnable: bool,
    pub dirty: bool,
    pub preview: bool,
    pub tab_pinned: bool,
    pub badge: Option<DockBadge>,
}

/// The dock host: a client-area container with left/right/top/bottom tool zones around a
/// central document area.
pub struct DockHost<M> {
    base: Base,
    state: DockState,
    /// The arrangement at the first layout, for View → Reset Layout.
    initial: Option<DockState>,
    /// The active group at the first layout, restored with the state.
    initial_active: Option<GroupId>,
    metrics: ThemeMetrics,
    /// The zone (0–3) or the document group (4) the user last activated; only that group's
    /// tool caption is drawn active, as VS2002 does.
    active_group: Option<GroupId>,
    /// First document tab shown when each group's strip overflows.
    doc_first: [usize; 2],
    /// The active document at the last rebuild of each group, so activation reveals it
    /// but arrow scrolling can move it off-screen.
    shown_active_doc: [Option<WidgetId>; 2],
    /// Whether each document strip has hidden tabs.
    doc_overflow: [bool; 2],
    /// Each document strip's left/right scroll arrows, in host coordinates.
    doc_arrows: [[Rect; 2]; 2],
    /// Each document strip's close button at the right end, in host coordinates.
    doc_close: [Option<Rect>; 2],
    /// Each document strip's "Active Files" drop-down button, in host coordinates.
    doc_menu: [Option<Rect>; 2],
    /// The documents the open list's command ids index, in row order.
    doc_menu_commands: Vec<WidgetId>,
    /// A pending saved active document group from a layout applied before its document
    /// panels were registered (lazily opened tabs).
    pending_doc_active: Option<usize>,
    /// The documents in most-recently-used order, active first.
    doc_mru: Vec<WidgetId>,
    /// A Ctrl+Tab sequence's fixed order and cursor, so repeated presses walk the list
    /// instead of toggling between the two most recent documents.
    doc_cycle: Option<DocCycle>,
    /// Host options for the document strip (all off by default except the dirty marker).
    dirty_marker: DirtyMarker,
    tab_close_buttons: bool,
    middle_click_closes: bool,
    active_files_menu: bool,
    drag: Drag,
    tabs: Vec<TabHit>,
    /// Auto-hidden panes' edge tabs.
    auto_tabs: Vec<AutoTab>,
    /// The pane whose flyout is open (painted over the client area).
    flyout: Option<WidgetId>,
    /// The flyout's rectangle in host coordinates.
    flyout_rect: Rect,
    /// A pending hover timer for the flyout.
    flyout_timer: Option<FlyoutTimer>,
    /// Whether keyboard focus was inside the open flyout at the last sync, so focus
    /// leaving it can close the flyout.
    flyout_focused: bool,
    /// What the UI must do to floating windows after a user action.
    actions: Vec<DockAction>,
    on_close: Option<PanelMessage<M>>,
    on_close_requested: Option<PanelMessage<M>>,
    on_activate: Option<PanelMessage<M>>,
    on_state_changed: Option<StateMessage<M>>,
    on_layout_changed: Option<LayoutMessage<M>>,
    on_document_order_changed: Option<OrderMessage<M>>,
    on_tab_double_click: Option<PanelMessage<M>>,
    on_tab_pin_clicked: Option<PanelMessage<M>>,
    /// Layout entries for lazily created panels that were not registered when a
    /// saved layout was applied; each is restored when its panel is inserted.
    pending_panels: Vec<DockPanelLayout>,
    /// Saved group weights for groups that have no registered panel yet.
    pending_groups: Vec<DockGroupLayout>,
    /// Saved group number to local group index mapping for groups already created.
    pending_group_map: [Vec<(u32, usize)>; 4],
}

impl<M> std::fmt::Debug for DockHost<M> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("DockHost")
            .field("base", &self.base)
            .field("panels", &self.state.entries.len())
            .finish_non_exhaustive()
    }
}

impl<M: 'static> DockHost<M> {
    /// A host filling its parent; add panels with [`Ui::dock_tool`](crate::Ui::dock_tool) and
    /// [`Ui::dock_document`](crate::Ui::dock_document).
    ///
    /// # Examples
    ///
    /// ```no_run
    /// # use bevel::{DockHost, DockPanel, Memo, Ui};
    /// # fn build(ui: &mut Ui<()>) {
    /// let dock = ui.form().add(DockHost::new());
    /// ui.dock_document(dock, DockPanel::new("Untitled"), Memo::new(""));
    /// # }
    /// ```
    pub fn new() -> Self {
        let mut base = Base::with_size(640, 480);
        base.align = crate::Align::Client;
        Self {
            base,
            state: DockState::default(),
            initial: None,
            initial_active: None,
            metrics: ThemeMetrics::default(),
            active_group: None,
            doc_first: [0; 2],
            shown_active_doc: [None; 2],
            doc_overflow: [false; 2],
            doc_arrows: [[Rect::default(); 2]; 2],
            doc_close: [None; 2],
            doc_menu: [None; 2],
            doc_menu_commands: Vec::new(),
            pending_doc_active: None,
            doc_mru: Vec::new(),
            doc_cycle: None,
            dirty_marker: DirtyMarker::None,
            tab_close_buttons: false,
            middle_click_closes: false,
            active_files_menu: false,
            drag: Drag::default(),
            tabs: Vec::new(),
            auto_tabs: Vec::new(),
            flyout: None,
            flyout_rect: Rect::default(),
            flyout_timer: None,
            flyout_focused: false,
            actions: Vec::new(),
            on_close: None,
            on_close_requested: None,
            on_activate: None,
            on_state_changed: None,
            on_layout_changed: None,
            on_document_order_changed: None,
            on_tab_double_click: None,
            on_tab_pin_clicked: None,
            pending_panels: Vec::new(),
            pending_groups: Vec::new(),
            pending_group_map: std::array::from_fn(|_| Vec::new()),
        }
    }

    common_widget_methods!();

    /// Sends `message(panel_id)` when the user closes a panel. The panel is already hidden
    /// (as with [`Ui::close_panel`](crate::Ui::close_panel)) when the message arrives.
    ///
    /// For a close that can be refused (unsaved changes), use
    /// [`on_close_requested`](Self::on_close_requested) instead: it leaves the panel open
    /// until the app calls [`Ui::remove_panel`](crate::Ui::remove_panel).
    pub fn on_close(mut self, message: impl Fn(&str) -> M + 'static) -> Self {
        self.on_close = Some(Box::new(message));
        self
    }

    /// Sends `message(panel_id)` when the user asks to close a panel, without closing or
    /// hiding it. The app answers by calling
    /// [`Ui::remove_panel`](crate::Ui::remove_panel) to destroy the panel and its content,
    /// or ignores the message to keep it open (for example after a "Save changes?" prompt).
    ///
    /// When set, this replaces [`on_close`](Self::on_close)'s automatic hide-and-report
    /// behavior. User closers (the caption `×`, document strip close button, per-tab close
    /// glyph, middle click, Ctrl+F4 and a floating window's close button) all send this
    /// message. Like every programmatic setter, `remove_panel` sends no message and raises no
    /// `on_layout_changed`.
    pub fn on_close_requested(mut self, message: impl Fn(&str) -> M + 'static) -> Self {
        self.on_close_requested = Some(Box::new(message));
        self
    }

    /// Sends `message(panel_id)` when the user activates a panel or document tab. The
    /// newly active panel is already visible (its layout has been applied), so the handler
    /// can call [`Ui::focus`](crate::Ui::focus) on a widget inside it synchronously.
    pub fn on_activate(mut self, message: impl Fn(&str) -> M + 'static) -> Self {
        self.on_activate = Some(Box::new(message));
        self
    }

    /// Sends `message(panel_id, state)` when a user floats, re-docks or auto-hides a pane.
    pub fn on_state_changed(
        mut self,
        message: impl Fn(&str, DockPanelState) -> M + 'static,
    ) -> Self {
        self.on_state_changed = Some(Box::new(message));
        self
    }

    /// Sends `message` when a user action changed the arrangement (drop, splitter, close,
    /// pin), for the app to persist.
    pub fn on_layout_changed(mut self, message: M) -> Self
    where
        M: Clone + 'static,
    {
        self.on_layout_changed = Some(Box::new(move || message.clone()));
        self
    }

    /// Sends the message `message()` computes when a user action changed the arrangement.
    pub fn on_layout_changed_with(mut self, message: impl Fn() -> M + 'static) -> Self {
        self.on_layout_changed = Some(Box::new(message));
        self
    }

    /// Sends `message(order)` with the documents' stable ids in their new left-to-right order
    /// after the user drags a tab within the strip.
    pub fn on_document_order_changed(mut self, message: impl Fn(&[&str]) -> M + 'static) -> Self {
        self.on_document_order_changed = Some(Box::new(message));
        self
    }

    /// Sends `message(panel_id)` when the user double-clicks a document tab's title. The
    /// tab is already active; a preview tab can be promoted to a persistent one here.
    pub fn on_tab_double_click(mut self, message: impl Fn(&str) -> M + 'static) -> Self {
        self.on_tab_double_click = Some(Box::new(message));
        self
    }

    /// Sends `message(panel_id)` when the user clicks the pin glyph on a pinned document
    /// tab. The tab is not activated and the host does not change its pinned state; the
    /// app unpins it through [`Ui::set_panel_tab_pinned`](crate::Ui::set_panel_tab_pinned).
    pub fn on_tab_pin_clicked(mut self, message: impl Fn(&str) -> M + 'static) -> Self {
        self.on_tab_pin_clicked = Some(Box::new(message));
        self
    }

    /// How modified documents are marked: no marker (C++Builder 5) or a " *" suffix
    /// (VS2002). Off by default; Bevel Workbench turns the star on.
    pub fn with_dirty_marker(mut self, marker: DirtyMarker) -> Self {
        self.dirty_marker = marker;
        self
    }

    /// Draws a small close glyph on every document tab (off by default, as VS2002 only has
    /// the single × at the strip's right end).
    pub fn tab_close_buttons(mut self, show: bool) -> Self {
        self.tab_close_buttons = show;
        self
    }

    /// Closes a tab on a middle-click. VS2003 and later behavior, and off by default.
    /// Derived, not seen: no reference capture of a VS2002 middle-click exists.
    pub fn middle_click_closes(mut self, closes: bool) -> Self {
        self.middle_click_closes = closes;
        self
    }

    /// Shows VS2002's ▼ "Active Files" drop-down at the document strip's right end. Off by
    /// default; Bevel Workbench turns it on.
    pub fn active_files_menu(mut self, show: bool) -> Self {
        self.active_files_menu = show;
        self
    }

    /// The host's dirty marker style.
    pub fn dirty_marker(&self) -> DirtyMarker {
        self.dirty_marker
    }

    /// Whether document tabs have their own close glyphs.
    pub fn has_tab_close_buttons(&self) -> bool {
        self.tab_close_buttons
    }

    /// Whether a middle-click closes a tab.
    pub fn closes_on_middle_click(&self) -> bool {
        self.middle_click_closes
    }

    /// Whether the document strip shows the "Active Files" drop-down.
    pub fn has_active_files_menu(&self) -> bool {
        self.active_files_menu
    }

    /// Moves a document to the front of the most-recently-used order.
    fn note_recent(&mut self, id: WidgetId) {
        self.doc_mru.retain(|other| *other != id);
        self.doc_mru.insert(0, id);
    }

    /// Drops closed documents from the activation history.
    fn sync_mru(&mut self) {
        let open: Vec<WidgetId> = self
            .state
            .all_docs()
            .filter(|id| self.entry(*id).is_some_and(|entry| !entry.closed))
            .collect();
        self.doc_mru.retain(|id| open.contains(id));
    }

    /// The document cycle order: the active document, then the previously active
    /// documents (MRU), then any document that has not been activated yet in tab order.
    fn document_cycle_order(&self) -> Vec<WidgetId> {
        let open: Vec<WidgetId> = self
            .state
            .all_docs()
            .filter(|id| self.entry(*id).is_some_and(|entry| !entry.closed))
            .collect();
        let mut order = Vec::with_capacity(open.len());
        if let Some(active) = self.state.active_doc
            && open.contains(&active)
        {
            order.push(active);
        }
        for id in &self.doc_mru {
            if open.contains(id) && !order.contains(id) {
                order.push(*id);
            }
        }
        for id in &open {
            if !order.contains(id) {
                order.push(*id);
            }
        }
        order
    }

    /// Chooses which document becomes active in `group` when `closed` is removed: the
    /// most recently used remaining document in that group, else the tab to its left
    /// (or the right one when it was the first tab).
    fn replacement_in_group(&self, group: usize, closed: WidgetId) -> Option<WidgetId> {
        let docs = &self.state.doc_groups[group].docs;
        let remaining: Vec<WidgetId> = docs.iter().copied().filter(|id| *id != closed).collect();
        if remaining.is_empty() {
            return None;
        }
        if let Some(id) = self
            .doc_mru
            .iter()
            .copied()
            .find(|id| remaining.contains(id))
        {
            return Some(id);
        }
        let old_index = docs.iter().position(|id| *id == closed)?;
        if old_index > 0 {
            remaining.get(old_index - 1).copied()
        } else {
            remaining.first().copied()
        }
    }

    fn reset_doc_weights(&mut self) {
        self.state.doc_groups[0].weight = 1;
        self.state.doc_groups[1].weight = 1;
    }

    /// Stable-partitions a document group so pinned tabs stay left in their original
    /// tab order and unpinned tabs follow.
    fn sort_group_pinned(&mut self, group: usize) {
        let mut pinned = Vec::new();
        let mut unpinned = Vec::new();
        for id in std::mem::take(&mut self.state.doc_groups[group].docs) {
            if self
                .entry(id)
                .is_some_and(|entry| entry.tab_pinned && !entry.closed)
            {
                pinned.push(id);
            } else {
                unpinned.push(id);
            }
        }
        pinned.extend(unpinned);
        self.state.doc_groups[group].docs = pinned;
    }

    fn pinned_count(&self, group: usize) -> usize {
        self.state.doc_groups[group]
            .docs
            .iter()
            .filter(|id| self.entry(**id).is_some_and(|entry| entry.tab_pinned))
            .count()
    }

    /// Updates a panel's title in the host's entries (its tool caption, tabs, auto-hide
    /// label and document captions all read it). Silent.
    pub(crate) fn set_panel_caption(&mut self, panel: WidgetId, title: String) {
        if let Some(entry) = self.entry_mut(panel) {
            entry.title = title;
        }
    }

    /// Updates a document's preview flag in the host's entries (italic tab title).
    /// A pinned document tab is persistent and never becomes a preview.
    pub(crate) fn set_panel_preview(&mut self, panel: WidgetId, preview: bool) {
        if let Some(entry) = self.entry_mut(panel) {
            entry.preview = preview && !entry.tab_pinned;
        }
    }

    /// Whether a panel is a preview document tab, if it exists.
    pub fn is_panel_preview(&self, panel: &str) -> Option<bool> {
        self.state
            .entries
            .iter()
            .find(|entry| entry.panel_id == panel)
            .map(|entry| entry.preview)
    }

    /// Pins or unpins a document tab (silent). Pinned tabs move to the left of their
    /// group's strip, keep their relative order, and stay persistent (pinning promotes
    /// a preview tab). Returns whether the pinned state changed.
    pub(crate) fn set_panel_tab_pinned(&mut self, panel: WidgetId, pinned: bool) -> bool {
        let Some(entry) = self.entry_mut(panel) else {
            return false;
        };
        if !entry.document || entry.closed {
            return false;
        }
        if entry.tab_pinned == pinned {
            return false;
        }
        entry.tab_pinned = pinned;
        if pinned {
            entry.preview = false;
        }
        if let Some(group) = self.state.doc_group_of(panel) {
            self.sort_group_pinned(group);
        }
        true
    }

    /// Every panel's widget id and pinned-tab flag, so the UI can sync the panel widgets
    /// after a layout restore.
    pub(crate) fn widget_tab_pinned_flags(&self) -> Vec<(WidgetId, bool)> {
        self.state
            .entries
            .iter()
            .map(|entry| (entry.id, entry.tab_pinned))
            .collect()
    }

    /// Whether a document tab is pinned, if the panel exists.
    pub fn is_panel_tab_pinned(&self, panel: &str) -> Option<bool> {
        self.state
            .entries
            .iter()
            .find(|entry| entry.panel_id == panel)
            .map(|entry| entry.tab_pinned)
    }

    /// The caption a document tab shows, including the host's modified marker.
    fn caption_for(&self, entry: &Entry) -> String {
        if entry.dirty && self.dirty_marker == DirtyMarker::Star {
            format!("{} *", entry.title)
        } else {
            entry.title.clone()
        }
    }

    /// The initial width/height of the four tool zones.
    pub fn sizes(mut self, sizes: DockSizes) -> Self {
        self.state.sizes = [sizes.left, sizes.right, sizes.top, sizes.bottom];
        self
    }

    pub(crate) fn insert(&mut self, id: WidgetId, spec: PanelSpec) {
        if self.state.entries.iter().any(|entry| entry.id == id) {
            return;
        }
        let PanelSpec {
            id: panel_id,
            title,
            hint,
            side,
            document,
            closable,
            pinnable,
            dirty,
            preview,
            tab_pinned,
            badge,
        } = spec;
        let document = document || side == DockSide::Center;
        self.doc_cycle = None;
        let tab_pinned = tab_pinned && document;
        let preview = preview && !tab_pinned;
        let doc_group = if document {
            if self.state.split_documents() {
                self.state.active_doc_group.min(1)
            } else {
                0
            }
        } else {
            0
        };
        let mut entry = Entry {
            id,
            panel_id,
            title,
            side: if document { DockSide::Center } else { side },
            return_side: if document { DockSide::Center } else { side },
            document,
            closed: false,
            closable,
            pinnable,
            dirty,
            preview,
            tab_pinned,
            auto_hidden: false,
            hidden: false,
            floating: None,
            return_group: doc_group,
            order: 0,
            hint,
            badge,
        };
        if document {
            let at = if tab_pinned {
                self.pinned_count(doc_group)
            } else {
                self.state.doc_groups[doc_group].docs.len()
            };
            self.state.doc_groups[doc_group].docs.insert(at, id);
            self.sort_group_pinned(doc_group);
            if self.state.doc_groups[doc_group].active.is_none() {
                self.state.doc_groups[doc_group].active = Some(id);
            }
            if self.state.active_doc.is_none() {
                self.state.active_doc = Some(id);
                self.state.active_doc_group = doc_group;
            }
        } else {
            let zone = side.zone().unwrap_or(0);
            entry.side = side;
            let group = self.zone_target_group(zone);
            self.push_member(zone, group, id);
            self.active_group.get_or_insert(GroupId { zone, group });
        }
        self.state.entries.push(entry);
        self.initial = None;
        self.apply_pending_insert(id);
    }

    fn take_pending_panel(&mut self, panel: WidgetId) -> Option<DockPanelLayout> {
        let panel_id = self.entry(panel)?.panel_id.clone();
        let index = self
            .pending_panels
            .iter()
            .position(|saved| saved.id == panel_id)?;
        Some(self.pending_panels.remove(index))
    }

    /// Restores a lazily created panel's saved layout entry right after it is registered.
    fn apply_pending_insert(&mut self, panel: WidgetId) {
        let Some(saved) = self.take_pending_panel(panel) else {
            return;
        };
        let document = saved.document || saved.side == DockSide::Center;
        self.remove_from_groups(panel);
        let mapped_group = saved.side.zone().and_then(|zone| {
            self.pending_group_map[zone]
                .iter()
                .find(|(saved_group, _)| *saved_group == saved.group)
                .map(|(_, local)| (zone, *local))
        });
        if document {
            let group_index = (saved.group as usize).min(1);
            for group in &mut self.state.doc_groups {
                group.docs.retain(|id| *id != panel);
                if group.active == Some(panel) {
                    group.active = None;
                }
            }
            let pinned = saved.pinned;
            let Some(entry) = self.entry_mut(panel) else {
                return;
            };
            entry.closed = saved.closed;
            entry.document = true;
            entry.side = DockSide::Center;
            entry.return_side = DockSide::Center;
            entry.return_group = group_index;
            entry.auto_hidden = false;
            entry.floating = None;
            entry.order = saved.order;
            entry.tab_pinned = pinned;
            if pinned {
                entry.preview = false;
            }
            if !saved.closed {
                let at = (saved.order as usize).min(self.state.doc_groups[group_index].docs.len());
                self.state.doc_groups[group_index].docs.insert(at, panel);
                self.sort_group_pinned(group_index);
                if saved.active || self.state.doc_groups[group_index].active.is_none() {
                    self.state.doc_groups[group_index].active = Some(panel);
                }
                if self.pending_doc_active == Some(group_index) && saved.active {
                    self.state.active_doc_group = group_index;
                    self.pending_doc_active = None;
                }
                if saved.active && self.state.active_doc.is_none() {
                    self.state.active_doc_group = group_index;
                }
                self.active_group = None;
            }
            self.ensure_active();
            return;
        }
        if saved.side == DockSide::Float || saved.floating.is_some() {
            let rect = saved
                .floating
                .map_or_else(|| Rect::new(24, 24, 220, 240), Rect::from);
            let return_side = saved.side.zone().map_or(DockSide::Left, zone_side);
            let Some(entry) = self.entry_mut(panel) else {
                return;
            };
            entry.closed = saved.closed;
            entry.document = false;
            entry.side = DockSide::Float;
            entry.return_side = return_side;
            entry.return_group = saved.group as usize;
            entry.auto_hidden = false;
            entry.floating = Some(rect);
            entry.order = saved.order;
            if !saved.closed {
                self.queue_action(DockAction::Float { panel, rect });
            }
            self.ensure_active();
            return;
        }
        if saved.auto_hidden && !saved.closed {
            let side = saved.side.zone().map_or(DockSide::Left, zone_side);
            let Some(entry) = self.entry_mut(panel) else {
                return;
            };
            entry.closed = false;
            entry.document = false;
            entry.side = side;
            entry.return_side = side;
            entry.auto_hidden = true;
            entry.floating = None;
            entry.order = saved.order;
            entry.return_group = mapped_group
                .map(|(_, local)| local)
                .unwrap_or(saved.group as usize);
            self.ensure_active();
            return;
        }
        let side = saved.side;
        let Some(zone) = side.zone() else {
            let Some(entry) = self.entry_mut(panel) else {
                return;
            };
            entry.closed = true;
            entry.return_side = saved.side;
            entry.return_group = saved.group as usize;
            entry.order = saved.order;
            return;
        };
        let local = match mapped_group {
            Some((_, local)) => local,
            None => {
                let weight = self
                    .pending_groups
                    .iter()
                    .find(|group| group.side == side && group.group == saved.group)
                    .map(|group| group.weight.max(1))
                    .unwrap_or(1);
                self.pending_groups
                    .retain(|group| !(group.side == side && group.group == saved.group));
                let groups = &mut self.state.zones[zone].groups;
                let local = groups.len();
                groups.push(Group {
                    weight,
                    ..Group::default()
                });
                self.pending_group_map[zone].push((saved.group, local));
                local
            }
        };
        let active = !saved.closed && saved.active;
        {
            let groups = &mut self.state.zones[zone].groups;
            while groups.len() <= local {
                groups.push(Group::default());
            }
            let members = &mut groups[local].members;
            let at = (saved.order as usize).min(members.len());
            if !saved.closed {
                members.insert(at, panel);
                if active || groups[local].active.is_none() {
                    groups[local].active = Some(panel);
                }
            }
        }
        let Some(entry) = self.entry_mut(panel) else {
            return;
        };
        entry.closed = saved.closed;
        entry.document = false;
        entry.side = side;
        entry.return_side = side;
        entry.return_group = local;
        entry.auto_hidden = false;
        entry.floating = None;
        entry.order = saved.order;
        if active {
            self.active_group = Some(GroupId { zone, group: local });
        }
        self.ensure_active();
    }

    /// The saved arrangement, including floating rectangles and auto-hide state.
    pub fn layout(&self) -> DockLayout {
        let mut panels = Vec::new();
        let mut groups = Vec::new();
        for (zone, state) in self.state.zones.iter().enumerate() {
            let side = zone_side(zone);
            for (group_index, group) in state.groups.iter().enumerate() {
                if group.members.is_empty() {
                    continue;
                }
                groups.push(DockGroupLayout {
                    side,
                    group: group_index as u32,
                    weight: group.weight.max(1),
                    active: self.active_group
                        == Some(GroupId {
                            zone,
                            group: group_index,
                        }),
                });
                for (order, id) in group.members.iter().enumerate() {
                    if let Some(entry) = self.entry(*id) {
                        panels.push(DockPanelLayout {
                            id: entry.panel_id.clone(),
                            side,
                            document: false,
                            closed: false,
                            active: group.active == Some(*id),
                            order: order as u32,
                            group: group_index as u32,
                            floating: None,
                            auto_hidden: false,
                            pinned: false,
                        });
                    }
                }
            }
        }
        for (group_index, group) in self.state.doc_groups.iter().enumerate() {
            for (order, id) in group.docs.iter().enumerate() {
                if let Some(entry) = self.entry(*id) {
                    panels.push(DockPanelLayout {
                        id: entry.panel_id.clone(),
                        side: DockSide::Center,
                        document: true,
                        closed: false,
                        active: group.active == Some(*id),
                        order: order as u32,
                        group: group_index as u32,
                        floating: None,
                        auto_hidden: false,
                        pinned: entry.tab_pinned,
                    });
                }
            }
        }
        let has_pending_secondary = self
            .pending_panels
            .iter()
            .any(|panel| panel.document && panel.group >= 1);
        if !self.state.doc_groups[1].docs.is_empty() || has_pending_secondary {
            for group in 0..2 {
                groups.push(DockGroupLayout {
                    side: DockSide::Center,
                    group: group as u32,
                    weight: self.state.doc_groups[group].weight.max(1),
                    active: self.state.active_doc_group == group,
                });
            }
        }
        for entry in &self.state.entries {
            let return_group = u32::try_from(entry.return_group).unwrap_or(u32::MAX);
            if entry.closed {
                panels.push(DockPanelLayout {
                    id: entry.panel_id.clone(),
                    side: entry.return_side,
                    document: entry.document,
                    closed: true,
                    active: false,
                    order: entry.order,
                    group: return_group,
                    floating: entry.floating.map(DockRect::from),
                    auto_hidden: entry.auto_hidden,
                    pinned: entry.document && entry.tab_pinned,
                });
            } else if entry.auto_hidden {
                panels.push(DockPanelLayout {
                    id: entry.panel_id.clone(),
                    side: entry.return_side,
                    document: false,
                    closed: false,
                    active: false,
                    order: entry.order,
                    group: return_group,
                    floating: None,
                    auto_hidden: true,
                    pinned: false,
                });
            } else if let Some(rect) = entry.floating {
                panels.push(DockPanelLayout {
                    id: entry.panel_id.clone(),
                    side: entry.return_side,
                    document: false,
                    closed: false,
                    active: false,
                    order: entry.order,
                    group: return_group,
                    floating: Some(DockRect::from(rect)),
                    auto_hidden: false,
                    pinned: false,
                });
            }
        }
        for saved in &self.pending_panels {
            if !panels.iter().any(|panel| panel.id == saved.id) {
                panels.push(saved.clone());
            }
        }
        for saved in &self.pending_groups {
            if saved.side.zone().is_some()
                && !groups
                    .iter()
                    .any(|group| group.side == saved.side && group.group == saved.group)
            {
                groups.push(saved.clone());
            }
        }
        DockLayout {
            panels,
            sizes: DockSizes {
                left: self.state.sizes[0],
                right: self.state.sizes[1],
                top: self.state.sizes[2],
                bottom: self.state.sizes[3],
            },
            groups,
        }
    }

    /// Applies a saved arrangement. Unknown ids are ignored; panels the layout doesn't name
    /// are closed. Silent, like every programmatic setter. Floating panes are created or
    /// re-docked on the next UI sync.
    pub fn apply_layout(&mut self, layout: &DockLayout) -> bool {
        let before = self.layout();
        let before_state = self.state.clone();
        let old_floating = self.floating_rects();
        for entry in &mut self.state.entries {
            entry.closed = true;
            entry.auto_hidden = false;
            entry.hidden = false;
            entry.floating = None;
            entry.order = u32::MAX;
        }
        for zone in &mut self.state.zones {
            zone.groups.clear();
        }
        for group in &mut self.state.doc_groups {
            group.docs.clear();
            group.active = None;
        }
        self.state.active_doc = None;
        self.state.active_doc_group = 0;
        self.pending_doc_active = None;
        let mut doc_active_group: Option<usize> = None;
        let mut ordered: Vec<&DockPanelLayout> =
            layout.panels.iter().filter(|panel| !panel.closed).collect();
        ordered.sort_by_key(|panel| (panel.document, panel.group, panel.order));
        let mut group_maps: [Vec<(u32, usize)>; 4] = std::array::from_fn(|_| Vec::new());
        let mut active_group = None;
        let mut pending_panels: Vec<DockPanelLayout> = Vec::new();
        for saved in ordered {
            let Some(index) = self
                .state
                .entries
                .iter()
                .position(|entry| entry.panel_id == saved.id)
            else {
                pending_panels.push(saved.clone());
                continue;
            };
            let document = saved.document || saved.side == DockSide::Center;
            if !document && (saved.side == DockSide::Float || saved.floating.is_some()) {
                // A floating tool window: it lives in its own form, not in a zone.
                let entry = &mut self.state.entries[index];
                entry.closed = false;
                entry.document = false;
                entry.side = DockSide::Float;
                entry.return_side = saved.side.zone().map_or(entry.return_side, zone_side);
                entry.return_group = saved.group as usize;
                entry.floating = Some(
                    saved
                        .floating
                        .map_or_else(|| Rect::new(24, 24, 220, 240), Rect::from),
                );
                entry.auto_hidden = false;
                entry.order = saved.order;
                continue;
            }
            let id = self.state.entries[index].id;
            {
                let entry = &mut self.state.entries[index];
                entry.closed = false;
                entry.side = saved.side;
                entry.return_side = saved.side;
                entry.return_group = saved.group as usize;
                entry.document = document;
                entry.order = saved.order;
                entry.auto_hidden = !document && saved.auto_hidden;
                entry.floating = None;
            }
            if document {
                let doc_group = (saved.group as usize).min(1);
                let pinned = saved.pinned;
                {
                    let entry = &mut self.state.entries[index];
                    entry.tab_pinned = pinned;
                    if pinned {
                        entry.preview = false;
                    }
                }
                let group = &mut self.state.doc_groups[doc_group];
                group.docs.push(id);
                if saved.active {
                    group.active = Some(id);
                }
            } else if saved.auto_hidden {
                // No zone membership while collapsed: the edge strip draws it.
            } else if let Some(zone) = saved.side.zone() {
                let local = group_maps[zone]
                    .iter()
                    .find(|(saved_group, _)| *saved_group == saved.group)
                    .map(|(_, local)| *local)
                    .unwrap_or_else(|| {
                        let groups = &mut self.state.zones[zone].groups;
                        groups.push(Group::default());
                        let local = groups.len() - 1;
                        group_maps[zone].push((saved.group, local));
                        local
                    });
                let group = &mut self.state.zones[zone].groups[local];
                group.members.push(id);
                if saved.active {
                    group.active = Some(id);
                }
            } else {
                self.state.entries[index].closed = true;
                continue;
            }
        }
        for group in 0..2 {
            self.sort_group_pinned(group);
        }
        for saved in &layout.groups {
            if saved.side == DockSide::Center {
                let group = saved.group as usize;
                if group < 2 {
                    self.state.doc_groups[group].weight = saved.weight.max(1);
                    if saved.active {
                        doc_active_group = Some(group);
                    }
                }
                continue;
            }
            let Some(zone) = saved.side.zone() else {
                continue;
            };
            if let Some((_, local)) = group_maps[zone]
                .iter()
                .find(|(saved_group, _)| *saved_group == saved.group)
                .map(|(saved_group, local)| (*saved_group, *local))
            {
                let group = &mut self.state.zones[zone].groups[local];
                group.weight = saved.weight.max(1);
                if saved.active {
                    active_group = Some(GroupId { zone, group: local });
                }
            }
        }
        if let Some(group) = doc_active_group {
            self.state.active_doc_group = group;
        } else if !self.state.doc_groups[0].docs.is_empty() {
            self.state.active_doc_group = 0;
        } else if !self.state.doc_groups[1].docs.is_empty() {
            self.state.active_doc_group = 1;
        }
        if self.state.doc_count() == 0
            && let Some(group) = doc_active_group
        {
            self.pending_doc_active = Some(group);
        }
        if self.state.doc_groups[self.state.active_doc_group.min(1)]
            .active
            .is_some()
        {
            self.state.active_doc =
                self.state.doc_groups[self.state.active_doc_group.min(1)].active;
        } else {
            self.state.active_doc = self
                .state
                .doc_groups
                .iter()
                .find_map(|group| group.active.or_else(|| group.docs.first().copied()));
        }
        // Closed panes keep their remembered side, group and order so showing them
        // again returns them where they were.
        for saved in layout.panels.iter().filter(|panel| panel.closed) {
            let Some(index) = self
                .state
                .entries
                .iter()
                .position(|entry| entry.panel_id == saved.id)
            else {
                pending_panels.push(saved.clone());
                continue;
            };
            let document = saved.document || saved.side == DockSide::Center;
            let entry = &mut self.state.entries[index];
            entry.closed = true;
            entry.document = document;
            entry.auto_hidden = !document && saved.auto_hidden;
            entry.floating =
                if !document && (saved.side == DockSide::Float || saved.floating.is_some()) {
                    saved.floating.map(Rect::from)
                } else {
                    None
                };
            if let Some(zone) = saved.side.zone() {
                let side = zone_side(zone);
                entry.side = side;
                entry.return_side = side;
            } else if saved.side == DockSide::Float && !document {
                entry.side = DockSide::Float;
            }
            entry.return_group = saved.group as usize;
            entry.order = saved.order;
            if document {
                entry.tab_pinned = saved.pinned;
                if saved.pinned {
                    entry.preview = false;
                }
            }
        }
        // Auto-hidden panes remember the group they came from through the saved group
        // number; translate that to the local group index when the group exists.
        for saved in layout
            .panels
            .iter()
            .filter(|panel| !panel.closed && panel.auto_hidden)
        {
            let Some(zone) = saved.side.zone() else {
                continue;
            };
            let Some(local) = group_maps[zone]
                .iter()
                .find(|(saved_group, _)| *saved_group == saved.group)
                .map(|(_, local)| *local)
            else {
                continue;
            };
            if let Some(index) = self
                .state
                .entries
                .iter()
                .position(|entry| entry.panel_id == saved.id)
            {
                self.state.entries[index].return_group = local;
            }
        }
        self.pending_panels = pending_panels;
        self.pending_groups = layout
            .groups
            .iter()
            .filter(|saved| {
                let Some(zone) = saved.side.zone() else {
                    return false;
                };
                !group_maps[zone]
                    .iter()
                    .any(|(saved_group, _)| *saved_group == saved.group)
            })
            .cloned()
            .collect();
        self.pending_group_map = group_maps;
        self.state.sizes = [
            layout.sizes.left,
            layout.sizes.right,
            layout.sizes.top,
            layout.sizes.bottom,
        ];
        self.ensure_active();
        // With no active group, a document (or a layout saved from an old version without
        // group records) is active. Only fall back to a zone group when the layout predates
        // `layout.groups`; otherwise compress an active document round-trips as no active
        // tool group.
        self.active_group = active_group
            .filter(|active| {
                active.zone < 4
                    && self
                        .state
                        .zones
                        .get(active.zone)
                        .and_then(|zone| zone.groups.get(active.group))
                        .is_some_and(Group::visible)
            })
            .or_else(|| {
                layout.groups.is_empty().then(|| {
                    self.state
                        .zones
                        .iter()
                        .enumerate()
                        .find_map(|(zone, state)| {
                            state
                                .groups
                                .iter()
                                .position(Group::visible)
                                .map(|group| GroupId { zone, group })
                        })
                })?
            })
            .or_else(|| {
                (layout.groups.is_empty() && self.state.doc_count() > 0)
                    .then_some(GroupId { zone: 4, group: 0 })
            });
        self.clear_flyout();
        self.queue_floating_actions(&old_floating);
        self.initial.get_or_insert(before_state);
        self.layout() != before
    }

    /// Restores the arrangement at the first layout (View → Reset Layout). Silent.
    pub fn reset_layout(&mut self) -> bool {
        let Some(initial) = self.initial.clone() else {
            return false;
        };
        let old_floating = self.floating_rects();
        let changed = self.layout() != initial_layout(&initial, self.initial_active);
        self.state = initial;
        self.pending_panels.clear();
        self.pending_groups.clear();
        self.pending_doc_active = None;
        for map in &mut self.pending_group_map {
            map.clear();
        }
        self.active_group = self
            .initial_active
            .filter(|active| {
                active.zone < 4
                    && self
                        .state
                        .zones
                        .get(active.zone)
                        .and_then(|zone| zone.groups.get(active.group))
                        .is_some_and(Group::visible)
            })
            .or_else(|| {
                self.state
                    .zones
                    .iter()
                    .enumerate()
                    .find_map(|(zone, state)| {
                        state
                            .groups
                            .iter()
                            .position(Group::visible)
                            .map(|group| GroupId { zone, group })
                    })
            })
            .or_else(|| (self.state.doc_count() > 0).then_some(GroupId { zone: 4, group: 0 }));
        self.clear_flyout();
        self.queue_floating_actions(&old_floating);
        changed
    }

    /// Moves `panel` to `target`'s group or to `side`. Silent. A `DockSide::Float` request
    /// floats it at its current place.
    pub(crate) fn dock_panel(&mut self, panel: WidgetId, target: Option<WidgetId>, side: DockSide) {
        let Some(entry) = self.entry(panel) else {
            return;
        };
        let target_entry = target.and_then(|target| self.entry(target)).cloned();
        if side == DockSide::Float && !entry.document {
            let rect = self
                .panel_rect(panel, self.base.size(), &self.metrics)
                .map_or(Rect::new(24, 24, 220, 240), |rect| {
                    self.window_rect_for(rect)
                });
            self.float_panel(panel, rect);
            return;
        }
        match side {
            DockSide::Tabbed => match target_entry {
                Some(target) if target.document => {
                    let group = self.state.doc_group_of(target.id).unwrap_or(0);
                    self.place_document_in_group(panel, group);
                }
                Some(target) => {
                    let zone = target.return_side.zone().unwrap_or(0);
                    let group = self.group_of(zone, target.id).unwrap_or(0);
                    self.place_in_group(panel, zone, group);
                }
                None => self.place(panel, entry.return_side, entry.document),
            },
            DockSide::Center => self.place(panel, DockSide::Center, true),
            DockSide::Float => {}
            side => self.place(panel, side, false),
        }
    }

    /// Moves a pane into a new, empty group appended to `side`'s zone. Silent.
    pub(crate) fn new_group(&mut self, panel: WidgetId, side: DockSide) {
        let Some(zone) = side.zone() else {
            return;
        };
        self.remove_from_groups(panel);
        let Some(entry) = self.entry_mut(panel) else {
            return;
        };
        entry.closed = false;
        entry.document = false;
        entry.auto_hidden = false;
        entry.floating = None;
        entry.side = side;
        entry.return_side = side;
        let group = self.state.zones[zone].groups.len();
        self.push_member(zone, group, panel);
        self.active_group = Some(GroupId { zone, group });
        self.ensure_active();
    }

    /// Removes a destroyed panel from the host state: entries, groups, documents, the
    /// saved initial arrangement, flyout/drag references and queued window actions. Silent.
    pub(crate) fn remove_panel(&mut self, panel: WidgetId) -> bool {
        let is_doc = self.entry(panel).is_some_and(|entry| entry.document);
        let doc_group = self.state.doc_group_of(panel);
        let was_global_active = self.state.active_doc == Some(panel);
        let was_group_active =
            doc_group.is_some_and(|group| self.state.doc_groups[group].active == Some(panel));
        let replacement = doc_group.and_then(|group| {
            if was_group_active {
                self.replacement_in_group(group, panel)
            } else {
                None
            }
        });
        if let Some(group) = doc_group
            && was_group_active
        {
            self.state.doc_groups[group].active = replacement;
        }
        if was_global_active {
            self.state.active_doc = replacement;
        }
        let removed = self.state.remove_panel(panel);
        if let Some(group) = doc_group {
            if group == 1 && self.state.doc_groups[1].docs.is_empty() {
                self.reset_doc_weights();
            }
            self.doc_cycle = None;
        }
        if is_doc && was_group_active && replacement.is_none() {
            self.state.doc_groups[doc_group.unwrap_or(0)].active = self.state.doc_groups
                [doc_group.unwrap_or(0)]
            .docs
            .first()
            .copied();
        }
        if let Some(initial) = &mut self.initial {
            initial.remove_panel(panel);
        }
        if self.flyout == Some(panel) {
            self.clear_flyout();
        }
        if self.drag.panel == Some(panel) {
            self.drag = Drag::default();
        }
        self.doc_mru.retain(|id| *id != panel);
        self.doc_menu_commands.retain(|id| *id != panel);
        if self
            .doc_cycle
            .as_ref()
            .is_some_and(|cycle| cycle.order.contains(&panel) || cycle.cursor >= cycle.order.len())
        {
            self.doc_cycle = None;
        }
        self.tabs.retain(|tab| tab.panel != panel);
        self.auto_tabs.retain(|tab| tab.panel != panel);
        self.actions.retain(|action| match action {
            DockAction::Float {
                panel: action_panel,
                ..
            }
            | DockAction::Redock {
                panel: action_panel,
            }
            | DockAction::Raise {
                panel: action_panel,
            } => *action_panel != panel,
        });
        if self.active_group.is_some() && !self.active_group_valid() {
            self.repair_active_group();
        }
        if removed {
            self.ensure_active();
        }
        removed
    }

    pub(crate) fn close_panel(&mut self, panel: WidgetId) -> bool {
        if let Some(entry) = self.entry_mut(panel) {
            if entry.closed {
                return false;
            }
            entry.closed = true;
            self.remove_from_groups(panel);
            if self.flyout == Some(panel) {
                self.clear_flyout();
            }
            self.ensure_active();
            true
        } else {
            false
        }
    }

    pub(crate) fn show_panel(&mut self, panel: WidgetId) -> bool {
        let Some(entry) = self.entry_mut(panel) else {
            return false;
        };
        if !entry.closed {
            return false;
        }
        entry.closed = false;
        if let Some(rect) = entry.floating {
            self.queue_action(DockAction::Float { panel, rect });
            return true;
        }
        let (side, document, return_group) =
            (entry.return_side, entry.document, entry.return_group);
        if document {
            let group = return_group.min(1);
            if !self.place_document_in_group(panel, group) {
                self.ensure_active();
            }
        } else if let Some(zone) = side.zone() {
            self.place_in_group(panel, zone, return_group);
        }
        true
    }

    /// Temporarily hides a panel without changing its docked, auto-hidden or
    /// floating state. Unlike closing it, showing it again restores its group,
    /// tab order and active state unchanged.
    pub(crate) fn hide_panel(&mut self, panel: WidgetId) -> bool {
        let Some(entry) = self.entry_mut(panel) else {
            return false;
        };
        if entry.hidden || entry.closed {
            return false;
        }
        entry.hidden = true;
        if self.flyout == Some(panel) {
            self.clear_flyout();
        }
        // If the hidden pane was the active member of a group that still has a
        // visible member, show that member; when the whole group is hidden keep
        // the active id so showing it again restores the exact tab.
        if let Some(group) = self.group_of_panel(panel) {
            let active = self.state.zones[group.zone].groups[group.group].active;
            if active == Some(panel) {
                let replacement = self.state.zones[group.zone].groups[group.group]
                    .members
                    .iter()
                    .copied()
                    .find(|id| {
                        *id != panel
                            && self.entry(*id).is_some_and(|entry| {
                                !entry.closed
                                    && !entry.auto_hidden
                                    && !entry.hidden
                                    && entry.floating.is_none()
                            })
                    });
                if let Some(replacement) = replacement {
                    self.state.zones[group.zone].groups[group.group].active = Some(replacement);
                }
            }
        }
        self.actions.retain(|action| match action {
            DockAction::Float {
                panel: action_panel,
                ..
            }
            | DockAction::Redock {
                panel: action_panel,
            }
            | DockAction::Raise {
                panel: action_panel,
            } => *action_panel != panel,
        });
        self.ensure_active();
        true
    }

    /// Shows a panel hidden with [`hide_panel`](Self::hide_panel), restoring
    /// its docked/auto-hidden/floating state.
    pub(crate) fn unhide_panel(&mut self, panel: WidgetId) -> bool {
        let Some(entry) = self.entry_mut(panel) else {
            return false;
        };
        if !entry.hidden {
            return false;
        }
        entry.hidden = false;
        let floating = entry.floating;
        if let Some(rect) = floating
            && !entry.closed
        {
            self.queue_action(DockAction::Float { panel, rect });
        }
        self.ensure_active();
        true
    }

    pub(crate) fn activate_panel(&mut self, panel: WidgetId) -> bool {
        self.doc_cycle = None;
        let Some(entry) = self.entry(panel) else {
            return false;
        };
        if entry.closed {
            return false;
        }
        if entry.auto_hidden && !entry.document {
            let Some((side, group)) = self
                .entry(panel)
                .map(|entry| (entry.return_side, entry.return_group))
            else {
                return false;
            };
            if let Some(zone) = side.zone() {
                self.place_in_group(panel, zone, group);
            } else {
                self.place(panel, side, false);
            }
            if self.flyout == Some(panel) {
                self.clear_flyout();
            }
        }
        let Some(entry) = self.entry(panel) else {
            return false;
        };
        if entry.document {
            let doc_group = self.state.doc_group_of(panel).unwrap_or(0);
            let changed = self.state.active_doc != Some(panel)
                || self.state.active_doc_group != doc_group
                || self.state.doc_groups[doc_group].active != Some(panel);
            self.state.doc_groups[doc_group].active = Some(panel);
            self.state.active_doc = Some(panel);
            self.state.active_doc_group = doc_group;
            self.note_recent(panel);
            self.active_group = None;
            changed
        } else if let Some(group) = self.group_of_panel(panel) {
            let changed = self.state.zones[group.zone].groups[group.group].active != Some(panel);
            self.state.zones[group.zone].groups[group.group].active = Some(panel);
            self.active_group = Some(group);
            changed
        } else {
            false
        }
    }

    /// The display title the host draws for a panel (without the dirty marker).
    pub fn panel_caption(&self, panel: &str) -> Option<&str> {
        self.state
            .entries
            .iter()
            .find(|entry| entry.panel_id == panel)
            .map(|entry| entry.title.as_str())
    }

    /// The side a panel is docked to (`DockSide::Float` while it floats).
    pub fn panel_side(&self, panel: &str) -> Option<DockSide> {
        self.state
            .entries
            .iter()
            .find(|entry| entry.panel_id == panel)
            .map(|entry| entry.side)
    }

    /// How a panel is currently shown.
    pub fn panel_state(&self, panel: &str) -> Option<DockPanelState> {
        self.state
            .entries
            .iter()
            .find(|entry| entry.panel_id == panel)
            .map(Entry::state)
    }

    /// Whether a pane is pinned to its zone (not auto-hidden).
    pub fn is_panel_pinned(&self, panel: &str) -> Option<bool> {
        self.state
            .entries
            .iter()
            .find(|entry| entry.panel_id == panel)
            .map(|entry| !entry.auto_hidden)
    }

    /// The rectangle of a floating panel's window, in host coordinates.
    pub fn floating_rect(&self, panel: &str) -> Option<Rect> {
        self.state
            .entries
            .iter()
            .find(|entry| entry.panel_id == panel)
            .and_then(|entry| entry.floating)
    }

    /// The tab of an auto-hidden panel on its edge strip, in host coordinates.
    pub fn auto_hide_rect(&self, panel: &str) -> Option<Rect> {
        let entry = self
            .state
            .entries
            .iter()
            .find(|entry| entry.panel_id == panel)?;
        self.auto_tabs
            .iter()
            .find(|tab| tab.panel == entry.id)
            .map(|tab| tab.rect)
    }

    /// Whether `panel`'s flyout is open.
    pub fn is_flyout_open(&self, panel: &str) -> bool {
        let Some(entry) = self
            .state
            .entries
            .iter()
            .find(|entry| entry.panel_id == panel)
        else {
            return false;
        };
        self.flyout == Some(entry.id)
    }

    /// The open flyout's rectangle, in host coordinates.
    pub fn flyout_rect(&self) -> Option<Rect> {
        self.flyout.map(|_| self.flyout_rect)
    }

    /// Whether this host owns the panel's stable id (for routing a floating pane's events).
    pub(crate) fn owns_panel(&self, panel: WidgetId) -> bool {
        self.state.entries.iter().any(|entry| entry.id == panel)
    }

    /// The actions the UI has to carry out (moving panes between windows).
    pub(crate) fn take_actions(&mut self) -> Vec<DockAction> {
        std::mem::take(&mut self.actions)
    }

    /// Updates a floating window's remembered rectangle after the user moved or resized it.
    pub(crate) fn set_floating_rect(&mut self, panel: WidgetId, rect: Rect) {
        if let Some(entry) = self.entry_mut(panel)
            && entry.floating.is_some()
        {
            entry.floating = Some(rect);
        }
    }

    /// Floats a pane at `rect` (host coordinates) without sending a message. `rect` is the
    /// floating window's outer rectangle.
    pub(crate) fn float_panel(&mut self, panel: WidgetId, rect: Rect) {
        let Some(entry) = self.entry(panel) else {
            return;
        };
        if entry.document || entry.closed {
            return;
        }
        let rect = Rect::new(rect.x, rect.y, rect.width.max(120), rect.height.max(60));
        let return_side = entry.return_side;
        if entry.floating.is_none() {
            self.remove_from_groups(panel);
        }
        if let Some(entry) = self.entry_mut(panel) {
            entry.return_side = return_side;
            entry.side = DockSide::Float;
            entry.document = false;
            entry.auto_hidden = false;
            entry.floating = Some(rect);
            entry.closed = false;
        }
        self.clear_flyout();
        self.queue_action(DockAction::Float { panel, rect });
    }

    /// Docks a floating pane where it was before, without sending a message.
    pub(crate) fn redock_panel(&mut self, panel: WidgetId) {
        let Some(entry) = self.entry(panel) else {
            return;
        };
        if entry.floating.is_none() {
            return;
        }
        let side = entry.return_side;
        let return_group = entry.return_group;
        if let Some(zone) = side.zone() {
            self.place_in_group(panel, zone, return_group);
        } else {
            self.place(panel, side, false);
        }
        self.queue_action(DockAction::Redock { panel });
    }

    /// Whether the panel is temporarily hidden with `hide_panel`.
    pub fn is_panel_hidden(&self, panel: &str) -> Option<bool> {
        self.state
            .entries
            .iter()
            .find(|entry| entry.panel_id == panel)
            .map(|entry| entry.hidden)
    }

    /// Whether the panel is closed (removed from its group until shown again).
    pub fn is_panel_closed(&self, panel: &str) -> Option<bool> {
        self.state
            .entries
            .iter()
            .find(|entry| entry.panel_id == panel)
            .map(|entry| entry.closed)
    }

    /// Whether the panel `panel` is its group's active pane. For documents this is the
    /// active tab of its own document group (both groups show an active tab when split);
    /// [`active_document_id`](Self::active_document_id) is the focused group's active tab.
    pub fn is_panel_active(&self, panel: &str) -> Option<bool> {
        let entry = self
            .state
            .entries
            .iter()
            .find(|entry| entry.panel_id == panel)?;
        if entry.document {
            Some(
                self.state
                    .doc_group_of(entry.id)
                    .is_some_and(|group| self.state.doc_groups[group].active == Some(entry.id)),
            )
        } else {
            self.group_of_panel(entry.id).map(|group| {
                self.state.zones[group.zone].groups[group.group].active == Some(entry.id)
            })
        }
    }

    /// The active tool panel's stable id.
    pub fn active_panel_id(&self) -> Option<&str> {
        if let Some(group) = self.active_group
            && group.zone < 4
            && let Some(group) = self.state.zones[group.zone].groups.get(group.group)
            && let Some(id) = group.active
            && let Some(entry) = self.entry(id)
        {
            return Some(&entry.panel_id);
        }
        for zone in &self.state.zones {
            for group in &zone.groups {
                if let Some(id) = group.active
                    && let Some(entry) = self.entry(id)
                {
                    return Some(&entry.panel_id);
                }
            }
        }
        None
    }

    /// The active document's stable id (the focused group's active tab).
    pub fn active_document_id(&self) -> Option<&str> {
        let id = self.state.active_doc?;
        self.entry(id).map(|entry| entry.panel_id.as_str())
    }

    /// The active document's stable id in `group` (0 = left, 1 = right), if any.
    pub fn active_document_id_in_group(&self, group: usize) -> Option<&str> {
        let id = self.state.doc_groups.get(group)?.active.filter(|id| {
            self.entry(*id)
                .is_some_and(|entry| entry.document && !entry.closed)
        })?;
        self.entry(id).map(|entry| entry.panel_id.as_str())
    }

    /// Which document group owns the focused document: 0 (left) or 1 (right).
    pub fn active_document_group(&self) -> usize {
        self.state.active_doc_group.min(1)
    }

    /// Which document group a document panel is in, if it is a document.
    pub fn document_group_of(&self, panel: &str) -> Option<usize> {
        let entry = self
            .state
            .entries
            .iter()
            .find(|entry| entry.panel_id == panel)?;
        if !entry.document {
            return None;
        }
        self.state.doc_group_of(entry.id)
    }

    /// Whether the document area is split into two side-by-side groups.
    pub fn is_document_area_split(&self) -> bool {
        self.state.split_documents()
    }

    /// Number of visible document groups: 1 normally, 2 while split.
    pub fn document_group_count(&self) -> usize {
        if self.state.split_documents() { 2 } else { 1 }
    }

    /// The open documents' stable ids in left-to-right tab order across both groups.
    pub fn document_order(&self) -> Vec<&str> {
        self.state
            .all_docs()
            .filter_map(|id| self.entry(id))
            .filter(|entry| !entry.closed)
            .map(|entry| entry.panel_id.as_str())
            .collect()
    }

    /// The open documents' stable ids in `group` (0 = left, 1 = right), in tab order.
    pub fn document_group_order(&self, group: usize) -> Vec<&str> {
        self.state
            .doc_groups
            .get(group)
            .into_iter()
            .flat_map(|group| group.docs.iter().copied())
            .filter_map(|id| self.entry(id))
            .filter(|entry| !entry.closed)
            .map(|entry| entry.panel_id.as_str())
            .collect()
    }

    /// The document splitter rectangle, when the document area is split.
    pub fn document_splitter_rect(&self) -> Option<Rect> {
        if !self.state.split_documents() {
            return None;
        }
        let geometry = self.geometry(self.base.size(), &self.metrics);
        (!geometry.doc_splitter.is_empty()).then_some(geometry.doc_splitter)
    }

    /// The whole rectangle of a document group (0 = left, 1 = right), in host coordinates.
    pub fn document_group_rect(&self, group: usize) -> Option<Rect> {
        if group >= self.document_group_count() {
            return None;
        }
        let geometry = self.geometry(self.base.size(), &self.metrics);
        let rect = geometry.doc_groups.get(group)?.rect;
        (!rect.is_empty()).then_some(rect)
    }

    /// Advances the Ctrl+Tab document cycle (or starts one at the active
    /// document) and returns the newly activated document's stable id.
    pub fn cycle_document_id(&mut self, forward: bool) -> Option<String> {
        let id = self.advance_document_cycle(forward)?;
        self.entry(id).map(|entry| entry.panel_id.clone())
    }

    fn advance_document_cycle(&mut self, forward: bool) -> Option<WidgetId> {
        if self.state.doc_count() == 0 {
            return None;
        }
        if self.doc_cycle.is_none() {
            self.sync_mru();
            let order = self.document_cycle_order();
            self.doc_cycle = Some(DocCycle { order, cursor: 0 });
        }
        let (id, cursor) = {
            let cycle = self.doc_cycle.as_mut()?;
            let len = cycle.order.len();
            if len == 0 {
                return None;
            }
            let mut cursor = cycle.cursor;
            // Skip documents the user closed since the sequence began.
            for _ in 0..len {
                let candidate = if forward {
                    (cursor + 1) % len
                } else {
                    (cursor + len - 1) % len
                };
                cursor = candidate;
                if self
                    .state
                    .entries
                    .iter()
                    .any(|entry| entry.id == cycle.order[cursor] && !entry.closed)
                {
                    break;
                }
            }
            (cycle.order[cursor], cursor)
        };
        if let Some(cycle) = self.doc_cycle.as_mut() {
            cycle.cursor = cursor;
        }
        let doc_group = self.state.doc_group_of(id).unwrap_or(0);
        self.state.doc_groups[doc_group].active = Some(id);
        self.state.active_doc = Some(id);
        self.state.active_doc_group = doc_group;
        self.note_recent(id);
        self.active_group = None;
        Some(id)
    }

    /// The open documents' stable ids in most-recently-used order, active first.
    pub fn document_mru_order(&self) -> Vec<&str> {
        self.document_cycle_order()
            .into_iter()
            .filter_map(|id| self.entry(id).map(|entry| entry.panel_id.as_str()))
            .collect()
    }

    /// Whether the user is dragging a panel.
    pub fn is_dragging(&self) -> bool {
        self.drag.panel.is_some()
    }

    /// The highlighted drop rectangle while a panel is dragged, in host coordinates.
    pub fn drop_rect(&self) -> Option<Rect> {
        self.drag.target_rect
    }

    /// The rectangle of a panel's tool tab, document tab or auto-hide tab, in host
    /// coordinates.
    pub fn tab_rect(&self, panel: &str) -> Option<Rect> {
        let entry = self
            .state
            .entries
            .iter()
            .find(|entry| entry.panel_id == panel)?;
        self.tabs
            .iter()
            .find(|tab| tab.panel == entry.id)
            .map(|tab| tab.rect)
            .or_else(|| {
                self.auto_tabs
                    .iter()
                    .find(|tab| tab.panel == entry.id)
                    .map(|tab| tab.rect)
            })
    }

    /// A document tab's own close glyph, when the host shows per-tab close buttons.
    pub fn tab_close_rect(&self, panel: &str) -> Option<Rect> {
        let entry = self
            .state
            .entries
            .iter()
            .find(|entry| entry.panel_id == panel)?;
        self.tabs
            .iter()
            .find(|tab| tab.panel == entry.id)
            .and_then(|tab| tab.close)
    }

    /// A pinned document tab's pin glyph, at the right end where the close glyph sits on
    /// an unpinned tab.
    pub fn tab_pin_rect(&self, panel: &str) -> Option<Rect> {
        let entry = self
            .state
            .entries
            .iter()
            .find(|entry| entry.panel_id == panel)?;
        self.tabs
            .iter()
            .find(|tab| tab.panel == entry.id)
            .and_then(|tab| tab.pin)
    }

    /// The close button of a tool panel's caption, in host coordinates.
    pub fn close_rect(&self, panel: &str) -> Option<Rect> {
        let entry = self
            .state
            .entries
            .iter()
            .find(|entry| entry.panel_id == panel)?;
        if entry.document || !entry.closable {
            return None;
        }
        let rect = self.panel_rect(entry.id, self.base.size(), &self.metrics)?;
        Some(caption_close_rect(rect, &self.metrics))
    }

    /// The close button at the right end of the focused document group's strip, in host
    /// coordinates.
    pub fn document_close_rect(&self) -> Option<Rect> {
        self.doc_close[self.state.active_doc_group.min(1)]
    }

    /// The focused document strip's close button for `group`.
    pub fn document_close_rect_in_group(&self, group: usize) -> Option<Rect> {
        self.doc_close.get(group).copied().flatten()
    }

    /// The focused document strip's left and right scroll arrows, in host coordinates.
    pub fn document_arrow_rects(&self) -> [Rect; 2] {
        self.doc_arrows[self.state.active_doc_group.min(1)]
    }

    /// A document strip's left and right scroll arrows.
    pub fn document_arrow_rects_in_group(&self, group: usize) -> [Rect; 2] {
        self.doc_arrows
            .get(group)
            .copied()
            .unwrap_or([Rect::default(); 2])
    }

    /// The focused document strip's "Active Files" drop-down button, in host coordinates.
    pub fn active_files_rect(&self) -> Option<Rect> {
        self.doc_menu[self.state.active_doc_group.min(1)]
    }

    /// A document strip's "Active Files" drop-down button.
    pub fn active_files_rect_in_group(&self, group: usize) -> Option<Rect> {
        self.doc_menu.get(group).copied().flatten()
    }

    /// The caption a document tab shows (with the host's modified marker), by stable id.
    pub fn document_caption(&self, panel: &str) -> Option<String> {
        let entry = self
            .state
            .entries
            .iter()
            .find(|entry| entry.panel_id == panel)?;
        Some(self.caption_for(entry))
    }

    /// Whether a panel is marked modified.
    pub fn is_panel_dirty(&self, panel: &str) -> Option<bool> {
        self.state
            .entries
            .iter()
            .find(|entry| entry.panel_id == panel)
            .map(|entry| entry.dirty)
    }

    /// Changes a panel's tab/caption tooltip (silent).
    pub(crate) fn set_panel_hint(&mut self, panel: WidgetId, hint: String) {
        if let Some(entry) = self.entry_mut(panel) {
            entry.hint = hint;
        }
    }

    /// The tooltip of a panel's tab/caption, if one was set.
    pub fn panel_hint(&self, panel: &str) -> Option<&str> {
        self.state
            .entries
            .iter()
            .find(|entry| entry.panel_id == panel)
            .map(|entry| entry.hint.as_str())
            .filter(|hint| !hint.is_empty())
    }

    /// Changes a panel's tab/caption count badge (silent).
    pub(crate) fn set_panel_badge(&mut self, panel: WidgetId, badge: Option<DockBadge>) {
        if let Some(entry) = self.entry_mut(panel) {
            entry.badge = badge;
        }
    }

    /// The count badge of a panel's tab/caption, if one is set.
    pub fn panel_badge(&self, panel: &str) -> Option<&DockBadge> {
        self.state
            .entries
            .iter()
            .find(|entry| entry.panel_id == panel)
            .and_then(|entry| entry.badge.as_ref())
    }

    /// Marks a document modified (silent). [`Ui::set_dirty`](crate::Ui::set_dirty)
    /// also updates the panel widget.
    pub(crate) fn set_panel_dirty(&mut self, panel: WidgetId, dirty: bool) {
        if let Some(entry) = self.entry_mut(panel) {
            entry.dirty = dirty;
        }
    }

    /// The pin button of a tool panel's caption, in host coordinates.
    pub fn pin_rect(&self, panel: &str) -> Option<Rect> {
        let entry = self
            .state
            .entries
            .iter()
            .find(|entry| entry.panel_id == panel)?;
        if entry.document || !entry.pinnable {
            return None;
        }
        let rect = self.panel_rect(entry.id, self.base.size(), &self.metrics)?;
        Some(caption_pin_rect(rect, &self.metrics))
    }

    fn entry(&self, id: WidgetId) -> Option<&Entry> {
        self.state.entries.iter().find(|entry| entry.id == id)
    }

    fn entry_mut(&mut self, id: WidgetId) -> Option<&mut Entry> {
        self.state.entries.iter_mut().find(|entry| entry.id == id)
    }

    fn group_of(&self, zone: usize, panel: WidgetId) -> Option<usize> {
        self.state.zones[zone]
            .groups
            .iter()
            .position(|group| group.members.contains(&panel))
    }

    /// Whether `active_group` still refers to a visible zone group or the document group.
    fn active_group_valid(&self) -> bool {
        match self.active_group {
            Some(GroupId { zone: 4, .. }) => self.state.doc_count() > 0,
            Some(active) => self
                .state
                .zones
                .get(active.zone)
                .and_then(|zone| zone.groups.get(active.group))
                .is_some_and(Group::visible),
            None => true,
        }
    }

    /// Clears `active_group` if its zone/group no longer exists, falling back to the
    /// first visible zone group or the document group.
    fn repair_active_group(&mut self) {
        if self.active_group_valid() {
            return;
        }
        self.active_group = self
            .state
            .zones
            .iter()
            .enumerate()
            .find_map(|(zone, state)| {
                state
                    .groups
                    .iter()
                    .position(Group::visible)
                    .map(|group| GroupId { zone, group })
            })
            .or_else(|| (self.state.doc_count() > 0).then_some(GroupId { zone: 4, group: 0 }));
    }

    fn group_of_panel(&self, panel: WidgetId) -> Option<GroupId> {
        let zone = self.entry(panel)?.side.zone()?;
        let group = self.group_of(zone, panel)?;
        Some(GroupId { zone, group })
    }

    /// The group a newly docked pane joins on `side`: the active group there, else the last.
    fn zone_target_group(&self, zone: usize) -> usize {
        let groups = &self.state.zones[zone].groups;
        self.active_group
            .filter(|group| group.zone == zone && group.group < groups.len())
            .map_or_else(|| groups.len().saturating_sub(1), |group| group.group)
    }

    fn group_visible_count(&self, zone: usize, group: usize) -> usize {
        self.state.zones[zone]
            .groups
            .get(group)
            .map(|group| {
                group
                    .members
                    .iter()
                    .filter(|id| {
                        self.entry(**id).is_some_and(|entry| {
                            !entry.closed
                                && !entry.auto_hidden
                                && !entry.hidden
                                && entry.floating.is_none()
                        })
                    })
                    .count()
            })
            .unwrap_or(0)
    }

    fn zone_visible_count(&self, zone: usize) -> usize {
        (0..self.state.zones[zone].groups.len())
            .map(|group| self.group_visible_count(zone, group))
            .sum()
    }

    fn push_member(&mut self, zone: usize, group: usize, panel: WidgetId) {
        let groups = &mut self.state.zones[zone].groups;
        while groups.len() <= group {
            groups.push(Group::default());
        }
        groups[group].members.push(panel);
        if groups[group].active.is_none() {
            groups[group].active = Some(panel);
        }
    }

    fn queue_action(&mut self, action: DockAction) {
        if !self.actions.contains(&action) {
            self.actions.push(action);
        }
    }

    fn floating_rects(&self) -> HashMap<WidgetId, Rect> {
        self.state
            .entries
            .iter()
            .filter_map(|entry| entry.floating.map(|rect| (entry.id, rect)))
            .collect()
    }

    /// After a layout change: queue the window actions needed to match the new state.
    fn queue_floating_actions(&mut self, old: &HashMap<WidgetId, Rect>) {
        let entries: Vec<(WidgetId, Option<Rect>)> = self
            .state
            .entries
            .iter()
            .map(|entry| (entry.id, entry.floating))
            .collect();
        for (panel, floating) in entries {
            match (old.get(&panel).copied(), floating) {
                (Some(old), Some(rect)) if old != rect => {
                    self.queue_action(DockAction::Float { panel, rect });
                }
                (None, Some(rect)) => self.queue_action(DockAction::Float { panel, rect }),
                (Some(_), None) => self.queue_action(DockAction::Redock { panel }),
                _ => {}
            }
        }
    }

    /// The outer rectangle a floating window needs to hold a panel body of `body`'s size,
    /// with the tool-window frame around it.
    fn window_rect_for(&self, body: Rect) -> Rect {
        let border = 3;
        let caption = tool_caption_height(&self.metrics);
        Rect::new(
            body.x - border - 1,
            body.y - caption - border,
            body.width + 2 * (border + 1),
            body.height + caption + 2 * border,
        )
    }

    /// Collapses a docked tool panel to its edge's auto-hide strip, or docks
    /// it back to its previous side and group. Silent, like the other
    /// programmatic setters; returns whether the state changed.
    pub fn set_panel_auto_hidden(&mut self, panel: WidgetId, hidden: bool) -> bool {
        let Some(entry) = self.entry(panel) else {
            return false;
        };
        if entry.document || entry.closed || entry.hidden || entry.auto_hidden == hidden {
            return false;
        }
        if hidden && entry.floating.is_some() {
            return false;
        }
        if hidden {
            self.remove_from_groups(panel);
            let side = self
                .entry(panel)
                .map(|entry| entry.return_side)
                .unwrap_or(DockSide::Left);
            if let Some(entry) = self.entry_mut(panel) {
                entry.auto_hidden = true;
                entry.floating = None;
                entry.side = side;
                entry.document = false;
            }
        } else {
            let Some((side, group)) = self
                .entry(panel)
                .map(|entry| (entry.return_side, entry.return_group))
            else {
                return false;
            };
            if let Some(zone) = side.zone() {
                self.place_in_group(panel, zone, group);
            } else {
                self.place(panel, side, false);
            }
        }
        if self.flyout == Some(panel) {
            self.clear_flyout();
        }
        self.ensure_active();
        true
    }

    fn toggle_auto_hide(&mut self, panel: WidgetId, cx: &mut EventCx<'_, M>) {
        let Some((hidden, panel_id, side, return_group)) = self.entry(panel).map(|entry| {
            (
                entry.auto_hidden,
                entry.panel_id.clone(),
                entry.return_side,
                entry.return_group,
            )
        }) else {
            return;
        };
        let state = if hidden {
            if let Some(entry) = self.entry_mut(panel) {
                entry.auto_hidden = false;
            }
            if let Some(zone) = side.zone() {
                self.place_in_group(panel, zone, return_group);
            } else {
                self.place(panel, side, false);
            }
            DockPanelState::Docked
        } else {
            self.remove_from_groups(panel);
            if let Some(entry) = self.entry_mut(panel) {
                entry.auto_hidden = true;
                entry.floating = None;
                entry.side = side;
                entry.document = false;
            }
            self.clear_flyout();
            DockPanelState::AutoHidden
        };
        if let Some(message) = &self.on_state_changed {
            cx.emit(message(&panel_id, state));
        }
        if let Some(message) = &self.on_layout_changed {
            cx.emit(message());
        }
        cx.notify = Some(Notify::Layout);
    }

    fn open_flyout(&mut self, panel: WidgetId, cx: &mut EventCx<'_, M>) {
        if self
            .entry(panel)
            .is_none_or(|entry| !entry.auto_hidden || entry.closed)
        {
            return;
        }
        self.cancel_flyout_timer(cx);
        if self.flyout == Some(panel) {
            return;
        }
        self.flyout = Some(panel);
        self.flyout_focused = false;
        // The flyout is the active pane while it is open; no docked group shows an active
        // caption behind it.
        self.active_group = None;
        self.queue_action(DockAction::Raise { panel });
        cx.request_redraw();
    }

    fn clear_flyout(&mut self) {
        if self.flyout.take().is_some() {
            self.flyout_timer = None;
            self.flyout_focused = false;
        }
    }

    fn cancel_flyout_timer(&mut self, cx: &mut EventCx<'_, M>) {
        if self.flyout_timer.take().is_some() {
            cx.stop_timer();
        }
    }

    /// Applies the pointer/focus hover state computed from the UI's global pointer target.
    /// Returns whether the open flyout was dismissed (the caller must invalidate the form).
    fn sync_flyout_hover(
        &mut self,
        hover: FlyoutHover,
        clicked: bool,
        cx: &mut EventCx<'_, M>,
    ) -> bool {
        if let Some(open) = self.flyout {
            // Focus leaving the flyout closes it, even if the pointer is elsewhere.
            if self.flyout_focused && !hover.focus {
                self.cancel_flyout_timer(cx);
                self.clear_flyout();
                return true;
            }
            if hover.focus {
                self.flyout_focused = true;
            }
            let outside = !hover.flyout && !hover.popup && hover.tab.is_none();
            if clicked && outside {
                self.cancel_flyout_timer(cx);
                self.clear_flyout();
                return true;
            }
            let keep = hover.flyout || hover.popup || hover.focus || hover.tab == Some(open);
            if keep {
                if matches!(
                    self.flyout_timer,
                    Some(FlyoutTimer::Hide | FlyoutTimer::Show(_))
                ) {
                    self.cancel_flyout_timer(cx);
                }
            } else if let Some(other) = hover.tab {
                if !clicked {
                    self.schedule_flyout(FlyoutTimer::Show(other), cx);
                }
            } else if !matches!(self.flyout_timer, Some(FlyoutTimer::Hide)) {
                self.schedule_flyout(FlyoutTimer::Hide, cx);
            }
            false
        } else {
            self.flyout_focused = false;
            if clicked {
                self.cancel_flyout_timer(cx);
            } else if let Some(tab) = hover.tab {
                self.schedule_flyout(FlyoutTimer::Show(tab), cx);
            } else if matches!(self.flyout_timer, Some(FlyoutTimer::Show(_))) {
                self.cancel_flyout_timer(cx);
            }
            false
        }
    }

    /// Hides an open flyout (the window lost the focus, a programmatic layout change).
    pub(crate) fn close_flyout(&mut self) {
        self.clear_flyout();
    }

    pub(crate) fn has_flyout(&self) -> bool {
        self.flyout.is_some()
    }

    fn schedule_flyout(&mut self, timer: FlyoutTimer, cx: &mut EventCx<'_, M>) {
        if self.flyout_timer == Some(timer) {
            return;
        }
        self.flyout_timer = Some(timer);
        let delay = match timer {
            FlyoutTimer::Show(_) => 400,
            FlyoutTimer::Hide => 300,
        };
        cx.set_timer(std::time::Duration::from_millis(delay));
    }

    /// Moves to the next (or previous) visible pane, in layout order: left, top, center,
    /// bottom, right, then the auto-hidden strips. VS2002's F6 order. Every group counts as
    /// its own stop, so F6 visits each tabbed group's active pane.
    fn cycle_pane(&mut self, back: bool, cx: &mut EventCx<'_, M>) {
        let mut panes: Vec<WidgetId> = Vec::new();
        for zone in [0usize, 2, 1, 3] {
            for group in &self.state.zones[zone].groups {
                if let Some(id) = group.active
                    && group.members.contains(&id)
                {
                    panes.push(id);
                }
            }
        }
        for group in &self.state.doc_groups {
            if let Some(id) = group.active
                && group.docs.contains(&id)
            {
                panes.push(id);
            }
        }
        for zone in [0usize, 1, 2, 3] {
            panes.extend(self.auto_panels(zone));
        }
        if panes.is_empty() {
            return;
        }
        let current = if self.flyout.is_some() {
            self.flyout
        } else {
            match self.active_group {
                Some(GroupId { zone: 4, .. }) => self.state.active_doc,
                Some(group) => self
                    .state
                    .zones
                    .get(group.zone)
                    .and_then(|zone| zone.groups.get(group.group))
                    .and_then(|group| group.active),
                None => self.state.active_doc,
            }
        };
        let index = current
            .and_then(|id| panes.iter().position(|pane| *pane == id))
            .unwrap_or(0);
        let next = if back {
            (index + panes.len() - 1) % panes.len()
        } else {
            (index + 1) % panes.len()
        };
        let id = panes[next];
        let auto = self.entry(id).is_some_and(|entry| entry.auto_hidden);
        if auto {
            self.open_flyout(id, cx);
            self.activate_user_announce(id, true, cx);
            if cx.notify != Some(Notify::DockActivate) {
                cx.notify = Some(Notify::Layout);
            }
            return;
        }
        self.activate_user_announce(id, true, cx);
        if cx.notify != Some(Notify::DockActivate) {
            cx.notify = Some(Notify::Layout);
        }
    }

    fn normalize_document_state(&mut self) {
        for group in 0..2 {
            let docs = std::mem::take(&mut self.state.doc_groups[group].docs);
            self.state.doc_groups[group].docs = docs
                .into_iter()
                .filter(|id| {
                    self.entry(*id)
                        .is_some_and(|entry| entry.document && !entry.closed)
                })
                .collect();
            let active = self.state.doc_groups[group].active;
            if active.is_none_or(|id| !self.state.doc_groups[group].docs.contains(&id)) {
                self.state.doc_groups[group].active =
                    self.state.doc_groups[group].docs.first().copied();
            }
        }
        if self.state.doc_groups[0].docs.is_empty() && !self.state.doc_groups[1].docs.is_empty() {
            let moved = std::mem::take(&mut self.state.doc_groups[1].docs);
            let moved_active = self.state.doc_groups[1].active.take();
            self.state.doc_groups[0].docs = moved;
            self.state.doc_groups[0].active = moved_active
                .filter(|id| self.state.doc_groups[0].docs.contains(id))
                .or_else(|| self.state.doc_groups[0].docs.first().copied());
            self.reset_doc_weights();
            self.state.active_doc_group = 0;
            self.pending_doc_active = None;
        }
        if self.state.doc_groups[1].docs.is_empty() {
            self.state.doc_groups[1].active = None;
            if self.state.active_doc_group == 1 {
                self.state.active_doc_group = 0;
            }
        }
        if self.state.doc_count() == 0 {
            self.state.active_doc = None;
            self.state.active_doc_group = 0;
        } else {
            if self.state.doc_groups[self.state.active_doc_group.min(1)]
                .docs
                .is_empty()
            {
                self.state.active_doc_group = if !self.state.doc_groups[0].docs.is_empty() {
                    0
                } else {
                    1
                };
            }
            let group = self.state.active_doc_group.min(1);
            if self.state.doc_groups[group].active.is_none() {
                self.state.doc_groups[group].active =
                    self.state.doc_groups[group].docs.first().copied();
            }
            self.state.active_doc = self.state.doc_groups[group].active;
        }
        for group in 0..2 {
            for (order, id) in self.state.doc_groups[group].docs.iter().enumerate() {
                if let Some(entry) = self.state.entries.iter_mut().find(|entry| entry.id == *id) {
                    entry.order = order as u32;
                    entry.side = DockSide::Center;
                    entry.return_side = DockSide::Center;
                    entry.return_group = group;
                    entry.document = true;
                }
            }
        }
    }

    fn ensure_active(&mut self) {
        for zone in &mut self.state.zones {
            zone.groups.retain(Group::visible);
            for group in &mut zone.groups {
                if !group.members.contains(&group.active.unwrap_or_default()) {
                    group.active = group.members.first().copied();
                }
            }
        }
        self.repair_active_group();
        for (zone, state) in self.state.zones.iter_mut().enumerate() {
            let side = zone_side(zone);
            let mut order = 0u32;
            for group in &mut state.groups {
                for id in &group.members {
                    if let Some(entry) = self.state.entries.iter_mut().find(|entry| entry.id == *id)
                    {
                        entry.order = order;
                        entry.side = side;
                        entry.document = false;
                    }
                    order = order.saturating_add(1);
                }
            }
        }
        self.normalize_document_state();
        self.sync_mru();
    }

    fn remove_from_groups(&mut self, panel: WidgetId) {
        if let Some(group) = self.group_of_panel(panel)
            && let Some(entry) = self.entry_mut(panel)
        {
            entry.return_group = group.group;
            entry.return_side = zone_side(group.zone);
        }
        for zone in &mut self.state.zones {
            for group in &mut zone.groups {
                group.members.retain(|id| *id != panel);
                if group.active == Some(panel) {
                    group.active = group.members.first().copied();
                }
            }
            zone.groups.retain(Group::visible);
        }
        if let Some(group) = self.state.doc_group_of(panel) {
            let was_group_active = self.state.doc_groups[group].active == Some(panel);
            let was_global_active = self.state.active_doc == Some(panel);
            let replacement = if was_group_active {
                self.replacement_in_group(group, panel)
            } else {
                None
            };
            if let Some(entry) = self.entry_mut(panel) {
                entry.return_group = group;
                entry.return_side = DockSide::Center;
            }
            self.state.doc_groups[group].docs.retain(|id| *id != panel);
            if was_group_active {
                self.state.doc_groups[group].active = replacement;
            }
            if group == 1 && self.state.doc_groups[1].docs.is_empty() {
                self.reset_doc_weights();
            }
            self.doc_mru.retain(|id| *id != panel);
            self.doc_cycle = None;
            if was_global_active {
                self.state.active_doc = replacement;
            }
        }
        if !self.active_group_valid() {
            self.repair_active_group();
        }
    }

    fn place(&mut self, panel: WidgetId, side: DockSide, document: bool) {
        if document {
            let group = if self.state.split_documents() {
                self.state.active_doc_group.min(1)
            } else {
                0
            };
            self.place_document_in_group(panel, group);
            return;
        }
        self.remove_from_groups(panel);
        let Some(entry) = self.entry_mut(panel) else {
            return;
        };
        entry.closed = false;
        entry.document = false;
        entry.auto_hidden = false;
        entry.floating = None;
        entry.side = side;
        entry.return_side = side;
        if let Some(zone) = side.zone() {
            let group = self.zone_target_group(zone);
            self.push_member(zone, group, panel);
            self.state.zones[zone].groups[group].active = Some(panel);
            self.active_group = Some(GroupId { zone, group });
        }
        self.ensure_active();
    }

    /// Places `panel` as a document into `group` (0 = left, 1 = right), activating it.
    /// Moving the only tab out of a group collapses the split. Silent; returns whether
    /// anything changed.
    pub(crate) fn place_document_in_group(&mut self, panel: WidgetId, group: usize) -> bool {
        let target = group.min(1);
        let Some(entry) = self.entry(panel) else {
            return false;
        };
        if entry.document && !entry.closed && self.state.doc_group_of(panel) == Some(target) {
            return false;
        }
        let was_doc = entry.document;
        if was_doc {
            if let Some(source) = self.state.doc_group_of(panel) {
                let was_group_active = self.state.doc_groups[source].active == Some(panel);
                let replacement = if was_group_active {
                    self.replacement_in_group(source, panel)
                } else {
                    None
                };
                if let Some(entry) = self.entry_mut(panel) {
                    entry.return_group = source;
                }
                self.state.doc_groups[source].docs.retain(|id| *id != panel);
                if was_group_active {
                    self.state.doc_groups[source].active = replacement;
                }
            }
            self.doc_mru.retain(|id| *id != panel);
        } else {
            self.remove_from_groups(panel);
        }
        if let Some(entry) = self.entry_mut(panel) {
            entry.closed = false;
            entry.document = true;
            entry.side = DockSide::Center;
            entry.return_side = DockSide::Center;
            entry.return_group = target;
            entry.auto_hidden = false;
            entry.floating = None;
        }
        let pinned = self.entry(panel).is_some_and(|entry| entry.tab_pinned);
        let at = if pinned {
            self.pinned_count(target)
        } else {
            self.state.doc_groups[target].docs.len()
        };
        self.state.doc_groups[target].docs.insert(at, panel);
        self.sort_group_pinned(target);
        self.state.doc_groups[target].active = Some(panel);
        self.state.active_doc = Some(panel);
        self.state.active_doc_group = target;
        self.active_group = None;
        self.doc_cycle = None;
        self.note_recent(panel);
        self.ensure_active();
        if !self.state.split_documents() {
            self.reset_doc_weights();
        }
        if let Some(actual_group) = self.state.doc_group_of(panel)
            && (self.state.active_doc != Some(panel) || self.state.active_doc_group != actual_group)
        {
            self.state.active_doc_group = actual_group;
            self.state.doc_groups[actual_group].active = Some(panel);
            self.state.active_doc = Some(panel);
            self.note_recent(panel);
        }
        true
    }

    /// Splits the active document area into a second side-by-side group by moving the
    /// active document into the new right-hand group. Requires at least two open
    /// documents. Silent; returns whether the state changed.
    pub fn split_document_area(&mut self) -> bool {
        if self.state.split_documents() || self.state.doc_count() < 2 {
            return false;
        }
        let Some(active) = self.state.active_doc else {
            return false;
        };
        if self.state.doc_group_of(active).unwrap_or(0) != 0 {
            return false;
        }
        self.reset_doc_weights();
        self.place_document_in_group(active, 1)
    }

    /// Closes the split by merging the right-hand document group back into the left
    /// group's tab strip. Silent; returns whether the state changed.
    pub fn unsplit_document_area(&mut self) -> bool {
        if self.state.doc_groups[1].docs.is_empty() {
            return false;
        }
        let active = self.state.active_doc;
        let moved = std::mem::take(&mut self.state.doc_groups[1].docs);
        self.state.doc_groups[1].active = None;
        self.state.doc_groups[0].docs.extend(moved);
        let active_in_left = active.filter(|id| self.state.doc_groups[0].docs.contains(id));
        let old_left_active = self.state.doc_groups[0]
            .active
            .filter(|id| self.state.doc_groups[0].docs.contains(id));
        self.state.doc_groups[0].active = active_in_left
            .or(old_left_active)
            .or_else(|| self.state.doc_groups[0].docs.first().copied());
        self.sort_group_pinned(0);
        self.reset_doc_weights();
        self.state.active_doc_group = 0;
        self.state.active_doc = active_in_left;
        self.ensure_active();
        true
    }

    /// Moves a document tab into `group` (0 = left, 1 = right), creating a split when
    /// needed and collapsing the split if its source group becomes empty. Silent.
    pub fn move_document_to_group(&mut self, panel: WidgetId, group: usize) -> bool {
        if group > 1 {
            return false;
        }
        let Some(entry) = self.entry(panel) else {
            return false;
        };
        if !entry.document || entry.closed {
            return false;
        }
        if !self.state.split_documents() && group == 1 && self.state.doc_count() < 2 {
            return false;
        }
        self.place_document_in_group(panel, group)
    }

    /// Moves a document tab to the other side-by-side group (creating a split when the
    /// area is not split yet). Silent; returns whether the state changed.
    pub fn move_document_to_other_group(&mut self, panel: WidgetId) -> bool {
        let Some(entry) = self.entry(panel) else {
            return false;
        };
        if !entry.document || entry.closed {
            return false;
        }
        let Some(source) = self.state.doc_group_of(panel) else {
            return false;
        };
        let target = if self.state.split_documents() {
            1 - source
        } else {
            1
        };
        if target == source {
            return false;
        }
        if !self.state.split_documents() && self.state.doc_count() < 2 {
            return false;
        }
        self.place_document_in_group(panel, target)
    }

    fn place_in_group(&mut self, panel: WidgetId, zone: usize, group: usize) {
        self.remove_from_groups(panel);
        let Some(entry) = self.entry_mut(panel) else {
            return;
        };
        entry.closed = false;
        entry.document = false;
        entry.auto_hidden = false;
        entry.floating = None;
        entry.side = zone_side(zone);
        entry.return_side = zone_side(zone);
        self.push_member(zone, group, panel);
        self.state.zones[zone].groups[group].active = Some(panel);
        self.active_group = Some(GroupId { zone, group });
        self.ensure_active();
    }

    fn members(&self, zone: usize) -> usize {
        self.zone_visible_count(zone)
    }

    /// Auto-hidden panes on one edge.
    fn auto_panels(&self, zone: usize) -> Vec<WidgetId> {
        self.state
            .entries
            .iter()
            .filter(|entry| {
                !entry.closed
                    && !entry.hidden
                    && entry.auto_hidden
                    && !entry.document
                    && entry.return_side.zone() == Some(zone)
            })
            .map(|entry| entry.id)
            .collect()
    }

    fn geometry(&self, size: Size, metrics: &ThemeMetrics) -> Geometry {
        let mut rem = Rect::new(0, 0, size.width.max(0), size.height.max(0));
        // The splitter area is the plain button-face gap between the classic 3D frames on
        // adjoining panels and between a panel and the document frame.
        let split = metrics.splitter_size.max(3);
        let strip = (tool_caption_height(metrics) + 4).max(16);
        let mut geometry = Geometry::default();
        let order = [0usize, 1, 2, 3]; // left, right, top, bottom
        for zone in order {
            // The auto-hide strip sits on the outer edge, before (or after) the docked
            // zone of the same side.
            let auto = !self.auto_panels(zone).is_empty();
            match zone {
                0 => {
                    if auto {
                        let width = strip.min(rem.width);
                        geometry.auto_strips[zone] = Rect::new(rem.x, rem.y, width, rem.height);
                        rem.x += width;
                        rem.width -= width;
                    }
                }
                1 => {
                    if auto {
                        let width = strip.min(rem.width);
                        geometry.auto_strips[zone] =
                            Rect::new(rem.right() - width, rem.y, width, rem.height);
                        rem.width -= width;
                    }
                }
                2 => {
                    if auto {
                        let height = strip.min(rem.height);
                        geometry.auto_strips[zone] = Rect::new(rem.x, rem.y, rem.width, height);
                        rem.y += height;
                        rem.height -= height;
                    }
                }
                _ => {
                    if auto {
                        let height = strip.min(rem.height);
                        geometry.auto_strips[zone] =
                            Rect::new(rem.x, rem.bottom() - height, rem.width, height);
                        rem.height -= height;
                    }
                }
            }
            if self.members(zone) == 0 {
                continue;
            }
            let wanted = self.state.sizes[zone].max(40);
            let (zone_rect, split_rect);
            match zone {
                0 => {
                    let width = wanted.min((rem.width - split - 40).max(40)).max(40);
                    zone_rect = Rect::new(rem.x, rem.y, width, rem.height);
                    rem.x += width;
                    rem.width -= width;
                    split_rect = Rect::new(rem.x, rem.y, split.min(rem.width), rem.height);
                    rem.x += split_rect.width;
                    rem.width -= split_rect.width;
                }
                1 => {
                    let width = wanted.min((rem.width - split - 40).max(40)).max(40);
                    zone_rect = Rect::new(rem.right() - width, rem.y, width, rem.height);
                    rem.width -= width;
                    split_rect = Rect::new(
                        (rem.right() - split).max(rem.x),
                        rem.y,
                        split.min(rem.width),
                        rem.height,
                    );
                    rem.width -= split_rect.width;
                }
                2 => {
                    let height = wanted.min((rem.height - split - 40).max(40)).max(40);
                    zone_rect = Rect::new(rem.x, rem.y, rem.width, height);
                    rem.y += height;
                    rem.height -= height;
                    split_rect = Rect::new(rem.x, rem.y, rem.width, split.min(rem.height));
                    rem.y += split_rect.height;
                    rem.height -= split_rect.height;
                }
                _ => {
                    let height = wanted.min((rem.height - split - 40).max(40)).max(40);
                    zone_rect = Rect::new(rem.x, rem.bottom() - height, rem.width, height);
                    rem.height -= height;
                    split_rect = Rect::new(
                        rem.x,
                        (rem.bottom() - split).max(rem.y),
                        rem.width,
                        split.min(rem.height),
                    );
                    rem.height -= split_rect.height;
                }
            }
            geometry.zones[zone] = zone_rect;
            geometry.splitters[zone] = split_rect;
            let visible: Vec<usize> = (0..self.state.zones[zone].groups.len())
                .filter(|group| self.group_visible_count(zone, *group) > 0)
                .collect();
            if visible.is_empty() {
                continue;
            }
            let vertical = zone < 2;
            let count = visible.len() as i32;
            let axis = if vertical {
                zone_rect.height
            } else {
                zone_rect.width
            };
            let available = (axis - split * (count - 1)).max(count);
            let total_weight: i64 = visible
                .iter()
                .map(|group| i64::from(self.state.zones[zone].groups[*group].weight.max(1)))
                .sum();
            let mut at = if vertical { zone_rect.y } else { zone_rect.x };
            let mut group_geometry = Vec::with_capacity(visible.len());
            for (index, group) in visible.iter().enumerate() {
                let weight = i64::from(self.state.zones[zone].groups[*group].weight.max(1));
                let remaining_groups = (visible.len() - index - 1) as i32;
                let remaining = if vertical {
                    (zone_rect.bottom() - at).max(0)
                } else {
                    (zone_rect.right() - at).max(0)
                };
                let reserve = remaining_groups * (40 + split);
                let max_length = (remaining - reserve).max(40);
                let length = if index + 1 == visible.len() {
                    remaining
                } else {
                    ((available as i64 * weight / total_weight) as i32).clamp(40, max_length)
                };
                let rect = if vertical {
                    Rect::new(zone_rect.x, at, zone_rect.width, length)
                } else {
                    Rect::new(at, zone_rect.y, length, zone_rect.height)
                };
                let inner = rect.inset(DOCK_FRAME);
                let mut geometry_for_group = GroupGeometry {
                    group: *group,
                    rect,
                    content: inner,
                    ..GroupGeometry::default()
                };
                if self.group_visible_count(zone, *group) > 1 {
                    let tab = metrics.tab_height.clamp(14, 28);
                    // The two extra rows let the active tab rise into the group above.
                    let band = (tab + 2).min(inner.height);
                    geometry_for_group.tabs =
                        Rect::new(inner.x, inner.bottom() - band, inner.width, band);
                    geometry_for_group.content =
                        Rect::new(inner.x, inner.y, inner.width, (inner.height - band).max(0));
                }
                if index + 1 < visible.len() {
                    geometry_for_group.splitter = if vertical {
                        Rect::new(zone_rect.x, at + length, zone_rect.width, split)
                    } else {
                        Rect::new(at + length, zone_rect.y, split, zone_rect.height)
                    };
                }
                group_geometry.push(geometry_for_group);
                at += length + if index + 1 < visible.len() { split } else { 0 };
            }
            geometry.groups[zone] = group_geometry;
        }
        geometry.center = rem;
        if self.state.doc_count() == 0 {
            geometry.doc_groups[0] = DocGroupGeometry {
                rect: rem,
                tabs: Rect::default(),
                content: rem,
            };
        } else {
            let split_docs = self.state.split_documents();
            let group_rects = if split_docs {
                let split = metrics.splitter_size.max(3);
                let available = (rem.width - split).max(0);
                let min = DOC_GROUP_MIN_WIDTH.min(available / 2).max(0);
                let w0 = i64::from(self.state.doc_groups[0].weight.max(1));
                let w1 = i64::from(self.state.doc_groups[1].weight.max(1));
                let left = if available <= 0 {
                    0
                } else {
                    let raw = (i64::from(available) * w0 / (w0 + w1)) as i32;
                    raw.clamp(min, (available - min).max(min))
                };
                let gap = split.min((rem.width - left).max(0));
                let first = Rect::new(rem.x, rem.y, left, rem.height);
                let second = Rect::new(
                    rem.x + left + gap,
                    rem.y,
                    (rem.width - left - gap).max(0),
                    rem.height,
                );
                geometry.doc_splitter = Rect::new(rem.x + left, rem.y, gap, rem.height);
                [first, second]
            } else {
                [rem, Rect::default()]
            };
            for (group, rect) in group_rects.iter().enumerate() {
                if rect.is_empty() {
                    continue;
                }
                let tab = (metrics.tab_top + metrics.tab_height).clamp(18, 32);
                let tabs = Rect::new(rect.x, rect.y, rect.width, tab.min(rect.height.max(0)));
                geometry.doc_groups[group] = DocGroupGeometry {
                    rect: *rect,
                    tabs,
                    content: Rect::new(
                        rect.x,
                        rect.y + tabs.height,
                        rect.width,
                        (rect.height - tabs.height).max(0),
                    ),
                };
            }
        }
        geometry
    }

    fn tab_width(
        &self,
        title: &str,
        badge: Option<&DockBadge>,
        font: Option<&Font>,
        style: TextStyle,
        metrics: &ThemeMetrics,
    ) -> i32 {
        let text = crate::text::parse_mnemonic(title).0;
        let badge_width = badge.map_or(0, |badge| BADGE_GAP + badge_size(font, style, badge).width);
        measure(font, &text, style).width + 2 * metrics.tab_pad + badge_width
    }

    fn doc_tab_width(
        &self,
        title: &str,
        badge: Option<&DockBadge>,
        font: Option<&Font>,
        style: TextStyle,
        metrics: &ThemeMetrics,
        flags: (bool, bool),
    ) -> i32 {
        let (closable, pinned) = flags;
        let mut width = self.tab_width(title, badge, font, style, metrics);
        if pinned || (self.tab_close_buttons && closable) {
            width += doc_tab_close_size(metrics) + 2;
        }
        width
    }

    fn rebuild_tabs(
        &mut self,
        size: Size,
        font: Option<&Font>,
        style: TextStyle,
        metrics: &ThemeMetrics,
    ) {
        let geometry = self.geometry(size, metrics);
        self.tabs.clear();
        // Documents: each side-by-side group has its own flat top tab strip, scroll
        // arrows, VS2002's "Active Files" drop-down (when enabled) and active close button.
        let close_size = tool_caption_height(metrics).clamp(14, 20);
        let arrow_size = close_size;
        let mut any_docs = false;
        for doc_group in 0..2 {
            let strip = geometry.doc_groups[doc_group].tabs;
            let docs: Vec<(usize, WidgetId, String, i32, bool, bool, bool)> = self.state.doc_groups
                [doc_group]
                .docs
                .iter()
                .enumerate()
                .filter_map(|(index, id)| {
                    let entry = self.entry(*id)?;
                    (!entry.closed).then(|| {
                        let caption = self.caption_for(entry);
                        let closable = entry.closable;
                        let pinned = entry.tab_pinned;
                        let width = self.doc_tab_width(
                            &caption,
                            entry.badge.as_ref(),
                            font,
                            style,
                            metrics,
                            (closable, pinned),
                        );
                        (index, *id, caption, width, closable, entry.preview, pinned)
                    })
                })
                .collect();
            if docs.is_empty() || strip.is_empty() {
                self.doc_arrows[doc_group] = [Rect::default(); 2];
                self.doc_close[doc_group] = None;
                self.doc_menu[doc_group] = None;
                self.doc_overflow[doc_group] = false;
                self.doc_first[doc_group] = 0;
                self.shown_active_doc[doc_group] = None;
                continue;
            }
            any_docs = true;
            let mut right_edge = strip.right() - 3;
            let close = Rect::new(
                right_edge - close_size,
                strip.y + (strip.height - close_size) / 2,
                close_size,
                close_size,
            );
            right_edge = close.x - 2;
            let menu = self.active_files_menu.then(|| {
                let rect = Rect::new(
                    right_edge - arrow_size,
                    strip.y + (strip.height - arrow_size) / 2,
                    arrow_size,
                    arrow_size,
                );
                right_edge = rect.x - 2;
                rect
            });
            let right = Rect::new(
                right_edge - arrow_size,
                strip.y + (strip.height - arrow_size) / 2,
                arrow_size,
                arrow_size,
            );
            let left = Rect::new(right.x - arrow_size, right.y, arrow_size, arrow_size);
            self.doc_arrows[doc_group] = [left, right];
            self.doc_close[doc_group] = Some(close);
            self.doc_menu[doc_group] = menu;
            let tabs_right = (left.x - 1).max(strip.x);
            let group_active = self.state.doc_groups[doc_group].active;
            let active_pos = docs
                .iter()
                .position(|(_, id, ..)| Some(*id) == group_active);
            let reveal = group_active != self.shown_active_doc[doc_group];
            self.shown_active_doc[doc_group] = group_active;
            if reveal && let Some(active) = active_pos {
                if active < self.doc_first[doc_group] {
                    self.doc_first[doc_group] = active;
                }
                // Scroll forward until the newly active tab is on the strip.
                loop {
                    let mut x = strip.x + metrics.tab_top;
                    let mut count = 0;
                    for (_, _, _, width, ..) in docs.iter().skip(self.doc_first[doc_group]) {
                        if x + width > tabs_right {
                            break;
                        }
                        x += width;
                        count += 1;
                    }
                    let visible = self.doc_first[doc_group] <= active
                        && active < self.doc_first[doc_group] + count;
                    if visible || self.doc_first[doc_group] + count >= docs.len() {
                        break;
                    }
                    self.doc_first[doc_group] += 1;
                }
            }
            if self.doc_first[doc_group] >= docs.len() {
                self.doc_first[doc_group] = docs.len().saturating_sub(1);
            }
            let mut x = strip.x + metrics.tab_top;
            let mut shown = 0;
            let glyph = doc_tab_close_size(metrics);
            for (_, id, title, width, closable, preview, pinned) in
                docs.iter().skip(self.doc_first[doc_group])
            {
                if x + width > tabs_right {
                    break;
                }
                let tab_height = metrics.tab_height.max(12);
                let tab_y = strip.y + metrics.tab_top;
                let glyph_rect = Rect::new(
                    x + width - glyph - 2,
                    tab_y + (tab_height - glyph) / 2,
                    glyph,
                    glyph,
                );
                let close = (!*pinned && self.tab_close_buttons && *closable).then_some(glyph_rect);
                let pin = (*pinned).then_some(glyph_rect);
                self.tabs.push(TabHit {
                    panel: *id,
                    title: title.clone(),
                    rect: Rect::new(x, tab_y, *width, tab_height),
                    close,
                    pin,
                    zone: None,
                    group: Some(doc_group),
                    preview: *preview,
                    badge: self.entry(*id).and_then(|entry| entry.badge.clone()),
                });
                x += *width;
                shown += 1;
            }
            self.doc_overflow[doc_group] =
                self.doc_first[doc_group] > 0 || self.doc_first[doc_group] + shown < docs.len();
        }
        if !any_docs {
            self.doc_menu_commands.clear();
        }
        // Bottom tabs for each zone group with more than one visible member.
        for zone in 0..4 {
            for geometry_for_group in &geometry.groups[zone] {
                if self.group_visible_count(zone, geometry_for_group.group) <= 1 {
                    continue;
                }
                let strip = geometry_for_group.tabs;
                let tab_height = metrics.tab_height.clamp(14, 28);
                let tab_y = strip.bottom() - tab_height;
                let mut candidates: Vec<(WidgetId, String, Option<DockBadge>)> = Vec::new();
                for id in &self.state.zones[zone].groups[geometry_for_group.group].members {
                    let Some(entry) = self.entry(*id) else {
                        continue;
                    };
                    if entry.closed || entry.auto_hidden || entry.hidden || entry.floating.is_some()
                    {
                        continue;
                    }
                    candidates.push((*id, entry.title.clone(), entry.badge.clone()));
                }
                // Squeeze the captions first when the strip is too narrow; badges keep their
                // full width and only a tab that cannot fit its reserved space is dropped.
                let available = (strip.right() - 2 - (strip.x + 2)).max(0);
                let mut parts: Vec<(WidgetId, String, Option<DockBadge>, i32, i32)> = Vec::new();
                for (id, title, badge) in candidates {
                    let text = crate::text::parse_mnemonic(&title).0;
                    let title_width = measure(font, &text, style).width;
                    let badge_part = badge
                        .as_ref()
                        .map_or(0, |badge| BADGE_GAP + badge_size(font, style, badge).width);
                    let reserved = 2 * metrics.tab_pad + badge_part;
                    if reserved > available {
                        break;
                    }
                    parts.push((id, title, badge, title_width, reserved));
                }
                let natural_total: i32 = parts
                    .iter()
                    .map(|(_, _, _, title_width, reserved)| title_width + reserved)
                    .sum();
                let mut caption_widths: Vec<i32> = parts
                    .iter()
                    .map(|(_, _, _, title_width, _)| *title_width)
                    .collect();
                if natural_total > available && !parts.is_empty() {
                    let mut reserved_total = 0;
                    let mut kept = 0;
                    for (index, part) in parts.iter().enumerate() {
                        if reserved_total + part.4 > available {
                            break;
                        }
                        reserved_total += part.4;
                        kept = index + 1;
                    }
                    parts.truncate(kept);
                    caption_widths.truncate(kept);
                    let budget = (available - reserved_total).max(0);
                    let total_captions: i32 = caption_widths.iter().sum();
                    if total_captions > budget && total_captions > 0 {
                        let mut used = 0;
                        for width in &mut caption_widths {
                            let share = (*width * budget) / total_captions;
                            *width = share;
                            used += share;
                        }
                        let mut leftover = budget - used;
                        for (width, natural) in caption_widths
                            .iter_mut()
                            .zip(parts.iter().map(|part| part.3))
                        {
                            let add = (natural - *width).min(leftover);
                            *width += add;
                            leftover -= add;
                        }
                    }
                }
                let mut x = strip.x + 2;
                for ((id, title, badge, _, reserved), caption_width) in
                    parts.into_iter().zip(caption_widths)
                {
                    let width = reserved + caption_width;
                    self.tabs.push(TabHit {
                        panel: id,
                        title,
                        rect: Rect::new(x, tab_y, width, tab_height),
                        close: None,
                        pin: None,
                        zone: Some(zone),
                        group: Some(geometry_for_group.group),
                        preview: false,
                        badge,
                    });
                    x += width;
                }
            }
        }
        // Auto-hidden panes get a tab on their edge's strip: rotated text on the vertical
        // strips (top-to-bottom on both edges, as VS2002 draws them), icon and title on the
        // horizontal ones.
        self.auto_tabs.clear();
        for (zone, strip) in geometry.auto_strips.iter().enumerate() {
            let strip = *strip;
            if strip.is_empty() {
                continue;
            }
            let vertical = zone < 2;
            let limit = if vertical {
                strip.bottom() - 2
            } else {
                strip.right() - 2
            };
            let min_length = if vertical {
                AUTO_VERTICAL_EXTRA
            } else {
                AUTO_HORIZONTAL_EXTRA
            };
            let mut at = if vertical { strip.y + 2 } else { strip.x + 2 };
            for id in self.auto_panels(zone) {
                let Some(entry) = self.entry(id) else {
                    continue;
                };
                let title = crate::text::parse_mnemonic(&entry.title).0;
                let badge_reserve = entry.badge.as_ref().map_or(0, |badge| {
                    let size = badge_size(font, style, badge);
                    if vertical {
                        BADGE_GAP + size.height
                    } else {
                        BADGE_GAP + size.width
                    }
                });
                let full_length = if vertical {
                    // The 8×8 window glyph, a gap and the rotated run (whose measured
                    // width becomes its height).
                    AUTO_VERTICAL_EXTRA
                        + measure_rotated(font, &title, style, TextRotation::Cw90).height
                        + badge_reserve
                } else {
                    measure(font, &title, style).width + AUTO_HORIZONTAL_EXTRA + badge_reserve
                };
                let available = limit - at;
                let need = min_length + badge_reserve;
                if available < need {
                    break;
                }
                // Shrink a tab that cannot fit the whole strip (its caption is ellipsized in
                // paint, while its badge stays) instead of dropping it.
                let length = full_length.min(available);
                let rect = if vertical {
                    Rect::new(strip.x, at, strip.width, length)
                } else {
                    Rect::new(at, strip.y, length, strip.height)
                };
                self.auto_tabs.push(AutoTab {
                    panel: id,
                    title: entry.title.clone(),
                    rect,
                    side: zone,
                    badge: entry.badge.clone(),
                });
                at += length;
            }
        }
        if let Some(panel) = self.flyout {
            self.flyout_rect = self.flyout_rect_for(panel, size, metrics);
        }
    }

    /// The rectangle a pane's flyout covers: out from its edge strip over the client area.
    fn flyout_rect_for(&self, panel: WidgetId, size: Size, metrics: &ThemeMetrics) -> Rect {
        let geometry = self.geometry(size, metrics);
        let Some(entry) = self.entry(panel) else {
            return Rect::default();
        };
        let Some(zone) = entry.return_side.zone() else {
            return Rect::default();
        };
        let strip = geometry.auto_strips[zone];
        let host = Rect::new(0, 0, size.width.max(0), size.height.max(0));
        let rect = match zone {
            0 => Rect::new(
                strip.right(),
                strip.y,
                self.state.sizes[0].max(180),
                strip.height,
            ),
            1 => {
                let width = self.state.sizes[1].max(180);
                Rect::new(strip.x - width, strip.y, width, strip.height)
            }
            2 => Rect::new(
                strip.x,
                strip.bottom(),
                strip.width,
                self.state.sizes[2].max(120),
            ),
            _ => {
                let height = self.state.sizes[3].max(120);
                Rect::new(strip.x, strip.y - height, strip.width, height)
            }
        };
        crate::render::intersect(rect, host)
    }

    fn hit_tab(&self, point: Point) -> Option<TabHit> {
        self.tabs
            .iter()
            .find(|tab| tab.rect.contains(point))
            .cloned()
    }

    fn panel_rect(&self, id: WidgetId, size: Size, metrics: &ThemeMetrics) -> Option<Rect> {
        let entry = self.entry(id)?;
        if entry.closed {
            return None;
        }
        if let Some(rect) = entry.floating {
            return Some(rect);
        }
        if entry.auto_hidden {
            return (self.flyout == Some(id)).then_some(self.flyout_rect.inset(DOCK_FRAME));
        }
        let geometry = self.geometry(size, metrics);
        if entry.document {
            let group = self.state.doc_group_of(id)?;
            (self.state.doc_groups[group].active == Some(id))
                .then_some(geometry.doc_groups[group].content.inset(DOCK_FRAME))
        } else {
            let group = self.group_of_panel(id)?;
            let geometry_for_group = geometry.groups[group.zone]
                .iter()
                .find(|geometry| geometry.group == group.group)?;
            (self.state.zones[group.zone].groups[group.group].active == Some(id))
                .then_some(geometry_for_group.content)
        }
    }

    fn drop_at(&self, point: Point, size: Size) -> Option<(DockDrop, Rect)> {
        let geometry = self.geometry(size, &self.metrics);
        let half = |group: &GroupGeometry, zone: usize, before: bool| {
            if zone < 2 {
                Rect::new(
                    group.rect.x,
                    if before {
                        group.rect.y
                    } else {
                        group.rect.y + group.rect.height / 2
                    },
                    group.rect.width,
                    (group.rect.height / 2).max(1),
                )
            } else {
                Rect::new(
                    if before {
                        group.rect.x
                    } else {
                        group.rect.x + group.rect.width / 2
                    },
                    group.rect.y,
                    (group.rect.width / 2).max(1),
                    group.rect.height,
                )
            }
        };
        // A splitter between two groups inserts a new group at that seam.
        for (zone, groups) in geometry.groups.iter().enumerate() {
            for group in groups {
                if !group.splitter.is_empty() && group.splitter.contains(point) {
                    return Some((
                        DockDrop::Split {
                            zone,
                            group: group.group + 1,
                        },
                        group.splitter,
                    ));
                }
            }
        }
        // Dropping on a group edge creates a new group; the middle joins the group's tabs.
        for (zone, groups) in geometry.groups.iter().enumerate() {
            for group in groups {
                if !group.rect.contains(point) {
                    continue;
                }
                let vertical = zone < 2;
                let span = if vertical {
                    group.rect.height
                } else {
                    group.rect.width
                };
                let lead = if vertical {
                    point.y - group.rect.y
                } else {
                    point.x - group.rect.x
                };
                let band = (span / 4).clamp(1, 24);
                if lead <= band {
                    return Some((
                        DockDrop::Split {
                            zone,
                            group: group.group,
                        },
                        half(group, zone, true),
                    ));
                }
                if span - lead <= band {
                    return Some((
                        DockDrop::Split {
                            zone,
                            group: group.group + 1,
                        },
                        half(group, zone, false),
                    ));
                }
                return Some((
                    DockDrop::Group {
                        zone,
                        group: group.group,
                    },
                    group.rect,
                ));
            }
        }
        // Outside the host: no target (the pane floats where it was released).
        if !geometry.center.contains(point) {
            return None;
        }
        // A split document area: each side-by-side group takes document drops.
        if self.state.split_documents() {
            for (group, geometry_for_group) in geometry.doc_groups.iter().enumerate() {
                let rect = geometry_for_group.rect;
                if rect.is_empty() || !rect.contains(point) {
                    continue;
                }
                let highlight = if geometry_for_group.content.is_empty() {
                    rect
                } else {
                    geometry_for_group.content
                };
                return Some((DockDrop::DocumentGroup(group), highlight));
            }
            return None;
        }
        // The document area: its middle makes a document tab, its edges dock to an edge zone.
        let center = Rect::new(
            geometry.center.x + geometry.center.width / 4,
            geometry.center.y + geometry.center.height / 4,
            (geometry.center.width / 2).max(1),
            (geometry.center.height / 2).max(1),
        );
        if center.contains(point) {
            return Some((DockDrop::DocumentGroup(0), geometry.doc_groups[0].content));
        }
        let side = if point.x < center.x {
            DockSide::Left
        } else if point.x >= center.right() {
            DockSide::Right
        } else if point.y < center.y {
            DockSide::Top
        } else {
            DockSide::Bottom
        };
        let rect = match side.zone() {
            Some(zone) if self.members(zone) > 0 => geometry.zones[zone],
            Some(zone) => match zone {
                0 => Rect::new(
                    geometry.center.x,
                    geometry.center.y,
                    geometry.center.width / 4,
                    geometry.center.height,
                ),
                1 => Rect::new(
                    geometry.center.right() - geometry.center.width / 4,
                    geometry.center.y,
                    geometry.center.width / 4,
                    geometry.center.height,
                ),
                2 => Rect::new(
                    geometry.center.x,
                    geometry.center.y,
                    geometry.center.width,
                    geometry.center.height / 4,
                ),
                _ => Rect::new(
                    geometry.center.x,
                    geometry.center.bottom() - geometry.center.height / 4,
                    geometry.center.width,
                    geometry.center.height / 4,
                ),
            },
            None => geometry.doc_groups[0].content,
        };
        Some((DockDrop::Side(side), rect))
    }

    /// Inserts `panel` as a new group at `index` in `zone`'s group list, splitting the
    /// adjacent group's weight so the zone's proportions do not jump.
    fn place_new_group(&mut self, panel: WidgetId, zone: usize, index: usize) {
        self.remove_from_groups(panel);
        let Some(entry) = self.entry_mut(panel) else {
            return;
        };
        entry.closed = false;
        entry.document = false;
        entry.auto_hidden = false;
        entry.floating = None;
        entry.side = zone_side(zone);
        entry.return_side = zone_side(zone);
        let groups = &mut self.state.zones[zone].groups;
        let index = index.min(groups.len());
        let mut group = Group::default();
        if index < groups.len() {
            let weight = groups[index].weight.max(2);
            groups[index].weight = weight / 2;
            group.weight = (weight - groups[index].weight).max(1);
        } else if let Some(last) = groups.last_mut() {
            let weight = last.weight.max(2);
            last.weight = weight / 2;
            group.weight = (weight - last.weight).max(1);
        }
        group.members.push(panel);
        group.active = Some(panel);
        groups.insert(index, group);
        self.active_group = Some(GroupId { zone, group: index });
        self.ensure_active();
    }

    fn activate_user(&mut self, panel: WidgetId, cx: &mut EventCx<'_, M>) {
        self.activate_user_announce(panel, false, cx);
    }

    fn activate_user_announce(&mut self, panel: WidgetId, force: bool, cx: &mut EventCx<'_, M>) {
        self.doc_cycle = None;
        let Some((document, panel_id)) = self
            .entry(panel)
            .map(|entry| (entry.document, entry.panel_id.clone()))
        else {
            return;
        };
        if document {
            self.active_group = None;
            self.note_recent(panel);
            let doc_group = self.state.doc_group_of(panel).unwrap_or(0);
            let changed = self.state.active_doc != Some(panel)
                || self.state.active_doc_group != doc_group
                || self.state.doc_groups[doc_group].active != Some(panel);
            self.state.doc_groups[doc_group].active = Some(panel);
            self.state.active_doc = Some(panel);
            self.state.active_doc_group = doc_group;
            if (changed || force)
                && let Some(message) = &self.on_activate
            {
                cx.emit(message(&panel_id));
            }
            if changed || force {
                cx.notify = Some(Notify::DockActivate);
            }
        } else if let Some(group) = self.group_of_panel(panel) {
            let changed = self.state.zones[group.zone].groups[group.group].active != Some(panel);
            self.state.zones[group.zone].groups[group.group].active = Some(panel);
            self.active_group = Some(group);
            if (changed || force)
                && let Some(message) = &self.on_activate
            {
                cx.emit(message(&panel_id));
            }
            if changed || force {
                cx.notify = Some(Notify::DockActivate);
            }
        } else if self.entry(panel).is_some_and(|entry| entry.auto_hidden) {
            if let Some(message) = &self.on_activate {
                cx.emit(message(&panel_id));
            }
            cx.notify = Some(Notify::DockActivate);
        }
    }

    /// A descendant of a visible document pane received a pointer press: make its
    /// document group and tab the focused one (split mode) without stealing focus from
    /// the control the click is about to focus. Emits `on_activate` when it changed.
    pub(crate) fn activate_document_on_click(&mut self, panel: WidgetId, cx: &mut EventCx<'_, M>) {
        let Some(entry) = self.entry(panel) else {
            return;
        };
        if !entry.document
            || entry.closed
            || entry.hidden
            || entry.auto_hidden
            || entry.floating.is_some()
        {
            return;
        }
        let Some(group) = self.state.doc_group_of(panel) else {
            return;
        };
        if self.state.active_doc == Some(panel)
            && self.state.active_doc_group == group
            && self.state.doc_groups[group].active == Some(panel)
        {
            return;
        }
        let panel_id = entry.panel_id.clone();
        self.doc_cycle = None;
        self.state.doc_groups[group].active = Some(panel);
        self.state.active_doc = Some(panel);
        self.state.active_doc_group = group;
        self.active_group = None;
        self.note_recent(panel);
        if let Some(message) = &self.on_activate {
            cx.emit(message(&panel_id));
        }
        cx.notify = Some(Notify::DockActivate);
    }

    fn close_user(&mut self, panel: WidgetId, cx: &mut EventCx<'_, M>) {
        let Some((closable, panel_id)) = self
            .entry(panel)
            .map(|entry| (entry.closable, entry.panel_id.clone()))
        else {
            return;
        };
        if !closable {
            return;
        }
        // A close request leaves the panel open until the app answers with remove_panel (or
        // ignores it, e.g. after "Save changes?").
        if let Some(message) = &self.on_close_requested {
            cx.emit(message(&panel_id));
            return;
        }
        if self.close_panel(panel) {
            if let Some(message) = &self.on_close {
                cx.emit(message(&panel_id));
            }
            if let Some(message) = &self.on_layout_changed {
                cx.emit(message());
            }
            cx.notify = Some(Notify::Layout);
        }
    }

    /// Closes a panel from a floating window's close button (a user action). Returns
    /// whether the panel ended up closed (false when a close request awaits the app).
    pub(crate) fn close_user_panel(&mut self, panel: WidgetId, cx: &mut EventCx<'_, M>) -> bool {
        self.close_user(panel, cx);
        self.entry(panel).is_some_and(|entry| entry.closed)
    }

    /// Re-docks a floating pane from its title bar's double-click (a user action).
    pub(crate) fn redock_user(&mut self, panel: WidgetId, cx: &mut EventCx<'_, M>) {
        if self
            .entry(panel)
            .is_none_or(|entry| entry.floating.is_none())
        {
            return;
        }
        self.emit_state(panel, DockPanelState::Docked, cx);
        self.redock_panel(panel);
        if let Some(message) = &self.on_layout_changed {
            cx.emit(message());
        }
        cx.notify = Some(Notify::Layout);
    }

    fn start_drag(&mut self, panel: WidgetId, point: Point) {
        self.drag = Drag {
            panel: Some(panel),
            start: point,
            point,
            ..Drag::default()
        };
    }

    fn update_drag(&mut self, point: Point, cx: &mut EventCx<'_, M>) {
        let Some(panel) = self.drag.panel else {
            return;
        };
        self.drag.point = point;
        let distance = (point.x - self.drag.start.x)
            .abs()
            .max((point.y - self.drag.start.y).abs());
        if !self.drag.active && distance >= 4 {
            self.drag.active = true;
        }
        if self.drag.reorder {
            // Leaving the source group's strip (vertically or into the other group) turns
            // the gesture back into a normal dock drag; the strip itself is the reorder
            // target.
            let group = self.drag.reorder_group.min(1);
            let strip = self.geometry(self.base.size(), &self.metrics).doc_groups[group].tabs;
            if strip.is_empty() || !strip.contains(point) {
                self.drag.reorder = false;
            }
        }
        if self.drag.active {
            if self.drag.reorder {
                self.drag.target = None;
                self.drag.target_rect = None;
                if self.reorder_document(panel, point) {
                    self.drag.reorder_changed = true;
                    cx.notify = Some(Notify::Layout);
                }
            } else {
                let (target, rect) = match self.drop_at(point, self.base.size()) {
                    Some((target, rect)) => (Some(target), Some(rect)),
                    None => (None, None),
                };
                self.drag.target = target;
                self.drag.target_rect = rect;
            }
        }
        cx.request_redraw();
    }

    /// Moves `panel` to the slot under `point.x` among its group's visible document tabs,
    /// keeping pinned tabs left of unpinned ones. Returns whether the order changed.
    fn reorder_document(&mut self, panel: WidgetId, point: Point) -> bool {
        let Some(group) = self.state.doc_group_of(panel) else {
            return false;
        };
        let Some(pinned) = self.entry(panel).map(|entry| entry.tab_pinned) else {
            return false;
        };
        let docs = self.state.doc_groups[group].docs.clone();
        let Some(from) = docs.iter().position(|id| *id == panel) else {
            return false;
        };
        let visible: Vec<(WidgetId, Rect)> = self
            .tabs
            .iter()
            .filter(|tab| {
                tab.zone.is_none()
                    && tab.group == Some(group)
                    && self
                        .entry(tab.panel)
                        .is_some_and(|entry| entry.tab_pinned == pinned)
            })
            .map(|tab| (tab.panel, tab.rect))
            .collect();
        if visible.is_empty() {
            return false;
        }
        let mut target = None;
        for (id, rect) in &visible {
            if point.x < rect.x + rect.width / 2 {
                target = docs.iter().position(|other| other == id);
                break;
            }
        }
        let mut target = target.unwrap_or_else(|| {
            visible
                .last()
                .and_then(|(id, _)| docs.iter().position(|other| other == id))
                .map_or(docs.len(), |index| index + 1)
        });
        if target > from {
            target -= 1;
        }
        let pinned_remaining = docs
            .iter()
            .filter(|id| **id != panel && self.entry(**id).is_some_and(|entry| entry.tab_pinned))
            .count();
        let remaining_len = docs.len().saturating_sub(1);
        let target = if pinned {
            target.min(pinned_remaining)
        } else {
            target.max(pinned_remaining).min(remaining_len)
        };
        if target == from {
            return false;
        }
        let group_docs = &mut self.state.doc_groups[group].docs;
        let id = group_docs.remove(from);
        let target = target.min(group_docs.len());
        group_docs.insert(target, id);
        true
    }

    fn emit_state(&self, panel: WidgetId, state: DockPanelState, cx: &mut EventCx<'_, M>) {
        if let Some(entry) = self.entry(panel)
            && let Some(message) = &self.on_state_changed
        {
            cx.emit(message(&entry.panel_id, state));
        }
    }

    /// Reports the documents' new left-to-right order after a user drag.
    fn emit_document_order(&self, cx: &mut EventCx<'_, M>) {
        let Some(message) = &self.on_document_order_changed else {
            return;
        };
        let order: Vec<&str> = self
            .state
            .all_docs()
            .filter_map(|id| self.entry(id))
            .filter(|entry| !entry.closed)
            .map(|entry| entry.panel_id.as_str())
            .collect();
        cx.emit(message(&order));
    }

    /// Floats a docked pane where its caption is (double-click, or a drop outside the host).
    fn float_user(&mut self, panel: WidgetId, rect: Rect, cx: &mut EventCx<'_, M>) -> bool {
        let Some(entry) = self.entry(panel) else {
            return false;
        };
        if entry.document || entry.floating.is_some() || entry.auto_hidden {
            return false;
        }
        self.float_panel(panel, rect);
        self.emit_state(panel, DockPanelState::Floating, cx);
        if let Some(message) = &self.on_layout_changed {
            cx.emit(message());
        }
        cx.notify = Some(Notify::Layout);
        true
    }

    fn finish_drag(&mut self, cx: &mut EventCx<'_, M>) {
        let drag = std::mem::take(&mut self.drag);
        if let Some(side) = drag.split {
            let _ = side;
            if let Some(message) = &self.on_layout_changed {
                cx.emit(message());
            }
            cx.notify = Some(Notify::Layout);
            return;
        }
        let Some(panel) = drag.panel else {
            return;
        };
        if drag.reorder {
            if drag.active && drag.reorder_changed {
                self.emit_document_order(cx);
                if let Some(message) = &self.on_layout_changed {
                    cx.emit(message());
                }
                cx.notify = Some(Notify::Layout);
            }
            cx.request_redraw();
            return;
        }
        if drag.active {
            if let Some(target) = drag.target {
                let was_floating = self
                    .entry(panel)
                    .is_some_and(|entry| entry.floating.is_some());
                let was_document = self.entry(panel).is_some_and(|entry| entry.document);
                let mut moved_across_docs = false;
                match target {
                    DockDrop::Side(side) => self.place(panel, side, false),
                    DockDrop::Group { zone, group } => self.place_in_group(panel, zone, group),
                    DockDrop::Split { zone, group } => {
                        self.place_new_group(panel, zone, group);
                    }
                    DockDrop::DocumentGroup(group) => {
                        let changed = self.place_document_in_group(panel, group);
                        if !changed {
                            cx.request_redraw();
                            return;
                        }
                        moved_across_docs = was_document;
                    }
                }
                if moved_across_docs {
                    self.emit_document_order(cx);
                }
                if was_floating {
                    self.queue_action(DockAction::Redock { panel });
                    self.emit_state(panel, DockPanelState::Docked, cx);
                }
                if let Some(message) = &self.on_layout_changed {
                    cx.emit(message());
                }
                cx.notify = Some(Notify::Layout);
            } else if let Some(entry) = self.entry(panel)
                && !entry.document
                && entry.floating.is_none()
            {
                // Released outside the host: it becomes a floating tool window where the
                // pointer was.
                let (width, height) = self
                    .panel_rect(panel, self.base.size(), &self.metrics)
                    .map_or((220, 240), |rect| (rect.width, rect.height));
                let body = Rect::new(
                    drag.point.x - drag.start.x,
                    drag.point.y - drag.start.y,
                    width,
                    height,
                );
                let rect = self.window_rect_for(body);
                self.float_user(panel, rect, cx);
            }
        } else if drag.close {
            self.close_user(panel, cx);
        } else if drag.pin {
            self.toggle_auto_hide(panel, cx);
        }
        cx.request_redraw();
    }

    pub(crate) fn dock_drag(&mut self, panel: WidgetId, event: DockEvent, cx: &mut EventCx<'_, M>) {
        let Some((closed, closable, pinnable)) = self
            .entry(panel)
            .map(|entry| (entry.closed, entry.closable, entry.pinnable))
        else {
            return;
        };
        if closed {
            return;
        }
        match event.kind {
            DockPointerKind::Enter => {
                if self.flyout == Some(panel) {
                    self.flyout_timer = None;
                    cx.stop_timer();
                }
            }
            DockPointerKind::Leave => {
                if self.flyout == Some(panel) {
                    self.schedule_flyout(FlyoutTimer::Hide, cx);
                }
            }
            DockPointerKind::Down => {
                self.activate_user(panel, cx);
                let mut close_hit = false;
                let mut pin_hit = false;
                if let Some(rect) = self.panel_rect(panel, self.base.size(), &self.metrics) {
                    let close = caption_close_rect(rect, &self.metrics);
                    let pin = caption_pin_rect(rect, &self.metrics);
                    close_hit = closable && close.contains(event.point);
                    pin_hit = pinnable && pin.contains(event.point);
                }
                if event.clicks >= 2 && !close_hit && !pin_hit {
                    let floating = self
                        .entry(panel)
                        .is_some_and(|entry| entry.floating.is_some());
                    let auto = self.entry(panel).is_some_and(|entry| entry.auto_hidden);
                    if floating {
                        self.emit_state(panel, DockPanelState::Docked, cx);
                        self.redock_panel(panel);
                        if let Some(message) = &self.on_layout_changed {
                            cx.emit(message());
                        }
                        cx.notify = Some(Notify::Layout);
                    } else if auto {
                        self.toggle_auto_hide(panel, cx);
                    } else if let Some(rect) =
                        self.panel_rect(panel, self.base.size(), &self.metrics)
                    {
                        self.float_user(panel, self.window_rect_for(rect), cx);
                    }
                    cx.request_redraw();
                    return;
                }
                self.start_drag(panel, event.point);
                self.drag.close = close_hit;
                self.drag.pin = pin_hit;
            }
            DockPointerKind::Move => self.update_drag(event.point, cx),
            DockPointerKind::Up => self.finish_drag(cx),
        }
    }

    /// A caption drag from a floating pane's own frame: `point` is already in host
    /// coordinates. The platform and the UI map it there (see `Ui::floating_dock_drag`).
    pub(crate) fn dock_external(
        &mut self,
        panel: WidgetId,
        kind: DockPointerKind,
        point: Point,
        cx: &mut EventCx<'_, M>,
    ) {
        match kind {
            DockPointerKind::Down => self.start_drag(panel, point),
            DockPointerKind::Move => self.update_drag(point, cx),
            DockPointerKind::Up => self.finish_drag(cx),
            _ => {}
        }
    }

    fn splitter_drag(&mut self, event: PointerEvent, cx: &mut EventCx<'_, M>) {
        match self.drag.split {
            Some(SplitId::Zone(zone)) => {
                let vertical = zone < 2;
                let delta = if vertical {
                    event.position.x - self.drag.split_start.x
                } else {
                    event.position.y - self.drag.split_start.y
                };
                let size = match zone {
                    0 | 2 => self.drag.split_size + delta,
                    _ => self.drag.split_size - delta,
                };
                let size = size.clamp(40, 10_000);
                if self.state.sizes[zone] != size {
                    self.state.sizes[zone] = size;
                    cx.notify = Some(Notify::Layout);
                }
                cx.request_redraw();
            }
            Some(SplitId::DocSplit) => {
                let geometry = self.geometry(self.base.size(), &self.metrics);
                let first = geometry.doc_groups[0].rect.width;
                let second = geometry.doc_groups[1].rect.width;
                let total = first + second;
                if total <= 0 {
                    return;
                }
                let delta = event.position.x - self.drag.split_start.x;
                let min = DOC_GROUP_MIN_WIDTH.min(total / 2).max(1);
                let new_first = (first + delta).clamp(min, (total - min).max(min));
                self.state.doc_groups[0].weight = new_first.max(1);
                self.state.doc_groups[1].weight = (total - new_first).max(1);
                cx.notify = Some(Notify::Layout);
                cx.request_redraw();
            }
            Some(SplitId::Group { zone, group }) => {
                let geometry = self.geometry(self.base.size(), &self.metrics);
                let groups = &geometry.groups[zone];
                let Some(index) = groups.iter().position(|geometry| geometry.group == group) else {
                    return;
                };
                let Some(next) = groups.get(index + 1) else {
                    return;
                };
                let vertical = zone < 2;
                let delta = if vertical {
                    event.position.y - self.drag.split_start.y
                } else {
                    event.position.x - self.drag.split_start.x
                };
                let first = if vertical {
                    groups[index].rect.height
                } else {
                    groups[index].rect.width
                };
                let second = if vertical {
                    next.rect.height
                } else {
                    next.rect.width
                };
                let total = first + second;
                let new_first = (first + delta).clamp(40, (total - 40).max(40));
                let (first_group, second_group) = (groups[index].group, next.group);
                self.state.zones[zone].groups[first_group].weight = new_first.max(1);
                self.state.zones[zone].groups[second_group].weight = (total - new_first).max(1);
                cx.notify = Some(Notify::Layout);
                cx.request_redraw();
            }
            None => {}
        }
    }
}

/// Whether `id` is `ancestor` or one of its descendants.
fn is_in_widget_subtree<M>(ui: &Ui<M>, mut id: WidgetId, ancestor: WidgetId) -> bool {
    loop {
        if id == ancestor {
            return true;
        }
        let Some(entry) = ui.widgets.get(id) else {
            return false;
        };
        match entry.parent {
            Some(parent) => id = parent,
            None => return false,
        }
    }
}

/// Whether `popup` was opened from the flyout `panel` (its owner is a descendant or one of
/// its menu levels is owned by one) or is anchored inside the flyout's rectangle.
fn popup_belongs_to_flyout<M>(
    ui: &Ui<M>,
    popup: PopupId,
    form: crate::app::FormId,
    host_rect: Rect,
    panel: WidgetId,
    flyout_rect: Rect,
) -> bool {
    let Some(mut current) = ui.popups.iter().find(|p| p.id == popup) else {
        return false;
    };
    let panel_form_rect = flyout_rect.translate(host_rect.origin());
    for _ in 0..32 {
        match current.owner {
            PopupOwner::Widget(owner) | PopupOwner::Hint(owner)
                if is_in_widget_subtree(ui, owner, panel) =>
            {
                return true;
            }
            PopupOwner::Menu(_) => {
                if let Some(owner) = ui.menu.as_ref().and_then(|mode| mode.owner)
                    && is_in_widget_subtree(ui, owner, panel)
                {
                    return true;
                }
            }
            _ => {}
        }
        match current.parent {
            Some(parent) => {
                let Some(next) = ui.popups.iter().find(|p| p.id == parent) else {
                    return false;
                };
                current = next;
            }
            None => {
                return current.form == form && panel_form_rect.contains(current.anchor.origin());
            }
        }
    }
    false
}

impl<M: Send + 'static> Ui<M> {
    /// Re-evaluates every dock host's auto-hide flyout against the current pointer target
    /// and keyboard focus. This keeps a flyout open while the pointer is over any child
    /// widget inside it or over a popup/menu opened from it, and starts the hide delay
    /// once the pointer has left the flyout and its tab. A click outside dismisses an open
    /// flyout immediately.
    pub(crate) fn sync_dock_flyouts(&mut self, clicked: bool) {
        if self.dock_hosts.is_empty() {
            return;
        }
        let hosts = self.dock_hosts.clone();
        for host_id in hosts {
            let hover = {
                let Some(entry) = self.widgets.get(host_id) else {
                    continue;
                };
                let Some(host) = downcast_ref::<M, DockHost<M>>(&*entry.widget) else {
                    continue;
                };
                if host.flyout.is_none() && host.flyout_timer.is_none() && host.auto_tabs.is_empty()
                {
                    continue;
                }
                let form = entry.form;
                let host_rect = entry.rect;
                let mut hover = FlyoutHover::default();
                if let Some(panel) = host.flyout
                    && let Some(focus) = self.forms.get(form).and_then(|f| f.focus)
                {
                    // Focus is independent of where the pointer is: leaving the window
                    // or hovering an unrelated popup does not release a focused flyout.
                    hover.focus = is_in_widget_subtree(self, focus, panel);
                }
                if let PointerTarget::Form {
                    form: pointer_form,
                    point,
                } = self.pointer_target
                    && pointer_form == form
                {
                    let local = point - host_rect.origin();
                    hover.tab = host
                        .auto_tabs
                        .iter()
                        .find(|tab| tab.rect.contains(local))
                        .map(|tab| tab.panel);
                    if host.flyout.is_some() {
                        hover.flyout = host.flyout_rect.contains(local);
                    }
                }
                if let Some(panel) = host.flyout
                    && let PointerTarget::Popup(popup) = self.pointer_target
                {
                    hover.popup = popup_belongs_to_flyout(
                        self,
                        popup,
                        form,
                        host_rect,
                        panel,
                        host.flyout_rect,
                    );
                }
                hover
            };
            self.with_widget(host_id, |widget, cx| {
                if let Some(host) = downcast_mut::<M, DockHost<M>>(widget)
                    && host.sync_flyout_hover(hover, clicked, cx)
                {
                    cx.notify = Some(Notify::Layout);
                }
            });
        }
    }
}

fn initial_layout(state: &DockState, active_group: Option<GroupId>) -> DockLayout {
    // Build the same shape as `DockHost::layout` without borrowing a host.
    let mut panels = Vec::new();
    let mut groups = Vec::new();
    for (zone, zone_state) in state.zones.iter().enumerate() {
        let side = zone_side(zone);
        for (group_index, group) in zone_state.groups.iter().enumerate() {
            if group.members.is_empty() {
                continue;
            }
            groups.push(DockGroupLayout {
                side,
                group: group_index as u32,
                weight: group.weight.max(1),
                active: active_group
                    == Some(GroupId {
                        zone,
                        group: group_index,
                    }),
            });
            for (order, id) in group.members.iter().enumerate() {
                if let Some(entry) = state.entries.iter().find(|entry| entry.id == *id) {
                    panels.push(DockPanelLayout {
                        id: entry.panel_id.clone(),
                        side,
                        document: false,
                        closed: false,
                        active: group.active == Some(*id),
                        order: order as u32,
                        group: group_index as u32,
                        floating: None,
                        auto_hidden: false,
                        pinned: false,
                    });
                }
            }
        }
    }
    for (group_index, group) in state.doc_groups.iter().enumerate() {
        for (order, id) in group.docs.iter().enumerate() {
            if let Some(entry) = state.entries.iter().find(|entry| entry.id == *id) {
                panels.push(DockPanelLayout {
                    id: entry.panel_id.clone(),
                    side: DockSide::Center,
                    document: true,
                    closed: false,
                    active: group.active == Some(*id),
                    order: order as u32,
                    group: group_index as u32,
                    floating: None,
                    auto_hidden: false,
                    pinned: entry.tab_pinned,
                });
            }
        }
    }
    if !state.doc_groups[1].docs.is_empty() {
        for group in 0..2 {
            groups.push(DockGroupLayout {
                side: DockSide::Center,
                group: group as u32,
                weight: state.doc_groups[group].weight.max(1),
                active: state.active_doc_group == group,
            });
        }
    }
    for entry in &state.entries {
        if entry.closed {
            panels.push(DockPanelLayout {
                id: entry.panel_id.clone(),
                side: entry.side,
                document: entry.document,
                closed: true,
                active: false,
                order: 0,
                group: 0,
                floating: entry.floating.map(DockRect::from),
                auto_hidden: entry.auto_hidden,
                pinned: entry.document && entry.tab_pinned,
            });
        }
    }
    DockLayout {
        panels,
        sizes: DockSizes {
            left: state.sizes[0],
            right: state.sizes[1],
            top: state.sizes[2],
            bottom: state.sizes[3],
        },
        groups,
    }
}

impl<M: 'static> Default for DockHost<M> {
    fn default() -> Self {
        Self::new()
    }
}

impl<M: 'static> Container for DockHost<M> {}

impl<M: 'static> WidgetImpl<M> for DockHost<M> {
    fn base(&self) -> &Base {
        &self.base
    }

    fn base_mut(&mut self) -> &mut Base {
        &mut self.base
    }

    fn accessible(&self) -> Accessible {
        Accessible {
            role: Role::DockHost,
            name: "Dock host".to_owned(),
            value: self.active_document_id().map(str::to_owned),
            checked: None,
            description: None,
        }
    }

    fn is_container(&self) -> bool {
        true
    }

    fn is_dock_host(&self) -> bool {
        true
    }

    fn hint_at_owned(
        &self,
        point: crate::geometry::Point,
        _font: Option<&Font>,
        _style: TextStyle,
        _metrics: &ThemeMetrics,
        _command_bar: CommandBarStyle,
    ) -> Option<String> {
        if let Some(tab) = self.tabs.iter().find(|tab| tab.rect.contains(point))
            && let Some(entry) = self.entry(tab.panel)
            && !entry.hint.is_empty()
        {
            return Some(entry.hint.clone());
        }
        if let Some(tab) = self.auto_tabs.iter().find(|tab| tab.rect.contains(point))
            && let Some(entry) = self.entry(tab.panel)
            && !entry.hint.is_empty()
        {
            return Some(entry.hint.clone());
        }
        None
    }

    fn tooltip_part_at(
        &self,
        point: crate::geometry::Point,
        _font: Option<&Font>,
        _style: TextStyle,
        _metrics: &ThemeMetrics,
        _command_bar: CommandBarStyle,
    ) -> Option<Rect> {
        if let Some(tab) = self.tabs.iter().find(|tab| tab.rect.contains(point)) {
            return Some(tab.rect);
        }
        if let Some(tab) = self.auto_tabs.iter().find(|tab| tab.rect.contains(point)) {
            return Some(tab.rect);
        }
        None
    }

    fn focusable(&self) -> bool {
        true
    }

    /// The dock host itself is not a Tab stop; Tab moves through its panes.
    fn default_tab_stop(&self) -> bool {
        false
    }

    /// Middle-click tab closing needs the middle button, which only "all buttons" widgets get.
    fn wants_all_buttons(&self) -> bool {
        self.middle_click_closes
    }

    fn wants(&self) -> crate::widget::Wants {
        crate::widget::Wants {
            keys_first: false,
            arrows: false,
            chars: false,
            all_keys: false,
            enter: false,
            tabs: false,
        }
    }

    fn custom_layout(
        &mut self,
        size: Size,
        children: &[WidgetId],
        font: Option<&Font>,
        style: TextStyle,
        metrics: &ThemeMetrics,
    ) -> Option<Vec<ChildPlacement>> {
        self.metrics = *metrics;
        self.ensure_active();
        if self.initial.is_none() && !self.state.entries.is_empty() {
            self.initial = Some(self.state.clone());
            self.initial_active = self.active_group;
        }
        self.rebuild_tabs(size, font, style, metrics);
        let geometry = self.geometry(size, metrics);
        let mut placements = vec![
            ChildPlacement {
                rect: Rect::default(),
                visible: false,
                active: false,
                document: false,
                pinned: false,
                tabbed: false,
                mdi: None,
            };
            children.len()
        ];
        for (index, child) in children.iter().enumerate() {
            let Some(entry) = self.entry(*child) else {
                continue;
            };
            if entry.closed || entry.hidden {
                continue;
            }
            if entry.floating.is_some() {
                // The pane lives in its own window; this form does not draw it.
                continue;
            }
            if entry.auto_hidden {
                if self.flyout == Some(*child) {
                    placements[index] = ChildPlacement {
                        rect: self.flyout_rect.inset(DOCK_FRAME),
                        visible: true,
                        active: true,
                        document: false,
                        pinned: false,
                        tabbed: false,
                        mdi: None,
                    };
                }
                continue;
            }
            if entry.document {
                let Some(doc_group) = self.state.doc_group_of(*child) else {
                    continue;
                };
                let active = self.state.doc_groups[doc_group].active == Some(*child);
                placements[index] = ChildPlacement {
                    rect: geometry.doc_groups[doc_group].content.inset(DOCK_FRAME),
                    visible: active,
                    active: false,
                    document: true,
                    pinned: false,
                    tabbed: false,
                    mdi: None,
                };
            } else if let Some(group) = self.group_of_panel(*child)
                && let Some(geometry_for_group) = geometry.groups[group.zone]
                    .iter()
                    .find(|geometry| geometry.group == group.group)
            {
                let active =
                    self.state.zones[group.zone].groups[group.group].active == Some(*child);
                placements[index] = ChildPlacement {
                    rect: geometry_for_group.content,
                    visible: active,
                    active: active && self.active_group == Some(group),
                    document: false,
                    pinned: true,
                    tabbed: self.group_visible_count(group.zone, group.group) > 1,
                    mdi: None,
                };
            }
        }
        Some(placements)
    }

    fn paint(&self, cx: &mut PaintCx<'_>) {
        let rect = cx.rect;
        let offset = rect.origin();
        let scheme = cx.scheme;
        cx.list().fill_rect(rect, scheme.button_face);
        let geometry = self.geometry(rect.size(), &self.metrics);
        if self.state.doc_count() == 0 {
            cx.list()
                .fill_rect(geometry.center.translate(offset), scheme.app_workspace);
        }
        for (zone, splitter) in geometry.splitters.iter().enumerate() {
            if splitter.is_empty() {
                continue;
            }
            paint_splitter(cx, splitter.translate(offset), zone < 2);
        }
        if !geometry.doc_splitter.is_empty() {
            paint_splitter(cx, geometry.doc_splitter.translate(offset), true);
        }
        for doc_group in 0..2 {
            if geometry.doc_groups[doc_group].tabs.is_empty() {
                continue;
            }
            let group_active = self.state.doc_groups[doc_group].active;
            let active_closable = group_active
                .and_then(|id| self.entry(id))
                .is_some_and(|entry| entry.closable);
            let strip = geometry.doc_groups[doc_group].tabs;
            paint_document_tabs(
                cx,
                &self.tabs,
                doc_group,
                group_active,
                offset,
                DocStrip {
                    rect: strip.translate(offset),
                    arrows: self.doc_arrows[doc_group].map(|rect| rect.translate(offset)),
                    close: self.doc_close[doc_group].map(|rect| rect.translate(offset)),
                    menu: self.doc_menu[doc_group].map(|rect| rect.translate(offset)),
                    overflow: self.doc_overflow[doc_group],
                    active_closable,
                },
            );
        }
        for zone in 0..4 {
            for group in &geometry.groups[zone] {
                if self.group_visible_count(zone, group.group) > 1 {
                    let band = group.tabs.translate(offset);
                    cx.list()
                        .fill_rect(band, tint(scheme.button_face, scheme.button_shadow, 48));
                    cx.list().fill_rect(
                        Rect::new(band.x, band.y, band.width, 1),
                        scheme.button_shadow,
                    );
                    paint_zone_tabs(
                        cx,
                        &self.tabs,
                        zone,
                        group.group,
                        self.state.zones[zone].groups[group.group].active,
                        offset,
                    );
                }
            }
            let strip = geometry.auto_strips[zone].translate(offset);
            if strip.is_empty() {
                continue;
            }
            cx.list()
                .fill_rect(strip, tint(scheme.button_face, scheme.button_shadow, 40));
            let edge = if zone < 2 {
                Rect::new(
                    if zone == 0 {
                        strip.right() - 1
                    } else {
                        strip.x
                    },
                    strip.y,
                    1,
                    strip.height,
                )
            } else {
                Rect::new(
                    strip.x,
                    if zone == 2 {
                        strip.bottom() - 1
                    } else {
                        strip.y
                    },
                    strip.width,
                    1,
                )
            };
            cx.list().fill_rect(edge, scheme.button_shadow);
        }
        for tab in &self.auto_tabs {
            paint_auto_tab(cx, tab, offset, self.flyout == Some(tab.panel));
        }
        // Visual Studio 6 / Office 2000 docked tool windows: every pinned panel carries a
        // 2 px classic raised frame around its whole rectangle (caption included) and the
        // document client area sits in a 2 px sunken client edge. Both sit below the
        // children (pinned panes are inset by `DOCK_FRAME`), so an open flyout child always
        // covers them. Only the flyout's own frame belongs in `paint_overlay`.
        for groups in &geometry.groups {
            for group in groups {
                let rect = group.rect.translate(offset);
                if !rect.is_empty() {
                    paint_raised_frame(cx, rect);
                }
            }
        }
        for doc_group in &geometry.doc_groups {
            let doc = doc_group.content.translate(offset);
            if !doc.is_empty() {
                cx.edge(doc, Edge::Sunken);
            }
        }
    }

    fn paint_overlay(&self, cx: &mut PaintCx<'_>) {
        let offset = cx.rect.origin();
        if self.flyout.is_some() && !self.flyout_rect.is_empty() {
            paint_raised_frame(cx, self.flyout_rect.translate(offset));
        }
        if !self.drag.active {
            return;
        }
        let Some(rect) = self.drag.target_rect else {
            return;
        };
        if rect.is_empty() {
            return;
        }
        let rect = rect.translate(cx.rect.origin());
        let highlight = cx.scheme.highlight;
        let fill = Color::new(highlight.r, highlight.g, highlight.b, 64);
        cx.list().fill_rect(rect, fill);
        // A two-pixel border shows exactly where the pane will land.
        for line in [
            Rect::new(rect.x, rect.y, rect.width, 2),
            Rect::new(rect.x, rect.bottom() - 2, rect.width, 2),
            Rect::new(rect.x, rect.y, 2, rect.height),
            Rect::new(rect.right() - 2, rect.y, 2, rect.height),
        ] {
            if !line.is_empty() {
                cx.list().fill_rect(line, highlight);
            }
        }
        // The center cross and four edge markers of the VS2002 drop guide.
        let arm = (rect.width.min(rect.height) / 6).clamp(6, 16);
        let mid = Point::new(rect.x + rect.width / 2, rect.y + rect.height / 2);
        cx.list()
            .fill_rect(Rect::new(mid.x - arm, mid.y - 1, 2 * arm, 2), highlight);
        cx.list()
            .fill_rect(Rect::new(mid.x - 1, mid.y - arm, 2, 2 * arm), highlight);
        for marker in [
            Point::new(mid.x, rect.y + 4),
            Point::new(mid.x, rect.bottom() - 11),
            Point::new(rect.x + 4, mid.y),
            Point::new(rect.right() - 11, mid.y),
        ] {
            if rect.contains(marker) {
                cx.list()
                    .fill_rect(Rect::new(marker.x - 3, marker.y - 3, 7, 7), highlight);
            }
        }
    }

    fn menu_command(&mut self, command: u64, cx: &mut EventCx<'_, M>) {
        if let Some(id) = self.doc_menu_commands.get(command as usize).copied()
            && self.entry(id).is_some_and(|entry| !entry.closed)
        {
            self.activate_user(id, cx);
            if cx.notify != Some(Notify::DockActivate) {
                cx.notify = Some(Notify::Layout);
            }
        }
    }

    fn pointer(&mut self, event: PointerEvent, cx: &mut EventCx<'_, M>) {
        let point = event.position;
        // A middle-click closes the tab under the pointer (VS2003+, opt-in).
        if event.button == MouseButton::Middle {
            if event.kind == PointerKind::Down
                && self.middle_click_closes
                && let Some(tab) = self.hit_tab(point)
                && self.entry(tab.panel).is_some_and(|entry| entry.closable)
            {
                self.close_user(tab.panel, cx);
            }
            return;
        }
        // Right-button events only open the app's tab menu; they must not activate or drag
        // the tab under the pointer.
        if event.button != MouseButton::Left {
            return;
        }
        match event.kind {
            PointerKind::Down => {
                let auto = self
                    .auto_tabs
                    .iter()
                    .find(|tab| tab.rect.contains(point))
                    .map(|tab| (tab.panel, tab.rect));
                if let Some((panel, _)) = auto {
                    if self.flyout == Some(panel) {
                        self.clear_flyout();
                    } else {
                        self.open_flyout(panel, cx);
                        self.activate_user(panel, cx);
                    }
                    if cx.notify != Some(Notify::DockActivate) {
                        cx.notify = Some(Notify::Layout);
                    }
                    return;
                }
                if self.flyout.is_some() && !self.flyout_rect.contains(point) {
                    self.clear_flyout();
                    cx.notify = Some(Notify::Layout);
                }
                let geometry = self.geometry(self.base.size(), &self.metrics);
                if let Some(zone) = (0..4).find(|zone| geometry.splitters[*zone].contains(point)) {
                    self.drag = Drag {
                        split: Some(SplitId::Zone(zone)),
                        split_start: point,
                        split_size: self.state.sizes[zone],
                        ..Drag::default()
                    };
                    return;
                }
                if let Some((zone, group)) = (0..4).find_map(|zone| {
                    geometry.groups[zone]
                        .iter()
                        .find(|group| group.splitter.contains(point))
                        .map(|group| (zone, group.group))
                }) {
                    self.drag = Drag {
                        split: Some(SplitId::Group { zone, group }),
                        split_start: point,
                        ..Drag::default()
                    };
                    return;
                }
                if !geometry.doc_splitter.is_empty() && geometry.doc_splitter.contains(point) {
                    self.drag = Drag {
                        split: Some(SplitId::DocSplit),
                        split_start: point,
                        ..Drag::default()
                    };
                    return;
                }
                for group in 0..2 {
                    if let Some(close) = self.doc_close[group]
                        && close.contains(point)
                    {
                        if let Some(id) = self.state.doc_groups[group].active
                            && self.entry(id).is_some_and(|entry| entry.closable)
                        {
                            self.close_user(id, cx);
                        }
                        return;
                    }
                    if let Some(menu) = self.doc_menu[group]
                        && menu.contains(point)
                    {
                        let mut popup = Menu::new();
                        let mut commands = Vec::new();
                        for id in self.state.all_docs() {
                            let Some(entry) = self.entry(id) else {
                                continue;
                            };
                            if entry.closed {
                                continue;
                            }
                            let doc_group = self.state.doc_group_of(id).unwrap_or(0);
                            popup = popup.item(
                                MenuItem::new(self.caption_for(entry))
                                    .checked(self.state.doc_groups[doc_group].active == Some(id))
                                    .command(commands.len() as u64),
                            );
                            commands.push(id);
                        }
                        if !commands.is_empty() {
                            self.doc_menu_commands = commands;
                            let strip = geometry.doc_groups[group].tabs;
                            let anchor = Rect::new(strip.right(), strip.bottom(), 0, 0);
                            cx.popup_widget_menu(
                                popup,
                                anchor,
                                crate::popup::Placement::BelowRight,
                            );
                        }
                        return;
                    }
                    if self.doc_overflow[group] {
                        for (index, arrow) in self.doc_arrows[group].iter().enumerate() {
                            if arrow.contains(point) {
                                if index == 0 {
                                    self.doc_first[group] = self.doc_first[group].saturating_sub(1);
                                } else {
                                    self.doc_first[group] += 1;
                                }
                                cx.notify = Some(Notify::Layout);
                                return;
                            }
                        }
                    }
                }
                if let Some(tab) = self.hit_tab(point) {
                    if let Some(pin) = tab.pin
                        && pin.contains(point)
                    {
                        let panel_id = self
                            .entry(tab.panel)
                            .filter(|entry| entry.tab_pinned)
                            .map(|entry| entry.panel_id.clone());
                        if let (Some(panel_id), Some(message)) =
                            (panel_id, self.on_tab_pin_clicked.as_ref())
                        {
                            cx.emit(message(&panel_id));
                        }
                        return;
                    }
                    if let Some(close) = tab.close
                        && close.contains(point)
                    {
                        self.close_user(tab.panel, cx);
                        return;
                    }
                    let double_document_tab = event.clicks >= 2
                        && tab.zone.is_none()
                        && self.on_tab_double_click.is_some();
                    let panel_id = if double_document_tab {
                        self.entry(tab.panel).map(|entry| entry.panel_id.clone())
                    } else {
                        None
                    };
                    self.activate_user(tab.panel, cx);
                    if let (Some(panel_id), Some(message)) =
                        (panel_id, self.on_tab_double_click.as_ref())
                    {
                        cx.emit(message(&panel_id));
                    }
                    self.start_drag(tab.panel, point);
                    if self.entry(tab.panel).is_some_and(|entry| entry.document) {
                        self.drag.reorder = true;
                        let group = self.state.doc_group_of(tab.panel).unwrap_or(0);
                        self.drag.reorder_group = group;
                        self.drag.reorder_origin = self.state.doc_groups[group]
                            .docs
                            .iter()
                            .position(|id| *id == tab.panel)
                            .unwrap_or(0);
                    }
                }
            }
            PointerKind::Move => {
                if self.drag.split.is_some() {
                    self.splitter_drag(event, cx);
                    return;
                }
                if self.drag.panel.is_some() {
                    self.update_drag(point, cx);
                    return;
                }
                if let Some(panel) = self
                    .auto_tabs
                    .iter()
                    .find(|tab| tab.rect.contains(point))
                    .map(|tab| tab.panel)
                {
                    if self.flyout == Some(panel) {
                        // Returning to the open pane's tab cancels a pending hide.
                        if self.flyout_timer == Some(FlyoutTimer::Hide) {
                            self.flyout_timer = None;
                            cx.stop_timer();
                        }
                    } else if self.flyout != Some(panel)
                        && self.flyout_timer != Some(FlyoutTimer::Show(panel))
                    {
                        self.schedule_flyout(FlyoutTimer::Show(panel), cx);
                    }
                } else if matches!(self.flyout_timer, Some(FlyoutTimer::Show(_))) {
                    self.flyout_timer = None;
                    cx.stop_timer();
                }
            }
            PointerKind::Leave => {
                if self.flyout.is_some() {
                    self.schedule_flyout(FlyoutTimer::Hide, cx);
                } else if matches!(self.flyout_timer, Some(FlyoutTimer::Show(_))) {
                    self.flyout_timer = None;
                    cx.stop_timer();
                }
            }
            PointerKind::Up => self.finish_drag(cx),
            _ => {}
        }
    }

    fn timer(&mut self, cx: &mut EventCx<'_, M>) {
        match self.flyout_timer.take() {
            Some(FlyoutTimer::Show(panel)) => {
                self.open_flyout(panel, cx);
                if self.flyout == Some(panel) {
                    cx.notify = Some(Notify::Layout);
                }
            }
            Some(FlyoutTimer::Hide) => {
                self.clear_flyout();
                cx.notify = Some(Notify::Layout);
            }
            None => {}
        }
    }

    fn dialog_key(&mut self, event: &KeyEvent, cx: &mut EventCx<'_, M>) -> bool {
        let m = event.modifiers;
        if !event.pressed {
            if event.key == Key::Control {
                self.doc_cycle = None;
            }
            return false;
        }
        if event.key == Key::Escape && self.drag.reorder {
            // Cancel a tab reorder and put the document back where it started.
            let drag = std::mem::take(&mut self.drag);
            if let Some(panel) = drag.panel
                && let Some(group) = self.state.doc_group_of(panel)
                && let Some(from) = self.state.doc_groups[group]
                    .docs
                    .iter()
                    .position(|id| *id == panel)
            {
                self.state.doc_groups[group].docs.remove(from);
                let at = drag
                    .reorder_origin
                    .min(self.state.doc_groups[group].docs.len());
                self.state.doc_groups[group].docs.insert(at, panel);
                self.state.doc_groups[group].active = Some(panel);
                self.state.active_doc = Some(panel);
                self.state.active_doc_group = group;
            }
            cx.notify = Some(Notify::Layout);
            return true;
        }
        if event.key == Key::Escape && self.flyout.is_some() {
            self.clear_flyout();
            cx.notify = Some(Notify::Layout);
            return true;
        }
        // Command+F4 (Ctrl+F4 on Windows and Linux) closes the active document.
        if event.key == Key::F(4) && m.command() && !m.alt && !m.shift {
            if let Some(id) = self.state.active_doc {
                self.close_user(id, cx);
            }
            return true;
        }
        // Ctrl+Tab and Ctrl+Shift+Tab walk the document list in most-recently-used order;
        // VS2002 cycles panes with F6 and Command+F6 (Ctrl+F6 elsewhere) cycles the documents
        // too. Ctrl+Tab stays Ctrl on macOS because Command+Tab switches applications.
        let document_cycle =
            (event.key == Key::Tab && m.ctrl) || (event.key == Key::F(6) && m.command());
        if document_cycle && !m.alt && self.state.doc_count() > 0 {
            let Some(id) = self.advance_document_cycle(!m.shift) else {
                return false;
            };
            if let Some(entry) = self.entry(id)
                && let Some(message) = &self.on_activate
            {
                let id = entry.panel_id.clone();
                cx.emit(message(&id));
            }
            cx.notify = Some(Notify::DockActivate);
            return true;
        }
        if event.key == Key::F(6) && !m.command() && !m.ctrl && !m.alt {
            self.cycle_pane(m.shift, cx);
            return true;
        }
        false
    }

    fn cursor(&self, point: Point) -> crate::widget::Cursor {
        let geometry = self.geometry(self.base.size(), &self.metrics);
        for (zone, splitter) in geometry.splitters.iter().enumerate() {
            if splitter.contains(point) {
                return if zone < 2 {
                    crate::widget::Cursor::ResizeHorizontal
                } else {
                    crate::widget::Cursor::ResizeVertical
                };
            }
        }
        for (zone, groups) in geometry.groups.iter().enumerate() {
            if groups.iter().any(|group| group.splitter.contains(point)) {
                return if zone < 2 {
                    crate::widget::Cursor::ResizeVertical
                } else {
                    crate::widget::Cursor::ResizeHorizontal
                };
            }
        }
        if !geometry.doc_splitter.is_empty() && geometry.doc_splitter.contains(point) {
            return crate::widget::Cursor::ResizeHorizontal;
        }
        crate::widget::Cursor::Arrow
    }
}

impl<M: 'static> Widget<M> for DockHost<M> {}

/// `a` moved toward `b` by `amount`/255, for the slightly darker tab strips.
fn tint(a: Color, b: Color, amount: u32) -> Color {
    let mix =
        |x: u8, y: u8| ((u32::from(x) * (255 - amount) + u32::from(y) * amount + 127) / 255) as u8;
    Color::new(mix(a.r, b.r), mix(a.g, b.g), mix(a.b, b.b), a.a)
}

/// Space between a tab caption and its badge.
const BADGE_GAP: i32 = 4;
/// Horizontal padding inside a badge box.
const BADGE_H_PAD: i32 = 3;
/// Most text width a count badge shows before falling back to `99+`.
const BADGE_MAX_TEXT_WIDTH: i32 = 28;

fn badge_style(style: TextStyle) -> TextStyle {
    TextStyle {
        size: style.size.saturating_sub(1).max(7),
        ..style
    }
}

fn badge_display_text(font: Option<&Font>, style: TextStyle, badge: &DockBadge) -> String {
    let text = badge.text();
    if text.chars().all(|ch| ch.is_ascii_digit())
        && text.parse::<u64>().is_ok_and(|count| count > 99)
        && measure(font, text, badge_style(style)).width > BADGE_MAX_TEXT_WIDTH
    {
        return "99+".to_owned();
    }
    text.to_owned()
}

fn badge_size(font: Option<&Font>, style: TextStyle, badge: &DockBadge) -> Size {
    let style = badge_style(style);
    let text = badge_display_text(font, style, badge);
    let text_size = measure(font, &text, style);
    Size::new(
        text_size.width + 2 * BADGE_H_PAD,
        text_size.height.max(measure(font, "Xg", style).height) + 2,
    )
}

fn paint_badge(cx: &mut PaintCx<'_>, badge: &DockBadge, at: Point, style: TextStyle) -> Size {
    let scheme = cx.scheme;
    let style = badge_style(style);
    let text = badge_display_text(cx.text.font, style, badge);
    let text_size = cx.measure(&text, style);
    let height = text_size.height.max(cx.measure("Xg", style).height) + 2;
    let rect = Rect::new(at.x, at.y, text_size.width + 2 * BADGE_H_PAD, height);
    let (fill, border, ink) = match badge.badge_kind() {
        BadgeKind::Neutral => (
            tint(scheme.button_face, scheme.button_shadow, 28),
            scheme.button_shadow,
            scheme.button_text,
        ),
        BadgeKind::Error => (
            tint(scheme.window, scheme.error_text, 24),
            scheme.error_text,
            scheme.error_text,
        ),
        BadgeKind::Warning => {
            let border = scheme.warning;
            (tint(scheme.window, border, 28), border, scheme.warning_text)
        }
    };
    // A small rounded box: one-pixel inset corners over a solid center.
    let list = cx.list();
    if rect.width <= 2 || rect.height <= 2 {
        return Size::new(0, 0);
    }
    list.fill_rect(
        Rect::new(rect.x + 1, rect.y, rect.width - 2, rect.height),
        fill,
    );
    list.fill_rect(
        Rect::new(rect.x, rect.y + 1, rect.width, (rect.height - 2).max(0)),
        fill,
    );
    list.fill_rect(Rect::new(rect.x + 1, rect.y, rect.width - 2, 1), border);
    list.fill_rect(
        Rect::new(rect.x + 1, rect.bottom() - 1, rect.width - 2, 1),
        border,
    );
    list.fill_rect(
        Rect::new(rect.x, rect.y + 1, 1, (rect.height - 2).max(0)),
        border,
    );
    list.fill_rect(
        Rect::new(rect.right() - 1, rect.y + 1, 1, (rect.height - 2).max(0)),
        border,
    );
    cx.text(
        Point::new(
            rect.x + BADGE_H_PAD,
            rect.y + (rect.height - text_size.height) / 2,
        ),
        &text,
        ink,
        style,
        None,
    );
    rect.size()
}

fn paint_raised_frame(cx: &mut PaintCx<'_>, rect: Rect) {
    use crate::theme::classic::ring;
    if rect.width < 2 || rect.height < 2 {
        return;
    }
    let scheme = cx.scheme;
    // Win32 `EDGE_RAISED`: white btnHighlight top-left outer, 3DDkShadow bottom-right
    // outer, btnLight top-left inner and btnShadow bottom-right inner (the same ring pair
    // as classic push buttons).
    ring(
        cx.list(),
        rect,
        [scheme.button_highlight, scheme.button_dark_shadow],
    );
    ring(
        cx.list(),
        rect.inset(1),
        [scheme.button_light, scheme.button_shadow],
    );
}

fn paint_splitter(cx: &mut PaintCx<'_>, rect: Rect, _vertical: bool) {
    // A flat button-face gap, with no divider line: the 3D frames of the adjoining panes
    // provide the visual separation (VS6 / Office 2000 docked panes).
    let face = cx.scheme.button_face;
    cx.list().fill_rect(rect, face);
}

/// The side of a document tab's little close glyph.
fn doc_tab_close_size(metrics: &ThemeMetrics) -> i32 {
    (metrics.tab_height.clamp(12, 28) - 6).clamp(8, 12)
}

fn paint_document_tabs(
    cx: &mut PaintCx<'_>,
    tabs: &[TabHit],
    group: usize,
    active: Option<WidgetId>,
    origin: Point,
    strip: DocStrip,
) {
    let scheme = cx.scheme;
    let style = cx.ui_style();
    cx.list().fill_rect(strip.rect, scheme.button_face);
    cx.list().fill_rect(
        Rect::new(
            strip.rect.x,
            strip.rect.bottom().saturating_sub(1),
            strip.rect.width,
            1,
        ),
        scheme.button_shadow,
    );
    let mut docs = tabs
        .iter()
        .filter(|tab| tab.zone.is_none() && tab.group == Some(group))
        .peekable();
    while let Some(tab) = docs.next() {
        let last_tab = docs.peek().is_none();
        let rect = tab.rect.translate(origin);
        if rect.is_empty() {
            continue;
        }
        let selected = active == Some(tab.panel);
        let title = crate::text::parse_mnemonic(&tab.title).0;
        let tab_style = TextStyle {
            italic: tab.preview,
            ..style
        };
        let close = tab.close.map(|rect| rect.translate(origin));
        let pin = tab.pin.map(|rect| rect.translate(origin));
        let text_right = pin
            .or(close)
            .map_or(rect.right(), |glyph_rect| glyph_rect.x);
        let text_left = rect.x;
        let badge_part = tab.badge.as_ref().map_or(0, |badge| {
            BADGE_GAP + badge_size(cx.text.font, style, badge).width
        });
        let title_room = ((text_right - text_left) - badge_part).max(0);
        let title = crate::text::ellipsize(cx.text.font, &title, title_room, tab_style);
        let size = cx.measure(&title, tab_style);
        let content_width = size.width + badge_part;
        let text_x = text_left + ((text_right - text_left).max(content_width) - content_width) / 2;
        if selected {
            // The active tab rises two pixels, joins the pane below and gets the dark
            // one-pixel outline real VS2002 document tabs have.
            let raised = Rect::new(rect.x, rect.y - 2, rect.width, rect.height + 2);
            cx.list().fill_rect(raised, scheme.button_light);
            cx.list().fill_rect(
                Rect::new(raised.x, raised.y, raised.width, 1),
                scheme.button_highlight,
            );
            cx.list().fill_rect(
                Rect::new(raised.x, raised.y, 1, raised.height),
                scheme.button_dark_shadow,
            );
            cx.list().fill_rect(
                Rect::new(raised.right() - 1, raised.y, 1, raised.height),
                scheme.button_dark_shadow,
            );
            cx.list().fill_rect(
                Rect::new(raised.x, raised.bottom() - 1, raised.width, 1),
                scheme.button_dark_shadow,
            );
            cx.text(
                Point::new(text_x, raised.y + 3),
                &title,
                scheme.button_text,
                tab_style,
                None,
            );
            if let Some(badge) = &tab.badge {
                let badge_size = badge_size(cx.text.font, style, badge);
                let _ = paint_badge(
                    cx,
                    badge,
                    Point::new(
                        text_x + size.width + BADGE_GAP,
                        raised.y + (raised.height - badge_size.height) / 2,
                    ),
                    style,
                );
            }
        } else {
            // Inactive tabs keep normal (not disabled) text on the flat strip face; only
            // genuinely disabled controls use gray_text. The separator belongs between
            // tabs, never after the last one.
            cx.text(
                Point::new(text_x, rect.y + 3),
                &title,
                scheme.button_text,
                tab_style,
                None,
            );
            if let Some(badge) = &tab.badge {
                let badge_size = badge_size(cx.text.font, style, badge);
                let _ = paint_badge(
                    cx,
                    badge,
                    Point::new(
                        text_x + size.width + BADGE_GAP,
                        rect.y + (rect.height - badge_size.height) / 2,
                    ),
                    style,
                );
            }
            if !last_tab {
                cx.list().fill_rect(
                    Rect::new(
                        rect.right() - 1,
                        rect.y + 3,
                        1,
                        rect.height.saturating_sub(6),
                    ),
                    scheme.button_shadow,
                );
            }
        }
        if let Some(pin) = pin {
            paint_pin_glyph(cx, pin, scheme.button_text, true);
        }
        if let Some(close) = close {
            paint_close_glyph(cx, close, scheme.button_text);
        }
    }
    // Two scroll arrows, the "Active Files" drop-down and one close button at the right.
    let enabled = if strip.overflow {
        scheme.button_text
    } else {
        scheme.gray_text
    };
    for (index, rect) in strip.arrows.iter().enumerate() {
        paint_document_arrow(cx, *rect, index == 0, enabled);
    }
    if let Some(menu) = strip.menu {
        paint_document_down(cx, menu, scheme.button_text);
    }
    if let Some(close) = strip.close {
        if strip.active_closable {
            paint_caption_button(cx, close, false);
            paint_close_glyph(cx, close, scheme.button_text);
        } else {
            cx.list().fill_rect(close, scheme.button_face);
            cx.edge(close, Edge::RaisedThin);
            paint_close_glyph(cx, close, scheme.gray_text);
        }
    }
}

fn paint_document_arrow(cx: &mut PaintCx<'_>, rect: Rect, left: bool, color: Color) {
    const LEFT: [&str; 7] = [
        "...#.", "..##.", ".###.", "####.", ".###.", "..##.", "...#.",
    ];
    const RIGHT: [&str; 7] = [
        ".#...", ".##..", ".###.", ".####", ".###.", ".##..", ".#...",
    ];
    let rows = if left { &LEFT } else { &RIGHT };
    let origin = Point::new(
        rect.x + (rect.width - 5) / 2,
        rect.y + (rect.height - 7) / 2,
    );
    cx.list().pattern(origin, rows, color);
}

/// The small down triangle of the "Active Files" drop-down.
fn paint_document_down(cx: &mut PaintCx<'_>, rect: Rect, color: Color) {
    const DOWN: [&str; 4] = ["#######", ".#####.", "..###..", "...#..."];
    let origin = Point::new(
        rect.x + (rect.width - 7) / 2,
        rect.y + (rect.height - 4) / 2,
    );
    cx.list().pattern(origin, &DOWN, color);
}

fn paint_auto_tab(cx: &mut PaintCx<'_>, tab: &AutoTab, origin: Point, active: bool) {
    const ICON: [&str; 8] = [
        "########", "#......#", "#.####.#", "#......#", "#.####.#", "#......#", "#......#",
        "########",
    ];
    let scheme = cx.scheme;
    let style = cx.ui_style();
    let rect = tab.rect.translate(origin);
    if rect.is_empty() {
        return;
    }
    cx.list().push_clip(rect);
    if active {
        cx.list().fill_rect(rect, scheme.button_face);
        cx.list().fill_rect(
            Rect::new(rect.x, rect.y, rect.width, 1),
            scheme.button_highlight,
        );
    } else {
        cx.list()
            .fill_rect(rect, tint(scheme.button_face, scheme.button_shadow, 40));
        cx.list().fill_rect(
            Rect::new(rect.right() - 1, rect.y, 1, rect.height),
            scheme.button_highlight,
        );
    }
    let title = crate::text::parse_mnemonic(&tab.title).0;
    let vertical = tab.side < 2;
    let icon = Rect::new(
        if vertical {
            rect.x + (rect.width - AUTO_ICON_SIZE) / 2
        } else {
            rect.x + AUTO_HORIZONTAL_PAD_LEFT
        },
        if vertical {
            rect.y + AUTO_VERTICAL_PAD_TOP
        } else {
            rect.y + (rect.height - AUTO_ICON_SIZE) / 2
        },
        AUTO_ICON_SIZE,
        AUTO_ICON_SIZE,
    );
    cx.list().pattern(icon.origin(), &ICON, scheme.button_text);
    let font = cx.text.fonts.get(style.role);
    let badge_box = tab
        .badge
        .as_ref()
        .map(|badge| badge_size(font, style, badge));
    if vertical {
        // Text rotated a quarter turn clockwise, so it reads top-to-bottom on both the
        // left and right strips. The block's thickness is one line; center it in the tab.
        let badge_space = badge_box.map_or(0, |size| BADGE_GAP + size.height);
        let room = (rect.height - AUTO_VERTICAL_EXTRA - badge_space).max(0);
        let title = crate::text::ellipsize(font, &title, room, style);
        let size = cx.measure_rotated(&title, style, TextRotation::Cw90);
        let x = rect.x + (rect.width - size.width).max(0) / 2;
        cx.text_rotated(
            Point::new(x, icon.bottom() + AUTO_VERTICAL_GAP),
            &title,
            scheme.button_text,
            style,
            TextRotation::Cw90,
        );
        if let (Some(badge), Some(badge_box)) = (&tab.badge, badge_box) {
            let at = Point::new(
                rect.x + (rect.width - badge_box.width).max(0) / 2,
                rect.bottom() - badge_box.height - AUTO_VERTICAL_PAD_BOTTOM,
            );
            let _ = paint_badge(cx, badge, at, style);
        }
    } else {
        let badge_space = badge_box.map_or(0, |size| BADGE_GAP + size.width);
        let text_area = Rect::new(
            icon.right() + AUTO_HORIZONTAL_GAP,
            rect.y,
            (rect.right()
                - icon.right()
                - AUTO_HORIZONTAL_GAP
                - AUTO_HORIZONTAL_PAD_RIGHT
                - badge_space)
                .max(0),
            rect.height,
        );
        let title = crate::text::ellipsize(font, &title, text_area.width, style);
        let size = cx.measure(&title, style);
        cx.list().push_clip(text_area);
        cx.text(
            Point::new(
                text_area.x,
                text_area.y + (text_area.height - size.height) / 2,
            ),
            &title,
            scheme.button_text,
            style,
            None,
        );
        cx.list().pop_clip();
        if let (Some(badge), Some(badge_box)) = (&tab.badge, badge_box) {
            let at = Point::new(
                text_area.right() + BADGE_GAP,
                rect.y + (rect.height - badge_box.height) / 2,
            );
            cx.list().push_clip(rect);
            let _ = paint_badge(cx, badge, at, style);
            cx.list().pop_clip();
        }
    }
    cx.list().pop_clip();
}

/// Fits a zone tab caption into `width`. Wide captions ellipsize with dots;
/// below about 24 px show the leading letters without dots so a very narrow
/// dock strip still reads as the first letter of each tab.
fn fit_tab_title<'t>(
    font: Option<&Font>,
    text: &'t str,
    width: i32,
    style: TextStyle,
) -> std::borrow::Cow<'t, str> {
    if measure(font, text, style).width <= width {
        return std::borrow::Cow::Borrowed(text);
    }
    if width < 24 {
        let mut fitted = String::new();
        let mut used = 0;
        for ch in text.chars() {
            let mut buf = [0u8; 4];
            let ch_text = ch.encode_utf8(&mut buf);
            let w = measure(font, ch_text, style).width;
            if used + w > width {
                if fitted.is_empty() && width > 0 {
                    fitted.push(ch);
                }
                break;
            }
            used += w;
            fitted.push(ch);
        }
        return std::borrow::Cow::Owned(fitted);
    }
    crate::text::ellipsize(font, text, width, style)
}

fn paint_zone_tabs(
    cx: &mut PaintCx<'_>,
    tabs: &[TabHit],
    zone: usize,
    group: usize,
    active: Option<WidgetId>,
    origin: Point,
) {
    let scheme = cx.scheme;
    let style = cx.ui_style();
    let metrics = *cx.metrics();
    let tab_height = metrics.tab_height.clamp(14, 28);
    let mut group_tabs = tabs
        .iter()
        .filter(|tab| tab.zone == Some(zone) && tab.group == Some(group))
        .peekable();
    while let Some(tab) = group_tabs.next() {
        let last_tab = group_tabs.peek().is_none();
        let rect = tab.rect.translate(origin);
        let selected = active == Some(tab.panel);
        let title = crate::text::parse_mnemonic(&tab.title).0;
        let tab_style = if tab.preview {
            TextStyle {
                italic: true,
                ..style
            }
        } else {
            style
        };
        let badge_part = tab.badge.as_ref().map_or(0, |badge| {
            BADGE_GAP + badge_size(cx.text.font, style, badge).width
        });
        let title_room = (rect.width - 2 * metrics.tab_pad - badge_part).max(0);
        let title = fit_tab_title(cx.text.font, &title, title_room, tab_style);
        let size = cx.measure(&title, tab_style);
        let text_x = rect.x + metrics.tab_pad;
        let text_y = rect.y + (tab_height - size.height) / 2;
        let badge_x = rect.x + metrics.tab_pad + title_room + BADGE_GAP;
        if selected {
            // The active tab is face-colored, rises into the pane above and has the dark
            // left/bottom/right outline of a VS2002 tool tab.
            let raised = Rect::new(rect.x, rect.y - 2, rect.width, rect.height + 2);
            cx.list().fill_rect(raised, scheme.button_face);
            cx.list().fill_rect(
                Rect::new(raised.x, raised.y, raised.width, 1),
                scheme.button_highlight,
            );
            cx.list().fill_rect(
                Rect::new(raised.x, raised.y, 1, raised.height),
                scheme.button_dark_shadow,
            );
            cx.list().fill_rect(
                Rect::new(raised.right() - 1, raised.y, 1, raised.height),
                scheme.button_dark_shadow,
            );
            cx.list().fill_rect(
                Rect::new(raised.x, raised.bottom() - 1, raised.width, 1),
                scheme.button_dark_shadow,
            );
            cx.list().push_clip(raised);
            cx.text(
                Point::new(text_x, text_y),
                &title,
                scheme.button_text,
                tab_style,
                None,
            );
            if let Some(badge) = &tab.badge {
                let badge_size = badge_size(cx.text.font, style, badge);
                let _ = paint_badge(
                    cx,
                    badge,
                    Point::new(badge_x, raised.y + (raised.height - badge_size.height) / 2),
                    style,
                );
            }
            cx.list().pop_clip();
        } else {
            cx.text(
                Point::new(text_x, text_y),
                &title,
                scheme.button_text,
                tab_style,
                None,
            );
            if let Some(badge) = &tab.badge {
                let badge_size = badge_size(cx.text.font, style, badge);
                let _ = paint_badge(
                    cx,
                    badge,
                    Point::new(badge_x, rect.y + (tab_height - badge_size.height) / 2),
                    style,
                );
            }
            if !last_tab {
                cx.list().fill_rect(
                    Rect::new(
                        rect.right() - 1,
                        rect.y + 3,
                        1,
                        tab_height.saturating_sub(6),
                    ),
                    scheme.button_shadow,
                );
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn layout_round_trips_through_ron() {
        let layout = DockLayout {
            panels: vec![DockPanelLayout {
                id: "inspector".to_owned(),
                side: DockSide::Left,
                document: false,
                closed: false,
                active: true,
                order: 0,
                group: 0,
                floating: None,
                auto_hidden: false,
                pinned: false,
            }],
            sizes: DockSizes::default(),
            groups: Vec::new(),
        };
        let text = layout.save();
        assert_eq!(DockLayout::load(&text).expect("the RON loads"), layout);
    }

    #[test]
    fn unknown_fields_are_rejected() {
        let error = DockLayout::load(
            "(panels: [], sizes: (left: 1, right: 2, top: 3, bottom: 4, extra: 5))",
        )
        .unwrap_err();
        assert!(error.to_string().contains("dock layout"));
        assert_eq!(error.kind(), crate::ErrorKind::Layout);
    }

    #[test]
    fn narrow_tab_titles_keep_their_first_letters_without_dots() {
        let font = Font::from_bytes(include_bytes!(
            "../../../../assets/fonts/wine-ms-sans-serif.bvf"
        ))
        .expect("the bundled font is valid");
        let font = Some(&font);
        let style = TextStyle::default();
        let full = fit_tab_title(font, "Problems", 1000, style);
        assert_eq!(full, "Problems");
        let wide = fit_tab_title(font, "Problems", 40, style);
        assert!(wide.ends_with("..."), "wide squeeze ellipsizes: {wide:?}");
        let narrow = fit_tab_title(font, "Problems", 18, style);
        assert!(
            narrow.starts_with('P') && !narrow.contains('.') && !narrow.contains('\u{2026}'),
            "narrow tab shows its first letters without dots: {narrow:?}"
        );
        assert!(
            measure(font, &narrow, style).width <= 18,
            "narrow title still fits its text area: {narrow:?}"
        );
    }
}
