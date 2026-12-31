//! Website capture for the Image Editor.

#[path = "../../shared/site_capture.rs"]
mod capture;

use bevel::testing::Harness;

use super::ImageEditor;

const WIDTH: u32 = 980;
const HEIGHT: u32 = 610;

#[test]
#[ignore = "writes website captures"]
fn site_capture() {
    let Some(out) = capture::output_dir() else {
        return;
    };
    if capture::wanted("examples/imagedit") {
        capture::capture(
            &out,
            "examples/imagedit",
            WIDTH,
            HEIGHT,
            |_h: &mut Harness<ImageEditor>| capture::desktop(WIDTH, HEIGHT),
        );
    }
}
