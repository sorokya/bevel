//! HiDPI: whole-number scaling at 1× and 2× through the real renderer.
//!
//! The design rule is DESIGN.md §8: `ui_scale = max(1, round(os_scale_factor))`, so 100% and
//! 125% are 1× and 150%/200% are 2×. Geometry is snapped to whole device pixels, 9-slice art
//! and Classic bevels use nearest sampling, and text selects a 2× strike when the face has one
//! (otherwise the 1× strike is pixel-doubled).
//!
//! Every assertion here reads the rendered device pixels, not the draw list, so a change that
//! silently filtered, mis-scaled or reused a stale atlas texel or glyph fails. The XP/Vista
//! cases are behind their theme features; the Classic cases always run.

#![cfg(not(target_arch = "wasm32"))]

use bevel::{
    Application, Font, Label, Rect, Ui,
    testing::{Harness, Screenshot},
};

const CLASSIC_FONT: &[u8] = include_bytes!("../../../assets/fonts/wine-ms-sans-serif.bvf");

/// The desktop logical size used by every test; the form at (0, 0) leaves a margin for the
/// desktop color.
const DESKTOP: (u32, u32) = (240, 180);

/// A Classic form with one label: no theme atlas, so the image is Classic drawing plus one
/// text run.
fn classic_app(ui: &mut Ui<()>) {
    ui.set_font(Font::from_bytes(CLASSIC_FONT).expect("valid Classic font"));
    let mut form = ui.form().caption("").position(0, 0).size(220, 150);
    form.add(Label::new("Hg").bounds(10, 10, 120, 20));
}

struct ClassicText;

impl Application for ClassicText {
    type Message = ();

    fn init(ui: &mut Ui<()>) -> Self {
        classic_app(ui);
        ClassicText
    }

    fn update(&mut self, _message: (), _ui: &mut Ui<()>) {}
}

/// Expands every logical pixel of `one` to a 2×2 device block, which is what nearest sampling
/// at `ui_scale = 2` must produce.
#[cfg(any(feature = "theme-xp", feature = "theme-vista"))]
fn nearest_double(one: &Screenshot) -> Screenshot {
    let mut pixels = Vec::with_capacity(one.pixels.len() * 4);
    for y in 0..one.height {
        for _ in 0..2 {
            for x in 0..one.width {
                let i = ((y * one.width + x) * 4) as usize;
                let pixel = &one.pixels[i..i + 4];
                pixels.extend_from_slice(pixel);
                pixels.extend_from_slice(pixel);
            }
        }
    }
    Screenshot {
        width: one.width * 2,
        height: one.height * 2,
        pixels,
    }
}

/// The largest per-channel difference a nearest-double comparison allows. Solid fills and
/// atlas texels match exactly; GPU interpolation of the few gradient quads can round a channel
/// one step differently at 2×, which the snapshot harness also allows (DESIGN.md §8,
/// `docs/testing.md`).
const TOLERANCE: u8 = 2;

fn channels_differ(a: [u8; 4], b: [u8; 4]) -> bool {
    a.iter().zip(b).any(|(a, b)| a.abs_diff(b) > TOLERANCE)
}

fn assert_nearest_double(one: &Screenshot, two: &Screenshot, region: Rect, what: &str) {
    assert_eq!(
        (two.width, two.height),
        (one.width * 2, one.height * 2),
        "{what}: the 2× frame has the wrong size"
    );
    let (left, top) = (region.x.max(0), region.y.max(0));
    let (right, bottom) = (
        region.right().min(one.width as i32),
        region.bottom().min(one.height as i32),
    );
    for y in top..bottom {
        for x in left..right {
            let expected = one.pixel(x as u32, y as u32);
            for dy in 0..2 {
                for dx in 0..2 {
                    let actual = two.pixel((x * 2 + dx) as u32, (y * 2 + dy) as u32);
                    assert!(
                        !channels_differ(actual, expected),
                        "{what}: device pixel ({}, {}) is {actual:?}, should be the nearest \
                         copy of logical ({x}, {y}) {expected:?}",
                        x * 2 + dx,
                        y * 2 + dy
                    );
                }
            }
        }
    }
}

