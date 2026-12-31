//! The data grid: keyboard navigation, inline editing, check cells and combo lists, column
//! and row resizing, range and row selection, header clicks, a 100 000-row virtual source,
//! silent setters, and Classic/XP/Vista snapshots.

#![cfg(not(target_arch = "wasm32"))]

#[cfg(any(feature = "theme-xp", feature = "theme-vista"))]
use bevel::Theme;
use bevel::{
    Alignment, Application, FormId, Grid, GridColumn, Handle, Image, Key, Modifiers, PickList,
    PickRow, Point, Rect, Scheme, Ui,
    testing::{Harness, command_modifiers},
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
        GridColumn::new("Name").with_width(90),
        GridColumn::new("Size")
            .with_width(60)
            .with_alignment(Alignment::Right),
        GridColumn::new("Kind").with_width(80),
        GridColumn::new("Done").with_width(50).check(),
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
            .with_row_height(24)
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
        big.set_selected(Some((0, 0)));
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

fn scroll_grid(
    h: &mut Harness<GridApp>,
    width: i32,
    height: i32,
    columns: &[(&str, i32)],
) -> (FormId, Handle<Grid<Msg>>) {
    let mut form = h
        .ui()
        .form()
        .caption("Grid scroll test")
        .position(0, 0)
        .size(width + 16, height + 16);
    let mut grid = Grid::new().bounds(8, 8, width, height).with_row_height(24);
    for (caption, column_width) in columns {
        grid = grid.column(GridColumn::new(*caption).with_width(*column_width));
    }
    grid.set_cells((0..2).map(|row| {
        columns
            .iter()
            .enumerate()
            .map(|(col, _)| format!("r{row}c{col}"))
            .collect()
    }));
    let grid = form.add(grid);
    (form.id(), grid)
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
    h.press_key(Key::End, Modifiers::NONE);
    assert_eq!(h.ui()[grid].caret(), Some((0, 3)));
    h.press_key(Key::Home, Modifiers::NONE);
    assert_eq!(h.ui()[grid].caret(), Some((0, 0)));
    // Tab moves out of the grid to the next control instead of walking its cells.
    h.press_key(Key::Tab, Modifiers::NONE);
    assert!(h.has_focus(h.app().rows), "Tab leaves the grid");
    assert_eq!(h.ui()[grid].caret(), Some((0, 0)));
}

/// Ctrl+Home and Ctrl+End jump to the corners; PgDn/PageUp move by a page.
#[test]
fn home_end_and_pages() {
    let mut h = harness();
    let grid = h.app().grid;
    h.focus_widget(grid);
    h.press_key(Key::End, command_modifiers());
    assert_eq!(h.ui()[grid].caret(), Some((39, 3)));
    h.press_key(Key::Home, command_modifiers());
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
    h.ui()[grid].set_selected(Some((1, 2)));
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
    assert_eq!(h.ui()[grid].columns()[0].width(), 120);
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
    assert_eq!(h.ui()[grid].row_height(1), 34);
    assert!(h.app().log.is_empty(), "a row drag sends no message");
}

#[test]
fn a_hundred_thousand_rows_are_virtual() {
    let mut h = harness();
    let big = h.app().big;
    assert_eq!(h.ui()[big].rows(), 100_000);
    h.focus_widget(big);
    let start = std::time::Instant::now();
    h.press_key(Key::End, command_modifiers());
    assert!(start.elapsed().as_millis() < 2000);
    assert_eq!(h.ui()[big].caret(), Some((99_999, 3)));
    h.press_key(Key::Up, Modifiers::NONE);
    assert_eq!(h.ui()[big].cell(99_998, 1), "9999600004");
    h.assert_snapshot("grid_virtual");
}

#[test]
fn selecting_a_grid_cell_scrolls_it_into_view_immediately() {
    let mut h = harness();
    let big = h.app().big;
    let font = h.ui().font().cloned();
    let metrics = h.ui().theme_metrics();
    let log_before = h.app().log.len();
    h.ui()[big].set_selected(Some((99_000, 3)));
    assert_eq!(h.ui()[big].caret(), Some((99_000, 3)));
    let local = Point::new(2 + 22 + 10, 2 + 24 + 12);
    let top = h.ui()[big]
        .hit_test(local, font.as_ref(), &metrics)
        .expect("the top visible cell");
    assert!(
        top.0 > 98_900 && top.0 < 99_000,
        "select scrolled without a key or paint: {top:?}"
    );
    assert!(h.ui()[big].ensure_visible((0, 0)));
    assert_eq!(
        h.ui()[big].hit_test(local, font.as_ref(), &metrics),
        Some((0, 0))
    );
    assert_eq!(
        h.ui()[big].selection(),
        Some(((99_000, 3), (99_000, 3))),
        "ensure_visible does not change the selection"
    );
    assert_eq!(h.app().log.len(), log_before, "the setters are silent");
}

#[test]
fn grid_select_keeps_horizontal_offset_zero_for_a_partial_last_column() {
    let mut h = harness();
    // The viewport is 214 px wide (240 - 4 px field border - 22 px indicator). The last
    // column is wider than the viewport and starts inside it: ID | Caption.
    let (form, grid) = scroll_grid(&mut h, 240, 200, &[("ID", 20), ("Caption", 250)]);
    h.render();
    let font = h.ui().font().cloned();
    let metrics = h.ui().theme_metrics();
    h.ui()[grid].set_selected(Some((0, 0)));
    assert_eq!(h.ui()[grid].horizontal_offset(), 0);
    h.ui()[grid].set_selected(Some((1, 1)));
    assert_eq!(
        h.ui()[grid].horizontal_offset(),
        0,
        "a partially visible last/fill column must not scroll the grid sideways"
    );
    // A point 5 px into the data area is still the 20 px ID column.
    let local = Point::new(2 + 22 + 5, 2 + 24 + 2);
    assert_eq!(
        h.ui()[grid].hit_test(local, font.as_ref(), &metrics),
        Some((0, 0)),
        "the ID column is not clipped"
    );
    h.ui().close(form);
    h.render();
}

#[test]
fn grid_select_scrolls_a_left_cell_back_into_view() {
    let mut h = harness();
    let (form, grid) = scroll_grid(
        &mut h,
        240,
        200,
        &[("A", 20), ("B", 100), ("C", 100), ("D", 50)],
    );
    h.render();
    let font = h.ui().font().cloned();
    let metrics = h.ui().theme_metrics();
    h.ui()[grid].set_selected(Some((0, 3)));
    assert_eq!(
        h.ui()[grid].horizontal_offset(),
        56,
        "the last column is scrolled into view"
    );
    let local = Point::new(2 + 22 + 5, 2 + 24 + 2);
    assert_eq!(
        h.ui()[grid].hit_test(local, font.as_ref(), &metrics),
        Some((0, 1)),
        "column A is left of the viewport"
    );
    h.ui()[grid].set_selected(Some((0, 0)));
    assert_eq!(h.ui()[grid].horizontal_offset(), 0);
    assert_eq!(
        h.ui()[grid].hit_test(local, font.as_ref(), &metrics),
        Some((0, 0)),
        "column A's left edge is visible again"
    );
    h.ui().close(form);
    h.render();
}

#[test]
fn grid_select_aligns_a_wide_cell_at_its_left_edge() {
    let mut h = harness();
    // Partially visible wide cell: leave the offset alone.
    let (partial_form, partial) = scroll_grid(&mut h, 240, 200, &[("A", 100), ("Wide", 300)]);
    h.render();
    h.ui()[partial].set_selected(Some((0, 1)));
    assert_eq!(
        h.ui()[partial].horizontal_offset(),
        0,
        "a partially visible cell wider than the viewport does not scroll"
    );
    h.ui().close(partial_form);
    h.render();

    // Wide cell completely to the right: align its left edge, not its right edge.
    let (form, grid) = scroll_grid(&mut h, 240, 200, &[("A", 250), ("Wide", 300)]);
    h.render();
    let font = h.ui().font().cloned();
    let metrics = h.ui().theme_metrics();
    h.ui()[grid].set_selected(Some((0, 1)));
    assert_eq!(
        h.ui()[grid].horizontal_offset(),
        250,
        "a wide off-screen cell aligns its left edge (right alignment would be 336)"
    );
    let local = Point::new(2 + 22 + 1, 2 + 24 + 2);
    assert_eq!(
        h.ui()[grid].hit_test(local, font.as_ref(), &metrics),
        Some((0, 1)),
        "the left edge of the wide cell is at the viewport's left"
    );
    h.ui().close(form);
    h.render();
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
        grid.set_selected(Some((1, 1)));
    }
    h.render();
    assert!(h.app().log.is_empty());
    assert_eq!(h.ui()[grid].insert_row(), Some(1));
}

