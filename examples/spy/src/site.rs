//! Website capture for Spy.

#[path = "../../shared/site_capture.rs"]
mod capture;

use bevel::testing::Harness;

use super::{Spy, WINDOW_SIZE};

#[test]
#[ignore = "writes website captures"]
fn site_capture() {
    let Some(out) = capture::output_dir() else {
        return;
    };
    if capture::wanted("examples/spy") {
        capture::capture(
            &out,
            "examples/spy",
            WINDOW_SIZE.0,
            WINDOW_SIZE.1,
            |_h: &mut Harness<Spy>| capture::desktop(WINDOW_SIZE.0, WINDOW_SIZE.1),
        );
    }
}
