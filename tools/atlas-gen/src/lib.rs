//! Renders bevel's theme atlases from their RON drawing recipes.
//!
//! A theme directory holds two files this tool reads:
//!
//! - `theme.ron`, the runtime manifest: the role list and every part's atlas rectangle and
//!   9-slice margins. It is the layout authority.
//! - `atlas.ron`, the drawing recipe: one entry per part, each a list of primitives in
//!   part-local coordinates. It is the art authority.
//!
//! The tool composites each part at 4×4 samples per atlas pixel, downsamples to coverage and
//! writes `atlas.png` (neutral luminance in RGB, coverage in alpha) and `atlas.roles.png`
//! (one-based role A in R, role B in G, blend in B). Recoloring then replaces the neutral
//! luminance with `lerp(role A, role B, blend) × luminance / 255` (M4 item 5).
//!
//! Everything is deterministic: parts render in sorted name order, no timestamps or system
//! fonts are read, and the PNG encoder is configured explicitly. `--check` regenerates the
//! images in memory and compares them byte for byte with the committed files.

use std::{
    collections::{BTreeMap, HashMap},
    fmt::{self, Write as _},
    fs,
    path::Path,
};

use serde::Deserialize;

/// Supersampling factor per axis. Corners and curves are antialiased offline; the runtime
/// atlas is plain 8-bit coverage.
const SUPERSAMPLE: i32 = 4;

/// The theme directories `all` looks for, in order.
const THEMES: [&str; 2] = ["xp", "vista"];

/// One atlas pixel's neutral luminance, coverage, and two-role blend.
#[derive(Debug, Clone, Copy, Default)]
struct Pixel {
    /// Neutral grey value (0–255) multiplied by the palette color when recolored.
    luminance: u8,
    /// Coverage (0–255). The neutral RGB is not premultiplied.
    alpha: u8,
    /// One-based role index A (0 for none).
    first: u8,
    /// One-based role index B (0 for none).
    second: u8,
    /// Blend from A (0) to B (255), as stored in the role map's blue channel.
    blend: u8,
}

impl Pixel {
    const TRANSPARENT: Self = Self {
        luminance: 0,
        alpha: 0,
        first: 0,
        second: 0,
        blend: 0,
    };
}

/// A rendered atlas plus its role map, both tightly packed.
struct Atlas {
    width: u32,
    height: u32,
    /// RGBA, 4 bytes per pixel.
    neutral: Vec<u8>,
    /// RGB, 3 bytes per pixel.
    roles: Vec<u8>,
}

impl Atlas {
    fn new(width: i32, height: i32) -> Self {
        let (width, height) = (width as u32, height as u32);
        Self {
            width,
            height,
            neutral: vec![0; (width * height * 4) as usize],
            roles: vec![0; (width * height * 3) as usize],
        }
    }

    fn blit(&mut self, rect: IntRect, pixels: &[Pixel]) {
        for y in 0..rect.height as u32 {
            for x in 0..rect.width as u32 {
                let source = (y * rect.width as u32 + x) as usize;
                let pixel = pixels[source];
                let at = (((rect.y as u32 + y) * self.width) + rect.x as u32 + x) as usize;
                self.neutral[at * 4..at * 4 + 4].copy_from_slice(&[
                    pixel.luminance,
                    pixel.luminance,
                    pixel.luminance,
                    pixel.alpha,
                ]);
                self.roles[at * 3..at * 3 + 3].copy_from_slice(&[
                    pixel.first,
                    pixel.second,
                    pixel.blend,
                ]);
            }
        }
    }
}

/// An integer rectangle in either atlas or part-local coordinates.
#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(deny_unknown_fields)]
struct RectDef {
    x: i32,
    y: i32,
    width: i32,
    height: i32,
}

impl RectDef {
    fn to_local(self) -> IntRect {
        IntRect {
            x: self.x,
            y: self.y,
            width: self.width,
            height: self.height,
        }
    }
}

/// The same rectangle after the tool has validated it.
#[derive(Debug, Clone, Copy)]
struct IntRect {
    x: i32,
    y: i32,
    width: i32,
    height: i32,
}

impl IntRect {
    fn right(self) -> i32 {
        self.x + self.width
    }

    fn bottom(self) -> i32 {
        self.y + self.height
    }

    fn contains(self, p: Point) -> bool {
        p.x >= self.x as f32
            && p.y >= self.y as f32
            && p.x < self.right() as f32
            && p.y < self.bottom() as f32
    }

    fn overlaps(self, other: IntRect) -> bool {
        self.x < other.right()
            && other.x < self.right()
            && self.y < other.bottom()
            && other.y < self.bottom()
    }
}

/// A point in part-local atlas pixels.
#[derive(Debug, Clone, Copy)]
struct Point {
    x: f32,
    y: f32,
}

/// One corner's radius in atlas pixels.
#[derive(Debug, Clone, Copy, Default, Deserialize)]
#[serde(deny_unknown_fields)]
struct Corners {
    #[serde(default)]
    top_left: i32,
    #[serde(default)]
    top_right: i32,
    #[serde(default)]
    bottom_right: i32,
    #[serde(default)]
    bottom_left: i32,
}

/// A solid role at a shade. `shade` is the neutral luminance the recolored role is multiplied
/// by; 255 is the full role color.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
struct PaintSpec {
    role: String,
    #[serde(default = "full_shade")]
    shade: u8,
}

fn full_shade() -> u8 {
    255
}

/// A gradient stop: a role at a position and shade. Adjacent stops with different roles become
/// a two-role blend in that pixel's role-map entry.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
struct GradientStop {
    at: f32,
    role: String,
    #[serde(default = "full_shade")]
    shade: u8,
}

/// A gradient direction. `Diagonal` runs top-left to bottom-right; `Radial` runs from the
/// rectangle's centre to its corners.
#[derive(Debug, Clone, Copy, Deserialize)]
enum Direction {
    Vertical,
    Horizontal,
    Diagonal,
    Radial,
}

/// A fill: a solid role or a gradient.
#[derive(Debug, Clone, Deserialize)]
enum Fill {
    Solid(PaintSpec),
    Gradient {
        direction: Direction,
        stops: Vec<GradientStop>,
    },
}

/// A one-pixel (or wider) outline color.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
struct Border {
    role: String,
    #[serde(default = "full_shade")]
    shade: u8,
    #[serde(default = "one")]
    width: i32,
}

fn one() -> i32 {
    1
}

/// One drawing instruction in a part's recipe.
#[derive(Debug, Clone, Deserialize)]
enum Primitive {
    /// A filled and/or outlined rounded rectangle.
    RoundedRect {
        rect: RectDef,
        #[serde(default)]
        radius: Corners,
        #[serde(default, deserialize_with = "optional")]
        fill: Option<Fill>,
        #[serde(default, deserialize_with = "optional")]
        border: Option<Border>,
        /// Rasterize the corner mask at pixel centres (1-bit, no coverage blending), as
        /// Windows XP's caption corners are drawn.
        #[serde(default)]
        hard: bool,
    },
    /// A bare linear gradient (no rounding or border).
    Gradient {
        rect: RectDef,
        direction: Direction,
        stops: Vec<GradientStop>,
    },
    /// A raised or sunken ring.
    Bevel {
        rect: RectDef,
        #[serde(default = "one")]
        thickness: i32,
        light: PaintSpec,
        dark: PaintSpec,
    },
    /// A filled and/or outlined ellipse.
    Ellipse {
        rect: RectDef,
        #[serde(default, deserialize_with = "optional")]
        fill: Option<PaintSpec>,
        #[serde(default, deserialize_with = "optional")]
        border: Option<Border>,
    },
    /// A stroked elliptical arc in degrees (0 = +x, clockwise because y points down).
    Arc {
        rect: RectDef,
        start: f32,
        end: f32,
        #[serde(default = "one_f32")]
        width: f32,
        paint: PaintSpec,
    },
    /// A filled and/or outlined polygon. Points are part-local atlas pixels in order; the
    /// outline is the last `border.width` pixels inside each edge. Used for the pointed
    /// trackbar thumbs, whose shape is drawn rather than transcribed.
    Polygon {
        points: Vec<(f32, f32)>,
        #[serde(default, deserialize_with = "optional")]
        fill: Option<Fill>,
        #[serde(default, deserialize_with = "optional")]
        border: Option<Border>,
    },
    /// A pixel pattern: each character that appears in `colors` fills its whole 1×1 cell.
    Pattern {
        at: (i32, i32),
        rows: Vec<String>,
        colors: BTreeMap<String, PaintSpec>,
    },
    /// A one-pixel dotted rectangle, used for focus cues.
    DottedRect { rect: RectDef, paint: PaintSpec },
}

