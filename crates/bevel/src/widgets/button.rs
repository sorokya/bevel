use crate::{
    frame::paint_button_edge,
    geometry::{Point, Rect, Size},
    image::Image,
    input::{Key, KeyEvent},
    paint::PaintCx,
    text::{Font, TextStyle, measure, mnemonic_char, parse_mnemonic},
    theme::PartState,
    widget::{
        Accessible, Base, EventCx, Mnemonic, Notify, PointerEvent, PointerKind, Role, Widget,
        common_widget_methods, sealed::WidgetImpl,
    },
    widgets::CheckState,
};

/// Space between a button's optional image and its caption.
const IMAGE_GAP: i32 = 4;

/// A push button (VCL's `TButton`). A `&` in the caption underlines the next character, and
/// Alt with that letter clicks the button.
pub struct Button<M> {
    base: Base,
    caption: String,
    default: bool,
    cancel: bool,
    on_click: Option<Box<dyn Fn() -> M>>,
    modal_result: Option<crate::dialog::ModalResult>,
    /// The left button went down on this button and hasn't been released.
    held: bool,
    /// Space is down.
    space: bool,
    /// Held and the pointer is over the button, or Space is down: drawn pushed in.
    pushed: bool,
    /// The pointer is over the button: its XP hot look.
    hovered: bool,
    /// An optional picture drawn left of the caption, centered as a group with it.
    image: Option<Image>,
    /// Whether the button behaves as a push-like toggle (`BS_PUSHLIKE`).
    toggle: bool,
    /// The toggle button's checked state.
    checked: bool,
    /// Sends `message(checked)` when the user changes a toggle button.
    on_toggle: Option<Box<dyn Fn(bool) -> M>>,
    /// Draws only the image/caption, without the push-button face or frame, so it
    /// can sit inside another field frame (for example a picker's drop arrow).
    frameless: bool,
}

impl<M> std::fmt::Debug for Button<M> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Button")
            .field("base", &self.base)
            .field("caption", &self.caption)
            .field("default", &self.default)
            .field("cancel", &self.cancel)
            .field("toggle", &self.toggle)
            .field("checked", &self.checked)
            .finish_non_exhaustive()
    }
}

