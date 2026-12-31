//! The Data Desk driven through the harness: the record count, navigating by the toolbar,
//! inserting, posting, cancelling, editing, sorting from a header click, the SQL page's
//! filter and order, and a snapshot per theme.

use bevel::{Key, Modifiers, Point, PropertyId, Scheme, Value, testing::Harness};

use super::{DataDesk, Msg, Nav, ThemeChoice};
use crate::data::Table;

fn harness() -> Harness<DataDesk> {
    Harness::new(980, 610).expect("a GPU adapter")
}

fn caret_row(h: &mut Harness<DataDesk>) -> usize {
    let grid = h.app().grid;
    h.ui()[grid].caret().map_or(0, |(row, _)| row)
}

fn status(h: &mut Harness<DataDesk>, panel: usize) -> String {
    let status = h.app().status;
    h.ui()[status].text(panel).unwrap_or("").to_owned()
}

/// The opaque pixels of a rendered navigator glyph, in 16×16 image coordinates.
fn glyph_pixels(rows: &[&str]) -> Vec<(usize, usize)> {
    let image = super::glyph_image(rows, None);
    let rgba = image.rgba();
    let mut pixels = Vec::new();
    for y in 0..16 {
        for x in 0..16 {
            if rgba[(y * 16 + x) * 4 + 3] >= 128 {
                pixels.push((x, y));
            }
        }
    }
    pixels
}

/// The colours of the field inspector's text band: field names in window text (black in
/// Classic/XP, Vista's `#333333` text), values in the CB5 inspector's navy (Vista tints it to
/// `#333399`), and the two metadata rows in the scheme's grey.
fn inspector_colours(h: &mut Harness<DataDesk>) -> (usize, usize, usize) {
    let image = h.render();
    let props = h.app().props;
    let rect = h.widget_rect(props).unwrap();
    let (mut dark, mut blue, mut grey) = (0, 0, 0);
    for y in rect.y..rect.bottom() {
        for x in rect.x..rect.right() {
            let [r, g, b, _] = image.pixel(x as u32, y as u32);
            let luminance = (u32::from(r) + u32::from(g) + u32::from(b)) / 3;
            if luminance < 100 && b.abs_diff(r) < 24 {
                dark += 1;
            } else if b > 120 && b > r.saturating_add(40) && b > g.saturating_add(40) {
                blue += 1;
            } else if r.abs_diff(g) <= 12 && g.abs_diff(b) <= 12 && (100..=180).contains(&r) {
                grey += 1;
            }
        }
    }
    (dark, blue, grey)
}

#[test]
fn opens_on_the_customers_table() {
    let mut h = harness();
    let grid = h.app().grid;
    assert_eq!(h.ui()[grid].rows(), 480);
    assert_eq!(caret_row(&mut h), 0);
    assert_eq!(status(&mut h, 1), "Record 1 of 480");
    assert_eq!(status(&mut h, 2), "Mode: Browse");
    // The field inspector shows the first record's values.
    let props = h.app().props;
    let names: Vec<&str> = h.ui()[props].rows().iter().map(|row| row.name()).collect();
    assert_eq!(
        names,
        [
            "Table", "Record", "Id", "Name", "City", "Country", "Joined", "Active", "Credit"
        ]
    );
    assert_eq!(h.ui()[props].rows()[2].display_text(), "C-1001");
    let tree = h.app().tree;
    assert!(
        h.ui()[tree].selected().is_some(),
        "the tree shows the table"
    );
    h.assert_snapshot("datadesk");
    h.ui().set_scheme(Scheme::windows_classic());
    h.assert_snapshot("datadesk_classic");
}

