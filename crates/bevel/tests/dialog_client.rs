//! Dialogs can size their outer frame from a desired client area, and tests can
//! inspect every direct child's rectangle relative to that area.

#![cfg(not(target_arch = "wasm32"))]

use bevel::{Application, FormId, Label, Rect, Ui, testing::Harness};

struct App {
    form: FormId,
}

impl Application for App {
    type Message = ();

    fn init(ui: &mut Ui<()>) -> Self {
        let mut form = ui.form().caption("Client size").client_size(220, 120);
        form.add(Label::new("Note").auto_size(false).bounds(8, 8, 100, 20));
        Self { form: form.id() }
    }

    fn update(&mut self, _: (), _ui: &mut Ui<()>) {}
}

#[test]
fn client_size_fits_children_and_exposes_their_rects() {
    let mut h = Harness::<App>::new(400, 300).expect("a GPU adapter");
    h.render();
    let form = h.app().form;
    let client = h.form_client_rect(form).expect("dialog client rect");
    assert_eq!((client.width, client.height), (220, 120));
    let children = h.ui().form_child_rects(form);
    assert_eq!(children.len(), 1);
    assert_eq!(children[0].0, "Note");
    assert_eq!(children[0].1, Rect::new(8, 8, 100, 20));
    assert!(children[0].1.right() <= client.width);
    assert!(children[0].1.bottom() <= client.height);
}
