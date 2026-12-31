//! Website capture for the Appearance editor.

#[path = "../../shared/site_capture.rs"]
mod capture;

use bevel::testing::Harness;

use super::Appearance;

const WIDTH: u32 = 736;
const HEIGHT: u32 = 616;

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
            |h: &mut Harness<Appearance>| capture::scene(h),
        );
    }
}
