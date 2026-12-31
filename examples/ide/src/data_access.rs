//! C++Builder 5's Data Access and Data Controls design-time experience on a fake,
//! in-memory dataset.
//!
//! The app owns three original tables (`customer.db`, `orders.db`, `parts.db`) with
//! deterministic rows, a `TTable`-shaped [`DataModel`], the Fields Editor and Add Fields
//! dialog, and the design-time and run-time grids and navigators. Everything is built from
//! bevel's public widgets: `Grid` is the DBGrid, a flat `ToolBar` is the ten-button
//! navigator, `Edit`/`Label` stand in for TDBEdit/TDBText. No product art, name or string is
//! copied; measurements and the Derived details are in `docs/milestones/M6.md`.

use bevel::{
    Align, Alignment as TextAlign, Bevel, Button, Color, Column, DockHost, DockPanel, DockSide,
    Edit, FormId, Grid, GridColumn, Handle, ImageList, Label, ListItem, ListView, ListViewStyle,
    ModalResult, Panel, PropertyId, PropertyRow, Rect, ToolBar, ToolButton, Ui, Value,
};

use crate::glyphs::icon;
use crate::{Component, Kind, Msg, prop};

/// One of the demo database's tables.
pub struct TableDef {
    /// The alias the table lives under (`DatabaseName`).
    #[allow(dead_code)]
    pub alias: &'static str,
    /// The table file (`TableName`).
    pub name: &'static str,
    pub columns: &'static [&'static str],
    pub rows: Vec<Vec<String>>,
}

/// The two fake aliases. BDE's tutorial alias is replaced by original names.
pub const ALIASES: [&str; 2] = ["BevelDemo", "Sales"];

/// The fake tables, built once. The rows are deterministic (no randomness, no clock).
fn build_tables() -> Vec<TableDef> {
    vec![
        TableDef {
            alias: "BevelDemo",
            name: "customer.db",
            columns: &["CustNo", "Company", "City", "Phone"],
            rows: (1..=30)
                .map(|n| {
                    vec![
                        format!("{n:04}"),
                        format!("Customer {n:02}"),
                        city(n).to_owned(),
                        format!("555-{:04}", 1000 + n * 7),
                    ]
                })
                .collect(),
        },
        TableDef {
            alias: "Sales",
            name: "orders.db",
            columns: &["OrderNo", "CustNo", "SaleDate", "Amount"],
            rows: (1..=30)
                .map(|n| {
                    vec![
                        format!("{:05}", 900 + n),
                        format!("{:04}", (n % 30) + 1),
                        format!("2002-{:02}-{:02}", (n % 12) + 1, (n % 27) + 1),
                        format!("{}.{:02}", 100 + n * 11, (n * 37) % 100),
                    ]
                })
                .collect(),
        },
        TableDef {
            alias: "BevelDemo",
            name: "parts.db",
            columns: &["PartNo", "Description", "OnHand", "Price"],
            rows: (1..=30)
                .map(|n| {
                    vec![
                        format!("P-{:03}", 100 + n),
                        part(n).to_owned(),
                        format!("{}", (n * 13) % 200),
                        format!("{}.{:02}", 1 + n / 3, (n * 29) % 100),
                    ]
                })
                .collect(),
        },
    ]
}

fn city(n: usize) -> &'static str {
    [
        "Springfield",
        "Fairview",
        "Riverside",
        "Lakewood",
        "Hillcrest",
    ][n % 5]
}

fn part(n: usize) -> &'static str {
    [
        "Bolt, hex",
        "Washer, flat",
        "Nut, lock",
        "Shaft, steel",
        "Bearing, ball",
    ][n % 5]
}

/// A persistent field, created by the Fields Editor's Add Fields/New Field commands.
#[derive(Debug, Clone)]
pub struct Field {
    pub name: String,
    pub label: String,
    pub width: i32,
    pub align: usize,
    pub read_only: bool,
    pub visible: bool,
    /// False for a calculated field created by New Field...: it has no column in the table.
    pub in_table: bool,
}

impl Field {
    pub fn from_column(name: &str) -> Self {
        Self {
            name: name.to_owned(),
            label: name.to_owned(),
            width: 72,
            align: 0,
            read_only: false,
            visible: true,
            in_table: true,
        }
    }
}

/// A grid column resolved from a persistent field or, with no persistent fields, from the
/// table's own columns (DBGrid's dynamic field mode).
#[derive(Debug, Clone)]
pub struct ColumnInfo {
    pub name: String,
    pub label: String,
    pub width: i32,
    pub align: usize,
}

/// The ten navigator buttons, in VCL order.
pub const NAV_BUTTONS: [(&str, usize); 10] = [
    ("First", icon::NAV_FIRST),
    ("Prior", icon::NAV_PRIOR),
    ("Next", icon::NAV_NEXT),
    ("Last", icon::NAV_LAST),
    ("Insert", icon::NAV_INSERT),
    ("Delete", icon::NAV_DELETE),
    ("Edit", icon::NAV_EDIT),
    ("Post", icon::NAV_POST),
    ("Cancel", icon::NAV_CANCEL),
    ("Refresh", icon::NAV_REFRESH),
];

