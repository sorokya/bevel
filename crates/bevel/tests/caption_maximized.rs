//! Maximized XP and Vista captions center the title text and icon in the visible caption.

#![cfg(all(
    not(target_arch = "wasm32"),
    feature = "theme-xp",
    feature = "theme-vista"
))]

use bevel::{Application, Color, Font, FormId, Image, Key, Modifiers, Theme, Ui, testing::Harness};

const VISTA_FONT: &[u8] = include_bytes!("../../../crates/bevel-fonts/fonts/bevel-ui-sans.bvf");
const VISTA_UI_FONT: &[u8] =
    include_bytes!("../../../crates/bevel-fonts/fonts/bevel-vista-sans.bvf");
const XP_FONT: &[u8] = include_bytes!("../../../crates/bevel-fonts/fonts/bevel-xp-sans.bvf");
const CAPTION_FONT: &[u8] =
    include_bytes!("../../../crates/bevel-fonts/fonts/bevel-caption-sans.bvf");
const ICON: [u8; 4] = [0x10, 0xc8, 0x20, 0xff];

fn icon() -> Image {
    Image::from_rgba(16, 16, ICON.repeat(16 * 16)).expect("a 16×16 solid icon")
}

fn register_fonts(ui: &mut Ui<()>) {
    ui.set_theme_font(
        "bevel UI Sans",
        Font::from_bytes(VISTA_FONT).expect("Vista UI strike"),
    );
    ui.set_theme_font(
        "bevel Vista UI Sans",
        Font::from_bytes(VISTA_UI_FONT).expect("Vista UI strike"),
    );
    ui.set_theme_font(
        "bevel XP Sans",
        Font::from_bytes(XP_FONT).expect("XP strike"),
    );
    ui.set_theme_font(
        "bevel Caption Sans",
        Font::from_bytes(CAPTION_FONT).expect("caption strike"),
    );
}

trait CaptionForm {
    fn form_id(&self) -> FormId;
}

macro_rules! caption_app {
    ($name:ident, $theme:expr, $caption:expr) => {
        struct $name {
            form: FormId,
        }
        impl Application for $name {
            type Message = ();
            fn init(ui: &mut Ui<()>) -> Self {
                register_fonts(ui);
                ui.set_theme($theme().expect("theme"));
                let mut scheme = ui.theme().expect("theme").default_scheme().clone();
                scheme.desktop = Color::rgb(0xff00ff);
                ui.set_scheme(scheme);
                let form = ui
                    .form()
                    .caption($caption)
                    .icon(icon())
                    .position(0, 0)
                    .size(300, 200)
                    .id();
                $name { form }
            }
            fn update(&mut self, _: (), _: &mut Ui<()>) {}
        }
        impl CaptionForm for $name {
            fn form_id(&self) -> FormId {
                self.form
            }
        }
    };
}

caption_app!(XpCaption, Theme::try_xp, "EO Studio — A4 Test Project");
caption_app!(XpBlank, Theme::try_xp, "");
caption_app!(
    VistaCaption,
    Theme::try_vista,
    "EO Studio — A4 Test Project"
);
caption_app!(VistaBlank, Theme::try_vista, "");

fn maximize<A: Application>(h: &mut Harness<A>, form: FormId) {
    h.press_key(Key::Space, Modifiers::ALT);
    h.press_key(Key::End, Modifiers::NONE);
    h.press_key(Key::Up, Modifiers::NONE);
    h.press_key(Key::Enter, Modifiers::NONE);
    let _ = h.render();
    assert_eq!(h.form_state(form), Some("maximized"));
}

fn visible_caption_height(theme: &Theme) -> i32 {
    let metrics = theme.metrics();
    if metrics.maximized_caption_height > 0 {
        metrics.maximized_caption_height
    } else {
        metrics.caption_height - (metrics.border_width + 3)
    }
}

