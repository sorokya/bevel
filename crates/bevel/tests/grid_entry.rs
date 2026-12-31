//! Spreadsheet-style entry mode for Grid: Tab/Shift+Tab between cells, Enter commits and
//! moves down, Tab past the last cell or Down on the last row asks for a new row, Esc
//! cancels editing then leaves the grid, and row shortcuts are reported to the app.
#![cfg(not(target_arch = "wasm32"))]

use bevel::{
    Application, BorderStyle, Button, Grid, GridColumn, Handle, Key, ModalResult, Modifiers, Point,
    Ui,
    testing::{Harness, command_modifiers},
};

const FONT: &[u8] = include_bytes!("../../../assets/fonts/wine-ms-sans-serif.bvf");

#[derive(Debug, Clone, PartialEq)]
enum Msg {
    Append,
    Insert,
    Duplicate,
    Move(i32),
    Escape(usize, usize),
    Resized(usize, i32),
    AutoSized(usize),
    Result(ModalResult),
}

struct EntryApp {
    grid: Handle<Grid<Msg>>,
    other: Handle<Button<Msg>>,
    log: Vec<Msg>,
}

impl Application for EntryApp {
    type Message = Msg;

    fn init(ui: &mut Ui<Msg>) -> Self {
        ui.set_font(bevel::Font::from_bytes(FONT).expect("the bundled font is valid"));
        let mut form = ui.form().caption("Entry").position(4, 4).size(400, 220);
        let mut grid = Grid::new()
            .bounds(8, 8, 360, 120)
            .with_row_height(24)
            .indicator(false)
            .entry_mode(true)
            .on_append_row(Msg::Append)
            .on_insert_row(Msg::Insert)
            .on_duplicate_row(Msg::Duplicate)
            .on_move_row(Msg::Move)
            .on_escape(Msg::Escape)
            .on_column_resized(Msg::Resized)
            .on_column_autosize(Msg::AutoSized);
        grid = grid
            .column(GridColumn::new("Name").with_width(130))
            .column(GridColumn::new("Value").with_width(70))
            .column(GridColumn::new("Fixed").with_width(50).read_only());
        grid.set_cells((0..2).map(|row| vec![format!("Name {row}"), format!("{}", row * 10)]));
        let grid = form.add(grid);
        let other = form.add(Button::new("After"));
        EntryApp {
            grid,
            other,
            log: Vec::new(),
        }
    }

    fn update(&mut self, message: Msg, _ui: &mut Ui<Msg>) {
        self.log.push(message);
    }
}

fn harness() -> Harness<EntryApp> {
    Harness::new(420, 260).expect("a GPU adapter")
}

#[test]
fn tab_and_shift_tab_walk_cells_and_past_last_asks_for_a_row() {
    let mut h = harness();
    let grid = h.app().grid;
    h.focus_widget(grid);
    h.press_key(Key::Tab, Modifiers::NONE);
    assert_eq!(h.ui()[grid].caret(), Some((0, 1)));
    h.press_key(Key::Tab, Modifiers::NONE);
    assert_eq!(h.ui()[grid].caret(), Some((1, 0)));
    h.press_key(Key::Tab, Modifiers::SHIFT);
    assert_eq!(h.ui()[grid].caret(), Some((0, 1)));
    h.press_key(Key::Tab, Modifiers::NONE);
    h.press_key(Key::Tab, Modifiers::NONE);
    assert_eq!(h.ui()[grid].caret(), Some((1, 1)));
    h.press_key(Key::Tab, Modifiers::NONE);
    assert!(
        h.app().log.contains(&Msg::Append),
        "Tab past the last cell appends"
    );
    assert!(h.has_focus(grid), "the grid keeps focus while appending");
    h.ui()[grid].set_selected(Some((1, 0)));
    h.press_key(Key::Down, Modifiers::NONE);
    assert_eq!(
        h.app().log.iter().filter(|m| **m == Msg::Append).count(),
        2,
        "Down on the last row appends"
    );
}

#[test]
fn enter_commits_and_moves_down() {
    let mut h = harness();
    let grid = h.app().grid;
    h.focus_widget(grid);
    h.press_key(Key::Tab, Modifiers::NONE);
    h.press_key(Key::Enter, Modifiers::NONE);
    assert_eq!(h.ui()[grid].editing(), Some((0, 1)));
    h.type_text("42");
    h.press_key(Key::Enter, Modifiers::NONE);
    assert_eq!(h.ui()[grid].editing(), None);
    assert_eq!(h.ui()[grid].cell(0, 1), "42");
    assert_eq!(h.ui()[grid].caret(), Some((1, 1)));
}

