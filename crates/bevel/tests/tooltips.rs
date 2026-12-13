//! Tooltips: Win32 timing, placement, dismissal, look in every theme and the toolbar-button
//! hints the examples use (M6).

#![cfg(not(target_arch = "wasm32"))]

use std::time::Duration;

#[cfg(all(feature = "theme-xp", feature = "theme-vista"))]
use bevel::Theme;

use bevel::{
    Application, Font, Handle, Label, Menu, MenuItem, Point, ToolBar, ToolButton, TooltipOptions,
    Ui,
    testing::{Harness, Image},
};

const FONT: &[u8] = include_bytes!("../../../assets/fonts/wine-ms-sans-serif.bvf");
#[cfg(all(feature = "theme-xp", feature = "theme-vista"))]
const XP_FONT: &[u8] = include_bytes!("../../../assets/fonts/bevel-xp-sans.bvf");
#[cfg(all(feature = "theme-xp", feature = "theme-vista"))]
const CAPTION_FONT: &[u8] = include_bytes!("../../../assets/fonts/bevel-caption-sans.bvf");
#[cfg(all(feature = "theme-xp", feature = "theme-vista"))]
const VISTA_FONT: &[u8] = include_bytes!("../../../assets/fonts/bevel-ui-sans.bvf");
#[cfg(all(feature = "theme-xp", feature = "theme-vista"))]
const VISTA_UI_FONT: &[u8] = include_bytes!("../../../assets/fonts/bevel-vista-sans.bvf");

#[derive(Clone, PartialEq)]
enum Msg {
    Back,
}

struct Tooltips {
    toolbar: Handle<ToolBar<Msg>>,
    hint: Handle<Label>,
    corner: Handle<Label>,
}

impl Application for Tooltips {
    type Message = Msg;

    fn init(ui: &mut Ui<Msg>) -> Self {
        ui.set_font(Font::from_bytes(FONT).expect("valid Classic font"));
        let mut form = ui.form().caption("Tooltips").position(0, 0).size(400, 300);
        let toolbar = form.add(
            ToolBar::new()
                .button(ToolButton::new("Back").on_click(|| Msg::Back))
                .button(ToolButton::new("Forward"))
                .button(ToolButton::new("Cut"))
                .button(ToolButton::drop_down(
                    "Views",
                    Menu::new().item(MenuItem::new("&List")),
                )),
        );
        let hint = form.add(
            Label::new("A hint")
                .hint("Saves the active document")
                .bounds(20, 60, 100, 13),
        );
        let corner = form.add(
            Label::new("Corner")
                .hint("Corner hint")
                .bounds(330, 260, 50, 13),
        );
        Tooltips {
            toolbar,
            hint,
            corner,
        }
    }

    fn update(&mut self, _message: Msg, _ui: &mut Ui<Msg>) {}
}

fn harness() -> Harness<Tooltips> {
    Harness::new(400, 300).expect("a GPU adapter")
}

#[cfg(all(feature = "theme-xp", feature = "theme-vista"))]
fn register_theme_fonts(h: &mut Harness<Tooltips>, theme: &Theme) {
    h.ui().set_theme(theme.clone());
    for (family, bytes) in [
        ("bevel XP Sans", XP_FONT),
        ("bevel Caption Sans", CAPTION_FONT),
        ("bevel UI Sans", VISTA_FONT),
        ("bevel Vista UI Sans", VISTA_UI_FONT),
    ] {
        h.ui()
            .set_theme_font(family, Font::from_bytes(bytes).expect("valid theme font"));
    }
}

fn point(h: &Harness<Tooltips>, helper: impl Fn(&Tooltips) -> Handle<Label>) -> Point {
    let rect = h.widget_rect(helper(h.app())).expect("the label is shown");
    Point::new(rect.x + rect.width / 2, rect.y + rect.height / 2)
}

fn button_point(h: &Harness<Tooltips>, index: i32) -> Point {
    let rect = h
        .widget_rect(h.app().toolbar)
        .expect("the toolbar is shown");
    Point::new(rect.x + 11 + index * 23, rect.y + 15)
}

