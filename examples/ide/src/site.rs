//! Website capture for Bevel Studio.

#[path = "../../shared/site_capture.rs"]
mod capture;

use bevel::testing::Harness;

use super::{Ide, WINDOW};

const WIDTH: u32 = WINDOW.0 as u32 + 20;
const HEIGHT: u32 = WINDOW.1 as u32 + 20;

#[test]
#[ignore = "writes website captures"]
fn site_capture() {
    let Some(out) = capture::output_dir() else {
        return;
    };
    if capture::wanted("examples/ide") {
        capture::capture(
            &out,
            "examples/ide",
            WIDTH,
            HEIGHT,
            |_h: &mut Harness<Ide>| capture::desktop(WIDTH, HEIGHT),
        );
    }
}
