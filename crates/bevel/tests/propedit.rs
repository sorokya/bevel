//! The property-editing additions: the spin edit, the Font and Color dialogs, and the
//! property grid's sort/category/default/image attributes.

#![cfg(not(target_arch = "wasm32"))]

use bevel::Image;
#[cfg(all(feature = "theme-xp", feature = "theme-vista"))]
use bevel::Theme;
use bevel::{
    Button, Color, Font, FontChoice, Handle, Key, Modifiers, Point, PropertyGrid, PropertyId,
    PropertyRow, PropertySort, Rect, SpinEdit, Ui, Value, color_to_hsl, hsl_to_color,
    testing::{Harness, command_modifiers},
};

const FONT: &[u8] = include_bytes!("../../../assets/fonts/wine-ms-sans-serif.bvf");
#[cfg(all(feature = "theme-xp", feature = "theme-vista"))]
const XP_FONT: &[u8] = include_bytes!("../../../crates/bevel-fonts/fonts/bevel-xp-sans.bvf");
#[cfg(all(feature = "theme-xp", feature = "theme-vista"))]
const CAPTION_FONT: &[u8] =
    include_bytes!("../../../crates/bevel-fonts/fonts/bevel-caption-sans.bvf");
#[cfg(all(feature = "theme-xp", feature = "theme-vista"))]
const VISTA_FONT: &[u8] = include_bytes!("../../../crates/bevel-fonts/fonts/bevel-ui-sans.bvf");
#[cfg(all(feature = "theme-xp", feature = "theme-vista"))]
const VISTA_UI_FONT: &[u8] =
    include_bytes!("../../../crates/bevel-fonts/fonts/bevel-vista-sans.bvf");

#[derive(Debug, Clone, PartialEq)]
enum Msg {
    Spin(i32),
    FontPicked(FontChoice),
    ColorPicked(Color),
    Change(PropertyId, Value),
    Activate(PropertyId),
}

// ---------------------------------------------------------------------------
// Spin edit

struct SpinApp {
    spin: Handle<SpinEdit<Msg>>,
    log: Vec<Msg>,
}

impl bevel::Application for SpinApp {
    type Message = Msg;

    fn init(ui: &mut Ui<Msg>) -> Self {
        ui.set_font(Font::from_bytes(FONT).expect("valid font"));
        let mut form = ui.form().caption("Spin").position(8, 8).size(240, 130);
        let spin = form.add(
            SpinEdit::new()
                .range(0, 10)
                .step(2)
                .page(5)
                .with_value(5)
                .bounds(20, 20, 121, 21)
                .on_change(Msg::Spin),
        );
        SpinApp {
            spin,
            log: Vec::new(),
        }
    }

    fn update(&mut self, message: Msg, _ui: &mut Ui<Msg>) {
        self.log.push(message);
    }
}

fn spin_harness() -> Harness<SpinApp> {
    Harness::new(300, 180).expect("a GPU adapter")
}

fn spin_arrow(h: &Harness<SpinApp>, up: bool) -> Point {
    let spin = h.app().spin;
    let rect = h.widget_rect(spin).expect("the spin is laid out");
    let x = rect.x + 121 - 2 - 16 + 8;
    let y = if up { rect.y + 6 } else { rect.y + 14 };
    Point::new(x, y)
}

#[test]
fn spin_arrows_and_keys_step_and_clamp() {
    let mut h = spin_harness();
    let up = spin_arrow(&h, true);
    let down = spin_arrow(&h, false);
    h.click(up);
    h.render();
    assert_eq!(h.app().log, [Msg::Spin(7)]);
    h.click(down);
    h.render();
    assert_eq!(h.app().log, [Msg::Spin(7), Msg::Spin(5)]);

    let spin = h.app().spin;
    h.focus_widget(spin);
    h.press_key(Key::Up, Modifiers::NONE);
    h.press_key(Key::PageUp, Modifiers::NONE);
    h.render();
    assert_eq!(h.app().log.last(), Some(&Msg::Spin(10)));
    h.press_key(Key::PageDown, Modifiers::NONE);
    h.render();
    assert_eq!(h.app().log.last(), Some(&Msg::Spin(5)));
}