fn one_f32() -> f32 {
    1.0
}

/// Accepts a bare value where a field is an `Option`, so `fill: Gradient(...)` works in the
/// recipe instead of RON's `Some(...)` wrapper. An absent field stays `None` via `default`.
fn optional<'de, D, T>(deserializer: D) -> Result<Option<T>, D::Error>
where
    D: serde::Deserializer<'de>,
    T: Deserialize<'de>,
{
    T::deserialize(deserializer).map(Some)
}

/// A part's drawing recipe: primitives in paint order, in part-local coordinates.
#[derive(Debug, Clone, Deserialize)]
#[serde(transparent)]
struct PartRecipe(Vec<Primitive>);

/// The `atlas.ron` file: the atlas size and one recipe per part name.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct AtlasRecipe {
    width: i32,
    height: i32,
    parts: RecipeTable,
}

#[derive(Debug)]
struct RecipeTable(Vec<(String, PartRecipe)>);

impl<'de> Deserialize<'de> for RecipeTable {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct Visitor;

        impl<'de> serde::de::Visitor<'de> for Visitor {
            type Value = RecipeTable;

            fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
                formatter.write_str("a map of part names to drawing recipes")
            }

            fn visit_map<A: serde::de::MapAccess<'de>>(
                self,
                mut map: A,
            ) -> Result<Self::Value, A::Error> {
                let mut parts: Vec<(String, PartRecipe)> = Vec::new();
                while let Some((name, recipe)) = map.next_entry::<String, PartRecipe>()? {
                    if parts.iter().any(|(seen, _)| seen == &name) {
                        return Err(serde::de::Error::custom(format!(
                            "duplicate part name {name:?}"
                        )));
                    }
                    parts.push((name, recipe));
                }
                Ok(RecipeTable(parts))
            }
        }

        deserializer.deserialize_map(Visitor)
    }
}

/// The bits of `theme.ron` this tool needs: the roles and the part layout.
#[derive(Debug, Deserialize)]
struct ThemeManifest {
    #[serde(default)]
    roles: Vec<String>,
    parts: ManifestTable,
}

#[derive(Debug)]
struct ManifestTable(Vec<(String, ManifestPart)>);

impl<'de> Deserialize<'de> for ManifestTable {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct Visitor;

        impl<'de> serde::de::Visitor<'de> for Visitor {
            type Value = ManifestTable;

            fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
                formatter.write_str("a map of part names to part definitions")
            }

            fn visit_map<A: serde::de::MapAccess<'de>>(
                self,
                mut map: A,
            ) -> Result<Self::Value, A::Error> {
                let mut parts: Vec<(String, ManifestPart)> = Vec::new();
                while let Some((name, part)) = map.next_entry::<String, ManifestPart>()? {
                    if parts.iter().any(|(seen, _)| seen == &name) {
                        return Err(serde::de::Error::custom(format!(
                            "duplicate part name {name:?}"
                        )));
                    }
                    parts.push((name, part));
                }
                Ok(ManifestTable(parts))
            }
        }

        deserializer.deserialize_map(Visitor)
    }
}

#[derive(Debug, Deserialize)]
struct ManifestPart {
    rect: RectDef,
    #[serde(default)]
    margins: Margins,
}

#[derive(Debug, Clone, Copy, Default, Deserialize)]
#[serde(deny_unknown_fields)]
struct Margins {
    #[serde(default)]
    left: i32,
    #[serde(default)]
    top: i32,
    #[serde(default)]
    right: i32,
    #[serde(default)]
    bottom: i32,
}

/// What one theme generation produced.
#[derive(Debug, Clone, Copy)]
pub struct Stats {
    pub parts: usize,
    pub width: u32,
    pub height: u32,
    pub atlas_bytes: usize,
    pub roles_bytes: usize,
}

/// Runs the tool from command-line arguments. Returns the human-readable output.
///
/// `root` is the workspace root; theme directories are under `crates/bevel/themes`.
pub fn run(root: &Path, args: impl IntoIterator<Item = String>) -> Result<String, String> {
    let mut check = false;
    let mut themes: Vec<String> = Vec::new();
    for arg in args {
        match arg.as_str() {
            "--check" => check = true,
            "--help" | "-h" => return Ok(help()),
            "xp" | "vista" => themes.push(arg),
            "all" => {}
            other => {
                return Err(format!("unknown argument {other:?}\n\n{}", help()));
            }
        }
    }
    if themes.is_empty() {
        themes = THEMES.iter().map(|theme| (*theme).to_owned()).collect();
    }

    let mut out = String::new();
    for theme in themes {
        let dir = root
            .join("crates")
            .join("bevel")
            .join("themes")
            .join(&theme);
        // Every known theme ships, so a missing directory is an error even for `all`:
        // otherwise `--check` would pass without checking anything.
        if !dir.is_dir() {
            return Err(format!("{} does not exist", dir.display()));
        }
        let stats = generate(&dir, check)?;
        writeln!(
            out,
            "{theme}: {} parts, {}×{} atlas, atlas.png {} bytes, atlas.roles.png {} bytes{}",
            stats.parts,
            stats.width,
            stats.height,
            stats.atlas_bytes,
            stats.roles_bytes,
            if check { " (check passed)" } else { "" }
        )
        .unwrap();
    }
    Ok(out)
}

fn help() -> String {
    concat!(
        "usage: atlas-gen [xp|vista|all] [--check]\n",
        "\n",
        "  all      generate every theme (default)\n",
        "  --check  regenerate in memory and byte-compare with the committed PNGs\n",
    )
    .to_owned()
}

