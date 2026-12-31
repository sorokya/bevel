//! Data grids (VCL's `TStringGrid`/`TDrawGrid`, with the row selection and indicator column of
//! a `TDBGrid`).
//!
//! A grid has a fixed header row of column captions and an optional indicator column, both
//! drawn as raised buttons in Classic and as header parts in XP/Vista. The data area is white
//! with 1 px silver lines; VCL's defaults are `DefaultRowHeight = 24` and
//! `DefaultColWidth = 64`. The app supplies the cells directly ([`set_cells`](Grid::set_cells))
//! or through a callback ([`virtual_cells`](Grid::virtual_cells)), so only the visible rows
//! are ever asked for and 100 000 rows cost nothing.
//!
//! Cells can show an optional image to the left of their text ([`set_cell_image`](Grid::set_cell_image)),
//! and a column's editor can be delegated to the app ([`GridEdit::App`]) through
//! [`on_app_edit`](Grid::on_app_edit) and [`on_app_edit_text`](Grid::on_app_edit_text), for
//! example opening a [`PickList`](crate::PickList) anchored to the cell.
//!
//! Measured against archived C++Builder 5 / Delphi 5 captures of `TStringGrid`, `TDBGrid` and
//! `TDBNavigator` (see docs/milestones/M6.md): 24 px rows, a 1 px silver line between cells,
//! the focused cell's dotted rectangle, and the DB grid's whole-row highlight.

use std::{
    borrow::Cow,
    cell::{Cell, RefCell},
    collections::HashMap,
};

use crate::{
    color::{Color, TextColor},
    geometry::{Point, Rect},
    image::Image,
    input::{Key, KeyEvent},
    menu::{Menu, MenuItem},
    paint::PaintCx,
    popup::Placement,
    scroll::{Orientation, Scroll},
    text::{Font, TextStyle, ellipsize, measure},
    theme::{Edge, ThemeMetrics},
    widget::{
        AccessibilityCx, Accessible, AccessibleChild, Base, Cursor, EditAction, EventCx,
        PointerEvent, PointerKind, Role, Wants, Widget, common_widget_methods, sealed::WidgetImpl,
    },
    widgets::{
        Alignment, Edit,
        header::{Column, HeaderAction, HeaderCore},
    },
};

/// Padding inside a cell before the text.
const CELL_PADDING: i32 = 4;
/// The gap between a cell's image and its text.
const IMAGE_GAP: i32 = 4;
/// The width of a combo or app-editor cell's drop button.
const DROP_BUTTON_WIDTH: i32 = 17;
/// How near a row divider the pointer resizes the row.
const DIVIDER: i32 = 4;
/// Pixels an arrow click or Left/Right scrolls sideways.
const H_LINE: i32 = 8;
/// The indicator column's default width.
const INDICATOR_WIDTH: i32 = 22;
/// VCL's `DefaultRowHeight`.
const DEFAULT_ROW_HEIGHT: i32 = 24;
/// VCL's `DefaultColWidth`.
const DEFAULT_COL_WIDTH: i32 = 64;

/// The check drawn inside a check cell (an original 7×7 mark).
const CHECK: [&str; 7] = [
    "......#", ".....##", "....##.", "#..##..", "##.##..", ".####..", "..###..",
];

/// What starts the cell editor (VCL's `TStringGrid` editor, a `TDBGrid`'s pick list or check
/// box).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub enum GridEdit {
    /// A plain text editor.
    #[default]
    Text,
    /// Cells are read-only.
    None,
    /// A checked/unchecked cell: Space, Enter or a double click toggles it.
    Check,
    /// A text editor with a drop-down list of these values.
    Combo(Vec<String>),
    /// No built-in editor: F2, Enter, double click, the drop button, Alt+Down or typing sends
    /// an app-editor message so the app can open its own picker (such as a
    /// [`PickList`](crate::PickList)) anchored to the cell.
    App,
}

/// A column of a [`Grid`]: its caption, width, alignment and editor.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GridColumn {
    caption: String,
    width: i32,
    alignment: Alignment,
    edit: GridEdit,
}

impl GridColumn {
    /// A 64 px left-aligned column with the text editor (VCL's `DefaultColWidth`).
    pub fn new(caption: impl Into<String>) -> Self {
        Self {
            caption: caption.into(),
            width: DEFAULT_COL_WIDTH,
            alignment: Alignment::Left,
            edit: GridEdit::Text,
        }
    }

    /// Sets the column's width.
    pub fn with_width(mut self, width: i32) -> Self {
        self.width = width.max(0);
        self
    }

    /// Sets the text alignment inside the column.
    pub fn with_alignment(mut self, alignment: Alignment) -> Self {
        self.alignment = alignment;
        self
    }

    /// Sets how cells in the column are edited.
    pub fn with_edit(mut self, edit: GridEdit) -> Self {
        self.edit = edit;
        self
    }

    /// A read-only column.
    pub fn read_only(mut self) -> Self {
        self.edit = GridEdit::None;
        self
    }

    /// A column of check boxes.
    pub fn check(mut self) -> Self {
        self.edit = GridEdit::Check;
        self
    }

    /// A column whose editor lists `values`.
    pub fn combo<S: Into<String>>(mut self, values: impl IntoIterator<Item = S>) -> Self {
        self.edit = GridEdit::Combo(values.into_iter().map(Into::into).collect());
        self
    }

    /// A column whose cells send [`Grid::on_app_edit`] instead of starting a built-in editor.
    pub fn app_edit(mut self) -> Self {
        self.edit = GridEdit::App;
        self
    }

    /// The column's caption.
    pub fn caption(&self) -> &str {
        &self.caption
    }

    /// The column's width.
    pub fn width(&self) -> i32 {
        self.width
    }

    /// The column's text alignment.
    pub fn alignment(&self) -> Alignment {
        self.alignment
    }

    /// How cells in the column are edited.
    pub fn edit(&self) -> &GridEdit {
        &self.edit
    }

    fn to_column(&self) -> Column {
        Column::new(self.caption.clone())
            .with_width(self.width)
            .with_alignment(self.alignment)
    }
}

/// Where the cells come from: a matrix the grid owns, or the app's callback.
enum Cells {
    Owned(Vec<Vec<String>>),
    Virtual {
        rows: usize,
        cell: Box<dyn Fn(usize, usize) -> String>,
    },
}

impl Cells {
    fn rows(&self) -> usize {
        match self {
            Cells::Owned(rows) => rows.len(),
            Cells::Virtual { rows, .. } => *rows,
        }
    }

    fn text(&self, row: usize, col: usize) -> Cow<'_, str> {
        match self {
            Cells::Owned(rows) => rows
                .get(row)
                .and_then(|cells| cells.get(col))
                .map_or(Cow::Borrowed(""), |text| Cow::Borrowed(text.as_str())),
            Cells::Virtual { rows, cell } if row < *rows => Cow::Owned(cell(row, col)),
            Cells::Virtual { .. } => Cow::Borrowed(""),
        }
    }
}

/// Where the parts of a grid are, in widget coordinates.
struct Layout {
    header: Rect,
    corner: Rect,
    indicator: Rect,
    cells: Rect,
    vbar: Option<Rect>,
    hbar: Option<Rect>,
    corner_bar: Option<Rect>,
}

/// A row's optional tree-style indent and expander, for tree-shaped grids such as QuickWatch.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct GridRowDetail {
    /// The first column's text inset in pixels.
    pub indent: i32,
    /// `Some(expanded)` draws the 9×9 +/- box before the text; `None` draws no box.
    pub expander: Option<bool>,
}

/// The gap between the 9×9 box and the first column's text.
const EXPANDER_STEP: i32 = 13;

/// The drop button's rectangle inside an app-editor cell.
fn drop_button_rect(cell: Rect) -> Rect {
    let width = DROP_BUTTON_WIDTH.min(cell.width.max(0));
    Rect::new(cell.right() - width, cell.y, width, cell.height)
}

/// The `on_edit` callback's type.
type EditCallback<M> = Box<dyn Fn(usize, usize, String) -> M>;

/// The `on_context_menu` callback's type.
type ContextMenuCallback<M> = Box<dyn Fn(usize, usize, Point) -> M>;

/// The `on_app_edit` callback's type.
type AppEditCallback<M> = Box<dyn Fn(usize, usize, Rect) -> M>;

/// The `on_app_edit_text` callback's type.
type AppEditTextCallback<M> = Box<dyn Fn(usize, usize, Rect, String) -> M>;

/// The cell being edited and the text it started with.
struct Editing {
    row: usize,
    col: usize,
    original: String,
    /// The choices of a combo editor, for the menu commands.
    choices: Vec<String>,
}

/// A data grid with fixed header and indicator cells, virtual rows, range selection, inline
/// editing and scroll bars.
///
/// Cells are set with [`set_cells`](Self::set_cells) or produced on demand with
/// [`virtual_cells`](Self::virtual_cells). Only user actions send messages; `set_cells`,
/// `select`, `set_column_width`, `set_sort_indicator` and the other setters never do.
pub struct Grid<M> {
    base: Base,
    cells: Cells,
    /// Optional per-cell images drawn left of the cell text, keyed by `(row, col)`.
    images: HashMap<(usize, usize), Image>,
    /// Optional per-cell text colours, keyed by `(row, col)`.
    colors: HashMap<(usize, usize), TextColor>,
    /// Optional per-cell hover tooltips, keyed by `(row, col)`.
    hints: HashMap<(usize, usize), String>,
    columns: Vec<GridColumn>,
    /// The header's columns, kept in step with `columns` for painting and hit testing.
    header: HeaderCore,
    /// Whether the fixed header row shows.
    show_header: bool,
    /// Whether the fixed indicator column shows.
    show_indicator: bool,
    indicator_width: i32,
    row_height: i32,
    /// Rows whose height the user dragged, as (row, extra height).
    row_extra: Vec<(usize, i32)>,
    /// The cell with the focus rectangle, and where a Shift selection started.
    caret: Option<(usize, usize)>,
    anchor: Option<(usize, usize)>,
    row_select: bool,
    hide_selection: bool,
    focused: bool,
    scroll: Scroll,
    hscroll: Scroll,
    /// The header has the mouse (a press or divider drag started there).
    header_mouse: bool,
    /// The row divider is being dragged: (row, pointer y at the start, height at the start).
    row_resize: Option<(usize, i32, i32)>,
    /// Whether the fixed column's dividers resize rows.
    rows_resizable: bool,
    /// The button is down in the cells, extending the selection.
    dragging: bool,
    editing: Option<Editing>,
    editor: Edit<M>,
    /// From the last paint: where the inline editor is, for the caret and hit testing.
    editor_rect: std::cell::Cell<Rect>,
    /// The cell under the pointer, for the app-editor drop button.
    hovered_cell: Option<(usize, usize)>,
    /// The last font and theme metrics the layout used, so programmatic selection can fit
    /// the scroll range and reveal a cell without waiting for a key or paint.
    cached_font: RefCell<Option<Font>>,
    cached_metrics: Cell<ThemeMetrics>,
    /// The row drawn with the insertion marker, when the app is inserting (DBGrid's `*`).
    insert_row: Option<usize>,
    /// Optional per-row text indents and tree-style +/- boxes in the first column.
    row_details: Vec<GridRowDetail>,
    sort: Option<(usize, bool)>,
    /// Spreadsheet-style entry mode: Tab/Shift+Tab move cells, Enter commits and moves
    /// down, Tab past the last cell or Down on the last row asks for a new row, Esc closes
    /// the editor then leaves the grid, and row shortcuts are reported to the app.
    entry_mode: bool,
    on_select: Option<Box<dyn Fn(usize, usize) -> M>>,
    on_edit: Option<EditCallback<M>>,
    on_activate: Option<Box<dyn Fn(usize, usize) -> M>>,
    on_expander: Option<Box<dyn Fn(usize) -> M>>,
    on_header_click: Option<Box<dyn Fn(usize) -> M>>,
    on_column_resized: Option<Box<dyn Fn(usize, i32) -> M>>,
    on_column_autosize: Option<Box<dyn Fn(usize) -> M>>,
    on_context_menu: Option<ContextMenuCallback<M>>,
    on_app_edit: Option<AppEditCallback<M>>,
    on_app_edit_text: Option<AppEditTextCallback<M>>,
    on_append_row: Option<Box<dyn Fn() -> M>>,
    on_insert_row: Option<Box<dyn Fn() -> M>>,
    on_duplicate_row: Option<Box<dyn Fn() -> M>>,
    on_move_row: Option<Box<dyn Fn(i32) -> M>>,
    on_escape: Option<Box<dyn Fn(usize, usize) -> M>>,
}

