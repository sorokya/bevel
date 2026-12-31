//! Viewport: app-rendered wgpu content composited with the rest of the window, rendered
//! on demand, clipped like any widget, and animated only when asked.

#![cfg(not(target_arch = "wasm32"))]

use std::time::Duration;

use bevel::{
    Application, Button, Cursor, GesturePhase, Handle, MouseButton, MouseKind, Point, ScrollBox,
    Ui, Viewport, ViewportCx, ViewportRenderer, testing::Harness, wgpu,
};

const FONT: &[u8] = include_bytes!("../../../assets/fonts/wine-ms-sans-serif.bvf");

/// Vertical stripes four device pixels wide, in `color` and black, from the fragment
/// position: one texel per device pixel shows any scaling or offset.
struct Stripes {
    color: [f32; 3],
    renders: u32,
    sizes: Vec<(u32, u32)>,
    pipeline: Option<wgpu::RenderPipeline>,
    uniform: Option<(wgpu::Buffer, wgpu::BindGroup)>,
}

impl Stripes {
    fn new(color: [f32; 3]) -> Self {
        Self {
            color,
            renders: 0,
            sizes: Vec::new(),
            pipeline: None,
            uniform: None,
        }
    }
}

const SHADER: &str = r"
@group(0) @binding(0) var<uniform> color: vec4<f32>;

@vertex
fn vs(@builtin(vertex_index) i: u32) -> @builtin(position) vec4<f32> {
    // One triangle covering the target.
    let p = vec2<f32>(f32((i << 1u) & 2u), f32(i & 2u));
    return vec4<f32>(p * 2.0 - 1.0, 0.0, 1.0);
}

@fragment
fn fs(@builtin(position) pos: vec4<f32>) -> @location(0) vec4<f32> {
    if (u32(pos.x) / 4u) % 2u == 0u {
        return color;
    }
    return vec4<f32>(0.0, 0.0, 0.0, 1.0);
}
";

impl ViewportRenderer for Stripes {
    fn render(
        &mut self,
        cx: &ViewportCx<'_>,
        encoder: &mut wgpu::CommandEncoder,
        target: &wgpu::TextureView,
    ) {
        self.renders += 1;
        self.sizes.push(cx.size);
        let device = cx.device;
        if self.pipeline.is_none() {
            let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
                label: Some("stripes"),
                source: wgpu::ShaderSource::Wgsl(SHADER.into()),
            });
            let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: None,
                entries: &[wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                }],
            });
            let buffer = device.create_buffer(&wgpu::BufferDescriptor {
                label: None,
                size: 16,
                usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            });
            let bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: None,
                layout: &layout,
                entries: &[wgpu::BindGroupEntry {
                    binding: 0,
                    resource: buffer.as_entire_binding(),
                }],
            });
            let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: None,
                bind_group_layouts: &[Some(&layout)],
                ..Default::default()
            });
            self.pipeline = Some(
                device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                    label: Some("stripes"),
                    layout: Some(&pipeline_layout),
                    vertex: wgpu::VertexState {
                        module: &shader,
                        entry_point: Some("vs"),
                        compilation_options: Default::default(),
                        buffers: &[],
                    },
                    fragment: Some(wgpu::FragmentState {
                        module: &shader,
                        entry_point: Some("fs"),
                        compilation_options: Default::default(),
                        targets: &[Some(cx.format.into())],
                    }),
                    primitive: Default::default(),
                    depth_stencil: None,
                    multisample: Default::default(),
                    multiview_mask: None,
                    cache: None,
                }),
            );
            self.uniform = Some((buffer, bind_group));
        }
        let (buffer, bind_group) = self.uniform.as_ref().unwrap();
        let [r, g, b] = self.color;
        cx.queue
            .write_buffer(buffer, 0, bytemuck::cast_slice(&[r, g, b, 1.0f32]));
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("stripes"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: target,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                    store: wgpu::StoreOp::Store,
                },
            })],
            ..Default::default()
        });
        pass.set_pipeline(self.pipeline.as_ref().unwrap());
        pass.set_bind_group(0, bind_group, &[]);
        pass.draw(0..3, 0..1);
    }
}

#[derive(Debug, Clone, PartialEq)]
enum Msg {
    Frame(Duration),
    Down(Point),
    WheelPixels(f64, f64),
    Zoom(f64, GesturePhase),
    Resized(bevel::Size),
}

struct App {
    log: Vec<Msg>,
    view: Handle<Viewport<Msg, Stripes>>,
    scrolled: Handle<Viewport<Msg, Stripes>>,
    scroll: Handle<ScrollBox>,
}

impl Application for App {
    type Message = Msg;

    fn init(ui: &mut Ui<Msg>) -> Self {
        ui.set_font(bevel::Font::from_bytes(FONT).expect("valid font"));
        let mut form = ui.form().caption("Viewport").position(4, 4).size(300, 200);
        let view = form.add(
            Viewport::new(Stripes::new([1.0, 0.0, 0.0]))
                .bounds(8, 8, 120, 80)
                .on_frame(Msg::Frame)
                .on_resize(Msg::Resized)
                .on_mouse(|event| match event.kind {
                    MouseKind::Down(MouseButton::Left) => Some(Msg::Down(event.position)),
                    MouseKind::WheelPixels { x, y, .. } => Some(Msg::WheelPixels(x, y)),
                    MouseKind::Zoom { delta, phase } => Some(Msg::Zoom(delta, phase)),
                    _ => None,
                }),
        );
        form.add(Button::new("OK").bounds(8, 100, 75, 23));
        let scroll = form.add(ScrollBox::new().bounds(140, 8, 140, 100));
        let scrolled = form.add_to(
            scroll,
            Viewport::new(Stripes::new([0.0, 0.0, 1.0])).bounds(0, 0, 200, 200),
        );
        Self {
            log: Vec::new(),
            view,
            scrolled,
            scroll,
        }
    }

