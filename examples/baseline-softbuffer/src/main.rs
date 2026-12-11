//! Measurement baseline (docs/measurements.md): a winit window drawn on the CPU with
//! softbuffer. Opens a 300×200 window, fills it with teal, and prints when the first frame was
//! presented.

#[cfg(not(target_arch = "wasm32"))]
fn main() {
    desktop::main();
}

#[cfg(target_arch = "wasm32")]
fn main() {}

#[cfg(not(target_arch = "wasm32"))]
mod desktop {
    use std::{num::NonZeroU32, sync::Arc, time::Instant};

    use winit::{
        application::ApplicationHandler,
        dpi::LogicalSize,
        event::WindowEvent,
        event_loop::{ActiveEventLoop, EventLoop, OwnedDisplayHandle},
        window::{Window, WindowAttributes, WindowId},
    };

    type Surface = softbuffer::Surface<OwnedDisplayHandle, Arc<dyn Window>>;

    struct App {
        started: Instant,
        reported: bool,
        window: Option<(Arc<dyn Window>, Surface)>,
    }

    impl ApplicationHandler for App {
        fn can_create_surfaces(&mut self, event_loop: &dyn ActiveEventLoop) {
            if self.window.is_some() {
                return;
            }
            let attributes = WindowAttributes::default()
                .with_title("baseline-softbuffer")
                .with_surface_size(LogicalSize::new(300.0, 200.0));
            let window: Arc<dyn Window> =
                Arc::from(event_loop.create_window(attributes).expect("window"));
            let context =
                softbuffer::Context::new(event_loop.owned_display_handle()).expect("context");
            let surface = softbuffer::Surface::new(&context, window.clone()).expect("surface");
            window.request_redraw();
            self.window = Some((window, surface));
        }

        fn window_event(
            &mut self,
            event_loop: &dyn ActiveEventLoop,
            _id: WindowId,
            event: WindowEvent,
        ) {
            let Some((window, surface)) = &mut self.window else {
                return;
            };
            match event {
                WindowEvent::CloseRequested => event_loop.exit(),
                WindowEvent::SurfaceResized(_) => window.request_redraw(),
                WindowEvent::RedrawRequested => {
                    let size = window.surface_size();
                    let (Some(width), Some(height)) =
                        (NonZeroU32::new(size.width), NonZeroU32::new(size.height))
                    else {
                        return;
                    };
                    surface.resize(width, height).expect("resize");
                    let mut buffer = surface.buffer_mut().expect("buffer");
                    buffer.fill(0x0000_8080);
                    window.pre_present_notify();
                    buffer.present().expect("present");
                    if !self.reported {
                        self.reported = true;
                        eprintln!(
                            "first frame presented {:.1} ms after start",
                            self.started.elapsed().as_secs_f64() * 1000.0
                        );
                    }
                }
                _ => {}
            }
        }
    }

    pub fn main() {
        let started = Instant::now();
        let event_loop = EventLoop::new().expect("event loop");
        event_loop
            .run_app(Box::new(App {
                started,
                reported: false,
                window: None,
            }))
            .expect("event loop");
    }
}
