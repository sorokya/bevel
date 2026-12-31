//! Compact track bars must show the whole themed thumb, not a clipped middle slice.

#![cfg(all(
    not(target_arch = "wasm32"),
    feature = "theme-xp",
    feature = "theme-vista"
))]

use bevel::{Application, Font, Handle, Theme, TrackBar, Ui, testing::Harness};

const VISTA_FONT: &[u8] = include_bytes!("../../../crates/bevel-fonts/fonts/bevel-ui-sans.bvf");
const VISTA_UI_FONT: &[u8] =
    include_bytes!("../../../crates/bevel-fonts/fonts/bevel-vista-sans.bvf");
const XP_FONT: &[u8] = include_bytes!("../../../crates/bevel-fonts/fonts/bevel-xp-sans.bvf");
const CAPTION_FONT: &[u8] =
    include_bytes!("../../../crates/bevel-fonts/fonts/bevel-caption-sans.bvf");

fn register(ui: &mut Ui<()>) {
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

macro_rules! tb_app {
    ($name:ident, $theme:expr, $scheme:expr) => {
        struct $name {
            track: Handle<TrackBar<()>>,
        }
        impl Application for $name {
            type Message = ();
            fn init(ui: &mut Ui<()>) -> Self {
                register(ui);
                let theme: Theme = $theme().expect("theme");
                let scheme = $scheme.map(|name: &str| theme.scheme(name).expect("scheme").clone());
                ui.set_theme(theme);
                if let Some(scheme) = scheme {
                    ui.set_scheme(scheme);
                }
                let mut form = ui.form().caption("Sliders").position(4, 4).size(140, 70);
                let track = form.add(
                    TrackBar::horizontal()
                        .compact()
                        .with_range(10, 100)
                        .with_position(35)
                        .bounds(10, 10, 48, 16),
                );
                $name { track }
            }
            fn update(&mut self, _: (), _: &mut Ui<()>) {}
        }
    };
}

tb_app!(XpBlue, Theme::try_xp, None::<&str>);
tb_app!(XpDark, Theme::try_xp, Some("Luna Dark"));
tb_app!(VistaBasic, Theme::try_vista, None::<&str>);
tb_app!(VistaDark, Theme::try_vista, Some("Aero Dark"));

fn check_whole_thumb<A: Application<Message = ()>>(
    h: &mut Harness<A>,
    track: Handle<TrackBar<()>>,
    label: &str,
) {
    let rect = h.widget_rect(track).expect("track bar visible");
    let image = h.render();
    let face = h.ui().scheme().button_face;
    let face_px = [face.r, face.g, face.b, 255];
    // 48 px bar, 5 px insets, 11 px thumb, travel 27; position 35 of 10..100 -> 13.
    let thumb_x = rect.x + 13;
    let thumb_y = rect.y + 1;
    let near_face = |pixel: [u8; 4]| -> bool {
        pixel[..3]
            .iter()
            .zip(face_px[..3].iter())
            .all(|(channel, face)| channel.abs_diff(*face) <= 48)
    };
    assert!(
        near_face(image.pixel(thumb_x as u32, thumb_y as u32)),
        "{label}: the thumb's rounded top-left corner shows the face, got {:?}",
        image.pixel(thumb_x as u32, thumb_y as u32)
    );
    assert!(
        near_face(image.pixel((thumb_x + 10) as u32, (thumb_y + 11) as u32)),
        "{label}: the thumb's rounded bottom-right corner shows the face, got {:?}",
        image.pixel((thumb_x + 10) as u32, (thumb_y + 11) as u32)
    );
    for row in [thumb_y + 1, thumb_y + 5, thumb_y + 10] {
        let pixel = image.pixel((thumb_x + 5) as u32, row as u32);
        assert_ne!(
            pixel,
            face_px,
            "{label}: thumb body at row {} is drawn",
            row - thumb_y
        );
    }
}

#[test]
fn compact_xp_trackbar_shows_the_whole_thumb() {
    let mut h = Harness::<XpBlue>::new(160, 100).expect("a GPU adapter");
    let track = h.app().track;
    check_whole_thumb(&mut h, track, "XP Luna Blue");
}

#[test]
fn compact_xp_dark_trackbar_shows_the_whole_thumb() {
    let mut h = Harness::<XpDark>::new(160, 100).expect("a GPU adapter");
    let track = h.app().track;
    check_whole_thumb(&mut h, track, "XP Luna Dark");
}

#[test]
fn compact_vista_trackbar_shows_the_whole_thumb() {
    let mut h = Harness::<VistaBasic>::new(160, 100).expect("a GPU adapter");
    let track = h.app().track;
    check_whole_thumb(&mut h, track, "Vista Aero Basic");
}

#[test]
fn compact_vista_dark_trackbar_shows_the_whole_thumb() {
    let mut h = Harness::<VistaDark>::new(160, 100).expect("a GPU adapter");
    let track = h.app().track;
    check_whole_thumb(&mut h, track, "Vista Aero Dark");
}