/// Generates (or checks) one theme directory.
pub fn generate(dir: &Path, check: bool) -> Result<Stats, String> {
    let recipe_text = read(&dir.join("atlas.ron"))?;
    let manifest_text = read(&dir.join("theme.ron"))?;
    let recipe: AtlasRecipe = parse_ron("atlas.ron", &recipe_text)?;
    let manifest: ThemeManifest = parse_ron("theme.ron", &manifest_text)?;

    let mut theme_parts: BTreeMap<String, ManifestPart> = BTreeMap::new();
    for (name, part) in manifest.parts.0 {
        if theme_parts.insert(name.clone(), part).is_some() {
            return Err(format!("theme.ron: duplicate part name {name:?}"));
        }
    }

    validate_atlas_size(&recipe)?;
    let roles: HashMap<String, u8> = role_indices(&manifest.roles)?;
    validate_parts(&recipe, &theme_parts, &roles)?;

    let mut recipes: BTreeMap<String, PartRecipe> = BTreeMap::new();
    for (name, part) in recipe.parts.0 {
        recipes.insert(name, part);
    }

    let mut atlas = Atlas::new(recipe.width, recipe.height);
    for (name, part) in &theme_parts {
        let recipe = recipes
            .get(name)
            .ok_or_else(|| format!("atlas.ron: no recipe for part {name:?}"))?;
        let rect = part.rect.to_local();
        let pixels = render_part(rect.width, rect.height, &recipe.0, &roles)?;
        atlas.blit(rect, &pixels);
    }

    let atlas_bytes = encode_png(
        atlas.width,
        atlas.height,
        png::ColorType::Rgba,
        &atlas.neutral,
    );
    let roles_bytes = encode_png(atlas.width, atlas.height, png::ColorType::Rgb, &atlas.roles);

    if check {
        let committed_atlas = read_bytes(&dir.join("atlas.png"))?;
        let committed_roles = read_bytes(&dir.join("atlas.roles.png"))?;
        if committed_atlas != atlas_bytes {
            return Err(format!(
                "{}: atlas.png is stale (committed {} bytes, regenerated {} bytes); run `cargo run -p atlas-gen -- {}`",
                dir.display(),
                committed_atlas.len(),
                atlas_bytes.len(),
                theme_name(dir)
            ));
        }
        if committed_roles != roles_bytes {
            return Err(format!(
                "{}: atlas.roles.png is stale (committed {} bytes, regenerated {} bytes); run `cargo run -p atlas-gen -- {}`",
                dir.display(),
                committed_roles.len(),
                roles_bytes.len(),
                theme_name(dir)
            ));
        }
    } else {
        fs::write(dir.join("atlas.png"), &atlas_bytes)
            .map_err(|e| format!("{}: {e}", dir.join("atlas.png").display()))?;
        fs::write(dir.join("atlas.roles.png"), &roles_bytes)
            .map_err(|e| format!("{}: {e}", dir.join("atlas.roles.png").display()))?;
    }

    Ok(Stats {
        parts: theme_parts.len(),
        width: atlas.width,
        height: atlas.height,
        atlas_bytes: atlas_bytes.len(),
        roles_bytes: roles_bytes.len(),
    })
}

fn theme_name(dir: &Path) -> String {
    dir.file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_else(|| "all".to_owned())
}

fn read(path: &Path) -> Result<String, String> {
    fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))
}

fn read_bytes(path: &Path) -> Result<Vec<u8>, String> {
    fs::read(path).map_err(|e| format!("{}: {e}", path.display()))
}

fn parse_ron<T: serde::de::DeserializeOwned>(file: &str, text: &str) -> Result<T, String> {
    ron::from_str(text).map_err(|e| {
        format!(
            "{file}: line {}, column {}: {}",
            e.span.start.line, e.span.start.col, e.code
        )
    })
}

fn validate_atlas_size(recipe: &AtlasRecipe) -> Result<(), String> {
    if recipe.width <= 0 || recipe.height <= 0 {
        return Err(format!(
            "atlas.ron: width and height must be positive (got {}×{})",
            recipe.width, recipe.height
        ));
    }
    if recipe.width > 4096 || recipe.height > 4096 {
        return Err(format!(
            "atlas.ron: {}×{} is larger than the 4096×4096 limit",
            recipe.width, recipe.height
        ));
    }
    Ok(())
}

fn role_indices(roles: &[String]) -> Result<HashMap<String, u8>, String> {
    if roles.len() > u8::MAX as usize {
        return Err(format!(
            "theme.ron: {} roles won't fit in a role map (at most {})",
            roles.len(),
            u8::MAX
        ));
    }
    let mut indices = HashMap::new();
    for (index, role) in roles.iter().enumerate() {
        if role.is_empty() {
            return Err("theme.ron: a role name is empty".to_owned());
        }
        if indices.insert(role.clone(), (index + 1) as u8).is_some() {
            return Err(format!("theme.ron: duplicate role name {role:?}"));
        }
    }
    Ok(indices)
}

fn validate_parts(
    recipe: &AtlasRecipe,
    theme_parts: &BTreeMap<String, ManifestPart>,
    roles: &HashMap<String, u8>,
) -> Result<(), String> {
    let atlas = IntRect {
        x: 0,
        y: 0,
        width: recipe.width,
        height: recipe.height,
    };
    let mut rects: Vec<(&str, IntRect)> = Vec::new();
    for (name, part) in theme_parts {
        let rect = part.rect.to_local();
        if rect.width <= 0 || rect.height <= 0 {
            return Err(format!(
                "theme.ron: part {name:?} has a non-positive rectangle"
            ));
        }
        if rect.x < atlas.x
            || rect.y < atlas.y
            || rect.right() > atlas.right()
            || rect.bottom() > atlas.bottom()
        {
            return Err(format!(
                "theme.ron: part {name:?} rect {}×{} at {},{} is outside the {}×{} atlas",
                rect.width, rect.height, rect.x, rect.y, recipe.width, recipe.height
            ));
        }
        for (other_name, other) in &rects {
            if rect.overlaps(*other) {
                return Err(format!(
                    "theme.ron: parts {other_name:?} and {name:?} overlap"
                ));
            }
        }
        rects.push((name, rect));

        let margins = part.margins;
        if margins.left < 0 || margins.top < 0 || margins.right < 0 || margins.bottom < 0 {
            return Err(format!(
                "theme.ron: part {name:?} has a negative 9-slice margin"
            ));
        }
        if margins.left + margins.right > rect.width || margins.top + margins.bottom > rect.height {
            return Err(format!(
                "theme.ron: part {name:?} has margins {}×{} that do not fit its {}×{} rect",
                margins.left + margins.right,
                margins.top + margins.bottom,
                rect.width,
                rect.height
            ));
        }
    }

    for (name, recipe) in &recipe.parts.0 {
        let part = theme_parts
            .get(name)
            .ok_or_else(|| format!("atlas.ron: recipe {name:?} has no theme.ron part"))?;
        let rect = part.rect.to_local();
        for primitive in &recipe.0 {
            primitive.validate(name, rect, roles)?;
        }
    }
    for name in theme_parts.keys() {
        if !recipe.parts.0.iter().any(|(recipe, _)| recipe == name) {
            return Err(format!("atlas.ron: no recipe for part {name:?}"));
        }
    }
    Ok(())
}

