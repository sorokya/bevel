//! MDI: an [`MdiHost`] client area holding framed [`MdiChild`] windows (DESIGN.md §5.1).
//!
//! The host owns the child windows' geometry, activation, z-order, maximize/minimize state
//! and the Win32 arrangement commands. Each child is a real framed window drawn with the
//! active theme's frame art and caption buttons; its content is an ordinary widget filling
//! the client area. A maximized child loses its frame, as on Win32, and the app moves its
//! system-menu icon and caption buttons into the form's menu bar with
//! [`Ui::set_menu_bar_icon`](crate::Ui::set_menu_bar_icon) and
//! [`Ui::set_menu_bar_buttons`](crate::Ui::set_menu_bar_buttons).

use crate::{
    frame::{
        self, BorderStyle, CaptionButton, Edge as FrameEdge, FrameLayout, FrameLook, FrameSizes,
        Part,
    },
    geometry::{Point, Rect, Size},
    image::Image,
    input::{Key, KeyEvent},
    menu::{Menu, MenuItem},
    paint::PaintCx,
    theme::{Edge, PartState, ThemeMetrics},
    widget::{
        Accessible, Base, ChildPlacement, EventCx, Notify, PointerEvent, PointerKind, Role, Widget,
        WidgetId, common_widget_methods, sealed::WidgetImpl,
    },
};

/// An MDI child window's stable id, used by the host's messages and commands.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct MdiWindowId(u64);

/// A child window's state (Win32's `WS_NORMAL`, `WS_MAXIMIZE` and `WS_MINIMIZE`).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum MdiWindowState {
    /// A framed window.
    #[default]
    Normal,
    /// Filling the client area, with its caption in the menu bar.
    Maximized,
    /// Collapsed to an icon-title bar.
    Minimized,
}

impl MdiWindowState {
    /// The state's name, for accessibility and tests.
    pub fn name(self) -> &'static str {
        match self {
            Self::Normal => "normal",
            Self::Maximized => "maximized",
            Self::Minimized => "minimized",
        }
    }
}

/// One child window, as [`MdiHost::windows`] reports it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MdiWindowInfo {
    /// The child's id.
    pub id: MdiWindowId,
    /// The child's caption.
    pub caption: String,
    /// The child's window state.
    pub state: MdiWindowState,
    /// Whether this is the active child (the one with the active caption).
    pub active: bool,
    /// The frame rectangle in the host's coordinates; the icon-title bar while minimized.
    pub rect: Rect,
}

/// A pointer event an [`MdiChild`] forwards to its host.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[doc(hidden)]
pub struct MdiEvent {
    pub kind: MdiPointerKind,
    /// Relative to the child's top-left corner.
    pub point: Point,
    pub clicks: u8,
}

/// The part of an MDI child pointer sequence the host handles.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[doc(hidden)]
pub enum MdiPointerKind {
    Down,
    Move,
    Up,
    /// A content widget was pressed: make the child active.
    Activate,
}

/// What the UI must do to a child's widget after a user action.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum MdiAction {
    /// Paint the child above its siblings.
    Raise { child: WidgetId },
}

type WindowMessage<M> = Box<dyn Fn(MdiWindowId) -> M>;
type StateMessage<M> = Box<dyn Fn(MdiWindowId, MdiWindowState) -> M>;
type BoundsMessage<M> = Box<dyn Fn(MdiWindowId, Rect) -> M>;

/// The width of a minimized child's icon-title bar (`SM_CXICON` based, as Win32 lays MDI
/// icons out).
const ICON_BAR_WIDTH: i32 = 160;
/// The gap between minimized icon bars.
const ICON_BAR_GAP: i32 = 4;
/// Cascade leaves the last window's bottom-right about a quarter of the client short of the
/// edge. (Derived: Windows' MDI cascade geometry is not in the measured tables.)
const CASCADE_FRACTION: i32 = 3;

#[derive(Debug)]
struct Entry {
    child: WidgetId,
    window: MdiWindowId,
    title: String,
    state: MdiWindowState,
    /// The state to return to when the icon is double-clicked.
    minimized_from: MdiWindowState,
    /// The frame rectangle while normal, in the host's coordinates.
    normal: Rect,
    /// The current frame rectangle (the icon bar while minimized), in host coordinates.
    rect: Rect,
    /// Whether `normal` has been placed from the client size.
    placed: bool,
}

#[derive(Debug, Clone, Copy)]
enum Drag {
    Move {
        window: MdiWindowId,
        start: Point,
        rect: Rect,
        changed: bool,
    },
    Resize {
        window: MdiWindowId,
        edge: FrameEdge,
        start: Point,
        rect: Rect,
        changed: bool,
    },
    Button {
        window: MdiWindowId,
        button: CaptionButton,
    },
}

/// A sunken MDI client area filled with framed child windows: the classic Win32 `MDICLIENT`.
///
/// Add children with [`Ui::mdi_add`](crate::Ui::mdi_add), which returns the child frame and
/// its content widget. User actions send the messages set with
/// [`on_activate`](Self::on_activate), [`on_close`](Self::on_close),
/// [`on_state_changed`](Self::on_state_changed) and [`on_bounds_changed`](Self::on_bounds_changed);
/// programmatic calls ([`cascade`](Self::cascade), [`activate`](Self::activate), …) are
/// silent, as the widget model requires.
pub struct MdiHost<M> {
    base: Base,
    entries: Vec<Entry>,
    active: Option<MdiWindowId>,
    next_id: u64,
    drag: Option<Drag>,
    actions: Vec<MdiAction>,
    /// The frame sizes from the last layout, for arrangement geometry.
    frame: FrameSizes,
    /// The built-in strings for the child system menu and Window menu helper.
    system_menu: crate::strings::SystemMenuStrings,
    mdi: crate::strings::MdiStrings,
    on_activate: Option<WindowMessage<M>>,
    on_close: Option<WindowMessage<M>>,
    on_state_changed: Option<StateMessage<M>>,
    on_bounds_changed: Option<BoundsMessage<M>>,
}