#[test]
fn spin_auto_repeats_after_the_initial_delay() {
    let mut h = spin_harness();
    let up = spin_arrow(&h, true);
    h.pointer_move(up);
    h.pointer_down();
    h.render();
    assert_eq!(h.app().log.last(), Some(&Msg::Spin(7)));
    h.run_timers_after(std::time::Duration::from_millis(200));
    h.render();
    assert_eq!(h.app().log.last(), Some(&Msg::Spin(9)));
    h.run_timers_after(std::time::Duration::from_millis(50));
    h.render();
    assert_eq!(h.app().log.last(), Some(&Msg::Spin(10)));
    h.pointer_up();
    h.render();
    h.run_timers_after(std::time::Duration::from_millis(500));
    assert_eq!(h.app().log.last(), Some(&Msg::Spin(10)));
}

#[test]
fn spin_typed_values_clamp_on_enter() {
    let mut h = spin_harness();
    let spin = h.app().spin;
    h.focus_widget(spin);
    h.type_text("99");
    h.press_key(Key::Enter, Modifiers::NONE);
    h.render();
    assert_eq!(h.app().log.last(), Some(&Msg::Spin(10)));
    assert_eq!(h.ui()[spin].value(), 10);
    h.assert_snapshot("propedit_spin_edit_classic");
}

// ---------------------------------------------------------------------------
// Font dialog

struct FontApp {
    log: Vec<Msg>,
}

impl bevel::Application for FontApp {
    type Message = Msg;

    fn init(ui: &mut Ui<Msg>) -> Self {
        ui.set_font(Font::from_bytes(FONT).expect("valid font"));
        ui.set_theme_font(
            "bevel XP Sans",
            Font::from_bytes(include_bytes!(
                "../../../crates/bevel-fonts/fonts/bevel-xp-sans.bvf"
            ))
            .expect("the XP strike"),
        );
        let mut form = ui.form().caption("Main").position(8, 8).size(500, 360);
        form.add(Button::new("Main").bounds(10, 10, 75, 23));
        let form = form.id();
        let families = ui.font_families();
        let family = families.first().map(|f| f.name.clone()).unwrap_or_default();
        let initial = FontChoice::new(family, 8);
        ui.font_dialog(form, initial, Msg::FontPicked);
        FontApp { log: Vec::new() }
    }

    fn update(&mut self, message: Msg, _ui: &mut Ui<Msg>) {
        self.log.push(message);
    }
}

fn font_app() -> Harness<FontApp> {
    Harness::new(600, 500).expect("a GPU adapter")
}

fn font_dialog_rect(h: &Harness<FontApp>) -> Rect {
    let dialog = h
        .find::<bevel::FontDialog<Msg>>("Font")
        .expect("the font dialog is up");
    h.widget_rect(dialog).expect("the dialog is laid out")
}

#[test]
fn font_dialog_selects_a_face_size_and_style() {
    let mut h = font_app();
    let rect = font_dialog_rect(&h);
    let families = h.ui().font_families();
    assert!(families.len() >= 2, "the dialog lists the supplied faces");
    // Second family, Bold style, second size.
    h.click(Point::new(rect.x + 20, rect.y + 52 + 13 + 7));
    h.render();
    let sizes = h
        .ui()
        .font_families()
        .get(1)
        .map(|family| family.sizes.clone())
        .unwrap_or_default();
    h.click(Point::new(rect.x + 20, rect.y + 52 + 13 + 7));
    h.click(Point::new(rect.x + 168 + 20, rect.y + 52 + 13 + 7));
    h.click(Point::new(rect.x + 288 + 20, rect.y + 52 + 13 + 7));
    h.render();
    h.assert_snapshot("propedit_font_dialog_classic");
    h.click(Point::new(rect.x + 351 + 33, rect.y + 31 + 10));
    h.render();
    let Some(Msg::FontPicked(choice)) = h.app().log.last().cloned() else {
        panic!("OK sends the typed choice: {:?}", h.app().log);
    };
    assert_eq!(choice.family, families[1].name);
    assert!(choice.bold);
    assert_eq!(
        Some(choice.point_size),
        sizes.get(1).copied().or(sizes.first().copied())
    );
}