#[test]
fn header_continues_over_the_scrollbar_without_an_empty_stub() {
    let mut h = harness();
    let mut form = h
        .ui()
        .form()
        .caption("Grid header")
        .position(0, 0)
        .size(232, 132);
    let mut grid = Grid::new()
        .bounds(8, 8, 200, 100)
        .indicator(false)
        .column(GridColumn::new("Name").with_width(60));
    grid.set_cells((0..20).map(|row| vec![format!("Row {row}")]));
    let grid = form.add(grid);
    let image = h.render();
    let r = h.widget_rect(grid).expect("grid laid out");
    let header_top = r.y + 2;
    let face = image.pixel((r.x + 6) as u32, (header_top + 20) as u32);
    // The vertical scrollbar is at local x 182; its top corner is painted as header face
    // instead of leaving a white blank cell above it.
    assert_eq!(
        image.pixel((r.x + 190) as u32, (header_top + 5) as u32),
        face,
        "header face continues above the vertical scrollbar"
    );
    // The single 60 px column ends at local x 62; the remainder is flat header face, not
    // a raised empty header stub.
    assert_eq!(
        image.pixel((r.x + 82) as u32, header_top as u32),
        face,
        "no raised empty header stub after the last column"
    );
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
            .set_theme(Theme::try_xp().expect("the embedded XP theme loads"));
        h.assert_snapshot("grid_xp");
    }
    #[cfg(feature = "theme-vista")]
    {
        h.ui()
            .set_theme(Theme::try_vista().expect("the embedded Vista theme loads"));
        h.assert_snapshot("grid_vista");
    }
}

