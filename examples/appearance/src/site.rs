//! Website capture for the Appearance editor.

#[path = "../../shared/site_capture.rs"]
mod capture;

use bevel::testing::Harness;

use super::Appearance;

const WIDTH: u32 = 740;
const HEIGHT: u32 = 620;

#[test]
#[ignore = "writes website captures"]
fn site_capture() {
    let Some(out) = capture::output_dir() else {
        return;
    };
    if capture::wanted("examples/appearance") {
        capture::capture(
            &out,
            "examples/appearance",
            WIDTH,
            HEIGHT,
            |_h: &mut Harness<Appearance>| capture::desktop(WIDTH, HEIGHT),
        );
    }
}
