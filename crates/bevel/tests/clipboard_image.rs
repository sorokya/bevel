//! The picture clipboard: RGBA copies go out to the (fake) system clipboard and come back
//! as the same pixels.

#![cfg(not(target_arch = "wasm32"))]

use bevel::testing::Harness;
use bevel::{Application, Image, Ui};

struct App;

impl Application for App {
    type Message = ();
    fn init(_ui: &mut Ui<()>) -> Self {
        App
    }
    fn update(&mut self, _message: (), _ui: &mut Ui<()>) {}
}

fn pixels(image: &Image) -> (u32, u32, Vec<u8>) {
    (image.width(), image.height(), image.rgba().to_vec())
}

#[test]
fn copy_and_paste_an_rgba_picture_through_the_fake_clipboard() {
    let image = Image::from_rgba(
        3,
        2,
        vec![
            255, 0, 0, 255, 0, 255, 0, 255, 0, 0, 255, 128, 10, 20, 30, 255, 40, 50, 60, 0, 70, 80,
            90, 255,
        ],
    )
    .expect("3x2 RGBA picture");
    let mut h = Harness::<App>::new(160, 120).expect("headless bevel");
    h.ui().set_clipboard_image(image.clone());
    assert!(h.ui().clipboard_has_image());
    let _ = h.render();
    let on_clipboard = h
        .clipboard_image()
        .expect("picture left the UI for the clipboard");
    assert_eq!(pixels(&on_clipboard), pixels(&image));

    // A fresh app reads the picture back through Ui without touching the real clipboard.
    let mut other = Harness::<App>::new(160, 120).expect("headless bevel");
    other.set_clipboard_image(image.clone());
    let pasted = other.ui().clipboard_image().expect("picture pasted");
    assert_eq!(pixels(&pasted), pixels(&image));
    assert!(other.ui().clipboard_has_image());

    // Text replaces the picture, as the system clipboard has one payload at a time.
    other.ui().set_clipboard_text("hello");
    let _ = other.render();
    assert!(other.ui().clipboard_image().is_none());
}
