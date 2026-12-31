//! Push buttons, toggle buttons, check boxes and radio buttons.

use bevel::{Application, Button, CheckBox, CheckState, Image, RadioButton, Ui};

#[derive(Clone)]
pub enum Msg {
    Ok,
    Save,
    Bold(bool),
    Italic(bool),
    Small,
    Large,
}

fn icon() -> Image {
    let mut pixels = Vec::with_capacity(16 * 16 * 4);
    for y in 0..16 {
        for x in 0..16 {
            let edge = x == 0 || y == 0 || x == 15 || y == 15;
            pixels.extend_from_slice(if edge {
                &[0x20, 0x40, 0x80, 0xff]
            } else if (x / 4 + y / 4) % 2 == 0 {
                &[0x90, 0xc0, 0xf0, 0xff]
            } else {
                &[0xe0, 0xee, 0xff, 0xff]
            });
        }
    }
    Image::from_rgba(16, 16, pixels).expect("a 16×16 icon")
}

pub struct App;

impl Application for App {
    type Message = Msg;

    fn init(ui: &mut Ui<Msg>) -> Self {
        let mut form = ui.form().caption("Buttons").size(440, 300);

        form.add(
            Button::new("&OK")
                .default(true)
                .bounds(12, 12, 90, 25)
                .on_click(Msg::Ok),
        );
        form.add(
            Button::new("&Save")
                .image(icon())
                .bounds(112, 12, 110, 25)
                .on_click(Msg::Save),
        );
        form.add(
            Button::new("Cancel")
                .cancel(true)
                .enabled(false)
                .bounds(232, 12, 90, 25)
                .on_click(Msg::Ok),
        );
        form.add(
            Button::new("&Bold")
                .toggle(true)
                .checked(true)
                .bounds(12, 52, 90, 25)
                .on_toggle(Msg::Bold),
        );
        form.add(
            Button::new("&Italic")
                .toggle(true)
                .bounds(112, 52, 90, 25)
                .on_toggle(Msg::Italic),
        );

        form.add(
            CheckBox::new("&Show grid")
                .checked(true)
                .bounds(12, 96, 180, 19)
                .on_change(Msg::Italic),
        );
        form.add(
            CheckBox::new("&Wrap lines")
                .bounds(12, 122, 180, 19)
                .on_change(Msg::Italic),
        );
        form.add(
            CheckBox::new("&Mixed")
                .allow_grayed(true)
                .state(CheckState::Grayed)
                .bounds(12, 148, 180, 19)
                .on_change(Msg::Italic),
        );
        form.add(
            CheckBox::new("&Locked")
                .checked(true)
                .enabled(false)
                .bounds(12, 174, 180, 19),
        );

        form.add(
            RadioButton::new("&Small")
                .checked(true)
                .bounds(240, 96, 160, 19)
                .on_select(Msg::Small),
        );
        form.add(
            RadioButton::new("&Large")
                .bounds(240, 122, 160, 19)
                .on_select(Msg::Large),
        );
        form.add(
            RadioButton::new("&Custom")
                .enabled(false)
                .bounds(240, 148, 160, 19)
                .on_select(Msg::Large),
        );

        App
    }

    fn update(&mut self, _message: Msg, _ui: &mut Ui<Msg>) {}
}

fn main() -> Result<(), bevel::Error> {
    bevel::run::<App>()
}
