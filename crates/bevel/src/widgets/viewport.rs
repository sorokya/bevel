//! `Viewport`: a widget the app renders into with its own wgpu code (DESIGN.md §6.4).

use std::{
    fmt,
    sync::atomic::{AtomicU64, Ordering},
    time::Duration,
};

use super::canvas::Input;
use crate::{
    color::Color,
    input::{GesturePhase, KeyEvent, Modifiers, MouseEvent},
    paint::PaintCx,
    widget::{
        Accessible, Base, Cursor, EventCx, PointerEvent, Role, Wants, Widget,
        common_widget_methods, sealed::WidgetImpl,
    },
};

/// What a [`Viewport`] gives its renderer: the device and queue bevel draws with, and the
/// texture's format and size.
pub struct ViewportCx<'a> {
    /// The device to create pipelines and buffers on.
    pub device: &'a wgpu::Device,
    /// The queue to upload data with.
    pub queue: &'a wgpu::Queue,
    /// The texture's format: colors are written as they are, with no sRGB conversion, like
    /// the rest of bevel's drawing.
    pub format: wgpu::TextureFormat,
    /// The texture's size in device pixels: the widget's size times the window's scale.
    pub size: (u32, u32),
    /// Device pixels per logical pixel (1 at 96 DPI, 2 on most HiDPI screens).
    pub scale: u32,
}

/// The app's rendering code for a [`Viewport`].
///
/// bevel calls [`render`](Self::render) when the viewport is shown for the first time, after
/// its size changed, and after the app changed the renderer
/// ([`Viewport::renderer_mut`]) or called [`Viewport::invalidate`]; otherwise it shows
/// what was rendered last. Each call must draw the whole texture.
pub trait ViewportRenderer: 'static {
    /// Records drawing into `target` (of `cx.format` and `cx.size`) with `encoder`. Create
    /// pipelines and buffers here on the first call, and upload data with `cx.queue`.
    fn render(
        &mut self,
        cx: &ViewportCx<'_>,
        encoder: &mut wgpu::CommandEncoder,
        target: &wgpu::TextureView,
    );
}

/// What the platform layer needs from a viewport, whatever its renderer type. Public only
/// so the sealed widget trait can name it; not reachable from outside the crate.
pub trait ViewportSlot {
    fn texture_id(&self) -> u64;
    /// Whether it must render again even if its texture is unchanged.
    fn is_dirty(&self) -> bool;
    fn render(
        &mut self,
        cx: &ViewportCx<'_>,
        encoder: &mut wgpu::CommandEncoder,
        target: &wgpu::TextureView,
    );
    fn is_animating(&self) -> bool;
}

static NEXT_TEXTURE: AtomicU64 = AtomicU64::new(1);

type FrameHandler<M> = Box<dyn Fn(Duration) -> M>;

/// A widget that shows what the app renders with wgpu: maps, previews, 3D views.
///
/// The widget owns the app's [`ViewportRenderer`] and a texture the size of the widget in
/// device pixels, and draws that texture like any other part of the window, so it is
/// clipped by scroll boxes and covered by menus and other windows. The app reaches its
/// renderer in `update` through `ui[viewport].renderer_mut()`, which also asks for a new
/// render.
///
/// Nothing is rendered continuously unless the app asks: with
/// [`animate`](Self::animate) on, bevel sends [`on_frame`](Self::on_frame)'s message before
/// each frame, at the display's rate, and renders again after it.
///
/// Mouse and key input arrive as messages, as on a [`Canvas`](crate::Canvas).
pub struct Viewport<M, R> {
    base: Base,
    renderer: R,
    texture: u64,
    dirty: bool,
    animating: bool,
    on_frame: Option<FrameHandler<M>>,
    input: Input<M>,
}

impl<M, R> fmt::Debug for Viewport<M, R> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Viewport")
            .field("bounds", &self.base.bounds)
            .field("texture", &self.texture)
            .field("animating", &self.animating)
            .finish()
    }
}

impl<M, R: ViewportRenderer> Viewport<M, R> {
    /// A 105 × 105 viewport rendered by `renderer`.
    ///
    /// # Examples
    ///
    /// ```no_run
    /// # use bevel::{wgpu, Ui, Viewport, ViewportCx, ViewportRenderer};
    /// struct Clear;
    ///
    /// impl ViewportRenderer for Clear {
    ///     fn render(
    ///         &mut self,
    ///         _cx: &ViewportCx<'_>,
    ///         _encoder: &mut wgpu::CommandEncoder,
    ///         _target: &wgpu::TextureView,
    ///     ) {
    ///     }
    /// }
    ///
    /// # fn build(ui: &mut Ui<()>) {
    /// ui.form().add(Viewport::new(Clear));
    /// # }
    /// ```
    pub fn new(renderer: R) -> Self {
        Self {
            base: Base::with_size(105, 105),
            renderer,
            texture: NEXT_TEXTURE.fetch_add(1, Ordering::Relaxed),
            dirty: true,
            animating: false,
            on_frame: None,
            input: Input::default(),
        }
    }

    common_widget_methods!();

    /// Lets the viewport take the keyboard focus, by clicking it or with Tab.
    pub fn focusable(mut self, focusable: bool) -> Self {
        self.input.focusable = focusable;
        self
    }

    /// The pointer shape shown over the viewport. Change it from `update` with
    /// [`set_cursor`](Self::set_cursor) as the active tool changes.
    pub fn cursor(mut self, cursor: Cursor) -> Self {
        self.base.cursor = Some(cursor);
        self
    }

