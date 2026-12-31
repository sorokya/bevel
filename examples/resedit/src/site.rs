//! Website capture for the Resource Editor.

#[path = "../../shared/site_capture.rs"]
mod capture;

use bevel::testing::Harness;

use super::ResourceEditor;

const WIDTH: u32 = 920;
const HEIGHT: u32 = 640;

#[test]
#[ignore = "writes website captures"]
fn site_capture() {
    let Some(out) = capture::output_dir() else {
        return;
    };
    if capture::wanted("examples/resedit") {
        capture::capture(
            &out,
            "examples/resedit",
            WIDTH,
            HEIGHT,
            |_h: &mut Harness<ResourceEditor>| capture::desktop(WIDTH, HEIGHT),
        );
    }
}
