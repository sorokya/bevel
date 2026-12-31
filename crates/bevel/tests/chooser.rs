//! The chooser-facing API and runtime theme/scheme switching without stale colors.

#![cfg(not(target_arch = "wasm32"))]

#[cfg(any(feature = "theme-xp", feature = "theme-vista"))]
use bevel::Theme;
use bevel::{
    Application, Button, CheckBox, Edit, Font, ListBox, Memo, Menu, MenuItem, MonthCalendar,
    Scheme, ScrollBars, Ui, builtin_themes, testing::Harness,
};

const FONT: &[u8] = include_bytes!("../../../assets/fonts/wine-ms-sans-serif.bvf");
const XP_FONT: &[u8] = include_bytes!("../../../crates/bevel-fonts/fonts/bevel-xp-sans.bvf");
const CAPTION_FONT: &[u8] =
    include_bytes!("../../../crates/bevel-fonts/fonts/bevel-caption-sans.bvf");
const VISTA_FONT: &[u8] = include_bytes!("../../../crates/bevel-fonts/fonts/bevel-ui-sans.bvf");
const VISTA_UI_FONT: &[u8] =
    include_bytes!("../../../crates/bevel-fonts/fonts/bevel-vista-sans.bvf");

fn register_fonts(ui: &mut Ui<()>) {
    ui.set_font(Font::from_bytes(FONT).expect("valid Classic font"));
    for (family, bytes) in [
        ("bevel XP Sans", XP_FONT),
        ("bevel Caption Sans", CAPTION_FONT),
        ("bevel UI Sans", VISTA_FONT),
        ("bevel Vista UI Sans", VISTA_UI_FONT),
    ] {
        ui.set_theme_font(
            family,
            Font::from_bytes(bytes).expect("valid theme font strike"),
        );
    }
}

struct Sheet;

impl Application for Sheet {
    type Message = ();

    fn init(ui: &mut Ui<()>) -> Self {
        register_fonts(ui);
        ui.set_keyboard_cues(bevel::KeyboardCues::Always);
        let mut form = ui
            .form()
            .caption("Switching")
            .position(4, 4)
            .size(340, 280)
            .menu(
                Menu::new()
                    .submenu(
                        "&File",
                        Menu::new()
                            .item(MenuItem::new("&New"))
                            .item(MenuItem::new("&Open"))
                            .separator()
                            .item(MenuItem::new("&Exit")),
                    )
                    .submenu("&Edit", Menu::new().item(MenuItem::new("&Copy"))),
            );
        let mut pixels = vec![0u8; 16 * 16 * 4];
        for (i, chunk) in pixels.as_chunks_mut::<4>().0.iter_mut().enumerate() {
            let x = i % 16;
            let y = i / 16;
            let c = if x == 0 || y == 0 || x == 15 || y == 15 {
                [0xb0, 0xb0, 0xb0, 0xff]
            } else if (x + y) % 2 == 0 {
                [0x40, 0x80, 0xc0, 0xff]
            } else {
                [0xe0, 0xc0, 0x40, 0xff]
            };
            chunk.copy_from_slice(&c);
        }
        let image = bevel::Image::from_rgba(16, 16, pixels).expect("a 16x16 icon");
        form.add(Button::new("With image").image(image).bounds(8, 8, 100, 23));
        form.add(
            CheckBox::new("Checked")
                .checked(true)
                .bounds(8, 36, 110, 17),
        );
        form.add(Edit::new("Edit text").bounds(8, 58, 150, 21));
        form.add(
            ListBox::new()
                .items((0..30).map(|i| format!("Row {i}")))
                .with_selected(2)
                .bounds(8, 86, 150, 80),
        );
        form.add(
            Memo::new("Memo text\nwith two lines")
                .with_scroll_bars(ScrollBars::Both)
                .bounds(168, 8, 160, 58),
        );
        form.add(MonthCalendar::new().bounds(168, 74, 162, 146));
        Sheet
    }

    fn update(&mut self, _message: (), _ui: &mut Ui<()>) {}
}

fn fresh_sheet() -> Harness<Sheet> {
    let mut harness = Harness::<Sheet>::new(360, 320).expect("a GPU adapter");
    harness.render();
    harness
}

