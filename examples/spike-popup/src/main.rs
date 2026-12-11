//! M0 research spike (docs/milestones/M0.md item 10): can a popup (menu, dropdown) extend
//! outside its parent window on every platform?
//!
//! A 320×200 window shows a dark "button" near its bottom edge. Clicking it opens a 200×150
//! popup anchored below the button, so most of the popup lies outside the parent. Clicking
//! inside the popup logs the click; clicking the parent closes the popup. Every window event
//! is logged on stderr.
//!
//! - Wayland, Windows, macOS: winit's `WindowType::Popup` with a positioner (`xdg_popup` on
//!   Wayland).
//! - X11: winit has no popup type, so the spike falls back to an override-redirect window
//!   placed at screen coordinates.
//!
//! `SPIKE_AUTO=1` opens the popup right after the first frame and exits 3 s later, for runs
//! without a person at the mouse.
#![allow(unsafe_code)] // `with_parent_window` is unsafe: the handle must be valid (it is ours).

#[cfg(not(target_arch = "wasm32"))]
fn main() {
    desktop::main();
}

#[cfg(target_arch = "wasm32")]
fn main() {}

#[cfg(not(target_arch = "wasm32"))]
mod desktop {
    use std::{
        num::NonZeroU32,
        sync::Arc,
        time::{Duration, Instant},
    };

    use winit::{
        application::ApplicationHandler,
        dpi::{LogicalPosition, LogicalSize, PhysicalPosition, Position, Size},
        event::{ButtonSource, ElementState, MouseButton, WindowEvent},
        event_loop::{ActiveEventLoop, ControlFlow, EventLoop, OwnedDisplayHandle},
        raw_window_handle::HasWindowHandle,
        window::{
            Window, WindowAnchor, WindowAttributes, WindowConstraintAdjustment, WindowGravity,
            WindowId, WindowPositioner, WindowType,
        },
    };

    type Surface = softbuffer::Surface<OwnedDisplayHandle, Arc<dyn Window>>;

    /// The button in the parent, in logical pixels: x, y, width, height.
    const BUTTON: (f64, f64, f64, f64) = (10.0, 160.0, 120.0, 24.0);
    const POPUP_SIZE: (f64, f64) = (200.0, 150.0);

    struct Win {
        window: Arc<dyn Window>,
        surface: Surface,
        color: u32,
    }

    struct App {
        context: Option<softbuffer::Context<OwnedDisplayHandle>>,
        parent: Option<Win>,
        popup: Option<Win>,
        pointer: PhysicalPosition<f64>,
        auto: Option<Instant>,
    }

    impl App {
        fn open_popup(&mut self, event_loop: &dyn ActiveEventLoop) {
            let (Some(parent), Some(context)) = (&self.parent, &self.context) else {
                return;
            };
            let (x, y, w, h) = BUTTON;
            let size = LogicalSize::new(POPUP_SIZE.0, POPUP_SIZE.1);
            let handle = parent
                .window
                .window_handle()
                .expect("parent handle")
                .as_raw();
            let positioner = WindowPositioner::new(
                WindowAnchor::BottomLeft,
                (
                    Position::Logical(LogicalPosition::new(x, y)),
                    Size::Logical(LogicalSize::new(w, h)),
                ),
                Position::Logical(LogicalPosition::new(0.0, 0.0)),
                WindowGravity::BottomRight,
                WindowConstraintAdjustment::SLIDE_X | WindowConstraintAdjustment::FLIP_Y,
            );
            // SAFETY: `handle` belongs to the live parent window, which outlives the popup.
            let attributes = unsafe {
                WindowAttributes::default()
                    .with_title("popup")
                    .with_decorations(false)
                    .with_surface_size(size)
                    .with_parent_window(Some(handle))
            }
            .with_window_type(WindowType::Popup)
            .with_positioner(positioner)
            .with_active(true);
            let started = Instant::now();
            let window = match event_loop.create_window(attributes) {
                Ok(window) => window,
                Err(error) => {
                    eprintln!("WindowType::Popup failed: {error}");
                    match fallback_popup(event_loop, &*parent.window, size) {
                        Some(window) => window,
                        None => return,
                    }
                }
            };
            let window: Arc<dyn Window> = Arc::from(window);
            eprintln!(
                "popup created in {:?}: surface {:?}, outer position {:?}",
                started.elapsed(),
                window.surface_size(),
                window.outer_position()
            );
            let surface = softbuffer::Surface::new(context, window.clone()).expect("surface");
            window.request_redraw();
            self.popup = Some(Win {
                window,
                surface,
                color: 0x00ff_ffff,
            });
        }
    }

