//! Website captures for the gallery: its first frame on the examples page and the six
//! theme/scheme states on the front page.

#[path = "../../shared/site_capture.rs"]
mod capture;

use bevel::testing::Harness;

use super::{Gallery, Msg, ThemeChoice, Which};

const WIDTH: u32 = 740;
const HEIGHT: u32 = 420;

fn scene(out: &std::path::Path, name: &str, send: impl Fn(&mut Harness<Gallery>)) {
    if !capture::wanted(name) {
        return;
    }
    capture::capture(out, name, WIDTH, HEIGHT, |h: &mut Harness<Gallery>| {
        send(h);
        capture::desktop(WIDTH, HEIGHT)
    });
}

#[test]
#[ignore = "writes website captures"]
fn site_capture() {
    let Some(out) = capture::output_dir() else {
        return;
    };
    scene(&out, "examples/gallery", |_| {});
    scene(&out, "front/themes/classic", |_| {});
    scene(&out, "front/themes/classic-dark", |h| {
        h.send(Msg::Scheme(Which::Dark));
    });
    scene(&out, "front/themes/xp", |h| {
        h.send(Msg::Theme(ThemeChoice::Xp));
    });
    scene(&out, "front/themes/xp-dark", |h| {
        h.send(Msg::Theme(ThemeChoice::Xp));
        h.send(Msg::ThemeScheme(Some(3)));
    });
    scene(&out, "front/themes/vista", |h| {
        h.send(Msg::Theme(ThemeChoice::Vista));
    });
    scene(&out, "front/themes/vista-dark", |h| {
        h.send(Msg::Theme(ThemeChoice::Vista));
        h.send(Msg::ThemeScheme(Some(1)));
    });
}