#[cfg(any(feature = "theme-xp", feature = "theme-vista"))]
fn loaded_with(theme: Theme) -> Harness<Sheet> {
    let mut harness = Harness::<Sheet>::new(360, 320).expect("a GPU adapter");
    harness.ui().set_theme(theme);
    harness.render();
    harness
}

#[test]
fn classic_dark_is_dark_and_the_light_classic_schemes_are_not() {
    assert!(!Scheme::windows_standard().is_dark());
    assert!(!Scheme::windows_classic().is_dark());
    assert!(Scheme::classic_dark().is_dark());
}

#[test]
fn builtin_themes_list_their_names_and_schemes() {
    let themes = builtin_themes();
    let names: Vec<&str> = themes.iter().map(|theme| theme.name()).collect();
    let expected = [
        "Classic",
        #[cfg(feature = "theme-xp")]
        "XP",
        #[cfg(feature = "theme-vista")]
        "Vista",
    ];
    assert_eq!(names, expected);

    for builtin in &themes {
        let theme = builtin.load().expect("the built-in theme loads");
        assert!(!theme.name().is_empty());
        let schemes: Vec<&Scheme> = theme.schemes().collect();
        assert!(!schemes.is_empty());
        for scheme in schemes {
            let should_be_dark = scheme.name.ends_with("Dark");
            assert_eq!(
                scheme.is_dark(),
                should_be_dark,
                "{} scheme {:?}",
                builtin.name(),
                scheme.name
            );
        }
    }
}

#[test]
fn classic_light_dark_light_matches_a_fresh_start() {
    let mut baseline = fresh_sheet();
    let mut h = fresh_sheet();
    let light = h.render();
    h.ui().set_scheme(Scheme::classic_dark());
    let dark = h.render();
    assert_ne!(dark, light, "Classic Dark must repaint every widget");
    h.ui().set_scheme(Scheme::windows_standard());
    assert_eq!(
        h.render(),
        baseline.render(),
        "switching Classic light -> dark -> light leaves no stale colors"
    );
}

#[cfg(feature = "theme-xp")]
#[test]
fn xp_light_dark_light_matches_a_fresh_start() {
    let theme = Theme::try_xp().expect("the XP theme");
    let mut baseline = loaded_with(theme.clone());
    let mut h = loaded_with(theme.clone());
    let light = h.render();
    let dark = h
        .ui()
        .theme()
        .and_then(|theme| theme.scheme("Luna Dark"))
        .cloned()
        .expect("Luna Dark");
    h.ui().set_scheme(dark);
    let dark_frame = h.render();
    assert_ne!(dark_frame, light, "Luna Dark must recolor the atlas");
    let blue = h
        .ui()
        .theme()
        .and_then(|theme| theme.scheme("Luna Blue"))
        .cloned()
        .expect("Luna Blue");
    h.ui().set_scheme(blue);
    assert_eq!(
        h.render(),
        baseline.render(),
        "switching XP light -> dark -> light leaves no stale colors"
    );

    // Returning from a dark data theme to Classic (and then back) is a fresh frame too.
    let luna_dark = h
        .ui()
        .theme()
        .and_then(|theme| theme.scheme("Luna Dark"))
        .cloned()
        .expect("Luna Dark");
    h.ui().set_scheme(luna_dark);
    h.render();
    let mut fresh_classic = fresh_sheet();
    h.ui().set_theme(Theme::classic());
    assert_eq!(h.render(), fresh_classic.render());
    h.ui().set_theme(theme);
    assert_eq!(h.render(), baseline.render());
}

#[cfg(feature = "theme-vista")]
#[test]
fn vista_light_dark_light_matches_a_fresh_start() {
    let theme = Theme::try_vista().expect("the Vista theme");
    let mut baseline = loaded_with(theme.clone());
    let mut h = loaded_with(theme.clone());
    let light = h.render();
    let dark = h
        .ui()
        .theme()
        .and_then(|theme| theme.scheme("Aero Dark"))
        .cloned()
        .expect("Aero Dark");
    h.ui().set_scheme(dark);
    let dark_frame = h.render();
    assert_ne!(dark_frame, light, "Aero Dark must recolor the atlas");
    let basic = h
        .ui()
        .theme()
        .and_then(|theme| theme.scheme("Aero Basic"))
        .cloned()
        .expect("Aero Basic");
    h.ui().set_scheme(basic);
    assert_eq!(
        h.render(),
        baseline.render(),
        "switching Vista light -> dark -> light leaves no stale colors"
    );
}