#[test]
fn simple_combo_typing_selects_the_matching_row() {
    let mut h = font_app();
    let rect = font_dialog_rect(&h);
    // Alt+Y is the Font style caption's access key; typing then selects Bold.
    h.press_key(Key::Char('y'), Modifiers::ALT);
    h.type_text("b");
    h.render();
    h.click(Point::new(rect.x + 351 + 33, rect.y + 31 + 10));
    h.render();
    let Some(Msg::FontPicked(choice)) = h.app().log.last().cloned() else {
        panic!("typing Bold then OK should return it: {:?}", h.app().log);
    };
    assert!(choice.bold);
}

#[test]
fn font_dialog_cancel_sends_nothing() {
    let mut h = font_app();
    let rect = font_dialog_rect(&h);
    h.click(Point::new(rect.x + 351 + 33, rect.y + 56 + 10));
    h.render();
    assert!(h.app().log.is_empty());
    assert!(h.find::<bevel::FontDialog<Msg>>("Font").is_none());
}

// ---------------------------------------------------------------------------
// Color dialog

struct ColorApp {
    log: Vec<Msg>,
}

impl bevel::Application for ColorApp {
    type Message = Msg;

    fn init(ui: &mut Ui<Msg>) -> Self {
        ui.set_font(Font::from_bytes(FONT).expect("valid font"));
        let mut form = ui.form().caption("Main").position(8, 8).size(520, 420);
        form.add(Button::new("Main").bounds(10, 10, 75, 23));
        let form = form.id();
        ui.color_dialog(form, Color::rgb(0x000000), Msg::ColorPicked);
        ColorApp { log: Vec::new() }
    }

    fn update(&mut self, message: Msg, _ui: &mut Ui<Msg>) {
        self.log.push(message);
    }
}

fn color_app() -> Harness<ColorApp> {
    Harness::new(620, 560).expect("a GPU adapter")
}

fn color_dialog_rect(h: &Harness<ColorApp>) -> Rect {
    let dialog = h
        .find::<bevel::ColorDialog<Msg>>("Color")
        .expect("the color dialog is up");
    h.widget_rect(dialog).expect("the dialog is laid out")
}

fn swatch(rect: Rect, index: usize) -> Point {
    let cell = 18;
    Point::new(
        rect.x + 8 + (index as i32 % 8) * cell + 8,
        rect.y + 20 + (index as i32 / 8) * cell + 8,
    )
}

#[test]
fn color_dialog_picks_a_basic_swatch() {
    let mut h = color_app();
    let rect = color_dialog_rect(&h);
    // BASIC[8] is red.
    h.click(swatch(rect, 8));
    h.render();
    h.assert_snapshot("propedit_color_dialog_classic");
    h.click(Point::new(rect.x + 355 + 37, rect.y + 20 + 11));
    h.render();
    assert_eq!(h.app().log, [Msg::ColorPicked(Color::rgb(0xff0000))]);
}

#[test]
fn color_dialog_defines_and_adds_a_custom_colour() {
    let mut h = color_app();
    let rect = color_dialog_rect(&h);
    // Define Custom Colors >> reveals the spectrum.
    h.click(Point::new(rect.x + 8 + 71, rect.y + 190 + 11));
    h.render();
    let dialog = h
        .find::<bevel::ColorDialog<Msg>>("Color")
        .expect("the color dialog is up");
    assert!(h.ui()[dialog].is_expanded());
    h.render();
    h.assert_snapshot("propedit_color_dialog_expanded");
    // Pick a saturated point in the spectrum, then add it to the custom palette.
    h.click(Point::new(rect.x + 170 + 100, rect.y + 20 + 10));
    h.render();
    h.click(Point::new(rect.x + 306 + 58, rect.y + 202 + 11));
    h.render();
    let custom = h.ui()[dialog].custom_colors();
    assert_ne!(custom[0], Color::rgb(0xffffff));
    assert_eq!(custom[1], Color::rgb(0xffffff));
    h.click(Point::new(rect.x + 355 + 37, rect.y + 47 + 11));
    h.render();
    assert!(h.app().log.is_empty());
}

