//! The two-column property grid (the Object Inspector's grid: C++ Builder 5's and Delphi's
//! two-column name/value list, and the VS2002 Properties window's grid).
//!
//! Measured on the 2002-era inspectors: 16 px rows at 96 DPI (the font's 13 px line plus 3),
//! a light-grey dotted line between rows, a two-pixel etched divider between the name and
//! value columns, the name in the window-text colour and values in navy (a read-only row is
//! greyed). The selected name cell gets a one-pixel sunken frame and the value cell becomes
//! an inline [`Edit`]; boolean, enum and colour rows show a 16 px drop button instead, and an
//! ellipsis row shows a small button that reports an activate message. Picture rows draw the
//! app's image fitted with an ellipsis button, colour rows can show a name and custom palette
//! plus "Other...", multiline rows grow and edit in a memo, changed rows offer Reset in their
//! context menu, and `.different(true)` shows "(different)" for a multi-selection. Nested rows
//! (a font's name, size and style) get a `+`/`−` box before the name and are indented.
//!
//! There is no column header: in the real tools the Properties/Events tabs sit above the
//! grid. A [`PropertyRow::category`] row spans both columns as a tinted, expandable band
//! (VS2002's categorized view), and [`PropertyGrid::description`] adds the description pane
//! under the rows that shows the selected row's [`PropertyRow::description`]. Seldom-exposed
//! details are marked "derived" in the after-M4 notes in `docs/milestones/M4.md`.

use std::cell::Cell;

use crate::{
    color::Color,
    geometry::{Point, Rect, Size},
    image::Image,
    input::{Key, KeyEvent},
    menu::{Menu, MenuItem},
    paint::PaintCx,
    popup::Placement,
    scroll::Scroll,
    text::{Font, TextStyle, ellipsize, measure},
    theme::{Edge, ThemeMetrics},
    widget::{
        Accessible, Base, EventCx, PointerEvent, PointerKind, Role, Wants, Widget,
        common_widget_methods, sealed::WidgetImpl,
    },
    widgets::{
        Edit, Memo, ScrollBars,
        list::{ListCore, Rows},
    },
};

/// The sunken field's border width, as for lists and edits (`WS_EX_CLIENTEDGE`).
const BORDER: i32 = 2;
/// The etched divider between the columns.
const DIVIDER: i32 = 2;
/// Space before a name and before a value's text.
const TEXT_PAD: i32 = 3;
/// How far each nesting level indents the name (derived: CB5 indents a sub-property by about
/// one 9 px expander box plus its gap).
const INDENT: i32 = 11;
/// The smallest name column, and the smallest value column, in the drag range.
const MIN_NAME: i32 = 32;
const MIN_VALUE: i32 = 42;
/// The default name column is 45% of the rows' width (derived: the reference inspectors split
/// a little left of centre).
const DEFAULT_SPLIT: i32 = 45;
/// Extra height over the font's line: rows are 16 px for Classic's 13 px cell.
const ROW_EXTRA: i32 = 3;
/// The number of rows an open drop-down list shows before it scrolls (VCL's `DropDownCount`).
const DROP_ROWS: usize = 8;
/// The description pane's height at 96 DPI: the selected property's name plus two wrapped
/// lines, as VS2002's Properties window shows it (derived from the 2003 screenshots; the
/// pane is about three 16 px rows tall including its etched top line).
const DESCRIPTION_HEIGHT: i32 = 58;
/// The up-down buddy inside a `.spin()` row's value editor.
const SPIN_WIDTH: i32 = 16;
/// The default height of a picture row: room for a fitted preview and its `...` button.
const PICTURE_ROW_HEIGHT: i32 = 48;
/// The default number of lines in a multiline text row.
const MULTILINE_LINES: u16 = 3;
/// The widget-menu command for resetting a changed row.
const RESET_COMMAND: u64 = 1;

/// How a grid with per-row category metadata orders its rows.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub enum PropertySort {
    /// The app's order (the default).
    #[default]
    None,
    /// A stable alphabetical sort by name, as VS2002's Alphabetic button gives.
    Name,
    /// Group rows by their category metadata, categories alphabetically and properties by
    /// name, as VS2002's Categorized button gives.
    Category,
}

/// The identity of a property row, chosen by the app.
///
/// Rows without an explicit [`PropertyRow::id`] get their depth-first position, so rebuilding
/// the same rows keeps the ids stable. Give rows stable ids if they move.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct PropertyId(u32);

impl PropertyId {
    /// The id a row without an explicit one carries before [`PropertyGrid::set_rows`] numbers
    /// it.
    pub const AUTO: PropertyId = PropertyId(u32::MAX);

    /// An id from an app-chosen number.
    pub const fn new(value: u32) -> Self {
        Self(value)
    }

    /// The app-chosen number.
    pub const fn get(self) -> u32 {
        self.0
    }
}

impl From<u32> for PropertyId {
    fn from(value: u32) -> Self {
        Self(value)
    }
}

/// The data and editor kind of a [`PropertyRow`].
#[derive(Debug, Clone, PartialEq)]
pub enum Value {
    /// Text, shown as-is and edited in a single-line edit.
    Text(String),
    /// A whole number (see [`PropertyKind::Integer`] for the accepted range).
    Integer(i32),
    /// True or false.
    Bool(bool),
    /// The index of the selected option in [`PropertyKind::Enum`].
    Enum(usize),
    /// A colour, drawn as a swatch and its name.
    Color(Color),
    /// A set of names, drawn as `[a,b]`.
    Set(Vec<String>),
    /// A picture preview (the app's image), drawn fitted with an ellipsis button.
    Picture(Option<Image>),
}

impl Value {
    /// The text, if this is a text value.
    pub fn as_text(&self) -> Option<&str> {
        match self {
            Value::Text(text) => Some(text),
            _ => None,
        }
    }

    /// The number, if this is an integer value.
    pub fn as_integer(&self) -> Option<i32> {
        match self {
            Value::Integer(value) => Some(*value),
            _ => None,
        }
    }

    /// The flag, if this is a boolean value.
    pub fn as_bool(&self) -> Option<bool> {
        match self {
            Value::Bool(value) => Some(*value),
            _ => None,
        }
    }

    /// The selected option's index, if this is an enum value.
    pub fn as_index(&self) -> Option<usize> {
        match self {
            Value::Enum(index) => Some(*index),
            _ => None,
        }
    }

    /// The colour, if this is a colour value.
    pub fn as_color(&self) -> Option<Color> {
        match self {
            Value::Color(color) => Some(*color),
            _ => None,
        }
    }

    /// The names, if this is a set value.
    pub fn as_set(&self) -> Option<&[String]> {
        match self {
            Value::Set(items) => Some(items),
            _ => None,
        }
    }

    /// The picture, if this is a picture value with an image.
    pub fn as_picture(&self) -> Option<&Image> {
        match self {
            Value::Picture(image) => image.as_ref(),
            _ => None,
        }
    }
}

/// How a row's value is edited and drawn.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PropertyKind {
    /// Typed text in an inline edit.
    Text,
    /// Digits only, clamped to `min..=max` when the edit commits.
    Integer {
        /// The smallest accepted value.
        min: i32,
        /// The largest accepted value.
        max: i32,
    },
    /// True/False in a two-row drop-down; a double-click toggles it.
    Bool,
    /// One of `options` in a drop-down list; a double-click cycles to the next.
    Enum(Vec<String>),
    /// A colour picker: a swatch, its name, and a drop-down list of named colours.
    Color,
    /// A set of names, drawn `[a,b]`; not edited in place.
    Set,
    /// A picture preview with a `…` button; activating it sends `on_activate`.
    Picture,
    /// Multi-line text, edited in an inline memo over several lines.
    Multiline,
    /// Text with a small `…` button. Activating it sends `on_activate`; the app opens a
    /// dialog (a font picker, for example).
    Ellipsis,
    /// A category header: the row spans both columns, paints a tinted band and expands to
    /// its children (VS2002's categorized Properties view). It has no value.
    Category,
    /// Greyed text the user cannot edit.
    ReadOnly,
}

/// One row of a [`PropertyGrid`].
#[derive(Debug, Clone, PartialEq)]
pub struct PropertyRow {
    id: PropertyId,
    name: String,
    value: Value,
    kind: PropertyKind,
    children: Vec<PropertyRow>,
    expanded: bool,
    /// The text a grid with a description pane shows while this row is selected.
    description: Option<String>,
    /// The text the grid paints; kept current by the grid so painting formats nothing.
    display: String,
    /// VS2002's category band this property belongs to when the grid sorts by category.
    category_name: Option<String>,
    /// The value a property started with; a different value is drawn bold.
    default: Option<Value>,
    /// An optional image drawn before the value (16×16 logical pixels).
    image: Option<Image>,
    /// An integer row edited with the inline up-down buddy.
    spin: bool,
    /// A colour row also shows an ellipsis button that opens a colour dialog.
    dialog: bool,
    /// An explicit changed override; `None` compares the value with `default`.
    changed_override: Option<bool>,
    /// Draw "(different)" for a multi-selection.
    different: bool,
    /// A colour row's display name, overriding the palette lookup.
    color_name: Option<String>,
    /// Custom named colours for a colour row (instead of the standard VGA names).
    color_palette: Option<Vec<(String, Color)>>,
    /// The number of lines a multiline text row shows (and edits).
    lines: u16,
    /// A minimum row height in pixels.
    height: Option<i32>,
}

impl PropertyRow {
    fn new(name: impl Into<String>, value: Value, kind: PropertyKind) -> Self {
        let mut row = Self {
            id: PropertyId::AUTO,
            name: name.into(),
            value,
            kind,
            children: Vec::new(),
            expanded: false,
            description: None,
            display: String::new(),
            category_name: None,
            default: None,
            image: None,
            spin: false,
            dialog: false,
            changed_override: None,
            different: false,
            color_name: None,
            color_palette: None,
            lines: MULTILINE_LINES,
            height: None,
        };
        let defaults = crate::strings::default_strings();
        row.refresh_display(&defaults.property_grid, &defaults.colors);
        row
    }

    /// A text row.
    pub fn text(name: impl Into<String>, value: impl Into<String>) -> Self {
        Self::new(name, Value::Text(value.into()), PropertyKind::Text)
    }

    /// A whole-number row, edited in place and clamped to `min..=max` on commit.
    pub fn integer(name: impl Into<String>, value: i32, min: i32, max: i32) -> Self {
        Self::new(
            name,
            Value::Integer(value),
            PropertyKind::Integer { min, max },
        )
    }

    /// A true/false row.
    pub fn bool(name: impl Into<String>, value: bool) -> Self {
        Self::new(name, Value::Bool(value), PropertyKind::Bool)
    }

    /// A row picked from `options`.
    pub fn choice<S: Into<String>>(
        name: impl Into<String>,
        options: impl IntoIterator<Item = S>,
        selected: usize,
    ) -> Self {
        let options: Vec<String> = options.into_iter().map(Into::into).collect();
        let selected = selected.min(options.len().saturating_sub(1));
        Self::new(name, Value::Enum(selected), PropertyKind::Enum(options))
    }

    /// A colour row: a swatch, the colour's name, and a list of named colours.
    pub fn color(name: impl Into<String>, color: Color) -> Self {
        Self::new(name, Value::Color(color), PropertyKind::Color)
    }

    /// A set row, drawn `[a,b]`.
    pub fn set<S: Into<String>>(
        name: impl Into<String>,
        items: impl IntoIterator<Item = S>,
    ) -> Self {
        Self::new(
            name,
            Value::Set(items.into_iter().map(Into::into).collect()),
            PropertyKind::Set,
        )
    }

    /// Text with a `…` button; activating it sends the grid's `on_activate` message.
    pub fn ellipsis(name: impl Into<String>, value: impl Into<String>) -> Self {
        Self::new(name, Value::Text(value.into()), PropertyKind::Ellipsis)
    }

    /// A picture row: the app's image is drawn fitted in the value cell with a `…`
    /// button that sends the grid's `on_activate` message.
    pub fn picture(name: impl Into<String>, image: impl Into<Option<Image>>) -> Self {
        Self::new(name, Value::Picture(image.into()), PropertyKind::Picture)
    }

    /// A text row with more than one line: it shows and edits `lines` lines (three by
    /// default).
    pub fn multiline(name: impl Into<String>, value: impl Into<String>) -> Self {
        Self::new(name, Value::Text(value.into()), PropertyKind::Multiline)
    }

    /// Sets the number of visible/edited lines of a multiline row.
    pub fn lines(mut self, lines: u16) -> Self {
        self.lines = lines.max(1);
        self
    }

    /// A minimum row height in pixels (picture rows default to 48).
    pub fn height(mut self, height: i32) -> Self {
        self.height = Some(height.max(1));
        self
    }

    /// Shows this row as "(different)" for a multi-selection.
    pub fn different(mut self, different: bool) -> Self {
        self.different = different;
        self
    }

    /// Whether the row shows "(different)".
    pub fn is_different(&self) -> bool {
        self.different
    }

    /// Marks the row changed (or not) explicitly, overriding the default comparison.
    pub fn changed(mut self, changed: bool) -> Self {
        self.changed_override = Some(changed);
        self
    }

    /// The display name of a colour row, shown beside the swatch instead of the palette
    /// name or hex value.
    pub fn color_name(mut self, name: impl Into<String>) -> Self {
        self.color_name = Some(name.into());
        self
    }

    /// Custom named colours for a colour row's drop-down list (the standard VGA colours
    /// are used when unset).
    pub fn palette<S: Into<String>>(
        mut self,
        colors: impl IntoIterator<Item = (S, Color)>,
    ) -> Self {
        self.color_palette = Some(
            colors
                .into_iter()
                .map(|(name, color)| (name.into(), color))
                .collect(),
        );
        self
    }