    /// X11 has no popup window type in winit: use an override-redirect window, which the
    /// window manager leaves alone, at screen coordinates.
    #[cfg(any(
        target_os = "linux",
        target_os = "freebsd",
        target_os = "netbsd",
        target_os = "openbsd"
    ))]
    fn fallback_popup(
        event_loop: &dyn ActiveEventLoop,
        parent: &dyn Window,
        size: LogicalSize<f64>,
    ) -> Option<Box<dyn Window>> {
        use winit::platform::x11::{ActiveEventLoopExtX11, WindowAttributesX11, WindowType};

        if !event_loop.is_x11() {
            return None;
        }
        let scale = parent.scale_factor();
        let outer = parent.outer_position().ok()?;
        let inset = parent.surface_position();
        let (x, y, _, h) = BUTTON;
        let position = PhysicalPosition::new(
            outer.x + inset.x + (x * scale) as i32,
            outer.y + inset.y + ((y + h) * scale) as i32,
        );
        eprintln!("X11 fallback: override-redirect window at {position:?}");
        let platform = WindowAttributesX11::default()
            .with_override_redirect(true)
            .with_x11_window_type(vec![WindowType::DropdownMenu]);
        let attributes = WindowAttributes::default()
            .with_title("popup")
            .with_decorations(false)
            .with_surface_size(size)
            .with_position(position)
            .with_platform_attributes(Box::new(platform));
        event_loop
            .create_window(attributes)
            .map_err(|error| eprintln!("X11 fallback failed: {error}"))
            .ok()
    }

    #[cfg(not(any(
        target_os = "linux",
        target_os = "freebsd",
        target_os = "netbsd",
        target_os = "openbsd"
    )))]
    fn fallback_popup(
        _event_loop: &dyn ActiveEventLoop,
        _parent: &dyn Window,
        _size: LogicalSize<f64>,
    ) -> Option<Box<dyn Window>> {
        None
    }

    fn paint(win: &mut Win, button: bool) {
        let size = win.window.surface_size();
        let (Some(width), Some(height)) =
            (NonZeroU32::new(size.width), NonZeroU32::new(size.height))
        else {
            return;
        };
        win.surface.resize(width, height).expect("resize");
        let scale = win.window.scale_factor();
        let mut buffer = win.surface.buffer_mut().expect("buffer");
        let (w, h) = (size.width as usize, size.height as usize);
        let (bx, by, bw, bh) = BUTTON;
        let px = |v: f64| (v * scale) as usize;
        for y in 0..h {
            for x in 0..w {
                let border = x == 0 || y == 0 || x == w - 1 || y == h - 1;
                let in_button = button
                    && (px(bx)..px(bx + bw)).contains(&x)
                    && (px(by)..px(by + bh)).contains(&y);
                buffer[y * w + x] = if border || in_button {
                    0x0000_0000
                } else {
                    win.color
                };
            }
        }
        win.window.pre_present_notify();
        buffer.present().expect("present");
    }

    impl ApplicationHandler for App {
        fn can_create_surfaces(&mut self, event_loop: &dyn ActiveEventLoop) {
            if self.parent.is_some() {
                return;
            }
            let context =
                softbuffer::Context::new(event_loop.owned_display_handle()).expect("context");
            let attributes = WindowAttributes::default()
                .with_title("spike-popup")
                .with_surface_size(LogicalSize::new(320.0, 200.0));
            let window: Arc<dyn Window> =
                Arc::from(event_loop.create_window(attributes).expect("window"));
            let surface = softbuffer::Surface::new(&context, window.clone()).expect("surface");
            window.request_redraw();
            self.context = Some(context);
            self.parent = Some(Win {
                window,
                surface,
                color: 0x00c0_c0c0,
            });
        }

        fn window_event(
            &mut self,
            event_loop: &dyn ActiveEventLoop,
            id: WindowId,
            event: WindowEvent,
        ) {
            let is_popup = self.popup.as_ref().is_some_and(|p| p.window.id() == id);
            let label = if is_popup { "popup" } else { "parent" };
            if !matches!(
                event,
                WindowEvent::PointerMoved { .. } | WindowEvent::RedrawRequested
            ) {
                eprintln!("{label}: {event:?}");
            }
            match event {
                WindowEvent::CloseRequested if is_popup => self.popup = None,
                WindowEvent::CloseRequested => event_loop.exit(),
                WindowEvent::Destroyed if is_popup => self.popup = None,
                WindowEvent::SurfaceResized(_) => {
                    let win = if is_popup { &self.popup } else { &self.parent };
                    if let Some(win) = win {
                        win.window.request_redraw();
                    }
                }
                WindowEvent::RedrawRequested => {
                    if is_popup {
                        if let Some(popup) = &mut self.popup {
                            paint(popup, false);
                        }
                    } else if let Some(parent) = &mut self.parent {
                        paint(parent, true);
                        if self.auto.is_some() && self.popup.is_none() {
                            self.auto = Some(Instant::now());
                            self.open_popup(event_loop);
                            event_loop.set_control_flow(ControlFlow::WaitUntil(
                                Instant::now() + Duration::from_secs(3),
                            ));
                        }
                    }
                }
                WindowEvent::PointerMoved { position, .. } if !is_popup => {
                    self.pointer = position;
                }
                WindowEvent::PointerButton {
                    state: ElementState::Pressed,
                    button: ButtonSource::Mouse(MouseButton::Left),
                    ..
                } if !is_popup => {
                    let Some(parent) = &self.parent else { return };
                    let scale = parent.window.scale_factor();
                    let (x, y) = (self.pointer.x / scale, self.pointer.y / scale);
                    let (bx, by, bw, bh) = BUTTON;
                    let on_button = x >= bx && x < bx + bw && y >= by && y < by + bh;
                    if self.popup.take().is_none() && on_button {
                        self.open_popup(event_loop);
                    }
                }
                _ => {}
            }
        }

        fn about_to_wait(&mut self, event_loop: &dyn ActiveEventLoop) {
            if let Some(opened) = self.auto
                && opened.elapsed() >= Duration::from_secs(3)
            {
                event_loop.exit();
            }
        }
    }

    pub fn main() {
        let event_loop = EventLoop::new().expect("event loop");
        let auto = std::env::var_os("SPIKE_AUTO")
            .is_some_and(|v| v != "0")
            .then(Instant::now);
        event_loop
            .run_app(Box::new(App {
                context: None,
                parent: None,
                popup: None,
                pointer: PhysicalPosition::new(0.0, 0.0),
                auto,
            }))
            .expect("event loop");
    }
}
