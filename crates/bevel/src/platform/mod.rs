//! The platform layer (DESIGN.md §5): runs the winit event loop and hosts forms in windows.
//!
//! A form lives in a *host*, which is one winit window:
//! - **Native**: one OS window per form. The OS moves, resizes, minimizes and maximizes it; bevel
//!   draws the frame inside the window.
//! - **Desktop**: one window (the browser canvas, or an OS window when `BEVEL_VIRTUAL_WINDOWS=1`
//!   is set) holding any number of *virtual* windows that bevel manages itself.

#[cfg(not(target_arch = "wasm32"))]
mod dev;
#[cfg(not(target_arch = "wasm32"))]
pub(crate) mod headless;
#[cfg(target_arch = "wasm32")]
mod web;

use std::{cell::RefCell, collections::HashMap, rc::Rc, sync::Arc};

use winit::{
    application::ApplicationHandler,
    cursor::CursorIcon,
    dpi::{PhysicalPosition, PhysicalSize},
    event::{ElementState, MouseButton, WindowEvent},
    event_loop::{ActiveEventLoop, ControlFlow, EventLoop},
    window::{ResizeDirection, Window, WindowAttributes, WindowId},
};

use crate::{
    Error,
    app::{Application, FormId, Ui},
    color::Color,
    frame::{self, CaptionButton, Edge, FrameLayout, FrameLook, Part, WindowState},
    geometry::{Point, Rect, Size},
    paint::PaintCx,
    render::{Atlas, DrawList, FrameResult, Gpu, RenderSurface},
    text::{GlyphCache, TextPainter},
    widget::{Base, EventCx, PointerEvent, PointerKind, WidgetId},
};

/// Runs the app until its last form closes.
///
/// On desktop each form is a native window (set `BEVEL_VIRTUAL_WINDOWS=1` to get the browser's
/// behavior instead: one window with virtual windows inside). In the browser the app fills
/// `<body>`; use `run_in` (WASM only) to mount it into a specific element.
pub fn run<A: Application>() -> Result<(), Error> {
    #[cfg(not(target_arch = "wasm32"))]
    {
        let virtual_windows = std::env::var_os("BEVEL_VIRTUAL_WINDOWS").is_some_and(|v| v != "0");
        start::<A>(if virtual_windows {
            Mode::Virtual
        } else {
            Mode::Native
        })
    }
    #[cfg(target_arch = "wasm32")]
    {
        run_in::<A>(web::body()?)
    }
}

/// Runs the app inside `element`: a `<canvas>` is drawn into directly, any other element gets a
/// canvas that fills it.
#[cfg(target_arch = "wasm32")]
pub fn run_in<A: Application>(element: web_sys::HtmlElement) -> Result<(), Error> {
    web::install_panic_hook();
    start::<A>(Mode::Web(element))
}

enum Mode {
    #[cfg(not(target_arch = "wasm32"))]
    Native,
    #[cfg(not(target_arch = "wasm32"))]
    Virtual,
    #[cfg(target_arch = "wasm32")]
    Web(web_sys::HtmlElement),
    /// In-memory virtual windows for tests (`crate::testing`).
    #[cfg(not(target_arch = "wasm32"))]
    Headless,
}

fn start<A: Application>(mode: Mode) -> Result<(), Error> {
    #[cfg(not(target_arch = "wasm32"))]
    let started = std::time::Instant::now();
    let event_loop = EventLoop::new()?;
    let error = Rc::new(RefCell::new(None));
    #[cfg_attr(target_arch = "wasm32", allow(unused_mut))]
    let mut runner = Runner::<A>::new(Some(event_loop.create_proxy()), mode, error.clone());
    #[cfg(not(target_arch = "wasm32"))]
    {
        runner.dev = dev::DevHooks::from_env(started);
    }
    // On the web this returns immediately and the browser drives the loop.
    event_loop.run_app(Box::new(runner))?;
    match error.borrow_mut().take() {
        Some(error) => Err(error),
        None => Ok(()),
    }
}

/// Logical-to-device pixel factor for an OS scale factor (DESIGN.md §8).
fn ui_scale(scale_factor: f64) -> i32 {
    (scale_factor.round() as i32).max(1)
}

fn physical(size: Size, scale: i32) -> PhysicalSize<u32> {
    PhysicalSize::new(
        (size.width.max(1) * scale) as u32,
        (size.height.max(1) * scale) as u32,
    )
}

enum HostKind {
    Native(FormId),
    /// Virtual windows, bottom to top.
    Desktop {
        z_order: Vec<FormId>,
    },
}

enum Drag {
    Move {
        form: FormId,
        grab: Point,
    },
    Resize {
        form: FormId,
        edge: Edge,
        start: Point,
        bounds: Rect,
    },
}

/// The window a host draws into: a real winit window, or a stand-in for tests.
#[derive(Clone)]
enum HostWindow {
    Winit(Arc<dyn Window>),
    #[cfg(not(target_arch = "wasm32"))]
    Headless(Rc<Headless>),
}

