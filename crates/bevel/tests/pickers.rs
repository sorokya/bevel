//! PickList, LinkLabel and images on Label/Button: behavior, messages, theming and snapshots.

#![cfg(not(target_arch = "wasm32"))]

use bevel::{
    Application, Button, Font, FormId, Handle, Image, Key, Label, LinkLabel, Modifiers, PickList,
    PickRow, Point, Rect, Theme, Ui, testing::Harness,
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
    Pick(usize),
    Cancel,
    Filter(String),
    Link,
}

struct PickerApp {
    form: FormId,
    pick: Handle<PickList<Msg>>,
    external: Handle<PickList<Msg>>,
    link: Handle<LinkLabel<Msg>>,
    always_link: Handle<LinkLabel<Msg>>,
    focus_link: Handle<LinkLabel<Msg>>,
    disabled_link: Handle<LinkLabel<Msg>>,
    #[allow(dead_code)]
    image_label: Handle<Label>,
    #[allow(dead_code)]
    big_label: Handle<Label>,
    #[allow(dead_code)]
    image_button: Handle<Button<Msg>>,
    #[allow(dead_code)]
    disabled_image_button: Handle<Button<Msg>>,
    log: Vec<Msg>,
}

fn icon(size: u32, base: [u8; 4]) -> Image {
    let mut pixels = vec![0u8; (size * size * 4) as usize];
    for y in 0..size {
        for x in 0..size {
            let color = if x == 0 || y == 0 || x == size - 1 || y == size - 1 {
                [0, 0, 0, 255]
            } else if (x + y) % 4 == 0 {
                [255, 255, 255, 255]
            } else {
                base
            };
            let at = ((y * size + x) * 4) as usize;
            pixels[at..at + 4].copy_from_slice(&color);
        }
    }
    Image::from_rgba(size, size, pixels).expect("a valid icon")
}

fn rows() -> Vec<PickRow> {
    vec![
        PickRow::new("Wooden Sword").detail("Weapon"),
        PickRow::new("Iron Shield").detail("Armor"),
        PickRow::new("Health Potion").detail("Consumable"),
        PickRow::new("Mana Potion").detail("Consumable"),
        PickRow::new("Gold Coins").detail("Currency"),
        PickRow::new("Leather Boots").detail("Armor"),
        PickRow::new("Fire Staff").detail("Weapon"),
        PickRow::new("Silver Ring").detail("Accessory"),
        PickRow::new("Bread").detail("Food"),
        PickRow::new("Apple").detail("Food"),
        PickRow::new("Torch").detail("Light"),
        PickRow::new("Map").detail("Quest"),
    ]
}

fn image_rows() -> Vec<PickRow> {
    let colors = [
        [192, 64, 64, 255],
        [64, 128, 192, 255],
        [64, 160, 80, 255],
        [192, 160, 64, 255],
        [128, 80, 160, 255],
        [64, 160, 160, 255],
    ];
    rows()
        .into_iter()
        .take(6)
        .zip(colors)
        .map(|(row, color)| row.image(icon(16, color)))
        .collect()
}

impl Application for PickerApp {
    type Message = Msg;

