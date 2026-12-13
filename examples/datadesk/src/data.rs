//! The made-up catalogue the Data Desk browses: customers, orders and parts, generated from
//! a fixed seed so every run and every platform shows the same rows.

use bevel::Alignment;

/// A column of a table: the caption, how wide it opens and how its values are drawn.
#[derive(Debug, Clone, Copy)]
pub struct Field {
    pub caption: &'static str,
    /// The key the SQL page matches (`WHERE City = ...`).
    pub key: &'static str,
    pub width: i32,
    pub align: Alignment,
    pub check: bool,
}

/// A table of the demo's alias.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Table {
    Customers,
    Orders,
    Parts,
}

pub const TABLES: [Table; 3] = [Table::Customers, Table::Orders, Table::Parts];

impl Table {
    pub fn name(self) -> &'static str {
        match self {
            Table::Customers => "Customers",
            Table::Orders => "Orders",
            Table::Parts => "Parts",
        }
    }

    pub fn fields(self) -> &'static [Field] {
        match self {
            Table::Customers => CUSTOMERS,
            Table::Orders => ORDERS,
            Table::Parts => PARTS,
        }
    }

    pub fn index(self) -> usize {
        match self {
            Table::Customers => 0,
            Table::Orders => 1,
            Table::Parts => 2,
        }
    }

    pub fn from_index(index: usize) -> Self {
        TABLES[index.min(TABLES.len() - 1)]
    }
}

const CUSTOMERS: &[Field] = &[
    Field {
        caption: "Id",
        key: "Id",
        width: 46,
        align: Alignment::Right,
        check: false,
    },
    Field {
        caption: "Name",
        key: "Name",
        width: 112,
        align: Alignment::Left,
        check: false,
    },
    Field {
        caption: "City",
        key: "City",
        width: 80,
        align: Alignment::Left,
        check: false,
    },
    Field {
        caption: "Country",
        key: "Country",
        width: 84,
        align: Alignment::Left,
        check: false,
    },
    Field {
        caption: "Joined",
        key: "Joined",
        width: 70,
        align: Alignment::Center,
        check: false,
    },
    Field {
        caption: "Active",
        key: "Active",
        width: 48,
        align: Alignment::Left,
        check: true,
    },
    Field {
        caption: "Credit",
        key: "Credit",
        width: 62,
        align: Alignment::Right,
        check: false,
    },
];

const ORDERS: &[Field] = &[
    Field {
        caption: "Id",
        key: "Id",
        width: 58,
        align: Alignment::Right,
        check: false,
    },
    Field {
        caption: "Customer",
        key: "Customer",
        width: 104,
        align: Alignment::Left,
        check: false,
    },
    Field {
        caption: "Part",
        key: "Part",
        width: 104,
        align: Alignment::Left,
        check: false,
    },
    Field {
        caption: "Qty",
        key: "Qty",
        width: 42,
        align: Alignment::Right,
        check: false,
    },
    Field {
        caption: "Total",
        key: "Total",
        width: 66,
        align: Alignment::Right,
        check: false,
    },
    Field {
        caption: "Status",
        key: "Status",
        width: 66,
        align: Alignment::Left,
        check: false,
    },
    Field {
        caption: "Ordered",
        key: "Ordered",
        width: 66,
        align: Alignment::Center,
        check: false,
    },
];

const PARTS: &[Field] = &[
    Field {
        caption: "Id",
        key: "Id",
        width: 60,
        align: Alignment::Right,
        check: false,
    },
    Field {
        caption: "Part",
        key: "Part",
        width: 150,
        align: Alignment::Left,
        check: false,
    },
    Field {
        caption: "Category",
        key: "Category",
        width: 100,
        align: Alignment::Left,
        check: false,
    },
    Field {
        caption: "Price",
        key: "Price",
        width: 70,
        align: Alignment::Right,
        check: false,
    },
    Field {
        caption: "Stock",
        key: "Stock",
        width: 60,
        align: Alignment::Right,
        check: false,
    },
    Field {
        caption: "Active",
        key: "Active",
        width: 48,
        align: Alignment::Left,
        check: true,
    },
];

/// The demo's three tables. Every cell is a string, as the grid shows it; numbers are
/// formatted once when the data is generated.
#[derive(Debug)]
pub struct Dataset {
    customers: Vec<Vec<String>>,
    orders: Vec<Vec<String>>,
    parts: Vec<Vec<String>>,
}

const FIRST: [&str; 12] = [
    "Anja", "Boris", "Chen", "Dalia", "Elias", "Fiona", "Gunnar", "Hana", "Ivo", "Jana", "Kiran",
    "Lena",
];
const LAST: [&str; 12] = [
    "Berg",
    "Costa",
    "Dvorak",
    "Eriksen",
    "Fischer",
    "Gomez",
    "Hansen",
    "Ivanov",
    "Jansen",
    "Kovac",
    "Lindqvist",
    "Moreau",
];
const PLACES: [(&str, &str); 8] = [
    ("Oslo", "Norway"),
    ("Bergen", "Norway"),
    ("Malmo", "Sweden"),
    ("Turku", "Finland"),
    ("Hamburg", "Germany"),
    ("Utrecht", "Netherlands"),
    ("Porto", "Portugal"),
    ("Dublin", "Ireland"),
];
const PART_NAMES: [&str; 10] = [
    "Clamp bracket",
    "Steel washer",
    "Rubber seal",
    "Brass fitting",
    "Drive belt",
    "Idle pulley",
    "Cap screw",
    "Copper shim",
    "Filter disc",
    "Spacer ring",
];
const CATEGORIES: [&str; 5] = ["Fasteners", "Seals", "Drives", "Fittings", "Filters"];
const STATUSES: [&str; 4] = ["New", "Packed", "Shipped", "Closed"];

