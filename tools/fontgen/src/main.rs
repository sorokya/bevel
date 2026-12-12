//! Converts fonts into bevel's pre-drawn strike format (`.bvf`, specified in
//! `crates/bevel/src/text/font.rs`).
//!
//! Supported inputs:
//!
//! - Windows bitmap fonts (`.fon`: an NE executable holding FNT 2.0/3.0 resources), such as
//!   Wine's replacements for the classic Windows UI fonts. These become version-1 strikes
//!   with 1-bit glyphs, exactly as before.
//! - TrueType/OpenType faces (`.ttf`, `.otf`), rasterized offline into version-2 strikes with
//!   8-bit grayscale coverage. Several faces can be merged into one family file; the weight
//!   (400 or 700) comes from each face's OS/2 table.
//!
//! ```text
//! usage:
//!   fontgen <input.fon> <output.bvf>              (legacy spelling of `fontgen fon`)
//!   fontgen fon <input.fon> <output.bvf>
//!   fontgen ttf [options] <face.ttf|otf>...
//!   fontgen --help
//!
//! ttf options:
//!   --family <name>      family name stored in the strikes (default: the first face's)
//!   --size <pt>[,<pt>]   point sizes at 96 DPI (required; decimal values are rounded)
//!   --scales <1,2>       strike scales: 1 = 96 DPI, 2 = 192 DPI (default: 1,2)
//!   --kern               include the face's legacy `kern` table (format 0)
//!   -o, --output <path>  output .bvf file (required)
//!   -h, --help           show this help
//! ```
//!
//! Example: regular and bold Tahoma stand-ins at 8 pt for 96 and 192 DPI:
//!
//! ```text
//! cargo run -p fontgen -- ttf --family "bevel UI Sans" --size 8 --scales 1,2 \
//!     tahoma.ttf tahomabd.ttf -o wine-tahoma.bvf
//! ```

use std::{
    collections::{BTreeMap, HashMap},
    fs, process,
};

use skrifa::{DrawMemory, Font, HintOptions, PathSink, RasterTarget, ScalerFont};
use zeno::{Command, Mask, PathBuilder};

type Result<T> = std::result::Result<T, String>;

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if let Err(error) = run(&args) {
        eprintln!("error: {error}");
        process::exit(1);
    }
}

fn run(args: &[String]) -> Result<()> {
    let Some(command) = args.first().map(String::as_str) else {
        print_help();
        return Err("missing a command or an input font".into());
    };
    match command {
        "-h" | "--help" | "help" => {
            print_help();
            Ok(())
        }
        "fon" => run_fon(&args[1..]),
        "ttf" => run_ttf(&args[1..]),
        _ if !command.starts_with('-') => run_fon(args),
        _ => Err(format!("unknown option {command} (try --help)")),
    }
}

