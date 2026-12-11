//! The counter example from DESIGN.md §3.1.
//!
//! bevel ships without fonts, so the app embeds one: a replacement for MS Sans Serif made from
//! Wine's LGPL `sserife.fon` (see `assets/fonts/README.md`).

use bevel::{Application, Button, Font, Handle, Label, Ui};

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

#[cfg(not(target_arch = "wasm32"))]
fn main() -> Result<(), bevel::Error> {
    env_logger::Builder::from_env(env_logger::Env::default().default_filter_or("info,wgpu=warn"))
        .init();
    bevel::run::<App>()
}

#[cfg(target_arch = "wasm32")]
fn main() {
    use wasm_bindgen::JsCast;

    let element = web_sys::window()
        .and_then(|window| window.document())
        .and_then(|document| document.get_element_by_id("app"))
        .and_then(|element| element.dyn_into::<web_sys::HtmlElement>().ok())
        .expect("the page has a #app element");
    if let Err(error) = bevel::run_in::<App>(element) {
        web_sys::console::error_1(&format!("{error}").into());
    }
}
