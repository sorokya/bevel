//! List group headings ("General", "Stats") must stay readable in the dark schemes.

#![cfg(all(
    not(target_arch = "wasm32"),
    feature = "theme-xp",
    feature = "theme-vista"
))]

use bevel::{
    Application, Font, FormId, Handle, ListGroup, ListItem, ListView, ListViewStyle, Scheme, Theme,
    Ui, testing::Harness,
};

const FONT: &[u8] = include_bytes!("../../../assets/fonts/wine-ms-sans-serif.bvf");
const XP_FONT: &[u8] = include_bytes!("../../../crates/bevel-fonts/fonts/bevel-xp-sans.bvf");
const CAPTION_FONT: &[u8] =
    include_bytes!("../../../crates/bevel-fonts/fonts/bevel-caption-sans.bvf");
const VISTA_FONT: &[u8] = include_bytes!("../../../crates/bevel-fonts/fonts/bevel-ui-sans.bvf");
const VISTA_UI_FONT: &[u8] =
    include_bytes!("../../../crates/bevel-fonts/fonts/bevel-vista-sans.bvf");

fn register_fonts(ui: &mut Ui<()>) {
    ui.set_font(Font::from_bytes(FONT).expect("valid Classic font"));
    for (family, bytes) in [
        ("bevel XP Sans", XP_FONT),
        ("bevel Caption Sans", CAPTION_FONT),
        ("bevel UI Sans", VISTA_FONT),
        ("bevel Vista UI Sans", VISTA_UI_FONT),
    ] {
        ui.set_theme_font(
            family,
            Font::from_bytes(bytes).expect("valid theme font strike"),
        );
    }
}

struct GroupedList {
    #[allow(dead_code)]
    form: FormId,
    list: Handle<ListView<()>>,
}

impl Application for GroupedList {
    type Message = ();

    fn init(ui: &mut Ui<()>) -> Self {
        register_fonts(ui);
        let mut form = ui.form().caption("Groups").position(4, 4).size(300, 220);
        let list = form.add(
            ListView::new()
                .with_style(ListViewStyle::Report)
                .row_height(18)
                .show_header(true)
                .column(bevel::Column::new("Values"))
                .items((0..4).map(|index| ListItem::new(format!("Value {index}"))))
                .groups([
                    ListGroup::new("General").items(2),
                    ListGroup::new("Stats").items(2),
                ])
                .bounds(10, 10, 260, 160),
        );
        GroupedList {
            form: form.id(),
            list,
        }
    }

    fn update(&mut self, _: (), _: &mut Ui<()>) {}
}

fn luminance(rgb: [u8; 3]) -> f64 {
    fn channel(value: u8) -> f64 {
        let value = f64::from(value) / 255.0;
        if value <= 0.03928 {
            value / 12.92
        } else {
            ((value + 0.055) / 1.055).powf(2.4)
        }
    }
    0.2126 * channel(rgb[0]) + 0.7152 * channel(rgb[1]) + 0.0722 * channel(rgb[2])
}

fn contrast(a: [u8; 3], b: [u8; 3]) -> f64 {
    let la = luminance(a);
    let lb = luminance(b);
    (la.max(lb) + 0.05) / (la.min(lb) + 0.05)
}

fn check_groups(label: &str, theme: Theme, scheme_name: &str) {
    let mut h = Harness::<GroupedList>::new(320, 240).expect("a GPU adapter");
    h.ui().set_theme(theme.clone());
    let scheme = theme.scheme(scheme_name).expect("scheme").clone();
    h.ui().set_scheme(scheme);
    let image = h.render();
    let rect = h.widget_rect(h.app().list).expect("list visible");
    let background = {
        let pixel = image.pixel(rect.right() as u32 - 4, rect.bottom() as u32 - 4);
        [pixel[0], pixel[1], pixel[2]]
    };
    let heading_rows = [rect.y + 18, rect.y + 18 + 18 * 3];
    for row in heading_rows {
        let mut best = 1.0_f64;
        for y in row..row + 14 {
            for x in rect.x + 8..rect.right() - 8 {
                let pixel = image.pixel(x as u32, y as u32);
                best = best.max(contrast([pixel[0], pixel[1], pixel[2]], background));
            }
        }
        assert!(
            best >= 4.5,
            "{label}: group heading row at y {row} peaks at {best:.2}:1 on {background:?}"
        );
    }
}

#[test]
fn dark_scheme_list_group_headings_meet_contrast() {
    check_groups("Classic Dark", Theme::classic(), "Classic Dark");
    check_groups("Luna Dark", Theme::try_xp().expect("XP theme"), "Luna Dark");
    check_groups(
        "Aero Dark",
        Theme::try_vista().expect("Vista theme"),
        "Aero Dark",
    );
}

#[test]
fn light_scheme_list_group_headings_keep_their_colour() {
    let scheme: Scheme = Theme::classic().scheme("Windows Standard").unwrap().clone();
    assert_eq!(scheme.highlight, bevel::Color::rgb(0x0a246a));
}
