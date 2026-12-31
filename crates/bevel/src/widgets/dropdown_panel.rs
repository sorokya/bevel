//! A push button that opens a popup panel below itself. The panel's content is an app
//! [`Drawing`](crate::Drawing) (the same GDI-style commands a [`Canvas`](crate::Canvas)
//! records), and clicks inside it are reported with popup-local coordinates.

use crate::{
    frame::paint_button_edge,
    geometry::{Point, Rect, Size},
    input::KeyEvent,
    paint::PaintCx,
    text::parse_mnemonic,
    theme::{Edge, PartState},
    widget::{
        Accessible, Base, EventCx, PointerEvent, PointerKind, Role, Widget, common_widget_methods,
        sealed::WidgetImpl,
    },
    widgets::canvas::{Drawing, paint_drawing},
};

/// The button's drop-down chevron, three rows tall.
const ARROW: [&str; 3] = ["#####", ".###.", "..#.."];
/// Width reserved for the chevron and its gap on the right of the caption.
const ARROW_WIDTH: i32 = 11;
/// Inset of the panel's drawing inside its raised border.
const PANEL_PAD: i32 = 4;

/// A push button with a drop-down arrow that opens a popup panel of app-drawn content.
///
/// Like [`ComboBox`](crate::ComboBox), the popup is placed below the button (flipping above
/// near the bottom edge), dismissed by Esc, a click outside or focus loss, and painted over
/// every form on the same surface in tests and web. The button itself draws pressed while
/// its panel is open. The app supplies the panel content with [`draw`](Self::draw) and gets
/// clicks inside the panel through [`on_click`](Self::on_click) with coordinates relative to
/// the drawing area.
pub struct DropDownPanel<M> {
    base: Base,
    caption: String,
    drawing: Drawing,
    panel_size: Size,
    open: bool,
    held: bool,
    pushed: bool,
    hovered: bool,
    on_click: Option<Box<dyn Fn(Point) -> M>>,
    on_toggle: Option<Box<dyn Fn(bool) -> M>>,
}

impl<M> std::fmt::Debug for DropDownPanel<M> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("DropDownPanel")
            .field("caption", &self.caption)
            .field("open", &self.open)
            .field("panel_size", &self.panel_size)
            .finish_non_exhaustive()
    }
}

impl<M: 'static> DropDownPanel<M> {
    /// A closed drop-down button with `caption` and an empty 120×80 panel.
    pub fn new(caption: impl Into<String>) -> Self {
        Self {
            base: Base::with_size(96, 23),
            caption: caption.into(),
            drawing: Drawing::default(),
            panel_size: Size::new(120, 80),
            open: false,
            held: false,
            pushed: false,
            hovered: false,
            on_click: None,
            on_toggle: None,
        }
    }

    common_widget_methods!();

    /// Sets the popup panel's size in logical pixels.
    pub fn with_panel_size(mut self, width: i32, height: i32) -> Self {
        self.panel_size = Size::new(width.max(1), height.max(1));
        self
    }

    /// Replaces the panel drawing with what `draw` records.
    pub fn draw(&mut self, draw: impl FnOnce(&mut Drawing)) {
        self.drawing = Drawing::default();
        draw(&mut self.drawing);
    }

    /// Sends `message(point)` when the user clicks inside the open panel. `point` is in the
    /// drawing area's coordinates (the panel minus its raised border).
    #[doc(alias = "OnClick")]
    pub fn on_click(mut self, message: impl Fn(Point) -> M + 'static) -> Self {
        self.on_click = Some(Box::new(message));
        self
    }

    /// Sends `message(open)` when the user opens or closes the panel with the button.
    pub fn on_toggle(mut self, message: impl Fn(bool) -> M + 'static) -> Self {
        self.on_toggle = Some(Box::new(message));
        self
    }

    /// The button caption.
    pub fn caption(&self) -> &str {
        &self.caption
    }

    /// Changes the caption silently.
    pub fn set_caption(&mut self, caption: impl Into<String>) {
        self.caption = caption.into();
    }

    /// Whether the panel is open.
    pub fn is_open(&self) -> bool {
        self.open
    }

    /// The panel's outer size.
    pub fn panel_size(&self) -> Size {
        self.panel_size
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

    fn set_open(&mut self, open: bool, cx: &mut EventCx<'_, M>) {
        if open == self.open {
            return;
        }
        self.open = open;
        if open {
            let anchor = Rect::from_origin_size(Point::default(), self.base.size());
            cx.open_popup(anchor, self.panel_size);
        } else {
            cx.close_popup();
        }
        if let Some(handler) = &self.on_toggle {
            cx.emit(handler(open));
        }
        cx.request_redraw();
    }

    fn toggle(&mut self, cx: &mut EventCx<'_, M>) {
        if !self.base.enabled {
            return;
        }
        let open = !self.open;
        self.set_open(open, cx);
    }
}

