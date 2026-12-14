//! The preview page's GPU renderer: the 100% page raster uploaded once as a texture and
//! sampled over the viewport with a linear sampler, so every zoom is the true page.

use bevel::{
    Image, ViewportCx, ViewportRenderer,
    wgpu::{self, util::DeviceExt},
};

/// Draws one page image scaled to the viewport.
pub struct PageRenderer {
    image: Option<Image>,
    version: u64,
    gpu: Option<Gpu>,
}

struct Gpu {
    pipeline: wgpu::RenderPipeline,
    layout: wgpu::BindGroupLayout,
    sampler: wgpu::Sampler,
    page: Option<(wgpu::BindGroup, u64)>,
}

impl PageRenderer {
    pub fn new() -> Self {
        Self {
            image: None,
            version: 0,
            gpu: None,
        }
    }

    /// Replaces the page raster; the next render uploads it once and every later zoom
    /// samples the same texture.
    pub fn set_page(&mut self, image: Image) {
        self.image = Some(image);
        self.version = self.version.wrapping_add(1);
    }

    fn create(cx: &ViewportCx<'_>) -> Gpu {
        let device = cx.device;
        let shader = device.create_shader_module(wgpu::include_wgsl!("page.wgsl"));
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("reports page"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
            ],
        });
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("reports page"),
            bind_group_layouts: &[Some(&layout)],
            ..Default::default()
        });
        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("reports page"),
            layout: Some(&pipeline_layout),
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
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("reports page"),
            address_mode_u: wgpu::AddressMode::ClampToEdge,
            address_mode_v: wgpu::AddressMode::ClampToEdge,
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });
        Gpu {
            pipeline,
            layout,
            sampler,
            page: None,
        }
    }

    fn upload(&self, gpu: &mut Gpu, cx: &ViewportCx<'_>) {
        if gpu
            .page
            .as_ref()
            .is_some_and(|(_, version)| *version == self.version)
        {
            return;
        }
        gpu.page = None;
        let Some(image) = &self.image else {
            return;
        };
        let format = wgpu::TextureFormat::Rgba8Unorm;
        let texture = cx.device.create_texture_with_data(
            cx.queue,
            &wgpu::TextureDescriptor {
                label: Some("reports page"),
                size: wgpu::Extent3d {
                    width: image.width().max(1),
                    height: image.height().max(1),
                    depth_or_array_layers: 1,
                },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format,
                usage: wgpu::TextureUsages::TEXTURE_BINDING,
                view_formats: &[],
                texture_binding_view_dimension: None,
            },
            wgpu::util::TextureDataOrder::LayerMajor,
            image.rgba(),
        );
        let view = texture.create_view(&Default::default());
        let bind_group = cx.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("reports page"),
            layout: &gpu.layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::TextureView(&view),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::Sampler(&gpu.sampler),
                },
            ],
        });
        gpu.page = Some((bind_group, self.version));
    }
}

impl ViewportRenderer for PageRenderer {
    fn render(
        &mut self,
        cx: &ViewportCx<'_>,
        encoder: &mut wgpu::CommandEncoder,
        target: &wgpu::TextureView,
    ) {
        let mut gpu = self.gpu.take().unwrap_or_else(|| Self::create(cx));
        self.upload(&mut gpu, cx);
        {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("reports page"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: target,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color::WHITE),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                ..Default::default()
            });
            if let Some((bind_group, _)) = &gpu.page {
                pass.set_pipeline(&gpu.pipeline);
                pass.set_bind_group(0, bind_group, &[]);
                pass.draw(0..3, 0..1);
            }
        }
        self.gpu = Some(gpu);
    }
}
