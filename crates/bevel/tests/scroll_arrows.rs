//! The horizontal scroll bar's two arrow buttons must point in opposite directions.

#![cfg(all(not(target_arch = "wasm32"), feature = "theme-vista"))]

use bevel::{
    Application, Font, Handle, Point, Rect, ScrollBar, Theme, Ui,
    testing::{Harness, Screenshot},
};

const VISTA_FONT: &[u8] = include_bytes!("../../../crates/bevel-fonts/fonts/bevel-ui-sans.bvf");
const VISTA_UI_FONT: &[u8] =
    include_bytes!("../../../crates/bevel-fonts/fonts/bevel-vista-sans.bvf");

fn register_fonts(ui: &mut Ui<()>) {
    for (family, bytes) in [
        ("bevel UI Sans", VISTA_FONT),
        ("bevel Vista UI Sans", VISTA_UI_FONT),
    ] {
        ui.set_theme_font(family, Font::from_bytes(bytes).expect("valid font"));
    }
}

struct ArrowApp {
    bar: Handle<ScrollBar<()>>,
    disabled: Handle<ScrollBar<()>>,
}

impl Application for ArrowApp {
    type Message = ();

    fn init(ui: &mut Ui<()>) -> Self {
        register_fonts(ui);
        let mut form = ui.form().caption("Arrows").position(8, 8).size(200, 90);
        let bar = form.add(
            ScrollBar::horizontal()
                .range(100, 20)
                .with_position(20)
                .bounds(16, 16, 120, 16),
        );
        let disabled = form.add(
            ScrollBar::horizontal()
                .range(100, 20)
                .with_position(20)
                .enabled(false)
                .bounds(16, 40, 120, 16),
        );
        ArrowApp { bar, disabled }
    }

    fn update(&mut self, _message: (), _ui: &mut Ui<()>) {}
}

fn channel(value: u8) -> f64 {
    let value = f64::from(value) / 255.0;
    if value <= 0.03928 {
        value / 12.92
    } else {
        ((value + 0.055) / 1.055).powf(2.4)
    }
}

fn luminance(color: [u8; 3]) -> f64 {
    0.2126 * channel(color[0]) + 0.7152 * channel(color[1]) + 0.0722 * channel(color[2])
}

fn contrast(a: [u8; 3], b: [u8; 3]) -> f64 {
    let la = luminance(a);
    let lb = luminance(b);
    (la.max(lb) + 0.05) / (la.min(lb) + 0.05)
}

fn rgb(pixel: [u8; 4]) -> [u8; 3] {
    [pixel[0], pixel[1], pixel[2]]
}

fn lerp(a: [u8; 3], b: [u8; 3], t: f64) -> [u8; 3] {
    let channel = |a: u8, b: u8| (f64::from(a) + (f64::from(b) - f64::from(a)) * t).round() as u8;
    [
        channel(a[0], b[0]),
        channel(a[1], b[1]),
        channel(a[2], b[2]),
    ]
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ArrowDirection {
    Left,
    Right,
}

/// The pixels of the arrow glyph in one row of a 16×16 arrow button, as x offsets.
fn glyph_row(image: &Screenshot, button: Rect, relative_y: i32) -> Vec<i32> {
    let y = button.y + relative_y;
    let left = rgb(image.pixel((button.x + 2) as u32, y as u32));
    let right = rgb(image.pixel((button.x + 13) as u32, y as u32));
    (2..=13)
        .filter(|&x| {
            let t = f64::from(x - 2) / 11.0;
            let background = lerp(left, right, t);
            let color = rgb(image.pixel((button.x + x) as u32, y as u32));
            contrast(color, background) > 1.5
        })
        .collect()
}

/// Which way the triangle points: its top row is a single pixel at the base, while the
/// widest (middle) row stretches to the tip on the other side.
fn arrow_direction(image: &Screenshot, button: Rect) -> ArrowDirection {
    let top = glyph_row(image, button, 5);
    let middle = glyph_row(image, button, 8);
    assert_eq!(
        top.len(),
        1,
        "the top row of an arrow is one pixel wide: {top:?}"
    );
    assert!(
        middle.len() >= 3,
        "the middle row of an arrow is the wide base: {middle:?}"
    );
    let top_x = top[0];
    let lo = *middle.iter().min().expect("middle row pixels");
    let hi = *middle.iter().max().expect("middle row pixels");
    if top_x == lo && hi > top_x {
        ArrowDirection::Right
    } else if top_x == hi && lo < top_x {
        ArrowDirection::Left
    } else {
        panic!("arrow shape is not a triangle: top x={top_x}, middle={middle:?}");
    }
}

fn assert_right_arrow_points_right(name: &str, state: &str, image: &Screenshot, button: Rect) {
    let direction = arrow_direction(image, button);
    assert_eq!(
        direction,
        ArrowDirection::Right,
        "{name}: {state} right arrow button points {direction:?}"
    );
}

fn assert_left_arrow_points_left(name: &str, state: &str, image: &Screenshot, button: Rect) {
    let direction = arrow_direction(image, button);
    assert_eq!(
        direction,
        ArrowDirection::Left,
        "{name}: {state} left arrow button points {direction:?}"
    );
}

fn sections(bar: Rect) -> (Rect, Rect) {
    let size = bar.height;
    (
        Rect::new(bar.x, bar.y, size, size),
        Rect::new(bar.right() - size, bar.y, size, size),
    )
}

#[test]
fn aero_horizontal_scrollbar_arrows_point_outward() {
    for scheme_name in ["Aero Basic", "Aero Dark"] {
        let mut h = Harness::<ArrowApp>::new(240, 140).expect("a GPU adapter");
        let theme = Theme::try_vista().expect("the embedded Vista theme loads");
        let scheme = theme
            .scheme(scheme_name)
            .unwrap_or_else(|| panic!("scheme {scheme_name} exists"))
            .clone();
        h.ui().set_theme(theme);
        h.ui().set_scheme(scheme);

        let bar = h.widget_rect(h.app().bar).expect("horizontal bar");
        let (left, right) = sections(bar);
        let disabled = h.widget_rect(h.app().disabled).expect("disabled bar");
        let (disabled_left, disabled_right) = sections(disabled);

        let image = h.render();
        assert_left_arrow_points_left(scheme_name, "normal", &image, left);
        assert_right_arrow_points_right(scheme_name, "normal", &image, right);
        assert_left_arrow_points_left(scheme_name, "disabled", &image, disabled_left);
        assert_right_arrow_points_right(scheme_name, "disabled", &image, disabled_right);

        h.pointer_move(Point::new(
            right.x + right.width / 2,
            right.y + right.height / 2,
        ));
        let image = h.render();
        assert_right_arrow_points_right(scheme_name, "hot", &image, right);

        h.pointer_down();
        let image = h.render();
        assert_right_arrow_points_right(scheme_name, "pressed", &image, right);
        h.pointer_up();
    }
}
