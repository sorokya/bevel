//! The platform layer (DESIGN.md §5): runs the winit event loop and hosts forms in windows.
//!
//! A form lives in a *host*, which is one winit window:
//! - **Native**: one OS window per form. The OS moves, resizes, minimizes and maximizes it; bevel
//!   draws the frame inside the window.
//! - **Desktop**: one window (the browser canvas, or an OS window when `BEVEL_VIRTUAL_WINDOWS=1`
//!   is set) holding any number of *virtual* windows that bevel manages itself.

#[cfg(all(feature = "accessibility", not(target_arch = "wasm32")))]
pub(crate) mod a11y;
pub(crate) mod clipboard;
#[cfg(not(target_arch = "wasm32"))]
mod dev;
#[cfg(not(target_arch = "wasm32"))]
pub(crate) mod headless;
mod popups;
#[cfg(target_arch = "wasm32")]
mod web;
#[cfg(target_os = "linux")]
mod x11;

#[cfg(all(feature = "accessibility", not(target_arch = "wasm32")))]
use std::sync::Mutex;
use std::{cell::RefCell, collections::HashMap, rc::Rc, sync::Arc};

use web_time::{Duration, Instant};
use winit::{
    application::ApplicationHandler,
    cursor::CursorIcon,
    data_transfer::{DataTransferId, TypeHint},
    dpi::{PhysicalPosition, PhysicalSize},
    event::{ElementState, Ime, MouseButton, StartCause, WindowEvent},
    event_loop::{ActiveEventLoop, ControlFlow, DndAction, EventLoop},
    window::{ResizeDirection, Window, WindowAttributes, WindowId},
};

#[cfg(not(target_arch = "wasm32"))]
use winit::window::{ImeCapabilities, ImeEnableRequest, ImeRequest, ImeRequestData};

use clipboard::Clipboard;

use crate::{
    Error,
    app::{FormId, Ui},
    color::Color,
    frame::{self, CaptionButton, Edge, FrameLayout, FrameLook, FrameSizes, Part, WindowState},
    geometry::{Point, Rect, Size},
    input::{self, KeyEvent, Modifiers},
    paint::PaintCx,
    render::{Atlas, DrawList, FrameResult, Gpu, RenderSurface},
    text::{GlyphCache, TextPainter, TextRole, TextStyles},
    theme::Theme,
    widget::{Cursor, EventCx, PointerEvent, PointerKind, WidgetId},
};

use crate::app::Application;

/// How long the caret stays on, then off (`GetCaretBlinkTime`).
const CARET_BLINK: Duration = Duration::from_millis(530);
/// The longest gap between the clicks of a double click (`GetDoubleClickTime`).
const DOUBLE_CLICK_TIME: Duration = Duration::from_millis(500);
/// How far apart the clicks of a double click may be (half of `SM_CXDOUBLECLK`).
const DOUBLE_CLICK_DISTANCE: i32 = 2;
/// How far the right button may move before its release is a drag, not a context-menu
/// click (`SM_CXDRAG` is 4 pixels at 96 DPI on Windows).
const RIGHT_DRAG_THRESHOLD: i32 = 4;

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

/// Converts `image` to a winit RGBA icon. With `double_small`, art narrower or shorter than
/// 32 pixels is doubled to 32×32, the caption icon's fallback for the OS window icon; a
/// taskbar icon is passed at its own size. WASM has no OS window icon, so this is
/// native-only.
#[cfg(not(target_arch = "wasm32"))]
fn rgba_icon(image: &crate::image::Image, double_small: bool) -> Option<winit::icon::RgbaIcon> {
    let (sw, sh) = (image.width(), image.height());
    let (width, height) = if double_small && (sw < 32 || sh < 32) {
        (sw * 2, sh * 2)
    } else {
        (sw, sh)
    };
    let source = image.rgba();
    let mut rgba = Vec::with_capacity((width * height * 4) as usize);
    for y in 0..height {
        for x in 0..width {
            let sx = x * sw / width;
            let sy = y * sh / height;
            let at = ((sy * sw + sx) * 4) as usize;
            rgba.extend_from_slice(&source[at..at + 4]);
        }
    }
    winit::icon::RgbaIcon::new(rgba, width, height).ok()
}

/// The OS icons a form supplies. `common` is set through winit's cross-platform
/// `Window::set_window_icon`; on Windows `taskbar` is the separate large (`ICON_BIG`)
/// taskbar and Alt+Tab icon. A `taskbar_icon` is passed unscaled, and on platforms with a
/// single window icon it replaces the caption fallback; without one, the caption icon is
/// the OS icon as before (art under 32 px doubled to 32×32).
#[cfg(not(target_arch = "wasm32"))]
struct OsIcons {
    common: Option<winit::icon::RgbaIcon>,
    #[cfg(windows)]
    taskbar: Option<winit::icon::RgbaIcon>,
}

#[cfg(not(target_arch = "wasm32"))]
fn os_icons(
    icon: Option<&crate::image::Image>,
    taskbar_icon: Option<&crate::image::Image>,
) -> OsIcons {
    #[cfg(windows)]
    {
        OsIcons {
            common: icon.and_then(|image| rgba_icon(image, taskbar_icon.is_none())),
            taskbar: taskbar_icon.and_then(|image| rgba_icon(image, false)),
        }
    }
    #[cfg(not(windows))]
    {
        let common = match taskbar_icon {
            Some(taskbar) => rgba_icon(taskbar, false),
            None => icon.and_then(|image| rgba_icon(image, true)),
        };
        OsIcons { common }
    }
}

/// The browser canvas's backing-store size in device pixels: its CSS content box times
/// `ui_scale`.
///
/// winit's `devicePixelContentBoxSize` is the CSS content box in Chromium (including under
/// Playwright's `deviceScaleFactor`), so it cannot size the backing store. The canvas keeps
/// its CSS size — bevel styles a canvas it creates as 100% of its parent — and this is the
/// size the drawing buffer and wgpu surface use.
#[cfg(target_arch = "wasm32")]
pub(crate) fn web_surface_size(window: &Arc<dyn Window>) -> Option<PhysicalSize<u32>> {
    use winit::platform::web::WindowExtWeb;

    let canvas = window.canvas()?;
    let (width, height) = (canvas.client_width(), canvas.client_height());
    if width <= 0 || height <= 0 {
        return None;
    }
    let scale = ui_scale(window.scale_factor()) as u32;
    Some(PhysicalSize::new(
        width as u32 * scale,
        height as u32 * scale,
    ))
}

enum HostKind {
    Native(FormId),
    /// A popup's own window (`popups.rs`).
    Popup(crate::popup::PopupId),
    /// Virtual windows, bottom to top.
    Desktop {
        z_order: Vec<FormId>,
    },
}

enum Drag {
    Move {
        form: FormId,
        grab: Point,
        /// A floating dock window: bevel moves it and reports the drag to its host.
        managed: bool,
    },
    Resize {
        form: FormId,
        edge: Edge,
        start: Point,
        bounds: Rect,
    },
}

/// A file drag from another program, in progress (winit's `DragEntered` … `DragDropped`).
struct NativeDnd {
    id: DataTransferId,
    window: WindowId,
    /// The drag's position in the window's logical pixels, when the platform reports one.
    position: Option<Point>,
    /// The widget the drag is over, for enter/leave.
    hover: Option<WidgetId>,
    /// The point within the hovered widget, so moves within it update a drop highlight.
    hover_point: Option<Point>,
    /// The drop was accepted and the data requested: the next `DataTransferReceived`
    /// delivers it here.
    dropped: bool,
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
        // The browser is the one platform where winit's reported size cannot be trusted for
        // the backing store: Chromium's `devicePixelContentBoxSize` reports the canvas's CSS
        // content box (e.g. 540x420 at DPR 2) rather than CSS x devicePixelRatio, so using it
        // would render at 1x and let the browser bilinearly upscale the canvas. Bevel owns the
        // whole-number scale, so the backing store is the canvas's CSS size times `ui_scale`;
        // the canvas keeps its CSS size (100% of its parent) and the browser maps the backing
        // store onto it. Fractional DPRs (125%) use nearest scaling via `image-rendering:
        // pixelated` (DESIGN.md §8).
        #[cfg(target_arch = "wasm32")]
        if let Self::Winit(window) = self
            && let Some(size) = web_surface_size(window)
        {
            return size;
        }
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

    fn set_cursor(&self, cursor: Cursor) {
        if let Some(window) = self.winit() {
            window.set_cursor(cursor_icon(cursor).into());
        }
    }

    fn is_maximized(&self) -> bool {
        self.winit().is_some_and(|window| window.is_maximized())
    }
}

struct Host {
    /// Wheel movement in lines not yet delivered, horizontal and vertical (touchpads send
    /// fractions).
    wheel_rest: (f64, f64),
    window: HostWindow,
    surface: Option<RenderSurface>,
    kind: HostKind,
    scale: i32,
    /// The last known device-pixel surface size. Cached so painting and layout do not have to
    /// ask the browser for the canvas's CSS size every frame; `SurfaceResized` and a scale
    /// change refresh it.
    surface_size: PhysicalSize<u32>,
    /// Pointer position in logical pixels, if it is over the window.
    pointer: Option<Point>,
    /// A caption button being held down.
    pressed: Option<(FormId, CaptionButton)>,
    /// The caption button under the pointer, for its hot look.
    hot_caption: Option<(FormId, CaptionButton)>,
    drag: Option<Drag>,
    /// The widget under the pointer.
    hover: Option<(FormId, WidgetId)>,
    /// The widget the left button went down on: it gets every pointer event until release.
    capture: Option<(FormId, WidgetId)>,
    /// Where the left button went down, in the window's logical pixels (for the drag
    /// threshold).
    press_origin: Option<Point>,
    /// Where the right button went down, in the window's logical pixels, while it is held.
    right_press_origin: Option<Point>,
    /// Whether the held right button moved beyond [`RIGHT_DRAG_THRESHOLD`].
    right_dragged: bool,
    /// The mouse buttons held down over this window.
    held: input::MouseButtons,
    /// Whether Control+left-click is a secondary click that asks for a context menu, as it is
    /// on macOS. Tests can override it for hosts on other platforms.
    control_click_context_menu: bool,
    /// The current left-button press was a Control+click routed to the right button, so its
    /// release goes there too even if Control was let go first.
    control_click: bool,
    /// The last frame showed an animating viewport: keep drawing frames.
    animating: bool,
    /// When the last animation frame was drawn.
    last_frame: Option<Instant>,
    focused: bool,
    cursor: Cursor,
    title: String,
    /// macOS only: whether bevel maximized the window, and its frame before that (outer
    /// position, client size). See [`Host::is_maximized`].
    maximized: Option<(PhysicalPosition<i32>, PhysicalSize<u32>)>,
    modifiers: Modifiers,
    /// The last left-button press: when, where and how many clicks in a row it made.
    last_click: Option<(Instant, Point, u8)>,
    /// Scripted click count for the next left-button press (`Harness::double_click`).
    forced_click_count: Option<u8>,
    /// The press was the second of a double click on the system-menu icon: the release must
    /// not open the menu the first click already showed.
    icon_double: bool,
    /// Whether IME is enabled, and the caret rectangle it was last told about.
    ime: Option<Rect>,
    /// AccessKit adapter, node ids and previous tree for this window.
    #[cfg(all(feature = "accessibility", not(target_arch = "wasm32")))]
    a11y: a11y::HostA11y,
    /// The X11 bounding-shape rectangles last applied (or `Some(None)` when cleared), so a
    /// resize, maximize/restore, theme/scheme switch or DPI change updates it only when the
    /// desired geometry changes.
    #[cfg(target_os = "linux")]
    x11_shape: Option<Option<Vec<Rect>>>,
    /// The form whose X11 window owns this one through `WM_TRANSIENT_FOR`, if any.
    #[cfg(target_os = "linux")]
    x11_parent: Option<FormId>,
}

impl Host {
    fn new(window: HostWindow, kind: HostKind) -> Self {
        let scale = ui_scale(window.scale_factor());
        let surface_size = window.surface_size();
        Self {
            window,
            surface: None,
            kind,
            scale,
            surface_size,
            pointer: None,
            pressed: None,
            hot_caption: None,
            drag: None,
            hover: None,
            capture: None,
            press_origin: None,
            right_press_origin: None,
            right_dragged: false,
            held: input::MouseButtons::default(),
            control_click_context_menu: crate::is_macos(),
            control_click: false,
            animating: false,
            last_frame: None,
            focused: false,
            cursor: Cursor::Arrow,
            title: String::new(),
            maximized: None,
            modifiers: Modifiers::default(),
            last_click: None,
            forced_click_count: None,
            icon_double: false,
            ime: None,
            wheel_rest: (0.0, 0.0),
            #[cfg(all(feature = "accessibility", not(target_arch = "wasm32")))]
            a11y: a11y::HostA11y::default(),
            #[cfg(target_os = "linux")]
            x11_shape: None,
            #[cfg(target_os = "linux")]
            x11_parent: None,
        }
    }

    /// Whether the window is maximized. On macOS winit can't tell for a borderless window:
    /// AppKit's `isZoomed` says no for a zoomed borderless window (and asking resizes the
    /// window, see the `SurfaceResized` handler). Only bevel's caption buttons maximize a
    /// borderless window there, so bevel keeps track itself.
    fn is_maximized(&self) -> bool {
        if crate::is_macos() {
            self.maximized.is_some()
        } else {
            self.window.is_maximized()
        }
    }

    /// The window's client size in logical pixels.
    fn logical_size(&self) -> Size {
        Size::new(
            self.surface_size.width as i32 / self.scale,
            self.surface_size.height as i32 / self.scale,
        )
    }

    fn set_cursor(&mut self, cursor: Cursor) {
        if self.cursor != cursor {
            self.cursor = cursor;
            self.window.set_cursor(cursor);
        }
    }

    /// The form that gets keyboard input: the window's form, or the topmost virtual window
    /// that isn't minimized.
    fn active_form<M: Send + 'static>(&self, ui: &Ui<M>) -> Option<FormId> {
        match &self.kind {
            // A form blocked by a modal one takes no keys.
            HostKind::Native(id) => Some(*id).filter(|id| ui.modal_for(*id).is_none()),
            HostKind::Popup(id) => ui.popup(*id).map(|popup| popup.form),
            HostKind::Desktop { z_order } => z_order.last().copied().filter(|id| {
                ui.modal_for(*id).is_none()
                    && ui
                        .forms
                        .get(*id)
                        .is_some_and(|form| form.state != WindowState::Minimized)
            }),
        }
    }

    /// Counts a left-button press at `point` towards a double or triple click.
    fn count_click(&mut self, point: Point, now: web_time::Instant) -> u8 {
        if let Some(clicks) = self.forced_click_count.take() {
            self.last_click = Some((now, point, clicks));
            return clicks;
        }
        let clicks = match self.last_click {
            Some((time, at, clicks))
                if now.duration_since(time) <= DOUBLE_CLICK_TIME
                    && (point.x - at.x).abs() <= DOUBLE_CLICK_DISTANCE
                    && (point.y - at.y).abs() <= DOUBLE_CLICK_DISTANCE =>
            {
                clicks % 3 + 1
            }
            _ => 1,
        };
        self.last_click = Some((now, point, clicks));
        clicks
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
    clipboard: Rc<RefCell<Clipboard>>,
    /// Wayland: app windows were made click-through while a system picker is open.
    #[cfg(all(feature = "native-dialogs", not(target_arch = "wasm32")))]
    picker_input_disabled: bool,
    #[cfg(target_arch = "wasm32")]
    paste_slot: web::PasteSlot,
    /// Web: dropped files wait here for the event loop.
    #[cfg(target_arch = "wasm32")]
    file_slot: web::FileDropSlot,
    /// Web: the browser's exact lock state waits here.
    #[cfg(target_arch = "wasm32")]
    lock_keys_slot: web::LockKeysSlot,
    /// Web: DOM_DELTA_PAGE wheel events wait here.
    #[cfg(target_arch = "wasm32")]
    page_wheel_slot: web::PageWheelSlot,
    /// Web: the hidden textarea that bridges IME composition and key events.
    #[cfg(target_arch = "wasm32")]
    web_ime: Option<web::WebIme>,
    /// Native: the file drag from another program in progress.
    dnd: Option<NativeDnd>,
    /// Whether the caret is in the visible half of its blink.
    caret_on: bool,
    /// The window with a blinking caret, and when it next toggles.
    caret: Option<(WindowId, Instant)>,
    /// The windows of open popups (`popups.rs`).
    popup_windows: HashMap<crate::popup::PopupId, popups::PopupWindow>,
    /// A window lost the focus: close popups unless another bevel window has it now.
    focus_lost: bool,
    /// The window whose pointer position is in `Ui::pointer_target`, so a late leave from an
    /// old window does not erase the target after the pointer already entered a popup.
    pointer_host: Option<WindowId>,
    /// The X11 SHAPE connection, opened lazily on X11 (not Wayland).
    #[cfg(target_os = "linux")]
    x11: x11::X11Shape,
    error: Rc<RefCell<Option<Error>>>,
    /// Events from the platform accessibility adapters, drained on the main thread.
    #[cfg(all(feature = "accessibility", not(target_arch = "wasm32")))]
    a11y_events: Arc<Mutex<Vec<a11y::A11yEvent>>>,
    #[cfg(not(target_arch = "wasm32"))]
    dev: dev::DevHooks,
}

