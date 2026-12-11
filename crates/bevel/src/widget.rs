//! The widget model (DESIGN.md §3.2, §4): retained widgets addressed by typed handles, laid
//! out with bounds and anchors.

use std::{any::Any, fmt, hash::Hash, marker::PhantomData, ops::BitOr};

use crate::geometry::{Point, Rect, Size};

slotmap::new_key_type! {
    pub(crate) struct WidgetId;
}

/// A typed reference to a widget in the [`Ui`](crate::Ui). Use it with `ui[handle]` to read or
/// change the widget.
pub struct Handle<W> {
    pub(crate) id: WidgetId,
    marker: PhantomData<fn() -> W>,
}

impl<W> Handle<W> {
    pub(crate) fn new(id: WidgetId) -> Self {
        Self {
            id,
            marker: PhantomData,
        }
    }
}

impl<W> Clone for Handle<W> {
    fn clone(&self) -> Self {
        *self
    }
}
impl<W> Copy for Handle<W> {}
impl<W> PartialEq for Handle<W> {
    fn eq(&self, other: &Self) -> bool {
        self.id == other.id
    }
}
impl<W> Eq for Handle<W> {}
impl<W> Hash for Handle<W> {
    fn hash<H: std::hash::Hasher>(&self, state: &mut H) {
        self.id.hash(state);
    }
}
impl<W> fmt::Debug for Handle<W> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Handle<{}>({:?})", std::any::type_name::<W>(), self.id)
    }
}

/// Which edges of its parent a widget keeps a fixed distance to when the parent resizes
/// (VCL's `Anchors`). Combine with `|`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Anchors(u8);

impl Anchors {
    pub const LEFT: Anchors = Anchors(1);
    pub const TOP: Anchors = Anchors(2);
    pub const RIGHT: Anchors = Anchors(4);
    pub const BOTTOM: Anchors = Anchors(8);
    pub const ALL: Anchors = Anchors(15);

    pub const fn contains(self, other: Anchors) -> bool {
        self.0 & other.0 == other.0
    }
}

impl Default for Anchors {
    /// `LEFT | TOP`: the widget stays put.
    fn default() -> Self {
        Anchors::LEFT | Anchors::TOP
    }
}

impl BitOr for Anchors {
    type Output = Anchors;
    fn bitor(self, other: Anchors) -> Anchors {
        Anchors(self.0 | other.0)
    }
}

/// State every widget has.
#[derive(Debug, Clone)]
pub struct Base {
    pub(crate) bounds: Rect,
    pub(crate) anchors: Anchors,
    /// The parent's client size when the widget was added: anchors keep distances relative to it.
    pub(crate) design_parent: Option<Size>,
    pub(crate) enabled: bool,
    pub(crate) visible: bool,
}

impl Default for Base {
    fn default() -> Self {
        Self {
            bounds: Rect::new(0, 0, 75, 25),
            anchors: Anchors::default(),
            design_parent: None,
            enabled: true,
            visible: true,
        }
    }
}

impl Base {
    /// The widget's rectangle inside a parent client area of `parent` size.
    pub(crate) fn layout(&self, parent: Size) -> Rect {
        let design = self.design_parent.unwrap_or(parent);
        let (dw, dh) = (parent.width - design.width, parent.height - design.height);
        let b = self.bounds;
        let a = self.anchors;
        let (x, width) = axis(
            b.x,
            b.width,
            dw,
            a.contains(Anchors::LEFT),
            a.contains(Anchors::RIGHT),
        );
        let (y, height) = axis(
            b.y,
            b.height,
            dh,
            a.contains(Anchors::TOP),
            a.contains(Anchors::BOTTOM),
        );
        Rect::new(x, y, width.max(0), height.max(0))
    }
}

/// Applies anchoring along one axis: `delta` is how much the parent grew.
fn axis(position: i32, size: i32, delta: i32, near: bool, far: bool) -> (i32, i32) {
    match (near, far) {
        (true, true) => (position, size + delta),
        (false, true) => (position + delta, size),
        // Anchored to neither edge: keep the same relative position (VCL behavior).
        (false, false) => (position + delta / 2, size),
        (true, false) => (position, size),
    }
}

