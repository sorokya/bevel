//! Website capture for the Help Viewer.

#[path = "../../shared/site_capture.rs"]
mod capture;

use bevel::testing::Harness;

use super::{HelpViewer, Msg};

const WIDTH: u32 = 760;
const HEIGHT: u32 = 540;

#[test]
#[ignore = "writes website captures"]
fn site_capture() {
    let Some(out) = capture::output_dir() else {
        return;
    };
    if capture::wanted("examples/helpview") {
        capture::capture(
            &out,
            "examples/helpview",
            WIDTH,
            HEIGHT,
            |h: &mut Harness<HelpViewer>| {
                // Let the first layout's queued canvas resize message run, as in the tests.
                h.send(Msg::Ignore);
                capture::desktop(WIDTH, HEIGHT)
            },
        );
    }
}