fn show(h: &mut Harness<Tooltips>, at: Point) {
    h.pointer_move(at);
    h.run_timers_after(Duration::from_millis(500));
}

/// The tooltip's rectangle in a rendered image, found by its Classic info background.
fn info_rect(image: &Image) -> (u32, u32, u32, u32) {
    let background = [255, 255, 225, 255];
    let (mut x0, mut y0, mut x1, mut y1) = (u32::MAX, u32::MAX, 0, 0);
    for y in 0..image.height {
        for x in 0..image.width {
            if image.pixel(x, y) == background {
                x0 = x0.min(x);
                y0 = y0.min(y);
                x1 = x1.max(x);
                y1 = y1.max(y);
            }
        }
    }
    (x0, y0, x1, y1)
}

#[test]
fn the_defaults_are_the_win32_ttm_times() {
    let mut h = harness();
    let options = h.ui().tooltip_options();
    assert_eq!(options.initial, Duration::from_millis(500));
    assert_eq!(options.reshow, Duration::from_millis(100));
    assert_eq!(options.autopop, Duration::from_millis(5000));
    assert_eq!(options.max_width, 0);
    assert!(h.ui().tooltips_enabled());
}

#[test]
fn initial_delay_autopop_and_reshow_use_simulated_time() {
    let mut h = harness();
    h.ui().set_tooltip_options(TooltipOptions {
        initial: Duration::from_millis(100),
        reshow: Duration::from_millis(20),
        autopop: Duration::from_millis(500),
        max_width: 0,
    });
    let first = button_point(&h, 0);
    let second = button_point(&h, 1);
    h.pointer_move(first);
    assert_eq!(h.ui().tooltip_text(), Some("Back"));
    assert!(
        !h.ui().has_tooltip(),
        "nothing shows before the initial delay"
    );
    h.run_timers_after(Duration::from_millis(50));
    assert!(!h.ui().has_tooltip());
    h.run_timers_after(Duration::from_millis(150));
    assert!(h.ui().has_tooltip(), "500 ms is Win32's initial default");

    // Moving to another tooled widget hides the current tooltip and reshows after a fifth of
    // the initial delay.
    h.pointer_move(second);
    assert!(!h.ui().has_tooltip());
    assert_eq!(h.ui().tooltip_text(), Some("Forward"));
    h.run_timers_after(Duration::from_millis(5));
    assert!(!h.ui().has_tooltip());
    h.run_timers_after(Duration::from_millis(50));
    assert!(h.ui().has_tooltip());

    // Autopop: ten times the initial delay.
    h.run_timers_after(Duration::from_millis(300));
    assert!(h.ui().has_tooltip());
    h.run_timers_after(Duration::from_millis(800));
    assert!(!h.ui().has_tooltip());
    // It stays quiet while the pointer rests on the same widget.
    h.run_timers_after(Duration::from_secs(30));
    assert!(!h.ui().has_tooltip());
}

#[test]
fn pressing_typing_wheeling_and_leaving_hide_the_tooltip() {
    let mut h = harness();
    for hide in 0..4 {
        let at = point(&h, |app| app.hint);
        show(&mut h, at);
        assert!(h.ui().has_tooltip(), "case {hide}");
        match hide {
            0 => {
                h.pointer_down();
                h.pointer_up();
            }
            1 => h.press_key(bevel::Key::Escape, bevel::Modifiers::NONE),
            2 => h.wheel(at, 1),
            _ => h.pointer_move(Point::new(390, 290)),
        }
        assert!(!h.ui().has_tooltip(), "case {hide}");
        assert_eq!(h.ui().tooltip_text(), None, "case {hide}");
    }
}