/// Adds the builder and setter methods every widget shares.
macro_rules! common_widget_methods {
    () => {
        /// Position and size in logical pixels, relative to the parent's client area.
        pub fn bounds(mut self, x: i32, y: i32, width: i32, height: i32) -> Self {
            self.base.bounds = $crate::geometry::Rect::new(x, y, width, height);
            self
        }

        /// Which parent edges the widget follows when the parent resizes.
        pub fn anchors(mut self, anchors: $crate::widget::Anchors) -> Self {
            self.base.anchors = anchors;
            self
        }

        pub fn enabled(mut self, enabled: bool) -> Self {
            self.base.enabled = enabled;
            self
        }

        pub fn visible(mut self, visible: bool) -> Self {
            self.base.visible = visible;
            self
        }

        pub fn set_bounds(&mut self, x: i32, y: i32, width: i32, height: i32) {
            self.base.bounds = $crate::geometry::Rect::new(x, y, width, height);
        }

        pub fn set_enabled(&mut self, enabled: bool) {
            self.base.enabled = enabled;
        }

        pub fn is_enabled(&self) -> bool {
            self.base.enabled
        }

        pub fn set_visible(&mut self, visible: bool) {
            self.base.visible = visible;
        }

        pub fn is_visible(&self) -> bool {
            self.base.visible
        }
    };
}
pub(crate) use common_widget_methods;

/// What happened with the pointer, relative to one widget.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PointerKind {
    Enter,
    Leave,
    Down,
    Up,
    Move,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PointerEvent {
    pub kind: PointerKind,
    /// Position relative to the widget's top-left corner.
    pub position: Point,
    /// Whether the position is inside the widget.
    pub inside: bool,
}

/// Lets a widget send messages and ask for a repaint while handling an event.
pub struct EventCx<'a, M> {
    pub(crate) queue: &'a mut std::collections::VecDeque<M>,
    pub(crate) redraw: bool,
}

impl<M> EventCx<'_, M> {
    pub fn emit(&mut self, message: M) {
        self.queue.push_back(message);
    }

    pub fn request_redraw(&mut self) {
        self.redraw = true;
    }
}

pub(crate) mod sealed {
    use super::{Base, EventCx, PointerEvent};
    use crate::paint::PaintCx;

    /// The widget interface. Sealed for now: it will open up for custom widgets once it
    /// settles.
    pub trait WidgetImpl<M>: std::any::Any {
        fn base(&self) -> &Base;
        fn base_mut(&mut self) -> &mut Base;
        /// Paints the widget into `cx.rect`.
        fn paint(&self, cx: &mut PaintCx<'_>);
        /// Whether clicking the widget gives it the keyboard focus.
        fn focusable(&self) -> bool {
            false
        }
        fn pointer(&mut self, _event: PointerEvent, _cx: &mut EventCx<'_, M>) {}
    }
}

/// A widget that can be added to a form with [`FormBuilder::add`](crate::FormBuilder::add).
pub trait Widget<M>: sealed::WidgetImpl<M> {}

pub(crate) fn downcast_ref<M: 'static, W: Widget<M>>(widget: &dyn Widget<M>) -> Option<&W> {
    let any: &dyn Any = widget;
    any.downcast_ref()
}

pub(crate) fn downcast_mut<M: 'static, W: Widget<M>>(widget: &mut dyn Widget<M>) -> Option<&mut W> {
    let any: &mut dyn Any = widget;
    any.downcast_mut()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn base(anchors: Anchors) -> Base {
        Base {
            bounds: Rect::new(10, 20, 100, 30),
            anchors,
            design_parent: Some(Size::new(300, 200)),
            ..Base::default()
        }
    }

    #[test]
    fn default_anchors_keep_position_and_size() {
        let rect = base(Anchors::default()).layout(Size::new(400, 260));
        assert_eq!(rect, Rect::new(10, 20, 100, 30));
    }

    #[test]
    fn right_and_bottom_anchors_follow_the_far_edges() {
        let rect = base(Anchors::RIGHT | Anchors::BOTTOM).layout(Size::new(400, 260));
        assert_eq!(rect, Rect::new(110, 80, 100, 30));
    }

    #[test]
    fn opposite_anchors_stretch() {
        let rect = base(Anchors::ALL).layout(Size::new(400, 260));
        assert_eq!(rect, Rect::new(10, 20, 200, 90));
    }

    #[test]
    fn no_anchors_keep_relative_position() {
        let rect = base(Anchors(0)).layout(Size::new(400, 260));
        assert_eq!(rect, Rect::new(60, 50, 100, 30));
    }

    #[test]
    fn shrinking_never_gives_negative_sizes() {
        let rect = base(Anchors::ALL).layout(Size::new(50, 50));
        assert_eq!(rect.size(), Size::new(0, 0));
    }
}
