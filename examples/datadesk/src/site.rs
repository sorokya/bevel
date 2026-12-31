//! Website captures for the Data Desk: its first frame and a close cut of the grid.

#[path = "../../shared/site_capture.rs"]
mod capture;

use bevel::testing::Harness;

use super::DataDesk;

const WIDTH: u32 = 980;
const HEIGHT: u32 = 610;

#[test]
#[ignore = "writes website captures"]
fn site_capture() {
    let Some(out) = capture::output_dir() else {
        return;
    };
    if capture::wanted("examples/datadesk") {
        capture::capture(
            &out,
            "examples/datadesk",
            WIDTH,
            HEIGHT,
            |_h: &mut Harness<DataDesk>| capture::desktop(WIDTH, HEIGHT),
        );
    }
    if capture::wanted("front/widget-grid") {
        capture::capture(
            &out,
            "front/widget-grid",
            WIDTH,
            HEIGHT,
            |h: &mut Harness<DataDesk>| {
                let grid = h.widget_rect(h.app().grid).expect("the grid");
                capture::around(grid, 4, capture::desktop(WIDTH, HEIGHT))
            },
        );
    }
}