impl<M> std::fmt::Debug for MdiHost<M> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("MdiHost")
            .field("base", &self.base)
            .field("windows", &self.entries.len())
            .finish_non_exhaustive()
    }
}

impl<M: 'static> MdiHost<M> {
    /// An empty MDI client filling its parent.
    ///
    /// # Examples
    ///
    /// ```no_run
    /// # use bevel::{MdiChild, MdiHost, Memo, Ui};
    /// # fn build(ui: &mut Ui<()>) {
    /// let host = ui.form().add(MdiHost::new());
    /// ui.mdi_add(host, MdiChild::new("Untitled"), Memo::new(""));
    /// # }
    /// ```
    pub fn new() -> Self {
        let mut base = Base::with_size(640, 420);
        base.align = crate::Align::Client;
        Self {
            base,
            entries: Vec::new(),
            active: None,
            next_id: 1,
            drag: None,
            actions: Vec::new(),
            frame: FrameSizes::from_metrics(&ThemeMetrics::default()),
            system_menu: crate::strings::SystemMenuStrings::default(),
            mdi: crate::strings::MdiStrings::default(),
            on_activate: None,
            on_close: None,
            on_state_changed: None,
            on_bounds_changed: None,
        }
    }

    common_widget_methods!();

    /// Sends `message(window)` when the user activates a child.
    pub fn on_activate(mut self, message: impl Fn(MdiWindowId) -> M + 'static) -> Self {
        self.on_activate = Some(Box::new(message));
        self
    }

    /// Sends `message(window)` when the user closes a child (its close button, Ctrl+F4 or
    /// its system menu when that exists). The app removes the window.
    pub fn on_close(mut self, message: impl Fn(MdiWindowId) -> M + 'static) -> Self {
        self.on_close = Some(Box::new(message));
        self
    }

    /// Sends `message(window, state)` when the user maximizes, restores or minimizes a child.
    pub fn on_state_changed(
        mut self,
        message: impl Fn(MdiWindowId, MdiWindowState) -> M + 'static,
    ) -> Self {
        self.on_state_changed = Some(Box::new(message));
        self
    }

    /// Sends `message(window, rect)` when the user finishes moving or resizing a child. The
    /// rectangle is in the host's coordinates.
    pub fn on_bounds_changed(mut self, message: impl Fn(MdiWindowId, Rect) -> M + 'static) -> Self {
        self.on_bounds_changed = Some(Box::new(message));
        self
    }

    /// Adds a child frame widget, returning its stable id. [`Ui::mdi_add`](crate::Ui::mdi_add)
    /// calls this.
    pub(crate) fn insert(&mut self, child: WidgetId, title: String) -> MdiWindowId {
        let window = MdiWindowId(self.next_id);
        self.next_id += 1;
        self.entries.push(Entry {
            child,
            window,
            title,
            state: MdiWindowState::Normal,
            minimized_from: MdiWindowState::Normal,
            normal: Rect::default(),
            rect: Rect::default(),
            placed: false,
        });
        // A newly opened child comes to the front and becomes active, as Win32 does for a
        // visible MDI child. Silent: creating a window is a programmatic call.
        self.active = Some(window);
        self.actions.push(MdiAction::Raise { child });
        window
    }

    /// Removes `window` and returns its child widget. The next child becomes active when the
    /// removed window was.
    pub(crate) fn remove_window(&mut self, window: MdiWindowId) -> Option<WidgetId> {
        let index = self
            .entries
            .iter()
            .position(|entry| entry.window == window)?;
        let entry = self.entries.remove(index);
        if self.active == Some(window) {
            self.active = self
                .entries
                .iter()
                .rev()
                .find(|entry| entry.state != MdiWindowState::Minimized)
                .or_else(|| self.entries.last())
                .map(|entry| entry.window);
            if let Some(active) = self.active
                && let Some(active) = self.entries.iter().find(|entry| entry.window == active)
            {
                self.actions.push(MdiAction::Raise {
                    child: active.child,
                });
            }
        }
        Some(entry.child)
    }

    /// The child widget behind `window`.
    pub(crate) fn child(&self, window: MdiWindowId) -> Option<WidgetId> {
        self.entries
            .iter()
            .find(|entry| entry.window == window)
            .map(|entry| entry.child)
    }

    /// The actions the UI has to carry out (raising an activated child).
    pub(crate) fn take_actions(&mut self) -> Vec<MdiAction> {
        std::mem::take(&mut self.actions)
    }

    /// Renames a child's frame; silent. [`Ui::mdi_set_title`](crate::Ui::mdi_set_title)
    /// updates the frame and the host together.
    pub(crate) fn set_window_title(&mut self, window: MdiWindowId, title: impl Into<String>) {
        if let Some(entry) = self.entry_mut(window) {
            entry.title = title.into();
        }
    }

    /// Every child in creation order, which is also the order of the Window menu list.
    pub fn windows(&self) -> Vec<MdiWindowInfo> {
        self.entries
            .iter()
            .map(|entry| MdiWindowInfo {
                id: entry.window,
                caption: entry.title.clone(),
                state: entry.state,
                active: self.active == Some(entry.window),
                rect: entry.rect,
            })
            .collect()
    }

    /// The active child, if any.
    pub fn active_window(&self) -> Option<MdiWindowId> {
        self.active
    }

    /// The number of child windows.
    pub fn window_count(&self) -> usize {
        self.entries.len()
    }

    /// The client area inside the sunken workspace border, in the host's coordinates.
    pub fn client_rect(&self) -> Rect {
        workspace(self.base.size())
    }

    /// `window`'s frame rectangle in the host's coordinates.
    pub fn window_rect(&self, window: MdiWindowId) -> Option<Rect> {
        self.entries
            .iter()
            .find(|entry| entry.window == window)
            .map(|entry| entry.rect)
    }

    /// Makes `window` active and raises it; silent.
    pub fn activate(&mut self, window: MdiWindowId) -> bool {
        self.activate_quiet(window)
    }

    /// Applies `state` to `window` without sending a message; a maximized window comes to the
    /// front and minimizing the active window activates the next one.
    pub fn set_window_state(&mut self, window: MdiWindowId, state: MdiWindowState) -> bool {
        let Some(entry) = self.entries.iter().find(|entry| entry.window == window) else {
            return false;
        };
        if entry.state == state {
            return self.activate_quiet(window);
        }
        self.apply_state(window, state);
        if state != MdiWindowState::Minimized {
            self.activate_quiet(window);
        }
        true
    }

    /// Cascades the unminimized children, restoring a maximized one, with Win32's
    /// step of one caption plus frame and a size of about three quarters of the client.
    pub fn cascade(&mut self) {
        let client = workspace(self.base.size());
        if client.is_empty() {
            return;
        }
        let step = self.frame.caption_height() + self.frame.frame_width();
        let width = (client.width * CASCADE_FRACTION / 4).max(120);
        let height =
            (client.height * CASCADE_FRACTION / 4).max(self.frame.min_window_size().height);
        let mut index = 0;
        for entry in &mut self.entries {
            if entry.state == MdiWindowState::Minimized {
                continue;
            }
            entry.state = MdiWindowState::Normal;
            entry.minimized_from = MdiWindowState::Normal;
            let x = client.x + (index * step).min((client.width - width).max(0));
            let y = client.y + (index * step).min((client.height - height).max(0));
            entry.normal = Rect::new(x, y, width.min(client.width), height.min(client.height));
            entry.placed = true;
            index += 1;
        }
    }

    /// Tiles the unminimized children in rows (`MDITILE_HORIZONTAL`): each row is about as
    /// tall as the client divided by the row count.
    pub fn tile_horizontal(&mut self) {
        self.tile(false);
    }

    /// Tiles the unminimized children in columns (`MDITILE_VERTICAL`).
    pub fn tile_vertical(&mut self) {
        self.tile(true);
    }

    fn tile(&mut self, vertical: bool) {
        let client = workspace(self.base.size());
        if client.is_empty() {
            return;
        }
        let count = self
            .entries
            .iter()
            .filter(|entry| entry.state != MdiWindowState::Minimized)
            .count();
        if count == 0 {
            return;
        }
        let count_i = count as i32;
        // Windows tiles into a nearly square grid: columns lead a vertical tiling, rows a
        // horizontal one. (Derived from the documented MDITILE behavior.)
        let (cols, rows) = if vertical {
            let cols = (count as f64).sqrt().ceil() as i32;
            (cols, (count_i + cols - 1) / cols)
        } else {
            let rows = (count as f64).sqrt().ceil() as i32;
            ((count_i + rows - 1) / rows, rows)
        };
        let mut index = 0;
        for entry in &mut self.entries {
            if entry.state == MdiWindowState::Minimized {
                continue;
            }
            entry.state = MdiWindowState::Normal;
            entry.minimized_from = MdiWindowState::Normal;
            let col = index % cols;
            let row = index / cols;
            let x = client.x + client.width * col / cols;
            let y = client.y + client.height * row / rows;
            let right = client.x + client.width * (col + 1) / cols;
            let bottom = client.y + client.height * (row + 1) / rows;
            let rect = Rect::new(x, y, (right - x).max(0), (bottom - y).max(0));
            entry.normal = rect;
            entry.placed = true;
            index += 1;
        }
    }

    /// Re-arranges the minimized children's icon-title bars along the bottom of the client.
    /// The bars are always laid out there; the command repaints them after an app call.
    pub fn arrange_icons(&mut self) {
        for entry in &mut self.entries {
            if entry.state == MdiWindowState::Minimized {
                entry.placed = true;
            }
        }
    }

    /// The separator and numbered child list to append to a Window menu: up to nine
    /// `"1 Title"` items, a check on the active child, then `"More Windows..."` when `more`
    /// is given and there are more than nine children.
    pub fn window_menu_items<F>(&self, activate: F, more: Option<M>) -> Vec<MenuItem<M>>
    where
        F: Fn(MdiWindowId) -> M + 'static,
        M: Clone + 'static,
    {
        if self.entries.is_empty() {
            return Vec::new();
        }
        let mut items = vec![MenuItem::new("-")];
        for (index, entry) in self.entries.iter().take(9).enumerate() {
            items.push(
                MenuItem::new(format!("{} {}", index + 1, entry.title))
                    .checked(self.active == Some(entry.window))
                    .on_click(activate(entry.window)),
            );
        }
        if self.entries.len() > 9
            && let Some(more) = more
        {
            items.push(MenuItem::new(self.mdi.more_windows.as_ref()).on_click(more));
        }
        items
    }

    fn entry_mut(&mut self, window: MdiWindowId) -> Option<&mut Entry> {
        self.entries.iter_mut().find(|entry| entry.window == window)
    }

    fn activate_quiet(&mut self, window: MdiWindowId) -> bool {
        let Some(entry) = self.entries.iter().find(|entry| entry.window == window) else {
            return false;
        };
        self.active = Some(window);
        self.actions.push(MdiAction::Raise { child: entry.child });
        true
    }

    fn activate_user(&mut self, window: MdiWindowId, cx: &mut EventCx<'_, M>) {
        if self.active == Some(window) {
            return;
        }
        self.activate_quiet(window);
        if let Some(message) = &self.on_activate {
            cx.emit(message(window));
        }
        cx.request_redraw();
    }

    fn apply_state(&mut self, window: MdiWindowId, state: MdiWindowState) {
        let Some(position) = self.entries.iter().position(|entry| entry.window == window) else {
            return;
        };
        let child = self.entries[position].child;
        match state {
            MdiWindowState::Minimized => {
                let entry = &mut self.entries[position];
                if entry.state != MdiWindowState::Minimized {
                    entry.minimized_from = entry.state;
                    entry.state = MdiWindowState::Minimized;
                }
                if self.active == Some(window)
                    && let Some(next) = self
                        .entries
                        .iter()
                        .rev()
                        .find(|entry| {
                            entry.window != window && entry.state != MdiWindowState::Minimized
                        })
                        .map(|entry| (entry.window, entry.child))
                {
                    self.active = Some(next.0);
                    self.actions.push(MdiAction::Raise { child: next.1 });
                }
            }
            MdiWindowState::Maximized => {
                let entry = &mut self.entries[position];
                if entry.state == MdiWindowState::Minimized {
                    entry.minimized_from = MdiWindowState::Normal;
                }
                entry.state = MdiWindowState::Maximized;
                self.actions.push(MdiAction::Raise { child });
                self.active = Some(window);
            }
            MdiWindowState::Normal => {
                let entry = &mut self.entries[position];
                entry.state = MdiWindowState::Normal;
                entry.minimized_from = MdiWindowState::Normal;
                self.actions.push(MdiAction::Raise { child });
                self.active = Some(window);
            }
        }
    }

    fn state_user(&mut self, window: MdiWindowId, state: MdiWindowState, cx: &mut EventCx<'_, M>) {
        let previous = self
            .entries
            .iter()
            .find(|entry| entry.window == window)
            .map(|entry| entry.state);
        if previous == Some(state) {
            return;
        }
        self.apply_state(window, state);
        if let Some(message) = &self.on_state_changed {
            cx.emit(message(window, state));
        }
        if let Some(previous) = previous
            && previous != MdiWindowState::Minimized
            && state == MdiWindowState::Minimized
            && let Some(active) = self.active
            && active != window
            && let Some(message) = &self.on_activate
        {
            cx.emit(message(active));
        }
        cx.notify = Some(Notify::Layout);
        cx.request_redraw();
    }

    /// An [`MdiChild`]'s pointer event or a content click, routed from the UI.
    pub(crate) fn mdi_event(&mut self, child: WidgetId, event: MdiEvent, cx: &mut EventCx<'_, M>) {
        let Some(window) = self
            .entries
            .iter()
            .find(|entry| entry.child == child)
            .map(|entry| entry.window)
        else {
            return;
        };
        if event.kind == MdiPointerKind::Activate {
            self.activate_user(window, cx);
            cx.request_redraw();
            return;
        }
        let Some(entry) = self.entries.iter().find(|entry| entry.window == window) else {
            return;
        };
        let rect = entry.rect;
        let state = entry.state;
        let point = rect.origin() + event.point;
        match event.kind {
            MdiPointerKind::Down => {
                self.activate_user(window, cx);
                self.drag = None;
                match state {
                    MdiWindowState::Minimized => {
                        if event.clicks >= 2 {
                            let restore = self
                                .entry_mut(window)
                                .map(|entry| match entry.minimized_from {
                                    MdiWindowState::Minimized => MdiWindowState::Normal,
                                    other => other,
                                })
                                .unwrap_or(MdiWindowState::Normal);
                            self.state_user(window, restore, cx);
                        }
                    }
                    MdiWindowState::Maximized => {}
                    MdiWindowState::Normal => {
                        let layout = frame_layout(rect, &self.frame);
                        match layout.hit_test(point) {
                            Some(Part::Icon) => {
                                if event.clicks >= 2 {
                                    if let Some(message) = &self.on_close {
                                        cx.emit(message(window));
                                    }
                                } else if let Some(icon) = layout.icon_rect() {
                                    let menu = self.child_system_menu(window);
                                    let anchor =
                                        Rect::new(rect.x + icon.x, rect.y + icon.bottom(), 0, 0);
                                    cx.popup_widget_menu(
                                        menu,
                                        anchor,
                                        crate::popup::Placement::Below,
                                    );
                                }
                            }
                            Some(Part::Caption) => {
                                if event.clicks >= 2 {
                                    self.state_user(window, MdiWindowState::Maximized, cx);
                                } else if let Some(rect) = self
                                    .entries
                                    .iter()
                                    .find(|entry| entry.window == window)
                                    .map(|entry| entry.normal)
                                {
                                    self.drag = Some(Drag::Move {
                                        window,
                                        start: point,
                                        rect,
                                        changed: false,
                                    });
                                }
                            }
                            Some(Part::Border(edge)) => {
                                if let Some(rect) = self
                                    .entries
                                    .iter()
                                    .find(|entry| entry.window == window)
                                    .map(|entry| entry.normal)
                                {
                                    self.drag = Some(Drag::Resize {
                                        window,
                                        edge,
                                        start: point,
                                        rect,
                                        changed: false,
                                    });
                                }
                            }
                            Some(Part::Button(button)) => {
                                self.drag = Some(Drag::Button { window, button });
                            }
                            _ => {}
                        }
                    }
                }
            }
            MdiPointerKind::Move => match self.drag {
                Some(Drag::Move {
                    window,
                    start,
                    rect,
                    changed,
                }) => {
                    let delta = point - start;
                    if let Some(entry) = self.entry_mut(window) {
                        entry.normal = rect.translate(delta);
                        entry.placed = true;
                    }
                    self.drag = Some(Drag::Move {
                        window,
                        start,
                        rect,
                        changed: changed || delta != Point::default(),
                    });
                    cx.notify = Some(Notify::Layout);
                    cx.request_redraw();
                }
                Some(Drag::Resize {
                    window,
                    edge,
                    start,
                    rect,
                    changed,
                }) => {
                    let delta = point - start;
                    let size = frame::resize_rect(rect, edge, delta, self.frame.min_window_size());
                    if let Some(entry) = self.entry_mut(window) {
                        entry.normal = size;
                    }
                    self.drag = Some(Drag::Resize {
                        window,
                        edge,
                        start,
                        rect,
                        changed: changed || size != rect,
                    });
                    cx.notify = Some(Notify::Layout);
                    cx.request_redraw();
                }
                _ => {}
            },
            MdiPointerKind::Up => {
                let drag = self.drag.take();
                match drag {
                    Some(Drag::Button { window, button }) => {
                        if state == MdiWindowState::Normal {
                            let layout = frame_layout(rect, &self.frame);
                            let hit = layout
                                .button_rect(button)
                                .is_some_and(|button| button.contains(point));
                            if hit {
                                match button {
                                    CaptionButton::Minimize => {
                                        self.state_user(window, MdiWindowState::Minimized, cx)
                                    }
                                    CaptionButton::Maximize => {
                                        self.state_user(window, MdiWindowState::Maximized, cx)
                                    }
                                    CaptionButton::Restore => {
                                        self.state_user(window, MdiWindowState::Normal, cx)
                                    }
                                    CaptionButton::Close => {
                                        if let Some(message) = &self.on_close {
                                            cx.emit(message(window));
                                        }
                                    }
                                    CaptionButton::Help => {}
                                }
                            }
                        }
                    }
                    Some(Drag::Move {
                        changed, window, ..
                    })
                    | Some(Drag::Resize {
                        changed, window, ..
                    }) => {
                        if changed
                            && let Some(message) = &self.on_bounds_changed
                            && let Some(entry) = self.entries.iter().find(|e| e.window == window)
                        {
                            cx.emit(message(window, entry.normal));
                        }
                    }
                    None => {}
                }
            }
            MdiPointerKind::Activate => {}
        }
    }

    fn place_unplaced(&mut self, client: Rect) {
        let step = self.frame.caption_height() + self.frame.frame_width();
        let width = (client.width * CASCADE_FRACTION / 4).max(120);
        let height =
            (client.height * CASCADE_FRACTION / 4).max(self.frame.min_window_size().height);
        let mut index = self.entries.iter().filter(|entry| entry.placed).count() as i32;
        for entry in &mut self.entries {
            if entry.placed {
                continue;
            }
            let x = client.x + (index * step).min((client.width - width).max(0));
            let y = client.y + (index * step).min((client.height - height).max(0));
            entry.normal = Rect::new(x, y, width.min(client.width), height.min(client.height));
            entry.placed = true;
            index += 1;
        }
    }
}

