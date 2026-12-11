//! What widgets and window frames paint with.

use crate::{
    color::Color,
    geometry::{Point, Rect, Size},
    render::DrawList,
    text::{TextPainter, TextStyle},
    theme::classic::Scheme,
};

/// Painting state for one widget (or window frame).
pub struct PaintCx<'a> {
    pub(crate) text: TextPainter<'a>,
    pub(crate) scheme: &'a Scheme,
    /// Where the widget is, in host logical pixels.
    pub(crate) rect: Rect,
    /// Whether the widget has the keyboard focus.
    pub(crate) focused: bool,
}

impl<'a> PaintCx<'a> {
    pub(crate) fn list(&mut self) -> &mut DrawList {
        self.text.list
    }

    pub(crate) fn measure(&self, text: &str, style: TextStyle) -> Size {
        self.text.measure(text, style)
    }

    /// Draws text with its top-left corner at `origin`; see [`TextPainter::draw`].
    pub(crate) fn text(
        &mut self,
        origin: Point,
        text: &str,
        color: Color,
        style: TextStyle,
        underline: Option<usize>,
    ) -> i32 {
        self.text.draw(origin, text, color, style, underline)
    }

    /// Draws disabled ("embossed") text: a highlight copy offset by one pixel, then the shadow.
    pub(crate) fn embossed_text(
        &mut self,
        origin: Point,
        text: &str,
        style: TextStyle,
        underline: Option<usize>,
    ) {
        let (highlight, shadow) = (self.scheme.button_highlight, self.scheme.button_shadow);
        self.text
            .draw(origin + Point::new(1, 1), text, highlight, style, underline);
        self.text.draw(origin, text, shadow, style, underline);
    }

    /// Draws a one-pixel dotted rectangle, like Win32 `DrawFocusRect`.
    pub(crate) fn focus_rect(&mut self, rect: Rect, color: Color) {
        if rect.is_empty() {
            return;
        }
        let list = self.list();
        let mut dot = |x: i32, y: i32| {
            if (x + y) % 2 == 0 {
                list.fill_rect(Rect::new(x, y, 1, 1), color);
            }
        };
        for x in rect.x..rect.right() {
            dot(x, rect.y);
            dot(x, rect.bottom() - 1);
        }
        for y in rect.y + 1..rect.bottom() - 1 {
            dot(rect.x, y);
            dot(rect.right() - 1, y);
        }
    }
}
