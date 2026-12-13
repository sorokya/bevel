//! Docking (DESIGN.md §5.3): a [`DockHost`] fills a form's client area with tool-window
//! zones around a central document area. [`DockPanel`]s dock to an edge, share a zone as
//! bottom tabs, or open as document tabs. Dragging a caption or tab shows the library's drop
//! guides; [`DockLayout`] saves and restores the arrangement as RON.
//!
//! Phase 1 is the in-window part: zones, splitters, tabs, documents and drag-to-dock. Floating
//! native/virtual windows and auto-hide flyouts follow (see `docs/milestones/M5.md`).

use serde::{Deserialize, Serialize};

use crate::{
    color::Color,
    geometry::{Point, Rect, Size},
    input::{Key, KeyEvent},
    paint::PaintCx,
    text::{Font, TextStyle, measure},
    theme::{Edge, ThemeMetrics},
    widget::{
        Accessible, Base, ChildPlacement, Container, EventCx, Notify, PointerEvent, PointerKind,
        Role, Widget, WidgetId, common_widget_methods, sealed::WidgetImpl,
    },
};

/// Which edge of the dock host a panel docks to. `Centre` makes it a document; `Tabbed`
/// joins the target panel's group; `Float` is phase 2.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum DockSide {
    #[default]
    Left,
    Right,
    Top,
    Bottom,
    Centre,
    /// Join the target panel's tabbed group.
    Tabbed,
    /// Float as its own window (phase 2; the programmatic call is a no-op for now).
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

/// How a dragged panel was dropped.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum DockDrop {
    Side(DockSide),
    Document,
}

/// A panel caption or tab pointer event, sent to the dock host.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[doc(hidden)]
pub struct DockEvent {
    pub kind: DockPointerKind,
    pub point: Point,
}

/// The part of a caption or tab drag the UI forwards to the host.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[doc(hidden)]
pub enum DockPointerKind {
    Down,
    Move,
    Up,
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
    /// Set by the host while it lays the panel out: the active caption colour.
    active: bool,
    /// The host's pin state; the pushpin points down when pinned, left when not.
    pinned: bool,
    /// The user pressed the caption; keep sending moves even outside it.
    dragging: bool,
}

impl DockPanel {
    /// A tool window titled `title`; its stable layout id defaults to the title.
    pub fn new(title: impl Into<String>) -> Self {
        let title = title.into();
        Self {
            base: Base::with_size(220, 240),
            panel_id: title.clone(),
            title,
            closable: true,
            pinnable: true,
            document: false,
            active: false,
            pinned: false,
            dragging: false,
        }
    }

    /// The stable id used by [`DockLayout`] and the callbacks.
    pub fn id(mut self, id: impl Into<String>) -> Self {
        self.panel_id = id.into();
        self
    }

    pub fn closable(mut self, closable: bool) -> Self {
        self.closable = closable;
        self
    }

    pub fn pinnable(mut self, pinnable: bool) -> Self {
        self.pinnable = pinnable;
        self
    }

    /// Makes it a document pane: a tab in the central group, without a tool caption.
    pub fn document(mut self, document: bool) -> Self {
        self.document = document;
        self
    }

    pub fn title(&self) -> &str {
        &self.title
    }

    pub fn panel_id(&self) -> &str {
        &self.panel_id
    }

    pub fn set_title(&mut self, title: impl Into<String>) {
        self.title = title.into();
    }

    pub fn set_closable(&mut self, closable: bool) {
        self.closable = closable;
    }

    pub fn set_pinnable(&mut self, pinnable: bool) {
        self.pinnable = pinnable;
    }

    pub fn is_document(&self) -> bool {
        self.document
    }

    pub fn is_closable(&self) -> bool {
        self.closable
    }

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
    let centre = Point::new(rect.x + rect.width / 2, rect.y + rect.height / 2);
    let mut pixel = |x: i32, y: i32, width: i32, height: i32| {
        let r = Rect::new(x, y, width, height);
        if rect.contains(Point::new(x, y)) {
            cx.list().fill_rect(r, color);
        }
    };
    if pinned {
        // Head at the top, a short body and a needle pointing down.
        pixel(centre.x - 3, centre.y - 5, 7, 2);
        pixel(centre.x - 1, centre.y - 3, 3, 4);
        pixel(centre.x - 2, centre.y, 5, 1);
        pixel(centre.x, centre.y + 1, 1, 4);
    } else {
        // Head at the right, a short body and a needle pointing left.
        pixel(centre.x + 2, centre.y - 3, 2, 7);
        pixel(centre.x - 1, centre.y - 1, 4, 3);
        pixel(centre.x - 1, centre.y - 2, 1, 5);
        pixel(centre.x - 5, centre.y, 4, 1);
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
        Accessible {
            role: Role::DockPanel,
            name: self.title.clone(),
            value: None,
            checked: None,
        }
    }

    fn is_container(&self) -> bool {
        true
    }

    fn set_dock_hint(&mut self, active: bool, document: bool, pinned: bool) {
        self.active = active;
        self.document = document;
        self.pinned = pinned;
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
        // Active tool captions use the theme's caption colours (a left-to-right ramp, the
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
        let size = cx.measure(&text, cx.ui_style());
        cx.list().push_clip(text_area);
        let y = text_area.y + (text_area.height - size.height) / 2;
        cx.caption_text(
            Point::new(text_area.x, y),
            &text,
            text_color,
            self.base.enabled,
            None,
        );
        cx.list().pop_clip();
    }

    fn pointer(&mut self, event: PointerEvent, cx: &mut EventCx<'_, M>) {
        if self.document {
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
        }));
    }
}

