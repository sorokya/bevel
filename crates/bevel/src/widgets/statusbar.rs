//! Status bars (comctl32's `msctls_statusbar32`, VCL's `TStatusBar`).
//!
//! Measured on Windows 98, 2000 Explorer and the XP classic WordPad/regedit captures: a
//! 20 px bar (22 px in regedit) with one white row a pixel below its top, panels with a thin
//! sunken bevel from 4 px below the top to the bottom, 2 px apart, text 2 px in and
//! top-aligned, and the size grip in the bottom-right corner when the window can be resized.
//! A simple (one-part) bar has no panel bevel.

use std::fmt;

use crate::{
    geometry::{Point, Rect, Size},
    paint::PaintCx,
    text::{Font, TextStyle},
    theme::{Edge, ThemeMetrics},
    widget::{
        Accessible, Align, Base, EventCx, PointerEvent, PointerKind, Role, Widget,
        common_widget_methods, sealed::WidgetImpl,
    },
    widgets::Alignment,
};

/// The area that resizes the window.
const GRIP_HIT: i32 = 17;

/// The 12×12 grip glyph, measured on Windows 98: `H` highlight and `S` shadow lines.
const GRIP: [&str; 12] = crate::frame::SIZE_GRIP;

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
    link: bool,
    visible: bool,
}

impl StatusPanel {
    /// A 50 px panel (VCL's default width).
    pub fn new(text: impl Into<String>) -> Self {
        Self {
            text: text.into(),
            width: PanelWidth::default(),
            bevel: PanelBevel::Lowered,
            alignment: Alignment::Left,
            link: false,
            visible: true,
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

    /// Sets the panel's bevel style.
    pub fn bevel(mut self, bevel: PanelBevel) -> Self {
        self.bevel = bevel;
        self
    }

    /// Sets the text's alignment inside the panel.
    pub fn alignment(mut self, alignment: Alignment) -> Self {
        self.alignment = alignment;
        self
    }

    /// Draws the panel as a hyperlink (link colour and underline) that reacts to the
    /// pointer. Pair it with [`StatusBar::on_panel_click`] to receive the click.
    pub fn link(mut self, link: bool) -> Self {
        self.link = link;
        self
    }

    /// Whether the panel is a hyperlink.
    pub fn is_link(&self) -> bool {
        self.link
    }

    /// Sets whether the panel is a hyperlink.
    pub fn set_link(&mut self, link: bool) {
        self.link = link;
    }

    /// Whether the panel takes space in the bar (default true).
    pub fn visible(mut self, visible: bool) -> Self {
        self.visible = visible;
        self
    }

    /// Whether the panel takes space in the bar.
    pub fn is_visible(&self) -> bool {
        self.visible
    }

    /// Shows or hides the panel without changing its text or width.
    pub fn set_visible(&mut self, visible: bool) {
        self.visible = visible;
    }
}

/// A bar along the bottom of a form showing status text, in one part or in panels (VCL's
/// `TStatusBar`).
pub struct StatusBar<M = ()> {
    base: Base,
    panels: Vec<StatusPanel>,
    /// One panel across the whole bar (VCL's `SimplePanel`).
    simple: Option<String>,
    size_grip: bool,
    on_panel_click: Option<Box<dyn Fn(usize) -> M>>,
    hovered: Option<usize>,
    held: Option<usize>,
}

impl<M> fmt::Debug for StatusBar<M> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("StatusBar")
            .field("base", &self.base)
            .field("panels", &self.panels)
            .field("simple", &self.simple)
            .field("size_grip", &self.size_grip)
            .finish_non_exhaustive()
    }
}