impl<M: 'static> Default for MdiHost<M> {
    fn default() -> Self {
        Self::new()
    }
}

impl<M: 'static> crate::Container for MdiHost<M> {}

impl<M: 'static> WidgetImpl<M> for MdiHost<M> {
    fn base(&self) -> &Base {
        &self.base
    }

    fn base_mut(&mut self) -> &mut Base {
        &mut self.base
    }

    fn localize(&mut self, strings: &crate::strings::Strings, _locale: &crate::strings::Locale) {
        if self.system_menu != strings.system_menu {
            self.system_menu = strings.system_menu.clone();
        }
        if self.mdi != strings.mdi {
            self.mdi = strings.mdi.clone();
        }
    }

    fn accessible(&self) -> Accessible {
        Accessible {
            role: Role::MdiClient,
            name: "MDI client".to_owned(),
            value: self.active.and_then(|active| {
                self.entries
                    .iter()
                    .find(|entry| entry.window == active)
                    .map(|entry| entry.title.clone())
            }),
            checked: None,
            description: None,
        }
    }

    fn is_container(&self) -> bool {
        true
    }

    fn custom_layout(
        &mut self,
        size: Size,
        children: &[WidgetId],
        _font: Option<&crate::Font>,
        _style: crate::text::TextStyle,
        metrics: &ThemeMetrics,
    ) -> Option<Vec<ChildPlacement>> {
        self.frame = FrameSizes::from_metrics(metrics);
        let client = workspace(size);
        if !client.is_empty() && self.entries.iter().any(|entry| !entry.placed) {
            self.place_unplaced(client);
        }
        let icon_height = if client.is_empty() {
            ICON_BAR_WIDTH / 4
        } else {
            self.frame.caption_height()
        };
        let per_row = ((client.width - ICON_BAR_GAP) / (ICON_BAR_WIDTH + ICON_BAR_GAP)).max(1);
        // Icons are arranged in creation order (the Window menu's order), not z-order, so
        // activating a window does not reshuffle the bars.
        let mut icon_rects = vec![None; self.entries.len()];
        let mut icon = 0;
        for (position, entry) in self.entries.iter().enumerate() {
            if entry.state != MdiWindowState::Minimized {
                continue;
            }
            let column = icon % per_row;
            let row = icon / per_row;
            icon += 1;
            icon_rects[position] = Some(Rect::new(
                client.x + column * (ICON_BAR_WIDTH + ICON_BAR_GAP),
                client.bottom() - (row + 1) * (icon_height + ICON_BAR_GAP) - ICON_BAR_GAP,
                ICON_BAR_WIDTH.min(client.width),
                icon_height,
            ));
        }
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
            let Some(position) = self.entries.iter().position(|entry| entry.child == *child) else {
                continue;
            };
            let active = self.active == Some(self.entries[position].window);
            let rect = match self.entries[position].state {
                MdiWindowState::Normal => self.entries[position].normal,
                MdiWindowState::Maximized => client,
                MdiWindowState::Minimized => icon_rects[position].unwrap_or_default(),
            };
            let entry = &mut self.entries[position];
            entry.rect = rect;
            placements[index] = ChildPlacement {
                rect,
                visible: true,
                active,
                document: false,
                pinned: false,
                tabbed: false,
                mdi: Some(entry.state),
            };
        }
        Some(placements)
    }

    fn paint(&self, cx: &mut PaintCx<'_>) {
        let rect = cx.rect;
        let workspace = cx.scheme.app_workspace;
        cx.list().fill_rect(rect, workspace);
        cx.edge(rect, Edge::Sunken);
    }

    fn menu_command(&mut self, command: u64, cx: &mut EventCx<'_, M>) {
        self.child_system_command(command, cx);
    }

    fn dialog_key(&mut self, event: &KeyEvent, cx: &mut EventCx<'_, M>) -> bool {
        if !event.pressed || !event.modifiers.command() || event.modifiers.alt {
            return false;
        }
        match event.key {
            Key::F(6) if !event.modifiers.shift => {
                self.cycle(true, cx);
                true
            }
            Key::F(6) => {
                self.cycle(false, cx);
                true
            }
            Key::F(4) => {
                if let Some(active) = self.active
                    && let Some(message) = &self.on_close
                {
                    cx.emit(message(active));
                }
                true
            }
            _ => false,
        }
    }
}

