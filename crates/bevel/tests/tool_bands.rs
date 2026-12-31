//! Toolbar bands: drag/reorder across rows, overflow, hiding buttons, floating, layout
//! persistence and the two-tab Customize dialog.

#![cfg(not(target_arch = "wasm32"))]

use bevel::{
    Align, Application, CommandBarStyle, Font, Handle, Image, ImageList, Key, Modifiers, Point,
    Rect, Role, ToolBand, ToolBandCommand, ToolBandCustomize, ToolBandCustomizeResult, ToolBar,
    ToolButton, Ui, testing::Harness,
};

const FONT: &[u8] = include_bytes!("../../../assets/fonts/wine-ms-sans-serif.bvf");

#[derive(Debug, Clone, PartialEq)]
enum Msg {
    Changed,
    Customize,
    Customized(ToolBandCustomizeResult),
    Clicked(&'static str),
}

struct Bands {
    form: bevel::FormId,
    host: Handle<ToolBand<Msg>>,
    one: Handle<ToolBar<Msg>>,
    two: Handle<ToolBar<Msg>>,
    three: Handle<ToolBar<Msg>>,
    events: Vec<Msg>,
}

fn images() -> ImageList {
    let mut list = ImageList::new(16, 16);
    for (body, mark) in [
        (bevel::Color::rgb(0xffffff), bevel::Color::rgb(0x0a246a)),
        (bevel::Color::rgb(0xfff1a8), bevel::Color::rgb(0x8a6d00)),
        (bevel::Color::rgb(0xcfe0ff), bevel::Color::rgb(0x0046a8)),
        (bevel::Color::rgb(0xd8f0d0), bevel::Color::rgb(0x006000)),
    ] {
        let mut rgba = vec![0u8; 16 * 16 * 4];
        for y in 2..14 {
            for x in 2..14 {
                let edge = x == 2 || y == 2 || x == 13 || y == 13;
                let pixel = if edge || (x + y) % 5 == 0 { mark } else { body };
                let i = ((y * 16 + x) * 4) as usize;
                rgba[i..i + 4].copy_from_slice(&[pixel.r, pixel.g, pixel.b, 0xff]);
            }
        }
        list.add(&Image::from_rgba(16, 16, rgba).expect("a 16×16 image"));
    }
    list
}

fn band(id: &'static str, title: &'static str, images: &ImageList) -> ToolBar<Msg> {
    let mut bar = ToolBar::new()
        .band(id, title)
        .band_row(0)
        .flat(true)
        .with_images(images.clone())
        .button(ToolButton::new("A").image(0).on_click(Msg::Clicked("A")))
        .button(ToolButton::new("B").image(1).on_click(Msg::Clicked("B")))
        .button(ToolButton::new("C").image(2).on_click(Msg::Clicked("C")))
        .button(ToolButton::new("D").image(3).on_click(Msg::Clicked("D")));
    if id == "three" {
        bar = bar.button(ToolButton::new("E").image(0).on_click(Msg::Clicked("E")));
    }
    bar
}

impl Application for Bands {
    type Message = Msg;

    fn init(ui: &mut Ui<Msg>) -> Self {
        ui.set_font(Font::from_bytes(FONT).expect("the bundled font is valid"));
        ui.set_command_bar_style(CommandBarStyle::Flat);
        let images = images();
        ui.set_menu_images(images.clone());
        let mut form = ui.form().caption("Bands").position(0, 0).size(640, 220);
        let host = form.add(
            ToolBand::new()
                .align(Align::Top)
                .images(images.clone())
                .on_layout_change(Msg::Changed)
                .on_customize(Msg::Customize)
                .command(
                    ToolBandCommand::new("command-a", "Command A", "Edit").image(1),
                    || ToolButton::new("Added").on_click(Msg::Clicked("Added")),
                )
                .command(
                    ToolBandCommand::new("command-b", "Command B", "View").image(2),
                    || ToolButton::new("Other").on_click(Msg::Clicked("Other")),
                ),
        );
        let one = form.add_to(host, band("one", "One", &images));
        let two = form.add_to(host, band("two", "Two", &images));
        let three = form.add_to(host, band("three", "Three", &images));
        let form = form.id();
        Self {
            form,
            host,
            one,
            two,
            three,
            events: Vec::new(),
        }
    }