impl<M> StatusBar<M> {
    /// An empty bar aligned to the bottom, with a size grip.
    ///
    /// # Examples
    ///
    /// ```no_run
    /// # use bevel::{StatusBar, StatusPanel, Ui};
    /// # fn build(ui: &mut Ui<()>) {
    /// ui.form().add(
    ///     StatusBar::new()
    ///         .panel(StatusPanel::new("Ready").width(240))
    ///         .panel(StatusPanel::new("Ln 1, Col 1")),
    /// );
    /// # }
    /// ```
    pub fn new() -> Self {
        let mut base = Base::with_size(150, 20);
        base.align = Align::Bottom;
        Self {
            base,
            panels: Vec::new(),
            simple: None,
            size_grip: true,
            on_panel_click: None,
            hovered: None,
            held: None,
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

    /// How many panels the bar has.
    pub fn panel_count(&self) -> usize {
        self.panels.len()
    }

    /// The text of panel `panel`, if it exists.
    pub fn text(&self, panel: usize) -> Option<&str> {
        self.panels.get(panel).map(|p| p.text.as_str())
    }

    /// Sets panel `panel`'s text without sending a message.
    pub fn set_text(&mut self, panel: usize, text: impl Into<String>) {
        if let Some(p) = self.panels.get_mut(panel) {
            p.text = text.into();
        }
    }

    /// Sets a panel's width.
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

    /// Shows or hides panel `panel` without changing its text or width.
    pub fn set_panel_visible(&mut self, panel: usize, visible: bool) {
        if let Some(p) = self.panels.get_mut(panel) {
            p.visible = visible;
        }
    }

    /// Whether panel `panel` is visible.
    pub fn panel_visible(&self, panel: usize) -> bool {
        self.panels.get(panel).is_some_and(|p| p.visible)
    }

    /// Sets whether panel `panel` is drawn as a hyperlink.
    pub fn set_panel_link(&mut self, panel: usize, link: bool) {
        if let Some(p) = self.panels.get_mut(panel) {
            p.link = link;
        }
    }

    /// Sends `handler(panel_index)` when a linked panel is clicked.
    pub fn on_panel_click(mut self, handler: impl Fn(usize) -> M + 'static) -> Self {
        self.on_panel_click = Some(Box::new(handler));
        self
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

    /// The simple text shown over every panel, if set.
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
        let mut rects = vec![Rect::new(0, metrics.status_top, 0, height); count];
        let visible: Vec<usize> = self
            .panels
            .iter()
            .enumerate()
            .filter(|(_, panel)| panel.visible)
            .map(|(index, _)| index)
            .collect();
        let visible_count = visible.len();
        if visible_count == 0 {
            return rects;
        }
        let gap = metrics.status_gap;
        // A last fixed panel keeps the old "stretch to the end" behaviour only when no
        // panel asks to be a spring. Once springs are used, a fixed last panel stays fixed
        // so a right-hand group can sit at its measured widths (VS.NET's Ln/Col/INS).
        let explicit_spring = visible
            .iter()
            .any(|index| self.panels[*index].width == PanelWidth::Spring);
        let mut widths: Vec<Option<i32>> = visible
            .iter()
            .enumerate()
            .map(|(visible_index, panel_index)| {
                let panel = &self.panels[*panel_index];
                let mode = match panel.width {
                    PanelWidth::Fixed(_)
                        if visible_index + 1 == visible_count && !explicit_spring =>
                    {
                        PanelWidth::Spring
                    }
                    mode => mode,
                };
                match mode {
                    // A configured width includes the gap before an interior panel, as it
                    // always has: measured from the previous panel's right edge.
                    PanelWidth::Fixed(width) => {
                        Some((width - if visible_index == 0 { 0 } else { gap }).max(0))
                    }
                    PanelWidth::Auto => {
                        Some((text_width(&panel.text) + 2 * metrics.status_text_left).max(0))
                    }
                    PanelWidth::Spring => None,
                }
            })
            .collect();
        let gaps = gap * (visible_count as i32 - 1).max(0);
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
        let mut right = 0;
        for (visible_index, (panel_index, width)) in visible.iter().zip(widths).enumerate() {
            let left = if visible_index == 0 {
                right
            } else {
                right + gap
            };
            let width = width.unwrap_or(0);
            rects[*panel_index] = Rect::new(left, metrics.status_top, width, height);
            right = left + width;
        }
        rects
    }

    #[allow(clippy::too_many_arguments)]
    fn paint_text(
        cx: &mut PaintCx<'_>,
        rect: Rect,
        text: &str,
        alignment: Alignment,
        inset: i32,
        color: crate::color::Color,
        centered: bool,
        underline: bool,
    ) {
        let size = cx.measure(text, cx.ui_style());
        let inner = rect.inset(1);
        let x = match alignment {
            Alignment::Left => rect.x + inset,
            Alignment::Center => rect.x + (rect.width - size.width) / 2,
            Alignment::Right => rect.right() - inset - size.width,
        };
        // Classic status bars draw their text at a fixed offset below the bar's top, not
        // centred in the panel: the 20 px WordPad bar and the 22 px regedit bar both put
        // the ink 8 pixels down.
        let y = if centered {
            rect.y + (rect.height - size.height) / 2
        } else {
            rect.y + 2
        };
        cx.list().push_clip(inner);
        cx.text(Point::new(x, y), text, color, cx.ui_style(), None);
        if underline && !text.is_empty() {
            cx.list().fill_rect(
                Rect::new(x, y + size.height - 1, size.width.max(1), 1),
                color,
            );
        }
        cx.list().pop_clip();
    }
}

impl<M> Default for StatusBar<M> {
    fn default() -> Self {
        Self::new()
    }
}

impl<M: 'static> WidgetImpl<M> for StatusBar<M> {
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
                .filter(|p| p.visible)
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
            // Measured on the XP classic WordPad and regedit bars: one white row just
            // inside the top edge, and no other border.
            if rect.height > 1 {
                cx.list().fill_rect(
                    Rect::new(rect.x, rect.y + 1, rect.width, 1),
                    s.button_highlight,
                );
            }
        }
        let rects = self.panel_rects(rect.size(), &metrics, |text| {
            cx.measure(text, cx.ui_style()).width
        });
        let text_color = cx.text_color_named("StatusBar.Background.Normal", s.button_text);
        let inset = metrics.status_text_left;
        if let Some(text) = &self.simple {
            let r = rects[0].translate(rect.origin());
            Self::paint_text(
                cx,
                r,
                text,
                Alignment::Left,
                inset,
                text_color,
                themed,
                false,
            );
        } else {
            let mut first_visible = true;
            for (panel, r) in self.panels.iter().zip(rects) {
                if !panel.visible {
                    continue;
                }
                let r = r.translate(rect.origin());
                if themed && panel.bevel == PanelBevel::Lowered {
                    if !first_visible {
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
                first_visible = false;
                let color = if panel.link {
                    cx.scheme.link
                } else {
                    text_color
                };
                Self::paint_text(
                    cx,
                    r,
                    &panel.text,
                    panel.alignment,
                    inset,
                    color,
                    themed,
                    panel.link && self.base.enabled,
                );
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

    fn pointer(&mut self, event: PointerEvent, cx: &mut EventCx<'_, M>) {
        if !self.base.enabled {
            return;
        }
        let rects = self.panel_rects(self.base.bounds.size(), &cx.metrics, |text| {
            crate::text::measure(cx.font(), text, cx.style).width
        });
        let hit = rects.iter().enumerate().find_map(|(index, rect)| {
            (self.panels[index].visible
                && self.panels[index].link
                && self.on_panel_click.is_some()
                && rect.contains(event.position))
            .then_some(index)
        });
        if self.hovered != hit {
            self.hovered = hit;
            cx.request_redraw();
        }
        match event.kind {
            PointerKind::Down => {
                self.held = hit;
            }
            PointerKind::Up => {
                let held = self.held.take();
                if event.inside
                    && held.is_some()
                    && held == hit
                    && let Some(index) = hit
                    && let Some(handler) = self.on_panel_click.as_ref()
                {
                    let message = handler(index);
                    cx.emit(message);
                }
            }
            PointerKind::Leave => {
                self.held = None;
                if self.hovered.is_some() {
                    self.hovered = None;
                    cx.request_redraw();
                }
            }
            _ => {}
        }
    }

    fn cursor(&self, point: Point) -> crate::widget::Cursor {
        if self.base.enabled && self.on_panel_click.is_some() {
            let rects =
                self.panel_rects(self.base.bounds.size(), &ThemeMetrics::default(), |text| {
                    text.chars().count() as i32 * 8
                });
            if rects.iter().enumerate().any(|(index, rect)| {
                self.panels[index].visible && self.panels[index].link && rect.contains(point)
            }) {
                return crate::widget::Cursor::Hand;
            }
        }
        crate::widget::Cursor::Arrow
    }
}

impl<M: 'static> Widget<M> for StatusBar<M> {}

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
        let bar = StatusBar::<()>::new()
            .panel(StatusPanel::new("a").width(240))
            .panel(StatusPanel::new("b").width(80))
            .panel(StatusPanel::new("c"));
        let rects = bar.panel_rects(Size::new(500, 20), &ThemeMetrics::default(), |_| 0);
        assert_eq!(rects[0], Rect::new(0, 4, 240, 16));
        assert_eq!(rects[1], Rect::new(242, 4, 78, 16));
        assert_eq!(rects[2], Rect::new(322, 4, 178, 16));
        let simple = bar.simple_text("Ready").panel_rects(
            Size::new(500, 20),
            &ThemeMetrics::default(),
            |_| 0,
        );
        assert_eq!(simple, [Rect::new(0, 4, 500, 16)]);
    }

    #[test]
    fn springs_share_the_width_left_by_fixed_and_auto_panels() {
        let bar = StatusBar::<()>::new()
            .panel(StatusPanel::new("spring").spring())
            .panel(StatusPanel::new("auto").auto_width())
            .panel(StatusPanel::new("fixed").width(100));
        // "auto" measures 40 px (plus its 2 px margins) and the last fixed panel keeps its
        // 100 px (98 after the 2 px gap); the spring gets the rest (500 - 4 - 44 - 98 =
        // 354).
        let rects = bar.panel_rects(Size::new(500, 20), &ThemeMetrics::default(), |text| {
            assert_eq!(text, "auto");
            40
        });
        assert_eq!(rects[0], Rect::new(0, 4, 354, 16));
        assert_eq!(rects[1], Rect::new(356, 4, 44, 16), "auto = text + 2×2");
        assert_eq!(rects[2], Rect::new(402, 4, 98, 16), "the fixed right panel");
        // A narrower bar gives the spring less room and keeps the right panels anchored.
        let narrow = bar.panel_rects(Size::new(400, 20), &ThemeMetrics::default(), |_| 40);
        assert_eq!(narrow[0], Rect::new(0, 4, 254, 16));
        assert_eq!(narrow[1], Rect::new(256, 4, 44, 16));
        assert_eq!(narrow[2], Rect::new(302, 4, 98, 16));
    }

    #[test]
    fn springs_follow_a_resize_while_the_fixed_panels_stay_put() {
        let bar = StatusBar::<()>::new()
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
        assert_eq!(wide[1], Rect::new(wide[0].right() + 2, 4, 148, 16));
        assert_eq!(narrow[1], Rect::new(narrow[0].right() + 2, 4, 148, 16));
        assert_eq!(wide[2], Rect::new(wide[1].right() + 2, 4, 42, 16));
        assert_eq!(narrow[2], Rect::new(narrow[1].right() + 2, 4, 42, 16));
    }

    #[test]
    fn hidden_panels_take_no_space_and_visible_ones_close_the_gap() {
        let bar = StatusBar::<()>::new()
            .panel(StatusPanel::new("a").width(100))
            .panel(StatusPanel::new("hidden").width(80).visible(false))
            .panel(StatusPanel::new("b").width(100))
            .panel(StatusPanel::new("c").spring());
        let rects = bar.panel_rects(Size::new(500, 20), &ThemeMetrics::default(), |_| 0);
        assert_eq!(rects[0], Rect::new(0, 4, 100, 16));
        assert_eq!(rects[1], Rect::new(0, 4, 0, 16));
        assert_eq!(rects[2], Rect::new(102, 4, 98, 16));
        assert_eq!(rects[3], Rect::new(202, 4, 298, 16));
    }

    #[test]
    fn the_last_panel_can_be_auto_or_a_spring() {
        let auto = StatusBar::<()>::new()
            .panel(StatusPanel::new("a").width(100))
            .panel(StatusPanel::new("last").auto_width());
        let rects = auto.panel_rects(Size::new(500, 20), &ThemeMetrics::default(), |_| 30);
        assert_eq!(rects[0], Rect::new(0, 4, 100, 16));
        assert_eq!(
            rects[1],
            Rect::new(102, 4, 34, 16),
            "text + 2×2, not the rest"
        );
        let spring = StatusBar::<()>::new()
            .panel(StatusPanel::new("a").width(100))
            .panel(StatusPanel::new("last").spring());
        let rects = spring.panel_rects(Size::new(500, 20), &ThemeMetrics::default(), |_| 0);
        assert_eq!(rects[1], Rect::new(102, 4, 398, 16));
    }
}