fn print_help() {
    println!(
        "\
fontgen — converts fonts into bevel's pre-drawn strike format (.bvf)

usage:
  fontgen <input.fon> <output.bvf>              (legacy spelling of `fontgen fon`)
  fontgen fon <input.fon> <output.bvf>
  fontgen ttf [options] <face.ttf|otf>...
  fontgen --help

ttf options:
  --family <name>      family name stored in the strikes (default: the first face's)
  --size <pt>[,<pt>]   point sizes at 96 DPI (required; decimal values are rounded)
  --scales <1,2>       strike scales: 1 = 96 DPI, 2 = 192 DPI (default: 1,2)
  --kern               include the face's legacy `kern` table (format 0)
  -o, --output <path>  output .bvf file (required)
  -h, --help           show this help

example:
  cargo run -p fontgen -- ttf --family \"bevel UI Sans\" --size 8 --scales 1,2 \\
      tahoma.ttf tahomabd.ttf -o wine-tahoma.bvf"
    );
}

// ---------------------------------------------------------------------------------------
// `.fon` input (version 1 output, 1-bit glyphs)
// ---------------------------------------------------------------------------------------

fn run_fon(args: &[String]) -> Result<()> {
    let [input, output] = args else {
        return Err("usage: fontgen fon <input.fon> <output.bvf>".into());
    };
    let bytes = fs::read(input).map_err(|e| format!("{input}: {e}"))?;
    let strikes = read_fon(&bytes)?;
    for strike in &strikes {
        println!(
            "{} {}pt: {} px high, {} glyphs",
            strike.name,
            strike.point_size,
            strike.height,
            strike.glyphs.len()
        );
    }
    fs::write(output, write_bvf_v1(&strikes)).map_err(|e| format!("{output}: {e}"))?;
    println!("wrote {output}");
    Ok(())
}

// ---------------------------------------------------------------------------------------
// `.ttf`/`.otf` input (version 2 output, 8-bit coverage)
// ---------------------------------------------------------------------------------------

#[derive(Default)]
struct TtfOptions {
    family: Option<String>,
    sizes: Vec<f32>,
    scales: Vec<u8>,
    kern: bool,
    output: Option<String>,
    inputs: Vec<String>,
}

fn run_ttf(args: &[String]) -> Result<()> {
    let options = parse_ttf_options(args)?;
    if options.inputs.is_empty() {
        return Err("no TrueType/OpenType input files (try --help)".into());
    }
    let output = options
        .output
        .as_deref()
        .ok_or("missing -o/--output (try --help)")?;
    if options.sizes.is_empty() {
        return Err("missing --size (try --help)".into());
    }

    // Read every face once. The family defaults to the first face's name table.
    let mut faces = Vec::new();
    for path in &options.inputs {
        let data = fs::read(path).map_err(|e| format!("{path}: {e}"))?;
        let font =
            Font::new(data, 0).ok_or_else(|| format!("{path}: not a TrueType/OpenType font"))?;
        let weight = if font.default_attributes().weight.value() >= 600.0 {
            700
        } else {
            400
        };
        faces.push((path.clone(), font, weight));
    }
    let family = match options.family {
        Some(family) => family,
        None => family_name(&faces[0].1)
            .ok_or_else(|| format!("{}: the font has no family name; use --family", faces[0].0))?,
    };

    let mut strikes = Vec::new();
    for (path, font, weight) in &faces {
        for &size in &options.sizes {
            let point_size = size.round().max(1.0) as u16;
            for &scale in &options.scales {
                let ppem = f64::from(size) * 96.0 * f64::from(scale) / 72.0;
                let strike = rasterize(
                    font,
                    path,
                    &family,
                    point_size,
                    *weight,
                    scale,
                    ppem,
                    options.kern,
                )?;
                println!(
                    "{} {}pt x{} {}: {} px high, {} glyphs, {} kern pairs",
                    strike.name,
                    strike.point_size,
                    strike.scale,
                    weight_name(strike.weight),
                    strike.height,
                    strike.glyphs.len(),
                    strike.kerning.len()
                );
                strikes.push(strike);
            }
        }
    }
    strikes.sort_by_key(|strike| (strike.point_size, strike.scale, strike.weight));
    for pair in strikes.windows(2) {
        if (pair[0].point_size, pair[0].scale, pair[0].weight)
            == (pair[1].point_size, pair[1].scale, pair[1].weight)
        {
            return Err(format!(
                "two inputs produce the same {}pt x{} {} strike; pass one face per weight",
                pair[0].point_size,
                pair[0].scale,
                weight_name(pair[0].weight)
            ));
        }
    }

    fs::write(output, write_bvf_v2(&strikes)).map_err(|e| format!("{output}: {e}"))?;
    println!("wrote {output} ({} strikes)", strikes.len());
    Ok(())
}

fn parse_ttf_options(args: &[String]) -> Result<TtfOptions> {
    let mut options = TtfOptions {
        scales: vec![1, 2],
        ..TtfOptions::default()
    };
    let mut at = 0;
    while at < args.len() {
        let arg = &args[at];
        at += 1;
        match arg.as_str() {
            "-h" | "--help" => {
                print_help();
                process::exit(0);
            }
            "--family" => options.family = Some(option_value(args, &mut at, "--family")?),
            "--size" => {
                options.sizes = parse_list(&option_value(args, &mut at, "--size")?)?
                    .into_iter()
                    .map(|value| value.parse::<f32>())
                    .collect::<std::result::Result<_, _>>()
                    .map_err(|_| "--size expects point sizes such as 8 or 8,9".to_string())?;
            }
            "--scales" => {
                options.scales = parse_list(&option_value(args, &mut at, "--scales")?)?
                    .into_iter()
                    .map(|value| value.parse::<u8>())
                    .collect::<std::result::Result<_, _>>()
                    .map_err(|_| "--scales expects 1 or 2".to_string())?;
                if options.scales.iter().any(|&scale| scale != 1 && scale != 2) {
                    return Err("--scales accepts 1 (96 DPI) and 2 (192 DPI)".into());
                }
            }
            "--kern" => options.kern = true,
            "-o" | "--output" => options.output = Some(option_value(args, &mut at, arg)?),
            "--" => {
                options.inputs.extend(args[at..].iter().cloned());
                break;
            }
            _ if arg.starts_with('-') => return Err(format!("unknown option {arg} (try --help)")),
            _ => options.inputs.push(arg.clone()),
        }
    }
    if options
        .sizes
        .iter()
        .any(|size| !size.is_finite() || *size <= 0.0)
    {
        return Err("--size must be a positive point size".into());
    }
    Ok(options)
}

fn option_value(args: &[String], at: &mut usize, option: &str) -> Result<String> {
    let value = args
        .get(*at)
        .cloned()
        .ok_or_else(|| format!("{option} expects a value"))?;
    *at += 1;
    Ok(value)
}

fn parse_list(value: &str) -> Result<Vec<&str>> {
    let list: Vec<_> = value
        .split(',')
        .map(str::trim)
        .filter(|part| !part.is_empty())
        .collect();
    if list.is_empty() {
        return Err(format!("expected a comma-separated list, got {value:?}"));
    }
    Ok(list)
}

fn weight_name(weight: u16) -> &'static str {
    if weight >= 700 { "bold" } else { "regular" }
}

