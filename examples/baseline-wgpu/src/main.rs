//! Measurement baseline (docs/measurements.md): the least a winit + wgpu app can do. Opens a
//! 300×200 window, clears it to teal with the same device settings bevel uses, and prints when
//! the first frame was presented.

#[cfg(not(target_arch = "wasm32"))]
fn main() {
    desktop::main();
}

#[cfg(target_arch = "wasm32")]
fn main() {}

#[cfg(not(target_arch = "wasm32"))]
mod desktop {
    use std::{sync::Arc, time::Instant};

    use winit::{
        application::ApplicationHandler,
        dpi::LogicalSize,
        event::WindowEvent,
        event_loop::{ActiveEventLoop, EventLoop},
        window::{Window, WindowAttributes, WindowId},
    };

    struct Gfx {
        window: Arc<dyn Window>,
        surface: wgpu::Surface<'static>,
        config: wgpu::SurfaceConfiguration,
        device: wgpu::Device,
        queue: wgpu::Queue,
    }

    struct App {
        started: Instant,
        reported: bool,
        gfx: Option<Gfx>,
    }

    impl ApplicationHandler for App {
        fn can_create_surfaces(&mut self, event_loop: &dyn ActiveEventLoop) {
            if self.gfx.is_some() {
                return;
            }
            let attributes = WindowAttributes::default()
                .with_title("baseline-wgpu")
                .with_surface_size(LogicalSize::new(300.0, 200.0));
            let window: Arc<dyn Window> =
                Arc::from(event_loop.create_window(attributes).expect("window"));
            let instance =
                wgpu::Instance::new(wgpu::InstanceDescriptor::new_with_display_handle_from_env(
                    Box::new(event_loop.owned_display_handle()),
                ));
            let surface = instance.create_surface(window.clone()).expect("surface");
            let adapter =
                pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
                    power_preference: wgpu::PowerPreference::LowPower,
                    compatible_surface: Some(&surface),
                    ..Default::default()
                }))
                .expect("adapter");
            let (device, queue) = pollster::block_on(
                adapter.request_device(&wgpu::DeviceDescriptor {
                    required_limits: wgpu::Limits::downlevel_webgl2_defaults()
                        .using_resolution(adapter.limits()),
                    memory_hints: wgpu::MemoryHints::MemoryUsage,
                    ..Default::default()
                }),
            )
            .expect("device");
            let size = window.surface_size();
            let config = surface
                .get_default_config(&adapter, size.width.max(1), size.height.max(1))
                .expect("supported surface");
            surface.configure(&device, &config);
            window.request_redraw();
            self.gfx = Some(Gfx {
                window,
                surface,
                config,
                device,
                queue,
            });
        }

        fn window_event(
            &mut self,
            event_loop: &dyn ActiveEventLoop,
            _id: WindowId,
            event: WindowEvent,
        ) {
            let Some(gfx) = &mut self.gfx else { return };
            match event {
                WindowEvent::CloseRequested => event_loop.exit(),
                WindowEvent::SurfaceResized(size) if size.width > 0 && size.height > 0 => {
                    gfx.config.width = size.width;
                    gfx.config.height = size.height;
                    gfx.surface.configure(&gfx.device, &gfx.config);
                    gfx.window.request_redraw();
                }
                WindowEvent::RedrawRequested => {
                    let frame = match gfx.surface.get_current_texture() {
                        wgpu::CurrentSurfaceTexture::Success(frame)
                        | wgpu::CurrentSurfaceTexture::Suboptimal(frame) => frame,
                        _ => return,
                    };
                    let view = frame.texture.create_view(&Default::default());
                    let mut encoder = gfx.device.create_command_encoder(&Default::default());
                    encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                        color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                            view: &view,
                            depth_slice: None,
                            resolve_target: None,
                            ops: wgpu::Operations {
                                load: wgpu::LoadOp::Clear(wgpu::Color {
                                    r: 0.0,
                                    g: 0.5,
                                    b: 0.5,
                                    a: 1.0,
                                }),
                                store: wgpu::StoreOp::Store,
                            },
                        })],
                        ..Default::default()
                    });
                    gfx.queue.submit([encoder.finish()]);
                    gfx.window.pre_present_notify();
                    gfx.queue.present(frame);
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
                gfx: None,
            }))
            .expect("event loop");
    }
}
