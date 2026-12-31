//! Layout with Align, Anchors, a Splitter and nested containers.

use bevel::{
    Align, Anchors, Application, Bevel, Edit, GroupBox, Handle, Image, ImageList, Label, Memo,
    Panel, Splitter, StatusBar, StatusPanel, ToolBar, ToolButton, TreeNode, TreeView, Ui,
};

const WIDTH: i32 = 640;
const HEIGHT: i32 = 420;
const MARGIN: i32 = 11;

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

fn put(pixels: &mut [u8], x: i32, y: i32, color: [u8; 4]) {
    if (0..16).contains(&x) && (0..16).contains(&y) {
        let at = ((y * 16 + x) * 4) as usize;
        pixels[at..at + 4].copy_from_slice(&color);
    }
}

fn toolbar_icon(kind: &str) -> Image {
    let mut pixels = vec![0u8; 16 * 16 * 4];
    let outline = [0x40, 0x40, 0x40, 0xff];
    match kind {
        "open" => {
            for x in 2..8 {
                put(&mut pixels, x, 4, outline);
                put(&mut pixels, x, 5, [0xe8, 0xc0, 0x50, 0xff]);
            }
            for y in 5..13 {
                for x in 1..14 {
                    put(&mut pixels, x, y, [0xf0, 0xd0, 0x60, 0xff]);
                }
                put(&mut pixels, 1, y, outline);
                put(&mut pixels, 13, y, outline);
            }
            for x in 1..14 {
                put(&mut pixels, x, 13, outline);
            }
            for y in 7..12 {
                for x in 3..12 {
                    put(&mut pixels, x, y, [0xff, 0xf0, 0xa0, 0xff]);
                }
            }
        }
        _ => {
            for y in 2..14 {
                for x in 2..14 {
                    put(&mut pixels, x, y, [0x28, 0x50, 0x98, 0xff]);
                }
            }
            for y in 5..12 {
                for x in 4..12 {
                    put(&mut pixels, x, y, [0xe8, 0xf0, 0xff, 0xff]);
                }
            }
            for x in 4..12 {
                put(&mut pixels, x, 5, [0x20, 0x20, 0x20, 0xff]);
                put(&mut pixels, x, 11, [0x20, 0x20, 0x20, 0xff]);
            }
            for y in 7..10 {
                put(&mut pixels, 7, y, [0x20, 0x80, 0x30, 0xff]);
                put(&mut pixels, 8, y, [0x20, 0x80, 0x30, 0xff]);
            }
        }
    }
    Image::from_rgba(16, 16, pixels).expect("a 16×16 icon")
}

impl Application for App {
    type Message = Msg;

    fn init(ui: &mut Ui<Msg>) -> Self {
        let mut form = ui.form().caption("Layout").client_size(WIDTH, HEIGHT);
        let mut images = ImageList::new(16, 16);
        let open_icon = images.push(toolbar_icon("open"));
        let save_icon = images.push(toolbar_icon("save"));

        form.add(
            ToolBar::new()
                .align(Align::Top)
                .with_images(images)
                .show_captions(true)
                .button(ToolButton::new("Open").image(open_icon).on_click(Msg::Open))
                .button(ToolButton::new("Save").image(save_icon).on_click(Msg::Save)),
        );
        form.add(
            StatusBar::new()
                .align(Align::Bottom)
                .panel(StatusPanel::new("Ready").spring())
                .panel(StatusPanel::new("Ln 1")),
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
                .align(Align::Left)
                .bounds(0, 0, 180, 0)
                .on_change(Msg::Selected),
        );
        let root = form.ui()[tree].add_root(TreeNode::new("Documents").key("root"));
        for name in ["Notes.txt", "Plan.txt", "Todo.txt"] {
            form.ui()[tree].add_child(root, TreeNode::new(name).key(name));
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
        let content = form.add_to(
            right,
            Panel::new().align(Align::Client).bevel_outer(Bevel::None),
        );
        let group = form.add_to(
            content,
            GroupBox::new("Find").align(Align::Top).bounds(0, 0, 0, 65),
        );
        form.add_to(group, Label::new("Search for:").bounds(MARGIN, 17, 62, 14));
        let filter = form.add_to(
            group,
            Edit::new("")
                .with_placeholder("Text to find")
                .anchors(Anchors::LEFT | Anchors::RIGHT)
                .bounds(86, 13, 330, 21),
        );
        form.add_to(
            content,
            Panel::new()
                .align(Align::Top)
                .bevel_outer(Bevel::None)
                .bounds(0, 0, 0, 8),
        );
        let memo = form.add_to(
            content,
            Memo::new(
                "The quick brown fox jumps over the lazy dog.\n\n\
                 Layout runs only when something changes.",
            )
            .align(Align::Client)
            .on_change(|_| Msg::Save),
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
