//! Website captures for Explorer: the main window, the open View menu, the tree pane, the
//! 100 000-row Logs folder and the Options dialog.

#[path = "../../shared/site_capture.rs"]
mod capture;

use bevel::{Key, Modifiers, Point, Rect, testing::Harness};

use super::{Explorer, Msg};

const WIDTH: u32 = 660;
const HEIGHT: u32 = 480;

#[test]
#[ignore = "writes website captures"]
fn site_capture() {
    let Some(out) = capture::output_dir() else {
        return;
    };
    let desktop = capture::desktop(WIDTH, HEIGHT);

    if capture::wanted("examples/explorer") {
        capture::capture(
            &out,
            "examples/explorer",
            WIDTH,
            HEIGHT,
            |_h: &mut Harness<Explorer>| desktop,
        );
    }

    if capture::wanted("front/widget-menu") {
        capture::capture(
            &out,
            "front/widget-menu",
            WIDTH,
            HEIGHT,
            |h: &mut Harness<Explorer>| {
                h.press_key(Key::Char('v'), Modifiers::ALT);
                let form = h.form_rect(h.app().main).expect("the main window");
                let bottom = if h.ui().has_popup() {
                    let client = h.form_client_rect(h.app().main).expect("the main client");
                    let popup = h.ui().popup_rect(0).expect("the open menu");
                    popup.translate(client.origin()).bottom() + 10
                } else {
                    form.y + 240
                };
                let height = (bottom - form.y).clamp(200, form.height);
                Rect::new(form.x, form.y, form.width.min(400), height)
            },
        );
    }

    if capture::wanted("front/widget-tree") {
        capture::capture(
            &out,
            "front/widget-tree",
            WIDTH,
            HEIGHT,
            |h: &mut Harness<Explorer>| {
                let tree = h.widget_rect(h.app().tree).expect("the tree");
                capture::around(tree, 4, desktop)
            },
        );
    }

    if capture::wanted("front/widget-list") {
        capture::capture(
            &out,
            "front/widget-list",
            WIDTH,
            HEIGHT,
            |h: &mut Harness<Explorer>| {
                // Up to My Computer, then Data (D:) and its generated Logs folder.
                h.send(Msg::Up);
                h.send(Msg::Open(1));
                h.send(Msg::Open(0));
                desktop
            },
        );
    }

    if capture::wanted("front/widget-dialog") {
        capture::capture(
            &out,
            "front/widget-dialog",
            WIDTH,
            HEIGHT,
            |h: &mut Harness<Explorer>| {
                h.send(Msg::Options);
                h.pointer_move(Point::new(0, 0));
                desktop
            },
        );
    }
}