impl<M: 'static> MdiHost<M> {
    /// The system-menu command value for `window` and operation `op`.
    fn system_command(window: MdiWindowId, op: u64) -> u64 {
        (window.0 << 8) | op
    }

    /// The standard window menu an MDI child's icon opens.
    fn child_system_menu(&self, window: MdiWindowId) -> Menu<M> {
        let Some(entry) = self.entries.iter().find(|entry| entry.window == window) else {
            return Menu::new();
        };
        let state = entry.state;
        let item = |caption: &str, op: u64, enabled: bool| {
            MenuItem::new(caption)
                .command(Self::system_command(window, op))
                .enabled(enabled)
        };
        let system = &self.system_menu;
        Menu::new()
            .item(item(
                system.restore.as_ref(),
                0,
                state != MdiWindowState::Normal,
            ))
            .item(item(
                system.move_item.as_ref(),
                1,
                state == MdiWindowState::Normal,
            ))
            .item(item(
                system.size.as_ref(),
                2,
                state == MdiWindowState::Normal,
            ))
            .item(item(
                system.minimize.as_ref(),
                3,
                state != MdiWindowState::Minimized,
            ))
            .item(item(
                system.maximize.as_ref(),
                4,
                state != MdiWindowState::Maximized,
            ))
            .separator()
            .item(
                MenuItem::new(system.close.as_ref())
                    .command(Self::system_command(window, 5))
                    .with_shortcut(crate::menu::Shortcut::new(
                        Key::F(4),
                        crate::input::Modifiers::command_modifier(),
                    ))
                    .default(true),
            )
            .separator()
            .item(
                MenuItem::new(self.mdi.next.as_ref())
                    .command(Self::system_command(window, 6))
                    .with_shortcut(crate::menu::Shortcut::new(
                        Key::F(6),
                        crate::input::Modifiers::command_modifier(),
                    ))
                    .enabled(self.entries.len() > 1),
            )
    }

    /// Runs a command from a child's system menu.
    fn child_system_command(&mut self, command: u64, cx: &mut EventCx<'_, M>) {
        let window = MdiWindowId(command >> 8);
        let Some(entry) = self.entries.iter().find(|entry| entry.window == window) else {
            return;
        };
        let restore = match entry.state {
            MdiWindowState::Minimized => entry.minimized_from,
            _ => MdiWindowState::Normal,
        };
        match command & 0xff {
            0 => self.state_user(window, restore, cx),
            1 | 2 => {}
            3 => self.state_user(window, MdiWindowState::Minimized, cx),
            4 => self.state_user(window, MdiWindowState::Maximized, cx),
            5 => {
                if let Some(message) = &self.on_close {
                    cx.emit(message(window));
                }
            }
            6 => self.cycle(true, cx),
            _ => {}
        }
    }

    fn cycle(&mut self, forward: bool, cx: &mut EventCx<'_, M>) {
        if self.entries.len() < 2 {
            return;
        }
        let current = self
            .active
            .and_then(|active| self.entries.iter().position(|entry| entry.window == active))
            .unwrap_or(0);
        let next = if forward {
            (current + 1) % self.entries.len()
        } else {
            (current + self.entries.len() - 1) % self.entries.len()
        };
        let window = self.entries[next].window;
        let state = self.entries[next].state;
        self.activate_user(window, cx);
        if state == MdiWindowState::Minimized {
            let restore = self.entries[next].minimized_from;
            self.state_user(window, restore, cx);
        }
        cx.notify = Some(Notify::Layout);
        cx.request_redraw();
    }
}

