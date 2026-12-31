//! Website capture for Spy.

#[path = "../../shared/site_capture.rs"]
mod capture;

use bevel::testing::Harness;

use super::{CLIENT_SIZE, Spy};

#[test]
#[ignore = "writes website captures"]
fn site_capture() {
    let Some(out) = capture::output_dir() else {
        return;
    };
    if capture::wanted("examples/spy") {
        capture::capture(
            &out,
            "examples/spy",
            CLIENT_SIZE.0 as u32 + 16,
            CLIENT_SIZE.1 as u32 + 16,
            |h: &mut Harness<Spy>| capture::scene(h),
        );
    }
}
