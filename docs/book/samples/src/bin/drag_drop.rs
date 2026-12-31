//! Drag rows from a ListView onto a TreeView folder.

use bevel::{
    Align, Application, Column, DropPosition, Handle, Label, ListItem, ListView, ListViewDrag,
    ListViewStyle, NodeId, Splitter, TreeNode, TreeView, Ui,
};

#[derive(Clone)]
pub enum Msg {
    Dropped(NodeId, Vec<usize>, DropPosition),
}

pub struct App {
    status: Handle<Label>,
    tree: Handle<TreeView<Msg>>,
}

impl Application for App {
    type Message = Msg;

    fn init(ui: &mut Ui<Msg>) -> Self {
        let mut form = ui.form().caption("Drag and drop").size(620, 360);

        let tree = form.add(
            TreeView::new()
                .align(Align::Left)
                .bounds(0, 0, 220, 0)
                .on_drop(|data, node, position| {
                    let drag = data.downcast_ref::<ListViewDrag>()?;
                    Some(Msg::Dropped(node, drag.rows.clone(), position))
                }),
        );
        let root = form.ui()[tree].add_root(TreeNode::new("Shelves").key("root"));
        for name in ["To read", "Favorites"] {
            form.ui()[tree].add_child(root, TreeNode::new(name).key(name));
        }
        form.ui()[tree].expand(root);

        form.add(Splitter::new());

        let list = form.add(
            ListView::new()
                .with_style(ListViewStyle::Report)
                .row_select(true)
                .multi_select(true)
                .draggable(true)
                .column(Column::new("Title").with_width(200))
                .column(Column::new("Author").with_width(130))
                .items([
                    ListItem::new("The Quiet Garden").subitem("M. Hale"),
                    ListItem::new("Rivers of the North").subitem("A. J. Penn"),
                    ListItem::new("A Field Guide to Birds").subitem("L. Morris"),
                ])
                .align(Align::Client),
        );
        let _ = list;
        let status = form.add(
            Label::new("Drag a row onto a shelf.")
                .align(Align::Bottom)
                .bounds(0, 0, 0, 24),
        );

        App { status, tree }
    }

    fn update(&mut self, message: Msg, ui: &mut Ui<Msg>) {
        match message {
            Msg::Dropped(node, rows, position) => {
                let shelf = ui[self.tree].caption(node).unwrap_or("a folder").to_owned();
                ui[self.status].set_caption(format!(
                    "Dropped {} row(s) {position:?} {shelf}.",
                    rows.len()
                ));
            }
        }
    }
}

fn main() -> Result<(), bevel::Error> {
    bevel::run::<App>()
}