impl<A: Application> Runner<A> {
    fn new(
        proxy: Option<winit::event_loop::EventLoopProxy>,
        mode: Mode,
        error: Rc<RefCell<Option<Error>>>,
    ) -> Self {
        let ui = Ui::new(proxy);
        let clipboard = ui.clipboard.clone();
        let mut runner = Self {
            app: None,
            ui,
            mode,
            hosts: HashMap::new(),
            gpu: None,
            gpu_state: GpuState::Uninitialized,
            #[cfg(target_arch = "wasm32")]
            gpu_result: Default::default(),
            draw: DrawList::new(),
            atlas: Atlas::new(),
            glyphs: GlyphCache::default(),
            clipboard,
            #[cfg(all(feature = "native-dialogs", not(target_arch = "wasm32")))]
            picker_input_disabled: false,
            #[cfg(target_arch = "wasm32")]
            paste_slot: Default::default(),
            #[cfg(target_arch = "wasm32")]
            file_slot: Default::default(),
            #[cfg(target_arch = "wasm32")]
            lock_keys_slot: Default::default(),
            #[cfg(target_arch = "wasm32")]
            page_wheel_slot: Default::default(),
            #[cfg(target_arch = "wasm32")]
            web_ime: None,
            dnd: None,
            caret_on: true,
            caret: None,
            popup_windows: HashMap::new(),
            focus_lost: false,
            pointer_host: None,
            #[cfg(target_os = "linux")]
            x11: x11::X11Shape::new(),
            error,
            #[cfg(all(feature = "accessibility", not(target_arch = "wasm32")))]
            a11y_events: Arc::new(Mutex::new(Vec::new())),
            #[cfg(not(target_arch = "wasm32"))]
            dev: dev::DevHooks::from_env(std::time::Instant::now()),
        };
        #[cfg(not(target_arch = "wasm32"))]
        {
            runner.ui.virtual_desktop = !matches!(runner.mode, Mode::Native);
        }
        #[cfg(target_arch = "wasm32")]
        {
            runner.ui.virtual_desktop = true;
        }
        runner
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
        #[cfg(target_arch = "wasm32")]
        self.flush_web_input();
        self.flush_clipboard();
        #[cfg(all(feature = "accessibility", not(target_arch = "wasm32")))]
        self.process_a11y_events();
        if !self.update_forms() {
            event_loop.exit();
            return;
        }
        self.flush_clipboard();
        self.ui.sync_dock_windows();

        if let Err(error) = self.create_hosts(event_loop) {
            self.fail(event_loop, error);
            return;
        }
        self.apply_window_commands();
        self.sync_popups(event_loop);

        match self.gpu_state {
            GpuState::Uninitialized => self.start_gpu(event_loop),
            GpuState::Ready => self.create_surfaces(event_loop),
            GpuState::Pending | GpuState::Failed => {}
        }

        #[cfg(all(feature = "accessibility", not(target_arch = "wasm32")))]
        let a11y_changed = self.ui.dirty || !self.ui.redraw.is_empty() || self.ui.caret_moved;
        self.apply_changes();
        // Docking may have created or closed floating windows while messages were handled.
        self.ui.sync_dock_windows();
        self.apply_window_moves();
        if let Err(error) = self.create_hosts(event_loop) {
            self.fail(event_loop, error);
            return;
        }
        self.create_surfaces(event_loop);
        self.apply_window_moves();
        #[cfg(all(feature = "native-dialogs", not(target_arch = "wasm32")))]
        self.sync_picker_input();
        #[cfg(target_os = "linux")]
        self.sync_native_parents();
        #[cfg(target_os = "linux")]
        self.sync_x11_shapes();
        self.update_caret(event_loop);
        self.update_ime();
        #[cfg(all(feature = "accessibility", not(target_arch = "wasm32")))]
        {
            if a11y_changed {
                for host in self.hosts.values_mut() {
                    host.a11y.mark_dirty();
                }
            }
            self.sync_a11y();
        }
    }

    /// Keeps every native X11 window's SHAPE bounding region in step with the rounded caption
    /// corners: a resize, maximize/restore, theme or scheme switch and DPI change all end up
    /// here through [`Runner::sync`]. Wayland windows have no X11 handle and are left alone.
    #[cfg(target_os = "linux")]
    fn sync_x11_shapes(&mut self) {
        let Self { ui, hosts, x11, .. } = self;
        for host in hosts.values_mut() {
            let HostKind::Native(form_id) = host.kind else {
                continue;
            };
            let Some(window) = host.window.winit() else {
                continue;
            };
            let Some(window_id) = x11::X11Shape::window_id(window.as_ref()) else {
                continue;
            };
            let desired = native_shape_rectangles(ui, form_id, host);
            if host.x11_shape.as_ref() == Some(&desired) {
                continue;
            }
            log::debug!(
                "X11 SHAPE: form {form_id:?} window {window_id:#x} scale {} size {:?} -> {:?}",
                host.scale,
                host.surface_size,
                desired.as_ref().map(Vec::len)
            );
            // A fresh window already has the default rectangular shape, and Classic has no
            // rounded corners, so the first sync does not need a round trip to clear it.
            if host.x11_shape.is_some() || desired.is_some() {
                x11.apply(window_id, desired.as_deref());
            }
            host.x11_shape = Some(desired);
        }
    }

    #[cfg(all(feature = "accessibility", not(target_arch = "wasm32")))]
    fn init_host_a11y(&self, host: &mut Host) {
        let window = host.window.clone();
        let proxy = self.ui.proxy.clone();
        let events = self.a11y_events.clone();
        let mut a11y = std::mem::take(&mut host.a11y);
        a11y.attach(&window, proxy, events);
        host.a11y = a11y;
    }