impl Primitive {
    fn validate(
        &self,
        part: &str,
        bounds: IntRect,
        roles: &HashMap<String, u8>,
    ) -> Result<(), String> {
        let check_rect = |rect: IntRect| {
            if rect.width <= 0 || rect.height <= 0 {
                return Err(format!(
                    "atlas.ron: part {part:?} has a non-positive primitive rectangle"
                ));
            }
            if rect.x < 0
                || rect.y < 0
                || rect.right() > bounds.width
                || rect.bottom() > bounds.height
            {
                return Err(format!(
                    "atlas.ron: part {part:?} draws {}×{} at {},{} outside its {}×{} rectangle",
                    rect.width, rect.height, rect.x, rect.y, bounds.width, bounds.height
                ));
            }
            Ok(())
        };
        match self {
            Self::RoundedRect {
                rect,
                radius,
                fill,
                border,
                ..
            } => {
                check_rect(rect.to_local())?;
                for radius in [
                    radius.top_left,
                    radius.top_right,
                    radius.bottom_right,
                    radius.bottom_left,
                ] {
                    if radius < 0 {
                        return Err(format!(
                            "atlas.ron: part {part:?} has a negative corner radius"
                        ));
                    }
                }
                if fill.is_none() && border.is_none() {
                    return Err(format!(
                        "atlas.ron: part {part:?} has a rounded rectangle with no fill or border"
                    ));
                }
                if let Some(fill) = fill {
                    validate_fill(part, fill, roles)?;
                }
                if let Some(border) = border {
                    check_border(part, border, roles)?;
                }
            }
            Self::Gradient { rect, stops, .. } => {
                check_rect(rect.to_local())?;
                validate_stops(part, stops, roles)?;
            }
            Self::Bevel {
                rect,
                thickness,
                light,
                dark,
            } => {
                check_rect(rect.to_local())?;
                if *thickness <= 0 {
                    return Err(format!(
                        "atlas.ron: part {part:?} has a bevel thickness <= 0"
                    ));
                }
                check_paint(part, light, roles)?;
                check_paint(part, dark, roles)?;
            }
            Self::Ellipse { rect, fill, border } => {
                check_rect(rect.to_local())?;
                if fill.is_none() && border.is_none() {
                    return Err(format!(
                        "atlas.ron: part {part:?} has an ellipse with no fill or border"
                    ));
                }
                if let Some(fill) = fill {
                    check_paint(part, fill, roles)?;
                }
                if let Some(border) = border {
                    check_border(part, border, roles)?;
                }
            }
            Self::Arc {
                rect, width, paint, ..
            } => {
                check_rect(rect.to_local())?;
                if *width <= 0.0 {
                    return Err(format!("atlas.ron: part {part:?} has an arc width <= 0"));
                }
                check_paint(part, paint, roles)?;
            }
            Self::Polygon {
                points,
                fill,
                border,
            } => {
                if points.len() < 3 {
                    return Err(format!(
                        "atlas.ron: part {part:?} has a polygon with fewer than 3 points"
                    ));
                }
                for (x, y) in points {
                    if !x.is_finite()
                        || !y.is_finite()
                        || *x < 0.0
                        || *y < 0.0
                        || *x > bounds.width as f32
                        || *y > bounds.height as f32
                    {
                        return Err(format!(
                            "atlas.ron: part {part:?} has a polygon point ({x}, {y}) outside its {}×{} rectangle",
                            bounds.width, bounds.height
                        ));
                    }
                }
                if fill.is_none() && border.is_none() {
                    return Err(format!(
                        "atlas.ron: part {part:?} has a polygon with no fill or border"
                    ));
                }
                if let Some(fill) = fill {
                    validate_fill(part, fill, roles)?;
                }
                if let Some(border) = border {
                    check_border(part, border, roles)?;
                }
            }
            Self::Pattern { at, rows, colors } => {
                let height = rows.len() as i32;
                let width = rows.iter().map(String::len).max().unwrap_or(0) as i32;
                if width > 16 || height > 16 {
                    return Err(format!(
                        "atlas.ron: part {part:?} has a {width}×{height} pattern (at most 16×16); draw it from primitives or split it"
                    ));
                }
                let mut symbols = std::collections::BTreeSet::new();
                for row in rows {
                    for cell in row.chars() {
                        if cell != '.' {
                            symbols.insert(cell);
                        }
                    }
                }
                if symbols.len() > 4 {
                    return Err(format!(
                        "atlas.ron: part {part:?} uses {} pattern symbols (at most 4); a hand-designed glyph keeps to a few colours — draw shading with primitives",
                        symbols.len()
                    ));
                }
                if at.0 < 0
                    || at.1 < 0
                    || at.0 + width > bounds.width
                    || at.1 + height > bounds.height
                {
                    return Err(format!(
                        "atlas.ron: part {part:?} has a pattern outside its {}×{} rectangle",
                        bounds.width, bounds.height
                    ));
                }
                for paint in colors.values() {
                    check_paint(part, paint, roles)?;
                }
            }
            Self::DottedRect { rect, paint } => {
                check_rect(rect.to_local())?;
                check_paint(part, paint, roles)?;
            }
        }
        Ok(())
    }
}

fn validate_fill(part: &str, fill: &Fill, roles: &HashMap<String, u8>) -> Result<(), String> {
    match fill {
        Fill::Solid(paint) => check_paint(part, paint, roles),
        Fill::Gradient { stops, .. } => validate_stops(part, stops, roles),
    }
}

fn validate_stops(
    part: &str,
    stops: &[GradientStop],
    roles: &HashMap<String, u8>,
) -> Result<(), String> {
    if stops.is_empty() {
        return Err(format!(
            "atlas.ron: part {part:?} has a gradient with no stops"
        ));
    }
    if stops.len() > 8 {
        return Err(format!(
            "atlas.ron: part {part:?} has a gradient with {} stops (at most 8); use a few measured stops, not a transcribed row",
            stops.len()
        ));
    }
    let mut last = f32::NEG_INFINITY;
    for stop in stops {
        if !(0.0..=1.0).contains(&stop.at) {
            return Err(format!(
                "atlas.ron: part {part:?} has a gradient stop at {} outside 0..=1",
                stop.at
            ));
        }
        if stop.at < last {
            return Err(format!(
                "atlas.ron: part {part:?} has gradient stops out of order"
            ));
        }
        last = stop.at;
        check_paint(
            part,
            &PaintSpec {
                role: stop.role.clone(),
                shade: stop.shade,
            },
            roles,
        )?;
    }
    Ok(())
}

fn check_border(part: &str, border: &Border, roles: &HashMap<String, u8>) -> Result<(), String> {
    if border.width <= 0 {
        return Err(format!("atlas.ron: part {part:?} has a border width <= 0"));
    }
    check_paint(
        part,
        &PaintSpec {
            role: border.role.clone(),
            shade: border.shade,
        },
        roles,
    )
}

fn check_paint(part: &str, paint: &PaintSpec, roles: &HashMap<String, u8>) -> Result<(), String> {
    if !roles.contains_key(&paint.role) {
        return Err(format!(
            "atlas.ron: part {part:?} uses unknown role {:?}",
            paint.role
        ));
    }
    Ok(())
}

/// Renders one part at [`SUPERSAMPLE`]× and downsamples to its atlas pixels.
fn render_part(
    width: i32,
    height: i32,
    primitives: &[Primitive],
    roles: &HashMap<String, u8>,
) -> Result<Vec<Pixel>, String> {
    let scale = SUPERSAMPLE;
    let mut samples = vec![Pixel::TRANSPARENT; (width * height * scale * scale) as usize];
    for primitive in primitives {
        for y in 0..height * scale {
            for x in 0..width * scale {
                let point = Point {
                    x: (x as f32 + 0.5) / scale as f32,
                    y: (y as f32 + 0.5) / scale as f32,
                };
                if let Some(pixel) = primitive.sample(point, roles) {
                    samples[(y * width * scale + x) as usize] = pixel;
                }
            }
        }
    }

    let mut pixels = Vec::with_capacity((width * height) as usize);
    for y in 0..height {
        for x in 0..width {
            let mut count = 0u32;
            let mut sum = 0u32;
            let mut center = Pixel::TRANSPARENT;
            let mut any = Pixel::TRANSPARENT;
            for sy in 0..scale {
                for sx in 0..scale {
                    let sample =
                        samples[((y * scale + sy) * width * scale + x * scale + sx) as usize];
                    if sample.alpha > 0 {
                        count += 1;
                        sum += u32::from(sample.luminance);
                        if any.alpha == 0 {
                            any = sample;
                        }
                        if sx == scale / 2 && sy == scale / 2 {
                            center = sample;
                        }
                    }
                }
            }
            if count == 0 {
                pixels.push(Pixel::TRANSPARENT);
                continue;
            }
            let chosen = if center.alpha > 0 { center } else { any };
            pixels.push(Pixel {
                luminance: ((sum + count / 2) / count) as u8,
                alpha: ((count * 255 + (scale * scale) as u32 / 2) / (scale * scale) as u32) as u8,
                first: chosen.first,
                second: chosen.second,
                blend: chosen.blend,
            });
        }
    }
    Ok(pixels)
}

