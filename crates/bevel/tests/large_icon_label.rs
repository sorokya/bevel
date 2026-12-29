//! A selected large-icon label stays inside its own cell instead of
//! overwriting its neighbours.

#![cfg(not(target_arch = "wasm32"))]

use bevel::{
    Application, Handle, Image, ImageList, ListItem, ListView, ListViewStyle, Ui,
    testing::Harness,
};

struct LargeIcons {
    list: Handle<ListView<()>>,
}

fn icon() -> Image {
    Image::from_rgba(48, 48, [40, 120, 200, 255].repeat(48 * 48)).expect("icon image")
}

impl Application for LargeIcons {
    type Message = ();

    fn init(ui: &mut Ui<()>) -> Self {
        let mut images = ImageList::new(48, 48);
        images.push(icon());
        let list = ui.form().size(220, 180).add(
            ListView::new()
                .style(ListViewStyle::LargeIcon)
                .images(images)
                .row_select(true)
                .hide_selection(false)
                .items([
                    ListItem::new("Short").image(0),
                    ListItem::new("Neighbour").image(0),
                ])
                .bounds(4, 4, 160, 100),
        );
        ui[list].select(Some(0));
        LargeIcons { list }
    }

    fn update(&mut self, _: (), _: &mut Ui<()>) {}
}

#[test]
fn selected_large_icon_caption_stays_inside_its_cell() {
    let mut h = Harness::<LargeIcons>::new(240, 200).expect("a GPU adapter");
    let list = h.app().list;
    let region = |width: u32, rgba: &[u8]| {
        let mut pixels = Vec::new();
        for y in 4..75 {
            for x in 79..154 {
                let i = ((y * width as i32 + x) * 4) as usize;
                pixels.extend_from_slice(&rgba[i..i + 4]);
            }
        }
        pixels
    };
    let image = h.render();
    let baseline = region(image.width, &image.pixels);
    h.ui()[list].set_items([
        ListItem::new("A very very long selected caption that used to cover its neighbour")
            .image(0),
        ListItem::new("Neighbour").image(0),
    ]);
    h.ui()[list].select(Some(0));
    let after = h.render();
    let current = region(after.width, &after.pixels);
    assert_eq!(
        baseline, current,
        "a long selected label must not paint into the neighbouring cell"
    );
}
