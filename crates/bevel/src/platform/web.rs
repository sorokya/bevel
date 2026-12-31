//! Browser support: mounting into the page and asynchronous GPU setup.

use std::{
    cell::{Cell, RefCell},
    rc::Rc,
    sync::Arc,
};

use wasm_bindgen::{JsCast, JsValue};
use winit::{
    event::Ime,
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
    let document = web_sys::window()
        .and_then(|window| window.document())
        .ok_or_else(|| Error::new(ErrorKind::Mount, "the page has no <body>"))?;
    // A page can give the app a mount point with `id="app"`; otherwise fill the body as
    // before. This lets an example be embedded in a page without a wasm-only `main`.
    if let Some(element) = document
        .get_element_by_id("app")
        .and_then(|element| element.dyn_into::<web_sys::HtmlElement>().ok())
    {
        return Ok(element);
    }
    document
        .body()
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

/// Tracks whether the program (the canvas or its hidden IME textarea) has keyboard focus and
/// lets the page scroll when the pointer wheel turns over an unfocused program.
///
/// winit calls `preventDefault` on every canvas event while its `prevent_default` setting is
/// on, including wheel turns before the user has clicked the program. In an embedded page the
/// page owns the wheel until the program has focus. A document capture listener stops the
/// unfocused wheel before it reaches winit's canvas listener, without cancelling the browser's
/// own scroll; once focused, winit keeps the wheel in the program.
pub(super) fn install_web_focus(canvas: &web_sys::HtmlCanvasElement) -> Rc<Cell<bool>> {
    use wasm_bindgen::closure::Closure;

    let focused = Rc::new(Cell::new(false));
    if let Some(document) = canvas.owner_document()
        && let Some(active) = document.active_element()
    {
        focused.set(js_sys::Object::is(active.as_ref(), canvas.as_ref()));
    }

    let target: &web_sys::EventTarget = canvas.unchecked_ref();

    let flag = focused.clone();
    let focus = Closure::<dyn FnMut(web_sys::Event)>::new(move |_event: web_sys::Event| {
        flag.set(true);
    });
    let _ = target.add_event_listener_with_callback("focus", focus.as_ref().unchecked_ref());
    focus.forget();

    let flag = focused.clone();
    let blur = Closure::<dyn FnMut(web_sys::Event)>::new(move |_event: web_sys::Event| {
        flag.set(false);
    });
    let _ = target.add_event_listener_with_callback("blur", blur.as_ref().unchecked_ref());
    blur.forget();

    // With the canvas unfocused, a wheel over it belongs to the page: stop it before it
    // reaches winit's canvas listener, so the page scrolls and the program stays put. The
    // listener is on the document capture phase so it runs before the target listeners.
    let flag = focused.clone();
    let canvas_target = canvas.clone();
    let stop = Closure::<dyn FnMut(web_sys::Event)>::new(move |event: web_sys::Event| {
        if flag.get() {
            return;
        }
        let target = event.target();
        let canvas_js: &JsValue = canvas_target.unchecked_ref();
        if target
            .as_ref()
            .is_some_and(|target| js_sys::Object::is(target, canvas_js))
        {
            event.stop_propagation();
        }
    });
    if let Some(document) = canvas.owner_document() {
        let _ = document.add_event_listener_with_callback_and_bool(
            "wheel",
            stop.as_ref().unchecked_ref(),
            true,
        );
        stop.forget();
    }

    focused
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

/// Where dropped files wait for the event loop: the drop point in the canvas's CSS pixels,
/// and the files with their bytes.
pub(super) type FileDropSlot =
    Rc<RefCell<Option<(crate::geometry::Point, Vec<crate::DroppedFile>)>>>;

/// Accepts HTML5 file drops on the canvas. `dragover` must be canceled for `drop` to fire;
/// `drop` reads each file's bytes asynchronously and wakes the event loop.
pub(super) fn install_file_drop(
    canvas: &web_sys::HtmlCanvasElement,
    slot: FileDropSlot,
    proxy: EventLoopProxy,
) {
    use wasm_bindgen::{JsCast, closure::Closure};

    let target: &web_sys::EventTarget = canvas.unchecked_ref();
    let over = Closure::<dyn FnMut(web_sys::DragEvent)>::new(move |event: web_sys::DragEvent| {
        event.prevent_default();
        if let Some(transfer) = event.data_transfer() {
            transfer.set_drop_effect("copy");
        }
    });
    let _ = target.add_event_listener_with_callback("dragover", over.as_ref().unchecked_ref());
    over.forget();

    let drop = Closure::<dyn FnMut(web_sys::DragEvent)>::new(move |event: web_sys::DragEvent| {
        event.prevent_default();
        let point = event
            .dyn_ref::<web_sys::MouseEvent>()
            .map_or(crate::geometry::Point::default(), |mouse| {
                crate::geometry::Point::new(mouse.offset_x(), mouse.offset_y())
            });
        let Some(files) = event.data_transfer().and_then(|transfer| transfer.files()) else {
            return;
        };
        let slot = slot.clone();
        let proxy = proxy.clone();
        wasm_bindgen_futures::spawn_local(async move {
            let mut dropped = Vec::new();
            for index in 0..files.length() {
                let Some(file) = files.get(index) else {
                    continue;
                };
                let name = file.name();
                let blob: web_sys::Blob = file.unchecked_into();
                let promise = web_sys::Blob::array_buffer(&blob);
                match wasm_bindgen_futures::JsFuture::from(promise).await {
                    Ok(buffer) => {
                        let bytes = js_sys::Uint8Array::new(&buffer).to_vec();
                        dropped.push(crate::DroppedFile::from_bytes(name, bytes));
                    }
                    Err(error) => log::warn!("couldn't read a dropped file: {error:?}"),
                }
            }
            *slot.borrow_mut() = Some((point, dropped));
            proxy.wake_up();
        });
    });
    let _ = target.add_event_listener_with_callback("drop", drop.as_ref().unchecked_ref());
    drop.forget();
}

/// Where the browser's lock state waits for the event loop: Caps Lock, Num Lock and Scroll
/// Lock, from `KeyboardEvent.getModifierState`.
pub(super) type LockKeysSlot = Rc<RefCell<Option<(bool, bool, bool)>>>;

/// Where page-mode wheel events wait for the event loop: winit ignores DOM_DELTA_PAGE, so
/// bevel translates it to lines itself. `(horizontal, vertical)` in winit's sign convention.
pub(super) type PageWheelSlot = Rc<RefCell<Option<(f64, f64)>>>;

/// Translates DOM_DELTA_PAGE wheel events (which winit drops) into line deltas. One page is
/// the canvas's visible height in 13 px lines.
pub(super) fn install_page_wheel(
    canvas: &web_sys::HtmlCanvasElement,
    slot: PageWheelSlot,
    proxy: EventLoopProxy,
) {
    use wasm_bindgen::{JsCast, closure::Closure};

    let canvas = canvas.clone();
    let target_canvas = canvas.clone();
    let target: &web_sys::EventTarget = target_canvas.unchecked_ref();
    let wheel =
        Closure::<dyn FnMut(web_sys::WheelEvent)>::new(move |event: web_sys::WheelEvent| {
            if event.delta_mode() != web_sys::WheelEvent::DOM_DELTA_PAGE {
                return;
            }
            let page_lines = (canvas.client_height() as f64 / 13.0).max(1.0);
            *slot.borrow_mut() =
                Some((-event.delta_x() * page_lines, -event.delta_y() * page_lines));
            proxy.wake_up();
        });
    let _ = target.add_event_listener_with_callback("wheel", wheel.as_ref().unchecked_ref());
    wheel.forget();
}

/// Reads the lock keys from every key press. The browser is the one platform that reports
/// them exactly.
pub(super) fn install_lock_keys(
    canvas: &web_sys::HtmlCanvasElement,
    slot: LockKeysSlot,
    proxy: EventLoopProxy,
) {
    use wasm_bindgen::{JsCast, closure::Closure};

    let key =
        Closure::<dyn FnMut(web_sys::KeyboardEvent)>::new(move |event: web_sys::KeyboardEvent| {
            *slot.borrow_mut() = Some((
                event.get_modifier_state("CapsLock"),
                event.get_modifier_state("NumLock"),
                event.get_modifier_state("ScrollLock"),
            ));
            proxy.wake_up();
        });
    let target: &web_sys::EventTarget = canvas.unchecked_ref();
    let _ = target.add_event_listener_with_callback("keydown", key.as_ref().unchecked_ref());
    let _ = target.add_event_listener_with_callback("keyup", key.as_ref().unchecked_ref());
    key.forget();
}

/// Composition text waiting for the event loop.
pub(super) type ImeSlot = Rc<RefCell<Vec<Ime>>>;

/// The browser's IME bridge. winit 0.31.0-beta.5's web backend has no hidden input and
/// reports `request_ime_update` as unsupported, so bevel supplies one: a transparent
/// `<textarea>` at the caret. Its key events are re-dispatched on the canvas (so winit's
/// keyboard pipeline keeps working) and its composition events become `Ime::Preedit` and
/// `Ime::Commit`.
#[derive(Clone)]
pub(super) struct WebIme {
    canvas: web_sys::HtmlCanvasElement,
    input: web_sys::HtmlTextAreaElement,
    slot: ImeSlot,
    /// Set while `set_ime_active` moves focus into the textarea, so the canvas's `blur`
    /// (which would tell winit the window lost focus) is swallowed.
    suppress_blur: Rc<std::cell::Cell<bool>>,
}

impl WebIme {
    /// Takes the composition events the listeners queued since the last call.
    pub(super) fn take_events(&self) -> Vec<Ime> {
        self.slot.borrow_mut().drain(..).collect()
    }
}

/// Installs the hidden textarea; `None` if the page has no document or couldn't create one.
pub(super) fn install_web_ime(
    canvas: &web_sys::HtmlCanvasElement,
    proxy: EventLoopProxy,
    focused: Rc<Cell<bool>>,
) -> Option<WebIme> {
    use wasm_bindgen::{JsCast, closure::Closure};

    let document = canvas.owner_document()?;
    let input = document
        .create_element("textarea")
        .ok()?
        .dyn_into::<web_sys::HtmlTextAreaElement>()
        .ok()?;
    let style = input.style();
    for (property, value) in [
        ("position", "fixed"),
        ("left", "0"),
        ("top", "0"),
        ("width", "1px"),
        ("height", "1px"),
        ("margin", "0"),
        ("padding", "0"),
        ("border", "0"),
        ("resize", "none"),
        ("overflow", "hidden"),
        ("opacity", "0"),
        ("background", "transparent"),
        ("color", "transparent"),
        ("caret-color", "transparent"),
        ("pointer-events", "none"),
        ("z-index", "0"),
    ] {
        let _ = style.set_property(property, value);
    }
    let _ = input.set_attribute("autocapitalize", "off");
    let _ = input.set_attribute("autocomplete", "off");
    let _ = input.set_attribute("spellcheck", "false");
    let _ = input.set_attribute("tabindex", "-1");
    let _ = input.set_attribute("aria-hidden", "true");
    let body = document.body()?;
    body.append_child(&input).ok()?;

    let slot: ImeSlot = Default::default();
    let suppress_blur = Rc::new(std::cell::Cell::new(false));
    let input_target: &web_sys::EventTarget = input.unchecked_ref();

    // A canvas `blur` is caused by focusing the hidden textarea, not by the window losing
    // focus. Stop it before winit sees it, so menus stay open and the caret keeps blinking.
    let window: web_sys::EventTarget = web_sys::window()?.unchecked_into();
    let blur_flag = suppress_blur.clone();
    let blur = Closure::<dyn FnMut(web_sys::Event)>::new(move |event: web_sys::Event| {
        let target_is_canvas = event
            .target()
            .and_then(|target| target.dyn_into::<web_sys::HtmlCanvasElement>().ok())
            .is_some();
        if target_is_canvas && blur_flag.get() {
            event.stop_propagation();
            event.stop_immediate_propagation();
        }
    });
    let _ = window.add_event_listener_with_callback_and_bool(
        "blur",
        blur.as_ref().unchecked_ref(),
        true,
    );
    blur.forget();

    let focus_flag = suppress_blur.clone();
    let focus_focused = focused.clone();
    let focus =
        Closure::<dyn FnMut(web_sys::FocusEvent)>::new(move |_event: web_sys::FocusEvent| {
            focus_flag.set(false);
            focus_focused.set(true);
        });
    let _ = input_target.add_event_listener_with_callback("focus", focus.as_ref().unchecked_ref());
    focus.forget();

    let blur_focused = focused.clone();
    let blur_canvas = canvas.clone();
    let input_blur =
        Closure::<dyn FnMut(web_sys::FocusEvent)>::new(move |_event: web_sys::FocusEvent| {
            let canvas_focused = blur_canvas
                .owner_document()
                .and_then(|document| document.active_element())
                .is_some_and(|active| js_sys::Object::is(active.as_ref(), blur_canvas.as_ref()));
            if !canvas_focused {
                blur_focused.set(false);
            }
        });
    let _ =
        input_target.add_event_listener_with_callback("blur", input_blur.as_ref().unchecked_ref());
    input_blur.forget();

    // Forward keydown/keyup to the canvas. Preventing the default stops the textarea from
    // collecting the same text; composition keys are left alone for the IME.
    for (kind, pressed) in [("keydown", true), ("keyup", false)] {
        let canvas = canvas.clone();
        let proxy = proxy.clone();
        let key = Closure::<dyn FnMut(web_sys::KeyboardEvent)>::new(
            move |event: web_sys::KeyboardEvent| {
                if event.is_composing() {
                    return;
                }
                let name = event.key();
                if pressed && name != "Dead" && name != "Process" {
                    event.prevent_default();
                }
                if name == "Process" {
                    return;
                }
                forward_key(&canvas, &event, kind);
                proxy.wake_up();
            },
        );
        let _ = input_target.add_event_listener_with_callback(kind, key.as_ref().unchecked_ref());
        key.forget();
    }

    let input_clear = input.clone();
    let start = Closure::<dyn FnMut(web_sys::CompositionEvent)>::new(
        move |_event: web_sys::CompositionEvent| {
            input_clear.set_value("");
        },
    );
    let _ = input_target
        .add_event_listener_with_callback("compositionstart", start.as_ref().unchecked_ref());
    start.forget();

    let update_slot = slot.clone();
    let update_proxy = proxy.clone();
    let update = Closure::<dyn FnMut(web_sys::CompositionEvent)>::new(
        move |event: web_sys::CompositionEvent| {
            let text = event.data().unwrap_or_default();
            update_slot.borrow_mut().push(Ime::Preedit(text, None));
            update_proxy.wake_up();
        },
    );
    let _ = input_target
        .add_event_listener_with_callback("compositionupdate", update.as_ref().unchecked_ref());
    update.forget();

    let end_slot = slot.clone();
    let end_proxy = proxy.clone();
    let end_input = input.clone();
    let end = Closure::<dyn FnMut(web_sys::CompositionEvent)>::new(
        move |event: web_sys::CompositionEvent| {
            let text = event.data().unwrap_or_default();
            end_input.set_value("");
            let mut events = end_slot.borrow_mut();
            if text.is_empty() {
                events.push(Ime::Preedit(String::new(), None));
            } else {
                events.push(Ime::Commit(text));
            }
            drop(events);
            end_proxy.wake_up();
        },
    );
    let _ = input_target
        .add_event_listener_with_callback("compositionend", end.as_ref().unchecked_ref());
    end.forget();

    Some(WebIme {
        canvas: canvas.clone(),
        input,
        slot,
        suppress_blur,
    })
}

fn forward_key(canvas: &web_sys::HtmlCanvasElement, event: &web_sys::KeyboardEvent, kind: &str) {
    use wasm_bindgen::JsCast;

    let init = web_sys::KeyboardEventInit::new();
    init.set_bubbles(true);
    init.set_cancelable(true);
    init.set_composed(true);
    init.set_key(&event.key());
    init.set_code(&event.code());
    init.set_location(event.location());
    init.set_repeat(event.repeat());
    init.set_ctrl_key(event.ctrl_key());
    init.set_shift_key(event.shift_key());
    init.set_alt_key(event.alt_key());
    init.set_meta_key(event.meta_key());
    init.set_is_composing(false);
    let Ok(synthetic) = web_sys::KeyboardEvent::new_with_keyboard_event_init_dict(kind, &init)
    else {
        return;
    };
    let target: &web_sys::EventTarget = canvas.unchecked_ref();
    let _ = target.dispatch_event(&synthetic);
}

/// Focuses the hidden textarea while a text widget has the caret and places it at `rect`
/// (canvas logical pixels); otherwise returns the keyboard to the canvas.
pub(super) fn set_ime_active(ime: &WebIme, rect: Option<crate::geometry::Rect>) {
    use wasm_bindgen::JsCast;

    let Some(document) = ime.canvas.owner_document() else {
        return;
    };
    let active_is_input = document
        .active_element()
        .and_then(|element| element.dyn_into::<web_sys::HtmlTextAreaElement>().ok())
        .is_some();
    let input: &web_sys::HtmlElement = ime.input.unchecked_ref();
    match rect {
        Some(rect) => {
            let canvas_element: &web_sys::Element = ime.canvas.unchecked_ref();
            let bounds = canvas_element.get_bounding_client_rect();
            let style = ime.input.style();
            let _ = style.set_property("left", &format!("{}px", bounds.x() + f64::from(rect.x)));
            let _ = style.set_property("top", &format!("{}px", bounds.y() + f64::from(rect.y)));
            let _ = style.set_property("width", "1px");
            let _ = style.set_property("height", &format!("{}px", rect.height.max(1)));
            if !active_is_input {
                ime.input.set_value("");
                ime.suppress_blur.set(true);
                let _ = input.focus();
                ime.suppress_blur.set(false);
            }
        }
        None => {
            if active_is_input {
                let _ = input.blur();
                let canvas: &web_sys::HtmlElement = ime.canvas.unchecked_ref();
                let _ = canvas.focus();
            }
        }
    }
}
