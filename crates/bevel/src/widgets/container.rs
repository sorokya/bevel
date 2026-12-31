//! Container widgets: [`GroupBox`] and [`Panel`]. Add children to them with
//! [`Ui::add`](crate::Ui::add) or [`FormBuilder::add_to`](crate::FormBuilder::add_to); the
//! children's bounds are relative to the container's top-left corner.

use crate::{
    geometry::{Point, Rect, Size},
    paint::PaintCx,
    text::{Font, TextStyle, measure, mnemonic_char, parse_mnemonic},
    theme::Edge,
    widget::{
        Accessible, Base, Container, Mnemonic, Role, Widget, common_widget_methods,
        sealed::WidgetImpl,
    },
};

/// An etched frame with a caption that groups related widgets (VCL's `TGroupBox`). Its
/// accelerator moves the focus to the first widget inside.
#[derive(Debug, Clone)]
pub struct GroupBox {
    base: Base,
    caption: String,
    framed: bool,
}

/// Where a group box caption's text cell starts, from the left edge (measured on Windows 98:
/// the first letter is 10 pixels in).
const GROUP_TEXT_X: i32 = 9;

impl GroupBox {
    /// A 185×105 group box, VCL's default size.
    ///
    /// # Examples
    ///
    /// ```no_run
    /// # use bevel::{CheckBox, GroupBox, Ui};
    /// # fn build(ui: &mut Ui<()>) {
    /// let group = ui.form().add(GroupBox::new("Options"));
    /// ui.form().add_to(group, CheckBox::new("&Word wrap"));
    /// # }
    /// ```
    pub fn new(caption: impl Into<String>) -> Self {
        Self {
            base: Base::with_size(185, 105),
            caption: caption.into(),
            framed: true,
        }
    }

    common_widget_methods!();

    /// Whether the frame and caption are painted. A frameless group box is a
    /// plain container that still exposes its caption to accessibility.
    pub fn framed(mut self, framed: bool) -> Self {
        self.framed = framed;
        self
    }

    /// Sets whether the frame and caption are painted.
    pub fn set_framed(&mut self, framed: bool) {
        self.framed = framed;
    }

    /// Whether the frame and caption are painted.
    pub fn is_framed(&self) -> bool {
        self.framed
    }

    /// The group box's caption.
    pub fn caption(&self) -> &str {
        &self.caption
    }

    /// Sets the caption without sending a message.
    pub fn set_caption(&mut self, caption: impl Into<String>) {
        self.caption = caption.into();
    }
}

impl Container for GroupBox {}