    fn init(ui: &mut Ui<Msg>) -> Self {
        ui.set_font(Font::from_bytes(FONT).expect("valid font"));
        ui.set_keyboard_cues(bevel::KeyboardCues::Always);
        let mut form = ui.form().caption("Pickers").position(4, 4).size(460, 380);
        let pick = form.add(
            PickList::new()
                .rows(rows())
                .visible_rows(6)
                .width(320)
                .on_pick(Msg::Pick)
                .on_cancel(Msg::Cancel),
        );
        let external = form.add(
            PickList::new()
                .rows(rows())
                .visible_rows(5)
                .on_filter(Msg::Filter)
                .on_pick(Msg::Pick)
                .on_cancel(Msg::Cancel),
        );
        let image_label = form.add(
            Label::new("Label with image")
                .image(icon(16, [192, 64, 64, 255]))
                .bounds(12, 12, 10, 10),
        );
        let big_label = form.add(
            Label::new("32 px")
                .image(icon(32, [64, 128, 192, 255]))
                .bounds(12, 40, 10, 10),
        );
        let image_button = form.add(
            Button::new("&Save")
                .image(icon(16, [64, 160, 80, 255]))
                .bounds(180, 12, 110, 25)
                .on_click(Msg::Link),
        );
        let disabled_image_button = form.add(
            Button::new("Disabled")
                .image(icon(16, [192, 160, 64, 255]))
                .enabled(false)
                .bounds(180, 44, 110, 25),
        );
        form.add(
            Button::new("32 px")
                .image(icon(32, [128, 80, 160, 255]))
                .bounds(300, 12, 120, 38),
        );
        let link = form.add(
            LinkLabel::new("Normal link")
                .bounds(12, 90, 10, 10)
                .on_click(Msg::Link),
        );
        let always_link = form.add(
            LinkLabel::new("Always underlined")
                .always_underline(true)
                .bounds(120, 90, 10, 10)
                .on_click(Msg::Link),
        );
        let focus_link = form.add(
            LinkLabel::new("Focused link")
                .bounds(12, 112, 10, 10)
                .on_click(Msg::Link),
        );
        let disabled_link = form.add(
            LinkLabel::new("Disabled link")
                .enabled(false)
                .bounds(120, 112, 10, 10)
                .on_click(Msg::Link),
        );
        PickerApp {
            form: form.id(),
            pick,
            external,
            link,
            always_link,
            focus_link,
            disabled_link,
            image_label,
            big_label,
            image_button,
            disabled_image_button,
            log: Vec::new(),
        }
    }

    fn update(&mut self, message: Msg, ui: &mut Ui<Msg>) {
        self.log.push(message.clone());
        if let Msg::Filter(text) = &message {
            let needle = text.to_lowercase();
            let filtered: Vec<PickRow> = rows()
                .into_iter()
                .filter(|row| row.text.to_lowercase().contains(&needle))
                .collect();
            ui[self.external].set_rows(filtered);
        }
    }
}

fn harness() -> Harness<PickerApp> {
    Harness::new(480, 420).expect("a GPU adapter")
}

fn client_origin(h: &Harness<PickerApp>) -> Point {
    h.form_client_rect(h.app().form)
        .expect("the form is open")
        .origin()
}

fn popup_rect(h: &mut Harness<PickerApp>) -> Rect {
    h.ui()
        .popup_rect(0)
        .expect("the pick list popup is open")
        .translate(client_origin(h))
}

fn open(h: &mut Harness<PickerApp>, pick: Handle<PickList<Msg>>) {
    h.ui().open_pick_list(pick, Rect::new(20, 150, 140, 21));
    h.render();
}

#[test]
fn typing_filters_and_enter_picks_the_original_row_index() {
    let mut h = harness();
    let pick = h.app().pick;
    open(&mut h, pick);
    assert!(h.ui()[pick].is_open());
    assert!(h.ui().has_popup());
    assert!(
        h.has_focus(pick),
        "the pick list keeps the keyboard focus in its filter edit"
    );
    h.type_text("weapon");
    assert_eq!(h.ui()[pick].filter(), "weapon");
    // The first row matching both primary and detail text is Wooden Sword (index 0).
    assert_eq!(h.ui()[pick].selected(), Some(0));
    h.press_key(Key::Down, Modifiers::NONE);
    assert_eq!(
        h.ui()[pick].selected(),
        Some(6),
        "Fire Staff is the next match"
    );
    h.press_key(Key::Up, Modifiers::NONE);
    assert_eq!(h.ui()[pick].selected(), Some(0));
    h.press_key(Key::Enter, Modifiers::NONE);
    assert!(!h.ui()[pick].is_open());
    assert!(!h.ui().has_popup());
    assert_eq!(h.app().log, [Msg::Pick(0)]);
}