#[test]
fn image_cell_setters_keep_selection_and_scroll() {
    let mut h = harness();
    let grid = h.app().grid;
    h.focus_widget(grid);
    h.press_key(Key::End, command_modifiers());
    let caret = h.ui()[grid].caret();
    let selection = h.ui()[grid].selection();
    let r = h.widget_rect(grid).unwrap();
    let font = h.ui().font().cloned();
    let metrics = h.ui().theme_metrics();
    // A widget-relative point inside the visible data cells near the bottom.
    let local = Point::new(2 + 22 + 100, r.height - 2 - 16 - 6);
    let before = h.ui()[grid].hit_test(local, font.as_ref(), &metrics);
    let (row, col) = before.expect("the point is over a scrolled cell");
    let log_len = h.app().log.len();
    let image = icon([64, 128, 192, 255]);
    h.ui()[grid].set_cell_image(row, col, Some(image.clone()));
    assert_eq!(h.ui()[grid].cell_image(row, col), Some(&image));
    assert_eq!(h.ui()[grid].caret(), caret);
    assert_eq!(h.ui()[grid].selection(), selection);
    assert_eq!(
        h.ui()[grid].hit_test(local, font.as_ref(), &metrics),
        before,
        "setting an image does not scroll"
    );
    assert_eq!(h.app().log.len(), log_len, "the setter is silent");
    h.render();
    h.ui()[grid].set_cell_image(row, col, None);
    assert_eq!(h.ui()[grid].cell_image(row, col), None);
    assert_eq!(h.ui()[grid].caret(), caret);
    assert_eq!(
        h.ui()[grid].hit_test(local, font.as_ref(), &metrics),
        before
    );
    assert_eq!(h.app().log.len(), log_len);
}

