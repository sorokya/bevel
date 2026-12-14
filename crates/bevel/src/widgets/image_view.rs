//! Pictures on a form (VCL's `TImage`).

use crate::{
    geometry::{Point, Rect},
    image::Image,
    paint::PaintCx,
    widget::{Accessible, Base, Role, Widget, common_widget_methods, sealed::WidgetImpl},
};

/// Shows an image (VCL's `TImage`): at the top-left corner by default, centered, stretched,
/// or scaled down to fit keeping its shape. Transparent pixels show what is behind it.
#[derive(Debug)]
pub struct ImageView {
    base: Base,
    image: Option<Image>,
    center: bool,
    stretch: bool,
    proportional: bool,
}

impl ImageView {
    /// A 105×105 view of `image` (VCL's default size).
    pub fn new(image: Image) -> Self {
        Self {
            base: Base::with_size(105, 105),
            image: Some(image),
            center: false,
            stretch: false,
            proportional: false,
        }
    }

    /// An empty view.
    /// A 105×105 view with no image yet.
    ///
    /// # Examples
    ///
    /// ```no_run
    /// # use bevel::{ImageView, Ui};
    /// # fn build(ui: &mut Ui<()>) {
    /// ui.form().add(ImageView::empty().center(true));
    /// # }
    /// ```
    pub fn empty() -> Self {
        Self {
            image: None,
            ..Self::new(Image::from_rgba(1, 1, vec![0; 4]).expect("a 1×1 image"))
        }
    }

    common_widget_methods!();

    /// Centers the image in the view.
    pub fn center(mut self, center: bool) -> Self {
        self.center = center;
        self
    }

    /// Stretches the image over the whole view (keeping its shape if proportional).
    pub fn stretch(mut self, stretch: bool) -> Self {
        self.stretch = stretch;
        self
    }

    /// Scales the image down to fit, keeping its shape; with `stretch`, up too.
    pub fn proportional(mut self, proportional: bool) -> Self {
        self.proportional = proportional;
        self
    }

    /// The image shown, if any.
    pub fn image(&self) -> Option<&Image> {
        self.image.as_ref()
    }

    /// Shows `image`, or nothing.
    pub fn set_image(&mut self, image: Option<Image>) {
        self.image = image;
    }

    /// Centers the image instead of placing it at the top left.
    pub fn set_center(&mut self, center: bool) {
        self.center = center;
    }

    /// Stretches the image to fill the widget.
    pub fn set_stretch(&mut self, stretch: bool) {
        self.stretch = stretch;
    }

    /// Keeps the image's aspect ratio when stretching.
    pub fn set_proportional(&mut self, proportional: bool) {
        self.proportional = proportional;
    }

    /// Where the image goes inside a view of `width × height`, as `TImage.DestRect`
    /// computes it.
    fn dest_rect(&self, image: &Image, cw: i32, ch: i32) -> Rect {
        let (mut w, mut h) = (image.width() as i32, image.height() as i32);
        if self.stretch || (self.proportional && (w > cw || h > ch)) {
            if self.proportional && w > 0 && h > 0 {
                let aspect = f64::from(w) / f64::from(h);
                if w > h {
                    w = cw;
                    h = (f64::from(cw) / aspect) as i32;
                    if h > ch {
                        h = ch;
                        w = (f64::from(ch) * aspect) as i32;
                    }
                } else {
                    h = ch;
                    w = (f64::from(ch) * aspect) as i32;
                    if w > cw {
                        w = cw;
                        h = (f64::from(cw) / aspect) as i32;
                    }
                }
            } else {
                (w, h) = (cw, ch);
            }
        }
        let mut rect = Rect::new(0, 0, w, h);
        if self.center {
            rect = rect.translate(Point::new((cw - w) / 2, (ch - h) / 2));
        }
        rect
    }
}

impl<M> WidgetImpl<M> for ImageView {
    fn base(&self) -> &Base {
        &self.base
    }

    fn base_mut(&mut self) -> &mut Base {
        &mut self.base
    }

    fn accessible(&self) -> Accessible {
        Accessible {
            role: Role::Image,
            name: String::new(),
            value: None,
            checked: None,
            description: None,
        }
    }

    fn paint(&self, cx: &mut PaintCx<'_>) {
        let Some(image) = &self.image else {
            return;
        };
        let rect = cx.rect;
        let dest = self
            .dest_rect(image, rect.width, rect.height)
            .translate(rect.origin());
        cx.list().push_clip(rect);
        cx.image(dest, image);
        cx.list().pop_clip();
    }
}

impl<M> Widget<M> for ImageView {}

#[cfg(test)]
mod tests {
    use super::*;

    fn view(w: u32, h: u32) -> ImageView {
        ImageView::new(Image::from_rgba(w, h, vec![0; (w * h * 4) as usize]).unwrap())
    }

    fn dest(v: &ImageView, cw: i32, ch: i32) -> Rect {
        v.dest_rect(v.image.as_ref().unwrap(), cw, ch)
    }

    #[test]
    fn placement_follows_timage() {
        let v = view(40, 20);
        assert_eq!(dest(&v, 100, 100), Rect::new(0, 0, 40, 20));
        assert_eq!(
            dest(&view(40, 20).center(true), 100, 100),
            Rect::new(30, 40, 40, 20)
        );
        assert_eq!(
            dest(&view(40, 20).stretch(true), 100, 100),
            Rect::new(0, 0, 100, 100)
        );
        // Proportional alone only shrinks.
        assert_eq!(
            dest(&view(40, 20).proportional(true), 100, 100),
            Rect::new(0, 0, 40, 20)
        );
        assert_eq!(
            dest(&view(400, 200).proportional(true), 100, 100),
            Rect::new(0, 0, 100, 50)
        );
        let both = view(20, 40).stretch(true).proportional(true).center(true);
        assert_eq!(dest(&both, 100, 100), Rect::new(25, 0, 50, 100));
    }
}
