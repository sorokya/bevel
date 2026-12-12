//! What widgets and window frames paint with.

use crate::{
    color::Color,
    geometry::{Point, Rect, Size},
    image::Image,
    render::{DrawList, TextureSource},
    text::{TextPainter, TextStyle},
    theme::{
        PartMargins, PartState, Theme, ThemePart,
        classic::{Edge, Scheme, draw_edge},
    },
};

/// Painting state for one widget (or window frame).
pub struct PaintCx<'a> {
    pub(crate) text: TextPainter<'a>,
    pub(crate) scheme: &'a Scheme,
    /// The active data theme; `None` when the app never called [`Ui::set_theme`](crate::Ui::set_theme)
    /// and everything is drawn Classic.
    pub(crate) theme: Option<&'a Theme>,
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

    /// The active data theme, or `None` when Classic painting is in effect.
    #[allow(dead_code)] // Items 6–9 switch widgets over.
    pub(crate) fn theme(&self) -> Option<&'a Theme> {
        self.theme
    }

    /// Looks up a theme part by class, part and state (DESIGN.md §7.2), falling back to the
    /// part's `Normal` state. `None` means the active theme has no such part and the caller
    /// must draw it with Classic code.
    ///
    /// The lookup hashes names into the theme's maps and allocates nothing.
    #[allow(dead_code)] // Items 6–9 switch widgets over.
    pub(crate) fn part(&self, class: &str, part: &str, state: PartState) -> Option<&'a ThemePart> {
        self.theme?.part(class, part, state)
    }

    /// Draws `class.part.state` stretched over `dest` in one quad, without slicing. Returns
    /// `false` when the theme has no such part, so the caller can fall back to Classic.
    #[allow(dead_code)] // Items 6–9 switch widgets over.
    pub(crate) fn part_rect(
        &mut self,
        class: &str,
        part: &str,
        state: PartState,
        dest: Rect,
    ) -> bool {
        let Some(theme_part) = self.part(class, part, state) else {
            return false;
        };
        let source = theme_part.rect();
        self.list()
            .nine_slice(dest, source, PartMargins::default(), TextureSource::Theme);
        true
    }

    /// Draws `class.part.state` over `dest` as a 9-slice part from the theme atlas. Returns
    /// `false` when the theme has no such part, so the caller can fall back to Classic.
    #[allow(dead_code)] // Items 6–9 switch widgets over; the theme tests use it now.
    pub(crate) fn nine_slice_part(
        &mut self,
        class: &str,
        part: &str,
        state: PartState,
        dest: Rect,
    ) -> bool {
        let Some(theme_part) = self.part(class, part, state) else {
            return false;
        };
        let (source, margins) = (theme_part.rect(), theme_part.margins());
        self.list()
            .nine_slice(dest, source, margins, TextureSource::Theme);
        true
    }

    /// Where content (text, glyphs) goes inside a theme part. Falls back to zero margins
    /// when the theme has no part: Classic painting uses its own measured padding.
    #[allow(dead_code)] // Items 6–9 switch widgets over.
    pub(crate) fn content_margins(&self, class: &str, part: &str, state: PartState) -> PartMargins {
        self.part(class, part, state)
            .map_or_else(PartMargins::default, ThemePart::content_margins)
    }

    /// The text color of a theme part in this state, or `classic` when the theme has no part
    /// or the part does not override its text color.
    #[allow(dead_code)] // Items 6–9 switch widgets over.
    pub(crate) fn text_color(
        &self,
        class: &str,
        part: &str,
        state: PartState,
        classic: Color,
    ) -> Color {
        self.part(class, part, state)
            .and_then(ThemePart::text_color)
            .unwrap_or(classic)
    }

    /// The caption text color for an active or inactive window: the theme's
    /// `Window.Caption` color, else the Classic scheme's.
    #[allow(dead_code)] // Items 6–9 switch widgets over.
    pub(crate) fn caption_text_color(&self, active: bool) -> Color {
        let (state, classic) = if active {
            (PartState::Active, self.scheme.caption_text)
        } else {
            (PartState::Inactive, self.scheme.inactive_caption_text)
        };
        self.text_color("Window", "Caption", state, classic)
    }

    /// The color of a focus rectangle drawn over `class.part.state`: the theme's text color
    /// for the part, else the Classic button text.
    #[allow(dead_code)] // Items 6–9 switch widgets over.
    pub(crate) fn focus_color(&self, class: &str, part: &str, state: PartState) -> Color {
        self.text_color(class, part, state, self.scheme.button_text)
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

#[cfg(all(test, not(target_arch = "wasm32")))]
mod tests {
    use super::*;
    use crate::{
        app::{Application, Ui},
        testing::Harness,
        widget::{Accessible, Base, Role, Widget, sealed::WidgetImpl},
    };

    const ATLAS: &[u8] = include_bytes!("../tests/fixtures/tiny/atlas.png");
    const ROLES: &[u8] = include_bytes!("../tests/fixtures/tiny/atlas.roles.png");
    const SCHEME: &str = include_str!("../tests/fixtures/tiny/schemes/tiny.ron");

    /// The tiny fixture's atlas and role map, with a part sliced by one-texel margins. The
    /// fixture's own parts have no margins, so this shows corners, edges and the centre.
    const MANIFEST: &str = r##"ThemeManifest(
        name: "Tiny Slice",
        default_scheme: "Tiny Blue",
        roles: ["caption", "face"],
        metrics: ThemeMetrics(
            border_width: 1,
            caption_height: 18,
            caption_button_width: 16,
            scrollbar_size: 16,
            menu_height: 18,
            toolbar_height: 22,
            status_height: 20,
            tab_height: 20,
            row_height: 17,
        ),
        fonts: FontRoles(
            ui: FontRole(family: "MS Sans Serif", point_size: 8, bold: false),
            menu: FontRole(family: "MS Sans Serif", point_size: 8, bold: false),
            caption: FontRole(family: "MS Sans Serif", point_size: 8, bold: true),
        ),
        parts: {
            "Test.Slice.Normal": (
                rect: (x: 0, y: 0, width: 4, height: 4),
                margins: (left: 1, top: 1, right: 1, bottom: 1),
                content: (left: 1, top: 1, right: 1, bottom: 1),
                text: "#000000",
            ),
        },
        schemes: ["tiny.ron"],
    )"##;

    fn theme() -> Theme {
        Theme::from_bytes(MANIFEST, ATLAS, ROLES, &[("tiny.ron", SCHEME)]).unwrap()
    }

    /// Paints a theme part through [`PaintCx`], or a Classic face when the theme lacks it.
    struct PartView {
        base: Base,
    }

    impl PartView {
        fn new(bounds: Rect) -> Self {
            let mut base = Base::with_size(bounds.width, bounds.height);
            base.bounds = bounds;
            Self { base }
        }
    }

    impl WidgetImpl<()> for PartView {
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
            }
        }

        fn paint(&self, cx: &mut PaintCx<'_>) {
            let rect = cx.rect;
            let face = cx.scheme.button_face;
            if !cx.nine_slice_part("Test", "Slice", PartState::Normal, rect) {
                cx.list().fill_rect(rect, face);
            }
        }
    }

    impl Widget<()> for PartView {}

    struct Parts;

    impl Application for Parts {
        type Message = ();

        fn init(ui: &mut Ui<()>) -> Self {
            ui.set_theme(theme());
            let mut form = ui.form().caption("Parts").position(4, 4).size(100, 100);
            form.add(PartView::new(Rect::new(10, 10, 70, 60)));
            Parts
        }

        fn update(&mut self, _message: (), _ui: &mut Ui<()>) {}
    }

    #[test]
    fn nine_slice_parts_render_at_one_times() {
        let mut harness = Harness::<Parts>::new(100, 100).expect("a GPU adapter");
        let image = harness.render();
        let view = harness
            .find::<PartView>("")
            .expect("the part view is there");
        let rect = harness.widget_rect(view).expect("the view is shown");
        // The corners take their atlas texel exactly, the edges stretch one texel and the
        // centre stretches the middle. The tiny scheme recolors the fixture: role 1 (caption
        // #0054e3) to role 2 (face #ece9d8) at blend 128 for the first two columns, face
        // alone for the last two, each multiplied by the neutral shade.
        assert_eq!(image.pixel(rect.x as u32, rect.y as u32), [30, 40, 55, 255]);
        assert_eq!(
            image.pixel((rect.right() - 1) as u32, rect.y as u32),
            [81, 80, 75, 255]
        );
        assert_eq!(
            image.pixel(rect.x as u32, (rect.bottom() - 1) as u32),
            [96, 130, 180, 255]
        );
        // One pixel in from the corner the top edge has moved to the next texel.
        assert_eq!(
            image.pixel((rect.x + 1) as u32, rect.y as u32),
            [33, 45, 62, 255]
        );
        harness.assert_snapshot("theme_nine_slice");
    }

    #[test]
    fn nine_slice_parts_render_at_two_times() {
        let mut harness = Harness::<Parts>::with_scale(100, 100, 2).expect("a GPU adapter");
        let image = harness.render();
        let view = harness
            .find::<PartView>("")
            .expect("the part view is there");
        let rect = harness.widget_rect(view).expect("the view is shown");
        // A corner texel covers a whole 2×2 block of device pixels at 2×.
        let x = 2 * rect.x as u32;
        let y = 2 * rect.y as u32;
        for (dx, dy) in [(0, 0), (1, 0), (0, 1), (1, 1)] {
            assert_eq!(
                image.pixel(x + dx, y + dy),
                [30, 40, 55, 255],
                "corner at {dx},{dy}"
            );
        }
        assert_eq!(
            image.pixel(x + 2, y),
            [33, 45, 62, 255],
            "the top edge starts at the next texel"
        );
        harness.assert_snapshot("theme_nine_slice_2x");
    }

    #[test]
    fn nine_slice_frames_reuse_their_draw_list_buffers() {
        let mut harness = Harness::<Parts>::new(100, 100).expect("a GPU adapter");
        harness.render();
        let capacity = harness.draw_capacity();
        let batches = harness.batch_count();
        for frame in 1..5 {
            harness.render();
            assert_eq!(harness.draw_capacity(), capacity, "after frame {frame}");
            assert_eq!(harness.batch_count(), batches, "after frame {frame}");
        }
    }

    #[test]
    fn changing_the_scheme_keeps_the_batch_count() {
        let mut harness = Harness::<Parts>::new(100, 100).expect("a GPU adapter");
        harness.render();
        let batches = harness.batch_count();
        let original = harness.ui().scheme().clone();

        let mut other = Scheme::windows_classic();
        other.name = "Other".to_owned();
        harness.ui().set_scheme(other);
        harness.render();
        assert_eq!(harness.batch_count(), batches, "another scheme");

        harness.ui().set_scheme(original);
        harness.render();
        assert_eq!(harness.batch_count(), batches, "back to the first scheme");
    }

    #[test]
    fn switching_the_scheme_recolors_the_cached_atlas() {
        let mut harness = Harness::<Parts>::new(100, 100).expect("a GPU adapter");
        let first = harness.render();
        let view = harness
            .find::<PartView>("")
            .expect("the part view is there");
        let rect = harness.widget_rect(view).expect("the view is shown");
        let (x, y) = (rect.x as u32, rect.y as u32);
        assert_eq!(first.pixel(x, y), [30, 40, 55, 255]);
        assert_eq!(harness.ui().theme_recolor_count(), 1);
        assert_eq!(harness.ui().theme_upload_count(), 1);

        // Idle frames reuse the recolored texture: no recolor, no upload.
        for frame in 1..4 {
            harness.render();
            assert_eq!(harness.ui().theme_recolor_count(), 1, "frame {frame}");
            assert_eq!(harness.ui().theme_upload_count(), 1, "frame {frame}");
        }

        // A different scheme has different role colors: caption green, face white. The
        // blended corner is predicted by the same lerp (128) and shade (luminance 64).
        let original = harness.ui().scheme().clone();
        let mut green = original.clone();
        green.name = "Green".to_owned();
        green
            .roles
            .insert("caption".to_owned(), Color::rgb(0x008000));
        green.roles.insert("face".to_owned(), Color::rgb(0xffffff));
        harness.ui().set_scheme(green);
        let second = harness.render();
        assert_eq!(second.pixel(x, y), [32, 48, 32, 255]);
        assert_eq!(harness.ui().theme_recolor_count(), 2);
        assert_eq!(harness.ui().theme_upload_count(), 2);
        harness.render();
        assert_eq!(harness.ui().theme_recolor_count(), 2);
        assert_eq!(harness.ui().theme_upload_count(), 2);

        // Switching back is a cache hit for the pixels (one upload puts the texture back).
        harness.ui().set_scheme(original);
        let third = harness.render();
        assert_eq!(third.pixel(x, y), [30, 40, 55, 255]);
        assert_eq!(harness.ui().theme_recolor_count(), 2);
        assert_eq!(harness.ui().theme_upload_count(), 3);
    }
}
