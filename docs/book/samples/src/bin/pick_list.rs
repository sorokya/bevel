//! A searchable picker with a filter box, icons and detail text.

use bevel::{Application, Button, Handle, Image, Label, PickList, PickRow, Ui};

const WIDTH: i32 = 292;
const HEIGHT: i32 = 160;
const MARGIN: i32 = 11;

#[derive(Clone)]
pub enum Msg {
    Open,
    Picked(usize),
    Canceled,
}

fn book(color: [u8; 4]) -> Image {
    let mut pixels = vec![0u8; 16 * 16 * 4];
    for y in 2..14 {
        for x in 4..12 {
            let at = ((y * 16 + x) * 4) as usize;
            let pixel = if x == 4 || x == 5 {
                [0x20, 0x20, 0x20, 0xff]
            } else if x == 11 || y == 2 || y == 13 {
                [0x40, 0x40, 0x40, 0xff]
            } else if (y == 5 || y == 8 || y == 11) && (7..10).contains(&x) {
                [0xf0, 0xf0, 0xf0, 0xff]
            } else {
                color
            };
            pixels[at..at + 4].copy_from_slice(&pixel);
        }
    }
    Image::from_rgba(16, 16, pixels).expect("a 16×16 book icon")
}

pub struct App {
    pick: Handle<PickList<Msg>>,
    button: Handle<Button<Msg>>,
    label: Handle<Label>,
    titles: Vec<&'static str>,
}

impl Application for App {
    type Message = Msg;

    fn init(ui: &mut Ui<Msg>) -> Self {
        let mut form = ui
            .form()
            .caption("Searchable picker")
            .client_size(WIDTH, HEIGHT);
        let titles = vec![
            "Field Guide to Birds",
            "Letters from the Coast",
            "Quiet Garden",
            "Rivers of the North",
            "Trees of the Valley",
        ];
        let rows = vec![
            PickRow::new("Field Guide to Birds")
                .detail("Nature")
                .image(book([0x50, 0xa0, 0x60, 0xff])),
            PickRow::new("Letters from the Coast")
                .detail("Travel")
                .image(book([0x40, 0x70, 0xc0, 0xff])),
            PickRow::new("Quiet Garden")
                .detail("Fiction")
                .image(book([0xa0, 0x70, 0xb0, 0xff])),
            PickRow::new("Rivers of the North")
                .detail("Travel")
                .image(book([0x40, 0x80, 0xa0, 0xff])),
            PickRow::new("Trees of the Valley")
                .detail("Nature")
                .image(book([0x60, 0x90, 0x40, 0xff])),
        ];
        let button = form.add(
            Button::new("&Choose...")
                .bounds(MARGIN, MARGIN, 75, 23)
                .on_click(Msg::Open),
        );
        let label = form.add(Label::new("No book chosen.").bounds(94, 15, WIDTH - MARGIN - 94, 16));
        let pick = form.add(
            PickList::new()
                .rows(rows)
                .visible_rows(6)
                .width(WIDTH - 2 * MARGIN)
                .image_size(16)
                .with_placeholder("Filter books")
                .on_pick(Msg::Picked)
                .on_cancel(Msg::Canceled),
        );
        App {
            pick,
            button,
            label,
            titles,
        }
    }

    fn update(&mut self, message: Msg, ui: &mut Ui<Msg>) {
        match message {
            Msg::Open => {
                let pick = self.pick;
                let button = self.button;
                ui.open_pick_list_below(pick, button);
            }
            Msg::Picked(row) => {
                let title = self.titles.get(row).copied().unwrap_or("a book");
                ui[self.label].set_caption(format!("Chosen: {title}"));
            }
            Msg::Canceled => {
                ui[self.label].set_caption("Choice canceled.");
            }
        }
    }
}

fn main() -> Result<(), bevel::Error> {
    bevel::run::<App>()
}