impl<M: 'static> Widget<M> for MdiHost<M> {}

fn workspace(size: Size) -> Rect {
    Rect::new(2, 2, (size.width - 4).max(0), (size.height - 4).max(0))
}

fn frame_layout(rect: Rect, sizes: &FrameSizes) -> FrameLayout {
    let mut layout = FrameLayout::new(
        rect,
        frame::WindowState::Normal,
        sizes,
        BorderStyle::Sizeable,
    );
    layout.icon = true;
    layout
}

/// One framed child window. Its content is a child widget aligned to the client area; a
/// maximized child draws no frame, and a minimized one is the 160 px icon-title bar.
pub struct MdiChild {
    base: Base,
    title: String,
    icon: Image,
    /// Whether `icon` is the built-in window glyph, painted in scheme colors.
    icon_is_default: bool,
    state: MdiWindowState,
    active: bool,
    /// The frame sizes from the last layout, for hit testing and cursors.
    frame: FrameSizes,
    hot: Option<CaptionButton>,
    pressed: Option<CaptionButton>,
    /// The press started on the frame, so moves go to the host even outside the child.
    dragging: bool,
}

impl MdiChild {
    /// A normal child window titled `title`.
    ///
    /// # Examples
    ///
    /// ```no_run
    /// # use bevel::{MdiChild, MdiHost, Memo, Ui};
    /// # fn build(ui: &mut Ui<()>) {
    /// let host = ui.form().add(MdiHost::new());
    /// ui.mdi_add(host, MdiChild::new("Notes.txt"), Memo::new(""));
    /// # }
    /// ```
    pub fn new(title: impl Into<String>) -> Self {
        Self {
            base: Base::with_size(320, 220),
            title: title.into(),
            icon: default_icon(),
            icon_is_default: true,
            state: MdiWindowState::Normal,
            active: false,
            frame: FrameSizes::from_metrics(&ThemeMetrics::default()),
            hot: None,
            pressed: None,
            dragging: false,
        }
    }