/// Every device pixel at which the 2× frame differs from the nearest doubling of the 1× one.
#[cfg(any(feature = "theme-xp", feature = "theme-vista"))]
fn differences_from_doubling(one: &Screenshot, two: &Screenshot) -> Vec<(u32, u32)> {
    let doubled = nearest_double(one);
    let mut found = Vec::new();
    for y in 0..doubled.height {
        for x in 0..doubled.width {
            if channels_differ(doubled.pixel(x, y), two.pixel(x, y)) {
                found.push((x, y));
            }
        }
    }
    found
}

/// Renders `A` at 1× and 2×, returning the device-pixel frames.
fn render_at_one_and_two<A: Application>() -> (Screenshot, Screenshot) {
    let one = Harness::<A>::with_scale(DESKTOP.0, DESKTOP.1, 1)
        .expect("a GPU adapter")
        .render();
    let two = Harness::<A>::with_scale(DESKTOP.0, DESKTOP.1, 2)
        .expect("a GPU adapter")
        .render();
    (one, two)
}

#[test]
fn classic_two_times_is_the_exact_nearest_doubling() {
    // Classic bevels, patterns and the 1×-only Classic strike must all be pixel-doubled.
    let (one, two) = render_at_one_and_two::<ClassicText>();
    assert_nearest_double(
        &one,
        &two,
        Rect::new(0, 0, one.width as i32, one.height as i32),
        "Classic with a 1×-only strike",
    );
}

#[test]
fn one_twenty_five_percent_stays_one_times_and_one_fifty_is_two_times() {
    let mut h = Harness::<ClassicText>::with_scale(DESKTOP.0, DESKTOP.1, 1).expect("a GPU adapter");
    let one = h.render();

    // 125% is 1×: no surface resize, no new pixels.
    h.set_scale_factor(1.25);
    assert_eq!(h.render(), one, "125% must stay at 1×");

    // 150% is 2× and matches a harness created at 2× from the start.
    h.set_scale_factor(1.5);
    let two = h.render();
    assert_eq!(
        (two.width, two.height),
        (one.width * 2, one.height * 2),
        "150% must render at 2×"
    );
    let fresh = Harness::<ClassicText>::with_scale(DESKTOP.0, DESKTOP.1, 2)
        .expect("a GPU adapter")
        .render();
    assert_eq!(two, fresh, "a mid-run 150% must equal a fresh 2× harness");

    // And back down to 100%: the surface and every cached glyph follow.
    h.set_scale_factor(1.0);
    assert_eq!(h.render(), one, "100% must restore the 1× frame");
}

#[cfg(feature = "theme-xp")]
mod xp {
    use super::*;
    use bevel::{Point, Theme};

    const XP_FONT: &[u8] = include_bytes!("../../../crates/bevel-fonts/fonts/bevel-xp-sans.bvf");
    const CAPTION_FONT: &[u8] =
        include_bytes!("../../../crates/bevel-fonts/fonts/bevel-caption-sans.bvf");

    fn use_fonts(ui: &mut Ui<()>) {
        ui.set_theme_font(
            "bevel XP Sans",
            Font::from_bytes(XP_FONT).expect("the XP UI strike is valid"),
        );
        // The XP theme's dialog face is MS Sans Serif; supply the XP strike for it so this
        // test still exercises the 2× XP strike rather than the Classic fallback.
        ui.set_theme_font(
            "MS Sans Serif",
            Font::from_bytes(XP_FONT).expect("the XP UI strike is valid"),
        );
        ui.set_theme_font(
            "bevel Caption Sans",
            Font::from_bytes(CAPTION_FONT).expect("the XP caption strike is valid"),
        );
    }

    struct Frame;

    impl Application for Frame {
        type Message = ();

        fn init(ui: &mut Ui<()>) -> Self {
            ui.set_font(Font::from_bytes(CLASSIC_FONT).expect("valid Classic font"));
            use_fonts(ui);
            ui.set_theme(Theme::try_xp().expect("the embedded XP theme loads"));
            ui.form().caption("").position(0, 0).size(220, 150);
            Frame
        }

