//! The map: a grid of tiles, a seeded generator that works a few rows at a time, and the
//! text format of the sample map.

/// One kind of ground.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[repr(u8)]
pub enum Tile {
    Water = 0,
    Sand = 1,
    Grass = 2,
    Forest = 3,
    Rock = 4,
    Road = 5,
}

impl Tile {
    pub const ALL: [Tile; 6] = [
        Tile::Water,
        Tile::Sand,
        Tile::Grass,
        Tile::Forest,
        Tile::Rock,
        Tile::Road,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Tile::Water => "Water",
            Tile::Sand => "Sand",
            Tile::Grass => "Grass",
            Tile::Forest => "Forest",
            Tile::Rock => "Rock",
            Tile::Road => "Road",
        }
    }

    /// The base color, from the 16-color palette so the map reads like a period editor's.
    pub fn color(self) -> u32 {
        match self {
            Tile::Water => 0x000080,
            Tile::Sand => 0xc0c080,
            Tile::Grass => 0x008000,
            Tile::Forest => 0x004000,
            Tile::Rock => 0x808080,
            Tile::Road => 0x806040,
        }
    }

    /// The color of its detail marks (waves, leaves, cracks).
    pub fn detail(self) -> u32 {
        match self {
            Tile::Water => 0x0000ff,
            Tile::Sand => 0xe0e0a0,
            Tile::Grass => 0x00a000,
            Tile::Forest => 0x002000,
            Tile::Rock => 0xc0c0c0,
            Tile::Road => 0x604020,
        }
    }

    /// The letter for it in the text format.
    fn letter(self) -> char {
        match self {
            Tile::Water => '~',
            Tile::Sand => '.',
            Tile::Grass => ',',
            Tile::Forest => 'T',
            Tile::Rock => '^',
            Tile::Road => '=',
        }
    }

    fn from_letter(c: char) -> Option<Tile> {
        Tile::ALL.into_iter().find(|tile| tile.letter() == c)
    }
}

#[derive(Clone, PartialEq, Eq)]
pub struct Map {
    pub width: usize,
    pub height: usize,
    pub tiles: Vec<Tile>,
    /// Counts changes, so views know when to upload the map again.
    pub version: u64,
}

impl Map {
    pub fn new(width: usize, height: usize, fill: Tile) -> Self {
        Self {
            width,
            height,
            tiles: vec![fill; width * height],
            version: 0,
        }
    }

    pub fn get(&self, x: i32, y: i32) -> Option<Tile> {
        self.index(x, y).map(|i| self.tiles[i])
    }

    /// Sets a tile; returns whether it changed.
    pub fn set(&mut self, x: i32, y: i32, tile: Tile) -> bool {
        match self.index(x, y) {
            Some(i) if self.tiles[i] != tile => {
                self.tiles[i] = tile;
                self.version += 1;
                true
            }
            _ => false,
        }
    }

    fn index(&self, x: i32, y: i32) -> Option<usize> {
        let (x, y) = (usize::try_from(x).ok()?, usize::try_from(y).ok()?);
        (x < self.width && y < self.height).then_some(y * self.width + x)
    }

    /// How many tiles of each kind, in [`Tile::ALL`] order.
    #[cfg(test)]
    pub fn counts(&self) -> [usize; 6] {
        let mut counts = [0; 6];
        for tile in &self.tiles {
            counts[*tile as usize] += 1;
        }
        counts
    }

    /// Reads the text format: one line per row, one letter per tile.
    pub fn parse(text: &str) -> Result<Map, String> {
        let rows: Vec<&str> = text
            .lines()
            .map(str::trim_end)
            .filter(|l| !l.is_empty())
            .collect();
        let width = rows.first().map_or(0, |r| r.chars().count());
        if width == 0 {
            return Err("the map is empty".into());
        }
        let mut map = Map::new(width, rows.len(), Tile::Water);
        for (y, row) in rows.iter().enumerate() {
            if row.chars().count() != width {
                return Err(format!("row {} is not {width} tiles wide", y + 1));
            }
            for (x, c) in row.chars().enumerate() {
                let tile = Tile::from_letter(c)
                    .ok_or_else(|| format!("unknown tile {c:?} in row {}", y + 1))?;
                map.tiles[y * width + x] = tile;
            }
        }
        Ok(map)
    }
}

/// Makes a map from a seed, a few rows per [`step`](Self::step), so a background thread or
/// a timer can drive it and report progress between steps.
pub struct Generator {
    seed: u64,
    map: Map,
    row: usize,
}

impl Generator {
    pub fn new(seed: u64, width: usize, height: usize) -> Self {
        Self {
            seed,
            map: Map::new(width, height, Tile::Water),
            row: 0,
        }
    }

