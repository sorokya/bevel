//! Focused-edit commit API and grid cell editor key ownership (r2-edit findings 1 and 2).

#![cfg(not(target_arch = "wasm32"))]

use bevel::{
    Application, Canvas, Edit, Grid, GridColumn, Handle, Key, Memo, Menu, MenuItem, Modifiers,
    Shortcut, SpinEdit, Ui, testing::Harness,
};

const FONT: &[u8] = include_bytes!("../../../assets/fonts/wine-ms-sans-serif.bvf");

/// The editing-shortcut modifier: Ctrl on Windows and Linux, Command on macOS.
fn command() -> Modifiers {
    if cfg!(target_os = "macos") {
        Modifiers {
            logo: true,
            ..Modifiers::NONE
        }
    } else {
        Modifiers::CTRL
    }
}

#[derive(Debug, Clone, PartialEq)]
enum CommitMsg {
    Spin(i32),
    Grid(usize, usize, String),
    Canvas(char),
}

struct CommitApp {
    spin: Handle<SpinEdit<CommitMsg>>,
    edit: Handle<Edit<CommitMsg>>,
    memo: Handle<Memo<CommitMsg>>,
    grid: Handle<Grid<CommitMsg>>,
    canvas: Handle<Canvas<CommitMsg>>,
    log: Vec<CommitMsg>,
}

impl Application for CommitApp {
    type Message = CommitMsg;

    fn init(ui: &mut Ui<CommitMsg>) -> Self {
        ui.set_font(bevel::Font::from_bytes(FONT).expect("valid font"));
        let mut form = ui
            .form()
            .caption("Commit edit")
            .position(4, 4)
            .size(520, 360);
        let spin = form.add(
            SpinEdit::new()
                .value(5)
                .range(0, 10_000)
                .on_change(CommitMsg::Spin)
                .bounds(8, 8, 121, 21),
        );
        let edit = form.add(Edit::new("abc").bounds(8, 38, 180, 21));
        let memo = form.add(Memo::new("memo").bounds(8, 68, 180, 60));
        let mut grid = Grid::new()
            .bounds(8, 140, 240, 100)
            .column(GridColumn::new("Name").width(100))
            .column(GridColumn::new("Value").width(100))
            .on_edit(CommitMsg::Grid);
        grid.set_cells(vec![
            vec!["a".to_owned(), "b".to_owned()],
            vec!["c".to_owned(), "d".to_owned()],
        ]);
        grid.select(Some((0, 1)));
        let grid = form.add(grid);
        let canvas = form.add(
            Canvas::new()
                .focusable(true)
                .bounds(8, 250, 120, 60)
                .on_key(|event| match event.key {
                    Key::Char(c) if event.pressed => Some(CommitMsg::Canvas(c)),
                    _ => None,
                }),
        );
        form.ui().focus(spin);
        Self {
            spin,
            edit,
            memo,
            grid,
            canvas,
            log: Vec::new(),
        }
    }

    fn update(&mut self, message: CommitMsg, _ui: &mut Ui<CommitMsg>) {
        self.log.push(message);
    }
}

#[test]
fn commit_focused_edit_commits_spin_without_moving_focus_or_caret() {
    let mut h = Harness::<CommitApp>::new(540, 400).expect("a GPU adapter");
    h.render();
    let spin = h.app().spin;
    h.focus_widget(spin);
    h.type_text("12");
    h.press_key(Key::Home, Modifiers::NONE);
    assert_eq!(h.ui()[spin].text(), "12");

    assert!(h.ui().commit_focused_edit());
    h.render();
    assert_eq!(h.app().log.last(), Some(&CommitMsg::Spin(12)));
    assert!(h.has_focus(spin), "focus stays on the spin edit");

    // The caret did not jump to the end when the edit committed.
    assert_eq!(h.ui()[spin].caret(), 0);
    h.type_text("3");
    assert_eq!(h.ui()[spin].text(), "312");
    h.press_key(Key::Enter, Modifiers::NONE);
    assert_eq!(h.app().log.last(), Some(&CommitMsg::Spin(312)));

    // Invalid typed text is kept and reported as not committed.
    h.ui()[spin].set_value(5);
    h.focus_widget(spin);
    h.press_key(Key::Home, Modifiers::NONE);
    h.type_text("abc");
    let typed = h.ui()[spin].text().to_owned();
    assert!(
        typed.parse::<i32>().is_err(),
        "typed text is invalid: {typed:?}"
    );
    let before = h.app().log.len();
    assert!(!h.ui().commit_focused_edit());
    h.render();
    assert_eq!(h.app().log.len(), before, "no change is emitted");
    assert_eq!(h.accessible(spin).and_then(|info| info.value), Some(typed));
    assert!(h.has_focus(spin));
}

