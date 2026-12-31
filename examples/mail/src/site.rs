//! Website capture for Bevel Mail.

#[path = "../../shared/site_capture.rs"]
mod capture;

use bevel::testing::Harness;

use super::{Mail, Msg};

const WIDTH: u32 = 920;
const HEIGHT: u32 = 620;

#[test]
#[ignore = "writes website captures"]
fn site_capture() {
    let Some(out) = capture::output_dir() else {
        return;
    };
    if capture::wanted("examples/mail") {
        capture::capture(
            &out,
            "examples/mail",
            WIDTH,
            HEIGHT,
            |h: &mut Harness<Mail>| {
                h.send(Msg::Ignore);
                capture::desktop(WIDTH, HEIGHT)
            },
        );
    }
}
