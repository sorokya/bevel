//! Rendering (DESIGN.md §6): a backend-independent draw list and atlas, and the wgpu backend
//! that draws them.
//!
//! The backend boundary is `DrawList` + `Atlas` in, pixels out. Everything wgpu-specific lives
//! in `Gpu` and `RenderSurface`; there is no `Backend` trait until a second backend exists.

mod atlas;
mod draw;

use std::sync::Arc;

pub(crate) use atlas::{ATLAS_SIZE, Atlas};
use draw::Vertex;
pub(crate) use draw::{DrawList, TextureSource, intersect};
use winit::window::Window;

use crate::{Error, color::Color, image::Image};

/// The wgpu objects shared by every window.
pub(crate) struct Gpu {
    pub instance: wgpu::Instance,
    adapter: wgpu::Adapter,
    device: wgpu::Device,
    queue: wgpu::Queue,
    pipeline_layout: wgpu::PipelineLayout,
    shader: wgpu::ShaderModule,
    pipelines: Vec<(wgpu::TextureFormat, wgpu::RenderPipeline)>,
    globals: wgpu::Buffer,
    atlas_texture: wgpu::Texture,
    bind_group: wgpu::BindGroup,
    bind_group_layout: wgpu::BindGroupLayout,
    sampler: wgpu::Sampler,
    /// The active theme's atlas, if one is uploaded. Classic has none. Kept alive so the
    /// bind group's view stays valid; replacing it frees the old texture.
    #[allow(dead_code)]
    theme_texture: Option<wgpu::Texture>,
    theme_bind_group: Option<wgpu::BindGroup>,
    vertex_buffer: Option<wgpu::Buffer>,
    index_buffer: Option<wgpu::Buffer>,
    /// Each viewport's render target, by the viewport's texture id.
    viewports: std::collections::HashMap<u64, ViewportTarget>,
    /// Whether this GPU's driver calls take the process-wide headless lock. Only the test
    /// harness's offscreen GPUs do; windowed apps never take it.
    #[cfg(not(target_arch = "wasm32"))]
    serialized: bool,
    /// Acquired by `Drop` so every wgpu field above drops while the lock is held; it must
    /// stay the last field so it is released after the device and its resources are gone.
    #[cfg(not(target_arch = "wasm32"))]
    drop_lock: Option<GpuLock>,
}

/// The texture a viewport renders into, and the bind group bevel draws it with.
struct ViewportTarget {
    size: (u32, u32),
    view: wgpu::TextureView,
    bind_group: wgpu::BindGroup,
}

/// The format of the textures viewports render into: like bevel's own target, colors are
/// written as they are (no sRGB conversion).
pub(crate) const VIEWPORT_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8Unorm;

/// A window's swap chain.
pub(crate) struct RenderSurface {
    surface: wgpu::Surface<'static>,
    config: wgpu::SurfaceConfiguration,
    /// The non-sRGB format we render with, so colors are written unchanged.
    view_format: wgpu::TextureFormat,
    /// False until the window has a non-zero size (in the browser the canvas can start at
    /// 0×0); frames are skipped until then.
    configured: bool,
    /// Whether the surface can show pixels outside a frame's rounded corners (the surface's
    /// composite alpha mode is not `Opaque`). Native framed windows ask for this; virtual
    /// desktops, popups and the browser stay opaque.
    transparent: bool,
}

impl RenderSurface {
    /// Whether the surface has a non-zero size and was configured at least once.
    #[cfg_attr(not(target_arch = "wasm32"), allow(dead_code))]
    pub(crate) fn is_configured(&self) -> bool {
        self.configured
    }

    /// Whether outside-frame pixels are transparent. The frame clear uses alpha 0 only then;
    /// otherwise it fills them with the window's border colour.
    pub(crate) fn transparent(&self) -> bool {
        self.transparent
    }
}

/// What happened when a frame was requested.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum FrameResult {
    Presented,
    /// Nothing was drawn this time; ask for another redraw.
    Retry,
    /// Nothing was drawn and there is no point retrying now (occluded, zero-sized, ...).
    Skipped,
}

