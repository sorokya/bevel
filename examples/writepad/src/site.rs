//! Website capture for Bevel Write.

#[path = "../../shared/site_capture.rs"]
mod capture;

use bevel::testing::Harness;

use super::WriteApp;

const WIDTH: u32 = 611;
const HEIGHT: u32 = 430;

#[test]
#[ignore = "writes website captures"]
fn site_capture() {
    let Some(out) = capture::output_dir() else {
        return;
    };
    if capture::wanted("examples/writepad") {
        capture::capture(
            &out,
            "examples/writepad",
            WIDTH,
            HEIGHT,
            |_h: &mut Harness<WriteApp>| capture::desktop(WIDTH, HEIGHT),
        );
    }
}