#[test]
fn keyboard_navigation_pages_home_end_and_escape_cancel() {
    let mut h = harness();
    let pick = h.app().pick;
    open(&mut h, pick);
    assert_eq!(h.ui()[pick].selected(), Some(0));
    h.press_key(Key::Down, Modifiers::NONE);
    assert_eq!(h.ui()[pick].selected(), Some(1));
    h.press_key(Key::Up, Modifiers::NONE);
    assert_eq!(h.ui()[pick].selected(), Some(0));
    h.press_key(Key::End, Modifiers::NONE);
    assert_eq!(h.ui()[pick].selected(), Some(11));
    h.press_key(Key::Home, Modifiers::NONE);
    assert_eq!(h.ui()[pick].selected(), Some(0));
    h.press_key(Key::PageDown, Modifiers::NONE);
    assert_eq!(h.ui()[pick].selected(), Some(6));
    h.press_key(Key::PageUp, Modifiers::NONE);
    assert_eq!(h.ui()[pick].selected(), Some(0));
    h.press_key(Key::Escape, Modifiers::NONE);
    assert!(!h.ui()[pick].is_open());
    assert_eq!(h.app().log, [Msg::Cancel]);
}

#[test]
fn hovering_highlights_clicking_picks_wheel_scrolls_and_outside_click_cancels() {
    let mut h = harness();
    let pick = h.app().pick;
    open(&mut h, pick);
    let popup = popup_rect(&mut h);
    // Row height is 18 px in Classic; rows start below the 21 px filter edit and 1 px border.
    let row_y = |row: i32| popup.y + 1 + 21 + row * 18 + 9;
    h.pointer_move(Point::new(popup.x + 20, row_y(2)));
    assert_eq!(h.ui()[pick].selected(), Some(2), "hover highlights the row");
    h.click(Point::new(popup.x + 20, row_y(3)));
    assert_eq!(h.app().log, [Msg::Pick(3)]);
    assert!(!h.ui()[pick].is_open());

    open(&mut h, pick);
    assert_eq!(h.ui()[pick].top_row(), 0);
    let popup = popup_rect(&mut h);
    h.wheel(Point::new(popup.x + 20, popup.y + 40), -1);
    assert_eq!(
        h.ui()[pick].top_row(),
        3,
        "a wheel notch scrolls three rows"
    );

    // Clicking outside the popup cancels and does not reach the form's widgets.
    h.click(Point::new(client_origin(&h).x + 6, client_origin(&h).y + 6));
    assert!(!h.ui()[pick].is_open());
    assert!(h.app().log.contains(&Msg::Cancel));
    assert!(!h.app().log.contains(&Msg::Link));
}

#[test]
fn rows_and_images_can_be_updated_while_open_without_losing_filter_or_selection() {
    let mut h = harness();
    let pick = h.app().pick;
    open(&mut h, pick);
    h.type_text("s");
    let selected = h.ui()[pick].selected();
    assert!(selected.is_some());
    let filter = h.ui()[pick].filter().to_owned();
    // A background decoder delivers pictures for rows that already exist.
    for row in 0..12 {
        h.ui()[pick].set_row_image(row, Some(icon(16, [20, 120, 200, 255])));
    }
    h.render();
    assert_eq!(h.ui()[pick].filter(), filter);
    assert_eq!(h.ui()[pick].selected(), selected);
    assert!(h.ui()[pick].is_open());
    // Replacing the rows keeps the filter text and the selected row when it still matches.
    let updated: Vec<PickRow> = rows()
        .into_iter()
        .map(|row| row.image(icon(16, [200, 120, 20, 255])))
        .collect();
    h.ui()[pick].set_rows(updated);
    assert_eq!(h.ui()[pick].filter(), filter);
    assert_eq!(h.ui()[pick].selected(), selected);
    assert_eq!(h.ui()[pick].len(), 12);
}

#[test]
fn external_filtering_sends_the_text_and_uses_the_supplied_rows() {
    let mut h = harness();
    let external = h.app().external;
    open(&mut h, external);
    h.type_text("potion");
    let filters: Vec<String> = h
        .app()
        .log
        .iter()
        .filter_map(|message| match message {
            Msg::Filter(text) => Some(text.clone()),
            _ => None,
        })
        .collect();
    assert_eq!(
        filters,
        ["p", "po", "pot", "poti", "potio", "potion"]
            .map(String::from)
            .to_vec()
    );
    // The app answered each message with the rows matching that prefix; the last has two.
    assert_eq!(h.ui()[external].len(), 2);
    assert_eq!(h.ui()[external].selected(), Some(0));
    h.press_key(Key::Enter, Modifiers::NONE);
    assert_eq!(h.app().log.last(), Some(&Msg::Pick(0)));
}

