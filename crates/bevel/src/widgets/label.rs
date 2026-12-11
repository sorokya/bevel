use crate::{
    geometry::Point,
    paint::PaintCx,
    text::{TextStyle, parse_mnemonic},
    widget::{Base, Widget, common_widget_methods, sealed::WidgetImpl},
};

/// Static text (VCL's `TLabel`). A `&` in the caption underlines the next character.
#[derive(Debug, Clone)]
pub struct Label {
    base: Base,
    caption: String,
}

impl Label {
    pub fn new(caption: impl Into<String>) -> Self {
        Self {
            base: Base {
                bounds: crate::geometry::Rect::new(0, 0, 65, 13),
                ..Base::default()
            },
            caption: caption.into(),
        }
    }

    common_widget_methods!();

    pub fn caption(&self) -> &str {
        &self.caption
    }

    pub fn set_caption(&mut self, caption: impl Into<String>) {
        self.caption = caption.into();
    }
}

impl<M: 'static> WidgetImpl<M> for Label {
    fn base(&self) -> &Base {
        &self.base
    }

    fn base_mut(&mut self) -> &mut Base {
        &mut self.base
    }

    fn paint(&self, cx: &mut PaintCx<'_>) {
        let rect = cx.rect;
        let face = cx.scheme.button_face;
        cx.list().fill_rect(rect, face);
        let (text, underline) = parse_mnemonic(&self.caption);
        let origin = Point::new(rect.x, rect.y);
        let style = TextStyle::default();
        if self.base.enabled {
            let color = cx.scheme.button_text;
            cx.text(origin, &text, color, style, underline);
        } else {
            cx.embossed_text(origin, &text, style, underline);
        }
    }
}

impl<M: 'static> Widget<M> for Label {}
