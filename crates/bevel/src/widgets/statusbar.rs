//! Status bars (comctl32's `msctls_statusbar32`, VCL's `TStatusBar`).
//!
//! Measured on Windows 98 and 2000 Explorer: 20 px tall, panels with a thin sunken bevel
//! from 2 px below the top to the bottom, 2 px apart, text 4 px in, and the size grip in
//! the bottom-right corner when the window can be resized.

use crate::{
    geometry::{Point, Rect, Size},
    paint::PaintCx,
    text::{Font, TextStyle},
    theme::{Edge, ThemeMetrics},
    widget::{Accessible, Align, Base, Role, Widget, common_widget_methods, sealed::WidgetImpl},
    widgets::Alignment,
};

/// The area that resizes the window.
const GRIP_HIT: i32 = 17;

/// The 12×12 grip glyph, measured on Windows 98: `H` highlight and `S` shadow lines.
const GRIP: [&str; 12] = [
    "...........H",
    "..........HS",
    ".........HSS",
    "........HSS.",
    ".......HSS.H",
    "......HSS.HS",
    ".....HSS.HSS",
    "....HSS.HSS.",
    "...HSS.HSS.H",
    "..HSS.HSS.HS",
    ".HSS.HSS.HSS",
    "HSS.HSS.HSS.",
];

/// A panel's bevel (VCL's `TStatusPanelBevel`).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub enum PanelBevel {
    /// Sunken (`pbLowered`, the default).
    #[default]
    Lowered,
    /// Raised (`pbRaised`, Win32's `SBT_POPOUT`).
    Raised,
    /// No bevel (`pbNone`).
    None,
}

/// One panel of a [`StatusBar`] (VCL's `TStatusPanel`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StatusPanel {
    text: String,
    width: i32,
    bevel: PanelBevel,
    alignment: Alignment,
}

impl StatusPanel {
    /// A 50 px panel (VCL's default width).
    pub fn new(text: impl Into<String>) -> Self {
        Self {
            text: text.into(),
            width: 50,
            bevel: PanelBevel::Lowered,
            alignment: Alignment::Left,
        }
    }

    /// The panel's width; the last panel always stretches to the end of the bar.
    pub fn width(mut self, width: i32) -> Self {
        self.width = width;
        self
    }

    pub fn bevel(mut self, bevel: PanelBevel) -> Self {
        self.bevel = bevel;
        self
    }

    pub fn alignment(mut self, alignment: Alignment) -> Self {
        self.alignment = alignment;
        self
    }
}

/// A bar along the bottom of a form showing status text, in one part or in panels (VCL's
/// `TStatusBar`).
#[derive(Debug)]
pub struct StatusBar {
    base: Base,
    panels: Vec<StatusPanel>,
    /// One panel across the whole bar (VCL's `SimplePanel`).
    simple: Option<String>,
    size_grip: bool,
}

impl StatusBar {
    /// An empty bar aligned to the bottom, with a size grip.
    pub fn new() -> Self {
        let mut base = Base::with_size(150, 20);
        base.align = Align::Bottom;
        Self {
            base,
            panels: Vec::new(),
            simple: None,
            size_grip: true,
        }
    }

    common_widget_methods!();

    /// Adds a panel.
    pub fn panel(mut self, panel: StatusPanel) -> Self {
        self.panels.push(panel);
        self
    }

    /// Shows `text` in one part across the whole bar instead of the panels.
    pub fn simple_text(mut self, text: impl Into<String>) -> Self {
        self.simple = Some(text.into());
        self
    }

    /// Whether the grip shows in the corner when the window can be resized (VCL's
    /// `SizeGrip`, on by default). It shows only when the bar's bottom-right corner is the
    /// window's.
    pub fn size_grip(mut self, show: bool) -> Self {
        self.size_grip = show;
        self
    }

    pub fn panel_count(&self) -> usize {
        self.panels.len()
    }

    pub fn text(&self, panel: usize) -> Option<&str> {
        self.panels.get(panel).map(|p| p.text.as_str())
    }

    pub fn set_text(&mut self, panel: usize, text: impl Into<String>) {
        if let Some(p) = self.panels.get_mut(panel) {
            p.text = text.into();
        }
    }

    pub fn set_panel_width(&mut self, panel: usize, width: i32) {
        if let Some(p) = self.panels.get_mut(panel) {
            p.width = width;
        }
    }

    /// A panel's configured width. The last panel stretches to the bar's end.
    pub fn panel_width(&self, panel: usize) -> Option<i32> {
        self.panels.get(panel).map(|panel| panel.width)
    }

    /// Switches to one part showing `text`, or back to the panels with `None`.
    pub fn set_simple_text(&mut self, text: Option<String>) {
        self.simple = text;
    }

    pub fn simple(&self) -> Option<&str> {
        self.simple.as_deref()
    }

    /// The panels' rectangles in a bar of `size`: each starts 2 px after the one before,
    /// and the last runs to the end.
    fn panel_rects(&self, size: Size, metrics: &ThemeMetrics) -> Vec<Rect> {
        let height = size.height - metrics.status_top;
        if self.simple.is_some() {
            return vec![Rect::new(0, metrics.status_top, size.width, height)];
        }
        let mut rects = Vec::with_capacity(self.panels.len());
        let mut right = 0;
        for (i, panel) in self.panels.iter().enumerate() {
            let left = if i == 0 {
                0
            } else {
                right + metrics.status_gap
            };
            right = if i + 1 == self.panels.len() {
                size.width
            } else {
                right + panel.width
            };
            rects.push(Rect::new(
                left,
                metrics.status_top,
                (right - left).max(0),
                height,
            ));
        }
        rects
    }

