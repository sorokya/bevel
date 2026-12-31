//! Wiring bevel's accessibility data to AccessKit (DESIGN.md §11, docs/milestones/M6.md).
//!
//! The tree is built lazily from the retained widget tree on the platform adapter's first
//! request, and only rebuilt when something in the window changed. Updates are diffs against
//! the previous node map, so unchanged windows and idle frames send nothing.
//!
//! Desktop popups and menus have their own native windows, so each window has its own
//! AccessKit adapter and tree. Popups drawn inside a host (the browser-style virtual desktop
//! and the headless harness) are attached to their owner form's tree.

use std::{
    collections::HashMap,
    sync::{Arc, Mutex},
};

#[cfg(any(
    target_os = "linux",
    target_os = "dragonfly",
    target_os = "freebsd",
    target_os = "openbsd",
    target_os = "netbsd"
))]
use accesskit::DeactivationHandler;
use accesskit::{
    Action, ActionData, ActionRequest, Node, NodeId, Rect as AkRect, Role as AkRole, Toggled,
    TreeId, TreeInfo, TreeUpdate,
};
#[cfg(any(
    windows,
    any(
        target_os = "linux",
        target_os = "dragonfly",
        target_os = "freebsd",
        target_os = "openbsd",
        target_os = "netbsd"
    )
))]
use accesskit::{ActionHandler, ActivationHandler};
use winit::{event::WindowEvent, event_loop::EventLoopProxy, window::WindowId};

use super::{Host, HostKind, HostWindow, layouts, popups};
use crate::{
    app::{FocusReason, FormId, Ui},
    frame::{BorderStyle, FrameLayout},
    geometry::{Point, Rect},
    menu::{self, Menu, Source},
    popup::{PopupEntry, PopupId, PopupOwner},
    text::parse_mnemonic,
    widget::{AccessibilityCx, AccessibleChild, WidgetId},
};

// --- Events from platform adapters ------------------------------------------------

/// Work an adapter's handler queued for the main thread. On Unix the handlers run on
/// another thread; on Windows the initial-tree request can arrive inside `WM_GETOBJECT`
/// and needs to be sent to the event loop rather than answered re-entrantly.
#[cfg(all(feature = "accessibility", not(target_arch = "wasm32")))]
#[cfg_attr(
    not(any(
        windows,
        any(
            target_os = "linux",
            target_os = "dragonfly",
            target_os = "freebsd",
            target_os = "openbsd",
            target_os = "netbsd"
        )
    )),
    allow(dead_code)
)]
#[derive(Debug)]
pub(super) enum A11yEvent {
    Activate(WindowId),
    #[cfg(any(
        target_os = "linux",
        target_os = "dragonfly",
        target_os = "freebsd",
        target_os = "openbsd",
        target_os = "netbsd"
    ))]
    Deactivate(WindowId),
    Action(WindowId, ActionRequest),
}

#[cfg_attr(
    not(any(
        windows,
        any(
            target_os = "linux",
            target_os = "dragonfly",
            target_os = "freebsd",
            target_os = "openbsd",
            target_os = "netbsd"
        )
    )),
    allow(dead_code)
)]
#[derive(Clone)]
struct EventSink {
    window_id: WindowId,
    events: Arc<Mutex<Vec<A11yEvent>>>,
    proxy: Option<EventLoopProxy>,
}

#[cfg_attr(
    not(any(
        windows,
        any(
            target_os = "linux",
            target_os = "dragonfly",
            target_os = "freebsd",
            target_os = "openbsd",
            target_os = "netbsd"
        )
    )),
    allow(dead_code)
)]
impl EventSink {
    fn push(&self, event: A11yEvent) {
        self.events
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .push(event);
        if let Some(proxy) = &self.proxy {
            proxy.wake_up();
        }
    }
}

#[cfg(any(
    windows,
    any(
        target_os = "linux",
        target_os = "dragonfly",
        target_os = "freebsd",
        target_os = "openbsd",
        target_os = "netbsd"
    )
))]
struct Activation(EventSink);

#[cfg(any(
    windows,
    any(
        target_os = "linux",
        target_os = "dragonfly",
        target_os = "freebsd",
        target_os = "openbsd",
        target_os = "netbsd"
    )
))]
impl ActivationHandler for Activation {
    fn request_initial_tree(&mut self) -> Option<TreeUpdate> {
        self.0.push(A11yEvent::Activate(self.0.window_id));
        None
    }
}

#[cfg(any(
    windows,
    any(
        target_os = "linux",
        target_os = "dragonfly",
        target_os = "freebsd",
        target_os = "openbsd",
        target_os = "netbsd"
    )
))]
struct ActionRouter(EventSink);

#[cfg(any(
    windows,
    any(
        target_os = "linux",
        target_os = "dragonfly",
        target_os = "freebsd",
        target_os = "openbsd",
        target_os = "netbsd"
    )
))]
impl ActionHandler for ActionRouter {
    fn do_action(&mut self, request: ActionRequest) {
        self.0.push(A11yEvent::Action(self.0.window_id, request));
    }
}

#[cfg(any(
    target_os = "linux",
    target_os = "dragonfly",
    target_os = "freebsd",
    target_os = "openbsd",
    target_os = "netbsd"
))]
struct Deactivation(EventSink);

#[cfg(any(
    target_os = "linux",
    target_os = "dragonfly",
    target_os = "freebsd",
    target_os = "openbsd",
    target_os = "netbsd"
))]
impl DeactivationHandler for Deactivation {
    fn deactivate_accessibility(&mut self) {
        self.0.push(A11yEvent::Deactivate(self.0.window_id));
    }
}

// --- Platform adapters ------------------------------------------------------------

#[cfg(any(
    target_os = "linux",
    target_os = "dragonfly",
    target_os = "freebsd",
    target_os = "openbsd",
    target_os = "netbsd"
))]
struct PlatformAdapter {
    inner: accesskit_unix::Adapter,
}

#[cfg(windows)]
struct PlatformAdapter {
    inner: accesskit_windows::SubclassingAdapter,
}

// macOS needs accesskit_macos's `SubclassingAdapter::new(*mut c_void, ...)`, which is unsafe;
// bevel denies unsafe code. The blocker and the options are recorded in M6.md.
#[cfg(not(any(
    windows,
    target_os = "linux",
    target_os = "dragonfly",
    target_os = "freebsd",
    target_os = "openbsd",
    target_os = "netbsd"
)))]
struct PlatformAdapter;