/// The Fields Editor's small tool window.
pub struct FieldsEditor {
    pub panel: Handle<DockPanel>,
    #[allow(dead_code)]
    pub nav: Handle<ToolBar<Msg>>,
    pub list: Handle<ListView<Msg>>,
    pub selected: Option<usize>,
}

/// The Add Fields... dialog's multi-select list.
pub struct AddFieldsDialog {
    pub form: FormId,
    pub list: Handle<ListView<Msg>>,
    pub candidates: Vec<String>,
}

/// The running form Run > Run shows when the form designer is active.
pub struct RunningForm {
    pub form: FormId,
    pub grid: Handle<Grid<Msg>>,
    #[allow(dead_code)]
    pub nav: Handle<ToolBar<Msg>>,
    pub edit: Handle<Edit<Msg>>,
    pub text: Handle<Label>,
}

/// The design-time and run-time state of the one demo dataset.
pub struct DataModel {
    /// The mutable working copy of the three tables (Insert/Delete/Edit change it).
    tables: Vec<TableDef>,
    pub database: usize,
    pub table: usize,
    pub active: bool,
    pub row: usize,
    pub fields: Vec<Field>,
    pub selected_field: Option<usize>,
    pub editor: Option<FieldsEditor>,
    pub add_fields: Option<AddFieldsDialog>,
    pub running: Option<RunningForm>,
    /// The navigator's Edit state and the row's values before Cancel.
    pub editing: bool,
    backup: Vec<String>,
    /// Values of the published rows that only hold and display (component id, property id).
    extras: Vec<(u32, u32, Value)>,
}

impl Default for DataModel {
    fn default() -> Self {
        Self {
            tables: build_tables(),
            database: 0,
            table: 0,
            active: true,
            row: 0,
            fields: Vec::new(),
            selected_field: None,
            editor: None,
            add_fields: None,
            running: None,
            editing: false,
            backup: Vec::new(),
            extras: Vec::new(),
        }
    }
}

impl DataModel {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn definition(&self) -> &TableDef {
        &self.tables[self.table.min(self.tables.len() - 1)]
    }

    pub fn rows(&self) -> usize {
        if self.active {
            self.definition().rows.len()
        } else {
            0
        }
    }

    pub fn table_names(&self) -> Vec<String> {
        self.tables
            .iter()
            .map(|table| table.name.to_owned())
            .collect()
    }

    pub fn databases(&self) -> Vec<String> {
        ALIASES.iter().map(|alias| (*alias).to_owned()).collect()
    }

    /// The columns the grid shows, in visible-field order.
    pub fn columns(&self) -> Vec<ColumnInfo> {
        if self.fields.is_empty() {
            self.definition()
                .columns
                .iter()
                .map(|name| ColumnInfo {
                    name: (*name).to_owned(),
                    label: (*name).to_owned(),
                    width: 72,
                    align: 0,
                })
                .collect()
        } else {
            self.fields
                .iter()
                .filter(|field| field.visible)
                .map(|field| ColumnInfo {
                    name: field.name.clone(),
                    label: field.label.clone(),
                    width: field.width,
                    align: field.align,
                })
                .collect()
        }
    }

    #[allow(dead_code)]
    pub fn column_labels(&self) -> Vec<String> {
        self.columns()
            .into_iter()
            .map(|column| column.label)
            .collect()
    }

    pub fn column_names(&self) -> Vec<String> {
        self.definition()
            .columns
            .iter()
            .map(|name| (*name).to_owned())
            .collect()
    }

    /// The value of `field` in `row`, or an empty string for a calculated field or an
    /// inactive dataset.
    pub fn value(&self, row: usize, field: &str) -> String {
        if !self.active {
            return String::new();
        }
        let def = self.definition();
        let Some(col) = def.columns.iter().position(|name| *name == field) else {
            return String::new();
        };
        def.rows
            .get(row)
            .and_then(|values| values.get(col))
            .cloned()
            .unwrap_or_default()
    }

    pub fn current_field(&self, field: &str) -> String {
        self.value(self.row, field)
    }

    /// The grid's cells, in visible-column order.
    pub fn cells(&self) -> Vec<Vec<String>> {
        if !self.active {
            return Vec::new();
        }
        let columns = self.columns();
        (0..self.rows())
            .map(|row| {
                columns
                    .iter()
                    .map(|column| self.value(row, &column.name))
                    .collect()
            })
            .collect()
    }

    /// An additional published property's stored value, if the user has changed it.
    pub fn extra(&self, component: u32, id: PropertyId) -> Option<&Value> {
        self.extras
            .iter()
            .find(|(owner, prop, _)| *owner == component && *prop == id.get())
            .map(|(_, _, value)| value)
    }