#[test]
fn a_menu_suppresses_tooltips() {
    let mut h = harness();
    let toolbar = h
        .widget_rect(h.app().toolbar)
        .expect("the toolbar is shown");
    // The arrow part of the drop-down button opens its menu.
    h.click(Point::new(toolbar.x + 96, toolbar.y + 15));
    assert!(h.ui().popup_count() > 0, "the drop-down menu opened");
    h.pointer_move(button_point(&h, 0));
    assert_eq!(h.ui().tooltip_text(), None);
    assert!(!h.ui().has_tooltip());
    h.press_key(bevel::Key::Escape, bevel::Modifiers::NONE);
}

#[test]
fn the_tooltip_is_below_right_of_the_pointer_and_stays_on_screen() {
    let mut h = harness();
    let at = point(&h, |app| app.hint);
    show(&mut h, at);
    assert!(h.ui().has_tooltip());
    let image = h.render();
    let (x0, y0, x1, y1) = info_rect(&image);
    assert!(x1 > x0 && y1 > y0, "the tooltip is drawn");
    assert!(x0 as i32 >= at.x, "{x0} is right of {}", at.x);
    assert!(y0 as i32 >= at.y + 16, "{y0} is below {}", at.y);
    assert!(x1 < image.width && y1 < image.height);

    // Near the bottom-right corner it slides up and left instead of falling off the desktop.
    let corner = point(&h, |app| app.corner);
    h.pointer_move(corner);
    h.run_timers_after(Duration::from_millis(500));
    let image = h.render();
    let (x0, y0, x1, y1) = info_rect(&image);
    assert!(x1 > x0 && y1 > y0, "the corner tooltip is drawn");
    assert!(
        x1 < image.width && y1 < image.height,
        "the tooltip stays inside the desktop: {x0},{y0}..{x1},{y1}"
    );
}

#[test]
fn newlines_and_a_max_width_make_several_lines() {
    let mut h = harness();
    let at = point(&h, |app| app.hint);
    let hint = h.app().hint;
    h.ui()[hint].set_hint("A long hint that wraps");
    let options = h.ui().tooltip_options();
    h.ui().set_tooltip_options(TooltipOptions {
        initial: Duration::ZERO,
        max_width: 70,
        ..options
    });
    show(&mut h, at);
    assert!(h.ui().has_tooltip());
    let image = h.render();
    let (x0, y0, x1, y1) = info_rect(&image);
    assert!(x1 - x0 <= 70 + 12, "wrapped to the max width");
    assert!(y1 - y0 > 20, "two or more lines");
}

#[test]
fn the_hint_is_the_accessible_description() {
    let h = harness();
    let label = h.accessible(h.app().hint).expect("the label is shown");
    assert_eq!(
        label.description.as_deref(),
        Some("Saves the active document")
    );
}

#[cfg(all(feature = "theme-xp", feature = "theme-vista"))]
#[test]
fn snapshots_of_a_shown_tooltip_in_every_theme() {
    for (name, theme) in [
        ("classic", None),
        ("xp", Some(Theme::xp().expect("the XP theme"))),
        ("vista", Some(Theme::vista().expect("the Vista theme"))),
    ] {
        let mut h = harness();
        if let Some(theme) = theme {
            register_theme_fonts(&mut h, &theme);
        }
        let options = h.ui().tooltip_options();
        h.ui().set_tooltip_options(TooltipOptions {
            initial: Duration::ZERO,
            ..options
        });
        let at = point(&h, |app| app.hint);
        show(&mut h, at);
        assert!(h.ui().has_tooltip(), "{name}");
        h.assert_snapshot(&format!("tooltip_{name}"));
    }
}

#[test]
fn snapshot_of_a_tooltip_at_2x() {
    let mut h = Harness::<Tooltips>::with_scale(400, 300, 2).expect("a GPU adapter");
    let options = h.ui().tooltip_options();
    h.ui().set_tooltip_options(TooltipOptions {
        initial: Duration::ZERO,
        ..options
    });
    let at = point(&h, |app| app.hint);
    show(&mut h, at);
    assert!(h.ui().has_tooltip());
    h.assert_snapshot("tooltip_2x");
}
