//! An app and the headless test that drives it.

use bevel::{Application, Button, Handle, Label, Ui};

#[derive(Clone)]
pub enum Msg {
    Increment,
}

pub struct App {
    pub count: i32,
    pub label: Handle<Label>,
}

impl Application for App {
    type Message = Msg;

    fn init(ui: &mut Ui<Msg>) -> Self {
        let mut form = ui.form().caption("Counter").size(300, 180);
        let label = form.add(Label::new("0").bounds(12, 12, 120, 20));
        form.add(
            Button::new("&Increment")
                .bounds(12, 44, 90, 25)
                .on_click(Msg::Increment),
        );
        App { count: 0, label }
    }

    fn update(&mut self, message: Msg, ui: &mut Ui<Msg>) {
        match message {
            Msg::Increment => {
                self.count += 1;
                ui[self.label].set_caption(self.count.to_string());
            }
        }
    }
}

#[cfg(all(test, not(target_arch = "wasm32")))]
mod tests {
    use super::*;
    use bevel::testing::Harness;

    #[test]
    fn the_button_increments_the_label() {
        let mut harness = Harness::<App>::new(320, 220).expect("a GPU adapter");
        let button = harness
            .find::<Button<Msg>>("Increment")
            .expect("the button");
        harness.click_widget(button);
        harness.click_widget(button);
        assert_eq!(harness.app().count, 2);
        let label = harness.app().label;
        assert_eq!(harness.ui()[label].caption(), "2");
    }
}

fn main() -> Result<(), bevel::Error> {
    bevel::run::<App>()
}