    pub fn set_extra(&mut self, component: u32, id: PropertyId, value: Value) {
        if let Some((_, _, slot)) = self
            .extras
            .iter_mut()
            .find(|(owner, prop, _)| *owner == component && *prop == id.get())
        {
            *slot = value;
        } else {
            self.extras.push((component, id.get(), value));
        }
    }

    fn extra_row(&self, component: u32, def: &ExtraDef) -> PropertyRow {
        let value = self
            .extra(component, PropertyId::new(def.id))
            .cloned()
            .unwrap_or_else(|| def.default_value());
        def.row(&value)
    }

    pub fn set_cell(&mut self, row: usize, column: usize, text: String) -> bool {
        let Some(field) = self.columns().get(column).map(|c| c.name.clone()) else {
            return false;
        };
        let def = &mut self.tables[self.table];
        let Some(col) = def.columns.iter().position(|name| *name == field) else {
            return false;
        };
        let Some(values) = def.rows.get_mut(row) else {
            return false;
        };
        if let Some(cell) = values.get_mut(col) {
            *cell = text;
            true
        } else {
            false
        }
    }

    /// Sets the current row, clamped to the dataset.
    pub fn set_row(&mut self, row: usize) -> bool {
        let last = self.rows().saturating_sub(1);
        let row = row.min(last);
        if row != self.row {
            self.row = row;
            true
        } else {
            false
        }
    }

    pub fn select_table(&mut self, table: usize) {
        if table >= self.tables.len() || table == self.table {
            return;
        }
        self.table = table;
        self.row = 0;
        self.active = false;
        self.fields.clear();
        self.selected_field = None;
        self.editing = false;
    }

    pub fn set_active(&mut self, active: bool) {
        self.active = active;
        if !active {
            self.editing = false;
        }
        self.row = self.row.min(self.rows().saturating_sub(1));
    }

    pub fn add_all_fields(&mut self) {
        for name in self.column_names() {
            if !self.fields.iter().any(|field| field.name == name) {
                self.fields.push(Field::from_column(&name));
            }
        }
        self.selected_field = (!self.fields.is_empty()).then_some(0);
    }

    pub fn add_fields(&mut self, names: &[String]) {
        for name in names {
            if !self.fields.iter().any(|field| &field.name == name) {
                self.fields.push(Field::from_column(name));
            }
        }
        if self.selected_field.is_none() && !self.fields.is_empty() {
            self.selected_field = Some(0);
        }
    }

    pub fn new_field(&mut self) {
        let mut number = self.fields.len() + 1;
        let name = loop {
            let name = format!("Field{number}");
            if !self.fields.iter().any(|field| field.name == name) {
                break name;
            }
            number += 1;
        };
        self.fields.push(Field {
            label: name.clone(),
            name,
            width: 72,
            align: 0,
            read_only: false,
            visible: true,
            in_table: false,
        });
        self.selected_field = Some(self.fields.len() - 1);
    }

    pub fn delete_fields(&mut self, indices: &[usize]) {
        let mut indices = indices.to_vec();
        indices.sort_unstable();
        indices.dedup();
        for index in indices.into_iter().rev() {
            if index < self.fields.len() {
                self.fields.remove(index);
            }
        }
        self.selected_field = if self.fields.is_empty() {
            None
        } else {
            Some(
                self.selected_field
                    .unwrap_or(0)
                    .min(self.fields.len().saturating_sub(1)),
            )
        };
    }

    /// The design-time/running DBGrid.
    pub fn grid(&self) -> Grid<Msg> {
        let columns = self.columns();
        let mut grid = Grid::new()
            .indicator(true)
            .header(true)
            .row_select(true)
            .with_row_height(18)
            .on_select(|row, _| Msg::DataGridSelect(row))
            .on_edit(Msg::DataCellEdited);
        grid.set_columns(columns.iter().map(|column| {
            GridColumn::new(column.label.clone())
                .with_width(column.width)
                .with_alignment(text_alignment(column.align))
        }));
        grid.set_cells(self.cells());
        grid.set_selected(self.selection());
        grid
    }

    pub fn selection(&self) -> Option<(usize, usize)> {
        (self.rows() > 0 && !self.columns().is_empty()).then_some((self.row, 0))
    }

    /// Whether the navigator button at `index` is enabled in the current browse/edit state.
    pub fn nav_enabled(&self, index: usize) -> bool {
        if !self.active {
            return index == 9;
        }
        let rows = self.rows();
        let first = self.row == 0;
        let last = self.row + 1 >= rows;
        match index {
            0 | 1 => !first,
            2 | 3 => !last,
            4 => rows > 0,
            5 | 6 => rows > 0,
            7 | 8 => self.editing,
            _ => true,
        }
    }