#[test]
fn escape_cancels_edit_then_leaves_the_grid() {
    let mut h = harness();
    let grid = h.app().grid;
    h.focus_widget(grid);
    h.press_key(Key::F(2), Modifiers::NONE);
    h.type_text("changed");
    h.press_key(Key::Escape, Modifiers::NONE);
    assert_eq!(h.ui()[grid].editing(), None);
    assert_eq!(h.ui()[grid].cell(0, 0), "Name 0");
    assert!(
        h.app().log.is_empty(),
        "the first Esc only closes the cell editor"
    );
    assert!(h.has_focus(grid));
    h.press_key(Key::Escape, Modifiers::NONE);
    assert_eq!(h.app().log.last(), Some(&Msg::Escape(0, 0)));
    assert!(
        h.has_focus(grid),
        "the app decides whether Esc leaves the grid"
    );
}

#[test]
fn row_shortcuts_report_to_the_app() {
    let mut h = harness();
    let grid = h.app().grid;
    h.focus_widget(grid);
    h.press_key(Key::Down, Modifiers::ALT);
    assert_eq!(h.app().log.last(), Some(&Msg::Move(1)));
    h.press_key(Key::Up, Modifiers::ALT);
    assert_eq!(h.app().log.last(), Some(&Msg::Move(-1)));
    h.press_key(Key::Char('d'), command_modifiers());
    assert_eq!(h.app().log.last(), Some(&Msg::Duplicate));
    h.press_key(Key::Insert, Modifiers::NONE);
    assert_eq!(h.app().log.last(), Some(&Msg::Insert));
}

#[test]
fn editing_a_text_cell_drops_tabs_and_line_breaks() {
    let mut h = harness();
    let grid = h.app().grid;
    h.focus_widget(grid);
    h.press_key(Key::F(2), Modifiers::NONE);
    h.type_text("a\tb\nc");
    h.press_key(Key::Enter, Modifiers::NONE);
    let text = h.ui()[grid].cell(0, 0);
    assert!(!text.contains('\t') && !text.contains('\n') && !text.contains('\r'));
    assert!(text.contains('a') && text.contains('b') && text.contains('c'));
}

#[test]
fn select_range_selects_a_block() {
    let mut h = harness();
    let grid = h.app().grid;
    h.ui()[grid].select_range((0, 0), (1, 1));
    assert_eq!(h.ui()[grid].selection(), Some(((0, 0), (1, 1))));
    assert_eq!(h.ui()[grid].caret(), Some((1, 1)));
    let _ = h.app().other;
}

#[test]
fn tab_skips_read_only_columns_and_shift_tab_leaves_from_first_cell() {
    let mut h = harness();
    let grid = h.app().grid;
    h.focus_widget(grid);
    h.ui()[grid].set_selected(Some((0, 0)));
    h.press_key(Key::Tab, Modifiers::NONE);
    assert_eq!(h.ui()[grid].caret(), Some((0, 1)));
    h.press_key(Key::Tab, Modifiers::NONE);
    assert_eq!(
        h.ui()[grid].caret(),
        Some((1, 0)),
        "Tab skips the read-only Fixed column and wraps to the next row"
    );
    h.ui()[grid].set_selected(Some((0, 0)));
    h.focus_widget(grid);
    h.press_key(Key::Tab, Modifiers::SHIFT);
    assert!(
        !h.has_focus(grid),
        "Shift+Tab on the first cell leaves the grid backwards"
    );
}