        fn update(&mut self, _message: (), _ui: &mut Ui<()>) {}
    }

    struct Text {
        form: bevel::FormId,
        label: bevel::Handle<Label>,
    }

    impl Application for Text {
        type Message = ();

        fn init(ui: &mut Ui<()>) -> Self {
            ui.set_font(Font::from_bytes(CLASSIC_FONT).expect("valid Classic font"));
            use_fonts(ui);
            ui.set_theme(Theme::try_xp().expect("the embedded XP theme loads"));
            let mut form = ui.form().caption("").position(0, 0).size(220, 150);
            let label = form.add(Label::new("Format").bounds(10, 10, 120, 20));
            Text {
                form: form.id(),
                label,
            }
        }

        fn update(&mut self, _message: (), _ui: &mut Ui<()>) {}
    }

    /// The top-left block of the rounded caption corner (the 9-slice corner slice).
    fn corner_region(width: i32, caption_height: i32) -> Rect {
        Rect::new(0, 0, width.min(8), caption_height.min(8))
    }

    #[test]
    fn xp_atlas_pixels_double_with_nearest_sampling() {
        let (one, two) = render_at_one_and_two::<Frame>();
        let whole = Rect::new(0, 0, one.width as i32, one.height as i32);
        assert_nearest_double(&one, &two, whole, "the whole XP frame");

        let mut h = Harness::<Frame>::with_scale(DESKTOP.0, DESKTOP.1, 1).expect("a GPU adapter");
        let theme = h.ui().theme().expect("the XP theme").clone();
        let caption = theme
            .resolve("Window.Caption.Active")
            .expect("the active caption");
        let caption_height = theme.metrics().caption_height;
        let (rect, atlas) = (caption.rect(), theme.atlas().expect("the atlas"));
        let corner_alpha = atlas.pixel(rect.x as u32, rect.y as u32).a;
        assert_eq!(
            corner_alpha, 0,
            "the measured XP caption corner is transparent"
        );

        // Device-pixel checks with intent: the rounded corner, the caption gradient and the
        // right-hand caption buttons all come from the atlas.
        assert_nearest_double(
            &one,
            &two,
            corner_region(one.width as i32, caption_height),
            "the XP 9-slice caption corner",
        );
        assert_nearest_double(
            &one,
            &two,
            Rect::new(one.width as i32 / 2, 0, 1, caption_height),
            "the XP caption gradient column",
        );
        assert_nearest_double(
            &one,
            &two,
            Rect::new(one.width as i32 - 80, 0, 80, caption_height),
            "the XP caption buttons",
        );

        // Transparent atlas texels show the virtual desktop, at 1× and in a 2×2 block at 2×.
        let desktop = h.ui().scheme().desktop;
        let desktop = [desktop.r, desktop.g, desktop.b, 255];
        assert_eq!(
            one.pixel(0, 0),
            desktop,
            "the transparent corner shows the desktop"
        );
        for (x, y) in [(0, 0), (1, 0), (0, 1), (1, 1)] {
            assert_eq!(
                two.pixel(x, y),
                desktop,
                "the transparent 9-slice corner stays a 2×2 desktop block"
            );
        }
    }

    #[test]
    fn xp_uses_its_two_times_strike_when_one_exists() {
        let mut one_harness =
            Harness::<Text>::with_scale(DESKTOP.0, DESKTOP.1, 1).expect("a GPU adapter");
        let label = one_harness.app().label;
        let label_rect = one_harness.widget_rect(label).expect("the label is shown");
        let one = one_harness.render();
        let two = Harness::<Text>::with_scale(DESKTOP.0, DESKTOP.1, 2)
            .expect("a GPU adapter")
            .render();

        // The frame is atlas art and doubles exactly; the text does not, because the 22 px
        // hinted strike is its own bitmap rather than a pixel-doubled 11 px one.
        let differences = differences_from_doubling(&one, &two);
        assert!(
            !differences.is_empty(),
            "the XP 2× strike was not selected: the text is an exact doubling of the 1× strike"
        );
        let margin = 4;
        let text = Rect::new(
            (label_rect.x - margin) * 2,
            (label_rect.y - margin) * 2,
            (label_rect.width + 2 * margin) * 2,
            (label_rect.height + 2 * margin) * 2,
        );
        for (x, y) in differences {
            assert!(
                text.contains(Point::new(x as i32, y as i32)),
                "a difference at ({x}, {y}) is outside the text's rectangle {text:?}"
            );
        }
    }