    pub fn navigator(&self, images: &ImageList) -> ToolBar<Msg> {
        let mut bar = ToolBar::new()
            .flat(false)
            .button_faces(true)
            .transparent(true)
            .button_size(24, 25)
            .with_images(images.clone());
        for (index, (caption, image)) in NAV_BUTTONS.iter().enumerate() {
            let message = index as u8;
            bar = bar.button(
                ToolButton::new(*caption)
                    .image(*image)
                    .hint(*caption)
                    .enabled(self.nav_enabled(index))
                    .on_click_with(move || Msg::DataNav(message)),
            );
        }
        bar
    }

    /// One navigator button. Returns whether the visible data changed.
    pub fn navigate(&mut self, command: u8) -> bool {
        match command {
            0 => self.set_row(0),
            1 => self.set_row(self.row.saturating_sub(1)),
            2 => self.set_row(self.row.saturating_add(1)),
            3 => self.set_row(self.rows().saturating_sub(1)),
            4 => {
                // Insert a blank row after the current one and start editing it.
                let def = &mut self.tables[self.table];
                let mut row = vec![String::new(); def.columns.len()];
                if let Some(first) = row.first_mut() {
                    *first = format!("{}", def.rows.len() + 1);
                }
                def.rows.insert((self.row + 1).min(def.rows.len()), row);
                self.row = (self.row + 1).min(def.rows.len().saturating_sub(1));
                self.editing = true;
                true
            }
            5 => {
                let def = &mut self.tables[self.table];
                if !def.rows.is_empty() {
                    let row = self.row.min(def.rows.len() - 1);
                    def.rows.remove(row);
                    self.row = row.min(def.rows.len().saturating_sub(1));
                }
                true
            }
            6 => {
                self.backup = self
                    .definition()
                    .rows
                    .get(self.row)
                    .cloned()
                    .unwrap_or_default();
                self.editing = true;
                true
            }
            7 => {
                self.editing = false;
                true
            }
            8 => {
                if self.editing && !self.backup.is_empty() {
                    let table = self.table;
                    if let Some(values) = self.tables[table].rows.get_mut(self.row) {
                        *values = self.backup.clone();
                    }
                }
                self.editing = false;
                true
            }
            _ => true,
        }
    }

    /// Rewrites the Fields Editor's list from the persistent fields.
    pub fn refresh_editor(&self, ui: &mut Ui<Msg>) {
        let Some(editor) = &self.editor else {
            return;
        };
        let items: Vec<ListItem> = if self.fields.is_empty() {
            vec![ListItem::new("(no persistent fields)")]
        } else {
            self.fields
                .iter()
                .map(|field| {
                    ListItem::new(field.name.clone())
                        .subitem(field.label.clone())
                        .subitem(field.width.to_string())
                })
                .collect()
        };
        ui[editor.list].set_items(items);
        if let Some(index) = editor.selected {
            ui[editor.list].set_selected(Some(index));
        }
    }

    /// Applies the current dataset to the running form's grid and detail controls.
    pub fn sync_running(&self, ui: &mut Ui<Msg>) {
        let Some(running) = &self.running else {
            return;
        };
        ui[running.grid].set_columns(self.columns().iter().map(|column| {
            GridColumn::new(column.label.clone())
                .with_width(column.width)
                .with_alignment(text_alignment(column.align))
        }));
        ui[running.grid].set_cells(self.cells());
        ui[running.grid].set_selected(self.selection());
        for index in 0..NAV_BUTTONS.len() {
            ui[running.nav].set_button_enabled(index, self.nav_enabled(index));
        }
        ui[running.edit].set_text(self.current_field("CustNo"));
        ui[running.text].set_caption(self.current_field("Company"));
    }
}

fn text_alignment(index: usize) -> TextAlign {
    match index {
        1 => TextAlign::Right,
        2 => TextAlign::Center,
        _ => TextAlign::Left,
    }
}

