//! A docking workbench with tool windows around a document tab.

use bevel::{
    Align, Application, DockHost, DockPanel, DockSide, Handle, Memo, PropertyGrid, PropertyRow,
    PropertySort, TreeView, Ui,
};

#[derive(Clone)]
pub enum Msg {
    ActivatePanel(String),
    ClosePanel(String),
    LayoutChanged,
}

pub struct App {
    memo: Handle<Memo<Msg>>,
    tree: Handle<TreeView<Msg>>,
    inspector: Handle<PropertyGrid<Msg>>,
}

impl Application for App {
    type Message = Msg;

    fn init(ui: &mut Ui<Msg>) -> Self {
        let mut form = ui.form().caption("Workbench").size(820, 540);
        let dock = form.add(
            DockHost::new()
                .align(Align::Client)
                .with_dirty_marker(bevel::DirtyMarker::Star)
                .on_activate(|id| Msg::ActivatePanel(id.to_owned()))
                .on_close(|id| Msg::ClosePanel(id.to_owned()))
                .on_layout_changed(Msg::LayoutChanged),
        );

        let (_, tree) = form.ui().dock_tool(
            dock,
            DockPanel::new("Library").id("library"),
            DockSide::Left,
            TreeView::new(),
        );
        let root = form.ui()[tree].add_root(bevel::TreeNode::new("Books").key("books"));
        for name in ["Field Guide", "Rivers", "Quiet Garden"] {
            form.ui()[tree].add_child(root, bevel::TreeNode::new(name).key(name));
        }
        form.ui()[tree].expand(root);

        let (_, inspector) = form.ui().dock_tool(
            dock,
            DockPanel::new("Inspector").id("inspector"),
            DockSide::Right,
            PropertyGrid::new()
                .name("Properties")
                .sort(PropertySort::Category)
                .description(true),
        );
        form.ui()[inspector].set_rows([
            PropertyRow::category(
                "Document",
                [
                    PropertyRow::text("Title", "Field Guide").id(1),
                    PropertyRow::read_only("Words", "1,204").id(2),
                    PropertyRow::bool("Read", true).id(3),
                ],
            ),
            PropertyRow::category(
                "File",
                [PropertyRow::text("Path", "Books/Field Guide.txt").id(4)],
            ),
        ]);

        let (doc_panel, memo) = form.ui().dock_document(
            dock,
            DockPanel::new("Field Guide.txt").id("doc:field-guide").dirty(true),
            Memo::new("The trail starts by the old stone bridge.\n\nFollow the stream north for half a mile.\n")
                .with_scroll_bars(bevel::ScrollBars::Both),
        );
        let _ = doc_panel;

        App {
            memo,
            tree,
            inspector,
        }
    }

    fn update(&mut self, message: Msg, _ui: &mut Ui<Msg>) {
        match message {
            Msg::ActivatePanel(_) | Msg::ClosePanel(_) | Msg::LayoutChanged => {}
        }
        let _ = (&self.memo, &self.tree, &self.inspector);
    }
}

fn main() -> Result<(), bevel::Error> {
    bevel::run::<App>()
}