impl PlatformAdapter {
    fn create(window: &HostWindow, sink: EventSink) -> Option<Self> {
        #[cfg(windows)]
        {
            use accesskit_windows::HWND;
            use winit::raw_window_handle::{HasWindowHandle, RawWindowHandle};
            let winit_window = window.winit()?;
            let handle = winit_window.window_handle().ok()?.as_raw();
            let RawWindowHandle::Win32(handle) = handle else {
                return None;
            };
            let hwnd = HWND(handle.hwnd.get() as *mut _);
            Some(Self {
                inner: accesskit_windows::SubclassingAdapter::new(
                    hwnd,
                    Activation(sink.clone()),
                    ActionRouter(sink),
                ),
            })
        }
        #[cfg(any(
            target_os = "linux",
            target_os = "dragonfly",
            target_os = "freebsd",
            target_os = "openbsd",
            target_os = "netbsd"
        ))]
        {
            let _ = window;
            Some(Self {
                inner: accesskit_unix::Adapter::new(
                    Activation(sink.clone()),
                    ActionRouter(sink.clone()),
                    Deactivation(sink),
                ),
            })
        }
        #[cfg(not(any(
            windows,
            target_os = "linux",
            target_os = "dragonfly",
            target_os = "freebsd",
            target_os = "openbsd",
            target_os = "netbsd"
        )))]
        {
            let _ = (window, sink);
            None
        }
    }

    fn update_if_active(&mut self, update: TreeUpdate) {
        #[cfg(windows)]
        {
            if let Some(events) = self.inner.update_if_active(|| update) {
                events.raise();
            }
        }
        #[cfg(any(
            target_os = "linux",
            target_os = "dragonfly",
            target_os = "freebsd",
            target_os = "openbsd",
            target_os = "netbsd"
        ))]
        {
            self.inner.update_if_active(|| update);
        }
        #[cfg(not(any(
            windows,
            target_os = "linux",
            target_os = "dragonfly",
            target_os = "freebsd",
            target_os = "openbsd",
            target_os = "netbsd"
        )))]
        {
            let _ = update;
        }
    }

    #[cfg(any(
        target_os = "linux",
        target_os = "dragonfly",
        target_os = "freebsd",
        target_os = "openbsd",
        target_os = "netbsd"
    ))]
    fn set_root_window_bounds(&mut self, window: &HostWindow) {
        let Some(winit_window) = window.winit() else {
            return;
        };
        let outer_position = winit_window.outer_position().unwrap_or_default();
        let outer_size = winit_window.outer_size();
        let inner_position = winit_window.surface_position();
        let inner_size = winit_window.surface_size();
        let outer = AkRect::new(
            f64::from(outer_position.x),
            f64::from(outer_position.y),
            f64::from(outer_position.x + outer_size.width as i32),
            f64::from(outer_position.y + outer_size.height as i32),
        );
        let inner = AkRect::new(
            f64::from(inner_position.x),
            f64::from(inner_position.y),
            f64::from(inner_position.x + inner_size.width as i32),
            f64::from(inner_position.y + inner_size.height as i32),
        );
        self.inner.set_root_window_bounds(outer, inner);
    }

    #[cfg(any(
        target_os = "linux",
        target_os = "dragonfly",
        target_os = "freebsd",
        target_os = "openbsd",
        target_os = "netbsd"
    ))]
    fn update_focus_state(&mut self, focused: bool) {
        self.inner.update_window_focus_state(focused);
    }
}

// --- Tree identity ----------------------------------------------------------------

#[derive(Clone, PartialEq, Eq, Hash)]
enum NodeKey {
    Desktop,
    Form(FormId),
    Widget(WidgetId),
    Child(WidgetId, u64),
    MenuBar(FormId),
    BarMenuItem(FormId, usize),
    PopupRoot(PopupId),
    PopupMenu(PopupId),
    PopupMenuItem(NodeId, usize),
}

#[derive(Clone)]
pub(super) enum Target {
    Widget(WidgetId),
    Child { widget: WidgetId, id: u64 },
    BarMenuItem { form: FormId, index: usize },
    OpenMenuItem { level: usize, item: usize },
}

#[derive(Default)]
struct NodeIds {
    ids: HashMap<NodeKey, NodeId>,
    next: u64,
}

impl NodeIds {
    fn id(&mut self, key: NodeKey) -> NodeId {
        if let Some(id) = self.ids.get(&key) {
            return *id;
        }
        self.next += 1;
        let id = NodeId(self.next);
        self.ids.insert(key, id);
        id
    }
}

/// The live accessibility state of one host window.
pub(super) struct HostA11y {
    adapter: Option<PlatformAdapter>,
    activated: bool,
    dirty: bool,
    initialized: bool,
    ids: NodeIds,
    prev: HashMap<NodeId, Node>,
    prev_focus: NodeId,
    targets: HashMap<NodeId, Target>,
}

impl Default for HostA11y {
    fn default() -> Self {
        Self {
            adapter: None,
            activated: false,
            // The first tree starts dirty; it is only built once an adapter asks for it.
            dirty: true,
            initialized: false,
            ids: NodeIds::default(),
            prev: HashMap::new(),
            prev_focus: NodeId(0),
            targets: HashMap::new(),
        }
    }
}

impl HostA11y {
    /// Creates the platform adapter for a newly created hidden window. The window is shown
    /// after this returns (the Windows adapter requires an invisible window at creation).
    pub(super) fn attach(
        &mut self,
        window: &HostWindow,
        proxy: Option<EventLoopProxy>,
        events: Arc<Mutex<Vec<A11yEvent>>>,
    ) {
        let window_id = window.id();
        let sink = EventSink {
            window_id,
            events,
            proxy,
        };
        self.adapter = PlatformAdapter::create(window, sink);
        #[cfg(any(
            target_os = "linux",
            target_os = "dragonfly",
            target_os = "freebsd",
            target_os = "openbsd",
            target_os = "netbsd"
        ))]
        if let Some(adapter) = self.adapter.as_mut() {
            adapter.set_root_window_bounds(window);
        }
    }

    pub(super) fn mark_dirty(&mut self) {
        if self.adapter.is_some() || self.initialized {
            self.dirty = true;
        }
    }

    pub(super) fn mark_dirty_always(&mut self) {
        self.dirty = true;
    }

    pub(super) fn reset_for_activation(&mut self) {
        self.activated = true;
        self.dirty = true;
        self.initialized = false;
        self.prev.clear();
        self.prev_focus = NodeId(0);
    }

    #[cfg(any(
        target_os = "linux",
        target_os = "dragonfly",
        target_os = "freebsd",
        target_os = "openbsd",
        target_os = "netbsd"
    ))]
    pub(super) fn deactivate(&mut self) {
        self.activated = false;
    }

    pub(super) fn process_event(
        &mut self,
        focused: bool,
        window: &HostWindow,
        event: &WindowEvent,
    ) {
        match event {
            #[cfg(any(
                target_os = "linux",
                target_os = "dragonfly",
                target_os = "freebsd",
                target_os = "openbsd",
                target_os = "netbsd"
            ))]
            WindowEvent::Moved(_)
            | WindowEvent::SurfaceResized(_)
            | WindowEvent::ScaleFactorChanged { .. } => {
                if let Some(adapter) = self.adapter.as_mut() {
                    adapter.set_root_window_bounds(window);
                }
                self.mark_dirty();
            }
            WindowEvent::Focused(_) => {
                #[cfg(any(
                    target_os = "linux",
                    target_os = "dragonfly",
                    target_os = "freebsd",
                    target_os = "openbsd",
                    target_os = "netbsd"
                ))]
                if let Some(adapter) = self.adapter.as_mut() {
                    adapter.update_focus_state(focused);
                }
                let _ = (window, focused);
                self.mark_dirty();
            }
            _ => {}
        }
    }

    /// Builds the current tree and returns an incremental update only if it changed.
    pub(super) fn poll_update<M: Send + 'static>(
        &mut self,
        ui: &Ui<M>,
        host: &Host,
        popup_windows: &HashMap<PopupId, popups::PopupWindow>,
    ) -> Option<TreeUpdate> {
        if !self.dirty {
            return None;
        }
        self.dirty = false;
        let built = build_tree(ui, host, popup_windows, &mut self.ids);
        let mut changed = Vec::new();
        let mut current = HashMap::with_capacity(built.nodes.len());
        for (id, node) in built.nodes {
            if self.prev.get(&id) != Some(&node) {
                changed.push((id, node.clone()));
            }
            current.insert(id, node);
        }
        let focus_changed = self.prev_focus != built.focus;
        self.targets = built.targets;
        if !self.initialized || !changed.is_empty() || focus_changed {
            self.prev = current;
            self.prev_focus = built.focus;
            let tree = if !self.initialized {
                let mut info = TreeInfo::new(built.root);
                info.toolkit_name = Some("bevel".to_owned());
                info.toolkit_version = Some(env!("CARGO_PKG_VERSION").to_owned());
                Some(info)
            } else {
                None
            };
            self.initialized = true;
            Some(TreeUpdate {
                nodes: changed,
                tree,
                tree_id: TreeId::ROOT,
                focus: built.focus,
            })
        } else {
            None
        }
    }

    /// Sends a pending incremental update to an active adapter. Does nothing while no
    /// assistive technology has requested the tree.
    pub(super) fn flush<M: Send + 'static>(
        &mut self,
        ui: &Ui<M>,
        host: &Host,
        popup_windows: &HashMap<PopupId, popups::PopupWindow>,
    ) {
        if !self.activated || self.adapter.is_none() {
            return;
        }
        if let Some(update) = self.poll_update(ui, host, popup_windows)
            && let Some(adapter) = self.adapter.as_mut()
        {
            adapter.update_if_active(update);
        }
    }

    pub(super) fn target(&self, node: NodeId) -> Option<Target> {
        self.targets.get(&node).cloned()
    }
}