    #[cfg(all(feature = "accessibility", not(target_arch = "wasm32")))]
    fn process_a11y_events(&mut self) {
        let events = {
            let mut queue = self
                .a11y_events
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner());
            std::mem::take(&mut *queue)
        };
        let mut actions = Vec::new();
        for event in events {
            match event {
                a11y::A11yEvent::Activate(window) => {
                    if let Some(host) = self.hosts.get_mut(&window) {
                        host.a11y.reset_for_activation();
                    }
                }
                #[cfg(any(
                    target_os = "linux",
                    target_os = "dragonfly",
                    target_os = "freebsd",
                    target_os = "openbsd",
                    target_os = "netbsd"
                ))]
                a11y::A11yEvent::Deactivate(window) => {
                    if let Some(host) = self.hosts.get_mut(&window) {
                        host.a11y.deactivate();
                    }
                }
                a11y::A11yEvent::Action(window, request) => actions.push((window, request)),
            }
        }
        for (window, request) in actions {
            let target = self
                .hosts
                .get(&window)
                .and_then(|host| host.a11y.target(request.target_node));
            if let Some(target) = target
                && a11y::perform_action(&mut self.ui, &target, &request)
                && let Some(host) = self.hosts.get_mut(&window)
            {
                host.a11y.mark_dirty_always();
            }
        }
    }

    #[cfg(all(feature = "accessibility", not(target_arch = "wasm32")))]
    fn sync_a11y(&mut self) {
        let Self {
            ui,
            hosts,
            popup_windows,
            ..
        } = self;
        for host in hosts.values_mut() {
            let mut a11y = std::mem::take(&mut host.a11y);
            a11y.flush(ui, host, popup_windows);
            host.a11y = a11y;
        }
    }

    /// Delivers files dropped on the browser canvas (read asynchronously by `web.rs`) and
    /// the browser's reported lock state.
    #[cfg(target_arch = "wasm32")]
    fn flush_web_input(&mut self) {
        let locks = self.lock_keys_slot.borrow_mut().take();
        if let Some((caps, num, scroll)) = locks {
            self.ui.report_lock_keys(caps, num, scroll);
        }
        let dropped = self.file_slot.borrow_mut().take();
        if let Some((point, files)) = dropped
            && !files.is_empty()
            && let Some(window) = self.hosts.keys().copied().next()
        {
            self.deliver_files(window, point, &files);
        }
        let page_wheel = self.page_wheel_slot.borrow_mut().take();
        if let Some((x, y)) = page_wheel
            && let Some(window) = self.hosts.keys().copied().next()
        {
            self.wheel(
                window,
                winit::event::MouseScrollDelta::LineDelta(x as f32, y as f32),
                input::ScrollSource::Unknown,
            );
        }
        let ime_events = self
            .web_ime
            .as_ref()
            .map(web::WebIme::take_events)
            .unwrap_or_default();
        if let Some(window) = self.hosts.keys().copied().next() {
            for event in ime_events {
                self.ime_input(window, event);
            }
        }
    }

    /// Delivers files dropped on the widget at `point` (window logical). Returns whether a
    /// widget took them.
    #[cfg_attr(not(target_arch = "wasm32"), allow(dead_code))]
    fn deliver_files(
        &mut self,
        window: WindowId,
        point: Point,
        files: &[crate::DroppedFile],
    ) -> bool {
        let Some((_, widget, local)) = self.file_target(window, point) else {
            return false;
        };
        let accepted = self.ui.files_dropped(widget, local, files);
        if accepted {
            self.ui.dirty = true;
        }
        accepted
    }

    /// Moves and resizes native windows whose forms the app or a restored dock layout
    /// repositioned.
    fn apply_window_moves(&mut self) {
        let moves = std::mem::take(&mut self.ui.window_moves);
        for form in moves {
            let Some(form_entry) = self.ui.forms.get(form) else {
                continue;
            };
            let Some(host) = self
                .hosts
                .values()
                .find(|host| matches!(host.kind, HostKind::Native(id) if id == form))
            else {
                continue;
            };
            let Some(window) = host.window.winit() else {
                continue;
            };
            let scale = host.scale;
            let bounds = form_entry.bounds;
            let _ = window.request_surface_size(physical(bounds.size(), scale).into());
            window.set_outer_position(
                PhysicalPosition::new(bounds.x * scale, bounds.y * scale).into(),
            );
            if let Some(host) = self
                .hosts
                .values_mut()
                .find(|host| matches!(host.kind, HostKind::Native(id) if id == form))
            {
                host.surface_size = physical(bounds.size(), scale);
            }
        }
    }

    /// Writes copied text and pictures to the clipboard and delivers pasted text.
    fn flush_clipboard(&mut self) {
        if let Some(text) = self.ui.clipboard_out.take() {
            self.ui.clipboard_has_text = !text.is_empty();
            self.ui.clipboard_text = text.clone();
            self.clipboard.borrow_mut().set(text);
        }
        if let Some(image) = self.ui.clipboard_image_out.take() {
            self.ui.clipboard_has_image = true;
            self.ui.clipboard_image = Some(image.clone());
            self.clipboard.borrow_mut().set_image(&image);
        }
        if let Some(widget) = self.ui.paste_request.take() {
            #[cfg(target_arch = "wasm32")]
            if let Some(proxy) = self.ui.proxy.clone() {
                web::clipboard_read(widget, self.paste_slot.clone(), proxy);
            }
            if let Some(text) = self.clipboard.borrow_mut().get() {
                self.ui.clipboard_has_text = !text.is_empty();
                self.ui.clipboard_text = text.clone();
                self.ui
                    .with_widget(widget, |widget, cx| widget.paste(&text, cx));
            }
        }
        #[cfg(target_arch = "wasm32")]
        {
            let pasted = self.paste_slot.borrow_mut().take();
            if let Some((widget, text)) = pasted {
                self.ui.clipboard_has_text = !text.is_empty();
                self.ui.clipboard_text = text.clone();
                self.ui
                    .with_widget(widget, |widget, cx| widget.paste(&text, cx));
            }
        }
    }

    /// The window whose active form has a focused widget with a caret.
    fn caret_window(&self) -> Option<WindowId> {
        self.hosts.iter().find_map(|(id, host)| {
            let form = host.active_form(&self.ui)?;
            let focus = self.ui.forms.get(form)?.focus?;
            let blinks = host.focused
                && self.ui.caret_blink
                && self.ui.can_focus(focus)
                && self.ui.widgets[focus].widget.has_caret();
            blinks.then_some(*id)
        })
    }

    /// Restarts the caret blink after the caret moved, and schedules the next toggle.
    fn update_caret(&mut self, event_loop: &dyn ActiveEventLoop) {
        let window = self.caret_window();
        let moved = std::mem::take(&mut self.ui.caret_moved);
        if moved || window != self.caret.map(|(id, _)| id) {
            if !self.caret_on
                && let Some(host) = window.and_then(|id| self.hosts.get(&id))
            {
                host.window.request_redraw();
            }
            self.caret_on = true;
            let now = self.ui.now();
            self.caret = window.map(|id| (id, now + CARET_BLINK));
        }
        let next = self
            .caret
            .map(|(_, when)| when)
            .into_iter()
            .chain(self.ui.next_timer())
            .min();
        event_loop.set_control_flow(match next {
            Some(when) => ControlFlow::WaitUntil(when),
            None => ControlFlow::Wait,
        });
    }

    /// Toggles the caret when its time comes.
    fn blink(&mut self) {
        let Some((window, when)) = self.caret else {
            return;
        };
        let now = self.ui.now();
        if now < when {
            return;
        }
        self.caret_on = !self.caret_on;
        let next = now + CARET_BLINK;
        self.caret = Some((window, next));
        if let Some(host) = self.hosts.get(&window) {
            host.window.request_redraw();
        }
    }

    /// Turns IME on while a widget with a caret has the focus, and keeps its candidate window
    /// next to the caret.
    fn update_ime(&mut self) {
        #[cfg(target_arch = "wasm32")]
        {
            let caret_window = self.caret_window();
            let Self {
                hosts, ui, web_ime, ..
            } = self;
            let Some(ime) = web_ime.as_ref() else {
                return;
            };
            for (id, host) in hosts.iter_mut() {
                let caret = (Some(*id) == caret_window)
                    .then(|| caret_rect(ui, host))
                    .flatten();
                if host.ime != caret {
                    web::set_ime_active(ime, caret);
                    host.ime = caret;
                }
            }
        }
        #[cfg(not(target_arch = "wasm32"))]
        {
            let caret_window = self.caret_window();
            let Self { hosts, ui, .. } = self;
            for (id, host) in hosts.iter_mut() {
                let Some(window) = host.window.winit().cloned() else {
                    continue;
                };
                let caret = (Some(*id) == caret_window)
                    .then(|| caret_rect(ui, host))
                    .flatten();
                match (host.ime, caret) {
                    (None, None) => {}
                    (Some(_), None) => {
                        let _ = window.request_ime_update(ImeRequest::Disable);
                        host.ime = None;
                    }
                    (old, Some(rect)) if old != Some(rect) => {
                        let s = f64::from(host.scale);
                        let position = winit::dpi::LogicalPosition::new(
                            f64::from(rect.x) * s,
                            f64::from(rect.y) * s,
                        );
                        let position = winit::dpi::PhysicalPosition::new(position.x, position.y);
                        let size = winit::dpi::PhysicalSize::new(
                            f64::from(rect.width) * s,
                            f64::from(rect.height) * s,
                        );
                        let data = ImeRequestData::default()
                            .with_cursor_area(position.into(), size.into());
                        let request = if old.is_some() {
                            ImeRequest::Update(data)
                        } else {
                            let caps = ImeCapabilities::new().with_cursor_area();
                            match ImeEnableRequest::new(caps, data) {
                                Some(request) => ImeRequest::Enable(request),
                                None => continue,
                            }
                        };
                        if let Err(error) = window.request_ime_update(request) {
                            log::debug!("IME: {error}");
                        }
                        host.ime = Some(rect);
                    }
                    _ => {}
                }
            }
        }
    }

    /// Dispatches pending messages and drops closed forms. Returns false once the app's last
    /// form has closed.
    /// Refreshes the raw window handles of every form's host window for the native pickers.
    #[cfg(all(feature = "native-dialogs", not(target_arch = "wasm32")))]
    fn sync_parent_windows(&mut self) {
        let mut parents = HashMap::new();
        for host in self.hosts.values() {
            let Some(window) = host.window.winit() else {
                continue;
            };
            let Some(parent) = crate::commdlg::native::PickerParent::from_window(window.as_ref())
            else {
                continue;
            };
            match &host.kind {
                HostKind::Native(form) => {
                    parents.insert(*form, parent);
                }
                HostKind::Desktop { z_order } => {
                    for form in z_order {
                        parents.insert(*form, parent);
                    }
                }
                HostKind::Popup(_) => {}
            }
        }
        self.ui.parent_windows = parents;
    }

    fn update_forms(&mut self) -> bool {
        #[cfg(all(feature = "native-dialogs", not(target_arch = "wasm32")))]
        self.ui.process_native_completions();
        #[cfg(all(feature = "native-dialogs", not(target_arch = "wasm32")))]
        self.sync_parent_windows();
        if let Some(app) = self.app.as_mut() {
            while let Some(message) = self.ui.next_message() {
                #[cfg(not(target_arch = "wasm32"))]
                self.dev.dispatched();
                app.update(message, &mut self.ui);
            }
        }

        for (id, owner) in self.ui.remove_closed() {
            self.hosts.retain(|_, host| match &mut host.kind {
                HostKind::Native(form) => *form != id,
                HostKind::Popup(_) => true,
                HostKind::Desktop { z_order } => {
                    z_order.retain(|form| *form != id);
                    true
                }
            });
            // A modal form gives the activation back to its owner, as in Win32.
            if let Some(owner) = owner {
                self.activate_form(owner);
            }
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
        // Upload the active theme's atlas once per change, and free the old texture. A data
        // theme's atlas is recolored for the active scheme first; the result is cached by
        // scheme name, so repeated frames and switching back do no recoloring. Wait for a GPU
        // if one is still starting (the browser creates it asynchronously).
        if self.ui.theme_changed
            && let Some(gpu) = self.gpu.as_mut()
        {
            self.ui.theme_changed = false;
            self.ui.theme_uploads += 1;
            let scheme = &self.ui.scheme;
            let recolored = self
                .ui
                .theme
                .as_mut()
                .and_then(|theme| theme.recolored_atlas(scheme));
            match recolored {
                Some(atlas) => gpu.set_theme(atlas),
                None => gpu.clear_theme(),
            }
        }
        self.ui.process_notifies();
        self.ui.validate_focus();
        self.ui.initial_focus();
        self.layout_hosts();
        self.refresh_cursors();
        let redraw = std::mem::take(&mut self.ui.redraw);
        if !self.ui.dirty {
            for host in self.hosts.values() {
                let shows = |id: &FormId| match &host.kind {
                    HostKind::Native(form) => form == id,
                    HostKind::Popup(popup) => self.ui.popup(*popup).is_some_and(|p| p.form == *id),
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

    /// Brings a form to the front and gives it the keyboard: a native window is focused, a
    /// virtual one raised. A form blocked by a modal one activates that instead.
    fn activate_form(&mut self, form: FormId) {
        let form = self.ui.modal_for(form).unwrap_or(form);
        // A form waiting for a system picker must not be activated over the picker: on
        // Wayland its activation would raise it above a picker the portal left unparented.
        #[cfg(all(feature = "native-dialogs", not(target_arch = "wasm32")))]
        let picker_waiting = self.ui.native_picker_blocks(form);
        for host in self.hosts.values_mut() {
            match &mut host.kind {
                HostKind::Native(id) if *id == form => {
                    if let Some(window) = host.window.winit() {
                        window.focus_window();
                        #[cfg(target_os = "linux")]
                        if is_wayland_window(window.as_ref()) {
                            #[cfg(all(feature = "native-dialogs", not(target_arch = "wasm32")))]
                            if picker_waiting {
                                continue;
                            }
                            window.request_user_attention(Some(
                                winit::window::UserAttentionType::Critical,
                            ));
                        }
                    }
                }
                HostKind::Desktop { z_order } if z_order.contains(&form) => {
                    // The owner chain stays right under the modal form.
                    let mut chain = vec![form];
                    while let Some(owner) = self
                        .ui
                        .forms
                        .get(*chain.last().unwrap())
                        .and_then(|f| f.owner)
                    {
                        if chain.contains(&owner) {
                            break;
                        }
                        chain.push(owner);
                    }
                    for id in chain.iter().rev() {
                        if z_order.contains(id) {
                            z_order.retain(|f| f != id);
                            z_order.push(*id);
                        }
                    }
                    // Floating tool windows stay above the main window.
                    let children: Vec<FormId> = self
                        .ui
                        .forms
                        .iter()
                        .filter(|(_, f)| f.dock_owner.is_some_and(|o| z_order.contains(&o)))
                        .map(|(id, _)| id)
                        .collect();
                    for child in children {
                        z_order.retain(|f| *f != child);
                        z_order.push(child);
                    }
                    host.window.request_redraw();
                }
                _ => {}
            }
        }
    }

    /// On Wayland desktops whose portal backend ignores `parent_window` (seen with
    /// xdg-desktop-portal-kde 6.8.4, which never imports the xdg-foreign handle), the system
    /// picker is an ordinary toplevel. Clicking one of our windows then raises it above the
    /// picker and hides the dialog that owns the keyboard. While a system picker is waiting,
    /// make our native windows click-through so those clicks cannot raise them; closing the
    /// picker or abandoning it restores normal hit testing.
    #[cfg(all(feature = "native-dialogs", not(target_arch = "wasm32")))]
    fn sync_picker_input(&mut self) {
        #[cfg(target_os = "linux")]
        let want = self.ui.has_active_native_picker()
            && self.hosts.values().any(|host| {
                matches!(host.kind, HostKind::Native(_))
                    && host
                        .window
                        .winit()
                        .is_some_and(|window| is_wayland_window(window.as_ref()))
            });
        #[cfg(not(target_os = "linux"))]
        let want = false;
        if want == self.picker_input_disabled {
            return;
        }
        self.picker_input_disabled = want;
        for host in self.hosts.values() {
            if !matches!(host.kind, HostKind::Native(_)) {
                continue;
            }
            if let Some(window) = host.window.winit() {
                let _ = window.set_cursor_hittest(!want);
                window.request_redraw();
            }
        }
    }

    /// Ties a native X11 window to its owner with `WM_TRANSIENT_FOR`. Windows, macOS and
    /// Wayland get the relationship from winit at creation; X11's winit parent handle would
    /// make the window an embedded child instead of a transient top-level window.
    #[cfg(target_os = "linux")]
    fn set_x11_parent(&mut self, host: &mut Host, form: FormId) {
        let parent = self.ui.form_parent(form);
        let Some(child) = host
            .window
            .winit()
            .and_then(|window| x11::X11Shape::window_id(window.as_ref()))
        else {
            // Wayland (and other backends): winit owns the parent relation, but remember
            // the desired link so the sync does not keep retrying it.
            host.x11_parent = parent;
            return;
        };
        let Some(parent) = parent else {
            self.x11.clear_transient_for(child);
            host.x11_parent = None;
            return;
        };
        let Some(owner) = self
            .hosts
            .values()
            .find(|host| matches!(host.kind, HostKind::Native(id) if id == parent))
            .and_then(|host| host.window.winit())
            .and_then(|window| x11::X11Shape::window_id(window.as_ref()))
        else {
            return;
        };
        self.x11.set_transient_for(child, owner);
        host.x11_parent = Some(parent);
    }

    /// Updates `WM_TRANSIENT_FOR` when a form's owner changes after its window was created.
    #[cfg(target_os = "linux")]
    fn sync_native_parents(&mut self) {
        let mut changes = Vec::new();
        for host in self.hosts.values() {
            let HostKind::Native(form) = host.kind else {
                continue;
            };
            let parent = self.ui.form_parent(form);
            if host.x11_parent != parent {
                changes.push((host.window.id(), form));
            }
        }
        for (window_id, form) in changes {
            if let Some(mut host) = self.hosts.remove(&window_id) {
                self.set_x11_parent(&mut host, form);
                self.hosts.insert(window_id, host);
            }
        }
    }

    /// Lays out every form whose widgets or size changed.
    fn layout_hosts(&mut self) {
        let mut forms = Vec::new();
        for host in self.hosts.values() {
            for (id, layout) in layouts(&self.ui, host) {
                forms.push((id, layout.client.size()));
            }
        }
        for (id, client) in forms {
            self.ui.ensure_layout(id, client);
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
                    #[cfg_attr(not(target_os = "linux"), allow(unused_mut))]
                    let mut host = self.create_native_host(event_loop, id)?;
                    if let Some(origin) = native_origin(&host) {
                        self.ui.set_form_origin(id, origin);
                    }
                    #[cfg(target_os = "linux")]
                    self.set_x11_parent(&mut host, id);
                    // Show the window only after its owner relationship is in place, so a
                    // compositor or window manager never sees an unowned dialog first.
                    if let Some(window) = host.window.winit() {
                        #[cfg(all(feature = "native-dialogs", not(target_arch = "wasm32")))]
                        if self.picker_input_disabled {
                            let _ = window.set_cursor_hittest(false);
                        }
                        window.set_visible(true);
                    }
                    self.hosts.insert(host.window.id(), host);
                }
            }
            return Ok(());
        }

        if self.hosts.is_empty() {
            let attributes = self.desktop_attributes()?;
            let window: Arc<dyn Window> = Arc::from(event_loop.create_window(attributes)?);
            #[cfg_attr(
                not(all(feature = "accessibility", not(target_arch = "wasm32"))),
                allow(unused_mut)
            )]
            let mut host = Host::new(
                HostWindow::Winit(window.clone()),
                HostKind::Desktop {
                    z_order: Vec::new(),
                },
            );
            #[cfg(all(feature = "accessibility", not(target_arch = "wasm32")))]
            self.init_host_a11y(&mut host);
            #[cfg(not(target_arch = "wasm32"))]
            window.set_visible(true);
            self.hosts.insert(host.window.id(), host);
            #[cfg(target_arch = "wasm32")]
            {
                use winit::platform::web::WindowExtWeb;
                if let (Some(proxy), Some(window)) = (
                    self.ui.proxy.clone(),
                    self.hosts
                        .values()
                        .next()
                        .and_then(|host| host.window.winit()),
                ) && let Some(canvas) = window.canvas()
                {
                    web::install_file_drop(&canvas, self.file_slot.clone(), proxy.clone());
                    self.web_ime = web::install_web_ime(&canvas, proxy.clone());
                    web::install_lock_keys(&canvas, self.lock_keys_slot.clone(), proxy.clone());
                    web::install_page_wheel(&canvas, self.page_wheel_slot.clone(), proxy);
                }
            }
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
                        if form.centered && !form.positioned && size.width > 0 {
                            let bounds = form.bounds.size();
                            let origin = Point::new(
                                ((size.width - bounds.width) / 2).max(0),
                                ((size.height - bounds.height) / 2).max(0),
                            );
                            form.bounds = Rect::from_origin_size(origin, bounds);
                        } else if !form.positioned {
                            // Cascade new windows like MDI does.
                            let step = 24 * (z_order.len() as i32 % 8);
                            let mut bounds = form.bounds.size();
                            // In the browser the desktop can still be 0×0 here.
                            let min = FrameSizes::resolve(&self.ui.scheme, self.ui.theme.as_ref())
                                .min_window_size();
                            if size.width > 0 && size.height > 0 {
                                bounds.width = bounds.width.min(size.width.max(min.width));
                                bounds.height = bounds.height.min(size.height.max(min.height));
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

    #[allow(unsafe_code)] // `with_parent_window`, see below.
    fn create_native_host(
        &self,
        event_loop: &dyn ActiveEventLoop,
        id: FormId,
    ) -> Result<Host, Error> {
        let form = &self.ui.forms[id];
        #[cfg(not(target_arch = "wasm32"))]
        let os_icons = os_icons(form.icon.as_ref(), form.taskbar_icon.as_ref());
        let scale = event_loop
            .primary_monitor()
            .map(|monitor| ui_scale(monitor.scale_factor()))
            .unwrap_or(1);
        let mut attributes = WindowAttributes::default()
            .with_title(form.caption.clone())
            .with_visible(false)
            .with_decorations(false)
            // XP and Vista frames round their top corners, so outside the frame the window has
            // to be transparent (or the OS gives us no alpha-capable surface). Classic fills
            // every pixel, so this changes nothing for it.
            .with_transparent(true)
            .with_surface_size(physical(form.bounds.size(), scale))
            .with_min_surface_size(physical(
                FrameSizes::resolve(&self.ui.scheme, self.ui.theme.as_ref()).min_window_size(),
                scale,
            ));
        // bevel applies the lines-per-notch rule itself (see `Ui::wheel_lines`); ask winit
        // for raw notches on Windows instead of letting it multiply by the system lines too.
        #[cfg(windows)]
        {
            use winit::platform::windows::WindowAttributesWindows;
            let mut platform =
                WindowAttributesWindows::default().with_use_system_scroll_speed(false);
            if let Some(taskbar) = os_icons.taskbar.clone() {
                platform = platform.with_taskbar_icon(Some(winit::icon::Icon::from(taskbar)));
            }
            attributes = attributes.with_platform_attributes(Box::new(platform));
        }
        // A Wayland app id (xdg_toplevel) and X11 WM_CLASS let panels, taskbars and
        // launchers match the window to its .desktop file and icon theme. winit's platform
        // attributes belong to one backend, so choose by the event loop's backend.
        #[cfg(target_os = "linux")]
        if let Some(app_id) = A::app_id() {
            use winit::platform::{
                wayland::{ActiveEventLoopExtWayland, WindowAttributesWayland},
                x11::{ActiveEventLoopExtX11, WindowAttributesX11},
            };
            if event_loop.is_wayland() {
                attributes = attributes.with_platform_attributes(Box::new(
                    WindowAttributesWayland::default().with_name(app_id, app_id),
                ));
            } else if event_loop.is_x11() {
                attributes = attributes.with_platform_attributes(Box::new(
                    WindowAttributesX11::default().with_name(app_id, app_id),
                ));
            }
        }
        if form.state == WindowState::Maximized {
            attributes = attributes.with_maximized(true);
        }
        if form.positioned {
            attributes = attributes.with_position(PhysicalPosition::new(
                form.bounds.x * scale,
                form.bounds.y * scale,
            ));
        } else if form.centered
            && let Some(monitor) = event_loop.primary_monitor()
            && let Some(mode) = monitor.current_video_mode()
        {
            // Centered on the primary monitor (VCL's poScreenCenter centers on the screen).
            let screen = mode.size();
            let at = monitor.position().unwrap_or_default();
            let size = physical(form.bounds.size(), scale);
            attributes = attributes.with_position(PhysicalPosition::new(
                at.x + (screen.width as i32 - size.width as i32) / 2,
                at.y + (screen.height as i32 - size.height as i32) / 2,
            ));
        }
        // A modal form, a floating tool window or any other form with an owner is tied to
        // its owner's window: the OS keeps it above the owner and (for tool windows)
        // minimizes it with the owner. Nested modals each tie to the form that opened them.
        if let Some(owner) = form.owner.or(form.dock_owner)
            && let Some(handle) = self
                .hosts
                .values()
                .find(|host| matches!(host.kind, HostKind::Native(id) if id == owner))
                .and_then(|host| host.window.winit())
                .and_then(|window| {
                    use winit::raw_window_handle::HasWindowHandle;
                    window.window_handle().ok().map(|handle| handle.as_raw())
                })
        {
            // On Windows, `with_parent_window` on a `WindowType::Window` makes a WS_CHILD
            // window: it is clipped to the main window's client area and top-level window
            // enumeration never sees it (xcap/desktop-test included). Ask for an *owned*
            // top-level window instead; it keeps the z-order and minimize/destroy
            // relationship and can sit anywhere on the desktop.
            #[cfg(windows)]
            {
                use winit::{
                    platform::windows::{HWND, WindowAttributesWindows},
                    raw_window_handle::RawWindowHandle,
                };
                if let RawWindowHandle::Win32(handle) = handle {
                    let mut platform = WindowAttributesWindows::default()
                        .with_use_system_scroll_speed(false)
                        .with_owner_window(handle.hwnd.get() as HWND);
                    if let Some(taskbar) = os_icons.taskbar.clone() {
                        platform =
                            platform.with_taskbar_icon(Some(winit::icon::Icon::from(taskbar)));
                    }
                    attributes = attributes.with_platform_attributes(Box::new(platform));
                }
            }
            // Wayland: winit calls `xdg_toplevel.set_parent` before mapping the window and
            // uses `xdg-dialog-v1`'s modal hint where the compositor supports it (falling
            // back to a normal window with the same parent). That is xdg-shell's own
            // parent relationship, so no xdg-foreign export/import is needed.
            #[cfg(target_os = "linux")]
            {
                use winit::platform::wayland::ActiveEventLoopExtWayland;
                if event_loop.is_wayland() {
                    attributes = attributes
                        .with_window_type(winit::window::WindowType::Dialog)
                        .with_modal(form.owner.is_some());
                    // SAFETY: `handle` is the owner's live window handle. The owner form
                    // outlives this child: closing an owner closes its modal forms and
                    // floating tool windows (`Ui::close` and `remove_closed`).
                    attributes = unsafe { attributes.with_parent_window(Some(handle)) };
                }
                // On X11 `with_parent_window` creates a child window embedded in the owner;
                // `create_hosts` sets `WM_TRANSIENT_FOR` before showing this window instead.
            }
            // macOS: winit adds the window as a child window ordered above its owner. (Other
            // X11 Unix targets keep the previous parent handle behaviour.)
            #[cfg(all(not(windows), not(target_os = "linux")))]
            {
                // SAFETY: `handle` is the owner's live window handle. The owner form outlives
                // its floating dock windows and modal forms.
                attributes = unsafe { attributes.with_parent_window(Some(handle)) };
            }
        }
        let window: Arc<dyn Window> = Arc::from(event_loop.create_window(attributes)?);
        #[cfg(not(target_arch = "wasm32"))]
        if let Some(icon) = os_icons.common {
            window.set_window_icon(Some(winit::icon::Icon::from(icon)));
        }
        let mut host = Host::new(HostWindow::Winit(window.clone()), HostKind::Native(id));
        #[cfg(all(feature = "accessibility", not(target_arch = "wasm32")))]
        self.init_host_a11y(&mut host);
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
            Mode::Native | Mode::Virtual | Mode::Headless => {
                let attributes = WindowAttributes::default()
                    .with_title("bevel")
                    .with_visible(false)
                    .with_surface_size(winit::dpi::LogicalSize::new(1024.0, 768.0));
                #[cfg(windows)]
                let attributes = {
                    use winit::platform::windows::WindowAttributesWindows;
                    attributes.with_platform_attributes(Box::new(
                        WindowAttributesWindows::default().with_use_system_scroll_speed(false),
                    ))
                };
                Ok(attributes)
            }
            #[cfg(target_arch = "wasm32")]
            Mode::Web(element) => web::canvas_attributes(element),
        }
    }

    fn start_gpu(&mut self, event_loop: &dyn ActiveEventLoop) {
        let Some((window, transparent)) = self.hosts.values().find_map(|host| {
            host.window
                .winit()
                .cloned()
                .map(|window| (window, matches!(host.kind, HostKind::Native(_))))
        }) else {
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
                    transparent,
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
            let _ = transparent;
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
                let transparent = matches!(host.kind, HostKind::Native(_));
                match gpu.create_surface(window.clone(), transparent) {
                    Ok(mut surface) => {
                        // The browser's canvas has a backing store bigger than winit reports;
                        // resize before the first frame (see `web_surface_size`).
                        let size = host.window.surface_size();
                        host.surface_size = size;
                        gpu.resize(&mut surface, size.width, size.height);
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

    /// The widget under a file drag at `point` (window logical), its form and the point
    /// relative to it.
    fn file_target(&self, window_id: WindowId, point: Point) -> Option<(FormId, WidgetId, Point)> {
        let host = self.hosts.get(&window_id)?;
        let Some((form, layout, Part::Client)) = hit_test(&self.ui, host, point) else {
            return None;
        };
        let widget = widget_at(&self.ui, form, layout.client, point)?;
        let client = form_client(&self.ui, host, form);
        let entry = self.ui.widgets.get(widget)?;
        Some((form, widget, point - client.origin() - entry.rect.origin()))
    }

    /// A file drag's position turned into window logical pixels.
    fn dnd_point(&self, window_id: WindowId, position: PhysicalPosition<f64>) -> Option<Point> {
        let host = self.hosts.get(&window_id)?;
        Some(Point::new(
            (position.x / host.scale as f64).floor() as i32,
            (position.y / host.scale as f64).floor() as i32,
        ))
    }

    fn dnd_entered(
        &mut self,
        event_loop: &dyn ActiveEventLoop,
        window_id: WindowId,
        id: DataTransferId,
        position: Option<PhysicalPosition<f64>>,
    ) {
        let point = position.and_then(|position| self.dnd_point(window_id, position));
        self.dnd = Some(NativeDnd {
            id,
            window: window_id,
            position: point,
            hover: None,
            hover_point: None,
            dropped: false,
        });
        self.dnd_hover(event_loop, id);
    }

    fn dnd_moved(
        &mut self,
        event_loop: &dyn ActiveEventLoop,
        id: DataTransferId,
        position: PhysicalPosition<f64>,
    ) {
        let Some(window) = self.dnd.as_ref().map(|dnd| dnd.window) else {
            return;
        };
        if self.dnd.as_ref().is_none_or(|dnd| dnd.id != id) {
            return;
        }
        if let Some(point) = self.dnd_point(window, position)
            && let Some(dnd) = &mut self.dnd
        {
            dnd.position = Some(point);
        }
        self.dnd_hover(event_loop, id);
    }

    fn dnd_hover(&mut self, event_loop: &dyn ActiveEventLoop, id: DataTransferId) {
        let Some(dnd) = &self.dnd else {
            return;
        };
        if dnd.id != id {
            return;
        }
        let (window, point) = (dnd.window, dnd.position);
        let target = point.and_then(|point| self.file_target(window, point));
        let widget = target.map(|(_, widget, _)| widget);
        let accepted = widget.is_some_and(|widget| self.ui.accepts_files(widget));
        let actions: &[DndAction] = if accepted { &[DndAction::Copy] } else { &[] };
        let _ = event_loop.set_valid_dnd_actions(id, actions);
        let old = self.dnd.as_ref().and_then(|dnd| dnd.hover);
        let hover_point = target.map(|(_, _, local)| local);
        let moved = self
            .dnd
            .as_ref()
            .is_some_and(|dnd| dnd.hover_point != hover_point);
        if old != widget {
            if let Some(old) = old {
                self.ui.files_hover(
                    old,
                    self.dnd
                        .as_ref()
                        .and_then(|dnd| dnd.hover_point)
                        .unwrap_or_default(),
                    false,
                );
            }
            if let Some((_, widget, local)) = target {
                self.ui.files_hover(widget, local, true);
            }
            if let Some(dnd) = &mut self.dnd {
                dnd.hover = widget;
                dnd.hover_point = hover_point;
            }
            self.ui.dirty = true;
        } else if moved && let Some((_, widget, local)) = target {
            self.ui.files_hover(widget, local, true);
            if let Some(dnd) = &mut self.dnd {
                dnd.hover_point = hover_point;
            }
            self.ui.dirty = true;
        }
    }

    fn dnd_dropped(&mut self, event_loop: &dyn ActiveEventLoop, id: DataTransferId) {
        let Some(dnd) = &mut self.dnd else {
            return;
        };
        if dnd.id != id {
            return;
        }
        dnd.dropped = true;
        // The data arrives asynchronously; but the drag was accepted, so request it now.
        if let Err(error) = event_loop.fetch_data_transfer(id, &TypeHint::UriList) {
            log::debug!("couldn't fetch the dropped files: {error:?}");
        }
    }

    fn dnd_received(
        &mut self,
        id: DataTransferId,
        value: Arc<dyn winit::data_transfer::TypedData>,
    ) {
        let Some(dnd) = self.dnd.take() else {
            return;
        };
        if dnd.id != id || !dnd.dropped {
            self.dnd = Some(dnd);
            return;
        }
        let uris = value.try_as_uris().or_else(|_| {
            value
                .try_as_string()
                .map(|text| text.lines().map(str::to_owned).collect())
        });
        let files: Vec<crate::DroppedFile> = uris
            .unwrap_or_default()
            .iter()
            .filter_map(|uri| file_uri_path(uri))
            .map(crate::DroppedFile::from_path)
            .collect();
        if let Some(old) = dnd.hover {
            self.ui
                .files_hover(old, dnd.hover_point.unwrap_or_default(), false);
        }
        if let Some(point) = dnd.position
            && let Some((_, widget, local)) = self.file_target(dnd.window, point)
            && !files.is_empty()
            && self.ui.files_dropped(widget, local, &files)
        {
            log::debug!("dropped {} file(s) on a widget", files.len());
        }
        self.ui.dirty = true;
    }

    fn dnd_left(&mut self, id: DataTransferId) {
        let Some(dnd) = self.dnd.take() else {
            return;
        };
        if dnd.id != id {
            self.dnd = Some(dnd);
            return;
        }
        if let Some(old) = dnd.hover {
            self.ui
                .files_hover(old, dnd.hover_point.unwrap_or_default(), false);
        }
        self.ui.dirty = true;
    }

    fn handle_window_event(
        &mut self,
        event_loop: &dyn ActiveEventLoop,
        window_id: WindowId,
        event: WindowEvent,
    ) {
        // File drags from other programs (winit's data transfer API) come first: they need
        // the event loop, not the window's pointer state.
        match &event {
            WindowEvent::DragEntered { id, position } => {
                self.dnd_entered(event_loop, window_id, *id, *position);
                return;
            }
            WindowEvent::DragPosition { id, position, .. } => {
                self.dnd_moved(event_loop, *id, *position);
                return;
            }
            WindowEvent::DragDropped { id, .. } => {
                self.dnd_dropped(event_loop, *id);
                return;
            }
            WindowEvent::DragLeft { id } => {
                self.dnd_left(*id);
                return;
            }
            WindowEvent::DataTransferReceived { id, value, .. } => {
                self.dnd_received(*id, value.clone());
                return;
            }
            _ => {}
        }
        let Some(host) = self.hosts.get_mut(&window_id) else {
            return;
        };
        #[cfg(all(feature = "accessibility", not(target_arch = "wasm32")))]
        if matches!(
            event,
            WindowEvent::Moved(_)
                | WindowEvent::SurfaceResized(_)
                | WindowEvent::ScaleFactorChanged { .. }
                | WindowEvent::Focused(_)
        ) {
            let focused = match &event {
                WindowEvent::Focused(focused) => *focused,
                _ => host.focused,
            };
            let window = host.window.clone();
            let mut a11y = std::mem::take(&mut host.a11y);
            a11y.process_event(focused, &window, &event);
            host.a11y = a11y;
        }
        match event {
            WindowEvent::CloseRequested | WindowEvent::Destroyed
                if matches!(host.kind, HostKind::Popup(_)) =>
            {
                // The compositor dismissed the popup (an outside click on Wayland).
                log::debug!("the system closed a popup window ({event:?})");
                self.ui.close_all_popups();
            }
            WindowEvent::Moved(_) if matches!(host.kind, HostKind::Native(_)) => {
                // Win32 closes menus when their window moves.
                self.ui.close_all_popups();
                let form = match &host.kind {
                    HostKind::Native(id) => *id,
                    _ => return,
                };
                if let Some(origin) = native_origin(host) {
                    self.ui.set_form_origin(form, origin);
                }
                let panel = self.ui.forms.get(form).and_then(|form| form.dock_panel);
                if let Some(panel) = panel {
                    self.ui.sync_floating_rect(panel);
                }
            }
            WindowEvent::CloseRequested => match &host.kind {
                HostKind::Native(id) => self.ui.request_close(*id),
                HostKind::Popup(_) => {}
                HostKind::Desktop { z_order } => {
                    for id in z_order.clone() {
                        self.ui.request_close(id);
                    }
                }
            },
            WindowEvent::SurfaceResized(size) => {
                // In the browser winit reports the canvas's CSS content box; use bevel's own
                // backing-store size (CSS x `ui_scale`) instead.
                #[cfg(target_arch = "wasm32")]
                let size = {
                    let _ = size;
                    host.window.surface_size()
                };
                host.surface_size = size;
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
                let panel = self
                    .ui
                    .forms
                    .get(match &host.kind {
                        HostKind::Native(id) => *id,
                        _ => return,
                    })
                    .and_then(|form| form.dock_panel);
                if let Some(panel) = panel {
                    self.ui.sync_floating_rect(panel);
                }
                host.window.request_redraw();
            }
            WindowEvent::ScaleFactorChanged {
                scale_factor,
                mut surface_size_writer,
            } => {
                let scale = ui_scale(scale_factor);
                if scale != host.scale {
                    #[cfg(not(target_arch = "wasm32"))]
                    {
                        // Keep the host's logical size when the device pixels change. A
                        // native window follows its form's bounds; a virtual desktop (and a
                        // popup) keeps the logical area its forms were laid out in, so nothing
                        // shrinks or is clipped when the window moves to a 2× monitor.
                        let logical = host.logical_size();
                        host.scale = scale;
                        match host.kind {
                            HostKind::Native(id) => {
                                if let Some(form) = self.ui.forms.get(id) {
                                    let want = physical(form.bounds.size(), scale);
                                    host.surface_size = want;
                                    let _ = surface_size_writer.request_surface_size(want);
                                }
                            }
                            HostKind::Desktop { .. } | HostKind::Popup(_) => {
                                let want = physical(logical, scale);
                                host.surface_size = want;
                                let _ = surface_size_writer.request_surface_size(want);
                            }
                        }
                    }
                    #[cfg(target_arch = "wasm32")]
                    {
                        // The canvas's CSS size stays the same (100% of its parent); only the
                        // backing store changes with `ui_scale`, so don't ask winit to rewrite
                        // the CSS size. Reconfigure the surface at the new size now, because
                        // the ResizeObserver may not fire when the CSS box did not change.
                        let _ = &mut surface_size_writer;
                        host.scale = scale;
                        host.surface_size = host.window.surface_size();
                        let size = host.surface_size;
                        if let (Some(gpu), Some(surface)) = (&self.gpu, &mut host.surface) {
                            gpu.resize(surface, size.width, size.height);
                        }
                    }
                }
                host.window.request_redraw();
            }
            WindowEvent::Focused(focused) => {
                log::debug!("window {window_id:?} focused: {focused}");
                host.focused = focused;
                if !focused {
                    host.modifiers = Modifiers::default();
                    host.held = input::MouseButtons::default();
                    self.focus_lost = true;
                    self.ui.dismiss_tooltip();
                    // An auto-hide flyout closes when its window loses the focus.
                    self.ui.close_dock_flyouts();
                }
                host.window.request_redraw();
                // Activating a blocked owner (the taskbar, Alt+Tab) activates its modal form.
                if focused
                    && let HostKind::Native(id) = host.kind
                    && self.ui.modal_for(id).is_some()
                {
                    self.activate_form(id);
                }
            }
            WindowEvent::ModifiersChanged(modifiers) => {
                host.modifiers = input::from_winit_modifiers(modifiers.state());
                let state = host.modifiers;
                let point = host.pointer;
                self.ui.pointer_modifiers_changed(state);
                if let Some(host) = self.hosts.get_mut(&window_id)
                    && let Some(point) = point
                {
                    let cursor = host_cursor(&self.ui, host, point);
                    host.set_cursor(cursor);
                    host.window.request_redraw();
                }
            }
            WindowEvent::KeyboardInput { event, .. } => {
                log::trace!(
                    target: "bevel::input",
                    "key {:?} ({:?}, {:?}) {:?} text {:?}",
                    event.key_without_modifiers,
                    event.logical_key,
                    event.physical_key,
                    event.state,
                    event.text,
                );
                let event = input::from_winit_key(&event, host.modifiers);
                self.key_input(window_id, &event);
            }
            WindowEvent::Ime(ime) => self.ime_input(window_id, ime),
            WindowEvent::PointerMoved { position, .. } => {
                let point = Point::new(
                    (position.x / f64::from(host.scale)).floor() as i32,
                    (position.y / f64::from(host.scale)).floor() as i32,
                );
                self.pointer_moved(window_id, point, true);
            }
            // Entering carries a position too: a click can follow without any motion (a
            // window opening under a still pointer), so the position is recorded. It is
            // not a real move over a popup; see `pointer_moved`.
            WindowEvent::PointerEntered { position, .. } => {
                let point = Point::new(
                    (position.x / f64::from(host.scale)).floor() as i32,
                    (position.y / f64::from(host.scale)).floor() as i32,
                );
                self.pointer_moved(window_id, point, false);
            }
            WindowEvent::PointerLeft { .. } => self.pointer_left(window_id),
            WindowEvent::PointerButton { state, button, .. } => match button.mouse_button() {
                Some(MouseButton::Left) => match state {
                    ElementState::Pressed => self.pointer_pressed(window_id),
                    ElementState::Released => self.pointer_released(window_id),
                },
                Some(MouseButton::Right) => {
                    self.right_button(window_id, state == ElementState::Pressed);
                }
                Some(MouseButton::Middle) => {
                    self.widget_button(
                        window_id,
                        input::MouseButton::Middle,
                        state == ElementState::Pressed,
                    );
                }
                Some(MouseButton::Back) => {
                    self.widget_button(
                        window_id,
                        input::MouseButton::Back,
                        state == ElementState::Pressed,
                    );
                }
                Some(MouseButton::Forward) => {
                    self.widget_button(
                        window_id,
                        input::MouseButton::Forward,
                        state == ElementState::Pressed,
                    );
                }
                _ => {}
            },
            WindowEvent::MouseWheel { delta, source, .. } => {
                self.wheel(window_id, delta, input::ScrollSource::from_winit(source));
            }
            WindowEvent::PinchGesture { delta, phase, .. } => {
                self.zoom(window_id, delta, input::GesturePhase::from_winit(phase));
            }
            WindowEvent::RedrawRequested => self.paint(window_id),
            _ => {}
        }
    }

    /// The right button: it picks menu items and closes popups as the left one does, and
    /// otherwise asks for a context menu when released over a client area (Win32 sends
    /// `WM_CONTEXTMENU` on `WM_RBUTTONUP`).
    fn right_button(&mut self, window_id: WindowId, pressed: bool) {
        if self.ui.menu.is_some() || self.ui.has_non_tooltip_popup() {
            let kind = if pressed {
                PointerKind::Down
            } else {
                PointerKind::Up
            };
            self.popup_pointer(window_id, kind);
            return;
        }
        if pressed && let Some(host) = self.hosts.get_mut(&window_id) {
            host.right_press_origin = host.pointer;
            host.right_dragged = false;
        }
        self.widget_button(window_id, input::MouseButton::Right, pressed);
        if pressed {
            return;
        }
        let Some(host) = self.hosts.get_mut(&window_id) else {
            return;
        };
        let dragged = std::mem::take(&mut host.right_dragged);
        host.right_press_origin = None;
        if dragged {
            return;
        }
        let Some(point) = host.pointer else { return };
        if let Some((form, layout, part)) = hit_test(&self.ui, host, point)
            && matches!(part, Part::Caption | Part::Icon)
            && self.ui.modal_for(form).is_none()
            && self.ui.forms.get(form).is_some_and(|f| f.has_system_menu())
        {
            let at = point - layout.client.origin();
            self.ui.open_system_menu(form, Some(at));
            return;
        }
        if let Some((form, layout, Part::Client)) = hit_test(&self.ui, host, point)
            && self.ui.modal_for(form).is_none()
        {
            let client = point - layout.client.origin();
            // An app-set form handler keeps precedence, as it did before built-in menus.
            if self.ui.context_menu_request(form, client) {
                return;
            }
            let widget = widget_at(&self.ui, form, layout.client, point);
            if let Some(widget) = widget
                && let Some(entry) = self.ui.widgets.get(widget)
            {
                let local = client - entry.rect.origin();
                self.sync_clipboard_state();
                self.ui.show_widget_context_menu(form, widget, local);
            }
        }
    }

    /// The right or middle button over a widget that takes every button (Canvas, Viewport):
    /// it gets the press and release, and the mouse is captured while any button is held.
    fn widget_button(&mut self, window_id: WindowId, button: input::MouseButton, pressed: bool) {
        if pressed
            && matches!(
                button,
                input::MouseButton::Back | input::MouseButton::Forward
            )
        {
            let message = self.hosts.get(&window_id).and_then(|host| {
                let point = host.pointer?;
                let (form, _layout, part) = hit_test(&self.ui, host, point)?;
                if part != Part::Client {
                    return None;
                }
                let handler = self.ui.forms.get(form)?.on_nav_button.as_ref()?;
                Some(handler(button == input::MouseButton::Forward))
            });
            if let Some(message) = message {
                self.ui.queue.push_back(message);
                return;
            }
        }
        let Some(host) = self.hosts.get_mut(&window_id) else {
            return;
        };
        // On a release the press point may be gone because the pointer left the window
        // while the button was held; the captured widget still gets the release.
        let point = host.pointer;
        let modifiers = host.modifiers;
        let kind = if pressed {
            PointerKind::Down
        } else {
            PointerKind::Up
        };
        let target = match host.capture {
            Some(captured) => Some(captured),
            None if pressed => {
                let Some(point) = point else { return };
                match hit_test(&self.ui, host, point) {
                    Some((form, layout, Part::Client)) if self.ui.modal_for(form).is_none() => {
                        widget_at(&self.ui, form, layout.client, point).map(|widget| (form, widget))
                    }
                    _ => None,
                }
            }
            None => None,
        };
        let Some((form, widget)) = target else {
            if !pressed {
                host.held.set(button, false);
            }
            return;
        };
        if !self
            .ui
            .widgets
            .get(widget)
            .is_some_and(|entry| entry.widget.wants_all_buttons())
        {
            if !pressed {
                host.held.set(button, false);
            }
            return;
        }
        host.held.set(button, pressed);
        if pressed && host.capture.is_none() {
            host.capture = Some((form, widget));
            if self.ui.can_focus(widget) {
                self.ui
                    .set_focus(form, Some(widget), crate::app::FocusReason::Mouse);
            }
        }
        let ends = !pressed && host.held.is_empty();
        if ends {
            host.capture = None;
        }
        let client = form_client(&self.ui, host, form);
        send_pointer_button(
            &mut self.ui,
            client,
            widget,
            kind,
            point,
            1,
            modifiers,
            button,
        );
    }

    /// The mouse wheel: the widget under the pointer scrolls, or the nearest parent that
    /// can. While a dropdown is open, it scrolls instead; menus ignore the wheel.
    fn wheel(
        &mut self,
        window_id: WindowId,
        delta: winit::event::MouseScrollDelta,
        source: input::ScrollSource,
    ) {
        self.ui.dismiss_tooltip();
        let lines_per_notch = f64::from(self.ui.wheel_lines());
        let Some(host) = self.hosts.get(&window_id) else {
            return;
        };
        let scale = host.window.scale_factor().max(f64::EPSILON);
        let logical_scale = f64::from(host.scale).max(f64::EPSILON);
        // winit's deltas are positive where the content moves right and down; Windows'
        // wheels are positive up (away from the user) and right.
        let (x, y, pixels) = match delta {
            winit::event::MouseScrollDelta::LineDelta(x, y) => {
                // Desktop LineDelta is in notches (X11 buttons/XInput2, Wayland
                // axis_value120, macOS non-precise wheels); the browser's DOM_DELTA_LINE
                // is already in lines.
                let scale = if cfg!(target_arch = "wasm32") {
                    1.0
                } else {
                    lines_per_notch
                };
                (-f64::from(x) * scale, f64::from(y) * scale, None)
            }
            // Pixel deltas (Wayland/macOS touchpads, browser DOM_DELTA_PIXEL) are in
            // physical pixels. On Linux, Wayland/X11's fallback wheel-click value is 15
            // logical pixels (libinput's 15-degree click), so one notch-equivalent 15 px
            // must scroll `wheel_lines` lines just like a LineDelta notch; an old fixed
            // 13 px line made it about one line (~1 row) per click. Other platforms keep
            // a 13 logical px text line.
            //
            // The smooth delta is converted into bevel's logical pixels for Canvas and
            // Viewport, which take the fractional amount directly (WheelPixels) instead of
            // accumulating lines. Widgets that only have wheel lines keep the line path.
            winit::event::MouseScrollDelta::PixelDelta(p) => {
                let logical = (-p.x / logical_scale, p.y / logical_scale);
                #[cfg(target_os = "linux")]
                let line = (scale * (crate::scroll::WHEEL_NOTCH_PIXELS / lines_per_notch.max(1.0)))
                    .max(f64::EPSILON);
                #[cfg(not(target_os = "linux"))]
                let line = (scale * 13.0).max(f64::EPSILON);
                (-p.x / line, p.y / line, Some(logical))
            }
            _ => return,
        };
        if let Some((dx, dy)) = pixels
            && self.deliver_pixel_scroll(window_id, dx, dy, source)
        {
            return;
        }
        let Some(host) = self.hosts.get_mut(&window_id) else {
            return;
        };
        // Fractional high-resolution deltas accumulate across events; each event carries
        // only the whole lines accumulated so far, so a slow touchpad gesture or a smooth
        // X11/Wayland wheel ends up scrolling the same amount as one detent. The tiny
        // tolerance keeps sums like ten 0.1-notch events (rounded through f32) from
        // landing a hair under an integer and losing a line.
        const WHEEL_EPSILON: f64 = 1.0e-6;
        let whole = |rest: &mut f64, lines: f64| {
            *rest += lines;
            let adjusted = if *rest >= 0.0 {
                *rest + WHEEL_EPSILON
            } else {
                *rest - WHEEL_EPSILON
            };
            let whole = adjusted.trunc();
            *rest -= whole;
            if rest.abs() < WHEEL_EPSILON {
                *rest = 0.0;
            }
            whole as i32
        };
        let horizontal = whole(&mut host.wheel_rest.0, x);
        let vertical = whole(&mut host.wheel_rest.1, y);
        let modifiers = host.modifiers;
        for (lines, horizontal) in [(vertical, false), (horizontal, true)] {
            if lines != 0 {
                let event = crate::widget::WheelEvent {
                    lines,
                    horizontal,
                    modifiers,
                };
                self.deliver_wheel(window_id, event);
            }
        }
    }

    /// Offers a smooth touchpad scroll delta (logical pixels, positive right and away from
    /// the user) to the widget under the pointer and its parents. Returns whether a Canvas
    /// or Viewport took it as a [`MouseKind::WheelPixels`](crate::MouseKind) event.
    fn deliver_pixel_scroll(
        &mut self,
        window_id: WindowId,
        dx: f64,
        dy: f64,
        source: input::ScrollSource,
    ) -> bool {
        self.ui.dismiss_tooltip();
        let Some(host) = self.hosts.get(&window_id) else {
            return false;
        };
        if self.ui.menu.is_some() {
            return false;
        }
        let dropdown = self.ui.popups.iter().rev().find_map(|p| match p.owner {
            crate::popup::PopupOwner::Widget(widget) => Some(widget),
            crate::popup::PopupOwner::Hint(_)
            | crate::popup::PopupOwner::Menu(_)
            | crate::popup::PopupOwner::Tooltip => None,
        });
        if dropdown.is_some() {
            return false;
        }
        let Some(point) = host.pointer else {
            return false;
        };
        let Some((form, layout, Part::Client)) = hit_test(&self.ui, host, point) else {
            return false;
        };
        if self.ui.modal_for(form).is_some() {
            return false;
        }
        let modifiers = host.modifiers;
        let mut target = widget_at(&self.ui, form, layout.client, point);
        while let Some(id) = target {
            if self
                .ui
                .with_widget(id, |w, cx| w.pixel_scroll(dx, dy, source, modifiers, cx))
                == Some(true)
            {
                return true;
            }
            target = self.ui.widgets.get(id).and_then(|e| e.parent);
        }
        false
    }

    /// Offers a pinch gesture's zoom delta to the widget under the pointer and its parents.
    fn deliver_zoom(&mut self, window_id: WindowId, delta: f64, phase: input::GesturePhase) {
        self.ui.dismiss_tooltip();
        let Some(host) = self.hosts.get(&window_id) else {
            return;
        };
        if self.ui.menu.is_some() {
            return;
        }
        let dropdown = self.ui.popups.iter().rev().find_map(|p| match p.owner {
            crate::popup::PopupOwner::Widget(widget) => Some(widget),
            crate::popup::PopupOwner::Hint(_)
            | crate::popup::PopupOwner::Menu(_)
            | crate::popup::PopupOwner::Tooltip => None,
        });
        if dropdown.is_some() {
            return;
        }
        let Some(point) = host.pointer else { return };
        let Some((form, layout, Part::Client)) = hit_test(&self.ui, host, point) else {
            return;
        };
        if self.ui.modal_for(form).is_some() {
            return;
        }
        let modifiers = host.modifiers;
        let mut target = widget_at(&self.ui, form, layout.client, point);
        while let Some(id) = target {
            if self
                .ui
                .with_widget(id, |w, cx| w.zoom(delta, phase, modifiers, cx))
                == Some(true)
            {
                return;
            }
            target = self.ui.widgets.get(id).and_then(|e| e.parent);
        }
    }

    /// Delivers a pinch gesture to the widget under the pointer.
    fn zoom(&mut self, window_id: WindowId, delta: f64, phase: input::GesturePhase) {
        self.deliver_zoom(window_id, delta, phase);
    }

    /// Gives a wheel turn to the open drop-down, or to the widget under the pointer and then
    /// its parents until one scrolls.
    fn deliver_wheel(&mut self, window_id: WindowId, event: crate::widget::WheelEvent) {
        let Some(host) = self.hosts.get(&window_id) else {
            return;
        };
        if self.ui.menu.is_some() {
            return;
        }
        let dropdown = self.ui.popups.iter().rev().find_map(|p| match p.owner {
            crate::popup::PopupOwner::Widget(widget) => Some(widget),
            crate::popup::PopupOwner::Hint(_)
            | crate::popup::PopupOwner::Menu(_)
            | crate::popup::PopupOwner::Tooltip => None,
        });
        if let Some(widget) = dropdown {
            self.ui.with_widget(widget, |w, cx| w.wheel(event, cx));
            return;
        }
        let Some(point) = host.pointer else { return };
        let Some((form, layout, Part::Client)) = hit_test(&self.ui, host, point) else {
            return;
        };
        if self.ui.modal_for(form).is_some() {
            return;
        }
        let mut target = widget_at(&self.ui, form, layout.client, point);
        while let Some(id) = target {
            if self.ui.with_widget(id, |w, cx| w.wheel(event, cx)) == Some(true) {
                break;
            }
            target = self.ui.widgets.get(id).and_then(|e| e.parent);
        }
    }

    /// Delivers a key to the window's active form.
    fn key_input(&mut self, window_id: WindowId, event: &KeyEvent) {
        if event.pressed
            && (event.key == crate::input::Key::ContextMenu
                || (event.key == crate::input::Key::F(10) && event.modifiers.shift))
        {
            self.sync_clipboard_state();
        }
        self.ui.dismiss_tooltip();
        if event.pressed
            && matches!(
                event.key,
                crate::input::Key::CapsLock
                    | crate::input::Key::NumLock
                    | crate::input::Key::ScrollLock
            )
        {
            self.ui.note_lock_key(event.key);
        }
        let Some(host) = self.hosts.get(&window_id) else {
            return;
        };
        if let Some(form) = host.active_form(&self.ui) {
            self.ui.key_event(form, event);
        }
        if matches!(
            event.key,
            crate::input::Key::Control
                | crate::input::Key::Shift
                | crate::input::Key::Alt
                | crate::input::Key::Super
        ) {
            self.ui.pointer_modifiers_changed(event.modifiers);
            if let Some(host) = self.hosts.get_mut(&window_id)
                && let Some(point) = host.pointer
            {
                let cursor = host_cursor(&self.ui, host, point);
                host.set_cursor(cursor);
                host.window.request_redraw();
            }
        }
    }

    /// Reads the clipboard now so a context menu's Paste item can be enabled from it. The
    /// web's clipboard is asynchronous, so the item stays enabled there and a paste with
    /// nothing in the clipboard does nothing.
    fn sync_clipboard_state(&mut self) {
        #[cfg(target_arch = "wasm32")]
        {
            self.ui.clipboard_has_text = true;
        }
        #[cfg(not(target_arch = "wasm32"))]
        {
            let text = self.clipboard.borrow_mut().get().unwrap_or_default();
            self.ui.clipboard_has_text = !text.is_empty();
            self.ui.clipboard_text = text;
        }
    }

    /// Delivers IME composition and committed text to the focused widget.
    fn ime_input(&mut self, window_id: WindowId, ime: Ime) {
        let Some(host) = self.hosts.get(&window_id) else {
            return;
        };
        let Some(form) = host.active_form(&self.ui) else {
            return;
        };
        let Some(focus) = self.ui.forms[form]
            .focus
            .filter(|id| self.ui.can_focus(*id))
        else {
            return;
        };
        match ime {
            Ime::Preedit(text, _) => {
                self.ui
                    .with_widget(focus, |widget, cx| widget.preedit(&text, cx));
            }
            Ime::Commit(text) => {
                self.ui.with_widget(focus, |widget, cx| {
                    widget.preedit("", cx);
                    widget.text(&text, cx);
                });
            }
            Ime::Disabled => {
                self.ui
                    .with_widget(focus, |widget, cx| widget.preedit("", cx));
            }
            Ime::Enabled | Ime::DeleteSurrounding { .. } => {}
        }
    }

    /// Recomputes every window's pointer shape from the widget under it: apps change a
    /// Canvas or Viewport's cursor in `update` while the pointer stays still.
    fn refresh_cursors(&mut self) {
        let windows: Vec<WindowId> = self.hosts.keys().copied().collect();
        for window_id in windows {
            let Some(point) = self.hosts.get(&window_id).and_then(|host| host.pointer) else {
                continue;
            };
            let cursor = match self.hosts.get(&window_id) {
                Some(host) => host_cursor(&self.ui, host, point),
                None => continue,
            };
            if let Some(host) = self.hosts.get_mut(&window_id) {
                host.set_cursor(cursor);
            }
        }
    }

    /// Records where the pointer is for widgets that track hover beyond their own events
    /// (auto-hide dock flyouts): over a popup, or at a point in a form's client area.
    fn record_pointer(&mut self, window_id: WindowId, point: Point) {
        self.pointer_host = Some(window_id);
        if let Some((popup, _)) = self.popup_at(window_id, point) {
            self.ui.pointer_target = crate::app::PointerTarget::Popup(popup);
            return;
        }
        let target =
            self.hosts
                .get(&window_id)
                .and_then(|host| match hit_test(&self.ui, host, point) {
                    Some((form, layout, Part::Client)) => Some(crate::app::PointerTarget::Form {
                        form,
                        point: point - layout.client.origin(),
                    }),
                    _ => None,
                });
        self.ui.pointer_target = target.unwrap_or(crate::app::PointerTarget::None);
    }

    /// Handles the pointer moving to `point` in `window_id`. `moved` is false for an enter
    /// (the pointer ended up over the window without necessarily moving).
    fn pointer_moved(&mut self, window_id: WindowId, point: Point, moved: bool) {
        if let Some(host) = self.hosts.get_mut(&window_id) {
            host.pointer = Some(point);
        }
        self.record_pointer(window_id, point);
        self.pointer_moved_at(window_id, point, moved);
        self.ui.sync_dock_flyouts(false);
    }

    /// [`pointer_moved`](Self::pointer_moved) after the pointer target was recorded.
    fn pointer_moved_at(&mut self, window_id: WindowId, point: Point, moved: bool) {
        let Some(host) = self.hosts.get_mut(&window_id) else {
            return;
        };
        host.pointer = Some(point);
        if let Some(origin) = host.right_press_origin
            && ((point.x - origin.x).abs() > RIGHT_DRAG_THRESHOLD
                || (point.y - origin.y).abs() > RIGHT_DRAG_THRESHOLD)
        {
            host.right_dragged = true;
        }
        self.ui.hovered_widget = None;
        if host.drag.is_none() {
            // An enter that finds the pointer over a popup is not a move: X11 sends one when
            // a popup window appears under the still pointer, while Win32 sends no
            // WM_MOUSEMOVE then. Acting on it re-highlights the row or item under the
            // pointer, undoing a keyboard pick made after the list opened but before the
            // enter arrived. The position recorded above is all the popup takes from it, so
            // a click that follows without motion still lands on the right row.
            if !moved && self.popup_at(window_id, point).is_some() {
                return;
            }
            if self.popup_pointer(window_id, PointerKind::Move) {
                return;
            }
        }
        let Some(host) = self.hosts.get_mut(&window_id) else {
            return;
        };
        let sizes = FrameSizes::resolve(&self.ui.scheme, self.ui.theme.as_ref());
        match &host.drag {
            Some(Drag::Move {
                form,
                grab,
                managed,
            }) => {
                let managed = *managed;
                let form = *form;
                let grab = *grab;
                let native = matches!(host.kind, HostKind::Native(_));
                let layout = self.ui.forms.get(form).map(|f| {
                    f.frame_layout(
                        Rect::from_origin_size(f.bounds.origin(), f.bounds.size()),
                        f.state,
                        &self.ui.scheme,
                        self.ui.theme.as_ref(),
                        self.ui.ui_font(),
                        self.ui.menu_text_style(),
                    )
                });
                let inset = layout
                    .map(|layout| layout.client.origin() - layout.outer.origin())
                    .unwrap_or_default();
                let outer = if native {
                    match &host.kind {
                        HostKind::Native(id) => {
                            self.ui.form_origins.get(id).copied().unwrap_or_default()
                        }
                        _ => Point::default(),
                    }
                } else {
                    self.ui.forms[form].bounds.origin()
                };
                let origin = if native {
                    outer + inset + point - grab
                } else {
                    point - grab
                };
                if let Some(form_entry) = self.ui.forms.get_mut(form) {
                    form_entry.bounds = Rect::from_origin_size(origin, form_entry.bounds.size());
                }
                if native {
                    if let Some(window) = host.window.winit() {
                        let scale = host.scale;
                        window.set_outer_position(
                            PhysicalPosition::new(origin.x * scale, origin.y * scale).into(),
                        );
                    }
                    self.ui.set_form_origin(form, origin);
                }
                if managed {
                    let cursor = origin + grab;
                    if let Some(panel) = self.ui.forms.get(form).and_then(|f| f.dock_panel) {
                        log::debug!("floating dock drag move cursor {cursor:?}");
                        self.ui.floating_dock_drag(
                            panel,
                            crate::widgets::dock::DockPointerKind::Move,
                            cursor,
                        );
                        self.ui.sync_floating_rect(panel);
                    }
                }
                if !native {
                    let size = host.logical_size();
                    if let Some(form) = self.ui.forms.get_mut(form) {
                        // Keep part of the caption reachable.
                        let mut origin = form.bounds.origin();
                        origin.x = origin.x.clamp(40 - form.bounds.width, size.width - 40);
                        origin.y = origin
                            .y
                            .clamp(0, (size.height - sizes.caption_height()).max(0));
                        form.bounds = Rect::from_origin_size(origin, form.bounds.size());
                    }
                }
                host.window.request_redraw();
                return;
            }
            Some(Drag::Resize {
                form,
                edge,
                start,
                bounds,
            }) => {
                if let Some(form) = self.ui.forms.get_mut(*form) {
                    form.bounds =
                        frame::resize_rect(*bounds, *edge, point - *start, sizes.min_window_size());
                    host.window.request_redraw();
                }
                return;
            }
            None => {}
        }

        // A form blocked by a modal one shows no hover effects.
        let hit =
            hit_test(&self.ui, host, point).filter(|(form, ..)| self.ui.modal_for(*form).is_none());
        let hot_caption = match hit {
            Some((form, _, Part::Button(button))) => Some((form, button)),
            _ => None,
        };
        if hot_caption != host.hot_caption {
            host.hot_caption = hot_caption;
            // Only an enter/leave changes the picture, not every move over the caption.
            host.window.request_redraw();
        }
        let modifiers = host.modifiers;
        if let Some((form, widget)) = host.capture {
            let client = form_client(&self.ui, host, form);
            let press = host.press_origin.unwrap_or(point);
            let drag_target = match hit {
                Some((f, layout, Part::Client)) => widget_at(&self.ui, f, layout.client, point)
                    .and_then(|target| {
                        let client = form_client(&self.ui, host, f);
                        let entry = self.ui.widgets.get(target)?;
                        Some((target, point - client.origin() - entry.rect.origin()))
                    }),
                _ => None,
            };
            if self.ui.drag_move(
                form,
                widget,
                press - client.origin(),
                point - client.origin(),
                modifiers,
                drag_target,
            ) {
                host.window.request_redraw();
                return;
            }
            send_pointer(
                &mut self.ui,
                client,
                widget,
                PointerKind::Move,
                Some(point),
                1,
                modifiers,
            );
        } else {
            let target = match hit {
                Some((form, layout, Part::Client)) => {
                    widget_at(&self.ui, form, layout.client, point).map(|widget| (form, widget))
                }
                _ => None,
            };
            self.ui.hovered_widget = target.map(|(_, widget)| widget);
            if target != host.hover {
                if let Some((form, widget)) = host.hover {
                    let client = form_client(&self.ui, host, form);
                    let kind = PointerKind::Leave;
                    send_pointer(
                        &mut self.ui,
                        client,
                        widget,
                        kind,
                        Some(point),
                        1,
                        modifiers,
                    );
                }
                if let Some((form, widget)) = target {
                    let client = form_client(&self.ui, host, form);
                    let kind = PointerKind::Enter;
                    send_pointer(
                        &mut self.ui,
                        client,
                        widget,
                        kind,
                        Some(point),
                        1,
                        modifiers,
                    );
                }
                host.hover = target;
            }
            if let Some((form, widget)) = target {
                let client = form_client(&self.ui, host, form);
                send_pointer(
                    &mut self.ui,
                    client,
                    widget,
                    PointerKind::Move,
                    Some(point),
                    1,
                    modifiers,
                );
            }
            match target {
                Some((form, widget)) => {
                    let client = form_client(&self.ui, host, form);
                    let now = self.ui.now();
                    self.ui
                        .pointer_hover(form, widget, point - client.origin(), now);
                }
                None => self.ui.pointer_leave(),
            }
        }
        // Over a widget (or while one holds the pointer), the widget picks the shape.
        let cursor = match self.hosts.get(&window_id) {
            Some(host) => host_cursor(&self.ui, host, point),
            None => Cursor::Arrow,
        };
        let host = self.hosts.get_mut(&window_id).expect("host exists");
        host.set_cursor(cursor);
        if host.pressed.is_some() {
            host.window.request_redraw();
        }
    }

    /// The pointer left `window_id`'s window: release hover, send a Leave to the hovered
    /// widget and let dock flyouts start their hide delay.
    fn pointer_left(&mut self, window_id: WindowId) {
        self.ui.pointer_leave();
        self.ui.hovered_widget = None;
        let left_active = self.pointer_host == Some(window_id);
        if left_active {
            self.ui.pointer_target = crate::app::PointerTarget::None;
            self.pointer_host = None;
        }
        let Some(host) = self.hosts.get_mut(&window_id) else {
            if left_active {
                self.ui.sync_dock_flyouts(false);
            }
            return;
        };
        host.pointer = None;
        host.set_cursor(Cursor::Arrow);
        if host.hot_caption.take().is_some() {
            host.window.request_redraw();
        }
        if host.capture.is_none()
            && let Some(hover) = host.hover.take()
        {
            let client = form_client(&self.ui, host, hover.0);
            send_pointer(
                &mut self.ui,
                client,
                hover.1,
                PointerKind::Leave,
                None,
                1,
                Modifiers::NONE,
            );
        }
        if host.pressed.is_some() {
            host.window.request_redraw();
        }
        if left_active {
            self.ui.sync_dock_flyouts(false);
        }
    }

    fn pointer_pressed(&mut self, window_id: WindowId) {
        // macOS asks for a context menu on Control+left-click just as on a right click.
        let control_click = self.hosts.get(&window_id).is_some_and(|host| {
            host.control_click_context_menu && host.modifiers.ctrl && !host.modifiers.logo
        });
        if control_click {
            if let Some(host) = self.hosts.get_mut(&window_id) {
                host.control_click = true;
            }
            self.right_button(window_id, true);
            return;
        }
        if let Some(point) = self.hosts.get(&window_id).and_then(|host| host.pointer) {
            self.record_pointer(window_id, point);
        }
        self.pointer_pressed_at(window_id);
        // A click may have closed a popup, changed focus or opened a flyout: re-record the
        // pointer and let auto-hide flyouts react (a click outside dismisses them at once).
        if let Some(point) = self.hosts.get(&window_id).and_then(|host| host.pointer) {
            self.record_pointer(window_id, point);
        }
        self.ui.sync_dock_flyouts(true);
    }

    fn pointer_pressed_at(&mut self, window_id: WindowId) {
        self.ui.dismiss_tooltip();
        // A double click on the system-menu icon closes the window even when the first
        // click already opened its menu (Win32 sends WM_NCLBUTTONDBLCLK on HTSYSMENU).
        let icon_double = {
            let host = self.hosts.get(&window_id);
            let point = host.and_then(|host| host.pointer);
            match (host, point) {
                (Some(host), Some(point)) => {
                    let now = self.ui.now();
                    let forced_double = host.forced_click_count.is_some_and(|clicks| clicks >= 2);
                    let double = forced_double
                        || host.last_click.is_some_and(|(time, at, clicks)| {
                            now.duration_since(time) <= DOUBLE_CLICK_TIME
                                && (point.x - at.x).abs() <= DOUBLE_CLICK_DISTANCE
                                && (point.y - at.y).abs() <= DOUBLE_CLICK_DISTANCE
                                && clicks % 3 != 0
                        });
                    double
                        .then(|| hit_test(&self.ui, host, point))
                        .flatten()
                        .and_then(|(form, _, part)| (part == Part::Icon).then_some(form))
                }
                _ => None,
            }
        };
        if let Some(form) = icon_double {
            if let Some(host) = self.hosts.get_mut(&window_id) {
                host.icon_double = true;
            }
            self.ui.close_all_popups();
            self.ui.request_close(form);
            return;
        }
        if self.popup_pointer(window_id, PointerKind::Down) {
            return;
        }
        let Some(host) = self.hosts.get_mut(&window_id) else {
            return;
        };
        host.held.left = true;
        host.press_origin = None;
        let Some(point) = host.pointer else { return };
        let now = self.ui.now();
        let clicks = host.count_click(point, now);
        let Some((id, layout, part)) = hit_test(&self.ui, host, point) else {
            return;
        };
        // Clicks wait while a system picker belonging to this form is open.
        #[cfg(all(feature = "native-dialogs", not(target_arch = "wasm32")))]
        if self.ui.native_picker_blocks(id) {
            return;
        }
        // A click on a form blocked by a modal one brings the modal form forward instead.
        if self.ui.modal_for(id).is_some() {
            self.activate_form(id);
            return;
        }
        // Using the mouse hides the focus cues until the keyboard is used again
        // (`WM_UPDATEUISTATE`, `UISF_HIDEFOCUS`/`UISF_HIDEACCEL`).
        self.ui.hide_focus_cues(id);
        let native = matches!(host.kind, HostKind::Native(_));
        let dock_children: Vec<FormId> = self
            .ui
            .forms
            .iter()
            .filter(|(_, f)| f.dock_owner == Some(id) && !f.closed)
            .map(|(child, _)| child)
            .collect();
        if let HostKind::Desktop { z_order } = &mut host.kind {
            // Clicking a virtual window brings it to the front.
            z_order.retain(|form| *form != id);
            z_order.push(id);
            // A floating dock window stays above its owner.
            for child in dock_children {
                z_order.retain(|form| *form != child);
                z_order.push(child);
            }
            host.window.request_redraw();
        }
        let Some(form) = self.ui.forms.get(id) else {
            return;
        };
        let dock_panel = form.dock_panel;
        let client_offset = layout.client.origin() - layout.outer.origin();
        match part {
            Part::Caption if dock_panel.is_some() => {
                let Some(panel) = dock_panel else { return };
                if clicks >= 2 {
                    self.ui.user_redock(panel);
                    return;
                }
                let screen = if native {
                    (match &host.kind {
                        HostKind::Native(form) => {
                            self.ui.form_origins.get(form).copied().unwrap_or_default()
                        }
                        _ => Point::default(),
                    }) + client_offset
                        + point
                } else {
                    point
                };
                let grab = if native {
                    client_offset + point
                } else {
                    point - layout.outer.origin()
                };
                self.ui.floating_dock_drag(
                    panel,
                    crate::widgets::dock::DockPointerKind::Down,
                    screen,
                );
                log::debug!("floating dock drag down at {screen:?}");
                host.drag = Some(Drag::Move {
                    form: id,
                    grab,
                    managed: true,
                });
            }
            Part::Caption
                if native
                    && form.border == crate::frame::BorderStyle::ResizableDialog
                    && clicks >= 2 =>
            {
                // A resizable dialog's caption drags but never maximizes.
            }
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
                    managed: false,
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
                // Another button already holds the mouse for a widget: it gets this one too.
                if let Some((form, widget)) = host.capture {
                    let client = form_client(&self.ui, host, form);
                    let modifiers = host.modifiers;
                    send_pointer(
                        &mut self.ui,
                        client,
                        widget,
                        PointerKind::Down,
                        Some(point),
                        clicks,
                        modifiers,
                    );
                    return;
                }
                let Some(widget) = widget_at(&self.ui, id, layout.client, point) else {
                    return;
                };
                host.capture = Some((id, widget));
                host.press_origin = Some(point);
                let modifiers = host.modifiers;
                // An MDI child activates when its content is pressed.
                self.ui.descendant_pointer_down(widget);
                self.ui.note_drag_press(widget);
                // Clicking a widget that takes the focus gives it the focus first.
                if self.ui.can_focus(widget) {
                    self.ui
                        .set_focus(id, Some(widget), crate::app::FocusReason::Mouse);
                }
                send_pointer(
                    &mut self.ui,
                    layout.client,
                    widget,
                    PointerKind::Down,
                    Some(point),
                    clicks,
                    modifiers,
                );
            }
            // Menu bar clicks went to `popup_pointer` already.
            // The system menu opens on the release, as Win32's does; a double click (handled
            // above) closes the window instead.
            Part::Icon => {}
            Part::Caption | Part::Menu => {}
        }
    }

    fn pointer_released(&mut self, window_id: WindowId) {
        if self
            .hosts
            .get(&window_id)
            .is_some_and(|host| host.control_click)
        {
            if let Some(host) = self.hosts.get_mut(&window_id) {
                host.control_click = false;
            }
            self.right_button(window_id, false);
            return;
        }
        let dragging = self
            .hosts
            .get(&window_id)
            .is_some_and(|host| host.drag.is_some());
        if !dragging && self.popup_pointer(window_id, PointerKind::Up) {
            return;
        }
        // Finish a managed drag of a floating dock window before the drag state goes.
        let managed = self.hosts.get(&window_id).and_then(|host| match host.drag {
            Some(Drag::Move {
                form,
                grab,
                managed: true,
            }) => Some((form, grab)),
            _ => None,
        });
        if let Some((form, grab)) = managed {
            let origin = self
                .ui
                .forms
                .get(form)
                .map(|form| form.bounds.origin())
                .unwrap_or_default();
            if let Some(panel) = self.ui.forms.get(form).and_then(|f| f.dock_panel) {
                log::debug!("floating dock drag up at {origin:?}+{grab:?}");
                self.ui.floating_dock_drag(
                    panel,
                    crate::widgets::dock::DockPointerKind::Up,
                    origin + grab,
                );
                self.ui.sync_floating_rect(panel);
            }
        }
        let Some(host) = self.hosts.get_mut(&window_id) else {
            return;
        };
        self.ui.drag_press = None;
        host.drag = None;
        if self.ui.drag_active() {
            let point = host.pointer.unwrap_or_default();
            let target = match hit_test(&self.ui, host, point) {
                Some((form, layout, Part::Client)) => {
                    widget_at(&self.ui, form, layout.client, point).and_then(|widget| {
                        let client = form_client(&self.ui, host, form);
                        let entry = self.ui.widgets.get(widget)?;
                        Some((widget, point - client.origin() - entry.rect.origin()))
                    })
                }
                _ => None,
            };
            self.ui.drag_drop(target);
            host.capture = None;
            host.press_origin = None;
            host.held.left = false;
            host.set_cursor(Cursor::Arrow);
            host.window.request_redraw();
            return;
        }
        host.held.left = false;
        let icon_form = {
            let double = host.icon_double;
            host.icon_double = false;
            if double {
                None
            } else {
                host.pointer
                    .and_then(|point| hit_test(&self.ui, host, point))
                    .and_then(|(form, _, part)| (part == Part::Icon).then_some(form))
            }
        };
        if let Some(form) = icon_form {
            self.ui.open_system_menu_at_icon(form);
        }
        // The capture ends when the last button is up.
        let capture = if host.held.is_empty() {
            host.capture.take()
        } else {
            host.capture
        };
        if let Some((form, widget)) = capture {
            let client = form_client(&self.ui, host, form);
            let modifiers = host.modifiers;
            let point = host.pointer;
            send_pointer(
                &mut self.ui,
                client,
                widget,
                PointerKind::Up,
                point,
                1,
                modifiers,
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

    /// Carries out the system-menu commands chosen since the last event.
    fn apply_window_commands(&mut self) {
        for (form, item) in self.ui.take_window_commands() {
            let window = self
                .hosts
                .iter()
                .find_map(|(window_id, host)| match &host.kind {
                    HostKind::Native(id) if *id == form => Some(*window_id),
                    HostKind::Desktop { z_order } if z_order.contains(&form) => Some(*window_id),
                    _ => None,
                });
            match item {
                crate::frame::SystemMenuItem::Close => self.ui.request_close(form),
                crate::frame::SystemMenuItem::Restore => {
                    if let Some(window) = window {
                        self.caption_button(window, form, CaptionButton::Restore);
                    }
                }
                crate::frame::SystemMenuItem::Minimize => {
                    if let Some(window) = window {
                        self.caption_button(window, form, CaptionButton::Minimize);
                    }
                }
                crate::frame::SystemMenuItem::Maximize => {
                    if let Some(window) = window {
                        self.caption_button(window, form, CaptionButton::Maximize);
                    }
                }
                // Keyboard Move/Size are not implemented yet: the items stay enabled and
                // do nothing, as recorded in M6's notes.
                crate::frame::SystemMenuItem::Move | crate::frame::SystemMenuItem::Size => {}
            }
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
                CaptionButton::Minimize => {
                    window.set_minimized(true);
                    self.minimize_dock_children(id, true);
                }
                CaptionButton::Maximize => {
                    if crate::is_macos() {
                        let position = window.outer_position().unwrap_or_default();
                        host.maximized = Some((position, window.surface_size()));
                    }
                    window.set_maximized(true);
                }
                CaptionButton::Restore => {
                    match host.maximized.take() {
                        // winit won't restore a borderless window on macOS, because it doesn't
                        // see it as maximized (`Host::is_maximized`): put the frame back directly.
                        Some((position, size)) => {
                            let _ = window.request_surface_size(size.into());
                            window.set_outer_position(position.into());
                        }
                        None => window.set_maximized(false),
                    }
                    self.minimize_dock_children(id, false);
                }
                CaptionButton::Close | CaptionButton::Help => {}
            }
        } else if let Some(form) = self.ui.forms.get_mut(id) {
            let state = match button {
                CaptionButton::Minimize => WindowState::Minimized,
                CaptionButton::Maximize => WindowState::Maximized,
                CaptionButton::Restore | CaptionButton::Close => WindowState::Normal,
                CaptionButton::Help => form.state,
            };
            form.state = state;
            let children: Vec<FormId> = self
                .ui
                .forms
                .iter()
                .filter(|(_, f)| f.dock_owner == Some(id))
                .map(|(child, _)| child)
                .collect();
            for child in children {
                if let Some(form) = self.ui.forms.get_mut(child) {
                    form.state = state;
                }
            }
            self.ui.dirty = true;
        }
    }

    /// Minimizes (or restores) every native floating window owned by `owner`.
    fn minimize_dock_children(&mut self, owner: FormId, minimized: bool) {
        let children: Vec<FormId> = self
            .ui
            .forms
            .iter()
            .filter(|(_, form)| form.dock_owner == Some(owner))
            .map(|(id, _)| id)
            .collect();
        for child in children {
            if let Some(host) = self
                .hosts
                .values()
                .find(|host| matches!(host.kind, HostKind::Native(id) if id == child))
                && let Some(window) = host.window.winit()
            {
                window.set_minimized(minimized);
            }
        }
    }

    /// Fills the draw list with everything in `window_id`'s host. Returns the color to clear
    /// to, or `None` if there is no such host. If the atlas filled up on the way (many
    /// glyphs and images over time), it starts over and the frame is painted again.
    fn build_frame(&mut self, window_id: WindowId) -> Option<Color> {
        self.animation_frame(window_id);
        // Layout may have sent resize messages (`on_resize`): the app handles them before
        // the frame is drawn, so what it changes shows in this frame.
        self.layout_hosts();
        if !self.ui.queue.is_empty() {
            self.update_forms();
            self.apply_changes();
        }
        let clear = self.paint_frame(window_id)?;
        let clear = if self.atlas.take_overflow() {
            log::debug!("the atlas is full: starting it over");
            self.glyphs.clear();
            self.atlas = Atlas::new();
            let clear = self.paint_frame(window_id);
            self.atlas.take_overflow();
            clear?
        } else {
            clear
        };
        self.render_viewports(window_id);
        Some(clear)
    }

    /// Before a frame of a window that is animating: sends each animating viewport's frame
    /// message, and lets the app handle them.
    fn animation_frame(&mut self, window_id: WindowId) {
        let Some(host) = self.hosts.get_mut(&window_id) else {
            return;
        };
        if !host.animating {
            host.last_frame = None;
            return;
        }
        let now = self.ui.now();
        let since = host
            .last_frame
            .map_or(std::time::Duration::ZERO, |last| now - last);
        host.last_frame = Some(now);
        let forms: Vec<FormId> = layouts(&self.ui, host).iter().map(|(id, _)| *id).collect();
        let animating: Vec<WidgetId> = self
            .ui
            .widgets
            .iter_mut()
            .filter(|(_, entry)| forms.contains(&entry.form))
            .filter_map(|(id, entry)| {
                entry
                    .widget
                    .viewport()
                    .is_some_and(|slot| slot.is_animating())
                    .then_some(id)
            })
            .collect();
        for id in animating {
            self.ui
                .with_widget(id, |widget, cx| widget.frame(since, cx));
        }
        self.update_forms();
        self.apply_changes();
    }

    /// Renders the viewports the frame just built shows, where their texture is new or
    /// they asked to render again, and frees the textures of viewports that are gone.
    fn render_viewports(&mut self, window_id: WindowId) {
        let Self {
            ui,
            gpu,
            draw,
            hosts,
            ..
        } = self;
        let Some(gpu) = gpu.as_mut() else { return };
        let _gpu = gpu.lock();
        let requests = draw.viewports();
        let mut animating = false;
        let mut encoder: Option<wgpu::CommandEncoder> = None;
        if !requests.is_empty() {
            for entry in ui.widgets.values_mut() {
                let Some(slot) = entry.widget.viewport() else {
                    continue;
                };
                let Some((_, size)) = requests.iter().find(|(id, _)| *id == slot.texture_id())
                else {
                    continue;
                };
                animating |= slot.is_animating();
                let (view, fresh) = gpu.viewport_target(slot.texture_id(), *size);
                if !fresh && !slot.is_dirty() {
                    continue;
                }
                let encoder = encoder.get_or_insert_with(|| {
                    gpu.device()
                        .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                            label: Some("bevel viewports"),
                        })
                });
                let cx = crate::widgets::ViewportCx {
                    device: gpu.device(),
                    queue: gpu.queue(),
                    format: crate::render::VIEWPORT_FORMAT,
                    size: *size,
                    scale: draw.scale() as u32,
                };
                slot.render(&cx, encoder, &view);
            }
        }
        if let Some(encoder) = encoder {
            gpu.queue().submit([encoder.finish()]);
        }
        let live: Vec<u64> = ui
            .widgets
            .values_mut()
            .filter_map(|entry| entry.widget.viewport().map(|slot| slot.texture_id()))
            .collect();
        gpu.retain_viewports(|id| live.contains(&id));
        if let Some(host) = hosts.get_mut(&window_id) {
            host.animating = animating;
        }
    }

    fn paint_frame(&mut self, window_id: WindowId) -> Option<Color> {
        self.layout_hosts();
        let Self {
            ui,
            hosts,
            draw,
            atlas,
            glyphs,
            caret_on,
            popup_windows,
            ..
        } = self;
        let host = hosts.get(&window_id)?;
        let layouts = layouts(ui, host);
        let top = layouts.last().map(|(id, _)| *id);
        let metrics = ui.metrics();
        let styles = TextStyles {
            ui: ui.ui_text_style(),
            menu: ui.menu_text_style(),
            caption: ui.text_style(TextRole::Caption),
        };
        let fonts = ui.paint_fonts();
        let ui_font = ui.ui_font();
        draw.reset(host.scale);
        draw.set_theme_size(
            ui.theme
                .as_ref()
                .and_then(Theme::atlas)
                .map_or((0, 0), |atlas| (atlas.width(), atlas.height())),
        );
        if let HostKind::Popup(id) = host.kind {
            let entry = ui.popup(id)?.clone();
            let cues = ui.cues(entry.form);
            let mut cx = PaintCx {
                text: TextPainter {
                    list: draw,
                    atlas,
                    cache: glyphs,
                    font: ui_font,
                    fonts,
                },
                scheme: &ui.scheme,
                theme: ui.theme.as_ref(),
                metrics,
                styles,
                rect: Rect::default(),
                focused: false,
                show_accel: cues.accel,
                show_focus: cues.focus,
                is_default: false,
                caret_on: *caret_on,
                size_grip: false,
                window_client: Rect::default(),
                window_resizable: false,
                command_bar_style: ui.command_bar_style,
                strings: &ui.strings,
                locale: &ui.locale,
            };
            let rect = Rect::from_origin_size(Point::default(), entry.size);
            paint_popup_content(&mut cx, ui, &entry, rect);
            return Some(ui.scheme.menu);
        }
        for (id, layout) in &layouts {
            let active = match host.kind {
                HostKind::Native(_) => host.focused,
                HostKind::Popup(_) => false,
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
            let hot = host.pointer.and_then(|point| {
                layout
                    .buttons
                    .iter()
                    .find(|(_, rect)| rect.contains(point))
                    .map(|(button, _)| *button)
            });
            let Some(form) = ui.forms.get(*id) else {
                continue;
            };
            let cues = ui.cues(*id);
            let mut cx = PaintCx {
                text: TextPainter {
                    list: draw,
                    atlas,
                    cache: glyphs,
                    font: ui_font,
                    fonts,
                },
                scheme: &ui.scheme,
                theme: ui.theme.as_ref(),
                metrics,
                styles,
                rect: layout.outer,
                focused: false,
                show_accel: cues.accel,
                show_focus: cues.focus,
                is_default: false,
                caret_on: *caret_on,
                size_grip: false,
                window_client: layout.client,
                window_resizable: layout.resizable && !layout.maximized(),
                command_bar_style: ui.command_bar_style,
                strings: &ui.strings,
                locale: &ui.locale,
            };
            frame::paint(
                &mut cx,
                layout,
                &FrameLook {
                    active,
                    pressed,
                    hot,
                    icon: form.icon.as_ref(),
                    default_icon: false,
                    scheme: &ui.scheme,
                },
                &form.caption,
            );
            if form.state == WindowState::Minimized {
                continue;
            }
            if let Some(bar) = layout.menu {
                crate::menu::paint_bar(&mut cx, ui, *id, bar);
            }
            let state = PaintState {
                active,
                focus: form.focus,
                default: ui.default_button(*id),
                grip: ui.size_grip_widget(*id, layout.client.size(), layout.resizable),
            };
            cx.list().push_clip(layout.client);
            paint_widgets(&mut cx, ui, &form.children, layout.client.origin(), &state);
            // A dragged splitter's bar: every other pixel inverted (a halftone PATINVERT).
            if let Some((form, bar)) = ui.drag_bar
                && form == *id
            {
                let color = ui.scheme.button_face.inverted();
                crate::scroll::checker(&mut cx, bar.translate(layout.client.origin()), color);
            }
            cx.list().pop_clip();
        }
        let hosted = popups::hosted_popups(ui, host, popup_windows);
        if !hosted.is_empty() {
            let mut cx = PaintCx {
                text: TextPainter {
                    list: draw,
                    atlas,
                    cache: glyphs,
                    font: ui_font,
                    fonts,
                },
                scheme: &ui.scheme,
                theme: ui.theme.as_ref(),
                metrics,
                styles,
                rect: Rect::default(),
                focused: false,
                show_accel: false,
                show_focus: false,
                is_default: false,
                caret_on: *caret_on,
                size_grip: false,
                window_client: Rect::default(),
                window_resizable: false,
                command_bar_style: ui.command_bar_style,
                strings: &ui.strings,
                locale: &ui.locale,
            };
            for (entry, rect) in &hosted {
                let cues = ui.cues(entry.form);
                cx.show_accel = cues.accel;
                cx.show_focus = cues.focus;
                paint_popup_content(&mut cx, ui, entry, *rect);
            }
        }
        Some(match host.kind {
            // A native framed window asks its compositor for an alpha-capable surface; the
            // pixels outside XP/Vista's rounded frame stay transparent so the desktop or the
            // window behind shows through. Platforms that only offer an opaque surface (or a
            // compositor without alpha support) fall back to the border colour, which keeps
            // the corners as square as they were before transparency. Virtual windows already
            // show the desktop through the atlas alpha.
            HostKind::Native(_) => {
                if host
                    .surface
                    .as_ref()
                    .is_some_and(RenderSurface::transparent)
                {
                    Color::new(0, 0, 0, 0)
                } else if host.focused {
                    ui.scheme.active_border
                } else {
                    ui.scheme.inactive_border
                }
            }
            HostKind::Desktop { .. } => ui.scheme.desktop,
            HostKind::Popup(_) => ui.scheme.menu,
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
        // Catch up on a size that changed before the GPU was ready. On desktop the window's
        // size is cheap to ask for; in the browser it means a synchronous CSS layout read, so
        // there we only do it until the surface is configured (the ResizeObserver and
        // `ScaleFactorChanged` keep the cache current afterwards).
        #[cfg(not(target_arch = "wasm32"))]
        {
            let size = host.window.surface_size();
            host.surface_size = size;
            if let Some(surface) = host.surface.as_mut() {
                gpu.resize(surface, size.width, size.height);
            }
        }
        #[cfg(target_arch = "wasm32")]
        if !host
            .surface
            .as_ref()
            .is_some_and(RenderSurface::is_configured)
        {
            let size = host.window.surface_size();
            host.surface_size = size;
            if let Some(surface) = host.surface.as_mut() {
                gpu.resize(surface, size.width, size.height);
            }
        }
        let (Some(surface), Some(window)) = (host.surface.as_mut(), host.window.winit().cloned())
        else {
            return;
        };
        match gpu.render(surface, draw, atlas, clear, || window.pre_present_notify()) {
            FrameResult::Retry => window.request_redraw(),
            FrameResult::Skipped => {}
            FrameResult::Presented => {
                // An animating viewport keeps the frames coming, paced by the display.
                if host.animating {
                    window.request_redraw();
                }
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
                            HostKind::Popup(_) => "popup",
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
    let sizes = FrameSizes::resolve(&ui.scheme, ui.theme.as_ref());
    match &host.kind {
        HostKind::Native(id) => ui
            .forms
            .get(*id)
            .map(|form| {
                let outer = Rect::from_origin_size(Point::default(), host.logical_size());
                vec![(
                    *id,
                    form.frame_layout(
                        outer,
                        form.state,
                        &ui.scheme,
                        ui.theme.as_ref(),
                        ui.ui_font(),
                        ui.menu_text_style(),
                    ),
                )]
            })
            .unwrap_or_default(),
        HostKind::Popup(_) => Vec::new(),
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
            let icon = sizes.minimized_size();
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
                                2 + slot * (icon.width + 2),
                                desktop.bottom() - 2 - icon.height,
                                icon.width,
                                icon.height,
                            )
                        }
                    };
                    Some((
                        *id,
                        form.frame_layout(
                            outer,
                            form.state,
                            &ui.scheme,
                            ui.theme.as_ref(),
                            ui.ui_font(),
                            ui.menu_text_style(),
                        ),
                    ))
                })
                .collect()
        }
    }
}

/// The X11 bounding-shape rectangles for a native form at its current size, scale, theme,
/// scheme and window state, or `None` when it should be the default square rectangle.
#[cfg(target_os = "linux")]
fn native_shape_rectangles<M: Send + 'static>(
    ui: &Ui<M>,
    form_id: FormId,
    host: &Host,
) -> Option<Vec<Rect>> {
    let form = ui.forms.get(form_id)?;
    if form.state != WindowState::Normal {
        return None;
    }
    let theme = ui.theme.as_ref()?;
    let sizes = FrameSizes::resolve(&ui.scheme, Some(theme));
    let outer = Rect::from_origin_size(Point::default(), host.logical_size());
    let layout = FrameLayout::new(outer, form.state, &sizes, form.border);
    frame::rounded_shape_rectangles(
        theme,
        &layout,
        host.scale,
        host.surface_size.width as i32,
        host.surface_size.height as i32,
    )
}

/// A native host window's outer origin in logical desktop pixels.
fn native_origin(host: &Host) -> Option<Point> {
    let window = host.window.winit()?;
    let outer = window.outer_position().ok()?;
    let inset = window.surface_position();
    let scale = host.scale;
    Some(Point::new(
        (outer.x + inset.x) / scale,
        (outer.y + inset.y) / scale,
    ))
}

/// The client area of `form` in `host`, in host logical pixels.
fn form_client<M: Send + 'static>(ui: &Ui<M>, host: &Host, form: FormId) -> Rect {
    layouts(ui, host)
        .into_iter()
        .find(|(id, _)| *id == form)
        .map(|(_, layout)| layout.client)
        .unwrap_or_default()
}

/// The caret of the active form's focused widget, in host logical pixels.
fn caret_rect<M: Send + 'static>(ui: &Ui<M>, host: &Host) -> Option<Rect> {
    let form = host.active_form(ui)?;
    let focus = ui.forms.get(form)?.focus?;
    let entry = ui.widgets.get(focus)?;
    let caret = entry.widget.caret()?;
    let client = form_client(ui, host, form);
    Some(
        caret
            .translate(entry.rect.origin())
            .translate(client.origin()),
    )
}

/// Paints a popup's content into `rect` (host logical pixels).
fn paint_popup_content<M: Send + 'static>(
    cx: &mut PaintCx<'_>,
    ui: &Ui<M>,
    entry: &crate::popup::PopupEntry,
    rect: Rect,
) {
    cx.rect = rect;
    cx.focused = false;
    // A menu's soft shadow is drawn outside its frame; let it through, but not any other
    // popup's (widget dropdowns keep their measured chrome).
    let shadow = match entry.owner {
        crate::popup::PopupOwner::Menu(_) if ui.command_bar_style.is_flat() => {
            crate::command_bar::SHADOW
        }
        crate::popup::PopupOwner::Menu(_) => ui.metrics().menu_shadow.max(0),
        crate::popup::PopupOwner::Tooltip | crate::popup::PopupOwner::Hint(_) => {
            ui.metrics().tooltip_shadow.max(0)
        }
        crate::popup::PopupOwner::Widget(_) => 0,
    };
    cx.list().push_clip(if shadow > 0 {
        rect.inset(-shadow)
    } else {
        rect
    });
    match entry.owner {
        crate::popup::PopupOwner::Widget(id) => {
            if let Some(entry) = ui.widgets.get(id) {
                let base = entry.widget.base();
                cx.with_widget_font(base.font.as_ref(), base.font_size, |cx| {
                    entry.widget.paint_popup(cx);
                });
            }
        }
        crate::popup::PopupOwner::Hint(id) => {
            if let Some(entry) = ui.widgets.get(id) {
                let base = entry.widget.base();
                cx.with_widget_font(base.font.as_ref(), base.font_size, |cx| {
                    entry.widget.paint_hint(cx);
                });
            }
        }
        crate::popup::PopupOwner::Menu(level) => crate::menu::paint_popup(cx, ui, level),
        crate::popup::PopupOwner::Tooltip => {
            if let Some(content) = ui.tooltip_content() {
                crate::tooltip::paint(cx, &content);
            }
        }
    }
    cx.list().pop_clip();
}

/// What the widgets of one form are painted with.
struct PaintState {
    active: bool,
    focus: Option<WidgetId>,
    default: Option<WidgetId>,
    /// The widget showing the size grip.
    grip: Option<WidgetId>,
}

/// Paints `ids` and their children, each clipped to itself and its parents. `origin` is the
/// form's client origin in host logical pixels.
fn paint_widgets<M: Send + 'static>(
    cx: &mut PaintCx<'_>,
    ui: &Ui<M>,
    ids: &[WidgetId],
    origin: Point,
    state: &PaintState,
) {
    for id in ids {
        let Some(entry) = ui.widgets.get(*id) else {
            continue;
        };
        if !entry.widget.base().visible {
            continue;
        }
        let rect = entry.rect.translate(origin);
        cx.rect = rect;
        cx.focused = state.active && state.focus == Some(*id);
        cx.is_default = state.default == Some(*id);
        cx.size_grip = state.grip == Some(*id);
        cx.list().push_clip(rect);
        let base = entry.widget.base();
        cx.with_widget_font(base.font.as_ref(), base.font_size, |cx| {
            entry.widget.paint(cx);
        });
        if !entry.children.is_empty() {
            let clip = entry
                .widget
                .children_clip(rect.size())
                .translate(rect.origin());
            cx.list().push_clip(clip);
            paint_widgets(cx, ui, &entry.children, origin, state);
            cx.list().pop_clip();
        }
        cx.rect = rect;
        let base = entry.widget.base();
        cx.with_widget_font(base.font.as_ref(), base.font_size, |cx| {
            entry.widget.paint_overlay(cx);
        });
        cx.list().pop_clip();
    }
}

/// The topmost visible widget of `form` under `point`, if it and its parents are enabled.
fn widget_at<M: Send + 'static>(
    ui: &Ui<M>,
    form: FormId,
    client: Rect,
    point: Point,
) -> Option<WidgetId> {
    /// `Some(None)` when a disabled widget is hit: it takes the click and does nothing.
    fn find<M: Send + 'static>(
        ui: &Ui<M>,
        ids: &[WidgetId],
        point: Point,
    ) -> Option<Option<WidgetId>> {
        for id in ids.iter().rev() {
            let entry = ui.widgets.get(*id)?;
            let base = entry.widget.base();
            if !base.visible || base.mouse_transparent || !entry.rect.contains(point) {
                continue;
            }
            if !base.enabled {
                return Some(None);
            }
            let clip = entry
                .widget
                .children_clip(entry.rect.size())
                .translate(entry.rect.origin());
            if clip.contains(point)
                && let Some(child) = find(ui, &entry.children, point)
            {
                return Some(child);
            }
            return Some(Some(*id));
        }
        None
    }
    let form = ui.forms.get(form)?;
    find(ui, &form.children, point - client.origin()).flatten()
}