impl<M: 'static> WidgetImpl<M> for DropDownPanel<M> {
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
            checked: Some(if self.open {
                crate::widgets::CheckState::Checked
            } else {
                crate::widgets::CheckState::Unchecked
            }),
            description: None,
        }
    }

    fn focusable(&self) -> bool {
        true
    }

    fn activate(&mut self, cx: &mut EventCx<'_, M>) {
        self.toggle(cx);
    }

    fn paint(&self, cx: &mut PaintCx<'_>) {
        let s = cx.scheme;
        let state = if !self.base.enabled {
            if self.open {
                PartState::Pressed
            } else {
                PartState::Disabled
            }
        } else if self.pushed || self.open {
            PartState::Pressed
        } else if self.hovered {
            PartState::Hot
        } else if cx.focused && cx.show_focus {
            PartState::Focused
        } else {
            PartState::Normal
        };
        let themed = cx.part("Button", "PushButton", state).is_some();
        if !themed {
            let (face, frame) = (s.button_face, s.window_frame);
            let mut rect = cx.rect;
            cx.list().fill_rect(rect, face);
            if cx.is_default {
                cx.frame_rect(rect, frame);
                rect = rect.inset(1);
            }
            if self.pushed || self.open {
                paint_button_edge(cx.list(), rect, true, s);
            } else {
                paint_button_edge(cx.list(), rect, false, s);
            }
        } else {
            let halo = cx.metrics().button_halo.max(0);
            if halo > 0 {
                let _ = cx.nine_slice_named("Button.PushButton.Halo", cx.rect.inset(-halo));
            }
            let _ = cx.nine_slice_part("Button", "PushButton", state, cx.rect);
        }

        let (text, underline) = parse_mnemonic(&self.caption);
        let size = cx.measure(&text, cx.ui_style());
        let shift = i32::from(self.pushed || self.open);
        let content_width = size.width + ARROW_WIDTH;
        let left = cx.rect.x + (cx.rect.width - content_width) / 2 + shift;
        let top = cx.rect.y + (cx.rect.height - 1 - size.height) / 2 + shift;
        let text_color = if self.base.enabled {
            if themed {
                cx.text_color("Button", "PushButton", state, s.button_text)
            } else {
                s.button_text
            }
        } else {
            s.gray_text
        };
        if self.base.enabled || themed {
            cx.text(
                Point::new(left, top),
                &text,
                text_color,
                cx.ui_style(),
                underline,
            );
        } else {
            cx.embossed_text(Point::new(left, top), &text, cx.ui_style(), underline);
        }
        let arrow = Point::new(
            left + size.width + 5 + shift,
            cx.rect.y + (cx.rect.height - ARROW.len() as i32) / 2 + shift,
        );
        if self.base.enabled {
            cx.list().pattern(arrow, &ARROW, text_color);
        } else {
            cx.list()
                .pattern(arrow + Point::new(1, 1), &ARROW, s.button_highlight);
            cx.list().pattern(arrow, &ARROW, s.button_shadow);
        }
        if cx.focused {
            cx.focus_rect(cx.rect.inset(4));
        }
    }

    fn paint_popup(&self, cx: &mut PaintCx<'_>) {
        let s = cx.scheme;
        let rect = cx.rect;
        cx.list().fill_rect(rect, s.button_face);
        cx.edge(rect, Edge::Raised);
        let area = rect.inset(PANEL_PAD);
        paint_drawing(cx, area, &self.drawing, None);
    }

    fn popup_pointer(&mut self, event: PointerEvent, cx: &mut EventCx<'_, M>) {
        if event.kind == PointerKind::Up && event.inside {
            let local = event.position - Point::new(PANEL_PAD, PANEL_PAD);
            if let Some(handler) = &self.on_click {
                cx.emit(handler(local));
            }
        }
    }

    fn popup_closed(&mut self, cx: &mut EventCx<'_, M>) {
        if self.open {
            self.open = false;
            self.pushed = false;
            if let Some(handler) = &self.on_toggle {
                cx.emit(handler(false));
            }
            cx.request_redraw();
        }
    }

    fn pointer(&mut self, event: PointerEvent, cx: &mut EventCx<'_, M>) {
        let pushed = match event.kind {
            PointerKind::Down => {
                self.held = true;
                true
            }
            PointerKind::Move | PointerKind::Enter | PointerKind::Leave => {
                (self.held && event.inside) || self.open
            }
            PointerKind::Up => {
                if self.held && event.inside {
                    self.toggle(cx);
                }
                self.held = false;
                self.open
            }
        };
        self.set_pushed(pushed, cx);
        self.set_hovered(event.inside, cx);
    }

    fn key(&mut self, event: &KeyEvent, cx: &mut EventCx<'_, M>) -> bool {
        if event.key != crate::input::Key::Space {
            return false;
        }
        if event.pressed {
            if !event.repeat {
                self.set_pushed(true, cx);
            }
        } else if !self.held {
            self.set_pushed(false, cx);
            self.toggle(cx);
        }
        true
    }

    fn focus(&mut self, focused: bool, _select: bool, cx: &mut EventCx<'_, M>) {
        if !focused && !self.held {
            self.set_pushed(false, cx);
        }
        cx.request_redraw();
    }
}