// --- Tree building ----------------------------------------------------------------

struct BuiltTree {
    root: NodeId,
    focus: NodeId,
    nodes: Vec<(NodeId, Node)>,
    targets: HashMap<NodeId, Target>,
}

fn map_role(role: crate::widget::Role) -> AkRole {
    use crate::widget::Role as R;
    match role {
        R::Label => AkRole::Label,
        R::Link => AkRole::Link,
        R::Button => AkRole::Button,
        R::CheckBox => AkRole::CheckBox,
        R::RadioButton => AkRole::RadioButton,
        R::GroupBox | R::Panel | R::DockHost | R::MdiClient => AkRole::Group,
        R::Edit => AkRole::TextInput,
        R::SpinButton => AkRole::SpinButton,
        R::Memo => AkRole::MultilineTextInput,
        R::ScrollBar => AkRole::ScrollBar,
        R::Slider => AkRole::Slider,
        R::ProgressBar => AkRole::ProgressIndicator,
        R::List => AkRole::List,
        R::ComboBox => AkRole::ComboBox,
        R::Tabs => AkRole::TabList,
        R::Tab => AkRole::Tab,
        R::Splitter => AkRole::Splitter,
        R::Image => AkRole::Image,
        R::ToolBar => AkRole::Toolbar,
        R::ToolBarGrip => AkRole::Group,
        R::StatusBar => AkRole::Status,
        R::Header => AkRole::Header,
        R::Table | R::PropertyGrid => AkRole::Grid,
        R::Cell => AkRole::GridCell,
        R::Tree => AkRole::Tree,
        R::ListItem => AkRole::ListItem,
        R::TreeItem => AkRole::TreeItem,
        R::DockPanel | R::Window => AkRole::Window,
        R::DesignSurface => AkRole::Canvas,
        R::Calendar => AkRole::DateInput,
        R::DateTimePicker => AkRole::DateTimeInput,
        R::MenuBar => AkRole::MenuBar,
        R::Menu => AkRole::Menu,
        R::MenuItem => AkRole::MenuItem,
    }
}

struct Builder<'a, M> {
    ui: &'a Ui<M>,
    host: &'a Host,
    popup_windows: &'a HashMap<PopupId, popups::PopupWindow>,
    ids: &'a mut NodeIds,
    nodes: Vec<(NodeId, Node)>,
    targets: HashMap<NodeId, Target>,
    widget_nodes: HashMap<WidgetId, NodeId>,
    scale: f64,
    layouts: Vec<(FormId, FrameLayout)>,
}