impl<M: 'static> Widget<M> for DockPanel {}

/// Where a paper's docked panes and documents sit, in host coordinates. Recomputed from the
/// host's size, its zone sizes and the members in each group.
#[derive(Debug, Clone, Copy, Default)]
struct Geometry {
    zones: [Rect; 4],
    contents: [Rect; 4],
    zone_tabs: [Rect; 4],
    splitters: [Rect; 4],
    centre: Rect,
    doc_tabs: Rect,
    doc_content: Rect,
}

#[derive(Debug, Clone)]
struct Entry {
    id: WidgetId,
    panel_id: String,
    title: String,
    side: DockSide,
    document: bool,
    closed: bool,
    closable: bool,
    pinnable: bool,
    pinned: bool,
    order: u32,
}

#[derive(Debug, Clone, Default)]
struct Zone {
    members: Vec<WidgetId>,
    active: Option<WidgetId>,
}

#[derive(Debug, Clone)]
struct DockState {
    entries: Vec<Entry>,
    zones: [Zone; 4],
    docs: Vec<WidgetId>,
    active_doc: Option<WidgetId>,
    sizes: [i32; 4],
}

impl Default for DockState {
    fn default() -> Self {
        Self {
            entries: Vec::new(),
            zones: std::array::from_fn(|_| Zone::default()),
            docs: Vec::new(),
            active_doc: None,
            sizes: [220, 220, 160, 160],
        }
    }
}

#[derive(Debug, Clone, Copy, Default)]
struct Drag {
    panel: Option<WidgetId>,
    start: Point,
    active: bool,
    target: Option<DockDrop>,
    target_rect: Option<Rect>,
    split: Option<usize>,
    split_start: Point,
    split_size: i32,
    close: bool,
    pin: bool,
}

#[derive(Debug, Clone, Copy)]
struct DocStrip {
    rect: Rect,
    arrows: [Rect; 2],
    close: Option<Rect>,
    overflow: bool,
    active_closable: bool,
}

#[derive(Debug, Clone)]
struct TabHit {
    panel: WidgetId,
    title: String,
    rect: Rect,
    close: Option<Rect>,
    zone: Option<usize>,
}

/// One docked panel's entry in a saved layout.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DockPanelLayout {
    pub id: String,
    pub side: DockSide,
    pub document: bool,
    pub closed: bool,
    pub active: bool,
    pub order: u32,
}

/// The four zone sizes a layout remembers.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DockSizes {
    pub left: i32,
    pub right: i32,
    pub top: i32,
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
    pub panels: Vec<DockPanelLayout>,
    pub sizes: DockSizes,
}

impl DockLayout {
    /// Writes the layout as pretty RON.
    pub fn save(&self) -> String {
        ron::ser::to_string_pretty(self, ron::ser::PrettyConfig::new())
            .expect("a dock layout always serializes")
    }

    /// Reads a layout written by [`save`](Self::save). Errors name the problem.
    pub fn load(text: &str) -> Result<Self, String> {
        ron::from_str(text).map_err(|error| format!("dock layout: {error}"))
    }
}

type PanelMessage<M> = Box<dyn Fn(&str) -> M>;
type LayoutMessage<M> = Box<dyn Fn() -> M>;

/// What `Ui::dock_tool`/`dock_document` registers for a new pane.
pub(crate) struct PanelSpec {
    pub id: String,
    pub title: String,
    pub side: DockSide,
    pub document: bool,
    pub closable: bool,
    pub pinnable: bool,
}

/// The dock host: a client-area container with left/right/top/bottom tool zones around a
/// central document area.
pub struct DockHost<M> {
    base: Base,
    state: DockState,
    /// The arrangement at the first layout, for View → Reset Layout.
    initial: Option<DockState>,
    metrics: ThemeMetrics,
    /// The zone (0–3) or the document group (4) the user last activated; only that group's
    /// tool caption is drawn active, as VS2002 does.
    active_group: Option<usize>,
    /// First document tab shown when the strip overflows.
    doc_first: usize,
    /// The active document at the last rebuild, so activation reveals it but arrow
    /// scrolling can move it off-screen.
    shown_active_doc: Option<WidgetId>,
    /// Whether the document strip has hidden tabs.
    doc_overflow: bool,
    /// The document strip's left/right scroll arrows, in host coordinates.
    doc_arrows: [Rect; 2],
    /// The single close button at the document strip's right end, in host coordinates.
    doc_close: Option<Rect>,
    drag: Drag,
    tabs: Vec<TabHit>,
    on_close: Option<PanelMessage<M>>,
    on_activate: Option<PanelMessage<M>>,
    on_layout_changed: Option<LayoutMessage<M>>,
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
    pub fn new() -> Self {
        let mut base = Base::with_size(640, 480);
        base.align = crate::Align::Client;
        Self {
            base,
            state: DockState::default(),
            initial: None,
            metrics: ThemeMetrics::default(),
            active_group: None,
            doc_first: 0,
            shown_active_doc: None,
            doc_overflow: false,
            doc_arrows: [Rect::default(); 2],
            doc_close: None,
            drag: Drag::default(),
            tabs: Vec::new(),
            on_close: None,
            on_activate: None,
            on_layout_changed: None,
        }
    }

    common_widget_methods!();

    /// Sends `message(panel_id)` when the user closes a panel.
    pub fn on_close(mut self, message: impl Fn(&str) -> M + 'static) -> Self {
        self.on_close = Some(Box::new(message));
        self
    }

