//! The design-time menu painter: the selected item uses the runtime highlight, the item text
//! keeps the runtime left indent, and `&` markers draw their underline.

#![cfg(not(target_arch = "wasm32"))]

use bevel::{
    Application, CommandBarStyle, Font, Handle, Menu, MenuBarPreview, MenuItem, ThemeMetrics, Ui,
    testing::Harness,
};

const FONT: &[u8] = include_bytes!("../../../assets/fonts/wine-ms-sans-serif.bvf");

struct Preview {
    preview: Handle<MenuBarPreview<()>>,
}

fn menu(caption: &str) -> Menu<()> {
    Menu::new().submenu("&File", Menu::new().item(MenuItem::new(caption)))
}

impl Application for Preview {
    type Message = ();

    fn init(ui: &mut Ui<()>) -> Self {
        ui.set_font(Font::from_bytes(FONT).expect("valid font"));
        let mut preview = MenuBarPreview::new().bounds(0, 0, 300, 200);
        preview.set_menu(menu("E&xit"));
        preview.set_state(vec![0], Some(vec![0, 0]));
        let mut form = ui.form().position(0, 0).size(320, 240);
        let preview = form.add(preview);
        Self { preview }
    }

    fn update(&mut self, _: (), _: &mut Ui<()>) {}
}

fn harness() -> Harness<Preview> {
    Harness::new(360, 300).expect("a GPU adapter")
}

#[test]
fn the_selected_item_uses_the_runtime_highlight_and_left_indent() {
    let mut h = harness();
    let preview = h.app().preview;
    let rect = h.widget_rect(preview).expect("the preview is laid out");
    let metrics = ThemeMetrics::default();
    let row = rect.y + h.ui().menu_bar_height() + metrics.menu_popup_border;
    let scheme = bevel::Scheme::default();
    let [r, g, b, _] = h.render().pixel((rect.x + 5) as u32, (row + 2) as u32);
    assert_eq!(
        [r, g, b],
        [scheme.highlight.r, scheme.highlight.g, scheme.highlight.b],
        "the selected row is filled with the menu highlight"
    );

    // The first white caption pixel is at the runtime text indent, not centered.
    let text_x = rect.x + metrics.menu_popup_border + metrics.menu_check_column;
    let image = h.render();
    let first = (text_x.saturating_sub(2)..text_x + 60)
        .find(|x| image.pixel(*x as u32, (row + 4) as u32) == [0xff, 0xff, 0xff, 0xff])
        .expect("the caption has light pixels on the highlight");
    assert!(
        (text_x..=text_x + 2).contains(&first),
        "caption starts at {first}, expected the runtime indent {text_x}"
    );
}

#[test]
fn the_access_key_underlines_in_the_designer() {
    let mut h = harness();
    let preview = h.app().preview;
    let rect = h.widget_rect(preview).expect("the preview is laid out");
    let underlined = h.render();
    h.ui()[preview].set_menu(menu("Exit"));
    let plain = h.render();

    let mut differences = Vec::new();
    for y in rect.y..rect.y + 120 {
        for x in rect.x..rect.x + 160 {
            if underlined.pixel(x as u32, y as u32) != plain.pixel(x as u32, y as u32) {
                differences.push((x, y));
            }
        }
    }
    assert!(
        !differences.is_empty(),
        "the E&xit caption draws an accelerator underline"
    );
    let top = differences.iter().map(|(_, y)| *y).min().unwrap();
    let bottom = differences.iter().map(|(_, y)| *y).max().unwrap();
    assert_eq!(top, bottom, "the underline is one pixel high");
    let left = differences.iter().map(|(x, _)| *x).min().unwrap();
    let right = differences.iter().map(|(x, _)| *x).max().unwrap();
    assert!(
        right - left >= 2,
        "the underline spans the x: {left}..={right}"
    );
}

#[test]
fn the_flat_selected_row_keeps_dark_menu_text() {
    let mut h = harness();
    let preview = h.app().preview;
    let rect = h.widget_rect(preview).expect("the preview is laid out");
    h.ui().set_command_bar_style(CommandBarStyle::Flat);
    // Flat popups use a 3 px frame, a 32 px caption column and 22 px rows.
    let row = rect.y + h.ui().menu_bar_height() + 3;
    let text_x = rect.x + 3 + 32;
    let image = h.render();
    let dark = (row..row + 22).any(|y| {
        (text_x..text_x + 80).any(|x| {
            let [r, g, b, _] = image.pixel(x as u32, y as u32);
            r < 0x80 && g < 0x80 && b < 0x80
        })
    });
    assert!(
        dark,
        "the flat selected caption is drawn in the normal dark text colour"
    );
}
