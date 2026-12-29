//! Pressed toggle legibility in Classic Dark: calm two-gray dither and readable caption.

#![cfg(not(target_arch = "wasm32"))]

use bevel::{
    Application, Button, Font, FormId, Handle, Scheme, ToolBar, ToolButton, Ui, testing::Harness,
};

const FONT: &[u8] = include_bytes!("../../../assets/fonts/wine-ms-sans-serif.bvf");

struct Toggles {
    #[allow(dead_code)]
    form: FormId,
    button: Handle<Button<()>>,
    toolbar: Handle<ToolBar<()>>,
}

impl Application for Toggles {
    type Message = ();

    fn init(ui: &mut Ui<()>) -> Self {
        ui.set_font(Font::from_bytes(FONT).expect("valid font"));
        ui.set_scheme(Scheme::classic_dark());
        let mut form = ui.form().caption("Toggles").position(4, 4).size(340, 130);
        let button = form.add(
            Button::new("Errors (3)")
                .toggle(true)
                .checked(true)
                .bounds(10, 10, 120, 23),
        );
        let toolbar = form.add(
            ToolBar::new()
                .bounds(10, 44, 200, 29)
                .button_size(80, 22)
                .button(ToolButton::check("Stand").down(true)),
        );
        Toggles {
            form: form.id(),
            button,
            toolbar,
        }
    }

    fn update(&mut self, _message: (), _ui: &mut Ui<()>) {}
}

fn luminance(rgb: [u8; 3]) -> f32 {
    fn channel(v: u8) -> f32 {
        let v = f32::from(v) / 255.0;
        if v <= 0.03928 {
            v / 12.92
        } else {
            ((v + 0.055) / 1.055).powf(2.4)
        }
    }
    0.2126 * channel(rgb[0]) + 0.7152 * channel(rgb[1]) + 0.0722 * channel(rgb[2])
}

fn contrast(a: [u8; 3], b: [u8; 3]) -> f32 {
    let la = luminance(a);
    let lb = luminance(b);
    (la.max(lb) + 0.05) / (la.min(lb) + 0.05)
}

fn check_pressed_dither(h: &mut Harness<Toggles>, rect: bevel::Rect, label: &str) {
    let image = h.render();
    let scheme = Scheme::classic_dark();
    let mut counts = std::collections::BTreeMap::<[u8; 3], usize>::new();
    for y in rect.y + 3..rect.bottom() - 3 {
        for x in rect.x + 3..rect.right() - 3 {
            let pixel = image.pixel(x as u32, y as u32);
            assert_eq!(pixel[3], 255, "{label}: opaque background");
            *counts.entry([pixel[0], pixel[1], pixel[2]]).or_default() += 1;
        }
    }
    let mut ranked: Vec<([u8; 3], usize)> = counts.into_iter().collect();
    ranked.sort_by_key(|a| std::cmp::Reverse(a.1));
    let first = ranked[0].0;
    let second = ranked
        .iter()
        .map(|(color, _)| *color)
        .find(|color| *color != first)
        .unwrap_or(first);
    for (name, color) in [("first", first), ("second", second)] {
        assert!(
            color[0] == color[1] && color[1] == color[2],
            "{label}: {name} dither colour is gray: {color:?}"
        );
    }
    let spread = i32::from(first[0].abs_diff(second[0]));
    assert!(
        spread <= 32,
        "{label}: dither is two neighbouring grays, got {first:?} and {second:?} ({spread} apart)"
    );
    let average = [
        ((u16::from(first[0]) + u16::from(second[0])) / 2) as u8,
        ((u16::from(first[1]) + u16::from(second[1])) / 2) as u8,
        ((u16::from(first[2]) + u16::from(second[2])) / 2) as u8,
    ];
    let text = [
        scheme.button_text.r,
        scheme.button_text.g,
        scheme.button_text.b,
    ];
    let ratio = contrast(text, average);
    assert!(
        ratio >= 4.5,
        "{label}: caption contrast on the dither average is {ratio:.2}:1 ({text:?} on {average:?})"
    );
}

#[test]
fn classic_dark_pressed_toggles_have_a_calm_dither_and_readable_text() {
    let mut h = Harness::<Toggles>::new(360, 170).expect("a GPU adapter");
    let button = h.app().button;
    let toolbar = h.app().toolbar;
    let button_rect = h.widget_rect(button).expect("button visible");
    check_pressed_dither(&mut h, button_rect, "button");
    let toolbar_rect = h
        .toolbar_button_rects(toolbar)
        .expect("toolbar buttons")
        .into_iter()
        .next()
        .expect("one toolbar button");
    check_pressed_dither(&mut h, toolbar_rect, "toolbar");
}
