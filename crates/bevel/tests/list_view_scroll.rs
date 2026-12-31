//! `ListView::on_scroll` reports the new top row after user scrolling, and
//! `ListView::set_image` updates an image list slot without changing rows.

#![cfg(not(target_arch = "wasm32"))]

use bevel::{
    Application, Column, Image, ImageList, ListItem, ListView, ListViewStyle, Ui, testing::Harness,
};

struct App {
    list: bevel::Handle<ListView<usize>>,
    top: usize,
    calls: usize,
}

impl Application for App {
    type Message = usize;

    fn init(ui: &mut Ui<usize>) -> Self {
        let mut form = ui.form().caption("List").size(360, 260);
        let list = form.add(
            ListView::new()
                .column(Column::new("Name").with_width(200))
                .items((0..80).map(|i| ListItem::new(format!("Row {i}"))))
                .on_scroll(|row| row)
                .bounds(8, 8, 240, 180),
        );
        Self {
            list,
            top: 0,
            calls: 0,
        }
    }

    fn update(&mut self, message: usize, _ui: &mut Ui<usize>) {
        self.top = message;
        self.calls += 1;
    }
}

#[test]
fn scrolling_reports_the_new_top_row() {
    let mut h = Harness::<App>::new(380, 280).expect("a GPU adapter");
    h.render();
    let list = h.app().list;
    let rect = h.widget_rect(list).expect("list visible");
    h.wheel(bevel::Point::new(rect.x + 20, rect.y + 20), -3);
    h.render();
    let top_row = h.ui()[list].top_row();
    assert_eq!(h.app().top, top_row);
    assert!(h.app().top > 0, "the wheel moved the list");
    assert!(h.app().calls >= 1, "on_scroll fired");
}

struct IconApp {
    list: bevel::Handle<ListView<()>>,
}

impl Application for IconApp {
    type Message = ();

    fn init(ui: &mut Ui<()>) -> Self {
        let mut form = ui.form().caption("Icons").size(300, 320);
        let mut images = ImageList::new(16, 16);
        let black = Image::from_rgba(16, 16, [0, 0, 0, 255].repeat(256)).expect("black");
        let first = images.push(black);
        let list = form.add(
            ListView::new()
                .with_style(ListViewStyle::LargeIcon)
                .with_images(images)
                .items((0..12).map(|i| ListItem::new(format!("Item {i}")).image(first)))
                .bounds(8, 8, 240, 260),
        );
        Self { list }
    }

    fn update(&mut self, _: (), _ui: &mut Ui<()>) {}
}

#[test]
fn set_image_replaces_a_slot_in_place() {
    let mut h = Harness::<IconApp>::new(320, 340).expect("a GPU adapter");
    h.render();
    let list = h.app().list;
    let white = Image::from_rgba(16, 16, [255, 255, 255, 255].repeat(256)).expect("white");
    assert!(h.ui()[list].set_image(0, white.clone()));
    assert_eq!(
        h.ui()[list].images().and_then(|images| images.get(0)),
        Some(&white)
    );
    assert_eq!(h.ui()[list].len(), 12);
    assert!(!h.ui()[list].set_image(7, white));
}