/// The wgpu backends to try, in order. wgpu initializes every backend an instance includes
/// when the instance is created, which costs startup time (about 270 ms on a Windows laptop with
/// Vulkan, DX12 and GL drivers, docs/measurements.md), so try the platform's native API alone
/// first and the rest only if it finds no adapter. `WGPU_BACKEND` overrides this.
#[cfg(not(target_arch = "wasm32"))]
pub(crate) fn backend_attempts() -> Vec<wgpu::Backends> {
    if let Some(backends) = wgpu::Backends::from_env() {
        return vec![backends];
    }
    let native = if cfg!(windows) {
        wgpu::Backends::DX12
    } else if cfg!(target_vendor = "apple") {
        wgpu::Backends::METAL
    } else {
        wgpu::Backends::VULKAN
    };
    vec![
        native,
        wgpu::Backends::all() - native - wgpu::Backends::BROWSER_WEBGPU,
    ]
}

/// Creates the GPU context using the first window's surface, so the adapter is guaranteed to be
/// able to present to it (required for WebGL).
///
/// `transparent` asks for an alpha-capable surface (native framed windows; see
/// [`Gpu::configure_surface`]).
pub(crate) async fn init(
    instance: wgpu::Instance,
    window: Arc<dyn Window>,
    transparent: bool,
) -> Result<(Gpu, RenderSurface), Error> {
    let size = {
        #[cfg(target_arch = "wasm32")]
        {
            crate::platform::web_surface_size(&window).unwrap_or_else(|| window.surface_size())
        }
        #[cfg(not(target_arch = "wasm32"))]
        {
            window.surface_size()
        }
    };
    let surface = instance.create_surface(window)?;
    let adapter = instance
        .request_adapter(&wgpu::RequestAdapterOptions {
            power_preference: wgpu::PowerPreference::LowPower,
            force_fallback_adapter: false,
            compatible_surface: Some(&surface),
            ..Default::default()
        })
        .await?;
    log::info!("using {:?}", adapter.get_info());
    let (device, queue) = adapter
        .request_device(&wgpu::DeviceDescriptor {
            label: Some("bevel"),
            required_limits: wgpu::Limits::downlevel_webgl2_defaults()
                .using_resolution(adapter.limits()),
            memory_hints: wgpu::MemoryHints::MemoryUsage,
            ..Default::default()
        })
        .await?;
    let gpu = Gpu::new(instance, adapter, device, queue, false);
    let surface = gpu.configure_surface(surface, size.width, size.height, transparent)?;
    Ok((gpu, surface))
}

/// Serializes calls into a headless test GPU's driver on desktop. Tests run in parallel with
/// separate devices, but Mesa's software drivers are not safe to drive from several threads
/// at once: the GL driver crashes during parallel initialization, and lavapipe's Vulkan/LLVM
/// work races the same way. This is the likely cause of the Ubuntu CI job's SIGSEGV on
/// GitHub (29 December 2026), though it was not reproduced locally. Windowed GPUs never take
/// this lock. It is reentrant per thread so a frame can call the `Gpu` methods it owns and a
/// test may hold several harnesses at once without deadlocking.
#[cfg(not(target_arch = "wasm32"))]
static GPU_MUTEX: std::sync::Mutex<()> = std::sync::Mutex::new(());

#[cfg(not(target_arch = "wasm32"))]
thread_local! {
    static GPU_LOCK_DEPTH: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
    static GPU_LOCK_GUARD: std::cell::RefCell<Option<std::sync::MutexGuard<'static, ()>>> =
        const { std::cell::RefCell::new(None) };
}

/// A guard for [`lock_gpu`]; dropping the outermost guard on a thread releases the lock.
pub(crate) struct GpuLock {
    /// The lock state is thread-local, so the guard must stay on its thread.
    _not_send: std::marker::PhantomData<*const ()>,
}

impl Drop for GpuLock {
    fn drop(&mut self) {
        #[cfg(not(target_arch = "wasm32"))]
        GPU_LOCK_DEPTH.with(|depth| {
            let current = depth.get();
            if current <= 1 {
                depth.set(0);
                drop(GPU_LOCK_GUARD.with(|guard| guard.borrow_mut().take()));
            } else {
                depth.set(current - 1);
            }
        });
    }
}

/// Acquires the process-wide GPU lock, reentrantly for the current thread.
#[cfg(not(target_arch = "wasm32"))]
pub(crate) fn lock_gpu() -> GpuLock {
    #[cfg(not(target_arch = "wasm32"))]
    GPU_LOCK_DEPTH.with(|depth| {
        let current = depth.get();
        if current == 0 {
            let guard = GPU_MUTEX
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner());
            GPU_LOCK_GUARD.with(|slot| *slot.borrow_mut() = Some(guard));
        }
        depth.set(current + 1);
    });
    GpuLock {
        _not_send: std::marker::PhantomData,
    }
}