impl<M> std::fmt::Debug for Grid<M> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Grid")
            .field("base", &self.base)
            .field("columns", &self.columns)
            .field("rows", &self.cells.rows())
            .field("caret", &self.caret)
            .field("editing", &self.editing.as_ref().map(|e| (e.row, e.col)))
            .finish_non_exhaustive()
    }
}

impl<M: 'static> Grid<M> {
    /// An empty grid with five empty 24 px rows, a header row and an indicator column. Add
    /// columns with [`column`](Self::column).
    ///
    /// # Examples
    ///
    /// ```no_run
    /// # use bevel::{Grid, GridColumn, Ui};
    /// # fn build(ui: &mut Ui<()>) {
    /// let grid = ui.form().add(Grid::new().column(GridColumn::new("Name").width(160)));
    /// ui[grid].set_cells([vec!["readme.txt".into()]]);
    /// # }
    /// ```
    pub fn new() -> Self {
        let mut grid = Self {
            base: Base::with_size(250, 150),
            cells: Cells::Owned(vec![Vec::new(); 5]),
            images: HashMap::new(),
            colors: HashMap::new(),
            hints: HashMap::new(),
            columns: Vec::new(),
            header: HeaderCore::default(),
            show_header: true,
            show_indicator: true,
            indicator_width: INDICATOR_WIDTH,
            row_height: DEFAULT_ROW_HEIGHT,
            row_extra: Vec::new(),
            caret: None,
            anchor: None,
            row_select: false,
            hide_selection: true,
            focused: false,
            scroll: Scroll::new(Orientation::Vertical),
            hscroll: Scroll::new(Orientation::Horizontal),
            header_mouse: false,
            row_resize: None,
            rows_resizable: true,
            dragging: false,
            editing: None,
            editor: Edit::new(""),
            editor_rect: std::cell::Cell::new(Rect::default()),
            hovered_cell: None,
            cached_font: RefCell::new(None),
            cached_metrics: Cell::new(ThemeMetrics::default()),
            insert_row: None,
            row_details: Vec::new(),
            sort: None,
            entry_mode: false,
            on_select: None,
            on_edit: None,
            on_activate: None,
            on_expander: None,
            on_header_click: None,
            on_column_resized: None,
            on_column_autosize: None,
            on_context_menu: None,
            on_app_edit: None,
            on_app_edit_text: None,
            on_append_row: None,
            on_insert_row: None,
            on_duplicate_row: None,
            on_move_row: None,
            on_escape: None,
        };
        grid.hscroll.line = H_LINE;
        grid
    }

    common_widget_methods!();

    fn push_column(&mut self, column: GridColumn) {
        self.header.columns.push(column.to_column());
        self.columns.push(column);
        self.grow_rows();
        self.clamp_caret();
        self.hscroll.line = H_LINE;
    }

    /// Makes every row as wide as the columns.
    fn grow_rows(&mut self) {
        let cols = self.columns.len();
        if let Cells::Owned(rows) = &mut self.cells {
            for row in rows {
                row.resize(cols, String::new());
            }
        }
    }

    /// Adds a column.
    pub fn column(mut self, column: GridColumn) -> Self {
        self.push_column(column);
        self
    }

    /// Replaces the columns; the existing cell text stays in its columns.
    pub fn set_columns(&mut self, columns: impl IntoIterator<Item = GridColumn>) {
        self.columns.clear();
        self.header.columns.clear();
        for column in columns {
            self.push_column(column);
        }
        self.grow_rows();
        self.clamp_caret();
    }

    /// The grid's columns.
    pub fn columns(&self) -> &[GridColumn] {
        &self.columns
    }

    /// Shows or hides the fixed header row.
    pub fn header(mut self, show: bool) -> Self {
        self.show_header = show;
        self
    }

    /// Shows or hides the fixed indicator column.
    pub fn indicator(mut self, show: bool) -> Self {
        self.show_indicator = show;
        self
    }

    /// Sets the indicator column's width.
    pub fn indicator_width(mut self, width: i32) -> Self {
        self.indicator_width = width.max(0);
        self
    }

    /// VCL's `DefaultRowHeight`; every row without its own height uses it.
    pub fn with_row_height(mut self, height: i32) -> Self {
        self.row_height = height.max(1);
        self
    }

    /// Selects whole rows (a DB grid's row selection) instead of one cell.
    pub fn row_select(mut self, row_select: bool) -> Self {
        self.row_select = row_select;
        self
    }

    /// Selects whole rows instead of one cell, silently.
    pub fn set_row_select(&mut self, row_select: bool) {
        self.row_select = row_select;
    }

    /// Hides the selection while the grid doesn't have the focus.
    pub fn hide_selection(mut self, hide: bool) -> Self {
        self.hide_selection = hide;
        self
    }

    /// Lets the user drag the dividers in the fixed column to change row heights (on by
    /// default). Turn it off to keep the rows at their set heights.
    pub fn row_resize(mut self, resize: bool) -> Self {
        self.rows_resizable = resize;
        self
    }

    /// Sends `message(row, col)` when the user moves the focused cell.
    pub fn on_select(mut self, message: impl Fn(usize, usize) -> M + 'static) -> Self {
        self.on_select = Some(Box::new(message));
        self
    }

    /// Sends `message(row, col, text)` when the user commits a cell edit (including a check
    /// cell toggled from the keyboard).
    pub fn on_edit(mut self, message: impl Fn(usize, usize, String) -> M + 'static) -> Self {
        self.on_edit = Some(Box::new(message));
        self
    }

    /// Sends `message(row)` when the user double-clicks a cell, after moving the caret
    /// there and starting its editor if it has one. A breakpoint list jumps to the row; a
    /// check cell still toggles as well.
    pub fn on_activate(mut self, message: impl Fn(usize, usize) -> M + 'static) -> Self {
        self.on_activate = Some(Box::new(message));
        self
    }

    /// Sends `message(row)` when the user clicks a [`GridRowDetail`] expander box.
    pub fn on_expander(mut self, message: impl Fn(usize) -> M + 'static) -> Self {
        self.on_expander = Some(Box::new(message));
        self
    }

    /// Sets the first column's per-row indents and +/- boxes (a tree-shaped grid).
    pub fn set_row_details(&mut self, details: impl IntoIterator<Item = GridRowDetail>) {
        self.row_details = details.into_iter().collect();
    }

    /// Sends `message(col)` when a column header is clicked.
    pub fn on_header_click(mut self, message: impl Fn(usize) -> M + 'static) -> Self {
        self.on_header_click = Some(Box::new(message));
        self
    }

    /// Sends `message(col, width)` when a column divider drag ends.
    pub fn on_column_resized(mut self, message: impl Fn(usize, i32) -> M + 'static) -> Self {
        self.on_column_resized = Some(Box::new(message));
        self
    }

    /// Sends `message(col)` when the user double-clicks a column divider to let that
    /// column go back to autosize.
    pub fn on_column_autosize(mut self, message: impl Fn(usize) -> M + 'static) -> Self {
        self.on_column_autosize = Some(Box::new(message));
        self
    }

    /// Sends `message(row, col, point)` when the user asks for a context menu on a cell: a
    /// right click on it, or the context-menu key / Shift+F10 while the cell has the caret.
    /// `point` is in the grid's own coordinates. Clicking a header, indicator, scroll bar or
    /// empty area does nothing and is not reported.
    pub fn on_context_menu(mut self, message: impl Fn(usize, usize, Point) -> M + 'static) -> Self {
        self.on_context_menu = Some(Box::new(message));
        self
    }

    /// Sends `message(row, col, rect)` when the user asks to edit a [`GridEdit::App`] cell:
    /// F2, Enter, a double click, a click on its drop button, Alt+Down, or typing. `rect` is
    /// the cell's rectangle in the form's client coordinates, ready to pass to
    /// [`Ui::open_pick_list`](crate::Ui::open_pick_list). Typing uses
    /// [`on_app_edit_text`](Self::on_app_edit_text) instead when that callback is installed.
    /// The grid does not start an editor and sends no `on_edit`.
    pub fn on_app_edit(mut self, message: impl Fn(usize, usize, Rect) -> M + 'static) -> Self {
        self.on_app_edit = Some(Box::new(message));
        self
    }

    /// Like [`on_app_edit`](Self::on_app_edit), with the printable text the user typed to
    /// start the edit, so the app can open a picker pre-filtered. Takes precedence over
    /// [`on_app_edit`](Self::on_app_edit) for typing; the other triggers still use
    /// `on_app_edit`.
    pub fn on_app_edit_text(
        mut self,
        message: impl Fn(usize, usize, Rect, String) -> M + 'static,
    ) -> Self {
        self.on_app_edit_text = Some(Box::new(message));
        self
    }

    /// Enables spreadsheet-style entry mode: Tab and Shift+Tab move between cells, Enter
    /// commits and moves down, Tab past the last cell or Down on the last row asks for a
    /// new row, Esc closes the cell editor then leaves the grid, and Ctrl+D / Alt+Up /
    /// Alt+Down / Insert report row commands. Off by default.
    pub fn entry_mode(mut self, entry_mode: bool) -> Self {
        self.entry_mode = entry_mode;
        self
    }

    /// Enables or disables spreadsheet-style entry mode silently.
    pub fn set_entry_mode(&mut self, entry_mode: bool) {
        self.entry_mode = entry_mode;
    }

    /// Sends `message` when Tab past the last cell or Down on the last row asks for a new
    /// row in entry mode.
    pub fn on_append_row(mut self, message: M) -> Self
    where
        M: Clone + 'static,
    {
        self.on_append_row = Some(Box::new(move || message.clone()));
        self
    }

    /// Sends the message `message()` computes when Tab past the last cell or Down on the
    /// last row asks for a new row in entry mode.
    pub fn on_append_row_with(mut self, message: impl Fn() -> M + 'static) -> Self {
        self.on_append_row = Some(Box::new(message));
        self
    }

    /// Sends `message` when Insert is pressed in entry mode.
    pub fn on_insert_row(mut self, message: M) -> Self
    where
        M: Clone + 'static,
    {
        self.on_insert_row = Some(Box::new(move || message.clone()));
        self
    }

    /// Sends the message `message()` computes when Insert is pressed in entry mode.
    pub fn on_insert_row_with(mut self, message: impl Fn() -> M + 'static) -> Self {
        self.on_insert_row = Some(Box::new(message));
        self
    }

    /// Sends `message` when Ctrl+D is pressed in entry mode.
    pub fn on_duplicate_row(mut self, message: M) -> Self
    where
        M: Clone + 'static,
    {
        self.on_duplicate_row = Some(Box::new(move || message.clone()));
        self
    }

    /// Sends the message `message()` computes when Ctrl+D is pressed in entry mode.
    pub fn on_duplicate_row_with(mut self, message: impl Fn() -> M + 'static) -> Self {
        self.on_duplicate_row = Some(Box::new(message));
        self
    }

    /// Sends `message(delta)` when Alt+Up or Alt+Down is pressed in entry mode.
    pub fn on_move_row(mut self, message: impl Fn(i32) -> M + 'static) -> Self {
        self.on_move_row = Some(Box::new(message));
        self
    }

    /// Sends `message(row, col)` when Esc is pressed while no cell editor is open in entry
    /// mode. Without this callback the grid moves focus to the next control itself.
    pub fn on_escape(mut self, message: impl Fn(usize, usize) -> M + 'static) -> Self {
        self.on_escape = Some(Box::new(message));
        self
    }

    /// Replaces the cells: row `r` has column `c` in `cells[r][c]`. Also clears the cell
    /// images and text colours. No message.
    pub fn set_cells(&mut self, cells: impl IntoIterator<Item = Vec<String>>) {
        self.cells = Cells::Owned(cells.into_iter().collect());
        self.images.clear();
        self.colors.clear();
        self.hints.clear();
        self.grow_rows();
        self.clamp_caret();
    }

    /// Rows `count` tall, with `cell(row, col)` asked only for the visible cells. Also clears
    /// the cell images and text colours. No message.
    pub fn set_virtual_cells(
        &mut self,
        count: usize,
        cell: impl Fn(usize, usize) -> String + 'static,
    ) {
        self.cells = Cells::Virtual {
            rows: count,
            cell: Box::new(cell),
        };
        self.images.clear();
        self.colors.clear();
        self.hints.clear();
        self.clamp_caret();
    }

    /// [`set_virtual_cells`](Self::set_virtual_cells) as a builder.
    pub fn virtual_cells(
        mut self,
        count: usize,
        cell: impl Fn(usize, usize) -> String + 'static,
    ) -> Self {
        self.set_virtual_cells(count, cell);
        self
    }

    /// Changes a cell in an owned grid. A virtual grid's cells belong to the app; no message.
    pub fn set_text(&mut self, row: usize, col: usize, text: impl Into<String>) {
        if let Cells::Owned(rows) = &mut self.cells
            && let Some(cells) = rows.get_mut(row)
        {
            if cells.len() <= col {
                cells.resize(col + 1, String::new());
            }
            cells[col] = text.into();
        }
    }

    /// Sets or clears a cell's image, drawn at its own pixel size to the left of the text and
    /// vertically centred. Silent, and does not change the selection, caret or scroll, so a
    /// background decoder can fill images in as they arrive. Works for both owned and virtual
    /// cells.
    pub fn set_cell_image(&mut self, row: usize, col: usize, image: Option<Image>) {
        match image {
            Some(image) => {
                self.images.insert((row, col), image);
            }
            None => {
                self.images.remove(&(row, col));
            }
        }
    }

    /// The image set on a cell, if any.
    pub fn cell_image(&self, row: usize, col: usize) -> Option<&Image> {
        self.images.get(&(row, col))
    }

    /// Sets or clears a cell's text colour: a scheme role or an explicit RGB colour.
    /// Silent, and works for both owned and virtual cells. Selected cells keep the
    /// selection text colour (Win32 behaviour) instead of this colour, and a disabled grid
    /// draws its cells in `gray_text`. Clearing the cells with [`set_cells`](Self::set_cells)
    /// or [`set_virtual_cells`](Self::set_virtual_cells) clears the colours too.
    pub fn set_cell_color(&mut self, row: usize, col: usize, color: Option<TextColor>) {
        match color {
            Some(color) => {
                self.colors.insert((row, col), color);
            }
            None => {
                self.colors.remove(&(row, col));
            }
        }
    }

    /// The text colour set on a cell, if any.
    pub fn cell_color(&self, row: usize, col: usize) -> Option<TextColor> {
        self.colors.get(&(row, col)).copied()
    }

    /// Sets or clears a cell's plain hover tooltip. Silent, and works for both owned and
    /// virtual cells. Clearing the cells clears the tooltips too.
    pub fn set_cell_hint(&mut self, row: usize, col: usize, hint: Option<String>) {
        match hint {
            Some(hint) => {
                self.hints.insert((row, col), hint);
            }
            None => {
                self.hints.remove(&(row, col));
            }
        }
    }

    /// The hover tooltip set on a cell, if any.
    pub fn cell_hint(&self, row: usize, col: usize) -> Option<&str> {
        self.hints.get(&(row, col)).map(String::as_str)
    }

    fn insert_image_row(&mut self, row: usize) {
        if self.images.is_empty() {
            return;
        }
        let mut moved = HashMap::with_capacity(self.images.len());
        for ((r, c), image) in self.images.drain() {
            moved.insert((if r >= row { r + 1 } else { r }, c), image);
        }
        self.images = moved;
    }

    fn remove_image_row(&mut self, row: usize) {
        if self.images.is_empty() {
            return;
        }
        let mut moved = HashMap::with_capacity(self.images.len());
        for ((r, c), image) in self.images.drain() {
            if r != row {
                moved.insert((if r > row { r - 1 } else { r }, c), image);
            }
        }
        self.images = moved;
    }

    fn insert_hint_row(&mut self, row: usize) {
        if self.hints.is_empty() {
            return;
        }
        let mut moved = HashMap::with_capacity(self.hints.len());
        for ((r, c), hint) in self.hints.drain() {
            moved.insert((if r >= row { r + 1 } else { r }, c), hint);
        }
        self.hints = moved;
    }

    fn remove_hint_row(&mut self, row: usize) {
        if self.hints.is_empty() {
            return;
        }
        let mut moved = HashMap::with_capacity(self.hints.len());
        for ((r, c), hint) in self.hints.drain() {
            if r != row {
                moved.insert((if r > row { r - 1 } else { r }, c), hint);
            }
        }
        self.hints = moved;
    }

    fn insert_color_row(&mut self, row: usize) {
        if self.colors.is_empty() {
            return;
        }
        let mut moved = HashMap::with_capacity(self.colors.len());
        for ((r, c), color) in self.colors.drain() {
            moved.insert((if r >= row { r + 1 } else { r }, c), color);
        }
        self.colors = moved;
    }

    fn remove_color_row(&mut self, row: usize) {
        if self.colors.is_empty() {
            return;
        }
        let mut moved = HashMap::with_capacity(self.colors.len());
        for ((r, c), color) in self.colors.drain() {
            if r != row {
                moved.insert((if r > row { r - 1 } else { r }, c), color);
            }
        }
        self.colors = moved;
    }

    /// Adds an empty row of the right width (for an insert), without a message.
    pub fn insert_cells(&mut self, row: usize) {
        let inserted = if let Cells::Owned(rows) = &mut self.cells {
            let width = self.columns.len();
            let row = row.min(rows.len());
            rows.insert(row, vec![String::new(); width]);
            Some(row)
        } else {
            None
        };
        if let Some(row) = inserted {
            self.insert_image_row(row);
            self.insert_color_row(row);
            self.insert_hint_row(row);
            self.clamp_caret();
        }
    }

    /// Removes a row from an owned grid, without a message.
    pub fn remove_cells(&mut self, row: usize) {
        let removed = if let Cells::Owned(rows) = &mut self.cells
            && row < rows.len()
        {
            rows.remove(row);
            true
        } else {
            false
        };
        if removed {
            self.remove_image_row(row);
            self.remove_color_row(row);
            self.remove_hint_row(row);
            self.clamp_caret();
        }
    }

    /// How many rows the grid holds.
    pub fn rows(&self) -> usize {
        self.cells.rows()
    }

    /// How many columns the grid has.
    pub fn cols(&self) -> usize {
        self.columns.len()
    }

    /// The text the grid shows for a cell.
    pub fn cell(&self, row: usize, col: usize) -> String {
        self.cells.text(row, col).into_owned()
    }

    /// The focused cell, if the grid has one.
    pub fn caret(&self) -> Option<(usize, usize)> {
        self.caret
    }

    /// The selected block as ((first row, first col), (last row, last col)).
    pub fn selection(&self) -> Option<((usize, usize), (usize, usize))> {
        let (caret, anchor) = (self.caret?, self.anchor.unwrap_or(self.caret?));
        Some((
            (caret.0.min(anchor.0), caret.1.min(anchor.1)),
            (caret.0.max(anchor.0), caret.1.max(anchor.1)),
        ))
    }

    /// The cell under a widget-relative point, for a context menu. `font` and `metrics` are
    /// the form's ([`Ui::font`](crate::Ui::font),
    /// [`Ui::theme_metrics`](crate::Ui::theme_metrics)), as with
    /// [`TreeView::hit_test`](crate::TreeView::hit_test). Returns `None` over the header,
    /// indicator column, scroll bars or empty space past the last row/column.
    pub fn hit_test(
        &self,
        point: Point,
        font: Option<&Font>,
        metrics: &ThemeMetrics,
    ) -> Option<(usize, usize)> {
        let layout = self.layout(font, metrics);
        self.cell_at_point(&layout, point)
    }

    /// The cell under a widget-relative point, or `None` over fixed cells, scroll bars or
    /// empty space.
    fn cell_at_point(&self, layout: &Layout, point: Point) -> Option<(usize, usize)> {
        if !layout.cells.contains(point) {
            return None;
        }
        let x = point.x - layout.cells.x + self.hscroll.pos();
        let y = point.y - layout.cells.y + self.scroll.pos();
        if x < 0
            || y < 0
            || x >= self.header.width()
            || y >= self.height_of_all_rows()
            || self.rows() == 0
            || self.cols() == 0
        {
            return None;
        }
        let row = self.row_at(y)?;
        let col = self.column_at(x)?;
        (row < self.rows() && col < self.cols()).then_some((row, col))
    }

    /// The row with the insertion marker (`*`), if the app is inserting.
    pub fn insert_row(&self) -> Option<usize> {
        self.insert_row
    }

    /// Marks `row` as the insertion row (or clears it), silently.
    pub fn set_insert_row(&mut self, row: Option<usize>) {
        self.insert_row = row.filter(|row| *row < self.rows());
    }

    /// The cell whose editor is open, if any.
    pub fn editing(&self) -> Option<(usize, usize)> {
        self.editing.as_ref().map(|edit| (edit.row, edit.col))
    }

    /// Selects a cell (or `None`), scrolling it into view immediately. A cell past the last
    /// row or column is clamped to the last one. No message.
    pub fn set_selected(&mut self, cell: Option<(usize, usize)>) {
        let (rows, cols) = (self.rows(), self.cols());
        let cell = match cell {
            Some(_) if rows == 0 || cols == 0 => None,
            Some((row, col)) => Some((row.min(rows - 1), col.min(cols - 1))),
            None => None,
        };
        self.caret = cell;
        self.anchor = cell;
        if let Some(cell) = cell {
            self.ensure_visible(cell);
        }
    }

    /// Selects the block from `start` to `end` and puts the caret at `end`, scrolling it
    /// into view. Both corners are clamped to the grid. No message.
    pub fn select_range(&mut self, start: (usize, usize), end: (usize, usize)) {
        let (rows, cols) = (self.rows(), self.cols());
        if rows == 0 || cols == 0 {
            self.caret = None;
            self.anchor = None;
            return;
        }
        let clamp = |(row, col): (usize, usize)| (row.min(rows - 1), col.min(cols - 1));
        let start = clamp(start);
        let end = clamp(end);
        self.anchor = Some(start);
        self.caret = Some(end);
        self.ensure_visible(end);
    }

    /// The cell's rectangle in widget coordinates for the current scroll position.
    pub fn cell_bounds(&self, row: usize, col: usize) -> Option<Rect> {
        if row >= self.rows() || col >= self.cols() {
            return None;
        }
        let font = self.cached_font.borrow().clone();
        let metrics = self.cached_metrics.get();
        let layout = self.layout(font.as_ref(), &metrics);
        Some(self.cell_rect(layout.cells, row, col))
    }

    /// The horizontal scroll offset in pixels, from the left edge of the first column.
    pub fn horizontal_offset(&self) -> i32 {
        self.hscroll.pos()
    }

    /// The first visible data row (the row at the top of the scrolled cell area). Zero when
    /// the grid has no rows.
    pub fn top_row(&self) -> usize {
        self.row_at(self.scroll.pos()).unwrap_or(0)
    }

    /// Scrolls `cell` into view immediately, without changing the selection or sending a
    /// message. The row and column are clamped past the end. Returns whether the scroll
    /// position changed.
    pub fn ensure_visible(&mut self, cell: (usize, usize)) -> bool {
        let (rows, cols) = (self.rows(), self.cols());
        if rows == 0 || cols == 0 {
            return false;
        }
        let (row, col) = (cell.0.min(rows - 1), cell.1.min(cols - 1));
        let font = self.cached_font.borrow().clone();
        let metrics = self.cached_metrics.get();
        let before = (self.scroll.pos(), self.hscroll.pos());
        let layout = self.sync(font.as_ref(), &metrics);
        self.ensure_cell_visible(row, col, layout.cells);
        before != (self.scroll.pos(), self.hscroll.pos())
    }

    /// Sets a column's width, silently.
    pub fn set_column_width(&mut self, col: usize, width: i32) {
        if let (Some(column), Some(header)) =
            (self.columns.get_mut(col), self.header.columns.get_mut(col))
        {
            column.width = width.max(0);
            header.width = width.max(0);
        }
    }

    /// Sets a column's caption, silently.
    pub fn set_column_caption(&mut self, col: usize, caption: impl Into<String>) {
        if let (Some(column), Some(header)) =
            (self.columns.get_mut(col), self.header.columns.get_mut(col))
        {
            column.caption = caption.into();
            header.caption = column.caption.clone();
        }
    }

    /// Sets row `row`'s height. No message.
    pub fn set_row_height(&mut self, row: usize, height: i32) {
        let height = height.max(1);
        match self.row_extra.iter_mut().find(|(r, _)| *r == row) {
            Some((_, extra)) => *extra = height - self.row_height,
            None => self.row_extra.push((row, height - self.row_height)),
        }
    }

    /// Row `row`'s height, after any drag or [`set_row_height`](Self::set_row_height).
    pub fn row_height(&self, row: usize) -> i32 {
        self.row_height_at(row)
    }

    /// Shows the sort arrow on `col`, pointing up when ascending, or hides it.
    pub fn sort_indicator(mut self, sort: Option<(usize, bool)>) -> Self {
        self.header.sort = sort;
        self.sort = sort;
        self
    }

    /// Shows the header sort arrow on a column, silently.
    pub fn set_sort_indicator(&mut self, sort: Option<(usize, bool)>) {
        self.header.sort = sort;
        self.sort = sort;
    }

    /// The column with the sort arrow and whether it points up.
    pub fn sort(&self) -> Option<(usize, bool)> {
        self.sort
    }

    /// The row's top, in cells-content coordinates.
    fn row_top(&self, row: usize) -> i32 {
        if self.row_extra.is_empty() {
            return (row.min(i32::MAX as usize) as i32).saturating_mul(self.row_height);
        }
        let mut top = (row.min(i32::MAX as usize) as i32).saturating_mul(self.row_height);
        for (index, extra) in &self.row_extra {
            if *index < row {
                top = top.saturating_add(*extra);
            }
        }
        top
    }

    fn row_height_at(&self, row: usize) -> i32 {
        let extra = self
            .row_extra
            .iter()
            .find(|(index, _)| *index == row)
            .map_or(0, |(_, extra)| *extra);
        (self.row_height + extra).max(1)
    }

    /// The sum of every row's height.
    fn height_of_all_rows(&self) -> i32 {
        let base = self
            .rows()
            .min(i32::MAX as usize)
            .try_into()
            .unwrap_or(i32::MAX)
            .saturating_mul(self.row_height);
        base.saturating_add(self.row_extra.iter().map(|(_, extra)| *extra).sum::<i32>())
    }

    /// The row whose cells cover `y`, given the scroll position; clamped to the rows.
    fn row_at(&self, y: i32) -> Option<usize> {
        let rows = self.rows();
        if rows == 0 || y < 0 {
            return None;
        }
        if self.row_extra.is_empty() {
            return Some(((y / self.row_height) as usize).min(rows - 1));
        }
        let mut top = 0;
        for row in 0..rows {
            let bottom = top + self.row_height_at(row);
            if y < bottom {
                return Some(row);
            }
            top = bottom;
        }
        Some(rows - 1)
    }

    /// The column whose cells cover `x` in cells-content coordinates.
    fn column_at(&self, x: i32) -> Option<usize> {
        let mut left = 0;
        for (index, column) in self.columns.iter().enumerate() {
            let right = left + column.width;
            if x < right {
                return Some(index);
            }
            left = right;
        }
        self.cols().checked_sub(1)
    }

    fn page_rows(&self, height: i32) -> usize {
        ((height / self.row_height).max(1)) as usize
    }

    /// Where a cell is, in widget coordinates, for the current scroll position.
    fn cell_rect(&self, cells: Rect, row: usize, col: usize) -> Rect {
        let mut left = 0;
        for column in self.columns.iter().take(col) {
            left += column.width;
        }
        let width = self.columns.get(col).map_or(0, |column| column.width);
        Rect::new(
            cells.x + left - self.hscroll.pos(),
            cells.y + self.row_top(row) - self.scroll.pos(),
            width,
            self.row_height_at(row),
        )
    }

    fn clamp_caret(&mut self) {
        let rows = self.rows();
        let cols = self.cols();
        self.caret = self.caret.filter(|(row, col)| *row < rows && *col < cols);
        self.anchor = self.anchor.filter(|(row, col)| *row < rows && *col < cols);
        if self.caret.is_none() {
            self.caret = self.anchor;
        }
        // A grid's current cell is always a cell: start in the top-left one.
        if self.caret.is_none() && rows > 0 && cols > 0 {
            self.caret = Some((0, 0));
            self.anchor = Some((0, 0));
        }
    }

    fn layout(&self, font: Option<&Font>, metrics: &ThemeMetrics) -> Layout {
        self.cached_font.replace(font.cloned());
        self.cached_metrics.set(*metrics);
        let size = self.base.size();
        let bar = metrics.scrollbar_size;
        let inner =
            Rect::from_origin_size(Point::default(), size).inset(metrics.field_border.max(0));
        let inner = Rect::new(inner.x, inner.y, inner.width.max(0), inner.height.max(0));
        let header_h = if self.show_header {
            self.row_height_at(0)
                .max(measure(font, "Ag", TextStyle::default()).height)
        } else {
            0
        };
        let indicator_w = if self.show_indicator {
            self.indicator_width.min(inner.width)
        } else {
            0
        };
        let width = self.header.width();
        let height = self.height_of_all_rows();
        let (mut vbar, mut hbar) = (false, false);
        for _ in 0..2 {
            let w = inner.width - indicator_w - if vbar { bar } else { 0 };
            let h = inner.height - header_h - if hbar { bar } else { 0 };
            hbar = width > w;
            vbar = height > h;
        }
        let client_w = (inner.width - if vbar { bar } else { 0 }).max(0);
        let client_h = (inner.height - if hbar { bar } else { 0 }).max(0);
        Layout {
            header: Rect::new(
                inner.x + indicator_w,
                inner.y,
                (client_w - indicator_w).max(0),
                header_h,
            ),
            corner: Rect::new(inner.x, inner.y, indicator_w, header_h),
            indicator: Rect::new(
                inner.x,
                inner.y + header_h,
                indicator_w,
                (client_h - header_h).max(0),
            ),
            cells: Rect::new(
                inner.x + indicator_w,
                inner.y + header_h,
                (client_w - indicator_w).max(0),
                (client_h - header_h).max(0),
            ),
            vbar: vbar.then(|| {
                Rect::new(
                    inner.x + client_w,
                    inner.y + header_h,
                    bar,
                    client_h - header_h,
                )
            }),
            hbar: hbar.then(|| {
                Rect::new(
                    inner.x + indicator_w,
                    inner.y + client_h,
                    client_w - indicator_w,
                    bar,
                )
            }),
            corner_bar: (vbar && hbar)
                .then(|| Rect::new(inner.x + client_w, inner.y + client_h, bar, bar)),
        }
    }

    /// Updates both scroll ranges for the widget's size.
    fn sync(&mut self, font: Option<&Font>, metrics: &ThemeMetrics) -> Layout {
        let layout = self.layout(font, metrics);
        self.scroll
            .set_range(self.height_of_all_rows(), layout.cells.height);
        self.scroll.line = self.row_height;
        self.hscroll
            .set_range(self.header.width(), layout.cells.width);
        self.hscroll.line = H_LINE;
        self.header.offset = self.hscroll.pos();
        layout
    }

    fn ensure_cell_visible(&mut self, row: usize, col: usize, view: Rect) {
        if view.height > 0 {
            let top = self.row_top(row);
            let bottom = top + self.row_height_at(row);
            if top < self.scroll.pos() {
                self.scroll.set_pos(top);
            } else if bottom > self.scroll.pos() + view.height {
                self.scroll.set_pos(bottom - view.height);
            }
        }
        let mut left = 0;
        for (index, column) in self.columns.iter().enumerate() {
            if index == col {
                let width = column.width.max(0);
                let right = left + width;
                let view_left = self.hscroll.pos();
                let view_right = view_left + view.width;
                if view.width > 0 && width > 0 {
                    let fully_visible = left >= view_left && right <= view_right;
                    let partially_visible = left < view_right && right > view_left;
                    let wider_than_view = width > view.width;
                    let last_column = index + 1 == self.columns.len();
                    // A partially visible cell that is wider than the viewport or is the
                    // last/fill column is already as useful as it can be; Win32 leaves the
                    // horizontal offset alone rather than clipping the columns to its left.
                    if !fully_visible && !(partially_visible && (wider_than_view || last_column)) {
                        if wider_than_view {
                            // A wide cell that is off-screen aligns its left edge, never its
                            // right edge.
                            self.hscroll.set_pos(left);
                        } else if left < view_left {
                            self.hscroll.set_pos(left);
                        } else if right > view_right {
                            // Minimal scroll, never pushing the left edge out of view.
                            self.hscroll.set_pos((right - view.width).min(left));
                        }
                    }
                }
                break;
            }
            left += column.width;
        }
        self.header.offset = self.hscroll.pos();
    }

    fn report_select(&self, cx: &mut EventCx<'_, M>) {
        if let (Some((row, col)), Some(message)) = (self.caret, &self.on_select) {
            cx.emit(message(row, col));
        }
    }

    /// Moves the focused cell, extending the selection when `extend`; sends `on_select`.
    fn move_caret(&mut self, row: usize, col: usize, extend: bool, cx: &mut EventCx<'_, M>) {
        let row = row.min(self.rows().saturating_sub(1));
        let col = col.min(self.cols().saturating_sub(1));
        if self.rows() == 0 || self.cols() == 0 {
            return;
        }
        let before = (self.caret, self.anchor);
        if !extend {
            self.anchor = Some((row, col));
        } else if self.anchor.is_none() {
            self.anchor = self.caret;
        }
        self.caret = Some((row, col));
        let layout = self.sync(cx.font(), &cx.metrics);
        self.ensure_cell_visible(row, col, layout.cells);
        if before != (self.caret, self.anchor) {
            self.report_select(cx);
            cx.request_redraw();
        }
    }

    fn toggle_check(&mut self, row: usize, col: usize, cx: &mut EventCx<'_, M>) {
        let current = self.cells.text(row, col);
        let checked = parse_check(&current);
        let text = if checked {
            cx.strings.property_grid.false_text.as_ref()
        } else {
            cx.strings.property_grid.true_text.as_ref()
        }
        .to_owned();
        self.set_text(row, col, text.clone());
        if let Some(message) = &self.on_edit {
            cx.emit(message(row, col, text));
        }
        cx.request_redraw();
    }

    fn begin_edit(
        &mut self,
        row: usize,
        col: usize,
        initial: Option<&str>,
        cx: &mut EventCx<'_, M>,
    ) {
        let kind = self
            .columns
            .get(col)
            .map_or(GridEdit::None, |c| c.edit.clone());
        match kind {
            GridEdit::None => {}
            GridEdit::Check => {
                if initial.is_none() {
                    self.toggle_check(row, col, cx);
                }
            }
            GridEdit::App => {
                let changed = self.caret != Some((row, col)) || self.anchor != Some((row, col));
                self.caret = Some((row, col));
                self.anchor = Some((row, col));
                if changed {
                    self.report_select(cx);
                }
                let layout = self.layout(cx.font(), &cx.metrics);
                let rect = self
                    .cell_rect(layout.cells, row, col)
                    .translate(cx.widget_origin);
                if let Some(text) = initial {
                    if let Some(message) = &self.on_app_edit_text {
                        cx.emit(message(row, col, rect, text.to_owned()));
                    } else if let Some(message) = &self.on_app_edit {
                        cx.emit(message(row, col, rect));
                    }
                } else if let Some(message) = &self.on_app_edit {
                    cx.emit(message(row, col, rect));
                }
                cx.request_redraw();
            }
            GridEdit::Text | GridEdit::Combo(_) => {
                if self.editing.is_some() {
                    return;
                }
                let original = self.cells.text(row, col).into_owned();
                let choices = match kind {
                    GridEdit::Combo(choices) => choices,
                    _ => Vec::new(),
                };
                self.caret = Some((row, col));
                self.anchor = Some((row, col));
                self.editing = Some(Editing {
                    row,
                    col,
                    original: original.clone(),
                    choices,
                });
                self.editor.set_text(initial.unwrap_or(&original));
                let select_all = initial.is_none();
                <Edit<M> as WidgetImpl<M>>::focus(&mut self.editor, true, select_all, cx);
                cx.request_redraw();
                self.report_select(cx);
            }
        }
    }

    /// Commits the inline edit, sending `on_edit` when the text changed.
    fn commit(&mut self, cx: &mut EventCx<'_, M>) {
        let Some(editing) = self.editing.take() else {
            return;
        };
        <Edit<M> as WidgetImpl<M>>::focus(&mut self.editor, false, false, cx);
        let text = sanitize_cell_text(self.editor.text());
        if text != editing.original {
            if let Cells::Owned(rows) = &mut self.cells
                && let Some(cells) = rows.get_mut(editing.row)
            {
                if cells.len() <= editing.col {
                    cells.resize(editing.col + 1, String::new());
                }
                cells[editing.col] = text.clone();
            }
            if let Some(message) = &self.on_edit {
                cx.emit(message(editing.row, editing.col, text));
            }
        }
        cx.request_redraw();
    }

    /// Cancels the inline edit.
    fn cancel_edit(&mut self, cx: &mut EventCx<'_, M>) {
        if self.editing.take().is_some() {
            <Edit<M> as WidgetImpl<M>>::focus(&mut self.editor, false, false, cx);
            cx.request_redraw();
        }
    }

    /// Opens a combo column's list under the editor.
    fn open_choices(&mut self, cx: &mut EventCx<'_, M>) {
        let Some(editing) = &self.editing else {
            return;
        };
        if editing.choices.is_empty() {
            return;
        }
        let mut menu = Menu::new();
        for (index, choice) in editing.choices.iter().enumerate() {
            menu = menu.item(MenuItem::new(choice.clone()).command(index as u64));
        }
        let rect = self.editor_rect.get();
        cx.popup_widget_menu(menu, rect, Placement::Below);
    }

    /// The marker in an indicator cell, if any.
    fn row_marker(&self, row: usize) -> Option<Marker> {
        if self.editing.as_ref().is_some_and(|e| e.row == row) {
            Some(Marker::Editing)
        } else if self.insert_row == Some(row) {
            Some(Marker::Insert)
        } else if self.caret.is_some_and(|(r, _)| r == row) {
            Some(Marker::Current)
        } else {
            None
        }
    }

    fn emit_append_row(&mut self, cx: &mut EventCx<'_, M>) -> bool {
        if let Some(make) = &self.on_append_row {
            let message = make();
            cx.emit(message);
            true
        } else {
            false
        }
    }

    fn column_read_only(&self, col: usize) -> bool {
        matches!(
            self.columns.get(col).map(|column| &column.edit),
            Some(GridEdit::None)
        )
    }

    fn has_editable_columns(&self) -> bool {
        self.columns
            .iter()
            .any(|column| !matches!(column.edit, GridEdit::None))
    }

    fn next_entry_cell(&self, row: usize, col: usize) -> Option<(usize, usize)> {
        let cols = self.cols();
        for r in row..self.rows() {
            let start = if r == row { col + 1 } else { 0 };
            for c in start..cols {
                if !self.column_read_only(c) {
                    return Some((r, c));
                }
            }
        }
        None
    }

    fn previous_entry_cell(&self, row: usize, col: usize) -> Option<(usize, usize)> {
        if row >= self.rows() || self.cols() == 0 {
            return None;
        }
        for r in (0..=row).rev() {
            let end = if r == row { col } else { self.cols() };
            for c in (0..end).rev() {
                if !self.column_read_only(c) {
                    return Some((r, c));
                }
            }
        }
        None
    }

    /// Moves to the next editable cell with Tab / Shift+Tab in entry mode, asking the
    /// app for a new row when Tab leaves the last editable cell.
    fn entry_tab(&mut self, shift: bool, cx: &mut EventCx<'_, M>) {
        if self.rows() == 0 || self.cols() == 0 || !self.has_editable_columns() {
            return;
        }
        let (row, col) = self.caret.unwrap_or((0, 0));
        if !shift {
            if let Some((row, col)) = self.next_entry_cell(row, col) {
                self.move_caret(row, col, false, cx);
            } else {
                self.emit_append_row(cx);
            }
        } else if let Some((row, col)) = self.previous_entry_cell(row, col) {
            self.move_caret(row, col, false, cx);
        }
    }
}

