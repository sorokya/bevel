//! Draws the map in the Viewport with the app's own wgpu pipeline: one triangle covering
//! the view, whose fragment shader looks each pixel's tile up in a texture of tile ids and
//! draws pixel-art detail, the grid and the hover outline.

use bevel::{
    Point, ViewportCx, ViewportRenderer,
    wgpu::{self, util::DeviceExt},
};

use crate::map::{Map, Tile};

/// The size of a tile at 100 % zoom, in logical pixels.
pub const TILE: i32 = 16;

pub struct MapRenderer {
    tiles: Vec<u8>,
    width: u32,
    height: u32,
    version: u64,
    /// The top-left corner of the view in the map, in logical pixels at the current zoom.
    pub scroll: Point,
    /// 1 to 4: a tile is `TILE * zoom` logical pixels.
    pub zoom: i32,
    /// The tile under the mouse.
    pub hover: Option<(i32, i32)>,
    pub grid: bool,
    /// Seconds of animation, for the water.
    pub time: f32,
    gpu: Option<Gpu>,
}

struct Gpu {
    pipeline: wgpu::RenderPipeline,
    layout: wgpu::BindGroupLayout,
    params: wgpu::Buffer,
    /// The tile texture's bind group, and the map version and size it holds.
    tiles: Option<(wgpu::BindGroup, u64, (u32, u32))>,
}

/// The shader's uniforms; see `map.wgsl`.
#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct Params {
    /// Scroll x, y and tile size in device pixels; device pixels per logical pixel.
    view: [f32; 4],
    /// Map width and height in tiles; hovered tile (or -1).
    map: [f32; 4],
    /// Time in seconds, grid on (1) or off (0), zoom.
    misc: [f32; 4],
    colors: [[f32; 4]; 6],
    details: [[f32; 4]; 6],
}

fn rgb(color: u32) -> [f32; 4] {
    let c = |shift: u32| ((color >> shift) & 0xff) as f32 / 255.0;
    [c(16), c(8), c(0), 1.0]
}

impl MapRenderer {
    pub fn new(map: &Map) -> Self {
        let mut renderer = Self {
            tiles: Vec::new(),
            width: 0,
            height: 0,
            version: 0,
            scroll: Point::default(),
            zoom: 2,
            hover: None,
            grid: true,
            time: 0.0,
            gpu: None,
        };
        renderer.set_map(map);
        renderer
    }

    /// Shows `map`: uploaded again before the next render if it changed.
    pub fn set_map(&mut self, map: &Map) {
        self.tiles = map
            .tiles
            .iter()
            .flat_map(|tile| [*tile as u8, 0, 0, 0xff])
            .collect();
        self.width = map.width as u32;
        self.height = map.height as u32;
        // Any change counts: a new map may have the same version as the old one.
        self.version = self.version.wrapping_add(1);
    }

    fn create(cx: &ViewportCx<'_>) -> Gpu {
        let device = cx.device;
        let shader = device.create_shader_module(wgpu::include_wgsl!("map.wgsl"));
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("map"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: false },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
            ],
        });
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("map"),
            bind_group_layouts: &[Some(&layout)],
            ..Default::default()
        });
        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("map"),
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
        let params = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("map params"),
            size: std::mem::size_of::<Params>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        Gpu {
            pipeline,
            layout,
            params,
            tiles: None,
        }
    }

    /// Uploads the tile ids if the map changed since the last upload.
    fn upload(&self, gpu: &mut Gpu, cx: &ViewportCx<'_>) {
        let size = (self.width.max(1), self.height.max(1));
        if gpu
            .tiles
            .as_ref()
            .is_some_and(|(_, version, uploaded)| *version == self.version && *uploaded == size)
        {
            return;
        }
        let texture = cx.device.create_texture_with_data(
            cx.queue,
            &wgpu::TextureDescriptor {
                label: Some("map tiles"),
                size: wgpu::Extent3d {
                    width: size.0,
                    height: size.1,
                    depth_or_array_layers: 1,
                },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: wgpu::TextureFormat::Rgba8Unorm,
                usage: wgpu::TextureUsages::TEXTURE_BINDING,
                view_formats: &[],
                texture_binding_view_dimension: None,
            },
            wgpu::util::TextureDataOrder::LayerMajor,
            &self.tiles,
        );
        let bind_group = cx.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("map"),
            layout: &gpu.layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: gpu.params.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::TextureView(
                        &texture.create_view(&Default::default()),
                    ),
                },
            ],
        });
        gpu.tiles = Some((bind_group, self.version, size));
    }

    fn params(&self, scale: f32) -> Params {
        let tile = (TILE * self.zoom) as f32 * scale;
        let (hx, hy) = self
            .hover
            .map_or((-1.0, -1.0), |(x, y)| (x as f32, y as f32));
        Params {
            view: [
                self.scroll.x as f32 * scale,
                self.scroll.y as f32 * scale,
                tile,
                scale,
            ],
            map: [self.width as f32, self.height as f32, hx, hy],
            misc: [
                self.time,
                if self.grid { 1.0 } else { 0.0 },
                self.zoom as f32,
                0.0,
            ],
            colors: Tile::ALL.map(|tile| rgb(tile.color())),
            details: Tile::ALL.map(|tile| rgb(tile.detail())),
        }
    }
}

impl ViewportRenderer for MapRenderer {
    fn render(
        &mut self,
        cx: &ViewportCx<'_>,
        encoder: &mut wgpu::CommandEncoder,
        target: &wgpu::TextureView,
    ) {
        let mut gpu = self.gpu.take().unwrap_or_else(|| Self::create(cx));
        self.upload(&mut gpu, cx);
        let params = self.params(cx.scale as f32);
        cx.queue
            .write_buffer(&gpu.params, 0, bytemuck::bytes_of(&params));
        {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("map"),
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
            if let Some((bind_group, ..)) = &gpu.tiles {
                pass.set_pipeline(&gpu.pipeline);
                pass.set_bind_group(0, bind_group, &[]);
                pass.draw(0..3, 0..1);
            }
        }
        self.gpu = Some(gpu);
    }
}