impl<'a, M: Send + 'static> Builder<'a, M> {
    fn new(
        ui: &'a Ui<M>,
        host: &'a Host,
        popup_windows: &'a HashMap<PopupId, popups::PopupWindow>,
        ids: &'a mut NodeIds,
    ) -> Self {
        Self {
            ui,
            host,
            popup_windows,
            ids,
            nodes: Vec::new(),
            targets: HashMap::new(),
            widget_nodes: HashMap::new(),
            scale: f64::from(host.scale.max(1)),
            layouts: layouts(ui, host),
        }
    }

    fn ak_rect(&self, rect: Rect) -> AkRect {
        let s = self.scale;
        AkRect::new(
            f64::from(rect.x) * s,
            f64::from(rect.y) * s,
            f64::from(rect.x + rect.width) * s,
            f64::from(rect.y + rect.height) * s,
        )
    }

    fn push_node(&mut self, id: NodeId, node: Node, target: Option<Target>) {
        if let Some(target) = target {
            self.targets.insert(id, target);
        }
        self.nodes.push((id, node));
    }

    fn form_layout(&self, form: FormId) -> Option<&FrameLayout> {
        self.layouts
            .iter()
            .find(|(id, _)| *id == form)
            .map(|(_, layout)| layout)
    }

    fn form_client_origin(&self, form: FormId) -> Point {
        self.form_layout(form)
            .map(|layout| layout.client.origin())
            .unwrap_or_default()
    }

    fn build(mut self, forms: &[FormId], wrapper: bool) -> BuiltTree {
        let root = if wrapper {
            let id = self.ids.id(NodeKey::Desktop);
            let mut node = Node::new(AkRole::Window);
            node.set_label("bevel");
            node.set_bounds(AkRect::new(
                0.0,
                0.0,
                f64::from(self.host.surface_size.width),
                f64::from(self.host.surface_size.height),
            ));
            let mut children = Vec::new();
            for form in forms {
                let child = self.build_form(*form, false);
                children.push(child);
            }
            node.set_children(children);
            self.push_node(id, node, None);
            id
        } else if let Some(form) = forms.first() {
            self.build_form(*form, true)
        } else {
            let id = self.ids.id(NodeKey::Desktop);
            let node = Node::new(AkRole::Window);
            self.push_node(id, node, None);
            id
        };

        let focus = self
            .host
            .active_form(self.ui)
            .and_then(|form| self.ui.forms.get(form)?.focus)
            .and_then(|widget| self.widget_nodes.get(&widget).copied())
            .unwrap_or(root);
        BuiltTree {
            root,
            focus,
            nodes: std::mem::take(&mut self.nodes),
            targets: std::mem::take(&mut self.targets),
        }
    }

    fn build_form(&mut self, form_id: FormId, root_single: bool) -> NodeId {
        let Some(form) = self.ui.forms.get(form_id) else {
            let id = self.ids.id(NodeKey::Form(form_id));
            let node = Node::new(AkRole::Window);
            self.push_node(id, node, None);
            return id;
        };
        let caption = form.caption.clone();
        let border = form.border;
        let widget_ids = form.children.clone();
        let has_menu = form.menu.is_some();
        let _ = form.focus;
        let layout = self.form_layout(form_id).cloned();
        let form_outer = form.bounds;

        let id = self.ids.id(NodeKey::Form(form_id));
        let role = match border {
            BorderStyle::Dialog | BorderStyle::ResizableDialog => AkRole::Dialog,
            _ => AkRole::Window,
        };
        let mut node = Node::new(role);
        if !caption.is_empty() {
            node.set_label(caption);
        }
        let root_rect = if root_single {
            Rect::new(
                0,
                0,
                self.host.surface_size.width as i32 / self.host.scale.max(1),
                self.host.surface_size.height as i32 / self.host.scale.max(1),
            )
        } else {
            form_outer
        };
        node.set_bounds(self.ak_rect(root_rect));

        let mut children = Vec::new();
        if has_menu {
            self.build_menu_bar(form_id, layout.as_ref(), &mut children);
        }
        for widget in widget_ids {
            if let Some(node_id) = self.build_widget(form_id, widget, false) {
                children.push(node_id);
            }
        }
        // Hosted popups (virtual desktop, headless harness, and the InHost fallback).
        let hosted = popups::hosted_popups(self.ui, self.host, self.popup_windows);
        for (entry, rect) in hosted
            .into_iter()
            .filter(|(entry, _)| entry.form == form_id)
        {
            if let Some(popup_node) = self.build_popup(&entry, rect) {
                children.push(popup_node);
            }
        }
        node.set_children(children);
        self.push_node(id, node, None);
        id
    }

    fn build_menu_bar(
        &mut self,
        form_id: FormId,
        layout: Option<&FrameLayout>,
        children: &mut Vec<NodeId>,
    ) {
        let Some(form) = self.ui.forms.get(form_id) else {
            return;
        };
        let Some(menu) = form.menu.as_ref() else {
            return;
        };
        let Some(layout) = layout else { return };
        let Some(bar_rect) = layout.menu else { return };
        let metrics = self.ui.metrics();
        let font = self.ui.menu_font().cloned();
        let style = self.ui.menu_text_style();
        let Some(bar_layout) = form.menu_bar(bar_rect.width, &metrics, font.as_ref(), style) else {
            return;
        };
        let id = self.ids.id(NodeKey::MenuBar(form_id));
        let mut node = Node::new(AkRole::MenuBar);
        if !form.caption.is_empty() {
            node.set_label(form.caption.clone());
        }
        node.set_bounds(self.ak_rect(bar_rect));
        let open_bar = self.ui.menu.as_ref().and_then(|mode| {
            (mode.form == form_id && mode.source == Source::Bar && mode.bar_open)
                .then_some(mode.bar)
                .flatten()
        });
        let mut items = Vec::new();
        for (index, item) in menu.items.iter().enumerate() {
            if item.is_separator() {
                continue;
            }
            let item_rect = bar_layout
                .items
                .get(index)
                .copied()
                .unwrap_or_default()
                .translate(bar_rect.origin());
            let child_id = self.ids.id(NodeKey::BarMenuItem(form_id, index));
            let mut child = Node::new(AkRole::MenuItem);
            let (name, _) = parse_mnemonic(&item.caption);
            if !name.is_empty() {
                child.set_label(name);
            }
            if item.checked || item.radio {
                child.set_toggled(if item.checked {
                    Toggled::True
                } else {
                    Toggled::False
                });
            }
            if !item.enabled {
                child.set_disabled();
            }
            let has_submenu = item.submenu().is_some_and(|m| !m.items.is_empty());
            if has_submenu {
                child.set_expanded(open_bar == Some(index));
                child.add_action(Action::Expand);
                child.add_action(Action::Collapse);
            }
            if item.enabled {
                child.add_action(Action::Click);
            }
            child.set_bounds(self.ak_rect(item_rect));
            self.push_node(
                child_id,
                child,
                Some(Target::BarMenuItem {
                    form: form_id,
                    index,
                }),
            );
            items.push(child_id);
        }
        node.set_children(items);
        self.push_node(id, node, None);
        children.push(id);
    }

    fn build_widget(&mut self, _form: FormId, widget: WidgetId, in_popup: bool) -> Option<NodeId> {
        if !in_popup && !self.ui.is_shown(widget) {
            return None;
        }
        let entry = self.ui.widgets.get(widget)?;
        let accessible = entry
            .widget
            .accessible_info()
            .with_hint(&entry.widget.base().hint);
        let base = entry.widget.base();
        let font = base.font.clone().or_else(|| self.ui.ui_font().cloned());
        let style = base.text_style(self.ui.ui_text_style());
        let metrics = self.ui.metrics();
        let cx = AccessibilityCx {
            font: font.as_ref(),
            style,
            metrics: &metrics,
            command_bar: self.ui.command_bar_style,
            in_popup,
        };
        let is_tab_sheet =
            entry.widget.tab_caption().is_some() && accessible.role == crate::widget::Role::Panel;
        let child_data = entry.widget.accessible_children(&cx);
        let widget_children = entry.children.clone();
        let entry_form = entry.form;
        let entry_rect = entry.rect;
        let usable = self.ui.is_usable(widget);
        let focusable = self.ui.can_focus(widget);
        let visible_rect = self.ui.visible_rect(widget);
        let client_origin = self.form_client_origin(entry_form);
        let absolute_rect = entry_rect.translate(client_origin);

        let id = self.ids.id(NodeKey::Widget(widget));
        self.widget_nodes.insert(widget, id);

        let mut role = map_role(accessible.role);
        if is_tab_sheet {
            role = AkRole::TabPanel;
        }
        let mut node = Node::new(role);
        if !accessible.name.is_empty() {
            node.set_label(accessible.name);
        }
        if let Some(value) = accessible.value {
            node.set_value(value);
        }
        if let Some(checked) = accessible.checked {
            node.set_toggled(match checked {
                crate::widgets::CheckState::Unchecked => Toggled::False,
                crate::widgets::CheckState::Checked => Toggled::True,
                crate::widgets::CheckState::Grayed => Toggled::Mixed,
            });
        }
        if let Some(description) = accessible.description {
            node.set_description(description);
        }
        if !usable {
            node.set_disabled();
        }
        let bounds = if in_popup {
            visible_rect
        } else {
            visible_rect.translate(client_origin)
        };
        node.set_bounds(self.ak_rect(bounds));

        let kind = accessible.role;
        if focusable {
            node.add_action(Action::Focus);
        }
        if usable {
            match kind {
                crate::widget::Role::Button
                | crate::widget::Role::Link
                | crate::widget::Role::CheckBox
                | crate::widget::Role::RadioButton => {
                    node.add_action(Action::Click);
                }
                crate::widget::Role::Edit
                | crate::widget::Role::Memo
                | crate::widget::Role::SpinButton
                | crate::widget::Role::ComboBox => {
                    node.add_action(Action::SetValue);
                    if kind == crate::widget::Role::Edit || kind == crate::widget::Role::Memo {
                        node.add_action(Action::Click);
                    }
                }
                _ => {}
            }
            node.add_action(Action::ScrollIntoView);
        }

        let mut children = Vec::new();
        if !in_popup {
            for child in widget_children {
                if let Some(child_id) = self.build_widget(entry_form, child, false) {
                    children.push(child_id);
                }
            }
        }
        for child in child_data {
            let child_id = self.ids.id(NodeKey::Child(widget, child.id));
            let child_node = self.build_child_node(
                &child,
                absolute_rect.origin(),
                Some(Target::Child {
                    widget,
                    id: child.id,
                }),
            );
            self.push_node(
                child_id,
                child_node,
                Some(Target::Child {
                    widget,
                    id: child.id,
                }),
            );
            children.push(child_id);
        }
        node.set_children(children);
        self.push_node(id, node, Some(Target::Widget(widget)));
        Some(id)
    }

    fn build_child_node(
        &self,
        child: &AccessibleChild,
        origin: Point,
        _target: Option<Target>,
    ) -> Node {
        let role = map_role(child.role);
        let mut node = Node::new(role);
        if !child.name.is_empty() {
            node.set_label(child.name.clone());
        }
        if let Some(value) = &child.value {
            node.set_value(value.clone());
        }
        if let Some(checked) = child.checked {
            node.set_toggled(match checked {
                crate::widgets::CheckState::Unchecked => Toggled::False,
                crate::widgets::CheckState::Checked => Toggled::True,
                crate::widgets::CheckState::Grayed => Toggled::Mixed,
            });
        }
        if let Some(selected) = child.selected {
            node.set_selected(selected);
        }
        if let Some(expanded) = child.expanded {
            node.set_expanded(expanded);
        }
        if child.disabled {
            node.set_disabled();
        }
        let bounds = child.bounds.translate(origin);
        node.set_bounds(self.ak_rect(bounds));
        if !child.disabled {
            if matches!(
                child.role,
                crate::widget::Role::ListItem
                    | crate::widget::Role::TreeItem
                    | crate::widget::Role::Tab
                    | crate::widget::Role::Cell
                    | crate::widget::Role::Button
                    | crate::widget::Role::Link
                    | crate::widget::Role::CheckBox
                    | crate::widget::Role::RadioButton
            ) {
                node.add_action(Action::Click);
            }
            node.add_action(Action::Focus);
            node.add_action(Action::ScrollIntoView);
            if child.expanded.is_some() {
                node.add_action(Action::Expand);
                node.add_action(Action::Collapse);
            }
        }
        node
    }

    fn build_popup(&mut self, entry: &PopupEntry, rect: Rect) -> Option<NodeId> {
        let origin = rect.origin();
        match entry.owner {
            PopupOwner::Menu(level) => {
                let menu = self.ui.level_menu(level)?;
                let id = self.ids.id(NodeKey::PopupMenu(entry.id));
                let node = self.build_popup_menu_node(id, menu, rect, Some(level));
                self.push_node(id, node, None);
                Some(id)
            }
            PopupOwner::Widget(widget) => {
                let id = self.ids.id(NodeKey::PopupRoot(entry.id));
                let node = self.build_widget_popup_node(id, widget, rect, origin);
                self.push_node(id, node, None);
                Some(id)
            }
            PopupOwner::Hint(_) | PopupOwner::Tooltip => {
                let id = self.ids.id(NodeKey::PopupRoot(entry.id));
                let mut node = Node::new(if matches!(entry.owner, PopupOwner::Tooltip) {
                    AkRole::Tooltip
                } else {
                    AkRole::Window
                });
                node.set_bounds(self.ak_rect(rect));
                self.push_node(id, node, None);
                Some(id)
            }
        }
    }

    fn build_popup_menu_node(
        &mut self,
        id: NodeId,
        menu: &Menu<M>,
        rect: Rect,
        level: Option<usize>,
    ) -> Node {
        let mut node = Node::new(AkRole::Menu);
        node.set_bounds(self.ak_rect(rect));
        let metrics = self.ui.metrics();
        let font = self.ui.menu_font().cloned();
        let style = self.ui.menu_text_style();
        let flat = self.ui.command_bar_style.is_flat();
        let (item_rects, _) = menu::popup_layout(menu, font.as_ref(), style, &metrics, flat);
        let mut children = Vec::new();
        for (index, item) in menu.items.iter().enumerate() {
            if item.is_separator() {
                continue;
            }
            let key = NodeKey::PopupMenuItem(id, index);
            let child_id = self.ids.id(key);
            let mut child = Node::new(AkRole::MenuItem);
            let (name, _) = parse_mnemonic(&item.caption);
            if !name.is_empty() {
                child.set_label(name);
            }
            if item.checked || item.radio {
                child.set_toggled(if item.checked {
                    Toggled::True
                } else {
                    Toggled::False
                });
            }
            if !item.enabled {
                child.set_disabled();
            }
            let has_submenu = item.submenu().is_some_and(|m| !m.items.is_empty());
            if has_submenu {
                child.set_expanded(false);
                child.add_action(Action::Expand);
                child.add_action(Action::Collapse);
            }
            if item.enabled {
                child.add_action(Action::Click);
            }
            let item_rect = item_rects
                .get(index)
                .copied()
                .unwrap_or_default()
                .translate(rect.origin());
            child.set_bounds(self.ak_rect(item_rect));
            let target = level.map(|level| Target::OpenMenuItem { level, item: index });
            self.push_node(child_id, child, target);
            children.push(child_id);
        }
        node.set_children(children);
        node
    }

    fn build_widget_popup_node(
        &mut self,
        id: NodeId,
        widget: WidgetId,
        rect: Rect,
        origin: Point,
    ) -> Node {
        let Some(entry) = self.ui.widgets.get(widget) else {
            let mut node = Node::new(AkRole::Window);
            node.set_bounds(self.ak_rect(rect));
            return node;
        };
        let accessible = entry.widget.accessible_info();
        let base = entry.widget.base();
        let font = base.font.clone().or_else(|| self.ui.ui_font().cloned());
        let style = base.text_style(self.ui.ui_text_style());
        let metrics = self.ui.metrics();
        let cx = AccessibilityCx {
            font: font.as_ref(),
            style,
            metrics: &metrics,
            command_bar: self.ui.command_bar_style,
            in_popup: true,
        };
        let children = entry.widget.accessible_children(&cx);
        let role = match accessible.role {
            crate::widget::Role::ComboBox => AkRole::List,
            _ => AkRole::Window,
        };
        let mut node = Node::new(role);
        let name = if !accessible.name.is_empty() {
            Some(accessible.name.clone())
        } else {
            accessible.value.clone()
        };
        if let Some(name) = name.filter(|n| !n.is_empty()) {
            node.set_label(name);
        }
        node.set_bounds(self.ak_rect(rect));
        let mut child_ids = Vec::new();
        for child in children {
            let child_id = self.ids.id(NodeKey::Child(widget, child.id));
            let child_node = self.build_child_node(
                &child,
                origin,
                Some(Target::Child {
                    widget,
                    id: child.id,
                }),
            );
            self.push_node(
                child_id,
                child_node,
                Some(Target::Child {
                    widget,
                    id: child.id,
                }),
            );
            child_ids.push(child_id);
        }
        node.set_children(child_ids);
        let _ = id;
        node
    }

    fn build_popup_host(mut self, popup_id: PopupId) -> BuiltTree {
        let Some(entry) = self.ui.popup(popup_id).cloned() else {
            let id = self.ids.id(NodeKey::PopupRoot(popup_id));
            let node = Node::new(AkRole::Window);
            self.push_node(id, node, None);
            return BuiltTree {
                root: id,
                focus: id,
                nodes: std::mem::take(&mut self.nodes),
                targets: std::mem::take(&mut self.targets),
            };
        };
        let rect = Rect::from_origin_size(Point::default(), entry.size);
        let root = match entry.owner {
            PopupOwner::Menu(level) => {
                let id = self.ids.id(NodeKey::PopupMenu(popup_id));
                if let Some(menu) = self.ui.level_menu(level) {
                    let node = self.build_popup_menu_node(id, menu, rect, Some(level));
                    self.push_node(id, node, None);
                } else {
                    let mut node = Node::new(AkRole::Menu);
                    node.set_bounds(self.ak_rect(rect));
                    self.push_node(id, node, None);
                }
                id
            }
            PopupOwner::Widget(widget) => {
                let id = self.ids.id(NodeKey::PopupRoot(popup_id));
                let node = self.build_widget_popup_node(id, widget, rect, rect.origin());
                self.push_node(id, node, None);
                id
            }
            PopupOwner::Hint(_) | PopupOwner::Tooltip => {
                let id = self.ids.id(NodeKey::PopupRoot(popup_id));
                let mut node = Node::new(if matches!(entry.owner, PopupOwner::Tooltip) {
                    AkRole::Tooltip
                } else {
                    AkRole::Window
                });
                node.set_bounds(self.ak_rect(rect));
                self.push_node(id, node, None);
                id
            }
        };
        BuiltTree {
            root,
            focus: root,
            nodes: std::mem::take(&mut self.nodes),
            targets: std::mem::take(&mut self.targets),
        }
    }
}

