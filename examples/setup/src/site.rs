//! Website capture for Bevel Setup.

#[path = "../../shared/site_capture.rs"]
mod capture;

use bevel::testing::Harness;

use super::{Msg, Setup};

const WIDTH: u32 = 523;
const HEIGHT: u32 = 405;

#[test]
#[ignore = "writes website captures"]
fn site_capture() {
    let Some(out) = capture::output_dir() else {
        return;
    };
    if capture::wanted("examples/setup") {
        capture::capture(
            &out,
            "examples/setup",
            WIDTH,
            HEIGHT,
            |h: &mut Harness<Setup>| {
                h.send(Msg::Ignore);
                capture::desktop(WIDTH, HEIGHT)
            },
        );
    }
}