/// A window that exists only in memory (see `crate::testing`).
#[cfg(not(target_arch = "wasm32"))]
struct Headless {
    id: WindowId,
    size: PhysicalSize<u32>,
    scale: f64,
}

impl HostWindow {
    fn id(&self) -> WindowId {
        match self {
            Self::Winit(window) => window.id(),
            #[cfg(not(target_arch = "wasm32"))]
            Self::Headless(headless) => headless.id,
        }
    }

    fn winit(&self) -> Option<&Arc<dyn Window>> {
        match self {
            Self::Winit(window) => Some(window),
            #[cfg(not(target_arch = "wasm32"))]
            Self::Headless(_) => None,
        }
    }

    fn surface_size(&self) -> PhysicalSize<u32> {
        match self {
            Self::Winit(window) => window.surface_size(),
            #[cfg(not(target_arch = "wasm32"))]
            Self::Headless(headless) => headless.size,
        }
    }

    fn scale_factor(&self) -> f64 {
        match self {
            Self::Winit(window) => window.scale_factor(),
            #[cfg(not(target_arch = "wasm32"))]
            Self::Headless(headless) => headless.scale,
        }
    }

    /// Asks for a `RedrawRequested` event. Headless windows are painted on demand instead.
    fn request_redraw(&self) {
        if let Some(window) = self.winit() {
            window.request_redraw();
        }
    }

    fn set_title(&self, title: &str) {
        if let Some(window) = self.winit() {
            window.set_title(title);
        }
    }

    fn set_cursor(&self, cursor: CursorIcon) {
        if let Some(window) = self.winit() {
            window.set_cursor(cursor.into());
        }
    }

    fn is_maximized(&self) -> bool {
        self.winit().is_some_and(|window| window.is_maximized())
    }
}

struct Host {
    window: HostWindow,
    surface: Option<RenderSurface>,
    kind: HostKind,
    scale: i32,
    /// Pointer position in logical pixels, if it is over the window.
    pointer: Option<Point>,
    /// A caption button being held down.
    pressed: Option<(FormId, CaptionButton)>,
    drag: Option<Drag>,
    /// The widget under the pointer.
    hover: Option<(FormId, WidgetId)>,
    /// The widget the left button went down on: it gets every pointer event until release.
    capture: Option<(FormId, WidgetId)>,
    focused: bool,
    cursor: CursorIcon,
    title: String,
    /// macOS only: whether bevel maximized the window, and its frame before that (outer
    /// position, client size). See [`Host::is_maximized`].
    maximized: Option<(PhysicalPosition<i32>, PhysicalSize<u32>)>,
}

impl Host {
    fn new(window: HostWindow, kind: HostKind) -> Self {
        let scale = ui_scale(window.scale_factor());
        Self {
            window,
            surface: None,
            kind,
            scale,
            pointer: None,
            pressed: None,
            drag: None,
            hover: None,
            capture: None,
            focused: false,
            cursor: CursorIcon::Default,
            title: String::new(),
            maximized: None,
        }
    }

    /// Whether the window is maximized. On macOS winit can't tell for a borderless window:
    /// AppKit's `isZoomed` says no for a zoomed borderless window (and asking resizes the
    /// window, see the `SurfaceResized` handler). Only bevel's caption buttons maximize a
    /// borderless window there, so bevel keeps track itself.
    fn is_maximized(&self) -> bool {
        if cfg!(target_os = "macos") {
            self.maximized.is_some()
        } else {
            self.window.is_maximized()
        }
    }

    /// The window's client size in logical pixels.
    fn logical_size(&self) -> Size {
        let size = self.window.surface_size();
        Size::new(
            size.width as i32 / self.scale,
            size.height as i32 / self.scale,
        )
    }