    fn update(&mut self, message: Msg, ui: &mut Ui<Msg>) {
        if let Msg::Customized(result) = &message {
            ui.apply_tool_band_customization(self.host, result.clone());
        }
        if message == Msg::Customize {
            ui.customize_tool_band(self.form, self.host, Msg::Customized);
        }
        self.events.push(message);
    }
}

struct Narrow {
    host: Handle<ToolBand<Msg>>,
    bar: Handle<ToolBar<Msg>>,
}

impl Application for Narrow {
    type Message = Msg;

    fn init(ui: &mut Ui<Msg>) -> Self {
        ui.set_font(Font::from_bytes(FONT).expect("the bundled font is valid"));
        ui.set_command_bar_style(CommandBarStyle::Flat);
        let images = images();
        ui.set_menu_images(images.clone());
        let mut form = ui.form().caption("Narrow").position(0, 0).size(170, 150);
        let host = form.add(
            ToolBand::new()
                .align(Align::Top)
                .images(images.clone())
                .on_layout_change(Msg::Changed),
        );
        let bar = form.add_to(
            host,
            ToolBar::new()
                .band("narrow", "Narrow")
                .flat(true)
                .with_images(images)
                .button(
                    ToolButton::new("One")
                        .image(0)
                        .on_click(Msg::Clicked("One")),
                )
                .button(
                    ToolButton::new("Two")
                        .image(1)
                        .on_click(Msg::Clicked("Two")),
                )
                .button(
                    ToolButton::new("Three")
                        .image(2)
                        .on_click(Msg::Clicked("Three")),
                )
                .button(
                    ToolButton::new("Four")
                        .image(3)
                        .on_click(Msg::Clicked("Four")),
                )
                .button(
                    ToolButton::new("Five")
                        .image(0)
                        .on_click(Msg::Clicked("Five")),
                )
                .button(
                    ToolButton::new("Six")
                        .image(1)
                        .on_click(Msg::Clicked("Six")),
                )
                .button(
                    ToolButton::new("Seven")
                        .image(2)
                        .on_click(Msg::Clicked("Seven")),
                )
                .button(
                    ToolButton::new("Eight")
                        .image(3)
                        .on_click(Msg::Clicked("Eight")),
                ),
        );
        Self { host, bar }
    }