    /// Greyed text the user cannot change.
    pub fn read_only(name: impl Into<String>, value: impl Into<String>) -> Self {
        Self::new(name, Value::Text(value.into()), PropertyKind::ReadOnly)
    }

    /// A category header holding `rows`, expanded by default as the 2002 inspectors show
    /// the categorized view. Clicking its `+`/`−` box or double-clicking the band toggles it.
    pub fn category(name: impl Into<String>, rows: impl IntoIterator<Item = PropertyRow>) -> Self {
        let mut row = Self::new(name, Value::Text(String::new()), PropertyKind::Category);
        row.children = rows.into_iter().collect();
        row.expanded = true;
        row
    }

    /// Sets the text the grid's description pane shows while this row is selected.
    pub fn with_description(mut self, text: impl Into<String>) -> Self {
        self.description = Some(text.into());
        self
    }

    /// VS2002 category-band metadata: a grid sorted by [`PropertySort::Category`] groups the
    /// row under this heading, and a grid sorted by name ignores it.
    pub fn category_of(mut self, category: impl Into<String>) -> Self {
        self.category_name = Some(category.into());
        self
    }

    /// The value the property started with. A row whose current value differs is drawn bold,
    /// as VS2002 draws a changed property.
    pub fn default_value(mut self, value: Value) -> Self {
        self.default = Some(value);
        self
    }

    /// An image drawn before the value, at 16×16 logical pixels.
    pub fn image(mut self, image: Image) -> Self {
        self.image = Some(image);
        self
    }

    /// Edits an integer row with the inline up-down buddy (off by default; neither the CB5
    /// inspector nor VS2002 shows a spin for plain coordinates).
    pub fn spin(mut self) -> Self {
        self.spin = true;
        self
    }

    /// Gives a colour row an ellipsis button that opens the app's colour dialog.
    pub fn dialog(mut self) -> Self {
        self.dialog = true;
        self
    }

    /// The row's category metadata, if any.
    pub fn category_label(&self) -> Option<&str> {
        self.category_name.as_deref()
    }

    /// Whether the row is changed: the explicit [`changed`](Self::changed) flag when set,
    /// otherwise whether the value differs from its
    /// [`default_value`](Self::default_value).
    pub fn is_changed(&self) -> bool {
        self.changed_override.unwrap_or_else(|| {
            self.default
                .as_ref()
                .is_some_and(|default| *default != self.value)
        })
    }

    /// Whether the row shows an up-down buddy for its integer value.
    pub fn has_spin(&self) -> bool {
        self.spin && matches!(self.kind, PropertyKind::Integer { .. })
    }

    /// Whether the row opens an app dialog from its `…` button or Ctrl+Enter.
    pub fn has_dialog(&self) -> bool {
        matches!(self.kind, PropertyKind::Ellipsis | PropertyKind::Picture)
            || (matches!(self.kind, PropertyKind::Color) && self.dialog)
    }

    /// The row's app-chosen identity (or its automatic depth-first position once it is in a
    /// grid).
    pub fn id(mut self, id: impl Into<PropertyId>) -> Self {
        self.id = id.into();
        self
    }

    /// Adds a child row: the row gets a `+`/`−` box and the child is indented when expanded.
    pub fn child(mut self, child: PropertyRow) -> Self {
        self.children.push(child);
        self
    }

    /// Adds several child rows.
    pub fn children(mut self, children: impl IntoIterator<Item = PropertyRow>) -> Self {
        self.children.extend(children);
        self
    }

    /// Whether the row starts expanded.
    pub fn expanded(mut self, expanded: bool) -> Self {
        self.expanded = expanded;
        self
    }

    /// The row's id (its automatic one once it is in a grid).
    pub fn property_id(&self) -> PropertyId {
        self.id
    }

    /// The row's name.
    pub fn name(&self) -> &str {
        &self.name
    }

    /// The row's current value.
    pub fn value(&self) -> &Value {
        &self.value
    }

    /// How the row edits and draws its value.
    pub fn kind(&self) -> &PropertyKind {
        &self.kind
    }

    /// The row's child rows.
    pub fn children_rows(&self) -> &[PropertyRow] {
        &self.children
    }

    /// Whether the row's children show.
    pub fn is_expanded(&self) -> bool {
        self.expanded
    }

    /// The description the grid's description pane shows for this row, if any.
    pub fn description(&self) -> Option<&str> {
        self.description.as_deref()
    }

    /// The text the grid draws for the value (for example `True`, `[fsBold]` or `Navy`).
    pub fn display_text(&self) -> &str {
        &self.display
    }

    /// Recomputes [`PropertyRow::text`] from the kind and value.
    fn refresh_display(
        &mut self,
        strings: &crate::strings::PropertyGridStrings,
        colors: &crate::strings::ColorStrings,
    ) {
        if self.different {
            self.display = strings.different.as_ref().to_owned();
            return;
        }
        self.display = match &self.value {
            Value::Text(text) => text.clone(),
            Value::Integer(value) => value.to_string(),
            Value::Bool(value) => {
                if *value {
                    strings.true_text.as_ref().to_owned()
                } else {
                    strings.false_text.as_ref().to_owned()
                }
            }
            Value::Enum(index) => match &self.kind {
                PropertyKind::Enum(options) => options.get(*index).cloned().unwrap_or_default(),
                _ => String::new(),
            },
            Value::Color(color) => {
                if let Some(name) = &self.color_name {
                    name.clone()
                } else if let Some(palette) = &self.color_palette {
                    palette
                        .iter()
                        .find(|(_, value)| value == color)
                        .map_or_else(|| color.to_hex(), |(name, _)| name.clone())
                } else {
                    color_text(*color, colors)
                }
            }
            Value::Set(items) => format!("[{}]", items.join(",")),
            Value::Picture(_) => String::new(),
        };
    }
}

/// One row of the visible (flattened) list.
#[derive(Debug, Clone)]
struct VisibleRow {
    /// The row's index at each level, from the root.
    path: Vec<u16>,
    depth: u16,
    id: PropertyId,
}

/// The geometry of the grid, in widget coordinates.
#[derive(Debug, Clone, Copy)]
struct Layout {
    /// The rows (both columns), after the scroll bar's width.
    rows: Rect,
    row_height: i32,
    /// The vertical scroll bar, when the rows overflow.
    vbar: Option<Rect>,
    /// The divider's left edge.
    divider: i32,
    /// Where the value column's content starts.
    value_x: i32,
    /// The description pane under the rows, when the grid shows one.
    description: Option<Rect>,
}

/// An open drop-down list.
struct DropList {
    row: PropertyId,
    core: ListCore,
    size: Size,
}

/// The property grid (the Object Inspector's grid).
///
/// Rows are set with [`row`](Self::row) or [`set_rows`](Self::set_rows); only user actions
/// send messages, so [`set_value`](Self::set_value), [`set_rows`](Self::set_rows) and
/// [`set_selected`](Self::set_selected) never do.
pub struct PropertyGrid<M> {
    base: Base,
    rows: Vec<PropertyRow>,
    visible: Vec<VisibleRow>,
    /// The index into `visible`, not the row id.
    selected: Option<usize>,
    /// The id of the row being edited in the inline edit.
    editing: Option<PropertyId>,
    edit: Edit<M>,
    /// The inline editor for a multiline text row.
    memo: Memo<M>,
    drop: Option<DropList>,
    scroll: Scroll,
    /// A fixed name-column width; 0 means the default split.
    name_width: i32,
    /// The pointer is dragging the column divider.
    dragging: bool,
    drag_offset: i32,
    /// From the last paint: where the inline editor is, for the caret and hit testing.
    editor_rect: Cell<Rect>,
    last_divider: Cell<i32>,
    last_name_width: Cell<i32>,
    /// The rows that fit, from the last layout.
    last_page: Cell<i32>,
    /// The base row height in pixels from the last layout.
    last_row_height: Cell<i32>,
    /// The visible rows area height in pixels from the last layout.
    last_view_height: Cell<i32>,
    /// The row whose context menu is open, for its Reset command.
    context_row: Option<PropertyId>,
    /// Whether the grid shows the description pane under its rows.
    description_pane: bool,
    /// The row order: the app's, alphabetical or categorized.
    sort: PropertySort,
    accessible_name: String,
    strings: crate::strings::PropertyGridStrings,
    colors: crate::strings::ColorStrings,
    on_change: Option<Box<dyn Fn(PropertyId, Value) -> M>>,
    on_activate: Option<Box<dyn Fn(PropertyId) -> M>>,
    on_select: Option<Box<dyn Fn(PropertyId) -> M>>,
    on_reset: Option<Box<dyn Fn(PropertyId) -> M>>,
}

impl<M> std::fmt::Debug for PropertyGrid<M> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("PropertyGrid")
            .field("base", &self.base)
            .field("rows", &self.rows.len())
            .field("visible", &self.visible.len())
            .field("selected", &self.selected)
            .field("editing", &self.editing)
            .finish_non_exhaustive()
    }
}

/// The standard VGA colours the colour drop-down lists, as the 2002 inspectors do.
const NAMED_COLORS: [Color; 16] = [
    Color::rgb(0x000000),
    Color::rgb(0x800000),
    Color::rgb(0x008000),
    Color::rgb(0x808000),
    Color::rgb(0x000080),
    Color::rgb(0x800080),
    Color::rgb(0x008080),
    Color::rgb(0xc0c0c0),
    Color::rgb(0x808080),
    Color::rgb(0xff0000),
    Color::rgb(0x00ff00),
    Color::rgb(0xffff00),
    Color::rgb(0x0000ff),
    Color::rgb(0xff00ff),
    Color::rgb(0x00ffff),
    Color::rgb(0xffffff),
];

fn color_text(color: Color, colors: &crate::strings::ColorStrings) -> String {
    NAMED_COLORS
        .iter()
        .position(|value| *value == color)
        .map_or_else(
            || color.to_hex(),
            |index| colors.names[index].as_ref().to_owned(),
        )
}

fn refresh_rows_display(
    rows: &mut [PropertyRow],
    strings: &crate::strings::PropertyGridStrings,
    colors: &crate::strings::ColorStrings,
) {
    for row in rows {
        row.refresh_display(strings, colors);
        refresh_rows_display(&mut row.children, strings, colors);
    }
}

/// The height of a grid row: the font's line plus 3 px, 16 px for Classic's 13 px cell.
fn row_height(font: Option<&Font>, style: TextStyle) -> i32 {
    let line = match measure(font, "Ag", style).height {
        0 => 13,
        height => height,
    };
    line + ROW_EXTRA
}