    fn set_cursor(&mut self, cursor: CursorIcon) {
        if self.cursor != cursor {
            self.cursor = cursor;
            self.window.set_cursor(cursor);
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum GpuState {
    Uninitialized,
    /// Waiting for the asynchronous browser setup.
    #[cfg_attr(not(target_arch = "wasm32"), allow(dead_code))]
    Pending,
    Ready,
    Failed,
}

struct Runner<A: Application> {
    app: Option<A>,
    ui: Ui<A::Message>,
    mode: Mode,
    hosts: HashMap<WindowId, Host>,
    gpu: Option<Gpu>,
    gpu_state: GpuState,
    #[cfg(target_arch = "wasm32")]
    gpu_result: web::GpuSlot,
    draw: DrawList,
    atlas: Atlas,
    glyphs: GlyphCache,
    error: Rc<RefCell<Option<Error>>>,
    #[cfg(not(target_arch = "wasm32"))]
    dev: dev::DevHooks,
}

impl<A: Application> Runner<A> {
    fn new(
        proxy: Option<winit::event_loop::EventLoopProxy>,
        mode: Mode,
        error: Rc<RefCell<Option<Error>>>,
    ) -> Self {
        Self {
            app: None,
            ui: Ui::new(proxy),
            mode,
            hosts: HashMap::new(),
            gpu: None,
            gpu_state: GpuState::Uninitialized,
            #[cfg(target_arch = "wasm32")]
            gpu_result: Default::default(),
            draw: DrawList::new(),
            atlas: Atlas::new(),
            glyphs: GlyphCache::default(),
            error,
            #[cfg(not(target_arch = "wasm32"))]
            dev: dev::DevHooks::from_env(std::time::Instant::now()),
        }
    }

    fn fail(&mut self, event_loop: &dyn ActiveEventLoop, error: Error) {
        log::error!("{error}");
        #[cfg(target_arch = "wasm32")]
        web::report_error(&error);
        self.error.borrow_mut().get_or_insert(error);
        event_loop.exit();
    }

    fn is_native(&self) -> bool {
        #[cfg(not(target_arch = "wasm32"))]
        {
            matches!(self.mode, Mode::Native)
        }
        #[cfg(target_arch = "wasm32")]
        {
            false
        }
    }

    /// Runs pending messages through `update`, then brings windows in line with the forms.
    fn sync(&mut self, event_loop: &dyn ActiveEventLoop) {
        if !self.update_forms() {
            event_loop.exit();
            return;
        }

        if let Err(error) = self.create_hosts(event_loop) {
            self.fail(event_loop, error);
            return;
        }

        match self.gpu_state {
            GpuState::Uninitialized => self.start_gpu(event_loop),
            GpuState::Ready => self.create_surfaces(event_loop),
            GpuState::Pending | GpuState::Failed => {}
        }

        self.apply_changes();
    }

    /// Dispatches pending messages and drops closed forms. Returns false once the app's last
    /// form has closed.
    fn update_forms(&mut self) -> bool {
        if let Some(app) = self.app.as_mut() {
            while let Some(message) = self.ui.next_message() {
                #[cfg(not(target_arch = "wasm32"))]
                self.dev.dispatched();
                app.update(message, &mut self.ui);
            }
        }

        for id in self.ui.remove_closed() {
            self.hosts.retain(|_, host| match &mut host.kind {
                HostKind::Native(form) => *form != id,
                HostKind::Desktop { z_order } => {
                    z_order.retain(|form| *form != id);
                    true
                }
            });
        }
        self.app.is_none() || self.ui.open_forms().next().is_some()
    }

    /// Applies font, title and widget changes, and asks the affected windows to repaint.
    fn apply_changes(&mut self) {
        if self.ui.font_changed {
            self.ui.font_changed = false;
            self.glyphs.clear();
            self.atlas = Atlas::new();
        }
        let redraw = std::mem::take(&mut self.ui.redraw);
        if !self.ui.dirty {
            for host in self.hosts.values() {
                let shows = |id: &FormId| match &host.kind {
                    HostKind::Native(form) => form == id,
                    HostKind::Desktop { z_order } => z_order.contains(id),
                };
                if redraw.iter().any(shows) {
                    host.window.request_redraw();
                }
            }
        }
        if self.ui.dirty {
            self.ui.dirty = false;
            for host in self.hosts.values_mut() {
                if let HostKind::Native(id) = host.kind
                    && let Some(form) = self.ui.forms.get(id)
                    && host.title != form.caption
                {
                    host.title.clone_from(&form.caption);
                    host.window.set_title(&host.title);
                }
                host.window.request_redraw();
            }
        }
    }

    fn create_hosts(&mut self, event_loop: &dyn ActiveEventLoop) -> Result<(), Error> {
        let open: Vec<FormId> = self.ui.open_forms().collect();
        if self.is_native() {
            for id in open {
                let hosted = self
                    .hosts
                    .values()
                    .any(|host| matches!(host.kind, HostKind::Native(form) if form == id));
                if !hosted {
                    let host = self.create_native_host(event_loop, id)?;
                    self.hosts.insert(host.window.id(), host);
                }
            }
            return Ok(());
        }

        if self.hosts.is_empty() {
            let attributes = self.desktop_attributes()?;
            let window: Arc<dyn Window> = Arc::from(event_loop.create_window(attributes)?);
            let host = Host::new(
                HostWindow::Winit(window),
                HostKind::Desktop {
                    z_order: Vec::new(),
                },
            );
            self.hosts.insert(host.window.id(), host);
        }
        self.place_virtual_forms();
        Ok(())
    }

    /// Adds new forms to the virtual-window desktops, cascading them.
    fn place_virtual_forms(&mut self) {
        let open: Vec<FormId> = self.ui.open_forms().collect();
        for host in self.hosts.values_mut() {
            let size = host.logical_size();
            if let HostKind::Desktop { z_order } = &mut host.kind {
                for id in open.iter().copied() {
                    if !z_order.contains(&id) {
                        let form = &mut self.ui.forms[id];
                        if !form.positioned {
                            // Cascade new windows like MDI does.
                            let step = 24 * (z_order.len() as i32 % 8);
                            let mut bounds = form.bounds.size();
                            // In the browser the desktop can still be 0×0 here.
                            if size.width > 0 && size.height > 0 {
                                bounds.width =
                                    bounds.width.min(size.width.max(frame::MIN_SIZE.width));
                                bounds.height =
                                    bounds.height.min(size.height.max(frame::MIN_SIZE.height));
                            }
                            form.bounds =
                                Rect::from_origin_size(Point::new(8 + step, 8 + step), bounds);
                        }
                        z_order.push(id);
                    }
                }
            }
        }
    }

    fn create_native_host(
        &self,
        event_loop: &dyn ActiveEventLoop,
        id: FormId,
    ) -> Result<Host, Error> {
        let form = &self.ui.forms[id];
        let scale = event_loop
            .primary_monitor()
            .map(|monitor| ui_scale(monitor.scale_factor()))
            .unwrap_or(1);
        let mut attributes = WindowAttributes::default()
            .with_title(form.caption.clone())
            .with_decorations(false)
            .with_surface_size(physical(form.bounds.size(), scale))
            .with_min_surface_size(physical(frame::MIN_SIZE, scale));
        if form.positioned {
            attributes = attributes.with_position(PhysicalPosition::new(
                form.bounds.x * scale,
                form.bounds.y * scale,
            ));
        }
        let window: Arc<dyn Window> = Arc::from(event_loop.create_window(attributes)?);
        let mut host = Host::new(HostWindow::Winit(window.clone()), HostKind::Native(id));
        if host.scale != scale {
            // The window opened on a monitor with a different scale than the primary one.
            let _ = window.request_surface_size(physical(form.bounds.size(), host.scale).into());
        }
        host.title.clone_from(&form.caption);
        Ok(host)
    }

    fn desktop_attributes(&self) -> Result<WindowAttributes, Error> {
        match &self.mode {
            #[cfg(not(target_arch = "wasm32"))]
            Mode::Native | Mode::Virtual | Mode::Headless => Ok(WindowAttributes::default()
                .with_title("bevel")
                .with_surface_size(winit::dpi::LogicalSize::new(1024.0, 768.0))),
            #[cfg(target_arch = "wasm32")]
            Mode::Web(element) => web::canvas_attributes(element),
        }
    }

    fn start_gpu(&mut self, event_loop: &dyn ActiveEventLoop) {
        let Some(window) = self
            .hosts
            .values()
            .find_map(|host| host.window.winit().cloned())
        else {
            return;
        };
        #[cfg(not(target_arch = "wasm32"))]
        {
            let id = window.id();
            let mut result = None;
            for backends in crate::render::backend_attempts() {
                let mut descriptor = wgpu::InstanceDescriptor::new_with_display_handle_from_env(
                    Box::new(event_loop.owned_display_handle()),
                );
                descriptor.backends = backends;
                let attempt = pollster::block_on(crate::render::init(
                    wgpu::Instance::new(descriptor),
                    window.clone(),
                ));
                if let Err(error) = &attempt {
                    log::info!("no GPU with {backends:?}: {error}");
                }
                let done = attempt.is_ok();
                result = Some(attempt);
                if done {
                    break;
                }
            }
            match result.expect("at least one attempt") {
                Ok((gpu, surface)) => self.gpu_ready(event_loop, gpu, id, surface),
                Err(error) => {
                    self.gpu_state = GpuState::Failed;
                    self.fail(event_loop, error);
                }
            }
        }
        #[cfg(target_arch = "wasm32")]
        {
            let _ = event_loop;
            self.gpu_state = GpuState::Pending;
            let proxy = self
                .ui
                .proxy
                .clone()
                .expect("the browser runs an event loop");
            web::start_gpu(window, self.gpu_result.clone(), proxy);
        }
    }

    fn gpu_ready(
        &mut self,
        event_loop: &dyn ActiveEventLoop,
        gpu: Gpu,
        window: WindowId,
        surface: RenderSurface,
    ) {
        self.gpu = Some(gpu);
        self.gpu_state = GpuState::Ready;
        if let Some(host) = self.hosts.get_mut(&window) {
            host.surface = Some(surface);
            host.window.request_redraw();
        }
        self.create_surfaces(event_loop);
    }

    fn create_surfaces(&mut self, event_loop: &dyn ActiveEventLoop) {
        let Some(gpu) = &self.gpu else { return };
        let mut failure = None;
        for host in self.hosts.values_mut() {
            if host.surface.is_none()
                && let Some(window) = host.window.winit()
            {
                match gpu.create_surface(window.clone()) {
                    Ok(surface) => {
                        host.surface = Some(surface);
                        host.window.request_redraw();
                    }
                    Err(error) => failure = Some(error),
                }
            }
        }
        if let Some(error) = failure {
            self.fail(event_loop, error);
        }
    }

    fn handle_window_event(&mut self, window_id: WindowId, event: WindowEvent) {
        let Some(host) = self.hosts.get_mut(&window_id) else {
            return;
        };
        match event {
            WindowEvent::CloseRequested => match &host.kind {
                HostKind::Native(id) => self.ui.request_close(*id),
                HostKind::Desktop { z_order } => {
                    for id in z_order.clone() {
                        self.ui.request_close(id);
                    }
                }
            },
            WindowEvent::SurfaceResized(size) => {
                if let (Some(gpu), Some(surface)) = (&self.gpu, &mut host.surface) {
                    gpu.resize(surface, size.width, size.height);
                }
                // Some platforms report 0×0 while minimized; keep the last real size.
                let logical = Size::new(
                    size.width as i32 / host.scale,
                    size.height as i32 / host.scale,
                );
                // Ask about the maximized state only when the size really changed: on macOS,
                // `is_maximized` briefly gives a borderless window a title bar, which reports
                // another (same-sized) resize, and asking every time loops forever.
                if let HostKind::Native(id) = host.kind
                    && size.width > 0
                    && size.height > 0
                    && let Some(form) = self.ui.forms.get_mut(id)
                    && form.bounds.size() != logical
                {
                    form.bounds = Rect::from_origin_size(form.bounds.origin(), logical);
                    form.state = if host.is_maximized() {
                        WindowState::Maximized
                    } else {
                        WindowState::Normal
                    };
                }
                host.window.request_redraw();
            }
            WindowEvent::ScaleFactorChanged {
                scale_factor,
                mut surface_size_writer,
            } => {
                let scale = ui_scale(scale_factor);
                if scale != host.scale {
                    host.scale = scale;
                    if let HostKind::Native(id) = host.kind
                        && let Some(form) = self.ui.forms.get(id)
                    {
                        let _ = surface_size_writer
                            .request_surface_size(physical(form.bounds.size(), scale));
                    }
                }
                host.window.request_redraw();
            }
            WindowEvent::Focused(focused) => {
                host.focused = focused;
                host.window.request_redraw();
            }
            // Entering carries a position too: a click can follow without any motion (a
            // window opening under a still pointer), so treat it as a move.
            WindowEvent::PointerMoved { position, .. }
            | WindowEvent::PointerEntered { position, .. } => {
                let point = Point::new(
                    (position.x / f64::from(host.scale)).floor() as i32,
                    (position.y / f64::from(host.scale)).floor() as i32,
                );
                self.pointer_moved(window_id, point);
            }
            WindowEvent::PointerLeft { .. } => {
                host.pointer = None;
                if host.capture.is_none()
                    && let Some(hover) = host.hover.take()
                {
                    let layouts = layouts(&self.ui, host);
                    send_pointer(&mut self.ui, &layouts, hover, PointerKind::Leave, None);
                }
                if host.pressed.is_some() {
                    host.window.request_redraw();
                }
            }
            WindowEvent::PointerButton { state, button, .. } => {
                if button.mouse_button() == Some(MouseButton::Left) {
                    match state {
                        ElementState::Pressed => self.pointer_pressed(window_id),
                        ElementState::Released => self.pointer_released(window_id),
                    }
                }
            }
            WindowEvent::RedrawRequested => self.paint(window_id),
            _ => {}
        }
    }

    fn pointer_moved(&mut self, window_id: WindowId, point: Point) {
        let Some(host) = self.hosts.get_mut(&window_id) else {
            return;
        };
        host.pointer = Some(point);
        match &host.drag {
            Some(Drag::Move { form, grab }) => {
                let size = host.logical_size();
                if let Some(form) = self.ui.forms.get_mut(*form) {
                    let mut origin = point - *grab;
                    // Keep part of the caption reachable.
                    origin.x = origin.x.clamp(40 - form.bounds.width, size.width - 40);
                    origin.y = origin.y.clamp(0, (size.height - frame::CAPTION).max(0));
                    form.bounds = Rect::from_origin_size(origin, form.bounds.size());
                    host.window.request_redraw();
                }
                return;
            }
            Some(Drag::Resize {
                form,
                edge,
                start,
                bounds,
            }) => {
                if let Some(form) = self.ui.forms.get_mut(*form) {
                    form.bounds = frame::resize_rect(*bounds, *edge, point - *start);
                    host.window.request_redraw();
                }
                return;
            }
            None => {}
        }

        let hit = hit_test(&self.ui, host, point);
        let cursor = match hit {
            Some((_, _, Part::Border(edge))) => resize_cursor(edge),
            _ => CursorIcon::Default,
        };
        let layouts = layouts(&self.ui, host);
        if let Some(capture) = host.capture {
            send_pointer(
                &mut self.ui,
                &layouts,
                capture,
                PointerKind::Move,
                Some(point),
            );
        } else {
            let target = match hit {
                Some((form, layout, Part::Client)) => {
                    widget_at(&self.ui, form, layout.client, point).map(|widget| (form, widget))
                }
                _ => None,
            };
            if target != host.hover {
                if let Some(old) = host.hover {
                    send_pointer(&mut self.ui, &layouts, old, PointerKind::Leave, Some(point));
                }
                if let Some(new) = target {
                    send_pointer(&mut self.ui, &layouts, new, PointerKind::Enter, Some(point));
                }
                host.hover = target;
            }
            if let Some(target) = target {
                send_pointer(
                    &mut self.ui,
                    &layouts,
                    target,
                    PointerKind::Move,
                    Some(point),
                );
            }
        }
        let host = self.hosts.get_mut(&window_id).expect("host exists");
        host.set_cursor(cursor);
        if host.pressed.is_some() {
            host.window.request_redraw();
        }
    }

    fn pointer_pressed(&mut self, window_id: WindowId) {
        let Some(host) = self.hosts.get(&window_id) else {
            return;
        };
        let Some(point) = host.pointer else { return };
        let Some((id, layout, part)) = hit_test(&self.ui, host, point) else {
            return;
        };
        let host = self.hosts.get_mut(&window_id).expect("host exists");
        let native = matches!(host.kind, HostKind::Native(_));
        if let HostKind::Desktop { z_order } = &mut host.kind {
            // Clicking a virtual window brings it to the front.
            z_order.retain(|form| *form != id);
            z_order.push(id);
            host.window.request_redraw();
        }
        let Some(form) = self.ui.forms.get(id) else {
            return;
        };
        match part {
            Part::Caption if native => {
                if let Some(window) = host.window.winit()
                    && let Err(error) = window.drag_window()
                {
                    log::debug!("drag_window: {error}");
                }
            }
            Part::Caption if form.state == WindowState::Normal => {
                host.drag = Some(Drag::Move {
                    form: id,
                    grab: point - layout.outer.origin(),
                });
            }
            Part::Border(edge) if native => {
                // On macOS this isn't supported, but the OS resizes frameless windows itself.
                if let Some(window) = host.window.winit()
                    && let Err(error) = window.drag_resize_window(resize_direction(edge))
                {
                    log::debug!("drag_resize_window: {error}");
                }
            }
            Part::Border(edge) => {
                host.drag = Some(Drag::Resize {
                    form: id,
                    edge,
                    start: point,
                    bounds: form.bounds,
                });
            }
            Part::Button(button) => {
                host.pressed = Some((id, button));
                host.window.request_redraw();
            }
            Part::Client => {
                let Some(widget) = widget_at(&self.ui, id, layout.client, point) else {
                    return;
                };
                host.capture = Some((id, widget));
                let focusable = self
                    .ui
                    .widgets
                    .get(widget)
                    .is_some_and(|entry| entry.widget.focusable());
                if let Some(form) = self.ui.forms.get_mut(id)
                    && focusable
                    && form.focus != Some(widget)
                {
                    form.focus = Some(widget);
                    self.ui.redraw.push(id);
                }
                let layouts = layouts(&self.ui, host);
                send_pointer(
                    &mut self.ui,
                    &layouts,
                    (id, widget),
                    PointerKind::Down,
                    Some(point),
                );
            }
            Part::Caption => {}
        }
    }

    fn pointer_released(&mut self, window_id: WindowId) {
        let Some(host) = self.hosts.get_mut(&window_id) else {
            return;
        };
        host.drag = None;
        if let Some(capture) = host.capture.take() {
            let layouts = layouts(&self.ui, host);
            send_pointer(
                &mut self.ui,
                &layouts,
                capture,
                PointerKind::Up,
                host.pointer,
            );
        }
        let Some((id, button)) = host.pressed.take() else {
            return;
        };
        host.window.request_redraw();
        let still_over = host.pointer.is_some_and(|point| {
            matches!(hit_test(&self.ui, host, point), Some((form, _, Part::Button(b))) if form == id && b == button)
        });
        if still_over {
            self.caption_button(window_id, id, button);
        }
    }

    fn caption_button(&mut self, window_id: WindowId, id: FormId, button: CaptionButton) {
        let Some(host) = self.hosts.get_mut(&window_id) else {
            return;
        };
        if button == CaptionButton::Close {
            self.ui.request_close(id);
            return;
        }
        if let (HostKind::Native(_), Some(window)) = (&host.kind, host.window.winit().cloned()) {
            match button {
                CaptionButton::Minimize => window.set_minimized(true),
                CaptionButton::Maximize => {
                    if cfg!(target_os = "macos") {
                        let position = window.outer_position().unwrap_or_default();
                        host.maximized = Some((position, window.surface_size()));
                    }
                    window.set_maximized(true);
                }
                CaptionButton::Restore => match host.maximized.take() {
                    // winit won't restore a borderless window on macOS, because it doesn't
                    // see it as maximized (`Host::is_maximized`): put the frame back directly.
                    Some((position, size)) => {
                        let _ = window.request_surface_size(size.into());
                        window.set_outer_position(position.into());
                    }
                    None => window.set_maximized(false),
                },
                CaptionButton::Close => {}
            }
        } else if let Some(form) = self.ui.forms.get_mut(id) {
            form.state = match button {
                CaptionButton::Minimize => WindowState::Minimized,
                CaptionButton::Maximize => WindowState::Maximized,
                CaptionButton::Restore | CaptionButton::Close => WindowState::Normal,
            };
            self.ui.dirty = true;
        }
    }

    /// Fills the draw list with everything in `window_id`'s host. Returns the color to clear
    /// to, or `None` if there is no such host.
    fn build_frame(&mut self, window_id: WindowId) -> Option<Color> {
        let Self {
            ui,
            hosts,
            draw,
            atlas,
            glyphs,
            ..
        } = self;
        let host = hosts.get(&window_id)?;
        let layouts = layouts(ui, host);
        let top = layouts.last().map(|(id, _)| *id);
        draw.reset(host.scale);
        for (id, layout) in &layouts {
            let active = match host.kind {
                HostKind::Native(_) => host.focused,
                HostKind::Desktop { .. } => Some(*id) == top,
            };
            let pressed = host.pressed.and_then(|(form, button)| {
                let over = host.pointer.is_some_and(|point| {
                    layout
                        .button_rect(button)
                        .is_some_and(|rect| rect.contains(point))
                });
                (form == *id && over).then_some(button)
            });
            let Some(form) = ui.forms.get(*id) else {
                continue;
            };
            let mut cx = PaintCx {
                text: TextPainter {
                    list: draw,
                    atlas,
                    cache: glyphs,
                    font: ui.font.as_ref(),
                },
                scheme: &ui.scheme,
                rect: layout.outer,
                focused: false,
            };
            frame::paint(
                &mut cx,
                layout,
                &FrameLook {
                    active,
                    pressed,
                    scheme: &ui.scheme,
                },
                &form.caption,
            );
            cx.list().push_clip(layout.client);
            for child in &form.children {
                let Some(entry) = ui.widgets.get(*child) else {
                    continue;
                };
                let base = entry.widget.base();
                if !base.visible {
                    continue;
                }
                let rect = widget_rect(base, layout.client);
                cx.rect = rect;
                cx.focused = active && form.focus == Some(*child);
                cx.list().push_clip(rect);
                entry.widget.paint(&mut cx);
                cx.list().pop_clip();
            }
            cx.list().pop_clip();
        }
        Some(match host.kind {
            HostKind::Native(_) => ui.scheme.button_face,
            HostKind::Desktop { .. } => ui.scheme.desktop,
        })
    }

    fn paint(&mut self, window_id: WindowId) {
        if self.gpu.is_none() {
            return;
        }
        let Some(clear) = self.build_frame(window_id) else {
            return;
        };
        let Self {
            #[cfg(not(target_arch = "wasm32"))]
            ui,
            hosts,
            gpu,
            draw,
            atlas,
            #[cfg(not(target_arch = "wasm32"))]
            dev,
            ..
        } = self;
        let (Some(gpu), Some(host)) = (gpu.as_mut(), hosts.get_mut(&window_id)) else {
            return;
        };
        let (Some(surface), Some(window)) = (host.surface.as_mut(), host.window.winit().cloned())
        else {
            return;
        };
        // The size may have changed before the GPU was ready (the browser sizes the canvas
        // asynchronously), so catch up here.
        let size = window.surface_size();
        gpu.resize(surface, size.width, size.height);
        match gpu.render(surface, draw, atlas, clear, || window.pre_present_notify()) {
            FrameResult::Retry => window.request_redraw(),
            FrameResult::Skipped => {}
            FrameResult::Presented => {
                #[cfg(target_arch = "wasm32")]
                web::frame_presented(&*window);
                #[cfg(not(target_arch = "wasm32"))]
                {
                    dev.presented();
                    if dev.wants_capture(window_id) {
                        let size = window.surface_size();
                        let size = (size.width, size.height);
                        let pixels = gpu.capture(draw, atlas, size, clear);
                        let name = match host.kind {
                            HostKind::Native(id) => ui
                                .forms
                                .get(id)
                                .map_or("form", |form| form.caption.as_str()),
                            HostKind::Desktop { .. } => "desktop",
                        };
                        dev.save_capture(window_id, name, size, &pixels);
                    }
                }
            }
        }
    }
}

/// The frames of the forms in `host`, bottom to top.
fn layouts<M: Send + 'static>(ui: &Ui<M>, host: &Host) -> Vec<(FormId, FrameLayout)> {
    match &host.kind {
        HostKind::Native(id) => ui
            .forms
            .get(*id)
            .map(|form| {
                let outer = Rect::from_origin_size(Point::default(), host.logical_size());
                vec![(*id, FrameLayout::new(outer, form.state))]
            })
            .unwrap_or_default(),
        HostKind::Desktop { z_order } => {
            let desktop = Rect::from_origin_size(Point::default(), host.logical_size());
            let minimized: Vec<FormId> = ui
                .order
                .iter()
                .copied()
                .filter(|id| {
                    ui.forms
                        .get(*id)
                        .is_some_and(|form| form.state == WindowState::Minimized)
                })
                .collect();
            z_order
                .iter()
                .filter_map(|id| {
                    let form = ui.forms.get(*id)?;
                    let outer = match form.state {
                        WindowState::Normal => form.bounds,
                        WindowState::Maximized => desktop,
                        WindowState::Minimized => {
                            // Minimized windows line up along the bottom, like MDI icons.
                            let slot = minimized.iter().position(|m| m == id).unwrap_or(0) as i32;
                            Rect::new(
                                2 + slot * (frame::MINIMIZED.width + 2),
                                desktop.bottom() - 2 - frame::MINIMIZED.height,
                                frame::MINIMIZED.width,
                                frame::MINIMIZED.height,
                            )
                        }
                    };
                    Some((*id, FrameLayout::new(outer, form.state)))
                })
                .collect()
        }
    }
}

/// Where a widget is, in host logical pixels, inside a form's client area.
fn widget_rect(base: &Base, client: Rect) -> Rect {
    base.layout(client.size()).translate(client.origin())
}

/// The topmost visible, enabled widget of `form` under `point`.
fn widget_at<M: Send + 'static>(
    ui: &Ui<M>,
    form: FormId,
    client: Rect,
    point: Point,
) -> Option<WidgetId> {
    let form = ui.forms.get(form)?;
    form.children.iter().rev().copied().find(|id| {
        ui.widgets.get(*id).is_some_and(|entry| {
            let base = entry.widget.base();
            base.visible && base.enabled && widget_rect(base, client).contains(point)
        })
    })
}

/// Delivers a pointer event to a widget. `point` is in host logical pixels; `None` means the
/// pointer left the window.
fn send_pointer<M: Send + 'static>(
    ui: &mut Ui<M>,
    layouts: &[(FormId, FrameLayout)],
    (form, widget): (FormId, WidgetId),
    kind: PointerKind,
    point: Option<Point>,
) {
    let Some((_, layout)) = layouts.iter().find(|(id, _)| *id == form) else {
        return;
    };
    let Some(entry) = ui.widgets.get_mut(widget) else {
        return;
    };
    let rect = widget_rect(entry.widget.base(), layout.client);
    let event = PointerEvent {
        kind,
        position: point.map_or(Point::new(-1, -1), |point| point - rect.origin()),
        inside: point.is_some_and(|point| rect.contains(point) && layout.client.contains(point)),
    };
    let mut cx = EventCx {
        queue: &mut ui.queue,
        redraw: false,
    };
    entry.widget.pointer(event, &mut cx);
    if cx.redraw && !ui.redraw.contains(&form) {
        ui.redraw.push(form);
    }
}

