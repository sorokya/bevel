//! Bevel Workbench's Debug → QuickWatch window.
//!
//! VS.NET 2002's QuickWatch is a small modal-looking dialog with an expression combo, a
//! "Current value:" grid of Name / Value / Type and Recalculate / Add Watch / Close / Help.
//! An object row expands with `+`/`-` into its fields and properties, and the Value cell is
//! editable so the grid can change a variable as well as show it. The expansion tree is
//! built by the app from `debug.rs`'s object catalogue; this file owns only the dialog's
//! widgets and its expanded-row set.

use bevel::{Button, ComboBox, FormId, Grid, GridColumn, GridRowDetail, Handle, Label, Ui};

use crate::Msg;

/// What a QuickWatch control asked for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum QuickWatchAction {
    Recalculate,
    AddWatch,
    Close,
    Help,
    /// A row's `+`/`-` was double-clicked.
    Toggle(usize),
    /// The Value cell of `row` was edited.
    ValueEdited(usize, String),
}

/// One row the app asks the grid to show.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WatchRow {
    /// The expression path the row stands for, for expansion and value edits.
    pub path: String,
    pub name: String,
    pub value: String,
    pub type_name: String,
    pub expandable: bool,
    /// Text inset in pixels for the first column.
    pub indent: i32,
    /// `Some(expanded)` draws the 9×9 box; non-expandable rows leave it `None`.
    pub expander: Option<bool>,
}

/// The live QuickWatch window.
pub struct QuickWatchDialog {
    form: FormId,
    expression: Handle<ComboBox<Msg>>,
    grid: Handle<Grid<Msg>>,
    rows: Vec<WatchRow>,
    expanded: Vec<String>,
}

impl QuickWatchDialog {
    pub fn show(ui: &mut Ui<Msg>, owner: FormId, history: &[String], expression: &str) -> Self {
        let position = ui
            .form_rect(owner)
            .map(|rect| (rect.x + 120, rect.y + 80))
            .unwrap_or((180, 140));
        let mut form = ui
            .form()
            .caption("QuickWatch")
            .position(position.0, position.1)
            .size(520, 322)
            .border(bevel::BorderStyle::Dialog)
            .help(true)
            .on_close(Msg::QuickWatch(QuickWatchAction::Close));
        let form_id = form.id();

        form.add(Label::new("&Expression:").bounds(10, 10, 74, 14));
        let expression_box = form.add(
            ComboBox::new()
                .items(history.to_vec())
                .with_selected(0)
                .bounds(10, 26, 500, 21),
        );
        form.add(Label::new("Current value:").bounds(10, 56, 110, 14));
        let grid = form.add(
            Grid::new()
                .indicator(false)
                .header(true)
                .with_row_height(18)
                .column(GridColumn::new("Name").with_width(120).read_only())
                .column(GridColumn::new("Value").with_width(140))
                .column(GridColumn::new("Type").with_width(220).read_only())
                .bounds(10, 72, 500, 182)
                .on_edit(|row, col, text| {
                    if col == 1 {
                        Msg::QuickWatch(QuickWatchAction::ValueEdited(row, text))
                    } else {
                        Msg::Status("QuickWatch")
                    }
                })
                .on_expander(|row| Msg::QuickWatch(QuickWatchAction::Toggle(row)))
                .on_activate(|row, _| Msg::QuickWatch(QuickWatchAction::Toggle(row))),
        );
        let buttons: [(&str, QuickWatchAction, i32); 4] = [
            ("&Recalculate", QuickWatchAction::Recalculate, 10),
            ("&Add Watch", QuickWatchAction::AddWatch, 88),
            ("&Close", QuickWatchAction::Close, 344),
            ("&Help", QuickWatchAction::Help, 422),
        ];
        for (caption, action, x) in buttons {
            form.add(
                Button::new(caption)
                    .bounds(x, 262, 72, 23)
                    .on_click(Msg::QuickWatch(action)),
            );
        }
        if !expression.is_empty() {
            ui[expression_box].set_text(expression);
        }
        ui.focus(expression_box);
        Self {
            form: form_id,
            expression: expression_box,
            grid,
            rows: Vec::new(),
            expanded: Vec::new(),
        }
    }

    pub fn form(&self) -> FormId {
        self.form
    }

    #[cfg(all(test, not(target_arch = "wasm32")))]
    pub fn expression(&self) -> Handle<ComboBox<Msg>> {
        self.expression
    }

    pub fn expression_text(&self, ui: &Ui<Msg>) -> String {
        ui[self.expression].text()
    }

    pub fn set_history(&self, ui: &mut Ui<Msg>, history: &[String]) {
        let text = ui[self.expression].text();
        ui[self.expression].set_items(history.to_vec());
        ui[self.expression].set_text(text);
    }

    pub fn rows(&self) -> &[WatchRow] {
        &self.rows
    }

    pub fn expanded(&self) -> &[String] {
        &self.expanded
    }

    pub fn reset_expansion(&mut self) {
        self.expanded.clear();
    }

    pub fn toggle(&mut self, path: &str) {
        if let Some(index) = self.expanded.iter().position(|entry| entry == path) {
            self.expanded.remove(index);
        } else {
            self.expanded.push(path.to_owned());
        }
    }

    pub fn set_rows(&mut self, ui: &mut Ui<Msg>, rows: Vec<WatchRow>) {
        let cells: Vec<Vec<String>> = rows
            .iter()
            .map(|row| vec![row.name.clone(), row.value.clone(), row.type_name.clone()])
            .collect();
        ui[self.grid].set_cells(cells);
        ui[self.grid].set_row_details(rows.iter().map(|row| GridRowDetail {
            indent: row.indent,
            expander: row.expander,
        }));
        self.rows = rows;
    }

    pub fn focus_expression(&self, ui: &mut Ui<Msg>) {
        ui.focus(self.expression);
    }
}
