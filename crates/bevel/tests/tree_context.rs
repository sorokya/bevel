//! `TreeView` per-node context menus (used by the quest Used in This Quest panel).

#![cfg(not(target_arch = "wasm32"))]

use bevel::{Application, Font, Handle, Point, TreeNode, TreeView, Ui, testing::Harness};

const FONT: &[u8] = include_bytes!("../../../assets/fonts/wine-ms-sans-serif.bvf");

#[derive(Debug, Clone, PartialEq)]
enum Msg {
    Context(String, Point),
}

struct App {
    tree: Handle<TreeView<Msg>>,
    events: Vec<(String, Point)>,
}

impl Application for App {
    type Message = Msg;

    fn init(ui: &mut Ui<Msg>) -> Self {
        ui.set_font(Font::from_bytes(FONT).expect("valid font"));
        let mut form = ui
            .form()
            .caption("Tree context")
            .position(0, 0)
            .size(260, 180);
        let tree = form.add(
            TreeView::new()
                .bounds(8, 8, 244, 164)
                .root(TreeNode::new("Group"))
                .on_context_menu(|node, point| Msg::Context(format!("{node:?}"), point)),
        );
        let root = ui[tree].roots().first().copied().expect("root");
        ui[tree].add_child(root, TreeNode::new("Child").key("child"));
        ui[tree].expand(root);
        App {
            tree,
            events: Vec::new(),
        }
    }

    fn update(&mut self, message: Msg, _ui: &mut Ui<Msg>) {
        match message {
            Msg::Context(node, point) => self.events.push((node, point)),
        }
    }
}

#[test]
fn right_click_reports_the_node_and_local_point() {
    let mut h = Harness::<App>::new(320, 240).expect("adapter");
    let tree = h.app().tree;
    let rect = h.widget_rect(tree).expect("tree shown");
    // The second row is the child; click inside its caption text.
    let point = Point::new(rect.x + 44, rect.y + 26);
    h.right_click(point);
    let _ = h.render();
    assert_eq!(h.app().events.len(), 1, "one context event");
    let (node, local) = &h.app().events[0];
    assert!(!node.is_empty());
    assert!(local.x > 0 && local.y > 0);
    // Right-clicking empty space opens nothing.
    h.right_click(Point::new(
        rect.x + rect.width - 4,
        rect.y + rect.height - 4,
    ));
    let _ = h.render();
    assert_eq!(h.app().events.len(), 1);
}
