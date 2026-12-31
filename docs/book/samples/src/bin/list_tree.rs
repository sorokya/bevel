//! A tree of categories beside a filtered report list with a context menu.

use bevel::{
    Align, Anchors, Application, Column, Edit, FormId, Handle, Label, LinkLabel, ListItem,
    ListView, ListViewStyle, Menu, MenuItem, Panel, Point, Splitter, StatusBar, StatusPanel,
    TreeNode, TreeView, Ui,
};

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

fn client_point(
    ui: &Ui<Msg>,
    form: FormId,
    list: Handle<ListView<Msg>>,
    point: bevel::Point,
) -> bevel::Point {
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
        let mut form = ui.form().caption("Library").size(740, 460);
        let form_id = form.id();

        let tree = form.add(
            TreeView::new()
                .align(Align::Left)
                .bounds(0, 0, 190, 0)
                .on_change(Msg::Category),
        );
        let root = form.ui()[tree].add_root(TreeNode::new("Categories").key("all"));
        let mut category_map = Vec::new();
        for category in ["Fiction", "Nature", "Travel"] {
            let node = form.ui()[tree]
                .add_child(root, TreeNode::new(category).key(category))
                .expect("the root accepts children");
            category_map.push((node, category));
        }
        form.ui()[tree].expand(root);
        form.ui()[tree].set_selected(Some(root));

        form.add(Splitter::new());

        let right = form.add(
            Panel::new()
                .align(Align::Client)
                .bevel_outer(bevel::Bevel::None),
        );
        form.add_to(right, Label::new("Filter:").bounds(8, 12, 40, 14));
        form.add_to(
            right,
            Edit::new("")
                .with_placeholder("Title or author")
                .anchors(Anchors::LEFT | Anchors::RIGHT | Anchors::TOP)
                .bounds(52, 8, 380, 21)
                .on_change(Msg::Filter),
        );
        let list = form.add_to(
            right,
            ListView::new()
                .with_style(ListViewStyle::Report)
                .row_select(true)
                .column(Column::new("Title").with_width(190))
                .column(Column::new("Author").with_width(120))
                .column(Column::new("Category").with_width(80))
                .column(Column::new("Status").with_width(60))
                .on_change(Msg::Selected)
                .on_activate(Msg::Open)
                .on_context_menu(Msg::ContextMenu)
                .bounds(8, 38, 480, 300)
                .anchors(Anchors::ALL),
        );
        form.add_to(
            right,
            LinkLabel::new("About the library")
                .always_underline(true)
                .bounds(8, 346, 140, 16),
        );
        let status = form.add(
            StatusBar::new()
                .align(bevel::Align::Bottom)
                .panel(StatusPanel::new("0 books shown").spring()),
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