/// The Object Inspector rows for the data components (and a selected persistent field).
/// `None` means the kind is not a data control and the caller builds the normal rows.
pub fn property_rows(
    data: &DataModel,
    kind: Kind,
    component: &Component,
) -> Option<Vec<PropertyRow>> {
    if let Some(index) = data.selected_field
        && matches!(kind, Kind::Table)
        && let Some(field) = data.fields.get(index)
    {
        let mut rows = vec![
            PropertyRow::text("FieldName", field.name.clone()).id(prop::FIELD_NAME),
            PropertyRow::text("DisplayLabel", field.label.clone()).id(prop::FIELD_LABEL),
            PropertyRow::integer("DisplayWidth", field.width, 1, 4000).id(prop::FIELD_WIDTH),
            PropertyRow::choice("Alignment", ALIGNMENTS, field.align).id(prop::FIELD_ALIGN),
            PropertyRow::bool("ReadOnly", field.read_only).id(prop::FIELD_READONLY),
            PropertyRow::bool("Visible", field.visible).id(prop::FIELD_VISIBLE),
        ];
        if !field.in_table {
            rows.insert(1, PropertyRow::text("FieldKind", "Calculated".to_owned()));
        }
        return Some(rows);
    }
    let extra = |name: &str| {
        let def = extra_named(kind, name).expect("the published property exists");
        data.extra_row(component.id, def)
    };
    let rows = match kind {
        Kind::Table => vec![
            PropertyRow::bool("Active", data.active).id(prop::DATA_ACTIVE),
            extra("AutoCalcFields"),
            extra("CachedUpdates"),
            PropertyRow::choice("DatabaseName", data.databases(), data.database)
                .id(prop::DATA_DATABASE),
            extra("Exclusive"),
            extra("Filter"),
            extra("Filtered"),
            extra("IndexFieldNames"),
            extra("IndexName"),
            extra("MasterFields"),
            extra("MasterSource"),
            PropertyRow::text("Name", component.name.clone()).id(prop::NAME),
            extra("ReadOnly"),
            PropertyRow::choice("TableName", data.table_names(), data.table).id(prop::DATA_TABLE),
            extra("TableType"),
            extra("Tag"),
        ],
        Kind::Query => vec![
            PropertyRow::text("Name", component.name.clone()).id(prop::NAME),
            PropertyRow::choice("DatabaseName", data.databases(), data.database)
                .id(prop::DATA_DATABASE),
            PropertyRow::text("SQL", "select * from customer.db".to_owned()),
            PropertyRow::bool("Active", data.active).id(prop::DATA_ACTIVE),
        ],
        Kind::DataSource => vec![
            extra("AutoEdit"),
            PropertyRow::choice("DataSet", data.table_names(), data.table).id(prop::DATA_DATASET),
            extra("Enabled"),
            PropertyRow::text("Name", component.name.clone()).id(prop::NAME),
            extra("Tag"),
        ],
        Kind::DBGrid => vec![
            extra("Align"),
            extra("Color"),
            extra("Columns"),
            PropertyRow::choice("DataSource", data_source_choices(component), 0)
                .id(prop::DATA_DATASOURCE),
            extra("Enabled"),
            extra("Font"),
            PropertyRow::text("Name", component.name.clone()).id(prop::NAME),
            extra("Options"),
            extra("ReadOnly"),
            extra("TabOrder"),
            extra("TitleFont"),
            extra("Visible"),
        ],
        Kind::DBNavigator => vec![
            PropertyRow::text("Name", component.name.clone()).id(prop::NAME),
            PropertyRow::choice("DataSource", data_source_choices(component), 0)
                .id(prop::DATA_DATASOURCE),
            PropertyRow::integer("Left", component.left, 0, 4000).id(prop::LEFT),
            PropertyRow::integer("Top", component.top, 0, 4000).id(prop::TOP),
            PropertyRow::integer("Width", component.width, 8, 4000).id(prop::WIDTH),
            PropertyRow::integer("Height", component.height, 8, 4000).id(prop::HEIGHT),
        ],
        Kind::DBEdit | Kind::DBText => {
            let mut fields = data.column_names();
            if !fields.iter().any(|name| name == &component.data_field) {
                fields.push(component.data_field.clone());
            }
            vec![
                PropertyRow::text("Name", component.name.clone()).id(prop::NAME),
                PropertyRow::choice("DataSource", data_source_choices(component), 0)
                    .id(prop::DATA_DATASOURCE),
                PropertyRow::choice("DataField", fields, 0).id(prop::DATA_FIELD),
                PropertyRow::integer("Left", component.left, 0, 4000).id(prop::LEFT),
                PropertyRow::integer("Top", component.top, 0, 4000).id(prop::TOP),
                PropertyRow::integer("Width", component.width, 8, 4000).id(prop::WIDTH),
                PropertyRow::integer("Height", component.height, 8, 4000).id(prop::HEIGHT),
            ]
        }
        _ => return None,
    };
    Some(rows)
}

fn data_source_choices(component: &Component) -> Vec<String> {
    vec![component.data_source.clone(), "DataSource1".to_owned()]
}

/// The field's Object Inspector label, for the status line.
pub fn field_label(id: bevel::PropertyId) -> &'static str {
    match id {
        prop::FIELD_NAME => "FieldName",
        prop::FIELD_LABEL => "DisplayLabel",
        prop::FIELD_WIDTH => "DisplayWidth",
        prop::FIELD_ALIGN => "Alignment",
        prop::FIELD_READONLY => "ReadOnly",
        prop::FIELD_VISIBLE => "Visible",
        _ => "Field",
    }
}

const ALIGNMENTS: [&str; 3] = ["taLeftJustify", "taRightJustify", "taCenter"];
const GRID_ALIGNMENTS: [&str; 6] = [
    "alNone", "alTop", "alBottom", "alLeft", "alRight", "alClient",
];
const GRID_OPTIONS: [&str; 4] = ["dgEditing", "dgTitles", "dgIndicator", "dgColumnResize"];
const TABLE_TYPES: [&str; 4] = ["ttDefault", "ttParadox", "ttDBase", "ttASCII"];

