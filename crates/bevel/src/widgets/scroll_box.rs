//! Scroll boxes (VCL's `TScrollBox`): a container whose children scroll when they don't
//! fit, with scroll bars that appear as needed.

use crate::{
    geometry::{Point, Rect, Size},
    paint::PaintCx,
    scroll::{Orientation, SIZE as BAR, Scroll},
    text::Font,
    text::TextStyle,
    theme::classic::Edge,
    widget::{
        Accessible, Base, Container, EventCx, Notify, PointerEvent, PointerKind, Role, Widget,
        common_widget_methods, sealed::WidgetImpl,
    },
};

const BORDER: i32 = 2;
/// Pixels an arrow click (and a wheel line) scrolls (VCL's `TControlScrollBar.Increment`).
const INCREMENT: i32 = 8;

/// A container that scrolls its children (VCL's `TScrollBox`), with a sunken border.
#[derive(Debug)]
pub struct ScrollBox {
    base: Base,
    vscroll: Scroll,
    hscroll: Scroll,
    /// How far the children reach, from the client area's top-left corner.
    content: Size,
    /// The size it was laid out at.
    size: Size,
    /// Whether `Align::None` children are kept at least as large as the viewport.
    fill_viewport: bool,
}

impl ScrollBox {
    /// A 185×41 scroll box (VCL's default size).
    ///
    /// # Examples
    ///
    /// ```no_run
    /// # use bevel::{Label, ScrollBox, Ui};
    /// # fn build(ui: &mut Ui<()>) {
    /// let scroll = ui.form().add(ScrollBox::new());
    /// ui.form().add_to(scroll, Label::new("A tall page"));
    /// # }
    /// ```
    pub fn new() -> Self {
        let mut vscroll = Scroll::new(Orientation::Vertical);
        let mut hscroll = Scroll::new(Orientation::Horizontal);
        vscroll.line = INCREMENT;
        hscroll.line = INCREMENT;
        Self {
            base: Base::with_size(185, 41),
            vscroll,
            hscroll,
            content: Size::default(),
            size: Size::new(185, 41),
            fill_viewport: false,
        }
    }

    common_widget_methods!();

    /// Keeps `Align::None` children at least as large as the scroll box's viewport. A design
    /// surface in a filled scroll box paints its workspace over the whole pane even when the
    /// designed form is smaller; without this the bare scroll-box face shows around it.
    pub fn fill_viewport(mut self, fill: bool) -> Self {
        self.fill_viewport = fill;
        self
    }

    /// Chooses whether the content stretches to the box's client size.
    pub fn set_fill_viewport(&mut self, fill: bool) {
        self.fill_viewport = fill;
    }

    /// Which scroll bars are shown at the current size: `(vertical, horizontal)`.
    pub fn scroll_bars(&self) -> (bool, bool) {
        self.bars(self.size)
    }

    /// How far the content is scrolled.
    pub fn scroll_position(&self) -> Point {
        Point::new(self.hscroll.pos(), self.vscroll.pos())
    }

    /// Scrolls to `position`, as far as the content allows.
    pub fn set_scroll_position(&mut self, position: Point) {
        self.hscroll.set_pos(position.x);
        self.vscroll.set_pos(position.y);
    }

    /// Which bars show in a box of `size`: (vertical, horizontal).
    fn bars(&self, size: Size) -> (bool, bool) {
        let inner = Size::new(size.width - 2 * BORDER, size.height - 2 * BORDER);
        let (mut v, mut h) = (false, false);
        for _ in 0..2 {
            v = self.content.height > inner.height - if h { BAR } else { 0 };
            h = self.content.width > inner.width - if v { BAR } else { 0 };
        }
        (v, h)
    }

    /// The client area: inside the border, beside the bars.
    fn client(&self, size: Size) -> Rect {
        let (v, h) = self.bars(size);
        Rect::new(
            BORDER,
            BORDER,
            size.width - 2 * BORDER - if v { BAR } else { 0 },
            size.height - 2 * BORDER - if h { BAR } else { 0 },
        )
    }

    fn bar_rects(&self, size: Size) -> (Option<Rect>, Option<Rect>) {
        let (v, h) = self.bars(size);
        let client = self.client(size);
        (
            v.then(|| Rect::new(client.right(), client.y, BAR, client.height)),
            h.then(|| Rect::new(client.x, client.bottom(), client.width, BAR)),
        )
    }

    fn sync(&mut self) {
        let client = self.client(self.size);
        self.vscroll.set_range(self.content.height, client.height);
        self.hscroll.set_range(self.content.width, client.width);
    }
}

impl Default for ScrollBox {
    fn default() -> Self {
        Self::new()
    }
}

impl Container for ScrollBox {}

impl<M> WidgetImpl<M> for ScrollBox {
    fn base(&self) -> &Base {
        &self.base
    }