impl<M: 'static> Button<M> {
    /// A 75×25 button, VCL's default size.
    ///
    /// # Examples
    ///
    /// ```no_run
    /// # use bevel::{Button, Ui};
    /// # fn build(ui: &mut Ui<()>) {
    /// ui.form().add(Button::new("&OK").bounds(10, 10, 75, 25));
    /// # }
    /// ```
    pub fn new(caption: impl Into<String>) -> Self {
        Self {
            base: Base::with_size(75, 25),
            caption: caption.into(),
            default: false,
            cancel: false,
            on_click: None,
            modal_result: None,
            held: false,
            space: false,
            pushed: false,
            hovered: false,
            image: None,
            toggle: false,
            checked: false,
            on_toggle: None,
            frameless: false,
        }
    }

    common_widget_methods!();

    /// Sends `message` when the button is clicked.
    #[doc(alias = "OnClick")]
    pub fn on_click(mut self, message: M) -> Self
    where
        M: Clone,
    {
        self.on_click = Some(Box::new(move || message.clone()));
        self
    }

    /// Sends the message `message()` computes when the button is clicked.
    #[doc(alias = "OnClick")]
    pub fn on_click_with(mut self, message: impl Fn() -> M + 'static) -> Self {
        self.on_click = Some(Box::new(message));
        self
    }

    /// Draws the button without its push-button face or frame. The image/caption still
    /// center, hover/pressed shift and the dotted focus rectangle still shows.
    pub fn frameless(mut self, frameless: bool) -> Self {
        self.frameless = frameless;
        self
    }

    /// Makes the button a push-like toggle button (`BS_PUSHLIKE`): clicking or pressing
    /// Space flips its checked state, drawn pressed in every theme, and sends
    /// [`on_toggle`](Self::on_toggle). It starts unchecked unless [`checked`](Self::checked)
    /// or [`set_checked`](Self::set_checked) turns it on.
    pub fn toggle(mut self, toggle: bool) -> Self {
        self.toggle = toggle;
        self
    }

    /// Starts a toggle button checked or not.
    pub fn checked(mut self, checked: bool) -> Self {
        self.set_checked(checked);
        self
    }

    /// Sends `message(checked)` when the user toggles a toggle button. Only user actions send
    /// it: [`set_checked`](Self::set_checked) is silent.
    pub fn on_toggle(mut self, message: impl Fn(bool) -> M + 'static) -> Self {
        self.on_toggle = Some(Box::new(message));
        self
    }

    /// Makes this the form's default button (VCL's `Default`): Enter clicks it, and it has a
    /// dark outline while no other button has the focus.
    pub fn default(mut self, default: bool) -> Self {
        self.default = default;
        self
    }

    /// Makes this the form's cancel button (VCL's `Cancel`): Esc clicks it.
    pub fn cancel(mut self, cancel: bool) -> Self {
        self.cancel = cancel;
        self
    }

    /// Closes the button's modal form with `result` when clicked (VCL's `ModalResult`),
    /// after sending its own message.
    pub fn modal_result(mut self, result: crate::dialog::ModalResult) -> Self {
        self.modal_result = Some(result);
        self
    }

    /// Draws `image` left of the caption at the image's own size, with image and caption
    /// centered together. Disabled buttons draw the image grayed like Win32 toolbar art.
    pub fn image(mut self, image: Image) -> Self {
        self.image = Some(image);
        self
    }

    /// Shows or clears the image left of the caption, without sending a message.
    pub fn set_image(&mut self, image: Option<Image>) {
        self.image = image;
    }

    /// The caption, with its `&` accelerator marker.
    pub fn caption(&self) -> &str {
        &self.caption
    }

    /// Sets the caption without sending a message.
    pub fn set_caption(&mut self, caption: impl Into<String>) {
        self.caption = caption.into();
    }

    /// Makes the button the form's default (Enter) button, or not.
    pub fn set_default(&mut self, default: bool) {
        self.default = default;
    }

    /// Makes the button the form's cancel (Esc) button, or not.
    pub fn set_cancel(&mut self, cancel: bool) {
        self.cancel = cancel;
    }

    /// Whether a toggle button is checked.
    pub fn is_checked(&self) -> bool {
        self.checked
    }

    /// Checks or unchecks a toggle button without sending a message.
    pub fn set_checked(&mut self, checked: bool) {
        self.checked = checked;
    }

    fn click(&self, cx: &mut EventCx<'_, M>) {
        if let Some(message) = &self.on_click {
            cx.emit(message());
        }
        if let Some(result) = self.modal_result {
            cx.notify = Some(Notify::ModalResult(result));
        }
    }

    /// Completes a click: a toggle button flips its checked state and reports it, while a
    /// push button sends its click message.
    fn activate_button(&mut self, cx: &mut EventCx<'_, M>) {
        if self.toggle {
            self.checked = !self.checked;
            if let Some(message) = &self.on_toggle {
                cx.emit(message(self.checked));
            }
            if let Some(message) = &self.on_click {
                cx.emit(message());
            }
            cx.request_redraw();
        } else {
            self.click(cx);
        }
    }

    fn set_pushed(&mut self, pushed: bool, cx: &mut EventCx<'_, M>) {
        if pushed != self.pushed {
            self.pushed = pushed;
            cx.request_redraw();
        }
    }

    fn set_hovered(&mut self, hovered: bool, cx: &mut EventCx<'_, M>) {
        if hovered != self.hovered {
            self.hovered = hovered;
            cx.request_redraw();
        }
    }
}