fn icon(color: [u8; 4]) -> Image {
    let mut pixels = vec![0u8; 16 * 16 * 4];
    for y in 0..16 {
        for x in 0..16 {
            let pixel = if x == 0 || y == 0 || x == 15 || y == 15 {
                [0, 0, 0, 255]
            } else if (x + y) % 4 == 0 {
                [255, 255, 255, 255]
            } else {
                color
            };
            let at = ((y * 16 + x) * 4) as usize;
            pixels[at..at + 4].copy_from_slice(&pixel);
        }
    }
    Image::from_rgba(16, 16, pixels).expect("a 16×16 icon")
}

const PICKS: [&str; 3] = ["Wooden sword", "Iron shield", "Health potion"];
const EDITOR_OFFSETS: [i32; 5] = [0, 140, 250, 305, 350];
const EDITOR_WIDTHS: [i32; 5] = [140, 110, 55, 45, 90];

#[derive(Debug, Clone, PartialEq)]
enum EditorMsg {
    Select(usize, usize),
    Edit(usize, usize, String),
    AppEdit(usize, usize, Rect),
    AppEditText(usize, usize, Rect, String),
    Picked(usize),
    Cancelled,
    Reset,
}

struct EditorApp {
    form: FormId,
    grid: Handle<Grid<EditorMsg>>,
    pick: Handle<PickList<EditorMsg>>,
    log: Vec<EditorMsg>,
    pending: Option<(usize, usize)>,
}

impl Application for EditorApp {
    type Message = EditorMsg;

    fn init(ui: &mut Ui<EditorMsg>) -> Self {
        ui.set_font(bevel::Font::from_bytes(FONT).expect("the bundled font is valid"));
        let mut form = ui
            .form()
            .caption("Grid cells")
            .position(4, 4)
            .size(520, 230);
        let mut grid = Grid::new()
            .bounds(8, 8, 484, 180)
            .with_row_height(24)
            .row_select(true)
            .on_select(EditorMsg::Select)
            .on_edit(EditorMsg::Edit)
            .on_app_edit(EditorMsg::AppEdit)
            .on_app_edit_text(EditorMsg::AppEditText);
        let columns = [
            GridColumn::new("Name").with_width(140),
            GridColumn::new("Kind").with_width(110).app_edit(),
            GridColumn::new("Size")
                .with_width(55)
                .with_alignment(Alignment::Right),
            GridColumn::new("Done").with_width(45).check(),
            GridColumn::new("Type").with_width(90).combo(["One", "Two"]),
        ];
        for column in columns {
            grid = grid.column(column);
        }
        grid.set_cells((0..5).map(|i| {
            vec![
                format!("Item {i}"),
                "Pick".to_owned(),
                (i * 10).to_string(),
                if i % 2 == 0 { "True" } else { "False" }.to_owned(),
                "One".to_owned(),
            ]
        }));
        let grid = form.add(grid);
        let pick = form.add(
            PickList::new()
                .rows(PICKS.map(PickRow::new))
                .visible_rows(4)
                .width(220)
                .on_pick(EditorMsg::Picked)
                .on_cancel(EditorMsg::Cancelled),
        );
        let form = form.id();
        let colors = [
            [192, 64, 64, 255],
            [64, 128, 192, 255],
            [64, 160, 80, 255],
            [192, 160, 64, 255],
            [128, 80, 160, 255],
        ];
        for (row, color) in colors.into_iter().enumerate() {
            ui[grid].set_cell_image(row, 0, Some(icon(color)));
        }
        EditorApp {
            form,
            grid,
            pick,
            log: Vec::new(),
            pending: None,
        }
    }

