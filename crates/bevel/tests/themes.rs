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

/// Only widgets the tiny fixture has no parts for: they must keep drawing Classic.
struct FallbackSample;

impl Application for FallbackSample {
    type Message = ();

    fn init(ui: &mut Ui<()>) -> Self {
        ui.set_font(bevel::Font::from_bytes(FONT).expect("valid font"));
        let mut form = ui.form().caption("Fallback").position(4, 4).size(220, 110);
        form.add(CheckBox::new("Check").bounds(8, 8, 110, 17));
        form.add(Edit::new("Edit").bounds(8, 30, 110, 21));
        form.add(Label::new("Label").bounds(128, 8, 80, 17));
        FallbackSample
    }

    fn update(&mut self, _message: (), _ui: &mut Ui<()>) {}
}

#[test]
fn a_theme_with_missing_parts_still_draws_like_classic() {
    let mut harness = Harness::<FallbackSample>::new(240, 140).unwrap();
    let classic = harness.render();

    let theme = include_theme!("fixtures/tiny", "schemes/tiny.ron").unwrap();
    harness.ui().set_theme(theme);
    assert!(harness.ui().theme().is_some());
    // `set_theme` applies the theme's default scheme. The fixture's scheme has the same
    // Classic colors as Windows Standard, and it has no parts for these widgets.
    assert_eq!(harness.ui().scheme().name, "Tiny Blue");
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

#[cfg(feature = "theme-xp")]
mod xp_snapshots {
    use super::*;
    use bevel::{
        BorderStyle, CheckState, Font, FormId, GroupBox, Handle, KeyboardCues, Panel, Point,
        RadioButton,
    };

    const FONT: &[u8] = include_bytes!("../../../assets/fonts/wine-ms-sans-serif.bvf");

    struct Controls {
        hot: Handle<Button<()>>,
        pressed: Handle<Button<()>>,
        focused: Handle<Button<()>>,
        edit: Handle<Edit<()>>,
        check_hot: Handle<CheckBox<()>>,
        radio_hot: Handle<RadioButton<()>>,
    }

    impl Application for Controls {
        type Message = ();

        fn init(ui: &mut Ui<()>) -> Self {
            ui.set_font(Font::from_bytes(FONT).expect("valid font"));
            ui.set_theme(Theme::xp().expect("the embedded XP theme loads"));
            let mut form = ui
                .form()
                .caption("Luna controls")
                .position(8, 8)
                .size(360, 330);
            form.add(Button::new("Normal").bounds(8, 8, 75, 21));
            let hot = form.add(Button::new("Hot").bounds(88, 8, 75, 21));
            let pressed = form.add(Button::new("Pressed").bounds(168, 8, 75, 21));
            form.add(Button::new("Default").bounds(8, 34, 75, 21).default(true));
            form.add(
                Button::new("Disabled")
                    .bounds(88, 34, 75, 21)
                    .enabled(false),
            );
            let focused = form.add(Button::new("Focused").bounds(168, 34, 75, 21).on_click(()));
            form.add(CheckBox::new("Unchecked").bounds(8, 62, 80, 17));
            let check_hot = form.add(
                CheckBox::new("Checked")
                    .bounds(96, 62, 80, 17)
                    .checked(true),
            );
            form.add(
                CheckBox::new("Disabled")
                    .bounds(8, 84, 80, 17)
                    .enabled(false),
            );
            form.add(
                CheckBox::new("Checked disabled")
                    .bounds(96, 84, 120, 17)
                    .checked(true)
                    .enabled(false),
            );
            form.add(
                CheckBox::new("Grayed")
                    .bounds(8, 106, 80, 17)
                    .state(CheckState::Grayed),
            );
            let radio_hot = form.add(RadioButton::new("Radio").bounds(8, 128, 80, 17));
            form.add(
                RadioButton::new("Selected")
                    .bounds(96, 128, 90, 17)
                    .checked(true),
            );
            form.add(
                RadioButton::new("Radio disabled")
                    .bounds(196, 128, 120, 17)
                    .enabled(false),
            );
            form.add(Edit::new("Edit text").bounds(8, 152, 150, 23));
            form.add(
                Edit::new("Read only")
                    .bounds(176, 152, 150, 23)
                    .read_only(true),
            );
            let edit = form.add(Edit::new("Selected text").bounds(8, 178, 150, 23));
            form.add(
                Edit::new("Disabled")
                    .bounds(176, 178, 150, 23)
                    .enabled(false),
            );
            form.add(Label::new("Label").bounds(8, 206, 150, 17));
            form.add(
                Label::new("Disabled label")
                    .bounds(176, 206, 150, 17)
                    .enabled(false),
            );
            form.add(GroupBox::new("Group").bounds(8, 226, 160, 56));
            form.add(Panel::new().caption("Panel").bounds(180, 226, 160, 56));
            ui.focus(edit);
            ui.set_keyboard_cues(KeyboardCues::Always);
            Controls {
                hot,
                pressed,
                focused,
                edit,
                check_hot,
                radio_hot,
            }
        }

        fn update(&mut self, _message: (), _ui: &mut Ui<()>) {}
    }

    struct Frames {
        plus: FormId,
    }

    impl Application for Frames {
        type Message = ();

        fn init(ui: &mut Ui<()>) -> Self {
            ui.set_font(Font::from_bytes(FONT).expect("valid font"));
            ui.set_theme(Theme::xp().expect("the embedded XP theme loads"));
            ui.set_keyboard_cues(KeyboardCues::Always);
            ui.form()
                .caption("Inactive window")
                .position(260, 12)
                .size(180, 130);
            let mut front = ui
                .form()
                .caption("Active window")
                .position(10, 40)
                .size(380, 240);
            front.add(Button::new("Maximize me").bounds(8, 8, 90, 21));
            Frames { plus: front.id() }
        }

        fn update(&mut self, _message: (), _ui: &mut Ui<()>) {}
    }

    struct Dialog;

    impl Application for Dialog {
        type Message = ();

        fn init(ui: &mut Ui<()>) -> Self {
            ui.set_font(Font::from_bytes(FONT).expect("valid font"));
            ui.set_theme(Theme::xp().expect("the embedded XP theme loads"));
            ui.set_keyboard_cues(KeyboardCues::Always);
            let mut form = ui
                .form()
                .caption("Fixed dialog")
                .position(10, 10)
                .size(300, 180)
                .border(BorderStyle::Dialog)
                .help(true);
            form.add(Button::new("OK").bounds(112, 118, 75, 21).default(true));
            form.add(Button::new("Cancel").bounds(196, 118, 75, 21));
            Dialog
        }

        fn update(&mut self, _message: (), _ui: &mut Ui<()>) {}
    }

    fn use_scheme<A: Application>(h: &mut Harness<A>, name: &str) {
        let scheme = h
            .ui()
            .theme()
            .expect("a theme")
            .scheme(name)
            .unwrap_or_else(|| panic!("scheme {name}"))
            .clone();
        h.ui().set_scheme(scheme);
    }

    fn controls(scale: u32) -> Harness<Controls> {
        Harness::with_scale(440, 400, scale).expect("a GPU adapter")
    }

    fn frames(scale: u32) -> Harness<Frames> {
        Harness::with_scale(640, 420, scale).expect("a GPU adapter")
    }

    #[test]
    fn xp_control_states_blue() {
        let mut h = controls(1);
        h.assert_snapshot("xp_controls_blue");
    }

    #[test]
    fn xp_control_states_olive_and_silver() {
        let mut h = controls(1);
        use_scheme(&mut h, "Luna Olive Green");
        h.assert_snapshot("xp_controls_olive");
        let mut h = controls(1);
        use_scheme(&mut h, "Luna Silver");
        h.assert_snapshot("xp_controls_silver");
    }

    #[test]
    fn xp_controls_at_two_times() {
        let mut h = controls(2);
        h.assert_snapshot("xp_controls_2x");
    }

    #[test]
    fn xp_button_and_checkbox_hot_and_pressed() {
        let mut h = controls(1);
        let hot = h.app().hot;
        let rect = h.widget_rect(hot).unwrap();
        h.pointer_move(Point::new(
            rect.x + rect.width / 2,
            rect.y + rect.height / 2,
        ));
        h.assert_snapshot("xp_controls_hot_button");

        let mut h = controls(1);
        let check = h.app().check_hot;
        let rect = h.widget_rect(check).unwrap();
        h.pointer_move(Point::new(rect.x + 6, rect.y + rect.height / 2));
        h.assert_snapshot("xp_controls_hot_check");

        let mut h = controls(1);
        let pressed = h.app().pressed;
        let rect = h.widget_rect(pressed).unwrap();
        h.pointer_move(Point::new(
            rect.x + rect.width / 2,
            rect.y + rect.height / 2,
        ));
        h.pointer_down();
        h.assert_snapshot("xp_controls_pressed_button");
        h.pointer_up();
    }

    #[test]
    fn xp_frame_active_inactive_and_dialog() {
        let mut h = frames(1);
        h.assert_snapshot("xp_frames_blue");
        let mut h = frames(2);
        h.assert_snapshot("xp_frames_2x");

        let mut h = Harness::<Dialog>::new(340, 200).expect("a GPU adapter");
        h.assert_snapshot("xp_dialog_blue");
    }

    #[test]
    fn xp_caption_button_hot_and_pressed() {
        let mut h = frames(1);
        let outer = h.form_rect(h.app().plus).unwrap();
        let close = Point::new(outer.right() - 6 - 10, outer.y + 6 + 10);
        h.pointer_move(close);
        h.assert_snapshot("xp_frame_close_hot");

        let mut h = frames(1);
        let outer = h.form_rect(h.app().plus).unwrap();
        let close = Point::new(outer.right() - 6 - 10, outer.y + 6 + 10);
        h.pointer_move(close);
        h.pointer_down();
        h.assert_snapshot("xp_frame_close_pressed");
        h.pointer_up();
    }

    #[test]
    fn xp_focused_button() {
        let mut h = controls(1);
        let focused = h.app().focused;
        h.focus_widget(focused);
        h.assert_snapshot("xp_controls_focused_button");
    }

    #[test]
    fn xp_radio_hot_and_pressed() {
        let mut h = controls(1);
        let radio = h.app().radio_hot;
        let rect = h.widget_rect(radio).unwrap();
        h.pointer_move(Point::new(rect.x + 6, rect.y + rect.height / 2));
        h.assert_snapshot("xp_controls_hot_radio");
        h.pointer_down();
        h.assert_snapshot("xp_controls_pressed_radio");
        h.pointer_up();
    }

    #[test]
    fn xp_disabled_close_button() {
        struct Boxes;
        impl Application for Boxes {
            type Message = ();
            fn init(ui: &mut Ui<()>) -> Self {
                ui.set_font(Font::from_bytes(FONT).expect("valid font"));
                ui.set_theme(Theme::xp().expect("the embedded XP theme loads"));
                ui.set_keyboard_cues(KeyboardCues::Always);
                let owner = ui
                    .form()
                    .caption("Owner")
                    .position(8, 8)
                    .size(320, 220)
                    .id();
                ui.message_box(
                    owner,
                    "The close button is grayed.",
                    "Message",
                    bevel::MessageIcon::None,
                    bevel::MessageButtons::YesNo,
                    |_| (),
                );
                Boxes
            }
            fn update(&mut self, _message: (), _ui: &mut Ui<()>) {}
        }
        let mut h = Harness::<Boxes>::new(400, 300).expect("a GPU adapter");
        h.assert_snapshot("xp_message_box_disabled_close");
    }

    #[test]
    fn xp_edit_selection_and_focus() {
        let mut h = controls(1);
        let edit = h.app().edit;
        h.ui()[edit].select(0, 4);
        h.focus_widget(edit);
        h.assert_snapshot("xp_edit_selection");
    }
}