impl<M: 'static> WidgetImpl<M> for Button<M> {
    fn base(&self) -> &Base {
        &self.base
    }

    fn base_mut(&mut self) -> &mut Base {
        &mut self.base
    }

    fn accessible(&self) -> Accessible {
        Accessible {
            role: Role::Button,
            name: parse_mnemonic(&self.caption).0,
            value: None,
            checked: self.toggle.then_some(if self.checked {
                CheckState::Checked
            } else {
                CheckState::Unchecked
            }),
            description: None,
        }
    }

    fn focusable(&self) -> bool {
        true
    }

    fn is_push_button(&self) -> bool {
        true
    }

    fn is_default(&self) -> bool {
        self.default
    }

    fn is_cancel(&self) -> bool {
        self.cancel
    }

    fn mnemonic(&self) -> Option<(char, Mnemonic)> {
        mnemonic_char(&self.caption).map(|c| (c, Mnemonic::Click))
    }

    fn activate(&mut self, cx: &mut EventCx<'_, M>) {
        self.activate_button(cx);
    }

    fn preferred_size(&self, font: Option<&Font>, style: TextStyle) -> Option<Size> {
        let (text, _) = parse_mnemonic(&self.caption);
        let line_height = measure(font, "", style).height;
        let text_size = measure(font, &text, style);
        let (content_width, content_height) = match &self.image {
            Some(image) => (
                image.width() as i32 + IMAGE_GAP + text_size.width,
                text_size.height.max(image.height() as i32),
            ),
            None => (text_size.width, line_height),
        };
        Some(Size::new(content_width + 16, content_height + 10))
    }

    fn paint(&self, cx: &mut PaintCx<'_>) {
        let s = cx.scheme;
        let checked_look = self.toggle && self.checked;
        let state = if !self.base.enabled {
            if checked_look {
                // A disabled checked toggle stays visibly pressed/sunken; its caption still
                // uses the disabled text color below (XP/Vista have no DisabledPressed part).
                PartState::Pressed
            } else {
                PartState::Disabled
            }
        } else if self.pushed || checked_look {
            PartState::Pressed
        } else if self.hovered {
            PartState::Hot
        } else if self.default {
            PartState::Default
        } else if cx.focused && cx.show_focus {
            PartState::Focused
        } else {
            PartState::Normal
        };
        let themed = !self.frameless && cx.part("Button", "PushButton", state).is_some();
        // Vista's hovering default button keeps the default ring but swaps its cyan inner
        // ring and cream face for the measured hot blue glass (captured on 05's OK).
        let hot_default = !self.frameless
            && self.default
            && self.hovered
            && !self.pushed
            && !checked_look
            && self.base.enabled
            && cx.nine_slice_named("Button.PushButton.HotDefault", cx.rect);
        if !hot_default && themed {
            // XP's measured button box has a one-pixel outer glow just outside the dark
            // border; the art is drawn inflated so the glow sits outside the layout
            // rectangle. Classic and Vista have a zero halo and are unchanged.
            let halo = cx.metrics().button_halo.max(0);
            if halo > 0 {
                let _ = cx.nine_slice_named("Button.PushButton.Halo", cx.rect.inset(-halo));
            }
            let _ = cx.nine_slice_part("Button", "PushButton", state, cx.rect);
        }
        if !themed && !self.frameless {
            let (face, frame, shadow) = (s.button_face, s.window_frame, s.button_shadow);
            let mut rect = cx.rect;
            cx.list().fill_rect(rect, face);
            if cx.is_default {
                cx.frame_rect(rect, frame);
                rect = rect.inset(1);
            }
            let toggle_sunken = self.toggle && (self.pushed || checked_look);
            if toggle_sunken {
                // A pushed/checked push-like button: the toolbar-style sunken edge, with
                // Win32's dither inside a checked button that isn't being held down. A
                // disabled checked button keeps the sunken edge and dither, with gray text.
                paint_button_edge(cx.list(), rect, true, s);
                if checked_look && !self.pushed {
                    crate::scroll::checker(cx, rect.inset(2), s.pressed_dither());
                }
            } else if self.pushed {
                // A pushed default button: a flat shadow frame inside the outline.
                cx.frame_rect(rect, shadow);
            } else {
                paint_button_edge(cx.list(), rect, false, s);
            }
        }

        let (text, underline) = parse_mnemonic(&self.caption);
        let size = cx.measure(&text, cx.ui_style());
        let shift = i32::from(self.pushed || checked_look);
        // Win32 centers the caption above the bottom shadow row: in a 23-pixel button the
        // 13-pixel text cell starts 4 pixels down (measured on Windows 98). An image sits
        // left of the caption in the same centered group.
        let origin = if let Some(image) = &self.image {
            let image_size = Size::new(image.width() as i32, image.height() as i32);
            let group_width = image_size.width + IMAGE_GAP + size.width;
            let group_height = size.height.max(image_size.height);
            let left = cx.rect.x + (cx.rect.width - group_width) / 2 + shift;
            let top = cx.rect.y + (cx.rect.height - 1 - group_height) / 2 + shift;
            let image_origin = Point::new(left, top + (group_height - image_size.height) / 2);
            let button_rect = cx.rect;
            cx.list().push_clip(button_rect);
            if self.base.enabled {
                cx.image(Rect::from_origin_size(image_origin, image_size), image);
            } else {
                cx.disabled_image(image_origin, image);
            }
            cx.list().pop_clip();
            Point::new(
                left + image_size.width + IMAGE_GAP,
                top + (group_height - size.height) / 2,
            )
        } else {
            Point::new(
                cx.rect.x + (cx.rect.width - size.width) / 2 + shift,
                cx.rect.y + (cx.rect.height - 1 - size.height) / 2 + shift,
            )
        };
        if themed {
            let text_state = if self.base.enabled {
                state
            } else {
                PartState::Disabled
            };
            let color = cx.text_color("Button", "PushButton", text_state, s.button_text);
            cx.text(origin, &text, color, cx.ui_style(), underline);
        } else {
            let color = s.button_text;
            cx.caption_text(origin, &text, color, self.base.enabled, underline);
        }
        if cx.focused {
            // The dotted ring is always code-drawn, so it keeps its 1-on/1-off pattern at
            // every button size instead of being stretched or tiled as theme art.
            cx.focus_rect(cx.rect.inset(4));
        }
    }

    fn pointer(&mut self, event: PointerEvent, cx: &mut EventCx<'_, M>) {
        let pushed = match event.kind {
            PointerKind::Down => {
                self.held = true;
                true
            }
            PointerKind::Move | PointerKind::Enter | PointerKind::Leave => {
                (self.held && event.inside) || self.space
            }
            PointerKind::Up => {
                if self.held && event.inside {
                    self.activate_button(cx);
                }
                self.held = false;
                self.space
            }
        };
        self.set_pushed(pushed, cx);
        self.set_hovered(event.inside, cx);
    }

    fn key(&mut self, event: &KeyEvent, cx: &mut EventCx<'_, M>) -> bool {
        if event.key != Key::Space {
            return false;
        }
        if event.pressed {
            if !event.repeat {
                self.space = true;
                self.set_pushed(true, cx);
            }
        } else if self.space {
            self.space = false;
            self.set_pushed(self.held, cx);
            if !self.held {
                self.activate_button(cx);
            }
        }
        true
    }

    fn focus(&mut self, focused: bool, _select: bool, cx: &mut EventCx<'_, M>) {
        if !focused && self.space {
            self.space = false;
            self.set_pushed(false, cx);
        }
        cx.request_redraw();
    }
}