impl<M: 'static> PropertyGrid<M> {
    /// An empty 200×150 grid.
    ///
    /// # Examples
    ///
    /// ```no_run
    /// # use bevel::{PropertyGrid, PropertyRow, Ui};
    /// # fn build(ui: &mut Ui<()>) {
    /// let grid = ui.form().add(PropertyGrid::new());
    /// ui[grid].set_rows([PropertyRow::bool("Visible", true)]);
    /// # }
    /// ```
    pub fn new() -> Self {
        Self {
            base: Base::with_size(200, 150),
            rows: Vec::new(),
            visible: Vec::new(),
            selected: None,
            editing: None,
            edit: Edit::new(""),
            memo: Memo::new("")
                .word_wrap(true)
                .with_scroll_bars(ScrollBars::None),
            drop: None,
            scroll: Scroll::new(crate::scroll::Orientation::Vertical),
            name_width: 0,
            dragging: false,
            drag_offset: 0,
            editor_rect: Cell::new(Rect::default()),
            last_divider: Cell::new(0),
            last_name_width: Cell::new(0),
            last_page: Cell::new(1),
            last_row_height: Cell::new(16),
            last_view_height: Cell::new(0),
            context_row: None,
            description_pane: false,
            sort: PropertySort::None,
            accessible_name: "Properties".to_owned(),
            strings: crate::strings::PropertyGridStrings::default(),
            colors: crate::strings::ColorStrings::default(),
            on_change: None,
            on_activate: None,
            on_select: None,
            on_reset: None,
        }
    }

    common_widget_methods!();

    /// Adds a top-level row.
    pub fn row(mut self, mut row: PropertyRow) -> Self {
        refresh_rows_display(std::slice::from_mut(&mut row), &self.strings, &self.colors);
        self.rows.push(row);
        self.number_ids();
        self.apply_sort();
        self.rebuild_visible();
        if self.selected.is_none() && !self.visible.is_empty() {
            self.selected = Some(0);
        }
        self.sync_editor_text();
        self
    }

    /// Replaces every row. Expansion and the selected row are kept for ids that still exist;
    /// no message is sent.
    pub fn set_rows(&mut self, rows: impl IntoIterator<Item = PropertyRow>) {
        let expanded = self.expanded_ids();
        let selected = self.selected_id();
        let editing = self.editing;
        self.rows = rows.into_iter().collect();
        refresh_rows_display(&mut self.rows, &self.strings, &self.colors);
        self.number_ids();
        self.apply_sort();
        apply_expanded(&mut self.rows, &expanded);
        self.rebuild_visible();
        self.selected = selected.and_then(|id| self.visible_index(id));
        if self.selected.is_none() {
            self.selected = (!self.visible.is_empty()).then_some(0);
        }
        if editing.is_some_and(|id| self.visible_index(id).is_none()) {
            self.editing = None;
        }
        self.ensure_selected_visible();
        self.sync_editor_text();
    }

    /// The top-level rows, with their children.
    pub fn rows(&self) -> &[PropertyRow] {
        &self.rows
    }

    /// The row with `id`, at any depth.
    pub fn row_by_id(&self, id: PropertyId) -> Option<&PropertyRow> {
        row_ref(&self.rows, id)
    }

    /// The value of the row with `id`, at any depth.
    pub fn value(&self, id: PropertyId) -> Option<&Value> {
        self.row_by_id(id).map(PropertyRow::value)
    }

    /// Changes a row's value without sending a message. Its kind stays as it was.
    pub fn set_value(&mut self, id: PropertyId, value: Value) {
        let editing = self.editing == Some(id);
        let Some(row) = row_mut(&mut self.rows, id) else {
            return;
        };
        row.value = value;
        row.different = false;
        row.refresh_display(&self.strings, &self.colors);
        if editing {
            let text = row.display.clone();
            if matches!(row.kind, PropertyKind::Multiline) {
                self.memo
                    .set_text(row.value.as_text().unwrap_or("").to_owned());
            } else {
                self.edit.set_text(text);
            }
        } else {
            self.sync_editor_text();
        }
    }

    /// The selected row's id, if any.
    pub fn selected(&self) -> Option<PropertyId> {
        self.selected_id()
    }

    /// Selects the row with `id` and scrolls it into view, without sending a message.
    pub fn set_selected(&mut self, id: PropertyId) {
        if let Some(index) = self.visible_index(id) {
            if self.selected != Some(index) {
                // A programmatic selection abandons an inline edit without committing it.
                self.editing = None;
            }
            self.selected = Some(index);
            self.ensure_selected_visible();
            self.sync_editor_text();
        }
    }

    /// Expands or collapses a row with children, without sending a message.
    pub fn expand(&mut self, id: PropertyId, expanded: bool) {
        let selected = self.selected_id();
        let Some(row) = row_mut(&mut self.rows, id) else {
            return;
        };
        if row.children.is_empty() || row.expanded == expanded {
            return;
        }
        row.expanded = expanded;
        self.rebuild_visible();
        self.selected = selected.and_then(|id| self.visible_index(id));
        if self.selected.is_none() {
            // Collapsing the selected child's parent leaves the parent selected.
            self.selected = self.visible_index(id);
        }
        self.ensure_selected_visible();
        self.sync_editor_text();
    }

    /// Whether the row `id` is expanded, if it exists.
    pub fn is_expanded(&self, id: PropertyId) -> Option<bool> {
        self.row_by_id(id).map(PropertyRow::is_expanded)
    }

    /// The name column's width in logical pixels, as last laid out.
    pub fn name_width(&self) -> i32 {
        self.last_name_width.get()
    }

    /// Fixes the name column's width without sending a message. 0 restores the default split.
    pub fn set_name_width(&mut self, width: i32) {
        self.name_width = width.max(0);
    }

    /// Whether a drop-down list is open.
    pub fn is_drop_down(&self) -> bool {
        self.drop.is_some()
    }

    /// The first visible row.
    pub fn top_row(&self) -> usize {
        let position = self.scroll.pos().max(0);
        if position == 0 || self.visible.is_empty() {
            return 0;
        }
        let base = self.last_row_height.get().max(1);
        let mut top = 0;
        for index in 0..self.visible.len() {
            let height = self
                .visible_row(index)
                .map_or(base, |row| self.row_height_for(row, base));
            if position < top + height {
                return index;
            }
            top += height;
        }
        self.visible.len().saturating_sub(1)
    }

    /// How many rows are visible, counting a partly shown last row.
    pub fn visible_rows(&self) -> usize {
        self.visible.len()
    }

    /// The accessibility name (`"Properties"` by default).
    pub fn name(mut self, name: impl Into<String>) -> Self {
        self.accessible_name = name.into();
        self
    }

    /// Orders the rows: the app's order (the default), a stable alphabetical sort, or
    /// VS2002's category bands built from [`PropertyRow::category_of`] metadata.
    pub fn sort(mut self, sort: PropertySort) -> Self {
        self.sort = sort;
        self.set_sort(sort);
        self
    }

    /// Changes the row order without sending a message.
    pub fn set_sort(&mut self, sort: PropertySort) {
        let selected = self.selected_id();
        let expanded = self.expanded_ids();
        self.sort = sort;
        self.apply_sort();
        apply_expanded(&mut self.rows, &expanded);
        self.rebuild_visible();
        self.selected = selected.and_then(|id| self.visible_index(id));
        if self.selected.is_none() {
            self.selected = (!self.visible.is_empty()).then_some(0);
        }
        self.ensure_selected_visible();
        self.sync_editor_text();
    }

    /// The current row order.
    pub fn sort_order(&self) -> PropertySort {
        self.sort
    }

    /// Shows the description pane under the rows, as VS2002's Properties window does. The
    /// pane shows the selected row's [`PropertyRow::description`] and name.
    pub fn description(mut self, show: bool) -> Self {
        self.description_pane = show;
        self
    }

    /// Shows or hides the description pane without sending a message.
    pub fn set_description_visible(&mut self, show: bool) {
        self.description_pane = show;
    }

    /// Whether the description pane is shown.
    pub fn is_description_visible(&self) -> bool {
        self.description_pane
    }

    /// The selected row's description, as the pane would show it.
    pub fn selected_description(&self) -> Option<&str> {
        self.selected
            .and_then(|index| self.visible_row(index))
            .and_then(PropertyRow::description)
    }

    /// Sends `message(id, value)` when the user commits a change.
    pub fn on_change(mut self, message: impl Fn(PropertyId, Value) -> M + 'static) -> Self {
        self.on_change = Some(Box::new(message));
        self
    }

    /// Sends `message(id)` when the user double-clicks a row or presses Ctrl+Enter on one.
    pub fn on_activate(mut self, message: impl Fn(PropertyId) -> M + 'static) -> Self {
        self.on_activate = Some(Box::new(message));
        self
    }

    /// Sends `message(id)` when the user changes the selected row.
    pub fn on_select(mut self, message: impl Fn(PropertyId) -> M + 'static) -> Self {
        self.on_select = Some(Box::new(message));
        self
    }

    /// Sends `message(id)` when the user chooses Reset on a changed row's context menu.
    pub fn on_reset(mut self, message: impl Fn(PropertyId) -> M + 'static) -> Self {
        self.on_reset = Some(Box::new(message));
        self
    }

    /// Marks a row changed or unchanged without sending a message.
    pub fn set_changed(&mut self, id: PropertyId, changed: bool) {
        if let Some(row) = row_mut(&mut self.rows, id) {
            row.changed_override = Some(changed);
        }
    }

    /// Marks a row as "(different)" (or not) for a multi-selection, without sending a
    /// message.
    pub fn set_different(&mut self, id: PropertyId, different: bool) {
        if let Some(row) = row_mut(&mut self.rows, id) {
            row.different = different;
            row.refresh_display(&self.strings, &self.colors);
            self.sync_editor_text();
        }
    }

    fn selected_id(&self) -> Option<PropertyId> {
        self.selected
            .and_then(|index| self.visible.get(index))
            .map(|row| row.id)
    }

    /// Puts the selected text/integer row's value into the passive inline editor, so the
    /// editor is visible with the right text even when no edit session is active.
    fn sync_editor_text(&mut self) {
        if self.editing.is_some() {
            return;
        }
        let text = self
            .selected
            .and_then(|index| self.visible_row(index))
            .filter(|row| matches!(row.kind, PropertyKind::Text | PropertyKind::Integer { .. }))
            .map(|row| row.display.clone())
            .unwrap_or_default();
        self.edit.set_text(text);
        self.edit.set_selection(0, 0);
        self.edit.clear_focus();
    }

    fn visible_index(&self, id: PropertyId) -> Option<usize> {
        self.visible.iter().position(|row| row.id == id)
    }

    fn row_at_path(&self, path: &[u16]) -> Option<&PropertyRow> {
        let mut rows = self.rows.as_slice();
        let mut row = None;
        for (depth, index) in path.iter().enumerate() {
            row = rows.get(*index as usize);
            if depth + 1 < path.len() {
                rows = &row?.children;
            }
        }
        row
    }

    fn visible_row(&self, index: usize) -> Option<&PropertyRow> {
        let visible = self.visible.get(index)?;
        self.row_at_path(&visible.path)
    }

    fn visible_row_ref(&self, index: usize) -> Option<&VisibleRow> {
        self.visible.get(index)
    }

    /// Numbers rows without an explicit id by their depth-first position.
    fn number_ids(&mut self) {
        fn number(rows: &mut [PropertyRow], next: &mut u32) {
            for row in rows {
                if row.id == PropertyId::AUTO {
                    row.id = PropertyId(*next);
                }
                *next = next.saturating_add(1);
                number(&mut row.children, next);
            }
        }
        let mut next = 0;
        number(&mut self.rows, &mut next);
    }

    /// Rewrites the top-level order for the current [`PropertySort`]. The sort is stable:
    /// names that compare equal, and categories first seen together, keep their app order.
    fn apply_sort(&mut self) {
        let has_meta = self.rows.iter().any(|row| row.category_name.is_some());
        match self.sort {
            PropertySort::None => {}
            PropertySort::Name => {
                flatten_categories(&mut self.rows);
                self.rows.sort_by_key(|a| a.name.to_lowercase());
            }
            PropertySort::Category if has_meta => {
                flatten_categories(&mut self.rows);
                group_categories(&mut self.rows, &self.strings);
            }
            // Hand-built category rows are already in the app's chosen order.
            PropertySort::Category => {}
        }
    }

    fn expanded_ids(&self) -> Vec<PropertyId> {
        fn collect(rows: &[PropertyRow], into: &mut Vec<PropertyId>) {
            for row in rows {
                if row.expanded && !row.children.is_empty() {
                    into.push(row.id);
                }
                collect(&row.children, into);
            }
        }
        let mut ids = Vec::new();
        collect(&self.rows, &mut ids);
        ids
    }

    /// Rebuilds the flattened visible list from the tree and its expansion flags.
    fn rebuild_visible(&mut self) {
        fn walk(
            rows: &[PropertyRow],
            depth: u16,
            prefix: &mut Vec<u16>,
            out: &mut Vec<VisibleRow>,
        ) {
            for (index, row) in rows.iter().enumerate() {
                prefix.push(index as u16);
                out.push(VisibleRow {
                    path: prefix.clone(),
                    depth,
                    id: row.id,
                });
                if row.expanded && !row.children.is_empty() {
                    walk(&row.children, depth + 1, prefix, out);
                }
                prefix.pop();
            }
        }
        self.visible.clear();
        let mut prefix = Vec::new();
        walk(&self.rows, 0, &mut prefix, &mut self.visible);
    }

    fn row_height_for(&self, row: &PropertyRow, base: i32) -> i32 {
        let line = (base - ROW_EXTRA).max(1);
        let mut height = base;
        match row.kind {
            PropertyKind::Multiline => {
                height = line
                    .saturating_mul(i32::from(row.lines.max(1)))
                    .saturating_add(ROW_EXTRA);
            }
            PropertyKind::Picture => {
                height = height.max(PICTURE_ROW_HEIGHT);
            }
            _ => {}
        }
        if let Some(requested) = row.height {
            height = height.max(requested);
        }
        height.max(base)
    }

    fn visible_heights(&self, base: i32) -> Vec<i32> {
        (0..self.visible.len())
            .map(|index| {
                self.visible_row(index)
                    .map_or(base, |row| self.row_height_for(row, base))
            })
            .collect()
    }

    fn row_offset(&self, index: usize, base: i32) -> i32 {
        (0..index.min(self.visible.len()))
            .map(|i| {
                self.visible_row(i)
                    .map_or(base, |row| self.row_height_for(row, base))
            })
            .sum()
    }

    fn page_rows(&self) -> i32 {
        self.last_page.get().max(1)
    }

    fn ensure_visible(&mut self, index: usize) {
        if index >= self.visible.len() {
            return;
        }
        let base = self.last_row_height.get().max(1);
        let top = self.scroll.pos().max(0);
        let row_top = self.row_offset(index, base);
        let row_height = self
            .visible_row(index)
            .map_or(base, |row| self.row_height_for(row, base));
        let row_bottom = row_top + row_height;
        let view = self.last_view_height.get().max(base);
        if row_top < top {
            self.scroll.set_pos(row_top);
        } else if row_bottom > top + view {
            self.scroll.set_pos(row_bottom - view);
        }
    }

    fn ensure_selected_visible(&mut self) {
        if let Some(index) = self.selected {
            self.ensure_visible(index);
        }
    }

    fn name_width_for(&self, rows_width: i32) -> i32 {
        let max = (rows_width - MIN_VALUE).max(MIN_NAME);
        let width = if self.name_width > 0 {
            self.name_width
        } else {
            rows_width * DEFAULT_SPLIT / 100
        };
        width.clamp(MIN_NAME.min(max), max)
    }

    fn layout(&self, font: Option<&Font>, style: TextStyle, metrics: &ThemeMetrics) -> Layout {
        let size = self.base.size();
        let rect = Rect::from_origin_size(Point::default(), size);
        let inner = rect.inset(BORDER);
        let row_h = row_height(font, style);
        let pane_h = if self.description_pane {
            DESCRIPTION_HEIGHT.min((inner.height - row_h).max(0))
        } else {
            0
        };
        let content_height = (inner.height - pane_h).max(0);
        self.last_row_height.set(row_h);
        let heights = self.visible_heights(row_h);
        let content: i64 = heights.iter().map(|height| i64::from(*height)).sum();
        let bar = metrics.scrollbar_size.max(1);
        let vbar = content > i64::from(content_height) && content_height > bar * 2;
        let rows = Rect::new(
            inner.x,
            inner.y,
            inner.width - if vbar { bar } else { 0 },
            content_height,
        );
        let vbar = vbar.then(|| Rect::new(rows.right(), inner.y, bar, content_height));
        let description = (pane_h > 0).then(|| {
            Rect::new(
                inner.x,
                inner.y + content_height,
                inner.width,
                (inner.height - content_height).max(1),
            )
        });
        let name_width = self.name_width_for(rows.width);
        let divider = rows.x + name_width;
        self.last_divider.set(divider);
        self.last_name_width.set(name_width);
        self.last_page.set((rows.height / row_h).max(1));
        self.last_view_height.set(rows.height.max(0));
        Layout {
            rows,
            row_height: row_h,
            vbar,
            divider,
            value_x: divider + DIVIDER,
            description,
        }
    }

    /// Updates the scroll range for the current size and returns the layout.
    fn sync(&mut self, font: Option<&Font>, style: TextStyle, metrics: &ThemeMetrics) -> Layout {
        let layout = self.layout(font, style, metrics);
        let total: i32 = self
            .visible_heights(layout.row_height)
            .iter()
            .fold(0i32, |sum, height| sum.saturating_add(*height));
        let page = layout.rows.height.max(1);
        self.scroll.line = layout.row_height.max(1);
        self.scroll.set_range(total, page);
        layout
    }

    /// Updates the scroll range from an event context and returns the layout.
    fn sync_from_cx(&mut self, cx: &EventCx<'_, M>) -> Layout {
        let metrics = cx.metrics;
        let style = cx.style;
        let font = cx.font.cloned();
        self.sync(font.as_ref(), style, &metrics)
    }

    fn report_select(&self, index: usize, cx: &mut EventCx<'_, M>) {
        if let (Some(row), Some(message)) = (self.visible.get(index), &self.on_select) {
            cx.emit(message(row.id));
        }
    }

    /// Moves the selection to `index` as the user did: commits an edit, sends `on_select`.
    fn move_selection(&mut self, index: usize, cx: &mut EventCx<'_, M>) {
        self.sync_from_cx(cx);
        if index >= self.visible.len() || self.selected == Some(index) {
            return;
        }
        self.commit(cx);
        self.selected = Some(index);
        self.ensure_visible(index);
        self.report_select(index, cx);
        self.sync_editor_text();
        cx.request_redraw();
    }

    /// The range of the spin row being edited, if the inline edit is one.
    fn editing_spin(&self) -> Option<(PropertyId, i32, i32)> {
        let id = self.editing?;
        let row = row_ref(&self.rows, id)?;
        if row.has_spin()
            && let PropertyKind::Integer { min, max } = row.kind
        {
            Some((id, min, max))
        } else {
            None
        }
    }

    /// Steps an inline spin row, clamped, and leaves the edit text selected.
    fn step_editing_spin(&mut self, delta: i32, cx: &mut EventCx<'_, M>) -> bool {
        let Some((_id, min, max)) = self.editing_spin() else {
            return false;
        };
        let current = self
            .edit
            .text()
            .trim()
            .parse::<i32>()
            .ok()
            .or_else(|| self.editing.and_then(|id| self.value(id)?.as_integer()))
            .unwrap_or(min);
        let next = current.saturating_add(delta).clamp(min, max);
        self.edit.set_text(next.to_string());
        self.edit.select_all();
        cx.request_redraw();
        true
    }

    /// Starts editing the value of the visible row `index`.
    fn begin_edit(
        &mut self,
        index: usize,
        initial: Option<String>,
        select_all: bool,
        cx: &mut EventCx<'_, M>,
    ) {
        let Some(row) = self.visible_row(index) else {
            return;
        };
        let id = row.id;
        let current = row.display.clone();
        let raw = row.value.as_text().unwrap_or("").to_owned();
        if matches!(row.kind, PropertyKind::Multiline) {
            let text = initial.unwrap_or(raw);
            self.commit(cx);
            self.selected = Some(index);
            self.editing = Some(id);
            self.memo.set_text(text);
            <Memo<M> as WidgetImpl<M>>::focus(&mut self.memo, true, select_all, cx);
            cx.request_redraw();
            return;
        }
        let text = match (&row.kind, initial) {
            (PropertyKind::Text, Some(text)) => text,
            (PropertyKind::Text, None) => current,
            (PropertyKind::Integer { min, .. }, Some(text)) => {
                let text = filter_integer(&text, *min);
                if text.is_empty() {
                    return;
                }
                text
            }
            (PropertyKind::Integer { .. }, None) => current,
            _ => return,
        };
        self.commit(cx);
        self.selected = Some(index);
        self.editing = Some(id);
        self.edit.set_text(text);
        <Edit<M> as WidgetImpl<M>>::focus(&mut self.edit, true, select_all, cx);
        cx.request_redraw();
    }

    /// Commits the inline edit. Text, multiline text and integers only; an unparsable
    /// integer reverts.
    fn commit(&mut self, cx: &mut EventCx<'_, M>) {
        let Some(id) = self.editing.take() else {
            return;
        };
        <Edit<M> as WidgetImpl<M>>::focus(&mut self.edit, false, false, cx);
        <Memo<M> as WidgetImpl<M>>::focus(&mut self.memo, false, false, cx);
        let edit_text = self.edit.text().to_owned();
        let memo_text = self.memo.text().to_owned();
        let change = {
            let Some(row) = row_mut(&mut self.rows, id) else {
                self.sync_editor_text();
                cx.request_redraw();
                return;
            };
            let value = match &row.kind {
                PropertyKind::Text => Some(Value::Text(edit_text)),
                PropertyKind::Multiline => Some(Value::Text(memo_text)),
                PropertyKind::Integer { min, max } => edit_text
                    .trim()
                    .parse::<i32>()
                    .ok()
                    .map(|value| Value::Integer(value.clamp(*min, *max))),
                _ => None,
            };
            match value {
                Some(value) if value != row.value => {
                    row.value = value.clone();
                    row.different = false;
                    row.refresh_display(&self.strings, &self.colors);
                    Some(value)
                }
                _ => None,
            }
        };
        if let (Some(value), Some(message)) = (change, &self.on_change) {
            cx.emit(message(id, value));
        }
        self.sync_editor_text();
        cx.request_redraw();
    }

    /// Cancels the inline edit, putting the old value back.
    fn cancel_edit(&mut self, cx: &mut EventCx<'_, M>) {
        if self.editing.take().is_some() {
            <Edit<M> as WidgetImpl<M>>::focus(&mut self.edit, false, false, cx);
            <Memo<M> as WidgetImpl<M>>::focus(&mut self.memo, false, false, cx);
            self.sync_editor_text();
            cx.request_redraw();
        }
    }

    /// The named colours a colour row offers: its custom palette, or the standard VGA
    /// colours with their localized names.
    fn color_entries(&self, row: &PropertyRow) -> Vec<(String, Color)> {
        if let Some(palette) = &row.color_palette {
            return palette.clone();
        }
        NAMED_COLORS
            .iter()
            .zip(self.colors.names.iter())
            .map(|(color, name)| (name.as_ref().to_owned(), *color))
            .collect()
    }

    /// The choices an open list would show for `row`, or `None` when it has no list. A
    /// colour row appends the "Other..." entry after its named colours.
    fn drop_len(&self, row: &PropertyRow) -> Option<usize> {
        match row.kind {
            PropertyKind::Bool => Some(2),
            PropertyKind::Enum(ref options) => Some(options.len()),
            PropertyKind::Color => Some(self.color_entries(row).len() + 1),
            _ => None,
        }
    }

    fn drop_current(&self, row: &PropertyRow) -> Option<usize> {
        match (&row.kind, &row.value) {
            (PropertyKind::Bool, Value::Bool(value)) => Some(usize::from(!*value)),
            (PropertyKind::Enum(_), Value::Enum(index)) => Some(*index),
            (PropertyKind::Color, Value::Color(color)) => self
                .color_entries(row)
                .iter()
                .position(|(_, value)| value == color),
            _ => None,
        }
    }

    fn drop_item_color(&self, row: &PropertyRow, index: usize) -> Option<Color> {
        match row.kind {
            PropertyKind::Color => self.color_entries(row).get(index).map(|(_, color)| *color),
            _ => None,
        }
    }

    /// Opens the value cell's drop-down list for visible row `index`.
    fn open_drop(&mut self, index: usize, cx: &mut EventCx<'_, M>) {
        let metrics = cx.metrics;
        let style = cx.style;
        let Some(row) = self.visible_row(index) else {
            return;
        };
        let Some(len) = self.drop_len(row) else {
            return;
        };
        if len == 0 {
            return;
        }
        let id = row.id;
        let current = self.drop_current(row);
        self.commit(cx);
        let font = cx.font;
        let font = font.cloned();
        let layout = self.sync(font.as_ref(), style, &metrics);
        let row_rect = self.row_rect(&layout, index);
        let value = Rect::new(
            layout.value_x,
            row_rect.y,
            (layout.rows.right() - layout.value_x).max(1),
            row_rect.height,
        );
        let rows = len.min(DROP_ROWS) as i32;
        let size = Size::new(value.width.max(90), rows * layout.row_height + 2);
        let mut core = ListCore::new(Rows::Count(len));
        core.fit(rows * layout.row_height, layout.row_height);
        core.select(current);
        // Show the current item, with as many following items as fit.
        if let Some(current) = current {
            core.scroll
                .set_pos(current.saturating_sub(1).min(len.saturating_sub(DROP_ROWS)) as i32);
        }
        self.drop = Some(DropList {
            row: id,
            core,
            size,
        });
        cx.open_popup(value, size);
        cx.request_redraw();
    }

    /// Closes the drop-down list, picking the highlighted row when `commit` is set.
    fn close_drop(&mut self, commit: bool, cx: &mut EventCx<'_, M>) {
        let Some(drop) = self.drop.take() else {
            return;
        };
        cx.close_popup();
        let mut other = false;
        if commit {
            let entries = self
                .row_by_id(drop.row)
                .filter(|row| matches!(row.kind, PropertyKind::Color))
                .map(|row| self.color_entries(row))
                .unwrap_or_default();
            let change = {
                let Some(row) = row_mut(&mut self.rows, drop.row) else {
                    cx.request_redraw();
                    return;
                };
                let picked = drop.core.selection();
                let value = match (&row.kind, picked) {
                    (PropertyKind::Bool, Some(index)) => Some(Value::Bool(index == 0)),
                    (PropertyKind::Enum(_), Some(index)) => Some(Value::Enum(index)),
                    (PropertyKind::Color, Some(index)) => {
                        if index >= entries.len() {
                            other = true;
                            None
                        } else {
                            entries.get(index).map(|(_, color)| Value::Color(*color))
                        }
                    }
                    _ => None,
                };
                match value {
                    Some(value) if value != row.value => {
                        row.value = value.clone();
                        row.different = false;
                        row.refresh_display(&self.strings, &self.colors);
                        Some(value)
                    }
                    _ => None,
                }
            };
            if let (Some(value), Some(message)) = (change, &self.on_change) {
                cx.emit(message(drop.row, value));
            }
            if other {
                self.activate(drop.row, cx);
            }
        }
        cx.request_redraw();
    }

    /// An open drop-down's rows area and scroll bar, relative to the popup.
    fn drop_area(&self, metrics: &ThemeMetrics, row_h: i32) -> (Rect, Option<Rect>) {
        let Some(drop) = &self.drop else {
            return (Rect::default(), None);
        };
        let inner = Rect::from_origin_size(Point::default(), drop.size).inset(1);
        let bar = metrics.scrollbar_size.max(1);
        let scrolling =
            drop.len() as i64 * i64::from(row_h) > i64::from(inner.height) && inner.width > bar;
        if scrolling {
            (
                Rect::new(inner.x, inner.y, inner.width - bar, inner.height),
                Some(Rect::new(inner.right() - bar, inner.y, bar, inner.height)),
            )
        } else {
            (inner, None)
        }
    }

    /// The keys of an open drop-down list.
    fn drop_key(&mut self, event: &KeyEvent, cx: &mut EventCx<'_, M>) -> bool {
        let m = event.modifiers;
        if event.key == Key::Escape
            || event.key == Key::Tab
            || (m.alt && matches!(event.key, Key::Up | Key::Down))
        {
            self.close_drop(false, cx);
            return true;
        }
        if event.key == Key::Enter {
            self.close_drop(true, cx);
            return true;
        }
        let Some(drop) = self.drop.as_mut() else {
            return false;
        };
        match drop.core.key(event) {
            Some(changed) => {
                if changed.redraw {
                    cx.redraw_popup();
                }
                true
            }
            None => false,
        }
    }

    /// Enter on a selected row: edit text, toggle, open a list or activate an ellipsis.
    fn enter_row(&mut self, index: usize, cx: &mut EventCx<'_, M>) {
        let Some(row) = self.visible_row(index) else {
            return;
        };
        let id = row.id;
        let kind = row.kind.clone();
        let has_children = !row.children.is_empty();
        match kind {
            PropertyKind::Text | PropertyKind::Integer { .. } | PropertyKind::Multiline => {
                self.begin_edit(index, None, true, cx);
            }
            PropertyKind::Bool => self.toggle_bool(index, cx),
            PropertyKind::Enum(_) | PropertyKind::Color => self.open_drop(index, cx),
            PropertyKind::Ellipsis | PropertyKind::Picture => self.activate(id, cx),
            PropertyKind::Set | PropertyKind::ReadOnly | PropertyKind::Category => {
                if has_children {
                    self.toggle_expand(index, cx);
                }
            }
        }
    }

    /// A double-click on a value: booleans toggle, enums cycle, ellipses activate.
    fn double_click(&mut self, index: usize, cx: &mut EventCx<'_, M>) {
        let Some(row) = self.visible_row(index) else {
            return;
        };
        let id = row.id;
        match &row.kind {
            PropertyKind::Bool => self.toggle_bool(index, cx),
            PropertyKind::Enum(options) => {
                if options.is_empty() {
                    return;
                }
                let next = (row.value.as_index().unwrap_or(0) + 1) % options.len();
                self.set_user_value(index, Value::Enum(next), cx);
            }
            PropertyKind::Color => self.open_drop(index, cx),
            PropertyKind::Ellipsis | PropertyKind::Picture => self.activate(id, cx),
            PropertyKind::Text | PropertyKind::Integer { .. } | PropertyKind::Multiline => {
                self.begin_edit(index, None, true, cx);
            }
            PropertyKind::Set | PropertyKind::ReadOnly | PropertyKind::Category => {
                if !row.children.is_empty() {
                    self.toggle_expand(index, cx);
                }
            }
        }
    }

    fn toggle_bool(&mut self, index: usize, cx: &mut EventCx<'_, M>) {
        let Some(value) = self.visible_row(index).and_then(|row| row.value.as_bool()) else {
            return;
        };
        self.set_user_value(index, Value::Bool(!value), cx);
    }

    /// Sets a row's value as the user did: sends `on_change` when it differs.
    fn set_user_value(&mut self, index: usize, value: Value, cx: &mut EventCx<'_, M>) {
        let Some(row) = self.visible_row(index) else {
            return;
        };
        let id = row.id;
        let change = {
            let Some(row) = row_mut(&mut self.rows, id) else {
                return;
            };
            if row.value == value {
                None
            } else {
                row.value = value.clone();
                row.different = false;
                row.refresh_display(&self.strings, &self.colors);
                Some(value)
            }
        };
        if let (Some(value), Some(message)) = (change, &self.on_change) {
            cx.emit(message(id, value));
        }
        cx.request_redraw();
    }

    fn activate(&mut self, id: PropertyId, cx: &mut EventCx<'_, M>) {
        if let Some(message) = &self.on_activate {
            cx.emit(message(id));
        }
        cx.request_redraw();
    }

    fn toggle_expand(&mut self, index: usize, cx: &mut EventCx<'_, M>) {
        let Some(row) = self.visible_row(index) else {
            return;
        };
        if row.children.is_empty() {
            return;
        }
        let id = row.id;
        let expanded = !row.is_expanded();
        self.expand(id, expanded);
        cx.request_redraw();
    }

    fn expand_row(&mut self, index: usize, expand: bool, cx: &mut EventCx<'_, M>) {
        let Some(row) = self.visible_row(index) else {
            return;
        };
        let id = row.id;
        if !row.children.is_empty() && row.is_expanded() != expand {
            self.expand(id, expand);
            cx.request_redraw();
        }
    }

    /// The row of a value cell at `y` (widget coordinates), if any.
    fn row_at_y(&self, layout: &Layout, y: i32) -> Option<usize> {
        if y < layout.rows.y || y >= layout.rows.bottom() {
            return None;
        }
        let base = layout.row_height.max(1);
        let offset = y - layout.rows.y + self.scroll.pos().max(0);
        let mut top = 0;
        for index in 0..self.visible.len() {
            let height = self
                .visible_row(index)
                .map_or(base, |row| self.row_height_for(row, base));
            if offset >= top && offset < top + height {
                return Some(index);
            }
            top += height;
        }
        None
    }

    fn row_rect(&self, layout: &Layout, index: usize) -> Rect {
        let base = layout.row_height.max(1);
        let y = layout.rows.y + self.row_offset(index, base) - self.scroll.pos().max(0);
        let height = self
            .visible_row(index)
            .map_or(base, |row| self.row_height_for(row, base));
        Rect::new(layout.rows.x, y, layout.rows.width, height)
    }

    fn name_cell(&self, layout: &Layout, index: usize) -> Rect {
        let row = self.row_rect(layout, index);
        Rect::new(row.x, row.y, layout.divider - row.x, row.height)
    }

    fn value_cell(&self, layout: &Layout, index: usize) -> Rect {
        let row = self.row_rect(layout, index);
        Rect::new(
            layout.value_x,
            row.y,
            (row.right() - layout.value_x).max(1),
            row.height,
        )
    }

    fn drop_button(&self, cell: Rect, metrics: &ThemeMetrics) -> Rect {
        // The button is drawn inside the selected row's editor; the hit area is the
        // right-hand end of the value cell, wide enough for the 16 px button and its border.
        let width = (metrics.combo_button_width + 4).min(cell.width).max(1);
        Rect::new(cell.right() - width, cell.y, width, cell.height)
    }

    fn ellipsis_button(cell: Rect) -> Rect {
        let width = 16.min(cell.width).max(1);
        Rect::new(
            cell.right() - width - 1,
            cell.y + 1,
            width,
            (cell.height - 2).max(1),
        )
    }

    /// The colour row's `…` button, left of its drop button.
    fn color_dialog_button(cell: Rect, metrics: &ThemeMetrics) -> Rect {
        let drop = Self::drop_button_static(cell, metrics);
        let width = 16.min((drop.x - cell.x).max(1));
        Rect::new(drop.x - width, cell.y + 1, width, (cell.height - 2).max(1))
    }

    fn drop_button_static(cell: Rect, metrics: &ThemeMetrics) -> Rect {
        let width = (metrics.combo_button_width + 4).min(cell.width).max(1);
        Rect::new(cell.right() - width, cell.y, width, cell.height)
    }

    /// An inline spin row's two buttons.
    fn spin_buttons(cell: Rect) -> (Rect, Rect) {
        let width = SPIN_WIDTH.min(cell.width).max(1);
        let x = cell.right() - width;
        let top = (cell.height - 2).max(2);
        let half = top / 2;
        (
            Rect::new(x, cell.y + 1, width, half),
            Rect::new(x, cell.y + 1 + half, width, top - half),
        )
    }

    fn paint_spin_buttons(cx: &mut PaintCx<'_>, cell: Rect, enabled: bool) {
        let (up, down) = Self::spin_buttons(cell);
        for (name, rect, glyph) in [
            ("Spin.Up.Normal", up, &crate::scroll::UP),
            ("Spin.Down.Normal", down, &crate::scroll::DOWN),
        ] {
            let name = if enabled {
                name
            } else {
                match name {
                    "Spin.Up.Normal" => "Spin.Up.Disabled",
                    _ => "Spin.Down.Disabled",
                }
            };
            if !cx.nine_slice_named(name, rect) {
                crate::scroll::arrow_button(cx, rect, glyph, false, enabled);
            }
        }
    }

    fn expander_box(&self, layout: &Layout, index: usize, metrics: &ThemeMetrics) -> Option<Rect> {
        let visible = self.visible_row_ref(index)?;
        let row = self.visible_row(index)?;
        if row.children.is_empty() {
            return None;
        }
        let box_size = metrics.tree_box.max(9);
        let rect = self.row_rect(layout, index);
        Some(Rect::new(
            rect.x + 2 + i32::from(visible.depth) * INDENT,
            rect.y + (rect.height - box_size) / 2,
            box_size,
            box_size,
        ))
    }

    fn paint_drop_button(&self, cx: &mut PaintCx<'_>, rect: Rect, enabled: bool) {
        let (name, arrow) = if enabled {
            ("ComboBox.DropButton.Normal", "ComboBox.Arrow.Normal")
        } else {
            ("ComboBox.DropButton.Disabled", "ComboBox.Arrow.Disabled")
        };
        if cx.nine_slice_named(name, rect) {
            // The arrow is a TrueSize glyph; the button behind it stretches.
            cx.nine_slice_named(arrow, rect);
        } else {
            let face = cx.scheme.button_face;
            cx.list().fill_rect(rect, face);
            cx.edge(rect, Edge::Raised);
            crate::scroll::arrow_button(cx, rect, &crate::scroll::DOWN, false, enabled);
        }
    }

    fn paint_ellipsis_button(&self, cx: &mut PaintCx<'_>, rect: Rect, enabled: bool) {
        if !cx.nine_slice_named("Button.PushButton.Normal", rect) {
            let face = cx.scheme.button_face;
            cx.list().fill_rect(rect, face);
            cx.edge(rect, Edge::Raised);
        }
        let color = if enabled {
            cx.scheme.button_text
        } else {
            cx.scheme.gray_text
        };
        let y = rect.y + rect.height / 2;
        let x = rect.x + (rect.width - 5) / 2;
        for dot in 0..3 {
            cx.list().fill_rect(Rect::new(x + dot * 2, y, 1, 1), color);
        }
    }

    fn paint_expander(&self, cx: &mut PaintCx<'_>, rect: Rect, expanded: bool, enabled: bool) {
        let s = cx.scheme;
        let name = if expanded {
            "TreeView.Glyph.Open"
        } else {
            "TreeView.Glyph.Closed"
        };
        if !cx.nine_slice_named(name, rect) {
            cx.list().fill_rect(rect, s.window);
            cx.frame_rect(rect, s.button_shadow);
            let center = Point::new(rect.x + rect.width / 2, rect.y + rect.height / 2);
            let color = if enabled { s.window_text } else { s.gray_text };
            cx.list()
                .fill_rect(Rect::new(center.x - 2, center.y, 5, 1), color);
            if !expanded {
                cx.list()
                    .fill_rect(Rect::new(center.x, center.y - 2, 1, 5), color);
            }
        }
    }

    /// The selected value cell's passive inline editor for drop-down and ellipsis rows: a
    /// white field with the value in the window-text colour and the button inside it.
    fn paint_value_editor(
        &self,
        cx: &mut PaintCx<'_>,
        row: &PropertyRow,
        cell: Rect,
        enabled: bool,
    ) {
        let s = cx.scheme;
        let metrics = *cx.metrics();
        let font = cx.text.font;
        let style = cx.ui_style();
        let part = if matches!(row.kind, PropertyKind::Ellipsis)
            || (matches!(row.kind, PropertyKind::Integer { .. }) && row.has_spin())
        {
            "Edit.Field.Normal"
        } else {
            "ComboBox.Field.Normal"
        };
        let themed = cx.nine_slice_named(part, cell);
        let (inner, pad) = if themed {
            let margins = cx.content_margins_named(part);
            (
                Rect::new(
                    cell.x + margins.left,
                    cell.y + margins.top,
                    (cell.width - margins.left - margins.right).max(1),
                    (cell.height - margins.top - margins.bottom).max(1),
                ),
                0,
            )
        } else {
            cx.list().fill_rect(cell, s.window);
            cx.edge(cell, Edge::Sunken);
            (cell.inset(BORDER), 1)
        };
        let color = if enabled { s.window_text } else { s.gray_text };
        let mut text_left = inner.x + pad;
        let mut text_width = (inner.right() - text_left).max(0);
        if let Some(image) = &row.image {
            let rect = Rect::new(inner.x + pad, inner.y + (inner.height - 16) / 2, 16, 16);
            cx.image(rect, image);
            text_left = rect.right() + 4;
            text_width = (inner.right() - text_left - TEXT_PAD).max(0);
        }
        match &row.kind {
            PropertyKind::Bool | PropertyKind::Enum(_) | PropertyKind::Color => {
                let mut right = inner.right();
                if matches!(row.kind, PropertyKind::Color) && row.dialog {
                    let width = 16.min(inner.width).max(1);
                    let button = Rect::new(right - width, inner.y, width, inner.height);
                    right = button.x;
                    self.paint_ellipsis_button(cx, button, enabled);
                }
                let width = metrics
                    .combo_button_width
                    .min((right - inner.x).max(1))
                    .max(1);
                let button = Rect::new(right - width, inner.y, width, inner.height);
                text_width = (button.x - text_left - TEXT_PAD).max(0);
                if let Some(swatch) = row.value.as_color()
                    && !row.different
                {
                    let rect = Rect::new(inner.x + pad, inner.y + (inner.height - 12) / 2, 12, 12);
                    cx.list().fill_rect(rect, swatch);
                    cx.frame_rect(rect, color);
                    text_left = rect.right() + 4;
                    text_width = (button.x - text_left - pad).max(0);
                }
                self.paint_drop_button(cx, button, enabled);
            }
            PropertyKind::Ellipsis => {
                let width = 16.min(inner.width).max(1);
                let button = Rect::new(inner.right() - width, inner.y, width, inner.height);
                text_width = (button.x - text_left - 1).max(0);
                self.paint_ellipsis_button(cx, button, enabled);
            }
            PropertyKind::Integer { .. } if row.has_spin() => {
                let (up, _down) = Self::spin_buttons(cell);
                text_width = (up.x - text_left - pad).max(0);
                Self::paint_spin_buttons(cx, cell, enabled);
            }
            _ => {}
        }
        let text = ellipsize(font, &row.display, text_width, style);
        let line = measure(font, "Ag", style).height;
        // Centre the line in the cell and clip to the cell edge, not the sunken inner rect:
        // the inner rect is 12 px tall in Classic, one pixel shorter than the glyph line, and
        // clipped the lower edge (the descender of "Theme Navy").
        let text_y = cell.y + ((cell.height - line) / 2).max(0);
        let origin = Point::new(text_left, text_y);
        cx.list().push_clip(cell);
        cx.text(origin, &text, color, style, None);
        cx.list().pop_clip();
    }

    /// Whether any top-level row is a category (the VS2002 categorized view), which paints
    /// white property rows and grey category bands.
    fn has_categories(&self) -> bool {
        self.rows
            .iter()
            .any(|row| matches!(row.kind, PropertyKind::Category))
    }

    /// A picture row: the app's image drawn fitted inside the value cell, with a `…`
    /// button at the right.
    fn paint_picture_value(
        &self,
        cx: &mut PaintCx<'_>,
        row: &PropertyRow,
        cell: Rect,
        enabled: bool,
    ) {
        let s = cx.scheme;
        let button = Self::ellipsis_button(cell);
        let area = Rect::new(
            cell.x + 2,
            cell.y + 2,
            (button.x - cell.x - 4).max(1),
            (cell.height - 4).max(1),
        );
        cx.list().fill_rect(area, s.window);
        cx.edge(area, Edge::Sunken);
        if let Some(image) = row.value.as_picture() {
            let inner = area.inset(BORDER);
            let (iw, ih) = (image.width().max(1) as i32, image.height().max(1) as i32);
            // Fit the picture inside the area, preserving its aspect ratio.
            let scale = (inner.width as f64 / iw as f64)
                .min(inner.height as f64 / ih as f64)
                .max(0.0);
            let width = ((iw as f64 * scale).round() as i32).clamp(1, inner.width.max(1));
            let height = ((ih as f64 * scale).round() as i32).clamp(1, inner.height.max(1));
            let dest = Rect::new(
                inner.x + (inner.width - width) / 2,
                inner.y + (inner.height - height) / 2,
                width,
                height,
            );
            let source = Rect::from_origin_size(Point::default(), image.size());
            cx.list().push_clip(inner);
            cx.image_part(dest, image, source, Color::rgb(0xffffff));
            cx.list().pop_clip();
        }
        self.paint_ellipsis_button(cx, button, enabled);
    }

    /// A multiline text row: a sunken field with its lines, or the inline memo while it is
    /// being edited.
    fn paint_multiline_value(
        &self,
        cx: &mut PaintCx<'_>,
        row: &PropertyRow,
        cell: Rect,
        enabled: bool,
        editing: bool,
    ) {
        if editing {
            let old_rect = cx.rect;
            let old_focused = cx.focused;
            cx.rect = cell;
            cx.focused = old_focused;
            <Memo<M> as WidgetImpl<M>>::paint(&self.memo, cx);
            cx.focused = old_focused;
            cx.rect = old_rect;
            return;
        }
        let s = cx.scheme;
        let style = cx.ui_style();
        let font = cx.text.font;
        cx.list()
            .fill_rect(cell, if enabled { s.window } else { s.button_face });
        cx.edge(cell, Edge::Sunken);
        let inner = cell.inset(BORDER);
        let line = measure(font, "Ag", style).height.max(1);
        let color = if enabled {
            if self.has_categories() {
                s.window_text
            } else {
                s.value_text
            }
        } else {
            s.gray_text
        };
        cx.list().push_clip(inner);
        let mut y = inner.y;
        for text in row.display.split('\n') {
            if y + line > inner.bottom() + 1 {
                break;
            }
            let fitted = ellipsize(font, text, inner.width.max(0), style);
            cx.text(Point::new(inner.x + 1, y), &fitted, color, style, None);
            y += line;
        }
        cx.list().pop_clip();
    }

    fn paint_value(
        &self,
        cx: &mut PaintCx<'_>,
        row: &PropertyRow,
        cell: Rect,
        enabled: bool,
        categorized: bool,
    ) {
        let s = cx.scheme;
        let font = cx.text.font;
        let style = cx.ui_style();
        let grey = !enabled || matches!(row.kind, PropertyKind::ReadOnly);
        // The CB5 inspector draws values navy on the button face; the VS2002 categorized
        // view draws them in the window-text colour on a white field.
        let color = if grey {
            s.gray_text
        } else if categorized {
            s.window_text
        } else {
            s.value_text
        };
        let mut text_left = cell.x + TEXT_PAD;
        if let Some(image) = &row.image {
            let rect = Rect::new(cell.x + TEXT_PAD, cell.y + (cell.height - 16) / 2, 16, 16);
            cx.image(rect, image);
            text_left = rect.right() + 4;
        }
        if let Some(swatch) = row.value.as_color()
            && !row.different
        {
            let rect = Rect::new(cell.x + TEXT_PAD, cell.y + (cell.height - 12) / 2, 12, 12);
            cx.list().fill_rect(rect, swatch);
            cx.frame_rect(rect, color);
            text_left = rect.right() + 4;
        }
        let text_width = (cell.right() - text_left - TEXT_PAD).max(0);
        let text = ellipsize(font, &row.display, text_width, style);
        let height = measure(font, "Ag", style).height;
        let origin = Point::new(text_left, cell.y + (cell.height - height) / 2);
        cx.list().push_clip(cell);
        cx.text(origin, &text, color, style, None);
        cx.list().pop_clip();
    }

    /// The selected name cell's sunken 3D frame: outer shadow/highlight, inner
    /// window-frame/face, as the 2002 inspectors draw it (derived; see the M4 notes).
    fn paint_name_frame(cx: &mut PaintCx<'_>, rect: Rect) {
        let s = cx.scheme;
        crate::theme::classic::ring(cx.list(), rect, [s.button_shadow, s.button_highlight]);
        crate::theme::classic::ring(cx.list(), rect.inset(1), [s.window_frame, s.button_face]);
    }

    fn paint_row_separator(cx: &mut PaintCx<'_>, rect: Rect) {
        let color = cx.scheme.button_shadow;
        if cx.part_named("ListView.Field.Normal").is_some() {
            // The data themes draw a solid light 3D line.
            cx.list().fill_rect(rect, color);
        } else {
            // Classic draws a light-grey dotted line between rows (derived from CB5).
            let list = cx.list();
            let mut x = rect.x;
            while x < rect.right() {
                list.fill_rect(Rect::new(x, rect.y, 1, 1), color);
                x += 2;
            }
        }
    }

    /// The description pane under the rows: the selected row's name in bold over its wrapped
    /// description, on the window background with an etched line above (VS2002's Properties
    /// window; the height is derived from the 2003 screenshots).
    fn paint_description(&self, cx: &mut PaintCx<'_>, pane: Rect) {
        let s = cx.scheme;
        let style = cx.ui_style();
        let bold = TextStyle {
            bold: true,
            ..style
        };
        cx.list().fill_rect(pane, s.window);
        cx.list()
            .fill_rect(Rect::new(pane.x, pane.y, pane.width, 1), s.button_shadow);
        cx.list().fill_rect(
            Rect::new(pane.x, pane.y + 1, pane.width, 1),
            s.button_highlight,
        );
        let Some(row) = self.selected.and_then(|index| self.visible_row(index)) else {
            return;
        };
        let pad = TEXT_PAD + 1;
        let line = measure(cx.text.font, "Ag", style).height.max(1);
        let name = ellipsize(cx.text.font, &row.name, (pane.width - 2 * pad).max(0), bold);
        cx.list().push_clip(pane);
        cx.text(
            Point::new(pane.x + pad, pane.y + TEXT_PAD + 1),
            &name,
            s.window_text,
            bold,
            None,
        );
        let Some(text) = row.description() else {
            cx.list().pop_clip();
            return;
        };
        let left = pane.x + pad;
        let right = pane.right() - pad;
        let mut y = pane.y + TEXT_PAD + 1 + line + 2;
        let mut x = left;
        let space = measure(cx.text.font, " ", style).width;
        for word in text.split_whitespace() {
            let width = measure(cx.text.font, word, style).width;
            if x > left && x + width > right {
                x = left;
                y += line;
            }
            if y + line > pane.bottom() - 2 {
                break;
            }
            let drawn = cx.text(Point::new(x, y), word, s.window_text, style, None);
            x += drawn + space;
        }
        cx.list().pop_clip();
    }

    fn paint_grid(&self, cx: &mut PaintCx<'_>) {
        let s = cx.scheme;
        let metrics = *cx.metrics();
        let style = cx.ui_style();
        let rect = cx.rect;
        // A categorized grid is the VS2002 Properties window: white property rows with grey
        // category bands. A flat grid keeps the CB5 Object Inspector's button-face field.
        let categorized = self.has_categories();
        if !cx.nine_slice_named("ListView.Field.Normal", rect) {
            // Classic's Object Inspector is a clBtnFace grid; XP and Vista keep the
            // window-coloured field (the VS2002-era look). See the M4 notes.
            cx.list()
                .fill_rect(rect, if categorized { s.window } else { s.button_face });
            cx.edge(rect, Edge::Sunken);
        }
        let layout = self.layout(cx.text.font, style, &metrics);
        let origin = rect.origin();
        let rows = layout.rows.translate(origin);
        let divider_x = layout.divider + origin.x;
        let value_x = layout.value_x + origin.x;
        // The divider goes over the rows' ends, so it stays continuous through the dotted
        // row separators; the selected name frame and inline editor stop short of it.
        let divider = Rect::new(divider_x, rows.y, DIVIDER, rows.height);

        let base = layout.row_height.max(1);
        let heights = self.visible_heights(base);
        let total: i32 = heights.iter().fold(0i32, |sum, h| sum.saturating_add(*h));
        // A local copy keeps the range right even before the next event syncs it.
        let mut scroll = self.scroll;
        scroll.set_range(total, rows.height.max(1));
        let scroll_top = scroll.pos().max(0);
        let editing_index = self.editing.and_then(|id| self.visible_index(id));
        let line_height = measure(cx.text.font, "Ag", style).height;

        cx.list().push_clip(rows);
        let mut y = rows.y - scroll_top;
        for index in 0..self.visible.len() {
            let row_h = heights.get(index).copied().unwrap_or(base);
            let row_y = y;
            y += row_h;
            if row_y + row_h <= rows.y || row_y >= rows.bottom() {
                continue;
            }
            let Some(visible) = self.visible_row_ref(index) else {
                continue;
            };
            let Some(row) = self.visible_row(index) else {
                continue;
            };
            let name = Rect::new(rows.x, row_y, divider_x - rows.x, row_h);
            let value = Rect::new(value_x, row_y, (rows.right() - value_x).max(1), row_h);
            let enabled = self.base.enabled && !matches!(row.kind, PropertyKind::ReadOnly);
            let selected = self.selected == Some(index);
            let category = matches!(row.kind, PropertyKind::Category);
            let name_color = if category {
                s.gray_text
            } else if enabled {
                s.window_text
            } else {
                s.gray_text
            };

            if category {
                // VS2002's categorized view paints the header as a full-width face band
                // with no divider between its two columns.
                cx.list()
                    .fill_rect(Rect::new(rows.x, row_y, rows.width, row_h), s.button_face);
            }

            // The dotted/etched line between rows, under the text.
            if !category && index + 1 < self.visible.len() {
                Self::paint_row_separator(cx, Rect::new(rows.x, row_y + row_h - 1, rows.width, 1));
            }

            if selected && !category {
                Self::paint_name_frame(cx, name);
            }

            let indent = i32::from(visible.depth) * INDENT;
            let expander = self.expander_box(&layout, index, &metrics).map(|box_rect| {
                Rect::new(
                    box_rect.x + origin.x,
                    row_y + (row_h - box_rect.height) / 2,
                    box_rect.width,
                    box_rect.height,
                )
            });
            let name_x = if let Some(box_rect) = expander {
                self.paint_expander(cx, box_rect, row.is_expanded(), enabled);
                box_rect.right() + TEXT_PAD
            } else {
                name.x + TEXT_PAD + indent
            };
            // Changed properties draw their name bold.
            let name_style = if row.is_changed() {
                TextStyle {
                    bold: true,
                    ..style
                }
            } else {
                style
            };
            let name_text = ellipsize(
                cx.text.font,
                &row.name,
                (name.right() - name_x - TEXT_PAD).max(0),
                name_style,
            );
            let name_origin = Point::new(name_x, row_y + (row_h - line_height) / 2);
            cx.list()
                .push_clip(Rect::new(name.x, row_y, name.width, row_h));
            cx.text(name_origin, &name_text, name_color, name_style, None);
            cx.list().pop_clip();

            if category {
                continue;
            }

            let editable_text =
                matches!(row.kind, PropertyKind::Text | PropertyKind::Integer { .. });
            let has_editor_button = matches!(
                row.kind,
                PropertyKind::Bool
                    | PropertyKind::Enum(_)
                    | PropertyKind::Color
                    | PropertyKind::Ellipsis
            );
            if matches!(row.kind, PropertyKind::Picture) {
                self.paint_picture_value(cx, row, value, enabled);
            } else if matches!(row.kind, PropertyKind::Multiline) {
                if selected && enabled && editing_index == Some(index) {
                    self.editor_rect.set(value);
                }
                self.paint_multiline_value(
                    cx,
                    row,
                    value,
                    enabled,
                    selected && enabled && editing_index == Some(index),
                );
            } else if selected && enabled && editable_text {
                let editor = if row.has_spin() {
                    let (up, _down) = Self::spin_buttons(value);
                    Rect::new(value.x, value.y, (up.x - value.x).max(1), value.height)
                } else {
                    value
                };
                self.editor_rect.set(editor);
                let old_rect = cx.rect;
                let old_focused = cx.focused;
                cx.rect = editor;
                // The editor's caret only while it has an edit session; a selected row
                // still shows the white editor, just without a caret.
                cx.focused = old_focused && editing_index == Some(index);
                <Edit<M> as WidgetImpl<M>>::paint(&self.edit, cx);
                cx.focused = old_focused;
                cx.rect = old_rect;
                if row.has_spin() {
                    Self::paint_spin_buttons(cx, value, enabled);
                }
            } else if selected && enabled && has_editor_button {
                self.paint_value_editor(cx, row, value, enabled);
            } else {
                self.paint_value(cx, row, value, enabled, categorized);
            }
        }
        cx.list().pop_clip();

        if let Some(bar) = layout.vbar {
            let mut scroll = scroll;
            scroll.enabled = self.base.enabled;
            scroll.paint(cx, bar.translate(origin));
        }
        cx.edge(divider, Edge::Etched);
        if let Some(pane) = layout.description {
            self.paint_description(cx, pane.translate(origin));
        }
    }
}

