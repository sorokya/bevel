//! The data grid: keyboard navigation, inline editing, check cells and combo lists, column
//! and row resizing, range and row selection, header clicks, a 100 000-row virtual source,
//! silent setters, and Classic/XP/Vista snapshots.

#![cfg(not(target_arch = "wasm32"))]

#[cfg(any(feature = "theme-xp", feature = "theme-vista"))]
use bevel::Theme;
use bevel::{
    Alignment, Application, Grid, GridColumn, Handle, Key, Modifiers, Point, Scheme, Ui,
    testing::Harness,
};

const FONT: &[u8] = include_bytes!("../../../assets/fonts/wine-ms-sans-serif.bvf");

#[derive(Debug, Clone, PartialEq)]
enum Msg {
    Select(usize, usize),
    Edit(usize, usize, String),
    Header(usize),
    Resized(usize, i32),
    Context(usize, usize, Point),
}

struct GridApp {
    log: Vec<Msg>,
    grid: Handle<Grid<Msg>>,
    rows: Handle<Grid<Msg>>,
    big: Handle<Grid<Msg>>,
}

fn columns() -> Vec<GridColumn> {
    vec![
        GridColumn::new("Name").width(90),
        GridColumn::new("Size")
            .width(60)
            .alignment(Alignment::Right),
        GridColumn::new("Kind").width(80),
        GridColumn::new("Done").width(50).check(),
    ]
}

fn cells(count: usize) -> Vec<Vec<String>> {
    (0..count)
        .map(|i| {
            vec![
                format!("Item {i}"),
                (i * 10).to_string(),
                "Part".to_owned(),
                if i % 2 == 0 { "True" } else { "False" }.to_owned(),
            ]
        })
        .collect()
}

impl Application for GridApp {
    type Message = Msg;

    fn init(ui: &mut Ui<Msg>) -> Self {
        ui.set_font(bevel::Font::from_bytes(FONT).expect("the bundled font is valid"));
        let mut form = ui.form().caption("Grid").position(4, 4).size(450, 330);
        let mut grid = Grid::new()
            .bounds(8, 8, 240, 164)
            .row_height(24)
            .on_select(Msg::Select)
            .on_edit(Msg::Edit)
            .on_header_click(Msg::Header)
            .on_column_resized(Msg::Resized)
            .on_context_menu(Msg::Context);
        for column in columns() {
            grid = grid.column(column);
        }
        grid.set_cells(cells(40));
        let grid = form.add(grid);
        let mut rows = Grid::new()
            .bounds(8, 182, 240, 140)
            .row_select(true)
            .hide_selection(false)
            .on_select(Msg::Select);
        for column in columns() {
            rows = rows.column(column);
        }
        rows.set_cells(cells(10));
        let rows = form.add(rows);
        let mut big = Grid::new()
            .bounds(256, 8, 186, 272)
            .sort_indicator(Some((1, true)))
            .virtual_cells(100_000, |row, col| match col {
                0 => format!("Row {row}"),
                1 => (row * row).to_string(),
                2 => "virtual".to_owned(),
                _ => String::new(),
            });
        for column in columns() {
            big = big.column(column);
        }
        big.select(Some((0, 0)));
        let big = form.add(big);
        GridApp {
            log: Vec::new(),
            grid,
            rows,
            big,
        }
    }

    fn update(&mut self, message: Msg, _ui: &mut Ui<Msg>) {
        self.log.push(message);
    }
}

fn harness() -> Harness<GridApp> {
    Harness::new(470, 360).expect("a GPU adapter")
}

/// The middle of a cell of `row`×`col` in the first grid.
fn cell(h: &Harness<GridApp>, row: i32, col: i32) -> Point {
    let r = h.widget_rect(h.app().grid).unwrap();
    let x = r.x + 2 + 22 + [0, 90, 150, 230][col as usize] + 6;
    Point::new(x, r.y + 2 + 24 + 24 * row + 12)
}

fn header(h: &Harness<GridApp>, col: i32) -> Point {
    let r = h.widget_rect(h.app().grid).unwrap();
    let x = r.x + 2 + 22 + [0, 90, 150, 230][col as usize] + 20;
    Point::new(x, r.y + 2 + 12)
}

#[test]
fn the_keyboard_moves_the_focused_cell() {
    let mut h = harness();
    let grid = h.app().grid;
    h.focus_widget(grid);
    h.press_key(Key::Down, Modifiers::NONE);
    assert_eq!(h.ui()[grid].caret(), Some((1, 0)));
    h.press_key(Key::Up, Modifiers::NONE);
    assert_eq!(h.ui()[grid].caret(), Some((0, 0)));
    h.press_key(Key::Right, Modifiers::NONE);
    assert_eq!(h.ui()[grid].caret(), Some((0, 1)));
    h.press_key(Key::Tab, Modifiers::NONE);
    assert_eq!(h.ui()[grid].caret(), Some((0, 2)));
    h.press_key(Key::End, Modifiers::NONE);
    assert_eq!(h.ui()[grid].caret(), Some((0, 3)));
    h.press_key(Key::Home, Modifiers::NONE);
    assert_eq!(h.ui()[grid].caret(), Some((0, 0)));
}

