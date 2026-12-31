//! Splitters (VCL's `TSplitter`): a bar between aligned widgets that resizes the one before
//! it. While it is dragged, a dithered bar shows where it will go (VCL's `rsPattern`, drawn
//! with an inverting halftone brush); the widget is resized when the button is released.

use crate::{
    geometry::Point,
    paint::PaintCx,
    widget::{
        Accessible, Align, Base, Cursor, DragPhase, EventCx, Notify, PointerEvent, PointerKind,
        Role, Widget, common_widget_methods, sealed::WidgetImpl,
    },
};

/// A bar that resizes the aligned widget before it (VCL's `TSplitter`): 3 px wide, aligned
/// to the left by default. Put it after the widget it resizes, with the same alignment.
#[derive(Debug)]
pub struct Splitter {
    base: Base,
    min_size: i32,
    auto_snap: bool,
    show_grip: bool,
    /// Where the drag started, in widget coordinates.
    start: Option<Point>,
}

impl Splitter {
    /// A vertical splitter with a grip.
    ///
    /// # Examples
    ///
    /// ```no_run
    /// # use bevel::{Splitter, Ui};
    /// # fn build(ui: &mut Ui<()>) {
    /// ui.form().add(Splitter::new());
    /// # }
    /// ```
    pub fn new() -> Self {
        let mut base = Base::with_size(3, 100);
        base.align = Align::Left;
        Self {
            base,
            min_size: 30,
            auto_snap: true,
            show_grip: true,
            start: None,
        }
    }

    common_widget_methods!();

    /// The smallest size the resized widget, and the space left over, can get (30).
    pub fn min_size(mut self, min: i32) -> Self {
        self.min_size = min.max(0);
        self
    }

    /// Draws the theme's grip glyph on the bar (on by default). A plain bar turns it off.
    pub fn grip(mut self, show: bool) -> Self {
        self.show_grip = show;
        self
    }

    /// Whether dragging below the minimum size collapses the neighbor (VCL's `AutoSnap`,
    /// on by default).
    pub fn auto_snap(mut self, snap: bool) -> Self {
        self.auto_snap = snap;
        self
    }

    fn horizontal(&self) -> bool {
        matches!(self.base.align, Align::Top | Align::Bottom)
    }
}

impl Default for Splitter {
    fn default() -> Self {
        Self::new()
    }
}

impl<M> WidgetImpl<M> for Splitter {
    fn base(&self) -> &Base {
        &self.base
    }

    fn base_mut(&mut self) -> &mut Base {
        &mut self.base
    }

    fn accessible(&self) -> Accessible {
        Accessible {
            role: Role::Splitter,
            name: String::new(),
            value: None,
            checked: None,
            description: None,
        }
    }

    fn cursor(&self, _point: Point) -> Cursor {
        if self.horizontal() {
            Cursor::ResizeVertical
        } else {
            Cursor::ResizeHorizontal
        }
    }

    fn paint(&self, cx: &mut PaintCx<'_>) {
        let rect = cx.rect;
        let (name, grip) = if self.horizontal() {
            ("Splitter.Horiz.Normal", "Splitter.GripHorz.Normal")
        } else {
            ("Splitter.Vert.Normal", "Splitter.GripVert.Normal")
        };
        if cx.nine_slice_named(name, rect) {
            // The grip is a TrueSize glyph centered on the stretched bar.
            if self.show_grip {
                cx.nine_slice_named(grip, rect);
            }
        } else {
            let face = cx.scheme.button_face;
            cx.list().fill_rect(rect, face);
        }
    }

    fn pointer(&mut self, event: PointerEvent, cx: &mut EventCx<'_, M>) {
        let horizontal = self.horizontal();
        let delta = |start: Point| {
            let d = event.position - start;
            if horizontal { d.y } else { d.x }
        };
        match event.kind {
            PointerKind::Down => {
                self.start = Some(event.position);
                cx.notify = Some(Notify::Split {
                    delta: 0,
                    min: self.min_size,
                    snap: self.auto_snap,
                    phase: DragPhase::Start,
                });
            }
            PointerKind::Move | PointerKind::Enter | PointerKind::Leave => {
                if let Some(start) = self.start {
                    cx.notify = Some(Notify::Split {
                        delta: delta(start),
                        min: self.min_size,
                        snap: self.auto_snap,
                        phase: DragPhase::Move,
                    });
                }
            }
            PointerKind::Up => {
                if let Some(start) = self.start.take() {
                    cx.notify = Some(Notify::Split {
                        delta: delta(start),
                        min: self.min_size,
                        snap: self.auto_snap,
                        phase: DragPhase::End,
                    });
                }
            }
        }
    }
}

impl<M> Widget<M> for Splitter {}