    fn paint_text(
        cx: &mut PaintCx<'_>,
        rect: Rect,
        text: &str,
        alignment: Alignment,
        inset: i32,
        color: crate::color::Color,
    ) {
        let size = cx.measure(text, cx.ui_style());
        let inner = rect.inset(1);
        let x = match alignment {
            Alignment::Left => rect.x + inset,
            Alignment::Center => rect.x + (rect.width - size.width) / 2,
            Alignment::Right => rect.right() - inset - size.width,
        };
        let y = rect.y + (rect.height - size.height) / 2;
        cx.list().push_clip(inner);
        cx.text(Point::new(x, y), text, color, cx.ui_style(), None);
        cx.list().pop_clip();
    }
}

impl Default for StatusBar {
    fn default() -> Self {
        Self::new()
    }
}

impl<M> WidgetImpl<M> for StatusBar {
    fn base(&self) -> &Base {
        &self.base
    }

    fn base_mut(&mut self) -> &mut Base {
        &mut self.base
    }

    fn accessible(&self) -> Accessible {
        let name = match &self.simple {
            Some(text) => text.clone(),
            None => self
                .panels
                .iter()
                .map(|p| p.text.as_str())
                .collect::<Vec<_>>()
                .join(" "),
        };
        Accessible {
            role: Role::StatusBar,
            name,
            value: None,
            checked: None,
            description: None,
        }
    }

    fn size_grip(&self) -> bool {
        self.size_grip
    }

    /// 20 px for the default font: the text, its margins and the top border.
    fn preferred_size(&self, font: Option<&Font>, _style: TextStyle) -> Option<Size> {
        let text = crate::widgets::list::row_height(font);
        Some(Size::new(self.base.bounds.width, (text + 7).max(20)))
    }

    fn preferred_size_themed(
        &self,
        font: Option<&Font>,
        _style: TextStyle,
        metrics: &ThemeMetrics,
    ) -> Option<Size> {
        let text = crate::widgets::list::row_height(font);
        Some(Size::new(
            self.base.bounds.width,
            (text + 7).max(metrics.status_height),
        ))
    }

    fn paint(&self, cx: &mut PaintCx<'_>) {
        let s = cx.scheme;
        let metrics = *cx.metrics();
        let rect = cx.rect;
        let themed = cx.nine_slice_named("StatusBar.Background.Normal", rect);
        if !themed {
            cx.list().fill_rect(rect, s.button_face);
        }
        let rects = self.panel_rects(rect.size(), &metrics);
        let text_color = cx.text_color_named("StatusBar.Background.Normal", s.button_text);
        let inset = metrics.status_text_left;
        if let Some(text) = &self.simple {
            let r = rects[0].translate(rect.origin());
            if !themed {
                cx.edge(r, Edge::SunkenThin);
            }
            Self::paint_text(cx, r, text, Alignment::Left, inset, text_color);
        } else {
            for (i, (panel, r)) in self.panels.iter().zip(rects).enumerate() {
                let r = r.translate(rect.origin());
                if themed && panel.bevel == PanelBevel::Lowered {
                    if i > 0 {
                        let sep = Rect::new(r.x - metrics.status_gap, r.y, 2, r.height);
                        cx.nine_slice_named("StatusBar.PanelSeparator.Normal", sep);
                    }
                } else {
                    match panel.bevel {
                        PanelBevel::Lowered => cx.edge(r, Edge::SunkenThin),
                        PanelBevel::Raised => cx.edge(r, Edge::RaisedThin),
                        PanelBevel::None => {}
                    }
                }
                Self::paint_text(cx, r, &panel.text, panel.alignment, inset, text_color);
            }
        }
        if cx.size_grip {
            let origin = Point::new(
                rect.right() - metrics.status_grip_box,
                rect.bottom() - metrics.status_grip_box,
            );
            let face = Rect::new(
                origin.x,
                origin.y,
                metrics.status_grip_box,
                metrics.status_grip_box,
            );
            if !cx.nine_slice_named("StatusBar.SizeGrip.Normal", face) {
                cx.list().fill_rect(face, s.button_face);
                for (y, row) in GRIP.iter().enumerate() {
                    for (x, c) in row.bytes().enumerate() {
                        let color = match c {
                            b'H' => s.button_highlight,
                            b'S' => s.button_shadow,
                            _ => continue,
                        };
                        let pixel = Rect::new(origin.x + x as i32, origin.y + y as i32, 1, 1);
                        cx.list().fill_rect(pixel, color);
                    }
                }
            }
        }
    }
}

impl<M> Widget<M> for StatusBar {}

/// The part of a status bar of `size` that resizes the window: the bottom-right 17×17.
pub(crate) fn grip_area(size: Size) -> Rect {
    Rect::new(
        size.width - GRIP_HIT,
        size.height - GRIP_HIT,
        GRIP_HIT,
        GRIP_HIT,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn panels_sit_two_pixels_apart_and_the_last_stretches() {
        let bar = StatusBar::new()
            .panel(StatusPanel::new("a").width(240))
            .panel(StatusPanel::new("b").width(80))
            .panel(StatusPanel::new("c"));
        let rects = bar.panel_rects(Size::new(500, 20), &ThemeMetrics::default());
        assert_eq!(rects[0], Rect::new(0, 2, 240, 18));
        assert_eq!(rects[1], Rect::new(242, 2, 78, 18));
        assert_eq!(rects[2], Rect::new(322, 2, 178, 18));
        let simple = bar
            .simple_text("Ready")
            .panel_rects(Size::new(500, 20), &ThemeMetrics::default());
        assert_eq!(simple, [Rect::new(0, 2, 500, 18)]);
    }
}