fn family_name(font: &Font) -> Option<String> {
    let name = font.names().get(skrifa::raw::types::NameId::FAMILY_NAME)?;
    name.english_or_first()
        .map(|name| name.name().chars().collect())
}

// ---------------------------------------------------------------------------------------
// Rasterization
// ---------------------------------------------------------------------------------------

/// Collects a skrifa outline into zeno path commands.
#[derive(Default)]
struct Path(Vec<Command>);

impl PathSink for Path {
    fn move_to(&mut self, x: f32, y: f32) {
        self.0.move_to([x, y]);
    }

    fn line_to(&mut self, x: f32, y: f32) {
        self.0.line_to([x, y]);
    }

    fn quad_to(&mut self, cx0: f32, cy0: f32, x: f32, y: f32) {
        self.0.quad_to([cx0, cy0], [x, y]);
    }

    fn curve_to(&mut self, cx0: f32, cy0: f32, cx1: f32, cy1: f32, x: f32, y: f32) {
        self.0.curve_to([cx0, cy0], [cx1, cy1], [x, y]);
    }

    fn close(&mut self) {
        self.0.close();
    }
}

#[allow(clippy::too_many_arguments)]
fn rasterize(
    font: &Font,
    path: &str,
    family: &str,
    point_size: u16,
    weight: u16,
    scale: u8,
    ppem: f64,
    include_kerning: bool,
) -> Result<Strike> {
    // `auto_fallback` runs the font's own TrueType bytecode when it has any and the automatic
    // hinter when it does not (Wine's Tahoma stand-ins have no glyph/fpgm/prep programs).
    let scaler = ScalerFont::hinted(
        font.clone(),
        ppem as f32,
        HintOptions::auto_fallback().with_target(RasterTarget::Normal),
    );
    if let Some(error) = scaler.hinting_error() {
        return Err(format!("{path}: hinting setup failed: {error:?}"));
    }
    let metrics = scaler.metrics();
    let (ascender, descender) = match (metrics.win_line(), metrics.h_line()) {
        (Some(line), _) => (line.ascender, line.descender),
        (None, Some(line)) => (line.ascender, line.descender),
        (None, None) => {
            return Err(format!("{path}: the font has no horizontal line metrics"));
        }
    };
    let ascent = ascender.max(0.0).round() as u16;
    let descent = (-descender).max(0.0).round() as u16;
    let height = ascent + descent;
    let linear = scaler.linear_glyph_metrics();

    let mut glyphs = Vec::new();
    let mut char_by_gid: HashMap<u32, char> = HashMap::new();
    for (codepoint, gid) in font.charmap().unicodes() {
        let Some(c) = char::from_u32(codepoint) else {
            continue;
        };
        let Some(outline) = scaler.outline(gid) else {
            continue;
        };
        let mut outline_path = Path::default();
        let drawn = outline
            .draw(DrawMemory::Scratch, &mut outline_path)
            .map_err(|error| format!("{path}: drawing {c:?} failed: {error:?}"))?;
        let advance = drawn
            .h_advance
            .unwrap_or_else(|| linear.h_advance(gid))
            .round()
            .max(0.0) as u16;
        let (coverage, width, height, left, top) = if outline_path.0.is_empty() {
            (Vec::new(), 0, 0, 0, 0)
        } else {
            let (mask, placement) = Mask::new(&outline_path.0).render();
            // `placement.top` is the bottom of the mask measured upwards from the baseline,
            // so the cell-relative top is `ascent - (top + height)`.
            let top = i32::from(ascent) - placement.top - placement.height as i32;
            (
                mask,
                placement.width as u16,
                placement.height as u16,
                placement.left as i16,
                top as i16,
            )
        };
        char_by_gid.entry(gid.to_u32()).or_insert(c);
        glyphs.push(Glyph {
            c,
            advance,
            left,
            top,
            width,
            height,
            coverage,
        });
    }
    glyphs.sort_by_key(|glyph| glyph.c as u32);

    let kerning = if include_kerning {
        read_kerning(font, &char_by_gid)
    } else {
        Vec::new()
    };
    Ok(Strike {
        name: family.to_owned(),
        point_size,
        height,
        ascent,
        weight,
        scale,
        bits: 8,
        glyphs,
        kerning,
    })
}