#[test]
fn empty_grid_tab_leaves_while_down_and_insert_ask_for_rows() {
    let mut h = harness();
    let grid = h.app().grid;
    h.ui()[grid].set_cells(Vec::new());
    assert_eq!(h.ui()[grid].rows(), 0);
    h.focus_widget(grid);
    h.press_key(Key::Tab, Modifiers::NONE);
    assert!(!h.has_focus(grid), "Tab in an empty grid leaves forward");
    assert!(!h.app().log.contains(&Msg::Append));
    h.focus_widget(grid);
    h.press_key(Key::Tab, Modifiers::SHIFT);
    assert!(
        !h.has_focus(grid),
        "Shift+Tab in an empty grid leaves backwards"
    );
    assert!(!h.app().log.contains(&Msg::Append));
    h.focus_widget(grid);
    h.press_key(Key::Down, Modifiers::NONE);
    assert_eq!(h.app().log.last(), Some(&Msg::Append));
    h.press_key(Key::Insert, Modifiers::NONE);
    assert_eq!(h.app().log.last(), Some(&Msg::Insert));
}

#[test]
fn resizing_reports_once_when_the_drag_ends_and_double_click_requests_autosize() {
    let mut h = harness();
    let grid = h.app().grid;
    let rect = h.widget_rect(grid).expect("grid rect");
    let divider = Point::new(rect.x + 2 + 130, rect.y + 2 + 8);
    h.pointer_move(divider);
    h.pointer_down();
    h.pointer_move(Point::new(divider.x + 30, divider.y));
    h.pointer_move(Point::new(divider.x + 60, divider.y));
    assert!(
        !h.app()
            .log
            .iter()
            .any(|msg| matches!(msg, Msg::Resized(..))),
        "no save callback while the divider is still moving"
    );
    h.pointer_up();
    let widths: Vec<(usize, i32)> = h
        .app()
        .log
        .iter()
        .filter_map(|msg| match msg {
            Msg::Resized(col, width) => Some((*col, *width)),
            _ => None,
        })
        .collect();
    assert_eq!(widths, vec![(0, 190)], "one resize callback at drag end");
    let new_divider = Point::new(rect.x + 2 + 190, rect.y + 2 + 8);
    h.double_click(new_divider);
    assert!(
        h.app().log.contains(&Msg::AutoSized(0)),
        "double-clicking the divider asks for autosize"
    );
}

struct ModalApp {
    grid: Handle<Grid<Msg>>,
    log: Vec<Msg>,
}

impl Application for ModalApp {
    type Message = Msg;

    fn init(ui: &mut Ui<Msg>) -> Self {
        ui.set_font(bevel::Font::from_bytes(FONT).expect("the bundled font is valid"));
        let main = ui
            .form()
            .caption("Owner")
            .position(4, 4)
            .size(420, 280)
            .id();
        let mut modal = ui
            .form()
            .caption("Modal with grid")
            .size(300, 170)
            .border(BorderStyle::Dialog)
            .modal(main)
            .centered()
            .on_result(Msg::Result);
        let mut grid = Grid::new()
            .bounds(8, 8, 260, 80)
            .entry_mode(true)
            .on_append_row(Msg::Append);
        grid = grid
            .column(GridColumn::new("Name").with_width(120))
            .column(GridColumn::new("Value").with_width(70));
        grid.set_cells([vec!["A".to_owned(), "1".to_owned()]]);
        let grid = modal.add(grid);
        modal.add(
            Button::new("OK")
                .default(true)
                .modal_result(ModalResult::Ok)
                .bounds(130, 120, 70, 23),
        );
        modal.add(
            Button::new("Cancel")
                .cancel(true)
                .modal_result(ModalResult::Cancel)
                .bounds(210, 120, 70, 23),
        );
        Self {
            grid,
            log: Vec::new(),
        }
    }

    fn update(&mut self, message: Msg, _ui: &mut Ui<Msg>) {
        self.log.push(message);
    }
}

#[test]
fn a_modal_with_a_grid_keeps_enter_and_escape_for_its_buttons() {
    let mut h = Harness::<ModalApp>::new(460, 320).expect("a GPU adapter");
    let grid = h.app().grid;
    h.focus_widget(grid);
    h.press_key(Key::Enter, Modifiers::NONE);
    assert!(
        h.app().log.contains(&Msg::Result(ModalResult::Ok)),
        "Enter activates the modal default button: {:?}",
        h.app().log
    );

    let mut h = Harness::<ModalApp>::new(460, 320).expect("a GPU adapter");
    let grid = h.app().grid;
    h.focus_widget(grid);
    h.press_key(Key::Escape, Modifiers::NONE);
    assert!(
        h.app().log.contains(&Msg::Result(ModalResult::Cancel)),
        "Esc activates the modal cancel button: {:?}",
        h.app().log
    );
}
