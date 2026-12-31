//! Theme loading, embedding, fallback and the Classic default, through the real renderer.
//!
//! The fixture is a four-pixel synthetic theme under `tests/fixtures/tiny`; it holds only
//! `Button.PushButton.Normal` and `Button.PushButton.Hot`, so every other widget must fall
//! back to Classic drawing.

#![cfg(not(target_arch = "wasm32"))]

use std::path::Path;

use bevel::{
    Anchors, Application, Button, CheckBox, Edit, Label, PartState, Point, Theme, Ui,
    include_theme, testing::Harness,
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

#[cfg(all(feature = "theme-xp", feature = "theme-vista"))]
#[test]
fn explorer_tree_rows_are_measured_per_theme() {
    assert_eq!(
        Theme::try_xp()
            .expect("the XP theme")
            .metrics()
            .tree_row_height,
        18
    );
    assert_eq!(
        Theme::try_vista()
            .expect("the Vista theme")
            .metrics()
            .tree_row_height,
        18
    );
    // Classic keeps the fallback (font height + 3 = 16) used by the Windows 2000 tests.
    assert_eq!(bevel::ThemeMetrics::default().tree_row_height, 0);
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
    let theme = include_theme!("fixtures/tiny", "schemes/tiny.ron").unwrap();
    // Classic draws with the same scheme the theme will apply, so only the theme's missing
    // parts are under test.
    let scheme = theme
        .scheme("Tiny Blue")
        .expect("the fixture's scheme")
        .clone();
    harness.ui().set_scheme(scheme);
    let classic = harness.render();

    harness.ui().set_theme(theme);
    assert!(harness.ui().theme().is_some());
    // `set_theme` applies the theme's default scheme, which has the same Classic colors as
    // the theme and no parts for these widgets.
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

/// A theme with no parts but deliberately different metrics: layout must follow them even
/// though every widget still draws Classic, because Classic fallback is per part.
const SYNTHETIC_MANIFEST: &str = r##"ThemeManifest(
    name: "Synthetic metrics",
    default_scheme: "Tiny Blue",
    roles: ["caption", "face"],
    metrics: ThemeMetrics(
        border_width: 1,
        caption_height: 18,
        caption_button_width: 16,
        scrollbar_size: 24,
        menu_height: 31,
        toolbar_height: 29,
        status_height: 20,
        tab_height: 26,
        row_height: 17,
    ),
    fonts: FontRoles(
        ui: FontRole(family: "MS Sans Serif", point_size: 8, bold: false),
        menu: FontRole(family: "MS Sans Serif", point_size: 8, bold: false),
        caption: FontRole(family: "MS Sans Serif", point_size: 8, bold: true),
    ),
    parts: {},
    schemes: ["tiny.ron"],
)"##;

struct MetricsLayout {
    form: bevel::FormId,
    label: bevel::Handle<Label>,
    pages: bevel::Handle<bevel::PageControl<()>>,
    sheet: bevel::Handle<bevel::TabSheet>,
    list: bevel::Handle<bevel::ListBox<()>>,
    anchored: bevel::Handle<Label>,
}

impl Application for MetricsLayout {
    type Message = ();

    fn init(ui: &mut Ui<()>) -> Self {
        ui.set_font(bevel::Font::from_bytes(FONT).expect("valid font"));
        let mut form = ui
            .form()
            .caption("Metrics")
            .position(4, 4)
            .size(320, 260)
            .menu(bevel::Menu::new().submenu(
                "&File",
                bevel::Menu::new().item(bevel::MenuItem::new("&Open")),
            ));
        let label = form.add(Label::new("Top").bounds(8, 0, 80, 13));
        let pages = form.add(bevel::PageControl::new().bounds(8, 40, 220, 120));
        let sheet = form.add_to(pages, bevel::TabSheet::new("&One"));
        let list = form.add(
            bevel::ListBox::new()
                .items((0..50).map(|i| format!("Row {i}")))
                .bounds(8, 170, 120, 50),
        );
        let anchored = form.add(
            Label::new("Anchored")
                .bounds(220, 220, 80, 17)
                .anchors(Anchors::RIGHT | Anchors::BOTTOM),
        );
        let form = form.id();
        MetricsLayout {
            form,
            label,
            pages,
            sheet,
            list,
            anchored,
        }
    }

    fn update(&mut self, _message: (), _ui: &mut Ui<()>) {}
}

#[test]
fn a_synthetic_theme_changes_widget_layout() {
    const ATLAS: &[u8] = include_bytes!("fixtures/tiny/atlas.png");
    const ROLES: &[u8] = include_bytes!("fixtures/tiny/atlas.roles.png");
    const SCHEME: &str = include_str!("fixtures/tiny/schemes/tiny.ron");
    let mut h = Harness::<MetricsLayout>::new(340, 300).expect("a GPU adapter");
    let classic_label = h.widget_rect(h.app().label).unwrap().y;
    let classic_pages = h.widget_rect(h.app().pages).unwrap();
    let classic_sheet = h.widget_rect(h.app().sheet).unwrap();
    let classic_bar = h.widget_rect(h.app().list).unwrap();

    let theme =
        Theme::from_bytes(SYNTHETIC_MANIFEST, ATLAS, ROLES, &[("tiny.ron", SCHEME)]).unwrap();
    h.ui().set_theme(theme);
    h.render();

    // The menu bar grew from 18 to 31 px: the first child moved down by 13.
    let label = h.widget_rect(h.app().label).unwrap();
    assert_eq!(label.y - classic_label, 31 - 18);
    // The page area starts below a 26 px unselected tab instead of 18.
    let pages = h.widget_rect(h.app().pages).unwrap();
    let sheet = h.widget_rect(h.app().sheet).unwrap();
    assert_eq!(sheet.y - pages.y, 2 + 26 + 4);
    assert_eq!(classic_sheet.y - classic_pages.y, 2 + 18 + 4);
    // The list box's scroll bar is 24 px wide: a pixel 20 px in from its right edge is
    // inside the bar now, but was white window before.
    let list = h.widget_rect(h.app().list).unwrap();
    let image = h.render();
    let x = (list.right() - 20) as u32;
    let y = (list.y + 25) as u32;
    let pixel = image.pixel(x, y);
    let scheme = h.ui().scheme().clone();
    assert!(
        pixel
            == [
                scheme.button_face.r,
                scheme.button_face.g,
                scheme.button_face.b,
                255
            ]
            || pixel
                == [
                    scheme.button_highlight.r,
                    scheme.button_highlight.g,
                    scheme.button_highlight.b,
                    255
                ],
        "scrollbar pixel {pixel:?}"
    );
    let _ = classic_bar;

    // The synthetic metrics must not break anchors: resizing the form keeps the label's
    // distance to the right and bottom edges.
    let before = h.widget_rect(h.app().anchored).unwrap();
    let outer = h.form_rect(h.app().form).unwrap();
    let corner = Point::new(outer.right() - 1, outer.bottom() - 1);
    h.drag(corner, Point::new(corner.x + 24, corner.y + 16));
    let after = h.widget_rect(h.app().anchored).unwrap();
    assert_eq!(after.right() - before.right(), 24);
    assert_eq!(after.bottom() - before.bottom(), 16);
}

#[cfg(feature = "theme-xp")]
mod xp_snapshots {
    use super::*;
    use bevel::{
        BorderStyle, CheckState, Font, FormId, GroupBox, Handle, KeyboardCues, Panel, Point,
        RadioButton,
    };

    const FONT: &[u8] = include_bytes!("../../../assets/fonts/wine-ms-sans-serif.bvf");

    const XP_FONT: &[u8] = include_bytes!("../../../crates/bevel-fonts/fonts/bevel-xp-sans.bvf");
    const CAPTION_FONT: &[u8] =
        include_bytes!("../../../crates/bevel-fonts/fonts/bevel-caption-sans.bvf");

    fn use_xp_fonts<M: Send + 'static>(ui: &mut Ui<M>) {
        ui.set_theme_font(
            "bevel XP Sans",
            Font::from_bytes(XP_FONT).expect("the XP UI strike is valid"),
        );
        ui.set_theme_font(
            "bevel Caption Sans",
            Font::from_bytes(CAPTION_FONT).expect("the XP caption strike is valid"),
        );
    }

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
            use_xp_fonts(ui);
            ui.set_theme(Theme::try_xp().expect("the embedded XP theme loads"));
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
            form.add(Panel::new().with_caption("Panel").bounds(180, 226, 160, 56));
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
            use_xp_fonts(ui);
            ui.set_theme(Theme::try_xp().expect("the embedded XP theme loads"));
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
            use_xp_fonts(ui);
            ui.set_theme(Theme::try_xp().expect("the embedded XP theme loads"));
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
        Harness::scaled(440, 400, scale).expect("a GPU adapter")
    }

    fn frames(scale: u32) -> Harness<Frames> {
        Harness::scaled(640, 420, scale).expect("a GPU adapter")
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

    /// Measured on the XP VM (Mouse Properties): the 13 px box and a 2 px gap put the
    /// caption's text cell at x = 15. Before the fix the theme's content margin was 14 and
    /// the caption sat against the box.
    #[test]
    fn xp_check_box_and_radio_labels_keep_the_measured_gap() {
        let theme = Theme::try_xp().expect("the embedded XP theme loads");
        for name in [
            "Button.CheckBox.UncheckedNormal",
            "Button.CheckBox.CheckedHot",
            "Button.RadioButton.UncheckedNormal",
            "Button.RadioButton.CheckedPressed",
        ] {
            let content = theme
                .resolve(name)
                .unwrap_or_else(|| panic!("{name}"))
                .content_margins();
            assert_eq!(content.left, 15, "{name}");
        }

        // And the rendered caption starts two pixels after the box's 13 px cell.
        let mut h = controls(1);
        let check = h.app().check_hot;
        let r = h.widget_rect(check).expect("the check box is laid out");
        let image = h.render();
        let first_ink = ((r.x + 13)..(r.x + 60))
            .find(|x| {
                ((r.y + 1)..(r.y + 16)).any(|y| {
                    let p = image.pixel(*x as u32, y as u32);
                    p[0] < 120 && p[1] < 120 && p[2] < 120
                })
            })
            .expect("the caption has ink");
        assert!(
            (2..=3).contains(&(first_ink - (r.x + 13))),
            "the first ink is {} px after the box",
            first_ink - (r.x + 13)
        );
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

        // The same hot and pressed poses in the other two Luna schemes: the pressed face is
        // the scheme's own button face darkened, not the shared Classic gray.
        for (scheme, name) in [("Luna Olive Green", "olive"), ("Luna Silver", "silver")] {
            let mut h = controls(1);
            use_scheme(&mut h, scheme);
            let hot = h.app().hot;
            let rect = h.widget_rect(hot).unwrap();
            h.pointer_move(Point::new(
                rect.x + rect.width / 2,
                rect.y + rect.height / 2,
            ));
            h.assert_snapshot(&format!("xp_controls_hot_button_{name}"));

            let mut h = controls(1);
            use_scheme(&mut h, scheme);
            let pressed = h.app().pressed;
            let rect = h.widget_rect(pressed).unwrap();
            h.pointer_move(Point::new(
                rect.x + rect.width / 2,
                rect.y + rect.height / 2,
            ));
            h.pointer_down();
            h.assert_snapshot(&format!("xp_controls_pressed_button_{name}"));
            h.pointer_up();
        }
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

    /// The complete 1× matrix for the frame: the three Luna schemes for both a resizable
    /// window and a fixed dialog. Olive and Silver differ only in their roles.
    #[test]
    fn xp_frames_in_every_scheme() {
        let mut h = frames(1);
        use_scheme(&mut h, "Luna Olive Green");
        h.assert_snapshot("xp_frames_olive");
        let mut h = frames(1);
        use_scheme(&mut h, "Luna Silver");
        h.assert_snapshot("xp_frames_silver");

        let mut h = Harness::<Dialog>::new(340, 200).expect("a GPU adapter");
        use_scheme(&mut h, "Luna Olive Green");
        h.assert_snapshot("xp_dialog_olive");
        let mut h = Harness::<Dialog>::new(340, 200).expect("a GPU adapter");
        use_scheme(&mut h, "Luna Silver");
        h.assert_snapshot("xp_dialog_silver");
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
                use_xp_fonts(ui);
                ui.set_theme(Theme::try_xp().expect("the embedded XP theme loads"));
                ui.set_keyboard_cues(KeyboardCues::Always);
                let owner = ui
                    .form()
                    .caption("Owner")
                    .position(8, 8)
                    .size(320, 220)
                    .id();
                ui.message_dialog(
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
        h.ui()[edit].set_selection(0, 4);
        h.focus_widget(edit);
        h.assert_snapshot("xp_edit_selection");
    }
}

#[cfg(feature = "theme-xp")]
mod xp_widgets {
    use super::*;
    use bevel::{
        Align, Canvas, Column, ComboBox, ComboStyle::*, Font, Handle, Header, Key, ListBox,
        ListGroup, ListItem, ListView, Menu, MenuItem, Modifiers, PageControl, Panel, Point,
        ProgressBar, ScrollBar, ScrollBox, Splitter, StatusBar, StatusPanel, TabSheet, TickMarks,
        ToolBar, ToolButton, TrackBar, TreeNode, TreeView,
    };

    const FONT: &[u8] = include_bytes!("../../../assets/fonts/wine-ms-sans-serif.bvf");

    const XP_FONT: &[u8] = include_bytes!("../../../crates/bevel-fonts/fonts/bevel-xp-sans.bvf");
    const CAPTION_FONT: &[u8] =
        include_bytes!("../../../crates/bevel-fonts/fonts/bevel-caption-sans.bvf");

    fn use_xp_fonts<M: Send + 'static>(ui: &mut Ui<M>) {
        ui.set_theme_font(
            "bevel XP Sans",
            Font::from_bytes(XP_FONT).expect("the XP UI strike is valid"),
        );
        ui.set_theme_font(
            "bevel Caption Sans",
            Font::from_bytes(CAPTION_FONT).expect("the XP caption strike is valid"),
        );
    }

    struct Widgets {
        scroll: Handle<ScrollBar<()>>,
        combo: Handle<ComboBox<()>>,
        tabs: Handle<PageControl<()>>,
        track: Handle<TrackBar<()>>,
        header: Handle<Header<()>>,
        toolbar: Handle<ToolBar<()>>,
    }

    impl Application for Widgets {
        type Message = ();

        fn init(ui: &mut Ui<()>) -> Self {
            ui.set_font(Font::from_bytes(FONT).expect("valid font"));
            use_xp_fonts(ui);
            ui.set_theme(Theme::try_xp().expect("the embedded XP theme loads"));
            let mut form = ui
                .form()
                .caption("Luna widgets")
                .position(8, 8)
                .size(600, 470);
            let toolbar = form.add(
                ToolBar::new()
                    .show_captions(true)
                    .list(true)
                    .auto_size(false)
                    .button(ToolButton::new("New"))
                    .button(ToolButton::new("Open"))
                    .button(ToolButton::separator())
                    .button(ToolButton::check("Bold").down(true))
                    .button(ToolButton::check("Italic"))
                    .button(ToolButton::new("Disabled").enabled(false))
                    .button(ToolButton::drop_down("Views", Menu::new()))
                    .align(Align::None)
                    .bounds(0, 0, 590, 29),
            );
            form.add(
                StatusBar::new()
                    .panel(StatusPanel::new("Ready").width(140))
                    .panel(StatusPanel::new("Line 1, Col 1"))
                    .align(Align::None)
                    .bounds(0, 415, 590, 20),
            );
            form.add(
                ListBox::new()
                    .items((0..20).map(|i| format!("Item {i}")))
                    .with_selected(1)
                    .bounds(8, 38, 140, 100),
            );
            let combo = form.add(
                ComboBox::new()
                    .style(DropDownList)
                    .items((0..10).map(|i| format!("Item {i}")))
                    .with_selected(1)
                    .bounds(156, 38, 110, 22),
            );
            form.add(
                ComboBox::new()
                    .items(["Editable", "Second"])
                    .bounds(156, 66, 110, 22),
            );
            form.add(
                TreeView::new()
                    .hide_selection(false)
                    .root(TreeNode::new("Root").has_children(true))
                    .bounds(276, 38, 306, 100),
            );
            let header = form.add(
                Header::new()
                    .column(Column::new("Name").with_width(120))
                    .column(Column::new("Size").with_width(70))
                    .sort_indicator(Some((0, true)))
                    .align(Align::None)
                    .auto_size(false)
                    .bounds(8, 146, 260, 18),
            );
            form.add(
                ListView::new()
                    .column(Column::new("Name").with_width(130))
                    .column(
                        Column::new("Size")
                            .with_width(70)
                            .with_alignment(bevel::Alignment::Right),
                    )
                    .items([
                        ListItem::new("readme.txt").subitem("4 KB"),
                        ListItem::new("letter.doc").subitem("22 KB"),
                        ListItem::new("budget.xls").subitem("18 KB"),
                    ])
                    .groups([
                        ListGroup::new("Files").items(2),
                        ListGroup::new("Programs").items(1),
                    ])
                    .bounds(8, 166, 260, 80),
            );
            let tabs = form.add(
                PageControl::new()
                    .bounds(276, 146, 306, 150)
                    .on_change(|_| ()),
            );
            let first = form.add_to(tabs, TabSheet::new("&General"));
            form.add_to(first, Panel::new().bounds(8, 8, 120, 50));
            form.add_to(tabs, TabSheet::new("&Settings"));
            form.add_to(tabs, TabSheet::new("Ad&vanced"));
            form.add(Splitter::new().align(Align::None).bounds(8, 260, 3, 100));
            let scroll_box = form.add(
                ScrollBox::new()
                    .align(Align::None)
                    .bounds(11, 254, 139, 110),
            );
            form.add_to(scroll_box, Panel::new().bounds(4, 4, 160, 120));
            let scroll = form.add(
                ScrollBar::vertical()
                    .range(100, 40)
                    .with_position(20)
                    .bounds(156, 254, 17, 110),
            );
            form.add(
                ScrollBar::horizontal()
                    .range(100, 20)
                    .with_position(20)
                    .bounds(8, 370, 120, 17),
            );
            form.add(
                ProgressBar::horizontal()
                    .with_position(35)
                    .bounds(276, 304, 150, 16),
            );
            form.add(
                ProgressBar::horizontal()
                    .with_position(65)
                    .smooth(true)
                    .bounds(440, 304, 142, 16),
            );
            let track = form.add(
                TrackBar::horizontal()
                    .with_range(0, 10)
                    .with_position(4)
                    .wide_channel(false)
                    .tick_marks(TickMarks::BottomRight)
                    .bounds(140, 370, 120, 29),
            );
            form.add(
                Canvas::new()
                    .bounds(276, 326, 306, 84)
                    .color(bevel::Color::rgb(0x2f5b9d)),
            );
            Widgets {
                scroll,
                combo,
                tabs,
                track,
                header,
                toolbar,
            }
        }

        fn update(&mut self, _message: (), _ui: &mut Ui<()>) {}
    }

    fn widgets(scale: u32) -> Harness<Widgets> {
        Harness::scaled(620, 510, scale).expect("a GPU adapter")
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

    #[test]
    fn xp_widgets_blue_olive_silver() {
        let mut h = widgets(1);
        h.assert_snapshot("xp_widgets_blue");
        let mut h = widgets(1);
        use_scheme(&mut h, "Luna Olive Green");
        h.assert_snapshot("xp_widgets_olive");
        let mut h = widgets(1);
        use_scheme(&mut h, "Luna Silver");
        h.assert_snapshot("xp_widgets_silver");
        let mut h = widgets(2);
        h.assert_snapshot("xp_widgets_2x");
    }

    #[test]
    fn xp_scrollbar_hot_and_pressed() {
        let mut h = widgets(1);
        let scroll = h.app().scroll;
        let r = h.widget_rect(scroll).unwrap();
        h.pointer_move(Point::new(r.x + 8, r.y + 40));
        h.assert_snapshot("xp_scrollbar_hot");
        h.pointer_move(Point::new(r.x + 8, r.y + 8));
        h.pointer_down();
        h.assert_snapshot("xp_scrollbar_pressed");
        h.pointer_up();
    }

    #[test]
    fn xp_tabs_hot() {
        let mut h = widgets(1);
        let tabs = h.app().tabs;
        let r = h.widget_rect(tabs).unwrap();
        h.pointer_move(Point::new(r.x + 100, r.y + 10));
        h.assert_snapshot("xp_tabs_hot");
    }

    #[test]
    fn xp_header_hot() {
        let mut h = widgets(1);
        let header = h.app().header;
        let r = h.widget_rect(header).unwrap();
        h.pointer_move(Point::new(r.x + 40, r.y + 8));
        h.assert_snapshot("xp_header_hot");
    }

    #[test]
    fn xp_toolbar_hot_and_pressed() {
        let mut h = widgets(1);
        let toolbar = h.app().toolbar;
        let r = h.widget_rect(toolbar).unwrap();
        // Over "Open", the second button.
        h.pointer_move(Point::new(r.x + 48, r.y + 14));
        h.assert_snapshot("xp_toolbar_hot");
        h.pointer_down();
        h.assert_snapshot("xp_toolbar_pressed");
        h.pointer_up();
    }

    #[test]
    fn xp_combo_open() {
        let mut h = widgets(1);
        let combo = h.app().combo;
        h.focus_widget(combo);
        h.press_key(Key::F(4), Modifiers::NONE);
        h.assert_snapshot("xp_combo_open");
    }

    /// The button's inside pixel in a combo box, clear of the chevron.
    fn combo_button_sample(h: &mut Harness<Widgets>, combo: Handle<ComboBox<()>>) -> [u8; 4] {
        let r = h.widget_rect(combo).expect("the combo is laid out");
        let x = r.right() - 2 - 17 + 3;
        let y = r.y + 2 + 7;
        h.render().pixel(x as u32, y as u32)
    }

    /// Hovers and opens the combo in `scheme`, returning (normal, hot) button samples.
    fn combo_samples(scheme: &str) -> ([u8; 4], [u8; 4]) {
        let mut h = widgets(1);
        use_scheme(&mut h, scheme);
        let combo = h.app().combo;
        let normal = combo_button_sample(&mut h, combo);
        let r = h.widget_rect(combo).expect("the combo is laid out");
        h.pointer_move(Point::new(r.right() - 10, r.y + r.height / 2));
        let hot = combo_button_sample(&mut h, combo);
        (normal, hot)
    }

    /// XP's hot drop button is drawn in the scheme's own hot colors. Before the roles
    /// were split per scheme it stayed Luna Blue in Olive Green and Silver, which is what
    /// the live app showed when the pointer entered the button.
    #[test]
    fn xp_combo_hot_button_follows_the_scheme() {
        let (blue_normal, blue_hot) = combo_samples("Luna Blue");
        let (olive_normal, olive_hot) = combo_samples("Luna Olive Green");
        let (_, silver_hot) = combo_samples("Luna Silver");

        // Blue stays blue (the blue channel is the strongest) and gets lighter.
        assert!(blue_hot[2] > blue_hot[0], "blue hot: {blue_hot:?}");
        assert!(
            u32::from(blue_hot[0]) + u32::from(blue_hot[1]) + u32::from(blue_hot[2])
                > u32::from(blue_normal[0]) + u32::from(blue_normal[1]) + u32::from(blue_normal[2]),
            "the hot button lightens: {blue_normal:?} -> {blue_hot:?}"
        );

        // Olive Green does not turn blue: green outranks blue, and the pixel is within
        // reach of the measured #c3d096 (the atlas shades the role slightly).
        assert!(
            olive_hot[1] > olive_hot[2] && olive_hot[0] > olive_hot[2],
            "olive hot is olive: {olive_hot:?}"
        );
        assert!(
            olive_hot[2].abs_diff(0x96) < 40,
            "olive hot keeps the measured blue channel: {olive_hot:?}"
        );
        assert!(
            u32::from(olive_hot[0]) + u32::from(olive_hot[1]) + u32::from(olive_hot[2])
                > u32::from(olive_normal[0])
                    + u32::from(olive_normal[1])
                    + u32::from(olive_normal[2]),
            "the olive hot button lightens: {olive_normal:?} -> {olive_hot:?}"
        );

        // Silver is neutral gray, not blue.
        assert!(
            silver_hot[0].abs_diff(silver_hot[2]) <= 20,
            "silver hot is neutral: {silver_hot:?}"
        );
        assert_ne!(blue_hot, olive_hot);
        assert_ne!(olive_hot, silver_hot);
        assert_ne!(blue_hot, silver_hot);
    }

    #[test]
    fn xp_combo_hot_and_open_snapshots() {
        for (scheme, name) in [
            ("Luna Blue", "blue"),
            ("Luna Olive Green", "olive"),
            ("Luna Silver", "silver"),
        ] {
            let mut h = widgets(1);
            use_scheme(&mut h, scheme);
            let combo = h.app().combo;
            let r = h.widget_rect(combo).expect("the combo is laid out");
            h.pointer_move(Point::new(r.right() - 10, r.y + r.height / 2));
            h.assert_snapshot(&format!("xp_combo_hot_{name}"));
            // Open with the pointer still over the button: the XP VM keeps the normal
            // button art (not hot or pressed) once the list is down.
            h.pointer_down();
            h.pointer_up();
            h.assert_snapshot(&format!("xp_combo_open_{name}"));
        }
    }

    #[test]
    fn xp_trackbar_hot_and_disabled() {
        let mut h = widgets(1);
        let track = h.app().track;
        let r = h.widget_rect(track).unwrap();
        h.pointer_move(Point::new(r.x + 60, r.y + 10));
        h.assert_snapshot("xp_trackbar_hot");
        h.pointer_down();
        h.assert_snapshot("xp_trackbar_pressed");
        h.pointer_up();
        h.ui()[track].set_enabled(false);
        h.assert_snapshot("xp_trackbar_disabled");
    }

    struct Menus;

    fn file_menu() -> Menu<()> {
        Menu::new()
            .item(MenuItem::new("&New").with_shortcut(bevel::Shortcut::ctrl('n')))
            .item(MenuItem::new("&Open...").with_shortcut(bevel::Shortcut::ctrl('o')))
            .item(MenuItem::new("&Print...").enabled(false))
            .separator()
            .item(MenuItem::new("&Recent Files"))
            .item(MenuItem::new("E&xit"))
    }

    impl Application for Menus {
        type Message = ();

        fn init(ui: &mut Ui<()>) -> Self {
            ui.set_font(Font::from_bytes(FONT).expect("valid font"));
            use_xp_fonts(ui);
            ui.set_theme(Theme::try_xp().expect("the embedded XP theme loads"));
            let mut form = ui
                .form()
                .caption("Luna menus")
                .position(8, 8)
                .size(380, 220)
                .menu(
                    Menu::new()
                        .submenu("&File", file_menu())
                        .submenu(
                            "&View",
                            Menu::new()
                                .item(MenuItem::new("&Toolbar").checked(true))
                                .item(MenuItem::new("&Status Bar").checked(true))
                                .separator()
                                .item(MenuItem::new("&Large Icons").radio(true).checked(true))
                                .item(MenuItem::new("S&mall Icons").radio(true)),
                        )
                        .submenu("&Help", Menu::new().item(MenuItem::new("&About"))),
                );
            form.add(bevel::Edit::new("text").bounds(8, 8, 150, 23));
            Menus
        }

        fn update(&mut self, _message: (), _ui: &mut Ui<()>) {}
    }

    #[test]
    fn xp_menu_bar_and_open_menu() {
        let mut h = Harness::<Menus>::new(420, 260).expect("a GPU adapter");
        h.assert_snapshot("xp_menu_bar");
        h.press_key(Key::Alt, Modifiers::NONE);
        h.press_key(Key::Down, Modifiers::NONE);
        h.assert_snapshot("xp_menu_open");
    }

    #[test]
    fn xp_menu_checks_and_radios() {
        let mut h = Harness::<Menus>::new(420, 260).expect("a GPU adapter");
        h.press_key(Key::Alt, Modifiers::NONE);
        h.press_key(Key::Right, Modifiers::NONE);
        h.press_key(Key::Down, Modifiers::NONE);
        h.assert_snapshot("xp_menu_view");
    }

    /// The three Luna schemes draw the same menu bar in `menu` and the same popup, but the
    /// selected items use each scheme's own color: #316ac5 Blue, #93a070 Olive and
    /// #bbb7c7 Silver (measured on the Notepad File menus, 02/11/17).
    #[test]
    fn xp_menus_in_every_scheme() {
        for (scheme, name) in [
            ("Luna Blue", "blue"),
            ("Luna Olive Green", "olive"),
            ("Luna Silver", "silver"),
        ] {
            let mut h = Harness::<Menus>::new(420, 260).expect("a GPU adapter");
            use_scheme(&mut h, scheme);
            h.press_key(Key::Alt, Modifiers::NONE);
            h.press_key(Key::Down, Modifiers::NONE);
            h.assert_snapshot(&format!("xp_menu_open_{name}"));
        }
    }
}

#[cfg(feature = "theme-xp")]
mod xp_text_metrics {
    use super::*;
    use bevel::{Font, TextRole};

    const XP_FONT: &[u8] = include_bytes!("../../../crates/bevel-fonts/fonts/bevel-xp-sans.bvf");
    const CAPTION_FONT: &[u8] =
        include_bytes!("../../../crates/bevel-fonts/fonts/bevel-caption-sans.bvf");
    const MS_SANS: &[u8] = include_bytes!("../../../assets/fonts/wine-ms-sans-serif.bvf");

    struct App;

    impl Application for App {
        type Message = ();
        fn init(ui: &mut Ui<()>) -> Self {
            ui.set_theme_font(
                "bevel XP Sans",
                Font::from_bytes(XP_FONT).expect("the XP UI strike is valid"),
            );
            ui.set_theme_font(
                "MS Sans Serif",
                Font::from_bytes(MS_SANS).expect("the MS Sans strike is valid"),
            );
            ui.set_theme_font(
                "bevel Caption Sans",
                Font::from_bytes(CAPTION_FONT).expect("the XP caption strike is valid"),
            );
            ui.set_theme(Theme::try_xp().expect("the embedded XP theme loads"));
            ui.form().caption("Text").size(200, 100);
            App
        }
        fn update(&mut self, _: (), _: &mut Ui<()>) {}
    }

    #[test]
    fn xp_uses_eight_point_tahoma_role_metrics() {
        let mut h = Harness::<App>::new(220, 140).expect("a GPU adapter");
        let ui = h.ui();
        let theme = ui.theme().expect("the XP theme");
        // XP's dialogs use the MS Sans Serif shell face; the menu bar keeps the Tahoma
        // stand-in (`bevel XP Sans`), which the measured Notepad menu matches.
        assert_eq!(theme.fonts().ui.family, "MS Sans Serif");
        assert_eq!(theme.fonts().menu.family, "bevel XP Sans");
        assert_eq!(theme.fonts().ui.point_size, 8);
        assert_eq!(theme.fonts().ui.color.as_deref(), Some("button_text"));
        assert_eq!(theme.fonts().caption.point_size, 10);
        assert!(theme.fonts().caption.bold);
        assert!(theme.fonts().caption.shadow);
        assert_eq!(ui.text_style(TextRole::Ui).size, 8);
        assert_eq!(ui.text_style(TextRole::Menu).size, 8);
        assert_eq!(ui.text_style(TextRole::Caption).size, 10);
        assert!(ui.text_style(TextRole::Caption).bold);
        let file = ui.text_size("File", false);
        assert_eq!(file.height, 13, "the XP 8 pt strike's 13 px cell");
        assert_eq!(file.width, 16, "the measured MS Sans dialog advance");
        assert!(ui.font_for(TextRole::Ui).is_some());
        assert!(ui.font_for(TextRole::Caption).is_some());
    }
}

#[cfg(feature = "theme-vista")]
mod vista_text_metrics {
    use super::*;
    use bevel::{Font, TextRole};

    const VISTA_FONT: &[u8] = include_bytes!("../../../crates/bevel-fonts/fonts/bevel-ui-sans.bvf");
    const VISTA_UI_FONT: &[u8] =
        include_bytes!("../../../crates/bevel-fonts/fonts/bevel-vista-sans.bvf");

    struct App;

    impl Application for App {
        type Message = ();
        fn init(ui: &mut Ui<()>) -> Self {
            ui.set_theme_font(
                "bevel UI Sans",
                Font::from_bytes(VISTA_FONT).expect("the Vista strike is valid"),
            );
            ui.set_theme_font(
                "bevel Vista UI Sans",
                Font::from_bytes(VISTA_UI_FONT).expect("the Vista UI strike is valid"),
            );
            ui.set_theme(Theme::try_vista().expect("the embedded Vista theme loads"));
            ui.form().caption("Text").size(200, 100);
            App
        }
        fn update(&mut self, _: (), _: &mut Ui<()>) {}
    }

    #[test]
    fn vista_uses_eight_point_tahoma_and_nine_point_segoe_roles() {
        let mut h = Harness::<App>::new(220, 140).expect("a GPU adapter");
        let ui = h.ui();
        let theme = ui.theme().expect("the Vista theme");
        assert_eq!(theme.fonts().ui.family, "bevel Vista UI Sans");
        assert_eq!(theme.fonts().ui.point_size, 8);
        assert_eq!(theme.fonts().menu.family, "bevel UI Sans");
        assert_eq!(theme.fonts().menu.point_size, 9);
        assert_eq!(theme.fonts().caption.family, "bevel UI Sans");
        assert_eq!(theme.fonts().caption.point_size, 9);
        assert!(!theme.fonts().caption.bold);
        assert!(!theme.fonts().caption.shadow);
        assert_eq!(ui.text_style(TextRole::Ui).size, 8);
        let file = ui.text_size("File", false);
        assert_eq!(file.height, 13, "the Vista 8 pt Tahoma-role cell");
        assert_eq!(file.width, 17, "the bevel Vista UI Sans advance");
    }
}

#[cfg(feature = "theme-vista")]
mod vista_snapshots {
    use super::*;
    use bevel::{
        BorderStyle, CheckState, Font, FormId, GroupBox, Handle, KeyboardCues, Panel, Point,
        RadioButton,
    };

    const FONT: &[u8] = include_bytes!("../../../assets/fonts/wine-ms-sans-serif.bvf");

    const VISTA_FONT: &[u8] = include_bytes!("../../../crates/bevel-fonts/fonts/bevel-ui-sans.bvf");
    const VISTA_UI_FONT: &[u8] =
        include_bytes!("../../../crates/bevel-fonts/fonts/bevel-vista-sans.bvf");

    fn use_vista_fonts<M: Send + 'static>(ui: &mut Ui<M>) {
        ui.set_theme_font(
            "bevel UI Sans",
            Font::from_bytes(VISTA_FONT).expect("the Vista UI strike is valid"),
        );
        ui.set_theme_font(
            "bevel Vista UI Sans",
            Font::from_bytes(VISTA_UI_FONT).expect("the Vista UI strike is valid"),
        );
    }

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
            use_vista_fonts(ui);
            ui.set_theme(Theme::try_vista().expect("the embedded Vista theme loads"));
            let mut form = ui
                .form()
                .caption("Vista controls")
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
            form.add(Panel::new().with_caption("Panel").bounds(180, 226, 160, 56));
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
            use_vista_fonts(ui);
            ui.set_theme(Theme::try_vista().expect("the embedded Vista theme loads"));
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
            use_vista_fonts(ui);
            ui.set_theme(Theme::try_vista().expect("the embedded Vista theme loads"));
            ui.set_keyboard_cues(KeyboardCues::Always);
            let mut form = ui
                .form()
                .caption("Fixed dialog")
                .position(10, 10)
                .size(300, 180)
                .border(BorderStyle::Dialog);
            form.add(Button::new("OK").bounds(112, 118, 75, 21).default(true));
            form.add(Button::new("Cancel").bounds(196, 118, 75, 21));
            Dialog
        }

        fn update(&mut self, _message: (), _ui: &mut Ui<()>) {}
    }

    fn controls(scale: u32) -> Harness<Controls> {
        Harness::scaled(440, 400, scale).expect("a GPU adapter")
    }

    fn frames(scale: u32) -> Harness<Frames> {
        Harness::scaled(640, 420, scale).expect("a GPU adapter")
    }

    #[test]
    fn vista_control_states() {
        let mut h = controls(1);
        h.assert_snapshot("vista_controls");
    }

    #[test]
    fn vista_controls_at_two_times() {
        let mut h = controls(2);
        h.assert_snapshot("vista_controls_2x");
    }

    /// Measured on the Vista VM (Mouse Properties): the 13 px box and a 3 px gap put the
    /// caption's text cell at x = 16.
    #[test]
    fn vista_check_box_and_radio_labels_keep_the_measured_gap() {
        let theme = Theme::try_vista().expect("the embedded Vista theme loads");
        for name in [
            "Button.CheckBox.UncheckedNormal",
            "Button.CheckBox.CheckedHot",
            "Button.RadioButton.UncheckedNormal",
            "Button.RadioButton.CheckedPressed",
        ] {
            let content = theme
                .resolve(name)
                .unwrap_or_else(|| panic!("{name}"))
                .content_margins();
            assert_eq!(content.left, 16, "{name}");
        }

        let mut h = controls(1);
        let check = h.app().check_hot;
        let r = h.widget_rect(check).expect("the check box is laid out");
        let image = h.render();
        let first_ink = ((r.x + 13)..(r.x + 60))
            .find(|x| {
                ((r.y + 1)..(r.y + 16)).any(|y| {
                    let p = image.pixel(*x as u32, y as u32);
                    p[0] < 120 && p[1] < 120 && p[2] < 120
                })
            })
            .expect("the caption has ink");
        assert!(
            (3..=4).contains(&(first_ink - (r.x + 13))),
            "the first ink is {} px after the box",
            first_ink - (r.x + 13)
        );
    }

    #[test]
    fn vista_button_and_checkbox_hot_and_pressed() {
        let mut h = controls(1);
        let hot = h.app().hot;
        let rect = h.widget_rect(hot).unwrap();
        h.pointer_move(Point::new(
            rect.x + rect.width / 2,
            rect.y + rect.height / 2,
        ));
        h.assert_snapshot("vista_controls_hot_button");

        let mut h = controls(1);
        let check = h.app().check_hot;
        let rect = h.widget_rect(check).unwrap();
        h.pointer_move(Point::new(rect.x + 6, rect.y + rect.height / 2));
        h.assert_snapshot("vista_controls_hot_check");

        let mut h = controls(1);
        let pressed = h.app().pressed;
        let rect = h.widget_rect(pressed).unwrap();
        h.pointer_move(Point::new(
            rect.x + rect.width / 2,
            rect.y + rect.height / 2,
        ));
        h.pointer_down();
        h.assert_snapshot("vista_controls_pressed_button");
        h.pointer_up();

        // Vista Basic's hovered default button keeps the ring but swaps its cyan inner
        // ring and cream face for the measured hot blue glass (05's OK).
        struct DefaultHot {
            ok: Handle<Button<()>>,
        }
        impl Application for DefaultHot {
            type Message = ();
            fn init(ui: &mut Ui<()>) -> Self {
                ui.set_font(Font::from_bytes(FONT).expect("valid font"));
                use_vista_fonts(ui);
                ui.set_theme(Theme::try_vista().expect("the embedded Vista theme loads"));
                let mut form = ui
                    .form()
                    .caption("Hot default")
                    .position(8, 8)
                    .size(140, 90);
                let ok = form.add(Button::new("OK").bounds(16, 16, 75, 21).default(true));
                Self { ok }
            }
            fn update(&mut self, _message: (), _ui: &mut Ui<()>) {}
        }
        assert!(
            Theme::try_vista()
                .expect("theme")
                .resolve("Button.PushButton.HotDefault")
                .is_some(),
            "the hot default part exists"
        );
        let mut h = Harness::<DefaultHot>::new(170, 130).expect("a GPU adapter");
        let ok = h.widget_rect(h.app().ok).expect("the default button");
        h.pointer_move(Point::new(ok.x + 37, ok.y + 10));
        h.assert_snapshot("vista_controls_hot_default_button");
    }

    #[test]
    fn vista_frame_active_inactive_and_dialog() {
        let mut h = frames(1);
        h.assert_snapshot("vista_frames_blue");
        let mut h = frames(2);
        h.assert_snapshot("vista_frames_2x");

        let mut h = Harness::<Dialog>::new(340, 200).expect("a GPU adapter");
        h.assert_snapshot("vista_dialog_blue");
    }

    #[test]
    fn vista_caption_button_hot_and_pressed() {
        for (name, step) in [("minimize", 2), ("maximize", 1), ("close", 0)] {
            let point = |outer: bevel::Rect| {
                Point::new(outer.right() - 10 - 14 - step * 30, outer.y + 10 + 7)
            };
            let mut h = frames(1);
            let outer = h.form_rect(h.app().plus).unwrap();
            h.pointer_move(point(outer));
            h.assert_snapshot(&format!("vista_frame_{name}_hot"));

            let mut h = frames(1);
            let outer = h.form_rect(h.app().plus).unwrap();
            h.pointer_move(point(outer));
            h.pointer_down();
            h.assert_snapshot(&format!("vista_frame_{name}_pressed"));
            h.pointer_up();
        }
    }

    #[test]
    fn vista_focused_button() {
        let mut h = controls(1);
        let focused = h.app().focused;
        h.focus_widget(focused);
        h.assert_snapshot("vista_controls_focused_button");
    }

    #[test]
    fn vista_radio_hot_and_pressed() {
        let mut h = controls(1);
        let radio = h.app().radio_hot;
        let rect = h.widget_rect(radio).unwrap();
        h.pointer_move(Point::new(rect.x + 6, rect.y + rect.height / 2));
        h.assert_snapshot("vista_controls_hot_radio");
        h.pointer_down();
        h.assert_snapshot("vista_controls_pressed_radio");
        h.pointer_up();
    }

    #[test]
    fn vista_disabled_close_button() {
        struct Boxes;
        impl Application for Boxes {
            type Message = ();
            fn init(ui: &mut Ui<()>) -> Self {
                ui.set_font(Font::from_bytes(FONT).expect("valid font"));
                use_vista_fonts(ui);
                ui.set_theme(Theme::try_vista().expect("the embedded Vista theme loads"));
                ui.set_keyboard_cues(KeyboardCues::Always);
                let owner = ui
                    .form()
                    .caption("Owner")
                    .position(8, 8)
                    .size(320, 220)
                    .id();
                ui.message_dialog(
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
        h.assert_snapshot("vista_message_box_disabled_close");
    }

    #[test]
    fn vista_edit_selection_and_focus() {
        let mut h = controls(1);
        let edit = h.app().edit;
        h.ui()[edit].set_selection(0, 4);
        h.focus_widget(edit);
        h.assert_snapshot("vista_edit_selection");
    }
}

#[cfg(feature = "theme-vista")]
mod vista_widgets {
    use super::*;
    use bevel::{
        Align, Canvas, Column, ComboBox, ComboStyle::*, Font, FormId, Handle, Header, Key, ListBox,
        ListGroup, ListItem, ListView, Menu, MenuItem, Modifiers, PageControl, Panel, Point,
        ProgressBar, ScrollBar, ScrollBox, Splitter, StatusBar, StatusPanel, TabSheet, TickMarks,
        ToolBar, ToolButton, TrackBar, TreeNode, TreeView,
    };

    const FONT: &[u8] = include_bytes!("../../../assets/fonts/wine-ms-sans-serif.bvf");

    const VISTA_FONT: &[u8] = include_bytes!("../../../crates/bevel-fonts/fonts/bevel-ui-sans.bvf");
    const VISTA_UI_FONT: &[u8] =
        include_bytes!("../../../crates/bevel-fonts/fonts/bevel-vista-sans.bvf");

    fn use_vista_fonts<M: Send + 'static>(ui: &mut Ui<M>) {
        ui.set_theme_font(
            "bevel UI Sans",
            Font::from_bytes(VISTA_FONT).expect("the Vista UI strike is valid"),
        );
        ui.set_theme_font(
            "bevel Vista UI Sans",
            Font::from_bytes(VISTA_UI_FONT).expect("the Vista UI strike is valid"),
        );
    }

    struct Widgets {
        scroll: Handle<ScrollBar<()>>,
        combo: Handle<ComboBox<()>>,
        tabs: Handle<PageControl<()>>,
        track: Handle<TrackBar<()>>,
        header: Handle<Header<()>>,
        toolbar: Handle<ToolBar<()>>,
    }

    impl Application for Widgets {
        type Message = ();

        fn init(ui: &mut Ui<()>) -> Self {
            ui.set_font(Font::from_bytes(FONT).expect("valid font"));
            use_vista_fonts(ui);
            ui.set_theme(Theme::try_vista().expect("the embedded Vista theme loads"));
            let mut form = ui
                .form()
                .caption("Vista widgets")
                .position(8, 8)
                .size(620, 560);
            let toolbar = form.add(
                ToolBar::new()
                    .show_captions(true)
                    .list(true)
                    .auto_size(false)
                    .button(ToolButton::new("New"))
                    .button(ToolButton::new("Open"))
                    .button(ToolButton::separator())
                    .button(ToolButton::check("Bold").down(true))
                    .button(ToolButton::check("Italic"))
                    .button(ToolButton::new("Disabled").enabled(false))
                    .button(ToolButton::drop_down("Views", Menu::new()))
                    .align(Align::None)
                    .bounds(0, 0, 604, 39),
            );
            form.add(
                StatusBar::new()
                    .panel(StatusPanel::new("Ready").width(140))
                    .panel(StatusPanel::new("Line 1, Col 1"))
                    .align(Align::None)
                    .bounds(0, 478, 604, 48),
            );
            form.add(
                ListBox::new()
                    .items((0..20).map(|i| format!("Item {i}")))
                    .with_selected(1)
                    .bounds(8, 46, 140, 110),
            );
            let combo = form.add(
                ComboBox::new()
                    .style(DropDownList)
                    .items((0..10).map(|i| format!("Item {i}")))
                    .with_selected(1)
                    .bounds(156, 46, 110, 22),
            );
            form.add(
                ComboBox::new()
                    .items(["Editable", "Second"])
                    .bounds(156, 74, 110, 22),
            );
            form.add(
                TreeView::new()
                    .hide_selection(false)
                    .root(TreeNode::new("Root").has_children(true))
                    .bounds(276, 46, 306, 110),
            );
            let header = form.add(
                Header::new()
                    .column(Column::new("Name").with_width(120))
                    .column(Column::new("Size").with_width(70))
                    .sort_indicator(Some((0, true)))
                    .align(Align::None)
                    .auto_size(false)
                    .bounds(8, 166, 260, 22),
            );
            form.add(
                ListView::new()
                    .column(Column::new("Name").with_width(130))
                    .column(
                        Column::new("Size")
                            .with_width(70)
                            .with_alignment(bevel::Alignment::Right),
                    )
                    .items([
                        ListItem::new("readme.txt").subitem("4 KB"),
                        ListItem::new("letter.doc").subitem("22 KB"),
                        ListItem::new("budget.xls").subitem("18 KB"),
                    ])
                    .groups([
                        ListGroup::new("Files").items(2),
                        ListGroup::new("Programs").items(1),
                    ])
                    .bounds(8, 190, 260, 80),
            );
            let tabs = form.add(
                PageControl::new()
                    .bounds(276, 166, 306, 160)
                    .on_change(|_| ()),
            );
            let first = form.add_to(tabs, TabSheet::new("&General"));
            form.add_to(first, Panel::new().bounds(8, 8, 120, 50));
            form.add_to(tabs, TabSheet::new("&Settings"));
            form.add_to(tabs, TabSheet::new("Ad&vanced"));
            form.add(Splitter::new().align(Align::None).bounds(8, 282, 3, 100));
            let scroll_box = form.add(
                ScrollBox::new()
                    .align(Align::None)
                    .bounds(11, 276, 139, 110),
            );
            form.add_to(scroll_box, Panel::new().bounds(4, 4, 160, 120));
            let scroll = form.add(
                ScrollBar::vertical()
                    .range(100, 40)
                    .with_position(20)
                    .bounds(156, 276, 16, 110),
            );
            form.add(
                ScrollBar::horizontal()
                    .range(100, 20)
                    .with_position(20)
                    .bounds(8, 394, 120, 16),
            );
            form.add(
                ProgressBar::horizontal()
                    .with_position(35)
                    .bounds(276, 336, 150, 16),
            );
            form.add(
                ProgressBar::horizontal()
                    .with_position(65)
                    .smooth(true)
                    .bounds(440, 336, 142, 16),
            );
            let track = form.add(
                TrackBar::horizontal()
                    .with_range(0, 10)
                    .with_position(4)
                    .wide_channel(false)
                    .tick_marks(TickMarks::BottomRight)
                    .bounds(140, 394, 120, 29),
            );
            form.add(
                Canvas::new()
                    .bounds(276, 358, 306, 84)
                    .color(bevel::Color::rgb(0x2f5b9d)),
            );
            Widgets {
                scroll,
                combo,
                tabs,
                track,
                header,
                toolbar,
            }
        }

        fn update(&mut self, _message: (), _ui: &mut Ui<()>) {}
    }

    fn widgets(scale: u32) -> Harness<Widgets> {
        Harness::scaled(620, 600, scale).expect("a GPU adapter")
    }

    #[test]
    fn vista_widgets_sheet() {
        let mut h = widgets(1);
        h.assert_snapshot("vista_widgets");
        let mut h = widgets(2);
        h.assert_snapshot("vista_widgets_2x");
    }

    #[test]
    fn vista_scrollbar_hot_and_pressed() {
        let mut h = widgets(1);
        let scroll = h.app().scroll;
        let r = h.widget_rect(scroll).unwrap();
        h.pointer_move(Point::new(r.x + 8, r.y + 40));
        h.assert_snapshot("vista_scrollbar_hot");
        h.pointer_move(Point::new(r.x + 8, r.y + 8));
        h.pointer_down();
        h.assert_snapshot("vista_scrollbar_pressed");
        h.pointer_up();
    }

    #[test]
    fn vista_tabs_hot() {
        let mut h = widgets(1);
        let tabs = h.app().tabs;
        let r = h.widget_rect(tabs).unwrap();
        h.pointer_move(Point::new(r.x + 100, r.y + 10));
        h.assert_snapshot("vista_tabs_hot");
    }

    #[test]
    fn vista_header_hot() {
        let mut h = widgets(1);
        let header = h.app().header;
        let r = h.widget_rect(header).unwrap();
        h.pointer_move(Point::new(r.x + 40, r.y + 8));
        h.assert_snapshot("vista_header_hot");
    }

    #[test]
    fn vista_toolbar_hot_and_pressed() {
        let mut h = widgets(1);
        let toolbar = h.app().toolbar;
        let r = h.widget_rect(toolbar).unwrap();
        // Over "Open", the second button.
        h.pointer_move(Point::new(r.x + 48, r.y + 14));
        h.assert_snapshot("vista_toolbar_hot");
        h.pointer_down();
        h.assert_snapshot("vista_toolbar_pressed");
        h.pointer_up();
    }

    #[test]
    fn vista_combo_open() {
        let mut h = widgets(1);
        let combo = h.app().combo;
        h.focus_widget(combo);
        h.press_key(Key::F(4), Modifiers::NONE);
        h.assert_snapshot("vista_combo_open");

        let mut h = widgets(1);
        let combo = h.app().combo;
        let r = h.widget_rect(combo).unwrap();
        h.pointer_move(Point::new(r.right() - 8, r.y + r.height / 2));
        h.assert_snapshot("vista_combo_hot");
    }

    #[test]
    fn vista_trackbar_hot_and_disabled() {
        let mut h = widgets(1);
        let track = h.app().track;
        let r = h.widget_rect(track).unwrap();
        h.pointer_move(Point::new(r.x + 60, r.y + 10));
        h.assert_snapshot("vista_trackbar_hot");
        h.pointer_down();
        h.assert_snapshot("vista_trackbar_pressed");
        h.pointer_up();
        h.ui()[track].set_enabled(false);
        h.assert_snapshot("vista_trackbar_disabled");
    }

    struct Menus {
        form: FormId,
    }

    fn file_menu() -> Menu<()> {
        Menu::new()
            .item(MenuItem::new("&New").with_shortcut(bevel::Shortcut::ctrl('n')))
            .item(MenuItem::new("&Open...").with_shortcut(bevel::Shortcut::ctrl('o')))
            .item(MenuItem::new("&Print...").enabled(false))
            .separator()
            .item(MenuItem::new("&Recent Files"))
            .item(MenuItem::new("E&xit"))
    }

    impl Application for Menus {
        type Message = ();

        fn init(ui: &mut Ui<()>) -> Self {
            ui.set_font(Font::from_bytes(FONT).expect("valid font"));
            use_vista_fonts(ui);
            ui.set_theme(Theme::try_vista().expect("the embedded Vista theme loads"));
            let mut form = ui
                .form()
                .caption("Vista menus")
                .position(8, 8)
                .size(380, 220)
                .menu(
                    Menu::new()
                        .submenu("&File", file_menu())
                        .submenu(
                            "&View",
                            Menu::new()
                                .item(MenuItem::new("&Toolbar").checked(true))
                                .item(MenuItem::new("&Status Bar").checked(true))
                                .separator()
                                .item(MenuItem::new("&Large Icons").radio(true).checked(true))
                                .item(MenuItem::new("S&mall Icons").radio(true)),
                        )
                        .submenu("&Help", Menu::new().item(MenuItem::new("&About"))),
                );
            form.add(bevel::Edit::new("text").bounds(8, 8, 150, 23));
            let form = form.id();
            Menus { form }
        }

        fn update(&mut self, _message: (), _ui: &mut Ui<()>) {}
    }

    /// The ink rows of the first bar item's label.
    fn first_bar_item_ink(h: &mut Harness<Menus>) -> (i32, i32) {
        let form = h.form_rect(h.app().form).expect("the form is laid out");
        // Stay inside the hot item's 1 px dark outline so its border is not counted as ink.
        let x0 = form.x + 4 + 8;
        let x1 = form.x + 4 + 32;
        let y0 = form.y + 4 + 19 + 8;
        let y1 = y0 + 7;
        let image = h.render();
        let mut top = i32::MAX;
        let mut bottom = i32::MIN;
        for y in y0..y1 {
            for x in x0..x1 {
                let p = image.pixel(x as u32, y as u32);
                if p[0] < 100 && p[1] < 100 && p[2] < 100 {
                    top = top.min(y);
                    bottom = bottom.max(y);
                }
            }
        }
        assert!(top != i32::MAX, "the bar item has ink");
        (top, bottom)
    }

    /// Hovering a Vista menu bar item must not move its label: the cold state used to draw
    /// with the 8 pt UI font and the hot state with the 9 pt menu font, which lowered the
    /// baseline and made the label jump when the pointer entered it.
    #[test]
    fn vista_menu_bar_label_does_not_move_on_hover() {
        let mut h = Harness::<Menus>::new(420, 260).expect("a GPU adapter");
        let form = h.form_rect(h.app().form).expect("the form is laid out");
        let cold = first_bar_item_ink(&mut h);
        h.pointer_move(Point::new(form.x + 4 + 10, form.y + 4 + 19 + 9));
        let hot = first_bar_item_ink(&mut h);
        assert_eq!(cold, hot, "the bar label's ink rows stay put on hover");
        h.assert_snapshot("vista_menu_hot");
    }

    #[test]
    fn vista_menu_bar_and_open_menu() {
        let mut h = Harness::<Menus>::new(420, 260).expect("a GPU adapter");
        h.assert_snapshot("vista_menu_bar");
        h.press_key(Key::Alt, Modifiers::NONE);
        h.press_key(Key::Down, Modifiers::NONE);
        h.assert_snapshot("vista_menu_open");
    }

    #[test]
    fn vista_menu_checks_and_radios() {
        let mut h = Harness::<Menus>::new(420, 260).expect("a GPU adapter");
        h.press_key(Key::Alt, Modifiers::NONE);
        h.press_key(Key::Right, Modifiers::NONE);
        h.press_key(Key::Down, Modifiers::NONE);
        h.assert_snapshot("vista_menu_view");
    }
}

/// Theme switching end to end: Classic → XP → Vista → XP → Classic, scheme changes, a scheme
/// loaded from RON and the fallbacks, all compared with fresh harnesses so a stale atlas,
/// glyph or layout cannot survive.
#[cfg(all(feature = "theme-xp", feature = "theme-vista"))]
mod switching {
    use super::*;
    use bevel::{Button, CheckBox, Color, Edit, Font, Handle, Label};

    const XP_FONT: &[u8] = include_bytes!("../../../crates/bevel-fonts/fonts/bevel-xp-sans.bvf");
    const CAPTION_FONT: &[u8] =
        include_bytes!("../../../crates/bevel-fonts/fonts/bevel-caption-sans.bvf");
    const VISTA_FONT: &[u8] = include_bytes!("../../../crates/bevel-fonts/fonts/bevel-ui-sans.bvf");
    const VISTA_UI_FONT: &[u8] =
        include_bytes!("../../../crates/bevel-fonts/fonts/bevel-vista-sans.bvf");
    const BLUE_RON: &str = include_str!("../themes/xp/schemes/blue.ron");

    struct SwitchSample {
        button: Handle<Button<()>>,
    }

    impl Application for SwitchSample {
        type Message = ();

        fn init(ui: &mut Ui<()>) -> Self {
            ui.set_font(Font::from_bytes(FONT).expect("valid Classic font"));
            ui.set_theme_font(
                "bevel XP Sans",
                Font::from_bytes(XP_FONT).expect("the XP UI strike is valid"),
            );
            ui.set_theme_font(
                "bevel Caption Sans",
                Font::from_bytes(CAPTION_FONT).expect("the XP caption strike is valid"),
            );
            ui.set_theme_font(
                "bevel UI Sans",
                Font::from_bytes(VISTA_FONT).expect("the Vista strike is valid"),
            );
            ui.set_theme_font(
                "bevel Vista UI Sans",
                Font::from_bytes(VISTA_UI_FONT).expect("the Vista UI strike is valid"),
            );
            ui.set_keyboard_cues(bevel::KeyboardCues::Always);
            let mut form = ui.form().caption("Switching").position(8, 8).size(300, 180);
            let button = form.add(Button::new("OK").bounds(8, 8, 75, 23).default(true));
            form.add(CheckBox::new("Check").bounds(8, 38, 120, 17).checked(true));
            form.add(Edit::new("Text").bounds(8, 60, 150, 23));
            form.add(Label::new("Label").bounds(8, 90, 100, 17));
            ui.focus(button);
            SwitchSample { button }
        }

        fn update(&mut self, _message: (), _ui: &mut Ui<()>) {}
    }

    fn harness() -> Harness<SwitchSample> {
        Harness::<SwitchSample>::new(340, 240).expect("a GPU adapter")
    }

    fn scheme(theme: &Theme, name: &str) -> bevel::Scheme {
        theme
            .scheme(name)
            .unwrap_or_else(|| panic!("scheme {name}"))
            .clone()
    }

    #[test]
    fn switching_themes_round_trips_to_a_fresh_classic_frame() {
        let mut h = harness();
        let classic = h.render();

        h.ui().set_theme(Theme::try_xp().expect("the XP theme"));
        let xp = h.render();
        assert_ne!(classic, xp, "XP must change the frame");

        h.ui()
            .set_theme(Theme::try_vista().expect("the Vista theme"));
        let vista = h.render();
        assert_ne!(xp, vista, "Vista must differ from XP");

        h.ui().set_theme(Theme::try_xp().expect("the XP theme"));
        assert_eq!(h.render(), xp, "XP again must paint the same pixels");

        h.ui().set_theme(Theme::classic());
        assert_eq!(
            h.ui().scheme().name,
            "Windows Standard",
            "Classic's default scheme comes back with it"
        );
        assert_eq!(
            h.render(),
            classic,
            "Classic must restore the original frame"
        );

        // Many switches: every theme texture is replaced or freed, and no cached glyph or
        // atlas texel from another theme survives.
        for _ in 0..6 {
            h.ui().set_theme(Theme::try_xp().expect("the XP theme"));
            h.render();
            h.ui()
                .set_theme(Theme::try_vista().expect("the Vista theme"));
            h.render();
            h.ui().set_theme(Theme::classic());
            h.render();
        }
        let mut fresh = harness();
        assert_eq!(
            h.render(),
            fresh.render(),
            "after twelve switches a fresh Classic harness must paint the same frame"
        );

        // The same app under each theme is also identical to a harness created with it, so
        // nothing about the earlier frames leaks into the theme's first paint.
        let mut fresh_xp = harness();
        fresh_xp
            .ui()
            .set_theme(Theme::try_xp().expect("the XP theme"));
        h.ui().set_theme(Theme::try_xp().expect("the XP theme"));
        assert_eq!(h.render(), fresh_xp.render());
    }

    #[test]
    fn scheme_changes_return_to_a_fresh_frame() {
        let mut h = harness();
        h.ui().set_theme(Theme::try_xp().expect("the XP theme"));
        let blue = h.render();

        let theme = h.ui().theme().expect("the XP theme").clone();
        h.ui().set_scheme(scheme(&theme, "Luna Olive Green"));
        let olive = h.render();
        assert_ne!(blue, olive, "Olive must recolor the atlas");
        h.ui().set_scheme(scheme(&theme, "Luna Silver"));
        let silver = h.render();
        assert_ne!(blue, silver, "Silver must recolor the atlas");
        assert_ne!(olive, silver, "Olive and Silver must differ");
        h.ui().set_scheme(scheme(&theme, "Luna Blue"));
        assert_eq!(h.render(), blue, "Blue again must be a cache hit in pixels");

        let mut fresh = harness();
        fresh.ui().set_theme(Theme::try_xp().expect("the XP theme"));
        assert_eq!(
            fresh.render(),
            blue,
            "a fresh XP harness paints Blue identically"
        );
    }

    #[test]
    fn a_scheme_loaded_from_ron_applies_and_missing_roles_fall_back() {
        let loaded = bevel::Scheme::from_ron(BLUE_RON).expect("the committed Luna Blue scheme");
        assert_eq!(loaded.name, "Luna Blue");

        let mut h = harness();
        h.ui().set_theme(Theme::try_xp().expect("the XP theme"));
        let blue = h.render();
        h.ui().set_scheme(loaded.clone());
        assert_eq!(h.render(), blue, "the RON scheme is the built-in Luna Blue");

        // Editing a role under the same scheme name recolors; the cache is keyed by the
        // resolved palette, not the name. (`caption_row_15` paints the caption body and
        // the edge ramps.)
        let mut red = loaded.clone();
        red.roles
            .insert("caption_row_15".to_owned(), Color::rgb(0xff0000));
        h.ui().set_scheme(red);
        let edited = h.render();
        assert_ne!(edited, blue, "a changed role must paint different pixels");

        // A missing role falls back to the theme's default scheme, so dropping one restores
        // exactly the built-in colors rather than panicking or drawing a black caption.
        let mut missing = loaded.clone();
        missing.roles.remove("caption_row_15");
        h.ui().set_scheme(missing);
        assert_eq!(
            h.render(),
            blue,
            "a missing role falls back to the theme's default scheme"
        );

        // A scheme with no roles at all still paints (each role falls back by name).
        let mut bare = bevel::Scheme::windows_standard();
        bare.name = "Bare".to_owned();
        h.ui().set_scheme(bare);
        let image = h.render();
        assert_eq!((image.width, image.height), (340, 240));
    }

    #[test]
    fn a_theme_missing_a_part_and_a_state_still_draws() {
        // The tiny theme has only `Button.PushButton.{Normal,Hot}`. Every other widget and
        // every other state must fall back to Classic without panicking or leaving a stale
        // part texture.
        let theme = include_theme!("fixtures/tiny", "schemes/tiny.ron").expect("the fixture");
        assert!(theme.resolve("Button.PushButton.Hot").is_some());
        // A missing state falls back to the part's Normal state ...
        assert_eq!(
            theme
                .part("Button", "PushButton", PartState::Pressed)
                .expect("the Normal fallback")
                .name(),
            "Button.PushButton.Normal"
        );
        // ... while a missing part has no fallback at all, so the widget draws Classic.
        assert!(theme.resolve("Window.Caption.Active").is_none());
        assert!(theme.resolve("Button.CheckBox.CheckedNormal").is_none());

        let mut h = harness();
        h.ui().set_theme(theme);
        let first = h.render();
        assert_eq!((first.width, first.height), (340, 240));
        // Setting it again is a full repaint of the same fallback drawing.
        h.ui()
            .set_theme(include_theme!("fixtures/tiny", "schemes/tiny.ron").expect("fixture"));
        assert_eq!(h.render(), first);
        // Back to Classic: the tiny theme's part texture is gone.
        h.ui().set_theme(Theme::classic());
        let mut fresh = harness();
        assert_eq!(h.render(), fresh.render());
        // And the button still painted something opaque.
        let rect = h.widget_rect(h.app().button).expect("the button");
        let pixel = h.render().pixel(rect.x as u32, rect.y as u32);
        assert_eq!(
            pixel[3], 255,
            "the fallback button must paint opaque pixels"
        );
    }
}

/// Small windows must keep their corners and caption buttons when the frame's top glow is
/// taller than the destination. The images are written to `target/m4-review/item9b/`.
#[cfg(all(feature = "theme-xp", feature = "theme-vista"))]
mod small_frames {
    use super::*;
    use bevel::{BorderStyle, Color, Font};

    const VISTA_FONT: &[u8] = include_bytes!("../../../crates/bevel-fonts/fonts/bevel-ui-sans.bvf");
    const VISTA_UI_FONT: &[u8] =
        include_bytes!("../../../crates/bevel-fonts/fonts/bevel-vista-sans.bvf");
    const XP_FONT: &[u8] = include_bytes!("../../../crates/bevel-fonts/fonts/bevel-xp-sans.bvf");
    const CAPTION_FONT: &[u8] =
        include_bytes!("../../../crates/bevel-fonts/fonts/bevel-caption-sans.bvf");

    fn use_fonts(ui: &mut Ui<()>) {
        ui.set_theme_font(
            "bevel UI Sans",
            Font::from_bytes(VISTA_FONT).expect("the Vista UI strike is valid"),
        );
        ui.set_theme_font(
            "bevel Vista UI Sans",
            Font::from_bytes(VISTA_UI_FONT).expect("the Vista UI strike is valid"),
        );
        ui.set_theme_font(
            "bevel XP Sans",
            Font::from_bytes(XP_FONT).expect("the XP UI strike is valid"),
        );
        ui.set_theme_font(
            "bevel Caption Sans",
            Font::from_bytes(CAPTION_FONT).expect("the XP caption strike is valid"),
        );
    }

    fn use_theme(ui: &mut Ui<()>, theme: Theme) {
        use_fonts(ui);
        ui.set_theme(theme);
        let mut scheme = ui.theme().expect("theme").default_scheme().clone();
        // A color no frame or caption uses, so a transparent rounded corner is unmistakable.
        scheme.desktop = Color::rgb(0xff00ff);
        ui.set_scheme(scheme);
    }

    macro_rules! app {
        ($name:ident, $theme:expr, $w:expr, $h:expr, $border:expr) => {
            struct $name;

            impl Application for $name {
                type Message = ();

                fn init(ui: &mut Ui<()>) -> Self {
                    use_theme(ui, $theme().expect("theme"));
                    ui.form()
                        .caption("Small")
                        .position(0, 0)
                        .size($w, $h)
                        .border($border)
                        .id();
                    $name
                }

                fn update(&mut self, _: (), _: &mut Ui<()>) {}
            }
        };
    }

    app!(
        VistaFixed120,
        Theme::try_vista,
        120,
        80,
        BorderStyle::Dialog
    );
    app!(
        VistaFixed200,
        Theme::try_vista,
        200,
        120,
        BorderStyle::Dialog
    );
    app!(
        VistaResizable160,
        Theme::try_vista,
        160,
        100,
        BorderStyle::Sizeable
    );
    app!(XpFixed120, Theme::try_xp, 120, 80, BorderStyle::Dialog);
    app!(XpFixed200, Theme::try_xp, 200, 120, BorderStyle::Dialog);
    app!(
        XpResizable160,
        Theme::try_xp,
        160,
        100,
        BorderStyle::Sizeable
    );

    fn review_dir() -> std::path::PathBuf {
        let root = std::env::var_os("CARGO_TARGET_DIR")
            .map(std::path::PathBuf::from)
            .unwrap_or_else(|| {
                std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../target")
            });
        let dir = root.join("m4-review").join("item9b");
        std::fs::create_dir_all(&dir).expect("create target/m4-review/item9b");
        dir
    }

    macro_rules! render {
        ($app:ty, $w:expr, $h:expr, $name:literal) => {{
            let mut harness = Harness::<$app>::new($w, $h).expect("a GPU adapter");
            let image = harness.render();
            image
                .save_png(&review_dir().join($name))
                .expect("write the small-window review image");
            image
        }};
    }

    macro_rules! check {
        ($image:expr, $close:expr, $right:expr, $bottom:expr) => {{
            assert_eq!(
                $image.pixel(0, 0),
                [0xff, 0x00, 0xff, 0xff],
                "the rounded top-left corner must show the desktop"
            );
            let close = $image.pixel($close.0, $close.1);
            assert!(
                close[0] > 140 && close[2] < 180,
                "the close button must be intact at {:?}: {close:?}",
                $close
            );
            let right = $image.pixel($right.0, $right.1);
            assert!(
                right[2] > 100 && !(right[0] > 190 && right[1] < 110),
                "the right frame band must be intact at {:?}: {right:?}",
                $right
            );
            let bottom = $image.pixel($bottom.0, $bottom.1);
            assert!(
                bottom[2] > 90,
                "the bottom frame band must be intact at {:?}: {bottom:?}",
                $bottom
            );
        }};
    }

    #[test]
    fn small_windows_keep_their_corners_and_caption_buttons() {
        let image = render!(VistaFixed120, 120, 80, "small-vista-fixed-120.png");
        check!(image, (87, 15), (117, 50), (60, 78));

        let image = render!(VistaFixed200, 200, 120, "small-vista-fixed-200.png");
        check!(image, (167, 15), (197, 70), (100, 118));

        let image = render!(VistaResizable160, 160, 100, "small-vista-resizable-160.png");
        check!(image, (126, 17), (157, 50), (80, 98));

        let image = render!(XpFixed120, 120, 80, "small-xp-fixed-120.png");
        check!(image, (96, 15), (118, 50), (60, 78));

        let image = render!(XpFixed200, 200, 120, "small-xp-fixed-200.png");
        check!(image, (176, 15), (198, 70), (100, 118));

        let image = render!(XpResizable160, 160, 100, "small-xp-resizable-160.png");
        check!(image, (135, 16), (158, 50), (80, 98));
    }
}

/// Whole-window frame geometry: rounded transparent top corners, continuous side/bottom
/// joins, square borderless maximized windows and the Vista caption buttons' normal/hot/
/// pressed art. These are the regressions for the live X11/Wayland/Windows/macOS frames.
#[cfg(all(feature = "theme-xp", feature = "theme-vista"))]
mod frame_geometry {
    use super::*;
    use bevel::{BorderStyle, Color, Font, Rect, ThemeMetrics};

    const VISTA_FONT: &[u8] = include_bytes!("../../../crates/bevel-fonts/fonts/bevel-ui-sans.bvf");
    const VISTA_UI_FONT: &[u8] =
        include_bytes!("../../../crates/bevel-fonts/fonts/bevel-vista-sans.bvf");
    const XP_FONT: &[u8] = include_bytes!("../../../crates/bevel-fonts/fonts/bevel-xp-sans.bvf");
    const CAPTION_FONT: &[u8] =
        include_bytes!("../../../crates/bevel-fonts/fonts/bevel-caption-sans.bvf");
    const DESKTOP: [u8; 4] = [0xff, 0x00, 0xff, 0xff];

    fn use_fonts(ui: &mut Ui<()>) {
        ui.set_theme_font(
            "bevel UI Sans",
            Font::from_bytes(VISTA_FONT).expect("the Vista UI strike is valid"),
        );
        ui.set_theme_font(
            "bevel Vista UI Sans",
            Font::from_bytes(VISTA_UI_FONT).expect("the Vista UI strike is valid"),
        );
        ui.set_theme_font(
            "bevel XP Sans",
            Font::from_bytes(XP_FONT).expect("the XP UI strike is valid"),
        );
        ui.set_theme_font(
            "bevel Caption Sans",
            Font::from_bytes(CAPTION_FONT).expect("the XP caption strike is valid"),
        );
    }

    fn use_theme(ui: &mut Ui<()>, theme: Theme) {
        use_fonts(ui);
        ui.set_theme(theme);
        let mut scheme = ui.theme().expect("theme").default_scheme().clone();
        // A color no frame or caption uses, so a transparent pixel is unmistakable.
        scheme.desktop = Color::rgb(0xff00ff);
        ui.set_scheme(scheme);
    }

    macro_rules! app {
        ($name:ident, $theme:expr, $w:expr, $h:expr, $border:expr) => {
            struct $name {
                form: bevel::FormId,
            }

            impl Application for $name {
                type Message = ();

                fn init(ui: &mut Ui<()>) -> Self {
                    use_theme(ui, $theme().expect("theme"));
                    let form = ui
                        .form()
                        .caption("Frame")
                        .position(0, 0)
                        .size($w, $h)
                        .border($border)
                        .id();
                    $name { form }
                }

                fn update(&mut self, _: (), _: &mut Ui<()>) {}
            }
        };
    }

    app!(XpFrame, Theme::try_xp, 300, 200, BorderStyle::Sizeable);
    app!(XpDialog, Theme::try_xp, 300, 200, BorderStyle::Dialog);
    app!(
        VistaFrame,
        Theme::try_vista,
        300,
        200,
        BorderStyle::Sizeable
    );
    app!(VistaDialog, Theme::try_vista, 300, 200, BorderStyle::Dialog);
    app!(
        VistaTool,
        Theme::try_vista,
        300,
        200,
        BorderStyle::ToolWindow
    );

    struct ClassicFrame {
        form: bevel::FormId,
    }

    impl Application for ClassicFrame {
        type Message = ();

        fn init(ui: &mut Ui<()>) -> Self {
            ui.set_font(Font::from_bytes(FONT).expect("valid font"));
            let mut scheme = bevel::Scheme::windows_classic();
            scheme.desktop = Color::rgb(0xff00ff);
            ui.set_scheme(scheme);
            let form = ui
                .form()
                .caption("Frame")
                .position(0, 0)
                .size(300, 200)
                .id();
            Self { form }
        }

        fn update(&mut self, _: (), _: &mut Ui<()>) {}
    }

    fn frames<A: Application<Message = ()> + AppWithForm>(
        scale: u32,
    ) -> (Harness<A>, bevel::FormId) {
        let harness = Harness::<A>::scaled(320, 200, scale).expect("a GPU adapter");
        let form = harness.app().form_id();
        (harness, form)
    }

    trait AppWithForm {
        fn form_id(&self) -> bevel::FormId;
    }

    impl AppWithForm for XpFrame {
        fn form_id(&self) -> bevel::FormId {
            self.form
        }
    }
    impl AppWithForm for XpDialog {
        fn form_id(&self) -> bevel::FormId {
            self.form
        }
    }
    impl AppWithForm for VistaFrame {
        fn form_id(&self) -> bevel::FormId {
            self.form
        }
    }
    impl AppWithForm for VistaDialog {
        fn form_id(&self) -> bevel::FormId {
            self.form
        }
    }
    impl AppWithForm for VistaTool {
        fn form_id(&self) -> bevel::FormId {
            self.form
        }
    }
    impl AppWithForm for ClassicFrame {
        fn form_id(&self) -> bevel::FormId {
            self.form
        }
    }

    fn center(rect: Rect) -> Point {
        Point::new(rect.x + rect.width / 2, rect.y + rect.height / 2)
    }

    fn caption_button_cell(outer: Rect, metrics: &ThemeMetrics, index: usize) -> Rect {
        // 0 = minimize, 1 = maximize, 2 = close.
        let close = Rect::new(
            outer.right() - metrics.caption_button_right - metrics.caption_button_width,
            outer.y + metrics.caption_button_top,
            metrics.caption_button_width,
            metrics.caption_button_height,
        );
        let step = metrics.caption_button_gap + metrics.caption_button_width;
        close.translate(Point::new(-step * (2 - index) as i32, 0))
    }

    fn maximize<A: Application>(h: &mut Harness<A>, form: bevel::FormId) {
        let outer = h.form_rect(form).expect("the form's outer rect");
        let metrics = *h.ui().theme().expect("theme").metrics();
        let maximize = caption_button_cell(outer, &metrics, 1);
        h.click(center(maximize));
    }

    fn rgba(color: bevel::Color) -> [u8; 4] {
        [color.r, color.g, color.b, 255]
    }

    /// Walks both vertical side edges and checks that the two outline columns (the outer
    /// rim and the edge just inside it) never show the frame's face color. The bottom
    /// border band is skipped because its inner column is face by design.
    fn assert_side_outline_has_no_face(
        image: &bevel::testing::Screenshot,
        outer: Rect,
        scale: i32,
        border: i32,
        faces: &[[u8; 4]],
        what: &str,
    ) {
        for row in 0..outer.height - border {
            for (side, column) in [
                ("left outer", 0),
                ("left inner", 1),
                ("right inner", outer.width - 2),
                ("right outer", outer.width - 1),
            ] {
                for dy in 0..scale {
                    let y = (outer.y + row) * scale + dy;
                    for dx in 0..scale {
                        let x = (outer.x + column) * scale + dx;
                        let pixel = image.pixel(x as u32, y as u32);
                        assert!(
                            !faces.contains(&pixel),
                            "{what}: the {side} column ({column}) at row {row} is frame-face \
                             colored {pixel:?}"
                        );
                    }
                }
            }
        }
    }

    /// The Vista caption's last row used to paint its face-colored bottom line across the
    /// whole window, notching the frame's dark rim at both sides. The measured VM seam keeps
    /// the rim and the column inside it continuous through the caption, so both outline
    /// columns are checked for every theme, every caption size and at 2×.
    #[test]
    fn frame_side_outline_never_shows_the_face_color() {
        for scale in [1, 2] {
            let (mut h, form) = frames::<ClassicFrame>(scale);
            let outer = h.form_rect(form).expect("the form's outer rect");
            let scheme = h.ui().scheme().clone();
            let face = rgba(scheme.button_face);
            let border = scheme.metrics.border_width + 3;
            let image = h.render();
            assert_side_outline_has_no_face(
                &image,
                outer,
                scale as i32,
                border,
                &[face],
                "Classic resizable",
            );

            let (mut h, form) = frames::<XpFrame>(scale);
            let outer = h.form_rect(form).expect("the form's outer rect");
            let scheme = h.ui().scheme().clone();
            let faces = [
                rgba(scheme.roles["frame_inner"]),
                rgba(scheme.roles["frame_right_inner"]),
            ];
            let border = Theme::try_xp().expect("XP theme").metrics().border_width + 3;
            let image = h.render();
            assert_side_outline_has_no_face(
                &image,
                outer,
                scale as i32,
                border,
                &faces,
                "XP resizable",
            );

            let (mut h, form) = frames::<XpDialog>(scale);
            let outer = h.form_rect(form).expect("the form's outer rect");
            let scheme = h.ui().scheme().clone();
            let faces = [
                rgba(scheme.roles["frame_inner"]),
                rgba(scheme.roles["frame_right_inner"]),
            ];
            let border = Theme::try_xp()
                .expect("XP theme")
                .metrics()
                .fixed_border_width;
            let image = h.render();
            assert_side_outline_has_no_face(
                &image,
                outer,
                scale as i32,
                border,
                &faces,
                "XP fixed dialog",
            );

            macro_rules! check_vista {
                ($app:ty, $name:literal, $border:expr) => {{
                    let (mut h, form) = frames::<$app>(scale);
                    let outer = h.form_rect(form).expect("the form's outer rect");
                    let scheme = h.ui().scheme().clone();
                    let face = rgba(scheme.roles["frame_band_inner"]);
                    let image = h.render();
                    assert_side_outline_has_no_face(
                        &image,
                        outer,
                        scale as i32,
                        $border,
                        &[face],
                        $name,
                    );
                }};
            }
            let metrics = *Theme::try_vista().expect("Vista theme").metrics();
            check_vista!(VistaFrame, "Vista resizable", metrics.border_width + 3);
            check_vista!(
                VistaDialog,
                "Vista fixed dialog",
                metrics.fixed_border_width
            );
            check_vista!(VistaTool, "Vista tool window", metrics.border_width + 3);
        }
    }

    #[test]
    fn xp_resizable_corners_are_transparent_and_borders_join() {
        for scale in [1, 2] {
            let (mut h, form) = frames::<XpFrame>(scale);
            let outer = h.form_rect(form).expect("the form's outer rect");
            let image = h.render();
            let s = scale as i32;
            // Top corners are outside the rounded caption: the desktop shows through.
            for (x, y) in [(0, 0), (outer.width * s - s, 0)] {
                for dx in 0..s {
                    for dy in 0..s {
                        assert_eq!(
                            image.pixel((x + dx) as u32, (y + dy) as u32),
                            DESKTOP,
                            "scale {scale}: top corner ({x},{y}) must be transparent"
                        );
                    }
                }
            }
            // Bottom corners are square, so the frame reaches them.
            assert_ne!(
                image.pixel(0, (outer.height * s - 1) as u32),
                DESKTOP,
                "scale {scale}: the bottom-left corner is square"
            );
            assert_ne!(
                image.pixel((outer.width * s - 1) as u32, (outer.height * s - 1) as u32),
                DESKTOP,
                "scale {scale}: the bottom-right corner is square"
            );
            // The side bands continue into the bottom corner: the first bottom row's last
            // four columns still carry the side colors instead of a bottom line running to
            // the window's edge.
            let side_y = (outer.height - 6) * s;
            let corner_y = (outer.height - 5) * s;
            for column in 0..4 {
                for dx in 0..s {
                    let x = (column * s + dx) as u32;
                    assert_eq!(
                        image.pixel(x, corner_y as u32),
                        image.pixel(x, side_y as u32),
                        "scale {scale}: left border must continue through its bottom corner"
                    );
                    let x = ((outer.width - 4 + column) * s + dx) as u32;
                    assert_eq!(
                        image.pixel(x, corner_y as u32),
                        image.pixel(x, side_y as u32),
                        "scale {scale}: right border must continue through its bottom corner"
                    );
                }
            }
        }
    }

    #[test]
    fn vista_resizable_corners_are_transparent_and_borders_join() {
        for scale in [1, 2] {
            let (mut h, form) = frames::<VistaFrame>(scale);
            let outer = h.form_rect(form).expect("the form's outer rect");
            let image = h.render();
            let s = scale as i32;
            // The measured Vista Basic top-left corner is rounded (the desktop shows
            // through); the top-right is square, with the cyan glow inside a dark corner.
            for dx in 0..s {
                for dy in 0..s {
                    assert_eq!(
                        image.pixel(dx as u32, dy as u32),
                        DESKTOP,
                        "scale {scale}: the top-left corner must be transparent"
                    );
                }
            }
            for dx in 0..s {
                for dy in 0..s {
                    assert_eq!(
                        image.pixel((outer.width * s - s + dx) as u32, dy as u32),
                        DESKTOP,
                        "scale {scale}: the top-right corner must be transparent"
                    );
                }
            }
            assert_ne!(
                image.pixel(0, (outer.height * s - 1) as u32),
                DESKTOP,
                "scale {scale}: the bottom-left corner is square"
            );
            assert_ne!(
                image.pixel((outer.width * s - 1) as u32, (outer.height * s - 1) as u32),
                DESKTOP,
                "scale {scale}: the bottom-right corner is square"
            );
            // The Vista frame's 8 px bottom band starts below the side bands, which must
            // continue into their corners rather than stopping at the first bottom row.
            let side_y = (outer.height - 10) * s;
            let corner_y = (outer.height - 8) * s;
            // Compare the band fills, not the outer glow lines, which the bottom band owns.
            for column in 2..4 {
                for dx in 0..s {
                    let x = (column * s + dx) as u32;
                    let (a, b) = (
                        image.pixel(x, corner_y as u32),
                        image.pixel(x, side_y as u32),
                    );
                    assert!(
                        a.iter().zip(b).all(|(a, b)| a.abs_diff(b) <= 2),
                        "scale {scale}: left border must continue through its bottom corner: {a:?} vs {b:?}"
                    );
                    let x = ((outer.width - 4 + column - 2) * s + dx) as u32;
                    let (a, b) = (
                        image.pixel(x, corner_y as u32),
                        image.pixel(x, side_y as u32),
                    );
                    assert!(
                        a.iter().zip(b).all(|(a, b)| a.abs_diff(b) <= 2),
                        "scale {scale}: right border must continue through its bottom corner: {a:?} vs {b:?}"
                    );
                }
            }
        }
    }

    /// Vista's top-right corner is the mirror of the top-left: both rims are a five-row
    /// hard staircase (offsets 4, 2, 1, 1, 0) and everything outside either curve is
    /// transparent, so a native alpha surface shows the desktop there too.
    #[test]
    fn vista_top_right_rim_mirrors_the_top_left() {
        for scale in [1, 2] {
            let (mut h, form) = frames::<VistaFrame>(scale);
            let outer = h.form_rect(form).expect("the form's outer rect");
            let image = h.render();
            let s = scale as i32;
            for row in 0..5 {
                let y = (outer.y + row) as u32;
                let left = (outer.x * s..outer.right() * s)
                    .find(|&x| image.pixel(x as u32, y) != DESKTOP)
                    .unwrap_or_else(|| panic!("scale {scale}: row {row} has no rim"));
                let right = (outer.x * s..outer.right() * s)
                    .rev()
                    .find(|&x| image.pixel(x as u32, y) != DESKTOP)
                    .unwrap_or_else(|| panic!("scale {scale}: row {row} has no rim"));
                assert_eq!(
                    left - outer.x * s,
                    outer.right() * s - 1 - right,
                    "scale {scale}: row {row} rim offsets differ (left {left}, right {right})"
                );
                for x in outer.x * s..left {
                    assert_eq!(
                        image.pixel(x as u32, y),
                        DESKTOP,
                        "scale {scale}: row {row} is not transparent left of the rim"
                    );
                }
                for x in right + 1..outer.right() * s {
                    assert_eq!(
                        image.pixel(x as u32, y),
                        DESKTOP,
                        "scale {scale}: row {row} is not transparent right of the rim"
                    );
                }
            }
        }
    }

    #[test]
    fn xp_maximized_frame_snapshot() {
        let (mut h, form) = frames::<XpFrame>(1);
        maximize(&mut h, form);
        h.assert_snapshot("xp_frame_maximized");
    }

    #[test]
    fn xp_maximized_window_has_square_corners_and_no_border() {
        for scale in [1, 2] {
            let (mut h, form) = frames::<XpFrame>(scale);
            maximize(&mut h, form);
            let outer = h.form_rect(form).expect("the maximized form");
            assert_eq!(
                (outer.width, outer.height),
                (320, 200),
                "scale {scale}: the window fills the desktop"
            );
            let image = h.render();
            let face = h.ui().scheme().button_face;
            let face = [face.r, face.g, face.b, 255];
            let s = scale;
            for (x, y) in [(0, 0), (320 * s - 1, 0)] {
                assert_ne!(
                    image.pixel(x, y),
                    DESKTOP,
                    "scale {scale}: maximized corner ({x},{y}) is square"
                );
            }
            // The frame's side and bottom bands are gone: the client reaches the edges.
            assert_eq!(
                image.pixel(0, 100 * s),
                face,
                "scale {scale}: no left border"
            );
            assert_eq!(
                image.pixel(320 * s - 1, 100 * s),
                face,
                "scale {scale}: no right border"
            );
            assert_eq!(
                image.pixel(160 * s, 200 * s - 1),
                face,
                "scale {scale}: no bottom border"
            );
        }
    }

    #[test]
    fn vista_maximized_frame_snapshot() {
        let (mut h, form) = frames::<VistaFrame>(1);
        maximize(&mut h, form);
        h.assert_snapshot("vista_frame_maximized");
    }

    #[test]
    fn vista_maximized_window_keeps_the_measured_edge_highlights() {
        // Measured on 47: a maximized window keeps one lit column on each side and one
        // bottom row from the off-screen frame, with square top corners.
        let (left, right, bottom) = (
            [0xb5, 0xcf, 0xe7, 255],
            [0xa4, 0xc9, 0xe3, 255],
            [0xb7, 0xd9, 0xed, 255],
        );
        for scale in [1, 2] {
            let (mut h, form) = frames::<VistaFrame>(scale);
            maximize(&mut h, form);
            let outer = h.form_rect(form).expect("the maximized form");
            assert_eq!((outer.width, outer.height), (320, 200));
            let image = h.render();
            let s = scale;
            for (x, y) in [(0, 0), (320 * s - 1, 0)] {
                assert_ne!(
                    image.pixel(x, y),
                    DESKTOP,
                    "scale {scale}: maximized corner ({x},{y}) is square"
                );
            }
            assert_eq!(
                image.pixel(0, 100 * s),
                left,
                "scale {scale}: the left edge is the light frame column"
            );
            assert_eq!(
                image.pixel(320 * s - 1, 100 * s),
                right,
                "scale {scale}: the right edge is the light frame column"
            );
            assert_eq!(
                image.pixel(160 * s, 200 * s - 1),
                bottom,
                "scale {scale}: the bottom is the light frame row"
            );
        }
    }

    /// The normal Aero Basic minimize/maximize/restore/help buttons are just their small
    /// glyph on the caption; hot and pressed add the button face. The close button's red face
    /// is inset one pixel horizontally and its normal state is 26×12 inside a 28×15 cell.
    #[test]
    fn vista_caption_buttons_have_glass_faces() {
        let (mut h, form) = frames::<VistaFrame>(1);
        let outer = h.form_rect(form).expect("the form's outer rect");
        let metrics = *h.ui().theme().expect("theme").metrics();
        let min = caption_button_cell(outer, &metrics, 0);
        let close = caption_button_cell(outer, &metrics, 2);
        let image = h.render();
        let caption_at = |y: i32| image.pixel((min.x - 2) as u32, y as u32);
        // The normal button is the full 28x15 glass plate measured on the VM capture, not
        // just a glyph on the caption.
        assert_ne!(image.pixel(min.x as u32, min.y as u32), caption_at(min.y));
        assert_ne!(
            image.pixel((min.x + 2) as u32, (min.y + 2) as u32),
            caption_at(min.y + 2)
        );
        // The white minimize bar is present inside the plate.
        let glyph = (min.x + 14) as u32;
        assert_ne!(
            image.pixel(glyph, (min.y + 8) as u32),
            image.pixel((min.x + 4) as u32, (min.y + 8) as u32)
        );

        // The close face is 26×13 inside its 28×15 cell: one border pixel either side, the
        // measured yellow bottom row and one border row below.
        let mut left = None;
        let mut right = None;
        for x in close.x..close.right() {
            let p = image.pixel(x as u32, (close.y + 5) as u32);
            if p[0] > 150 && p[0] > p[1].saturating_add(20) {
                left.get_or_insert(x);
                right = Some(x);
            }
        }
        assert_eq!(left, Some(close.x + 1), "the close face is inset one pixel");
        assert_eq!(
            right,
            Some(close.x + 26),
            "the close face is 26 pixels wide"
        );
        let mut top = None;
        let mut bottom = None;
        for y in close.y..close.bottom() {
            let p = image.pixel((close.x + 14) as u32, y as u32);
            if p[0] > 150 && p[0] > p[1].saturating_add(20) {
                top.get_or_insert(y);
                bottom = Some(y);
            }
        }
        assert_eq!(
            top,
            Some(close.y + 1),
            "the close face starts one pixel down"
        );
        assert_eq!(
            bottom,
            Some(close.y + 12),
            "the red close face reaches the measured orange row"
        );

        // Hot draws the full cell face; pressed deepens it.
        h.pointer_move(center(min));
        let hot = h.render();
        let hot_caption = hot.pixel((min.x - 2) as u32, (min.y + 2) as u32);
        assert_ne!(
            hot.pixel((min.x + 2) as u32, (min.y + 2) as u32),
            hot_caption,
            "the hot minimize button has a face"
        );
        h.pointer_down();
        let pressed = h.render();
        assert_ne!(
            pressed.pixel((min.x + 2) as u32, (min.y + 2) as u32),
            hot.pixel((min.x + 2) as u32, (min.y + 2) as u32),
            "the pressed minimize button is darker than hot"
        );
        h.pointer_up();
    }

    /// The measured close X is 11x9 with 3 px strokes; its white/gray core is 37 pixels
    /// in every state (41/42/43/48). The rendered glyph must stay within 10% of that.
    #[test]
    fn vista_close_glyph_core_matches_the_measured_count() {
        let (mut h, form) = frames::<VistaFrame>(1);
        let outer = h.form_rect(form).expect("the form's outer rect");
        let metrics = *h.ui().theme().expect("theme").metrics();
        let close = caption_button_cell(outer, &metrics, 2);
        let image = h.render();
        let mut core = 0;
        for y in (close.y + 3)..(close.y + 12) {
            for x in (close.x + 8)..(close.x + 19) {
                let [r, g, b, _] = image.pixel(x as u32, y as u32);
                let (lo, hi) = (
                    *[r, g, b].iter().min().unwrap(),
                    *[r, g, b].iter().max().unwrap(),
                );
                if lo > 200 && hi - lo <= 8 {
                    core += 1;
                }
            }
        }
        let measured = 37i32;
        assert!(
            (core - measured).abs() * 10 <= measured,
            "the close glyph core is {core} pixels, measured {measured}"
        );
    }

    fn glyph_bounds(image: &bevel::testing::Screenshot, cell: Rect, background_x: i32) -> Rect {
        let mut min_x = i32::MAX;
        let mut min_y = i32::MAX;
        let mut max_x = i32::MIN;
        let mut max_y = i32::MIN;
        for y in cell.y..cell.bottom() {
            let background = image.pixel(background_x as u32, y as u32);
            for x in cell.x..cell.right() {
                if image.pixel(x as u32, y as u32) != background {
                    min_x = min_x.min(x);
                    min_y = min_y.min(y);
                    max_x = max_x.max(x);
                    max_y = max_y.max(y);
                }
            }
        }
        Rect::new(
            min_x - cell.x,
            min_y - cell.y,
            max_x - min_x + 1,
            max_y - min_y + 1,
        )
    }

    #[test]
    fn vista_caption_glyphs_scale_by_whole_pixels() {
        let (mut one, form) = frames::<VistaFrame>(1);
        let outer = one.form_rect(form).expect("the form's outer rect");
        let metrics = *one.ui().theme().expect("theme").metrics();
        let min = caption_button_cell(outer, &metrics, 0);
        let one = glyph_bounds(&one.render(), min, 100);

        let (mut two, form) = frames::<VistaFrame>(2);
        let outer = two.form_rect(form).expect("the form's outer rect");
        let min = caption_button_cell(outer, &metrics, 0);
        let min = Rect::new(min.x * 2, min.y * 2, min.width * 2, min.height * 2);
        let two = glyph_bounds(&two.render(), min, 200);
        assert_eq!(
            two,
            Rect::new(one.x * 2, one.y * 2, one.width * 2, one.height * 2)
        );
    }

    #[test]
    fn xp_dialog_frame_joins_its_corners() {
        let (mut h, form) = frames::<XpDialog>(1);
        let outer = h.form_rect(form).expect("the form's outer rect");
        let image = h.render();
        // The fixed frame's 3 px side bands also continue into the bottom corners: the
        // outermost column is still the side border on the first bottom row.
        let side_y = (outer.height - 4) as u32;
        let corner_y = (outer.height - 3) as u32;
        assert_eq!(image.pixel(0, corner_y), image.pixel(0, side_y));
        let x = (outer.width - 1) as u32;
        assert_eq!(image.pixel(x, corner_y), image.pixel(x, side_y));
    }
}