impl Primitive {
    fn sample(&self, p: Point, roles: &HashMap<String, u8>) -> Option<Pixel> {
        match self {
            Self::RoundedRect {
                rect,
                radius,
                fill,
                border,
                hard,
            } => {
                let rect = rect.to_local();
                let point = if *hard {
                    Point {
                        x: p.x.floor() + 0.5,
                        y: p.y.floor() + 0.5,
                    }
                } else {
                    p
                };
                if !inside_rounded(rect, *radius, point) {
                    return None;
                }
                if let Some(border) = border {
                    let inner = IntRect {
                        x: rect.x + border.width,
                        y: rect.y + border.width,
                        width: rect.width - border.width * 2,
                        height: rect.height - border.width * 2,
                    };
                    let inner_radius = shrink(*radius, border.width);
                    if rect.width > border.width * 2
                        && rect.height > border.width * 2
                        && inside_rounded(inner, inner_radius, point)
                    {
                        return fill.as_ref().and_then(|fill| fill.sample(p, rect, roles));
                    }
                    return Some(single(border.role.as_str(), border.shade, roles));
                }
                fill.as_ref().and_then(|fill| fill.sample(p, rect, roles))
            }
            Self::Gradient {
                rect,
                direction,
                stops,
            } => gradient(*direction, stops, rect.to_local(), p, roles),
            Self::Bevel {
                rect,
                thickness,
                light,
                dark,
            } => {
                let rect = rect.to_local();
                if !rect.contains(p) {
                    return None;
                }
                let inner = IntRect {
                    x: rect.x + thickness,
                    y: rect.y + thickness,
                    width: rect.width - thickness * 2,
                    height: rect.height - thickness * 2,
                };
                if rect.width > thickness * 2 && rect.height > thickness * 2 && inner.contains(p) {
                    return None;
                }
                let left = p.x - rect.x as f32;
                let top = p.y - rect.y as f32;
                let right = rect.right() as f32 - p.x;
                let bottom = rect.bottom() as f32 - p.y;
                let nearest = left.min(top).min(right).min(bottom);
                let paint = if nearest == left || nearest == top {
                    light
                } else {
                    dark
                };
                Some(single(paint.role.as_str(), paint.shade, roles))
            }
            Self::Ellipse { rect, fill, border } => {
                let rect = rect.to_local();
                if !inside_ellipse(rect, p) {
                    return None;
                }
                if let Some(border) = border {
                    let inner = IntRect {
                        x: rect.x + border.width,
                        y: rect.y + border.width,
                        width: rect.width - border.width * 2,
                        height: rect.height - border.width * 2,
                    };
                    if rect.width > border.width * 2
                        && rect.height > border.width * 2
                        && inside_ellipse(inner, p)
                    {
                        return fill
                            .as_ref()
                            .map(|paint| single(paint.role.as_str(), paint.shade, roles));
                    }
                    return Some(single(border.role.as_str(), border.shade, roles));
                }
                fill.as_ref()
                    .map(|paint| single(paint.role.as_str(), paint.shade, roles))
            }
            Self::Arc {
                rect,
                start,
                end,
                width,
                paint,
            } => {
                let rect = rect.to_local();
                let (cx, cy) = (
                    (rect.x as f32 + rect.width as f32 / 2.0),
                    (rect.y as f32 + rect.height as f32 / 2.0),
                );
                let (rx, ry) = (rect.width as f32 / 2.0, rect.height as f32 / 2.0);
                let dx = (p.x - cx) / rx;
                let dy = (p.y - cy) / ry;
                let distance = (dx * dx + dy * dy).sqrt();
                let stroke = (distance - 1.0).abs() * rx.min(ry);
                if stroke > width / 2.0 {
                    return None;
                }
                let mut angle = dy.atan2(dx).to_degrees();
                if angle < 0.0 {
                    angle += 360.0;
                }
                let mut start = *start % 360.0;
                let mut end = *end % 360.0;
                if start < 0.0 {
                    start += 360.0;
                }
                if end < 0.0 {
                    end += 360.0;
                }
                let inside = if start <= end {
                    angle >= start && angle <= end
                } else {
                    angle >= start || angle <= end
                };
                inside.then(|| single(paint.role.as_str(), paint.shade, roles))
            }
            Self::Polygon {
                points,
                fill,
                border,
            } => {
                if !inside_polygon(points, p) {
                    return None;
                }
                if let Some(border) = border
                    && distance_to_polygon(points, p) <= border.width as f32
                {
                    return Some(single(border.role.as_str(), border.shade, roles));
                }
                let rect = polygon_bounds(points);
                fill.as_ref().and_then(|fill| fill.sample(p, rect, roles))
            }
            Self::Pattern { at, rows, colors } => {
                let x = (p.x.floor() as i32) - at.0;
                let y = (p.y.floor() as i32) - at.1;
                if x < 0 || y < 0 {
                    return None;
                }
                let row = rows.get(y as usize)?;
                let cell = row.chars().nth(x as usize)?;
                colors
                    .get(&cell.to_string())
                    .map(|paint| single(paint.role.as_str(), paint.shade, roles))
            }
            Self::DottedRect { rect, paint } => {
                let rect = rect.to_local();
                if !rect.contains(p) {
                    return None;
                }
                let on_border = p.x.floor() == rect.x as f32
                    || p.y.floor() == rect.y as f32
                    || p.x.floor() == rect.right() as f32 - 1.0
                    || p.y.floor() == rect.bottom() as f32 - 1.0;
                if on_border && ((p.x.floor() as i32 + p.y.floor() as i32) & 1) == 0 {
                    Some(single(paint.role.as_str(), paint.shade, roles))
                } else {
                    None
                }
            }
        }
    }
}

impl Fill {
    fn sample(&self, p: Point, rect: IntRect, roles: &HashMap<String, u8>) -> Option<Pixel> {
        match self {
            Self::Solid(paint) => Some(single(paint.role.as_str(), paint.shade, roles)),
            Self::Gradient { direction, stops } => gradient(*direction, stops, rect, p, roles),
        }
    }
}

fn single(role: &str, shade: u8, roles: &HashMap<String, u8>) -> Pixel {
    Pixel {
        luminance: shade,
        alpha: 255,
        first: roles[role],
        second: 0,
        blend: 0,
    }
}

fn gradient(
    direction: Direction,
    stops: &[GradientStop],
    rect: IntRect,
    p: Point,
    roles: &HashMap<String, u8>,
) -> Option<Pixel> {
    if !rect.contains(p) {
        return None;
    }
    // Quantize to the output pixel centre: gradients in the atlas are 1-pixel bands, so
    // per-row measured stops reproduce those rows exactly instead of being averaged across
    // the four supersamples inside one pixel.
    let px = p.x.floor() + 0.5;
    let py = p.y.floor() + 0.5;
    let t = match direction {
        Direction::Vertical => (py - rect.y as f32) / rect.height as f32,
        Direction::Horizontal => (px - rect.x as f32) / rect.width as f32,
        Direction::Diagonal => {
            ((px - rect.x as f32) / rect.width as f32 + (py - rect.y as f32) / rect.height as f32)
                / 2.0
        }
        Direction::Radial => {
            let cx = rect.x as f32 + rect.width as f32 / 2.0;
            let cy = rect.y as f32 + rect.height as f32 / 2.0;
            let dx = (px - cx) / (rect.width as f32 / 2.0);
            let dy = (py - cy) / (rect.height as f32 / 2.0);
            (dx * dx + dy * dy).sqrt() / std::f32::consts::SQRT_2
        }
    }
    .clamp(0.0, 1.0);
    if stops.is_empty() {
        return None;
    }
    if stops.len() == 1 {
        let stop = &stops[0];
        return Some(single(stop.role.as_str(), stop.shade, roles));
    }
    let mut low = &stops[0];
    let mut high = &stops[stops.len() - 1];
    for pair in stops.windows(2) {
        if t >= pair[0].at && t <= pair[1].at {
            low = &pair[0];
            high = &pair[1];
            break;
        }
        if t < pair[0].at {
            low = &pair[0];
            high = &pair[0];
            break;
        }
    }
    let span = high.at - low.at;
    let fraction = if span > 0.0 {
        ((t - low.at) / span).clamp(0.0, 1.0)
    } else {
        0.0
    };
    let shade = lerp_u8(low.shade, high.shade, fraction);
    let first = roles[low.role.as_str()];
    let second = roles[high.role.as_str()];
    if first == second {
        Some(Pixel {
            luminance: shade,
            alpha: 255,
            first,
            second: 0,
            blend: 0,
        })
    } else {
        Some(Pixel {
            luminance: shade,
            alpha: 255,
            first,
            second,
            blend: (fraction * 255.0).round() as u8,
        })
    }
}

