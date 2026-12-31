//! Focus help, radio groups, Esc on an edit box and Enter/Esc buttons.

use bevel::{Application, Button, Edit, Handle, Label, RadioButton, Ui, WidgetId};

const WIDTH: i32 = 440;
const HEIGHT: i32 = 219;
const MARGIN: i32 = 11;
const BUTTON_WIDTH: i32 = 75;
const BUTTON_HEIGHT: i32 = 23;

#[derive(Clone)]
pub enum Msg {
    Focus(Option<WidgetId>, Option<WidgetId>),
    Clear,
    Escape,
    Accept,
}

pub struct App {
    help: Handle<Label>,
    filter: Handle<Edit<Msg>>,
    name: Handle<Edit<Msg>>,
    comment: Handle<Edit<Msg>>,
}

impl Application for App {
    type Message = Msg;

    fn init(ui: &mut Ui<Msg>) -> Self {
        let mut form = ui
            .form()
            .caption("Keyboard")
            .client_size(WIDTH, HEIGHT)
            .on_focus_change(Msg::Focus)
            .on_key(|event| match event.key {
                bevel::Key::Escape => Some(Msg::Escape),
                _ => None,
            });

        let filter = form.add(
            Edit::new("")
                .with_placeholder("Type to filter (Esc clears)")
                .bounds(MARGIN, MARGIN, WIDTH - 2 * MARGIN, 21)
                .on_escape(Msg::Clear),
        );
        let edit_x = 100;
        let edit_width = WIDTH - MARGIN - edit_x;
        let name = form.add(Edit::new("Reader").bounds(edit_x, 44, edit_width, 21));
        let comment = form.add(
            Edit::new("")
                .with_placeholder("Comment")
                .bounds(edit_x, 72, edit_width, 21),
        );
        form.add(Label::new("Name:").bounds(MARGIN, 48, 80, 14));
        form.add(Label::new("Comment:").bounds(MARGIN, 76, 80, 14));

        form.add(
            RadioButton::new("&Small")
                .checked(true)
                .bounds(MARGIN, 106, 90, 19),
        );
        form.add(RadioButton::new("&Medium").bounds(116, 106, 90, 19));
        form.add(
            RadioButton::new("&Large")
                .start_group(true)
                .bounds(221, 106, 90, 19),
        );
        form.add(RadioButton::new("&Huge").bounds(326, 106, 90, 19));

        let help = form.add(
            Label::new("Focus help appears here.")
                .word_wrap(true)
                .bounds(MARGIN, 136, WIDTH - 2 * MARGIN, 36),
        );
        let cancel_x = WIDTH - MARGIN - BUTTON_WIDTH;
        let ok_x = cancel_x - 8 - BUTTON_WIDTH;
        form.add(
            Button::new("&OK")
                .default(true)
                .bounds(ok_x, 185, BUTTON_WIDTH, BUTTON_HEIGHT)
                .on_click(Msg::Accept),
        );
        form.add(
            Button::new("Cancel")
                .cancel(true)
                .bounds(cancel_x, 185, BUTTON_WIDTH, BUTTON_HEIGHT)
                .on_click(Msg::Escape),
        );

        App {
            help,
            filter,
            name,
            comment,
        }
    }

    fn update(&mut self, message: Msg, ui: &mut Ui<Msg>) {
        match message {
            Msg::Focus(old, new) => {
                let text = match new {
                    Some(id) if id == self.filter.id() => "Filter: type text, Esc clears the box.",
                    Some(id) if id == self.name.id() => "Name: shown on your reading list.",
                    Some(id) if id == self.comment.id() => "Comment: private notes.",
                    Some(_) => "A control has focus.",
                    None => match old {
                        Some(_) => "Nothing has focus.",
                        None => "Focus help appears here.",
                    },
                };
                ui[self.help].set_caption(text);
            }
            Msg::Clear => {
                ui[self.filter].set_text("");
            }
            Msg::Escape => {
                ui[self.help].set_caption("Esc reached the form's on_key handler.");
            }
            Msg::Accept => {
                ui[self.help].set_caption("OK accepted the form.");
            }
        }
    }
}

fn main() -> Result<(), bevel::Error> {
    bevel::run::<App>()
}
