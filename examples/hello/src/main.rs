//! The counter example from DESIGN.md §3.1.
//!
//! For now (M0 item 2) it opens two empty forms to exercise windowing: move, resize, minimize,
//! maximize and close. Labels and buttons arrive with M0 items 7 and 8.

use bevel::{Application, Ui};

struct Hello;

impl Application for Hello {
    type Message = ();

    fn init(ui: &mut Ui<()>) -> Self {
        ui.form().caption("Hello").size(300, 200);
        ui.form().caption("Second").size(240, 160);
        Hello
    }

    fn update(&mut self, _message: (), _ui: &mut Ui<()>) {}
}

#[cfg(not(target_arch = "wasm32"))]
fn main() -> Result<(), bevel::Error> {
    env_logger::Builder::from_env(env_logger::Env::default().default_filter_or("info,wgpu=warn"))
        .init();
    bevel::run::<Hello>()
}

#[cfg(target_arch = "wasm32")]
fn main() {
    use wasm_bindgen::JsCast;

    let element = web_sys::window()
        .and_then(|window| window.document())
        .and_then(|document| document.get_element_by_id("app"))
        .and_then(|element| element.dyn_into::<web_sys::HtmlElement>().ok())
        .expect("the page has a #app element");
    if let Err(error) = bevel::run_in::<Hello>(element) {
        web_sys::console::error_1(&format!("{error}").into());
    }
}
