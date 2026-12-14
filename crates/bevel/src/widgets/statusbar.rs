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

/// How a panel gets its width (VCL's `TStatusPanel` width plus Win32 `SB_SETPARTS`'s -1
/// spring convention).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum PanelWidth {
    /// A fixed logical-pixel width (VCL's default 50).
    Fixed(i32),
    /// Wide enough for the panel's text and its margins.
    Auto,
    /// Shares the width left over after the fixed and auto panels; several springs share it
    /// equally (Win32's -1 part width).
    Spring,
}

impl Default for PanelWidth {
    fn default() -> Self {
        Self::Fixed(50)
    }
}

/// One panel of a [`StatusBar`] (VCL's `TStatusPanel`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StatusPanel {
    text: String,
    width: PanelWidth,
    bevel: PanelBevel,
    alignment: Alignment,
}

impl StatusPanel {
    /// A 50 px panel (VCL's default width).
    pub fn new(text: impl Into<String>) -> Self {
        Self {
            text: text.into(),
            width: PanelWidth::default(),
            bevel: PanelBevel::Lowered,
            alignment: Alignment::Left,
        }
    }

    /// The panel's fixed width. Without an explicit spring the last panel stretches to the
    /// end of the bar, as it always has.
    pub fn width(mut self, width: i32) -> Self {
        self.width = PanelWidth::Fixed(width);
        self
    }

    /// The panel's width mode.
    pub fn width_mode(mut self, width: PanelWidth) -> Self {
        self.width = width;
        self
    }

    /// A panel wide enough for its text and margins.
    pub fn auto_width(mut self) -> Self {
        self.width = PanelWidth::Auto;
        self
    }

