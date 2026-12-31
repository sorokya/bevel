//! Website capture for the mapper.

#[path = "../../shared/site_capture.rs"]
mod capture;

use bevel::testing::Harness;

use super::Mapper;

const WIDTH: u32 = 660;
const HEIGHT: u32 = 500;

#[test]
#[ignore = "writes website captures"]
fn site_capture() {
    let Some(out) = capture::output_dir() else {
        return;
    };
    if capture::wanted("examples/mapper") {
        capture::capture(
            &out,
            "examples/mapper",
            WIDTH,
            HEIGHT,
            |_h: &mut Harness<Mapper>| capture::desktop(WIDTH, HEIGHT),
        );
    }
}
