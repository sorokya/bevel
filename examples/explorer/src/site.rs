//! Website captures for Explorer: the main window, the open View menu, the tree pane, the
//! 100 000-row Logs folder and the Options dialog.

#[path = "../../shared/site_capture.rs"]
mod capture;

use bevel::{Key, Modifiers, Rect, testing::Harness};

use super::{Explorer, Msg};

const WIDTH: u32 = 656;
const HEIGHT: u32 = 476;

#[test]
#[ignore = "writes website captures"]
fn site_capture() {
    let Some(out) = capture::output_dir() else {
        return;
    };

    if capture::wanted("examples/explorer") {
        capture::capture(
            &out,
            "examples/explorer",
            WIDTH,
            HEIGHT,
            |h: &mut Harness<Explorer>| capture::scene(h),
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
                // Open every folder so the tree pane fills with content, parents before
                // children, then cut it to the rows instead of the empty lower half.
                let mut queue = std::collections::VecDeque::from([super::fs::Fs::ROOT]);
                let mut folders = Vec::new();
                while let Some(parent) = queue.pop_front() {
                    for id in h.app().fs.subfolders(parent, false) {
                        folders.push(id);
                        queue.push_back(id);
                    }
                }
                let tree = h.app().tree;
                for id in folders {
                    if let Some(node) = h.ui()[tree].find(&id.to_string()) {
                        h.send(Msg::TreeExpand(node));
                        h.ui()[tree].expand(node);
                    }
                }
                let rect = h.widget_rect(tree).expect("the tree");
                let trimmed = Rect::new(rect.x, rect.y, rect.width, rect.height.min(300));
                capture::around(trimmed, 2, capture::desktop(WIDTH, HEIGHT))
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
                let list = h.app().list;
                let rect = h.widget_rect(list).expect("the list");
                capture::around(rect, 2, capture::desktop(WIDTH, HEIGHT))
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
                let form = h.app().options.as_ref().expect("the Options dialog").form;
                h.form_rect(form).expect("the dialog window")
            },
        );
    }
}