#[test]
fn opening_a_point_flips_above_near_the_bottom_and_programmatic_close_is_silent() {
    let mut h = harness();
    let pick = h.app().pick;
    let client = h.form_client_rect(h.app().form).expect("the form");
    h.ui()
        .open_pick_list_at(pick, Point::new(client.width - 30, client.height - 8));
    h.render();
    let popup = h.ui().popup_rect(0).expect("open");
    let anchor = h.ui().popup_anchor(0).expect("anchor");
    assert_eq!(
        popup.bottom(),
        anchor.bottom(),
        "the list flips above the point"
    );
    assert!(popup.y < anchor.y);
    h.ui().close_pick_list(pick);
    assert!(!h.ui()[pick].is_open());
    assert!(!h.ui().has_popup());
    assert!(
        h.app().log.is_empty(),
        "programmatic open/close send nothing"
    );

    // Setters are silent too.
    h.ui()[pick].set_rows(image_rows());
    h.ui()[pick].set_selected(Some(2));
    h.ui()[pick].set_filter("pot");
    assert_eq!(h.ui()[pick].selected(), Some(2));
    assert_eq!(h.ui()[pick].filter(), "pot");
    assert!(h.app().log.is_empty());
}

#[test]
fn image_size_32_makes_room_for_32_pixel_icons() {
    let mut h = harness();
    let pick = h.app().pick;
    h.ui()[pick].set_rows(image_rows());
    h.ui()[pick].set_width(None);
    h.ui()[pick].set_image_size(16);
    open(&mut h, pick);
    let narrow = h.ui().popup_rect(0).unwrap().height;
    h.ui().close_pick_list(pick);
    h.ui()[pick].set_image_size(32);
    open(&mut h, pick);
    let big = h.ui().popup_rect(0).unwrap();
    assert!(big.height > narrow);
    assert!(big.height >= 6 * 34);
}

#[test]
fn image_label_button_and_link_label_behaviour() {
    let mut h = harness();
    let link = h.app().link;
    let always = h.app().always_link;
    let disabled = h.app().disabled_link;
    let button = h.app().image_button;

    // Image label auto-sizes to include its picture.
    let image_label = h.app().image_label;
    let big_label = h.app().big_label;
    let label_rect = h.widget_rect(image_label).unwrap();
    let big_rect = h.widget_rect(big_label).unwrap();
    assert!(big_rect.height >= 32);
    assert!(label_rect.height >= 16);
    assert!(h.ui()[image_label].caption() == "Label with image");

    // Clicking a link sends the message; Enter and Space do too after focus.
    h.click_widget(link);
    assert_eq!(h.app().log, [Msg::Link]);
    h.click_widget(always);
    assert_eq!(h.app().log, [Msg::Link, Msg::Link]);
    h.focus_widget(link);
    assert!(h.has_focus(link));
    h.press_key(Key::Enter, Modifiers::NONE);
    h.press_key(Key::Space, Modifiers::NONE);
    assert_eq!(h.app().log.len(), 4);
    // A disabled link ignores clicks and keys.
    h.click_widget(disabled);
    assert_eq!(h.app().log.len(), 4);

    // Button click still works with an image.
    h.click_widget(button);
    assert_eq!(h.app().log.len(), 5);
}

#[test]
fn ten_thousand_rows_filter_without_visible_lag() {
    let mut h = harness();
    let pick = h.app().pick;
    let rows: Vec<PickRow> = (0..10_000)
        .map(|index| {
            PickRow::new(format!("Record {index}")).detail(format!("group {}", index % 97))
        })
        .collect();
    h.ui()[pick].set_rows(rows);
    let queries = ["rec", "record 99", "group 42", "xyz"];
    let start = std::time::Instant::now();
    for query in queries {
        h.ui()[pick].set_filter(query);
    }
    let elapsed = start.elapsed();
    println!(
        "PickList: {} filters over 10,000 rows took {elapsed:?} ({:?} per keystroke)",
        queries.len(),
        elapsed / queries.len() as u32
    );
    assert_eq!(h.ui()[pick].filter(), "xyz");
    assert_eq!(h.ui()[pick].selected(), None, "no row matches xyz");
    // Opening a 10k-row list and filtering through actual key input also stays fast.
    h.ui()[pick].set_filter("");
    let start = std::time::Instant::now();
    open(&mut h, pick);
    h.type_text("record 99");
    let typing = start.elapsed();
    println!("PickList: open + typing 9 keys over 10,000 rows took {typing:?}");
    assert!(h.ui()[pick].is_open());
}