impl<M: 'static> Widget<M> for Button<M> {}

/// Where Win32 puts the focus rectangle of a check box or radio button caption drawn at
/// `origin`: one pixel around the text cell, and two below it (16 pixels tall for 8-point
/// MS Sans Serif, as measured on Windows 98).
pub(crate) fn text_focus_rect(origin: Point, size: crate::geometry::Size) -> Rect {
    Rect::new(origin.x - 1, origin.y - 1, size.width + 2, size.height + 3)
}

#[cfg(test)]
mod tests {
    use std::collections::VecDeque;

    use super::*;
    use crate::input::Modifiers;

    fn send(button: &mut Button<u8>, kind: PointerKind, inside: bool) -> (Vec<u8>, bool) {
        let mut queue = VecDeque::new();
        let mut cx = EventCx::new(&mut queue);
        let event = PointerEvent {
            kind,
            position: Point::default(),
            inside,
            clicks: 1,
            shift: false,
            ctrl: false,
            alt: false,
            logo: false,
            button: crate::input::MouseButton::Left,
        };
        button.pointer(event, &mut cx);
        let redraw = cx.redraw;
        (queue.into(), redraw)
    }

    fn key(button: &mut Button<u8>, event: &KeyEvent) -> Vec<u8> {
        let mut queue = VecDeque::new();
        let mut cx = EventCx::new(&mut queue);
        button.key(event, &mut cx);
        queue.into()
    }

