//! Browser support: mounting into the page and asynchronous GPU setup.

use std::{cell::RefCell, rc::Rc, sync::Arc};

use wasm_bindgen::JsCast;
use winit::{
    event_loop::EventLoopProxy,
    platform::web::WindowAttributesWeb,
    window::{Window, WindowAttributes, WindowId},
};

use crate::{
    Error,
    error::ErrorKind,
    render::{self, Gpu, RenderSurface},
};

/// Where the asynchronous GPU setup leaves its result for the event loop to pick up.
pub(super) type GpuSlot = Rc<RefCell<Option<(WindowId, Result<(Gpu, RenderSurface), Error>)>>>;

pub(super) fn body() -> Result<web_sys::HtmlElement, Error> {
    web_sys::window()
        .and_then(|window| window.document())
        .and_then(|document| document.body())
        .ok_or_else(|| Error::new(ErrorKind::Mount, "the page has no <body>"))
}

/// Window attributes that draw into `element` (a canvas), or into a new canvas filling it.
pub(super) fn canvas_attributes(element: &web_sys::HtmlElement) -> Result<WindowAttributes, Error> {
    let canvas = match element.clone().dyn_into::<web_sys::HtmlCanvasElement>() {
        Ok(canvas) => canvas,
        Err(element) => {
            let mount_error = |_| Error::new(ErrorKind::Mount, "couldn't create a <canvas>");
            let document = element
                .owner_document()
                .ok_or_else(|| Error::new(ErrorKind::Mount, "the element is not in a document"))?;
            let canvas = document
                .create_element("canvas")
                .map_err(mount_error)?
                .dyn_into::<web_sys::HtmlCanvasElement>()
                .map_err(|_| Error::new(ErrorKind::Mount, "couldn't create a <canvas>"))?;
            let style = canvas.style();
            for (property, value) in [
                ("display", "block"),
                ("width", "100%"),
                ("height", "100%"),
                ("outline", "none"),
            ] {
                style.set_property(property, value).map_err(mount_error)?;
            }
            element.append_child(&canvas).map_err(mount_error)?;
            canvas
        }
    };
    // The backing store is the CSS size times bevel's whole-number `ui_scale`. At 100%/200%
    // the two match and this has no effect; at fractional DPRs (125%) the browser must scale
    // the canvas up with nearest sampling, not bilinear smoothing (DESIGN.md §8).
    let _ = canvas.style().set_property("image-rendering", "pixelated");
    Ok(
        WindowAttributes::default().with_platform_attributes(Box::new(
            WindowAttributesWeb::default().with_canvas(Some(canvas)),
        )),
    )
}

/// Sets up the GPU in the background (WebGPU if the browser has it, WebGL2 otherwise), then
/// wakes the event loop.
pub(super) fn start_gpu(window: Arc<dyn Window>, slot: GpuSlot, proxy: EventLoopProxy) {
    wasm_bindgen_futures::spawn_local(async move {
        let instance = wgpu::util::new_instance_with_webgpu_detection(
            wgpu::InstanceDescriptor::new_without_display_handle_from_env(),
        )
        .await;
        let id = window.id();
        let result = render::init(instance, window, false).await;
        *slot.borrow_mut() = Some((id, result));
        proxy.wake_up();
    });
}

/// Prints Rust panics to the browser console; without this a panic only shows up as
/// "unreachable executed". Chains to any hook the app installed.
pub(super) fn install_panic_hook() {
    static ONCE: std::sync::Once = std::sync::Once::new();
    ONCE.call_once(|| {
        let previous = std::panic::take_hook();
        std::panic::set_hook(Box::new(move |info| {
            web_sys::console::error_1(&format!("bevel: {info}").into());
            previous(info);
        }));
    });
}

/// Counts presented frames in the canvas's `data-bevel-frames` attribute, so page scripts and
/// browser tests can wait for the app to have drawn.
pub(super) fn frame_presented(window: &dyn Window) {
    use winit::platform::web::WindowExtWeb;

    if let Some(canvas) = window.canvas() {
        let frames = canvas
            .get_attribute("data-bevel-frames")
            .and_then(|value| value.parse::<u64>().ok())
            .unwrap_or(0);
        let _ = canvas.set_attribute("data-bevel-frames", &(frames + 1).to_string());
    }
}

pub(super) fn report_error(error: &Error) {
    web_sys::console::error_1(&format!("bevel: {error}").into());
}

/// Copies text with the async Clipboard API. Browsers allow it during a user gesture, such
/// as the key press that asked for it.
pub(super) fn clipboard_write(text: &str) {
    let Some(window) = web_sys::window() else {
        return;
    };
    let promise = window.navigator().clipboard().write_text(text);
    wasm_bindgen_futures::spawn_local(async move {
        if let Err(error) = wasm_bindgen_futures::JsFuture::from(promise).await {
            log::warn!("couldn't copy: {error:?}");
        }
    });
}

/// Where pasted text waits for the event loop, with the widget that asked for it.
pub(super) type PasteSlot = Rc<RefCell<Option<(crate::widget::WidgetId, String)>>>;

/// Reads the clipboard's text in the background (the browser may ask the user first), then
/// wakes the event loop to deliver it.
pub(super) fn clipboard_read(
    widget: crate::widget::WidgetId,
    slot: PasteSlot,
    proxy: EventLoopProxy,
) {
    let Some(window) = web_sys::window() else {
        return;
    };
    let promise = window.navigator().clipboard().read_text();
    wasm_bindgen_futures::spawn_local(async move {
        match wasm_bindgen_futures::JsFuture::from(promise).await {
            Ok(text) => {
                if let Some(text) = text.as_string() {
                    *slot.borrow_mut() = Some((widget, text));
                    proxy.wake_up();
                }
            }
            Err(error) => log::warn!("couldn't paste: {error:?}"),
        }
    });
}