impl<M: 'static> Default for PropertyGrid<M> {
    fn default() -> Self {
        Self::new()
    }
}

impl<M: 'static> WidgetImpl<M> for PropertyGrid<M> {
    fn base(&self) -> &Base {
        &self.base
    }

    fn base_mut(&mut self) -> &mut Base {
        &mut self.base
    }

    fn localize(&mut self, strings: &crate::strings::Strings, _locale: &crate::strings::Locale) {
        let grid_changed = self.strings != strings.property_grid;
        let colors_changed = self.colors != strings.colors;
        if grid_changed {
            self.strings = strings.property_grid.clone();
        }
        if colors_changed {
            self.colors = strings.colors.clone();
        }
        if grid_changed || colors_changed {
            refresh_rows_display(&mut self.rows, &self.strings, &self.colors);
            self.sync_editor_text();
        }
    }

    fn accessible(&self) -> Accessible {
        let mut value = None;
        let mut checked = None;
        if let Some(row) = self.selected.and_then(|index| self.visible_row(index)) {
            if matches!(row.kind, PropertyKind::Category) {
                value = Some(row.name.clone());
            } else {
                value = Some(format!("{} = {}", row.name, row.display));
            }
            if matches!(row.kind, PropertyKind::Bool) {
                checked = row.value.as_bool().map(|value| {
                    if value {
                        crate::widgets::CheckState::Checked
                    } else {
                        crate::widgets::CheckState::Unchecked
                    }
                });
            }
        }
        Accessible {
            role: Role::PropertyGrid,
            name: self.accessible_name.clone(),
            value,
            checked,
            description: None,
        }
    }

    fn focusable(&self) -> bool {
        true
    }

    fn wants(&self) -> Wants {
        Wants {
            keys_first: false,
            arrows: true,
            chars: true,
            all_keys: self.editing.is_some() || self.drop.is_some(),
            enter: true,
            tabs: false,
        }
    }

    fn has_caret(&self) -> bool {
        self.editing.is_some()
    }

    fn caret(&self) -> Option<Rect> {
        let id = self.editing?;
        let cell = self.editor_rect.get();
        let multiline = self
            .row_by_id(id)
            .is_some_and(|row| matches!(row.kind, PropertyKind::Multiline));
        if multiline {
            <Memo<M> as WidgetImpl<M>>::caret(&self.memo)
                .map(|caret| caret.translate(cell.origin()))
        } else {
            <Edit<M> as WidgetImpl<M>>::caret(&self.edit)
                .map(|caret| caret.translate(cell.origin()))
        }
    }

    fn cursor(&self, point: Point) -> crate::widget::Cursor {
        if self.dragging || (point.x - self.last_divider.get()).abs() <= 3 {
            crate::widget::Cursor::ResizeHorizontal
        } else {
            crate::widget::Cursor::Arrow
        }
    }

    fn pointer(&mut self, event: PointerEvent, cx: &mut EventCx<'_, M>) {
        let metrics = cx.metrics;
        let style = cx.style;
        let font = cx.font.cloned();
        let layout = self.sync(font.as_ref(), style, &metrics);

        if self.dragging {
            match event.kind {
                PointerKind::Move => {
                    let max = (layout.rows.width - MIN_VALUE).max(MIN_NAME);
                    let width = (event.position.x - layout.rows.x - self.drag_offset)
                        .clamp(MIN_NAME.min(max), max);
                    if width != self.name_width {
                        self.name_width = width;
                        cx.request_redraw();
                    }
                }
                PointerKind::Up => {
                    self.dragging = false;
                    cx.request_redraw();
                }
                _ => {}
            }
            return;
        }

        let in_rows = event.position.y >= layout.rows.y
            && event.position.y < layout.rows.bottom()
            && event.position.x >= layout.rows.x
            && event.position.x < layout.rows.right();
        if event.kind == PointerKind::Down
            && self.base.enabled
            && in_rows
            && (event.position.x - layout.divider).abs() <= 3
        {
            self.dragging = true;
            self.drag_offset = event.position.x - layout.divider;
            cx.request_redraw();
            return;
        }

        if let Some(bar) = layout.vbar
            && (self.scroll.is_pressed()
                || (event.kind == PointerKind::Down && bar.contains(event.position)))
        {
            if self.scroll.pointer(bar, event, cx) {
                cx.request_redraw();
            }
            return;
        }

        if event.kind != PointerKind::Down {
            return;
        }
        let Some(index) = self.row_at_y(&layout, event.position.y) else {
            return;
        };
        if let Some(box_rect) = self.expander_box(&layout, index, &metrics)
            && box_rect.contains(event.position)
        {
            self.move_selection(index, cx);
            self.toggle_expand(index, cx);
            return;
        }
        let Some((id, kind, has_children)) = self
            .visible_row(index)
            .map(|row| (row.id, row.kind.clone(), !row.children.is_empty()))
        else {
            return;
        };
        let was_selected = self.selected == Some(index);
        let name_cell = self.name_cell(&layout, index);
        let value_cell = self.value_cell(&layout, index);
        if name_cell.contains(event.position) {
            self.move_selection(index, cx);
            if event.clicks >= 2 && has_children {
                self.toggle_expand(index, cx);
            }
            return;
        }
        if !value_cell.contains(event.position) {
            return;
        }
        self.move_selection(index, cx);
        if self.editing == Some(id) {
            if matches!(kind, PropertyKind::Multiline) {
                let mut local = event;
                local.position = event.position - value_cell.origin();
                self.editor_rect.set(value_cell);
                <Memo<M> as WidgetImpl<M>>::pointer(&mut self.memo, local, cx);
                cx.request_redraw();
                return;
            }
            let row_has_spin = self.visible_row(index).is_some_and(PropertyRow::has_spin);
            if row_has_spin {
                let (up, down) = Self::spin_buttons(value_cell);
                if up.contains(event.position) {
                    self.step_editing_spin(1, cx);
                    return;
                }
                if down.contains(event.position) {
                    self.step_editing_spin(-1, cx);
                    return;
                }
            }
            let mut local = event;
            let editor = if row_has_spin {
                let (up, _down) = Self::spin_buttons(value_cell);
                Rect::new(
                    value_cell.x,
                    value_cell.y,
                    (up.x - value_cell.x).max(1),
                    value_cell.height,
                )
            } else {
                value_cell
            };
            local.position = event.position - editor.origin();
            <Edit<M> as WidgetImpl<M>>::pointer(&mut self.edit, local, cx);
            cx.request_redraw();
            return;
        }
        match kind {
            PropertyKind::Bool | PropertyKind::Enum(_) | PropertyKind::Color => {
                let wants_dialog = self.visible_row(index).is_some_and(|row| row.has_dialog());
                if matches!(kind, PropertyKind::Color) && wants_dialog {
                    let ellipsis = Self::color_dialog_button(value_cell, &metrics);
                    if was_selected && ellipsis.contains(event.position) {
                        self.activate(id, cx);
                        return;
                    }
                }
                let button = self.drop_button(value_cell, &metrics);
                if was_selected && button.contains(event.position) {
                    self.open_drop(index, cx);
                } else if event.clicks >= 2 {
                    self.double_click(index, cx);
                }
            }
            PropertyKind::Ellipsis => {
                let button = Self::ellipsis_button(value_cell);
                if was_selected && button.contains(event.position) {
                    self.activate(id, cx);
                } else if event.clicks >= 2 {
                    self.double_click(index, cx);
                }
            }
            PropertyKind::Picture => {
                let button = Self::ellipsis_button(value_cell);
                if button.contains(event.position) || event.clicks >= 2 {
                    self.activate(id, cx);
                }
            }
            PropertyKind::Text | PropertyKind::Integer { .. } | PropertyKind::Multiline => {
                self.begin_edit(index, None, true, cx);
            }
            PropertyKind::Set | PropertyKind::ReadOnly | PropertyKind::Category => {
                if event.clicks >= 2 && has_children {
                    self.toggle_expand(index, cx);
                }
            }
        }
    }

    fn context_menu_point(
        &self,
        font: Option<&Font>,
        style: TextStyle,
        metrics: &ThemeMetrics,
    ) -> Option<Point> {
        let index = self.selected?;
        let layout = self.layout(font, style, metrics);
        let rect = self.row_rect(&layout, index);
        Some(Point::new(rect.x + 12, rect.y + rect.height / 2))
    }

    fn context_menu(&mut self, at: Point, cx: &mut EventCx<'_, M>) -> bool {
        let metrics = cx.metrics;
        let style = cx.style;
        let font = cx.font.cloned();
        let layout = self.sync(font.as_ref(), style, &metrics);
        let Some(index) = self.row_at_y(&layout, at.y) else {
            return false;
        };
        let Some(row) = self.visible_row(index) else {
            return false;
        };
        if !row.is_changed() || self.on_reset.is_none() {
            return false;
        }
        let id = row.id;
        let anchor = self.row_rect(&layout, index);
        self.selected = Some(index);
        self.context_row = Some(id);
        let menu =
            Menu::new().item(MenuItem::new(self.strings.reset.as_ref()).command(RESET_COMMAND));
        cx.popup_widget_menu(menu, anchor, Placement::Below);
        cx.request_redraw();
        true
    }

    fn menu_command(&mut self, command: u64, cx: &mut EventCx<'_, M>) {
        if command != RESET_COMMAND {
            return;
        }
        if let Some(id) = self.context_row.take() {
            if let Some(message) = &self.on_reset {
                cx.emit(message(id));
            }
            cx.request_redraw();
        }
    }

    fn timer(&mut self, cx: &mut EventCx<'_, M>) {
        if self.drop.is_some() {
            let metrics = cx.metrics;
            let row_h = row_height(cx.font, cx.style);
            let (area, bar) = self.drop_area(&metrics, row_h);
            if let Some(drop) = self.drop.as_mut() {
                if let Some(bar) = bar
                    && drop.core.scroll.is_pressed()
                {
                    if drop.core.scroll.timer(bar, cx) {
                        cx.redraw_popup();
                    }
                } else if drop.core.timer(area, cx).redraw {
                    cx.redraw_popup();
                }
            }
            return;
        }
        let metrics = cx.metrics;
        let style = cx.style;
        let font = cx.font.cloned();
        let layout = self.sync(font.as_ref(), style, &metrics);
        if self.scroll.is_pressed()
            && let Some(bar) = layout.vbar
            && self.scroll.timer(bar, cx)
        {
            cx.request_redraw();
        }
    }

    fn key(&mut self, event: &KeyEvent, cx: &mut EventCx<'_, M>) -> bool {
        if !event.pressed {
            return false;
        }
        self.sync_from_cx(cx);
        if self.drop.is_some() {
            return self.drop_key(event, cx);
        }
        let m = event.modifiers;
        if self.editing.is_some() {
            if event.key == Key::Escape {
                self.cancel_edit(cx);
                return true;
            }
            let editing_multiline = self
                .editing
                .and_then(|id| self.row_by_id(id))
                .is_some_and(|row| matches!(row.kind, PropertyKind::Multiline));
            if editing_multiline {
                if event.key == Key::Enter && m.command() {
                    self.commit(cx);
                    return true;
                }
                let handled = <Memo<M> as WidgetImpl<M>>::key(&mut self.memo, event, cx);
                if handled {
                    cx.request_redraw();
                }
                return handled;
            }
            if self.editing_spin().is_some() {
                let step = match event.key {
                    Key::Up => Some(1),
                    Key::Down => Some(-1),
                    Key::PageUp => Some(10),
                    Key::PageDown => Some(-10),
                    _ => None,
                };
                if let Some(step) = step
                    && !m.alt
                {
                    return self.step_editing_spin(step, cx);
                }
            }
            let page = self.page_rows() as usize;
            match event.key {
                Key::Enter if !m.alt => {
                    self.commit(cx);
                    return true;
                }
                Key::Up | Key::PageUp | Key::Home | Key::Down | Key::PageDown | Key::End
                    if !m.alt =>
                {
                    let target = match (event.key, self.selected) {
                        (Key::Up, Some(index)) => index.saturating_sub(1),
                        (Key::PageUp, Some(index)) => index.saturating_sub(page),
                        (Key::Home, _) => 0,
                        (Key::Down, Some(index)) => {
                            (index + 1).min(self.visible.len().saturating_sub(1))
                        }
                        (Key::PageDown, Some(index)) => {
                            (index + page).min(self.visible.len().saturating_sub(1))
                        }
                        (Key::End, _) => self.visible.len().saturating_sub(1),
                        (_, Some(index)) => index,
                        (_, None) => 0,
                    };
                    self.commit(cx);
                    self.move_selection(target, cx);
                    return true;
                }
                _ => {}
            }
            let handled = <Edit<M> as WidgetImpl<M>>::key(&mut self.edit, event, cx);
            if handled {
                cx.request_redraw();
            }
            return handled;
        }

        let Some(index) = self.selected else {
            return false;
        };
        let page = self.page_rows() as usize;
        let last = self.visible.len().saturating_sub(1);
        if m.alt && matches!(event.key, Key::Down | Key::Up) {
            let has_drop = self
                .visible_row(index)
                .is_some_and(|row| self.drop_len(row).is_some());
            if has_drop {
                self.open_drop(index, cx);
                return true;
            }
            return false;
        }
        match event.key {
            Key::Up if !m.alt => {
                self.move_selection(index.saturating_sub(1), cx);
                true
            }
            Key::Down if !m.alt => {
                self.move_selection((index + 1).min(last), cx);
                true
            }
            Key::Home => {
                self.move_selection(0, cx);
                true
            }
            Key::End => {
                self.move_selection(last, cx);
                true
            }
            Key::PageUp => {
                self.move_selection(index.saturating_sub(page), cx);
                true
            }
            Key::PageDown => {
                self.move_selection((index + page).min(last), cx);
                true
            }
            Key::Left => {
                let expanded = self
                    .visible_row(index)
                    .is_some_and(|row| row.is_expanded() && !row.children.is_empty());
                if expanded {
                    self.expand_row(index, false, cx);
                } else {
                    let depth = self
                        .visible_row_ref(index)
                        .map_or(0, |visible| visible.depth);
                    if depth > 0 {
                        for candidate in (0..index).rev() {
                            if self
                                .visible_row_ref(candidate)
                                .is_some_and(|visible| visible.depth < depth)
                            {
                                self.move_selection(candidate, cx);
                                break;
                            }
                        }
                    }
                }
                true
            }
            Key::Right => {
                let Some((expanded, has_children)) = self
                    .visible_row(index)
                    .map(|row| (row.is_expanded(), !row.children.is_empty()))
                else {
                    return true;
                };
                if has_children {
                    if expanded {
                        if index + 1 < self.visible.len() {
                            self.move_selection(index + 1, cx);
                        }
                    } else {
                        self.expand_row(index, true, cx);
                    }
                }
                true
            }
            Key::Char('+') => {
                let collapsed = self
                    .visible_row(index)
                    .is_some_and(|row| !row.children.is_empty() && !row.is_expanded());
                if collapsed {
                    self.expand_row(index, true, cx);
                    true
                } else {
                    false
                }
            }
            Key::Char('-') => {
                let expanded = self
                    .visible_row(index)
                    .is_some_and(|row| !row.children.is_empty() && row.is_expanded());
                if expanded {
                    self.expand_row(index, false, cx);
                    true
                } else {
                    false
                }
            }
            Key::Enter if m.command() => {
                let dialog = self
                    .visible_row(index)
                    .and_then(|row| row.has_dialog().then_some(row.id));
                if let Some(id) = dialog {
                    self.activate(id, cx);
                    true
                } else {
                    false
                }
            }
            Key::Enter => {
                self.enter_row(index, cx);
                true
            }
            Key::Space => {
                let is_bool = self
                    .visible_row(index)
                    .is_some_and(|row| matches!(row.kind, PropertyKind::Bool));
                if is_bool {
                    self.toggle_bool(index, cx);
                    true
                } else {
                    false
                }
            }
            _ => false,
        }
    }

    fn text(&mut self, text: &str, cx: &mut EventCx<'_, M>) {
        if self.drop.is_some() {
            return;
        }
        if self.editing.is_some() {
            let kind = self
                .editing
                .and_then(|id| self.row_by_id(id))
                .map(|row| row.kind.clone());
            if matches!(kind, Some(PropertyKind::Multiline)) {
                <Memo<M> as WidgetImpl<M>>::text(&mut self.memo, text, cx);
                cx.request_redraw();
                return;
            }
            let text = match kind {
                Some(PropertyKind::Integer { min, .. }) => filter_integer(text, min),
                _ => text.to_owned(),
            };
            if text.is_empty() {
                return;
            }
            <Edit<M> as WidgetImpl<M>>::text(&mut self.edit, &text, cx);
            cx.request_redraw();
            return;
        }
        if !self.base.enabled {
            return;
        }
        let Some(index) = self.selected else {
            return;
        };
        let initial = self.visible_row(index).and_then(|row| match &row.kind {
            PropertyKind::Text | PropertyKind::Multiline => Some(text.to_owned()),
            PropertyKind::Integer { min, .. } => {
                let text = filter_integer(text, *min);
                (!text.is_empty()).then_some(text)
            }
            _ => None,
        });
        if let Some(initial) = initial {
            self.begin_edit(index, Some(initial), false, cx);
        }
    }

    fn preedit(&mut self, text: &str, cx: &mut EventCx<'_, M>) {
        if self.editing.is_some() {
            let multiline = self
                .editing
                .and_then(|id| self.row_by_id(id))
                .is_some_and(|row| matches!(row.kind, PropertyKind::Multiline));
            if multiline {
                <Memo<M> as WidgetImpl<M>>::preedit(&mut self.memo, text, cx);
            } else {
                <Edit<M> as WidgetImpl<M>>::preedit(&mut self.edit, text, cx);
            }
            cx.request_redraw();
        }
    }

    fn paste(&mut self, text: &str, cx: &mut EventCx<'_, M>) {
        if self.editing.is_some() {
            let kind = self
                .editing
                .and_then(|id| self.row_by_id(id))
                .map(|row| row.kind.clone());
            let text = match kind {
                Some(PropertyKind::Integer { min, .. }) => filter_integer(text, min),
                _ => text.to_owned(),
            };
            if text.is_empty() {
                return;
            }
            if matches!(kind, Some(PropertyKind::Multiline)) {
                <Memo<M> as WidgetImpl<M>>::paste(&mut self.memo, &text, cx);
            } else {
                <Edit<M> as WidgetImpl<M>>::paste(&mut self.edit, &text, cx);
            }
            cx.request_redraw();
        }
    }

    fn focus(&mut self, focused: bool, select: bool, cx: &mut EventCx<'_, M>) {
        if !focused {
            self.commit(cx);
            if self.drop.take().is_some() {
                cx.close_popup();
            }
        }
        let multiline = self
            .editing
            .and_then(|id| self.row_by_id(id))
            .is_some_and(|row| matches!(row.kind, PropertyKind::Multiline));
        <Edit<M> as WidgetImpl<M>>::focus(
            &mut self.edit,
            focused && self.editing.is_some() && !multiline,
            select,
            cx,
        );
        <Memo<M> as WidgetImpl<M>>::focus(
            &mut self.memo,
            focused && self.editing.is_some() && multiline,
            select,
            cx,
        );
        cx.request_redraw();
    }

    fn wheel(&mut self, event: crate::widget::WheelEvent, cx: &mut EventCx<'_, M>) -> bool {
        if event.horizontal {
            return false;
        }
        if self.drop.is_some() {
            let Some(drop) = self.drop.as_mut() else {
                return false;
            };
            let pos = drop.core.scroll.pos();
            if drop.core.scroll.set_pos(pos - event.lines) {
                cx.redraw_popup();
            }
            return true;
        }
        let metrics = cx.metrics;
        let style = cx.style;
        let font = cx.font.cloned();
        let layout = self.sync(font.as_ref(), style, &metrics);
        let pos = self.scroll.pos();
        if self
            .scroll
            .set_pos(pos - event.lines * layout.row_height.max(1))
        {
            cx.request_redraw();
        }
        true
    }

    fn popup_pointer(&mut self, event: PointerEvent, cx: &mut EventCx<'_, M>) {
        let metrics = cx.metrics;
        let row_h = row_height(cx.font, cx.style);
        let (area, bar) = self.drop_area(&metrics, row_h);
        if let Some(drop) = self.drop.as_mut() {
            if let Some(bar) = bar
                && (drop.core.scroll.is_pressed()
                    || (event.kind == PointerKind::Down && bar.contains(event.position)))
            {
                if drop.core.scroll.pointer(bar, event, cx) {
                    cx.redraw_popup();
                }
                return;
            }
            let (changed, _) = drop.core.pointer(area, row_h, event, true, cx);
            if changed.redraw {
                cx.redraw_popup();
            }
        }
        if event.kind == PointerKind::Up && area.contains(event.position) {
            self.close_drop(true, cx);
        }
    }

    fn popup_closed(&mut self, cx: &mut EventCx<'_, M>) {
        if self.drop.take().is_some() {
            cx.request_redraw();
        }
    }

    fn paint(&self, cx: &mut PaintCx<'_>) {
        self.paint_grid(cx);
    }

    fn paint_popup(&self, cx: &mut PaintCx<'_>) {
        let Some(drop) = &self.drop else {
            return;
        };
        let Some(row) = self.row_by_id(drop.row) else {
            return;
        };
        let s = cx.scheme;
        let metrics = *cx.metrics();
        let style = cx.ui_style();
        let rect = cx.rect;
        let value_strings = &self.strings;
        let color_entries = self.color_entries(row);
        if !cx.nine_slice_named("ListBox.Field.Normal", rect) {
            cx.list().fill_rect(rect, s.window);
            cx.frame_rect(rect, s.window_frame);
        }
        let row_h = row_height(cx.text.font, style);
        let origin = rect.origin();
        let inner = Rect::from_origin_size(Point::default(), drop.size).inset(1);
        let bar = metrics.scrollbar_size.max(1);
        let scrolling = drop.len() * row_h as usize > inner.height.max(0) as usize;
        let (area, bar_rect) = if scrolling {
            (
                Rect::new(inner.x, inner.y, (inner.width - bar).max(1), inner.height),
                Some(Rect::new(inner.right() - bar, inner.y, bar, inner.height)),
            )
        } else {
            (inner, None)
        };
        let mut scroll = drop.core.scroll;
        scroll.set_range(
            i32::try_from(drop.len()).unwrap_or(i32::MAX),
            (area.height / row_h).max(1),
        );
        if let Some(bar_rect) = bar_rect {
            scroll.paint(cx, bar_rect.translate(origin));
        }
        let top = scroll.pos().max(0) as usize;
        let count = (area.height + row_h - 1) / row_h;
        cx.list().push_clip(area.translate(origin));
        for offset in 0..count.max(0) as usize {
            let index = top + offset;
            if index >= drop.len() {
                break;
            }
            let y = area.y + offset as i32 * row_h;
            let row_rect = Rect::new(area.x, y, area.width, row_h).translate(origin);
            let selected = drop.core.selected.contains(&index);
            let text_color = if selected {
                if !cx.nine_slice_named("ListBox.Item.Selected", row_rect) {
                    cx.list().fill_rect(row_rect, s.highlight);
                }
                cx.text_color_named("ListBox.Item.Selected", s.highlight_text)
            } else {
                s.window_text
            };
            let mut text_left = row_rect.x + TEXT_PAD;
            if let Some(color) = self.drop_item_color(row, index) {
                let swatch =
                    Rect::new(row_rect.x + TEXT_PAD, row_rect.y + (row_h - 12) / 2, 12, 12);
                cx.list().fill_rect(swatch, color);
                cx.frame_rect(swatch, text_color);
                text_left = swatch.right() + 4;
            }
            let text = match &row.kind {
                PropertyKind::Bool => {
                    if index == 0 {
                        value_strings.true_text.as_ref()
                    } else {
                        value_strings.false_text.as_ref()
                    }
                }
                PropertyKind::Enum(options) => options.get(index).map_or("", String::as_str),
                PropertyKind::Color => {
                    if index == color_entries.len() {
                        value_strings.other_color.as_ref()
                    } else {
                        color_entries
                            .get(index)
                            .map_or("", |(name, _)| name.as_str())
                    }
                }
                _ => "",
            };
            let line = measure(cx.text.font, "Ag", style).height;
            cx.text(
                Point::new(text_left, row_rect.y + (row_h - line) / 2),
                text,
                text_color,
                style,
                None,
            );
        }
        cx.list().pop_clip();
    }
}