/// Finds the topmost form under `point` and the part of it that was hit.
fn hit_test<M: Send + 'static>(
    ui: &Ui<M>,
    host: &Host,
    point: Point,
) -> Option<(FormId, FrameLayout, Part)> {
    layouts(ui, host)
        .into_iter()
        .rev()
        .find_map(|(id, layout)| layout.hit_test(point).map(|part| (id, layout, part)))
}

fn resize_direction(edge: Edge) -> ResizeDirection {
    match edge {
        Edge::North => ResizeDirection::North,
        Edge::South => ResizeDirection::South,
        Edge::East => ResizeDirection::East,
        Edge::West => ResizeDirection::West,
        Edge::NorthEast => ResizeDirection::NorthEast,
        Edge::NorthWest => ResizeDirection::NorthWest,
        Edge::SouthEast => ResizeDirection::SouthEast,
        Edge::SouthWest => ResizeDirection::SouthWest,
    }
}

fn resize_cursor(edge: Edge) -> CursorIcon {
    match edge {
        Edge::North | Edge::South => CursorIcon::NsResize,
        Edge::East | Edge::West => CursorIcon::EwResize,
        Edge::NorthEast | Edge::SouthWest => CursorIcon::NeswResize,
        Edge::NorthWest | Edge::SouthEast => CursorIcon::NwseResize,
    }
}