#[test]
fn colour_spectrum_adjacent_columns_stay_continuous() {
    let mut h = color_app();
    let rect = color_dialog_rect(&h);
    h.click(Point::new(rect.x + 8 + 71, rect.y + 184 + 10));
    let image = h.render();
    // The 150×120 field starts at the content widget's (170,20); stay clear of the border
    // and the small crosshair.
    let x0 = (rect.x + 170 + 10) as u32;
    let y0 = (rect.y + 20 + 30) as u32;
    let width = 130u32;
    let height = 70u32;
    let pixel = |x: u32, y: u32| {
        let at = ((y * image.width + x) * 4) as usize;
        [
            i32::from(image.pixels[at]),
            i32::from(image.pixels[at + 1]),
            i32::from(image.pixels[at + 2]),
        ]
    };
    for y in y0..y0 + height {
        for x in x0..x0 + width - 1 {
            let a = pixel(x, y);
            let b = pixel(x + 1, y);
            let diff = (a[0] - b[0]).abs() + (a[1] - b[1]).abs() + (a[2] - b[2]).abs();
            assert!(diff <= 30, "spectrum jump at ({x},{y}): {diff}");
        }
    }
}

#[test]
fn hsl_and_rgb_round_trip() {
    for value in [0x000000, 0xffffff, 0x0a246a, 0xff8000, 0x123456] {
        let color = Color::rgb(value);
        let (h, s, l) = color_to_hsl(color);
        let back = hsl_to_color(h, s, l);
        assert!((i32::from(back.r) - i32::from(color.r)).abs() <= 1);
        assert!((i32::from(back.g) - i32::from(color.g)).abs() <= 1);
        assert!((i32::from(back.b) - i32::from(color.b)).abs() <= 1);
    }
}

// ---------------------------------------------------------------------------
// Property grid sorting, categories, defaults and images

struct GridApp {
    grid: Handle<PropertyGrid<Msg>>,
    log: Vec<Msg>,
}

const ZULU: PropertyId = PropertyId::new(0);
const ALPHA: PropertyId = PropertyId::new(1);
const ALPHA2: PropertyId = PropertyId::new(2);
const COUNT: PropertyId = PropertyId::new(3);
const TINT: PropertyId = PropertyId::new(4);
const FONT_ROW: PropertyId = PropertyId::new(5);
const SPIN_ROW: PropertyId = PropertyId::new(6);

fn grid_rows() -> Vec<PropertyRow> {
    let image = Image::from_rgba(
        2,
        2,
        vec![
            255, 0, 0, 255, 0, 255, 0, 255, 0, 0, 255, 255, 255, 255, 0, 255,
        ],
    )
    .expect("a 2x2 image");
    vec![
        PropertyRow::text("Zulu", "z").id(ZULU).category_of("Two"),
        PropertyRow::text("Alpha", "a").id(ALPHA).category_of("One"),
        PropertyRow::text("Alpha", "a2")
            .id(ALPHA2)
            .category_of("One"),
        PropertyRow::integer("Count", 5, 0, 100)
            .id(COUNT)
            .category_of("Two")
            .default_value(Value::Integer(5))
            .spin(),
        PropertyRow::color("Tint", Color::rgb(0xff0000))
            .id(TINT)
            .category_of("One")
            .dialog()
            .default_value(Value::Color(Color::rgb(0x00ff00)))
            .image(image),
        PropertyRow::ellipsis("Font", "A")
            .id(FONT_ROW)
            .category_of("Two")
            .default_value(Value::Text("A".to_owned())),
        PropertyRow::integer("Spin", 2, 0, 10)
            .id(SPIN_ROW)
            .category_of("Two")
            .spin(),
    ]
}

impl bevel::Application for GridApp {
    type Message = Msg;

    fn init(ui: &mut Ui<Msg>) -> Self {
        ui.set_font(Font::from_bytes(FONT).expect("valid font"));
        let mut form = ui.form().caption("Grid").position(8, 8).size(420, 380);
        let mut grid = PropertyGrid::new().bounds(8, 8, 400, 340);
        for row in grid_rows() {
            grid = grid.row(row);
        }
        let grid = form.add(grid.on_change(Msg::Change).on_activate(Msg::Activate));
        GridApp {
            grid,
            log: Vec::new(),
        }
    }

