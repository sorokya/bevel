//! A docking workbench with tool windows around a document tab.

use bevel::{
    Align, Application, DockHost, DockPanel, DockSide, Handle, Image, ImageList, Memo,
    PropertyGrid, PropertyRow, PropertySort, TreeView, Ui,
};

const WIDTH: i32 = 760;
const HEIGHT: i32 = 500;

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

fn put(pixels: &mut [u8], x: i32, y: i32, color: [u8; 4]) {
    if (0..16).contains(&x) && (0..16).contains(&y) {
        let at = ((y * 16 + x) * 4) as usize;
        pixels[at..at + 4].copy_from_slice(&color);
    }
}

fn icon(kind: &str) -> Image {
    let mut pixels = vec![0u8; 16 * 16 * 4];
    match kind {
        "folder" => {
            for x in 2..8 {
                put(&mut pixels, x, 4, [0xb8, 0x90, 0x30, 0xff]);
            }
            for y in 5..13 {
                for x in 1..14 {
                    put(&mut pixels, x, y, [0xf0, 0xd0, 0x60, 0xff]);
                }
                put(&mut pixels, 1, y, [0x80, 0x60, 0x20, 0xff]);
                put(&mut pixels, 13, y, [0x80, 0x60, 0x20, 0xff]);
            }
            for x in 1..14 {
                put(&mut pixels, x, 13, [0x80, 0x60, 0x20, 0xff]);
            }
        }
        _ => {
            for y in 2..14 {
                for x in 4..12 {
                    put(&mut pixels, x, y, [0xe8, 0xf0, 0xff, 0xff]);
                }
            }
            for y in 2..14 {
                put(&mut pixels, 4, y, [0x28, 0x48, 0x88, 0xff]);
                put(&mut pixels, 5, y, [0x28, 0x48, 0x88, 0xff]);
                put(&mut pixels, 12, y, [0x40, 0x40, 0x40, 0xff]);
            }
            for x in 4..12 {
                put(&mut pixels, x, 2, [0x40, 0x40, 0x40, 0xff]);
                put(&mut pixels, x, 13, [0x40, 0x40, 0x40, 0xff]);
            }
            for y in [5, 8, 11] {
                for x in 7..10 {
                    put(&mut pixels, x, y, [0x90, 0x90, 0x90, 0xff]);
                }
            }
        }
    }
    Image::from_rgba(16, 16, pixels).expect("a 16×16 icon")
}

impl Application for App {
    type Message = Msg;

    fn init(ui: &mut Ui<Msg>) -> Self {
        let mut form = ui.form().caption("Workbench").client_size(WIDTH, HEIGHT);
        let dock = form.add(
            DockHost::new()
                .align(Align::Client)
                .with_dirty_marker(bevel::DirtyMarker::Star)
                .on_activate(|id| Msg::ActivatePanel(id.to_owned()))
                .on_close(|id| Msg::ClosePanel(id.to_owned()))
                .on_layout_changed(Msg::LayoutChanged),
        );
        let mut images = ImageList::new(16, 16);
        let folder = images.push(icon("folder"));
        let book = images.push(icon("book"));

        let (_, tree) = form.ui().dock_tool(
            dock,
            DockPanel::new("Library").id("library"),
            DockSide::Left,
            TreeView::new().with_images(images),
        );
        let root =
            form.ui()[tree].add_root(bevel::TreeNode::new("Books").key("books").image(folder));
        for name in ["Field Guide", "Rivers", "Quiet Garden"] {
            form.ui()[tree].add_child(root, bevel::TreeNode::new(name).key(name).image(book));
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
