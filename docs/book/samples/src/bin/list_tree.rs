//! A tree of categories beside a filtered report list with a context menu.

use bevel::{
    Align, Application, Bevel, Column, Edit, FormId, Handle, Image, ImageList, Label, LinkLabel,
    ListItem, ListView, ListViewStyle, Menu, MenuItem, Panel, Point, Splitter, StatusBar,
    StatusPanel, TreeNode, TreeView, Ui,
};

const WIDTH: i32 = 620;
const HEIGHT: i32 = 320;
const MARGIN: i32 = 11;

#[derive(Clone)]
pub enum Msg {
    Filter(String),
    Category(Option<bevel::NodeId>),
    Selected(Option<usize>),
    ContextMenu(usize, Point),
    ToggleRead(usize),
    Open(usize),
}

#[derive(Clone)]
struct Entry {
    title: String,
    author: String,
    category: &'static str,
    read: bool,
}

pub struct App {
    form: FormId,
    entries: Vec<Entry>,
    filter: String,
    category: Option<&'static str>,
    shown: Vec<usize>,
    list: Handle<ListView<Msg>>,
    category_map: Vec<(bevel::NodeId, &'static str)>,
    status: Handle<StatusBar<Msg>>,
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

fn client_point(ui: &Ui<Msg>, form: FormId, list: Handle<ListView<Msg>>, point: Point) -> Point {
    let widget = ui
        .widget_rect(list)
        .map(|rect| rect.origin())
        .unwrap_or_default();
    let frame = ui
        .form_client_origin(form)
        .zip(ui.form_rect(form))
        .map(|(client, outer)| client - outer.origin())
        .unwrap_or_default();
    widget + point - frame
}

impl App {
    fn refresh(&mut self, ui: &mut Ui<Msg>) {
        let needle = self.filter.to_lowercase();
        self.shown = self
            .entries
            .iter()
            .enumerate()
            .filter(|(_, entry)| {
                (needle.is_empty()
                    || entry.title.to_lowercase().contains(&needle)
                    || entry.author.to_lowercase().contains(&needle))
                    && self
                        .category
                        .is_none_or(|category| entry.category == category)
            })
            .map(|(index, _)| index)
            .collect();
        let rows = self.shown.iter().map(|&index| {
            let entry = &self.entries[index];
            ListItem::new(&entry.title)
                .image(1)
                .subitem(&entry.author)
                .subitem(entry.category)
                .subitem(if entry.read { "Read" } else { "Unread" })
        });
        ui[self.list].set_items(rows);
        ui[self.status].set_text(0, format!("{} books shown", self.shown.len()));
    }
}

impl Application for App {
    type Message = Msg;

    fn init(ui: &mut Ui<Msg>) -> Self {
        let mut form = ui.form().caption("Library").client_size(WIDTH, HEIGHT);
        let form_id = form.id();
        let mut images = ImageList::new(16, 16);
        let folder = images.push(icon("folder"));
        let _book = images.push(icon("book"));

        let status = form.add(
            StatusBar::new()
                .align(Align::Bottom)
                .panel(StatusPanel::new("0 books shown").spring()),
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
                .on_change(Msg::Category),
        );
        let root = form.ui()[tree].add_root(TreeNode::new("Categories").key("all").image(folder));
        let mut category_map = Vec::new();
        for category in ["Fiction", "Nature", "Travel"] {
            let node = form.ui()[tree]
                .add_child(root, TreeNode::new(category).key(category).image(folder))
                .expect("the root accepts children");
            category_map.push((node, category));
        }
        form.ui()[tree].expand(root);
        form.ui()[tree].set_selected(Some(root));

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
        let filter = form.add_to(
            content,
            Panel::new()
                .align(Align::Top)
                .bevel_outer(Bevel::None)
                .bounds(0, 0, 0, 21),
        );
        form.add_to(filter, Label::new("Filter:").bounds(0, 4, 44, 14));
        form.add_to(
            filter,
            Edit::new("")
                .with_placeholder("Title or author")
                .anchors(bevel::Anchors::LEFT | bevel::Anchors::RIGHT)
                .bounds(48, 0, 359, 21)
                .on_change(Msg::Filter),
        );
        form.add_to(
            content,
            Panel::new()
                .align(Align::Top)
                .bevel_outer(Bevel::None)
                .bounds(0, 0, 0, 8),
        );
        form.add_to(
            content,
            LinkLabel::new("About the library")
                .always_underline(true)
                .align(Align::Bottom)
                .bounds(0, 0, 0, 16),
        );
        form.add_to(
            content,
            Panel::new()
                .align(Align::Bottom)
                .bevel_outer(Bevel::None)
                .bounds(0, 0, 0, 6),
        );
        let list = form.add_to(
            content,
            ListView::new()
                .with_style(ListViewStyle::Report)
                .small_images(images)
                .row_select(true)
                .column(Column::new("Title").with_width(160))
                .column(Column::new("Author").with_width(105))
                .column(Column::new("Category").with_width(75))
                .column(Column::new("Status").with_width(56))
                .on_change(Msg::Selected)
                .on_activate(Msg::Open)
                .on_context_menu(Msg::ContextMenu)
                .align(Align::Client),
        );

        let entries = vec![
            Entry {
                title: "The Quiet Garden".into(),
                author: "M. Hale".into(),
                category: "Fiction",
                read: true,
            },
            Entry {
                title: "Rivers of the North".into(),
                author: "A. J. Penn".into(),
                category: "Travel",
                read: false,
            },
            Entry {
                title: "A Field Guide to Birds".into(),
                author: "L. Morris".into(),
                category: "Nature",
                read: false,
            },
            Entry {
                title: "Letters from the Coast".into(),
                author: "S. Ward".into(),
                category: "Travel",
                read: true,
            },
            Entry {
                title: "Trees of the Valley".into(),
                author: "E. Shaw".into(),
                category: "Nature",
                read: false,
            },
        ];
        let mut app = App {
            form: form_id,
            entries,
            filter: String::new(),
            category: None,
            shown: Vec::new(),
            list,
            category_map,
            status,
        };
        app.refresh(ui);
        ui[list].set_selected(Some(0));
        app
    }

    fn update(&mut self, message: Msg, ui: &mut Ui<Msg>) {
        match message {
            Msg::Filter(text) => {
                self.filter = text;
                self.refresh(ui);
            }
            Msg::Category(node) => {
                self.category = node.and_then(|node| {
                    self.category_map
                        .iter()
                        .find(|(candidate, _)| *candidate == node)
                        .map(|(_, category)| *category)
                });
                self.refresh(ui);
            }
            Msg::Selected(row) => {
                let _ = row;
            }
            Msg::Open(row) => {
                if let Some(&index) = self.shown.get(row) {
                    self.entries[index].read = !self.entries[index].read;
                    self.refresh(ui);
                }
            }
            Msg::ContextMenu(row, point) => {
                let point = client_point(ui, self.form, self.list, point);
                let menu = Menu::new()
                    .item(MenuItem::new("&Toggle read").on_click(Msg::ToggleRead(row)))
                    .item(MenuItem::new("&Open").on_click(Msg::Open(row)));
                ui.popup_menu(self.form, menu, point);
            }
            Msg::ToggleRead(row) => {
                if let Some(&index) = self.shown.get(row) {
                    self.entries[index].read = !self.entries[index].read;
                    self.refresh(ui);
                }
            }
        }
    }
}

fn main() -> Result<(), bevel::Error> {
    bevel::run::<App>()
}