    common_widget_methods!();

    /// Uses `icon` as the 16×16 system-menu icon instead of the built-in window glyph.
    pub fn with_icon(mut self, icon: Image) -> Self {
        self.icon = icon;
        self.icon_is_default = false;
        self
    }

    /// The frame title.
    #[doc(alias = "title")]
    pub fn caption(&self) -> &str {
        &self.title
    }

    /// Renames the frame without sending a message.
    #[doc(alias = "title")]
    pub fn set_caption(&mut self, title: impl Into<String>) {
        self.title = title.into();
    }

    /// The system-menu icon in the caption (and the form menu bar while maximized).
    pub fn icon(&self) -> &Image {
        &self.icon
    }

    /// The child's state.
    pub fn state(&self) -> MdiWindowState {
        self.state
    }

    fn content_rect(&self, size: Size) -> Rect {
        match self.state {
            MdiWindowState::Maximized => Rect::from_origin_size(Point::default(), size),
            MdiWindowState::Minimized => Rect::default(),
            MdiWindowState::Normal => {
                frame_layout(Rect::from_origin_size(Point::default(), size), &self.frame).client
            }
        }
    }

    fn update_hot<M: 'static>(&mut self, part: Option<Part>, cx: &mut EventCx<'_, M>) {
        let hot = match part {
            Some(Part::Button(button)) => Some(button),
            _ => None,
        };
        if hot != self.hot {
            self.hot = hot;
            cx.request_redraw();
        }
    }
}

