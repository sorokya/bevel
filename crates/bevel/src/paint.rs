//! What widgets and window frames paint with.

use crate::{
    color::Color,
    geometry::{Point, Rect, Size},
    image::Image,
    render::DrawList,
    text::{TextPainter, TextStyle},
    theme::classic::{Edge, Scheme, draw_edge},
};

/// Painting state for one widget (or window frame).
pub struct PaintCx<'a> {
    pub(crate) text: TextPainter<'a>,
    pub(crate) scheme: &'a Scheme,
    /// Where the widget is, in host logical pixels.
    pub(crate) rect: Rect,
    /// Whether the widget has the keyboard focus in the active form.
    pub(crate) focused: bool,
    /// Whether `&` underlines are drawn (keyboard cues).
    pub(crate) show_accel: bool,
    /// Whether focus rectangles are drawn (keyboard cues).
    pub(crate) show_focus: bool,
    /// Whether this is the button Enter clicks: it gets the dark outline.
    pub(crate) is_default: bool,
    /// Whether the caret is in the visible half of its blink.
    pub(crate) caret_on: bool,
    /// Whether the widget shows the window's size grip (a status bar in the corner).
    pub(crate) size_grip: bool,
}

impl<'a> PaintCx<'a> {
    pub(crate) fn list(&mut self) -> &mut DrawList {
        self.text.list
    }

    pub(crate) fn measure(&self, text: &str, style: TextStyle) -> Size {
        self.text.measure(text, style)
    }

    /// The underline index to draw, if accelerators are shown.
    pub(crate) fn underline(&self, underline: Option<usize>) -> Option<usize> {
        underline.filter(|_| self.show_accel)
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
        let underline = self.underline(underline);
        self.text.draw(origin, text, color, style, underline)
    }

    /// Draws a caption the way the widget's enabled state calls for: normal, or embossed
    /// when disabled.
    pub(crate) fn caption_text(
        &mut self,
        origin: Point,
        text: &str,
        color: Color,
        enabled: bool,
        underline: Option<usize>,
    ) {
        let style = TextStyle::default();
        if enabled {
            self.text(origin, text, color, style, underline);
        } else {
            self.embossed_text(origin, text, style, underline);
        }
    }

    /// Draws disabled ("embossed") text: a highlight copy offset by one pixel, then the shadow.
    pub(crate) fn embossed_text(
        &mut self,
        origin: Point,
        text: &str,
        style: TextStyle,
        underline: Option<usize>,
    ) {
        let underline = self.underline(underline);
        let (highlight, shadow) = (self.scheme.button_highlight, self.scheme.button_shadow);
        self.text
            .draw(origin + Point::new(1, 1), text, highlight, style, underline);
        self.text.draw(origin, text, shadow, style, underline);
    }

    /// Draws `image` stretched over `dest`.
    pub(crate) fn image(&mut self, dest: Rect, image: &Image) {
        let source = Rect::from_origin_size(Point::default(), image.size());
        self.image_part(dest, image, source, Color::rgb(0xffffff));
    }

    /// Draws the part `source` of `image` (in image pixels) stretched over `dest`,
    /// multiplied by `tint`.
    pub(crate) fn image_part(&mut self, dest: Rect, image: &Image, source: Rect, tint: Color) {
        let Some(region) = self.text.cache.image(self.text.atlas, image) else {
            return;
        };
        // The atlas copy may be scaled down: map `source` onto it.
        let (w, h) = (image.width() as i32, image.height() as i32);
        let texels = if (region.width, region.height) == (w, h) {
            source.translate(region.origin())
        } else {
            let x = |v: i32| region.x + v * region.width / w;
            let y = |v: i32| region.y + v * region.height / h;
            Rect::new(
                x(source.x),
                y(source.y),
                x(source.right()) - x(source.x),
                y(source.bottom()) - y(source.y),
            )
        };
        self.text.list.image(dest, texels, tint);
    }

    /// Draws `image` at `origin` grayed out the Win2000 way: its mask embossed in the
    /// highlight and shadow colors, like disabled toolbar buttons and menu images.
    pub(crate) fn disabled_image(&mut self, origin: Point, image: &Image) {
        let mask = image.disabled_mask().clone();
        let source = Rect::from_origin_size(Point::default(), mask.size());
        let (highlight, shadow) = (self.scheme.button_highlight, self.scheme.button_shadow);
        let dest = source.translate(origin);
        self.image_part(dest.translate(Point::new(1, 1)), &mask, source, highlight);
        self.image_part(dest, &mask, source, shadow);
    }

    /// Draws a 3D edge in the scheme's colors.
    pub(crate) fn edge(&mut self, rect: Rect, edge: Edge) {
        let scheme = self.scheme;
        draw_edge(self.text.list, rect, edge, scheme);
    }

    /// Draws a one-pixel dotted rectangle, like Win32 `DrawFocusRect`, if focus rectangles
    /// are shown.
    pub(crate) fn focus_rect(&mut self, rect: Rect) {
        // DrawFocusRect inverts; on the Classic faces that reads as black dots.
        let color = self.scheme.button_text;
        self.focus_rect_colored(rect, color);
    }

    /// A focus rectangle over `background`: DrawFocusRect inverts what is under it, so on
    /// a highlighted row the dots are the highlight's inverse (#FFFF7F on navy).
    pub(crate) fn focus_rect_over(&mut self, rect: Rect, background: crate::color::Color) {
        self.focus_rect_colored(rect, background.inverted());
    }

    fn focus_rect_colored(&mut self, rect: Rect, color: crate::color::Color) {
        if rect.is_empty() || !self.show_focus {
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
