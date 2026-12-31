//! Bevel Studio's Run → Evaluate/Modify dialog and its Debug Inspector tool windows.
//!
//! C++Builder 5's Evaluate/Modify window is a small modeless dialog: an expression combo with
//! history, a read-only grey Result memo, a New value field and Evaluate / Modify / Watch /
//! Inspect / Help. The Debug Inspector is a separate small window per inspected object with
//! Data, Methods and Properties tabs and the object's type in a status line. Both are built
//! from bevel's ordinary widgets; the debugger model and the expression language live in
//! `debug.rs` and `examples/shared/eval.rs`.

use bevel::{
    Align, Anchors, Bevel, Button, ComboBox, ComboStyle, Edit, FormId, Grid, GridColumn, Handle,
    Label, Memo, PageControl, TabSheet, Ui,
};

use crate::Msg;
use crate::eval;

/// What a button or the close box in the Evaluate/Modify dialog asked for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EvalAction {
    Evaluate,
    Modify,
    Watch,
    Inspect,
    Help,
    Close,
}

/// The live Evaluate/Modify window.
#[derive(Clone, Copy)]
pub struct EvalDialog {
    form: FormId,
    expression: Handle<ComboBox<Msg>>,
    result: Handle<Memo<Msg>>,
    new_value: Handle<Edit<Msg>>,
}

impl EvalDialog {
    pub fn show(ui: &mut Ui<Msg>, owner: FormId, history: &[String], expression: &str) -> Self {
        let position = ui
            .form_rect(owner)
            .map(|rect| (rect.x + 90, rect.y + 70))
            .unwrap_or((160, 120));
        let mut form = ui
            .form()
            .caption("Evaluate/Modify")
            .position(position.0, position.1)
            .size(418, 286)
            .border(bevel::BorderStyle::Dialog)
            .help(true)
            .on_close(Msg::EvalAction(EvalAction::Close));
        let form_id = form.id();

        form.add(Label::new("&Expression:").bounds(10, 10, 74, 14));
        let expression_box = form.add(
            ComboBox::new()
                .items(history.to_vec())
                .with_selected(0)
                .bounds(10, 26, 398, 21),
        );
        form.add(Label::new("&Result:").bounds(10, 56, 50, 14));
        let result = form.add(
            Memo::new("")
                .read_only(true)
                .with_scroll_bars(bevel::ScrollBars::Vertical)
                .bounds(10, 72, 398, 108),
        );
        form.add(Label::new("&New value:").bounds(10, 190, 74, 14));
        let new_value = form.add(Edit::new("").bounds(10, 206, 398, 21));
        let buttons: [(&str, EvalAction, i32); 5] = [
            ("&Evaluate", EvalAction::Evaluate, 10),
            ("&Modify", EvalAction::Modify, 90),
            ("&Watch", EvalAction::Watch, 170),
            ("&Inspect", EvalAction::Inspect, 250),
            ("&Help", EvalAction::Help, 336),
        ];
        for (caption, action, x) in buttons {
            form.add(
                Button::new(caption)
                    .bounds(x, 242, 72, 23)
                    .on_click(Msg::EvalAction(action)),
            );
        }
        if !expression.is_empty() {
            ui[expression_box].set_text(expression);
        }
        ui.focus(expression_box);
        Self {
            form: form_id,
            expression: expression_box,
            result,
            new_value,
        }
    }

    pub fn form(&self) -> FormId {
        self.form
    }

    #[cfg(all(test, not(target_arch = "wasm32")))]
    pub fn expression(&self) -> Handle<ComboBox<Msg>> {
        self.expression
    }

    #[cfg(all(test, not(target_arch = "wasm32")))]
    pub fn new_value(&self) -> Handle<Edit<Msg>> {
        self.new_value
    }

    pub fn expression_text(&self, ui: &Ui<Msg>) -> String {
        ui[self.expression].text()
    }

    pub fn new_value_text(&self, ui: &Ui<Msg>) -> String {
        ui[self.new_value].text().to_owned()
    }

    pub fn set_result(&self, ui: &mut Ui<Msg>, text: impl Into<String>) {
        ui[self.result].set_text(text);
    }

    #[cfg(all(test, not(target_arch = "wasm32")))]
    pub fn result_text(&self, ui: &Ui<Msg>) -> String {
        ui[self.result].text().to_owned()
    }

    pub fn set_history(&self, ui: &mut Ui<Msg>, history: &[String]) {
        let text = ui[self.expression].text();
        ui[self.expression].set_items(history.to_vec());
        ui[self.expression].set_text(text);
    }

    pub fn focus_expression(&self, ui: &mut Ui<Msg>) {
        ui.focus(self.expression);
    }
}