#[test]
fn commit_focused_edit_reports_the_focused_grid_cell_edit() {
    let mut h = Harness::<CommitApp>::new(540, 400).expect("a GPU adapter");
    h.render();
    let grid = h.app().grid;
    h.ui()[grid].select(Some((1, 1)));
    h.focus_widget(grid);
    h.press_key(Key::F(2), Modifiers::NONE);
    assert_eq!(h.ui()[grid].editing(), Some((1, 1)));
    h.type_text("zz");
    assert!(h.ui().commit_focused_edit());
    h.render();
    assert_eq!(h.ui()[grid].editing(), None);
    assert!(h.has_focus(grid), "focus stays on the grid");
    assert_eq!(h.ui()[grid].selection(), Some(((1, 1), (1, 1))));
    assert_eq!(h.ui()[grid].cell(1, 1), "zz");
    assert_eq!(
        h.app().log.last(),
        Some(&CommitMsg::Grid(1, 1, "zz".to_owned()))
    );
}

#[test]
fn commit_focused_edit_keeps_text_memo_and_canvas_focus_and_caret() {
    let mut h = Harness::<CommitApp>::new(540, 400).expect("a GPU adapter");
    h.render();
    let (edit, memo, canvas) = (h.app().edit, h.app().memo, h.app().canvas);

    h.focus_widget(edit);
    h.press_key(Key::End, Modifiers::NONE);
    h.type_text("d");
    h.press_key(Key::Home, Modifiers::NONE);
    assert!(h.ui().commit_focused_edit());
    assert!(h.has_focus(edit));
    h.type_text("X");
    assert_eq!(h.ui()[edit].text(), "Xabcd", "caret stays at the start");

    h.focus_widget(memo);
    h.press_key(Key::End, Modifiers::NONE);
    h.type_text("!");
    assert!(h.ui().commit_focused_edit());
    assert!(h.has_focus(memo));
    h.type_text("?");
    assert_eq!(h.ui()[memo].text(), "memo!?");

    h.focus_widget(canvas);
    assert!(h.ui().commit_focused_edit());
    assert!(h.has_focus(canvas));
    h.press_key(Key::Char('b'), Modifiers::NONE);
    assert_eq!(h.app().log.last(), Some(&CommitMsg::Canvas('b')));
}

#[derive(Debug, Clone, PartialEq)]
enum KeyMsg {
    Edit(usize, usize, String),
    Menu(&'static str),
}

struct GridKeyApp {
    grid: Handle<Grid<KeyMsg>>,
    log: Vec<KeyMsg>,
}

impl Application for GridKeyApp {
    type Message = KeyMsg;

    fn init(ui: &mut Ui<KeyMsg>) -> Self {
        ui.set_font(bevel::Font::from_bytes(FONT).expect("valid font"));
        let menu = Menu::new().submenu(
            "&Edit",
            Menu::new()
                .item(
                    MenuItem::new("&Delete")
                        .shortcut(Shortcut::key(Key::Delete))
                        .on_click(KeyMsg::Menu("delete")),
                )
                .item(
                    MenuItem::new("Select &All")
                        .shortcut(Shortcut::command('a'))
                        .on_click(KeyMsg::Menu("select-all")),
                )
                .item(
                    MenuItem::new("Cu&t")
                        .shortcut(Shortcut::command('x'))
                        .on_click(KeyMsg::Menu("cut")),
                )
                .item(
                    MenuItem::new("&Copy")
                        .shortcut(Shortcut::command('c'))
                        .on_click(KeyMsg::Menu("copy")),
                )
                .item(
                    MenuItem::new("&Paste")
                        .shortcut(Shortcut::command('v'))
                        .on_click(KeyMsg::Menu("paste")),
                ),
        );
        let mut form = ui
            .form()
            .caption("Grid keys")
            .position(4, 4)
            .size(420, 260)
            .menu(menu)
            .accelerators_first(true);
        let mut grid = Grid::new()
            .bounds(8, 8, 300, 160)
            .column(GridColumn::new("Name").width(120))
            .column(GridColumn::new("Value").width(120))
            .on_edit(KeyMsg::Edit);
        grid.set_cells(vec![
            vec!["row0".to_owned(), "hello".to_owned()],
            vec!["row1".to_owned(), "world".to_owned()],
        ]);
        grid.select(Some((0, 1)));
        let grid = form.add(grid);
        form.ui().focus(grid);
        Self {
            grid,
            log: Vec::new(),
        }
    }