impl<M: 'static> Default for Grid<M> {
    fn default() -> Self {
        Self::new()
    }
}

/// A grid cell is a single line: tabs and line breaks never enter its text.
fn sanitize_cell_text(text: &str) -> String {
    text.chars()
        .filter_map(|ch| match ch {
            '\t' => Some(' '),
            '\r' | '\n' => None,
            other => Some(other),
        })
        .collect()
}

/// Whether a check cell's text counts as checked.
fn parse_check(text: &str) -> bool {
    matches!(
        text.trim().to_ascii_lowercase().as_str(),
        "true" | "yes" | "y" | "1" | "on" | "checked"
    )
}

impl<M: 'static> WidgetImpl<M> for Grid<M> {
    fn base(&self) -> &Base {
        &self.base
    }

    fn base_mut(&mut self) -> &mut Base {
        &mut self.base
    }

    fn accessible(&self) -> Accessible {
        Accessible {
            role: Role::Table,
            name: String::new(),
            value: self
                .caret
                .map(|(row, col)| self.cells.text(row, col).into_owned()),
            checked: None,
            description: None,
        }
    }

    fn accessible_children(&self, cx: &AccessibilityCx<'_>) -> Vec<AccessibleChild> {
        let layout = self.layout(cx.font, cx.metrics);
        let rows = self.rows();
        let cols = self.cols();
        let mut out = Vec::new();
        if rows == 0 || cols == 0 || layout.cells.width <= 0 || layout.cells.height <= 0 {
            return out;
        }
        let selection = self.selection();
        let in_selection = |row: usize, col: usize| {
            selection.is_some_and(|((r0, c0), (r1, c1))| {
                let (row_ok, col_ok) = if self.row_select {
                    (row >= r0 && row <= r1, true)
                } else {
                    (row >= r0 && row <= r1, col >= c0 && col <= c1)
                };
                row_ok && col_ok
            })
        };
        let start = self.row_at(self.scroll.pos()).unwrap_or(0);
        let mut count = 0usize;
        for row in start..rows {
            let top = self.row_top(row);
            let height = self.row_height_at(row);
            let y = layout.cells.y + top - self.scroll.pos();
            if y >= layout.cells.bottom() || y + height <= layout.cells.y {
                if y >= layout.cells.bottom() {
                    break;
                }
                continue;
            }
            for col in 0..cols {
                let bounds = self.cell_rect(layout.cells, row, col);
                if bounds.right() <= layout.cells.x || bounds.x >= layout.cells.right() {
                    continue;
                }
                out.push(AccessibleChild {
                    role: Role::Cell,
                    name: self.cells.text(row, col).into_owned(),
                    value: None,
                    checked: None,
                    selected: Some(in_selection(row, col)),
                    expanded: None,
                    disabled: false,
                    bounds,
                    id: ((row as u64) << 32) | col as u64,
                });
                count += 1;
                if count >= 1000 {
                    return out;
                }
            }
        }
        out
    }

    fn a11y_click(&mut self, id: u64, cx: &mut EventCx<'_, M>) -> bool {
        let row = (id >> 32) as usize;
        let col = (id & 0xffff_ffff) as usize;
        if row >= self.rows() || col >= self.cols() {
            return false;
        }
        self.move_caret(row, col, false, cx);
        true
    }

    fn a11y_scroll_into_view(&mut self, id: u64) -> bool {
        let row = (id >> 32) as usize;
        let col = (id & 0xffff_ffff) as usize;
        if row >= self.rows() || col >= self.cols() {
            return false;
        }
        let metrics = crate::theme::ThemeMetrics::default();
        let layout = self.layout(None, &metrics);
        self.ensure_cell_visible(row, col, layout.cells);
        true
    }

    fn commit_pending_edit(&mut self, cx: &mut EventCx<'_, M>) -> bool {
        if self.editing.is_some() {
            self.commit(cx);
        }
        true
    }

    fn edit_action_enabled(&self, action: EditAction, clipboard: bool) -> bool {
        self.editing.is_some()
            && <Edit<M> as WidgetImpl<M>>::edit_action_enabled(&self.editor, action, clipboard)
    }

    fn edit_action(&mut self, action: EditAction, cx: &mut EventCx<'_, M>) -> bool {
        if self.editing.is_none() {
            return false;
        }
        let handled = <Edit<M> as WidgetImpl<M>>::edit_action(&mut self.editor, action, cx);
        if handled {
            cx.request_redraw();
        }
        handled
    }

    fn focusable(&self) -> bool {
        true
    }

    fn hint_at(
        &self,
        point: Point,
        font: Option<&crate::text::Font>,
        _style: crate::text::TextStyle,
        metrics: &crate::theme::ThemeMetrics,
        _command_bar: crate::command_bar::CommandBarStyle,
    ) -> Option<&str> {
        let layout = self.layout(font, metrics);
        if let Some((row, col)) = self.cell_at_point(&layout, point)
            && let Some(hint) = self.hints.get(&(row, col))
            && !hint.is_empty()
        {
            return Some(hint.as_str());
        }
        (!self.base.hint.is_empty()).then_some(self.base.hint.as_str())
    }

    fn tooltip_part_at(
        &self,
        point: Point,
        font: Option<&crate::text::Font>,
        _style: crate::text::TextStyle,
        metrics: &crate::theme::ThemeMetrics,
        _command_bar: crate::command_bar::CommandBarStyle,
    ) -> Option<Rect> {
        let layout = self.layout(font, metrics);
        let (row, col) = self.cell_at_point(&layout, point)?;
        Some(self.cell_rect(layout.cells, row, col))
    }

    fn wants(&self) -> Wants {
        Wants {
            keys_first: false,
            arrows: true,
            chars: true,
            all_keys: self.editing.is_some(),
            enter: false,
            tabs: self.entry_mode,
        }
    }

    fn takes_tab(&self, shift: bool) -> bool {
        if !self.entry_mode {
            return self.wants().tabs && !shift;
        }
        if self.rows() == 0 || self.cols() == 0 || !self.has_editable_columns() {
            return false;
        }
        if shift {
            let (row, col) = self.caret.unwrap_or((0, 0));
            self.previous_entry_cell(row, col).is_some()
        } else {
            true
        }
    }

    fn has_caret(&self) -> bool {
        self.editing.is_some()
    }

    fn caret(&self) -> Option<Rect> {
        self.editing.as_ref()?;
        let cell = self.editor_rect.get();
        <Edit<M> as WidgetImpl<M>>::caret(&self.editor).map(|caret| caret.translate(cell.origin()))
    }

    fn context_menu_point(
        &self,
        font: Option<&Font>,
        _style: TextStyle,
        metrics: &ThemeMetrics,
    ) -> Option<Point> {
        let (row, col) = self.caret?;
        let layout = self.layout(font, metrics);
        let cell = self.cell_rect(layout.cells, row, col);
        let visible = Rect::new(
            cell.x.max(layout.cells.x),
            cell.y.max(layout.cells.y),
            (cell.right().min(layout.cells.right()) - cell.x.max(layout.cells.x)).max(0),
            (cell.bottom().min(layout.cells.bottom()) - cell.y.max(layout.cells.y)).max(0),
        );
        (!visible.is_empty()).then(|| {
            Point::new(
                visible.x + visible.width / 2,
                visible.y + visible.height / 2,
            )
        })
    }

    fn context_menu(&mut self, at: Point, cx: &mut EventCx<'_, M>) -> bool {
        let Some((row, col)) = self.hit_test(at, cx.font(), &cx.metrics) else {
            return false;
        };
        let Some(message) = &self.on_context_menu else {
            return false;
        };
        let message = message(row, col, at);
        cx.emit(message);
        true
    }

    fn cursor(&self, point: Point) -> Cursor {
        let layout = self.layout(None, &ThemeMetrics::default());
        if self.show_header && (self.header_mouse || layout.header.contains(point)) {
            let local = point - layout.header.origin();
            return self.header.cursor(local);
        }
        if self.show_indicator
            && self.rows_resizable
            && point.x >= layout.indicator.x
            && point.x <= layout.indicator.right()
        {
            let y = self.scroll.pos() + point.y - layout.indicator.y;
            if let Some(row) = self.row_at(y) {
                let top = self.row_top(row);
                let bottom = top + self.row_height_at(row);
                if (y - top).abs() <= DIVIDER || (y - bottom).abs() <= DIVIDER {
                    return Cursor::ResizeVertical;
                }
            }
        }
        Cursor::Arrow
    }

    fn paint(&self, cx: &mut PaintCx<'_>) {
        let s = cx.scheme;
        let metrics = *cx.metrics();
        let font = cx.text.font;
        let style = cx.ui_style();
        let rect = cx.rect;
        let line_height = measure(font, "Ag", style).height.max(1);
        if !cx.nine_slice_named("ListView.Field.Normal", rect) {
            cx.list().fill_rect(rect, s.window);
            cx.edge(rect, Edge::Sunken);
        }
        let layout = self.layout(font, &metrics);
        let origin = rect.origin();
        let cells = layout.cells.translate(origin);
        let indicator = layout.indicator.translate(origin);
        let header = layout.header.translate(origin);
        let corner = layout.corner.translate(origin);
        let show_selection = self.focused || !self.hide_selection;
        let (sel_back, sel_text) = if self.focused {
            (s.highlight, s.highlight_text)
        } else {
            (s.button_face, s.button_text)
        };
        let sel_text = cx.text_color_named("ListView.Item.Selected", sel_text);
        let selection = self.selection();
        let in_selection = |row: usize, col: usize| {
            show_selection
                && selection.is_some_and(|((r1, c1), (r2, c2))| {
                    if self.row_select {
                        row >= r1 && row <= r2
                    } else {
                        row >= r1 && row <= r2 && col >= c1 && col <= c2
                    }
                })
        };
        let text_color = if self.base.enabled {
            s.window_text
        } else {
            s.gray_text
        };

        // The cells.
        cx.list().push_clip(cells);
        cx.list().fill_rect(cells, s.window);
        let top_row = self.row_at(self.scroll.pos());
        let mut y = top_row.map_or(0, |row| self.row_top(row)) - self.scroll.pos() + cells.y;
        let first = top_row.unwrap_or(0);
        let x0 = cells.x - self.hscroll.pos();
        let mut left = 0;
        let mut indices = Vec::with_capacity(self.cols());
        for column in &self.columns {
            indices.push((left, column.width));
            left += column.width;
        }
        for row in first..self.rows() {
            let row_h = self.row_height_at(row);
            if y >= cells.bottom() {
                break;
            }
            if y + row_h > cells.y {
                for (col, (left, width)) in indices.iter().enumerate() {
                    let cell = Rect::new(x0 + left, y, *width, row_h);
                    if cell.right() <= cells.x || cell.x >= cells.right() {
                        continue;
                    }
                    if in_selection(row, col) {
                        cx.list().fill_rect(
                            Rect::new(
                                cell.x.max(cells.x),
                                cell.y,
                                (cell.right().min(cells.right()) - cell.x.max(cells.x)).max(0),
                                cell.height,
                            ),
                            sel_back,
                        );
                    }
                    let edit = &self.columns[col].edit;
                    let detail = self.row_details.get(row).copied().unwrap_or_default();
                    let expander = if col == 0 { detail.expander } else { None };
                    let shift = if col == 0 { detail.indent.max(0) } else { 0 };
                    let mut bounds = Rect::new(
                        cell.x + CELL_PADDING + shift,
                        cell.y,
                        (cell.width - 2 * CELL_PADDING - shift).max(0),
                        row_h,
                    );
                    if let Some(expanded) = expander {
                        let box_rect = Rect::new(
                            cell.x + CELL_PADDING + shift - EXPANDER_STEP,
                            cell.y + (row_h - 9) / 2,
                            9,
                            9,
                        );
                        if cells.contains(box_rect.origin()) {
                            paint_expander(cx, box_rect, expanded);
                        }
                    }
                    if let Some(image) = self.images.get(&(row, col)) {
                        let image_width = image.width() as i32;
                        let image_height = image.height() as i32;
                        let image_rect = Rect::new(
                            bounds.x,
                            cell.y + (row_h - image_height) / 2,
                            image_width,
                            image_height,
                        );
                        cx.list().push_clip(cell);
                        cx.image(image_rect, image);
                        cx.list().pop_clip();
                        let advance = (image_width + IMAGE_GAP).min(bounds.width);
                        bounds.x += advance;
                        bounds.width = (bounds.width - advance).max(0);
                    }
                    let color = if in_selection(row, col) {
                        sel_text
                    } else if !self.base.enabled {
                        text_color
                    } else {
                        self.colors
                            .get(&(row, col))
                            .map_or(text_color, |color| color.resolve(s))
                    };
                    let text = self.cells.text(row, col);
                    if matches!(edit, GridEdit::Check) {
                        let checked = parse_check(&text);
                        let box_rect = Rect::new(bounds.x, cell.y + (row_h - 13) / 2, 13, 13);
                        if cells.contains(box_rect.origin()) {
                            paint_check(cx, box_rect, checked, color, s.window);
                        }
                        continue;
                    }
                    let app_edit = matches!(edit, GridEdit::App);
                    if app_edit {
                        let reserved = DROP_BUTTON_WIDTH.min(bounds.width);
                        bounds.width = (bounds.width - reserved).max(0);
                    }
                    let text = ellipsize(font, &text, bounds.width, style);
                    let width = cx.measure(&text, style).width;
                    let x = match self.columns[col].alignment {
                        Alignment::Left => bounds.x,
                        Alignment::Center => bounds.x + (bounds.width - width) / 2,
                        Alignment::Right => bounds.right() - width,
                    };
                    cx.list().push_clip(cell);
                    cx.text(
                        Point::new(x, cell.y + (row_h - line_height) / 2),
                        &text,
                        color,
                        style,
                        None,
                    );
                    cx.list().pop_clip();
                    if app_edit
                        && ((self.focused && self.caret == Some((row, col)))
                            || self.hovered_cell == Some((row, col)))
                    {
                        paint_drop_button(cx, drop_button_rect(cell));
                    }
                }
            }
            y += row_h;
        }
        // The 1 px silver lines, over the selection as VCL draws them.
        let mut x = x0;
        for column in &self.columns {
            x += column.width;
            if x > cells.x && x < cells.right() {
                cx.list()
                    .fill_rect(Rect::new(x - 1, cells.y, 1, cells.height), s.button_face);
            }
        }
        let mut line_y =
            top_row.map_or(cells.y, |row| self.row_top(row)) - self.scroll.pos() + cells.y;
        for row in first..self.rows() {
            if line_y >= cells.bottom() {
                break;
            }
            if line_y >= cells.y {
                cx.list()
                    .fill_rect(Rect::new(cells.x, line_y, cells.width, 1), s.button_face);
            }
            line_y += self.row_height_at(row);
        }
        cx.list().pop_clip();

        // The fixed header row (the data columns) and the top-left corner.
        if self.show_header {
            cx.list().fill_rect(corner, s.button_face);
            if !cx.nine_slice_named("Header.Item.Normal", corner) {
                crate::frame::paint_button_edge(cx.list(), corner, false, s);
            }
            // Continue the header face over the top of the vertical scrollbar so there is
            // no blank white cell above it; the scrollbar itself still starts below the
            // header, leaving its hit rect and layout untouched.
            let paint_header = Rect::new(
                header.x,
                header.y,
                header.width + layout.vbar.map_or(0, |bar| bar.width),
                header.height,
            );
            self.header.paint(cx, paint_header);
            // The themed sort arrows are header parts; Classic has no parts, so draw the
            // measured 7×4 triangle itself.
            if let Some((col, ascending)) = self.header.sort {
                let part = if ascending {
                    "Header.SortArrow.Up"
                } else {
                    "Header.SortArrow.Down"
                };
                if cx.part_named(part).is_none() {
                    let mut left = header.x - self.header.offset;
                    for (index, column) in self.columns.iter().enumerate() {
                        if index == col {
                            let right = left + column.width;
                            let glyph = if ascending {
                                crate::scroll::UP
                            } else {
                                crate::scroll::DOWN
                            };
                            let point = Point::new(
                                right - metrics.header_text_right - 7,
                                header.y + (header.height - 4) / 2,
                            );
                            cx.list().push_clip(header);
                            cx.list().pattern(point, &glyph, s.button_text);
                            cx.list().pop_clip();
                            break;
                        }
                        left += column.width;
                    }
                }
            }
        }
        // The fixed indicator column: raised cells with the DB markers.
        if self.show_indicator {
            let mut row_y = indicator.y + self.row_top(first) - self.scroll.pos();
            for row in first..self.rows() {
                let row_h = self.row_height_at(row);
                let cell = Rect::new(indicator.x, row_y, indicator.width, row_h);
                if cell.y >= indicator.bottom() {
                    break;
                }
                if cell.bottom() > indicator.y {
                    paint_fixed_cell(cx, cell);
                    if let Some(marker) = self.row_marker(row) {
                        paint_marker(cx, cell, marker, s.button_text);
                    }
                }
                row_y += row_h;
            }
        }

        // The inline editor, over the cell.
        let saved_rect = cx.rect;
        if let Some(editing) = &self.editing {
            let cell = self.cell_rect(layout.cells.translate(origin), editing.row, editing.col);
            self.editor_rect.set(cell);
            let choices_empty = match self.columns.get(editing.col).map(|c| &c.edit) {
                Some(GridEdit::Combo(choices)) => choices.is_empty(),
                _ => true,
            };
            cx.list().push_clip(cells);
            cx.list().fill_rect(cell, s.window);
            cx.rect = cell;
            <Edit<M> as WidgetImpl<M>>::paint(&self.editor, cx);
            if !choices_empty {
                paint_drop_button(cx, drop_button_rect(cell));
            }
            cx.list().pop_clip();
        }
        cx.rect = saved_rect;

        // The scroll bars and their corner.
        if let Some(bar) = layout.vbar {
            let mut scroll = self.scroll;
            scroll.set_range(self.height_of_all_rows(), layout.cells.height);
            scroll.enabled = self.base.enabled;
            scroll.paint(cx, bar.translate(origin));
        }
        if let Some(bar) = layout.hbar {
            let mut scroll = self.hscroll;
            scroll.set_range(self.header.width(), layout.cells.width);
            scroll.enabled = self.base.enabled;
            scroll.paint(cx, bar.translate(origin));
        }
        if let Some(corner_bar) = layout.corner_bar {
            let corner = corner_bar.translate(origin);
            cx.list().fill_rect(corner, s.button_face);
            crate::frame::paint_scroll_corner_grip(cx, corner);
        }

        // The focused cell's dotted rectangle.
        if self.focused
            && self.editing.is_none()
            && let Some((row, col)) = self.caret
            && self.rows() > 0
        {
            let y = self.row_top(row) - self.scroll.pos() + cells.y;
            let left = indices.get(col).map_or(0, |(left, _)| *left);
            let width = indices.get(col).map_or(0, |(_, width)| *width);
            let cell = Rect::new(
                cells.x + left - self.hscroll.pos(),
                y,
                width,
                self.row_height_at(row),
            );
            let visible = Rect::new(
                cell.x.max(cells.x + 1),
                cell.y.max(cells.y + 1),
                (cell.right().min(cells.right() - 1) - cell.x.max(cells.x + 1)).max(0),
                (cell.bottom().min(cells.bottom() - 1) - cell.y.max(cells.y + 1)).max(0),
            );
            let background = if in_selection(row, col) {
                sel_back
            } else {
                s.window
            };
            cx.focus_rect_over(visible, background);
        }
    }

    fn pointer(&mut self, event: PointerEvent, cx: &mut EventCx<'_, M>) {
        let font = cx.font();
        let metrics = cx.metrics;
        let layout = self.sync(font, &metrics);
        let down = event.kind == PointerKind::Down;
        let hovered = if event.kind == PointerKind::Leave {
            None
        } else {
            self.cell_at_point(&layout, event.position)
        };
        if hovered != self.hovered_cell {
            self.hovered_cell = hovered;
            cx.request_redraw();
        }

        for (bar, vertical) in [(layout.vbar, true), (layout.hbar, false)] {
            let Some(bar) = bar else { continue };
            let scroll = if vertical {
                &mut self.scroll
            } else {
                &mut self.hscroll
            };
            if scroll.is_pressed() || (down && bar.contains(event.position)) {
                if scroll.pointer(bar, event, cx) {
                    self.header.offset = self.hscroll.pos();
                    cx.request_redraw();
                }
                return;
            }
        }

        // The inline editor takes the pointer: clicking inside moves its caret, and a combo
        // column's drop button opens the list.
        if let Some((row, col)) = self.editing() {
            let cell = self.cell_rect(layout.cells, row, col);
            self.editor_rect.set(cell);
            let combo = matches!(
                self.columns.get(col).map(|column| &column.edit),
                Some(GridEdit::Combo(choices)) if !choices.is_empty()
            );
            if down
                && combo
                && cell.contains(event.position)
                && event.position.x >= cell.right() - 17
            {
                self.open_choices(cx);
                return;
            }
            if cell.contains(event.position) || !down {
                let mut local = event;
                local.position = event.position - cell.origin();
                <Edit<M> as WidgetImpl<M>>::pointer(&mut self.editor, local, cx);
                if cell.contains(event.position) {
                    cx.request_redraw();
                    return;
                }
            }
        }

        // The fixed header row: clicks sort, divider drags resize columns.
        if self.show_header
            && (self.header_mouse || (down && layout.header.contains(event.position)))
        {
            if down {
                self.commit(cx);
            }
            self.header_mouse = event.kind != PointerKind::Up;
            let mut local = event;
            local.position = event.position - layout.header.origin();
            let hovered = self.header.hovered;
            let action = self.header.pointer(local, layout.header.height);
            if hovered != self.header.hovered {
                cx.request_redraw();
            }
            cx.request_redraw();
            if let Some(HeaderAction::Click(col)) = action
                && let Some(message) = &self.on_header_click
            {
                cx.emit(message(col));
            }
            if let Some(HeaderAction::Resize(col)) = action {
                let width = self.header.columns[col].width;
                if let Some(column) = self.columns.get_mut(col) {
                    column.width = width;
                }
                self.sync(font, &metrics);
            }
            if let Some(HeaderAction::ResizeEnd(col)) = action {
                let width = self.columns.get(col).map_or(0, GridColumn::width);
                if let Some(message) = &self.on_column_resized {
                    cx.emit(message(col, width));
                }
            }
            if let Some(HeaderAction::AutoSize(col)) = action
                && let Some(message) = &self.on_column_autosize
            {
                cx.emit(message(col));
            }
            return;
        }

        // Dragging the divider after a row resizes the row above it.
        if let Some((row, start_y, start_height)) = self.row_resize {
            match event.kind {
                PointerKind::Move => {
                    let local = event.position.y - layout.indicator.y;
                    let height = (start_height + local - start_y).max(8);
                    self.set_row_height(row, height);
                    self.sync(font, &metrics);
                    cx.request_redraw();
                }
                PointerKind::Up => {
                    self.row_resize = None;
                }
                _ => {}
            }
            return;
        }

        if down && self.show_indicator && layout.indicator.contains(event.position) {
            // Near a divider, start a row resize; on a cell, select the row.
            let y = self.scroll.pos() + event.position.y - layout.indicator.y;
            let row = self.row_at(y);
            if let Some(row) = row {
                let top = self.row_top(row);
                let bottom = top + self.row_height_at(row);
                if self.rows_resizable
                    && ((y - bottom).abs() <= DIVIDER || (y - top).abs() <= DIVIDER)
                {
                    let (index, at) = if (y - bottom).abs() <= DIVIDER {
                        (row, bottom)
                    } else {
                        (row.saturating_sub(1), top)
                    };
                    if index < self.rows() {
                        self.row_resize =
                            Some((index, at - self.scroll.pos(), self.row_height_at(index)));
                        return;
                    }
                }
                if self.editing.is_some() {
                    self.commit(cx);
                }
                let col = self.caret.map_or(0, |(_, col)| col);
                self.move_caret(row, col, event.shift, cx);
            }
            return;
        }

        if down && layout.cells.contains(event.position) {
            if self.editing.is_some() {
                self.commit(cx);
            }
            let y = self.scroll.pos() + event.position.y - layout.cells.y;
            let x = self.hscroll.pos() + event.position.x - layout.cells.x;
            if let (Some(row), Some(col)) = (self.row_at(y), self.column_at(x)) {
                if col == 0
                    && let Some(detail) = self.row_details.get(row).copied()
                    && detail.expander.is_some()
                {
                    let cell = self.cell_rect(layout.cells, row, 0);
                    let box_rect = Rect::new(
                        cell.x + CELL_PADDING + detail.indent.max(0) - EXPANDER_STEP,
                        cell.y + (cell.height - 9) / 2,
                        9,
                        9,
                    );
                    if box_rect.contains(event.position) {
                        self.move_caret(row, col, event.shift, cx);
                        if let Some(message) = &self.on_expander {
                            cx.emit(message(row));
                        }
                        cx.request_redraw();
                        return;
                    }
                }
                let app_edit = matches!(
                    self.columns.get(col).map(|column| &column.edit),
                    Some(GridEdit::App)
                );
                if app_edit {
                    let cell = self.cell_rect(layout.cells, row, col);
                    if drop_button_rect(cell).contains(event.position) {
                        self.move_caret(row, col, event.shift, cx);
                        self.begin_edit(row, col, None, cx);
                        cx.request_redraw();
                        return;
                    }
                }
                if event.clicks == 2 {
                    self.move_caret(row, col, event.shift, cx);
                    self.begin_edit(row, col, None, cx);
                    if let Some(message) = &self.on_activate {
                        cx.emit(message(row, col));
                    }
                } else {
                    self.move_caret(row, col, event.shift, cx);
                }
                self.dragging = true;
                self.anchor = Some((row, col));
            }
            cx.request_redraw();
            return;
        }

        match event.kind {
            PointerKind::Move if self.dragging => {
                let y = (self.scroll.pos() + event.position.y - layout.cells.y).max(0);
                let x = (self.hscroll.pos() + event.position.x - layout.cells.x).max(0);
                if let (Some(row), Some(col)) = (self.row_at(y), self.column_at(x))
                    && self.caret != Some((row, col))
                {
                    self.caret = Some((row, col));
                    let view = self.layout(font, &metrics).cells;
                    self.ensure_cell_visible(row, col, view);
                    self.report_select(cx);
                    cx.request_redraw();
                }
            }
            PointerKind::Up => self.dragging = false,
            _ => {}
        }
    }

    fn key(&mut self, event: &KeyEvent, cx: &mut EventCx<'_, M>) -> bool {
        if !event.pressed
            || (event.modifiers.alt
                && event.key != Key::Down
                && !(self.entry_mode && event.key == Key::Up))
        {
            return false;
        }
        let metrics = cx.metrics;
        let font = cx.font();
        let layout = self.sync(font, &metrics);
        let m = event.modifiers;
        let page = self.page_rows(layout.cells.height);
        let last_row = self.rows().saturating_sub(1);
        let last_col = self.cols().saturating_sub(1);
        let (row, col) = self.caret.unwrap_or((0, 0));

        if self.editing.is_some() {
            if m.alt && event.key == Key::Down {
                if self.entry_mode {
                    self.commit(cx);
                    if let Some(make) = &self.on_move_row {
                        let message = make(1);
                        cx.emit(message);
                    }
                    return true;
                }
                self.open_choices(cx);
                return true;
            }
            if self.entry_mode && m.alt && event.key == Key::Up {
                self.commit(cx);
                if let Some(make) = &self.on_move_row {
                    let message = make(-1);
                    cx.emit(message);
                }
                return true;
            }
            if m.command() && event.key == Key::Char('a') {
                self.editor.select_all();
                cx.request_redraw();
                return true;
            }
            match event.key {
                Key::Tab if self.entry_mode && !m.ctrl && !m.alt && !m.logo => {
                    self.commit(cx);
                    self.entry_tab(m.shift, cx);
                    return true;
                }
                Key::Enter => {
                    self.commit(cx);
                    if self.entry_mode {
                        let (row, col) = self.caret.unwrap_or((row, col));
                        if row < last_row {
                            self.move_caret(row + 1, col, false, cx);
                        }
                    }
                    return true;
                }
                Key::Escape => {
                    self.cancel_edit(cx);
                    return true;
                }
                Key::Up | Key::Down | Key::PageUp | Key::PageDown if !m.alt => {
                    let at_last = event.key == Key::Down && row >= last_row;
                    self.commit(cx);
                    if self.entry_mode && at_last && !m.shift && self.emit_append_row(cx) {
                        return true;
                    }
                    let target = match event.key {
                        Key::Up => row.saturating_sub(1),
                        Key::Down => (row + 1).min(last_row),
                        Key::PageUp => row.saturating_sub(page),
                        _ => (row + page).min(last_row),
                    };
                    self.move_caret(target, col, m.shift, cx);
                    return true;
                }
                _ => {}
            }
            let handled = <Edit<M> as WidgetImpl<M>>::key(&mut self.editor, event, cx);
            if handled {
                cx.request_redraw();
            }
            return handled;
        }

        if self.entry_mode {
            if event.key == Key::Tab && !m.ctrl && !m.alt && !m.logo {
                self.entry_tab(m.shift, cx);
                return true;
            }
            if event.key == Key::Escape && !m.ctrl && !m.alt && !m.logo {
                if let Some(make) = &self.on_escape {
                    let (row, col) = self.caret.unwrap_or((0, 0));
                    let message = make(row, col);
                    cx.emit(message);
                    return true;
                }
                return false;
            }
            if m.alt
                && !m.ctrl
                && !m.logo
                && matches!(event.key, Key::Up | Key::Down)
                && let Some(make) = &self.on_move_row
            {
                let delta = if event.key == Key::Up { -1 } else { 1 };
                let message = make(delta);
                cx.emit(message);
                return true;
            }
            if m.command()
                && event.key == Key::Char('d')
                && let Some(make) = &self.on_duplicate_row
            {
                let message = make();
                cx.emit(message);
                return true;
            }
            if event.key == Key::Insert
                && !m.ctrl
                && !m.alt
                && !m.logo
                && let Some(make) = &self.on_insert_row
            {
                let message = make();
                cx.emit(message);
                return true;
            }
            if event.key == Key::Down && !m.shift && !m.alt && !m.ctrl && !m.logo {
                let at_last =
                    self.rows() == 0 || self.caret.is_none_or(|(r, _)| r + 1 >= self.rows());
                if at_last && self.emit_append_row(cx) {
                    return true;
                }
            }
        }

        if self.rows() == 0 || self.cols() == 0 {
            return false;
        }
        if m.alt && event.key == Key::Down {
            if matches!(self.columns.get(col).map(|c| &c.edit), Some(GridEdit::App)) {
                self.begin_edit(row, col, None, cx);
                return true;
            }
            return false;
        }
        let target = match event.key {
            Key::Left if !m.alt => Some((row, col.saturating_sub(1))),
            Key::Right if !m.alt => Some((row, (col + 1).min(last_col))),
            Key::Up if !m.alt => Some((row.saturating_sub(1), col)),
            Key::Down if !m.alt => Some(((row + 1).min(last_row), col)),
            Key::Home if m.command() => Some((0, 0)),
            Key::Home => Some((row, 0)),
            Key::End if m.command() => Some((last_row, last_col)),
            Key::End => Some((row, last_col)),
            Key::PageUp => Some((row.saturating_sub(page), col)),
            Key::PageDown => Some(((row + page).min(last_row), col)),
            Key::Enter | Key::F(2) => {
                let kind = self.columns.get(col).map(|c| c.edit.clone());
                if matches!(kind, Some(GridEdit::Check)) {
                    self.toggle_check(row, col, cx);
                } else {
                    self.begin_edit(row, col, None, cx);
                }
                return true;
            }
            Key::Space
                if matches!(
                    self.columns.get(col).map(|c| &c.edit),
                    Some(GridEdit::Check)
                ) =>
            {
                self.toggle_check(row, col, cx);
                return true;
            }
            _ => None,
        };
        match target {
            Some((row, col)) => {
                self.move_caret(row, col, event.modifiers.shift, cx);
                true
            }
            None => false,
        }
    }

    fn text(&mut self, text: &str, cx: &mut EventCx<'_, M>) {
        if self.editing.is_some() {
            <Edit<M> as WidgetImpl<M>>::text(&mut self.editor, text, cx);
            cx.request_redraw();
            return;
        }
        let Some((row, col)) = self.caret else {
            return;
        };
        if self.rows() == 0 || self.cols() == 0 {
            return;
        }
        self.begin_edit(row, col, Some(text), cx);
    }

    fn preedit(&mut self, text: &str, cx: &mut EventCx<'_, M>) {
        if self.editing.is_some() {
            <Edit<M> as WidgetImpl<M>>::preedit(&mut self.editor, text, cx);
            cx.request_redraw();
        }
    }

    fn paste(&mut self, text: &str, cx: &mut EventCx<'_, M>) {
        if self.editing.is_some() {
            <Edit<M> as WidgetImpl<M>>::paste(&mut self.editor, text, cx);
            cx.request_redraw();
        }
    }

    fn menu_command(&mut self, command: u64, cx: &mut EventCx<'_, M>) {
        let Some(editing) = &self.editing else {
            return;
        };
        if let Some(choice) = editing.choices.get(command as usize) {
            self.editor.set_text(choice);
            cx.request_redraw();
        }
    }

    fn focus(&mut self, focused: bool, select: bool, cx: &mut EventCx<'_, M>) {
        self.focused = focused;
        if !focused {
            self.commit(cx);
        } else if select && let Some((row, col)) = self.caret {
            let layout = self.sync(cx.font(), &cx.metrics);
            self.ensure_cell_visible(row, col, layout.cells);
        }
        cx.request_redraw();
    }

    fn timer(&mut self, cx: &mut EventCx<'_, M>) {
        let metrics = cx.metrics;
        let layout = self.sync(cx.font(), &metrics);
        for (bar, vertical) in [(layout.vbar, true), (layout.hbar, false)] {
            let Some(bar) = bar else { continue };
            let scroll = if vertical {
                &mut self.scroll
            } else {
                &mut self.hscroll
            };
            if scroll.is_pressed() {
                if scroll.timer(bar, cx) {
                    self.header.offset = self.hscroll.pos();
                    cx.request_redraw();
                }
                return;
            }
        }
    }

    fn wheel(&mut self, event: crate::widget::WheelEvent, cx: &mut EventCx<'_, M>) -> bool {
        let metrics = cx.metrics;
        self.sync(cx.font(), &metrics);
        let scrolled = if event.horizontal {
            self.hscroll
                .set_pos(self.hscroll.pos() + event.lines * self.hscroll.line)
        } else {
            let pos = self.scroll.pos();
            let step = self.row_height * event.lines;
            self.scroll.set_pos(pos - step)
        };
        self.header.offset = self.hscroll.pos();
        if scrolled {
            cx.request_redraw();
        }
        scrolled
    }
}

