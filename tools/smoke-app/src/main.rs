//! Test window for the Linux desktop smoke test and Windows/macOS `desktop-drive`: the
//! original README counter, with logging so the scripts can follow its first frame and input.

#[cfg(not(target_arch = "wasm32"))]
mod desktop {
    use bevel::{Application, Button, Handle, Label, Ui};

    #[derive(Debug, Clone)]
    pub enum Msg {
        Increment,
    }

    pub struct App {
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
}

#[cfg(not(target_arch = "wasm32"))]
fn main() -> Result<(), bevel::Error> {
    env_logger::Builder::from_env(env_logger::Env::default().default_filter_or("info,wgpu=warn"))
        .init();
    bevel::run::<desktop::App>()
}

#[cfg(target_arch = "wasm32")]
fn main() {}
