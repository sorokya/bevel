#![cfg(not(target_arch = "wasm32"))]

//! Website capture for the hello example, kept out of `src/main.rs` so that file stays the
//! short program readers copy from the home page.

#[path = "../../shared/site_capture.rs"]
mod capture;

mod site {
    #![allow(dead_code)]
    include!("../src/main.rs");

    use bevel::testing::Harness;

    const WIDTH: u32 = 316;
    const HEIGHT: u32 = 216;

    #[test]
    #[ignore = "writes website captures"]
    fn site_capture() {
        let Some(out) = crate::capture::output_dir() else {
            return;
        };
        if crate::capture::wanted("examples/hello") {
            crate::capture::capture(
                &out,
                "examples/hello",
                WIDTH,
                HEIGHT,
                |h: &mut Harness<App>| crate::capture::scene(h),
            );
        }
    }
}
