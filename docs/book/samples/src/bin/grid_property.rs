//! An editable grid beside a property grid showing the selected row.

use bevel::{
    Alignment, Application, Grid, GridColumn, Handle, Label, PropertyGrid, PropertyRow,
    PropertySort, Ui, Value,
};

#[derive(Clone)]
pub enum Msg {
    Edit(usize, usize, String),
    Select(usize, usize),
    PropertyChanged(bevel::PropertyId, Value),
}

struct Item {
    name: String,
    kind: String,
    count: i32,
    fragile: bool,
}

pub struct App {
    items: Vec<Item>,
    grid: Handle<Grid<Msg>>,
    props: Handle<PropertyGrid<Msg>>,
}

impl App {
    fn refresh(&mut self, ui: &mut Ui<Msg>) {
        ui[self.grid].set_cells(self.items.iter().map(|item| {
            vec![
                item.name.clone(),
                item.kind.clone(),
                item.count.to_string(),
                if item.fragile { "True" } else { "False" }.into(),
            ]
        }));
    }
}

impl Application for App {
    type Message = Msg;

    fn init(ui: &mut Ui<Msg>) -> Self {
        let mut form = ui.form().caption("Inventory").size(720, 380);

        form.add(
            Label::new("Items in the storeroom")
                .bold(true)
                .bounds(12, 10, 300, 16),
        );
        let grid = form.add(
            Grid::new()
                .row_select(true)
                .bounds(12, 34, 380, 300)
                .column(GridColumn::new("Name").with_width(150))
                .column(
                    GridColumn::new("Kind")
                        .with_width(100)
                        .combo(["Tool", "Supply", "Food"]),
                )
                .column(
                    GridColumn::new("Count")
                        .with_width(64)
                        .with_alignment(Alignment::Right),
                )
                .column(GridColumn::new("Fragile").with_width(56).check())
                .on_select(Msg::Select)
                .on_edit(Msg::Edit),
        );
        let props = form.add(
            PropertyGrid::new()
                .name("Selected item")
                .sort(PropertySort::Category)
                .description(true)
                .bounds(404, 34, 304, 300)
                .on_change(Msg::PropertyChanged),
        );

        let items = vec![
            Item {
                name: "Rope".into(),
                kind: "Tool".into(),
                count: 12,
                fragile: false,
            },
            Item {
                name: "Lantern".into(),
                kind: "Tool".into(),
                count: 3,
                fragile: true,
            },
            Item {
                name: "Candle".into(),
                kind: "Supply".into(),
                count: 24,
                fragile: true,
            },
        ];
        let mut app = App { items, grid, props };
        app.refresh(ui);
        ui[grid].set_selected(Some((0, 0)));
        app.show_properties(ui, 0);
        app
    }

    fn update(&mut self, message: Msg, ui: &mut Ui<Msg>) {
        match message {
            Msg::Select(row, _) => self.show_properties(ui, row),
            Msg::Edit(row, col, text) => {
                let Some(item) = self.items.get_mut(row) else {
                    return;
                };
                match col {
                    0 => item.name = text,
                    1 => item.kind = text,
                    2 => item.count = text.parse().unwrap_or(item.count),
                    3 => item.fragile = matches!(text.as_str(), "True" | "true"),
                    _ => {}
                }
                self.refresh(ui);
                self.show_properties(ui, row);
            }
            Msg::PropertyChanged(id, value) => {
                if let Some(row) = ui[self.grid].caret().map(|(row, _)| row)
                    && let Some(item) = self.items.get_mut(row)
                {
                    if id == bevel::PropertyId::new(1) {
                        item.name = value.as_text().unwrap_or(&item.name).into();
                    } else if id == bevel::PropertyId::new(3) {
                        item.count = value.as_integer().unwrap_or(item.count);
                    } else if id == bevel::PropertyId::new(4) {
                        item.fragile = value.as_bool().unwrap_or(item.fragile);
                    }
                    self.refresh(ui);
                }
            }
        }
    }
}

impl App {
    fn show_properties(&self, ui: &mut Ui<Msg>, row: usize) {
        let Some(item) = self.items.get(row) else {
            return;
        };
        ui[self.props].set_rows([
            PropertyRow::category(
                "Item",
                [
                    PropertyRow::text("Name", item.name.clone()).id(1),
                    PropertyRow::read_only("Kind", item.kind.clone()).id(2),
                    PropertyRow::integer("Count", item.count, 0, 999)
                        .spin()
                        .id(3),
                    PropertyRow::bool("Fragile", item.fragile).id(4),
                ],
            ),
            PropertyRow::category(
                "Notes",
                [PropertyRow::text("Description", "Stored in the north room.").id(5)],
            ),
        ]);
    }
}

fn main() -> Result<(), bevel::Error> {
    bevel::run::<App>()
}