fn build_tree<M: Send + 'static>(
    ui: &Ui<M>,
    host: &Host,
    popup_windows: &HashMap<PopupId, popups::PopupWindow>,
    ids: &mut NodeIds,
) -> BuiltTree {
    match &host.kind {
        HostKind::Popup(popup_id) => {
            Builder::new(ui, host, popup_windows, ids).build_popup_host(*popup_id)
        }
        HostKind::Native(form) => {
            let forms = [*form];
            Builder::new(ui, host, popup_windows, ids).build(&forms, false)
        }
        HostKind::Desktop { z_order } => {
            if z_order.len() <= 1 {
                let forms: Vec<FormId> = z_order.clone();
                Builder::new(ui, host, popup_windows, ids).build(&forms, false)
            } else {
                let forms = z_order.clone();
                Builder::new(ui, host, popup_windows, ids).build(&forms, true)
            }
        }
    }
}

/// Builds a complete TreeUpdate with fresh node ids (used by the headless harness tests and
/// as the initial tree when no persistent state exists yet).
pub(super) fn full_tree_update<M: Send + 'static>(
    ui: &Ui<M>,
    host: &Host,
    popup_windows: &HashMap<PopupId, popups::PopupWindow>,
) -> TreeUpdate {
    let mut ids = NodeIds::default();
    let built = build_tree(ui, host, popup_windows, &mut ids);
    let mut info = TreeInfo::new(built.root);
    info.toolkit_name = Some("bevel".to_owned());
    info.toolkit_version = Some(env!("CARGO_PKG_VERSION").to_owned());
    TreeUpdate {
        nodes: built.nodes,
        tree: Some(info),
        tree_id: TreeId::ROOT,
        focus: built.focus,
    }
}

