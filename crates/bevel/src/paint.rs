//! What widgets and window frames paint with.

use crate::{
    color::Color,
    command_bar::CommandBarStyle,
    geometry::{Point, Rect, Size},
    image::Image,
    render::{DrawList, TextureSource},
    text::{Font, TextFonts, TextPainter, TextRole, TextRotation, TextStyle, TextStyles},
    theme::{
        PartMargins, PartState, Theme, ThemeMetrics, ThemePart,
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
    /// The active theme's layout metrics, or Classic's when no data theme is set.
    pub(crate) metrics: ThemeMetrics,
    /// The active theme's text styles (face, point size, weight) by role.
    pub(crate) styles: TextStyles,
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
    /// The active form's client rectangle, in host logical pixels. A scrolled control
    /// reaches the window's corner only when its own bottom-right matches this exactly.
    pub(crate) window_client: Rect,
    /// Whether the active form can be resized (a sizable window in its normal state).
    pub(crate) window_resizable: bool,
    /// Flat command bars, or the theme's native menus and toolbars.
    pub(crate) command_bar_style: CommandBarStyle,
    /// The app's built-in string table.
    pub(crate) strings: &'a crate::strings::Strings,
    /// The date controls' locale.
    pub(crate) locale: &'a crate::strings::Locale,
}

impl<'a> PaintCx<'a> {
    pub(crate) fn list(&mut self) -> &mut DrawList {
        self.text.list
    }

    /// Runs `f` with this widget's own face and point size in effect, falling back to the
    /// inherited ones. Child widgets keep the inherited state: a face set on one widget does
    /// not leak into its children.
    pub(crate) fn with_widget_font<R>(
        &mut self,
        font: Option<&Font>,
        size: Option<u16>,
        f: impl FnOnce(&mut PaintCx<'_>) -> R,
    ) -> R {
        let mut styles = self.styles;
        if let Some(size) = size {
            styles.ui.size = size;
        }
        let fonts = match font {
            Some(font) => TextFonts {
                default: Some(font),
                ui: Some(font),
                menu: Some(font),
                caption: Some(font),
            },
            None => self.text.fonts,
        };
        let mut nested = PaintCx {
            text: TextPainter {
                list: self.text.list,
                atlas: self.text.atlas,
                cache: self.text.cache,
                font: font.or(self.text.font),
                fonts,
            },
            scheme: self.scheme,
            theme: self.theme,
            metrics: self.metrics,
            styles,
            rect: self.rect,
            focused: self.focused,
            show_accel: self.show_accel,
            show_focus: self.show_focus,
            is_default: self.is_default,
            caret_on: self.caret_on,
            size_grip: self.size_grip,
            window_client: self.window_client,
            window_resizable: self.window_resizable,
            command_bar_style: self.command_bar_style,
            strings: self.strings,
            locale: self.locale,
        };
        f(&mut nested)
    }

    pub(crate) fn measure(&self, text: &str, style: TextStyle) -> Size {
        self.text.measure(text, style)
    }

    /// The size `text` occupies when turned by `rotation`; a quarter turn swaps its axes.
    pub(crate) fn measure_rotated(
        &self,
        text: &str,
        style: TextStyle,
        rotation: TextRotation,
    ) -> Size {
        self.text.measure_rotated(text, style, rotation)
    }

    /// The active data theme, or `None` when Classic painting is in effect.
    #[allow(dead_code)] // Items 6–9 switch widgets over.
    pub(crate) fn theme(&self) -> Option<&'a Theme> {
        self.theme
    }

    /// The active theme's layout metrics, or Classic's when no data theme is set.
    pub(crate) fn metrics(&self) -> &ThemeMetrics {
        &self.metrics
    }

    /// The UI style: labels, buttons and ordinary widget captions.
    pub(crate) fn ui_style(&self) -> TextStyle {
        self.styles.ui
    }

    /// The menu style: menu bar and popup items.
    pub(crate) fn menu_style(&self) -> TextStyle {
        self.styles.menu
    }

    /// The caption style.
    pub(crate) fn caption_style(&self) -> TextStyle {
        self.styles.caption
    }

    /// The color a theme text role names in the active scheme, or `classic`.
    pub(crate) fn text_role_color(&self, role: TextRole, classic: Color) -> Color {
        self.theme
            .and_then(|theme| theme.text_color(role, self.scheme))
            .unwrap_or(classic)
    }

    /// The color the scheme gives the role `name`, or `None` when it does not have it.
    pub(crate) fn role_color(&self, name: &str) -> Option<Color> {
        self.theme
            .and_then(|theme| theme.scheme_role(self.scheme, name))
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
        self.draw_theme_part(theme_part, dest);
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
        self.draw_theme_part(theme_part, dest);
        true
    }

    /// Looks up a theme part by its full `Class.Part.State` name, falling back to the part's
    /// `Normal` state. This covers combined state names such as
    /// `Button.CheckBox.CheckedHot`, which one bit of art can represent.
    pub(crate) fn part_named(&self, name: &str) -> Option<&'a ThemePart> {
        self.theme?.resolve(name)
    }

    /// Draws a part by its full `Class.Part.State` name over `dest` as a 9-slice part from
    /// the theme atlas. Returns `false` when the theme has no such part, so the caller can
    /// fall back to Classic.
    pub(crate) fn nine_slice_named(&mut self, name: &str, dest: Rect) -> bool {
        let Some(theme_part) = self.part_named(name) else {
            return false;
        };
        self.draw_theme_part(theme_part, dest);
        true
    }

    /// Draws a named theme part scaled as one whole image into `dest`, keeping TrueSize
    /// art such as a track-bar thumb complete when a small widget needs a smaller thumb.
    pub(crate) fn stretch_part_named(&mut self, name: &str, dest: Rect) -> bool {
        let Some(theme_part) = self.part_named(name) else {
            return false;
        };
        let source = theme_part.rect();
        self.list().nine_slice(
            dest,
            source,
            PartMargins::default(),
            crate::render::TextureSource::Theme,
        );
        true
    }

    /// The text color of a part named `Class.Part.State`, or `classic` when it has none.
    pub(crate) fn text_color_named(&self, name: &str, classic: Color) -> Color {
        let part = self.part_named(name);
        self.theme
            .and_then(|theme| part.and_then(|part| theme.part_text_color(part, self.scheme)))
            .unwrap_or(classic)
    }

    /// The content margins of a part named `Class.Part.State`, or zero margins.
    pub(crate) fn content_margins_named(&self, name: &str) -> PartMargins {
        self.part_named(name)
            .map_or_else(PartMargins::default, ThemePart::content_margins)
    }

    /// Draws a one-pixel outline just inside `rect`.
    pub(crate) fn frame_rect(&mut self, rect: Rect, color: Color) {
        crate::theme::frame_rect(self.list(), rect, color);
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
        let part = self.part(class, part, state);
        self.theme
            .and_then(|theme| part.and_then(|part| theme.part_text_color(part, self.scheme)))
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

    /// Draws `text` turned by `rotation` from `origin` (the block's top-left); a quarter
    /// turn reads top-to-bottom ([`TextRotation::Cw90`]) or bottom-to-top
    /// ([`TextRotation::Ccw90`]). Returns its length in logical pixels.
    pub(crate) fn text_rotated(
        &mut self,
        origin: Point,
        text: &str,
        color: Color,
        style: TextStyle,
        rotation: TextRotation,
    ) -> i32 {
        self.text.draw_rotated(origin, text, color, style, rotation)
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
        let style = self.ui_style();
        self.caption_text_styled(origin, text, color, enabled, style, underline);
    }

    /// [`caption_text`](Self::caption_text) with an explicit text style, for a widget whose
    /// caption has its own weight or face (a bold label).
    pub(crate) fn caption_text_styled(
        &mut self,
        origin: Point,
        text: &str,
        color: Color,
        enabled: bool,
        style: TextStyle,
        underline: Option<usize>,
    ) {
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

    /// Draws a theme part, either 9-sliced/stretched or, for a TrueSize glyph, at its native
    /// size centered on integer coordinates and clipped to `dest`.
    fn draw_theme_part(&mut self, part: &ThemePart, dest: Rect) {
        self.check_part_scale(part, dest);
        let source = part.rect();
        if part.true_size() {
            let x = dest.x + (dest.width - source.width).div_euclid(2);
            let y = dest.y + (dest.height - source.height).div_euclid(2);
            let native = Rect::new(x, y, source.width, source.height);
            self.list().push_clip(dest);
            self.list()
                .nine_slice(native, source, PartMargins::default(), TextureSource::Theme);
            self.list().pop_clip();
        } else {
            self.list()
                .nine_slice(dest, source, part.margins(), TextureSource::Theme);
        }
    }

    /// A stretched theme region may only use a non-integer scale on an axis when its texels
    /// are constant along that axis, or when the scale is an integer multiple. Glyphs are
    /// TrueSize parts and are never stretched. This is a debug check: the snapshot tests
    /// exercise every widget, so a new piece of stretchable art that bakes in detail fails
    /// here instead of producing platform-dependent dropped rows.
    #[cfg(debug_assertions)]
    fn check_part_scale(&self, part: &ThemePart, dest: Rect) {
        if part.true_size() {
            return;
        }
        let scale = self.text.list.scale();
        let source = part.rect();
        let margins = part.margins();
        let uniform = part.uniformity();
        let mut failed: Vec<&str> = Vec::new();
        let mut check = |ok: bool, region: &'static str| {
            if !ok {
                failed.push(region);
            }
        };
        if margins == PartMargins::default() {
            check(
                stretch_axis_ok(source.width, dest.width, scale, uniform.whole_x()),
                "whole x",
            );
            check(
                stretch_axis_ok(source.height, dest.height, scale, uniform.whole_y()),
                "whole y",
            );
        } else {
            let (left, right) = fit_margins(margins.left, margins.right, dest.width, source.width);
            let (top, bottom) =
                fit_margins(margins.top, margins.bottom, dest.height, source.height);
            let center_w = (source.width - left - right).max(0);
            let dest_center_w = (dest.width - left - right).max(0);
            let center_h = (source.height - top - bottom).max(0);
            let dest_center_h = (dest.height - top - bottom).max(0);
            for (uniform_x, region) in [
                (uniform.center_x(), "center x"),
                (uniform.top_x(), "top x"),
                (uniform.bottom_x(), "bottom x"),
            ] {
                check(
                    stretch_axis_ok(center_w, dest_center_w, scale, uniform_x),
                    region,
                );
            }
            for (uniform_y, region) in [
                (uniform.center_y(), "center y"),
                (uniform.left_y(), "left y"),
                (uniform.right_y(), "right y"),
            ] {
                check(
                    stretch_axis_ok(center_h, dest_center_h, scale, uniform_y),
                    region,
                );
            }
        }
        debug_assert!(
            failed.is_empty(),
            "theme part {} is {}x{} drawn into {}x{} at {scale}x, but {:?} is not \
             constant along the stretched axis; author it uniform there, make the scale an \
             integer, or mark it `sizing: TrueSize`",
            part.name(),
            source.width,
            source.height,
            dest.width,
            dest.height,
            failed,
        );
    }

    /// Release builds pay nothing: the rule is checked by the debug snapshot suite.
    #[cfg(not(debug_assertions))]
    fn check_part_scale(&self, _part: &ThemePart, _dest: Rect) {}
}

/// Shrinks margins that do not fit `dest`, as the 9-slice draw path does, so the guard
/// checks the region actually drawn. Debug-only, like its caller.
#[cfg(debug_assertions)]
fn fit_margins(near: i32, far: i32, dest: i32, source: i32) -> (i32, i32) {
    let limit = dest.min(source).max(0);
    let far = far.clamp(0, limit);
    let near = near.clamp(0, limit - far);
    (near, far)
}

/// Whether a region of `source` texels can stretch to `dest` logical pixels at `scale`
/// without moving a texel: an integer device multiple is always safe, and otherwise the
/// region must be constant along this axis. Debug-only, like its caller.
#[cfg(debug_assertions)]
fn stretch_axis_ok(source: i32, dest: i32, scale: i32, uniform: bool) -> bool {
    if source <= 1 || dest <= 0 {
        return true;
    }
    let device = dest * scale;
    device % source == 0 || uniform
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
    /// fixture's own parts have no margins, so this shows corners, edges and the center.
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

    #[test]
    fn stretched_regions_must_be_uniform_or_integer_scaled() {
        // Non-uniform source: only 1:1 or an integer device multiple is allowed.
        assert!(!stretch_axis_ok(12, 13, 1, false));
        assert!(!stretch_axis_ok(15, 13, 1, false));
        assert!(stretch_axis_ok(12, 12, 1, false));
        assert!(stretch_axis_ok(12, 24, 1, false));
        assert!(stretch_axis_ok(12, 6, 2, false));
        // A uniform region may take any scale (it cannot move a texel).
        assert!(stretch_axis_ok(12, 13, 1, true));
        assert!(stretch_axis_ok(15, 13, 1, true));
        // A one-pixel source is uniform by construction.
        assert!(stretch_axis_ok(1, 13, 1, false));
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
                description: None,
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
        // center stretches the middle. The tiny scheme recolors the fixture: role 1 (caption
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

/// Visual review: renders the XP atlas parts through the real nine-slice path
/// and writes sheets and mock window captions to `target/atlas-gen-review/` (not committed).
///
/// Run with the XP data enabled:
///
/// ```sh
/// cargo test -p bevel --features theme-xp xp_atlas_review -- --nocapture
/// ```
#[cfg(all(test, feature = "theme-xp", not(target_arch = "wasm32")))]
mod xp_review {
    use std::{path::PathBuf, sync::OnceLock};

    use super::*;
    use crate::{
        app::{Application, Ui},
        testing::Harness,
        widget::{Accessible, Base, Role, Widget, sealed::WidgetImpl},
    };

    #[derive(Clone)]
    struct Item {
        name: String,
        dest: Rect,
    }

    struct PaintItems {
        base: Base,
        items: Vec<Item>,
    }

    impl PaintItems {
        fn new(bounds: Rect, items: Vec<Item>) -> Self {
            let mut base = Base::with_size(bounds.width, bounds.height);
            base.bounds = bounds;
            Self { base, items }
        }
    }

    impl WidgetImpl<()> for PaintItems {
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
            for item in &self.items {
                cx.nine_slice_named(&item.name, item.dest);
            }
        }
    }

    impl Widget<()> for PaintItems {}

    const SHEET_COLUMNS: i32 = 12;
    const CELL_WIDTH: i32 = 76;
    const CELL_HEIGHT: i32 = 38;
    const SHEET_ORIGIN: Point = Point::new(8, 40);

    fn sheet_items(theme: &Theme) -> Vec<Item> {
        let mut parts: Vec<(String, Rect)> = theme
            .parts()
            .map(|part| (part.name().to_owned(), part.rect()))
            .collect();
        parts.sort_by(|a, b| a.0.cmp(&b.0));
        parts
            .into_iter()
            .enumerate()
            .map(|(index, (name, rect))| {
                let column = index as i32 % SHEET_COLUMNS;
                let row = index as i32 / SHEET_COLUMNS;
                Item {
                    name,
                    dest: Rect::new(
                        SHEET_ORIGIN.x + column * CELL_WIDTH + (CELL_WIDTH - rect.width) / 2,
                        SHEET_ORIGIN.y + row * CELL_HEIGHT + (CELL_HEIGHT - rect.height) / 2,
                        rect.width,
                        rect.height,
                    ),
                }
            })
            .collect()
    }

    fn add(origin: Point, name: &str, rect: Rect) -> Item {
        Item {
            name: name.to_owned(),
            dest: rect.translate(origin),
        }
    }

    struct SheetApp;

    impl Application for SheetApp {
        type Message = ();

        fn init(ui: &mut Ui<()>) -> Self {
            let theme = Theme::try_xp().expect("the embedded XP theme loads");
            let items = sheet_items(&theme);
            ui.set_theme(theme);
            let mut form = ui
                .form()
                .caption("XP atlas review")
                .position(0, 0)
                .size(960, 600);
            form.add(PaintItems::new(Rect::new(0, 0, 960, 600), items));
            SheetApp
        }

        fn update(&mut self, _message: (), _ui: &mut Ui<()>) {}
    }

    struct CaptionApp;

    impl Application for CaptionApp {
        type Message = ();

        fn init(ui: &mut Ui<()>) -> Self {
            ui.set_theme(Theme::try_xp().expect("the embedded XP theme loads"));
            let origin = Point::new(8, 40);
            let items = vec![
                add(origin, "Window.Caption.Active", Rect::new(0, 0, 600, 30)),
                add(
                    origin,
                    "Window.MinimizeButton.Normal",
                    Rect::new(527, 6, 21, 21),
                ),
                add(
                    origin,
                    "Window.MaximizeButton.Normal",
                    Rect::new(550, 6, 21, 21),
                ),
                add(
                    origin,
                    "Window.CloseButton.Normal",
                    Rect::new(573, 6, 21, 21),
                ),
            ];
            let mut form = ui
                .form()
                .caption("Caption mock")
                .position(0, 0)
                .size(620, 120);
            form.add(PaintItems::new(Rect::new(0, 0, 620, 120), items));
            CaptionApp
        }

        fn update(&mut self, _message: (), _ui: &mut Ui<()>) {}
    }

    struct InactiveCaptionApp;

    impl Application for InactiveCaptionApp {
        type Message = ();

        fn init(ui: &mut Ui<()>) -> Self {
            ui.set_theme(Theme::try_xp().expect("the embedded XP theme loads"));
            let origin = Point::new(8, 40);
            let items = vec![add(
                origin,
                "Window.Caption.Inactive",
                Rect::new(0, 0, 600, 30),
            )];
            let mut form = ui
                .form()
                .caption("Inactive caption mock")
                .position(0, 0)
                .size(620, 120);
            form.add(PaintItems::new(Rect::new(0, 0, 620, 120), items));
            InactiveCaptionApp
        }

        fn update(&mut self, _message: (), _ui: &mut Ui<()>) {}
    }

    struct DialogApp;

    impl Application for DialogApp {
        type Message = ();

        fn init(ui: &mut Ui<()>) -> Self {
            ui.set_theme(Theme::try_xp().expect("the embedded XP theme loads"));
            let origin = Point::new(8, 40);
            let items = vec![
                add(
                    origin,
                    "Window.CaptionFixed.Active",
                    Rect::new(0, 0, 404, 29),
                ),
                add(
                    origin,
                    "Window.HelpButton.Normal",
                    Rect::new(355, 4, 21, 21),
                ),
                add(
                    origin,
                    "Window.CloseButton.Normal",
                    Rect::new(378, 4, 21, 21),
                ),
            ];
            let mut form = ui
                .form()
                .caption("Dialog mock")
                .position(0, 0)
                .size(424, 120);
            form.add(PaintItems::new(Rect::new(0, 0, 424, 120), items));
            DialogApp
        }

        fn update(&mut self, _message: (), _ui: &mut Ui<()>) {}
    }

    struct WindowApp;

    impl Application for WindowApp {
        type Message = ();

        fn init(ui: &mut Ui<()>) -> Self {
            ui.set_theme(Theme::try_xp().expect("the embedded XP theme loads"));
            let origin = Point::new(8, 40);
            let items = vec![
                add(origin, "Window.Frame.Resizable", Rect::new(0, 0, 600, 404)),
                add(origin, "Window.Caption.Active", Rect::new(0, 0, 600, 30)),
                add(
                    origin,
                    "Window.MinimizeButton.Normal",
                    Rect::new(527, 6, 21, 21),
                ),
                add(
                    origin,
                    "Window.MaximizeButton.Normal",
                    Rect::new(550, 6, 21, 21),
                ),
                add(
                    origin,
                    "Window.CloseButton.Normal",
                    Rect::new(573, 6, 21, 21),
                ),
            ];
            let mut form = ui
                .form()
                .caption("Window mock")
                .position(0, 0)
                .size(620, 480);
            form.add(PaintItems::new(Rect::new(0, 0, 620, 480), items));
            WindowApp
        }

        fn update(&mut self, _message: (), _ui: &mut Ui<()>) {}
    }

    struct ScrollBarApp;

    impl Application for ScrollBarApp {
        type Message = ();

        fn init(ui: &mut Ui<()>) -> Self {
            ui.set_theme(Theme::try_xp().expect("the embedded XP theme loads"));
            let origin = Point::new(8, 40);
            let items = vec![
                add(
                    origin,
                    "ScrollBar.ArrowBtn.UpNormal",
                    Rect::new(0, 0, 17, 17),
                ),
                add(
                    origin,
                    "ScrollBar.Track.VertNormal",
                    Rect::new(0, 17, 17, 61),
                ),
                add(
                    origin,
                    "ScrollBar.ThumbVert.Normal",
                    Rect::new(0, 20, 17, 22),
                ),
                add(
                    origin,
                    "ScrollBar.GripperVert.Normal",
                    Rect::new(5, 27, 6, 7),
                ),
                add(
                    origin,
                    "ScrollBar.ArrowBtn.DownNormal",
                    Rect::new(0, 78, 17, 17),
                ),
            ];
            let mut form = ui
                .form()
                .caption("Scrollbar mock")
                .position(0, 0)
                .size(620, 200);
            form.add(PaintItems::new(Rect::new(0, 0, 620, 200), items));
            ScrollBarApp
        }

        fn update(&mut self, _message: (), _ui: &mut Ui<()>) {}
    }

    struct TabsApp;

    impl Application for TabsApp {
        type Message = ();

        fn init(ui: &mut Ui<()>) -> Self {
            ui.set_theme(Theme::try_xp().expect("the embedded XP theme loads"));
            let origin = Point::new(8, 40);
            let items = vec![
                add(origin, "Tab.TabItemFirst.Normal", Rect::new(0, 0, 24, 21)),
                add(origin, "Tab.TabItem.Normal", Rect::new(26, 0, 24, 21)),
                add(origin, "Tab.TabItem.Hot", Rect::new(52, 0, 24, 21)),
                add(origin, "Tab.TabItem.Selected", Rect::new(78, 0, 24, 21)),
                add(
                    origin,
                    "Tab.TabItemLast.Selected",
                    Rect::new(104, 0, 24, 21),
                ),
                add(origin, "Tab.Pane.Normal", Rect::new(0, 21, 130, 70)),
            ];
            let mut form = ui.form().caption("Tabs mock").position(0, 0).size(620, 160);
            form.add(PaintItems::new(Rect::new(0, 0, 620, 160), items));
            TabsApp
        }

        fn update(&mut self, _message: (), _ui: &mut Ui<()>) {}
    }

    struct ComboApp;

    impl Application for ComboApp {
        type Message = ();

        fn init(ui: &mut Ui<()>) -> Self {
            ui.set_theme(Theme::try_xp().expect("the embedded XP theme loads"));
            let origin = Point::new(8, 40);
            let items = vec![
                add(origin, "ComboBox.Field.Normal", Rect::new(0, 0, 120, 22)),
                add(
                    origin,
                    "ComboBox.DropButton.Normal",
                    Rect::new(120, 0, 17, 22),
                ),
                add(origin, "ComboBox.Field.Hot", Rect::new(0, 32, 120, 22)),
                add(
                    origin,
                    "ComboBox.DropButton.Pressed",
                    Rect::new(120, 32, 17, 22),
                ),
                add(origin, "ComboBox.Field.Disabled", Rect::new(0, 64, 120, 22)),
                add(
                    origin,
                    "ComboBox.DropButton.Disabled",
                    Rect::new(120, 64, 17, 22),
                ),
            ];
            let mut form = ui
                .form()
                .caption("Combo mock")
                .position(0, 0)
                .size(300, 160);
            form.add(PaintItems::new(Rect::new(0, 0, 300, 160), items));
            ComboApp
        }

        fn update(&mut self, _message: (), _ui: &mut Ui<()>) {}
    }

    struct ProgressApp;

    impl Application for ProgressApp {
        type Message = ();

        fn init(ui: &mut Ui<()>) -> Self {
            ui.set_theme(Theme::try_xp().expect("the embedded XP theme loads"));
            let origin = Point::new(8, 40);
            let mut items = vec![add(
                origin,
                "Progress.Track.Normal",
                Rect::new(0, 0, 200, 16),
            )];
            for i in 0..10 {
                items.push(add(
                    origin,
                    "Progress.Chunk.Normal",
                    Rect::new(2 + i * 14, 2, 8, 12),
                ));
            }
            let mut form = ui
                .form()
                .caption("Progress mock")
                .position(0, 0)
                .size(300, 120);
            form.add(PaintItems::new(Rect::new(0, 0, 300, 120), items));
            ProgressApp
        }

        fn update(&mut self, _message: (), _ui: &mut Ui<()>) {}
    }

    struct MenuApp;

    impl Application for MenuApp {
        type Message = ();

        fn init(ui: &mut Ui<()>) -> Self {
            ui.set_theme(Theme::try_xp().expect("the embedded XP theme loads"));
            let origin = Point::new(8, 40);
            let items = vec![
                add(origin, "Menu.Bar.Normal", Rect::new(0, 0, 300, 19)),
                add(origin, "Menu.PopupFrame.Normal", Rect::new(0, 21, 180, 90)),
                add(origin, "Menu.PopupItem.Normal", Rect::new(2, 23, 176, 18)),
                add(origin, "Menu.PopupItem.Hot", Rect::new(2, 41, 176, 18)),
                add(origin, "Menu.CheckMark.Normal", Rect::new(4, 24, 13, 13)),
                add(origin, "Menu.RadioMark.Normal", Rect::new(4, 42, 13, 13)),
                add(origin, "Menu.Separator.Normal", Rect::new(2, 62, 176, 2)),
                add(origin, "Menu.SubmenuArrow.Normal", Rect::new(167, 45, 5, 9)),
            ];
            let mut form = ui.form().caption("Menu mock").position(0, 0).size(360, 180);
            form.add(PaintItems::new(Rect::new(0, 0, 360, 180), items));
            MenuApp
        }

        fn update(&mut self, _message: (), _ui: &mut Ui<()>) {}
    }

    struct HeaderApp;

    impl Application for HeaderApp {
        type Message = ();

        fn init(ui: &mut Ui<()>) -> Self {
            ui.set_theme(Theme::try_xp().expect("the embedded XP theme loads"));
            let origin = Point::new(8, 40);
            let items = vec![
                add(origin, "Header.Item.Normal", Rect::new(0, 0, 80, 18)),
                add(origin, "Header.Item.Hot", Rect::new(82, 0, 80, 18)),
                add(origin, "Header.Item.Pressed", Rect::new(164, 0, 80, 18)),
                add(origin, "Header.SortArrow.Up", Rect::new(64, 6, 7, 4)),
                add(origin, "Header.SortArrow.Down", Rect::new(146, 6, 7, 4)),
            ];
            let mut form = ui
                .form()
                .caption("Header mock")
                .position(0, 0)
                .size(300, 100);
            form.add(PaintItems::new(Rect::new(0, 0, 300, 100), items));
            HeaderApp
        }

        fn update(&mut self, _message: (), _ui: &mut Ui<()>) {}
    }

    struct TreeApp;

    impl Application for TreeApp {
        type Message = ();

        fn init(ui: &mut Ui<()>) -> Self {
            ui.set_theme(Theme::try_xp().expect("the embedded XP theme loads"));
            let origin = Point::new(8, 40);
            let items = vec![
                add(origin, "TreeView.Field.Normal", Rect::new(0, 0, 200, 56)),
                add(origin, "TreeView.Glyph.Closed", Rect::new(4, 4, 9, 9)),
                add(origin, "TreeView.Glyph.Open", Rect::new(4, 22, 9, 9)),
                add(origin, "TreeView.Line.Normal", Rect::new(8, 14, 1, 8)),
                add(origin, "TreeView.Item.Selected", Rect::new(16, 38, 160, 14)),
                add(origin, "ListView.Field.Normal", Rect::new(0, 60, 200, 40)),
                add(origin, "ListBox.Item.Selected", Rect::new(4, 64, 160, 14)),
            ];
            let mut form = ui.form().caption("Tree mock").position(0, 0).size(260, 180);
            form.add(PaintItems::new(Rect::new(0, 0, 260, 180), items));
            TreeApp
        }

        fn update(&mut self, _message: (), _ui: &mut Ui<()>) {}
    }

    fn review_dir() -> PathBuf {
        let root = std::env::var_os("CARGO_TARGET_DIR")
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../target"));
        let dir = root.join("atlas-gen-review");
        std::fs::create_dir_all(&dir).expect("create target/atlas-gen-review");
        dir
    }

    fn save(harness: &mut Harness<impl Application<Message = ()>>, name: &str) {
        let image = harness.render();
        let path = review_dir().join(format!("{name}.png"));
        image.save_png(&path).expect("write the review image");
        println!("wrote {}", path.display());
    }

    fn schemes() -> Vec<crate::theme::classic::Scheme> {
        static SCHEMES: OnceLock<Vec<crate::theme::classic::Scheme>> = OnceLock::new();
        SCHEMES
            .get_or_init(|| {
                Theme::try_xp()
                    .expect("the embedded XP theme loads")
                    .schemes()
                    .cloned()
                    .collect()
            })
            .clone()
    }

    #[test]
    fn xp_atlas_review_writes_sheets_and_mocks() {
        let dir = review_dir();
        for scheme in schemes() {
            let slug = match scheme.name.as_str() {
                "Luna Blue" => "blue",
                "Luna Olive Green" => "olive",
                "Luna Silver" => "silver",
                "Luna Dark" => "dark",
                other => panic!("unexpected scheme {other:?}"),
            };
            let mut harness = Harness::<SheetApp>::new(960, 600).expect("a GPU adapter");
            harness.ui().set_scheme(scheme);
            save(&mut harness, &format!("xp-{slug}-sheet-1x"));
        }

        // A 2× sheet for the default scheme proves the nearest-neighbor path.
        let mut harness = Harness::<SheetApp>::with_scale(960, 600, 2).expect("a GPU adapter");
        save(&mut harness, "xp-blue-sheet-2x");

        let mut harness = Harness::<CaptionApp>::new(620, 120).expect("a GPU adapter");
        save(&mut harness, "xp-blue-caption-mock");

        let mut harness = Harness::<CaptionApp>::with_scale(620, 120, 2).expect("a GPU adapter");
        save(&mut harness, "xp-blue-caption-mock-2x");

        let mut harness = Harness::<InactiveCaptionApp>::new(620, 120).expect("a GPU adapter");
        save(&mut harness, "xp-blue-inactive-caption-mock");

        let mut harness = Harness::<DialogApp>::new(424, 120).expect("a GPU adapter");
        save(&mut harness, "xp-blue-dialog-mock");

        let mut harness = Harness::<WindowApp>::new(620, 480).expect("a GPU adapter");
        save(&mut harness, "xp-blue-window-mock");

        let mut harness = Harness::<ScrollBarApp>::new(620, 200).expect("a GPU adapter");
        save(&mut harness, "xp-blue-scrollbar-mock");
        let mut harness = Harness::<TabsApp>::new(620, 160).expect("a GPU adapter");
        save(&mut harness, "xp-blue-tabs-mock");
        let mut harness = Harness::<ComboApp>::new(300, 160).expect("a GPU adapter");
        save(&mut harness, "xp-blue-combo-mock");
        let mut harness = Harness::<ProgressApp>::new(300, 120).expect("a GPU adapter");
        save(&mut harness, "xp-blue-progress-mock");
        let mut harness = Harness::<MenuApp>::new(360, 180).expect("a GPU adapter");
        save(&mut harness, "xp-blue-menu-mock");
        let mut harness = Harness::<HeaderApp>::new(300, 100).expect("a GPU adapter");
        save(&mut harness, "xp-blue-header-mock");
        let mut harness = Harness::<TreeApp>::new(260, 180).expect("a GPU adapter");
        save(&mut harness, "xp-blue-tree-mock");

        assert!(dir.join("xp-blue-sheet-1x.png").is_file());
    }
}

/// XP fidelity review: renders real bevel windows at the reference
/// sizes plus a sheet of control parts, compares named regions with the untracked GUIdebook
/// crops, and writes a per-region error table (mean and max per channel) and ×4 side-by-side
/// images to `$CARGO_TARGET_DIR/m4-review/xpfix/`. Text is masked in the push-button regions.
///
/// ```sh
/// cargo test -p bevel --features theme-xp xp_fidelity -- --nocapture
/// ```
#[cfg(all(test, feature = "theme-xp", not(target_arch = "wasm32")))]
mod xp_fidelity {
    use std::path::PathBuf;

    use super::*;
    use crate::{
        app::{Application, Ui},
        frame::BorderStyle,
        platform::headless::Screenshot as Rendered,
        testing::Harness,
        widget::{Accessible, Base, Role, Widget, sealed::WidgetImpl},
    };

    #[derive(Clone)]
    struct Item {
        name: String,
        dest: Rect,
    }

    struct PaintItems {
        base: Base,
        items: Vec<Item>,
    }

    impl PaintItems {
        fn new(bounds: Rect, items: Vec<Item>) -> Self {
            let mut base = Base::with_size(bounds.width, bounds.height);
            base.bounds = bounds;
            Self { base, items }
        }
    }

    impl WidgetImpl<()> for PaintItems {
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
            for item in &self.items {
                cx.nine_slice_named(&item.name, item.dest);
            }
        }
    }

    impl Widget<()> for PaintItems {}

    fn themed_scheme(theme: &Theme) -> crate::theme::classic::Scheme {
        let mut scheme = theme.default_scheme().clone();
        // GUIdebook captures show the desktop through the rounded caption corners as white.
        scheme.desktop = Color::rgb(0xffffff);
        scheme
    }

    const XP_FONT: &[u8] = include_bytes!("../../../crates/bevel-fonts/fonts/bevel-xp-sans.bvf");
    const CAPTION_FONT: &[u8] =
        include_bytes!("../../../crates/bevel-fonts/fonts/bevel-caption-sans.bvf");

    fn use_xp_fonts(ui: &mut Ui<()>) {
        ui.set_theme_font(
            "bevel XP Sans",
            crate::Font::from_bytes(XP_FONT).expect("the XP UI strike is valid"),
        );
        ui.set_theme_font(
            "bevel Caption Sans",
            crate::Font::from_bytes(CAPTION_FONT).expect("the XP caption strike is valid"),
        );
    }

    /// A resizable window at the Notepad reference size, with its menu bar and caption.
    struct ResizableWindow;

    impl Application for ResizableWindow {
        type Message = ();
        fn init(ui: &mut Ui<()>) -> Self {
            use_xp_fonts(ui);
            ui.set_theme(Theme::try_xp().expect("XP theme"));
            let scheme = themed_scheme(ui.theme().expect("theme"));
            ui.set_scheme(scheme);
            let menu = crate::Menu::new()
                .submenu(
                    "&File",
                    crate::Menu::new().item(crate::MenuItem::new("&New")),
                )
                .submenu(
                    "&Edit",
                    crate::Menu::new().item(crate::MenuItem::new("&Undo")),
                )
                .submenu(
                    "F&ormat",
                    crate::Menu::new().item(crate::MenuItem::new("&Word Wrap")),
                )
                .submenu(
                    "&View",
                    crate::Menu::new().item(crate::MenuItem::new("&Status Bar")),
                )
                .submenu(
                    "&Help",
                    crate::Menu::new().item(crate::MenuItem::new("&About")),
                );
            ui.form()
                .caption("Scheduled - Notepad")
                .position(0, 0)
                .size(600, 404)
                .menu(menu)
                .id();
            ResizableWindow
        }
        fn update(&mut self, _: (), _: &mut Ui<()>) {}
    }

    /// A fixed dialog at the Mouse Properties reference size, with help and close.
    struct FixedDialog;

    impl Application for FixedDialog {
        type Message = ();
        fn init(ui: &mut Ui<()>) -> Self {
            use_xp_fonts(ui);
            ui.set_theme(Theme::try_xp().expect("XP theme"));
            let scheme = themed_scheme(ui.theme().expect("theme"));
            ui.set_scheme(scheme);
            ui.form()
                .caption("Mouse Properties")
                .position(0, 0)
                .size(404, 455)
                .border(BorderStyle::Dialog)
                .help(true)
                .id();
            FixedDialog
        }
        fn update(&mut self, _: (), _: &mut Ui<()>) {}
    }

    /// The text-bearing controls at the Mouse Properties reference positions. The client
    /// origin of a themed fixed dialog is (3, 29), so bounds are the reference pixels less
    /// that offset.
    struct TextSheet;

    impl Application for TextSheet {
        type Message = ();
        fn init(ui: &mut Ui<()>) -> Self {
            use_xp_fonts(ui);
            ui.set_theme(Theme::try_xp().expect("XP theme"));
            let scheme = themed_scheme(ui.theme().expect("theme"));
            ui.set_scheme(scheme);
            let mut form = ui
                .form()
                .caption("Mouse Properties")
                .position(0, 0)
                .size(404, 455)
                .border(BorderStyle::Dialog)
                .help(true);
            form.add(
                crate::TabControl::new()
                    .tabs([
                        "Buttons",
                        "Pointers",
                        "Pointer Options",
                        "Wheel",
                        "Hardware",
                    ])
                    .bounds(6, 7, 384, 100),
            );
            form.add(crate::GroupBox::new("Button configuration").bounds(23, 39, 355, 130));
            form.add(
                crate::CheckBox::new("Switch primary and secondary buttons")
                    .bounds(30, 60, 230, 17),
            );
            form.add(
                crate::Button::new("OK")
                    .bounds(156, 394, 73, 21)
                    .default(true),
            );
            form.add(crate::Button::new("Cancel").bounds(237, 394, 73, 21));
            form.add(
                crate::Button::new("Apply")
                    .bounds(318, 394, 73, 21)
                    .enabled(false),
            );
            TextSheet
        }
        fn update(&mut self, _: (), _: &mut Ui<()>) {}
    }

    fn add(origin: Point, name: &str, rect: Rect) -> Item {
        Item {
            name: name.to_owned(),
            dest: rect.translate(origin),
        }
    }

    /// Control parts at the exact reference sizes used by the comparison table.
    struct ControlSheet;

    impl Application for ControlSheet {
        type Message = ();
        fn init(ui: &mut Ui<()>) -> Self {
            ui.set_theme(Theme::try_xp().expect("XP theme"));
            let scheme = themed_scheme(ui.theme().expect("theme"));
            ui.set_scheme(scheme);
            let o = Point::new(0, 0);
            let items = vec![
                add(o, "Button.PushButton.Normal", Rect::new(20, 40, 73, 21)),
                add(o, "Button.PushButton.Default", Rect::new(110, 40, 73, 21)),
                add(o, "Button.PushButton.Disabled", Rect::new(200, 40, 73, 21)),
                add(
                    o,
                    "Button.CheckBox.UncheckedNormal",
                    Rect::new(300, 40, 13, 13),
                ),
                // The reference group boxes sit on a tab page, so give the group box the
                // same surface behind it.
                add(o, "Tab.Pane.Normal", Rect::new(330, 30, 100, 80)),
                add(o, "Button.GroupBox.Normal", Rect::new(340, 40, 80, 60)),
                add(o, "Tab.TabItemFirst.Selected", Rect::new(20, 80, 24, 21)),
                add(o, "Tab.TabItem.Normal", Rect::new(50, 80, 24, 21)),
                add(o, "ScrollBar.ArrowBtn.UpNormal", Rect::new(20, 120, 17, 17)),
                add(o, "ScrollBar.ThumbVert.Normal", Rect::new(20, 140, 17, 22)),
                add(o, "ScrollBar.GripperVert.Normal", Rect::new(25, 147, 6, 7)),
                add(o, "ComboBox.DropButton.Normal", Rect::new(60, 120, 16, 19)),
            ];
            let mut form = ui.form().caption("").position(0, 0).size(500, 260);
            form.add(PaintItems::new(Rect::new(0, 0, 492, 229), items));
            ControlSheet
        }
        fn update(&mut self, _: (), _: &mut Ui<()>) {}
    }

    fn review_root() -> PathBuf {
        std::env::var_os("CARGO_TARGET_DIR")
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../target"))
    }

    fn review_dir() -> PathBuf {
        let dir = review_root().join("m4-review").join("xpfix");
        std::fs::create_dir_all(&dir).expect("create target/m4-review/xpfix");
        dir
    }

    /// The item-12 text comparison output, kept apart from the art review sheets.
    fn text_review_dir() -> PathBuf {
        let dir = review_root().join("m4-review").join("item12");
        std::fs::create_dir_all(&dir).expect("create target/m4-review/item12");
        dir
    }

    fn reference_dir() -> Option<PathBuf> {
        if let Some(dir) = std::env::var_os("BEVEL_XP_REFERENCE") {
            let dir = PathBuf::from(dir);
            return dir.is_dir().then_some(dir);
        }
        let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../target/reference/xp");
        dir.is_dir().then_some(dir)
    }

    fn reference(name: &str) -> Option<Rendered> {
        let path = reference_dir()?.join(name);
        // GUIdebook PNGs are 8-bit RGB; expand them to the harness's RGBA layout.
        let decoder = png::Decoder::new(std::io::BufReader::new(std::fs::File::open(&path).ok()?));
        let mut reader = decoder.read_info().ok()?;
        let mut pixels = vec![0; reader.output_buffer_size().unwrap_or(0)];
        let info = reader.next_frame(&mut pixels).ok()?;
        pixels.truncate(info.buffer_size());
        let pixels = match info.color_type {
            png::ColorType::Rgba => pixels,
            png::ColorType::Rgb => {
                let mut rgba = Vec::with_capacity(pixels.len() / 3 * 4);
                for &[r, g, b] in pixels.as_chunks::<3>().0 {
                    rgba.extend_from_slice(&[r, g, b, 255]);
                }
                rgba
            }
            _ => return None,
        };
        Some(Rendered {
            width: info.width,
            height: info.height,
            pixels,
        })
    }

    fn crop(image: &Rendered, rect: Rect) -> Rendered {
        let x0 = rect.x.max(0) as u32;
        let y0 = rect.y.max(0) as u32;
        let x1 = (rect.right().max(0) as u32).min(image.width);
        let y1 = (rect.bottom().max(0) as u32).min(image.height);
        let width = x1.saturating_sub(x0);
        let height = y1.saturating_sub(y0);
        let mut pixels = Vec::with_capacity((width * height * 4) as usize);
        for y in y0..y1 {
            let start = ((y * image.width + x0) * 4) as usize;
            pixels.extend_from_slice(&image.pixels[start..start + (width * 4) as usize]);
        }
        Rendered {
            width,
            height,
            pixels,
        }
    }

    fn paste(canvas: &mut [u8], canvas_width: u32, image: &Rendered, ox: u32, oy: u32) {
        for y in 0..image.height {
            for x in 0..image.width {
                let source = ((y * image.width + x) * 4) as usize;
                let pixel = &image.pixels[source..source + 4];
                let target = (((oy + y) * canvas_width) + ox + x) as usize * 4;
                let alpha = u32::from(pixel[3]);
                for channel in 0..3 {
                    canvas[target + channel] =
                        ((u32::from(pixel[channel]) * alpha + 255 * (255 - alpha) + 127) / 255)
                            as u8;
                }
                canvas[target + 3] = 255;
            }
        }
    }

    fn zoom(image: &Rendered, factor: u32) -> Rendered {
        let width = image.width * factor;
        let height = image.height * factor;
        let mut pixels = vec![0u8; (width * height * 4) as usize];
        for y in 0..height {
            for x in 0..width {
                let source = (((y / factor) * image.width + x / factor) * 4) as usize;
                let target = ((y * width + x) * 4) as usize;
                pixels[target..target + 4].copy_from_slice(&image.pixels[source..source + 4]);
            }
        }
        Rendered {
            width,
            height,
            pixels,
        }
    }

    fn comparison(name: &str, reference: &Rendered, ours: &Rendered) {
        let (reference, ours) = (zoom(reference, 4), zoom(ours, 4));
        let gap = 12;
        let width = reference.width + gap + ours.width;
        let height = reference.height.max(ours.height);
        let mut rgba = vec![255u8; (width * height * 4) as usize];
        paste(&mut rgba, width, &reference, 0, 0);
        paste(&mut rgba, width, &ours, reference.width + gap, 0);
        let image = Rendered {
            width,
            height,
            pixels: rgba,
        };
        image
            .save_png(&review_dir().join(format!("{name}.png")))
            .expect("write comparison");
    }

    fn text_comparison(name: &str, reference: &Rendered, ours: &Rendered) {
        let (reference, ours) = (zoom(reference, 4), zoom(ours, 4));
        let gap = 12;
        let width = reference.width + gap + ours.width;
        let height = reference.height.max(ours.height);
        let mut rgba = vec![255u8; (width * height * 4) as usize];
        paste(&mut rgba, width, &reference, 0, 0);
        paste(&mut rgba, width, &ours, reference.width + gap, 0);
        let image = Rendered {
            width,
            height,
            pixels: rgba,
        };
        image
            .save_png(&text_review_dir().join(format!("{name}.png")))
            .expect("write text comparison");
    }

    struct Row {
        name: String,
        mean: f64,
        max: u8,
        mean_channels: [f64; 3],
        max_channels: [u8; 3],
    }

    fn measure(
        name: &str,
        ref_image: &Rendered,
        ref_rect: Rect,
        our_image: &Rendered,
        our_rect: Rect,
        mask: Option<Rect>,
    ) -> Row {
        let masks: Vec<Rect> = mask.into_iter().collect();
        measure_masked(name, ref_image, ref_rect, our_image, our_rect, &masks)
    }

    fn measure_masked(
        name: &str,
        ref_image: &Rendered,
        ref_rect: Rect,
        our_image: &Rendered,
        our_rect: Rect,
        masks: &[Rect],
    ) -> Row {
        let (reference, ours) = (crop(ref_image, ref_rect), crop(our_image, our_rect));
        assert_eq!(
            (reference.width, reference.height),
            (ours.width, ours.height),
            "region {name} sizes differ"
        );
        let masks: Vec<Rect> = masks
            .iter()
            .map(|r| r.translate(Point::new(-our_rect.x, -our_rect.y)))
            .collect();
        let mut sum = [0u64; 3];
        let mut max = [0u8; 3];
        let mut count = 0u64;
        for y in 0..reference.height {
            for x in 0..reference.width {
                if masks
                    .iter()
                    .any(|mask| mask.contains(Point::new(x as i32, y as i32)))
                {
                    continue;
                }
                let at = ((y * reference.width + x) * 4) as usize;
                for channel in 0..3 {
                    let error = reference.pixels[at + channel].abs_diff(ours.pixels[at + channel]);
                    sum[channel] += u64::from(error);
                    max[channel] = max[channel].max(error);
                }
                count += 1;
            }
        }
        let mean_channels = sum.map(|s| s as f64 / count.max(1) as f64);
        Row {
            name: name.to_owned(),
            mean: mean_channels.iter().sum::<f64>() / 3.0,
            max: *max.iter().max().unwrap_or(&0),
            mean_channels,
            max_channels: max,
        }
    }

    fn print_rows(rows: &[Row]) {
        println!(
            "\n{:<28} {:>6} {:>6}   {:>15}   {:>15}",
            "region", "mean", "max", "mean per channel", "max per channel"
        );
        for row in rows {
            println!(
                "{:<28} {:>6.2} {:>6}   {:>15}   {:>15}",
                row.name,
                row.mean,
                row.max,
                format!(
                    "{:.1}/{:.1}/{:.1}",
                    row.mean_channels[0], row.mean_channels[1], row.mean_channels[2]
                ),
                format!(
                    "{}/{}/{}",
                    row.max_channels[0], row.max_channels[1], row.max_channels[2]
                )
            );
        }
        let worst = rows.iter().map(|r| r.mean).fold(0.0, f64::max);
        println!("worst mean: {worst:.2}");
    }

    /// Push buttons: mask the centered text so only the border and face bands are compared.
    fn button_mask(rect: Rect) -> Option<Rect> {
        Some(Rect::new(
            rect.x + 8,
            rect.y + 4,
            (rect.width - 16).max(0),
            (rect.height - 8).max(0),
        ))
    }

    /// The four rounded-corner blends of a caption button. The reference's gloss is a
    /// radial gradient that the atlas's linear primitives cannot represent (see
    /// docs/themes.md); the corner pixels are excluded from the numeric comparison.
    fn button_corners(rect: Rect) -> Vec<Rect> {
        let (w, h) = (6.min(rect.width), 6.min(rect.height));
        vec![
            Rect::new(rect.x, rect.y, w, h),
            Rect::new(rect.right() - w, rect.y, w, h),
            Rect::new(rect.x, rect.bottom() - h, w, h),
            Rect::new(rect.right() - w, rect.bottom() - h, w, h),
        ]
    }

    fn caption_button(name: &str) -> bool {
        matches!(
            name,
            "caption minimize"
                | "caption maximize"
                | "caption close"
                | "dialog help button"
                | "dialog close button"
        )
    }

    #[test]
    fn xp_fidelity_review_table() {
        let Some(notepad) = reference("xp-notepad.png") else {
            println!("no XP references found; skipped the fidelity table");
            return;
        };
        let display = reference("xp-display-themes.png").expect("display reference");
        let mouse = reference("xp-cpl-mouse.png").expect("mouse reference");
        let font = reference("xp-font-selector.png").expect("font reference");

        let mut rows = Vec::new();

        // --- frame: resizable (xp-notepad) ---
        let mut harness = Harness::<ResizableWindow>::new(600, 404).expect("a GPU adapter");
        let ours = harness.render();
        ours.save_png(&review_dir().join("xpfix-resizable-window.png"))
            .expect("save render");
        let frame_regions = [
            ("frame left", Rect::new(0, 30, 4, 360)),
            ("frame right", Rect::new(596, 30, 4, 360)),
            ("frame bottom", Rect::new(4, 400, 592, 4)),
            ("caption top-left", Rect::new(0, 0, 7, 12)),
            ("caption top-right", Rect::new(588, 0, 12, 6)),
            ("caption column", Rect::new(300, 0, 1, 30)),
            ("caption minimize", Rect::new(527, 6, 21, 21)),
            ("caption maximize", Rect::new(550, 6, 21, 21)),
            ("caption close", Rect::new(573, 6, 21, 21)),
        ];
        for (name, rect) in frame_regions {
            comparison(name, &crop(&notepad, rect), &crop(&ours, rect));
            let masks = if caption_button(name) {
                button_corners(rect)
            } else {
                Vec::new()
            };
            rows.push(measure_masked(name, &notepad, rect, &ours, rect, &masks));
        }

        // --- frame: fixed dialog (xp-display-themes) ---
        let mut harness = Harness::<FixedDialog>::new(404, 455).expect("a GPU adapter");
        let ours = harness.render();
        ours.save_png(&review_dir().join("xpfix-fixed-dialog.png"))
            .expect("save render");
        let dialog_regions = [
            ("dialog frame left", Rect::new(0, 29, 3, 400)),
            ("dialog frame right", Rect::new(401, 29, 3, 400)),
            ("dialog frame bottom", Rect::new(3, 452, 398, 3)),
            ("dialog caption top-left", Rect::new(0, 0, 7, 12)),
            ("dialog caption column", Rect::new(200, 0, 1, 29)),
            ("dialog help button", Rect::new(355, 5, 21, 21)),
            ("dialog close button", Rect::new(378, 5, 21, 21)),
        ];
        for (name, rect) in dialog_regions {
            comparison(name, &crop(&display, rect), &crop(&ours, rect));
            let masks = if caption_button(name) {
                button_corners(rect)
            } else {
                Vec::new()
            };
            rows.push(measure_masked(name, &display, rect, &ours, rect, &masks));
        }

        // --- text: caption and menu bar (unmasked) ---
        let caption_text = Rect::new(0, 8, 150, 18);
        text_comparison(
            "caption-text",
            &crop(&mouse, caption_text),
            &crop(&ours, caption_text),
        );
        rows.push(measure(
            "caption text",
            &mouse,
            caption_text,
            &ours,
            caption_text,
            None,
        ));

        let mut harness = Harness::<ResizableWindow>::new(600, 404).expect("a GPU adapter");
        let notepad_window = harness.render();
        let menu_text = Rect::new(0, 30, 250, 20);
        text_comparison(
            "menubar-text",
            &crop(&notepad, menu_text),
            &crop(&notepad_window, menu_text),
        );
        rows.push(measure(
            "menu bar text",
            &notepad,
            menu_text,
            &notepad_window,
            menu_text,
            None,
        ));

        // --- controls at reference sizes ---
        let mut harness = Harness::<ControlSheet>::new(500, 260).expect("a GPU adapter");
        let sheet = harness.render();
        sheet
            .save_png(&review_dir().join("xpfix-controls.png"))
            .expect("save render");
        // (name, reference image, reference rect, our rect, mask)
        let controls = [
            (
                "push normal",
                &display,
                Rect::new(240, 423, 73, 21),
                Rect::new(20, 40, 73, 21),
            ),
            (
                "push default",
                &display,
                Rect::new(159, 423, 73, 21),
                Rect::new(110, 40, 73, 21),
            ),
            (
                "push disabled",
                &display,
                Rect::new(321, 423, 73, 21),
                Rect::new(200, 40, 73, 21),
            ),
            (
                "checkbox",
                &mouse,
                Rect::new(33, 91, 13, 13),
                Rect::new(300, 40, 13, 13),
            ),
            (
                "group box corner",
                &mouse,
                Rect::new(373, 176, 8, 8),
                Rect::new(412, 92, 8, 8),
            ),
            (
                "tab selected corner",
                &display,
                Rect::new(12, 36, 6, 10),
                Rect::new(23, 80, 6, 10),
            ),
            (
                "tab unselected corner",
                &display,
                Rect::new(64, 38, 6, 10),
                Rect::new(52, 80, 6, 10),
            ),
            (
                "scrollbar arrow",
                &font,
                Rect::new(142, 78, 17, 17),
                Rect::new(20, 120, 17, 17),
            ),
            (
                "scrollbar thumb",
                &font,
                Rect::new(323, 103, 17, 22),
                Rect::new(20, 140, 17, 22),
            ),
            (
                "combo drop button",
                &display,
                Rect::new(199, 127, 16, 19),
                Rect::new(60, 120, 16, 19),
            ),
        ];
        for (name, reference_image, reference_rect, our_rect) in controls {
            let mask = if name.starts_with("push ") {
                button_mask(our_rect)
            } else if name == "tab unselected corner" {
                // The reference's first "Pointers" glyph starts two pixels into the
                // 6-pixel corner crop; mask it so only the tab art is compared.
                Some(Rect::new(54, 85, 4, 5))
            } else {
                None
            };
            comparison(
                name,
                &crop(reference_image, reference_rect),
                &crop(&sheet, our_rect),
            );
            rows.push(measure(
                name,
                reference_image,
                reference_rect,
                &sheet,
                our_rect,
                mask,
            ));
        }

        // --- text: push buttons, checkbox label, tabs and group caption ---
        let mut harness = Harness::<TextSheet>::new(404, 455).expect("a GPU adapter");
        let text_sheet = harness.render();
        text_sheet
            .save_png(&text_review_dir().join("text-sheet.png"))
            .expect("save text sheet");
        let text_rows = [
            ("push OK text", &display, Rect::new(183, 426, 25, 15)),
            ("push Cancel text", &display, Rect::new(255, 426, 44, 15)),
            ("checkbox label", &mouse, Rect::new(50, 88, 200, 19)),
            ("tab text", &mouse, Rect::new(8, 39, 300, 17)),
            ("group caption", &mouse, Rect::new(26, 68, 220, 15)),
        ];
        for (name, reference_image, rect) in text_rows {
            text_comparison(name, &crop(reference_image, rect), &crop(&text_sheet, rect));
            rows.push(measure(
                name,
                reference_image,
                rect,
                &text_sheet,
                rect,
                None,
            ));
        }

        // --- the whole tab strip, with the caption row masked out ---
        let strip = Rect::new(9, 36, 283, 21);
        comparison("tab strip", &crop(&mouse, strip), &crop(&text_sheet, strip));
        rows.push(measure_masked(
            "tab strip",
            &mouse,
            strip,
            &text_sheet,
            strip,
            &[
                Rect::new(15, 40, 42, 14),
                Rect::new(64, 40, 45, 14),
                Rect::new(114, 40, 82, 14),
                Rect::new(197, 40, 40, 14),
                Rect::new(241, 40, 57, 14),
                // Our XP strike's advances differ from the reference shell font, so
                // the last gutters sit a few pixels off; measure the art, not the type.
                Rect::new(190, 36, 7, 21),
                Rect::new(229, 36, 10, 21),
                Rect::new(286, 36, 7, 21),
                // Antialiased corner blends (the selected tab's rounded top corners
                // and the first gutter's top-left curve).
                Rect::new(9, 36, 3, 4),
                Rect::new(57, 36, 7, 4),
                Rect::new(105, 38, 7, 4),
            ],
        ));

        print_rows(&rows);
        assert!(review_dir().join("frame left.png").is_file());
    }
}

/// Vista Aero Basic fidelity review: renders real bevel windows and measured control
/// parts and compares named regions with the untracked Vista Aero Basic screenshots.
///
/// ```sh
/// cargo test -p bevel --features theme-vista vista_fidelity -- --nocapture
/// ```
#[cfg(all(test, feature = "theme-vista", not(target_arch = "wasm32")))]
mod vista_fidelity {
    use std::path::PathBuf;

    use super::*;
    use crate::{
        app::{Application, Ui},
        frame::BorderStyle,
        platform::headless::Screenshot as Rendered,
        testing::Harness,
        widget::{Accessible, Base, Role, Widget, sealed::WidgetImpl},
    };

    #[derive(Clone)]
    struct Item {
        name: String,
        dest: Rect,
    }

    struct PaintItems {
        base: Base,
        items: Vec<Item>,
    }

    impl PaintItems {
        fn new(bounds: Rect, items: Vec<Item>) -> Self {
            let mut base = Base::with_size(bounds.width, bounds.height);
            base.bounds = bounds;
            Self { base, items }
        }
    }

    impl WidgetImpl<()> for PaintItems {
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
            for item in &self.items {
                cx.nine_slice_named(&item.name, item.dest);
            }
        }
    }

    impl Widget<()> for PaintItems {}

    const UI_FONT: &[u8] = include_bytes!("../../../crates/bevel-fonts/fonts/bevel-ui-sans.bvf");
    const VISTA_UI_FONT: &[u8] =
        include_bytes!("../../../crates/bevel-fonts/fonts/bevel-vista-sans.bvf");

    fn themed_scheme(theme: &Theme, surface: u8) -> crate::theme::classic::Scheme {
        let mut scheme = theme.default_scheme().clone();
        // The screenshots crop the window to its frame: the desktop outside the rounded
        // caption corners is black in the Explorer capture (and a wallpaper in the About
        // capture, whose corners are excluded from the measured regions).
        scheme.desktop = Color::rgb(0x000000);
        scheme.button_face = Color::rgb(surface as u32 * 0x010101);
        scheme
    }

    fn use_vista_font(ui: &mut Ui<()>) {
        ui.set_theme_font(
            "bevel UI Sans",
            crate::Font::from_bytes(UI_FONT).expect("the Vista UI strike is valid"),
        );
        ui.set_theme_font(
            "bevel Vista UI Sans",
            crate::Font::from_bytes(VISTA_UI_FONT).expect("the Vista UI strike is valid"),
        );
    }

    /// A resizable window at the Explorer capture's own size.
    struct ExplorerWindow;

    impl Application for ExplorerWindow {
        type Message = ();
        fn init(ui: &mut Ui<()>) -> Self {
            use_vista_font(ui);
            ui.set_theme(Theme::try_vista().expect("Vista theme"));
            let scheme = themed_scheme(ui.theme().expect("theme"), 0xe8);
            ui.set_scheme(scheme);
            ui.form().caption("").position(0, 0).size(744, 530).id();
            ExplorerWindow
        }
        fn update(&mut self, _: (), _: &mut Ui<()>) {}
    }

    /// The About Windows fixed dialog at the reference's outer size.
    struct AboutDialog;

    impl Application for AboutDialog {
        type Message = ();
        fn init(ui: &mut Ui<()>) -> Self {
            use_vista_font(ui);
            ui.set_theme(Theme::try_vista().expect("Vista theme"));
            let scheme = themed_scheme(ui.theme().expect("theme"), 0xf0);
            ui.set_scheme(scheme);
            ui.form()
                .caption("About Windows")
                .position(0, 0)
                .size(429, 423)
                .border(BorderStyle::Dialog)
                .id();
            AboutDialog
        }
        fn update(&mut self, _: (), _: &mut Ui<()>) {}
    }

    fn add(origin: Point, name: &str, rect: Rect) -> Item {
        Item {
            name: name.to_owned(),
            dest: rect.translate(origin),
        }
    }

    /// The measured message-box push buttons.
    struct ButtonSheet;

    impl Application for ButtonSheet {
        type Message = ();
        fn init(ui: &mut Ui<()>) -> Self {
            ui.set_theme(Theme::try_vista().expect("Vista theme"));
            let scheme = themed_scheme(ui.theme().expect("theme"), 0xf0);
            ui.set_scheme(scheme);
            let o = Point::new(0, 0);
            let items = vec![
                add(o, "Button.PushButton.Normal", Rect::new(20, 40, 141, 21)),
                add(o, "Button.PushButton.Default", Rect::new(20, 70, 88, 21)),
            ];
            let mut form = ui.form().caption("").position(0, 0).size(220, 120);
            form.add(PaintItems::new(Rect::new(0, 0, 220, 120), items));
            ButtonSheet
        }
        fn update(&mut self, _: (), _: &mut Ui<()>) {}
    }

    /// The Welcome Center's checked checkbox on its white panel.
    struct CheckSheet;

    impl Application for CheckSheet {
        type Message = ();
        fn init(ui: &mut Ui<()>) -> Self {
            ui.set_theme(Theme::try_vista().expect("Vista theme"));
            let scheme = themed_scheme(ui.theme().expect("theme"), 0xff);
            ui.set_scheme(scheme);
            let items = vec![add(
                Point::new(0, 0),
                "Button.CheckBox.CheckedNormal",
                Rect::new(20, 40, 13, 13),
            )];
            let mut form = ui.form().caption("").position(0, 0).size(80, 90);
            form.add(PaintItems::new(Rect::new(0, 0, 80, 90), items));
            CheckSheet
        }
        fn update(&mut self, _: (), _: &mut Ui<()>) {}
    }

    /// The Welcome Center scrollbar: an arrow, a full-length thumb and its gripper.
    struct ScrollSheet;

    impl Application for ScrollSheet {
        type Message = ();
        fn init(ui: &mut Ui<()>) -> Self {
            ui.set_theme(Theme::try_vista().expect("Vista theme"));
            let scheme = themed_scheme(ui.theme().expect("theme"), 0xfc);
            ui.set_scheme(scheme);
            let o = Point::new(0, 0);
            let items = vec![
                add(o, "ScrollBar.ArrowBtn.UpNormal", Rect::new(20, 40, 16, 16)),
                add(o, "ScrollBar.ThumbVert.Normal", Rect::new(20, 70, 16, 260)),
                add(o, "ScrollBar.GripperVert.Normal", Rect::new(24, 196, 7, 8)),
            ];
            let mut form = ui.form().caption("").position(0, 0).size(80, 360);
            form.add(PaintItems::new(Rect::new(0, 0, 80, 360), items));
            ScrollSheet
        }
        fn update(&mut self, _: (), _: &mut Ui<()>) {}
    }

    /// The Explorer navigation tree's selection and disclosure triangles plus a blank
    /// details-header cell.
    struct ExplorerParts;

    impl Application for ExplorerParts {
        type Message = ();
        fn init(ui: &mut Ui<()>) -> Self {
            ui.set_theme(Theme::try_vista().expect("Vista theme"));
            let scheme = themed_scheme(ui.theme().expect("theme"), 0xfc);
            ui.set_scheme(scheme);
            let o = Point::new(0, 0);
            let items = vec![
                add(o, "TreeView.Item.Selected", Rect::new(20, 40, 81, 19)),
                add(o, "TreeView.Glyph.Closed", Rect::new(120, 40, 9, 9)),
                add(o, "TreeView.Glyph.Open", Rect::new(120, 60, 9, 9)),
                add(o, "Header.Item.Normal", Rect::new(20, 90, 36, 22)),
            ];
            let mut form = ui.form().caption("").position(0, 0).size(220, 140);
            form.add(PaintItems::new(Rect::new(0, 0, 220, 140), items));
            ExplorerParts
        }
        fn update(&mut self, _: (), _: &mut Ui<()>) {}
    }

    fn review_root() -> PathBuf {
        std::env::var_os("CARGO_TARGET_DIR")
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../target"))
    }

    fn review_dir() -> PathBuf {
        let dir = review_root().join("m4-review").join("item9b");
        std::fs::create_dir_all(&dir).expect("create target/m4-review/item9b");
        dir
    }

    fn reference_dir() -> Option<PathBuf> {
        if let Some(dir) = std::env::var_os("BEVEL_VISTA_REFERENCE") {
            let dir = PathBuf::from(dir);
            return dir.is_dir().then_some(dir);
        }
        let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../target/reference/vista");
        dir.is_dir().then_some(dir)
    }

    fn reference(name: &str) -> Option<Rendered> {
        let path = reference_dir()?.join(name);
        Rendered::load_png(&path).ok()
    }

    fn crop(image: &Rendered, rect: Rect) -> Rendered {
        let x0 = rect.x.max(0) as u32;
        let y0 = rect.y.max(0) as u32;
        let x1 = (rect.right().max(0) as u32).min(image.width);
        let y1 = (rect.bottom().max(0) as u32).min(image.height);
        let width = x1.saturating_sub(x0);
        let height = y1.saturating_sub(y0);
        let mut pixels = Vec::with_capacity((width * height * 4) as usize);
        for y in y0..y1 {
            let start = ((y * image.width + x0) * 4) as usize;
            pixels.extend_from_slice(&image.pixels[start..start + (width * 4) as usize]);
        }
        Rendered {
            width,
            height,
            pixels,
        }
    }

    fn paste(canvas: &mut [u8], canvas_width: u32, image: &Rendered, ox: u32, oy: u32) {
        for y in 0..image.height {
            for x in 0..image.width {
                let source = ((y * image.width + x) * 4) as usize;
                let pixel = &image.pixels[source..source + 4];
                let target = (((oy + y) * canvas_width) + ox + x) as usize * 4;
                let alpha = u32::from(pixel[3]);
                for channel in 0..3 {
                    canvas[target + channel] =
                        ((u32::from(pixel[channel]) * alpha + 255 * (255 - alpha) + 127) / 255)
                            as u8;
                }
                canvas[target + 3] = 255;
            }
        }
    }

    fn zoom(image: &Rendered, factor: u32) -> Rendered {
        let width = image.width * factor;
        let height = image.height * factor;
        let mut pixels = vec![0u8; (width * height * 4) as usize];
        for y in 0..height {
            for x in 0..width {
                let source = (((y / factor) * image.width + x / factor) * 4) as usize;
                let target = ((y * width + x) * 4) as usize;
                pixels[target..target + 4].copy_from_slice(&image.pixels[source..source + 4]);
            }
        }
        Rendered {
            width,
            height,
            pixels,
        }
    }

    fn comparison(name: &str, reference: &Rendered, ours: &Rendered) {
        let (reference, ours) = (zoom(reference, 4), zoom(ours, 4));
        let gap = 12;
        let width = reference.width + gap + ours.width;
        let height = reference.height.max(ours.height);
        let mut rgba = vec![255u8; (width * height * 4) as usize];
        paste(&mut rgba, width, &reference, 0, 0);
        paste(&mut rgba, width, &ours, reference.width + gap, 0);
        let image = Rendered {
            width,
            height,
            pixels: rgba,
        };
        image
            .save_png(&review_dir().join(format!("{name}.png")))
            .expect("write comparison");
    }

    struct Row {
        name: String,
        mean: f64,
        max: u8,
        mean_channels: [f64; 3],
        max_channels: [u8; 3],
    }

    fn measure_masked(
        name: &str,
        ref_image: &Rendered,
        ref_rect: Rect,
        our_image: &Rendered,
        our_rect: Rect,
        masks: &[Rect],
    ) -> Row {
        let (reference, ours) = (crop(ref_image, ref_rect), crop(our_image, our_rect));
        assert_eq!(
            (reference.width, reference.height),
            (ours.width, ours.height),
            "region {name} sizes differ"
        );
        let masks: Vec<Rect> = masks
            .iter()
            .map(|r| r.translate(Point::new(-our_rect.x, -our_rect.y)))
            .collect();
        let mut sum = [0u64; 3];
        let mut max = [0u8; 3];
        let mut count = 0u64;
        for y in 0..reference.height {
            for x in 0..reference.width {
                if masks
                    .iter()
                    .any(|mask| mask.contains(Point::new(x as i32, y as i32)))
                {
                    continue;
                }
                let at = ((y * reference.width + x) * 4) as usize;
                for channel in 0..3 {
                    let error = reference.pixels[at + channel].abs_diff(ours.pixels[at + channel]);
                    sum[channel] += u64::from(error);
                    max[channel] = max[channel].max(error);
                }
                count += 1;
            }
        }
        let mean_channels = sum.map(|s| s as f64 / count.max(1) as f64);
        Row {
            name: name.to_owned(),
            mean: mean_channels.iter().sum::<f64>() / 3.0,
            max: *max.iter().max().unwrap_or(&0),
            mean_channels,
            max_channels: max,
        }
    }

    fn measure(
        name: &str,
        ref_image: &Rendered,
        ref_rect: Rect,
        our_image: &Rendered,
        our_rect: Rect,
    ) -> Row {
        measure_masked(name, ref_image, ref_rect, our_image, our_rect, &[])
    }

    fn print_rows(rows: &[Row]) {
        println!(
            "\n{:<28} {:>6} {:>6}   {:>15}   {:>15}",
            "region", "mean", "max", "mean per channel", "max per channel"
        );
        for row in rows {
            println!(
                "{:<28} {:>6.2} {:>6}   {:>15}   {:>15}",
                row.name,
                row.mean,
                row.max,
                format!(
                    "{:.1}/{:.1}/{:.1}",
                    row.mean_channels[0], row.mean_channels[1], row.mean_channels[2]
                ),
                format!(
                    "{}/{}/{}",
                    row.max_channels[0], row.max_channels[1], row.max_channels[2]
                )
            );
        }
        let worst = rows.iter().map(|r| r.mean).fold(0.0, f64::max);
        println!("worst mean: {worst:.2}");
    }

    fn button_mask(rect: Rect) -> Rect {
        Rect::new(
            rect.x + 8,
            rect.y + 3,
            (rect.width - 16).max(0),
            (rect.height - 6).max(0),
        )
    }

    fn button_corners(rect: Rect) -> Vec<Rect> {
        let (w, h) = (6.min(rect.width), 6.min(rect.height));
        vec![
            Rect::new(rect.x, rect.y, w, h),
            Rect::new(rect.right() - w, rect.y, w, h),
            Rect::new(rect.x, rect.bottom() - h, w, h),
            Rect::new(rect.right() - w, rect.bottom() - h, w, h),
        ]
    }

    #[test]
    fn vista_fidelity_review_table() {
        let Some(explorer) = reference("vista-explorer-aerobasic.png") else {
            println!("no Vista references found; skipped the fidelity table");
            return;
        };
        let Some(about) = reference("vista-homebasic-rtm-5.png") else {
            println!("no About Windows reference found; skipped the fidelity table");
            return;
        };
        let Some(msgbox) = reference("vista-search-online-dialog.png") else {
            println!("no message-box reference found; skipped the fidelity table");
            return;
        };
        let Some(welcome) = reference("vista-homebasic-rtm-3.png") else {
            println!("no Welcome Center reference found; skipped the fidelity table");
            return;
        };

        let mut rows = Vec::new();

        // --- resizable window frame and caption (Explorer, 744x530) ---
        let mut harness = Harness::<ExplorerWindow>::new(744, 530).expect("a GPU adapter");
        let ours = harness.render();
        ours.save_png(&review_dir().join("explorer-window.png"))
            .expect("save render");
        let frame_regions = [
            // The capture is cropped one pixel inside the window's outer dark line.
            ("frame left band", Rect::new(1, 150, 7, 350)),
            ("frame right band", Rect::new(736, 150, 6, 350)),
            ("frame bottom band", Rect::new(20, 522, 700, 6)),
            ("caption column", Rect::new(300, 0, 1, 28)),
            ("caption top-left", Rect::new(0, 0, 12, 12)),
            ("caption top-right", Rect::new(732, 0, 10, 12)),
            ("caption minimize", Rect::new(646, 10, 28, 15)),
            ("caption maximize", Rect::new(676, 10, 28, 15)),
            ("caption close", Rect::new(706, 10, 28, 15)),
        ];
        for (name, rect) in frame_regions {
            comparison(name, &crop(&explorer, rect), &crop(&ours, rect));
            let masks = if name.starts_with("caption m") || name == "caption close" {
                button_corners(rect)
            } else if name == "caption top-left" {
                // The outer window corner is antialiased over the black desktop.
                vec![Rect::new(0, 0, 4, 1), Rect::new(0, 1, 3, 1)]
            } else if name == "caption top-right" {
                // The capture's right edge carries Aero Basic's compositor glow.
                vec![
                    Rect::new(739, 0, 3, 3),
                    Rect::new(740, 0, 2, 12),
                    Rect::new(732, 10, 2, 2),
                ]
            } else {
                Vec::new()
            };
            rows.push(measure_masked(name, &explorer, rect, &ours, rect, &masks));
        }

        // --- fixed dialog frame and caption (About, offset +30,+33 in the capture) ---
        let mut harness = Harness::<AboutDialog>::new(429, 423).expect("a GPU adapter");
        let ours = harness.render();
        ours.save_png(&review_dir().join("about-dialog.png"))
            .expect("save render");
        let dialog_at = Point::new(30, 33);
        let dialog_regions = [
            ("dialog frame left glow", Rect::new(0, 28, 8, 100)),
            ("dialog frame left rest", Rect::new(0, 128, 8, 260)),
            ("dialog frame right glow", Rect::new(423, 28, 4, 100)),
            ("dialog frame right rest", Rect::new(423, 128, 4, 260)),
            ("dialog frame bottom band", Rect::new(20, 417, 380, 4)),
            ("dialog caption column", Rect::new(170, 0, 1, 28)),
            ("dialog caption top-left", Rect::new(0, 0, 12, 12)),
            ("dialog close", Rect::new(380, 2, 42, 15)),
        ];
        for (name, local) in dialog_regions {
            let reference_rect = local.translate(dialog_at);
            comparison(name, &crop(&about, reference_rect), &crop(&ours, local));
            let masks = if name == "dialog close" {
                button_corners(local)
            } else if name == "dialog caption top-left" {
                // The About dialog sits on the wallpaper: only the pixels outside its
                // rounded window corner are wallpaper, and the caption text is a font
                // comparison. The corner curve, border and left glow are scored.
                vec![
                    Rect::new(local.x, local.y, 5, 1),
                    Rect::new(local.x, local.y + 1, 4, 1),
                    Rect::new(local.x, local.y + 2, 3, 1),
                    Rect::new(local.x, local.y + 3, 2, 1),
                    Rect::new(local.x, local.y + 4, 1, 1),
                    Rect::new(local.x, local.y + 5, 1, 1),
                    Rect::new(local.x + 9, local.y + 6, 3, 6),
                ]
            } else {
                Vec::new()
            };
            rows.push(measure_masked(
                name,
                &about,
                reference_rect,
                &ours,
                local,
                &masks,
            ));
        }
        let caption_text = Rect::new(9, 7, 110, 12);
        comparison(
            "dialog caption text",
            &crop(&about, caption_text.translate(dialog_at)),
            &crop(&ours, caption_text),
        );
        rows.push(measure(
            "dialog caption text",
            &about,
            caption_text.translate(dialog_at),
            &ours,
            caption_text,
        ));

        // --- push buttons (Search online dialog, 225..461 x 135..155) ---
        let mut harness = Harness::<ButtonSheet>::new(220, 120).expect("a GPU adapter");
        let buttons = harness.render();
        buttons
            .save_png(&review_dir().join("button-sheet.png"))
            .expect("save button sheet");
        let push_regions = [
            (
                "push normal",
                Rect::new(225, 135, 141, 21),
                Rect::new(20, 40, 141, 21),
            ),
            (
                "push default",
                Rect::new(374, 135, 88, 21),
                Rect::new(20, 70, 88, 21),
            ),
        ];
        for (name, reference_rect, our_rect) in push_regions {
            comparison(
                name,
                &crop(&msgbox, reference_rect),
                &crop(&buttons, our_rect),
            );
            let mut masks = button_corners(our_rect);
            masks.push(button_mask(our_rect));
            rows.push(measure_masked(
                name,
                &msgbox,
                reference_rect,
                &buttons,
                our_rect,
                &masks,
            ));
        }

        // --- checked checkbox (Welcome Center, box at 248,641) ---
        let mut harness = Harness::<CheckSheet>::new(80, 90).expect("a GPU adapter");
        let check = harness.render();
        check
            .save_png(&review_dir().join("check-sheet.png"))
            .expect("save check sheet");
        let reference_rect = Rect::new(248, 641, 13, 13);
        let our_rect = Rect::new(20, 40, 13, 13);
        comparison(
            "checkbox",
            &crop(&welcome, reference_rect),
            &crop(&check, our_rect),
        );
        rows.push(measure(
            "checkbox",
            &welcome,
            reference_rect,
            &check,
            our_rect,
        ));

        // --- scrollbar up arrow and thumb (Welcome Center, x1109, arrow y328) ---
        let mut harness = Harness::<ScrollSheet>::new(80, 360).expect("a GPU adapter");
        let scroll = harness.render();
        scroll
            .save_png(&review_dir().join("scroll-sheet.png"))
            .expect("save scrollbar sheet");
        let arrow_ref = Rect::new(1109, 328, 16, 16);
        let arrow_ours = Rect::new(20, 40, 16, 16);
        comparison(
            "scrollbar arrow",
            &crop(&welcome, arrow_ref),
            &crop(&scroll, arrow_ours),
        );
        rows.push(measure(
            "scrollbar arrow",
            &welcome,
            arrow_ref,
            &scroll,
            arrow_ours,
        ));
        let thumb_ref = Rect::new(1109, 346, 16, 260);
        let thumb_ours = Rect::new(20, 70, 16, 260);
        comparison(
            "scrollbar thumb",
            &crop(&welcome, thumb_ref),
            &crop(&scroll, thumb_ours),
        );
        rows.push(measure(
            "scrollbar thumb",
            &welcome,
            thumb_ref,
            &scroll,
            thumb_ours,
        ));

        // --- navigation-tree selection and triangles, details header ---
        let mut harness = Harness::<ExplorerParts>::new(220, 140).expect("a GPU adapter");
        let parts = harness.render();
        parts
            .save_png(&review_dir().join("explorer-parts.png"))
            .expect("save Explorer parts sheet");
        let selection_ref = Rect::new(36, 297, 81, 19);
        let selection_ours = Rect::new(20, 40, 81, 19);
        comparison(
            "tree selection",
            &crop(&explorer, selection_ref),
            &crop(&parts, selection_ours),
        );
        rows.push(measure_masked(
            "tree selection",
            &explorer,
            selection_ref,
            &parts,
            selection_ours,
            // The selected "Computer" row carries its icon and label; compare the row's
            // fill and border, not the app content drawn over them.
            &[
                Rect::new(selection_ours.x + 2, selection_ours.y + 2, 75, 15),
                Rect::new(selection_ours.x, selection_ours.y + 15, 81, 4),
                Rect::new(selection_ours.x + 1, selection_ours.y, 1, 19),
                Rect::new(selection_ours.x + 79, selection_ours.y, 1, 19),
            ],
        ));
        // Compare the 6-px-wide triangle itself, not the transparent margins of its cell.
        let closed_ref = Rect::new(29, 265, 6, 9);
        let closed_ours = Rect::new(123, 40, 6, 9);
        comparison(
            "tree glyph closed",
            &crop(&explorer, closed_ref),
            &crop(&parts, closed_ours),
        );
        rows.push(measure(
            "tree glyph closed",
            &explorer,
            closed_ref,
            &parts,
            closed_ours,
        ));
        let open_ref = Rect::new(28, 304, 6, 6);
        let open_ours = Rect::new(123, 62, 6, 6);
        comparison(
            "tree glyph open",
            &crop(&explorer, open_ref),
            &crop(&parts, open_ours),
        );
        rows.push(measure(
            "tree glyph open",
            &explorer,
            open_ref,
            &parts,
            open_ours,
        ));
        let header_ref = Rect::new(700, 94, 36, 22);
        let header_ours = Rect::new(20, 90, 36, 22);
        comparison(
            "details header",
            &crop(&explorer, header_ref),
            &crop(&parts, header_ours),
        );
        rows.push(measure(
            "details header",
            &explorer,
            header_ref,
            &parts,
            header_ours,
        ));

        print_rows(&rows);
        assert!(review_dir().join("frame left band.png").is_file());
    }
}