impl<M: 'static> WidgetImpl<M> for MdiChild {
    fn base(&self) -> &Base {
        &self.base
    }

    fn base_mut(&mut self) -> &mut Base {
        &mut self.base
    }

    fn accessible(&self) -> Accessible {
        Accessible {
            role: Role::Window,
            name: self.title.clone(),
            value: Some(self.state.name().to_owned()),
            checked: None,
            description: None,
        }
    }

    fn is_container(&self) -> bool {
        true
    }

    fn is_mdi_child(&self) -> bool {
        true
    }

    fn set_mdi_hint(&mut self, active: bool, state: MdiWindowState) {
        if self.state != state {
            self.hot = None;
            self.pressed = None;
        }
        self.active = active;
        self.state = state;
    }

    fn custom_layout(
        &mut self,
        size: Size,
        children: &[WidgetId],
        _font: Option<&crate::Font>,
        _style: crate::text::TextStyle,
        metrics: &ThemeMetrics,
    ) -> Option<Vec<ChildPlacement>> {
        self.frame = FrameSizes::from_metrics(metrics);
        let rect = self.content_rect(size);
        let visible = self.state != MdiWindowState::Minimized;
        Some(
            children
                .iter()
                .map(|_| ChildPlacement {
                    rect,
                    visible,
                    active: false,
                    document: true,
                    pinned: false,
                    tabbed: false,
                    mdi: None,
                })
                .collect(),
        )
    }

    fn children_clip(&self, size: Size) -> Rect {
        self.content_rect(size)
    }

    fn paint(&self, cx: &mut PaintCx<'_>) {
        let rect = cx.rect;
        match self.state {
            MdiWindowState::Maximized => {
                let face = cx.scheme.button_face;
                cx.list().fill_rect(rect, face);
            }
            MdiWindowState::Minimized => self.paint_minimized(cx),
            MdiWindowState::Normal => {
                let sizes = FrameSizes::resolve(cx.scheme, cx.theme());
                let layout = frame_layout(rect, &sizes);
                let look = FrameLook {
                    active: self.active,
                    pressed: self.pressed,
                    hot: self.hot,
                    icon: Some(&self.icon),
                    default_icon: self.icon_is_default,
                    scheme: cx.scheme,
                };
                frame::paint(cx, &layout, &look, &self.title);
            }
        }
    }

    fn cursor(&self, point: Point) -> crate::widget::Cursor {
        if self.state != MdiWindowState::Normal {
            return crate::widget::Cursor::Arrow;
        }
        match frame_layout(
            Rect::from_origin_size(Point::default(), self.base.size()),
            &self.frame,
        )
        .hit_test(point)
        {
            Some(Part::Border(edge)) => match edge {
                FrameEdge::North | FrameEdge::South => crate::widget::Cursor::ResizeVertical,
                FrameEdge::East | FrameEdge::West => crate::widget::Cursor::ResizeHorizontal,
                FrameEdge::NorthWest | FrameEdge::SouthEast => {
                    crate::widget::Cursor::ResizeNorthWestSouthEast
                }
                FrameEdge::NorthEast | FrameEdge::SouthWest => {
                    crate::widget::Cursor::ResizeNorthEastSouthWest
                }
            },
            _ => crate::widget::Cursor::Arrow,
        }
    }

    fn descendant_pointer(&mut self, cx: &mut EventCx<'_, M>) {
        cx.notify = Some(Notify::Mdi(MdiEvent {
            kind: MdiPointerKind::Activate,
            point: Point::default(),
            clicks: 1,
        }));
    }

    fn pointer(&mut self, event: PointerEvent, cx: &mut EventCx<'_, M>) {
        if self.state != MdiWindowState::Normal {
            if event.kind == PointerKind::Down {
                cx.notify = Some(Notify::Mdi(MdiEvent {
                    kind: MdiPointerKind::Down,
                    point: event.position,
                    clicks: event.clicks,
                }));
            }
            return;
        }
        let size = self.base.size();
        let layout = frame_layout(Rect::from_origin_size(Point::default(), size), &self.frame);
        let part = layout.hit_test(event.position);
        match event.kind {
            PointerKind::Enter | PointerKind::Move => {
                self.update_hot(part, cx);
            }
            PointerKind::Leave => {
                if self.hot.take().is_some() {
                    cx.request_redraw();
                }
            }
            PointerKind::Down => {
                self.update_hot(part, cx);
                self.dragging = matches!(
                    part,
                    Some(Part::Caption) | Some(Part::Border(_)) | Some(Part::Icon)
                );
                self.pressed = match part {
                    Some(Part::Button(button)) => Some(button),
                    _ => None,
                };
                cx.notify = Some(Notify::Mdi(MdiEvent {
                    kind: MdiPointerKind::Down,
                    point: event.position,
                    clicks: event.clicks,
                }));
                cx.request_redraw();
            }
            PointerKind::Up => {
                self.dragging = false;
                self.pressed = None;
                cx.notify = Some(Notify::Mdi(MdiEvent {
                    kind: MdiPointerKind::Up,
                    point: event.position,
                    clicks: event.clicks,
                }));
                cx.request_redraw();
            }
        }
        if event.kind == PointerKind::Move && self.dragging {
            cx.notify = Some(Notify::Mdi(MdiEvent {
                kind: MdiPointerKind::Move,
                point: event.position,
                clicks: event.clicks,
            }));
        }
    }
}