    fn update(&mut self, _message: Msg, _ui: &mut Ui<Msg>) {}
}

fn harness() -> Harness<Bands> {
    Harness::new(700, 380).expect("a GPU adapter")
}

fn narrow() -> Harness<Narrow> {
    Harness::new(200, 180).expect("a GPU adapter")
}

fn grip(h: &mut Harness<Bands>, bar: Handle<ToolBar<Msg>>) -> Point {
    let rect = h.widget_rect(bar).expect("the band is laid out");
    Point::new(rect.x + 3, rect.y + 10)
}

fn band_rect(h: &mut Harness<Bands>, bar: Handle<ToolBar<Msg>>) -> Rect {
    h.widget_rect(bar).expect("the band is laid out")
}

#[test]
fn an_initial_band_row_is_one_row() {
    let mut h = harness();
    let host = h.app().host;
    assert_eq!(h.ui()[host].row_count(), 1);
    assert_eq!(h.ui()[host].band_ids(), vec!["one", "two", "three"]);
    let one = h.app().one;
    assert_eq!(
        h.ui()[one]
            .grip_accessibility()
            .expect("a band has a grip node")
            .role,
        Role::ToolBarGrip
    );
}

#[test]
fn dragging_a_gripper_moves_a_band_to_a_new_row() {
    let mut h = harness();
    let three = h.app().three;
    let host = h.app().host;
    let from = grip(&mut h, three);
    let host_rect = h.widget_rect(host).expect("the host is laid out");
    h.drag(from, Point::new(from.x, host_rect.bottom() + 6));
    assert_eq!(h.ui()[host].row_count(), 2);
    let layout = h.ui().tool_band_layout(host).expect("a layout");
    assert_eq!(layout.band("three").expect("three").row, 1);
    assert!(h.app().events.contains(&Msg::Changed));
}

#[test]
fn dragging_across_rows_reorders_within_the_target_row() {
    let mut h = harness();
    let (three, two) = (h.app().three, h.app().two);
    let from = grip(&mut h, three);
    let two_rect = band_rect(&mut h, two);
    // Drop Three left of Two: it joins row 0 before Two.
    h.drag(from, Point::new(two_rect.x + 2, two_rect.y + 8));
    let host = h.app().host;
    let layout = h.ui().tool_band_layout(host).expect("a layout");
    let ids: Vec<i32> = layout.bands.iter().map(|band| band.offset).collect();
    assert_eq!(layout.band("three").expect("three").row, 0);
    assert!(ids.iter().all(|offset| *offset < 3));
    assert!(layout.band("three").expect("three").offset < layout.band("two").expect("two").offset);
}

#[test]
fn right_clicking_a_band_lists_the_bands_and_hides_one() {
    let mut h = harness();
    let (one, host) = (h.app().one, h.app().host);
    let rect = band_rect(&mut h, one);
    h.right_click(Point::new(rect.x + 20, rect.y + 10));
    h.press_key(Key::Down, Modifiers::NONE);
    h.press_key(Key::Enter, Modifiers::NONE);
    assert_eq!(h.ui()[host].is_band_visible("one"), Some(false));
}

#[test]
fn the_chevron_appears_only_when_the_band_is_narrow() {
    let mut h = narrow();
    let bar = h.app().bar;
    let host = h.app().host;
    let width = h.widget_rect(bar).expect("the band is laid out").width;
    assert!(h.ui()[bar].overflows_at(width));
    let (font, style, metrics) = {
        let ui = h.ui();
        (
            ui.font_for(bevel::TextRole::Ui).cloned(),
            ui.text_style(bevel::TextRole::Ui),
            ui.theme_metrics(),
        )
    };
    let chevron = h.ui()[bar]
        .chevron_rect_at(width, font.as_ref(), style, &metrics, CommandBarStyle::Flat)
        .expect("the narrow band has a chevron");
    assert_eq!(chevron.width, 13);
    let hidden =
        h.ui()[bar].hidden_buttons_at(width, font.as_ref(), style, &metrics, CommandBarStyle::Flat);
    assert!(!hidden.is_empty());
    assert!(h.widget_rect(host).is_some());
}

#[test]
fn a_hidden_button_stays_hidden_programmatically() {
    let mut h = harness();
    let one = h.app().one;
    h.ui().set_band_button_visible(one, 1, false);
    assert!(!h.ui()[one].is_button_visible(1));
    h.ui().set_band_button_visible(one, 1, true);
    assert!(h.ui()[one].is_button_visible(1));
}

#[test]
fn dragging_a_band_off_the_host_floats_it_and_double_clicking_the_caption_docks_it() {
    let mut h = harness();
    let two = h.app().two;
    let host = h.app().host;
    let from = grip(&mut h, two);
    let host_rect = h.widget_rect(host).expect("the host is laid out");
    h.drag(from, Point::new(from.x + 120, host_rect.bottom() + 60));
    let form = h
        .ui()
        .floating_band_form(two)
        .expect("the band floats in a tool window");
    assert!(h.ui()[host].is_band_floating("two").unwrap_or(false));
    let form_rect = h.form_rect(form).expect("the tool window is placed");
    let caption = Point::new(form_rect.x + form_rect.width / 2, form_rect.y + 8);
    h.pointer_move(caption);
    h.pointer_down();
    h.pointer_up();
    h.pointer_down();
    h.pointer_up();
    assert!(h.ui().floating_band_form(two).is_none());
    assert!(!h.ui()[host].is_band_floating("two").unwrap_or(true));
}

#[test]
fn a_band_layout_round_trips_and_reset_restores_the_first_arrangement() {
    let mut h = harness();
    let host = h.app().host;
    let before = h.ui().tool_band_layout(host).expect("a layout");
    let text = before.save();
    assert_eq!(
        bevel::ToolBandLayout::load(&text).expect("the RON loads"),
        before
    );
    let mut moved = before.clone();
    moved.bands[0].row = 3;
    moved.bands[0].offset = 12;
    h.ui().apply_tool_band_layout(host, &moved);
    assert_eq!(
        h.ui()
            .tool_band_layout(host)
            .expect("a layout")
            .band("one")
            .expect("one")
            .row,
        3
    );
    h.ui().reset_tool_band_layout(host);
    assert_eq!(
        h.ui()
            .tool_band_layout(host)
            .expect("a layout")
            .band("one")
            .expect("one")
            .row,
        0
    );
}

#[test]
fn customize_can_add_a_command_to_a_band() {
    let mut h = harness();
    let (form, host, one) = (h.app().form, h.app().host, h.app().one);
    let before = h.ui()[one].button_count();
    h.ui().customize_tool_band(form, host, Msg::Customized);
    let dialog = h.widgets::<ToolBandCustomize<Msg>>()[0];
    h.ui()[dialog].set_selected_index(1);
    h.ui()[dialog].set_selected_category(0);
    h.ui()[dialog].set_selected_command(0);
    h.ui()[dialog].set_selected_band(0);
    h.ui()[dialog].add_selected_command();
    // Give the new modal form its initial focus/layout.
    h.pointer_move(Point::new(5, 5));
    h.press_key(Key::Enter, Modifiers::NONE);
    assert!(h.app().events.iter().any(|message| matches!(
        message,
        Msg::Customized(result) if result.additions == vec![("one".into(), "command-a".into())]
    )));
    assert_eq!(h.ui()[one].button_count(), before + 1);
    assert_eq!(
        h.ui()[one].band_caption(),
        Some("One"),
        "the dialog closes and the app applies the result"
    );
}

#[test]
fn snapshot_two_rows() {
    let mut h = harness();
    let three = h.app().three;
    let from = grip(&mut h, three);
    let host = h.app().host;
    let host_rect = h.widget_rect(host).expect("the host is laid out");
    h.drag(from, Point::new(from.x, host_rect.bottom() + 6));
    h.assert_snapshot("tool_band_two_rows");
}

#[test]
fn snapshot_floating_band() {
    let mut h = harness();
    let two = h.app().two;
    let from = grip(&mut h, two);
    let host = h.app().host;
    let host_rect = h.widget_rect(host).expect("the host is laid out");
    h.drag(from, Point::new(from.x + 120, host_rect.bottom() + 60));
    h.assert_snapshot("tool_band_floating");
}

#[test]
fn snapshot_chevron_popup_classic() {
    let mut h = narrow();
    let bar = h.app().bar;
    let rect = h.widget_rect(bar).expect("the band is laid out");
    let (font, style, metrics) = {
        let ui = h.ui();
        (
            ui.font_for(bevel::TextRole::Ui).cloned(),
            ui.text_style(bevel::TextRole::Ui),
            ui.theme_metrics(),
        )
    };
    let chevron = h.ui()[bar]
        .chevron_rect_at(
            rect.width,
            font.as_ref(),
            style,
            &metrics,
            CommandBarStyle::Flat,
        )
        .expect("the narrow band has a chevron");
    let point = Point::new(rect.x + chevron.x + 6, rect.y + chevron.y + 8);
    h.click(point);
    h.assert_snapshot("tool_band_chevron");
}

#[cfg(feature = "theme-xp")]
#[test]
fn snapshot_chevron_popup_xp() {
    let mut h = narrow();
    let theme = bevel::Theme::try_xp().expect("the XP theme loads");
    h.ui().set_theme(theme);
    let bar = h.app().bar;
    let rect = h.widget_rect(bar).expect("the band is laid out");
    let (font, style, metrics, command_bar) = {
        let ui = h.ui();
        (
            ui.font_for(bevel::TextRole::Ui).cloned(),
            ui.text_style(bevel::TextRole::Ui),
            ui.theme_metrics(),
            ui.command_bar_style(),
        )
    };
    let chevron = h.ui()[bar]
        .chevron_rect_at(rect.width, font.as_ref(), style, &metrics, command_bar)
        .expect("the narrow band has a chevron");
    let point = Point::new(rect.x + chevron.x + 6, rect.y + chevron.y + 8);
    h.click(point);
    h.assert_snapshot("tool_band_chevron_xp");
}

#[test]
fn snapshot_customize_toolbars_and_commands() {
    let mut h = harness();
    let (form, host) = (h.app().form, h.app().host);
    h.ui().customize_tool_band(form, host, Msg::Customized);
    h.assert_snapshot("tool_band_customize_toolbars");
    let dialog = h.widgets::<ToolBandCustomize<Msg>>()[0];
    h.ui()[dialog].set_selected_index(1);
    h.ui()[dialog].set_selected_category(0);
    h.ui()[dialog].set_selected_command(0);
    h.assert_snapshot("tool_band_customize_commands");
}