/// Creates a GPU context with no window, for offscreen rendering in tests. Falls back to a
/// software adapter (WARP, lavapipe, llvmpipe) when there is no usable GPU.
#[cfg(not(target_arch = "wasm32"))]
pub(crate) fn init_headless() -> Result<Gpu, Error> {
    let _gpu = lock_gpu();
    // Native backend first, as for windows: besides being faster, this keeps tests running in
    // parallel from initializing Mesa's GL driver on several threads at once, which crashes.
    let mut found = None;
    for backends in backend_attempts() {
        let mut descriptor = wgpu::InstanceDescriptor::new_without_display_handle_from_env();
        descriptor.backends = backends;
        let instance = wgpu::Instance::new(descriptor);
        let request = |force_fallback_adapter| {
            pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
                power_preference: wgpu::PowerPreference::LowPower,
                force_fallback_adapter,
                compatible_surface: None,
                ..Default::default()
            }))
        };
        let adapter = request(false).or_else(|_| request(true));
        let done = adapter.is_ok();
        found = Some((instance, adapter));
        if done {
            break;
        }
    }
    let (instance, adapter) = found.expect("at least one attempt");
    let adapter = adapter?;
    log::debug!("headless: using {:?}", adapter.get_info());
    let (device, queue) = pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor {
        label: Some("bevel headless"),
        required_limits:
            wgpu::Limits::downlevel_webgl2_defaults().using_resolution(adapter.limits()),
        memory_hints: wgpu::MemoryHints::MemoryUsage,
        ..Default::default()
    }))?;
    Ok(Gpu::new(instance, adapter, device, queue, true))
}

#[cfg(not(target_arch = "wasm32"))]
impl Drop for Gpu {
    fn drop(&mut self) {
        if self.serialized {
            self.drop_lock = Some(lock_gpu());
        }
    }
}

