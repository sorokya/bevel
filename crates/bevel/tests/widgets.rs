//! Every core widget in each of its states, in both built-in schemes, plus layout (Align,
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
        form.add(Panel::new().with_caption("Raised").bounds(258, 8, 120, 30));
        form.add(
            Panel::new()
                .with_caption("Lowered")
                .bevel_outer(Bevel::Lowered)
                .bounds(258, 44, 120, 30),
        );
        form.add(
            Panel::new()
                .with_caption("Frame")
                .bevel_outer(Bevel::Raised)
                .bevel_inner(Bevel::Lowered)
                .border_width(2)
                .bounds(258, 80, 120, 36),
        );
        form.add(
            Panel::new()
                .with_caption("None")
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
                .with_caption("Tree")
                .bevel_outer(Bevel::Lowered)
                .align(Align::Left)
                .bounds(0, 0, 80, 0),
        );
        form.add(
            Panel::new()
                .with_caption("Client")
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

const MONO_FONT: &[u8] = include_bytes!("../../../crates/bevel-fonts/fonts/bevel-mono.bvf");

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

struct BoldLabels {
    bold: bevel::Handle<Label>,
}

impl Application for BoldLabels {
    type Message = ();

    fn init(ui: &mut Ui<()>) -> Self {
        ui.set_font(bevel::Font::from_bytes(FONT).expect("valid font"));
        let mut form = ui.form().caption("Bold").position(4, 4).size(250, 110);
        form.add(Label::new("Regular label").bounds(10, 10, 200, 16));
        let bold = form.add(
            Label::new("Bold label with wrapping text")
                .bold(true)
                .word_wrap(true)
                .bounds(10, 30, 120, 48),
        );
        form.add(
            Label::new("Bold via setter")
                .bold(true)
                .bounds(10, 82, 200, 16),
        );
        BoldLabels { bold }
    }

    fn update(&mut self, _message: (), _ui: &mut Ui<()>) {}
}

#[test]
fn bold_label_paints_and_wraps_with_the_bold_face() {
    let mut h = Harness::<BoldLabels>::new(270, 140).expect("a GPU adapter");
    h.ui().set_scheme(Scheme::windows_classic());
    let bold = h.app().bold;
    assert!(h.ui()[bold].is_bold());
    h.ui()[bold].set_bold(true);
    assert!(h.ui()[bold].is_bold());
    let rect = h.widget_rect(bold).expect("the bold label is shown");
    assert_eq!(rect.width, 120);
    assert!(rect.height > 16, "the wrapped bold label is two lines");
    h.assert_snapshot("label_bold_classic");
}

struct BoldComparison {
    regular: bevel::Handle<Label>,
    bold: bevel::Handle<Label>,
}

impl Application for BoldComparison {
    type Message = ();

    fn init(ui: &mut Ui<()>) -> Self {
        ui.set_font(bevel::Font::from_bytes(FONT).expect("valid font"));
        let mut form = ui
            .form()
            .caption("Bold compare")
            .position(4, 4)
            .size(260, 100);
        let regular = form.add(Label::new("Bold label sample").bounds(10, 10, 220, 16));
        let bold = form.add(
            Label::new("Bold label sample")
                .bold(true)
                .bounds(10, 40, 220, 16),
        );
        BoldComparison { regular, bold }
    }

    fn update(&mut self, _message: (), _ui: &mut Ui<()>) {}
}

#[test]
fn bold_label_paints_more_dark_pixels_than_regular() {
    let mut h = Harness::<BoldComparison>::new(280, 120).expect("a GPU adapter");
    h.ui().set_scheme(Scheme::windows_classic());
    let (regular, bold) = (h.app().regular, h.app().bold);
    let image = h.render();
    let dark_pixels = |rect: bevel::Rect| {
        let mut count = 0;
        for y in rect.y.max(0) as u32..rect.bottom().max(0) as u32 {
            for x in rect.x.max(0) as u32..rect.right().max(0) as u32 {
                let p = image.pixel(x, y);
                if p[0] < 128 && p[1] < 128 && p[2] < 128 {
                    count += 1;
                }
            }
        }
        count
    };
    let regular = dark_pixels(h.widget_rect(regular).unwrap());
    let bold = dark_pixels(h.widget_rect(bold).unwrap());
    assert!(
        bold > regular,
        "bold label has {bold} dark pixels, regular has {regular}"
    );
}

struct PlaceholderEdits {
    plain: bevel::Handle<Edit<()>>,
    cue: bevel::Handle<Edit<()>>,
    filled: bevel::Handle<Edit<()>>,
}

impl Application for PlaceholderEdits {
    type Message = ();

    fn init(ui: &mut Ui<()>) -> Self {
        ui.set_font(bevel::Font::from_bytes(FONT).expect("valid font"));
        let mut form = ui
            .form()
            .caption("Placeholders")
            .position(4, 4)
            .size(260, 130);
        let plain = form.add(Edit::new("").bounds(10, 10, 180, 21));
        let cue = form.add(
            Edit::new("")
                .with_placeholder("Filter items")
                .bounds(10, 40, 180, 21),
        );
        let filled = form.add(
            Edit::new("Filter items")
                .with_placeholder("Filter items")
                .bounds(10, 70, 180, 21),
        );
        PlaceholderEdits { plain, cue, filled }
    }

    fn update(&mut self, _message: (), _ui: &mut Ui<()>) {}
}

#[test]
fn edit_placeholder_is_a_gray_cue_banner_when_empty_even_when_focused() {
    let mut h = Harness::<PlaceholderEdits>::new(280, 160).expect("a GPU adapter");
    h.ui().set_scheme(Scheme::windows_classic());
    let (plain, cue, filled) = (h.app().plain, h.app().cue, h.app().filled);
    let scheme = h.ui().scheme().clone();
    let window = scheme.window;
    let gray = scheme.gray_text;
    let background = [window.r, window.g, window.b];

    assert_eq!(h.ui()[cue].text(), "");
    assert_eq!(h.ui()[cue].placeholder(), "Filter items");
    assert_eq!(
        h.ui()[filled].text(),
        "Filter items",
        "the placeholder is never part of text"
    );
    h.ui()[plain].set_placeholder("Filter");
    assert_eq!(h.ui()[plain].placeholder(), "Filter");
    h.ui()[plain].set_placeholder("");
    assert_eq!(h.ui()[plain].placeholder(), "");

    let count_non_background = |image: &bevel::testing::Screenshot, rect: bevel::Rect| {
        let mut count = 0;
        for y in rect.y as u32 + 4..rect.bottom() as u32 - 4 {
            for x in rect.x as u32 + 4..rect.right() as u32 - 4 {
                let pixel = image.pixel(x, y);
                if pixel[..3] != background {
                    count += 1;
                }
            }
        }
        count
    };
    let count_dark = |image: &bevel::testing::Screenshot, rect: bevel::Rect| {
        let mut count = 0;
        for y in rect.y as u32 + 4..rect.bottom() as u32 - 4 {
            for x in rect.x as u32 + 4..rect.right() as u32 - 4 {
                let pixel = image.pixel(x, y);
                if pixel[0] < 80 && pixel[1] < 80 && pixel[2] < 80 {
                    count += 1;
                }
            }
        }
        count
    };
    let count_gray = |image: &bevel::testing::Screenshot, rect: bevel::Rect| {
        let mut count = 0;
        for y in rect.y as u32 + 4..rect.bottom() as u32 - 4 {
            for x in rect.x as u32 + 4..rect.right() as u32 - 4 {
                let pixel = image.pixel(x, y);
                if pixel[0].abs_diff(gray.r) < 40
                    && pixel[0] == pixel[1]
                    && pixel[1] == pixel[2]
                    && pixel[..3] != background
                {
                    count += 1;
                }
            }
        }
        count
    };

    let image = h.render();
    let plain_rect = h.widget_rect(plain).expect("plain edit");
    let cue_rect = h.widget_rect(cue).expect("cue edit");
    let filled_rect = h.widget_rect(filled).expect("filled edit");
    assert_eq!(count_non_background(&image, plain_rect), 0);
    assert!(
        count_non_background(&image, cue_rect) > 20,
        "placeholder is painted"
    );
    assert_eq!(
        count_dark(&image, cue_rect),
        0,
        "placeholder uses GrayText, not window_text"
    );
    assert!(count_gray(&image, cue_rect) > 10);
    assert!(
        count_dark(&image, filled_rect) > 20,
        "real text stays black"
    );

    // Focused and still empty: the cue banner stays visible.
    h.focus_widget(cue);
    assert!(h.has_focus(cue));
    let focused = h.render();
    assert!(
        count_gray(&focused, cue_rect) > 10,
        "placeholder shows while focused"
    );

    // Typing hides the placeholder; the rendered box matches a plain edit with the same text.
    h.type_text("ab");
    assert_eq!(h.ui()[cue].text(), "ab");
    h.ui()[plain].set_text("ab");
    h.focus_widget(filled);
    let typed = h.render();
    for y in 0..cue_rect.height {
        for x in 0..cue_rect.width {
            let a = typed.pixel((cue_rect.x + x) as u32, (cue_rect.y + y) as u32);
            let b = typed.pixel((plain_rect.x + x) as u32, (plain_rect.y + y) as u32);
            assert_eq!(a, b, "text at {x},{y} hides the placeholder");
        }
    }
}