    #[test]
    fn changing_scale_mid_run_matches_a_fresh_harness() {
        let mut h = Harness::<Text>::with_scale(DESKTOP.0, DESKTOP.1, 1).expect("a GPU adapter");
        let form = h.app().form;
        let label = h.app().label;
        let form_rect = h.form_rect(form).expect("the form is shown");
        let label_rect = h.widget_rect(label).expect("the label is shown");
        let _ = h.render();

        // 100% → 200%: logical layout is unchanged while the device frame doubles.
        h.set_scale_factor(2.0);
        let changed = h.render();
        assert_eq!(h.form_rect(form), Some(form_rect));
        assert_eq!(h.widget_rect(label), Some(label_rect));
        assert_eq!(
            (changed.width, changed.height),
            (DESKTOP.0 * 2, DESKTOP.1 * 2)
        );

        let mut fresh =
            Harness::<Text>::with_scale(DESKTOP.0, DESKTOP.1, 2).expect("a GPU adapter");
        assert_eq!(
            changed,
            fresh.render(),
            "a mid-run change to 2× must leave no stale glyphs or atlas texels"
        );

        // 200% → 100% as well: the 2× glyph cache entries may stay, but the frame selects the
        // 1× strike and the 1× draw list again.
        let mut down = Harness::<Text>::with_scale(DESKTOP.0, DESKTOP.1, 2).expect("a GPU adapter");
        let _ = down.render();
        down.set_scale_factor(1.0);
        let mut fresh_one =
            Harness::<Text>::with_scale(DESKTOP.0, DESKTOP.1, 1).expect("a GPU adapter");
        assert_eq!(
            down.render(),
            fresh_one.render(),
            "a mid-run change back to 1× must leave no stale pixels"
        );
    }
}

#[cfg(feature = "theme-vista")]
mod vista {
    use super::*;
    use bevel::{Point, Theme};

    const VISTA_FONT: &[u8] = include_bytes!("../../../crates/bevel-fonts/fonts/bevel-ui-sans.bvf");
    const VISTA_UI_FONT: &[u8] =
        include_bytes!("../../../crates/bevel-fonts/fonts/bevel-vista-sans.bvf");

    struct Frame;

    impl Application for Frame {
        type Message = ();

        fn init(ui: &mut Ui<()>) -> Self {
            ui.set_font(Font::from_bytes(CLASSIC_FONT).expect("valid Classic font"));
            ui.set_theme_font(
                "bevel UI Sans",
                Font::from_bytes(VISTA_FONT).expect("the Vista strike is valid"),
            );
            ui.set_theme_font(
                "bevel Vista UI Sans",
                Font::from_bytes(VISTA_UI_FONT).expect("the Vista UI strike is valid"),
            );
            ui.set_theme(Theme::try_vista().expect("the embedded Vista theme loads"));
            ui.form().caption("").position(0, 0).size(220, 150);
            Frame
        }

        fn update(&mut self, _message: (), _ui: &mut Ui<()>) {}
    }

    struct Text {
        label: bevel::Handle<Label>,
    }

    impl Application for Text {
        type Message = ();

