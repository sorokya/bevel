//! Layout with Align, Anchors, a Splitter and nested containers.

use bevel::{
    Align, Anchors, Application, Bevel, Edit, GroupBox, Handle, Label, Memo, Panel, Splitter,
    StatusBar, StatusPanel, ToolBar, ToolButton, TreeNode, TreeView, Ui,
};

#[derive(Clone)]
pub enum Msg {
    Open,
    Save,
    Selected(Option<bevel::NodeId>),
}

pub struct App {
    memo: Handle<Memo<Msg>>,
    tree: Handle<TreeView<Msg>>,
    filter: Handle<Edit<Msg>>,
}

impl Application for App {
    type Message = Msg;

    fn init(ui: &mut Ui<Msg>) -> Self {
        let mut form = ui.form().caption("Layout").size(700, 460);

        form.add(
            ToolBar::new()
                .align(Align::Top)
                .show_captions(true)
                .button(ToolButton::new("Open").on_click(Msg::Open))
                .button(ToolButton::new("Save").on_click(Msg::Save)),
        );

        let tree = form.add(
            TreeView::new()
                .align(Align::Left)
                .bounds(0, 0, 190, 0)
                .on_change(Msg::Selected),
        );
        let root = form.ui()[tree].add_root(TreeNode::new("Documents").key("root"));
        for name in ["Notes.txt", "Plan.txt", "Todo.txt"] {
            form.ui()[tree].add_child(root, TreeNode::new(name).key(name));
        }
        form.ui()[tree].expand(root);

        form.add(Splitter::new());

        let right = form.add(Panel::new().align(Align::Client).bevel_outer(Bevel::None));
        let group = form.add_to(
            right,
            GroupBox::new("Find")
                .anchors(Anchors::LEFT | Anchors::RIGHT | Anchors::TOP)
                .bounds(8, 8, 380, 74),
        );
        form.add_to(group, Label::new("Search for:").bounds(10, 22, 62, 14));
        let filter = form.add_to(
            group,
            Edit::new("")
                .with_placeholder("Text to find")
                .anchors(Anchors::LEFT | Anchors::RIGHT)
                .bounds(78, 20, 220, 21),
        );
        let memo = form.add_to(
            right,
            Memo::new(
                "The quick brown fox jumps over the lazy dog.\n\n\
                 Layout runs only when something changes.",
            )
            .anchors(Anchors::ALL)
            .bounds(8, 92, 380, 260)
            .on_change(|_| Msg::Save),
        );

        form.add(
            StatusBar::new()
                .align(Align::Bottom)
                .panel(StatusPanel::new("Ready").spring())
                .panel(StatusPanel::new("Ln 1")),
        );

        App { memo, tree, filter }
    }

    fn update(&mut self, message: Msg, ui: &mut Ui<Msg>) {
        match message {
            Msg::Open => {
                let needle = ui[self.filter].text().to_owned();
                ui[self.memo].set_text(format!("Searching for {needle:?}..."));
            }
            Msg::Save => {}
            Msg::Selected(Some(node)) => {
                if let Some(name) = ui[self.tree].key(node).map(str::to_owned) {
                    ui[self.memo].set_text(format!("Opened {name}."));
                }
            }
            Msg::Selected(None) => {}
        }
    }
}

fn main() -> Result<(), bevel::Error> {
    bevel::run::<App>()
}