impl<M: 'static> Widget<M> for DropDownPanel<M> {}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::input::MouseButton;

    fn event(kind: PointerKind, position: Point, inside: bool) -> PointerEvent {
        PointerEvent {
            kind,
            position,
            inside,
            clicks: 1,
            shift: false,
            ctrl: false,
            alt: false,
            logo: false,
            button: MouseButton::Left,
        }
    }

    #[test]
    fn clicking_the_button_opens_and_closes_the_panel() {
        let mut panel: DropDownPanel<Point> = DropDownPanel::new("Brush")
            .with_panel_size(100, 60)
            .on_click(|point| point);
        let mut queue = std::collections::VecDeque::new();
        let mut cx = EventCx::new(&mut queue);
        panel.pointer(event(PointerKind::Down, Point::new(4, 4), true), &mut cx);
        assert!(cx.popup.is_none());
        assert!(!panel.is_open());
        let mut cx = EventCx::new(&mut queue);
        panel.pointer(event(PointerKind::Up, Point::new(4, 4), true), &mut cx);
        assert!(panel.is_open());
        assert!(matches!(
            cx.popup,
            Some(crate::popup::PopupRequest::Open { size, .. })
                if size == Size::new(100, 60)
        ));
        let mut cx = EventCx::new(&mut queue);
        panel.pointer(event(PointerKind::Down, Point::new(4, 4), true), &mut cx);
        panel.pointer(event(PointerKind::Up, Point::new(4, 4), true), &mut cx);
        assert!(!panel.is_open());
        assert!(matches!(cx.popup, Some(crate::popup::PopupRequest::Close)));
    }

    #[test]
    fn clicking_inside_the_open_panel_reports_local_coordinates() {
        let mut panel: DropDownPanel<Point> = DropDownPanel::new("Brush")
            .with_panel_size(100, 60)
            .on_click(|point| point);
        panel.open = true;
        let mut queue = std::collections::VecDeque::new();
        let mut cx = EventCx::new(&mut queue);
        panel.popup_pointer(event(PointerKind::Up, Point::new(13, 17), true), &mut cx);
        let messages: Vec<Point> = queue.drain(..).collect();
        assert_eq!(messages, vec![Point::new(13 - PANEL_PAD, 17 - PANEL_PAD)]);
        let mut cx = EventCx::new(&mut queue);
        panel.popup_closed(&mut cx);
        assert!(!panel.is_open());
    }

    #[test]
    fn the_button_caption_and_arrow_are_drawn_with_a_pressed_look() {
        let mut panel: DropDownPanel<()> = DropDownPanel::new("Brush: 1×1");
        panel.draw(|d| {
            d.text(Point::new(2, 2), "preset", crate::Color::rgb(0));
        });
        assert_eq!(panel.caption(), "Brush: 1×1");
        panel.set_caption("Brush: 3×3");
        assert_eq!(panel.caption(), "Brush: 3×3");
    }
}
