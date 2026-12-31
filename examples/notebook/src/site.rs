//! Website capture for Bevel Notebook.

#[path = "../../shared/site_capture.rs"]
mod capture;

use bevel::testing::Harness;

use super::{Msg, Notebook, WINDOW_SIZE};

const WIDTH: u32 = WINDOW_SIZE.0;
const HEIGHT: u32 = WINDOW_SIZE.1;

#[test]
#[ignore = "writes website captures"]
fn site_capture() {
    let Some(out) = capture::output_dir() else {
        return;
    };
    if capture::wanted("examples/notebook") {
        capture::capture(
            &out,
            "examples/notebook",
            WIDTH,
            HEIGHT,
            |h: &mut Harness<Notebook>| {
                h.send(Msg::Ignore);
                capture::desktop(WIDTH, HEIGHT)
            },
        );
    }
}