/// A tiny deterministic generator (an LCG), so the demo's data never depends on the clock.
struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u64 {
        self.0 = self
            .0
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        self.0 >> 33
    }

    fn below(&mut self, n: u64) -> u64 {
        self.next() % n.max(1)
    }

    fn pick<'a, T>(&mut self, items: &'a [T]) -> &'a T {
        &items[self.below(items.len() as u64) as usize]
    }
}

fn date(rng: &mut Rng, year: u64, month: u64) -> String {
    let day = 1 + rng.below(28);
    format!("{year:04}-{month:02}-{day:02}")
}

impl Dataset {
    pub fn demo() -> Self {
        let mut rng = Rng(0x5eed_1234);
        let mut customers = Vec::with_capacity(480);
        for i in 0..480 {
            let (city, country) = PLACES[rng.below(PLACES.len() as u64) as usize];
            let name = format!("{} {}", rng.pick(&FIRST), rng.pick(&LAST));
            customers.push(vec![
                format!("C-{:04}", 1001 + i),
                name,
                city.to_owned(),
                country.to_owned(),
                {
                    let year = 1999 + rng.below(4);
                    let month = 1 + rng.below(12);
                    date(&mut rng, year, month)
                },
                if rng.below(4) != 0 { "True" } else { "False" }.to_owned(),
                format!("{}", 1000 + rng.below(49) * 1000),
            ]);
        }
        let mut orders = Vec::with_capacity(1400);
        for i in 0..1400 {
            let customer = format!("{} {}", rng.pick(&FIRST), rng.pick(&LAST));
            let part = *rng.pick(&PART_NAMES);
            let qty = 1 + rng.below(40);
            orders.push(vec![
                format!("O-{:05}", 20001 + i),
                customer,
                part.to_owned(),
                qty.to_string(),
                format!("{}", qty * (5 + rng.below(20))),
                rng.pick(&STATUSES).to_string(),
                {
                    let year = 2001 + rng.below(2);
                    let month = 1 + rng.below(12);
                    date(&mut rng, year, month)
                },
            ]);
        }
        let mut parts = Vec::with_capacity(720);
        for i in 0..720 {
            let cents = 25 + rng.below(4800);
            parts.push(vec![
                format!("P-{:04}", 3001 + i),
                rng.pick(&PART_NAMES).to_string(),
                rng.pick(&CATEGORIES).to_string(),
                format!("{}.{:02}", cents / 100, cents % 100),
                (rng.below(500)).to_string(),
                if rng.below(6) != 0 { "True" } else { "False" }.to_owned(),
            ]);
        }
        Self {
            customers,
            orders,
            parts,
        }
    }

    pub fn rows(&self, table: Table) -> &[Vec<String>] {
        match table {
            Table::Customers => &self.customers,
            Table::Orders => &self.orders,
            Table::Parts => &self.parts,
        }
    }

    pub fn rows_mut(&mut self, table: Table) -> &mut Vec<Vec<String>> {
        match table {
            Table::Customers => &mut self.customers,
            Table::Orders => &mut self.orders,
            Table::Parts => &mut self.parts,
        }
    }
}

/// Compares two cell values: numerically when both are numbers, else case-insensitively.
pub fn compare_cells(a: &str, b: &str) -> std::cmp::Ordering {
    match (number(a), number(b)) {
        (Some(a), Some(b)) => a.partial_cmp(&b).unwrap_or(std::cmp::Ordering::Equal),
        _ => a.to_lowercase().cmp(&b.to_lowercase()),
    }
}

fn number(text: &str) -> Option<f64> {
    let cleaned: String = text
        .chars()
        .filter(|c| !matches!(c, ',' | '$' | ' '))
        .collect();
    cleaned.parse().ok()
}

/// Whether a cell counts as true (VCL's boolean text).
pub fn is_true(text: &str) -> bool {
    matches!(
        text.trim().to_ascii_lowercase().as_str(),
        "true" | "yes" | "y" | "1" | "on"
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_demo_is_deterministic() {
        let a = Dataset::demo();
        let b = Dataset::demo();
        assert_eq!(a.rows(Table::Customers), b.rows(Table::Customers));
        assert_eq!(a.rows(Table::Customers).len(), 480);
        assert_eq!(a.rows(Table::Orders).len(), 1400);
        assert_eq!(a.rows(Table::Parts).len(), 720);
        assert_eq!(a.rows(Table::Customers)[0][0], "C-1001");
    }

    #[test]
    fn numbers_sort_as_numbers() {
        assert_eq!(
            compare_cells("90", "100"),
            std::cmp::Ordering::Less,
            "not lexicographic"
        );
        assert_eq!(compare_cells("b", "A"), std::cmp::Ordering::Greater);
        assert!(is_true("True") && !is_true("False"));
    }
}
