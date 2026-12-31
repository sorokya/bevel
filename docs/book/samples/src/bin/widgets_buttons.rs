//! Push buttons, toggle buttons, check boxes and radio buttons.

use bevel::{Application, Button, CheckBox, CheckState, Image, RadioButton, Ui};

const WIDTH: i32 = 263;
const HEIGHT: i32 = 183;
const MARGIN: i32 = 11;
const BUTTON_WIDTH: i32 = 75;
const BUTTON_HEIGHT: i32 = 23;

#[derive(Clone)]
pub enum Msg {
    Ok,
    Save,
    Bold(bool),
    Italic(bool),
    Small,
    Large,
}

fn save_icon() -> Image {
    let mut pixels = vec![0u8; 16 * 16 * 4];
    let mut put = |x: i32, y: i32, color: [u8; 4]| {
        if (0..16).contains(&x) && (0..16).contains(&y) {
            let at = ((y * 16 + x) * 4) as usize;
            pixels[at..at + 4].copy_from_slice(&color);
        }
    };
    for y in 2..14 {
        for x in 2..14 {
            put(x, y, [0x28, 0x50, 0x98, 0xff]);
        }
    }
    for y in 5..12 {
        for x in 4..12 {
            put(x, y, [0xe8, 0xf0, 0xff, 0xff]);
        }
    }
    for x in 4..12 {
        put(x, 5, [0x20, 0x20, 0x20, 0xff]);
        put(x, 11, [0x20, 0x20, 0x20, 0xff]);
    }
    for y in 7..10 {
        put(7, y, [0x20, 0x80, 0x30, 0xff]);
        put(8, y, [0x20, 0x80, 0x30, 0xff]);
    }
    Image::from_rgba(16, 16, pixels).expect("a 16×16 save icon")
}

pub struct App;

impl Application for App {
    type Message = Msg;

    fn init(ui: &mut Ui<Msg>) -> Self {
        let mut form = ui.form().caption("Buttons").client_size(WIDTH, HEIGHT);

        let right = WIDTH - MARGIN - BUTTON_WIDTH;
        form.add(
            Button::new("&OK")
                .default(true)
                .bounds(MARGIN, 11, BUTTON_WIDTH, BUTTON_HEIGHT)
                .on_click(Msg::Ok),
        );
        form.add(
            Button::new("&Save")
                .image(save_icon())
                .bounds(MARGIN + 83, 11, BUTTON_WIDTH, BUTTON_HEIGHT)
                .on_click(Msg::Save),
        );
        form.add(
            Button::new("Cancel")
                .cancel(true)
                .enabled(false)
                .bounds(right, 11, BUTTON_WIDTH, BUTTON_HEIGHT)
                .on_click(Msg::Ok),
        );
        form.add(
            Button::new("&Bold")
                .toggle(true)
                .checked(true)
                .bounds(MARGIN, 40, BUTTON_WIDTH, BUTTON_HEIGHT)
                .on_toggle(Msg::Bold),
        );
        form.add(
            Button::new("&Italic")
                .toggle(true)
                .bounds(MARGIN + 83, 40, BUTTON_WIDTH, BUTTON_HEIGHT)
                .on_toggle(Msg::Italic),
        );

        form.add(
            CheckBox::new("&Show grid")
                .checked(true)
                .bounds(MARGIN, 75, 118, 19)
                .on_change(Msg::Italic),
        );
        form.add(
            CheckBox::new("&Wrap lines")
                .bounds(MARGIN, 101, 118, 19)
                .on_change(Msg::Italic),
        );
        form.add(
            CheckBox::new("&Mixed")
                .allow_grayed(true)
                .state(CheckState::Grayed)
                .bounds(MARGIN, 127, 118, 19)
                .on_change(Msg::Italic),
        );
        form.add(
            CheckBox::new("&Locked")
                .checked(true)
                .enabled(false)
                .bounds(MARGIN, 153, 118, 19),
        );

        let radio_x = 143;
        form.add(
            RadioButton::new("&Small")
                .checked(true)
                .bounds(radio_x, 75, 109, 19)
                .on_select(Msg::Small),
        );
        form.add(
            RadioButton::new("&Large")
                .bounds(radio_x, 101, 109, 19)
                .on_select(Msg::Large),
        );
        form.add(
            RadioButton::new("&Custom")
                .enabled(false)
                .bounds(radio_x, 127, 109, 19)
                .on_select(Msg::Large),
        );

        App
    }

    fn update(&mut self, _message: Msg, _ui: &mut Ui<Msg>) {}
}

fn main() -> Result<(), bevel::Error> {
    bevel::run::<App>()
}
