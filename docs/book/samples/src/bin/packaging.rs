//! Window icons, the Linux application id and a release-mode Windows subsystem.

#![cfg_attr(
    all(not(debug_assertions), target_os = "windows"),
    windows_subsystem = "windows"
)]

use bevel::{Application, Button, Image, Ui};

pub struct App;

fn icon(size: i32) -> Image {
    let mut pixels = Vec::with_capacity((size * size * 4) as usize);
    for y in 0..size {
        for x in 0..size {
            let inside = x > size / 8 && y > size / 8 && x < size * 7 / 8 && y < size * 7 / 8;
            let stripe = (x + y) / (size / 4).max(1) % 2 == 0;
            pixels.extend_from_slice(if inside {
                if stripe {
                    &[0x20, 0x60, 0xb0, 0xff]
                } else {
                    &[0xe0, 0xee, 0xff, 0xff]
                }
            } else {
                &[0x10, 0x30, 0x60, 0xff]
            });
        }
    }
    Image::from_rgba(size as u32, size as u32, pixels).expect("an RGBA icon")
}

impl Application for App {
    type Message = ();

    fn app_id() -> Option<&'static str> {
        Some("notes")
    }

    fn init(ui: &mut Ui<()>) -> Self {
        let mut form = ui
            .form()
            .caption("Notes")
            .icon(icon(16))
            .taskbar_icon(icon(256))
            .size(420, 260);
        form.add(Button::new("&OK").default(true).bounds(12, 12, 90, 25));
        App
    }

    fn update(&mut self, _message: (), _ui: &mut Ui<()>) {}
}

fn main() -> Result<(), bevel::Error> {
    bevel::run::<App>()
}
