//! A scroll bar control on its own (Win32's `SCROLLBAR` class, VCL's `TScrollBar`).

use crate::{
    input::KeyEvent,
    paint::PaintCx,
    scroll::{Orientation, SIZE, Scroll},
    widget::{
        Accessible, Base, EventCx, PointerEvent, Role, Widget, common_widget_methods,
        sealed::WidgetImpl,
    },
};

/// A scroll bar that picks a position in a range, like a slider (VCL's `TScrollBar`). The
/// range is `total` units, of which a `page` is shown at once; the thumb's length is the
/// page's share of the total.
pub struct ScrollBar<M> {
    base: Base,
    scroll: Scroll,
    on_change: Option<Box<dyn Fn(i32) -> M>>,
}

impl<M> std::fmt::Debug for ScrollBar<M> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ScrollBar")
            .field("base", &self.base)
            .field("scroll", &self.scroll)
            .finish_non_exhaustive()
    }
}

impl<M: 'static> ScrollBar<M> {
    /// A horizontal bar, 121×16 (VCL's default), with a range of 100 and a page of 10.
    pub fn horizontal() -> Self {
        Self::new(Orientation::Horizontal)
    }

    /// A vertical bar, 16×121, with a range of 100 and a page of 10.
    ///
    /// # Examples
    ///
    /// ```no_run
    /// # use bevel::{ScrollBar, Ui};
    /// # fn build(ui: &mut Ui<()>) {
    /// ui.form().add(ScrollBar::vertical().range(500, 50).with_position(0));
    /// # }
    /// ```
    pub fn vertical() -> Self {
        Self::new(Orientation::Vertical)
    }

    fn new(orientation: Orientation) -> Self {
        let mut scroll = Scroll::new(orientation);
        scroll.set_range(100, 10);
        let (w, h) = match orientation {
            Orientation::Horizontal => (121, SIZE),
            Orientation::Vertical => (SIZE, 121),
        };
        Self {
            base: Base::with_size(w, h),
            scroll,
            on_change: None,
        }
    }

    common_widget_methods!();

    /// The range: `total` units, `page` of them visible at once.
    pub fn range(mut self, total: i32, page: i32) -> Self {
        self.scroll.set_range(total, page);
        self
    }

    /// Starts the thumb at `position`.
    pub fn with_position(mut self, position: i32) -> Self {
        self.scroll.set_pos(position);
        self
    }

    /// How far the arrows move (VCL's `SmallChange`, 1 by default).
    pub fn small_change(mut self, units: i32) -> Self {
        self.scroll.line = units.max(1);
        self
    }

    /// How far a click on the track moves (VCL's `LargeChange`); the page by default.
    pub fn large_change(mut self, units: i32) -> Self {
        self.scroll.step = Some(units.max(1));
        self
    }

    /// Sends `message(position)` when the user moves the bar.
    pub fn on_change(mut self, message: impl Fn(i32) -> M + 'static) -> Self {
        self.on_change = Some(Box::new(message));
        self
    }

    /// The thumb's current position.
    pub fn position(&self) -> i32 {
        self.scroll.pos()
    }

    /// Moves the bar without sending a message.
    pub fn set_position(&mut self, position: i32) {
        self.scroll.set_pos(position);
    }

    /// Changes the range without sending a message.
    pub fn set_range(&mut self, total: i32, page: i32) {
        self.scroll.set_range(total, page);
    }

    fn bar(&self) -> crate::geometry::Rect {
        crate::geometry::Rect::from_origin_size(Default::default(), self.base.size())
    }

    fn changed(&self, changed: bool, cx: &mut EventCx<'_, M>) {
        if changed {
            if let Some(message) = &self.on_change {
                cx.emit(message(self.scroll.pos()));
            }
            cx.request_redraw();
        }
    }
}

impl<M: 'static> WidgetImpl<M> for ScrollBar<M> {
    fn base(&self) -> &Base {
        &self.base
    }

    fn base_mut(&mut self) -> &mut Base {
        &mut self.base
    }

    fn accessible(&self) -> Accessible {
        Accessible {
            role: Role::ScrollBar,
            name: String::new(),
            value: Some(self.scroll.pos().to_string()),
            checked: None,
            description: None,
        }
    }

    fn focusable(&self) -> bool {
        true
    }

    fn wants(&self) -> crate::widget::Wants {
        crate::widget::Wants {
            keys_first: false,
            arrows: true,
            chars: false,
            all_keys: false,
            enter: false,
            tabs: false,
        }
    }

    fn paint(&self, cx: &mut PaintCx<'_>) {
        let mut scroll = self.scroll;
        scroll.enabled = self.base.enabled;
        let rect = cx.rect;
        scroll.paint(cx, rect);
    }

    fn pointer(&mut self, event: PointerEvent, cx: &mut EventCx<'_, M>) {
        let bar = self.bar();
        let changed = self.scroll.pointer(bar, event, cx);
        self.changed(changed, cx);
    }

    fn timer(&mut self, cx: &mut EventCx<'_, M>) {
        let bar = self.bar();
        let changed = self.scroll.timer(bar, cx);
        self.changed(changed, cx);
    }

    fn key(&mut self, event: &KeyEvent, cx: &mut EventCx<'_, M>) -> bool {
        match self.scroll.key(event) {
            Some(changed) => {
                self.changed(changed, cx);
                true
            }
            None => false,
        }
    }

    fn wheel(&mut self, event: crate::widget::WheelEvent, cx: &mut EventCx<'_, M>) -> bool {
        let pos = self.scroll.pos();
        let lines = if event.horizontal {
            // Only a horizontal bar moves sideways; rightward is forward.
            if self.scroll.orientation != Orientation::Horizontal {
                return false;
            }
            -event.lines
        } else {
            event.lines
        };
        let changed = self.scroll.set_pos(pos - lines * self.scroll.line);
        self.changed(changed, cx);
        changed
    }

    fn focus(&mut self, _focused: bool, _select: bool, cx: &mut EventCx<'_, M>) {
        cx.request_redraw();
    }
}

impl<M: 'static> Widget<M> for ScrollBar<M> {}
