//! A searchable picker with a filter box, icons and detail text.

use bevel::{Application, Button, Handle, Image, Label, PickList, PickRow, Ui};

#[derive(Clone)]
pub enum Msg {
    Open,
    Picked(usize),
    Canceled,
}

fn icon(color: [u8; 4]) -> Image {
    let mut pixels = Vec::with_capacity(16 * 16 * 4);
    for y in 0..16 {
        for x in 0..16 {
            let edge = x == 0 || y == 0 || x == 15 || y == 15;
            pixels.extend_from_slice(if edge {
                &[0x20, 0x20, 0x20, 0xff]
            } else if (x + y) % 4 == 0 {
                &[0xff, 0xff, 0xff, 0xff]
            } else {
                &color
            });
        }
    }
    Image::from_rgba(16, 16, pixels).expect("a 16×16 icon")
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
        let mut form = ui.form().caption("Searchable picker").size(420, 220);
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
                .image(icon([0x50, 0xa0, 0x60, 0xff])),
            PickRow::new("Letters from the Coast")
                .detail("Travel")
                .image(icon([0x40, 0x70, 0xc0, 0xff])),
            PickRow::new("Quiet Garden")
                .detail("Fiction")
                .image(icon([0xa0, 0x70, 0xb0, 0xff])),
            PickRow::new("Rivers of the North")
                .detail("Travel")
                .image(icon([0x40, 0x80, 0xa0, 0xff])),
            PickRow::new("Trees of the Valley")
                .detail("Nature")
                .image(icon([0x60, 0x90, 0x40, 0xff])),
        ];
        let button = form.add(
            Button::new("&Choose a book...")
                .bounds(12, 12, 150, 25)
                .on_click(Msg::Open),
        );
        let label = form.add(Label::new("No book chosen.").bounds(12, 52, 340, 16));
        let pick = form.add(
            PickList::new()
                .rows(rows)
                .visible_rows(6)
                .width(260)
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