    /// Sends `message(panel_id)` when the user activates a panel or document tab.
    pub fn on_activate(mut self, message: impl Fn(&str) -> M + 'static) -> Self {
        self.on_activate = Some(Box::new(message));
        self
    }

    /// Sends a message when a user action changed the arrangement (drop, splitter, close,
    /// pin), for the app to persist.
    pub fn on_layout_changed(mut self, message: impl Fn() -> M + 'static) -> Self {
        self.on_layout_changed = Some(Box::new(message));
        self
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
            side,
            document,
            closable,
            pinnable,
        } = spec;
        let document = document || side == DockSide::Centre;
        let mut entry = Entry {
            id,
            panel_id,
            title,
            side: if document { DockSide::Centre } else { side },
            document,
            closed: false,
            closable,
            pinnable,
            pinned: false,
            order: 0,
        };
        if document {
            self.state.docs.push(id);
            self.state.active_doc.get_or_insert(id);
            self.active_group.get_or_insert(4);
        } else {
            let zone = side.zone().unwrap_or(0);
            entry.side = side;
            self.state.zones[zone].members.push(id);
            self.state.zones[zone].active.get_or_insert(id);
            self.active_group.get_or_insert(zone);
        }
        self.state.entries.push(entry);
        self.initial = None;
    }

    /// The saved arrangement.
    pub fn layout(&self) -> DockLayout {
        let mut panels = Vec::new();
        for (zone, members) in self.state.zones.iter().enumerate() {
            let side = match zone {
                0 => DockSide::Left,
                1 => DockSide::Right,
                2 => DockSide::Top,
                _ => DockSide::Bottom,
            };
            for (order, id) in members.members.iter().enumerate() {
                if let Some(entry) = self.entry(*id) {
                    panels.push(DockPanelLayout {
                        id: entry.panel_id.clone(),
                        side,
                        document: false,
                        closed: false,
                        active: members.active == Some(*id),
                        order: order as u32,
                    });
                }
            }
        }
        for (order, id) in self.state.docs.iter().enumerate() {
            if let Some(entry) = self.entry(*id) {
                panels.push(DockPanelLayout {
                    id: entry.panel_id.clone(),
                    side: DockSide::Centre,
                    document: true,
                    closed: false,
                    active: self.state.active_doc == Some(*id),
                    order: order as u32,
                });
            }
        }
        for entry in &self.state.entries {
            if entry.closed {
                panels.push(DockPanelLayout {
                    id: entry.panel_id.clone(),
                    side: entry.side,
                    document: entry.document,
                    closed: true,
                    active: false,
                    order: 0,
                });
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
        }
    }

    /// Applies a saved arrangement. Unknown ids are ignored; panels the layout doesn't name
    /// are closed. Silent, like every programmatic setter.
    pub fn apply_layout(&mut self, layout: &DockLayout) -> bool {
        let before = self.layout();
        let before_state = self.state.clone();
        for entry in &mut self.state.entries {
            entry.closed = true;
            entry.order = u32::MAX;
        }
        for zone in &mut self.state.zones {
            zone.members.clear();
            zone.active = None;
        }
        self.state.docs.clear();
        self.state.active_doc = None;
        let mut ordered: Vec<&DockPanelLayout> =
            layout.panels.iter().filter(|panel| !panel.closed).collect();
        ordered.sort_by_key(|panel| panel.order);
        for saved in ordered {
            let Some(index) = self
                .state
                .entries
                .iter()
                .position(|entry| entry.panel_id == saved.id)
            else {
                continue;
            };
            let id = self.state.entries[index].id;
            let document = saved.document || saved.side == DockSide::Centre;
            {
                let entry = &mut self.state.entries[index];
                entry.closed = false;
                entry.side = saved.side;
                entry.document = document;
                entry.order = saved.order;
            }
            if document {
                self.state.docs.push(id);
            } else if let Some(zone) = saved.side.zone() {
                self.state.zones[zone].members.push(id);
            } else {
                self.state.entries[index].closed = true;
                continue;
            }
            if saved.active {
                if document {
                    self.state.active_doc = Some(id);
                } else if let Some(zone) = saved.side.zone() {
                    self.state.zones[zone].active = Some(id);
                }
            }
        }
        self.state.sizes = [
            layout.sizes.left,
            layout.sizes.right,
            layout.sizes.top,
            layout.sizes.bottom,
        ];
        self.ensure_active();
        self.active_group = self
            .state
            .zones
            .iter()
            .position(|zone| !zone.members.is_empty())
            .or_else(|| (!self.state.docs.is_empty()).then_some(4));
        self.initial.get_or_insert(before_state);
        self.layout() != before
    }

    /// Restores the arrangement at the first layout (View → Reset Layout). Silent.
    pub fn reset_layout(&mut self) -> bool {
        let Some(initial) = self.initial.clone() else {
            return false;
        };
        let changed = self.layout() != initial_layout(&initial);
        self.state = initial;
        self.active_group = self
            .state
            .zones
            .iter()
            .position(|zone| !zone.members.is_empty());
        changed
    }

    /// Moves `panel` to `target`'s group or to `side`. Silent.
    pub(crate) fn dock_panel(&mut self, panel: WidgetId, target: Option<WidgetId>, side: DockSide) {
        let Some(entry) = self.entry(panel) else {
            return;
        };
        let target_entry = target.and_then(|target| self.entry(target)).cloned();
        let (side, document) = match side {
            DockSide::Tabbed => match target_entry {
                Some(target) if target.document => (DockSide::Centre, true),
                Some(target) => (target.side, false),
                None => (entry.side, entry.document),
            },
            DockSide::Centre => (DockSide::Centre, true),
            DockSide::Float => return,
            side => (side, false),
        };
        self.place(panel, side, document);
    }

    pub(crate) fn close_panel(&mut self, panel: WidgetId) -> bool {
        if let Some(entry) = self.entry_mut(panel) {
            if entry.closed {
                return false;
            }
            entry.closed = true;
            self.remove_from_groups(panel);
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
        let (side, document) = (entry.side, entry.document);
        self.place(panel, side, document);
        true
    }

    pub(crate) fn activate_panel(&mut self, panel: WidgetId) -> bool {
        let Some(entry) = self.entry(panel) else {
            return false;
        };
        if entry.closed {
            return false;
        }
        if entry.document {
            let changed = self.state.active_doc != Some(panel);
            self.state.active_doc = Some(panel);
            self.active_group = Some(4);
            changed
        } else if let Some(zone) = entry.side.zone() {
            let changed = self.state.zones[zone].active != Some(panel);
            self.state.zones[zone].active = Some(panel);
            self.active_group = Some(zone);
            changed
        } else {
            false
        }
    }

    /// The side a panel is docked to.
    pub fn panel_side(&self, panel: &str) -> Option<DockSide> {
        self.state
            .entries
            .iter()
            .find(|entry| entry.panel_id == panel)
            .map(|entry| entry.side)
    }

    pub fn is_panel_closed(&self, panel: &str) -> Option<bool> {
        self.state
            .entries
            .iter()
            .find(|entry| entry.panel_id == panel)
            .map(|entry| entry.closed)
    }

    pub fn is_panel_pinned(&self, panel: &str) -> Option<bool> {
        self.state
            .entries
            .iter()
            .find(|entry| entry.panel_id == panel)
            .map(|entry| entry.pinned)
    }

    pub fn is_panel_active(&self, panel: &str) -> Option<bool> {
        let entry = self
            .state
            .entries
            .iter()
            .find(|entry| entry.panel_id == panel)?;
        if entry.document {
            Some(self.state.active_doc == Some(entry.id))
        } else {
            entry
                .side
                .zone()
                .map(|zone| self.state.zones[zone].active == Some(entry.id))
        }
    }

    /// The active tool panel's stable id.
    pub fn active_panel_id(&self) -> Option<&str> {
        if let Some(zone) = self.active_group.filter(|zone| *zone < 4)
            && let Some(id) = self.state.zones[zone].active
            && let Some(entry) = self.entry(id)
        {
            return Some(&entry.panel_id);
        }
        for zone in &self.state.zones {
            if let Some(id) = zone.active
                && let Some(entry) = self.entry(id)
            {
                return Some(&entry.panel_id);
            }
        }
        None
    }

    /// The active document's stable id.
    pub fn active_document_id(&self) -> Option<&str> {
        let id = self.state.active_doc?;
        self.entry(id).map(|entry| entry.panel_id.as_str())
    }

    pub fn is_dragging(&self) -> bool {
        self.drag.panel.is_some()
    }

    /// The highlighted drop rectangle while a panel is dragged, in host coordinates.
    pub fn drop_rect(&self) -> Option<Rect> {
        self.drag.target_rect
    }

    /// The rectangle of a panel's tab or document tab, in host coordinates.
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

    /// The single close button at the right end of the document strip, in host coordinates.
    pub fn document_close_rect(&self) -> Option<Rect> {
        self.doc_close
    }

    /// The document strip's left and right scroll arrows, in host coordinates.
    pub fn document_arrow_rects(&self) -> [Rect; 2] {
        self.doc_arrows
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

    fn ensure_active(&mut self) {
        for zone in &mut self.state.zones {
            if !zone.members.contains(&zone.active.unwrap_or_default()) {
                zone.active = zone.members.first().copied();
            }
        }
        if !self
            .state
            .active_doc
            .is_some_and(|id| self.state.docs.contains(&id))
        {
            self.state.active_doc = self.state.docs.first().copied();
        }
        for (zone, members) in self.state.zones.iter_mut().enumerate() {
            for (order, id) in members.members.iter().enumerate() {
                if let Some(entry) = self.state.entries.iter_mut().find(|entry| entry.id == *id) {
                    entry.order = order as u32;
                    entry.side = match zone {
                        0 => DockSide::Left,
                        1 => DockSide::Right,
                        2 => DockSide::Top,
                        _ => DockSide::Bottom,
                    };
                    entry.document = false;
                }
            }
        }
        for (order, id) in self.state.docs.iter().enumerate() {
            if let Some(entry) = self.state.entries.iter_mut().find(|entry| entry.id == *id) {
                entry.order = order as u32;
                entry.side = DockSide::Centre;
                entry.document = true;
            }
        }
    }

    fn remove_from_groups(&mut self, panel: WidgetId) {
        for zone in &mut self.state.zones {
            zone.members.retain(|id| *id != panel);
            if zone.active == Some(panel) {
                zone.active = zone.members.first().copied();
            }
        }
        self.state.docs.retain(|id| *id != panel);
        if self.state.active_doc == Some(panel) {
            self.state.active_doc = self.state.docs.first().copied();
        }
    }

    fn place(&mut self, panel: WidgetId, side: DockSide, document: bool) {
        self.remove_from_groups(panel);
        let Some(entry) = self.entry_mut(panel) else {
            return;
        };
        entry.closed = false;
        entry.document = document;
        entry.side = if document { DockSide::Centre } else { side };
        if document {
            self.state.docs.push(panel);
            self.state.active_doc = Some(panel);
        } else if let Some(zone) = side.zone() {
            self.state.zones[zone].members.push(panel);
            self.state.zones[zone].active = Some(panel);
        }
        self.ensure_active();
    }

    fn members(&self, zone: usize) -> usize {
        self.state.zones[zone]
            .members
            .iter()
            .filter(|id| self.entry(**id).is_some_and(|entry| !entry.closed))
            .count()
    }

    fn geometry(&self, size: Size, metrics: &ThemeMetrics) -> Geometry {
        let mut rem = Rect::new(0, 0, size.width.max(0), size.height.max(0));
        let split = metrics.splitter_size.max(2);
        let mut geometry = Geometry::default();
        let order = [0usize, 1, 2, 3]; // left, right, top, bottom
        for zone in order {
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
            if self.members(zone) > 1 {
                let tab = metrics.tab_height.clamp(14, 28);
                // The two extra rows let the active tab rise into the pane above.
                let band = tab + 2;
                geometry.zone_tabs[zone] = Rect::new(
                    zone_rect.x,
                    zone_rect.bottom() - band,
                    zone_rect.width,
                    band,
                );
                geometry.contents[zone] = Rect::new(
                    zone_rect.x,
                    zone_rect.y,
                    zone_rect.width,
                    (zone_rect.height - band).max(0),
                );
            } else {
                geometry.contents[zone] = zone_rect;
            }
        }
        geometry.centre = rem;
        if self.state.docs.is_empty() {
            geometry.doc_content = rem;
        } else {
            let tab = (metrics.tab_top + metrics.tab_height).clamp(18, 32);
            let tabs = Rect::new(rem.x, rem.y, rem.width, tab.min(rem.height.max(0)));
            geometry.doc_tabs = tabs;
            geometry.doc_content = Rect::new(
                rem.x,
                rem.y + tabs.height,
                rem.width,
                (rem.height - tabs.height).max(0),
            );
        }
        geometry
    }

    fn tab_width(
        &self,
        title: &str,
        font: Option<&Font>,
        style: TextStyle,
        metrics: &ThemeMetrics,
    ) -> i32 {
        let text = crate::text::parse_mnemonic(title).0;
        measure(font, &text, style).width + 2 * metrics.tab_pad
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
        // Documents: flat top tabs, then two scroll arrows and one close button at the
        // strip's right end (VS2002's document strip).
        let docs: Vec<(usize, WidgetId, String, i32)> = self
            .state
            .docs
            .iter()
            .enumerate()
            .filter_map(|(index, id)| {
                let entry = self.entry(*id)?;
                (!entry.closed).then(|| {
                    (
                        index,
                        *id,
                        entry.title.clone(),
                        self.tab_width(&entry.title, font, style, metrics),
                    )
                })
            })
            .collect();
        let strip = geometry.doc_tabs;
        let close_size = tool_caption_height(metrics).clamp(14, 20);
        let arrow_size = close_size;
        let controls = if docs.is_empty() {
            0
        } else {
            2 * arrow_size + close_size + 6
        };
        let tabs_right = (strip.right() - controls).max(strip.x);
        let active_pos = docs
            .iter()
            .position(|(_, id, ..)| Some(*id) == self.state.active_doc);
        let reveal = self.state.active_doc != self.shown_active_doc;
        self.shown_active_doc = self.state.active_doc;
        if reveal && let Some(active) = active_pos {
            if active < self.doc_first {
                self.doc_first = active;
            }
            // Scroll forward until the newly active tab is on the strip.
            loop {
                let mut x = strip.x + metrics.tab_top;
                let mut count = 0;
                for (_, _, _, width) in docs.iter().skip(self.doc_first) {
                    if x + width > tabs_right {
                        break;
                    }
                    x += width;
                    count += 1;
                }
                let visible = self.doc_first <= active && active < self.doc_first + count;
                if visible || self.doc_first + count >= docs.len() {
                    break;
                }
                self.doc_first += 1;
            }
        }
        if self.doc_first >= docs.len() {
            self.doc_first = docs.len().saturating_sub(1);
        }
        let mut x = strip.x + metrics.tab_top;
        let mut shown = 0;
        for (_, id, title, width) in docs.iter().skip(self.doc_first) {
            if x + width > tabs_right {
                break;
            }
            self.tabs.push(TabHit {
                panel: *id,
                title: title.clone(),
                rect: Rect::new(
                    x,
                    strip.y + metrics.tab_top,
                    *width,
                    metrics.tab_height.max(12),
                ),
                close: None,
                zone: None,
            });
            x += *width;
            shown += 1;
        }
        self.doc_overflow = self.doc_first > 0 || self.doc_first + shown < docs.len();
        if docs.is_empty() {
            self.doc_arrows = [Rect::default(); 2];
            self.doc_close = None;
        } else {
            let close = Rect::new(
                strip.right() - close_size - 3,
                strip.y + (strip.height - close_size) / 2,
                close_size,
                close_size,
            );
            let right = Rect::new(
                close.x - arrow_size - 2,
                strip.y + (strip.height - arrow_size) / 2,
                arrow_size,
                arrow_size,
            );
            let left = Rect::new(right.x - arrow_size, right.y, arrow_size, arrow_size);
            self.doc_arrows = [left, right];
            self.doc_close = Some(close);
        }
        // Bottom tabs for tool zones with more than one member.
        for zone in 0..4 {
            if self.members(zone) <= 1 {
                continue;
            }
            let strip = geometry.zone_tabs[zone];
            let tab_height = metrics.tab_height.clamp(14, 28);
            let tab_y = strip.bottom() - tab_height;
            let mut x = strip.x + 2;
            for id in &self.state.zones[zone].members {
                let Some(entry) = self.entry(*id) else {
                    continue;
                };
                if entry.closed {
                    continue;
                }
                let width = self.tab_width(&entry.title, font, style, metrics);
                if x + width > strip.right() - 2 {
                    break;
                }
                self.tabs.push(TabHit {
                    panel: *id,
                    title: entry.title.clone(),
                    rect: Rect::new(x, tab_y, width, tab_height),
                    close: None,
                    zone: Some(zone),
                });
                x += width;
            }
        }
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
        let geometry = self.geometry(size, metrics);
        if entry.document {
            (self.state.active_doc == Some(id)).then_some(geometry.doc_content)
        } else {
            let zone = entry.side.zone()?;
            (self.state.zones[zone].active == Some(id)).then_some(geometry.contents[zone])
        }
    }

    fn drop_at(&self, point: Point, size: Size) -> Option<(DockDrop, Rect)> {
        let geometry = self.geometry(size, &self.metrics);
        // Which group is under the pointer?
        let group = (0..4)
            .find(|zone| self.members(*zone) > 0 && geometry.zones[*zone].contains(point))
            .map(|zone| geometry.zones[zone])
            .or_else(|| geometry.centre.contains(point).then_some(geometry.centre))?;
        let centre = Rect::new(
            group.x + group.width / 4,
            group.y + group.height / 4,
            (group.width / 2).max(1),
            (group.height / 2).max(1),
        );
        if centre.contains(point) {
            // The middle of a tool group joins it; the middle of the document area makes a
            // document tab.
            let in_zone =
                (0..4).find(|zone| self.members(*zone) > 0 && geometry.zones[*zone] == group);
            return Some(match in_zone {
                Some(zone) => {
                    let side = match zone {
                        0 => DockSide::Left,
                        1 => DockSide::Right,
                        2 => DockSide::Top,
                        _ => DockSide::Bottom,
                    };
                    (DockDrop::Side(side), geometry.zones[zone])
                }
                None => (DockDrop::Document, geometry.doc_content),
            });
        }
        // An edge band docks to that edge of the window.
        let side = if point.x < centre.x {
            DockSide::Left
        } else if point.x >= centre.right() {
            DockSide::Right
        } else if point.y < centre.y {
            DockSide::Top
        } else {
            DockSide::Bottom
        };
        let rect = match side.zone() {
            Some(zone) if self.members(zone) > 0 => geometry.zones[zone],
            Some(zone) => {
                // Preview an empty zone as the first quarter of the centre area.
                match zone {
                    0 => Rect::new(
                        geometry.centre.x,
                        geometry.centre.y,
                        geometry.centre.width / 4,
                        geometry.centre.height,
                    ),
                    1 => Rect::new(
                        geometry.centre.right() - geometry.centre.width / 4,
                        geometry.centre.y,
                        geometry.centre.width / 4,
                        geometry.centre.height,
                    ),
                    2 => Rect::new(
                        geometry.centre.x,
                        geometry.centre.y,
                        geometry.centre.width,
                        geometry.centre.height / 4,
                    ),
                    _ => Rect::new(
                        geometry.centre.x,
                        geometry.centre.bottom() - geometry.centre.height / 4,
                        geometry.centre.width,
                        geometry.centre.height / 4,
                    ),
                }
            }
            None => geometry.doc_content,
        };
        Some((DockDrop::Side(side), rect))
    }

    fn activate_user(&mut self, panel: WidgetId, cx: &mut EventCx<'_, M>) {
        let Some((document, side, panel_id)) = self
            .entry(panel)
            .map(|entry| (entry.document, entry.side, entry.panel_id.clone()))
        else {
            return;
        };
        if document {
            if self.state.active_doc != Some(panel) {
                self.state.active_doc = Some(panel);
                if let Some(message) = &self.on_activate {
                    cx.emit(message(&panel_id));
                }
                cx.notify = Some(Notify::Layout);
            }
        } else if let Some(zone) = side.zone() {
            let changed = self.state.zones[zone].active != Some(panel);
            self.state.zones[zone].active = Some(panel);
            if changed && let Some(message) = &self.on_activate {
                cx.emit(message(&panel_id));
            }
            if changed {
                cx.notify = Some(Notify::Layout);
            }
        }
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

    fn start_drag(&mut self, panel: WidgetId, point: Point) {
        self.drag = Drag {
            panel: Some(panel),
            start: point,
            ..Drag::default()
        };
    }

    fn update_drag(&mut self, point: Point, cx: &mut EventCx<'_, M>) {
        let Some(panel) = self.drag.panel else {
            return;
        };
        let distance = (point.x - self.drag.start.x)
            .abs()
            .max((point.y - self.drag.start.y).abs());
        if !self.drag.active && distance >= 4 {
            self.drag.active = true;
        }
        if self.drag.active {
            let (target, rect) = match self.drop_at(point, self.base.size()) {
                Some((target, rect)) => (Some(target), Some(rect)),
                None => (None, None),
            };
            self.drag.target = target;
            self.drag.target_rect = rect;
        }
        let _ = panel;
        cx.request_redraw();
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
        if drag.active {
            if let Some(target) = drag.target {
                match target {
                    DockDrop::Side(side) => self.place(panel, side, false),
                    DockDrop::Document => self.place(panel, DockSide::Centre, true),
                }
                if let Some(message) = &self.on_layout_changed {
                    cx.emit(message());
                }
                cx.notify = Some(Notify::Layout);
            }
        } else if drag.close {
            self.close_user(panel, cx);
        } else if drag.pin {
            let changed = if let Some(entry) = self.entry_mut(panel) {
                if entry.pinnable {
                    entry.pinned = !entry.pinned;
                    true
                } else {
                    false
                }
            } else {
                false
            };
            if changed && let Some(message) = &self.on_layout_changed {
                cx.emit(message());
            }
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
            DockPointerKind::Down => {
                self.activate_user(panel, cx);
                self.start_drag(panel, event.point);
                if let Some(rect) = self.panel_rect(panel, self.base.size(), &self.metrics) {
                    let close = caption_close_rect(rect, &self.metrics);
                    let pin = caption_pin_rect(rect, &self.metrics);
                    self.drag.close = closable && close.contains(event.point);
                    self.drag.pin = pinnable && pin.contains(event.point);
                }
            }
            DockPointerKind::Move => self.update_drag(event.point, cx),
            DockPointerKind::Up => self.finish_drag(cx),
        }
    }

    fn splitter_drag(&mut self, event: PointerEvent, cx: &mut EventCx<'_, M>) {
        if let Some(zone) = self.drag.split {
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
    }
}

fn initial_layout(state: &DockState) -> DockLayout {
    // Build the same shape as `DockHost::layout` without borrowing a host.
    let mut panels = Vec::new();
    for (zone, members) in state.zones.iter().enumerate() {
        let side = match zone {
            0 => DockSide::Left,
            1 => DockSide::Right,
            2 => DockSide::Top,
            _ => DockSide::Bottom,
        };
        for (order, id) in members.members.iter().enumerate() {
            if let Some(entry) = state.entries.iter().find(|entry| entry.id == *id) {
                panels.push(DockPanelLayout {
                    id: entry.panel_id.clone(),
                    side,
                    document: false,
                    closed: false,
                    active: members.active == Some(*id),
                    order: order as u32,
                });
            }
        }
    }
    for (order, id) in state.docs.iter().enumerate() {
        if let Some(entry) = state.entries.iter().find(|entry| entry.id == *id) {
            panels.push(DockPanelLayout {
                id: entry.panel_id.clone(),
                side: DockSide::Centre,
                document: true,
                closed: false,
                active: state.active_doc == Some(*id),
                order: order as u32,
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
        }
    }

    fn is_container(&self) -> bool {
        true
    }

    fn is_dock_host(&self) -> bool {
        true
    }

    fn focusable(&self) -> bool {
        true
    }

    fn wants(&self) -> crate::widget::Wants {
        crate::widget::Wants {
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
            };
            children.len()
        ];
        for (index, child) in children.iter().enumerate() {
            let Some(entry) = self.entry(*child) else {
                continue;
            };
            if entry.closed {
                continue;
            }
            if entry.document {
                placements[index] = ChildPlacement {
                    rect: geometry.doc_content,
                    visible: self.state.active_doc == Some(*child),
                    active: false,
                    document: true,
                    pinned: false,
                };
            } else if let Some(zone) = entry.side.zone() {
                placements[index] = ChildPlacement {
                    rect: geometry.contents[zone],
                    visible: self.state.zones[zone].active == Some(*child),
                    active: self.state.zones[zone].active == Some(*child)
                        && self.active_group == Some(zone),
                    document: false,
                    pinned: entry.pinned,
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
        if self.state.docs.is_empty() {
            cx.list()
                .fill_rect(geometry.centre.translate(offset), scheme.app_workspace);
        }
        for (zone, splitter) in geometry.splitters.iter().enumerate() {
            if splitter.is_empty() {
                continue;
            }
            paint_splitter(cx, splitter.translate(offset), zone < 2);
        }
        if !self.state.docs.is_empty() {
            let active_closable = self
                .state
                .active_doc
                .and_then(|id| self.entry(id))
                .is_some_and(|entry| entry.closable);
            paint_document_tabs(
                cx,
                &self.tabs,
                self.state.active_doc,
                offset,
                DocStrip {
                    rect: geometry.doc_tabs.translate(offset),
                    arrows: self.doc_arrows.map(|rect| rect.translate(offset)),
                    close: self.doc_close.map(|rect| rect.translate(offset)),
                    overflow: self.doc_overflow,
                    active_closable,
                },
            );
        }
        for zone in 0..4 {
            if self.members(zone) > 1 {
                let band = geometry.zone_tabs[zone].translate(offset);
                cx.list()
                    .fill_rect(band, tint(scheme.button_face, scheme.button_shadow, 48));
                cx.list().fill_rect(
                    Rect::new(band.x, band.y, band.width, 1),
                    scheme.button_shadow,
                );
                paint_zone_tabs(cx, &self.tabs, zone, self.state.zones[zone].active, offset);
            }
        }
    }

    fn paint_overlay(&self, cx: &mut PaintCx<'_>) {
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
        // The centre cross and four edge markers of the VS2002 drop guide.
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

    fn pointer(&mut self, event: PointerEvent, cx: &mut EventCx<'_, M>) {
        let point = event.position;
        match event.kind {
            PointerKind::Down => {
                let geometry = self.geometry(self.base.size(), &self.metrics);
                if let Some(zone) = (0..4).find(|zone| geometry.splitters[*zone].contains(point)) {
                    self.drag = Drag {
                        split: Some(zone),
                        split_start: point,
                        split_size: self.state.sizes[zone],
                        ..Drag::default()
                    };
                    return;
                }
                if let Some(close) = self.doc_close
                    && close.contains(point)
                {
                    if let Some(id) = self.state.active_doc
                        && self.entry(id).is_some_and(|entry| entry.closable)
                    {
                        self.close_user(id, cx);
                    }
                    return;
                }
                if self.doc_overflow {
                    for (index, arrow) in self.doc_arrows.iter().enumerate() {
                        if arrow.contains(point) {
                            if index == 0 {
                                self.doc_first = self.doc_first.saturating_sub(1);
                            } else {
                                self.doc_first += 1;
                            }
                            cx.notify = Some(Notify::Layout);
                            return;
                        }
                    }
                }
                if let Some(tab) = self.hit_tab(point) {
                    if let Some(close) = tab.close
                        && close.contains(point)
                    {
                        self.close_user(tab.panel, cx);
                        return;
                    }
                    self.activate_user(tab.panel, cx);
                    self.start_drag(tab.panel, point);
                }
            }
            PointerKind::Move => {
                if self.drag.split.is_some() {
                    self.splitter_drag(event, cx);
                } else if self.drag.panel.is_some() {
                    self.update_drag(point, cx);
                }
            }
            PointerKind::Up => self.finish_drag(cx),
            _ => {}
        }
    }

    fn dialog_key(&mut self, event: &KeyEvent, cx: &mut EventCx<'_, M>) -> bool {
        let m = event.modifiers;
        if !event.pressed || event.key != Key::Tab || !m.ctrl || m.alt || self.state.docs.is_empty()
        {
            return false;
        }
        let active = self.state.active_doc.unwrap_or(self.state.docs[0]);
        let index = self
            .state
            .docs
            .iter()
            .position(|id| *id == active)
            .unwrap_or(0);
        let next = if m.shift {
            (index + self.state.docs.len() - 1) % self.state.docs.len()
        } else {
            (index + 1) % self.state.docs.len()
        };
        let id = self.state.docs[next];
        self.state.active_doc = Some(id);
        self.active_group = Some(4);
        if let Some(entry) = self.entry(id)
            && let Some(message) = &self.on_activate
        {
            let id = entry.panel_id.clone();
            cx.emit(message(&id));
        }
        cx.notify = Some(Notify::Layout);
        true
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

fn paint_splitter(cx: &mut PaintCx<'_>, rect: Rect, vertical: bool) {
    let scheme = cx.scheme;
    cx.list().fill_rect(rect, scheme.button_face);
    if vertical {
        cx.list().fill_rect(
            Rect::new(rect.x, rect.y, 1, rect.height),
            scheme.button_highlight,
        );
        cx.list().fill_rect(
            Rect::new(rect.right() - 1, rect.y, 1, rect.height),
            scheme.button_shadow,
        );
    } else {
        cx.list().fill_rect(
            Rect::new(rect.x, rect.y, rect.width, 1),
            scheme.button_highlight,
        );
        cx.list().fill_rect(
            Rect::new(rect.x, rect.bottom() - 1, rect.width, 1),
            scheme.button_shadow,
        );
    }
    let centre = Point::new(rect.x + rect.width / 2, rect.y + rect.height / 2);
    for step in -1..=1 {
        let at = if vertical {
            Point::new(centre.x, centre.y + step * 3)
        } else {
            Point::new(centre.x + step * 3, centre.y)
        };
        if rect.contains(at) {
            cx.list()
                .fill_rect(Rect::new(at.x, at.y, 1, 1), scheme.button_shadow);
        }
    }
}

fn paint_document_tabs(
    cx: &mut PaintCx<'_>,
    tabs: &[TabHit],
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
    for tab in tabs.iter().filter(|tab| tab.zone.is_none()) {
        let rect = tab.rect.translate(origin);
        if rect.is_empty() {
            continue;
        }
        let selected = active == Some(tab.panel);
        let title = crate::text::parse_mnemonic(&tab.title).0;
        let size = cx.measure(&title, style);
        let text_x = rect.x + (rect.width - size.width) / 2;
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
                style,
                None,
            );
        } else {
            cx.text(
                Point::new(text_x, rect.y + 3),
                &title,
                scheme.gray_text,
                style,
                None,
            );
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
    // Two scroll arrows and one close button at the strip's right end.
    let enabled = if strip.overflow {
        scheme.button_text
    } else {
        scheme.gray_text
    };
    for (index, rect) in strip.arrows.iter().enumerate() {
        paint_document_arrow(cx, *rect, index == 0, enabled);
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

fn paint_zone_tabs(
    cx: &mut PaintCx<'_>,
    tabs: &[TabHit],
    zone: usize,
    active: Option<WidgetId>,
    origin: Point,
) {
    let scheme = cx.scheme;
    let style = cx.ui_style();
    let metrics = *cx.metrics();
    let tab_height = metrics.tab_height.clamp(14, 28);
    for tab in tabs.iter().filter(|tab| tab.zone == Some(zone)) {
        let rect = tab.rect.translate(origin);
        let selected = active == Some(tab.panel);
        let title = crate::text::parse_mnemonic(&tab.title).0;
        let size = cx.measure(&title, style);
        let text_x = rect.x + metrics.tab_pad;
        let text_y = rect.y + (tab_height - size.height) / 2;
        if selected {
            // The active tab is face-coloured, rises into the pane above and has the dark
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
                style,
                None,
            );
            cx.list().pop_clip();
        } else {
            cx.text(
                Point::new(text_x, text_y),
                &title,
                scheme.gray_text,
                style,
                None,
            );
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
            }],
            sizes: DockSizes::default(),
        };
        let text = layout.save();
        assert_eq!(DockLayout::load(&text), Ok(layout));
    }

    #[test]
    fn unknown_fields_are_rejected() {
        let error = DockLayout::load(
            "(panels: [], sizes: (left: 1, right: 2, top: 3, bottom: 4, extra: 5))",
        )
        .unwrap_err();
        assert!(error.contains("dock layout"));
    }
}