/// Delivers a pointer event to a widget of the form whose client area is `client`. `point`
/// is in host logical pixels; `None` means the pointer left the window.
fn send_pointer<M: Send + 'static>(
    ui: &mut Ui<M>,
    client: Rect,
    widget: WidgetId,
    kind: PointerKind,
    point: Option<Point>,
    clicks: u8,
    modifiers: Modifiers,
) {
    send_pointer_button(
        ui,
        client,
        widget,
        kind,
        point,
        clicks,
        modifiers,
        input::MouseButton::Left,
    );
}

/// [`send_pointer`] for any button.
#[allow(clippy::too_many_arguments)]
fn send_pointer_button<M: Send + 'static>(
    ui: &mut Ui<M>,
    client: Rect,
    widget: WidgetId,
    kind: PointerKind,
    point: Option<Point>,
    clicks: u8,
    modifiers: Modifiers,
    button: input::MouseButton,
) {
    let Some(entry) = ui.widgets.get(widget) else {
        return;
    };
    let rect = entry.rect.translate(client.origin());
    let visible = ui.visible_rect(widget).translate(client.origin());
    let event = PointerEvent {
        kind,
        position: point.map_or(Point::new(-1, -1), |point| point - rect.origin()),
        inside: point.is_some_and(|point| visible.contains(point) && client.contains(point)),
        clicks,
        shift: modifiers.shift,
        ctrl: modifiers.ctrl,
        alt: modifiers.alt,
        logo: modifiers.logo,
        button,
    };
    ui.with_widget(widget, |widget, cx: &mut EventCx<'_, M>| {
        widget.pointer(event, cx);
    });
}

