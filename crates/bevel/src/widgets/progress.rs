//! A progress bar (Win32's `msctls_progress32`, VCL's `TProgressBar`).

use crate::{
    geometry::Rect,
    paint::PaintCx,
    scroll::Orientation,
    theme::classic::Edge,
    widget::{Accessible, Base, Role, Widget, common_widget_methods, sealed::WidgetImpl},
};

/// How a [`ProgressBar`] fills its trough.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
#[non_exhaustive]
pub enum ProgressStyle {
    /// VCL's blocks (or one smooth bar with `smooth`).
    #[default]
    Blocks,
    /// Vista's Explorer capacity bar: a flat gray trough with a glossy cyan fill. It is
    /// drawn from the measured Vista Basic capture, not the host theme's progress art.
    Capacity,
}

/// The space between two blocks.
const GAP: i32 = 2;
/// The length of one XP-style progress block.
const XP_BLOCK: i32 = 8;

/// A bar that fills as work goes on (VCL's `TProgressBar`).
///
/// The defaults are VCL's: 150×16, a range of 0 to 100, a step of 10, and the bar drawn as
/// blocks in the highlight color. The frame is a one-pixel sunken edge with a pixel of face
/// inside it; each block is two-thirds as long as the bar is thick, with 2 pixels between
/// blocks; a block that has started is drawn whole (measured on Windows 98 and 2000).
#[derive(Debug)]
pub struct ProgressBar {
    base: Base,
    orientation: Orientation,
    min: i32,
    max: i32,
    position: i32,
    step: i32,
    smooth: bool,
    style: ProgressStyle,
}

impl ProgressBar {
    /// A horizontal bar, 150×16, filling from the left.
    ///
    /// # Examples
    ///
    /// ```no_run
    /// # use bevel::{ProgressBar, Ui};
    /// # fn build(ui: &mut Ui<()>) {
    /// let bar = ui.form().add(ProgressBar::horizontal().range(0, 100));
    /// ui[bar].set_position(40);
    /// # }
    /// ```
    pub fn horizontal() -> Self {
        Self::new(Orientation::Horizontal)
    }

    /// A vertical bar, 16×150, filling from the bottom.
    pub fn vertical() -> Self {
        Self::new(Orientation::Vertical)
    }

    fn new(orientation: Orientation) -> Self {
        let (w, h) = match orientation {
            Orientation::Horizontal => (150, 16),
            Orientation::Vertical => (16, 150),
        };
        Self {
            base: Base::with_size(w, h),
            orientation,
            min: 0,
            max: 100,
            position: 0,
            step: 10,
            smooth: false,
            style: ProgressStyle::Blocks,
        }
    }

    common_widget_methods!();

    /// The range, `min` to `max`.
    pub fn range(mut self, min: i32, max: i32) -> Self {
        self.set_range(min, max);
        self
    }

    /// Starts the bar at `position`.
    pub fn position(mut self, position: i32) -> Self {
        self.set_position(position);
        self
    }

    /// How far [`step_it`](Self::step_it) moves (VCL's `Step`, 10).
    pub fn step(mut self, step: i32) -> Self {
        self.step = step;
        self
    }

    /// One solid bar instead of blocks (`PBS_SMOOTH`).
    pub fn smooth(mut self, smooth: bool) -> Self {
        self.smooth = smooth;
        self
    }

    /// The fill style; [`ProgressStyle::Capacity`] is the Vista Explorer drive-capacity bar.
    pub fn style(mut self, style: ProgressStyle) -> Self {
        self.style = style;
        self
    }

    /// The bar's drawing style.
    pub fn get_style(&self) -> ProgressStyle {
        self.style
    }

    /// The bar's current position.
    pub fn get_position(&self) -> i32 {
        self.position
    }

    /// Clamped to the range.
    pub fn set_position(&mut self, position: i32) {
        self.position = position.clamp(self.min, self.max);
    }

    /// Sets the smallest and largest positions.
    pub fn set_range(&mut self, min: i32, max: i32) {
        self.min = min;
        self.max = max.max(min);
        self.set_position(self.position);
    }

    /// The smallest and largest positions.
    pub fn get_range(&self) -> (i32, i32) {
        (self.min, self.max)
    }

    /// Moves by `delta`, stopping at the ends (VCL's `StepBy`).
    pub fn step_by(&mut self, delta: i32) {
        self.set_position(self.position.saturating_add(delta));
    }

    /// Moves by the step; past the maximum it starts again from the minimum, as
    /// `PBM_STEPIT` does.
    pub fn step_it(&mut self) {
        let next = self.position.saturating_add(self.step);
        self.position = if next > self.max {
            self.min + (next - self.max - 1).rem_euclid(self.max - self.min + 1)
        } else {
            next.max(self.min)
        };
    }

    /// How many of `length` pixels are filled: `MulDiv`, rounded to the nearest pixel.
    fn filled(&self, length: i32) -> i32 {
        let span = self.max - self.min;
        if span <= 0 {
            return 0;
        }
        let done = i64::from(self.position - self.min) * i64::from(length);
        ((done * 2 + i64::from(span)) / (2 * i64::from(span))) as i32
    }
}