fn check_caption<A: Application, B: Application>(
    h: &mut Harness<A>,
    baseline: &mut Harness<B>,
    form: FormId,
    label: &str,
) {
    maximize(h, form);
    let theme = h.ui().theme().expect("theme").clone();
    let visible = visible_caption_height(&theme);
    let image = h.render();
    let reference = baseline.render();
    let width = image.width as i32;
    let mut icon_bounds = (i32::MAX, i32::MAX, -1, -1);
    let mut text_bounds = (i32::MAX, i32::MAX, -1, -1);
    for y in 0..visible {
        for x in 0..width.min(600) {
            let [r, g, b, a] = image.pixel(x as u32, y as u32);
            assert_eq!(a, 255);
            if [r, g, b] == [ICON[0], ICON[1], ICON[2]] {
                icon_bounds.0 = icon_bounds.0.min(x);
                icon_bounds.1 = icon_bounds.1.min(y);
                icon_bounds.2 = icon_bounds.2.max(x);
                icon_bounds.3 = icon_bounds.3.max(y);
            }
            if x > 24 && image.pixel(x as u32, y as u32) != reference.pixel(x as u32, y as u32) {
                text_bounds.0 = text_bounds.0.min(x);
                text_bounds.1 = text_bounds.1.min(y);
                text_bounds.2 = text_bounds.2.max(x);
                text_bounds.3 = text_bounds.3.max(y);
            }
        }
    }
    assert!(
        icon_bounds.2 >= icon_bounds.0,
        "{label}: icon is visible (bounds {icon_bounds:?})"
    );
    let icon_top = icon_bounds.1;
    let icon_bottom_margin = visible - 1 - icon_bounds.3;
    assert!(
        (icon_top - icon_bottom_margin).abs() <= 1,
        "{label}: icon centered in {visible} px caption, got rows {}..={} (top {icon_top}, bottom margin {icon_bottom_margin})",
        icon_bounds.1,
        icon_bounds.3
    );
    assert!(
        text_bounds.3 >= text_bounds.1,
        "{label}: title text is visible (bounds {text_bounds:?})"
    );
    let text_top_margin = text_bounds.1;
    let text_bottom_margin = visible - 1 - text_bounds.3;
    assert!(
        text_bounds.3 < visible - 1,
        "{label}: title is not clipped at row {} of {visible}: rows {}..={}",
        visible - 1,
        text_bounds.1,
        text_bounds.3
    );
    // The ink box includes the descender of "Project" and XP's one-pixel shadow, so
    // the cap-height body sits centered even when the ink box is a few rows asymmetric.
    assert!(
        (text_top_margin - text_bottom_margin).abs() <= 4,
        "{label}: title centered in {visible} px caption, got rows {}..={} (top margin {text_top_margin}, bottom margin {text_bottom_margin})",
        text_bounds.1,
        text_bounds.3
    );
}

#[test]
fn maximized_xp_caption_centers_title_and_icon() {
    let mut h = Harness::<XpCaption>::new(320, 200).expect("a GPU adapter");
    let mut blank = Harness::<XpBlank>::new(320, 200).expect("a GPU adapter");
    let form = h.app().form;
    let blank_form = blank.app().form_id();
    maximize(&mut blank, blank_form);
    check_caption(&mut h, &mut blank, form, "XP Luna Blue");
}

#[test]
fn maximized_vista_caption_centers_title_and_icon() {
    let mut h = Harness::<VistaCaption>::new(320, 200).expect("a GPU adapter");
    let mut blank = Harness::<VistaBlank>::new(320, 200).expect("a GPU adapter");
    let form = h.app().form;
    let blank_form = blank.app().form_id();
    maximize(&mut blank, blank_form);
    check_caption(&mut h, &mut blank, form, "Vista Aero Basic");
}

#[test]
fn maximized_vista_dark_caption_centers_title_and_icon() {
    let mut h = Harness::<VistaCaption>::new(320, 200).expect("a GPU adapter");
    let mut blank = Harness::<VistaBlank>::new(320, 200).expect("a GPU adapter");
    let dark = h
        .ui()
        .theme()
        .expect("theme")
        .scheme("Aero Dark")
        .expect("Aero Dark")
        .clone();
    h.ui().set_scheme(dark.clone());
    blank.ui().set_scheme(dark);
    let form = h.app().form;
    let blank_form = blank.app().form_id();
    maximize(&mut blank, blank_form);
    check_caption(&mut h, &mut blank, form, "Vista Aero Dark");
}