/// Ctrl+Home and Ctrl+End jump to the corners; PgDn/PageUp move by a page.
#[test]
fn home_end_and_pages() {
    let mut h = harness();
    let grid = h.app().grid;
    h.focus_widget(grid);
    h.press_key(Key::End, Modifiers::CTRL);
    assert_eq!(h.ui()[grid].caret(), Some((39, 3)));
    h.press_key(Key::Home, Modifiers::CTRL);
    assert_eq!(h.ui()[grid].caret(), Some((0, 0)));
    h.press_key(Key::PageDown, Modifiers::NONE);
    assert_eq!(h.ui()[grid].caret(), Some((5, 0)), "five rows fit");
    h.press_key(Key::PageUp, Modifiers::NONE);
    assert_eq!(h.ui()[grid].caret(), Some((0, 0)));
    // Shift extends the range.
    h.press_key(Key::Down, Modifiers::SHIFT);
    h.press_key(Key::Right, Modifiers::SHIFT);
    assert_eq!(h.ui()[grid].selection(), Some(((0, 0), (1, 1))));
}

#[test]
fn typing_edits_and_enter_commits() {
    let mut h = harness();
    let grid = h.app().grid;
    h.focus_widget(grid);
    h.press_key(Key::Right, Modifiers::NONE);
    h.press_key(Key::Enter, Modifiers::NONE);
    assert_eq!(h.ui()[grid].editing(), Some((0, 1)));
    h.type_text("42");
    assert_eq!(h.ui()[grid].editing(), Some((0, 1)));
    h.press_key(Key::Enter, Modifiers::NONE);
    assert_eq!(h.ui()[grid].editing(), None);
    assert_eq!(h.ui()[grid].cell(0, 1), "42");
    assert_eq!(h.app().log.last(), Some(&Msg::Edit(0, 1, "42".into())));
}

#[test]
fn escape_cancels_and_typing_starts_an_edit() {
    let mut h = harness();
    let grid = h.app().grid;
    h.focus_widget(grid);
    h.press_key(Key::F(2), Modifiers::NONE);
    assert_eq!(h.ui()[grid].editing(), Some((0, 0)));
    h.type_text("changed");
    h.press_key(Key::Escape, Modifiers::NONE);
    assert_eq!(h.ui()[grid].editing(), None);
    assert_eq!(h.ui()[grid].cell(0, 0), "Item 0");
    assert!(!h.app().log.iter().any(|m| matches!(m, Msg::Edit(..))));
    // Typing a printable character opens the editor with it.
    h.type_text("Z");
    assert_eq!(h.ui()[grid].editing(), Some((0, 0)));
    h.press_key(Key::Enter, Modifiers::NONE);
    assert_eq!(h.ui()[grid].cell(0, 0), "Z");
}

#[test]
fn check_cells_toggle_from_space_and_enter() {
    let mut h = harness();
    let grid = h.app().grid;
    h.focus_widget(grid);
    h.press_key(Key::End, Modifiers::NONE);
    assert_eq!(h.ui()[grid].cell(0, 3), "True");
    h.press_key(Key::Space, Modifiers::NONE);
    assert_eq!(h.ui()[grid].cell(0, 3), "False");
    assert_eq!(h.app().log.last(), Some(&Msg::Edit(0, 3, "False".into())));
    h.press_key(Key::Enter, Modifiers::NONE);
    assert_eq!(h.ui()[grid].cell(0, 3), "True");
}