/// The kind of a published property that only holds and displays its value.
#[derive(Clone, Copy)]
enum Spec {
    Bool(bool),
    Int(i32),
    Text(&'static str),
    Choice(&'static [&'static str]),
    Set(&'static [&'static str]),
    Color(u32),
}

/// One of the Object Inspector's additional published rows. The ids are above the data
/// components' functional ids (80) and below the persistent fields' (90).
struct ExtraDef {
    id: u32,
    kind: Kind,
    name: &'static str,
    spec: Spec,
}

const EXTRA_DEFS: &[ExtraDef] = &[
    ExtraDef {
        id: 100,
        kind: Kind::Table,
        name: "AutoCalcFields",
        spec: Spec::Bool(false),
    },
    ExtraDef {
        id: 101,
        kind: Kind::Table,
        name: "CachedUpdates",
        spec: Spec::Bool(false),
    },
    ExtraDef {
        id: 102,
        kind: Kind::Table,
        name: "Exclusive",
        spec: Spec::Bool(false),
    },
    ExtraDef {
        id: 103,
        kind: Kind::Table,
        name: "Filter",
        spec: Spec::Text(""),
    },
    ExtraDef {
        id: 104,
        kind: Kind::Table,
        name: "Filtered",
        spec: Spec::Bool(false),
    },
    ExtraDef {
        id: 105,
        kind: Kind::Table,
        name: "IndexFieldNames",
        spec: Spec::Text(""),
    },
    ExtraDef {
        id: 106,
        kind: Kind::Table,
        name: "IndexName",
        spec: Spec::Text(""),
    },
    ExtraDef {
        id: 107,
        kind: Kind::Table,
        name: "MasterFields",
        spec: Spec::Text(""),
    },
    ExtraDef {
        id: 108,
        kind: Kind::Table,
        name: "MasterSource",
        spec: Spec::Text(""),
    },
    ExtraDef {
        id: 109,
        kind: Kind::Table,
        name: "ReadOnly",
        spec: Spec::Bool(false),
    },
    ExtraDef {
        id: 110,
        kind: Kind::Table,
        name: "TableType",
        spec: Spec::Choice(&TABLE_TYPES),
    },
    ExtraDef {
        id: 111,
        kind: Kind::Table,
        name: "Tag",
        spec: Spec::Int(0),
    },
    ExtraDef {
        id: 112,
        kind: Kind::DataSource,
        name: "AutoEdit",
        spec: Spec::Bool(true),
    },
    ExtraDef {
        id: 113,
        kind: Kind::DataSource,
        name: "Enabled",
        spec: Spec::Bool(true),
    },
    ExtraDef {
        id: 114,
        kind: Kind::DataSource,
        name: "Tag",
        spec: Spec::Int(0),
    },
    ExtraDef {
        id: 115,
        kind: Kind::DBGrid,
        name: "Align",
        spec: Spec::Choice(&GRID_ALIGNMENTS),
    },
    ExtraDef {
        id: 116,
        kind: Kind::DBGrid,
        name: "Color",
        spec: Spec::Color(0xffffff),
    },
    ExtraDef {
        id: 117,
        kind: Kind::DBGrid,
        name: "Columns",
        spec: Spec::Text("0"),
    },
    ExtraDef {
        id: 118,
        kind: Kind::DBGrid,
        name: "Enabled",
        spec: Spec::Bool(true),
    },
    ExtraDef {
        id: 119,
        kind: Kind::DBGrid,
        name: "Font",
        spec: Spec::Text("MS Sans Serif"),
    },
    ExtraDef {
        id: 120,
        kind: Kind::DBGrid,
        name: "Options",
        spec: Spec::Set(&GRID_OPTIONS),
    },
    ExtraDef {
        id: 121,
        kind: Kind::DBGrid,
        name: "ReadOnly",
        spec: Spec::Bool(false),
    },
    ExtraDef {
        id: 122,
        kind: Kind::DBGrid,
        name: "TabOrder",
        spec: Spec::Int(0),
    },
    ExtraDef {
        id: 123,
        kind: Kind::DBGrid,
        name: "TitleFont",
        spec: Spec::Text("MS Sans Serif"),
    },
    ExtraDef {
        id: 124,
        kind: Kind::DBGrid,
        name: "Visible",
        spec: Spec::Bool(true),
    },
];

fn extra_def(id: PropertyId) -> Option<&'static ExtraDef> {
    EXTRA_DEFS.iter().find(|def| def.id == id.get())
}

fn extra_named(kind: Kind, name: &str) -> Option<&'static ExtraDef> {
    EXTRA_DEFS
        .iter()
        .find(|def| def.kind == kind && def.name == name)
}

/// The label of an additional published row, for the status line.
pub fn extra_name(id: PropertyId) -> Option<&'static str> {
    extra_def(id).map(|def| def.name)
}

pub fn extra_is_color(id: PropertyId) -> bool {
    extra_def(id).is_some_and(|def| matches!(def.spec, Spec::Color(_)))
}