#[test]
fn navigator_glyphs_are_exact_triangles() {
    const WIDTHS: [usize; 7] = [1, 2, 3, 4, 3, 2, 1];

    /// A 1 px, 7-row bar with an empty column on either side, if the glyph has one.
    fn bar_column(pixels: &[(usize, usize)]) -> Option<usize> {
        let mut columns = [0usize; 16];
        for (x, _) in pixels {
            columns[*x] += 1;
        }
        (0..16).find(|x| {
            columns[*x] == 7
                && [x.saturating_sub(1), x + 1]
                    .iter()
                    .all(|n| *n >= 16 || columns[*n] == 0)
        })
    }

    for (name, rows, has_bar, points_left) in [
        ("First", super::FIRST, true, true),
        ("Prior", super::PRIOR, false, true),
        ("Next", super::NEXT, false, false),
        ("Last", super::LAST, true, false),
    ] {
        let pixels = glyph_pixels(rows);
        let bar = bar_column(&pixels);
        assert_eq!(bar.is_some(), has_bar, "{name}'s bar");
        let triangle: Vec<_> = pixels
            .iter()
            .copied()
            .filter(|(x, _)| Some(*x) != bar)
            .collect();

        // Seven rows, each one contiguous run, with the exact isosceles widths.
        let mut by_row: std::collections::BTreeMap<usize, Vec<usize>> =
            std::collections::BTreeMap::new();
        for &(x, y) in &triangle {
            by_row.entry(y).or_default().push(x);
        }
        assert_eq!(by_row.len(), 7, "{name} is 7 rows tall");
        let widths: Vec<usize> = by_row.values().map(Vec::len).collect();
        assert_eq!(widths, WIDTHS, "{name}'s row widths");
        for (y, xs) in by_row.iter_mut() {
            xs.sort();
            assert_eq!(
                xs.last().unwrap() - xs.first().unwrap() + 1,
                xs.len(),
                "{name} row {y} is solid"
            );
        }

        // The base column is the left edge (right-pointing) or right edge (left-pointing)
        // and is filled on every row; the apex is on the opposite side.
        let edges: std::collections::BTreeSet<usize> = by_row
            .values()
            .map(|xs| {
                if points_left {
                    *xs.last().unwrap()
                } else {
                    xs[0]
                }
            })
            .collect();
        assert_eq!(edges.len(), 1, "{name}'s base is a straight edge");
        let base = *edges.iter().next().unwrap();
        assert!(
            by_row.values().all(|xs| xs.contains(&base)),
            "{name}'s base column is filled on all 7 rows"
        );
        let middle = &by_row[&5];
        if points_left {
            assert!(
                base > middle[0],
                "{name} points left (apex at {})",
                middle[0]
            );
        } else {
            assert!(
                base < *middle.last().unwrap(),
                "{name} points right (apex at {})",
                middle.last().unwrap()
            );
        }

        if let Some(bar) = bar {
            let (min, max) = triangle
                .iter()
                .fold((16, 0), |(min, max), (x, _)| (min.min(*x), max.max(*x)));
            if points_left {
                assert!(bar + 2 == min, "First: one empty column after the bar");
            } else {
                assert!(max + 2 == bar, "Last: one empty column before the bar");
            }
        }
    }
}

#[test]
fn the_navigator_buttons_are_in_dbnavigator_order() {
    let mut h = harness();
    let nav = h.app().nav;
    let hints: Vec<String> = (0..h.ui()[nav].button_count())
        .map(|index| h.ui()[nav].button_hint(index).unwrap_or("").to_owned())
        .collect();
    assert_eq!(
        hints,
        [
            "First", "Prior", "Next", "Last", "Insert", "Delete", "Edit", "Post", "Cancel",
            "Refresh"
        ]
    );
    // On the first record First and Prior are disabled in the very first frame.
    assert!(!h.ui()[nav].is_button_enabled(0));
    assert!(!h.ui()[nav].is_button_enabled(1));
    assert!(h.ui()[nav].is_button_enabled(2));
    assert!(h.ui()[nav].is_button_enabled(3));
    assert!(h.ui()[nav].is_button_enabled(4));
    assert!(h.ui()[nav].is_button_enabled(6));
    assert!(!h.ui()[nav].is_button_enabled(7));
    assert!(!h.ui()[nav].is_button_enabled(8));
}

#[test]
fn field_values_edit_the_record() {
    let mut h = harness();
    // Rows: Table (id 0), Record (id 1), then each field from id 10 in column order.
    h.send(Msg::PropertyChanged(
        PropertyId::new(13),
        Value::Text("Iceland".to_owned()),
    ));
    assert_eq!(h.app().data.rows(Table::Customers)[0][3], "Iceland");
    assert_eq!(status(&mut h, 2), "Mode: Edit");
    h.send(Msg::Nav(Nav::Cancel));
    assert_ne!(h.app().data.rows(Table::Customers)[0][3], "Iceland");
    assert_eq!(status(&mut h, 2), "Mode: Browse");
}