    fn base_mut(&mut self) -> &mut Base {
        &mut self.base
    }

    fn accessible(&self) -> Accessible {
        Accessible {
            role: Role::Panel,
            name: String::new(),
            value: None,
            checked: None,
            description: None,
        }
    }

    fn is_container(&self) -> bool {
        true
    }

    /// Children are placed in client coordinates, inside the border (as in VCL).
    fn align_rect(&self, size: Size, _font: Option<&Font>, _style: TextStyle) -> Rect {
        Rect::from_origin_size(Point::default(), self.client(size).size())
    }

    fn min_child_size(&self, size: Size) -> Option<Size> {
        self.fill_viewport.then(|| self.client(size).size())
    }

    fn children_clip(&self, size: Size) -> Rect {
        self.client(size)
    }

    fn scroll_offset(&self) -> Point {
        self.scroll_position() - Point::new(BORDER, BORDER)
    }

    /// As VCL's `TControlScrollBar.ScrollInView`: the least scrolling that shows the
    /// rectangle's near edge, or its far edge if that fits too.
    fn can_scroll(&self) -> bool {
        let (v, h) = self.bars(self.size);
        v || h
    }

    fn scroll_by(&mut self, dx: i32, dy: i32) -> bool {
        let mut moved = false;
        if dx != 0 {
            moved |= self.hscroll.set_pos(self.hscroll.pos() - dx);
        }
        if dy != 0 {
            moved |= self.vscroll.set_pos(self.vscroll.pos() - dy);
        }
        moved
    }

    fn scroll_into_view(&mut self, rect: Rect) -> bool {
        let client = self.client(self.size);
        let along = |scroll: &mut Scroll, start: i32, end: i32, lo: i32, hi: i32| {
            let pos = scroll.pos();
            if start < lo {
                scroll.set_pos(pos - (lo - start))
            } else if end > hi {
                scroll.set_pos(pos + (end - hi).min(start - lo))
            } else {
                false
            }
        };
        let h = along(
            &mut self.hscroll,
            rect.x,
            rect.right(),
            client.x,
            client.right(),
        );
        let v = along(
            &mut self.vscroll,
            rect.y,
            rect.bottom(),
            client.y,
            client.bottom(),
        );
        h || v
    }

    fn set_content_size(&mut self, size: Size, content: Size) -> bool {
        let before = self.bars(self.size);
        self.size = size;
        self.content = content;
        self.sync();
        before != self.bars(size)
    }

    fn paint(&self, cx: &mut PaintCx<'_>) {
        let s = cx.scheme;
        let rect = cx.rect;
        cx.list().fill_rect(rect, s.button_face);
        cx.edge(rect, Edge::Sunken);
        let size = rect.size();
        let (v, h) = self.bar_rects(size);
        if let Some(bar) = v {
            self.vscroll.paint(cx, bar.translate(rect.origin()));
        }
        if let Some(bar) = h {
            self.hscroll.paint(cx, bar.translate(rect.origin()));
        }
        if let (Some(v), Some(h)) = (v, h) {
            let corner = Rect::new(v.x, h.y, BAR, BAR).translate(rect.origin());
            cx.list().fill_rect(corner, s.button_face);
            crate::frame::paint_scroll_corner_grip(cx, corner);
        }
    }

    fn pointer(&mut self, event: PointerEvent, cx: &mut EventCx<'_, M>) {
        let (v, h) = self.bar_rects(self.size);
        let down = event.kind == PointerKind::Down;
        for (bar, vertical) in [(v, true), (h, false)] {
            let Some(bar) = bar else { continue };
            let scroll = if vertical {
                &mut self.vscroll
            } else {
                &mut self.hscroll
            };
            if scroll.is_pressed() || (down && bar.contains(event.position)) {
                if scroll.pointer(bar, event, cx) {
                    cx.notify = Some(Notify::Layout);
                }
                return;
            }
        }
    }

    fn timer(&mut self, cx: &mut EventCx<'_, M>) {
        let (v, h) = self.bar_rects(self.size);
        for (bar, vertical) in [(v, true), (h, false)] {
            let Some(bar) = bar else { continue };
            let scroll = if vertical {
                &mut self.vscroll
            } else {
                &mut self.hscroll
            };
            if scroll.is_pressed() && scroll.timer(bar, cx) {
                cx.notify = Some(Notify::Layout);
            }
        }
    }

    fn wheel(&mut self, event: crate::widget::WheelEvent, cx: &mut EventCx<'_, M>) -> bool {
        let scrolled = if event.horizontal {
            self.hscroll
                .set_pos(self.hscroll.pos() + event.lines * INCREMENT)
        } else {
            self.vscroll
                .set_pos(self.vscroll.pos() - event.lines * INCREMENT)
        };
        if scrolled {
            cx.notify = Some(Notify::Layout);
        }
        scrolled
    }
}

impl<M> Widget<M> for ScrollBox {}
