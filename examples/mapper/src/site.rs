//! Website capture for the mapper.

#[path = "../../shared/site_capture.rs"]
mod capture;

use bevel::testing::Harness;

use super::{Mapper, Msg};

const WIDTH: u32 = 656;
const HEIGHT: u32 = 496;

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
            |h: &mut Harness<Mapper>| {
                // Start over the middle of the sample map: the road, forest, sand and mountain.
                h.send(Msg::HScroll(512));
                h.send(Msg::VScroll(256));
                capture::scene(h)
            },
        );
    }
}