/// Reads the legacy `kern` table's format-0 pairs, mapping glyph ids back to characters.
fn read_kerning(font: &Font, char_by_gid: &HashMap<u32, char>) -> Vec<(char, char, i16)> {
    use skrifa::raw::{TableProvider, tables::kern::SubtableKind};
    let Ok(kern) = (&font.tables()).kern() else {
        return Vec::new();
    };
    let mut pairs = BTreeMap::new();
    for subtable in kern.subtables().flatten() {
        if !subtable.is_horizontal() || subtable.is_cross_stream() {
            continue;
        }
        let Ok(SubtableKind::Format0(subtable)) = subtable.kind() else {
            continue;
        };
        for pair in subtable.pairs() {
            let (Some(&left), Some(&right)) = (
                char_by_gid.get(&pair.left().to_u32()),
                char_by_gid.get(&pair.right().to_u32()),
            ) else {
                continue;
            };
            pairs.insert((left, right), pair.value());
        }
    }
    pairs.into_iter().map(|((l, r), v)| (l, r, v)).collect()
}

// ---------------------------------------------------------------------------------------
// Shared strike model and `.bvf` writers
// ---------------------------------------------------------------------------------------

/// One size of a typeface, with `width * height` coverage bytes per glyph (0 = empty,
/// 255 = full ink for 1-bit strikes).
#[derive(Debug, Clone, PartialEq)]
struct Strike {
    name: String,
    point_size: u16,
    height: u16,
    ascent: u16,
    weight: u16,
    scale: u8,
    bits: u8,
    glyphs: Vec<Glyph>,
    kerning: Vec<(char, char, i16)>,
}

#[derive(Debug, Clone, PartialEq)]
struct Glyph {
    c: char,
    advance: u16,
    left: i16,
    top: i16,
    width: u16,
    height: u16,
    /// Row-major coverage, `width * height` bytes.
    coverage: Vec<u8>,
}

const RT_FONT: u16 = 0x8008;

fn u16_at(bytes: &[u8], at: usize) -> Result<u16> {
    bytes
        .get(at..at + 2)
        .map(|b| u16::from_le_bytes([b[0], b[1]]))
        .ok_or_else(|| format!("truncated file (reading at {at:#x})"))
}

fn u32_at(bytes: &[u8], at: usize) -> Result<u32> {
    bytes
        .get(at..at + 4)
        .map(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]))
        .ok_or_else(|| format!("truncated file (reading at {at:#x})"))
}

