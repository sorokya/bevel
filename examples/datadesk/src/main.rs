//! Bevel Data Desk: a 2002-era table browser built from the `Grid` widget.
//!
//! An alias tree on the left lists a made-up catalog (Customers, Orders, Parts, a few
//! thousand generated rows); the main area shows the table in a `Grid` with a DB-grid
//! indicator column, a DBNavigator-style toolbar whose buttons follow the browse/edit/insert
//! mode, field properties in a `PropertyGrid`, a status bar with the record count, and a SQL
//! page whose `WHERE`/`ORDER BY` statement filters and sorts the table.

mod data;
mod sql;

use bevel::{
    Align, Application, Bevel, Button, Color, FindAction, FindDialog, FindDialogOptions,
    FindDirection, FindRequest, Font, FormId, Grid, GridColumn, Handle, Image, ImageList, Key,
    Label, Memo, Menu, MenuItem, MessageButtons, MessageIcon, NodeId, PageControl, Panel,
    PropertyGrid, PropertyId, PropertyRow, Shortcut, Span, Splitter, StatusBar, StatusPanel,
    TabSheet, Theme, ToolBar, ToolButton, TreeNode, TreeView, Ui, Value, find_next,
};
use data::{Dataset, Field, TABLES, Table};

#[path = "../../shared/app_icons.rs"]
mod app_icons;

const FONT: &[u8] = include_bytes!("../../../assets/fonts/wine-ms-sans-serif.bvf");

/// The themes the Data Desk can wear. Classic is the default, so its first frame is the
/// Classic snapshots.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ThemeChoice {
    Classic,
    Xp,
    Vista,
}

impl ThemeChoice {
    pub fn name(self) -> &'static str {
        match self {
            ThemeChoice::Classic => "Classic",
            ThemeChoice::Xp => "XP",
            ThemeChoice::Vista => "Vista",
        }
    }

    fn build(self) -> Theme {
        match self {
            ThemeChoice::Classic => Theme::classic(),
            ThemeChoice::Xp => Theme::try_xp().expect("the embedded XP theme loads"),
            ThemeChoice::Vista => Theme::try_vista().expect("the embedded Vista theme loads"),
        }
    }
}

/// Theme faces are not part of the MIT `bevel` crate (`assets/fonts/README.md`). Native builds
/// read them from `crates/bevel-fonts/fonts`; the browser embeds them.
#[cfg(not(target_arch = "wasm32"))]
mod theme_fonts {
    use std::path::PathBuf;

    use bevel::Font;

    pub const FAMILIES: [(&str, &str); 4] = [
        ("bevel XP Sans", "bevel-xp-sans.bvf"),
        ("bevel UI Sans", "bevel-ui-sans.bvf"),
        ("bevel Vista UI Sans", "bevel-vista-sans.bvf"),
        ("bevel Caption Sans", "bevel-caption-sans.bvf"),
    ];

    fn candidates(file: &str) -> Vec<PathBuf> {
        let mut dirs = Vec::new();
        if let Some(dir) = std::env::var_os("BEVEL_FONTS") {
            dirs.push(PathBuf::from(dir));
        }
        dirs.push(PathBuf::from("crates/bevel-fonts/fonts"));
        dirs.push(PathBuf::from(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../crates/bevel-fonts/fonts"
        )));
        if let Ok(exe) = std::env::current_exe()
            && let Some(dir) = exe.parent()
        {
            dirs.push(dir.join("crates/bevel-fonts/fonts"));
            dirs.push(dir.join("fonts"));
        }
        dirs.into_iter().map(|dir| dir.join(file)).collect()
    }

    pub fn register<M: Send + 'static>(ui: &mut bevel::Ui<M>) -> Vec<&'static str> {
        let mut missing = Vec::new();
        for (family, file) in FAMILIES {
            let font = candidates(file).into_iter().find_map(|path| {
                let bytes = std::fs::read(path).ok()?;
                Font::from_bytes(&bytes).ok()
            });
            match font {
                Some(font) => ui.set_theme_font(family, font),
                None => missing.push(family),
            }
        }
        missing
    }
}

#[cfg(target_arch = "wasm32")]
mod theme_fonts {
    use bevel::Font;

    pub fn register<M: Send + 'static>(ui: &mut bevel::Ui<M>) -> Vec<&'static str> {
        let families = [
            (
                "bevel XP Sans",
                &include_bytes!("../../../crates/bevel-fonts/fonts/bevel-xp-sans.bvf")[..],
            ),
            (
                "bevel UI Sans",
                &include_bytes!("../../../crates/bevel-fonts/fonts/bevel-ui-sans.bvf")[..],
            ),
            (
                "bevel Vista UI Sans",
                &include_bytes!("../../../crates/bevel-fonts/fonts/bevel-vista-sans.bvf")[..],
            ),
            (
                "bevel Caption Sans",
                &include_bytes!("../../../crates/bevel-fonts/fonts/bevel-caption-sans.bvf")[..],
            ),
        ];
        for (family, bytes) in families {
            ui.set_theme_font(
                family,
                Font::from_bytes(bytes).expect("an embedded theme strike is valid"),
            );
        }
        Vec::new()
    }
}

/// The navigator's commands, in the order their buttons appear (`Nav::ALL`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Nav {
    First,
    Prior,
    Next,
    Last,
    Insert,
    Delete,
    Edit,
    Post,
    Cancel,
    Refresh,
}