fn lerp_u8(a: u8, b: u8, t: f32) -> u8 {
    (f32::from(a) + (f32::from(b) - f32::from(a)) * t).round() as u8
}

fn inside_rounded(rect: IntRect, corners: Corners, p: Point) -> bool {
    let (x0, y0) = (rect.x as f32, rect.y as f32);
    let (x1, y1) = (rect.right() as f32, rect.bottom() as f32);
    if p.x < x0 || p.x >= x1 || p.y < y0 || p.y >= y1 {
        return false;
    }
    let limit = (rect.width.min(rect.height) as f32) / 2.0;
    let radius = |value: i32| (value as f32).min(limit).max(0.0);
    let (tl, tr, br, bl) = (
        radius(corners.top_left),
        radius(corners.top_right),
        radius(corners.bottom_right),
        radius(corners.bottom_left),
    );
    if p.x < x0 + tl && p.y < y0 + tl {
        return distance(p, x0 + tl, y0 + tl) <= tl;
    }
    if p.x >= x1 - tr && p.y < y0 + tr {
        return distance(p, x1 - tr, y0 + tr) <= tr;
    }
    if p.x >= x1 - br && p.y >= y1 - br {
        return distance(p, x1 - br, y1 - br) <= br;
    }
    if p.x < x0 + bl && p.y >= y1 - bl {
        return distance(p, x0 + bl, y1 - bl) <= bl;
    }
    true
}

fn shrink(corners: Corners, by: i32) -> Corners {
    let shrink = |value: i32| (value - by).max(0);
    Corners {
        top_left: shrink(corners.top_left),
        top_right: shrink(corners.top_right),
        bottom_right: shrink(corners.bottom_right),
        bottom_left: shrink(corners.bottom_left),
    }
}

fn distance(p: Point, x: f32, y: f32) -> f32 {
    ((p.x - x) * (p.x - x) + (p.y - y) * (p.y - y)).sqrt()
}

fn inside_ellipse(rect: IntRect, p: Point) -> bool {
    let cx = rect.x as f32 + rect.width as f32 / 2.0;
    let cy = rect.y as f32 + rect.height as f32 / 2.0;
    let rx = rect.width as f32 / 2.0;
    let ry = rect.height as f32 / 2.0;
    let dx = (p.x - cx) / rx;
    let dy = (p.y - cy) / ry;
    dx * dx + dy * dy <= 1.0
}

/// Even-odd ray cast against a closed polygon.
fn inside_polygon(points: &[(f32, f32)], p: Point) -> bool {
    let mut inside = false;
    let mut j = points.len() - 1;
    for i in 0..points.len() {
        let (xi, yi) = points[i];
        let (xj, yj) = points[j];
        if (yi > p.y) != (yj > p.y) {
            let x = xi + (p.y - yi) * (xj - xi) / (yj - yi);
            if p.x < x {
                inside = !inside;
            }
        }
        j = i;
    }
    inside
}

/// Distance from a point to a closed polygon's outline.
fn distance_to_polygon(points: &[(f32, f32)], p: Point) -> f32 {
    let mut nearest = f32::INFINITY;
    let mut j = points.len() - 1;
    for i in 0..points.len() {
        nearest = nearest.min(distance_to_segment(p, points[j], points[i]));
        j = i;
    }
    nearest
}

fn distance_to_segment(p: Point, a: (f32, f32), b: (f32, f32)) -> f32 {
    let (dx, dy) = (b.0 - a.0, b.1 - a.1);
    let length_squared = dx * dx + dy * dy;
    let t = if length_squared > 0.0 {
        (((p.x - a.0) * dx + (p.y - a.1) * dy) / length_squared).clamp(0.0, 1.0)
    } else {
        0.0
    };
    let (x, y) = (a.0 + dx * t, a.1 + dy * t);
    ((p.x - x) * (p.x - x) + (p.y - y) * (p.y - y)).sqrt()
}

/// The smallest integer rectangle containing a polygon, used as a gradient's extent.
fn polygon_bounds(points: &[(f32, f32)]) -> IntRect {
    let mut min_x = f32::INFINITY;
    let mut min_y = f32::INFINITY;
    let mut max_x = f32::NEG_INFINITY;
    let mut max_y = f32::NEG_INFINITY;
    for (x, y) in points {
        min_x = min_x.min(*x);
        min_y = min_y.min(*y);
        max_x = max_x.max(*x);
        max_y = max_y.max(*y);
    }
    let x = min_x.floor() as i32;
    let y = min_y.floor() as i32;
    IntRect {
        x,
        y,
        width: ((max_x.ceil() as i32) - x).max(1),
        height: ((max_y.ceil() as i32) - y).max(1),
    }
}

/// Encodes an image with explicit, deterministic settings.
fn encode_png(width: u32, height: u32, color: png::ColorType, data: &[u8]) -> Vec<u8> {
    let mut bytes = Vec::new();
    {
        let mut encoder = png::Encoder::new(&mut bytes, width, height);
        encoder.set_color(color);
        encoder.set_depth(png::BitDepth::Eight);
        encoder.set_compression(png::Compression::Balanced);
        let mut writer = encoder.write_header().expect("a valid PNG header");
        writer.write_image_data(data).expect("valid image data");
        writer.finish().expect("complete PNG");
    }
    bytes
}

