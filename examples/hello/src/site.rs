//! Website captures for the hello example.

#[path = "../../shared/site_capture.rs"]
mod capture;

use bevel::testing::Harness;

use super::App;

const WIDTH: u32 = 320;
const HEIGHT: u32 = 220;

#[test]
#[ignore = "writes website captures"]
fn site_capture() {
    let Some(out) = capture::output_dir() else {
        return;
    };
    if capture::wanted("examples/hello") {
        capture::capture(
            &out,
            "examples/hello",
            WIDTH,
            HEIGHT,
            |_h: &mut Harness<App>| capture::desktop(WIDTH, HEIGHT),
        );
    }
}