impl Gpu {
    fn new(
        instance: wgpu::Instance,
        adapter: wgpu::Adapter,
        device: wgpu::Device,
        queue: wgpu::Queue,
        serialized: bool,
    ) -> Self {
        #[cfg(target_arch = "wasm32")]
        let _ = serialized;
        let shader = device.create_shader_module(wgpu::include_wgsl!("shader.wgsl"));
        let bind_group_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("bevel"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::VERTEX,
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
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 2,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
            ],
        });
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("bevel"),
            bind_group_layouts: &[Some(&bind_group_layout)],
            ..Default::default()
        });
        let globals = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("bevel globals"),
            size: 16,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let atlas_texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("bevel atlas"),
            size: wgpu::Extent3d {
                width: atlas::ATLAS_SIZE,
                height: atlas::ATLAS_SIZE,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba8Unorm,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
            texture_binding_view_dimension: None,
        });
        // Nearest sampling: pixel art and text stay crisp at whole-number scales.
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("bevel atlas"),
            ..Default::default()
        });
        let bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("bevel"),
            layout: &bind_group_layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: globals.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::TextureView(
                        &atlas_texture.create_view(&Default::default()),
                    ),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: wgpu::BindingResource::Sampler(&sampler),
                },
            ],
        });
        Self {
            instance,
            adapter,
            device,
            queue,
            pipeline_layout,
            shader,
            pipelines: Vec::new(),
            globals,
            atlas_texture,
            bind_group,
            bind_group_layout,
            sampler,
            theme_texture: None,
            theme_bind_group: None,
            vertex_buffer: None,
            index_buffer: None,
            viewports: std::collections::HashMap::new(),
            #[cfg(not(target_arch = "wasm32"))]
            serialized,
            #[cfg(not(target_arch = "wasm32"))]
            drop_lock: None,
        }
    }

    /// Takes the headless GPU lock when this is an offscreen test GPU; a windowed GPU
    /// returns `None` and runs unlocked.
    pub(crate) fn lock(&self) -> Option<GpuLock> {
        #[cfg(not(target_arch = "wasm32"))]
        {
            self.serialized.then(lock_gpu)
        }
        #[cfg(target_arch = "wasm32")]
        {
            None
        }
    }

    pub fn device(&self) -> &wgpu::Device {
        &self.device
    }

    pub fn queue(&self) -> &wgpu::Queue {
        &self.queue
    }

    /// Uploads `image` as the active theme's atlas, replacing (and so freeing) the previous
    /// theme texture and bind group.
    ///
    /// The image is the recolored atlas for the active scheme (M4 item 5); the platform layer
    /// only calls this when the theme texture changed, so idle frames upload nothing. The
    /// texture has the same format, sampler and bind group layout as the glyph atlas, so the
    /// pipeline and WebGL2 bindings are unchanged: only the bound texture differs.
    pub fn set_theme(&mut self, image: &Image) {
        let _gpu = self.lock();
        let (width, height) = (image.width().max(1), image.height().max(1));
        let texture = self.device.create_texture(&wgpu::TextureDescriptor {
            label: Some("bevel theme"),
            size: wgpu::Extent3d {
                width,
                height,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba8Unorm,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
            texture_binding_view_dimension: None,
        });
        self.queue.write_texture(
            wgpu::TexelCopyTextureInfo {
                texture: &texture,
                mip_level: 0,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            image.rgba(),
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(image.width() * 4),
                rows_per_image: None,
            },
            wgpu::Extent3d {
                width: image.width(),
                height: image.height(),
                depth_or_array_layers: 1,
            },
        );
        let view = texture.create_view(&Default::default());
        let bind_group = self.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("bevel theme"),
            layout: &self.bind_group_layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: self.globals.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::TextureView(&view),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: wgpu::BindingResource::Sampler(&self.sampler),
                },
            ],
        });
        self.theme_texture = Some(texture);
        self.theme_bind_group = Some(bind_group);
    }

    /// Frees the theme texture: the active theme has no atlas (Classic).
    pub fn clear_theme(&mut self) {
        let _gpu = self.lock();
        self.theme_texture = None;
        self.theme_bind_group = None;
    }

    /// Viewport `id`'s render target at `size` (device pixels), made or remade as needed.
    /// The flag says it is new: whatever it held is gone.
    pub fn viewport_target(&mut self, id: u64, size: (u32, u32)) -> (wgpu::TextureView, bool) {
        let _gpu = self.lock();
        if let Some(target) = self.viewports.get(&id)
            && target.size == size
        {
            return (target.view.clone(), false);
        }
        let texture = self.device.create_texture(&wgpu::TextureDescriptor {
            label: Some("bevel viewport"),
            size: wgpu::Extent3d {
                width: size.0.max(1),
                height: size.1.max(1),
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: VIEWPORT_FORMAT,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT
                | wgpu::TextureUsages::TEXTURE_BINDING
                | wgpu::TextureUsages::COPY_DST
                | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[],
            texture_binding_view_dimension: None,
        });
        let view = texture.create_view(&Default::default());
        let bind_group = self.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("bevel viewport"),
            layout: &self.bind_group_layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: self.globals.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::TextureView(&view),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: wgpu::BindingResource::Sampler(&self.sampler),
                },
            ],
        });
        self.viewports.insert(
            id,
            ViewportTarget {
                size,
                view: view.clone(),
                bind_group,
            },
        );
        (view, true)
    }

    /// Frees the render targets of viewports for which `live` is false.
    pub fn retain_viewports(&mut self, live: impl Fn(u64) -> bool) {
        let _gpu = self.lock();
        self.viewports.retain(|id, _| live(*id));
    }

    /// Creates a surface for another window.
    pub fn create_surface(
        &self,
        window: Arc<dyn Window>,
        transparent: bool,
    ) -> Result<RenderSurface, Error> {
        let size = window.surface_size();
        let surface = self.instance.create_surface(window)?;
        self.configure_surface(surface, size.width, size.height, transparent)
    }

    /// Configures a surface. `transparent` prefers premultiplied alpha (then postmultiplied)
    /// when the compositor offers it, so pixels outside a rounded frame stay transparent;
    /// platforms without an alpha mode fall back to opaque and the frame clear fills those
    /// pixels with the border colour.
    fn configure_surface(
        &self,
        surface: wgpu::Surface<'static>,
        width: u32,
        height: u32,
        transparent: bool,
    ) -> Result<RenderSurface, Error> {
        let caps = surface.get_capabilities(&self.adapter);
        let format = caps
            .formats
            .iter()
            .copied()
            .find(|format| format.remove_srgb_suffix() == *format)
            .or_else(|| caps.formats.first().copied())
            .ok_or_else(Error::incompatible_surface)?;
        let view_format = format.remove_srgb_suffix();
        let mut config = surface
            .get_default_config(&self.adapter, width.max(1), height.max(1))
            .ok_or_else(Error::incompatible_surface)?;
        config.format = format;
        config.present_mode = wgpu::PresentMode::AutoVsync;
        let alpha_mode = if transparent {
            alpha_mode(&caps.alpha_modes)
        } else {
            wgpu::CompositeAlphaMode::Opaque
        };
        config.alpha_mode = alpha_mode;
        if view_format != format {
            config.view_formats = vec![view_format];
        }
        let configured = width > 0 && height > 0;
        let surface = RenderSurface {
            surface,
            config,
            view_format,
            configured,
            transparent: alpha_mode != wgpu::CompositeAlphaMode::Opaque,
        };
        if configured {
            surface.surface.configure(&self.device, &surface.config);
        }
        Ok(surface)
    }

    pub fn resize(&self, target: &mut RenderSurface, width: u32, height: u32) {
        let _gpu = self.lock();
        if width == 0 || height == 0 {
            return;
        }
        if !target.configured || (target.config.width, target.config.height) != (width, height) {
            target.config.width = width;
            target.config.height = height;
            target.surface.configure(&self.device, &target.config);
            target.configured = true;
        }
    }

    /// Draws `list` into `target`. `clear` fills anything the list doesn't cover.
    /// `pre_present` runs right before the frame is handed to the compositor.
    pub fn render(
        &mut self,
        target: &mut RenderSurface,
        list: &DrawList,
        atlas: &mut Atlas,
        clear: Color,
        pre_present: impl FnOnce(),
    ) -> FrameResult {
        let _gpu = self.lock();
        if !target.configured {
            return FrameResult::Skipped;
        }
        let frame = match target.surface.get_current_texture() {
            wgpu::CurrentSurfaceTexture::Success(frame) => frame,
            wgpu::CurrentSurfaceTexture::Suboptimal(frame) => {
                // Present this one and reconfigure before the next.
                target.surface.configure(&self.device, &target.config);
                frame
            }
            wgpu::CurrentSurfaceTexture::Outdated | wgpu::CurrentSurfaceTexture::Lost => {
                target.surface.configure(&self.device, &target.config);
                return FrameResult::Retry;
            }
            wgpu::CurrentSurfaceTexture::Timeout | wgpu::CurrentSurfaceTexture::Occluded => {
                return FrameResult::Skipped;
            }
            wgpu::CurrentSurfaceTexture::Validation => {
                log::error!("surface validation error");
                return FrameResult::Skipped;
            }
        };

        let view = frame.texture.create_view(&wgpu::TextureViewDescriptor {
            format: Some(target.view_format),
            ..Default::default()
        });
        let size = (target.config.width, target.config.height);
        let encoder = self.encode(list, atlas, &view, target.view_format, size, clear);
        self.queue.submit([encoder.finish()]);
        pre_present();
        self.queue.present(frame);
        FrameResult::Presented
    }

    /// Uploads atlas changes, then records drawing `list` into `view` (of `format` and `size`)
    /// after clearing it to `clear`.
    fn encode(
        &mut self,
        list: &DrawList,
        atlas: &mut Atlas,
        view: &wgpu::TextureView,
        format: wgpu::TextureFormat,
        (width, height): (u32, u32),
        clear: Color,
    ) -> wgpu::CommandEncoder {
        let _gpu = self.lock();
        if let Some((dirty, pixels)) = atlas.take_dirty() {
            let row = atlas::ATLAS_SIZE * 4;
            self.queue.write_texture(
                wgpu::TexelCopyTextureInfo {
                    texture: &self.atlas_texture,
                    mip_level: 0,
                    origin: wgpu::Origin3d {
                        x: dirty.x as u32,
                        y: dirty.y as u32,
                        z: 0,
                    },
                    aspect: wgpu::TextureAspect::All,
                },
                pixels,
                wgpu::TexelCopyBufferLayout {
                    offset: u64::from(dirty.y as u32 * row + dirty.x as u32 * 4),
                    bytes_per_row: Some(row),
                    rows_per_image: None,
                },
                wgpu::Extent3d {
                    width: dirty.width as u32,
                    height: dirty.height as u32,
                    depth_or_array_layers: 1,
                },
            );
        }

        let viewport = [width as f32, height as f32, 0.0, 0.0];
        self.queue
            .write_buffer(&self.globals, 0, bytemuck::cast_slice(&viewport));
        let has_geometry = !list.indices.is_empty();
        if has_geometry {
            write_growing(
                &self.device,
                &self.queue,
                &mut self.vertex_buffer,
                wgpu::BufferUsages::VERTEX,
                bytemuck::cast_slice(&list.vertices),
            );
            write_growing(
                &self.device,
                &self.queue,
                &mut self.index_buffer,
                wgpu::BufferUsages::INDEX,
                bytemuck::cast_slice(&list.indices),
            );
        }
        let pipeline = self.pipeline(format);

        let mut encoder = self
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("bevel"),
            });
        {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("bevel"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color {
                            r: f64::from(clear.r) / 255.0,
                            g: f64::from(clear.g) / 255.0,
                            b: f64::from(clear.b) / 255.0,
                            a: f64::from(clear.a) / 255.0,
                        }),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                ..Default::default()
            });
            if let (true, Some(vertices), Some(indices)) =
                (has_geometry, &self.vertex_buffer, &self.index_buffer)
            {
                pass.set_pipeline(&pipeline);
                pass.set_bind_group(0, &self.bind_group, &[]);
                pass.set_vertex_buffer(0, vertices.slice(..));
                pass.set_index_buffer(indices.slice(..), wgpu::IndexFormat::Uint32);
                for batch in list.batches() {
                    let bind_group = match batch.texture {
                        TextureSource::Atlas => &self.bind_group,
                        TextureSource::Theme => match &self.theme_bind_group {
                            Some(bind_group) => bind_group,
                            // No theme texture uploaded: leave its area as it is.
                            None => continue,
                        },
                        TextureSource::Viewport(id) => match self.viewports.get(&id) {
                            Some(target) => &target.bind_group,
                            // Not rendered yet: leave its area as it is.
                            None => continue,
                        },
                    };
                    pass.set_bind_group(0, bind_group, &[]);
                    let (x, y, w, h) = match batch.clip {
                        None => (0, 0, width, height),
                        Some(clip) => {
                            let x = clip.x.clamp(0, width as i32);
                            let y = clip.y.clamp(0, height as i32);
                            let right = clip.right().clamp(x, width as i32);
                            let bottom = clip.bottom().clamp(y, height as i32);
                            (x as u32, y as u32, (right - x) as u32, (bottom - y) as u32)
                        }
                    };
                    if w == 0 || h == 0 {
                        continue;
                    }
                    pass.set_scissor_rect(x, y, w, h);
                    pass.draw_indexed(batch.indices.clone(), 0, 0..1);
                }
                // wgpu's WebGL backend presents with a framebuffer blit that honors the last
                // scissor rect, so leave it covering the whole target.
                pass.set_scissor_rect(0, 0, width, height);
            }
        }
        encoder
    }

    /// Draws `list` offscreen and returns the pixels as tightly packed RGBA rows.
    #[cfg(not(target_arch = "wasm32"))]
    pub fn capture(
        &mut self,
        list: &DrawList,
        atlas: &mut Atlas,
        (width, height): (u32, u32),
        clear: Color,
    ) -> Vec<u8> {
        let _gpu = self.lock();
        let format = wgpu::TextureFormat::Rgba8Unorm;
        let extent = wgpu::Extent3d {
            width: width.max(1),
            height: height.max(1),
            depth_or_array_layers: 1,
        };
        let texture = self.device.create_texture(&wgpu::TextureDescriptor {
            label: Some("bevel capture"),
            size: extent,
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[],
            texture_binding_view_dimension: None,
        });
        let view = texture.create_view(&Default::default());
        let mut encoder = self.encode(
            list,
            atlas,
            &view,
            format,
            (extent.width, extent.height),
            clear,
        );

        let row = extent.width * 4;
        let padded_row =
            row.div_ceil(wgpu::COPY_BYTES_PER_ROW_ALIGNMENT) * wgpu::COPY_BYTES_PER_ROW_ALIGNMENT;
        let buffer = self.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("bevel capture"),
            size: u64::from(padded_row * extent.height),
            usage: wgpu::BufferUsages::MAP_READ | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        encoder.copy_texture_to_buffer(
            wgpu::TexelCopyTextureInfo {
                texture: &texture,
                mip_level: 0,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            wgpu::TexelCopyBufferInfo {
                buffer: &buffer,
                layout: wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(padded_row),
                    rows_per_image: None,
                },
            },
            extent,
        );
        self.queue.submit([encoder.finish()]);
        buffer.map_async(wgpu::MapMode::Read, .., |_| {});
        if let Err(error) = self.device.poll(wgpu::PollType::wait_indefinitely()) {
            log::error!("capture failed: {error}");
            return Vec::new();
        }
        let Ok(mapped) = buffer.get_mapped_range(..) else {
            log::error!("capture failed: buffer not mapped");
            return Vec::new();
        };
        mapped
            .chunks(padded_row as usize)
            .flat_map(|padded| &padded[..row as usize])
            .copied()
            .collect()
    }

    /// Returns the pipeline for `format`, creating it on first use.
    fn pipeline(&mut self, format: wgpu::TextureFormat) -> wgpu::RenderPipeline {
        let _gpu = self.lock();
        if let Some((_, pipeline)) = self.pipelines.iter().find(|(f, _)| *f == format) {
            return pipeline.clone();
        }
        let pipeline = self
            .device
            .create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some("bevel quads"),
                layout: Some(&self.pipeline_layout),
                vertex: wgpu::VertexState {
                    module: &self.shader,
                    entry_point: Some("vs_main"),
                    compilation_options: Default::default(),
                    buffers: &[Some(wgpu::VertexBufferLayout {
                        array_stride: std::mem::size_of::<Vertex>() as u64,
                        step_mode: wgpu::VertexStepMode::Vertex,
                        attributes: &wgpu::vertex_attr_array![
                            0 => Float32x2,
                            1 => Float32x2,
                            2 => Unorm8x4
                        ],
                    })],
                },
                fragment: Some(wgpu::FragmentState {
                    module: &self.shader,
                    entry_point: Some("fs_main"),
                    compilation_options: Default::default(),
                    targets: &[Some(wgpu::ColorTargetState {
                        format,
                        blend: Some(wgpu::BlendState::ALPHA_BLENDING),
                        write_mask: wgpu::ColorWrites::ALL,
                    })],
                }),
                primitive: wgpu::PrimitiveState::default(),
                depth_stencil: None,
                multisample: wgpu::MultisampleState::default(),
                multiview_mask: None,
                cache: None,
            });
        self.pipelines.push((format, pipeline.clone()));
        pipeline
    }
}