    /// Generates up to `rows` more rows. Returns the percentage done.
    pub fn step(&mut self, rows: usize) -> u32 {
        let end = (self.row + rows).min(self.map.height);
        for y in self.row..end {
            for x in 0..self.map.width {
                let tile = self.tile(x, y);
                self.map.tiles[y * self.map.width + x] = tile;
            }
        }
        self.row = end;
        (self.row * 100 / self.map.height.max(1)) as u32
    }

    pub fn is_done(&self) -> bool {
        self.row >= self.map.height
    }

    /// The finished map.
    pub fn finish(mut self) -> Map {
        while !self.is_done() {
            self.step(usize::MAX);
        }
        self.map.version = self.seed;
        self.map
    }

    fn tile(&self, x: usize, y: usize) -> Tile {
        let (fx, fy) = (x as f64, y as f64);
        let height = fractal(self.seed, fx / 24.0, fy / 24.0);
        let moisture = fractal(self.seed ^ 0x5eed, fx / 16.0, fy / 16.0);
        // A road along a wavy line, where there is land.
        let road_y = self.map.height as f64 * 0.5
            + (fx / 9.0 + (self.seed % 7) as f64).sin() * self.map.height as f64 * 0.15;
        match height {
            h if h < 0.42 => Tile::Water,
            h if h < 0.47 => Tile::Sand,
            _ if (fy - road_y).abs() < 0.8 => Tile::Road,
            h if h > 0.72 => Tile::Rock,
            _ if moisture > 0.55 => Tile::Forest,
            _ => Tile::Grass,
        }
    }
}

/// Smooth value noise in 0..1, three octaves.
fn fractal(seed: u64, x: f64, y: f64) -> f64 {
    let mut total = 0.0;
    let mut amplitude = 0.5;
    let mut frequency = 1.0;
    for octave in 0..3 {
        total += amplitude * noise(seed.wrapping_add(octave), x * frequency, y * frequency);
        amplitude *= 0.5;
        frequency *= 2.0;
    }
    total / 0.875
}

fn noise(seed: u64, x: f64, y: f64) -> f64 {
    let (x0, y0) = (x.floor(), y.floor());
    let (tx, ty) = (smooth(x - x0), smooth(y - y0));
    let corner = |dx: f64, dy: f64| hash(seed, (x0 + dx) as i64, (y0 + dy) as i64);
    let top = corner(0.0, 0.0) + (corner(1.0, 0.0) - corner(0.0, 0.0)) * tx;
    let bottom = corner(0.0, 1.0) + (corner(1.0, 1.0) - corner(0.0, 1.0)) * tx;
    top + (bottom - top) * ty
}

fn smooth(t: f64) -> f64 {
    t * t * (3.0 - 2.0 * t)
}

/// A number in 0..1 from a seed and a grid point (SplitMix64).
fn hash(seed: u64, x: i64, y: i64) -> f64 {
    let mut z = seed
        .wrapping_add((x as u64).wrapping_mul(0x9e37_79b9_7f4a_7c15))
        .wrapping_add((y as u64).wrapping_mul(0xc2b2_ae3d_27d4_eb4f));
    z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    z ^= z >> 31;
    (z >> 11) as f64 / (1u64 << 53) as f64
}

/// The sample map File > Open Sample loads.
pub const SAMPLE: &str = include_str!("../sample.map");

/// Just the size: the app logs its messages, and a map's tiles would flood the log.
impl std::fmt::Debug for Map {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Map({}x{})", self.width, self.height)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_same_seed_makes_the_same_map() {
        let a = Generator::new(7, 40, 30).finish();
        let b = Generator::new(7, 40, 30).finish();
        let c = Generator::new(8, 40, 30).finish();
        assert_eq!(a, b);
        assert_ne!(a.tiles, c.tiles);
    }

    #[test]
    fn steps_report_progress_up_to_100() {
        let mut generator = Generator::new(1, 10, 20);
        assert_eq!(generator.step(5), 25);
        assert_eq!(generator.step(5), 50);
        assert!(!generator.is_done());
        assert_eq!(generator.step(100), 100);
        assert!(generator.is_done());
    }

    #[test]
    fn a_generated_map_has_land_and_water() {
        let counts = Generator::new(3, 96, 72).finish().counts();
        assert!(counts[Tile::Water as usize] > 0);
        assert!(counts[Tile::Grass as usize] > 0);
    }

    #[test]
    fn the_sample_parses() {
        let map = Map::parse(SAMPLE).unwrap();
        assert!(map.width >= 32 && map.height >= 24);
        assert!(Map::parse("~~\n~").is_err());
        assert!(Map::parse("~x").is_err());
    }

    #[test]
    fn set_counts_changes() {
        let mut map = Map::new(4, 4, Tile::Grass);
        assert!(map.set(1, 1, Tile::Road));
        assert!(!map.set(1, 1, Tile::Road));
        assert!(!map.set(9, 1, Tile::Road));
        assert_eq!(map.version, 1);
        assert_eq!(map.get(1, 1), Some(Tile::Road));
        assert_eq!(map.get(-1, 0), None);
    }
}