/// One Debug Inspector window.
///
/// `pages`, `data`, `methods`, `properties` and `status` are read by the harness after the
/// window is built, so the non-test binary keeps them for introspection.
#[allow(dead_code)]
pub struct InspectorWindow {
    pub path: String,
    pub form: FormId,
    pub object_box: Handle<ComboBox<Msg>>,
    pub pages: Handle<PageControl<Msg>>,
    pub data: Handle<Grid<Msg>>,
    pub methods: Handle<Grid<Msg>>,
    pub properties: Handle<Grid<Msg>>,
    pub status: Handle<Label>,
    /// Object-valued rows per page, aligned with each grid's rows.
    objects: Vec<Vec<Option<String>>>,
}

impl InspectorWindow {
    /// Builds the narrow "Debug Inspector" tool window for `object`, placed beside the owner.
    pub fn show(ui: &mut Ui<Msg>, object: &eval::ObjectInfo, cascade: usize) -> Self {
        let mut form = ui
            .form()
            .caption("Debug Inspector")
            .position(180 + cascade as i32 * 24, 150 + cascade as i32 * 24)
            .size(260, 320)
            .on_close(Msg::InspectorClosed(object.path.clone()));
        let form_id = form.id();

        let display_type = object.type_name.trim_end_matches(" *").to_owned();
        let title = format!(
            "{}: {} ${:08X}",
            object.path,
            display_type,
            inspector_address(&object.path)
        );
        let object_box = form.add(
            ComboBox::new()
                .style(ComboStyle::DropDownList)
                .items([title])
                .with_selected(0)
                .anchors(Anchors::LEFT | Anchors::TOP | Anchors::RIGHT)
                .bounds(6, 6, 248, 21),
        );
        let pages = form.add(
            PageControl::new()
                .anchors(Anchors::ALL)
                .bounds(6, 32, 248, 238),
        );
        let mut grids = Vec::new();
        let mut grid_cells = Vec::new();
        let mut grid_objects = Vec::new();
        for (page_index, (page, kind)) in [
            ("Data", eval::MemberKind::Data),
            ("Methods", eval::MemberKind::Method),
            ("Properties", eval::MemberKind::Property),
        ]
        .into_iter()
        .enumerate()
        {
            let sheet = form.add_to(pages, TabSheet::new(page));
            let body = form.add_to(
                sheet,
                bevel::Panel::new()
                    .bevel_outer(Bevel::None)
                    .align(Align::Client),
            );
            let grid = form.add_to(
                body,
                Grid::new()
                    .indicator(false)
                    .header(true)
                    .with_row_height(18)
                    .column(GridColumn::new("Name").with_width(108).read_only())
                    .column(GridColumn::new("Value").with_width(128).read_only())
                    .align(Align::Client)
                    .on_activate(move |row, _| Msg::InspectRow(form_id, page_index, row)),
            );
            let cells: Vec<Vec<String>> = object
                .members
                .iter()
                .filter(|member| member.kind == kind)
                .map(|member| {
                    vec![
                        member.name.clone(),
                        member.value.display(eval::Dialect::Cpp),
                    ]
                })
                .collect();
            let children: Vec<Option<String>> = object
                .members
                .iter()
                .filter(|member| member.kind == kind)
                .map(|member| match member.value {
                    eval::Value::Object { .. } => Some(format!("{}.{}", object.path, member.name)),
                    _ => None,
                })
                .collect();
            grids.push(grid);
            grid_cells.push(cells);
            grid_objects.push(children);
        }
        // The label paints a plain line; a sunken panel behind it gives the status-bar look
        // without adding a dock host to a tool window.
        let frame = form.add(
            bevel::Panel::new()
                .bevel_outer(Bevel::Lowered)
                .anchors(Anchors::LEFT | Anchors::RIGHT | Anchors::BOTTOM)
                .bounds(6, 276, 248, 18),
        );
        let status = form.add(
            Label::new(object.type_name.clone())
                .anchors(Anchors::LEFT | Anchors::RIGHT | Anchors::BOTTOM)
                .bounds(9, 278, 242, 14),
        );
        for (grid, cells) in grids.iter().zip(grid_cells) {
            ui[*grid].set_cells(cells);
        }
        ui[frame].set_enabled(false);
        let window = Self {
            path: object.path.clone(),
            form: form_id,
            object_box,
            pages,
            data: grids[0],
            methods: grids[1],
            properties: grids[2],
            status,
            objects: grid_objects,
        };
        ui.focus(window.data);
        window
    }

    pub fn form(&self) -> FormId {
        self.form
    }

    pub fn object_at(&self, page: usize, row: usize) -> Option<&str> {
        self.objects.get(page)?.get(row)?.as_deref()
    }
}

/// An original, stable fake code address for the inspector's object combo.
fn inspector_address(path: &str) -> u32 {
    if path.eq_ignore_ascii_case("Edit1") {
        return 0x00A3_F2C0;
    }
    let mut hash = 0x811C_9DC5u32;
    for byte in path.bytes() {
        hash ^= u32::from(byte);
        hash = hash.wrapping_mul(0x0100_0193);
    }
    0x00A0_0000 | (hash & 0x0003_FFF0)
}