#[test]
fn grid_hit_test_and_cell_context_menu() {
    let mut h = harness();
    let grid = h.app().grid;
    let r = h.widget_rect(grid).unwrap();
    let font = h.ui().font().cloned();
    let metrics = h.ui().theme_metrics();
    let point = cell(&h, 2, 1);
    let local = point - r.origin();
    assert_eq!(
        h.ui()[grid].hit_test(local, font.as_ref(), &metrics),
        Some((2, 1))
    );
    let header_local = header(&h, 1) - r.origin();
    assert_eq!(
        h.ui()[grid].hit_test(header_local, font.as_ref(), &metrics),
        None,
        "the header is not a cell"
    );
    assert_eq!(
        h.ui()[grid].hit_test(Point::new(10, local.y), font.as_ref(), &metrics),
        None,
        "the indicator column is not a data cell"
    );

    // Right click gives the cell under the pointer and widget-local point.
    h.right_click(point);
    assert_eq!(h.app().log, [Msg::Context(2, 1, local)]);

    // Shift+F10 / Menu key use the caret cell.
    h.focus_widget(grid);
    h.ui()[grid].select(Some((1, 2)));
    h.render();
    h.press_key(Key::F(10), Modifiers::SHIFT);
    let last = h.app().log.last().cloned().expect("a context message");
    match last {
        Msg::Context(row, col, at) => {
            assert_eq!((row, col), (1, 2));
            assert_eq!(
                h.ui()[grid].hit_test(at, font.as_ref(), &metrics),
                Some((1, 2)),
                "the keyboard anchor is on the caret cell"
            );
        }
        other => panic!("expected a grid context message, got {other:?}"),
    }
    h.press_key(Key::ContextMenu, Modifiers::NONE);
    assert_eq!(h.app().log.len(), 3);
}

#[test]
fn the_header_clicks_and_resizes() {
    let mut h = harness();
    let grid = h.app().grid;
    h.click(header(&h, 1));
    assert_eq!(h.app().log, [Msg::Header(1)]);
    let r = h.widget_rect(grid).unwrap();
    h.drag(
        Point::new(r.x + 2 + 22 + 90, r.y + 10),
        Point::new(r.x + 2 + 22 + 120, r.y + 10),
    );
    assert_eq!(h.ui()[grid].columns()[0].get_width(), 120);
    assert!(h.app().log.contains(&Msg::Resized(0, 120)));
}

#[test]
fn rows_highlight_and_select() {
    let mut h = harness();
    let rows = h.app().rows;
    let r = h.widget_rect(rows).unwrap();
    let point = Point::new(r.x + 2 + 22 + 40, r.y + 2 + 24 + 24 * 2 + 8);
    h.click(point);
    assert_eq!(h.ui()[rows].selection(), Some(((2, 0), (2, 0))));
    assert_eq!(h.app().log, [Msg::Select(2, 0)]);
    h.focus_widget(rows);
    h.press_key(Key::Down, Modifiers::NONE);
    assert_eq!(h.ui()[rows].caret(), Some((3, 0)));
    h.assert_snapshot("grid_rows");
}

#[test]
fn rows_resize_by_dragging_the_fixed_column() {
    let mut h = harness();
    let grid = h.app().grid;
    let r = h.widget_rect(grid).unwrap();
    // The divider under the second row, in the indicator column.
    let x = r.x + 2 + 10;
    let y = r.y + 2 + 24 + 48;
    h.drag(Point::new(x, y), Point::new(x, y + 10));
    assert_eq!(h.ui()[grid].get_row_height(1), 34);
    assert!(h.app().log.is_empty(), "a row drag sends no message");
}

#[test]
fn a_hundred_thousand_rows_are_virtual() {
    let mut h = harness();
    let big = h.app().big;
    assert_eq!(h.ui()[big].rows(), 100_000);
    h.focus_widget(big);
    let start = std::time::Instant::now();
    h.press_key(Key::End, Modifiers::CTRL);
    assert!(start.elapsed().as_millis() < 2000);
    assert_eq!(h.ui()[big].caret(), Some((99_999, 3)));
    h.press_key(Key::Up, Modifiers::NONE);
    assert_eq!(h.ui()[big].cell(99_998, 1), "9999600004");
    h.assert_snapshot("grid_virtual");
}

#[test]
fn programmatic_changes_are_silent() {
    let mut h = harness();
    let grid = h.app().grid;
    {
        let grid = &mut h.ui()[grid];
        grid.set_cells(cells(3));
        grid.set_column_width(0, 100);
        grid.set_column_caption(1, "Bytes");
        grid.set_row_height(0, 30);
        grid.set_sort_indicator(Some((1, false)));
        grid.set_insert_row(Some(1));
        grid.select(Some((1, 1)));
    }
    h.render();
    assert!(h.app().log.is_empty());
    assert_eq!(h.ui()[grid].insert_row(), Some(1));
}

#[test]
fn renders_in_every_theme() {
    let mut h = harness();
    let grid = h.app().grid;
    h.focus_widget(grid);
    h.click(cell(&h, 2, 1));
    h.assert_snapshot("grid_standard");
    h.ui().set_scheme(Scheme::windows_classic());
    h.assert_snapshot("grid_classic");
    #[cfg(feature = "theme-xp")]
    {
        h.ui()
            .set_theme(Theme::xp().expect("the embedded XP theme loads"));
        h.assert_snapshot("grid_xp");
    }
    #[cfg(feature = "theme-vista")]
    {
        h.ui()
            .set_theme(Theme::vista().expect("the embedded Vista theme loads"));
        h.assert_snapshot("grid_vista");
    }
}