        fn init(ui: &mut Ui<()>) -> Self {
            ui.set_font(Font::from_bytes(CLASSIC_FONT).expect("valid Classic font"));
            ui.set_theme_font(
                "bevel UI Sans",
                Font::from_bytes(VISTA_FONT).expect("the Vista strike is valid"),
            );
            ui.set_theme_font(
                "bevel Vista UI Sans",
                Font::from_bytes(VISTA_UI_FONT).expect("the Vista UI strike is valid"),
            );
            ui.set_theme(Theme::try_vista().expect("the embedded Vista theme loads"));
            let mut form = ui.form().caption("").position(0, 0).size(220, 150);
            let label = form.add(Label::new("Format").bounds(10, 10, 120, 20));
            Text { label }
        }

        fn update(&mut self, _message: (), _ui: &mut Ui<()>) {}
    }

    #[test]
    fn vista_atlas_pixels_double_with_nearest_sampling() {
        let (one, two) = render_at_one_and_two::<Frame>();
        let mut h = Harness::<Frame>::with_scale(DESKTOP.0, DESKTOP.1, 1).expect("a GPU adapter");
        let theme = h.ui().theme().expect("the Vista theme").clone();
        let metrics = *theme.metrics();
        let caption_height = metrics.caption_height;

        // The 9-slice corner slices are 1:1 and must be exact at 2×.
        assert_nearest_double(
            &one,
            &two,
            Rect::new(0, 0, 8, caption_height.min(8)),
            "the Vista 9-slice caption corner",
        );
        // The caption gradient is vertical, so a text-free column doubles exactly even
        // though the center slice is stretched horizontally.
        assert_nearest_double(
            &one,
            &two,
            Rect::new(8, 0, 120, caption_height),
            "the Vista text-free caption gradient",
        );

        // Each caption button's top and bottom margin is 1:1: the drawn corners keep their
        // texels rather than being filtered.
        let width = metrics.caption_button_width;
        let height = metrics.caption_button_height;
        let top = metrics.caption_button_top;
        let right = metrics.caption_button_right;
        let gap = metrics.caption_button_gap;
        let close_x = 220 - right - width;
        for x in [
            close_x - 2 * (gap + width),
            close_x - (gap + width),
            close_x,
        ] {
            assert_nearest_double(
                &one,
                &two,
                Rect::new(x, top, width, 3.min(height)),
                "the Vista caption button top corner",
            );
            assert_nearest_double(
                &one,
                &two,
                Rect::new(x, top + height - 3.min(height), width, 3.min(height)),
                "the Vista caption button bottom corner",
            );
        }

        // The caption's top-left atlas texel is transparent (fully, or partly where the
        // rounded corner is antialiased), so the desktop shows through at 1× and 2× alike.
        let caption = theme
            .resolve("Window.Caption.Active")
            .expect("the active caption");
        let (rect, atlas) = (caption.rect(), theme.atlas().expect("the atlas"));
        let corner_alpha = atlas.pixel(rect.x as u32, rect.y as u32).a;
        assert!(
            corner_alpha < 255,
            "the Vista caption corner is transparent ({corner_alpha})"
        );
        assert_nearest_double(
            &one,
            &two,
            Rect::new(0, 0, 4, 4),
            "the Vista caption corner over the desktop",
        );
    }

    #[test]
    fn vista_uses_its_two_times_strike_when_one_exists() {
        let mut one_harness =
            Harness::<Text>::with_scale(DESKTOP.0, DESKTOP.1, 1).expect("a GPU adapter");
        let label = one_harness.app().label;
        let label_rect = one_harness.widget_rect(label).expect("the label is shown");
        let one = one_harness.render();
        let two = Harness::<Text>::with_scale(DESKTOP.0, DESKTOP.1, 2)
            .expect("a GPU adapter")
            .render();

        let margin = 4;
        let text = Rect::new(
            (label_rect.x - margin) * 2,
            (label_rect.y - margin) * 2,
            (label_rect.width + 2 * margin) * 2,
            (label_rect.height + 2 * margin) * 2,
        );
        let differences = differences_from_doubling(&one, &two);
        assert!(
            differences
                .iter()
                .any(|(x, y)| text.contains(Point::new(*x as i32, *y as i32))),
            "the Vista 2× strike was not selected: the text is an exact doubling of the 1× strike"
        );
    }
}