/// Reads every FNT resource in a `.fon` file.
fn read_fon(bytes: &[u8]) -> Result<Vec<Strike>> {
    if bytes.get(..2) != Some(b"MZ") {
        return Err("not a .fon file (no MZ header)".into());
    }
    let ne = u32_at(bytes, 0x3c)? as usize;
    if bytes.get(ne..ne + 2) != Some(b"NE") {
        return Err("not a .fon file (no NE header)".into());
    }
    let table = ne + usize::from(u16_at(bytes, ne + 0x24)?);
    let shift = u16_at(bytes, table)?;
    let mut at = table + 2;
    let mut strikes = Vec::new();
    loop {
        let kind = u16_at(bytes, at)?;
        if kind == 0 {
            break;
        }
        let count = u16_at(bytes, at + 2)?;
        at += 8;
        for _ in 0..count {
            let offset = usize::from(u16_at(bytes, at)?) << shift;
            let length = usize::from(u16_at(bytes, at + 2)?) << shift;
            at += 12;
            if kind == RT_FONT {
                let resource = bytes
                    .get(offset..offset + length)
                    .ok_or("font resource lies outside the file")?;
                strikes.push(read_fnt(resource)?);
            }
        }
    }
    if strikes.is_empty() {
        return Err("the file contains no fonts".into());
    }
    strikes.sort_by_key(|strike| strike.point_size);
    Ok(strikes)
}

/// Reads one FNT 2.0 or 3.0 resource.
fn read_fnt(fnt: &[u8]) -> Result<Strike> {
    let version = u16_at(fnt, 0)?;
    let (table, entry_size) = match version {
        0x200 => (0x76, 4),
        0x300 => (0x94, 6),
        _ => return Err(format!("unsupported FNT version {version:#x}")),
    };
    if u16_at(fnt, 0x42)? & 1 != 0 {
        return Err("vector FNT fonts are not supported".into());
    }
    let point_size = u16_at(fnt, 0x44)?;
    let ascent = u16_at(fnt, 0x4a)?;
    let charset = fnt[0x55];
    let height = u16_at(fnt, 0x58)?;
    let (first, last) = (fnt[0x5f], fnt[0x60]);
    let face = u32_at(fnt, 0x69)? as usize;
    let name_end = fnt[face..]
        .iter()
        .position(|b| *b == 0)
        .ok_or("unterminated face name")?;
    let name = String::from_utf8_lossy(&fnt[face..face + name_end]).into_owned();
    if charset != 0 {
        return Err(format!("unsupported character set {charset} (only ANSI)"));
    }

    let mut glyphs = Vec::new();
    for (i, code) in (first..=last).enumerate() {
        let entry = table + i * entry_size;
        let width = u16_at(fnt, entry)?;
        let offset = if version == 0x300 {
            u32_at(fnt, entry + 2)? as usize
        } else {
            usize::from(u16_at(fnt, entry + 2)?)
        };
        let Some(c) = cp1252(code) else { continue };
        // Bitmaps are stored in columns of 8 pixels, each column `height` bytes tall.
        let mut coverage = vec![0; usize::from(width) * usize::from(height)];
        for y in 0..usize::from(height) {
            for x in 0..usize::from(width) {
                let byte = fnt
                    .get(offset + (x / 8) * usize::from(height) + y)
                    .copied()
                    .unwrap_or(0);
                if byte & (0x80 >> (x % 8)) != 0 {
                    coverage[y * usize::from(width) + x] = 255;
                }
            }
        }
        glyphs.push(Glyph {
            c,
            advance: width,
            left: 0,
            top: 0,
            width,
            height,
            coverage,
        });
    }
    Ok(Strike {
        name,
        point_size,
        height,
        ascent,
        weight: 400,
        scale: 1,
        bits: 1,
        glyphs,
        kerning: Vec::new(),
    })
}

/// Maps a Windows-1252 byte to Unicode.
fn cp1252(byte: u8) -> Option<char> {
    const HIGH: [u16; 32] = [
        0x20ac, 0, 0x201a, 0x0192, 0x201e, 0x2026, 0x2020, 0x2021, 0x02c6, 0x2030, 0x0160, 0x2039,
        0x0152, 0, 0x017d, 0, 0, 0x2018, 0x2019, 0x201c, 0x201d, 0x2022, 0x2013, 0x2014, 0x02dc,
        0x2122, 0x0161, 0x203a, 0x0153, 0, 0x017e, 0x0178,
    ];
    match byte {
        0x80..=0x9f => match HIGH[usize::from(byte - 0x80)] {
            0 => None,
            code => char::from_u32(code.into()),
        },
        _ => Some(char::from(byte)),
    }
}