    fn update(&mut self, message: EditorMsg, ui: &mut Ui<EditorMsg>) {
        if message == EditorMsg::Reset {
            self.log.clear();
            self.pending = None;
            ui.close_pick_list(self.pick);
            return;
        }
        self.log.push(message.clone());
        match message {
            EditorMsg::AppEdit(row, col, rect) => {
                self.pending = Some((row, col));
                ui.open_pick_list(self.pick, rect);
            }
            EditorMsg::AppEditText(row, col, rect, text) => {
                self.pending = Some((row, col));
                ui.open_pick_list(self.pick, rect);
                ui[self.pick].set_filter(text);
            }
            EditorMsg::Picked(index) => {
                if let Some((row, col)) = self.pending.take() {
                    let value = PICKS.get(index).copied().unwrap_or("").to_owned();
                    ui[self.grid].set_text(row, col, value);
                }
            }
            EditorMsg::Select(..)
            | EditorMsg::Edit(..)
            | EditorMsg::Cancelled
            | EditorMsg::Reset => {}
        }
    }
}

fn editor_harness() -> Harness<EditorApp> {
    Harness::new(540, 260).expect("a GPU adapter")
}

fn editor_cell_point(h: &Harness<EditorApp>, row: usize, col: usize) -> Point {
    let r = h.widget_rect(h.app().grid).unwrap();
    Point::new(
        r.x + 2 + 22 + EDITOR_OFFSETS[col] + 12,
        r.y + 2 + 24 + 24 * row as i32 + 12,
    )
}

fn editor_drop_point(h: &Harness<EditorApp>, row: usize, col: usize) -> Point {
    let r = h.widget_rect(h.app().grid).unwrap();
    Point::new(
        r.x + 2 + 22 + EDITOR_OFFSETS[col] + EDITOR_WIDTHS[col] - 8,
        r.y + 2 + 24 + 24 * row as i32 + 12,
    )
}

fn editor_cell_rect(h: &Harness<EditorApp>, row: usize, col: usize) -> Rect {
    let client = h.form_client_rect(h.app().form).unwrap();
    let r = h.widget_rect(h.app().grid).unwrap();
    Rect::new(
        r.x - client.x + 2 + 22 + EDITOR_OFFSETS[col],
        r.y - client.y + 2 + 24 + 24 * row as i32,
        EDITOR_WIDTHS[col],
        24,
    )
}

fn reset_editor(h: &mut Harness<EditorApp>, cell: (usize, usize)) {
    let grid = h.app().grid;
    h.send(EditorMsg::Reset);
    h.focus_widget(grid);
    h.ui()[grid].set_selected(Some(cell));
    h.render();
}

#[test]
fn app_editor_triggers_send_the_form_client_cell_rect() {
    let mut h = editor_harness();
    let grid = h.app().grid;

    reset_editor(&mut h, (0, 1));
    h.press_key(Key::F(2), Modifiers::NONE);
    assert_eq!(h.ui()[grid].editing(), None, "no built-in editor starts");
    assert_eq!(
        h.app().log.last(),
        Some(&EditorMsg::AppEdit(0, 1, editor_cell_rect(&h, 0, 1)))
    );

    reset_editor(&mut h, (1, 1));
    h.press_key(Key::Enter, Modifiers::NONE);
    assert_eq!(
        h.app().log.last(),
        Some(&EditorMsg::AppEdit(1, 1, editor_cell_rect(&h, 1, 1)))
    );

    reset_editor(&mut h, (2, 1));
    h.double_click(editor_cell_point(&h, 2, 1));
    assert_eq!(
        h.app().log.last(),
        Some(&EditorMsg::AppEdit(2, 1, editor_cell_rect(&h, 2, 1)))
    );

    reset_editor(&mut h, (3, 1));
    h.click(editor_drop_point(&h, 3, 1));
    assert_eq!(
        h.app().log.last(),
        Some(&EditorMsg::AppEdit(3, 1, editor_cell_rect(&h, 3, 1)))
    );

    reset_editor(&mut h, (4, 1));
    h.type_text("w");
    assert_eq!(
        h.app().log.last(),
        Some(&EditorMsg::AppEditText(
            4,
            1,
            editor_cell_rect(&h, 4, 1),
            "w".to_owned()
        ))
    );
    assert!(
        !h.app()
            .log
            .iter()
            .any(|m| matches!(m, EditorMsg::AppEdit(..))),
        "typing uses the text callback only"
    );

    reset_editor(&mut h, (1, 1));
    h.press_key(Key::Down, Modifiers::ALT);
    assert_eq!(
        h.app().log.last(),
        Some(&EditorMsg::AppEdit(1, 1, editor_cell_rect(&h, 1, 1)))
    );
}

