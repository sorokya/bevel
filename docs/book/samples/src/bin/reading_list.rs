//! The guide's first app: a small reading list that grows through the chapter.

use bevel::{
    Align, Anchors, Application, Bevel, Button, Column, Edit, FormId, Handle, Image, Label,
    ListItem, ListView, ListViewStyle, Panel, StatusBar, StatusPanel, Ui,
};

const WIDTH: i32 = 520;
const HEIGHT: i32 = 320;
const MARGIN: i32 = 11;
const BUTTON_WIDTH: i32 = 75;
const BUTTON_HEIGHT: i32 = 23;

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

fn icon(kind: &str) -> Image {
    let mut pixels = vec![0u8; 16 * 16 * 4];
    let mut put = |x: i32, y: i32, color: [u8; 4]| {
        if (0..16).contains(&x) && (0..16).contains(&y) {
            let at = ((y * 16 + x) * 4) as usize;
            pixels[at..at + 4].copy_from_slice(&color);
        }
    };
    let blue = [0x18, 0x40, 0x90, 0xff];
    let green = [0x20, 0x80, 0x30, 0xff];
    let red = [0xb0, 0x20, 0x20, 0xff];
    match kind {
        "add" => {
            for i in 4..12 {
                put(i, 7, blue);
                put(i, 8, blue);
                put(7, i, blue);
                put(8, i, blue);
            }
        }
        "read" => {
            for (x, y) in [
                (3, 8),
                (4, 9),
                (5, 10),
                (6, 9),
                (7, 8),
                (8, 7),
                (9, 6),
                (10, 5),
                (11, 4),
            ] {
                put(x, y, green);
                put(x, y + 1, green);
                put(x + 1, y, green);
            }
        }
        _ => {
            for i in 0..9 {
                put(3 + i, 3 + i, red);
                put(4 + i, 3 + i, red);
                put(12 - i, 3 + i, red);
                put(11 - i, 3 + i, red);
            }
        }
    }
    Image::from_rgba(16, 16, pixels).expect("a 16×16 icon")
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
        let mut form = ui.form().caption("Reading List").client_size(WIDTH, HEIGHT);

        let top = form.add(Panel::new().align(Align::Top).bounds(0, 0, 0, 73));
        form.add_to(top, Label::new("Title:").bounds(MARGIN, 15, 40, 14));
        let title = form.add_to(
            top,
            Edit::new("")
                .with_placeholder("Book title")
                .anchors(Anchors::LEFT | Anchors::RIGHT)
                .bounds(55, 11, 371, 21),
        );
        form.add_to(top, Label::new("Author:").bounds(MARGIN, 44, 40, 14));
        let author = form.add_to(
            top,
            Edit::new("")
                .with_placeholder("Author name")
                .anchors(Anchors::LEFT | Anchors::RIGHT)
                .bounds(55, 40, 371, 21),
        );
        let button_x = WIDTH - MARGIN - BUTTON_WIDTH;
        form.add_to(
            top,
            Button::new("&Add")
                .image(icon("add"))
                .anchors(Anchors::RIGHT)
                .bounds(button_x, 10, BUTTON_WIDTH, BUTTON_HEIGHT)
                .on_click(Msg::Add),
        );
        form.add_to(
            top,
            Button::new("&Read")
                .image(icon("read"))
                .anchors(Anchors::RIGHT)
                .bounds(button_x, 39, BUTTON_WIDTH, BUTTON_HEIGHT)
                .on_click(Msg::MarkRead),
        );

        let body = form.add(Panel::new().align(Align::Client).bevel_outer(Bevel::None));
        let footer = form.add_to(
            body,
            Panel::new()
                .align(Align::Bottom)
                .bevel_outer(Bevel::None)
                .bounds(0, 0, 0, 34),
        );
        form.add_to(
            footer,
            Button::new("Remove")
                .image(icon("remove"))
                .bounds(button_x, 0, BUTTON_WIDTH, BUTTON_HEIGHT)
                .on_click(Msg::Remove),
        );
        let list = form.add_to(
            body,
            ListView::new()
                .with_style(ListViewStyle::Report)
                .row_select(true)
                .column(Column::new("Title").with_width(240))
                .column(Column::new("Author").with_width(160))
                .column(Column::new("Status").with_width(80))
                .on_change(Msg::Selected)
                .on_activate(Msg::Open)
                .bounds(MARGIN, 8, WIDTH - 2 * MARGIN, 176)
                .anchors(Anchors::ALL),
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