impl<M: 'static> Widget<M> for Grid<M> {}

/// The marker in the indicator column.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Marker {
    /// The focused row (DBGrid's `▶`).
    Current,
    /// The row being edited (`I`).
    Editing,
    /// The row an insert will add (`*`).
    Insert,
}

/// A fixed cell's raised button (a header part in XP/Vista).
fn paint_fixed_cell(cx: &mut PaintCx<'_>, rect: Rect) {
    let s = cx.scheme;
    if !cx.nine_slice_named("Header.Item.Normal", rect) {
        cx.list().fill_rect(rect, s.button_face);
        crate::frame::paint_button_edge(cx.list(), rect, false, s);
    }
}

/// A combo or app-editor cell's 17 px drop button, shared by both paths.
fn paint_drop_button(cx: &mut PaintCx<'_>, button: Rect) {
    if button.width <= 0 || button.height <= 0 {
        return;
    }
    let s = cx.scheme;
    cx.list().fill_rect(button, s.button_face);
    cx.edge(button, Edge::Raised);
    let glyph = crate::scroll::DOWN;
    let x = button.x + (button.width - 7) / 2;
    let y = button.y + (button.height - 4) / 2;
    cx.list().pattern(Point::new(x, y), &glyph, s.button_text);
}

/// The DB marker in an indicator cell.
fn paint_marker(cx: &mut PaintCx<'_>, cell: Rect, marker: Marker, color: Color) {
    let style = cx.ui_style();
    let font_height = measure(cx.text.font, "Ag", style).height.max(1);
    let text = match marker {
        Marker::Current => None,
        Marker::Editing => Some("I"),
        Marker::Insert => Some("*"),
    };
    match text {
        None => {
            let glyph = crate::scroll::RIGHT;
            let point = Point::new(
                cell.x + (cell.width - 4) / 2,
                cell.y + (cell.height - 7) / 2,
            );
            cx.list().pattern(point, &glyph, color);
        }
        Some(text) => {
            let width = cx.measure(text, style).width;
            cx.text(
                Point::new(
                    cell.x + (cell.width - width) / 2,
                    cell.y + (cell.height - font_height) / 2,
                ),
                text,
                color,
                style,
                None,
            );
        }
    }
}