/// Picks a compositor alpha mode for a transparent window: premultiplied alpha is what the
/// shader's source-over blending produces, postmultiplied is the next best, and opaque is the
/// fallback when the platform offers neither.
fn alpha_mode(modes: &[wgpu::CompositeAlphaMode]) -> wgpu::CompositeAlphaMode {
    use wgpu::CompositeAlphaMode;
    if modes.contains(&CompositeAlphaMode::PreMultiplied) {
        CompositeAlphaMode::PreMultiplied
    } else if modes.contains(&CompositeAlphaMode::PostMultiplied) {
        CompositeAlphaMode::PostMultiplied
    } else {
        CompositeAlphaMode::Opaque
    }
}

/// Uploads `data` into `buffer`, replacing it with a larger one (next power of two) if needed.
fn write_growing(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    buffer: &mut Option<wgpu::Buffer>,
    usage: wgpu::BufferUsages,
    data: &[u8],
) {
    let needed = (data.len() as u64).next_power_of_two().max(256);
    if buffer.as_ref().is_none_or(|b| b.size() < data.len() as u64) {
        *buffer = Some(device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("bevel geometry"),
            size: needed,
            usage: usage | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        }));
    }
    if let Some(buffer) = buffer {
        queue.write_buffer(buffer, 0, data);
    }
}

#[cfg(test)]
mod tests {
    use super::alpha_mode;
    use wgpu::CompositeAlphaMode;

    #[test]
    fn transparent_surfaces_prefer_premultiplied_alpha() {
        assert_eq!(
            alpha_mode(&[
                CompositeAlphaMode::Opaque,
                CompositeAlphaMode::PreMultiplied,
                CompositeAlphaMode::PostMultiplied,
            ]),
            CompositeAlphaMode::PreMultiplied
        );
        assert_eq!(
            alpha_mode(&[
                CompositeAlphaMode::Opaque,
                CompositeAlphaMode::PostMultiplied
            ]),
            CompositeAlphaMode::PostMultiplied
        );
        assert_eq!(
            alpha_mode(&[CompositeAlphaMode::Opaque]),
            CompositeAlphaMode::Opaque
        );
    }
}