///
/// Run with the Vista data enabled:
///
/// ```sh
/// cargo test -p bevel --features theme-vista vista_atlas_review -- --nocapture
/// ```
#[cfg(all(test, feature = "theme-vista", not(target_arch = "wasm32")))]
mod vista_review {
    use std::path::{Path, PathBuf};

    use super::*;
    use crate::{
        app::{Application, Ui},
        platform::headless::Screenshot as Rendered,
        testing::Harness,
        widget::{Accessible, Base, Role, Widget, sealed::WidgetImpl},
    };

    #[derive(Clone)]
    struct Item {
        name: String,
        dest: Rect,
    }

    struct PaintItems {
        base: Base,
        items: Vec<Item>,
    }

    impl PaintItems {
        fn new(bounds: Rect, items: Vec<Item>) -> Self {
            let mut base = Base::with_size(bounds.width, bounds.height);
            base.bounds = bounds;
            Self { base, items }
        }
    }

    impl WidgetImpl<()> for PaintItems {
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
            for item in &self.items {
                cx.nine_slice_named(&item.name, item.dest);
            }
        }
    }

    impl Widget<()> for PaintItems {}

    const SHEET_COLUMNS: i32 = 12;
    const CELL_WIDTH: i32 = 104;
    const CELL_HEIGHT: i32 = 38;
    const SHEET_ORIGIN: Point = Point::new(8, 40);

    fn sheet_items(theme: &Theme) -> Vec<Item> {
        let mut parts: Vec<(String, Rect)> = theme
            .parts()
            .map(|part| (part.name().to_owned(), part.rect()))
            .collect();
        parts.sort_by(|a, b| a.0.cmp(&b.0));
        parts
            .into_iter()
            .enumerate()
            .map(|(index, (name, rect))| {
                let column = index as i32 % SHEET_COLUMNS;
                let row = index as i32 / SHEET_COLUMNS;
                Item {
                    name,
                    dest: Rect::new(
                        SHEET_ORIGIN.x + column * CELL_WIDTH + (CELL_WIDTH - rect.width) / 2,
                        SHEET_ORIGIN.y + row * CELL_HEIGHT + (CELL_HEIGHT - rect.height) / 2,
                        rect.width,
                        rect.height,
                    ),
                }
            })
            .collect()
    }

    fn add(origin: Point, name: &str, rect: Rect) -> Item {
        Item {
            name: name.to_owned(),
            dest: rect.translate(origin),
        }
    }

    struct SheetApp;

    impl Application for SheetApp {
        type Message = ();

        fn init(ui: &mut Ui<()>) -> Self {
            let theme = Theme::try_vista().expect("the embedded Vista theme loads");
            let items = sheet_items(&theme);
            ui.set_theme(theme);
            let mut form = ui
                .form()
                .caption("Vista atlas review")
                .position(0, 0)
                .size(1280, 600);
            form.add(PaintItems::new(Rect::new(0, 0, 1280, 600), items));
            SheetApp
        }

        fn update(&mut self, _message: (), _ui: &mut Ui<()>) {}
    }

    struct CaptionApp;

    impl Application for CaptionApp {
        type Message = ();

        fn init(ui: &mut Ui<()>) -> Self {
            ui.set_theme(Theme::try_vista().expect("the embedded Vista theme loads"));
            let origin = Point::new(8, 40);
            let items = vec![
                add(origin, "Window.Caption.Active", Rect::new(0, 0, 600, 28)),
                add(
                    origin,
                    "Window.MinimizeButton.Normal",
                    Rect::new(527, 10, 28, 15),
                ),
                add(
                    origin,
                    "Window.MaximizeButton.Normal",
                    Rect::new(557, 10, 28, 15),
                ),
                add(
                    origin,
                    "Window.CloseButton.Normal",
                    Rect::new(587, 10, 28, 15),
                ),
            ];
            let mut form = ui
                .form()
                .caption("Caption mock")
                .position(0, 0)
                .size(620, 120);
            form.add(PaintItems::new(Rect::new(0, 0, 620, 120), items));
            CaptionApp
        }

        fn update(&mut self, _message: (), _ui: &mut Ui<()>) {}
    }

    struct InactiveCaptionApp;

    impl Application for InactiveCaptionApp {
        type Message = ();

        fn init(ui: &mut Ui<()>) -> Self {
            ui.set_theme(Theme::try_vista().expect("the embedded Vista theme loads"));
            let origin = Point::new(8, 40);
            let items = vec![add(
                origin,
                "Window.Caption.Inactive",
                Rect::new(0, 0, 600, 28),
            )];
            let mut form = ui
                .form()
                .caption("Inactive caption mock")
                .position(0, 0)
                .size(620, 120);
            form.add(PaintItems::new(Rect::new(0, 0, 620, 120), items));
            InactiveCaptionApp
        }

        fn update(&mut self, _message: (), _ui: &mut Ui<()>) {}
    }

    struct DialogApp;

    impl Application for DialogApp {
        type Message = ();

        fn init(ui: &mut Ui<()>) -> Self {
            ui.set_theme(Theme::try_vista().expect("the embedded Vista theme loads"));
            let origin = Point::new(8, 40);
            let items = vec![
                add(
                    origin,
                    "Window.CaptionFixed.Active",
                    Rect::new(0, 0, 404, 28),
                ),
                add(
                    origin,
                    "Window.CloseButtonSingle.Normal",
                    Rect::new(354, 7, 42, 15),
                ),
            ];
            let mut form = ui
                .form()
                .caption("Dialog mock")
                .position(0, 0)
                .size(424, 120);
            form.add(PaintItems::new(Rect::new(0, 0, 424, 120), items));
            DialogApp
        }

        fn update(&mut self, _message: (), _ui: &mut Ui<()>) {}
    }

    struct WindowApp;

    impl Application for WindowApp {
        type Message = ();

        fn init(ui: &mut Ui<()>) -> Self {
            ui.set_theme(Theme::try_vista().expect("the embedded Vista theme loads"));
            let origin = Point::new(8, 40);
            let items = vec![
                add(origin, "Window.Frame.Resizable", Rect::new(0, 0, 600, 404)),
                add(origin, "Window.Caption.Active", Rect::new(0, 0, 600, 28)),
                add(
                    origin,
                    "Window.MinimizeButton.Normal",
                    Rect::new(527, 10, 28, 15),
                ),
                add(
                    origin,
                    "Window.MaximizeButton.Normal",
                    Rect::new(557, 10, 28, 15),
                ),
                add(
                    origin,
                    "Window.CloseButton.Normal",
                    Rect::new(587, 10, 28, 15),
                ),
            ];
            let mut form = ui
                .form()
                .caption("Window mock")
                .position(0, 0)
                .size(620, 480);
            form.add(PaintItems::new(Rect::new(0, 0, 620, 480), items));
            WindowApp
        }

        fn update(&mut self, _message: (), _ui: &mut Ui<()>) {}
    }

    struct ButtonsApp;

    impl Application for ButtonsApp {
        type Message = ();

        fn init(ui: &mut Ui<()>) -> Self {
            ui.set_theme(Theme::try_vista().expect("the embedded Vista theme loads"));
            let origin = Point::new(8, 40);
            let items = vec![
                add(origin, "Button.PushButton.Normal", Rect::new(0, 0, 48, 21)),
                add(origin, "Button.PushButton.Hot", Rect::new(52, 0, 48, 21)),
                add(
                    origin,
                    "Button.PushButton.Pressed",
                    Rect::new(104, 0, 48, 21),
                ),
                add(
                    origin,
                    "Button.PushButton.Default",
                    Rect::new(156, 0, 48, 21),
                ),
                add(
                    origin,
                    "Button.PushButton.Disabled",
                    Rect::new(208, 0, 48, 21),
                ),
                add(
                    origin,
                    "Button.PushButton.Focused",
                    Rect::new(260, 0, 48, 21),
                ),
            ];
            let mut form = ui
                .form()
                .caption("Buttons mock")
                .position(0, 0)
                .size(340, 100);
            form.add(PaintItems::new(Rect::new(0, 0, 340, 100), items));
            ButtonsApp
        }

        fn update(&mut self, _message: (), _ui: &mut Ui<()>) {}
    }

    struct CheckApp;

    impl Application for CheckApp {
        type Message = ();

        fn init(ui: &mut Ui<()>) -> Self {
            ui.set_theme(Theme::try_vista().expect("the embedded Vista theme loads"));
            let origin = Point::new(8, 40);
            let items = vec![
                add(
                    origin,
                    "Button.CheckBox.UncheckedNormal",
                    Rect::new(0, 0, 13, 13),
                ),
                add(
                    origin,
                    "Button.CheckBox.CheckedNormal",
                    Rect::new(20, 0, 13, 13),
                ),
                add(
                    origin,
                    "Button.RadioButton.UncheckedNormal",
                    Rect::new(0, 20, 13, 13),
                ),
                add(
                    origin,
                    "Button.RadioButton.CheckedNormal",
                    Rect::new(20, 20, 13, 13),
                ),
            ];
            let mut form = ui
                .form()
                .caption("Check mock")
                .position(0, 0)
                .size(120, 100);
            form.add(PaintItems::new(Rect::new(0, 0, 120, 100), items));
            CheckApp
        }

        fn update(&mut self, _message: (), _ui: &mut Ui<()>) {}
    }

    struct ScrollBarApp;

    impl Application for ScrollBarApp {
        type Message = ();

        fn init(ui: &mut Ui<()>) -> Self {
            ui.set_theme(Theme::try_vista().expect("the embedded Vista theme loads"));
            let origin = Point::new(8, 40);
            let items = vec![
                add(
                    origin,
                    "ScrollBar.ArrowBtn.UpNormal",
                    Rect::new(0, 0, 16, 16),
                ),
                add(
                    origin,
                    "ScrollBar.Track.VertNormal",
                    Rect::new(0, 16, 16, 132),
                ),
                add(
                    origin,
                    "ScrollBar.ThumbVert.Normal",
                    Rect::new(0, 20, 16, 110),
                ),
                add(
                    origin,
                    "ScrollBar.GripperVert.Normal",
                    Rect::new(5, 68, 7, 8),
                ),
                add(
                    origin,
                    "ScrollBar.ArrowBtn.DownNormal",
                    Rect::new(0, 148, 16, 16),
                ),
            ];
            let mut form = ui
                .form()
                .caption("Scrollbar mock")
                .position(0, 0)
                .size(120, 200);
            form.add(PaintItems::new(Rect::new(0, 0, 120, 200), items));
            ScrollBarApp
        }

        fn update(&mut self, _message: (), _ui: &mut Ui<()>) {}
    }

    struct TabsApp;

    impl Application for TabsApp {
        type Message = ();

        fn init(ui: &mut Ui<()>) -> Self {
            ui.set_theme(Theme::try_vista().expect("the embedded Vista theme loads"));
            let origin = Point::new(8, 40);
            let items = vec![
                add(origin, "Tab.TabItemFirst.Normal", Rect::new(0, 0, 24, 19)),
                add(origin, "Tab.TabItem.Normal", Rect::new(26, 0, 24, 19)),
                add(origin, "Tab.TabItem.Hot", Rect::new(52, 0, 24, 19)),
                add(origin, "Tab.TabItem.Selected", Rect::new(78, 0, 24, 21)),
                add(
                    origin,
                    "Tab.TabItemLast.Selected",
                    Rect::new(104, 0, 24, 21),
                ),
                add(origin, "Tab.Pane.Normal", Rect::new(0, 25, 130, 70)),
            ];
            let mut form = ui.form().caption("Tabs mock").position(0, 0).size(200, 160);
            form.add(PaintItems::new(Rect::new(0, 0, 200, 160), items));
            TabsApp
        }

        fn update(&mut self, _message: (), _ui: &mut Ui<()>) {}
    }

    struct ComboApp;

    impl Application for ComboApp {
        type Message = ();

        fn init(ui: &mut Ui<()>) -> Self {
            ui.set_theme(Theme::try_vista().expect("the embedded Vista theme loads"));
            let origin = Point::new(8, 40);
            let items = vec![
                add(origin, "ComboBox.Field.Normal", Rect::new(0, 0, 120, 22)),
                add(
                    origin,
                    "ComboBox.DropButton.Normal",
                    Rect::new(120, 0, 17, 22),
                ),
                add(origin, "ComboBox.Field.Hot", Rect::new(0, 32, 120, 22)),
                add(
                    origin,
                    "ComboBox.DropButton.Pressed",
                    Rect::new(120, 32, 17, 22),
                ),
                add(origin, "ComboBox.Field.Disabled", Rect::new(0, 64, 120, 22)),
                add(
                    origin,
                    "ComboBox.DropButton.Disabled",
                    Rect::new(120, 64, 17, 22),
                ),
            ];
            let mut form = ui
                .form()
                .caption("Combo mock")
                .position(0, 0)
                .size(300, 160);
            form.add(PaintItems::new(Rect::new(0, 0, 300, 160), items));
            ComboApp
        }

        fn update(&mut self, _message: (), _ui: &mut Ui<()>) {}
    }

    struct ProgressApp;

    impl Application for ProgressApp {
        type Message = ();

        fn init(ui: &mut Ui<()>) -> Self {
            ui.set_theme(Theme::try_vista().expect("the embedded Vista theme loads"));
            let origin = Point::new(8, 40);
            let mut items = vec![add(
                origin,
                "Progress.Track.Normal",
                Rect::new(0, 0, 200, 16),
            )];
            for i in 0..10 {
                items.push(add(
                    origin,
                    "Progress.Chunk.Normal",
                    Rect::new(2 + i * 14, 2, 8, 12),
                ));
            }
            let mut form = ui
                .form()
                .caption("Progress mock")
                .position(0, 0)
                .size(300, 120);
            form.add(PaintItems::new(Rect::new(0, 0, 300, 120), items));
            ProgressApp
        }

        fn update(&mut self, _message: (), _ui: &mut Ui<()>) {}
    }

    struct MenuApp;

    impl Application for MenuApp {
        type Message = ();

        fn init(ui: &mut Ui<()>) -> Self {
            ui.set_theme(Theme::try_vista().expect("the embedded Vista theme loads"));
            let origin = Point::new(8, 40);
            let items = vec![
                add(origin, "Menu.Bar.Normal", Rect::new(0, 0, 300, 19)),
                add(origin, "Menu.PopupFrame.Normal", Rect::new(0, 22, 180, 96)),
                add(origin, "Menu.PopupItem.Normal", Rect::new(2, 24, 176, 22)),
                add(origin, "Menu.PopupItem.Hot", Rect::new(2, 46, 176, 22)),
                add(origin, "Menu.CheckMark.Normal", Rect::new(4, 27, 13, 13)),
                add(origin, "Menu.RadioMark.Normal", Rect::new(4, 49, 13, 13)),
                add(origin, "Menu.Separator.Normal", Rect::new(2, 70, 176, 8)),
                add(origin, "Menu.SubmenuArrow.Normal", Rect::new(167, 51, 5, 9)),
            ];
            let mut form = ui.form().caption("Menu mock").position(0, 0).size(360, 180);
            form.add(PaintItems::new(Rect::new(0, 0, 360, 180), items));
            MenuApp
        }

        fn update(&mut self, _message: (), _ui: &mut Ui<()>) {}
    }

    struct HeaderApp;

    impl Application for HeaderApp {
        type Message = ();

        fn init(ui: &mut Ui<()>) -> Self {
            ui.set_theme(Theme::try_vista().expect("the embedded Vista theme loads"));
            let origin = Point::new(8, 40);
            let items = vec![
                add(origin, "Header.Item.Normal", Rect::new(0, 0, 80, 22)),
                add(origin, "Header.Item.Hot", Rect::new(82, 0, 80, 22)),
                add(origin, "Header.Item.Pressed", Rect::new(164, 0, 80, 22)),
                add(origin, "Header.SortArrow.Up", Rect::new(64, 8, 7, 4)),
                add(origin, "Header.SortArrow.Down", Rect::new(146, 8, 7, 4)),
            ];
            let mut form = ui
                .form()
                .caption("Header mock")
                .position(0, 0)
                .size(300, 100);
            form.add(PaintItems::new(Rect::new(0, 0, 300, 100), items));
            HeaderApp
        }

        fn update(&mut self, _message: (), _ui: &mut Ui<()>) {}
    }

    struct TreeApp;

    impl Application for TreeApp {
        type Message = ();

        fn init(ui: &mut Ui<()>) -> Self {
            ui.set_theme(Theme::try_vista().expect("the embedded Vista theme loads"));
            let origin = Point::new(8, 40);
            let items = vec![
                add(origin, "TreeView.Field.Normal", Rect::new(0, 0, 200, 60)),
                add(origin, "TreeView.Glyph.Closed", Rect::new(4, 4, 9, 9)),
                add(origin, "TreeView.Glyph.Open", Rect::new(4, 24, 9, 9)),
                add(origin, "TreeView.Line.Normal", Rect::new(8, 14, 1, 8)),
                add(origin, "TreeView.Item.Selected", Rect::new(16, 38, 160, 18)),
                add(origin, "ListView.Field.Normal", Rect::new(0, 62, 200, 40)),
                add(origin, "ListBox.Item.Selected", Rect::new(4, 66, 160, 18)),
            ];
            let mut form = ui.form().caption("Tree mock").position(0, 0).size(260, 180);
            form.add(PaintItems::new(Rect::new(0, 0, 260, 180), items));
            TreeApp
        }

        fn update(&mut self, _message: (), _ui: &mut Ui<()>) {}
    }

    /// Renders a window frame and caption at the Explorer reference's own geometry.
    struct ExplorerApp;

    impl Application for ExplorerApp {
        type Message = ();

        fn init(ui: &mut Ui<()>) -> Self {
            ui.set_theme(Theme::try_vista().expect("the embedded Vista theme loads"));
            let o = Point::new(8, 50);
            let items = vec![
                Item {
                    name: "Window.Frame.Resizable".to_owned(),
                    dest: Rect::new(0, 0, 744, 530).translate(o),
                },
                Item {
                    name: "Window.Caption.Active".to_owned(),
                    dest: Rect::new(0, 0, 744, 28).translate(o),
                },
                Item {
                    name: "Window.MinimizeButton.Normal".to_owned(),
                    dest: Rect::new(646, 10, 28, 15).translate(o),
                },
                Item {
                    name: "Window.MaximizeButton.Normal".to_owned(),
                    dest: Rect::new(676, 10, 28, 15).translate(o),
                },
                Item {
                    name: "Window.CloseButton.Normal".to_owned(),
                    dest: Rect::new(706, 10, 28, 15).translate(o),
                },
            ];
            let mut form = ui
                .form()
                .caption("Explorer mock")
                .position(0, 0)
                .size(760, 610);
            form.add(PaintItems::new(Rect::new(0, 0, 760, 610), items));
            ExplorerApp
        }

        fn update(&mut self, _message: (), _ui: &mut Ui<()>) {}
    }

    /// The two measured message-box buttons at their reference sizes.
    struct ReferenceButtonsApp;

    impl Application for ReferenceButtonsApp {
        type Message = ();

        fn init(ui: &mut Ui<()>) -> Self {
            ui.set_theme(Theme::try_vista().expect("the embedded Vista theme loads"));
            let o = Point::new(8, 50);
            let items = vec![
                Item {
                    name: "Button.PushButton.Normal".to_owned(),
                    dest: Rect::new(0, 0, 140, 21).translate(o),
                },
                Item {
                    name: "Button.PushButton.Default".to_owned(),
                    dest: Rect::new(149, 0, 88, 21).translate(o),
                },
            ];
            let mut form = ui
                .form()
                .caption("Reference buttons")
                .position(0, 0)
                .size(256, 79);
            form.add(PaintItems::new(Rect::new(0, 0, 256, 79), items));
            ReferenceButtonsApp
        }

        fn update(&mut self, _message: (), _ui: &mut Ui<()>) {}
    }

    struct ReferenceCheckApp;

    impl Application for ReferenceCheckApp {
        type Message = ();

        fn init(ui: &mut Ui<()>) -> Self {
            ui.set_theme(Theme::try_vista().expect("the embedded Vista theme loads"));
            let o = Point::new(8, 50);
            let items = vec![Item {
                name: "Button.CheckBox.CheckedNormal".to_owned(),
                dest: Rect::new(3, 3, 13, 13).translate(o),
            }];
            let mut form = ui
                .form()
                .caption("Reference check")
                .position(0, 0)
                .size(41, 80);
            form.add(PaintItems::new(Rect::new(0, 0, 41, 80), items));
            ReferenceCheckApp
        }

        fn update(&mut self, _message: (), _ui: &mut Ui<()>) {}
    }

    struct ReferenceScrollApp;

    impl Application for ReferenceScrollApp {
        type Message = ();

        fn init(ui: &mut Ui<()>) -> Self {
            ui.set_theme(Theme::try_vista().expect("the embedded Vista theme loads"));
            let o = Point::new(8, 50);
            let items = vec![
                Item {
                    name: "ScrollBar.ArrowBtn.UpNormal".to_owned(),
                    dest: Rect::new(0, 0, 16, 16).translate(o),
                },
                Item {
                    name: "ScrollBar.Track.VertNormal".to_owned(),
                    dest: Rect::new(0, 16, 16, 132).translate(o),
                },
                Item {
                    name: "ScrollBar.ThumbVert.Normal".to_owned(),
                    dest: Rect::new(0, 20, 16, 110).translate(o),
                },
                Item {
                    name: "ScrollBar.GripperVert.Normal".to_owned(),
                    dest: Rect::new(5, 68, 7, 8).translate(o),
                },
                Item {
                    name: "ScrollBar.ArrowBtn.DownNormal".to_owned(),
                    dest: Rect::new(0, 148, 16, 16).translate(o),
                },
            ];
            let mut form = ui
                .form()
                .caption("Reference scrollbar")
                .position(0, 0)
                .size(32, 222);
            form.add(PaintItems::new(Rect::new(0, 0, 32, 222), items));
            ReferenceScrollApp
        }

        fn update(&mut self, _message: (), _ui: &mut Ui<()>) {}
    }

    struct ReferenceTreeApp;

    impl Application for ReferenceTreeApp {
        type Message = ();

        fn init(ui: &mut Ui<()>) -> Self {
            ui.set_theme(Theme::try_vista().expect("the embedded Vista theme loads"));
            let o = Point::new(8, 50);
            let items = vec![
                Item {
                    name: "TreeView.Field.Normal".to_owned(),
                    dest: Rect::new(0, 0, 150, 30).translate(o),
                },
                Item {
                    name: "TreeView.Item.Selected".to_owned(),
                    dest: Rect::new(6, 7, 80, 18).translate(o),
                },
            ];
            let mut form = ui
                .form()
                .caption("Reference tree")
                .position(0, 0)
                .size(166, 88);
            form.add(PaintItems::new(Rect::new(0, 0, 166, 88), items));
            ReferenceTreeApp
        }

        fn update(&mut self, _message: (), _ui: &mut Ui<()>) {}
    }

    struct ReferenceCloseApp;

    impl Application for ReferenceCloseApp {
        type Message = ();

        fn init(ui: &mut Ui<()>) -> Self {
            ui.set_theme(Theme::try_vista().expect("the embedded Vista theme loads"));
            let o = Point::new(8, 50);
            let items = vec![Item {
                name: "Window.CloseButtonSingle.Normal".to_owned(),
                dest: Rect::new(0, 0, 42, 15).translate(o),
            }];
            let mut form = ui
                .form()
                .caption("Reference close")
                .position(0, 0)
                .size(58, 73);
            form.add(PaintItems::new(Rect::new(0, 0, 58, 73), items));
            ReferenceCloseApp
        }

        fn update(&mut self, _message: (), _ui: &mut Ui<()>) {}
    }

    fn review_dir() -> PathBuf {
        let root = std::env::var_os("CARGO_TARGET_DIR")
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../target"));
        let dir = root.join("m4-review");
        std::fs::create_dir_all(&dir).expect("create target/m4-review");
        dir
    }

    fn save(harness: &mut Harness<impl Application<Message = ()>>, name: &str) -> Rendered {
        let image = harness.render();
        let path = review_dir().join(format!("{name}.png"));
        image.save_png(&path).expect("write the review image");
        println!("wrote {}", path.display());
        image
    }

    fn save_crop(
        harness: &mut Harness<impl Application<Message = ()>>,
        name: &str,
        rect: Rect,
    ) -> Rendered {
        let image = save(harness, name);
        crop(&image, rect)
    }

    /// The Vista reference screenshots are untracked measurement material. A run without
    /// them still writes the sheets; only the comparisons are skipped.
    fn reference_dir() -> Option<PathBuf> {
        if let Some(dir) = std::env::var_os("BEVEL_VISTA_REFERENCE") {
            let dir = PathBuf::from(dir);
            return dir.is_dir().then_some(dir);
        }
        let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../target/reference/vista");
        dir.is_dir().then_some(dir)
    }

    fn reference(name: &str) -> Option<Rendered> {
        let path = reference_dir()?.join(name);
        Rendered::load_png(&path).ok()
    }

    fn crop(image: &Rendered, rect: Rect) -> Rendered {
        let x0 = rect.x.max(0) as u32;
        let y0 = rect.y.max(0) as u32;
        let x1 = (rect.right().max(0) as u32).min(image.width);
        let y1 = (rect.bottom().max(0) as u32).min(image.height);
        let width = x1.saturating_sub(x0);
        let height = y1.saturating_sub(y0);
        let mut pixels = Vec::with_capacity((width * height * 4) as usize);
        for y in y0..y1 {
            let start = ((y * image.width + x0) * 4) as usize;
            pixels.extend_from_slice(&image.pixels[start..start + (width * 4) as usize]);
        }
        Rendered {
            width,
            height,
            pixels,
        }
    }

    fn paste(canvas: &mut [u8], canvas_width: u32, image: &Rendered, ox: u32, oy: u32) {
        for y in 0..image.height {
            for x in 0..image.width {
                let source = ((y * image.width + x) * 4) as usize;
                let pixel = &image.pixels[source..source + 4];
                let target = (((oy + y) * canvas_width) + ox + x) as usize * 4;
                let alpha = u32::from(pixel[3]);
                for channel in 0..3 {
                    canvas[target + channel] =
                        ((u32::from(pixel[channel]) * alpha + 255 * (255 - alpha) + 127) / 255)
                            as u8;
                }
                canvas[target + 3] = 255;
            }
        }
    }

    fn save_comparison(dir: &Path, name: &str, reference: &Rendered, ours: &Rendered) {
        let gap = 8;
        let width = reference.width + gap + ours.width;
        let height = reference.height.max(ours.height);
        let mut rgba = vec![255u8; (width * height * 4) as usize];
        for pixel in rgba.as_chunks_mut::<4>().0 {
            pixel[3] = 255;
        }
        paste(&mut rgba, width, reference, 0, 0);
        paste(&mut rgba, width, ours, reference.width + gap, 0);
        let image = Rendered {
            width,
            height,
            pixels: rgba,
        };
        let path = dir.join(format!("{name}.png"));
        image.save_png(&path).expect("write the comparison image");
        println!("wrote {}", path.display());
    }

    fn comparisons(dir: &Path) {
        // The reference files may be absent on another machine; skip only the comparisons.
        let Some(explorer) = reference("vista-explorer-aerobasic.png") else {
            println!("no Vista references found; skipped comparisons");
            return;
        };
        let mut harness = Harness::<ExplorerApp>::new(760, 610).expect("a GPU adapter");
        let ours = save_crop(
            &mut harness,
            "vista-window-mock-744",
            Rect::new(8, 50, 744, 530),
        );
        save_comparison(dir, "vista-compare-caption", &explorer, &ours);

        if let Some(msgbox) = reference("vista-search-online-dialog.png") {
            let left = crop(&msgbox, Rect::new(225, 135, 240, 21));
            let mut harness = Harness::<ReferenceButtonsApp>::new(256, 79).expect("a GPU adapter");
            let right = save_crop(
                &mut harness,
                "vista-reference-buttons",
                Rect::new(8, 50, 240, 21),
            );
            save_comparison(dir, "vista-compare-buttons", &left, &right);
        }

        if let Some(about) = reference("vista-homebasic-rtm-5.png") {
            let left = crop(&about, Rect::new(410, 35, 42, 15));
            let mut harness = Harness::<ReferenceCloseApp>::new(58, 73).expect("a GPU adapter");
            let right = save_crop(
                &mut harness,
                "vista-reference-close",
                Rect::new(8, 50, 42, 15),
            );
            save_comparison(dir, "vista-compare-close", &left, &right);
        }

        if let Some(welcome) = reference("vista-homebasic-rtm-3.png") {
            let left = crop(&welcome, Rect::new(245, 634, 25, 22));
            let mut harness = Harness::<ReferenceCheckApp>::new(41, 80).expect("a GPU adapter");
            let right = save_crop(
                &mut harness,
                "vista-reference-checkbox",
                Rect::new(8, 50, 25, 22),
            );
            save_comparison(dir, "vista-compare-checkbox", &left, &right);

            let left = crop(&welcome, Rect::new(1109, 336, 16, 164));
            let mut harness = Harness::<ReferenceScrollApp>::new(32, 222).expect("a GPU adapter");
            let right = save_crop(
                &mut harness,
                "vista-reference-scrollbar",
                Rect::new(8, 50, 16, 164),
            );
            save_comparison(dir, "vista-compare-scrollbar", &left, &right);
        }

        let left = crop(&explorer, Rect::new(30, 290, 150, 30));
        let mut harness = Harness::<ReferenceTreeApp>::new(166, 88).expect("a GPU adapter");
        let right = save_crop(
            &mut harness,
            "vista-reference-tree",
            Rect::new(8, 50, 150, 30),
        );
        save_comparison(dir, "vista-compare-tree", &left, &right);
    }

    #[test]
    fn vista_atlas_review_writes_sheets_and_mocks() {
        let dir = review_dir();
        let theme = Theme::try_vista().expect("the embedded Vista theme loads");
        let scheme = theme.default_scheme().clone();
        let mut harness = Harness::<SheetApp>::new(1280, 600).expect("a GPU adapter");
        harness.ui().set_scheme(scheme);
        save(&mut harness, "vista-aero-basic-sheet-1x");

        let mut harness = Harness::<SheetApp>::with_scale(1280, 600, 2).expect("a GPU adapter");
        save(&mut harness, "vista-aero-basic-sheet-2x");

        let mut harness = Harness::<CaptionApp>::new(620, 120).expect("a GPU adapter");
        save(&mut harness, "vista-caption-mock");
        let mut harness = Harness::<CaptionApp>::with_scale(620, 120, 2).expect("a GPU adapter");
        save(&mut harness, "vista-caption-mock-2x");
        let mut harness = Harness::<InactiveCaptionApp>::new(620, 120).expect("a GPU adapter");
        save(&mut harness, "vista-inactive-caption-mock");
        let mut harness = Harness::<DialogApp>::new(424, 120).expect("a GPU adapter");
        save(&mut harness, "vista-dialog-mock");
        let mut harness = Harness::<WindowApp>::new(620, 480).expect("a GPU adapter");
        save(&mut harness, "vista-window-mock");
        let mut harness = Harness::<ButtonsApp>::new(340, 100).expect("a GPU adapter");
        save(&mut harness, "vista-buttons-mock");
        let mut harness = Harness::<CheckApp>::new(120, 100).expect("a GPU adapter");
        save(&mut harness, "vista-checkbox-mock");
        let mut harness = Harness::<ScrollBarApp>::new(120, 200).expect("a GPU adapter");
        save(&mut harness, "vista-scrollbar-mock");
        let mut harness = Harness::<TabsApp>::new(200, 160).expect("a GPU adapter");
        save(&mut harness, "vista-tabs-mock");
        let mut harness = Harness::<ComboApp>::new(300, 160).expect("a GPU adapter");
        save(&mut harness, "vista-combo-mock");
        let mut harness = Harness::<ProgressApp>::new(300, 120).expect("a GPU adapter");
        save(&mut harness, "vista-progress-mock");
        let mut harness = Harness::<MenuApp>::new(360, 180).expect("a GPU adapter");
        save(&mut harness, "vista-menu-mock");
        let mut harness = Harness::<HeaderApp>::new(300, 100).expect("a GPU adapter");
        save(&mut harness, "vista-header-mock");
        let mut harness = Harness::<TreeApp>::new(260, 180).expect("a GPU adapter");
        save(&mut harness, "vista-tree-mock");

        comparisons(&dir);

        assert!(dir.join("vista-aero-basic-sheet-1x.png").is_file());
        assert!(dir.join("vista-aero-basic-sheet-2x.png").is_file());
    }
}