impl<A: Application> ApplicationHandler for Runner<A> {
    fn can_create_surfaces(&mut self, event_loop: &dyn ActiveEventLoop) {
        event_loop.set_control_flow(ControlFlow::Wait);
        if self.app.is_none() {
            self.app = Some(A::init(&mut self.ui));
        }
        self.sync(event_loop);
    }

    fn destroy_surfaces(&mut self, _event_loop: &dyn ActiveEventLoop) {
        for host in self.hosts.values_mut() {
            host.surface = None;
        }
    }

    fn proxy_wake_up(&mut self, event_loop: &dyn ActiveEventLoop) {
        #[cfg(target_arch = "wasm32")]
        {
            let gpu_result = self.gpu_result.borrow_mut().take();
            if let Some((window, result)) = gpu_result {
                match result {
                    Ok((gpu, surface)) => self.gpu_ready(event_loop, gpu, window, surface),
                    Err(error) => {
                        self.gpu_state = GpuState::Failed;
                        self.fail(event_loop, error);
                    }
                }
            }
        }
        self.sync(event_loop);
    }

    fn window_event(
        &mut self,
        event_loop: &dyn ActiveEventLoop,
        window_id: WindowId,
        event: WindowEvent,
    ) {
        self.handle_window_event(window_id, event);
        self.sync(event_loop);
        #[cfg(not(target_arch = "wasm32"))]
        if self.dev.done(self.hosts.len()) {
            event_loop.exit();
        }
    }
}