    fn update(&mut self, message: KeyMsg, _ui: &mut Ui<KeyMsg>) {
        self.log.push(message);
    }
}

fn key_harness() -> Harness<GridKeyApp> {
    let mut h = Harness::<GridKeyApp>::new(460, 300).expect("a GPU adapter");
    h.render();
    h
}

fn no_menu_message(h: &Harness<GridKeyApp>) {
    assert!(
        !h.app()
            .log
            .iter()
            .any(|message| matches!(message, KeyMsg::Menu(_))),
        "a menu shortcut fired while the cell editor was open: {:?}",
        h.app().log
    );
}

#[test]
fn delete_and_backspace_edit_the_open_grid_cell_not_the_row() {
    let mut h = key_harness();
    let grid = h.app().grid;
    h.ui()[grid].select(Some((1, 1)));
    h.focus_widget(grid);
    h.press_key(Key::F(2), Modifiers::NONE);
    assert_eq!(h.ui()[grid].editing(), Some((1, 1)));
    h.press_key(Key::Home, Modifiers::NONE);
    h.press_key(Key::Delete, Modifiers::NONE);
    assert_eq!(h.ui()[grid].rows(), 2, "Delete kept the row");
    no_menu_message(&h);
    h.press_key(Key::Enter, Modifiers::NONE);
    assert_eq!(
        h.app().log.last(),
        Some(&KeyMsg::Edit(1, 1, "orld".to_owned()))
    );

    h.ui()[grid].select(Some((0, 1)));
    h.press_key(Key::F(2), Modifiers::NONE);
    h.type_text("xy");
    h.press_key(Key::End, Modifiers::NONE);
    h.press_key(Key::Backspace, Modifiers::NONE);
    h.press_key(Key::Enter, Modifiers::NONE);
    assert_eq!(
        h.app().log.last(),
        Some(&KeyMsg::Edit(0, 1, "x".to_owned()))
    );
    assert_eq!(h.ui()[grid].rows(), 2);
}

#[test]
fn clipboard_select_all_and_home_end_belong_to_the_open_grid_cell() {
    let mut h = key_harness();
    let grid = h.app().grid;
    h.ui()[grid].select(Some((0, 1)));
    h.focus_widget(grid);
    h.press_key(Key::F(2), Modifiers::NONE);
    h.type_text("abcd");
    h.press_key(Key::Char('a'), command());
    h.press_key(Key::Char('c'), command());
    h.render();
    assert_eq!(h.clipboard(), "abcd");
    no_menu_message(&h);
    h.press_key(Key::End, Modifiers::NONE);
    h.press_key(Key::Char('v'), command());
    h.render();
    h.press_key(Key::Enter, Modifiers::NONE);
    assert_eq!(
        h.app().log.last(),
        Some(&KeyMsg::Edit(0, 1, "abcdabcd".to_owned()))
    );
    assert_eq!(h.ui()[grid].rows(), 2);

    // Ctrl+A then Ctrl+X cuts the cell text, not the row.
    h.press_key(Key::F(2), Modifiers::NONE);
    h.press_key(Key::Char('a'), command());
    h.press_key(Key::Char('x'), command());
    h.render();
    h.press_key(Key::Enter, Modifiers::NONE);
    assert_eq!(h.app().log.last(), Some(&KeyMsg::Edit(0, 1, String::new())));
    assert_eq!(h.ui()[grid].rows(), 2);
    assert_eq!(h.clipboard(), "abcdabcd");
    no_menu_message(&h);

    // Home and End move the cell caret instead of the grid caret.
    h.ui()[grid].select(Some((1, 1)));
    h.press_key(Key::F(2), Modifiers::NONE);
    h.press_key(Key::Home, Modifiers::NONE);
    h.type_text("X");
    h.press_key(Key::End, Modifiers::NONE);
    h.type_text("Y");
    h.press_key(Key::Enter, Modifiers::NONE);
    assert_eq!(
        h.app().log.last(),
        Some(&KeyMsg::Edit(1, 1, "XworldY".to_owned()))
    );
    no_menu_message(&h);
}
