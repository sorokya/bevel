//! An editable grid beside a property grid showing the selected row.

use bevel::{
    Alignment, Application, Grid, GridColumn, Handle, Image, Label, PropertyGrid, PropertyRow,
    PropertySort, Ui, Value,
};

const WIDTH: i32 = 700;
const HEIGHT: i32 = 286;
const MARGIN: i32 = 11;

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

fn put(pixels: &mut [u8], x: i32, y: i32, color: [u8; 4]) {
    if (0..16).contains(&x) && (0..16).contains(&y) {
        let at = ((y * 16 + x) * 4) as usize;
        pixels[at..at + 4].copy_from_slice(&color);
    }
}

fn item_icon(name: &str) -> Image {
    let mut pixels = vec![0u8; 16 * 16 * 4];
    match name {
        "Rope" => {
            for y in 0..16 {
                for x in 0..16 {
                    let dx = x - 8;
                    let dy = y - 8;
                    let d = dx * dx + dy * dy;
                    if (12..=24).contains(&d) || (48..=64).contains(&d) {
                        put(&mut pixels, x, y, [0xa0, 0x70, 0x30, 0xff]);
                    }
                }
            }
        }
        "Lantern" => {
            for y in 4..13 {
                for x in 5..11 {
                    put(&mut pixels, x, y, [0xf0, 0xc0, 0x40, 0xff]);
                }
            }
            for x in 5..11 {
                put(&mut pixels, x, 3, [0x40, 0x40, 0x40, 0xff]);
                put(&mut pixels, x, 13, [0x40, 0x40, 0x40, 0xff]);
            }
            for y in 4..13 {
                put(&mut pixels, 4, y, [0x40, 0x40, 0x40, 0xff]);
                put(&mut pixels, 11, y, [0x40, 0x40, 0x40, 0xff]);
            }
            put(&mut pixels, 7, 2, [0x80, 0x80, 0x80, 0xff]);
            put(&mut pixels, 8, 2, [0x80, 0x80, 0x80, 0xff]);
        }
        _ => {
            for y in 4..14 {
                for x in 6..10 {
                    put(&mut pixels, x, y, [0xf0, 0xe8, 0xc8, 0xff]);
                }
            }
            put(&mut pixels, 7, 2, [0xd0, 0x60, 0x20, 0xff]);
            put(&mut pixels, 8, 2, [0xd0, 0x60, 0x20, 0xff]);
            put(&mut pixels, 7, 3, [0xf0, 0xc0, 0x30, 0xff]);
            put(&mut pixels, 8, 3, [0xf0, 0xc0, 0x30, 0xff]);
        }
    }
    Image::from_rgba(16, 16, pixels).expect("a 16×16 item icon")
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
        for (row, item) in self.items.iter().enumerate() {
            ui[self.grid].set_cell_image(row, 0, Some(item_icon(&item.name)));
        }
    }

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

impl Application for App {
    type Message = Msg;

    fn init(ui: &mut Ui<Msg>) -> Self {
        let mut form = ui.form().caption("Inventory").client_size(WIDTH, HEIGHT);

        form.add(
            Label::new("Items in the storeroom")
                .bold(true)
                .bounds(MARGIN, MARGIN, 260, 16),
        );
        let grid = form.add(
            Grid::new()
                .row_select(true)
                .bounds(MARGIN, 35, 376, 240)
                .column(GridColumn::new("Name").with_width(140))
                .column(
                    GridColumn::new("Kind")
                        .with_width(90)
                        .combo(["Tool", "Supply", "Food"]),
                )
                .column(
                    GridColumn::new("Count")
                        .with_width(60)
                        .with_alignment(Alignment::Right),
                )
                .column(GridColumn::new("Fragile").with_width(60).check())
                .on_select(Msg::Select)
                .on_edit(Msg::Edit),
        );
        let props = form.add(
            PropertyGrid::new()
                .name("Selected item")
                .sort(PropertySort::Category)
                .description(true)
                .bounds(405, 35, 284, 240)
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

fn main() -> Result<(), bevel::Error> {
    bevel::run::<App>()
}