    fn update(&mut self, message: Msg, _ui: &mut Ui<Msg>) {
        self.log.push(message);
    }
}

fn harness() -> Harness<App> {
    Harness::<App>::new(310, 210).unwrap()
}

fn renders(h: &mut Harness<App>) -> u32 {
    let view = h.app().view;
    h.ui()[view].renderer().renders
}

#[test]
fn renders_into_the_window_pixel_for_pixel() {
    let mut h = harness();
    h.assert_snapshot("viewport");
    let r = h.widget_rect(h.app().view).unwrap();
    let image = h.render();
    // Stripes four pixels wide from the viewport's own left edge.
    let (x, y) = (r.x as u32, r.y as u32 + 10);
    assert_eq!(image.pixel(x, y), [0xff, 0, 0, 0xff]);
    assert_eq!(image.pixel(x + 3, y), [0xff, 0, 0, 0xff]);
    assert_eq!(image.pixel(x + 4, y), [0, 0, 0, 0xff]);
    assert_eq!(image.pixel(x + 8, y), [0xff, 0, 0, 0xff]);
}

#[test]
fn renders_only_when_needed() {
    let mut h = harness();
    h.render();
    h.render();
    assert_eq!(renders(&mut h), 1);
    let view = h.app().view;
    h.ui()[view].renderer_mut().color = [0.0, 1.0, 0.0];
    h.render();
    h.render();
    assert_eq!(renders(&mut h), 2);
    h.ui()[view].invalidate();
    h.render();
    assert_eq!(renders(&mut h), 3);
    // A new size is a new texture.
    h.ui()[view].set_bounds(8, 8, 60, 40);
    h.render();
    assert_eq!(renders(&mut h), 4);
    assert_eq!(h.ui()[view].renderer().sizes.last(), Some(&(60, 40)));
}

#[test]
fn a_scroll_box_clips_and_scrolls_it() {
    let mut h = harness();
    let scroll = h.app().scroll;
    h.ui()[scroll].set_scroll_position(Point::new(0, 50));
    h.assert_snapshot("viewport_scrolled");
}

#[test]
fn twice_the_scale_is_twice_the_texture() {
    let mut h = Harness::<App>::with_scale(310, 210, 2).unwrap();
    h.render();
    let view = h.app().view;
    assert_eq!(h.ui()[view].renderer().sizes, [(240, 160)]);
    let scrolled = h.app().scrolled;
    assert_eq!(h.ui()[scrolled].renderer().sizes, [(400, 400)]);
}

#[test]
fn animation_sends_frames_until_stopped() {
    let mut h = harness();
    h.render();
    let view = h.app().view;
    h.ui()[view].set_animating(true);
    // The first frame with the animation on finds it; each one after sends a message and
    // renders again.
    h.render();
    h.render();
    h.render();
    let frames = h
        .app()
        .log
        .iter()
        .filter(|m| matches!(m, Msg::Frame(_)))
        .count();
    assert_eq!(frames, 2);
    assert_eq!(renders(&mut h), 4);
    h.ui()[view].set_animating(false);
    h.render();
    h.render();
    assert_eq!(renders(&mut h), 4);
}

#[test]
fn clicks_arrive_in_its_coordinates() {
    let mut h = harness();
    let r = h.widget_rect(h.app().view).unwrap();
    h.click(r.origin() + Point::new(12, 34));
    assert!(h.app().log.contains(&Msg::Down(Point::new(12, 34))));
}

#[test]
fn it_reports_its_size_once_per_change() {
    let mut h = harness();
    h.render();
    h.render();
    let sizes = |h: &Harness<App>| -> Vec<bevel::Size> {
        h.app()
            .log
            .iter()
            .filter_map(|m| match m {
                Msg::Resized(size) => Some(*size),
                _ => None,
            })
            .collect()
    };
    assert_eq!(sizes(&h), [bevel::Size::new(120, 80)]);
    let view = h.app().view;
    h.ui()[view].set_bounds(8, 8, 60, 40);
    h.render();
    assert_eq!(
        sizes(&h),
        [bevel::Size::new(120, 80), bevel::Size::new(60, 40)]
    );
}

#[test]
fn smooth_scroll_pinch_and_cursor_work_on_a_viewport() {
    let mut h = harness();
    let view = h.app().view;
    let r = h.widget_rect(view).unwrap();
    let point = r.origin() + Point::new(12, 34);
    h.wheel_pixels(point, 1.5, -2.0);
    assert!(
        h.app().log.contains(&Msg::WheelPixels(1.5, -2.0)),
        "smooth pixel scroll reaches the viewport"
    );
    h.pinch_gesture(point, 0.125, GesturePhase::Moved);
    assert!(
        h.app().log.contains(&Msg::Zoom(0.125, GesturePhase::Moved)),
        "pinch zoom reaches the viewport"
    );
    h.render();
    assert_eq!(h.cursor(), Cursor::Arrow);
    h.ui()[view].set_cursor(Cursor::Grab);
    h.render();
    assert_eq!(h.cursor(), Cursor::Grab);
    h.ui()[view].set_cursor(Cursor::Crosshair);
    h.render();
    assert_eq!(h.cursor(), Cursor::Crosshair);
}
