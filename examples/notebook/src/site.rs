//! Website capture for Bevel Notebook.

#[path = "../../shared/site_capture.rs"]
mod capture;

use bevel::testing::Harness;

use super::{CLIENT_SIZE, Msg, Notebook};

const WIDTH: u32 = CLIENT_SIZE.0 as u32 + 16;
const HEIGHT: u32 = CLIENT_SIZE.1 as u32 + 16;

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
                capture::scene(h)
            },
        );
    }
}