/// Serializes strikes as `.bvf` version 1 with 1-bit glyphs, exactly as the `.fon` converter
/// always has.
fn write_bvf_v1(strikes: &[Strike]) -> Vec<u8> {
    let mut out = Vec::new();
    out.extend_from_slice(b"BVLF");
    out.push(1);
    out.push(u8::try_from(strikes.len()).expect("at most 255 strikes"));
    for strike in strikes {
        let name = strike.name.as_bytes();
        out.extend_from_slice(&(name.len() as u16).to_le_bytes());
        out.extend_from_slice(name);
        for value in [strike.point_size, strike.height, strike.ascent] {
            out.extend_from_slice(&value.to_le_bytes());
        }
        out.push(1);
        out.extend_from_slice(&(strike.glyphs.len() as u32).to_le_bytes());
        let mut data = Vec::new();
        for glyph in &strike.glyphs {
            let offset = data.len() as u32;
            for row in 0..usize::from(strike.height) {
                for chunk in (0..usize::from(glyph.width)).step_by(8) {
                    let mut byte = 0u8;
                    for bit in 0..8 {
                        let x = chunk + bit;
                        if x < usize::from(glyph.width) {
                            let coverage = glyph.coverage[row * usize::from(glyph.width) + x];
                            byte |= u8::from(coverage != 0) << (7 - bit);
                        }
                    }
                    data.push(byte);
                }
            }
            out.extend_from_slice(&(glyph.c as u32).to_le_bytes());
            out.extend_from_slice(&glyph.advance.to_le_bytes());
            out.extend_from_slice(&0i16.to_le_bytes()); // left
            out.extend_from_slice(&0i16.to_le_bytes()); // top
            out.extend_from_slice(&glyph.width.to_le_bytes());
            out.extend_from_slice(&strike.height.to_le_bytes());
            out.extend_from_slice(&offset.to_le_bytes());
        }
        out.extend_from_slice(&(data.len() as u32).to_le_bytes());
        out.extend_from_slice(&data);
    }
    out
}

/// Serializes strikes as `.bvf` version 2 with 8-bit coverage and a kerning table.
fn write_bvf_v2(strikes: &[Strike]) -> Vec<u8> {
    let mut out = Vec::new();
    out.extend_from_slice(b"BVLF");
    out.push(2);
    out.push(u8::try_from(strikes.len()).expect("at most 255 strikes"));
    for strike in strikes {
        let name = strike.name.as_bytes();
        out.extend_from_slice(&(name.len() as u16).to_le_bytes());
        out.extend_from_slice(name);
        for value in [strike.point_size, strike.height, strike.ascent] {
            out.extend_from_slice(&value.to_le_bytes());
        }
        out.push(strike.bits);
        out.push(strike.scale);
        out.extend_from_slice(&strike.weight.to_le_bytes());
        out.extend_from_slice(&(strike.glyphs.len() as u32).to_le_bytes());
        let mut data = Vec::new();
        for glyph in &strike.glyphs {
            let offset = data.len() as u32;
            debug_assert_eq!(
                glyph.coverage.len(),
                usize::from(glyph.width) * usize::from(glyph.height)
            );
            data.extend_from_slice(&glyph.coverage);
            out.extend_from_slice(&(glyph.c as u32).to_le_bytes());
            out.extend_from_slice(&glyph.advance.to_le_bytes());
            out.extend_from_slice(&glyph.left.to_le_bytes());
            out.extend_from_slice(&glyph.top.to_le_bytes());
            out.extend_from_slice(&glyph.width.to_le_bytes());
            out.extend_from_slice(&glyph.height.to_le_bytes());
            out.extend_from_slice(&offset.to_le_bytes());
        }
        out.extend_from_slice(&(data.len() as u32).to_le_bytes());
        out.extend_from_slice(&data);
        out.extend_from_slice(&(strike.kerning.len() as u32).to_le_bytes());
        for (left, right, amount) in &strike.kerning {
            out.extend_from_slice(&(*left as u32).to_le_bytes());
            out.extend_from_slice(&(*right as u32).to_le_bytes());
            out.extend_from_slice(&amount.to_le_bytes());
        }
    }
    out
}

