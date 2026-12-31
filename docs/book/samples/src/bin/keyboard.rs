//! Focus help, radio groups, Esc on an edit box and Enter/Esc buttons.

use bevel::{Application, Button, Edit, Handle, Label, RadioButton, Ui, WidgetId};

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
            .size(480, 300)
            .on_focus_change(Msg::Focus)
            .on_key(|event| match event.key {
                bevel::Key::Escape => Some(Msg::Escape),
                _ => None,
            });

        let filter = form.add(
            Edit::new("")
                .with_placeholder("Type to filter (Esc clears)")
                .bounds(12, 12, 260, 21)
                .on_escape(Msg::Clear),
        );
        let name = form.add(Edit::new("Reader").bounds(105, 46, 250, 21));
        let comment = form.add(
            Edit::new("")
                .with_placeholder("Comment")
                .bounds(105, 76, 250, 21),
        );
        form.add(Label::new("Name:").bounds(12, 50, 80, 14));
        form.add(Label::new("Comment:").bounds(12, 80, 80, 14));

        form.add(
            RadioButton::new("&Small")
                .checked(true)
                .bounds(12, 118, 90, 19),
        );
        form.add(RadioButton::new("&Medium").bounds(108, 118, 90, 19));
        form.add(
            RadioButton::new("&Large")
                .start_group(true)
                .bounds(204, 118, 90, 19),
        );
        form.add(RadioButton::new("&Huge").bounds(300, 118, 90, 19));

        let help = form.add(
            Label::new("Focus help appears here.")
                .word_wrap(true)
                .bounds(12, 160, 420, 36),
        );
        form.add(
            Button::new("&OK")
                .default(true)
                .bounds(266, 220, 80, 25)
                .on_click(Msg::Accept),
        );
        form.add(
            Button::new("Cancel")
                .cancel(true)
                .bounds(354, 220, 80, 25)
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