/// A 13×13 sunken check box with an original check mark.
fn paint_check(cx: &mut PaintCx<'_>, rect: Rect, checked: bool, color: Color, background: Color) {
    cx.list().fill_rect(rect, background);
    cx.edge(rect, Edge::Sunken);
    if checked {
        let x = rect.x + (rect.width - 7) / 2;
        let y = rect.y + (rect.height - 7) / 2;
        cx.list().pattern(Point::new(x, y), &CHECK, color);
    }
}

/// The TreeView-style 9×9 +/- box a tree-shaped grid draws in its first column.
fn paint_expander(cx: &mut PaintCx<'_>, rect: Rect, expanded: bool) {
    let s = cx.scheme;
    cx.list().fill_rect(rect, s.window);
    cx.frame_rect(rect, s.button_shadow);
    let center = Point::new(rect.x + rect.width / 2, rect.y + rect.height / 2);
    cx.list()
        .fill_rect(Rect::new(center.x - 2, center.y, 5, 1), s.window_text);
    if !expanded {
        cx.list()
            .fill_rect(Rect::new(center.x, center.y - 2, 1, 5), s.window_text);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::color::ColorRole;

    #[test]
    fn columns_and_rows_use_vcl_defaults() {
        let grid = Grid::<u8>::new()
            .column(GridColumn::new("Name"))
            .column(GridColumn::new("Size"));
        assert_eq!(grid.rows(), 5);
        assert_eq!(grid.cols(), 2);
        assert_eq!(grid.columns()[0].width(), 64);
        assert_eq!(grid.row_height, 24);
        assert_eq!(grid.row_height(0), 24);
    }

    #[test]
    fn check_cells_parse_their_text() {
        assert!(parse_check("True"));
        assert!(parse_check(" yes "));
        assert!(!parse_check("False"));
        assert!(!parse_check(""));
    }

    #[test]
    fn cell_text_and_selection() {
        let mut grid = Grid::<u8>::new()
            .column(GridColumn::new("A"))
            .column(GridColumn::new("B"));
        grid.set_cells(vec![
            vec!["a".into(), "b".into()],
            vec!["c".into(), "d".into()],
        ]);
        assert_eq!(grid.cell(1, 1), "d");
        assert_eq!(grid.cell(9, 9), "");
        grid.set_selected(Some((1, 1)));
        assert_eq!(grid.caret(), Some((1, 1)));
        grid.set_selected(Some((9, 9)));
        assert_eq!(grid.caret(), Some((1, 1)), "out of range keeps the caret");
    }

    #[test]
    fn cell_colors_are_silent_and_follow_rows() {
        let mut grid = Grid::<u8>::new()
            .column(GridColumn::new("A"))
            .with_row_height(20);
        grid.set_cells((0..3).map(|row| vec![format!("row {row}")]));
        grid.set_selected(Some((2, 0)));
        grid.set_cell_color(1, 0, Some(TextColor::Role(ColorRole::ErrorText)));
        grid.set_cell_color(2, 0, Some(TextColor::Rgb(Color::rgb(0x112233))));
        assert_eq!(
            grid.cell_color(1, 0),
            Some(TextColor::Role(ColorRole::ErrorText))
        );
        assert_eq!(grid.caret(), Some((2, 0)));
        grid.insert_cells(0);
        assert_eq!(
            grid.cell_color(2, 0),
            Some(TextColor::Role(ColorRole::ErrorText)),
            "colours follow inserted rows"
        );
        grid.remove_cells(0);
        assert_eq!(
            grid.cell_color(2, 0),
            Some(TextColor::Rgb(Color::rgb(0x112233)))
        );
        grid.set_cell_color(2, 0, None);
        assert_eq!(grid.cell_color(2, 0), None);
        grid.set_cells([vec!["new".into()]]);
        assert_eq!(grid.cell_color(1, 0), None, "new cells clear colours");
    }

    #[test]
    fn cell_hints_are_per_cell_and_follow_rows() {
        let mut grid = Grid::<u8>::new()
            .column(GridColumn::new("A"))
            .with_row_height(20);
        grid.set_cells((0..3).map(|row| vec![format!("row {row}")]));
        grid.set_cell_hint(1, 0, Some("syntax for row 1".into()));
        assert_eq!(grid.cell_hint(1, 0), Some("syntax for row 1"));
        grid.insert_cells(0);
        assert_eq!(grid.cell_hint(2, 0), Some("syntax for row 1"));
        grid.remove_cells(0);
        assert_eq!(grid.cell_hint(1, 0), Some("syntax for row 1"));
        grid.set_cell_hint(1, 0, None);
        assert_eq!(grid.cell_hint(1, 0), None);
        grid.set_cell_hint(0, 0, Some("cleared".into()));
        grid.set_cells([vec!["new".into()]]);
        assert_eq!(grid.cell_hint(0, 0), None, "new cells clear hints");
    }

    #[test]
    fn cell_images_are_silent_and_keep_selection_and_scroll() {
        let mut grid = Grid::<u8>::new()
            .column(GridColumn::new("A"))
            .with_row_height(20);
        grid.set_cells((0..40).map(|row| vec![format!("row {row}")]));
        grid.set_selected(Some((30, 0)));
        grid.sync(None, &ThemeMetrics::default());
        grid.scroll.set_pos(400);
        assert_eq!(grid.scroll.pos(), 400);
        let image = Image::from_rgba(2, 1, vec![255, 0, 0, 255, 0, 0, 255, 255]).unwrap();
        grid.set_cell_image(30, 0, Some(image.clone()));
        assert_eq!(grid.cell_image(30, 0), Some(&image));
        assert_eq!(grid.caret(), Some((30, 0)));
        assert_eq!(grid.selection(), Some(((30, 0), (30, 0))));
        assert_eq!(grid.scroll.pos(), 400);
        grid.insert_cells(0);
        assert_eq!(grid.cell_image(31, 0), Some(&image), "images follow rows");
        grid.remove_cells(0);
        assert_eq!(grid.cell_image(30, 0), Some(&image));
        grid.set_cell_image(30, 0, None);
        assert_eq!(grid.cell_image(30, 0), None);
    }
}