/// Finds the topmost form under `point` and the part of it that was hit.
fn hit_test<M: Send + 'static>(
    ui: &Ui<M>,
    host: &Host,
    point: Point,
) -> Option<(FormId, FrameLayout, Part)> {
    let (form, layout, part) = layouts(ui, host)
        .into_iter()
        .rev()
        .find_map(|(id, layout)| layout.hit_test(point).map(|part| (id, layout, part)))?;
    // A status bar's size grip resizes the window like its bottom-right corner.
    if part == Part::Client
        && let Some(id) = ui.size_grip_widget(form, layout.client.size(), layout.resizable)
    {
        let rect = ui.widgets[id].rect.translate(layout.client.origin());
        let grip = crate::widgets::grip_area(rect.size()).translate(rect.origin());
        if grip.contains(point) {
            return Some((form, layout, Part::Border(Edge::SouthEast)));
        }
    }
    Some((form, layout, part))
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

fn resize_cursor(edge: Edge) -> Cursor {
    match edge {
        Edge::North | Edge::South => Cursor::ResizeVertical,
        Edge::East | Edge::West => Cursor::ResizeHorizontal,
        Edge::NorthEast | Edge::SouthWest => Cursor::ResizeNorthEastSouthWest,
        Edge::NorthWest | Edge::SouthEast => Cursor::ResizeNorthWestSouthEast,
    }
}

/// The native pointer icon for a bevel cursor shape.
fn cursor_icon(cursor: Cursor) -> CursorIcon {
    match cursor {
        Cursor::Arrow => CursorIcon::Default,
        Cursor::Text => CursorIcon::Text,
        Cursor::ResizeHorizontal => CursorIcon::ColResize,
        Cursor::ResizeVertical => CursorIcon::RowResize,
        Cursor::ResizeNorthWestSouthEast => CursorIcon::NwseResize,
        Cursor::ResizeNorthEastSouthWest => CursorIcon::NeswResize,
        Cursor::DragCopy => CursorIcon::Copy,
        Cursor::DragMove => CursorIcon::Move,
        Cursor::NoDrop => CursorIcon::NoDrop,
        Cursor::Hand => CursorIcon::Pointer,
        Cursor::Crosshair => CursorIcon::Crosshair,
        Cursor::Move => CursorIcon::Move,
        Cursor::Grab => CursorIcon::Grab,
        Cursor::Grabbing => CursorIcon::Grabbing,
    }
}

/// The pointer shape over `point` in `host`: a resizing border wins, then the captured or
/// hovered widget's shape (the app's override, if set), then an in-app drag's drop effect.
fn host_cursor<M: Send + 'static>(ui: &Ui<M>, host: &Host, point: Point) -> Cursor {
    let hit = hit_test(ui, host, point).filter(|(form, ..)| ui.modal_for(*form).is_none());
    let mut cursor = match hit {
        Some((_, _, Part::Border(edge))) => resize_cursor(edge),
        _ => Cursor::Arrow,
    };
    if cursor == Cursor::Arrow {
        cursor = host
            .capture
            .or(host.hover)
            .and_then(|(form, widget)| {
                let entry = ui.widgets.get(widget)?;
                if let Some(shape) = entry.widget.base().cursor {
                    return Some(shape);
                }
                let client = form_client(ui, host, form);
                let local = point - client.origin() - entry.rect.origin();
                Some(entry.widget.cursor(local))
            })
            .unwrap_or(cursor);
    }
    if ui.drag_active() {
        cursor = match ui.drag_effect() {
            crate::dnd::DropEffect::Move => Cursor::DragMove,
            crate::dnd::DropEffect::Copy => Cursor::DragCopy,
            crate::dnd::DropEffect::None => Cursor::NoDrop,
        };
    }
    cursor
}

