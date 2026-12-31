//! Drag rows from a ListView onto a TreeView folder.

use bevel::{
    Align, Application, Bevel, Column, DropPosition, Handle, Image, ImageList, Label, ListItem,
    ListView, ListViewDrag, ListViewStyle, NodeId, Panel, Splitter, TreeNode, TreeView, Ui,
};

const WIDTH: i32 = 600;
const HEIGHT: i32 = 320;
const MARGIN: i32 = 11;

#[derive(Clone)]
pub enum Msg {
    Dropped(NodeId, Vec<usize>, DropPosition),
}

pub struct App {
    status: Handle<Label>,
    tree: Handle<TreeView<Msg>>,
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
        let mut form = ui
            .form()
            .caption("Drag and drop")
            .client_size(WIDTH, HEIGHT);
        let mut images = ImageList::new(16, 16);
        let folder = images.push(icon("folder"));
        let _book = images.push(icon("book"));

        let footer = form.add(
            Panel::new()
                .align(Align::Bottom)
                .bevel_outer(Bevel::None)
                .bounds(0, 0, 0, 27),
        );
        let status = form.add_to(
            footer,
            Label::new("Drag a row onto a shelf.").bounds(MARGIN, 0, WIDTH - 2 * MARGIN, 16),
        );

        let body = form.add(Panel::new().align(Align::Client).bevel_outer(Bevel::None));
        for spacer in [
            Panel::new()
                .align(Align::Top)
                .bevel_outer(Bevel::None)
                .bounds(0, 0, 0, MARGIN),
            Panel::new()
                .align(Align::Bottom)
                .bevel_outer(Bevel::None)
                .bounds(0, 0, 0, MARGIN),
            Panel::new()
                .align(Align::Left)
                .bevel_outer(Bevel::None)
                .bounds(0, 0, MARGIN, 0),
            Panel::new()
                .align(Align::Right)
                .bevel_outer(Bevel::None)
                .bounds(0, 0, MARGIN, 0),
        ] {
            form.add_to(body, spacer);
        }
        let tree = form.add_to(
            body,
            TreeView::new()
                .with_images(images.clone())
                .align(Align::Left)
                .bounds(0, 0, 180, 0)
                .on_drop(|data, node, position| {
                    let drag = data.downcast_ref::<ListViewDrag>()?;
                    Some(Msg::Dropped(node, drag.rows.clone(), position))
                }),
        );
        let root = form.ui()[tree].add_root(TreeNode::new("Shelves").key("root").image(folder));
        for name in ["To read", "Favorites"] {
            form.ui()[tree].add_child(root, TreeNode::new(name).key(name).image(folder));
        }
        form.ui()[tree].expand(root);
        form.add_to(body, Splitter::new());
        let right = form.add_to(
            body,
            Panel::new().align(Align::Client).bevel_outer(Bevel::None),
        );
        form.add_to(
            right,
            Panel::new()
                .align(Align::Left)
                .bevel_outer(Bevel::None)
                .bounds(0, 0, 8, 0),
        );
        form.add_to(
            right,
            ListView::new()
                .with_style(ListViewStyle::Report)
                .small_images(images)
                .row_select(true)
                .multi_select(true)
                .draggable(true)
                .column(Column::new("Title").with_width(200))
                .column(Column::new("Author").with_width(130))
                .items([
                    ListItem::new("The Quiet Garden")
                        .image(1)
                        .subitem("M. Hale"),
                    ListItem::new("Rivers of the North")
                        .image(1)
                        .subitem("A. J. Penn"),
                    ListItem::new("A Field Guide to Birds")
                        .image(1)
                        .subitem("L. Morris"),
                ])
                .align(Align::Client),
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