    /// A panel that shares the leftover width with the other springs.
    pub fn spring(mut self) -> Self {
        self.width = PanelWidth::Spring;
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
            p.width = PanelWidth::Fixed(width);
        }
    }

    /// Sets a panel's width mode (fixed, auto or spring).
    pub fn set_panel_width_mode(&mut self, panel: usize, width: PanelWidth) {
        if let Some(p) = self.panels.get_mut(panel) {
            p.width = width;
        }
    }

    /// A panel's configured fixed width. Auto and spring panels have none. A last fixed
    /// panel still stretches to the bar's end when no panel asks to be a spring.
    pub fn panel_width(&self, panel: usize) -> Option<i32> {
        match self.panels.get(panel)?.width {
            PanelWidth::Fixed(width) => Some(width),
            PanelWidth::Auto | PanelWidth::Spring => None,
        }
    }

    /// A panel's width mode.
    pub fn panel_width_mode(&self, panel: usize) -> Option<PanelWidth> {
        self.panels.get(panel).map(|panel| panel.width)
    }

    /// Switches to one part showing `text`, or back to the panels with `None`.
    pub fn set_simple_text(&mut self, text: Option<String>) {
        self.simple = text;
    }

    pub fn simple(&self) -> Option<&str> {
        self.simple.as_deref()
    }

    /// The panels' rectangles in a bar of `size`: fixed and auto panels keep their width,
    /// springs share what is left, and the last panel stretches unless it asks for `Auto`
    /// or `Spring`. Panels start 2 px after the one before.
    fn panel_rects(
        &self,
        size: Size,
        metrics: &ThemeMetrics,
        text_width: impl Fn(&str) -> i32,
    ) -> Vec<Rect> {
        let height = size.height - metrics.status_top;
        if self.simple.is_some() {
            return vec![Rect::new(0, metrics.status_top, size.width, height)];
        }
        let count = self.panels.len();
        let gap = metrics.status_gap;
        // A last fixed panel keeps the old "stretch to the end" behaviour only when no
        // panel asks to be a spring. Once springs are used, a fixed last panel stays fixed
        // so a right-hand group can sit at its measured widths (VS.NET's Ln/Col/INS).
        let explicit_spring = self
            .panels
            .iter()
            .any(|panel| panel.width == PanelWidth::Spring);
        let mut widths: Vec<Option<i32>> = self
            .panels
            .iter()
            .enumerate()
            .map(|(index, panel)| {
                let mode = match panel.width {
                    PanelWidth::Fixed(_) if index + 1 == count && !explicit_spring => {
                        PanelWidth::Spring
                    }
                    mode => mode,
                };
                match mode {
                    // A configured width includes the gap before an interior panel, as it
                    // always has: measured from the previous panel's right edge.
                    PanelWidth::Fixed(width) => {
                        Some((width - if index == 0 { 0 } else { gap }).max(0))
                    }
                    PanelWidth::Auto => {
                        Some((text_width(&panel.text) + 2 * metrics.status_text_left).max(0))
                    }
                    PanelWidth::Spring => None,
                }
            })
            .collect();
        let gaps = gap * (count as i32 - 1).max(0);
        let content = (size.width - gaps).max(0);
        let fixed: i32 = widths.iter().flatten().sum();
        let springs = widths.iter().filter(|width| width.is_none()).count() as i32;
        if springs > 0 {
            let remaining = (content - fixed).max(0);
            let share = remaining / springs;
            let extra = remaining % springs;
            let mut spring = 0;
            for width in &mut widths {
                if width.is_none() {
                    *width = Some(share + i32::from(spring < extra));
                    spring += 1;
                }
            }
        }
        let mut rects = Vec::with_capacity(count);
        let mut right = 0;
        for (index, width) in widths.into_iter().enumerate() {
            let left = if index == 0 { right } else { right + gap };
            let width = width.unwrap_or(0);
            rects.push(Rect::new(left, metrics.status_top, width, height));
            right = left + width;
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
        let rects = self.panel_rects(rect.size(), &metrics, |text| {
            cx.measure(text, cx.ui_style()).width
        });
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
        let rects = bar.panel_rects(Size::new(500, 20), &ThemeMetrics::default(), |_| 0);
        assert_eq!(rects[0], Rect::new(0, 2, 240, 18));
        assert_eq!(rects[1], Rect::new(242, 2, 78, 18));
        assert_eq!(rects[2], Rect::new(322, 2, 178, 18));
        let simple = bar.simple_text("Ready").panel_rects(
            Size::new(500, 20),
            &ThemeMetrics::default(),
            |_| 0,
        );
        assert_eq!(simple, [Rect::new(0, 2, 500, 18)]);
    }

    #[test]
    fn springs_share_the_width_left_by_fixed_and_auto_panels() {
        let bar = StatusBar::new()
            .panel(StatusPanel::new("spring").spring())
            .panel(StatusPanel::new("auto").auto_width())
            .panel(StatusPanel::new("fixed").width(100));
        // "auto" measures 40 px (plus its 4 px margins) and the last fixed panel keeps its
        // 100 px (98 after the 2 px gap); the spring gets the rest (500 - 4 - 48 - 98 =
        // 350).
        let rects = bar.panel_rects(Size::new(500, 20), &ThemeMetrics::default(), |text| {
            assert_eq!(text, "auto");
            40
        });
        assert_eq!(rects[0], Rect::new(0, 2, 350, 18));
        assert_eq!(rects[1], Rect::new(352, 2, 48, 18), "auto = text + 2×4");
        assert_eq!(rects[2], Rect::new(402, 2, 98, 18), "the fixed right panel");
        // A narrower bar gives the spring less room and keeps the right panels anchored.
        let narrow = bar.panel_rects(Size::new(400, 20), &ThemeMetrics::default(), |_| 40);
        assert_eq!(narrow[0], Rect::new(0, 2, 250, 18));
        assert_eq!(narrow[1], Rect::new(252, 2, 48, 18));
        assert_eq!(narrow[2], Rect::new(302, 2, 98, 18));
    }

    #[test]
    fn springs_follow_a_resize_while_the_fixed_panels_stay_put() {
        let bar = StatusBar::new()
            .panel(StatusPanel::new("message").spring())
            .panel(StatusPanel::new("Ln 1, Col 1").width(150))
            .panel(StatusPanel::new("INS").width(44));
        let wide = bar.panel_rects(Size::new(800, 20), &ThemeMetrics::default(), |_| 0);
        let narrow = bar.panel_rects(Size::new(500, 20), &ThemeMetrics::default(), |_| 0);
        assert_eq!(
            wide[0].width - narrow[0].width,
            300,
            "the spring takes the resize"
        );
        assert_eq!(wide[1], Rect::new(wide[0].right() + 2, 2, 148, 18));
        assert_eq!(narrow[1], Rect::new(narrow[0].right() + 2, 2, 148, 18));
        assert_eq!(wide[2], Rect::new(wide[1].right() + 2, 2, 42, 18));
        assert_eq!(narrow[2], Rect::new(narrow[1].right() + 2, 2, 42, 18));
    }

    #[test]
    fn the_last_panel_can_be_auto_or_a_spring() {
        let auto = StatusBar::new()
            .panel(StatusPanel::new("a").width(100))
            .panel(StatusPanel::new("last").auto_width());
        let rects = auto.panel_rects(Size::new(500, 20), &ThemeMetrics::default(), |_| 30);
        assert_eq!(rects[0], Rect::new(0, 2, 100, 18));
        assert_eq!(
            rects[1],
            Rect::new(102, 2, 38, 18),
            "text + 2×4, not the rest"
        );
        let spring = StatusBar::new()
            .panel(StatusPanel::new("a").width(100))
            .panel(StatusPanel::new("last").spring());
        let rects = spring.panel_rects(Size::new(500, 20), &ThemeMetrics::default(), |_| 0);
        assert_eq!(rects[1], Rect::new(102, 2, 398, 18));
    }
}