#[test]
fn anchor_to_widget_rect_and_ordering_messages() {
    let mut h = harness();
    let pick = h.app().pick;
    let client = client_origin(&h);
    let button = h.app().image_button;
    let target = h
        .widget_rect(button)
        .unwrap()
        .translate(Point::default() - client);
    h.ui().open_pick_list_below(pick, button);
    h.render();
    let popup = h.ui().popup_rect(0).expect("open");
    let form = h.form_rect(h.app().form).expect("the form");
    assert_eq!(popup.y, target.bottom());
    assert!(popup.x <= target.x);
    assert!(popup.right() <= form.width);
}

#[cfg(all(feature = "theme-xp", feature = "theme-vista"))]
fn register_theme_fonts(h: &mut Harness<PickerApp>, theme: &Theme) {
    h.ui().set_theme(theme.clone());
    for (family, bytes) in [
        ("bevel XP Sans", XP_FONT),
        ("bevel Caption Sans", CAPTION_FONT),
        ("bevel UI Sans", VISTA_FONT),
        ("bevel Vista UI Sans", VISTA_UI_FONT),
    ] {
        h.ui()
            .set_theme_font(family, Font::from_bytes(bytes).expect("valid theme font"));
    }
}

fn snapshot_pick_list(theme_name: &str, theme: Option<Theme>) {
    // Closed.
    let mut h = harness();
    if let Some(theme) = theme.clone() {
        #[cfg(all(feature = "theme-xp", feature = "theme-vista"))]
        register_theme_fonts(&mut h, &theme);
        #[cfg(not(all(feature = "theme-xp", feature = "theme-vista")))]
        let _ = theme;
    }
    h.assert_snapshot(&format!("pick_list_closed_{theme_name}"));

    // Open with an empty filter.
    let pick = h.app().pick;
    open(&mut h, pick);
    h.assert_snapshot(&format!("pick_list_empty_{theme_name}"));

    // Filtered.
    let mut h = harness();
    if let Some(theme) = theme.clone() {
        #[cfg(all(feature = "theme-xp", feature = "theme-vista"))]
        register_theme_fonts(&mut h, &theme);
        #[cfg(not(all(feature = "theme-xp", feature = "theme-vista")))]
        let _ = theme;
    }
    let pick = h.app().pick;
    open(&mut h, pick);
    h.type_text("weapon");
    h.assert_snapshot(&format!("pick_list_filtered_{theme_name}"));

    // With images.
    let mut h = harness();
    if let Some(theme) = theme {
        #[cfg(all(feature = "theme-xp", feature = "theme-vista"))]
        register_theme_fonts(&mut h, &theme);
        #[cfg(not(all(feature = "theme-xp", feature = "theme-vista")))]
        let _ = theme;
    }
    let pick = h.app().pick;
    h.ui()[pick].set_rows(image_rows());
    open(&mut h, pick);
    h.assert_snapshot(&format!("pick_list_images_{theme_name}"));
}

fn snapshot_images_and_links(theme_name: &str, theme: Option<Theme>) {
    let mut h = harness();
    if let Some(theme) = theme {
        #[cfg(all(feature = "theme-xp", feature = "theme-vista"))]
        register_theme_fonts(&mut h, &theme);
        #[cfg(not(all(feature = "theme-xp", feature = "theme-vista")))]
        let _ = theme;
    }
    let link = h.app().link;
    let rect = h.widget_rect(link).unwrap();
    h.pointer_move(Point::new(rect.x + 8, rect.y + 6));
    let focus_link = h.app().focus_link;
    h.focus_widget(focus_link);
    h.assert_snapshot(&format!("image_label_button_link_{theme_name}"));
}