    /// Changes the viewport's pointer shape without sending a message.
    pub fn set_cursor(&mut self, cursor: Cursor) {
        self.base.cursor = Some(cursor);
    }

    /// Sends a message for mouse input (every button, moves, the wheel), as
    /// [`Canvas::on_mouse`](crate::Canvas::on_mouse).
    pub fn on_mouse(mut self, handler: impl Fn(MouseEvent) -> Option<M> + 'static) -> Self {
        self.input.on_mouse = Some(Box::new(handler));
        self
    }

    /// Sends a message for keys while the viewport has the focus, as
    /// [`Canvas::on_key`](crate::Canvas::on_key).
    pub fn on_key(mut self, handler: impl Fn(&KeyEvent) -> Option<M> + 'static) -> Self {
        self.input.on_key = Some(Box::new(handler));
        self
    }

    /// Sends a message with the viewport's size (logical pixels) when it is first laid out
    /// and whenever the layout changes it (VCL `OnResize`), before the next frame is drawn.
    pub fn on_resize(mut self, handler: impl Fn(crate::geometry::Size) -> M + 'static) -> Self {
        self.input.on_resize = Some(Box::new(handler));
        self
    }

    /// The message sent before each animation frame, with the time since the last one.
    pub fn on_frame(mut self, handler: impl Fn(Duration) -> M + 'static) -> Self {
        self.on_frame = Some(Box::new(handler));
        self
    }

    /// Starts with the animation running: see [`set_animating`](Self::set_animating).
    pub fn animate(mut self, animate: bool) -> Self {
        self.animating = animate;
        self
    }

    /// The renderer, to read.
    pub fn renderer(&self) -> &R {
        &self.renderer
    }

    /// The renderer, to change: the viewport renders again before the next frame.
    pub fn renderer_mut(&mut self) -> &mut R {
        self.dirty = true;
        &mut self.renderer
    }

    /// Renders again before the next frame.
    pub fn invalidate(&mut self) {
        self.dirty = true;
    }

    /// Runs or stops the animation. While it runs and the viewport is shown, bevel draws
    /// its window at the display's rate, sending the [`on_frame`](Self::on_frame) message
    /// and rendering the viewport before every frame. A stopped viewport costs nothing.
    pub fn set_animating(&mut self, animating: bool) {
        self.animating = animating;
    }

    /// Whether the viewport keeps animating and rendering.
    pub fn is_animating(&self) -> bool {
        self.animating
    }
}

impl<M: 'static, R: ViewportRenderer> ViewportSlot for Viewport<M, R> {
    fn texture_id(&self) -> u64 {
        self.texture
    }

    fn is_dirty(&self) -> bool {
        self.dirty || self.animating
    }

    fn render(
        &mut self,
        cx: &ViewportCx<'_>,
        encoder: &mut wgpu::CommandEncoder,
        target: &wgpu::TextureView,
    ) {
        self.dirty = false;
        self.renderer.render(cx, encoder, target);
    }

    fn is_animating(&self) -> bool {
        self.animating
    }
}

impl<M: 'static, R: ViewportRenderer> WidgetImpl<M> for Viewport<M, R> {
    fn base(&self) -> &Base {
        &self.base
    }

    fn base_mut(&mut self) -> &mut Base {
        &mut self.base
    }

    fn accessible(&self) -> Accessible {
        Accessible {
            role: Role::Image,
            name: String::new(),
            value: None,
            checked: None,
            description: None,
        }
    }

    fn focusable(&self) -> bool {
        self.input.focusable
    }

    fn wants(&self) -> Wants {
        self.input.wants()
    }

    fn wants_all_buttons(&self) -> bool {
        self.input.on_mouse.is_some()
    }

    fn paint(&self, cx: &mut PaintCx<'_>) {
        let rect = cx.rect;
        // Black until the first render arrives.
        cx.list().fill_rect(rect, Color::rgb(0));
        cx.list().viewport(rect, self.texture);
        if self.input.focusable && cx.focused {
            cx.focus_rect(rect.inset(1));
        }
    }

    fn pointer(&mut self, event: PointerEvent, cx: &mut EventCx<'_, M>) {
        self.input.pointer(event, cx);
    }

    fn wheel(&mut self, event: crate::widget::WheelEvent, cx: &mut EventCx<'_, M>) -> bool {
        self.input.wheel(event, cx)
    }

    fn pixel_scroll(
        &mut self,
        dx: f64,
        dy: f64,
        source: crate::input::ScrollSource,
        modifiers: Modifiers,
        cx: &mut EventCx<'_, M>,
    ) -> bool {
        self.input.pixel_scroll(dx, dy, source, modifiers, cx)
    }

    fn zoom(
        &mut self,
        delta: f64,
        phase: GesturePhase,
        modifiers: Modifiers,
        cx: &mut EventCx<'_, M>,
    ) -> bool {
        self.input.zoom(delta, phase, modifiers, cx)
    }

    fn key(&mut self, event: &KeyEvent, cx: &mut EventCx<'_, M>) -> bool {
        self.input.key(event, cx)
    }

    fn reports_size(&self) -> bool {
        self.input.on_resize.is_some()
    }

    fn after_layout(&mut self, cx: &mut EventCx<'_, M>) {
        let size = self.base.size();
        self.input.after_layout(size, cx);
    }

    fn viewport(&mut self) -> Option<&mut dyn ViewportSlot> {
        Some(self)
    }

    fn frame(&mut self, since: Duration, cx: &mut EventCx<'_, M>) {
        if let Some(handler) = &self.on_frame {
            cx.emit(handler(since));
        }
    }
}

impl<M: 'static, R: ViewportRenderer> Widget<M> for Viewport<M, R> {}
