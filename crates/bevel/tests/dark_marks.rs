//! Non-text contrast of marks and edges in the three dark schemes, measured on rendered pixels.
//!
//! Check boxes and radio buttons need 3:1 for their edge or fill against the surface around
//! them, and for the check mark, radio dot and indeterminate state against their box. Arrows,
//! tree boxes, the track-bar thumb and the size grip need 2:1. Disabled controls must never be
//! stronger than enabled ones.

#![cfg(all(
    not(target_arch = "wasm32"),
    feature = "theme-xp",
    feature = "theme-vista"
))]

use std::collections::HashMap;

use bevel::{
    Application, Bevel, CheckBox, CheckState, ComboBox, Date, Font, Handle, MonthCalendar,
    MouseButton, Panel, Point, RadioButton, Rect, ScrollBar, SpinEdit, StatusBar, Theme, TrackBar,
    TreeNode, TreeView, Ui,
    testing::{Harness, Screenshot},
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

fn dark_cases() -> [(&'static str, Theme, &'static str); 3] {
    [
        ("Classic Dark", Theme::classic(), "Classic Dark"),
        (
            "Luna Dark",
            Theme::try_xp().expect("the XP theme"),
            "Luna Dark",
        ),
        (
            "Aero Dark",
            Theme::try_vista().expect("the Vista theme"),
            "Aero Dark",
        ),
    ]
}

fn apply_dark<A: Application>(h: &mut Harness<A>, theme: &Theme, scheme: &str) {
    h.ui().set_theme(theme.clone());
    let scheme = theme
        .scheme(scheme)
        .unwrap_or_else(|| panic!("scheme {scheme} exists"))
        .clone();
    h.ui().set_scheme(scheme);
}

fn rgb(pixel: [u8; 4]) -> [u8; 3] {
    [pixel[0], pixel[1], pixel[2]]
}

fn channel(value: u8) -> f64 {
    let value = f64::from(value) / 255.0;
    if value <= 0.03928 {
        value / 12.92
    } else {
        ((value + 0.055) / 1.055).powf(2.4)
    }
}

fn luminance(color: [u8; 3]) -> f64 {
    0.2126 * channel(color[0]) + 0.7152 * channel(color[1]) + 0.0722 * channel(color[2])
}

fn contrast(a: [u8; 3], b: [u8; 3]) -> f64 {
    let la = luminance(a);
    let lb = luminance(b);
    (la.max(lb) + 0.05) / (la.min(lb) + 0.05)
}

fn mode_color(image: &Screenshot, rect: Rect) -> Option<[u8; 3]> {
    let mut counts: HashMap<[u8; 3], usize> = HashMap::new();
    for y in rect.y.max(0)..rect.bottom().min(image.height as i32) {
        for x in rect.x.max(0)..rect.right().min(image.width as i32) {
            *counts
                .entry(rgb(image.pixel(x as u32, y as u32)))
                .or_default() += 1;
        }
    }
    counts
        .into_iter()
        .max_by_key(|(_, count)| *count)
        .map(|(c, _)| c)
}

fn max_contrast_in(image: &Screenshot, rect: Rect, reference: [u8; 3]) -> f64 {
    let mut best = 1.0_f64;
    for y in rect.y.max(0)..rect.bottom().min(image.height as i32) {
        for x in rect.x.max(0)..rect.right().min(image.width as i32) {
            let color = rgb(image.pixel(x as u32, y as u32));
            best = best.max(contrast(color, reference));
        }
    }
    best
}

fn cell_rect(rect: Rect) -> Rect {
    Rect::new(rect.x, rect.y + (rect.height - 13) / 2, 13, 13)
}

fn surface_at(image: &Screenshot, cell: Rect) -> [u8; 3] {
    rgb(image.pixel((cell.x - 3) as u32, (cell.y + 6) as u32))
}

/// Contrast of a check box or radio button's edge or fill against the surface around it.
fn edge_or_fill_contrast(image: &Screenshot, cell: Rect) -> f64 {
    let surface = surface_at(image, cell);
    let mut interior: HashMap<[u8; 3], usize> = HashMap::new();
    let mut edge = 1.0_f64;
    for y in 0..cell.height {
        for x in 0..cell.width {
            let color = rgb(image.pixel((cell.x + x) as u32, (cell.y + y) as u32));
            if !(2..11).contains(&x) || !(2..11).contains(&y) {
                edge = edge.max(contrast(color, surface));
            } else {
                *interior.entry(color).or_default() += 1;
            }
        }
    }
    let fill = interior
        .into_iter()
        .max_by_key(|(_, count)| *count)
        .map(|(color, _)| color)
        .unwrap_or(surface);
    edge.max(contrast(fill, surface))
}

/// Contrast between the lightest and darkest pixels inside the box: the mark, dot or dither
/// against the fill. Gradients in the fills are low contrast in the dark schemes.
fn mark_contrast(image: &Screenshot, cell: Rect) -> f64 {
    let inner = cell.inset(2);
    let mut min = [255u8; 3];
    let mut max = [0u8; 3];
    let mut min_l = f64::MAX;
    let mut max_l = f64::MIN;
    for y in inner.y..inner.bottom() {
        for x in inner.x..inner.right() {
            let color = rgb(image.pixel(x as u32, y as u32));
            let l = luminance(color);
            if l < min_l {
                min_l = l;
                min = color;
            }
            if l > max_l {
                max_l = l;
                max = color;
            }
        }
    }
    contrast(max, min)
}

struct CheckApp {
    checks: [Handle<CheckBox<()>>; 9],
    radios: [Handle<RadioButton<()>>; 8],
}

const CHECK_UNCHECKED: usize = 0;
const CHECK_CHECKED: usize = 1;
const CHECK_GRAYED: usize = 2;
const CHECK_DISABLED: usize = 3;
const CHECK_CHECKED_DISABLED: usize = 4;
const CHECK_HOT: usize = 5;
const CHECK_CHECKED_HOT: usize = 6;
const CHECK_PRESSED: usize = 7;
const CHECK_CHECKED_PRESSED: usize = 8;

const RADIO_UNCHECKED: usize = 0;
const RADIO_CHECKED: usize = 1;
const RADIO_DISABLED: usize = 2;
const RADIO_CHECKED_DISABLED: usize = 3;
const RADIO_HOT: usize = 4;
const RADIO_CHECKED_HOT: usize = 5;
const RADIO_PRESSED: usize = 6;
const RADIO_CHECKED_PRESSED: usize = 7;

impl Application for CheckApp {
    type Message = ();

    fn init(ui: &mut Ui<()>) -> Self {
        register_fonts(ui);
        let mut form = ui.form().caption("Marks").position(4, 4).size(480, 360);
        let mut checks = Vec::new();
        let specs: [(CheckState, bool, bool); 9] = [
            (CheckState::Unchecked, true, false),
            (CheckState::Checked, true, false),
            (CheckState::Grayed, true, false),
            (CheckState::Unchecked, false, false),
            (CheckState::Checked, false, false),
            (CheckState::Unchecked, true, false),
            (CheckState::Checked, true, false),
            (CheckState::Unchecked, true, false),
            (CheckState::Checked, true, false),
        ];
        for (index, (state, enabled, _)) in specs.into_iter().enumerate() {
            let mut box_widget = CheckBox::new(format!("Check {}", index + 1))
                .state(state)
                .bounds(24, 20 + index as i32 * 30, 160, 17);
            if !enabled {
                box_widget = box_widget.enabled(false);
            }
            checks.push(form.add(box_widget));
        }
        let mut radios = Vec::new();
        let radio_specs: [(bool, bool); 8] = [
            (false, true),
            (true, true),
            (false, false),
            (true, false),
            (false, true),
            (true, true),
            (false, true),
            (true, true),
        ];
        for (index, (checked, enabled)) in radio_specs.into_iter().enumerate() {
            // Each radio needs its own parent so checking one does not clear its siblings.
            let panel = form.add(Panel::new().bevel_outer(Bevel::None).bounds(
                240,
                20 + index as i32 * 30,
                180,
                18,
            ));
            let mut radio = RadioButton::new(format!("Radio {}", index + 1)).bounds(4, 0, 170, 17);
            if checked {
                radio = radio.checked(true);
            }
            if !enabled {
                radio = radio.enabled(false);
            }
            radios.push(form.add_to(panel, radio));
        }
        CheckApp {
            checks: checks.try_into().expect("nine checks"),
            radios: radios.try_into().expect("eight radios"),
        }
    }

    fn update(&mut self, _message: (), _ui: &mut Ui<()>) {}
}

fn center(rect: Rect) -> Point {
    Point::new(rect.x + rect.width / 2, rect.y + rect.height / 2)
}

fn check_metrics(h: &mut Harness<CheckApp>, cell: Rect) -> (f64, f64) {
    let image = h.render();
    (
        edge_or_fill_contrast(&image, cell),
        mark_contrast(&image, cell),
    )
}

struct Report {
    scheme: &'static str,
    failures: Vec<String>,
}

impl Report {
    fn new(scheme: &'static str) -> Self {
        Self {
            scheme,
            failures: Vec::new(),
        }
    }

    fn at_least(&mut self, label: &str, ratio: f64, minimum: f64) {
        if ratio + 1e-9 < minimum {
            self.failures.push(format!(
                "{}: {label} contrast {ratio:.2} is below {minimum:.1}:1",
                self.scheme
            ));
        }
    }

    fn not_stronger(&mut self, label: &str, disabled: f64, enabled: f64) {
        if disabled > enabled + 1e-6 {
            self.failures.push(format!(
                "{}: {label} {disabled:.2} is stronger than enabled {enabled:.2}",
                self.scheme
            ));
        }
    }
}

#[test]
fn dark_schemes_check_and_radio_marks_meet_contrast() {
    let mut failures = Vec::new();
    for (name, theme, scheme_name) in dark_cases() {
        let mut r = Report::new(name);
        let mut h = Harness::<CheckApp>::new(500, 400).expect("a GPU adapter");
        apply_dark(&mut h, &theme, scheme_name);
        h.render();

        let check_rects: Vec<Rect> = (0..9)
            .map(|index| {
                let rect = h.widget_rect(h.app().checks[index]).expect("check rect");
                cell_rect(rect)
            })
            .collect();
        let radio_rects: Vec<Rect> = (0..8)
            .map(|index| {
                let rect = h.widget_rect(h.app().radios[index]).expect("radio rect");
                cell_rect(rect)
            })
            .collect();

        // Normal, checked, grayed and disabled.
        let check_unchecked = check_rects[CHECK_UNCHECKED];
        let (edge, _) = check_metrics(&mut h, check_unchecked);
        r.at_least("unchecked check box edge/fill", edge, 3.0);
        let check_checked = check_rects[CHECK_CHECKED];
        let (edge, mark) = check_metrics(&mut h, check_checked);
        r.at_least("checked check box edge/fill", edge, 3.0);
        r.at_least("check mark", mark, 3.0);
        let check_grayed = check_rects[CHECK_GRAYED];
        let (edge, third) = check_metrics(&mut h, check_grayed);
        r.at_least("grayed check box edge/fill", edge, 3.0);
        r.at_least("check box third state", third, 3.0);

        let radio_unchecked = radio_rects[RADIO_UNCHECKED];
        let (edge, _) = check_metrics(&mut h, radio_unchecked);
        r.at_least("unchecked radio edge/fill", edge, 3.0);
        let radio_checked = radio_rects[RADIO_CHECKED];
        let (edge, dot) = check_metrics(&mut h, radio_checked);
        r.at_least("checked radio edge/fill", edge, 3.0);
        r.at_least("radio dot", dot, 3.0);

        // Disabled controls must not be stronger than enabled ones.
        let check_disabled = check_rects[CHECK_DISABLED];
        let (disabled_edge, _) = check_metrics(&mut h, check_disabled);
        let image = h.render();
        let enabled_edge = edge_or_fill_contrast(&image, check_unchecked);
        r.not_stronger("disabled check box edge/fill", disabled_edge, enabled_edge);
        let check_checked_disabled = check_rects[CHECK_CHECKED_DISABLED];
        let (_, disabled_mark) = check_metrics(&mut h, check_checked_disabled);
        r.not_stronger("disabled check mark", disabled_mark, mark);
        let radio_disabled = radio_rects[RADIO_DISABLED];
        let (disabled_edge, _) = check_metrics(&mut h, radio_disabled);
        let image = h.render();
        let enabled_edge = edge_or_fill_contrast(&image, radio_unchecked);
        r.not_stronger("disabled radio edge/fill", disabled_edge, enabled_edge);
        let radio_checked_disabled = radio_rects[RADIO_CHECKED_DISABLED];
        let (_, disabled_dot) = check_metrics(&mut h, radio_checked_disabled);
        r.not_stronger("disabled radio dot", disabled_dot, dot);

        // Hot states.
        let away = Point::new(470, 360);
        for (index, label) in [(CHECK_HOT, "hot check box"), (RADIO_HOT, "hot radio")] {
            let (handle_rect, cell) = if label.starts_with("hot check") {
                let rect = h.widget_rect(h.app().checks[index]).expect("check rect");
                (rect, cell_rect(rect))
            } else {
                let rect = h.widget_rect(h.app().radios[index]).expect("radio rect");
                (rect, cell_rect(rect))
            };
            h.pointer_move(center(handle_rect));
            let (edge, _) = check_metrics(&mut h, cell);
            r.at_least(&format!("{label} edge/fill"), edge, 3.0);
            h.pointer_move(away);
        }
        for (index, label) in [
            (CHECK_CHECKED_HOT, "hot checked check box"),
            (RADIO_CHECKED_HOT, "hot checked radio"),
        ] {
            let (handle_rect, cell) = if label.contains("check box") {
                let rect = h.widget_rect(h.app().checks[index]).expect("check rect");
                (rect, cell_rect(rect))
            } else {
                let rect = h.widget_rect(h.app().radios[index]).expect("radio rect");
                (rect, cell_rect(rect))
            };
            h.pointer_move(center(handle_rect));
            let (edge, mark) = check_metrics(&mut h, cell);
            r.at_least(&format!("{label} edge/fill"), edge, 3.0);
            r.at_least(&format!("{label} mark"), mark, 3.0);
            h.pointer_move(away);
        }

        // Pressed states. The checked states are measured before release so the click does
        // not clear them first.
        for (index, label) in [
            (CHECK_CHECKED_PRESSED, "pressed checked check box"),
            (RADIO_CHECKED_PRESSED, "pressed checked radio"),
            (CHECK_PRESSED, "pressed check box"),
            (RADIO_PRESSED, "pressed radio"),
        ] {
            let (handle_rect, cell) = if label.contains("check box") {
                let rect = h.widget_rect(h.app().checks[index]).expect("check rect");
                (rect, cell_rect(rect))
            } else {
                let rect = h.widget_rect(h.app().radios[index]).expect("radio rect");
                (rect, cell_rect(rect))
            };
            h.pointer_move(center(handle_rect));
            h.pointer_down();
            let (edge, mark) = check_metrics(&mut h, cell);
            r.at_least(&format!("{label} edge/fill"), edge, 3.0);
            if label.contains("checked") {
                r.at_least(&format!("{label} mark"), mark, 3.0);
            }
            h.pointer_up();
            h.pointer_move(away);
        }
        failures.extend(r.failures);
    }
    assert!(
        failures.is_empty(),
        "dark contrast failures:\n{}",
        failures.join("\n")
    );
}

struct ArrowApp {
    hscroll: Handle<ScrollBar<()>>,
    hscroll_disabled: Handle<ScrollBar<()>>,
    vscroll: Handle<ScrollBar<()>>,
    combo: Handle<ComboBox<()>>,
    combo_disabled: Handle<ComboBox<()>>,
    spin: Handle<SpinEdit<()>>,
    spin_disabled: Handle<SpinEdit<()>>,
    calendar: Handle<MonthCalendar<()>>,
    tree: Handle<TreeView<()>>,
    trackbar: Handle<TrackBar<()>>,
    trackbar_disabled: Handle<TrackBar<()>>,
    status: Handle<StatusBar<()>>,
}

impl Application for ArrowApp {
    type Message = ();

    fn init(ui: &mut Ui<()>) -> Self {
        register_fonts(ui);
        let mut form = ui.form().caption("Arrows").position(4, 4).size(620, 380);
        let hscroll = form.add(
            ScrollBar::horizontal()
                .range(100, 50)
                .with_position(0)
                .bounds(24, 24, 150, 16),
        );
        let hscroll_disabled = form.add(
            ScrollBar::horizontal()
                .range(100, 50)
                .with_position(0)
                .enabled(false)
                .bounds(24, 48, 150, 16),
        );
        let vscroll = form.add(
            ScrollBar::vertical()
                .range(100, 50)
                .with_position(0)
                .bounds(24, 76, 16, 100),
        );
        let combo = form.add(
            ComboBox::new()
                .items(["One", "Two", "Three"])
                .with_selected(0)
                .bounds(200, 24, 150, 22),
        );
        let combo_disabled = form.add(
            ComboBox::new()
                .items(["One", "Two"])
                .with_selected(0)
                .enabled(false)
                .bounds(200, 56, 150, 22),
        );
        let spin = form.add(
            SpinEdit::new()
                .range(0, 100)
                .with_value(42)
                .bounds(200, 96, 150, 23),
        );
        let spin_disabled = form.add(
            SpinEdit::new()
                .range(0, 100)
                .with_value(42)
                .enabled(false)
                .bounds(200, 128, 150, 23),
        );
        let date = Date::new(2026, 12, 12);
        let calendar = form.add(
            MonthCalendar::new()
                .with_date(date)
                .today(date)
                .bounds(400, 24, 180, 150),
        );
        let mut tree = TreeView::new().bounds(420, 190, 180, 100);
        let root = tree.add_root(TreeNode::new("Root").has_children(true));
        tree.add_child(root, TreeNode::new("Child"));
        tree.add_root(TreeNode::new("Closed").has_children(true));
        tree.expand(root);
        let tree = form.add(tree);
        let trackbar = form.add(
            TrackBar::horizontal()
                .with_range(0, 10)
                .with_position(5)
                .bounds(200, 190, 180, 45),
        );
        let trackbar_disabled = form.add(
            TrackBar::horizontal()
                .with_range(0, 10)
                .with_position(5)
                .enabled(false)
                .bounds(200, 240, 180, 45),
        );
        let status = form.add(StatusBar::new().simple_text("Ready"));
        ArrowApp {
            hscroll,
            hscroll_disabled,
            vscroll,
            combo,
            combo_disabled,
            spin,
            spin_disabled,
            calendar,
            tree,
            trackbar,
            trackbar_disabled,
            status,
        }
    }

    fn update(&mut self, _message: (), _ui: &mut Ui<()>) {}
}

fn glyph_contrast(image: &Screenshot, region: Rect) -> f64 {
    let background = mode_color(image, region).unwrap_or([0, 0, 0]);
    max_contrast_in(image, region, background)
}

fn contrast_inside_against_ring(image: &Screenshot, inner: Rect, ring: i32) -> f64 {
    let outer = Rect::new(
        inner.x - ring,
        inner.y - ring,
        inner.width + 2 * ring,
        inner.height + 2 * ring,
    );
    let mut counts: HashMap<[u8; 3], usize> = HashMap::new();
    for y in outer.y.max(0)..outer.bottom().min(image.height as i32) {
        for x in outer.x.max(0)..outer.right().min(image.width as i32) {
            if x >= inner.x && x < inner.right() && y >= inner.y && y < inner.bottom() {
                continue;
            }
            *counts
                .entry(rgb(image.pixel(x as u32, y as u32)))
                .or_default() += 1;
        }
    }
    let background = counts
        .into_iter()
        .max_by_key(|(_, count)| *count)
        .map(|(color, _)| color)
        .unwrap_or([0, 0, 0]);
    max_contrast_in(image, inner, background)
}

fn is_themed<A: Application>(h: &mut Harness<A>, part: &str) -> bool {
    h.ui()
        .theme()
        .is_some_and(|theme| theme.resolve(part).is_some())
}

fn metrics<A: Application>(h: &mut Harness<A>) -> bevel::ThemeMetrics {
    h.ui()
        .theme()
        .map(|theme| *theme.metrics())
        .unwrap_or_default()
}

#[test]
fn dark_schemes_arrows_and_thumb_meet_contrast() {
    let mut failures = Vec::new();
    for (name, theme, scheme_name) in dark_cases() {
        let mut r = Report::new(name);
        let mut h = Harness::<ArrowApp>::new(640, 420).expect("a GPU adapter");
        apply_dark(&mut h, &theme, scheme_name);
        let m = metrics(&mut h);
        let spin_themed = is_themed(&mut h, "Edit.Field.Normal");
        let image = h.render();

        // Scrollbar arrows (the horizontal bar's right arrow includes the Aero mirror fix).
        let hbar = h.widget_rect(h.app().hscroll).expect("hscroll rect");
        let arrow = hbar.height;
        let left = Rect::new(hbar.x, hbar.y, arrow, hbar.height);
        let right = Rect::new(hbar.right() - arrow, hbar.y, arrow, hbar.height);
        let left_c = glyph_contrast(&image, left.inset(3));
        let right_c = glyph_contrast(&image, right.inset(3));
        r.at_least("horizontal scrollbar left arrow", left_c, 2.0);
        r.at_least("horizontal scrollbar right arrow", right_c, 2.0);
        let vbar = h.widget_rect(h.app().vscroll).expect("vscroll rect");
        let up = Rect::new(vbar.x, vbar.y, vbar.width, vbar.width);
        let down = Rect::new(vbar.x, vbar.bottom() - vbar.width, vbar.width, vbar.width);
        r.at_least(
            "vertical scrollbar up arrow",
            glyph_contrast(&image, up.inset(3)),
            2.0,
        );
        r.at_least(
            "vertical scrollbar down arrow",
            glyph_contrast(&image, down.inset(3)),
            2.0,
        );

        // Combo drop arrows.
        let combo_button = |handle| {
            let r = h.widget_rect(handle).expect("combo rect");
            let bw = m.combo_button_width;
            Rect::new(r.right() - 2 - bw, r.y + 2, bw, r.height - 4)
        };
        let combo_rect = combo_button(h.app().combo);
        let combo_glyph = Rect::new(
            combo_rect.x + 3,
            combo_rect.y + 3,
            combo_rect.width - 6,
            combo_rect.height - 6,
        );
        let combo_c = glyph_contrast(&image, combo_glyph);
        r.at_least("combo box arrow", combo_c, 2.0);

        // Spin arrows.
        let spin_buttons = |h: &Harness<ArrowApp>, handle| -> (Rect, Rect) {
            let r = h.widget_rect(handle).expect("spin rect");
            if spin_themed {
                let buddy_h = (r.height - 4).max(1);
                let top = buddy_h / 2;
                let x = r.right() - 2 - 16;
                let y = r.y + 2;
                (
                    Rect::new(x, y, 16, top),
                    Rect::new(x, y + top, 16, buddy_h - top),
                )
            } else {
                let h = (r.height - 1).max(1);
                let top = h / 2;
                let x = r.right() - 16;
                (
                    Rect::new(x, r.y, 16, top),
                    Rect::new(x, r.y + top, 16, h - top),
                )
            }
        };
        let (up, down) = spin_buttons(&h, h.app().spin);
        let spin_c = glyph_contrast(&image, up).max(glyph_contrast(&image, down));
        r.at_least("spin button arrow", spin_c, 2.0);

        // Calendar month arrows.
        let cal = h.widget_rect(h.app().calendar).expect("calendar rect");
        let border = m.calendar_inset.max(1);
        let inner_x = cal.x + border;
        let inner_w = (cal.width - 2 * border).max(7);
        let inner_y = cal.y + border;
        let arrow_w = 16.min(inner_w / 3).max(8);
        let title_h = m.calendar_title_height.max(1);
        let prev_cell = Rect::new(inner_x + 2, inner_y, arrow_w, title_h);
        let next_cell = Rect::new(inner_x + inner_w - arrow_w - 2, inner_y, arrow_w, title_h);
        let arrow_rect = |cell: Rect| {
            Rect::new(
                cell.x + (cell.width - 4) / 2,
                cell.y + (cell.height - 7).max(0) / 2,
                4,
                7,
            )
        };
        let prev_bg = mode_color(&image, prev_cell).unwrap_or([0, 0, 0]);
        let next_bg = mode_color(&image, next_cell).unwrap_or([0, 0, 0]);
        r.at_least(
            "calendar previous month arrow",
            max_contrast_in(&image, arrow_rect(prev_cell), prev_bg),
            2.0,
        );
        r.at_least(
            "calendar next month arrow",
            max_contrast_in(&image, arrow_rect(next_cell), next_bg),
            2.0,
        );

        // Tree expand/collapse boxes.
        let tree_rect = h.widget_rect(h.app().tree).expect("tree rect");
        let tree_border = m.field_border.max(0);
        let row_h = if m.tree_row_height > 0 {
            m.tree_row_height
        } else {
            16
        };
        let box_size = m.tree_box.max(1);
        let box_at = |row: i32| {
            let x = tree_rect.x + tree_border + 8;
            let y = tree_rect.y + tree_border + row * row_h + row_h / 2;
            Rect::new(x - box_size / 2, y - box_size / 2, box_size, box_size)
        };
        let open_box = box_at(0);
        let closed_box = box_at(2);
        let open_c = contrast_inside_against_ring(&image, open_box, 4);
        let closed_c = contrast_inside_against_ring(&image, closed_box, 4);
        r.at_least("tree open box", open_c, 2.0);
        r.at_least("tree closed box", closed_c, 2.0);

        // Trackbar thumb.
        let thumb_rect = |h: &Harness<ArrowApp>, handle| -> Rect {
            let r = h.widget_rect(handle).expect("trackbar rect");
            // Horizontal, bottom-right ticks, position 5 of 0..=10, wide channel (20 px).
            let length = r.width;
            let inset = 8;
            let thumb_w = 11;
            let span = 10;
            let travel = length - 2 * inset - thumb_w;
            let offset = 5 * travel;
            let along = inset + ((offset * 2 + span) / (2 * span));
            Rect::new(r.x + along, r.y + 1, thumb_w, 20)
        };
        let thumb = thumb_rect(&h, h.app().trackbar);
        let thumb_c = contrast_inside_against_ring(&image, thumb, 5);
        r.at_least("trackbar thumb", thumb_c, 2.0);

        // Status-bar size grip.
        let status = h.widget_rect(h.app().status).expect("status rect");
        let grip = Rect::new(
            status.right() - m.status_grip_box,
            status.bottom() - m.status_grip_box,
            m.status_grip_box,
            m.status_grip_box,
        );
        let grip_c = contrast_inside_against_ring(&image, grip, 3);
        r.at_least("size grip", grip_c, 2.0);

        // Disabled variants must never be stronger, and the disabled arrows stay readable.
        let hb = h
            .widget_rect(h.app().hscroll_disabled)
            .expect("disabled hscroll");
        let disabled_right = Rect::new(hb.right() - hb.height, hb.y, hb.height, hb.height);
        let disabled_arrow = glyph_contrast(&image, disabled_right.inset(3));
        r.not_stronger("disabled scrollbar arrow", disabled_arrow, right_c);
        let disabled_combo = combo_button(h.app().combo_disabled);
        let disabled_combo_c = glyph_contrast(
            &image,
            Rect::new(
                disabled_combo.x + 3,
                disabled_combo.y + 3,
                disabled_combo.width - 6,
                disabled_combo.height - 6,
            ),
        );
        r.not_stronger("disabled combo arrow", disabled_combo_c, combo_c);
        let (dup, ddown) = spin_buttons(&h, h.app().spin_disabled);
        let disabled_spin_c = glyph_contrast(&image, dup).max(glyph_contrast(&image, ddown));
        r.not_stronger("disabled spin arrow", disabled_spin_c, spin_c);
        let disabled_thumb = thumb_rect(&h, h.app().trackbar_disabled);
        let disabled_thumb_c = contrast_inside_against_ring(&image, disabled_thumb, 5);
        r.not_stronger("disabled trackbar thumb", disabled_thumb_c, thumb_c);
        failures.extend(r.failures);
    }
    assert!(
        failures.is_empty(),
        "dark contrast failures:\n{}",
        failures.join("\n")
    );
}

struct CompactThumbApp {
    trackbar: Handle<TrackBar<()>>,
    trackbar_disabled: Handle<TrackBar<()>>,
}

impl Application for CompactThumbApp {
    type Message = ();

    fn init(ui: &mut Ui<()>) -> Self {
        register_fonts(ui);
        let mut form = ui
            .form()
            .caption("Compact thumbs")
            .position(4, 4)
            .size(180, 90);
        let trackbar = form.add(
            TrackBar::horizontal()
                .compact()
                .with_range(10, 100)
                .with_position(35)
                .bounds(20, 20, 48, 16),
        );
        let trackbar_disabled = form.add(
            TrackBar::horizontal()
                .compact()
                .with_range(10, 100)
                .with_position(35)
                .enabled(false)
                .bounds(20, 48, 48, 16),
        );
        CompactThumbApp {
            trackbar,
            trackbar_disabled,
        }
    }

    fn update(&mut self, _: (), _: &mut Ui<()>) {}
}

fn compact_thumb(rect: Rect) -> Rect {
    // 48 px bar, 5 px insets, 11 px thumb, travel 27; position 35 of 10..100 -> 13.
    Rect::new(rect.x + 13, rect.y + 1, 11, 12)
}

fn thumb_body_and_edge(image: &Screenshot, thumb: Rect, face: [u8; 3]) -> (f64, f64) {
    let mut edge = 1.0_f64;
    let mut counts: HashMap<[u8; 3], usize> = HashMap::new();
    for y in 0..thumb.height {
        for x in 0..thumb.width {
            let color = rgb(image.pixel((thumb.x + x) as u32, (thumb.y + y) as u32));
            if x == 0 || x == thumb.width - 1 || y == 0 || y == thumb.height - 1 {
                edge = edge.max(contrast(color, face));
            } else if x >= 2 && x < thumb.width - 2 && y >= 2 && y < thumb.height - 2 {
                *counts.entry(color).or_default() += 1;
            }
        }
    }
    let body = counts
        .into_iter()
        .max_by_key(|(_, count)| *count)
        .map(|(color, _)| contrast(color, face))
        .unwrap_or(1.0);
    (body, edge)
}

#[test]
fn dark_schemes_compact_trackbar_body_and_edge_meet_contrast() {
    let mut failures = Vec::new();
    for (name, theme, scheme_name) in dark_cases() {
        let mut r = Report::new(name);
        let mut h = Harness::<CompactThumbApp>::new(200, 120).expect("a GPU adapter");
        apply_dark(&mut h, &theme, scheme_name);
        let face = {
            let s = h.ui().scheme();
            [s.button_face.r, s.button_face.g, s.button_face.b]
        };
        let normal_rect = compact_thumb(h.widget_rect(h.app().trackbar).expect("compact bar"));
        let disabled_rect = compact_thumb(
            h.widget_rect(h.app().trackbar_disabled)
                .expect("disabled compact bar"),
        );
        let image = h.render();
        let (normal_body, normal_edge) = thumb_body_and_edge(&image, normal_rect, face);
        r.at_least("compact thumb body", normal_body, 2.0);
        r.at_least("compact thumb edge", normal_edge, 3.0);

        let center = center(normal_rect);
        h.pointer_move(center);
        let hot = h.render();
        let (hot_body, hot_edge) = thumb_body_and_edge(&hot, normal_rect, face);
        r.at_least("compact hot thumb body", hot_body, 2.0);
        r.at_least("compact hot thumb edge", hot_edge, 3.0);

        h.mouse_button(MouseButton::Left, true);
        let pressed = h.render();
        let (pressed_body, pressed_edge) = thumb_body_and_edge(&pressed, normal_rect, face);
        r.at_least("compact pressed thumb body", pressed_body, 2.0);
        r.at_least("compact pressed thumb edge", pressed_edge, 3.0);
        h.mouse_button(MouseButton::Left, false);
        h.pointer_leave();

        let (disabled_body, disabled_edge) = thumb_body_and_edge(&image, disabled_rect, face);
        r.not_stronger("disabled compact thumb body", disabled_body, normal_body);
        r.not_stronger("disabled compact thumb edge", disabled_edge, normal_edge);
        failures.extend(r.failures);
    }
    assert!(
        failures.is_empty(),
        "dark compact trackbar contrast failures:\n{}",
        failures.join("\n")
    );
}
