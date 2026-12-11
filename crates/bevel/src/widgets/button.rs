use crate::{
    frame::draw_edge,
    geometry::{Point, Rect},
    paint::PaintCx,
    text::{TextStyle, parse_mnemonic},
    widget::{
        Base, EventCx, PointerEvent, PointerKind, Widget, common_widget_methods, sealed::WidgetImpl,
    },
};

/// A push button (VCL's `TButton`). A `&` in the caption underlines the next character.
pub struct Button<M> {
    base: Base,
    caption: String,
    default: bool,
    on_click: Option<Box<dyn Fn() -> M>>,
    /// The left button went down on this button and hasn't been released.
    held: bool,
    /// Held and the pointer is over the button: drawn pushed in.
    pushed: bool,
}

impl<M> std::fmt::Debug for Button<M> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Button")
            .field("base", &self.base)
            .field("caption", &self.caption)
            .field("default", &self.default)
            .finish_non_exhaustive()
    }
}

impl<M: 'static> Button<M> {
    pub fn new(caption: impl Into<String>) -> Self {
        Self {
            base: Base::default(),
            caption: caption.into(),
            default: false,
            on_click: None,
            held: false,
            pushed: false,
        }
    }

    common_widget_methods!();

    /// Sends `message` when the button is clicked.
    pub fn on_click(mut self, message: M) -> Self
    where
        M: Clone,
    {
        self.on_click = Some(Box::new(move || message.clone()));
        self
    }

    /// Makes this the form's default button (VCL's `Default`): it gets a dark outline.
    pub fn default(mut self, default: bool) -> Self {
        self.default = default;
        self
    }

    pub fn caption(&self) -> &str {
        &self.caption
    }

    pub fn set_caption(&mut self, caption: impl Into<String>) {
        self.caption = caption.into();
    }

    pub fn set_default(&mut self, default: bool) {
        self.default = default;
    }
}

impl<M: 'static> WidgetImpl<M> for Button<M> {
    fn base(&self) -> &Base {
        &self.base
    }

    fn base_mut(&mut self) -> &mut Base {
        &mut self.base
    }

    fn focusable(&self) -> bool {
        true
    }

    fn paint(&self, cx: &mut PaintCx<'_>) {
        let s = cx.scheme;
        let (face, frame, dark, shadow, light, highlight) = (
            s.button_face,
            s.window_frame,
            s.button_dark_shadow,
            s.button_shadow,
            s.button_light,
            s.button_highlight,
        );
        let mut rect = cx.rect;
        let outlined = self.default || cx.focused || self.pushed;
        let list = cx.list();
        list.fill_rect(rect, face);
        if outlined {
            frame_rect(list, rect, frame);
            rect = rect.inset(1);
        }
        if self.pushed {
            // DFCS_PUSHED on a focused button: a flat shadow frame.
            frame_rect(list, rect, shadow);
        } else {
            draw_edge(list, rect, [highlight, dark], [light, shadow]);
        }

        let (text, underline) = parse_mnemonic(&self.caption);
        let style = TextStyle::default();
        let size = cx.measure(&text, style);
        let shift = i32::from(self.pushed);
        let origin = Point::new(
            cx.rect.x + (cx.rect.width - size.width) / 2 + shift,
            cx.rect.y + (cx.rect.height - size.height) / 2 + shift,
        );
        if self.base.enabled {
            let color = cx.scheme.button_text;
            cx.text(origin, &text, color, style, underline);
        } else {
            cx.embossed_text(origin, &text, style, underline);
        }
        if cx.focused {
            let color = cx.scheme.button_text;
            cx.focus_rect(cx.rect.inset(4), color);
        }
    }

    fn pointer(&mut self, event: PointerEvent, cx: &mut EventCx<'_, M>) {
        let pushed = match event.kind {
            PointerKind::Down => {
                self.held = true;
                true
            }
            PointerKind::Move | PointerKind::Enter | PointerKind::Leave => {
                self.held && event.inside
            }
            PointerKind::Up => {
                if self.held
                    && event.inside
                    && let Some(message) = &self.on_click
                {
                    cx.emit(message());
                }
                self.held = false;
                false
            }
        };
        if pushed != self.pushed {
            self.pushed = pushed;
            cx.request_redraw();
        }
    }
}

impl<M: 'static> Widget<M> for Button<M> {}

/// A one-pixel outline just inside `rect`.
fn frame_rect(list: &mut crate::render::DrawList, rect: Rect, color: crate::color::Color) {
    list.hline(rect.x, rect.y, rect.width, color);
    list.hline(rect.x, rect.bottom() - 1, rect.width, color);
    list.vline(rect.x, rect.y + 1, rect.height - 2, color);
    list.vline(rect.right() - 1, rect.y + 1, rect.height - 2, color);
}

#[cfg(test)]
mod tests {
    use std::collections::VecDeque;

    use super::*;

    fn send(button: &mut Button<u8>, kind: PointerKind, inside: bool) -> (Vec<u8>, bool) {
        let mut queue = VecDeque::new();
        let mut cx = EventCx {
            queue: &mut queue,
            redraw: false,
        };
        let event = PointerEvent {
            kind,
            position: Point::default(),
            inside,
        };
        button.pointer(event, &mut cx);
        let redraw = cx.redraw;
        (queue.into(), redraw)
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
    fn hovering_without_pressing_changes_nothing() {
        let mut button = Button::new("OK").on_click(1);
        assert_eq!(send(&mut button, PointerKind::Enter, true), (vec![], false));
        assert_eq!(send(&mut button, PointerKind::Move, true), (vec![], false));
    }
}
