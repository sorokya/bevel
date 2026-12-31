//! A Viewport that renders a triangle with wgpu.

use bevel::{Application, Size, Ui, Viewport, ViewportCx, ViewportRenderer, wgpu};

const WIDTH: i32 = 420;
const HEIGHT: i32 = 300;

#[derive(Clone)]
pub enum Msg {
    Resized(Size),
}

struct Triangle {
    pipeline: Option<wgpu::RenderPipeline>,
}

impl ViewportRenderer for Triangle {
    fn render(
        &mut self,
        cx: &ViewportCx<'_>,
        encoder: &mut wgpu::CommandEncoder,
        target: &wgpu::TextureView,
    ) {
        if self.pipeline.is_none() {
            let shader = cx
                .device
                .create_shader_module(wgpu::ShaderModuleDescriptor {
                    label: Some("triangle"),
                    source: wgpu::ShaderSource::Wgsl(
                        r#"
@vertex
fn vs_main(@builtin(vertex_index) index: u32) -> @builtin(position) vec4<f32> {
    var points = array<vec2<f32>, 3>(
        vec2<f32>(-0.7, -0.6),
        vec2<f32>(0.7, -0.6),
        vec2<f32>(0.0, 0.7),
    );
    return vec4<f32>(points[index], 0.0, 1.0);
}

@fragment
fn fs_main(@builtin(position) position: vec4<f32>) -> @location(0) vec4<f32> {
    let t = position.y / 400.0;
    return vec4<f32>(0.35 + 0.4 * t, 0.55, 0.85 - 0.3 * t, 1.0);
}
"#
                        .into(),
                    ),
                });
            let pipeline = cx
                .device
                .create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                    label: Some("triangle"),
                    layout: None,
                    vertex: wgpu::VertexState {
                        module: &shader,
                        entry_point: Some("vs_main"),
                        compilation_options: Default::default(),
                        buffers: &[],
                    },
                    fragment: Some(wgpu::FragmentState {
                        module: &shader,
                        entry_point: Some("fs_main"),
                        compilation_options: Default::default(),
                        targets: &[Some(cx.format.into())],
                    }),
                    primitive: Default::default(),
                    depth_stencil: None,
                    multisample: Default::default(),
                    multiview_mask: None,
                    cache: None,
                });
            self.pipeline = Some(pipeline);
        }
        let pipeline = self.pipeline.as_ref().expect("the pipeline was created");
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("triangle"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: target,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Clear(wgpu::Color {
                        r: 0.07,
                        g: 0.10,
                        b: 0.18,
                        a: 1.0,
                    }),
                    store: wgpu::StoreOp::Store,
                },
            })],
            ..Default::default()
        });
        pass.set_pipeline(pipeline);
        pass.draw(0..3, 0..1);
    }
}

pub struct App;

impl Application for App {
    type Message = Msg;

    fn init(ui: &mut Ui<Msg>) -> Self {
        let mut form = ui.form().caption("Viewport").client_size(WIDTH, HEIGHT);
        form.add(
            Viewport::new(Triangle { pipeline: None })
                .align(bevel::Align::Client)
                .on_resize(Msg::Resized),
        );
        App
    }

    fn update(&mut self, _message: Msg, _ui: &mut Ui<Msg>) {}
}

fn main() -> Result<(), bevel::Error> {
    bevel::run::<App>()
}