#[test]
fn heading_rows_are_skipped_by_keyboard_pointer_and_selection() {
    let mut h = harness();
    let pick = h.app().pick;
    h.ui()[pick].set_rows(vec![
        PickRow::heading("Commands"),
        PickRow::new("Alpha"),
        PickRow::heading("Items"),
        PickRow::new("Beta"),
    ]);
    open(&mut h, pick);
    assert_eq!(
        h.ui()[pick].selected(),
        Some(1),
        "first selectable row wins"
    );
    h.press_key(Key::Down, Modifiers::NONE);
    assert_eq!(h.ui()[pick].selected(), Some(3), "Down skips the heading");
    h.press_key(Key::Up, Modifiers::NONE);
    assert_eq!(h.ui()[pick].selected(), Some(1), "Up skips the heading");
    h.press_key(Key::End, Modifiers::NONE);
    assert_eq!(
        h.ui()[pick].selected(),
        Some(3),
        "End reaches the last item"
    );
    h.press_key(Key::Home, Modifiers::NONE);
    assert_eq!(
        h.ui()[pick].selected(),
        Some(1),
        "Home reaches the first item"
    );
    // Clicking a heading does not select it or dismiss the popup.
    let popup = popup_rect(&mut h);
    let row_height = 18;
    h.click(Point::new(
        popup.x + 20,
        popup.y + 1 + 21 + 2 * row_height + 9,
    ));
    assert!(h.ui()[pick].is_open(), "heading clicks do not pick");
    assert_eq!(h.ui()[pick].selected(), Some(1));
    h.press_key(Key::Enter, Modifiers::NONE);
    assert!(!h.ui()[pick].is_open());
    assert_eq!(
        h.app().log,
        [Msg::Pick(1)],
        "the row index includes headings"
    );
}

#[test]
fn focus_widget_id_restores_the_previous_control() {
    let mut h = harness();
    let link = h.app().link;
    let pick = h.app().pick;
    h.focus_widget(link);
    assert!(h.has_focus(link));
    open(&mut h, pick);
    assert!(h.has_focus(pick));
    assert!(h.ui().focus_widget_id(link.id()));
    assert!(h.has_focus(link), "focus returns to the stored widget");
}

#[test]
fn snapshots_in_classic() {
    snapshot_pick_list("classic", None);
    snapshot_images_and_links("classic", None);
}

#[cfg(all(feature = "theme-xp", feature = "theme-vista"))]
#[test]
fn snapshots_in_xp_and_vista() {
    for (name, theme) in [
        ("xp", Some(Theme::try_xp().expect("the XP theme"))),
        ("vista", Some(Theme::try_vista().expect("the Vista theme"))),
    ] {
        snapshot_pick_list(name, theme.clone());
        snapshot_images_and_links(name, theme);
    }
}

#[test]
fn popup_fits_matching_rows_and_shows_empty_row() {
    let mut h = harness();
    let pick = h.app().pick;
    h.ui()[pick].set_empty_text("No matches");
    open(&mut h, pick);
    let full = h.ui().popup_rect(0).expect("open popup");
    let one_edit = h.ui()[pick].len();
    assert!(one_edit > 1);
    h.type_text("weapon");
    let _ = h.render();
    let filtered = h.ui().popup_rect(0).expect("filtered popup");
    assert!(
        filtered.height < full.height,
        "filtered popup shrinks to its two matching rows: {} < {}",
        filtered.height,
        full.height
    );
    h.type_text("zzz");
    let _ = h.render();
    let no_rows = h.ui().popup_rect(0).expect("empty row popup");
    assert!(
        no_rows.height < filtered.height,
        "an empty list shows one compact row: {} < {}",
        no_rows.height,
        filtered.height
    );
    assert_eq!(h.ui()[pick].empty_text(), "No matches");
    h.ui()[pick].set_rows(Vec::new());
    h.ui().update_pick_list(pick);
    let _ = h.render();
    let cleared = h.ui().popup_rect(0).expect("empty cleared popup");
    assert!(cleared.height <= no_rows.height);
}
