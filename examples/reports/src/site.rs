//! Website capture for Bevel Reports.

#[path = "../../shared/site_capture.rs"]
mod capture;

use bevel::testing::Harness;

use super::{Msg, Reports};

const WIDTH: u32 = 1140;
const HEIGHT: u32 = 740;

#[test]
#[ignore = "writes website captures"]
fn site_capture() {
    let Some(out) = capture::output_dir() else {
        return;
    };
    if capture::wanted("examples/reports") {
        capture::capture(
            &out,
            "examples/reports",
            WIDTH,
            HEIGHT,
            |h: &mut Harness<Reports>| {
                h.send(Msg::Ignore);
                capture::desktop(WIDTH, HEIGHT)
            },
        );
    }
}