impl<M: 'static> WidgetImpl<M> for ProgressBar {
    fn base(&self) -> &Base {
        &self.base
    }

    fn base_mut(&mut self) -> &mut Base {
        &mut self.base
    }

    fn accessible(&self) -> Accessible {
        Accessible {
            role: Role::ProgressBar,
            name: String::new(),
            value: Some(self.position.to_string()),
            checked: None,
            description: None,
        }
    }

    fn paint(&self, cx: &mut PaintCx<'_>) {
        let rect = cx.rect;
        let vertical = self.orientation == Orientation::Vertical;
        if self.style == ProgressStyle::Capacity {
            self.paint_capacity(cx, rect, vertical);
            return;
        }
        let (track, chunk, smooth_chunk) = if vertical {
            (
                "Progress.Track.Vertical",
                "Progress.Chunk.Vertical",
                "Progress.Chunk.SmoothVertical",
            )
        } else {
            (
                "Progress.Track.Normal",
                "Progress.Chunk.Normal",
                "Progress.Chunk.Smooth",
            )
        };
        let themed = cx.nine_slice_named(track, rect);
        if !themed {
            let (face, bar) = (cx.scheme.button_face, cx.scheme.highlight);
            cx.list().fill_rect(rect, face);
            cx.edge(rect, Edge::SunkenThin);
            let inner = rect.inset(2);
            if inner.is_empty() {
                return;
            }
            let (length, thickness) = if vertical {
                (inner.height, inner.width)
            } else {
                (inner.width, inner.height)
            };
            let filled = self.filled(length);
            let span = |start: i32, len: i32| {
                if vertical {
                    Rect::new(inner.x, inner.bottom() - start - len, inner.width, len)
                } else {
                    Rect::new(inner.x + start, inner.y, len, inner.height)
                }
            };
            let list = cx.list();
            if self.smooth {
                list.fill_rect(span(0, filled), bar);
                return;
            }
            let block = ((thickness * 2 + 1) / 3).max(1);
            let mut start = 0;
            while start < filled {
                list.fill_rect(span(start, block.min(length - start)), bar);
                start += block + GAP;
            }
            return;
        }

        let inner = rect.inset(2);
        if inner.is_empty() {
            return;
        }
        let length = if vertical { inner.height } else { inner.width };
        let filled = self.filled(length);
        let gap = cx.metrics().progress_gap;
        let span = |start: i32, len: i32| {
            if vertical {
                Rect::new(inner.x, inner.bottom() - start - len, inner.width, len)
            } else {
                Rect::new(inner.x + start, inner.y, len, inner.height)
            }
        };
        if self.smooth {
            cx.nine_slice_named(smooth_chunk, span(0, filled));
            return;
        }
        // XP's chunked bar repeats a 12 px gradient block with 2 px gaps. Stretch the
        // block across the bar's thickness so it fits any height.
        let block = XP_BLOCK.min(length.max(1));
        let mut start = 0;
        while start < filled {
            cx.nine_slice_named(chunk, span(start, block.min(length - start)));
            start += block + gap;
        }
    }
}

impl ProgressBar {
    /// The measured Vista Basic capacity bar: light trough, rim and glossy fill (the scheme
    /// keeps the measured light values by default and darkens them in dark schemes).
    fn paint_capacity(&self, cx: &mut PaintCx<'_>, rect: Rect, vertical: bool) {
        let s = cx.scheme;
        let list = cx.list();
        list.fill_rect(rect, s.capacity_track);
        let rim = s.capacity_rim;
        list.fill_rect(Rect::new(rect.x, rect.y, rect.width, 1), rim);
        list.fill_rect(Rect::new(rect.x, rect.bottom() - 1, rect.width, 1), rim);
        list.fill_rect(Rect::new(rect.x, rect.y, 1, rect.height), rim);
        list.fill_rect(Rect::new(rect.right() - 1, rect.y, 1, rect.height), rim);
        let inner = rect.inset(2);
        if inner.is_empty() {
            return;
        }
        let length = if vertical { inner.height } else { inner.width };
        let filled = self.filled(length);
        if filled <= 0 {
            return;
        }
        let fill = if vertical {
            Rect::new(inner.x, inner.bottom() - filled, inner.width, filled)
        } else {
            Rect::new(inner.x, inner.y, filled, inner.height)
        };
        list.fill_gradient_v(fill, s.capacity_fill, s.capacity_fill_dark);
        let highlight = if vertical {
            Rect::new(
                fill.x,
                fill.bottom() - 2.min(fill.height),
                fill.width,
                2.min(fill.height),
            )
        } else {
            Rect::new(fill.x, fill.y, fill.width, 2.min(fill.height))
        };
        list.fill_rect(highlight, s.capacity_highlight);
    }
}

impl<M: 'static> Widget<M> for ProgressBar {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn capacity_style_is_opt_in() {
        let bar = ProgressBar::horizontal().style(ProgressStyle::Capacity);
        assert_eq!(bar.get_style(), ProgressStyle::Capacity);
        assert_eq!(ProgressBar::horizontal().get_style(), ProgressStyle::Blocks);
    }

    #[test]
    fn step_it_wraps_and_step_by_stops() {
        let mut bar = ProgressBar::horizontal().position(90);
        bar.step_it();
        assert_eq!(bar.get_position(), 100);
        bar.step_it();
        assert_eq!(bar.get_position(), 9);
        bar.step_by(1000);
        assert_eq!(bar.get_position(), 100);
        bar.step_by(-1000);
        assert_eq!(bar.get_position(), 0);
    }

    #[test]
    fn fills_like_muldiv() {
        // Windows 98's 42 % bar: 260 pixels inside, 109 filled.
        let bar = ProgressBar::horizontal().position(42);
        assert_eq!(bar.filled(260), 109);
        assert_eq!(bar.filled(146), 61);
    }
}