impl Nav {
    pub const ALL: [Nav; 10] = [
        Nav::First,
        Nav::Prior,
        Nav::Next,
        Nav::Last,
        Nav::Insert,
        Nav::Delete,
        Nav::Edit,
        Nav::Post,
        Nav::Cancel,
        Nav::Refresh,
    ];

    fn caption(self) -> &'static str {
        match self {
            Nav::First => "First",
            Nav::Prior => "Prior",
            Nav::Next => "Next",
            Nav::Last => "Last",
            Nav::Insert => "Insert",
            Nav::Delete => "Delete",
            Nav::Edit => "Edit",
            Nav::Post => "Post",
            Nav::Cancel => "Cancel",
            Nav::Refresh => "Refresh",
        }
    }
}

/// Browse, edit or insert: the mode the navigator's buttons follow.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    Browse,
    Edit,
    Insert,
}

impl Mode {
    fn name(self) -> &'static str {
        match self {
            Mode::Browse => "Browse",
            Mode::Edit => "Edit",
            Mode::Insert => "Insert",
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum Msg {
    Nav(Nav),
    TablePicked(Option<NodeId>),
    Table(Table),
    Selected(usize, usize),
    CellEdited(usize, usize, String),
    PropertyChanged(PropertyId, Value),
    HeaderClicked(usize),
    PageChanged(usize),
    ShowFind,
    Find(FindAction),
    RunSql,
    ClearFilter,
    Theme(ThemeChoice),
    About,
    Ignore,
    Exit,
}

pub struct DataDesk {
    main: FormId,
    data: Dataset,
    table: Table,
    /// The dataset row indices the grid shows, after the filter and sort.
    view: Vec<usize>,
    /// The dataset index of the row being inserted.
    inserted: Option<usize>,
    /// The record before `Edit` began, for Cancel.
    snapshot: Option<Vec<String>>,
    mode: Mode,
    filter: Option<(usize, String)>,
    order: Option<(usize, bool)>,
    grid: Handle<Grid<Msg>>,
    tree: Handle<TreeView<Msg>>,
    nav: Handle<ToolBar<Msg>>,
    status: Handle<StatusBar<Msg>>,
    pages: Handle<PageControl<Msg>>,
    memo: Handle<Memo<Msg>>,
    props: Handle<PropertyGrid<Msg>>,
    theme: ThemeChoice,
    /// The open Find dialog, if any.
    find: Option<FindDialog<Msg>>,
    /// The last user-visible result, shown in the status bar's first panel.
    message: String,
}

/// The SQL page's starting statement.
const SQL_START: &str = "SELECT *\nFROM Customers\nWHERE Country = 'Norway'\nORDER BY Name";

fn main_menu() -> Menu<Msg> {
    Menu::new()
        .submenu(
            "&File",
            Menu::new()
                .item(
                    MenuItem::new("&New Record")
                        .with_shortcut(Shortcut::key(Key::Insert))
                        .on_click(Msg::Nav(Nav::Insert)),
                )
                .item(MenuItem::new("&Post Record").on_click(Msg::Nav(Nav::Post)))
                .item(MenuItem::new("&Cancel Record").on_click(Msg::Nav(Nav::Cancel)))
                .item(MenuItem::new("E&xit").on_click(Msg::Exit)),
        )
        .submenu(
            "&Edit",
            Menu::new()
                .item(MenuItem::new("&Edit Record").on_click(Msg::Nav(Nav::Edit)))
                .item(MenuItem::new("&Delete Record").on_click(Msg::Nav(Nav::Delete)))
                .item(MenuItem::new("&Refresh").on_click(Msg::Nav(Nav::Refresh)))
                .item(
                    MenuItem::new("&Find...")
                        .with_shortcut(Shortcut::ctrl('f'))
                        .on_click(Msg::ShowFind),
                )
                .item(MenuItem::new("&Clear Filter").on_click(Msg::ClearFilter)),
        )
        .submenu(
            "&View",
            Menu::new()
                .item(MenuItem::new("&Data").on_click(Msg::PageChanged(0)))
                .item(MenuItem::new("&SQL").on_click(Msg::PageChanged(1)))
                .submenu(
                    "&Theme",
                    Menu::new()
                        .item(
                            MenuItem::new("&Classic")
                                .radio(true)
                                .checked(true)
                                .on_click(Msg::Theme(ThemeChoice::Classic)),
                        )
                        .item(
                            MenuItem::new("&XP Luna")
                                .radio(true)
                                .on_click(Msg::Theme(ThemeChoice::Xp)),
                        )
                        .item(
                            MenuItem::new("&Vista")
                                .radio(true)
                                .on_click(Msg::Theme(ThemeChoice::Vista)),
                        ),
                )
                .item(MenuItem::new("Re&fresh").on_click(Msg::Nav(Nav::Refresh))),
        )
        .submenu(
            "&Table",
            Menu::new()
                .item(MenuItem::new("&Customers").on_click(Msg::Table(Table::Customers)))
                .item(MenuItem::new("&Orders").on_click(Msg::Table(Table::Orders)))
                .item(MenuItem::new("&Parts").on_click(Msg::Table(Table::Parts))),
        )
        .submenu(
            "&Tools",
            Menu::new()
                .item(MenuItem::new("&Run SQL").on_click(Msg::RunSql))
                .item(MenuItem::new("Clear F&ilter").on_click(Msg::ClearFilter)),
        )
        .submenu(
            "&Help",
            Menu::new().item(MenuItem::new("&About Data Desk").on_click(Msg::About)),
        )
}

/// The navigator's 16×16 glyphs: original pixel art, one pattern per command.
fn nav_images() -> ImageList {
    let mut list = ImageList::new(16, 16);
    for (glyph, accent) in [
        (FIRST, None),
        (PRIOR, None),
        (NEXT, None),
        (LAST, None),
        (INSERT, Some(Color::rgb(0x006000))),
        (DELETE, Some(Color::rgb(0x800000))),
        (EDIT, Some(Color::rgb(0x000080))),
        (POST, Some(Color::rgb(0x006000))),
        (CANCEL, Some(Color::rgb(0x800000))),
        (REFRESH, Some(Color::rgb(0x000080))),
    ] {
        list.add(&glyph_image(glyph, accent));
    }
    list
}

/// Draws a 12×12 pattern at (2,2) of a 16×16 transparent image; `+` pixels use `accent`.
fn glyph_image(rows: &[&str], accent: Option<Color>) -> Image {
    let mut rgba = vec![0u8; 16 * 16 * 4];
    for (y, row) in rows.iter().enumerate() {
        for (x, pixel) in row.chars().enumerate() {
            if pixel == '.' {
                continue;
            }
            let color = if pixel == '+'
                && let Some(accent) = accent
            {
                accent
            } else {
                Color::rgb(0x202020)
            };
            let i = ((y + 2) * 16 + (x + 2)) * 4;
            rgba[i..i + 4].copy_from_slice(&[color.r, color.g, color.b, 0xff]);
        }
    }
    Image::from_rgba(16, 16, rgba).expect("a 16×16 glyph")
}

const FIRST: &[&str] = &[
    "............",
    "............",
    "...#....#...",
    "...#...##...",
    "...#..###...",
    "...#.####...",
    "...#..###...",
    "...#...##...",
    "...#....#...",
    "............",
    "............",
    "............",
];
const PRIOR: &[&str] = &[
    "............",
    "............",
    ".......#....",
    "......##....",
    ".....###....",
    "....####....",
    ".....###....",
    "......##....",
    ".......#....",
    "............",
    "............",
    "............",
];
const NEXT: &[&str] = &[
    "............",
    "............",
    "....#.......",
    "....##......",
    "....###.....",
    "....####....",
    "....###.....",
    "....##......",
    "....#.......",
    "............",
    "............",
    "............",
];
const LAST: &[&str] = &[
    "............",
    "............",
    "...#....#...",
    "...##...#...",
    "...###..#...",
    "...####.#...",
    "...###..#...",
    "...##...#...",
    "...#....#...",
    "............",
    "............",
    "............",
];
const INSERT: &[&str] = &[
    "............",
    ".....##.....",
    ".....##.....",
    ".....##.....",
    ".....##.....",
    ".++++++++++.",
    ".++++++++++.",
    ".....##.....",
    ".....##.....",
    ".....##.....",
    ".....##.....",
    "............",
];
const DELETE: &[&str] = &[
    "............",
    "............",
    "............",
    "............",
    "............",
    ".++++++++++.",
    ".++++++++++.",
    "............",
    "............",
    "............",
    "............",
    "............",
];
const EDIT: &[&str] = &[
    "..........+.",
    "........++..",
    ".......++...",
    "......++....",
    ".....++.....",
    "....++......",
    "...++.......",
    "..++........",
    ".++.........",
    "+...........",
    "............",
    "............",
];
const POST: &[&str] = &[
    "............",
    ".....##.....",
    ".....##.....",
    ".....##.....",
    ".....##.....",
    "..########..",
    "...######...",
    "....####....",
    ".....##.....",
    "............",
    ".++++++++++.",
    "............",
];
const CANCEL: &[&str] = &[
    "............",
    ".++......++.",
    "..++....++..",
    "...++..++...",
    "....++++....",
    ".....++.....",
    "....++++....",
    "...++..++...",
    "..++....++..",
    ".++......++.",
    "............",
    "............",
];
const REFRESH: &[&str] = &[
    "....####....",
    "..##....##..",
    ".##......##.",
    "##........##",
    "##..........",
    "##..........",
    "##..........",
    "##..........",
    ".##......##.",
    "..##....##..",
    "....####....",
    "............",
];

fn tree_node(table: Table) -> TreeNode {
    TreeNode::new(table.name())
        .key(table.index().to_string())
        .has_children(false)
}

impl Application for DataDesk {
    type Message = Msg;

    fn init(ui: &mut Ui<Msg>) -> Self {
        ui.set_font(Font::from_bytes(FONT).expect("the bundled font is valid"));
        let missing_fonts = theme_fonts::register(ui);
        if !missing_fonts.is_empty() {
            log::warn!(
                "theme fonts not found ({}); falling back to MS Sans Serif",
                missing_fonts.join(", ")
            );
        }
        let theme = initial_theme();
        ui.set_theme(theme.build());
        let images = nav_images();
        let mut nav_bar = ToolBar::new().with_images(images).flat(true);
        for nav in Nav::ALL {
            let index = nav as usize;
            nav_bar = nav_bar.button(
                ToolButton::new(nav.caption())
                    .image(index)
                    .hint(nav.caption())
                    .on_click_with(move || Msg::Nav(nav)),
            );
        }
        let mut form = ui
            .form()
            .caption("Bevel Data Desk - Customers")
            .icon(app_icons::datadesk())
            .size(960, 580)
            .menu(main_menu())
            .on_close(Msg::Exit);
        let main = form.id();
        let nav = form.add(nav_bar);
        let status = form.add(
            StatusBar::new()
                .panel(StatusPanel::new("Ready").width(300))
                .panel(StatusPanel::new("").width(180))
                .panel(StatusPanel::new("Mode: Browse")),
        );
        let tree = form.add(
            TreeView::new()
                .align(Align::Left)
                .bounds(0, 0, 190, 100)
                .hide_selection(false)
                .on_change(Msg::TablePicked),
        );
        form.add(Splitter::new());
        let pages = form.add(
            PageControl::new()
                .align(Align::Client)
                .on_change(Msg::PageChanged),
        );
        let data_page = form.add_to(pages, TabSheet::new("&Data"));
        let side = form.add_to(
            data_page,
            Panel::new()
                .align(Align::Right)
                .bounds(0, 0, 196, 100)
                .bevel_outer(Bevel::None),
        );
        form.add_to(side, Label::new("Field properties").bounds(6, 6, 180, 14));
        let props = form.add_to(
            side,
            PropertyGrid::new()
                .align(Align::Client)
                .bounds(0, 24, 196, 100)
                .on_change(Msg::PropertyChanged),
        );
        let grid = form.add_to(
            data_page,
            Grid::new()
                .align(Align::Client)
                .row_select(true)
                .hide_selection(false)
                .on_select(Msg::Selected)
                .on_edit(Msg::CellEdited)
                .on_header_click(Msg::HeaderClicked),
        );
        let sql_page = form.add_to(pages, TabSheet::new("&SQL"));
        let sql_bar = form.add_to(
            sql_page,
            Panel::new().align(Align::Top).bounds(0, 0, 100, 30),
        );
        form.add_to(
            sql_bar,
            Label::new("WHERE field = value / ORDER BY field [ASC|DESC]").bounds(8, 8, 480, 14),
        );
        form.add_to(
            sql_bar,
            Button::new("&Run")
                .bounds(700, 4, 64, 22)
                .on_click(Msg::RunSql),
        );
        let memo = form.add_to(
            sql_page,
            Memo::new(SQL_START)
                .align(Align::Client)
                .want_return(true)
                .with_scroll_bars(bevel::ScrollBars::Both)
                .highlighter(sql_highlighter),
        );

        ui[tree].add_root(TreeNode::new("Data Desk").key("root").has_children(true));
        let root = ui[tree].roots()[0];
        for table in TABLES {
            ui[tree].add_child(root, tree_node(table));
        }
        ui[tree].expand(root);

        let data = Dataset::demo();
        let mut app = DataDesk {
            main,
            data,
            table: Table::Customers,
            view: Vec::new(),
            inserted: None,
            snapshot: None,
            mode: Mode::Browse,
            filter: None,
            order: None,
            grid,
            tree,
            nav,
            status,
            pages,
            memo,
            props,
            theme,
            find: None,
            message: String::new(),
        };
        if !missing_fonts.is_empty() {
            app.message = format!("Fonts missing: {}", missing_fonts.join(", "));
        }
        app.set_table(ui, Table::Customers);
        app.update_nav(ui);
        if theme != ThemeChoice::Classic {
            app.apply_theme(ui, theme);
        }
        ui.focus(grid);
        app
    }

    fn update(&mut self, message: Msg, ui: &mut Ui<Msg>) {
        // The OS-level tests (tools/linux-ui) and the browser logs follow the app here.
        log::info!("{message:?}");
        match message {
            Msg::Nav(nav) => self.navigate(ui, nav),
            Msg::TablePicked(node) => {
                if let Some(node) = node
                    && let Some(key) = ui[self.tree].key(node)
                    && let Ok(index) = key.parse::<usize>()
                {
                    self.set_table(ui, Table::from_index(index));
                }
            }
            Msg::Table(table) => self.set_table(ui, table),
            Msg::Selected(row, col) => {
                let _ = (row, col);
                self.sync(ui);
            }
            Msg::CellEdited(row, col, text) => self.write_cell(ui, row, col, text),
            Msg::PropertyChanged(id, value) => self.set_property(ui, id, value),
            Msg::HeaderClicked(col) => self.sort_by(ui, col),
            Msg::PageChanged(page) => {
                self.message = format!("Page: {}", page + 1);
                self.sync(ui);
            }
            Msg::ShowFind => {
                if self
                    .find
                    .as_ref()
                    .is_some_and(|dialog| ui.form_rect(dialog.form()).is_none())
                {
                    self.find = None;
                }
                if self.find.is_none() {
                    self.find = Some(
                        ui.find_dialog(
                            self.main,
                            FindDialogOptions::new()
                                .show_whole_word(true)
                                .direction(FindDirection::Down),
                            Msg::Find,
                        ),
                    );
                } else if let Some(dialog) = &self.find {
                    dialog.focus_find(ui);
                }
            }
            Msg::Find(action) => {
                let mut dialog = self.find.take();
                let request = dialog.as_mut().and_then(|dialog| dialog.handle(action, ui));
                self.find = (action != FindAction::Close).then_some(dialog).flatten();
                if let Some(request) = request {
                    self.find_request(ui, request);
                }
            }
            Msg::RunSql => self.run_sql(ui),
            Msg::ClearFilter => {
                self.filter = None;
                self.order = None;
                ui[self.grid].set_sort_indicator(None);
                self.refresh(ui, 0);
                self.message = "Filter and order cleared".to_owned();
                self.sync(ui);
            }
            Msg::Theme(choice) => self.apply_theme(ui, choice),
            Msg::About => {
                ui.message_dialog(
                    self.main,
                    "Bevel Data Desk\nA browser for the demo catalog.\n\nAll names and numbers are made up.",
                    "About Data Desk",
                    MessageIcon::Information,
                    MessageButtons::Ok,
                    |_| Msg::Ignore,
                );
            }
            Msg::Ignore => {}
            Msg::Exit => ui.close(self.main),
        }
        self.update_nav(ui);
    }
}

impl DataDesk {
    /// The dataset row the grid's current row shows.
    fn current(&self, ui: &Ui<Msg>) -> Option<usize> {
        let (row, _) = ui[self.grid].caret()?;
        self.view.get(row).copied()
    }

    /// The current record, if there is one.
    fn record(&self, ui: &Ui<Msg>) -> Option<&Vec<String>> {
        self.data.rows(self.table).get(self.current(ui)?)
    }

    /// Rebuilds the visible rows from the filter and order, keeping the inserted row last.
    fn rebuild_view(&mut self) {
        let rows = self.data.rows(self.table);
        let mut view: Vec<usize> = (0..rows.len())
            .filter(|index| match &self.filter {
                Some((field, value)) => rows[*index]
                    .get(*field)
                    .is_some_and(|cell| cell.eq_ignore_ascii_case(value)),
                None => true,
            })
            .collect();
        if let Some((field, ascending)) = self.order {
            view.sort_by(|a, b| {
                let ordering = data::compare_cells(
                    rows[*a].get(field).map_or("", String::as_str),
                    rows[*b].get(field).map_or("", String::as_str),
                );
                if ascending {
                    ordering
                } else {
                    ordering.reverse()
                }
            });
        }
        if let Some(inserted) = self.inserted
            && !view.contains(&inserted)
        {
            view.push(inserted);
        }
        self.view = view;
    }

    /// Replaces the grid's columns and cells and updates the panes. `keep_row` is the row to
    /// focus afterwards, clamped to the new rows.
    fn refresh(&mut self, ui: &mut Ui<Msg>, keep_row: usize) {
        self.rebuild_view();
        let columns: Vec<GridColumn> = self
            .table
            .fields()
            .iter()
            .map(|field| grid_column(self.table, field))
            .collect();
        let cells: Vec<Vec<String>> = self
            .view
            .iter()
            .filter_map(|index| self.data.rows(self.table).get(*index).cloned())
            .collect();
        let row = keep_row.min(self.view.len().saturating_sub(1));
        let col = ui[self.grid].caret().map_or(0, |(_, col)| col);
        let grid = &mut ui[self.grid];
        grid.set_columns(columns);
        grid.set_cells(cells);
        grid.set_insert_row(self.inserted);
        grid.set_sort_indicator(self.order);
        if self.view.is_empty() {
            grid.set_selected(None);
        } else {
            grid.set_selected(Some((row, col.min(grid.cols().saturating_sub(1)))));
        }
        self.sync(ui);
    }

    /// Shows `table`, with no filter or order.
    fn set_table(&mut self, ui: &mut Ui<Msg>, table: Table) {
        self.table = table;
        self.filter = None;
        self.order = None;
        self.inserted = None;
        self.snapshot = None;
        self.mode = Mode::Browse;
        self.message = format!("Table: {}", table.name());
        ui[self.memo].set_text(format!("SELECT *\nFROM {}", table.name()));
        let roots = ui[self.tree].roots().to_vec();
        let key = table.index().to_string();
        let node = roots.into_iter().find_map(|root| {
            ui[self.tree]
                .children(root)
                .unwrap_or(&[])
                .iter()
                .copied()
                .find(|node| {
                    ui[self.tree]
                        .key(*node)
                        .is_some_and(|node_key| node_key == key)
                })
        });
        ui[self.tree].set_selected(node);
        self.refresh(ui, 0);
    }

    /// Runs one navigator command.
    fn navigate(&mut self, ui: &mut Ui<Msg>, nav: Nav) {
        let rows = self.view.len();
        let (row, col) = ui[self.grid].caret().unwrap_or((0, 0));
        match nav {
            Nav::First => self.move_to(ui, 0, col),
            Nav::Prior => self.move_to(ui, row.saturating_sub(1), col),
            Nav::Next => self.move_to(ui, (row + 1).min(rows.saturating_sub(1)), col),
            Nav::Last => self.move_to(ui, rows.saturating_sub(1), col),
            Nav::Insert => {
                if self.mode == Mode::Insert {
                    self.message = "Already inserting a record".to_owned();
                } else {
                    self.snapshot = None;
                    let index = self.data.rows(self.table).len();
                    self.data
                        .rows_mut(self.table)
                        .push(vec![String::new(); self.table.fields().len()]);
                    self.inserted = Some(index);
                    self.mode = Mode::Insert;
                    self.message = "Inserting a record: type and Post".to_owned();
                    self.refresh(ui, usize::MAX);
                    ui.focus(self.grid);
                }
            }
            Nav::Delete => match self.current(ui) {
                Some(index) => {
                    self.data.rows_mut(self.table).remove(index);
                    self.inserted = None;
                    self.snapshot = None;
                    self.mode = Mode::Browse;
                    self.message = "Record deleted".to_owned();
                    self.refresh(ui, row);
                }
                None => self.message = "No record to delete".to_owned(),
            },
            Nav::Edit => match self.record(ui).cloned() {
                Some(record) if self.mode != Mode::Insert => {
                    self.snapshot = Some(record);
                    self.mode = Mode::Edit;
                    self.message = "Editing: Post or Cancel".to_owned();
                    ui.focus(self.grid);
                    self.sync(ui);
                }
                Some(_) => self.message = "Post or cancel the insert first".to_owned(),
                None => self.message = "No record to edit".to_owned(),
            },
            Nav::Post => {
                if self.mode == Mode::Browse {
                    self.message = "Nothing to post".to_owned();
                } else {
                    self.mode = Mode::Browse;
                    self.snapshot = None;
                    self.inserted = None;
                    self.message = "Record posted".to_owned();
                    self.refresh(ui, row);
                }
            }
            Nav::Cancel => {
                if self.mode == Mode::Insert {
                    if let Some(index) = self.inserted
                        && index < self.data.rows(self.table).len()
                    {
                        self.data.rows_mut(self.table).remove(index);
                    }
                    self.inserted = None;
                    self.mode = Mode::Browse;
                    self.message = "Insert canceled".to_owned();
                    self.refresh(ui, row.saturating_sub(1));
                } else if self.mode == Mode::Edit {
                    if let (Some(snapshot), Some(index)) = (self.snapshot.take(), self.current(ui))
                        && let Some(record) = self.data.rows_mut(self.table).get_mut(index)
                    {
                        *record = snapshot;
                    }
                    self.mode = Mode::Browse;
                    self.message = "Edit canceled".to_owned();
                    self.refresh(ui, row);
                } else {
                    self.message = "Nothing to cancel".to_owned();
                }
            }
            Nav::Refresh => {
                self.message = "Refreshed".to_owned();
                self.refresh(ui, row);
            }
        }
    }

    /// Moves the grid's current row and updates the panes without a grid message.
    fn move_to(&mut self, ui: &mut Ui<Msg>, row: usize, col: usize) {
        if self.view.is_empty() {
            return;
        }
        let row = row.min(self.view.len() - 1);
        let col = col.min(ui[self.grid].cols().saturating_sub(1));
        ui[self.grid].set_selected(Some((row, col)));
        self.sync(ui);
    }

    /// Writes a cell the user edited into the dataset. Changing a field outside Edit mode
    /// starts an edit, so Cancel can put the record back.
    fn write_cell(&mut self, ui: &mut Ui<Msg>, row: usize, col: usize, text: String) {
        if self.mode == Mode::Browse {
            self.snapshot = self.record(ui).cloned();
            self.mode = Mode::Edit;
        }
        let Some(index) = self.view.get(row).copied() else {
            return;
        };
        let Some(field) = self.table.fields().get(col) else {
            return;
        };
        let key = field.key.to_owned();
        if let Some(record) = self.data.rows_mut(self.table).get_mut(index) {
            if record.len() <= col {
                record.resize(col + 1, String::new());
            }
            record[col] = text;
        }
        self.message = format!("{key} changed");
        self.sync(ui);
    }

    /// The next cell matching a Find request, searched row by row through the visible rows.
    fn find_cell(&self, ui: &Ui<Msg>, request: &FindRequest) -> Option<(usize, usize, bool)> {
        let cols = self.table.fields().len();
        if cols == 0 || self.view.is_empty() {
            return None;
        }
        let rows = self.data.rows(self.table);
        let mut text = String::new();
        let mut starts: Vec<(usize, usize, usize)> = Vec::with_capacity(self.view.len() * cols);
        for (row, index) in self.view.iter().enumerate() {
            for col in 0..cols {
                starts.push((text.len(), row, col));
                text.push_str(
                    rows.get(*index)
                        .and_then(|record| record.get(col))
                        .map_or("", String::as_str),
                );
                text.push('\n');
            }
        }
        let (row, col) = ui[self.grid].caret().unwrap_or((0, 0));
        let cell = row * cols + col;
        let from = match request.direction {
            FindDirection::Down => starts.get(cell + 1).map_or(text.len(), |start| start.0),
            FindDirection::Up => starts
                .get(cell)
                .map_or(0, |start| start.0.saturating_sub(1)),
        };
        let found = find_next(&text, from, request)?;
        let (_, row, col) = starts
            .iter()
            .rev()
            .find(|(start, _, _)| *start <= found.start)?;
        Some((*row, *col, found.wrapped))
    }

    /// Runs the Find dialog's request: selects the matching cell, or reports that the table
    /// has no match.
    fn find_request(&mut self, ui: &mut Ui<Msg>, request: FindRequest) {
        let Some((row, col, wrapped)) = self.find_cell(ui, &request) else {
            ui.message_dialog(
                self.main,
                &format!("Cannot find \"{}\"", request.what),
                "Find",
                MessageIcon::Information,
                MessageButtons::Ok,
                |_| Msg::Ignore,
            );
            return;
        };
        ui[self.grid].set_selected(Some((row, col)));
        ui.focus(self.grid);
        self.message = if wrapped {
            "Find: search wrapped".to_owned()
        } else {
            "Find: match selected".to_owned()
        };
        self.sync(ui);
        self.update_nav(ui);
    }

    /// Applies a field value the inspector's editor committed. Changing a value outside Edit
    /// mode starts an edit, so Cancel can put the record back.
    fn set_property(&mut self, ui: &mut Ui<Msg>, id: PropertyId, value: Value) {
        let Some(index) = (id.get() as usize).checked_sub(10) else {
            return;
        };
        let Some(field) = self.table.fields().get(index).copied() else {
            return;
        };
        let text = match value {
            Value::Text(text) => text,
            Value::Integer(number) => number.to_string(),
            Value::Bool(checked) => if checked { "True" } else { "False" }.to_owned(),
            _ => return,
        };
        if self.mode == Mode::Browse {
            self.snapshot = self.record(ui).cloned();
            self.mode = Mode::Edit;
        }
        let Some(row) = ui[self.grid].caret().map(|(row, _)| row) else {
            return;
        };
        let Some(record_index) = self.view.get(row).copied() else {
            return;
        };
        if let Some(record) = self.data.rows_mut(self.table).get_mut(record_index) {
            if record.len() <= index {
                record.resize(index + 1, String::new());
            }
            record[index] = text;
        }
        self.message = format!("{} changed", field.caption);
        self.refresh(ui, row);
        self.update_nav(ui);
    }

    /// Sorts by the clicked column, toggling the direction on a second click, and shows the
    /// sort arrow.
    fn sort_by(&mut self, ui: &mut Ui<Msg>, col: usize) {
        let ascending = match self.order {
            Some((field, ascending)) if field == col => !ascending,
            _ => true,
        };
        self.order = Some((col, ascending));
        self.message = format!(
            "Order: {} ({})",
            self.table.fields()[col].caption,
            if ascending { "A-Z" } else { "Z-A" }
        );
        let row = ui[self.grid].caret().map_or(0, |(row, _)| row);
        self.refresh(ui, row);
    }

    /// Applies the SQL page's statement.
    fn run_sql(&mut self, ui: &mut Ui<Msg>) {
        let text = ui[self.memo].text().to_owned();
        let fields = self.table.fields();
        let query = match sql::parse(&text, |name| {
            fields.iter().position(|field| {
                field.key.eq_ignore_ascii_case(name) || field.caption.eq_ignore_ascii_case(name)
            })
        }) {
            Ok(query) => query,
            Err(error) => {
                self.message = format!("SQL: {error}");
                self.sync(ui);
                return;
            }
        };
        self.filter = query.filter;
        self.order = query.order;
        let summary = match (&self.filter, &self.order) {
            (Some((field, value)), _) => format!(
                "Filter: {} = {value}",
                fields.get(*field).map_or("?", |field| field.caption)
            ),
            _ if self.order.is_some() => match self.order {
                Some((field, ascending)) => format!(
                    "Order: {} ({})",
                    fields.get(field).map_or("?", |field| field.caption),
                    if ascending { "A-Z" } else { "Z-A" }
                ),
                None => String::new(),
            },
            _ => "All records".to_owned(),
        };
        self.message = summary;
        self.refresh(ui, 0);
        ui[self.pages].set_selected_index(0);
    }

    /// Updates the field inspector, the status bar and the navigator's enabled buttons.
    fn sync(&mut self, ui: &mut Ui<Msg>) {
        let row = ui[self.grid].caret().map_or(0, |(row, _)| row);
        let record = self.record(ui).cloned();
        let mut rows = vec![
            PropertyRow::read_only("Table", self.table.name()).id(0u32),
            PropertyRow::read_only(
                "Record",
                format!(
                    "{} of {}",
                    if self.view.is_empty() { 0 } else { row + 1 },
                    self.view.len()
                ),
            )
            .id(1u32),
        ];
        if let Some(record) = &record {
            for (index, (field, value)) in self.table.fields().iter().zip(record).enumerate() {
                // Field values are edited in place, as the CB5 inspector's are; the grid's
                // `on_change` posts the new value through `set_property`. Boolean columns
                // get the inspector's check row.
                let row = if field.check {
                    PropertyRow::bool(field.caption, data::is_true(value))
                } else {
                    PropertyRow::text(field.caption, value.clone())
                };
                rows.push(row.id((10 + index) as u32));
            }
        }
        ui[self.props].set_rows(rows);

        let record_text = if self.view.is_empty() {
            "No records".to_owned()
        } else {
            format!("Record {} of {}", row + 1, self.view.len())
        };
        let status = &mut ui[self.status];
        status.set_text(
            0,
            if self.message.is_empty() {
                "Ready".to_owned()
            } else {
                self.message.clone()
            },
        );
        status.set_text(1, record_text);
        status.set_text(2, format!("Mode: {}", self.mode.name()));
        let title = format!("Bevel Data Desk - {}", self.table.name());
        ui.set_caption(self.main, title);
    }

    /// Enables the navigator's buttons for the current mode, as a DB navigator does.
    fn update_nav(&mut self, ui: &mut Ui<Msg>) {
        let rows = self.view.len();
        let (row, _) = ui[self.grid].caret().unwrap_or((0, 0));
        let has_rows = rows > 0;
        let browse = self.mode == Mode::Browse;
        let inserting = self.mode == Mode::Insert;
        let enabled = [
            row > 0,
            row > 0,
            has_rows && row + 1 < rows,
            has_rows && row + 1 < rows,
            !inserting,
            has_rows && !inserting,
            browse && has_rows,
            !browse,
            !browse,
            true,
        ];
        let nav = &mut ui[self.nav];
        for (index, enabled) in enabled.into_iter().enumerate() {
            nav.set_button_enabled(index, enabled);
        }
    }

    fn apply_theme(&mut self, ui: &mut Ui<Msg>, choice: ThemeChoice) {
        self.theme = choice;
        ui.set_theme(choice.build());
        if let Some(theme) = ui
            .menu_mut(self.main)
            .and_then(|menu| menu.items_mut()[2].submenu_mut())
            .and_then(|view| view.items_mut()[2].submenu_mut())
        {
            for (index, item) in theme.items_mut().iter_mut().enumerate() {
                item.set_checked(index == choice as usize);
            }
        }
        self.message = format!("Theme: {}, scheme: {}", choice.name(), ui.scheme().name);
        log::info!(target: "datadesk", "{}", self.message);
        self.sync(ui);
    }
}

/// The grid's columns for a table: widths, alignment, and the editors a DB grid would use.
fn grid_column(table: Table, field: &Field) -> GridColumn {
    let mut column = GridColumn::new(field.caption)
        .with_width(field.width)
        .with_alignment(field.align);
    if field.check {
        return column.check();
    }
    column = match (table, field.key) {
        (Table::Customers, "City") => column.combo([
            "Oslo", "Bergen", "Malmo", "Turku", "Hamburg", "Utrecht", "Porto", "Dublin",
        ]),
        (Table::Orders, "Status") => column.combo(["New", "Packed", "Shipped", "Closed"]),
        (Table::Parts, "Category") => {
            column.combo(["Fasteners", "Seals", "Drives", "Fittings", "Filters"])
        }
        (_, "Id") => column.read_only(),
        _ => column,
    };
    column
}

/// SQL keywords, strings and comments for the SQL page.
fn sql_highlighter(line: &str, spans: &mut Vec<Span>) {
    const KEYWORDS: [&str; 12] = [
        "SELECT", "FROM", "WHERE", "ORDER", "BY", "ASC", "DESC", "AND", "OR", "NOT", "LIKE",
        "INSERT",
    ];
    let chars: Vec<char> = line.chars().collect();
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        if c == '-' && chars.get(i + 1) == Some(&'-') {
            spans.push(Span::new(i, chars.len(), Color::rgb(0x008000)));
            break;
        }
        if c == '\'' {
            let start = i;
            i += 1;
            while i < chars.len() && chars[i] != '\'' {
                i += 1;
            }
            spans.push(Span::new(
                start,
                (i + 1).min(chars.len()),
                Color::rgb(0x800000),
            ));
            i += 1;
            continue;
        }
        if c.is_ascii_alphabetic() {
            let start = i;
            while i < chars.len() && (chars[i].is_ascii_alphanumeric() || chars[i] == '_') {
                i += 1;
            }
            let word: String = chars[start..i].iter().collect();
            if KEYWORDS.contains(&word.to_ascii_uppercase().as_str()) {
                spans.push(Span::new(start, i, Color::rgb(0x000080)).bold());
            }
            continue;
        }
        i += 1;
    }
}

fn theme_named(name: &str) -> Option<ThemeChoice> {
    match name.trim().to_ascii_lowercase().as_str() {
        "classic" | "98" | "2000" => Some(ThemeChoice::Classic),
        "xp" | "luna" => Some(ThemeChoice::Xp),
        "vista" | "aero" => Some(ThemeChoice::Vista),
        _ => None,
    }
}

/// The theme named by `BEVEL_DATADESK_THEME` or `--theme=<name>`.
fn initial_theme() -> ThemeChoice {
    if let Ok(name) = std::env::var("BEVEL_DATADESK_THEME")
        && let Some(theme) = theme_named(&name)
    {
        return theme;
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        for arg in std::env::args().skip(1) {
            if let Some(name) = arg.strip_prefix("--theme=")
                && let Some(theme) = theme_named(name)
            {
                return theme;
            }
        }
    }
    ThemeChoice::Classic
}

#[cfg(not(target_arch = "wasm32"))]
fn main() -> Result<(), bevel::Error> {
    env_logger::Builder::from_env(env_logger::Env::default().default_filter_or("info,wgpu=warn"))
        .init();
    bevel::run::<DataDesk>()
}

#[cfg(target_arch = "wasm32")]
fn main() {
    use wasm_bindgen::JsCast;
    let element = web_sys::window()
        .and_then(|window| window.document())
        .and_then(|document| document.get_element_by_id("app"))
        .and_then(|element| element.dyn_into::<web_sys::HtmlElement>().ok())
        .expect("the page has a #app element");
    if let Err(error) = bevel::run_in::<DataDesk>(element) {
        web_sys::console::error_1(&format!("{error}").into());
    }
}

#[cfg(all(test, not(target_arch = "wasm32")))]
mod tests;

#[cfg(all(test, not(target_arch = "wasm32")))]
mod site;