#[test]
fn the_navigator_moves_and_follows_the_mode() {
    let mut h = harness();
    let (grid, nav) = (h.app().grid, h.app().nav);
    h.send(Msg::Nav(Nav::Next));
    h.send(Msg::Nav(Nav::Next));
    assert_eq!(caret_row(&mut h), 2);
    assert_eq!(status(&mut h, 1), "Record 3 of 480");
    h.send(Msg::Nav(Nav::Last));
    assert_eq!(caret_row(&mut h), 479);
    assert!(!h.ui()[nav].is_button_enabled(2), "Next at the last record");
    h.send(Msg::Nav(Nav::First));
    assert_eq!(caret_row(&mut h), 0);
    assert!(
        !h.ui()[nav].is_button_enabled(0),
        "First at the first record"
    );

    h.send(Msg::Nav(Nav::Edit));
    assert_eq!(status(&mut h, 2), "Mode: Edit");
    assert!(
        h.ui()[nav].is_button_enabled(7),
        "Post is enabled while editing"
    );
    assert!(!h.ui()[nav].is_button_enabled(6), "Edit is not");
    assert_eq!(h.ui()[grid].rows(), 480, "editing adds no row");
    h.send(Msg::Nav(Nav::Post));
    assert_eq!(status(&mut h, 2), "Mode: Browse");
    assert!(h.ui()[nav].is_button_enabled(6), "Edit is enabled again");
}

#[test]
fn insert_post_and_cancel() {
    let mut h = harness();
    let grid = h.app().grid;
    let before = h.ui()[grid].rows();
    h.send(Msg::Nav(Nav::Insert));
    assert_eq!(h.ui()[grid].rows(), before + 1);
    assert_eq!(status(&mut h, 2), "Mode: Insert");
    assert_eq!(h.ui()[grid].insert_row(), Some(before));
    assert_eq!(caret_row(&mut h), before);

    // Type into the Name field (column 1) and post it.
    h.focus_widget(grid);
    h.press_key(Key::Right, Modifiers::NONE);
    h.type_text("Acme Ltd");
    h.press_key(Key::Enter, Modifiers::NONE);
    h.send(Msg::Nav(Nav::Post));
    assert_eq!(status(&mut h, 2), "Mode: Browse");
    assert_eq!(h.ui()[grid].rows(), before + 1);
    let last = h.app().data.rows(Table::Customers).last().unwrap();
    assert_eq!(last[1], "Acme Ltd");

    // A second insert, cancelled, leaves the table as it was.
    h.send(Msg::Nav(Nav::Insert));
    assert_eq!(h.ui()[grid].rows(), before + 2);
    h.send(Msg::Nav(Nav::Cancel));
    assert_eq!(h.ui()[grid].rows(), before + 1);
    assert_eq!(status(&mut h, 2), "Mode: Browse");
}

#[test]
fn cancelling_an_edit_restores_the_record() {
    let mut h = harness();
    let grid = h.app().grid;
    let original = h.app().data.rows(Table::Customers)[0].clone();
    h.send(Msg::Nav(Nav::Edit));
    h.focus_widget(grid);
    h.press_key(Key::Right, Modifiers::NONE);
    h.type_text("Changed");
    h.press_key(Key::Enter, Modifiers::NONE);
    assert_eq!(h.app().data.rows(Table::Customers)[0][1], "Changed");
    h.send(Msg::Nav(Nav::Cancel));
    assert_eq!(h.app().data.rows(Table::Customers)[0], original);
    assert_eq!(h.ui()[grid].cell(0, 1), original[1]);
}

#[test]
fn a_header_click_sorts_and_shows_the_arrow() {
    let mut h = harness();
    let grid = h.app().grid;
    let r = h.widget_rect(grid).unwrap();
    // The Name header: 2 px border, the 22 px indicator column, then 54 px for Id.
    let point = Point::new(r.x + 2 + 22 + 54 + 30, r.y + 2 + 12);
    h.click(point);
    assert_eq!(h.ui()[grid].sort(), Some((1, true)));
    let rows = h.app().data.rows(Table::Customers);
    let names: Vec<&str> = h
        .app()
        .view
        .iter()
        .take(2)
        .map(|index| rows[*index][1].as_str())
        .collect();
    assert!(names[0].to_lowercase() <= names[1].to_lowercase());
    h.assert_snapshot("datadesk_sorted");
    h.click(point);
    assert_eq!(h.ui()[grid].sort(), Some((1, false)));
}

