//! The guide's first app: a small reading list that grows through the chapter.

use bevel::{
    Align, Anchors, Application, Bevel, Button, Column, Edit, FormId, Handle, Label, ListItem,
    ListView, ListViewStyle, Panel, StatusBar, StatusPanel, Ui,
};

#[derive(Clone)]
pub enum Msg {
    Add,
    Remove,
    MarkRead,
    Selected(Option<usize>),
    Open(usize),
    Exit,
}

#[derive(Clone)]
struct Book {
    title: String,
    author: String,
    read: bool,
}

pub struct App {
    form: FormId,
    books: Vec<Book>,
    selected: Option<usize>,
    title: Handle<Edit<Msg>>,
    author: Handle<Edit<Msg>>,
    list: Handle<ListView<Msg>>,
    status: Handle<StatusBar<Msg>>,
}

impl App {
    fn refresh(&mut self, ui: &mut Ui<Msg>) {
        let rows = self.books.iter().map(|book| {
            ListItem::new(&book.title)
                .subitem(&book.author)
                .subitem(if book.read { "Read" } else { "Unread" })
        });
        ui[self.list].set_items(rows);
        ui[self.list].set_selected(self.selected);
        let read = self.books.iter().filter(|book| book.read).count();
        ui[self.status].set_text(0, format!("{} books, {} read", self.books.len(), read));
    }
}

impl Application for App {
    type Message = Msg;

    fn init(ui: &mut Ui<Msg>) -> Self {
        let mut form = ui.form().caption("Reading List").size(600, 420);

        let top = form.add(Panel::new().align(Align::Top).bounds(0, 0, 0, 76));
        form.add_to(top, Label::new("Title:").bounds(12, 14, 44, 14));
        let title = form.add_to(
            top,
            Edit::new("")
                .with_placeholder("Book title")
                .anchors(Anchors::LEFT | Anchors::RIGHT)
                .bounds(58, 10, 300, 21),
        );
        form.add_to(top, Label::new("Author:").bounds(12, 44, 44, 14));
        let author = form.add_to(
            top,
            Edit::new("")
                .with_placeholder("Author name")
                .anchors(Anchors::LEFT | Anchors::RIGHT)
                .bounds(58, 40, 300, 21),
        );
        form.add_to(
            top,
            Button::new("&Add")
                .anchors(Anchors::RIGHT)
                .bounds(430, 10, 90, 23)
                .on_click(Msg::Add),
        );
        form.add_to(
            top,
            Button::new("&Mark read")
                .anchors(Anchors::RIGHT)
                .bounds(430, 40, 90, 23)
                .on_click(Msg::MarkRead),
        );

        let body = form.add(Panel::new().align(Align::Client).bevel_outer(Bevel::None));
        let list = form.add_to(
            body,
            ListView::new()
                .with_style(ListViewStyle::Report)
                .row_select(true)
                .column(Column::new("Title").with_width(240))
                .column(Column::new("Author").with_width(160))
                .column(Column::new("Status").with_width(90))
                .on_change(Msg::Selected)
                .on_activate(Msg::Open)
                .bounds(8, 8, 540, 250)
                .anchors(Anchors::ALL),
        );
        form.add_to(
            body,
            Button::new("&Remove")
                .anchors(Anchors::RIGHT | Anchors::BOTTOM)
                .bounds(470, 262, 90, 23)
                .on_click(Msg::Remove),
        );

        let status = form.add(
            StatusBar::new()
                .align(Align::Bottom)
                .panel(StatusPanel::new("0 books, 0 read").spring()),
        );

        let books = vec![
            Book {
                title: "The Quiet Garden".into(),
                author: "M. Hale".into(),
                read: true,
            },
            Book {
                title: "Rivers of the North".into(),
                author: "A. J. Penn".into(),
                read: false,
            },
            Book {
                title: "A Field Guide to Birds".into(),
                author: "L. Morris".into(),
                read: false,
            },
            Book {
                title: "Letters from the Coast".into(),
                author: "S. Ward".into(),
                read: true,
            },
        ];
        let mut app = App {
            form: form.id(),
            books,
            selected: Some(0),
            title,
            author,
            list,
            status,
        };
        app.refresh(ui);
        app
    }

    fn update(&mut self, message: Msg, ui: &mut Ui<Msg>) {
        match message {
            Msg::Selected(row) => self.selected = row,
            Msg::Add => {
                let title = ui[self.title].text().trim().to_owned();
                let author = ui[self.author].text().trim().to_owned();
                if title.is_empty() {
                    return;
                }
                self.books.push(Book {
                    title,
                    author: if author.is_empty() {
                        "Unknown".into()
                    } else {
                        author
                    },
                    read: false,
                });
                self.selected = Some(self.books.len() - 1);
                ui[self.title].set_text("");
                ui[self.author].set_text("");
                self.refresh(ui);
            }
            Msg::Remove => {
                if let Some(row) = self.selected.take()
                    && row < self.books.len()
                {
                    self.books.remove(row);
                    if !self.books.is_empty() {
                        self.selected = Some(row.min(self.books.len() - 1));
                    }
                    self.refresh(ui);
                }
            }
            Msg::MarkRead => {
                if let Some(row) = self.selected
                    && let Some(book) = self.books.get_mut(row)
                {
                    book.read = true;
                    self.refresh(ui);
                }
            }
            Msg::Open(row) => {
                if let Some(book) = self.books.get_mut(row) {
                    book.read = !book.read;
                    self.selected = Some(row);
                    self.refresh(ui);
                }
            }
            Msg::Exit => {
                let form = self.form;
                ui.close(form);
            }
        }
    }
}

fn main() -> Result<(), bevel::Error> {
    bevel::run::<App>()
}