impl DropList {
    fn len(&self) -> usize {
        self.core.len()
    }
}

impl<M: 'static> Widget<M> for PropertyGrid<M> {}

// Marker so `DropList` reads like the other small state structs above.
impl std::fmt::Debug for DropList {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("DropList")
            .field("row", &self.row)
            .field("rows", &self.core.len())
            .finish()
    }
}

fn apply_expanded(rows: &mut [PropertyRow], ids: &[PropertyId]) {
    for row in rows {
        if (row.expanded || ids.contains(&row.id)) && !row.children.is_empty() {
            row.expanded = true;
        }
        apply_expanded(&mut row.children, ids);
    }
}

/// Replaces every top-level category band by its children, in place.
fn flatten_categories(rows: &mut Vec<PropertyRow>) {
    if !rows
        .iter()
        .any(|row| matches!(row.kind, PropertyKind::Category))
    {
        return;
    }
    let mut flat = Vec::with_capacity(rows.len());
    for row in rows.drain(..) {
        if matches!(row.kind, PropertyKind::Category) {
            flat.extend(row.children);
        } else {
            flat.push(row);
        }
    }
    *rows = flat;
}

/// Groups top-level rows by their category metadata. Categories sort alphabetically and the
/// rows inside them by name; the sort is stable for equal keys.
fn group_categories(rows: &mut Vec<PropertyRow>, strings: &crate::strings::PropertyGridStrings) {
    let mut categories: Vec<(String, Vec<PropertyRow>)> = Vec::new();
    for row in rows.drain(..) {
        let name = row
            .category_name
            .clone()
            .unwrap_or_else(|| strings.misc.as_ref().to_owned());
        match categories
            .iter_mut()
            .find(|(existing, _)| *existing == name)
        {
            Some((_, group)) => group.push(row),
            None => categories.push((name, vec![row])),
        }
    }
    categories.sort_by_key(|a| a.0.to_lowercase());
    let mut next_id = u32::MAX - 1;
    let mut grouped = Vec::with_capacity(categories.len());
    for (name, mut group) in categories {
        group.sort_by_key(|a| a.name.to_lowercase());
        let mut band = PropertyRow::category(name, group);
        band.id = PropertyId(next_id);
        next_id = next_id.saturating_sub(1);
        grouped.push(band);
    }
    *rows = grouped;
}

fn row_ref(rows: &[PropertyRow], id: PropertyId) -> Option<&PropertyRow> {
    for row in rows {
        if row.id == id {
            return Some(row);
        }
        if let Some(found) = row_ref(&row.children, id) {
            return Some(found);
        }
    }
    None
}

fn row_mut(rows: &mut [PropertyRow], id: PropertyId) -> Option<&mut PropertyRow> {
    for row in rows {
        if row.id == id {
            return Some(row);
        }
        if let Some(found) = row_mut(&mut row.children, id) {
            return Some(found);
        }
    }
    None
}

/// Keeps only what an integer edit accepts: digits, and a leading `-` when the range allows
/// negative values.
fn filter_integer(text: &str, min: i32) -> String {
    let mut out = String::new();
    for (index, c) in text.chars().enumerate() {
        let negative = c == '-' && index == 0 && min < 0;
        if c.is_ascii_digit() || negative {
            out.push(c);
        }
    }
    out
}