impl MdiChild {
    fn paint_minimized(&self, cx: &mut PaintCx<'_>) {
        let rect = cx.rect;
        let scheme = cx.scheme;
        let state = if self.active {
            PartState::Active
        } else {
            PartState::Inactive
        };
        let border = if self.active {
            scheme.active_border
        } else {
            scheme.inactive_border
        };
        cx.list().fill_rect(rect, border);
        let inner = rect.inset(1);
        if inner.is_empty() {
            return;
        }
        if !cx.nine_slice_part("Window", "Caption", state, inner) {
            let (from, to) = if self.active {
                (scheme.active_caption, scheme.gradient_active_caption)
            } else {
                (scheme.inactive_caption, scheme.gradient_inactive_caption)
            };
            cx.list().fill_rect(inner, to);
            cx.list().fill_gradient_h(inner, from, to);
        }
        // The 16 px system-menu icon, then the title in the caption face.
        let icon = Rect::new(
            inner.x + 2,
            inner.y + ((inner.height - 16) / 2).max(0),
            16,
            16,
        );
        if icon.bottom() <= inner.bottom() {
            if self.icon_is_default {
                frame::paint_default_icon(cx, icon, scheme);
            } else {
                cx.image(icon, &self.icon);
            }
        }
        let text_x = icon.right() + 2;
        let classic = if self.active {
            scheme.caption_text
        } else {
            scheme.inactive_caption_text
        };
        let color = cx.text_color("Window", "Caption", state, classic);
        let style = cx.caption_style();
        let text = crate::text::parse_mnemonic(&self.title).0;
        let area = Rect::new(
            text_x,
            inner.y,
            (inner.right() - text_x).max(0),
            inner.height,
        );
        let height = cx.measure(&text, style).height;
        cx.list().push_clip(area);
        cx.text(
            Point::new(area.x, area.y + (area.height - height) / 2),
            &text,
            color,
            style,
            None,
        );
        cx.list().pop_clip();
    }
}

impl<M: 'static> Widget<M> for MdiChild {}

impl crate::Container for MdiChild {}

/// A 16×16 window glyph for MDI child captions: an original drawing, not copied art. The
/// default paints in the active scheme's icon colors; this image backs `icon_image()`.
fn default_icon() -> Image {
    const ROWS: [&str; 14] = [
        "................",
        "..BBBBBBBBBBBB..",
        "..BTTTTTTTTTTB..",
        "..BTTTTTTTTTTB..",
        "..BTTTTTTTTTTB..",
        "..BBBBBBBBBBBB..",
        "..BWWWWWWWWWWB..",
        "..BWWWWWWWWWWB..",
        "..BWWWWWWWWWWB..",
        "..BWWWWWWWWWWB..",
        "..BWWWWWWWWWWB..",
        "..BWWWWWWWWWWB..",
        "..BBBBBBBBBBBB..",
        "................",
    ];
    let standard = crate::theme::classic::Scheme::windows_standard();
    let mut rgba = vec![0u8; 16 * 16 * 4];
    for (y, row) in ROWS.iter().enumerate() {
        for (x, pixel) in row.chars().enumerate() {
            let color = match pixel {
                'B' => standard.icon_border,
                'T' => standard.icon_title,
                'W' => standard.icon_face,
                _ => continue,
            };
            let offset = ((y + 1) * 16 + x) * 4;
            rgba[offset..offset + 4].copy_from_slice(&[color.r, color.g, color.b, 0xff]);
        }
    }
    Image::from_rgba(16, 16, rgba).expect("a 16×16 glyph")
}