    fn update(&mut self, message: Msg, _ui: &mut Ui<Msg>) {
        self.log.push(message);
    }
}

fn grid_harness() -> Harness<GridApp> {
    Harness::new(500, 450).expect("a GPU adapter")
}

#[test]
fn name_sort_is_stable_and_alphabetical() {
    let mut h = grid_harness();
    let grid = h.app().grid;
    h.ui()[grid].set_sort(PropertySort::Name);
    h.render();
    let ids: Vec<PropertyId> = h.ui()[grid]
        .rows()
        .iter()
        .map(PropertyRow::property_id)
        .collect();
    assert_eq!(
        ids,
        vec![ALPHA, ALPHA2, COUNT, FONT_ROW, SPIN_ROW, TINT, ZULU]
    );
    h.ui()[grid].set_sort(PropertySort::Category);
    h.render();
    let names: Vec<&str> = h.ui()[grid].rows().iter().map(PropertyRow::name).collect();
    assert_eq!(names, ["One", "Two"]);
    h.assert_snapshot("propedit_property_sort_categories");
}

#[test]
fn category_metadata_builds_bands() {
    let mut h = grid_harness();
    let grid = h.app().grid;
    h.ui()[grid].set_sort(PropertySort::Category);
    h.render();
    let bands: Vec<(String, usize)> = h.ui()[grid]
        .rows()
        .iter()
        .filter(|row| matches!(row.kind(), bevel::PropertyKind::Category))
        .map(|row| (row.name().to_owned(), row.children_rows().len()))
        .collect();
    assert_eq!(bands, [("One".to_owned(), 3), ("Two".to_owned(), 4)]);
    // The children keep their ids and the stable categories' order.
    let one = &h.ui()[grid].rows()[0];
    let children: Vec<PropertyId> = one
        .children_rows()
        .iter()
        .map(PropertyRow::property_id)
        .collect();
    assert_eq!(children, [ALPHA, ALPHA2, TINT]);
}

#[test]
fn defaults_mark_changed_rows_bold() {
    let mut h = grid_harness();
    let grid = h.app().grid;
    h.ui()[grid].set_sort(PropertySort::Category);
    h.render();
    assert!(!h.ui()[grid].row_by_id(COUNT).unwrap().is_changed());
    h.ui()[grid].set_value(COUNT, Value::Integer(9));
    h.render();
    assert!(h.ui()[grid].row_by_id(COUNT).unwrap().is_changed());
    assert!(h.ui()[grid].row_by_id(TINT).unwrap().is_changed());
    h.assert_snapshot("propedit_property_changed_bold");
}

#[test]
fn colour_and_font_rows_activate_their_dialogs() {
    let mut h = grid_harness();
    let grid = h.app().grid;
    // Ctrl+Enter is Command+Enter on macOS, like the other editing shortcuts.
    let command = command_modifiers();
    h.ui()[grid].set_sort(PropertySort::Category);
    h.ui()[grid].set_selected(TINT);
    h.render();
    h.press_key(Key::Enter, command);
    h.render();
    assert_eq!(h.app().log.last(), Some(&Msg::Activate(TINT)));
    h.ui()[grid].set_selected(FONT_ROW);
    h.press_key(Key::Enter, command);
    h.render();
    assert_eq!(h.app().log.last(), Some(&Msg::Activate(FONT_ROW)));
}

#[test]
fn spin_rows_step_while_editing() {
    let mut h = grid_harness();
    let grid = h.app().grid;
    h.ui()[grid].set_sort(PropertySort::Category);
    h.ui()[grid].set_selected(SPIN_ROW);
    h.render();
    h.press_key(Key::Enter, Modifiers::NONE);
    h.render();
    h.press_key(Key::Up, Modifiers::NONE);
    h.press_key(Key::Up, Modifiers::NONE);
    h.press_key(Key::PageUp, Modifiers::NONE);
    h.press_key(Key::Enter, Modifiers::NONE);
    h.render();
    assert_eq!(
        h.app().log.last(),
        Some(&Msg::Change(SPIN_ROW, Value::Integer(10)))
    );
}