    #[test]
    fn frameless_button_keeps_its_flag() {
        let button = Button::<()>::new("arrow").frameless(true);
        assert!(button.frameless);
        assert!(!Button::<()>::new("normal").frameless);
    }
    #[test]
    fn click_sends_the_message_once() {
        let mut button = Button::new("OK").on_click(7);
        assert_eq!(send(&mut button, PointerKind::Down, true), (vec![], true));
        assert!(button.pushed);
        assert_eq!(send(&mut button, PointerKind::Up, true), (vec![7], true));
        assert!(!button.pushed);
        // A stray release (the press happened elsewhere) does nothing.
        assert_eq!(send(&mut button, PointerKind::Up, true), (vec![], false));
    }

    #[test]
    fn dragging_off_cancels_and_back_on_re_arms() {
        let mut button = Button::new("OK").on_click(1);
        send(&mut button, PointerKind::Down, true);
        assert_eq!(send(&mut button, PointerKind::Move, false), (vec![], true));
        assert!(!button.pushed);
        assert_eq!(send(&mut button, PointerKind::Move, true), (vec![], true));
        assert!(button.pushed);
        send(&mut button, PointerKind::Move, false);
        assert_eq!(send(&mut button, PointerKind::Up, false), (vec![], false));
    }

    #[test]
    fn hovering_repaints_only_on_enter_and_leave() {
        let mut button = Button::new("OK").on_click(1);
        // The XP hot look needs one repaint when the pointer enters and one when it leaves.
        assert_eq!(send(&mut button, PointerKind::Enter, true), (vec![], true));
        assert_eq!(send(&mut button, PointerKind::Move, true), (vec![], false));
        assert_eq!(send(&mut button, PointerKind::Leave, false), (vec![], true));
        assert_eq!(send(&mut button, PointerKind::Move, false), (vec![], false));
        assert!(!button.pushed);
    }

    #[test]
    fn space_pushes_on_press_and_clicks_on_release() {
        let mut button = Button::new("OK").on_click(3);
        let press = KeyEvent::press(Key::Space, Modifiers::NONE);
        assert_eq!(key(&mut button, &press), vec![]);
        assert!(button.pushed);
        assert_eq!(key(&mut button, &press.release()), vec![3]);
        assert!(!button.pushed);
    }

    #[test]
    fn a_toggle_button_flips_on_click_and_space_without_sending_on_set() {
        let mut button = Button::new("Bold")
            .toggle(true)
            .on_toggle(|on| if on { 1 } else { 2 });
        assert!(!button.is_checked());
        send(&mut button, PointerKind::Down, true);
        assert!(!button.is_checked(), "a press only shows it pushed");
        let (messages, _) = send(&mut button, PointerKind::Up, true);
        assert!(button.is_checked());
        assert_eq!(messages, [1]);
        let press = KeyEvent::press(Key::Space, Modifiers::NONE);
        assert_eq!(key(&mut button, &press), vec![]);
        assert_eq!(key(&mut button, &press.release()), vec![2]);
        assert!(!button.is_checked());
        // A programmatic setter is silent.
        button.set_checked(true);
        assert!(button.is_checked());
        // A plain button ignores toggle state.
        let mut plain = Button::new("OK").on_toggle(|_| 9);
        send(&mut plain, PointerKind::Down, true);
        assert_eq!(send(&mut plain, PointerKind::Up, true).0, Vec::<u8>::new());
        assert!(!plain.is_checked());
    }

    #[test]
    fn mnemonic_is_the_underlined_letter() {
        let button = Button::<u8>::new("E&xit");
        assert_eq!(
            WidgetImpl::<u8>::mnemonic(&button),
            Some(('x', Mnemonic::Click))
        );
        assert_eq!(WidgetImpl::<u8>::mnemonic(&Button::<u8>::new("OK")), None);
    }

    #[test]
    fn an_image_button_prefers_room_for_the_image_and_caption() {
        let font = crate::text::tiny_font();
        let style = crate::text::TextStyle::default();
        let plain = Button::<()>::new("AA");
        let with_image = Button::<()>::new("AA")
            .image(crate::Image::from_rgba(10, 8, vec![0; 10 * 8 * 4]).unwrap());
        let plain_size = WidgetImpl::<()>::preferred_size(&plain, Some(&font), style).unwrap();
        let image_size = WidgetImpl::<()>::preferred_size(&with_image, Some(&font), style).unwrap();
        assert_eq!(image_size.width, plain_size.width + 10 + 4);
        assert_eq!(image_size.height, 8 + 10);
    }
}