impl<M: 'static> WidgetImpl<M> for GroupBox {
    fn base(&self) -> &Base {
        &self.base
    }

    fn base_mut(&mut self) -> &mut Base {
        &mut self.base
    }

    fn accessible(&self) -> Accessible {
        Accessible {
            role: Role::GroupBox,
            name: parse_mnemonic(&self.caption).0,
            value: None,
            checked: None,
            description: None,
        }
    }

    fn is_container(&self) -> bool {
        true
    }

    fn mnemonic(&self) -> Option<(char, Mnemonic)> {
        mnemonic_char(&self.caption).map(|c| (c, Mnemonic::FocusNext))
    }

    /// Below the caption and inside the frame, as VCL's `AdjustClientRect`.
    fn align_rect(&self, size: Size, font: Option<&Font>, style: TextStyle) -> Rect {
        if !self.framed {
            return Rect::new(0, 0, size.width, size.height);
        }
        let text_height = measure(font, "0", style).height;
        Rect::new(
            2,
            text_height + 2,
            size.width - 4,
            size.height - text_height - 4,
        )
    }

    fn paint(&self, cx: &mut PaintCx<'_>) {
        if !self.framed {
            return;
        }
        let rect = cx.rect;
        let (text, underline) = parse_mnemonic(&self.caption);
        let size = cx.measure(&text, cx.ui_style());
        let line_height = cx.measure("0", cx.ui_style()).height;
        const PART: &str = "Button.GroupBox.Normal";
        let themed = cx.part_named(PART).is_some();
        let caption_in_frame = themed && cx.metrics().group_box_caption_in_frame;
        let text_x = if themed {
            rect.x + cx.content_margins_named(PART).left
        } else {
            rect.x + GROUP_TEXT_X
        };
        if caption_in_frame {
            // XP: a one-pixel rounded frame whose top line passes through the middle of the
            // caption. The line stops just before the caption and resumes just after it, so
            // no fill is painted over the parent (a tab page's gradient shows through).
            let configured = cx.metrics().group_box_line_offset;
            let line = if configured > 0 {
                configured
            } else {
                line_height / 2
            };
            let frame = Rect::new(rect.x, rect.y + line, rect.width, rect.height - line);
            if text.is_empty() {
                cx.nine_slice_named(PART, frame);
            } else {
                // The top band holds the top corners and the split top line; the body
                // starts below the corner radius, so it has no line under the caption.
                let gap_start = text_x - 2;
                let gap_end = text_x + size.width + 1;
                let band = 3.min(frame.height.max(0));
                for clip in [
                    Rect::new(frame.x, frame.y, gap_start - frame.x, band),
                    Rect::new(gap_end, frame.y, frame.right() - gap_end, band),
                    Rect::new(frame.x, frame.y + band, frame.width, frame.height - band),
                ] {
                    if clip.width > 0 && clip.height > 0 {
                        cx.list().push_clip(clip);
                        cx.nine_slice_named(PART, frame);
                        cx.list().pop_clip();
                    }
                }
            }
        } else if !cx.nine_slice_named(PART, rect) {
            // The frame's top line runs one pixel above the middle of the caption's text
            // cell: the measured classic group box has a 13 px cell at y 63 and the line at
            // y 68, while bevel drew it at 69.
            let top = rect.y + (line_height / 2 - 1).max(0);
            cx.edge(
                Rect::new(rect.x, top, rect.width, rect.bottom() - top),
                Edge::Etched,
            );
        }
        if !text.is_empty() {
            if !caption_in_frame {
                // Classic and Vista: the part's top edge is the line, so the caption is
                // painted over a face-colored gap. XP's caption already splits the line.
                let face = cx.scheme.button_face;
                let gap = Rect::new(text_x - 2, rect.y, size.width + 4, line_height);
                cx.list().fill_rect(gap, face);
            }
            let color = if themed && !self.base.enabled {
                cx.scheme.gray_text
            } else {
                // XP's group captions are scheme-tinted (blue on Blue/Silver, brown on
                // Olive); the role wins over the part's literal fallback colour.
                cx.role_color("groupbox_text")
                    .unwrap_or_else(|| cx.text_color_named(PART, cx.scheme.button_text))
            };
            let origin = Point::new(
                text_x,
                if caption_in_frame {
                    // Centre the caption's text cell on the frame line; the XP capture's
                    // glyph cells straddle it (the top line runs through their middle).
                    let configured = cx.metrics().group_box_line_offset;
                    let line = if configured > 0 {
                        configured
                    } else {
                        line_height / 2
                    };
                    rect.y + line - (line_height - 1) / 2 + cx.metrics().group_box_caption_offset
                } else {
                    rect.y
                },
            );
            if themed {
                cx.text(origin, &text, color, cx.ui_style(), underline);
            } else {
                cx.caption_text(origin, &text, color, self.base.enabled, underline);
            }
        }
    }
}

impl<M: 'static> Widget<M> for GroupBox {}

/// A panel's bevel (VCL's `TPanelBevel`).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub enum Bevel {
    /// No bevel.
    #[default]
    None,
    /// Light at the top left, dark at the bottom right.
    Raised,
    /// Dark at the top left, light at the bottom right.
    Lowered,
}

/// A plain rectangular container with optional bevels and a centered caption (VCL's
/// `TPanel`). Panels fill their background with the face color.
#[derive(Debug, Clone)]
pub struct Panel {
    base: Base,
    caption: String,
    bevel_outer: Bevel,
    bevel_inner: Bevel,
    bevel_width: i32,
    border_width: i32,
    /// Draws a sunken input/field frame (`WS_EX_CLIENTEDGE`): a window-white face and
    /// a 2 px sunken edge, ignoring the bevel properties. Used to frame custom fields
    /// such as reference pickers whose value and drop button are separate widgets.
    field: bool,
}

impl Default for Panel {
    fn default() -> Self {
        Self::new()
    }
}

impl Panel {
    /// A 185×41 panel with a raised outer bevel, VCL's defaults.
    ///
    /// # Examples
    ///
    /// ```no_run
    /// # use bevel::{Align, Label, Panel, Ui};
    /// # fn build(ui: &mut Ui<()>) {
    /// let panel = ui.form().add(Panel::new().align(Align::Top));
    /// ui.form().add_to(panel, Label::new("Status"));
    /// # }
    /// ```
    pub fn new() -> Self {
        Self {
            base: Base::with_size(185, 41),
            caption: String::new(),
            bevel_outer: Bevel::Raised,
            bevel_inner: Bevel::None,
            bevel_width: 1,
            border_width: 0,
            field: false,
        }
    }

    common_widget_methods!();

    /// Text centered in the panel.
    pub fn with_caption(mut self, caption: impl Into<String>) -> Self {
        self.caption = caption.into();
        self
    }

    /// Sets the bevel around the panel's outer edge.
    pub fn bevel_outer(mut self, bevel: Bevel) -> Self {
        self.bevel_outer = bevel;
        self
    }

    /// Sets the bevel around the panel's inner edge.
    pub fn bevel_inner(mut self, bevel: Bevel) -> Self {
        self.bevel_inner = bevel;
        self
    }

    /// The width of each bevel in pixels.
    pub fn bevel_width(mut self, width: i32) -> Self {
        self.bevel_width = width.max(1);
        self
    }