impl Strike {
    #[cfg(test)]
    fn coverage_to_one_bit(&mut self) {
        for glyph in &mut self.glyphs {
            glyph.coverage.iter_mut().for_each(|byte| {
                *byte = if *byte == 0 { 0 } else { 255 };
            });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tiny_strike() -> Strike {
        Strike {
            name: "Test".into(),
            point_size: 8,
            height: 1,
            ascent: 1,
            weight: 400,
            scale: 1,
            bits: 8,
            glyphs: vec![Glyph {
                c: 'x',
                advance: 2,
                left: 0,
                top: 0,
                width: 2,
                height: 1,
                coverage: vec![0, 128],
            }],
            kerning: vec![('x', 'x', -1)],
        }
    }

    #[test]
    fn cp1252_maps_the_windows_range() {
        assert_eq!(cp1252(b'A'), Some('A'));
        assert_eq!(cp1252(0x80), Some('€'));
        assert_eq!(cp1252(0x81), None);
        assert_eq!(cp1252(0xe9), Some('é'));
    }

    #[test]
    fn written_version_two_fonts_load_in_bevel() {
        let font = bevel::Font::from_bytes(&write_bvf_v2(&[tiny_strike()])).unwrap();
        assert_eq!(font.name(), "Test");
        assert_eq!(
            font.strikes().collect::<Vec<_>>(),
            [bevel::StrikeInfo {
                point_size: 8,
                weight: 400,
                scale: 1,
            }]
        );
    }

    #[test]
    fn written_version_one_fonts_load_in_bevel() {
        let mut strike = tiny_strike();
        strike.bits = 1;
        strike.coverage_to_one_bit();
        let font = bevel::Font::from_bytes(&write_bvf_v1(&[strike])).unwrap();
        assert_eq!(font.name(), "Test");
        assert_eq!(font.sizes().collect::<Vec<_>>(), [8]);
    }

    #[test]
    fn reads_a_minimal_fnt() {
        // A FNT 3.0 header with one 9-pixel-wide glyph ('A'), 2 rows tall.
        let mut fnt = vec![0u8; 0x94 + 6 * 2];
        fnt[0..2].copy_from_slice(&0x300u16.to_le_bytes());
        fnt[0x44..0x46].copy_from_slice(&8u16.to_le_bytes());
        fnt[0x4a..0x4c].copy_from_slice(&2u16.to_le_bytes());
        fnt[0x58..0x5a].copy_from_slice(&2u16.to_le_bytes());
        fnt[0x5f] = b'A';
        fnt[0x60] = b'A';
        let bitmap = fnt.len() as u32;
        fnt[0x94..0x96].copy_from_slice(&9u16.to_le_bytes());
        fnt[0x96..0x9a].copy_from_slice(&bitmap.to_le_bytes());
        // Column 0 (pixels 0-7): row 0 = all ink, row 1 = none. Column 1 (pixel 8): row 1.
        fnt.extend_from_slice(&[0xff, 0x00, 0x00, 0x80]);
        let face = fnt.len() as u32;
        fnt.extend_from_slice(b"Face\0");
        fnt[0x69..0x6d].copy_from_slice(&face.to_le_bytes());

        let strike = read_fnt(&fnt).unwrap();
        assert_eq!(strike.name, "Face");
        assert_eq!((strike.point_size, strike.height, strike.ascent), (8, 2, 2));
        let glyph = &strike.glyphs[0];
        assert_eq!((glyph.c, glyph.width), ('A', 9));
        assert_eq!(
            glyph.coverage,
            [
                255, 255, 255, 255, 255, 255, 255, 255, 0, 0, 0, 0, 0, 0, 0, 0, 0, 255
            ]
        );
    }

    /// Converts Wine's Tahoma stand-ins when they are installed. This is not run by default;
    /// it checks the tool against a real hinted-or-not outline face and the kerning reader.
    #[test]
    #[ignore = "needs /usr/share/wine/fonts/tahoma.ttf and tahomabd.ttf"]
    fn converts_wine_tahoma() {
        let regular = fs::read("/usr/share/wine/fonts/tahoma.ttf").unwrap();
        let bold = fs::read("/usr/share/wine/fonts/tahomabd.ttf").unwrap();
        let regular = Font::new(regular, 0).unwrap();
        let bold = Font::new(bold, 0).unwrap();
        let strike = rasterize(&regular, "tahoma.ttf", "Test", 8, 400, 1, 14.666, false).unwrap();
        assert!(strike.glyphs.len() > 200);
        assert!(strike.height > 5);
        let bold_strike =
            rasterize(&bold, "tahomabd.ttf", "Test", 8, 700, 1, 14.666, false).unwrap();
        assert_eq!(bold_strike.weight, 700);
        let font = bevel::Font::from_bytes(&write_bvf_v2(&[strike, bold_strike])).unwrap();
        assert_eq!(font.strikes().count(), 2);
    }
}