#[test]
fn built_in_editors_still_work_in_other_columns() {
    let mut h = editor_harness();
    let grid = h.app().grid;
    h.focus_widget(grid);

    // The text column keeps its embedded editor.
    h.ui()[grid].set_selected(Some((0, 2)));
    h.press_key(Key::Enter, Modifiers::NONE);
    assert_eq!(h.ui()[grid].editing(), Some((0, 2)));
    h.type_text("42");
    h.press_key(Key::Enter, Modifiers::NONE);
    assert_eq!(h.ui()[grid].editing(), None);
    assert_eq!(h.ui()[grid].cell(0, 2), "42");
    assert!(h.app().log.contains(&EditorMsg::Edit(0, 2, "42".into())));

    // The check column toggles.
    h.ui()[grid].set_selected(Some((0, 3)));
    h.press_key(Key::Space, Modifiers::NONE);
    assert_eq!(h.ui()[grid].cell(0, 3), "False");
    assert!(h.app().log.contains(&EditorMsg::Edit(0, 3, "False".into())));

    // The combo column still opens its menu list on Alt+Down.
    h.ui()[grid].set_selected(Some((0, 4)));
    h.press_key(Key::Enter, Modifiers::NONE);
    assert_eq!(h.ui()[grid].editing(), Some((0, 4)));
    h.press_key(Key::Down, Modifiers::ALT);
    let items: Vec<String> = h.menu_items().into_iter().map(|(name, _)| name).collect();
    assert_eq!(items, ["One", "Two"]);
}

#[test]
fn app_editor_pick_list_picks_a_value_into_the_cell() {
    let mut h = editor_harness();
    let grid = h.app().grid;
    let pick = h.app().pick;
    h.focus_widget(grid);
    h.ui()[grid].set_selected(Some((1, 1)));
    h.press_key(Key::F(2), Modifiers::NONE);
    assert!(h.ui()[pick].is_open());
    assert!(matches!(
        h.app().log.last(),
        Some(EditorMsg::AppEdit(1, 1, _))
    ));
    h.type_text("shield");
    assert_eq!(h.ui()[pick].filter(), "shield");
    h.press_key(Key::Enter, Modifiers::NONE);
    assert!(!h.ui()[pick].is_open());
    assert_eq!(h.ui()[grid].cell(1, 1), "Iron shield");
    assert_eq!(h.ui()[grid].caret(), Some((1, 1)));
    assert!(!h.app().log.iter().any(|m| matches!(m, EditorMsg::Edit(..))));
}

#[test]
fn grid_images_and_app_editor_render_in_every_theme() {
    let mut h = editor_harness();
    let grid = h.app().grid;
    h.focus_widget(grid);
    h.ui()[grid].set_selected(Some((1, 1)));
    h.ui().set_scheme(Scheme::windows_classic());
    h.assert_snapshot("grid_images_classic");
    #[cfg(feature = "theme-xp")]
    {
        h.ui()
            .set_theme(Theme::try_xp().expect("the embedded XP theme loads"));
        h.assert_snapshot("grid_images_xp");
    }
    #[cfg(feature = "theme-vista")]
    {
        h.ui()
            .set_theme(Theme::try_vista().expect("the embedded Vista theme loads"));
        h.assert_snapshot("grid_images_vista");
    }
}