#[cfg(all(feature = "theme-xp", feature = "theme-vista"))]
fn register_theme_fonts<M: Send + 'static>(ui: &mut Ui<M>) {
    ui.set_font(Font::from_bytes(FONT).expect("valid font"));
    ui.set_theme_font(
        "bevel XP Sans",
        Font::from_bytes(XP_FONT).expect("the XP strike"),
    );
    ui.set_theme_font(
        "bevel Caption Sans",
        Font::from_bytes(CAPTION_FONT).expect("the caption strike"),
    );
    ui.set_theme_font(
        "bevel UI Sans",
        Font::from_bytes(VISTA_FONT).expect("the Vista strike"),
    );
    ui.set_theme_font(
        "bevel Vista UI Sans",
        Font::from_bytes(VISTA_UI_FONT).expect("the Vista UI strike"),
    );
}

#[cfg(all(feature = "theme-xp", feature = "theme-vista"))]
fn themed_dialogs(ui: &mut Ui<Msg>, vista: bool) {
    register_theme_fonts(ui);
    ui.set_theme(if vista {
        Theme::try_vista().expect("Vista loads")
    } else {
        Theme::try_xp().expect("XP loads")
    });
    let families = ui.font_families();
    let mut form = ui
        .form()
        .caption("Themed dialogs")
        .position(8, 8)
        .size(500, 660);
    form.add(
        SpinEdit::new()
            .range(0, 10)
            .with_value(4)
            .bounds(12, 12, 121, 21),
    );
    let family = families
        .iter()
        .find(|family| family.name == "bevel XP Sans")
        .or_else(|| families.first())
        .map(|family| family.name.clone())
        .unwrap_or_default();
    form.add(bevel::FontDialog::new(families, FontChoice::new(family, 8)).bounds(12, 48, 424, 272));
    let mut color = bevel::ColorDialog::new(Color::rgb(0x000080));
    color.set_expanded(true);
    form.add(color.bounds(12, 336, 440, 260));
}

#[cfg(all(feature = "theme-xp", feature = "theme-vista"))]
struct XpDialogs;

#[cfg(all(feature = "theme-xp", feature = "theme-vista"))]
impl bevel::Application for XpDialogs {
    type Message = Msg;
    fn init(ui: &mut Ui<Msg>) -> Self {
        themed_dialogs(ui, false);
        Self
    }
    fn update(&mut self, _message: Msg, _ui: &mut Ui<Msg>) {}
}

#[cfg(all(feature = "theme-xp", feature = "theme-vista"))]
struct VistaDialogs;

#[cfg(all(feature = "theme-xp", feature = "theme-vista"))]
impl bevel::Application for VistaDialogs {
    type Message = Msg;
    fn init(ui: &mut Ui<Msg>) -> Self {
        themed_dialogs(ui, true);
        Self
    }
    fn update(&mut self, _message: Msg, _ui: &mut Ui<Msg>) {}
}

#[cfg(all(feature = "theme-xp", feature = "theme-vista"))]
#[test]
fn themed_dialogs_snapshot_xp() {
    let mut h = Harness::<XpDialogs>::new(520, 720).expect("a GPU adapter");
    h.render();
    assert!(h.find::<bevel::FontDialog<Msg>>("Font").is_some());
    assert!(h.find::<bevel::ColorDialog<Msg>>("Color").is_some());
    h.assert_snapshot("propedit_dialogs_xp");
}

#[cfg(all(feature = "theme-xp", feature = "theme-vista"))]
#[test]
fn themed_dialogs_snapshot_vista() {
    let mut h = Harness::<VistaDialogs>::new(520, 720).expect("a GPU adapter");
    h.render();
    assert!(h.find::<bevel::FontDialog<Msg>>("Font").is_some());
    assert!(h.find::<bevel::ColorDialog<Msg>>("Color").is_some());
    h.assert_snapshot("propedit_dialogs_vista");
}