// --- Headless test helpers and action routing -------------------------------------

/// Runs an accessibility action against a host's current target map.
pub(super) fn perform_action<M: Send + 'static>(
    ui: &mut Ui<M>,
    target: &Target,
    request: &ActionRequest,
) -> bool {
    match request.action {
        Action::Focus => {
            let widget = match target {
                Target::Widget(widget) => Some(*widget),
                Target::Child { widget, .. } => Some(*widget),
                _ => None,
            };
            if let Some(widget) = widget
                && let Some(form) = ui.widgets.get(widget).map(|entry| entry.form)
                && ui.can_focus(widget)
            {
                ui.set_focus(form, Some(widget), FocusReason::Program);
                return true;
            }
            false
        }
        Action::Click => match target {
            Target::Widget(widget) => {
                let Some(form) = ui.widgets.get(*widget).map(|entry| entry.form) else {
                    return false;
                };
                let _ = form;
                let role = ui.widgets[*widget].widget.accessible_info().role;
                let result = ui.with_widget(*widget, |widget, cx| {
                    if matches!(
                        role,
                        crate::widget::Role::Button
                            | crate::widget::Role::Link
                            | crate::widget::Role::CheckBox
                            | crate::widget::Role::RadioButton
                    ) {
                        widget.activate(cx);
                        true
                    } else {
                        widget.a11y_click(0, cx)
                    }
                });
                result.unwrap_or(false)
            }
            Target::Child { widget, id } => ui
                .with_widget(*widget, |widget, cx| widget.a11y_click(*id, cx))
                .unwrap_or(false),
            Target::BarMenuItem { form, index } => ui.accessible_bar_menu_item(*form, *index),
            Target::OpenMenuItem { level, item } => ui.accessible_open_menu_item(*level, *item),
        },
        Action::SetValue => {
            let value = match &request.data {
                Some(ActionData::Value(value)) => value.to_string(),
                Some(ActionData::NumericValue(value)) => {
                    if value.fract() == 0.0 {
                        (*value as i64).to_string()
                    } else {
                        value.to_string()
                    }
                }
                _ => return false,
            };
            match target {
                Target::Widget(widget) | Target::Child { widget, .. } => ui
                    .with_widget(*widget, |widget, cx| widget.a11y_set_value(&value, cx))
                    .unwrap_or(false),
                _ => false,
            }
        }
        Action::Expand | Action::Collapse => {
            let expand = request.action == Action::Expand;
            match target {
                Target::Child { widget, id } => ui
                    .with_widget(*widget, |widget, cx| widget.a11y_expand(*id, expand, cx))
                    .unwrap_or(false),
                Target::Widget(widget) => ui
                    .with_widget(*widget, |widget, cx| widget.a11y_expand(0, expand, cx))
                    .unwrap_or(false),
                Target::BarMenuItem { form, index } => {
                    if expand {
                        ui.accessible_bar_menu_item(*form, *index)
                    } else {
                        ui.close_all_popups();
                        true
                    }
                }
                _ => false,
            }
        }
        Action::ScrollIntoView => match target {
            Target::Widget(widget) => {
                if let Some(form) = ui.widgets.get(*widget).map(|entry| entry.form) {
                    ui.scroll_into_view(form, *widget);
                    true
                } else {
                    false
                }
            }
            Target::Child { widget, id } => {
                let scrolled = ui
                    .with_widget(*widget, |widget, _| widget.a11y_scroll_into_view(*id))
                    .unwrap_or(false);
                if let Some(form) = ui.widgets.get(*widget).map(|entry| entry.form) {
                    ui.scroll_into_view(form, *widget);
                }
                scrolled
            }
            _ => false,
        },
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::menu::MenuItem;

    struct App {
        form: FormId,
        ok: crate::widget::Handle<crate::widgets::Button<u32>>,
        name: crate::widget::Handle<crate::widgets::Edit<u32>>,
        list: crate::widget::Handle<crate::widgets::ListBox<u32>>,
        check: crate::widget::Handle<crate::widgets::CheckBox<u32>>,
        radio: crate::widget::Handle<crate::widgets::RadioButton<u32>>,
        tabs: crate::widget::Handle<crate::widgets::TabControl<u32>>,
        tree: crate::widget::Handle<crate::widgets::TreeView<u32>>,
        grid: crate::widget::Handle<crate::widgets::Grid<u32>>,
        slider: crate::widget::Handle<crate::widgets::TrackBar<u32>>,
        progress: crate::widget::Handle<crate::widgets::ProgressBar>,
        scrollbar: crate::widget::Handle<crate::widgets::ScrollBar<u32>>,
        combo: crate::widget::Handle<crate::widgets::ComboBox<u32>>,
        toolbar: crate::widget::Handle<crate::widgets::ToolBar<u32>>,
        status: crate::widget::Handle<crate::widgets::StatusBar<u32>>,
        disabled: crate::widget::Handle<crate::widgets::Button<u32>>,
        messages: Vec<u32>,
    }

    impl crate::Application for App {
        type Message = u32;
        fn init(ui: &mut Ui<u32>) -> Self {
            let menu = Menu::new().submenu(
                "&File",
                Menu::new()
                    .item(MenuItem::new("&Open").on_click(7))
                    .item(MenuItem::new("&Checked").checked(true).on_click(8)),
            );
            let mut form = ui
                .form()
                .caption("Accessibility")
                .size(640, 480)
                .position(0, 0)
                .menu(menu);
            let ok = form.add(
                crate::widgets::Button::new("&OK")
                    .bounds(8, 8, 75, 25)
                    .on_click(1),
            );
            let name = form.add(
                crate::widgets::Edit::new("hello")
                    .bounds(100, 8, 120, 21)
                    .on_change(|_| 99),
            );
            let list = form.add(
                crate::widgets::ListBox::new()
                    .items(["Alpha", "Beta", "Gamma"])
                    .with_selected(1)
                    .bounds(8, 50, 120, 80)
                    .on_change(|_| 2),
            );
            let check = form.add(
                crate::widgets::CheckBox::new("&Bold")
                    .checked(true)
                    .bounds(140, 50, 100, 20),
            );
            let radio = form.add(
                crate::widgets::RadioButton::new("&One")
                    .checked(true)
                    .bounds(140, 75, 100, 20),
            );
            let mut tree_widget = crate::widgets::TreeView::new();
            tree_widget.set_bounds(8, 140, 180, 140);
            let root = tree_widget.add_root(crate::widgets::TreeNode::new("Root"));
            let child = tree_widget
                .add_child(root, crate::widgets::TreeNode::new("Child"))
                .expect("child");
            tree_widget.expand(root);
            tree_widget.set_selected(Some(child));
            let tree = form.add(tree_widget);
            let mut tab_widget = crate::widgets::TabControl::new().tabs(["One", "Two"]);
            tab_widget.set_bounds(200, 140, 180, 80);
            let tabs = form.add(tab_widget);
            let mut grid_widget =
                crate::widgets::Grid::new().column(crate::widgets::GridColumn::new("Name"));
            grid_widget.set_cells(vec![vec!["A".to_owned()], vec!["B".to_owned()]]);
            grid_widget.set_bounds(400, 140, 180, 80);
            let grid = form.add(grid_widget);
            let slider = form.add(
                crate::widgets::TrackBar::horizontal()
                    .with_range(0, 10)
                    .with_position(4)
                    .bounds(200, 240, 150, 40),
            );
            let progress = form.add(
                crate::widgets::ProgressBar::horizontal()
                    .with_position(50)
                    .bounds(200, 290, 150, 16),
            );
            let scrollbar =
                form.add(crate::widgets::ScrollBar::horizontal().bounds(200, 320, 120, 16));
            let combo = form.add(
                crate::widgets::ComboBox::new()
                    .items(["Red", "Green"])
                    .with_selected(1)
                    .bounds(100, 100, 145, 21),
            );
            let group = form.add(crate::widgets::GroupBox::new("Group").bounds(400, 8, 160, 70));
            form.add_to(
                group,
                crate::widgets::Button::new("Inside")
                    .bounds(12, 18, 75, 25)
                    .on_click(5),
            );
            let toolbar = form.add(
                crate::widgets::ToolBar::new()
                    .button(crate::widgets::ToolButton::new("New").on_click(6))
                    .button(crate::widgets::ToolButton::check("Bold").down(true))
                    .bounds(400, 80, 160, 29),
            );
            let status = form.add(
                crate::widgets::StatusBar::new()
                    .simple_text("Ready")
                    .bounds(0, 430, 640, 20),
            );
            let disabled = form.add(
                crate::widgets::Button::new("Disabled")
                    .enabled(false)
                    .bounds(400, 110, 75, 25),
            );
            let form = form.id();
            ui.focus(ok);
            Self {
                form,
                ok,
                name,
                list,
                check,
                radio,
                tabs,
                tree,
                grid,
                slider,
                progress,
                scrollbar,
                combo,
                toolbar,
                status,
                disabled,
                messages: Vec::new(),
            }
        }
        fn update(&mut self, message: u32, _ui: &mut Ui<u32>) {
            self.messages.push(message);
        }
    }

    fn find_node<'a>(
        tree: &'a TreeUpdate,
        role: AkRole,
        label: &str,
    ) -> Option<(NodeId, &'a Node)> {
        tree.nodes
            .iter()
            .find(|(_, node)| node.role() == role && node.label() == Some(label))
            .map(|(id, node)| (*id, node))
    }

    #[test]
    fn builds_roles_states_bounds_and_focus() {
        let mut h = crate::testing::Harness::<App>::new(700, 520).expect("headless harness");
        let _ = (&h.app().form, h.app().ok, h.app().name, h.app().list);
        let update = h.accessibility_update().expect("a full tree");
        assert!(update.tree.is_some());
        let (ok_id, ok) = find_node(&update, AkRole::Button, "OK").expect("button");
        assert!(ok.supports_action(Action::Click));
        assert!(ok.supports_action(Action::Focus));
        assert_eq!(update.focus, ok_id, "the OK button starts focused");
        let (_, edit) = update
            .nodes
            .iter()
            .find(|(_, n)| n.role() == AkRole::TextInput)
            .map(|(id, n)| (*id, n))
            .expect("edit");
        assert_eq!(edit.value(), Some("hello"));
        assert!(edit.supports_action(Action::SetValue));
        let (_, check) = find_node(&update, AkRole::CheckBox, "Bold").expect("check");
        assert_eq!(check.toggled(), Some(Toggled::True));
        let (_, radio) = find_node(&update, AkRole::RadioButton, "One").expect("radio");
        assert_eq!(radio.toggled(), Some(Toggled::True));
        let (_, item) = find_node(&update, AkRole::ListItem, "Beta").expect("list item");
        assert_eq!(item.is_selected(), Some(true));
        let (_, tree_item) = find_node(&update, AkRole::TreeItem, "Root").expect("tree root");
        assert_eq!(tree_item.is_expanded(), Some(true));
        let (_, tab) = find_node(&update, AkRole::Tab, "One").expect("tab");
        assert_eq!(tab.is_selected(), Some(true));
        let (_, cell) = find_node(&update, AkRole::GridCell, "A").expect("cell");
        assert!(cell.bounds().is_some());
        let (_, slider) = update
            .nodes
            .iter()
            .find(|(_, n)| n.role() == AkRole::Slider)
            .map(|(id, n)| (*id, n))
            .expect("slider");
        assert_eq!(slider.value(), Some("4"));
        let (_, progress) = update
            .nodes
            .iter()
            .find(|(_, n)| n.role() == AkRole::ProgressIndicator)
            .map(|(id, n)| (*id, n))
            .expect("progress");
        assert_eq!(progress.value(), Some("50"));
        assert!(
            update
                .nodes
                .iter()
                .any(|(_, n)| n.role() == AkRole::ScrollBar)
        );
        assert!(
            update
                .nodes
                .iter()
                .any(|(_, n)| n.role() == AkRole::TabList)
        );
        assert!(update.nodes.iter().any(|(_, n)| n.role() == AkRole::Tree));
        assert!(update.nodes.iter().any(|(_, n)| n.role() == AkRole::Grid));
        assert!(update.nodes.iter().any(|(_, n)| n.role() == AkRole::Group));
        assert!(
            update
                .nodes
                .iter()
                .any(|(_, n)| n.role() == AkRole::Toolbar)
        );
        assert!(update.nodes.iter().any(|(_, n)| n.role() == AkRole::Status));
        assert!(
            update
                .nodes
                .iter()
                .any(|(_, n)| n.role() == AkRole::ComboBox)
        );
        let (_, bar) = update
            .nodes
            .iter()
            .find(|(_, n)| n.role() == AkRole::MenuBar)
            .map(|(id, n)| (*id, n))
            .expect("menu bar");
        assert!(bar.supports_action(Action::Click) || !bar.children().is_empty());
        let (_, file) = find_node(&update, AkRole::MenuItem, "File").expect("File item");
        assert!(file.supports_action(Action::Click));
        let (_, disabled) = find_node(&update, AkRole::Button, "Disabled").expect("disabled");
        assert!(disabled.is_disabled());
    }

    #[test]
    fn popup_menus_have_their_own_menu_role_and_click_sends_messages() {
        let mut h = crate::testing::Harness::<App>::new(700, 520).expect("headless harness");
        let update = h.accessibility_update().expect("initial tree");
        let (file_id, _) = find_node(&update, AkRole::MenuItem, "File").expect("File");
        let expand = ActionRequest {
            action: Action::Click,
            target_tree: TreeId::ROOT,
            target_node: file_id,
            data: None,
        };
        assert!(h.accessibility_action(&expand));
        let update = h.accessibility_update().expect("menu opened");
        let (open_id, open) = find_node(&update, AkRole::MenuItem, "Open").expect("open menu item");
        assert!(update.nodes.iter().any(|(_, n)| n.role() == AkRole::Menu));
        assert!(!open.is_disabled());
        let click = ActionRequest {
            action: Action::Click,
            target_tree: TreeId::ROOT,
            target_node: open_id,
            data: None,
        };
        assert!(h.accessibility_action(&click));
        assert!(h.app().messages.contains(&7));
        let _ = (
            h.app().combo,
            h.app().toolbar,
            h.app().status,
            h.app().disabled,
            h.app().form,
            h.app().check,
            h.app().radio,
            h.app().tabs,
            h.app().tree,
            h.app().grid,
            h.app().slider,
            h.app().progress,
            h.app().scrollbar,
        );
    }

    #[test]
    fn focus_and_tree_expand_collapse_actions_work() {
        let mut h = crate::testing::Harness::<App>::new(700, 520).expect("headless harness");
        let update = h.accessibility_update().expect("initial tree");
        let (edit_id, _) = update
            .nodes
            .iter()
            .find(|(_, n)| n.role() == AkRole::TextInput)
            .map(|(id, n)| (*id, n))
            .expect("edit");
        let focus = ActionRequest {
            action: Action::Focus,
            target_tree: TreeId::ROOT,
            target_node: edit_id,
            data: None,
        };
        assert!(h.accessibility_action(&focus));
        assert!(h.has_focus(h.app().name));

        let (root_id, _) = find_node(&update, AkRole::TreeItem, "Root").expect("tree root");
        let collapse = ActionRequest {
            action: Action::Collapse,
            target_tree: TreeId::ROOT,
            target_node: root_id,
            data: None,
        };
        assert!(h.accessibility_action(&collapse));
        let _ = h.accessibility_update();
        let tree = h.accessibility_tree().expect("full tree");
        let (_, root) = find_node(&tree, AkRole::TreeItem, "Root").expect("root");
        assert_eq!(root.is_expanded(), Some(false));
        assert!(find_node(&tree, AkRole::TreeItem, "Child").is_none());

        let expand = ActionRequest {
            action: Action::Expand,
            target_tree: TreeId::ROOT,
            target_node: root_id,
            data: None,
        };
        assert!(h.accessibility_action(&expand));
        let _ = h.accessibility_update();
        let tree = h.accessibility_tree().expect("full tree");
        assert!(find_node(&tree, AkRole::TreeItem, "Child").is_some());
    }

    #[test]
    fn bounds_are_physical_pixels_at_2x() {
        let mut h =
            crate::testing::Harness::<App>::with_scale(700, 520, 2).expect("headless harness");
        let update = h.accessibility_update().expect("initial tree");
        let (_, ok) = find_node(&update, AkRole::Button, "OK").expect("button");
        let bounds = ok.bounds().expect("bounds");
        assert_eq!(bounds.x1 - bounds.x0, 75.0 * 2.0);
        assert_eq!(bounds.y1 - bounds.y0, 25.0 * 2.0);
    }

    #[test]
    fn idle_frames_do_not_produce_updates() {
        let mut h = crate::testing::Harness::<App>::new(700, 520).expect("headless harness");
        let first = h.accessibility_update().expect("initial tree");
        assert!(!first.nodes.is_empty());
        let _ = h.render();
        let _ = h.render();
        assert!(
            h.accessibility_update().is_none(),
            "idle frames send nothing"
        );
    }

    #[test]
    fn actions_route_like_user_input() {
        let mut h = crate::testing::Harness::<App>::new(700, 520).expect("headless harness");
        let update = h.accessibility_update().expect("initial tree");
        let (ok_id, _) = find_node(&update, AkRole::Button, "OK").expect("button");
        let click = ActionRequest {
            action: Action::Click,
            target_tree: TreeId::ROOT,
            target_node: ok_id,
            data: None,
        };
        assert!(h.accessibility_action(&click));
        // The app got the message; the tree update reflects focus/state changes.
        assert!(h.app().messages.contains(&1));

        let (edit_id, _) = update
            .nodes
            .iter()
            .find(|(_, n)| n.role() == AkRole::TextInput)
            .map(|(id, n)| (*id, n))
            .expect("edit");
        let set = ActionRequest {
            action: Action::SetValue,
            target_tree: TreeId::ROOT,
            target_node: edit_id,
            data: Some(ActionData::Value("changed".into())),
        };
        assert!(h.accessibility_action(&set));
        let name = h.app().name;
        assert_eq!(h.ui()[name].text(), "changed");
        assert!(h.app().messages.contains(&99));
    }
}
