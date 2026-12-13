//! Every M1 widget in each of its states, in both built-in schemes, plus layout (Align,
//! AutoSize) through the real renderer.

#![cfg(not(target_arch = "wasm32"))]

use bevel::{
    Align, Alignment, Application, Bevel, Button, CheckBox, CheckState, Edit, GroupBox, Label,
    Panel, RadioButton, Scheme, Ui, testing::Harness,
};

const FONT: &[u8] = include_bytes!("../../../assets/fonts/wine-ms-sans-serif.bvf");

struct States;

impl Application for States {
    type Message = ();

    fn init(ui: &mut Ui<()>) -> Self {
        ui.set_font(bevel::Font::from_bytes(FONT).expect("valid font"));
        let mut form = ui.form().caption("States").position(4, 4).size(392, 252);

        // Column 1: check boxes and radio buttons.
        let states = [
            ("Unchecked", CheckState::Unchecked, true),
            ("Checked", CheckState::Checked, true),
            ("Grayed", CheckState::Grayed, true),
            ("Disabled", CheckState::Unchecked, false),
            ("Disabled on", CheckState::Checked, false),
            ("Disabled gray", CheckState::Grayed, false),
        ];
        for (i, (caption, state, enabled)) in states.into_iter().enumerate() {
            form.add(
                CheckBox::new(caption)
                    .allow_grayed(true)
                    .state(state)
                    .enabled(enabled)
                    .bounds(8, 8 + 20 * i as i32, 100, 17),
            );
        }
        let group = form.add(GroupBox::new("&Radio").bounds(8, 130, 110, 86));
        form.add_to(
            group,
            RadioButton::new("On").checked(true).bounds(8, 16, 90, 17),
        );
        form.add_to(group, RadioButton::new("Off").bounds(8, 34, 90, 17));
        form.add_to(
            group,
            RadioButton::new("Disabled on")
                .checked(true)
                .enabled(false)
                .bounds(8, 52, 90, 17),
        );

        // Column 2: edit boxes and buttons.
        form.add(Edit::new("Enabled").bounds(128, 8, 121, 21));
        form.add(
            Edit::new("Read-only")
                .read_only(true)
                .bounds(128, 34, 121, 21),
        );
        form.add(
            Edit::new("Disabled")
                .enabled(false)
                .bounds(128, 60, 121, 21),
        );
        form.add(Edit::new("secret").password('*').bounds(128, 86, 121, 21));
        form.add(Button::new("&Enabled").bounds(128, 114, 75, 25));
        form.add(
            Button::new("Disabled")
                .enabled(false)
                .bounds(128, 144, 75, 25),
        );
        form.add(
            Label::new("A word-wrapped label that wraps onto two lines.")
                .word_wrap(true)
                .bounds(128, 176, 121, 40),
        );

        // Column 3: panels.
        form.add(Panel::new().caption("Raised").bounds(258, 8, 120, 30));
        form.add(
            Panel::new()
                .caption("Lowered")
                .bevel_outer(Bevel::Lowered)
                .bounds(258, 44, 120, 30),
        );
        form.add(
            Panel::new()
                .caption("Frame")
                .bevel_outer(Bevel::Raised)
                .bevel_inner(Bevel::Lowered)
                .border_width(2)
                .bounds(258, 80, 120, 36),
        );
        form.add(
            Panel::new()
                .caption("None")
                .bevel_outer(Bevel::None)
                .bounds(258, 122, 120, 30),
        );
        form.add(
            Label::new("Right")
                .auto_size(false)
                .alignment(Alignment::Right)
                .bounds(258, 160, 120, 13),
        );
        form.add(
            Label::new("Center")
                .auto_size(false)
                .alignment(Alignment::Center)
                .bounds(258, 176, 120, 13),
        );
        States
    }

    fn update(&mut self, (): (), _ui: &mut Ui<()>) {}
}

#[test]
fn every_state_in_both_schemes() {
    let mut h = Harness::<States>::new(400, 260).expect("a GPU adapter (or a software one)");
    h.assert_snapshot("states_standard");
    h.ui().set_scheme(Scheme::windows_classic());
    h.assert_snapshot("states_classic");
}

/// An explorer-like form built only from Align: a toolbar on top, a status bar at the
/// bottom, a tree on the left and the rest for the client.
struct Aligned(bevel::FormId);

impl Application for Aligned {
    type Message = ();

    fn init(ui: &mut Ui<()>) -> Self {
        ui.set_font(bevel::Font::from_bytes(FONT).expect("valid font"));
        let mut form = ui.form().caption("Align").position(4, 4).size(240, 160);
        let status = form.add(
            Panel::new()
                .bevel_outer(Bevel::Lowered)
                .align(Align::Bottom)
                .bounds(0, 0, 0, 19),
        );
        form.add_to(status, Label::new("Ready").bounds(4, 3, 60, 13));
        let tools = form.add(Panel::new().align(Align::Top).bounds(0, 0, 0, 30));
        form.add_to(tools, Button::new("&New").bounds(4, 3, 75, 23));
        form.add(
            Panel::new()
                .caption("Tree")
                .bevel_outer(Bevel::Lowered)
                .align(Align::Left)
                .bounds(0, 0, 80, 0),
        );
        form.add(
            Panel::new()
                .caption("Client")
                .bevel_outer(Bevel::Lowered)
                .align(Align::Client),
        );
        Aligned(form.id())
    }

    fn update(&mut self, (): (), _ui: &mut Ui<()>) {}
}

#[test]
fn align_fills_the_form_and_follows_resizes() {
    let mut h = Harness::<Aligned>::new(320, 240).expect("a GPU adapter (or a software one)");
    h.assert_snapshot("align");
    let outer = h.form_rect(h.app().0).unwrap();
    let corner = bevel::Point::new(outer.right() - 2, outer.bottom() - 2);
    h.drag(corner, corner + bevel::Point::new(60, 50));
    h.assert_snapshot("align_resized");
}

const MONO_FONT: &[u8] = include_bytes!("../../../assets/fonts/bevel-mono.bvf");

struct MonoLayout {
    label: bevel::Handle<Label>,
    edit: bevel::Handle<Edit<()>>,
}

impl Application for MonoLayout {
    type Message = ();

    fn init(ui: &mut Ui<()>) -> Self {
        ui.set_font(bevel::Font::from_bytes(FONT).expect("valid font"));
        let mono = bevel::Font::from_bytes(MONO_FONT).expect("the bevel Mono strike");
        let mut form = ui.form().caption("Mono").position(4, 4).size(320, 160);
        let label = form.add(
            Label::new("MMMM")
                .font(mono.clone())
                .font_size(10)
                .auto_size(true)
                .bounds(8, 8, 10, 10),
        );
        let edit = form.add(
            Edit::new("MMMM")
                .font(mono)
                .font_size(10)
                .auto_size(true)
                .bounds(8, 40, 120, 10),
        );
        MonoLayout { label, edit }
    }

    fn update(&mut self, _message: (), _ui: &mut Ui<()>) {}
}

#[test]
fn a_widget_font_reaches_autosize_and_paint_layout() {
    let h = Harness::<MonoLayout>::new(340, 200).expect("a GPU adapter (or a software one)");
    // The label's preferred size is four 8 px cells by the 15 px line, not the UI face's
    // 8 pt metrics; Edit keeps its width and grows to the font's cell plus padding.
    let label = h.widget_rect(h.app().label).expect("the label is laid out");
    assert_eq!((label.width, label.height), (32, 15));
    let edit = h.widget_rect(h.app().edit).expect("the edit is laid out");
    assert_eq!(edit.height, 23);
}