/// A `file:` URI from a dropped `text/uri-list` as a local path.
fn file_uri_path(uri: &str) -> Option<std::path::PathBuf> {
    let uri = uri.trim();
    if uri.is_empty() || uri.starts_with('#') {
        return None;
    }
    let rest = uri.strip_prefix("file://")?;
    let rest = rest.strip_prefix("localhost").unwrap_or(rest);
    let decoded = percent_decode(rest);
    #[cfg(target_os = "windows")]
    {
        // file:///C:/dir/file.txt
        let path = decoded.strip_prefix('/').unwrap_or(&decoded);
        Some(std::path::PathBuf::from(path.replace('/', "\\")))
    }
    #[cfg(not(target_os = "windows"))]
    {
        Some(std::path::PathBuf::from(decoded))
    }
}

/// Percent-decodes a URI path (`%20` and friends).
fn percent_decode(text: &str) -> String {
    let bytes = text.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%'
            && i + 2 < bytes.len()
            && let (Some(high), Some(low)) = (hex_value(bytes[i + 1]), hex_value(bytes[i + 2]))
        {
            out.push(high * 16 + low);
            i += 3;
        } else {
            out.push(bytes[i]);
            i += 1;
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}

fn hex_value(byte: u8) -> Option<u8> {
    match byte {
        b'0'..=b'9' => Some(byte - b'0'),
        b'a'..=b'f' => Some(byte - b'a' + 10),
        b'A'..=b'F' => Some(byte - b'A' + 10),
        _ => None,
    }
}

impl<A: Application> ApplicationHandler for Runner<A> {
    fn new_events(&mut self, event_loop: &dyn ActiveEventLoop, cause: StartCause) {
        if let StartCause::ResumeTimeReached { .. } = cause {
            self.blink();
            let now = self.ui.now();
            if self.ui.next_timer().is_some_and(|when| when <= now) {
                self.ui.fire_timers(now);
            }
            self.sync(event_loop);
        }
    }

    fn about_to_wait(&mut self, event_loop: &dyn ActiveEventLoop) {
        // The app lost the focus to another program (not just to another of its windows):
        // menus and dropdowns close, as in Win32 (`WM_ACTIVATEAPP`).
        if std::mem::take(&mut self.focus_lost)
            && (self.ui.has_non_tooltip_popup() || self.ui.menu.is_some())
            && !self.hosts.values().any(|host| host.focused)
        {
            log::debug!("the app lost the focus: closing popups");
            self.ui.close_all_popups();
            self.sync(event_loop);
        }
    }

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
        self.handle_window_event(event_loop, window_id, event);
        self.sync(event_loop);
        #[cfg(not(target_arch = "wasm32"))]
        if self.dev.done(self.hosts.len()) {
            event_loop.exit();
        }
    }
}