#[test]
fn sql_filters_and_orders_the_table() {
    let mut h = harness();
    let (grid, memo) = (h.app().grid, h.app().memo);
    h.ui()[memo].set_text("SELECT *\nFROM Customers\nWHERE City = 'Oslo'\nORDER BY Name DESC");
    h.send(Msg::RunSql);
    let expected = h
        .app()
        .data
        .rows(Table::Customers)
        .iter()
        .filter(|row| row[2] == "Oslo")
        .count();
    assert!(expected > 10, "the demo has enough Oslo customers");
    assert_eq!(h.ui()[grid].rows(), expected);
    assert_eq!(status(&mut h, 1), format!("Record 1 of {expected}"));
    let rows = h.app().data.rows(Table::Customers);
    let names: Vec<String> = h
        .app()
        .view
        .iter()
        .take(2)
        .map(|index| rows[*index][1].to_lowercase())
        .collect();
    assert!(names[0] >= names[1], "descending by name");
    assert_eq!(status(&mut h, 2), "Mode: Browse");

    // A mistake is reported and leaves the rows alone.
    h.ui()[memo].set_text("WHERE Nope = 1");
    h.send(Msg::RunSql);
    assert!(
        status(&mut h, 0).starts_with("SQL: Unknown field"),
        "{}",
        status(&mut h, 0)
    );
    assert_eq!(h.ui()[grid].rows(), expected);
    h.send(Msg::ClearFilter);
    assert_eq!(h.ui()[grid].rows(), 480);
}

#[test]
fn find_selects_matching_cells_and_wraps() {
    let mut h = harness();
    let grid = h.app().grid;
    // Ctrl+F opens the modeless Find dialog through the Edit menu's shortcut.
    h.press_key(Key::Char('f'), Modifiers::CTRL);
    let form = h
        .app()
        .find
        .as_ref()
        .expect("the Find dialog is open")
        .form();
    assert!(h.form_rect(form).is_some());
    h.type_text("Chen");
    h.press_key(Key::Enter, Modifiers::NONE);
    assert_eq!(
        h.ui()[grid].caret(),
        Some((0, 1)),
        "the first customer's name"
    );
    assert_eq!(status(&mut h, 0), "Find: match selected");

    // Find Next again advances past the current cell.
    h.send(Msg::ShowFind);
    h.press_key(Key::Enter, Modifiers::NONE);
    let second = h.ui()[grid].caret().unwrap();
    assert!(
        second.0 > 0,
        "the next matching customer, not the same cell"
    );

    // From the last cell the search wraps to the first match.
    h.ui()[grid].set_selected(Some((479, 6)));
    h.send(Msg::ShowFind);
    h.press_key(Key::Enter, Modifiers::NONE);
    assert_eq!(h.ui()[grid].caret(), Some((0, 1)));
    assert_eq!(status(&mut h, 0), "Find: search wrapped");
}

#[test]
fn tables_switch_in_the_tree() {
    let mut h = harness();
    let tree = h.app().tree;
    let root = h.ui()[tree].roots()[0];
    let orders = h.ui()[tree].children(root).unwrap()[1];
    h.send(Msg::TablePicked(Some(orders)));
    assert_eq!(h.app().table, Table::Orders);
    let grid = h.app().grid;
    assert_eq!(h.ui()[grid].rows(), 1400);
    assert_eq!(status(&mut h, 0), "Table: Orders");
    h.assert_snapshot("datadesk_orders");
}

#[test]
fn renders_in_every_theme() {
    let mut h = harness();
    h.send(Msg::Theme(ThemeChoice::Xp));
    h.assert_snapshot("datadesk_xp");
    let (dark, blue, _) = inspector_colours(&mut h);
    assert!(
        dark > 50 && blue > 50,
        "XP inspector: {dark} dark, {blue} navy"
    );
    h.send(Msg::Theme(ThemeChoice::Vista));
    h.assert_snapshot("datadesk_vista");
    let (dark, blue, _) = inspector_colours(&mut h);
    assert!(
        dark > 50 && blue > 50,
        "Vista inspector: {dark} dark, {blue} navy"
    );
    h.send(Msg::Theme(ThemeChoice::Classic));
}
