//! Labels, link labels, edit fields and the multiline memo.

use bevel::{Anchors, Application, ColorRole, Edit, GroupBox, Image, Label, LinkLabel, Memo, Ui};

const WIDTH: i32 = 480;
const HEIGHT: i32 = 330;
const MARGIN: i32 = 11;

#[derive(Clone)]
pub enum Msg {
    Docs,
    NameChanged(String),
}

pub struct App {
    name: bevel::Handle<Edit<Msg>>,
}

fn book(link: bool) -> Image {
    let mut pixels = Vec::with_capacity(16 * 16 * 4);
    for y in 0..16 {
        for x in 0..16 {
            let page = (4..12).contains(&x) && (2..14).contains(&y);
            let spine = (4..6).contains(&x) && (2..14).contains(&y);
            let edge = ((x == 4 || x == 11) && (2..14).contains(&y))
                || ((y == 2 || y == 13) && (4..12).contains(&x));
            let line = page && !spine && (y == 5 || y == 8 || y == 11) && (7..10).contains(&x);
            let color = if spine {
                if link {
                    [0x20, 0x50, 0x90, 0xff]
                } else {
                    [0x20, 0x70, 0x30, 0xff]
                }
            } else if edge {
                [0x20, 0x20, 0x20, 0xff]
            } else if line {
                [0x90, 0x90, 0x90, 0xff]
            } else if page {
                [0xd8, 0xe8, 0xff, 0xff]
            } else {
                [0, 0, 0, 0]
            };
            pixels.extend_from_slice(&color);
        }
    }
    Image::from_rgba(16, 16, pixels).expect("a 16×16 book icon")
}

impl Application for App {
    type Message = Msg;

    fn init(ui: &mut Ui<Msg>) -> Self {
        let mut form = ui.form().caption("Text").client_size(WIDTH, HEIGHT);

        form.add(Label::new("A plain label").bounds(MARGIN, 15, 150, 14));
        form.add(
            Label::new("A bold label")
                .bold(true)
                .bounds(MARGIN, 43, 150, 14),
        );
        form.add(
            Label::new("Missing: key")
                .text_color(ColorRole::ErrorText)
                .bounds(MARGIN, 71, 150, 14),
        );
        form.add(
            Label::new("Secondary text")
                .text_color(ColorRole::GrayText)
                .bounds(MARGIN, 99, 150, 14),
        );
        form.add(
            Label::new("Ready")
                .image(book(false))
                .bounds(MARGIN, 123, 150, 16),
        );
        form.add(
            LinkLabel::new("Documentation")
                .image(book(true))
                .always_underline(true)
                .bounds(MARGIN, 147, 150, 16)
                .on_click(Msg::Docs),
        );

        let edit_x = 166;
        let edit_width = WIDTH - MARGIN - edit_x;
        let name = form.add(
            Edit::new("")
                .with_placeholder("Search books")
                .bounds(edit_x, 11, edit_width, 21)
                .on_change(Msg::NameChanged),
        );
        form.add(
            Edit::new("Read only")
                .read_only(true)
                .bounds(edit_x, 39, edit_width, 21),
        );
        form.add(
            Edit::new("secret")
                .password('*')
                .bounds(edit_x, 67, edit_width, 21),
        );

        let group = form.add(GroupBox::new("Notes").bounds(MARGIN, 169, WIDTH - 2 * MARGIN, 150));
        form.add_to(
            group,
            Memo::new("First line\nSecond line\n\nWord wrap is on by default.")
                .word_wrap(true)
                .with_scroll_bars(bevel::ScrollBars::Both)
                .anchors(Anchors::ALL)
                .bounds(MARGIN, 22, WIDTH - 2 * MARGIN - 2 * MARGIN, 117),
        );

        App { name }
    }

    fn update(&mut self, message: Msg, ui: &mut Ui<Msg>) {
        match message {
            Msg::Docs => {
                let label = format!("Help for {}", ui[self.name].text());
                let _ = label;
            }
            Msg::NameChanged(_) => {}
        }
    }
}

fn main() -> Result<(), bevel::Error> {
    bevel::run::<App>()
}