/// The command-line entry point shared by the binary.
pub fn run_cli() {
    // Find the workspace at run time, from the current directory upwards. A path baked in at
    // compile time (`CARGO_MANIFEST_DIR`) goes stale when one target directory is shared by
    // several checkouts or worktrees.
    let cwd = std::env::current_dir().expect("a current directory");
    let Some(root) = cwd
        .ancestors()
        .find(|dir| dir.join("crates").join("bevel").join("themes").is_dir())
        .map(Path::to_owned)
    else {
        eprintln!(
            "atlas-gen: run it inside the bevel workspace (no crates/bevel/themes above {})",
            cwd.display()
        );
        std::process::exit(1);
    };
    let args = std::env::args().skip(1);
    match run(&root, args) {
        Ok(output) => print!("{output}"),
        Err(error) => {
            eprintln!("atlas-gen: {error}");
            std::process::exit(1);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn role(roles: &HashMap<String, u8>, name: &str) -> u8 {
        roles[name]
    }

    fn roles() -> HashMap<String, u8> {
        [
            ("white".to_owned(), 1),
            ("black".to_owned(), 2),
            ("red".to_owned(), 3),
            ("green".to_owned(), 4),
        ]
        .into_iter()
        .collect()
    }

    fn pixel_at(primitives: &[Primitive], roles: &HashMap<String, u8>, x: i32, y: i32) -> Pixel {
        let pixels = render_part(4, 4, primitives, roles).unwrap();
        pixels[(y * 4 + x) as usize]
    }

    fn solid(role: &str) -> PaintSpec {
        PaintSpec {
            role: role.to_owned(),
            shade: 255,
        }
    }

    #[test]
    fn rounded_rectangle_corners_are_transparent() {
        let primitive = Primitive::RoundedRect {
            rect: RectDef {
                x: 0,
                y: 0,
                width: 4,
                height: 4,
            },
            radius: Corners {
                top_left: 2,
                top_right: 2,
                bottom_right: 2,
                bottom_left: 2,
            },
            fill: Some(Fill::Solid(solid("white"))),
            border: None,
            hard: false,
        };
        let roles = roles();
        let corner = pixel_at(std::slice::from_ref(&primitive), &roles, 0, 0).alpha;
        assert!(corner > 0 && corner < 255, "antialiased corner: {corner}");
        assert!(pixel_at(std::slice::from_ref(&primitive), &roles, 3, 0).alpha < 255);
        assert_eq!(
            pixel_at(std::slice::from_ref(&primitive), &roles, 1, 1).alpha,
            255
        );
    }

    #[test]
    fn gradient_stops_produce_two_roles_and_a_blend() {
        let primitive = Primitive::Gradient {
            rect: RectDef {
                x: 0,
                y: 0,
                width: 4,
                height: 4,
            },
            direction: Direction::Horizontal,
            stops: vec![
                GradientStop {
                    at: 0.0,
                    role: "white".to_owned(),
                    shade: 255,
                },
                GradientStop {
                    at: 1.0,
                    role: "black".to_owned(),
                    shade: 0,
                },
            ],
        };
        let roles = roles();
        let left = pixel_at(std::slice::from_ref(&primitive), &roles, 0, 0);
        let right = pixel_at(std::slice::from_ref(&primitive), &roles, 3, 0);
        assert_eq!(left.first, role(&roles, "white"));
        assert_eq!(left.second, role(&roles, "black"));
        assert!(left.blend < 64, "{left:?}");
        assert!(right.blend > 190, "{right:?}");
        assert!(left.luminance > 200, "{left:?}");
        assert!(right.luminance < 64, "{right:?}");
    }

    #[test]
    fn diagonal_and_radial_gradients_follow_their_geometry() {
        let stops = || {
            vec![
                GradientStop {
                    at: 0.0,
                    role: "white".to_owned(),
                    shade: 255,
                },
                GradientStop {
                    at: 1.0,
                    role: "black".to_owned(),
                    shade: 0,
                },
            ]
        };
        let diagonal = Primitive::Gradient {
            rect: RectDef {
                x: 0,
                y: 0,
                width: 4,
                height: 4,
            },
            direction: Direction::Diagonal,
            stops: stops(),
        };
        let radial = Primitive::Gradient {
            rect: RectDef {
                x: 0,
                y: 0,
                width: 4,
                height: 4,
            },
            direction: Direction::Radial,
            stops: stops(),
        };
        let roles = roles();
        let tl = pixel_at(std::slice::from_ref(&diagonal), &roles, 0, 0);
        let br = pixel_at(std::slice::from_ref(&diagonal), &roles, 3, 3);
        assert!(tl.luminance > br.luminance, "{tl:?} {br:?}");
        let centre = pixel_at(std::slice::from_ref(&radial), &roles, 2, 2);
        let corner = pixel_at(std::slice::from_ref(&radial), &roles, 0, 0);
        assert!(centre.luminance > corner.luminance, "{centre:?} {corner:?}");
    }

    #[test]
    fn bevel_is_light_on_top_left_and_dark_on_bottom_right() {
        let primitive = Primitive::Bevel {
            rect: RectDef {
                x: 0,
                y: 0,
                width: 4,
                height: 4,
            },
            thickness: 1,
            light: solid("white"),
            dark: solid("black"),
        };
        let roles = roles();
        let top = pixel_at(std::slice::from_ref(&primitive), &roles, 1, 0);
        let bottom = pixel_at(std::slice::from_ref(&primitive), &roles, 1, 3);
        assert_eq!(top.first, role(&roles, "white"));
        assert_eq!(bottom.first, role(&roles, "black"));
        assert_eq!(
            pixel_at(std::slice::from_ref(&primitive), &roles, 2, 2).alpha,
            0
        );
    }

    #[test]
    fn ellipse_and_arc_have_coverage() {
        let ellipse = Primitive::Ellipse {
            rect: RectDef {
                x: 0,
                y: 0,
                width: 4,
                height: 4,
            },
            fill: Some(solid("white")),
            border: Some(Border {
                role: "black".to_owned(),
                shade: 255,
                width: 1,
            }),
        };
        let arc = Primitive::Arc {
            rect: RectDef {
                x: 0,
                y: 0,
                width: 4,
                height: 4,
            },
            start: 0.0,
            end: 180.0,
            width: 1.0,
            paint: solid("red"),
        };
        let roles = roles();
        assert_eq!(
            pixel_at(std::slice::from_ref(&ellipse), &roles, 2, 2).first,
            1
        );
        let corner = pixel_at(std::slice::from_ref(&ellipse), &roles, 0, 0).alpha;
        assert!(corner < 255, "antialiased ellipse corner: {corner}");
        let arc_pixels = render_part(4, 4, std::slice::from_ref(&arc), &roles).unwrap();
        assert!(arc_pixels.iter().any(|p| p.alpha > 0 && p.first == 3));
    }

    #[test]
    fn polygon_fills_interior_and_borders_edges() {
        let primitive = Primitive::Polygon {
            points: vec![(0.0, 0.0), (4.0, 0.0), (4.0, 4.0), (0.0, 4.0)],
            fill: Some(Fill::Solid(solid("white"))),
            border: Some(Border {
                role: "black".to_owned(),
                shade: 255,
                width: 1,
            }),
        };
        let roles = roles();
        let inside = pixel_at(std::slice::from_ref(&primitive), &roles, 2, 2).first;
        let border = pixel_at(std::slice::from_ref(&primitive), &roles, 2, 0).first;
        assert_eq!(inside, 1, "interior uses the fill role");
        assert_eq!(border, 2, "the top edge uses the border role");
    }

    #[test]
    fn patterns_fill_whole_cells() {
        let mut colors = BTreeMap::new();
        colors.insert("#".to_owned(), solid("red"));
        let primitive = Primitive::Pattern {
            at: (1, 1),
            rows: vec!["#.".to_owned(), ".#".to_owned()],
            colors,
        };
        let roles = roles();
        assert_eq!(
            pixel_at(std::slice::from_ref(&primitive), &roles, 1, 1).first,
            3
        );
        assert_eq!(
            pixel_at(std::slice::from_ref(&primitive), &roles, 2, 1).alpha,
            0
        );
        assert_eq!(
            pixel_at(std::slice::from_ref(&primitive), &roles, 2, 2).first,
            3
        );
    }

    #[test]
    fn output_is_deterministic() {
        let primitive = Primitive::RoundedRect {
            rect: RectDef {
                x: 0,
                y: 0,
                width: 4,
                height: 4,
            },
            radius: Corners {
                top_left: 2,
                top_right: 2,
                bottom_right: 2,
                bottom_left: 2,
            },
            fill: Some(Fill::Solid(solid("white"))),
            border: Some(Border {
                role: "black".to_owned(),
                shade: 255,
                width: 1,
            }),
            hard: false,
        };
        let roles = roles();
        let first = render_part(4, 4, std::slice::from_ref(&primitive), &roles).unwrap();
        let second = render_part(4, 4, std::slice::from_ref(&primitive), &roles).unwrap();
        let first_bytes = first
            .iter()
            .flat_map(|p| [p.luminance, p.alpha, p.first, p.second, p.blend])
            .collect::<Vec<_>>();
        let second_bytes = second
            .iter()
            .flat_map(|p| [p.luminance, p.alpha, p.first, p.second, p.blend])
            .collect::<Vec<_>>();
        assert_eq!(first_bytes, second_bytes);
    }

    fn manifest(parts: &[(&str, RectDef, Margins)]) -> ThemeManifest {
        let mut entries = Vec::new();
        for (name, rect, margins) in parts {
            entries.push((
                (*name).to_owned(),
                ManifestPart {
                    rect: *rect,
                    margins: *margins,
                },
            ));
        }
        ThemeManifest {
            roles: vec!["white".to_owned()],
            parts: ManifestTable(entries),
        }
    }

    fn recipe(parts: &[(&str, PartRecipe)]) -> AtlasRecipe {
        AtlasRecipe {
            width: 8,
            height: 8,
            parts: RecipeTable(
                parts
                    .iter()
                    .map(|(name, recipe)| ((*name).to_owned(), recipe.clone()))
                    .collect(),
            ),
        }
    }

    fn empty_recipe() -> PartRecipe {
        PartRecipe(Vec::new())
    }

    #[test]
    fn validation_rejects_overlaps() {
        let rect = RectDef {
            x: 0,
            y: 0,
            width: 4,
            height: 4,
        };
        let other = RectDef {
            x: 2,
            y: 2,
            width: 4,
            height: 4,
        };
        let manifest = manifest(&[
            ("A.Normal", rect, Margins::default()),
            ("B.Normal", other, Margins::default()),
        ]);
        let recipe = recipe(&[("A.Normal", empty_recipe()), ("B.Normal", empty_recipe())]);
        let roles = role_indices(&manifest.roles).unwrap();
        let error = validate_parts(
            &recipe,
            &manifest.parts.0.into_iter().collect::<BTreeMap<_, _>>(),
            &roles,
        )
        .unwrap_err();
        assert!(error.contains("overlap"), "{error}");
    }

    #[test]
    fn validation_rejects_out_of_bounds_and_bad_margins() {
        let outside = RectDef {
            x: 6,
            y: 0,
            width: 4,
            height: 4,
        };
        let outside_manifest = manifest(&[("A.Normal", outside, Margins::default())]);
        let recipe = recipe(&[("A.Normal", empty_recipe())]);
        let parts = outside_manifest
            .parts
            .0
            .into_iter()
            .collect::<BTreeMap<_, _>>();
        let error = validate_parts(
            &recipe,
            &parts,
            &role_indices(&outside_manifest.roles).unwrap(),
        )
        .unwrap_err();
        assert!(error.contains("outside"), "{error}");

        let rect = RectDef {
            x: 0,
            y: 0,
            width: 4,
            height: 4,
        };
        let margin_manifest = manifest(&[(
            "A.Normal",
            rect,
            Margins {
                left: 3,
                right: 3,
                ..Margins::default()
            },
        )]);
        let parts = margin_manifest
            .parts
            .0
            .into_iter()
            .collect::<BTreeMap<_, _>>();
        let error = validate_parts(
            &recipe,
            &parts,
            &role_indices(&margin_manifest.roles).unwrap(),
        )
        .unwrap_err();
        assert!(error.contains("margins"), "{error}");
    }

    #[test]
    fn validation_rejects_missing_recipes_and_unknown_roles() {
        let rect = RectDef {
            x: 0,
            y: 0,
            width: 4,
            height: 4,
        };
        let manifest = manifest(&[("A.Normal", rect, Margins::default())]);
        let parts = manifest.parts.0.into_iter().collect::<BTreeMap<_, _>>();
        let empty = recipe(&[]);
        let error =
            validate_parts(&empty, &parts, &role_indices(&manifest.roles).unwrap()).unwrap_err();
        assert!(error.contains("no recipe"), "{error}");

        let unknown = PartRecipe(vec![Primitive::Gradient {
            rect,
            direction: Direction::Vertical,
            stops: vec![GradientStop {
                at: 0.0,
                role: "not_a_role".to_owned(),
                shade: 255,
            }],
        }]);
        let recipes = recipe(&[("A.Normal", unknown)]);
        let error =
            validate_parts(&recipes, &parts, &role_indices(&manifest.roles).unwrap()).unwrap_err();
        assert!(error.contains("unknown role"), "{error}");
    }

    #[test]
    fn validation_rejects_transcribed_patterns_and_gradients() {
        let rect = RectDef {
            x: 0,
            y: 0,
            width: 4,
            height: 4,
        };
        let manifest = manifest(&[("A.Normal", rect, Margins::default())]);
        let parts = manifest.parts.0.into_iter().collect::<BTreeMap<_, _>>();
        let roles = role_indices(&manifest.roles).unwrap();
        let mut colors = BTreeMap::new();
        colors.insert("#".to_owned(), solid("white"));
        let long = Primitive::Pattern {
            at: (0, 0),
            rows: vec!["#".repeat(17)],
            colors: colors.clone(),
        };
        let error = validate_parts(
            &recipe(&[("A.Normal", PartRecipe(vec![long]))]),
            &parts,
            &roles,
        )
        .unwrap_err();
        assert!(
            error.contains("A.Normal") && error.contains("17×1"),
            "{error}"
        );

        let mut many = BTreeMap::new();
        for symbol in ["a", "b", "c", "d", "e"] {
            many.insert(symbol.to_owned(), solid("white"));
        }
        let noisy = Primitive::Pattern {
            at: (0, 0),
            rows: vec!["abcde".to_owned()],
            colors: many,
        };
        let error = validate_parts(
            &recipe(&[("A.Normal", PartRecipe(vec![noisy]))]),
            &parts,
            &roles,
        )
        .unwrap_err();
        assert!(
            error.contains("A.Normal") && error.contains("5 pattern symbols"),
            "{error}"
        );

        let stops = (0..9)
            .map(|i| GradientStop {
                at: i as f32 / 8.0,
                role: "white".to_owned(),
                shade: 255,
            })
            .collect();
        let ramp = Primitive::Gradient {
            rect,
            direction: Direction::Vertical,
            stops,
        };
        let error = validate_parts(
            &recipe(&[("A.Normal", PartRecipe(vec![ramp]))]),
            &parts,
            &roles,
        )
        .unwrap_err();
        assert!(
            error.contains("A.Normal") && error.contains("9 stops"),
            "{error}"
        );
    }

    #[test]
    fn generate_writes_and_check_compares_bytes() {
        let dir = std::env::temp_dir().join(format!("atlas-gen-check-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        fs::write(
            dir.join("theme.ron"),
            r##"ThemeManifest(
                roles: ["white"],
                parts: {
                    "A.Normal": (rect: (x: 0, y: 0, width: 4, height: 4)),
                },
            )"##,
        )
        .unwrap();
        fs::write(
            dir.join("atlas.ron"),
            r##"AtlasRecipe(
                width: 4,
                height: 4,
                parts: {
                    "A.Normal": [
                        Gradient(
                            rect: (x: 0, y: 0, width: 4, height: 4),
                            direction: Vertical,
                            stops: [(at: 0.0, role: "white")],
                        ),
                    ],
                },
            )"##,
        )
        .unwrap();

        let stats = generate(&dir, false).unwrap();
        assert_eq!(stats.parts, 1);
        assert_eq!((stats.width, stats.height), (4, 4));
        assert!(stats.atlas_bytes > 0 && stats.roles_bytes > 0);
        generate(&dir, true).unwrap();

        // A single changed byte must make `--check` fail.
        let committed = fs::read(dir.join("atlas.png")).unwrap();
        let mut tampered = committed.clone();
        tampered[32] ^= 0xff;
        fs::write(dir.join("atlas.png"), &tampered).unwrap();
        let error = generate(&dir, true).unwrap_err();
        assert!(error.contains("stale"), "{error}");

        fs::write(dir.join("atlas.png"), &committed).unwrap();
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn png_encoding_is_stable() {
        let data = [1u8, 2, 3, 4].repeat(4);
        let first = encode_png(2, 2, png::ColorType::Rgba, &data);
        let second = encode_png(2, 2, png::ColorType::Rgba, &data);
        assert_eq!(first, second);
    }
}
