//! The counter example from DESIGN.md §3.1: one form, a label, a button and one message.
//!
//! It sets no fonts and switches no themes; bevel's default bundled fonts draw the text.

use bevel::{Application, Button, Handle, Label, Ui};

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
        let mut form = ui.form().caption("Hello").size(300, 200);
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

fn main() -> Result<(), bevel::Error> {
    bevel::run::<App>()
}

#[cfg(all(test, not(target_arch = "wasm32")))]
mod site;