impl ExtraDef {
    fn default_value(&self) -> Value {
        match self.spec {
            Spec::Bool(value) => Value::Bool(value),
            Spec::Int(value) => Value::Integer(value),
            Spec::Text(value) => Value::Text(value.to_owned()),
            Spec::Choice(_) => Value::Enum(0),
            Spec::Set(items) => Value::Set(items.iter().map(|item| (*item).to_owned()).collect()),
            Spec::Color(rgb) => Value::Color(Color::rgb(rgb)),
        }
    }

    fn row(&self, value: &Value) -> PropertyRow {
        match self.spec {
            Spec::Bool(_) => PropertyRow::bool(self.name, value.as_bool().unwrap_or_default()),
            Spec::Int(_) => {
                PropertyRow::integer(self.name, value.as_integer().unwrap_or_default(), 0, 4000)
            }
            Spec::Text(_) => PropertyRow::text(self.name, value.as_text().unwrap_or_default()),
            Spec::Choice(options) => PropertyRow::choice(
                self.name,
                options.iter().copied(),
                value.as_index().unwrap_or_default(),
            ),
            Spec::Set(items) => PropertyRow::set(
                self.name,
                value
                    .as_set()
                    .map(<[String]>::to_vec)
                    .unwrap_or_else(|| items.iter().map(|item| (*item).to_owned()).collect()),
            ),
            Spec::Color(_) => {
                PropertyRow::color(self.name, value.as_color().unwrap_or(Color::rgb(0xffffff)))
                    .dialog()
            }
        }
        .id(self.id)
    }
}

/// Applies a field's property row. Returns whether the designer grid must be rebuilt.
pub fn apply_field_property(
    data: &mut DataModel,
    id: bevel::PropertyId,
    value: &bevel::Value,
) -> bool {
    let Some(index) = data.selected_field else {
        return false;
    };
    let Some(field) = data.fields.get_mut(index) else {
        return false;
    };
    match id {
        prop::FIELD_NAME => {
            if let Some(text) = value.as_text() {
                field.name = text.trim().to_owned();
            }
        }
        prop::FIELD_LABEL => {
            if let Some(text) = value.as_text() {
                field.label = text.to_owned();
            }
        }
        prop::FIELD_WIDTH => {
            if let Some(width) = value.as_integer() {
                field.width = width.clamp(1, 4000);
            }
        }
        prop::FIELD_ALIGN => {
            if let Some(align) = value.as_index() {
                field.align = align.min(2);
            }
        }
        prop::FIELD_READONLY => {
            if let Some(read_only) = value.as_bool() {
                field.read_only = read_only;
            }
        }
        prop::FIELD_VISIBLE => {
            if let Some(visible) = value.as_bool() {
                field.visible = visible;
            }
        }
        _ => return false,
    }
    true
}

/// Creates the Fields Editor as a floating tool window, like the Menu Designer.
pub fn show_fields_editor(
    ui: &mut Ui<Msg>,
    dock: Handle<DockHost<Msg>>,
    images: &ImageList,
    _data: &DataModel,
) -> FieldsEditor {
    let (panel, body) = ui.dock_tool(
        dock,
        DockPanel::new("Form1->Table1").id("fields_editor"),
        DockSide::Bottom,
        Panel::new().bevel_outer(Bevel::None),
    );
    let mut bar = ToolBar::new()
        .flat(true)
        .button_size(22, 22)
        .with_images(images.clone())
        .bounds(0, 0, 0, 24)
        .align(Align::Top);
    for (index, (caption, image)) in [
        ("First", icon::NAV_FIRST),
        ("Prior", icon::NAV_PRIOR),
        ("Next", icon::NAV_NEXT),
        ("Last", icon::NAV_LAST),
    ]
    .iter()
    .enumerate()
    {
        let index = index as u8;
        bar = bar.button(
            ToolButton::new(*caption)
                .image(*image)
                .hint(*caption)
                .on_click_with(move || Msg::FieldNav(index)),
        );
    }
    let nav = ui.add(body, bar);
    let mut list = ListView::new()
        .with_style(ListViewStyle::Report)
        .row_select(true)
        .hide_selection(false)
        .bounds(0, 24, 0, 0)
        .align(Align::Client)
        .on_change(Msg::FieldSelected);
    for column in [
        Column::new("FieldName").with_width(110),
        Column::new("DisplayLabel").with_width(90),
        Column::new("Width").with_width(50),
    ] {
        list = list.column(column);
    }
    let list = ui.add(body, list);
    ui.float(panel, Rect::new(220, 140, 300, 190));
    ui.activate_panel(panel);
    if let Some(form) = ui.floating_form(panel) {
        ui.set_form_context_menu(form, Msg::FieldContext);
    }
    FieldsEditor {
        panel,
        nav,
        list,
        selected: None,
    }
}