#[cfg(all(test, not(target_arch = "wasm32")))]
mod tests {
    use super::*;
    use crate::image::Image;

    fn solid(width: u32, height: u32, shade: u8) -> Image {
        let mut rgba = Vec::with_capacity((width * height * 4) as usize);
        for _ in 0..width * height {
            rgba.extend_from_slice(&[shade, shade, shade, 0xff]);
        }
        Image::from_rgba(width, height, rgba).expect("valid RGBA image")
    }

    #[test]
    fn taskbar_icon_is_given_to_the_os_unscaled_and_the_caption_fallback_doubles() {
        let caption = solid(16, 16, 0x11);
        let taskbar = solid(256, 256, 0x22);

        let with_taskbar = os_icons(Some(&caption), Some(&taskbar));
        #[cfg(windows)]
        {
            let small = with_taskbar.common.expect("Windows small icon");
            assert_eq!((small.width(), small.height()), (16, 16));
            let big = with_taskbar.taskbar.expect("Windows taskbar icon");
            assert_eq!((big.width(), big.height()), (256, 256));
            assert_eq!(&big.buffer()[..4], &[0x22, 0x22, 0x22, 0xff]);
        }
        #[cfg(not(windows))]
        {
            let common = with_taskbar.common.expect("OS window icon");
            assert_eq!((common.width(), common.height()), (256, 256));
            assert_eq!(&common.buffer()[..4], &[0x22, 0x22, 0x22, 0xff]);
        }

        let odd = os_icons(None, Some(&solid(48, 48, 0x33)));
        let chosen = {
            #[cfg(windows)]
            {
                odd.taskbar.expect("Windows taskbar icon")
            }
            #[cfg(not(windows))]
            {
                odd.common.expect("OS window icon")
            }
        };
        assert_eq!((chosen.width(), chosen.height()), (48, 48));

        let without = os_icons(Some(&caption), None);
        let fallback = without.common.expect("caption icon for the OS");
        assert_eq!((fallback.width(), fallback.height()), (32, 32));
        #[cfg(windows)]
        assert!(without.taskbar.is_none());

        let already_large = os_icons(Some(&solid(32, 32, 0x44)), None);
        let common = already_large.common.expect("32 px caption icon");
        assert_eq!((common.width(), common.height()), (32, 32));
    }
}

/// Whether a winit window uses the Wayland backend (its raw handle is a wl_surface).
#[cfg(target_os = "linux")]
fn is_wayland_window(window: &dyn Window) -> bool {
    use winit::raw_window_handle::{HasWindowHandle, RawWindowHandle};
    matches!(
        window.window_handle().map(|handle| handle.as_raw()),
        Ok(RawWindowHandle::Wayland(_))
    )
}