    /// Space between the outer and inner bevels.
    pub fn border_width(mut self, width: i32) -> Self {
        self.border_width = width.max(0);
        self
    }

    /// Draws a sunken field frame (white face, 2 px sunken edge) instead of the
    /// panel bevels, like an edit or combo box field. A disabled panel keeps the
    /// button-face background but still shows the sunken frame.
    pub fn field(mut self, field: bool) -> Self {
        self.field = field;
        self
    }

    /// The panel's caption.
    pub fn caption(&self) -> &str {
        &self.caption
    }

    /// Sets the caption without sending a message.
    pub fn set_caption(&mut self, caption: impl Into<String>) {
        self.caption = caption.into();
    }

    /// Sets the bevel around the panel's outer edge.
    pub fn set_bevel_outer(&mut self, bevel: Bevel) {
        self.bevel_outer = bevel;
    }

    /// Sets the bevel around the panel's inner edge.
    pub fn set_bevel_inner(&mut self, bevel: Bevel) {
        self.bevel_inner = bevel;
    }

    /// How far the bevels and border reach in from each edge.
    fn inset(&self) -> i32 {
        if self.field {
            return 2;
        }
        let bevels = [self.bevel_outer, self.bevel_inner]
            .iter()
            .filter(|b| **b != Bevel::None)
            .count() as i32;
        bevels * self.bevel_width + self.border_width
    }
}

impl Container for Panel {}

impl<M: 'static> WidgetImpl<M> for Panel {
    fn base(&self) -> &Base {
        &self.base
    }

    fn base_mut(&mut self) -> &mut Base {
        &mut self.base
    }

    fn accessible(&self) -> Accessible {
        Accessible {
            role: Role::Panel,
            name: self.caption.clone(),
            value: None,
            checked: None,
            description: None,
        }
    }

    fn is_container(&self) -> bool {
        true
    }

    fn align_rect(&self, size: Size, _font: Option<&Font>, _style: TextStyle) -> Rect {
        Rect::new(0, 0, size.width, size.height).inset(self.inset())
    }

    fn paint(&self, cx: &mut PaintCx<'_>) {
        let mut rect = cx.rect;
        if self.field {
            let face = if self.base.enabled {
                cx.scheme.window
            } else {
                cx.scheme.button_face
            };
            cx.list().fill_rect(rect, face);
            cx.edge(rect, Edge::Sunken);
            return;
        }
        let face = cx.scheme.button_face;
        cx.list().fill_rect(rect, face);
        for (i, bevel) in [self.bevel_outer, self.bevel_inner].into_iter().enumerate() {
            if i == 1 {
                rect = rect.inset(self.border_width);
            }
            let edge = match bevel {
                Bevel::None => continue,
                Bevel::Raised => Edge::RaisedThin,
                Bevel::Lowered => Edge::SunkenThin,
            };
            for _ in 0..self.bevel_width {
                cx.edge(rect, edge);
                rect = rect.inset(1);
            }
        }
        if !self.caption.is_empty() {
            let size = cx.measure(&self.caption, cx.ui_style());
            let origin = Point::new(
                rect.x + (rect.width - size.width) / 2,
                rect.y + (rect.height - size.height) / 2,
            );
            let color = cx.scheme.button_text;
            cx.caption_text(origin, &self.caption, color, self.base.enabled, None);
        }
    }
}

impl<M: 'static> Widget<M> for Panel {}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::text::tiny_font;

    #[test]
    fn panel_align_area_is_inside_the_bevels() {
        let panel = Panel::new()
            .bevel_inner(Bevel::Lowered)
            .bevel_width(2)
            .border_width(3);
        assert_eq!(
            WidgetImpl::<()>::align_rect(&panel, Size::new(100, 50), None, TextStyle::default()),
            Rect::new(7, 7, 86, 36)
        );
    }

    #[test]
    fn field_panel_uses_a_sunken_field_inset() {
        let panel = Panel::new().field(true).bevel_width(3).border_width(4);
        assert!(panel.field);
        assert_eq!(panel.inset(), 2);
    }

    #[test]
    fn group_box_align_area_is_below_the_caption() {
        let font = tiny_font();
        // The tiny font is 4 pixels high.
        assert_eq!(
            WidgetImpl::<()>::align_rect(
                &GroupBox::new("A"),
                Size::new(100, 50),
                Some(&font),
                TextStyle::default(),
            ),
            Rect::new(2, 6, 96, 42)
        );
    }

    #[test]
    fn frameless_group_box_keeps_the_whole_client_area() {
        let font = tiny_font();
        let plain = GroupBox::new("A").framed(false);
        assert!(!plain.is_framed());
        assert_eq!(
            WidgetImpl::<()>::align_rect(
                &plain,
                Size::new(100, 50),
                Some(&font),
                TextStyle::default(),
            ),
            Rect::new(0, 0, 100, 50)
        );
    }
}
