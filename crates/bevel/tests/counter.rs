//! The original `hello` counter app (Wine's MS Sans Serif and the shared speech-bubble
//! icon), moved here when `examples/hello` became the font-free newcomer app. The
//! snapshot in `tests/snapshots/counter_3.png` is the unchanged one from that example.

#![cfg(not(target_arch = "wasm32"))]

use bevel::{Application, Button, Font, Handle, Label, Point, Theme, Ui, testing::Harness};

#[path = "../../../examples/shared/app_icons.rs"]
mod app_icons;

const FONT: &[u8] = include_bytes!("../../../assets/fonts/wine-ms-sans-serif.bvf");

#[derive(Debug, Clone)]
enum Msg {
    Increment,
}

struct App {
    count: i32,
    label: Handle<Label>,
}

impl Application for App {
    type Message = Msg;

    fn init(ui: &mut Ui<Msg>) -> Self {
        ui.set_font(Font::from_bytes(FONT).expect("the bundled font is valid"));
        ui.set_theme(Theme::classic());
        let mut form = ui
            .form()
            .caption("Hello")
            .icon(app_icons::hello())
            .size(300, 200);
        let label = form.add(Label::new("0").bounds(10, 10, 100, 20));
        form.add(
            Button::new("&Increment")
                .bounds(10, 40, 75, 23)
                .on_click(Msg::Increment),
        );
        App { count: 0, label }
    }

    fn update(&mut self, msg: Msg, ui: &mut Ui<Msg>) {
        match msg {
            Msg::Increment => {
                self.count += 1;
                ui[self.label].set_caption(self.count.to_string());
            }
        }
    }
}

#[test]
fn increment_counts_clicks() {
    let mut harness = Harness::<App>::new(320, 240).expect("a GPU adapter");
    let label = harness.app().label;
    // The form cascades to (8, 8); its client area starts 4 px (border) and 19 px
    // (border + caption + line) in, and the button is at (10, 40), 75×23.
    let center = Point::new(8 + 4 + 10 + 37, 8 + 4 + 19 + 40 + 11);
    for _ in 0..3 {
        harness.click(center);
    }
    assert_eq!(harness.app().count, 3);
    assert_eq!(harness.ui()[label].caption(), "3");
    harness.assert_snapshot("counter_3");
}