/// The Add Fields... dialog: every table column in a multi-select list.
pub fn show_add_fields(ui: &mut Ui<Msg>, owner: FormId, data: &DataModel) -> AddFieldsDialog {
    let candidates = data.column_names();
    let mut form = ui
        .form()
        .caption("Add Fields")
        .size(300, 260)
        .border(bevel::BorderStyle::Dialog)
        .modal(owner)
        .centered()
        .on_result(Msg::AddFieldsResult);
    form.add(Label::new("Available fields:").bounds(10, 8, 200, 14));
    let items: Vec<ListItem> = candidates.iter().map(ListItem::new).collect();
    let list = form.add(
        ListView::new()
            .with_style(ListViewStyle::List)
            .multi_select(true)
            .row_select(true)
            .show_header(false)
            .column(Column::new("Field").with_width(268))
            .items(items)
            .bounds(10, 26, 280, 176)
            .on_change(|_| Msg::Status("Add Fields")),
    );
    form.add(
        Button::new("OK")
            .default(true)
            .modal_result(ModalResult::Ok)
            .bounds(108, 210, 80, 24),
    );
    form.add(
        Button::new("Cancel")
            .cancel(true)
            .modal_result(ModalResult::Cancel)
            .bounds(196, 210, 80, 24),
    );
    let form = form.id();
    // CB5 starts every available field selected, so OK adds them all.
    ui[list].set_selected(Some(0));
    for row in 0..candidates.len() {
        ui[list].set_selected_row(row, true);
    }
    ui.focus(list);
    AddFieldsDialog {
        form,
        list,
        candidates,
    }
}

/// Builds the run-time form: a live DBGrid, the ten-button navigator and the DBEdit/DBText
/// pair that follow the current row.
pub fn show_runtime(
    ui: &mut Ui<Msg>,
    data: &DataModel,
    _owner: FormId,
    images: &ImageList,
) -> RunningForm {
    let mut form = ui
        .form()
        .caption("Form1")
        .size(440, 320)
        .border(bevel::BorderStyle::Sizeable)
        .centered()
        .on_close(Msg::RuntimeClosed);
    let form_id = form.id();
    let grid = form.add(
        Grid::new()
            .indicator(true)
            .header(true)
            .row_select(true)
            .with_row_height(18)
            .on_select(|row, _| Msg::DataGridSelect(row))
            .on_edit(Msg::DataCellEdited)
            .bounds(12, 12, 416, 220),
    );
    let nav = form.add(data.navigator(images).bounds(12, 240, 260, 26));
    let edit = form.add(
        Edit::new("")
            .bounds(12, 274, 200, 21)
            .on_change(Msg::DataDbEditChanged),
    );
    let text = form.add(Label::new("").bounds(12, 300, 300, 14));
    let running = RunningForm {
        form: form_id,
        grid,
        nav,
        edit,
        text,
    };
    data.sync_running(ui);
    ui.focus(grid);
    running
}

/// The designers' data components' 16×16 glyph indices, by kind.
pub fn glyph_for(kind: Kind) -> Option<usize> {
    match kind {
        Kind::Table => Some(icon::DATA_TABLE),
        Kind::Query => Some(icon::DATA_QUERY),
        Kind::DataSource => Some(icon::DATA_SOURCE),
        Kind::DBGrid => Some(icon::DBGRID),
        Kind::DBNavigator => Some(icon::NAVIGATOR),
        Kind::DBEdit => Some(icon::DBEDIT),
        Kind::DBText => Some(icon::DBTEXT),
        _ => None,
    }
}

/// The data module's design surface items: non-visual component glyphs with their captions
/// underneath, as CB5 draws them. The glyphs are supplied by the caller's image list.
pub fn data_module_items(images: &ImageList) -> Vec<bevel::DesignItem<Msg>> {
    [
        ("Table1", 24, 24, icon::DATA_TABLE),
        ("DataSource1", 100, 24, icon::DATA_SOURCE),
        ("Query1", 176, 24, icon::DATA_QUERY),
    ]
    .into_iter()
    .enumerate()
    .map(|(index, (name, x, y, glyph))| {
        let mut item =
            bevel::DesignItem::component(index as u32 + 1, Rect::new(x, y, 32, 32), name);
        if let Some(image) = images.get(glyph) {
            item = item.image(image.clone());
        }
        item
    })
    .collect()
}

/// The data module's white form colour.
pub fn data_module_color() -> bevel::Color {
    bevel::Color::rgb(0xffffff)
}

/// The Fields Editor's context menu.
pub fn context_menu() -> bevel::Menu<Msg> {
    bevel::Menu::new()
        .item(bevel::MenuItem::new("Add fields...").on_click(Msg::FieldAction(0)))
        .item(bevel::MenuItem::new("New field...").on_click(Msg::FieldAction(1)))
        .separator()
        .item(bevel::MenuItem::new("Add all fields").on_click(Msg::FieldAction(2)))
        .item(bevel::MenuItem::new("Select All").on_click(Msg::FieldAction(3)))
        .item(bevel::MenuItem::new("Delete").on_click(Msg::FieldAction(4)))
}
