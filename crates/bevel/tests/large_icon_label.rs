//! A selected large-icon label stays inside its own cell instead of
//! overwriting its neighbours.

#![cfg(not(target_arch = "wasm32"))]

use bevel::{
    Application, Handle, Image, ImageList, ListItem, ListView, ListViewStyle, Ui, testing::Harness,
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
                .with_style(ListViewStyle::LargeIcon)
                .with_images(images)
                .row_select(true)
                .hide_selection(false)
                .items([
                    ListItem::new("Short").image(0),
                    ListItem::new("Neighbour").image(0),
                ])
                .bounds(4, 4, 160, 100),
        );
        ui[list].set_selected(Some(0));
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
    h.ui()[list].set_selected(Some(0));
    let after = h.render();
    let current = region(after.width, &after.pixels);
    assert_eq!(
        baseline, current,
        "a long selected label must not paint into the neighbouring cell"
    );
}

struct LargeCellIcons {
    list: Handle<ListView<()>>,
}

impl Application for LargeCellIcons {
    type Message = ();

    fn init(ui: &mut Ui<()>) -> Self {
        let mut images = ImageList::new(48, 48);
        images.push(icon());
        let list = ui.form().size(180, 140).add(
            ListView::new()
                .with_style(ListViewStyle::LargeIcon)
                .large_cell_size(96, 88)
                .with_images(images)
                .items([ListItem::new("Change Password").image(0)])
                .bounds(4, 4, 140, 110),
        );
        LargeCellIcons { list }
    }

    fn update(&mut self, _: (), _: &mut Ui<()>) {}
}

#[test]
fn large_cell_size_wraps_a_two_line_caption() {
    let mut h = Harness::<LargeCellIcons>::new(200, 160).expect("a GPU adapter");
    let list = h.app().list;
    assert_eq!(h.ui()[list].fixed_large_cell(), Some((96, 88)));
    let window = h.ui().scheme().window;
    let image = h.render();
    let mut painted = 0;
    for y in 68..80 {
        for x in 6..96 {
            let i = ((y * image.width as i32 + x) * 4) as usize;
            let pixel = &image.pixels[i..i + 4];
            if pixel[0] != window.r || pixel[1] != window.g || pixel[2] != window.b {
                painted += 1;
            }
        }
    }
    assert!(
        painted > 0,
        "the second caption line wraps below the default 75 px cell"
    );
}
