//! Labels, link labels, edit fields and the multiline memo.

use bevel::{Application, ColorRole, Edit, GroupBox, Image, Label, LinkLabel, Memo, Ui};

#[derive(Clone)]
pub enum Msg {
    Docs,
    NameChanged(String),
}

pub struct App {
    name: bevel::Handle<Edit<Msg>>,
}

fn icon() -> Image {
    let mut pixels = Vec::with_capacity(16 * 16 * 4);
    for y in 0..16 {
        for x in 0..16 {
            let edge = x == 0 || y == 0 || x == 15 || y == 15;
            let inner = (x + y) % 5 == 0;
            pixels.extend_from_slice(if edge {
                &[0x20, 0x40, 0x80, 0xff]
            } else if inner {
                &[0x90, 0xc0, 0xf0, 0xff]
            } else {
                &[0xe0, 0xee, 0xff, 0xff]
            });
        }
    }
    Image::from_rgba(16, 16, pixels).expect("a 16×16 icon")
}

impl Application for App {
    type Message = Msg;

    fn init(ui: &mut Ui<Msg>) -> Self {
        let mut form = ui.form().caption("Text").size(480, 360);

        form.add(Label::new("A plain label").bounds(12, 12, 140, 14));
        form.add(
            Label::new("A bold label")
                .bold(true)
                .bounds(12, 32, 140, 14),
        );
        form.add(
            Label::new("Missing: key")
                .text_color(ColorRole::ErrorText)
                .bounds(12, 52, 140, 14),
        );
        form.add(
            Label::new("Secondary text")
                .text_color(ColorRole::GrayText)
                .bounds(12, 72, 140, 14),
        );
        form.add(Label::new("Ready").image(icon()).bounds(12, 98, 120, 16));
        form.add(
            LinkLabel::new("Documentation")
                .image(icon())
                .always_underline(true)
                .bounds(12, 124, 150, 16)
                .on_click(Msg::Docs),
        );

        let name = form.add(
            Edit::new("")
                .with_placeholder("Search books")
                .bounds(170, 10, 220, 21)
                .on_change(Msg::NameChanged),
        );
        form.add(
            Edit::new("Read only")
                .read_only(true)
                .bounds(170, 38, 220, 21),
        );
        form.add(Edit::new("secret").password('*').bounds(170, 66, 220, 21));

        let group = form.add(GroupBox::new("Notes").bounds(12, 146, 378, 160));
        form.add_to(
            group,
            Memo::new("First line\nSecond line\n\nWord wrap is on by default.")
                .word_wrap(true)
                .with_scroll_bars(bevel::ScrollBars::Both)
                .bounds(10, 20, 358, 130),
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
