//! Controls whose height depends on the UI font: report headers and combo boxes.

#![cfg(not(target_arch = "wasm32"))]

use bevel::{Application, Column, ComboBox, Font, Handle, Header, Ui, testing::Harness};

const DATA: &[u8] = include_bytes!("../../../assets/fonts/wine-ms-sans-serif.bvf");

/// The 12-point strike of the bundled Wine face, like EO Studio's large-font test.
fn large_font() -> Font {
    let mut out = vec![b'B', b'V', b'L', b'F', 1, 1];
    let mut offset = 6usize;
    for _ in 0..DATA[5] {
        let start = offset;
        let name_len = u16::from_le_bytes([DATA[offset], DATA[offset + 1]]) as usize;
        offset += 2 + name_len;
        let point_size = u16::from_le_bytes([DATA[offset], DATA[offset + 1]]);
        offset += 7;
        let glyphs = u32::from_le_bytes([
            DATA[offset],
            DATA[offset + 1],
            DATA[offset + 2],
            DATA[offset + 3],
        ]) as usize;
        offset += 4 + glyphs * 18;
        let data_len = u32::from_le_bytes([
            DATA[offset],
            DATA[offset + 1],
            DATA[offset + 2],
            DATA[offset + 3],
        ]) as usize;
        offset += 4 + data_len;
        if point_size == 12 {
            out.extend_from_slice(&DATA[start..offset]);
            return Font::from_bytes(&out).expect("the 12-point Wine strike is valid");
        }
    }
    panic!("the bundled Wine font has a 12-point strike");
}

struct Controls {
    header: Handle<Header<()>>,
    combo: Handle<ComboBox<()>>,
}

impl Application for Controls {
    type Message = ();

    fn init(ui: &mut Ui<()>) -> Self {
        ui.set_font(large_font());
        let mut form = ui.form().caption("Large font controls").size(360, 180);
        let header = form.add(
            Header::new()
                .column(Column::new("Name").with_width(120))
                .column(Column::new("Kind").with_width(80))
                .bounds(8, 8, 200, 17),
        );
        let combo = form.add(
            ComboBox::new()
                .items(["Small", "Medium", "Large"])
                .bounds(8, 48, 140, 21),
        );
        Controls { header, combo }
    }

    fn update(&mut self, _message: (), _ui: &mut Ui<()>) {}
}

#[test]
fn report_header_and_combo_height_follow_a_large_font() {
    let mut h = Harness::<Controls>::new(420, 220).expect("a GPU adapter");
    let header = h.app().header;
    let combo = h.app().combo;
    let header_rect = h.widget_rect(header).expect("header visible");
    let combo_rect = h.widget_rect(combo).expect("combo visible");
    let text_h = h.ui().text_size("Ag", false).height;
    assert!(
        text_h > 13,
        "the large font has a taller text line: {text_h}"
    );
    assert_eq!(
        header_rect.height,
        text_h + 4,
        "header height is the text line plus 2 px above and below"
    );
    assert!(
        header_rect.height > 17,
        "the large font grows the header beyond the classic 17 px"
    );
    assert_eq!(
        combo_rect.height,
        text_h + 8,
        "combo height is the text line, 2 px margins and the 2 px border"
    );
}
