//! Theme loading, embedding, fallback and the Classic default, through the real renderer.
//!
//! The fixture is a four-pixel synthetic theme under `tests/fixtures/tiny`; it holds only
//! `Button.PushButton.Normal` and `Button.PushButton.Hot`, so every other widget must fall
//! back to Classic drawing.

#![cfg(not(target_arch = "wasm32"))]

use std::path::Path;

use bevel::{
    Application, Button, CheckBox, Edit, Label, PartState, Theme, Ui, include_theme,
    testing::Harness,
};

const FONT: &[u8] = include_bytes!("../../../assets/fonts/wine-ms-sans-serif.bvf");

struct Sample;

impl Application for Sample {
    type Message = ();

    fn init(ui: &mut Ui<()>) -> Self {
        ui.set_font(bevel::Font::from_bytes(FONT).expect("valid font"));
        let mut form = ui.form().caption("Themes").position(4, 4).size(220, 110);
        form.add(Button::new("OK").bounds(8, 8, 80, 24));
        form.add(Button::new("Cancel").bounds(96, 8, 80, 24));
        form.add(CheckBox::new("Check").bounds(8, 40, 110, 17));
        form.add(Edit::new("Edit").bounds(8, 62, 110, 21));
        form.add(Label::new("Label").bounds(128, 40, 80, 17));
        Sample
    }

    fn update(&mut self, _message: (), _ui: &mut Ui<()>) {}
}

#[test]
fn classic_is_the_default_theme() {
    let mut harness = Harness::<Sample>::new(240, 140).unwrap();
    assert!(harness.ui().theme().is_none());
    assert_eq!(harness.ui().scheme().name, "Windows Standard");
}

#[test]
fn include_theme_embeds_the_fixture() {
    let theme = include_theme!("fixtures/tiny", "schemes/tiny.ron").unwrap();
    assert_eq!(theme.name(), "Tiny");
    assert_eq!(theme.default_scheme().name, "Tiny Blue");
    assert!(theme.scheme("Tiny Blue").is_some());
    assert!(theme.scheme("Missing").is_none());
    assert!(theme.resolve("Button.PushButton.Normal").is_some());
    assert!(theme.resolve("Button.PushButton.Hot").is_some());
}

#[test]
fn load_reads_a_theme_directory() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/tiny");
    let theme = Theme::load(&dir).unwrap();
    assert_eq!(theme.name(), "Tiny");
    assert_eq!(theme.default_scheme().name, "Tiny Blue");
    assert_eq!(theme.role_names().collect::<Vec<_>>(), ["caption", "face"]);
    assert_eq!(
        theme
            .part("Button", "PushButton", PartState::Hot)
            .unwrap()
            .name(),
        "Button.PushButton.Hot"
    );
}

#[test]
fn a_theme_with_missing_parts_still_draws_like_classic() {
    let mut harness = Harness::<Sample>::new(240, 140).unwrap();
    let classic = harness.render();

    let theme = include_theme!("fixtures/tiny", "schemes/tiny.ron").unwrap();
    harness.ui().set_theme(theme);
    assert!(harness.ui().theme().is_some());
    // `set_theme` applies the theme's default scheme. The fixture's scheme has the same
    // Classic colors as Windows Standard, so only the parts could change the picture.
    assert_eq!(harness.ui().scheme().name, "Tiny Blue");

    // The fixture has no CheckBox, Edit or Label parts, and painting uses parts only once
    // item 3 wires them up, so the Classic result must be byte-for-byte the same.
    assert_eq!(classic, harness.render());
}

#[test]
fn a_classic_theme_value_keeps_the_classic_scheme() {
    let mut harness = Harness::<Sample>::new(240, 140).unwrap();
    let classic = harness.render();
    harness.ui().set_theme(Theme::classic());
    assert_eq!(harness.ui().scheme().name, "Windows Standard");
    assert_eq!(classic, harness.render());
}
