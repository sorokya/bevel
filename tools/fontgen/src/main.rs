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
//!   --ppem <px>[,<px>]   pixels per em per scale (or per size and scale), overriding the
//!                        point-size calculation
//!   --bits <1|8>         glyph coverage: 8-bit grayscale (default) or 1-bit thresholded
//!   --mono               same as --bits 1
//!   --charset <name>     only include `wgl4` or `latin1` characters (default: all)
//!   --chars <file>       only include the code points listed in <file>
//!   --kern               include the face's legacy `kern` table (format 0)
//!   -o, --output <path>  output .bvf file (required)
//!   -h, --help           show this help
//! ```
//!
//! Example: the regular and bold XP UI face at 8 pt, 1-bit, for 96 and 192 DPI:
//!
//! ```text
//! cargo run -p fontgen -- ttf --family "bevel XP Sans" --size 8 --scales 1,2 \
//!     --ppem 11,22 --bits 1 --charset wgl4 \
//!     DroidSans.ttf DroidSans-Bold.ttf -o bevel-xp-sans.bvf
//! ```
//!
//! `--bits 1` hints with the mono target (`RasterTarget::Mono`, strong horizontal and
//! vertical grid-fitting) and thresholds the resulting coverage at 50%, matching the 1-bit
//! TrueType-hinted text Windows XP draws in its screenshots. `--ppem` exists so a 2× strike
//! can be exactly twice the 1× ppem (11 and 22 px, not 11 and 21 px); it is otherwise
//! derived from the point size as `pt × 96 × scale / 72`. With several `--size` values,
//! `--ppem` accepts one value per size and scale in size-major order (`11,22,13,26`), so
//! each size keeps its exact double.
//!
//! `--charset wgl4` subsets the face to the Windows Glyph List 4, the ~650-character
//! Pan-European set that Windows UI fonts of the XP era covered, which keeps the embedded
//! strikes small. `--charset latin1` and `--chars <file>` select smaller or custom sets.
//! Code points the source face does not have are skipped; the converter reports how many.
//! `--chars` accepts `#` comments and whitespace- or comma-separated tokens, each either a
//! single character or a hexadecimal code point written as `U+00E9`, `0x00e9` or `00E9`.

use std::{
    collections::{BTreeMap, BTreeSet, HashMap},
    fs, process,
};

use skrifa::{DrawMemory, Font, HintOptions, PathSink, RasterTarget, ScalerFont};
use zeno::{Command, Mask, PathBuilder};

type Result<T> = std::result::Result<T, String>;

/// Windows Glyph List 4.0 (WGL4), the 650-character Pan-European set Windows UI fonts of
/// the XP era covered. The code points are the Unicode subset of the OpenType WGL4 table as
/// published by Markus Kuhn at <https://www.cl.cam.ac.uk/~mgk25/ucs/wgl4.txt> (generated
/// from Adobe/Microsoft's table) and described by Microsoft at
/// <https://learn.microsoft.com/en-us/typography/develop/wgl4>. Microsoft counts 652 glyph
/// slots because it includes `.notdef` and the 0x0/0xD placeholders; the 650 below are the
/// actual characters. Keep this sorted: the parser relies on `BTreeSet` for membership only,
/// so order does not affect output.
const WGL4: &[u32] = &[
    0x0020, 0x0021, 0x0022, 0x0023, 0x0024, 0x0025, 0x0026, 0x0027, 0x0028, 0x0029, 0x002A, 0x002B,
    0x002C, 0x002D, 0x002E, 0x002F, 0x0030, 0x0031, 0x0032, 0x0033, 0x0034, 0x0035, 0x0036, 0x0037,
    0x0038, 0x0039, 0x003A, 0x003B, 0x003C, 0x003D, 0x003E, 0x003F, 0x0040, 0x0041, 0x0042, 0x0043,
    0x0044, 0x0045, 0x0046, 0x0047, 0x0048, 0x0049, 0x004A, 0x004B, 0x004C, 0x004D, 0x004E, 0x004F,
    0x0050, 0x0051, 0x0052, 0x0053, 0x0054, 0x0055, 0x0056, 0x0057, 0x0058, 0x0059, 0x005A, 0x005B,
    0x005C, 0x005D, 0x005E, 0x005F, 0x0060, 0x0061, 0x0062, 0x0063, 0x0064, 0x0065, 0x0066, 0x0067,
    0x0068, 0x0069, 0x006A, 0x006B, 0x006C, 0x006D, 0x006E, 0x006F, 0x0070, 0x0071, 0x0072, 0x0073,
    0x0074, 0x0075, 0x0076, 0x0077, 0x0078, 0x0079, 0x007A, 0x007B, 0x007C, 0x007D, 0x007E, 0x00A0,
    0x00A1, 0x00A2, 0x00A3, 0x00A4, 0x00A5, 0x00A6, 0x00A7, 0x00A8, 0x00A9, 0x00AA, 0x00AB, 0x00AC,
    0x00AD, 0x00AE, 0x00AF, 0x00B0, 0x00B1, 0x00B2, 0x00B3, 0x00B4, 0x00B5, 0x00B6, 0x00B7, 0x00B8,
    0x00B9, 0x00BA, 0x00BB, 0x00BC, 0x00BD, 0x00BE, 0x00BF, 0x00C0, 0x00C1, 0x00C2, 0x00C3, 0x00C4,
    0x00C5, 0x00C6, 0x00C7, 0x00C8, 0x00C9, 0x00CA, 0x00CB, 0x00CC, 0x00CD, 0x00CE, 0x00CF, 0x00D0,
    0x00D1, 0x00D2, 0x00D3, 0x00D4, 0x00D5, 0x00D6, 0x00D7, 0x00D8, 0x00D9, 0x00DA, 0x00DB, 0x00DC,
    0x00DD, 0x00DE, 0x00DF, 0x00E0, 0x00E1, 0x00E2, 0x00E3, 0x00E4, 0x00E5, 0x00E6, 0x00E7, 0x00E8,
    0x00E9, 0x00EA, 0x00EB, 0x00EC, 0x00ED, 0x00EE, 0x00EF, 0x00F0, 0x00F1, 0x00F2, 0x00F3, 0x00F4,
    0x00F5, 0x00F6, 0x00F7, 0x00F8, 0x00F9, 0x00FA, 0x00FB, 0x00FC, 0x00FD, 0x00FE, 0x00FF, 0x0100,
    0x0101, 0x0102, 0x0103, 0x0104, 0x0105, 0x0106, 0x0107, 0x0108, 0x0109, 0x010A, 0x010B, 0x010C,
    0x010D, 0x010E, 0x010F, 0x0110, 0x0111, 0x0112, 0x0113, 0x0114, 0x0115, 0x0116, 0x0117, 0x0118,
    0x0119, 0x011A, 0x011B, 0x011C, 0x011D, 0x011E, 0x011F, 0x0120, 0x0121, 0x0122, 0x0123, 0x0124,
    0x0125, 0x0126, 0x0127, 0x0128, 0x0129, 0x012A, 0x012B, 0x012C, 0x012D, 0x012E, 0x012F, 0x0130,
    0x0131, 0x0132, 0x0133, 0x0134, 0x0135, 0x0136, 0x0137, 0x0138, 0x0139, 0x013A, 0x013B, 0x013C,
    0x013D, 0x013E, 0x013F, 0x0140, 0x0141, 0x0142, 0x0143, 0x0144, 0x0145, 0x0146, 0x0147, 0x0148,
    0x0149, 0x014A, 0x014B, 0x014C, 0x014D, 0x014E, 0x014F, 0x0150, 0x0151, 0x0152, 0x0153, 0x0154,
    0x0155, 0x0156, 0x0157, 0x0158, 0x0159, 0x015A, 0x015B, 0x015C, 0x015D, 0x015E, 0x015F, 0x0160,
    0x0161, 0x0162, 0x0163, 0x0164, 0x0165, 0x0166, 0x0167, 0x0168, 0x0169, 0x016A, 0x016B, 0x016C,
    0x016D, 0x016E, 0x016F, 0x0170, 0x0171, 0x0172, 0x0173, 0x0174, 0x0175, 0x0176, 0x0177, 0x0178,
    0x0179, 0x017A, 0x017B, 0x017C, 0x017D, 0x017E, 0x017F, 0x0192, 0x01FA, 0x01FB, 0x01FC, 0x01FD,
    0x01FE, 0x01FF, 0x02C6, 0x02C7, 0x02C9, 0x02D8, 0x02D9, 0x02DA, 0x02DB, 0x02DD, 0x0384, 0x0385,
    0x0386, 0x0387, 0x0388, 0x0389, 0x038A, 0x038C, 0x038E, 0x038F, 0x0390, 0x0391, 0x0392, 0x0393,
    0x0394, 0x0395, 0x0396, 0x0397, 0x0398, 0x0399, 0x039A, 0x039B, 0x039C, 0x039D, 0x039E, 0x039F,
    0x03A0, 0x03A1, 0x03A3, 0x03A4, 0x03A5, 0x03A6, 0x03A7, 0x03A8, 0x03A9, 0x03AA, 0x03AB, 0x03AC,
    0x03AD, 0x03AE, 0x03AF, 0x03B0, 0x03B1, 0x03B2, 0x03B3, 0x03B4, 0x03B5, 0x03B6, 0x03B7, 0x03B8,
    0x03B9, 0x03BA, 0x03BB, 0x03BC, 0x03BD, 0x03BE, 0x03BF, 0x03C0, 0x03C1, 0x03C2, 0x03C3, 0x03C4,
    0x03C5, 0x03C6, 0x03C7, 0x03C8, 0x03C9, 0x03CA, 0x03CB, 0x03CC, 0x03CD, 0x03CE, 0x0401, 0x0402,
    0x0403, 0x0404, 0x0405, 0x0406, 0x0407, 0x0408, 0x0409, 0x040A, 0x040B, 0x040C, 0x040E, 0x040F,
    0x0410, 0x0411, 0x0412, 0x0413, 0x0414, 0x0415, 0x0416, 0x0417, 0x0418, 0x0419, 0x041A, 0x041B,
    0x041C, 0x041D, 0x041E, 0x041F, 0x0420, 0x0421, 0x0422, 0x0423, 0x0424, 0x0425, 0x0426, 0x0427,
    0x0428, 0x0429, 0x042A, 0x042B, 0x042C, 0x042D, 0x042E, 0x042F, 0x0430, 0x0431, 0x0432, 0x0433,
    0x0434, 0x0435, 0x0436, 0x0437, 0x0438, 0x0439, 0x043A, 0x043B, 0x043C, 0x043D, 0x043E, 0x043F,
    0x0440, 0x0441, 0x0442, 0x0443, 0x0444, 0x0445, 0x0446, 0x0447, 0x0448, 0x0449, 0x044A, 0x044B,
    0x044C, 0x044D, 0x044E, 0x044F, 0x0451, 0x0452, 0x0453, 0x0454, 0x0455, 0x0456, 0x0457, 0x0458,
    0x0459, 0x045A, 0x045B, 0x045C, 0x045E, 0x045F, 0x0490, 0x0491, 0x1E80, 0x1E81, 0x1E82, 0x1E83,
    0x1E84, 0x1E85, 0x1EF2, 0x1EF3, 0x2013, 0x2014, 0x2015, 0x2017, 0x2018, 0x2019, 0x201A, 0x201B,
    0x201C, 0x201D, 0x201E, 0x2020, 0x2021, 0x2022, 0x2026, 0x2030, 0x2032, 0x2033, 0x2039, 0x203A,
    0x203C, 0x203E, 0x2044, 0x207F, 0x20A3, 0x20A4, 0x20A7, 0x20AC, 0x2105, 0x2113, 0x2116, 0x2122,
    0x2126, 0x212E, 0x215B, 0x215C, 0x215D, 0x215E, 0x2190, 0x2191, 0x2192, 0x2193, 0x2194, 0x2195,
    0x21A8, 0x2202, 0x2206, 0x220F, 0x2211, 0x2212, 0x2215, 0x2219, 0x221A, 0x221E, 0x221F, 0x2229,
    0x222B, 0x2248, 0x2260, 0x2261, 0x2264, 0x2265, 0x2302, 0x2310, 0x2320, 0x2321, 0x2500, 0x2502,
    0x250C, 0x2510, 0x2514, 0x2518, 0x251C, 0x2524, 0x252C, 0x2534, 0x253C, 0x2550, 0x2551, 0x2552,
    0x2553, 0x2554, 0x2555, 0x2556, 0x2557, 0x2558, 0x2559, 0x255A, 0x255B, 0x255C, 0x255D, 0x255E,
    0x255F, 0x2560, 0x2561, 0x2562, 0x2563, 0x2564, 0x2565, 0x2566, 0x2567, 0x2568, 0x2569, 0x256A,
    0x256B, 0x256C, 0x2580, 0x2584, 0x2588, 0x258C, 0x2590, 0x2591, 0x2592, 0x2593, 0x25A0, 0x25A1,
    0x25AA, 0x25AB, 0x25AC, 0x25B2, 0x25BA, 0x25BC, 0x25C4, 0x25CA, 0x25CB, 0x25CF, 0x25D8, 0x25D9,
    0x25E6, 0x263A, 0x263B, 0x263C, 0x2640, 0x2642, 0x2660, 0x2663, 0x2665, 0x2666, 0x266A, 0x266B,
    0xFB01, 0xFB02,
];

/// The characters a conversion includes.
struct CharSet {
    label: String,
    codepoints: BTreeSet<u32>,
}

impl CharSet {
    fn from_name(name: &str) -> Option<Self> {
        match name {
            "wgl4" => Some(Self {
                label: "WGL4".into(),
                codepoints: WGL4.iter().copied().collect(),
            }),
            "latin1" => Some(Self {
                label: "Latin-1".into(),
                codepoints: (0x20..=0x7E).chain(0xA0..=0xFF).collect(),
            }),
            _ => None,
        }
    }

    fn from_file(path: &str) -> Result<Self> {
        let text = fs::read_to_string(path).map_err(|e| format!("{path}: {e}"))?;
        let mut codepoints = BTreeSet::new();
        for token in parse_chars(&text).map_err(|e| format!("{path}: {e}"))? {
            codepoints.insert(token);
        }
        Ok(Self {
            label: path.to_owned(),
            codepoints,
        })
    }
}

/// Parses a `--chars` file: `#` starts a comment, tokens are separated by whitespace or
/// commas, and each token is a single character or a hexadecimal code point (`U+00E9`,
/// `0x00e9` or `00E9`).
fn parse_chars(text: &str) -> Result<Vec<u32>> {
    let mut codepoints = Vec::new();
    for (line_number, line) in text.lines().enumerate() {
        let line = line.split('#').next().unwrap_or("").trim();
        for token in line
            .split([' ', '\t', ','])
            .filter(|token| !token.is_empty())
        {
            let lower = token.to_ascii_lowercase();
            let value = if let Some(hex) = lower.strip_prefix("u+") {
                u32::from_str_radix(hex, 16).ok()
            } else if let Some(hex) = lower.strip_prefix("0x") {
                u32::from_str_radix(hex, 16).ok()
            } else if token.chars().count() == 1 {
                Some(token.chars().next().unwrap() as u32)
            } else if token.chars().all(|c| c.is_ascii_hexdigit()) {
                u32::from_str_radix(token, 16).ok()
            } else {
                None
            };
            let Some(value) = value else {
                return Err(format!(
                    "line {}: invalid character or code point {token:?}",
                    line_number + 1
                ));
            };
            if char::from_u32(value).is_none() {
                return Err(format!(
                    "line {}: {value:#x} is not a Unicode scalar value",
                    line_number + 1
                ));
            }
            codepoints.push(value);
        }
    }
    if codepoints.is_empty() {
        return Err("the file lists no characters".into());
    }
    Ok(codepoints)
}

#[derive(Clone, Debug, PartialEq, Eq)]
enum CharsetOption {
    Named(String),
    File(String),
}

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
  --ppem <px>[,<px>]   pixels per em, overriding the point-size calculation. One value per
                       --scales entry (applied to every size) or one per size and scale,
                       in size-major order (8 pt x1, 8 pt x2, 10 pt x1, 10 pt x2)
  --bits <1|8>         glyph coverage: 8-bit grayscale (default) or 1-bit thresholded
  --mono               same as --bits 1
  --hint <mode>        none (unhinted), light (vertical-only automatic hinting), or normal
                       (the default: the face's own hints or the normal auto hinter)
  --metrics <mode>     same (the outline's own advances) or hinted (keep the fully hinted
                       advances and line cell while drawing unhinted or lightly hinted shapes)
  --gamma <value>      bend the grayscale coverage curve, alpha^gamma (default 1.0)
  --darken <value>     scale coverage after the gamma bend (default 1.0; 1.1 is a mild
                       stem darkening)
  --charset <name>     only include `wgl4` or `latin1` characters (default: all)
  --chars <file>       only include the code points listed in <file>
  --kern               include the face's legacy `kern` table (format 0)
  --patch <file>       apply a 1-bit glyph patch file after rasterizing (pixel grids
                       and metric-only lines)
  -o, --output <path>  output .bvf file (required)
  -h, --help           show this help

example:
  cargo run -p fontgen -- ttf --family \"bevel XP Sans\" --size 8 --scales 1,2 \\
      --ppem 11,22 --bits 1 --charset wgl4 \\
      DroidSans.ttf DroidSans-Bold.ttf -o bevel-xp-sans.bvf"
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

/// How TrueType outlines are fitted to the pixel grid before rasterization.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
enum HintMode {
    /// No grid fitting: the outline's own subpixel positions survive.
    None,
    /// Grayscale antialiasing with vertical-only grid fitting (skrifa's `Light` target).
    Light,
    /// Full grid fitting in both directions (the original strikes).
    #[default]
    Normal,
}

/// Which scaler supplies line metrics and advances. `Same` uses the hinting mode's own
/// scaler; `Hinted` keeps the full-hinted advances and cell while drawing unhinted shapes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
enum MetricsMode {
    #[default]
    Same,
    Hinted,
}

#[derive(Default)]
struct TtfOptions {
    family: Option<String>,
    sizes: Vec<f32>,
    scales: Vec<u8>,
    ppem: Option<Vec<f32>>,
    bits: u8,
    hint: HintMode,
    metrics_mode: MetricsMode,
    gamma: f32,
    darken: f32,
    charset: Option<CharsetOption>,
    kern: bool,
    patch: Option<String>,
    output: Option<String>,
    inputs: Vec<String>,
}

/// A glyph override from a 1-bit patch file: a text pixel grid plus optional metrics.
#[derive(Debug, Clone, PartialEq)]
struct GlyphPatch {
    c: char,
    advance: Option<u16>,
    top: Option<i16>,
    left: Option<i16>,
    rows: Vec<String>,
}

/// One strike selector (`@weight scale [point_size]`) and the glyphs it patches.
#[derive(Debug, Clone, PartialEq)]
struct PatchSection {
    weight: u16,
    scale: u8,
    point_size: Option<u16>,
    derive: bool,
    glyphs: Vec<GlyphPatch>,
}

/// Parses a 1-bit glyph patch file.
///
/// A section header is `@<weight> <scale> [<point_size>] [derive]` (for example `@400 1 8`
/// or `@700 1 8 derive`). Each glyph starts with a quoted character (`'0'`) or `U+XXXX`, followed by optional
/// `advance=N`, `top=N` and `left=N` overrides, then its rows of `.` (empty) and `#` (ink).
/// A glyph with only metric overrides and no rows adjusts the existing bitmap and metrics.
/// Blank lines and `//` comments are ignored.
fn parse_patch(text: &str) -> Result<Vec<PatchSection>> {
    let mut sections: Vec<PatchSection> = Vec::new();
    let mut current: Option<PatchSection> = None;
    let mut glyph: Option<GlyphPatch> = None;
    let finish_glyph =
        |current: &mut Option<PatchSection>, glyph: &mut Option<GlyphPatch>| -> Result<()> {
            if let Some(g) = glyph.take() {
                let Some(section) = current.as_mut() else {
                    return Err(format!("glyph {:?} appears before a @weight section", g.c));
                };
                if g.rows.is_empty() {
                    if g.advance.is_none() && g.top.is_none() && g.left.is_none() {
                        return Err(format!(
                            "glyph {:?} has no pixel rows and no metric overrides",
                            g.c
                        ));
                    }
                } else {
                    let width = g.rows[0].chars().count();
                    if width == 0 {
                        return Err(format!("glyph {:?} has an empty pixel row", g.c));
                    }
                    if g.rows.iter().any(|row| row.chars().count() != width) {
                        return Err(format!("glyph {:?} has rows of different widths", g.c));
                    }
                }
                if section.glyphs.iter().any(|existing| existing.c == g.c) {
                    return Err(format!("glyph {:?} is patched twice in one section", g.c));
                }
                section.glyphs.push(g);
            }
            Ok(())
        };
    for (line_index, raw) in text.lines().enumerate() {
        let line_no = line_index + 1;
        let line = raw.trim();
        if line.is_empty() || line.starts_with("//") {
            continue;
        }
        if let Some(rest) = line.strip_prefix('@') {
            finish_glyph(&mut current, &mut glyph)
                .map_err(|error| format!("patch line {line_no}: {error}"))?;
            if let Some(section) = current.take() {
                sections.push(section);
            }
            let fields: Vec<&str> = rest.split_whitespace().collect();
            if fields.len() < 2 || fields.len() > 4 {
                return Err(format!(
                    "patch line {line_no}: expected @<weight> <scale> [<point_size>] [derive]"
                ));
            }
            let weight = fields[0]
                .parse::<u16>()
                .map_err(|_| format!("patch line {line_no}: bad weight {:?}", fields[0]))?;
            let scale = fields[1]
                .parse::<u8>()
                .map_err(|_| format!("patch line {line_no}: bad scale {:?}", fields[1]))?;
            if scale != 1 && scale != 2 {
                return Err(format!("patch line {line_no}: scale must be 1 or 2"));
            }
            let mut point_size = None;
            let mut derive = false;
            for field in &fields[2..] {
                if *field == "derive" {
                    if derive {
                        return Err(format!("patch line {line_no}: derive repeated"));
                    }
                    derive = true;
                } else if point_size.is_none() {
                    point_size =
                        Some(field.parse::<u16>().map_err(|_| {
                            format!("patch line {line_no}: bad point size {field:?}")
                        })?);
                } else {
                    return Err(format!(
                        "patch line {line_no}: unexpected section field {field:?}"
                    ));
                }
            }
            current = Some(PatchSection {
                weight,
                scale,
                point_size,
                derive,
                glyphs: Vec::new(),
            });
        } else if line.starts_with('\'') || line.starts_with("U+") || line.starts_with("u+") {
            finish_glyph(&mut current, &mut glyph)
                .map_err(|error| format!("patch line {line_no}: {error}"))?;
            let mut fields = line.split_whitespace();
            let token = fields.next().unwrap_or_default();
            let c = parse_patch_char(token)
                .map_err(|error| format!("patch line {line_no}: {error}"))?;
            let mut advance = None;
            let mut top = None;
            let mut left = None;
            for field in fields {
                let (key, value) = field.split_once('=').ok_or_else(|| {
                    format!("patch line {line_no}: expected key=value, got {field:?}")
                })?;
                match key {
                    "advance" => {
                        advance =
                            Some(value.parse::<u16>().map_err(|_| {
                                format!("patch line {line_no}: bad advance {value:?}")
                            })?)
                    }
                    "top" => {
                        top = Some(
                            value
                                .parse::<i16>()
                                .map_err(|_| format!("patch line {line_no}: bad top {value:?}"))?,
                        )
                    }
                    "left" => {
                        left = Some(
                            value
                                .parse::<i16>()
                                .map_err(|_| format!("patch line {line_no}: bad left {value:?}"))?,
                        )
                    }
                    _ => {
                        return Err(format!("patch line {line_no}: unknown glyph field {key:?}"));
                    }
                }
            }
            glyph = Some(GlyphPatch {
                c,
                advance,
                top,
                left,
                rows: Vec::new(),
            });
        } else if line.chars().all(|c| c == '.' || c == '#') && line.chars().next().is_some() {
            let g = glyph
                .as_mut()
                .ok_or_else(|| format!("patch line {line_no}: pixel row before a glyph header"))?;
            g.rows.push(line.to_string());
        } else {
            return Err(format!("patch line {line_no}: unrecognized line {line:?}"));
        }
    }
    finish_glyph(&mut current, &mut glyph)?;
    if let Some(section) = current {
        sections.push(section);
    }
    if sections.is_empty() {
        return Err("the patch file has no @weight sections".into());
    }
    Ok(sections)
}

fn parse_patch_char(token: &str) -> Result<char> {
    if let Some(hex) = token
        .strip_prefix("U+")
        .or_else(|| token.strip_prefix("u+"))
    {
        let value =
            u32::from_str_radix(hex, 16).map_err(|_| format!("bad code point {token:?}"))?;
        return char::from_u32(value).ok_or_else(|| format!("bad code point {token:?}"));
    }
    let inner = token
        .strip_prefix('\'')
        .and_then(|rest| rest.strip_suffix('\''))
        .ok_or_else(|| format!("expected 'c' or U+XXXX, got {token:?}"))?;
    let mut chars = inner.chars();
    let first = chars
        .next()
        .ok_or_else(|| format!("empty character literal {token:?}"))?;
    let c = if first == '\\' {
        chars
            .next()
            .ok_or_else(|| format!("incomplete escape in {token:?}"))?
    } else {
        first
    };
    if chars.next().is_some() {
        return Err(format!("expected one character, got {token:?}"));
    }
    Ok(c)
}

/// Applies patch sections to the matching 1-bit strikes and returns the glyphs changed.
///
/// Plain sections replace the listed glyphs. A section marked `derive` first rebuilds every
/// glyph of its matching strikes from the weight-400 strike of the same scale and point
/// size: one pixel wider than the regular glyph (the regular pixels OR the same pixels moved
/// one column right) with the advance raised by one, so a bold strike follows edits to the
/// regular patch; any glyphs listed in the derive section then replace those derived glyphs
/// (for opening holes that would close).
fn apply_patches(strikes: &mut [Strike], sections: &[PatchSection]) -> Result<usize> {
    let mut total = 0;
    for section in sections.iter().filter(|section| !section.derive) {
        total += apply_section_overrides(strikes, section)?;
    }
    for section in sections.iter().filter(|section| section.derive) {
        let targets: Vec<usize> = strikes
            .iter()
            .enumerate()
            .filter(|(_, strike)| {
                strike.weight == section.weight
                    && strike.scale == section.scale
                    && section
                        .point_size
                        .is_none_or(|size| size == strike.point_size)
            })
            .map(|(index, _)| index)
            .collect();
        if targets.is_empty() {
            return Err(format!(
                "patch section @{} {} {} derive matches no generated strike",
                section.weight,
                section.scale,
                section
                    .point_size
                    .map_or_else(String::new, |size| size.to_string())
            ));
        }
        for target_index in targets {
            let (scale, point_size) = (
                strikes[target_index].scale,
                strikes[target_index].point_size,
            );
            if strikes[target_index].bits != 1 {
                return Err(
                    "glyph patches apply only to 1-bit strikes; add --bits 1 or --mono".into(),
                );
            }
            let source_index = strikes
                .iter()
                .position(|strike| {
                    strike.weight == 400 && strike.scale == scale && strike.point_size == point_size
                })
                .ok_or_else(|| {
                    format!(
                        "derive section @{} {} {} needs a 400-weight {}pt x{} strike",
                        section.weight, section.scale, point_size, point_size, scale
                    )
                })?;
            if source_index == target_index {
                return Err("a derive section cannot derive a strike from itself".into());
            }
            let source = strikes[source_index].clone();
            // Derive only glyphs the regular patch touched; unpatched glyphs (for example the
            // deliberately kept rasterized ½ ¼ ¾ © ®) keep their rasterized bold strikes.
            let patched_regular: std::collections::HashSet<char> = sections
                .iter()
                .filter(|candidate| {
                    !candidate.derive
                        && candidate.weight == 400
                        && candidate.scale == scale
                        && candidate.point_size.is_none_or(|size| size == point_size)
                })
                .flat_map(|candidate| {
                    candidate
                        .glyphs
                        .iter()
                        .filter(|glyph| !glyph.rows.is_empty())
                        .map(|glyph| glyph.c)
                })
                .collect();
            let target = &mut strikes[target_index];
            for glyph in &mut target.glyphs {
                if !patched_regular.contains(&glyph.c) {
                    continue;
                }
                let Some(regular) = source
                    .glyphs
                    .iter()
                    .find(|candidate| candidate.c == glyph.c)
                else {
                    continue;
                };
                let width = regular.width.saturating_add(1);
                let height = regular.height;
                let mut coverage = vec![0u8; usize::from(width) * usize::from(height)];
                for y in 0..usize::from(regular.height) {
                    for x in 0..usize::from(width) {
                        let same = x < usize::from(regular.width)
                            && regular.coverage[y * usize::from(regular.width) + x] != 0;
                        let shifted = x > 0
                            && x - 1 < usize::from(regular.width)
                            && regular.coverage[y * usize::from(regular.width) + x - 1] != 0;
                        if same || shifted {
                            coverage[y * usize::from(width) + x] = 255;
                        }
                    }
                }
                glyph.width = width;
                glyph.height = height;
                glyph.left = regular.left;
                glyph.top = regular.top;
                glyph.advance = regular.advance.saturating_add(1);
                glyph.coverage = coverage;
                total += 1;
            }
            total += apply_glyph_overrides(target, section)?;
        }
    }
    Ok(total)
}

fn apply_section_overrides(strikes: &mut [Strike], section: &PatchSection) -> Result<usize> {
    let mut matched = false;
    let mut total = 0;
    for strike in strikes.iter_mut() {
        if strike.weight != section.weight || strike.scale != section.scale {
            continue;
        }
        if section
            .point_size
            .is_some_and(|size| size != strike.point_size)
        {
            continue;
        }
        matched = true;
        if strike.bits != 1 {
            return Err("glyph patches apply only to 1-bit strikes; add --bits 1 or --mono".into());
        }
        total += apply_glyph_overrides(strike, section)?;
    }
    if !matched {
        return Err(format!(
            "patch section @{} {} {} matches no generated strike",
            section.weight,
            section.scale,
            section
                .point_size
                .map_or_else(String::new, |size| size.to_string())
        ));
    }
    Ok(total)
}

fn apply_glyph_overrides(strike: &mut Strike, section: &PatchSection) -> Result<usize> {
    let mut total = 0;
    for patch in &section.glyphs {
        let Some(glyph) = strike.glyphs.iter_mut().find(|glyph| glyph.c == patch.c) else {
            return Err(format!(
                "patch glyph {:?} is not present in the {}pt x{} {} strike",
                patch.c,
                strike.point_size,
                strike.scale,
                weight_name(strike.weight)
            ));
        };
        if !patch.rows.is_empty() {
            let width = patch.rows[0].chars().count() as u16;
            let height = patch.rows.len() as u16;
            glyph.width = width;
            glyph.height = height;
            glyph.coverage = patch
                .rows
                .iter()
                .flat_map(|row| row.chars().map(|pixel| if pixel == '#' { 255 } else { 0 }))
                .collect();
        }
        if let Some(advance) = patch.advance {
            glyph.advance = advance;
        }
        if let Some(top) = patch.top {
            glyph.top = top;
        }
        if let Some(left) = patch.left {
            glyph.left = left;
        }
        total += 1;
    }
    Ok(total)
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

    let charset = match &options.charset {
        Some(CharsetOption::Named(name)) => CharSet::from_name(name),
        Some(CharsetOption::File(path)) => Some(CharSet::from_file(path)?),
        None => None,
    };
    let patches = match &options.patch {
        Some(path) => Some(parse_patch(
            &fs::read_to_string(path).map_err(|e| format!("{path}: {e}"))?,
        )?),
        None => None,
    };

    let mut strikes = Vec::new();
    for (path, font, weight) in &faces {
        for (size_index, &size) in options.sizes.iter().enumerate() {
            let point_size = size.round().max(1.0) as u16;
            for (i, &scale) in options.scales.iter().enumerate() {
                let ppem = match &options.ppem {
                    Some(ppem) if ppem.len() == options.scales.len() => f64::from(ppem[i]),
                    Some(ppem) => f64::from(ppem[size_index * options.scales.len() + i]),
                    None => f64::from(size) * 96.0 * f64::from(scale) / 72.0,
                };
                let (strike, missing) = rasterize(
                    font,
                    path,
                    &family,
                    point_size,
                    *weight,
                    scale,
                    ppem,
                    options.bits,
                    options.hint,
                    options.metrics_mode,
                    options.gamma,
                    options.darken,
                    charset.as_ref(),
                    options.kern,
                )?;
                let charset_note = match &charset {
                    Some(charset) => format!(
                        ", {} of {} {} characters missing",
                        missing,
                        charset.codepoints.len(),
                        charset.label
                    ),
                    None => String::new(),
                };
                println!(
                    "{} {}pt x{} {}: {} px high, {} glyphs{}, {} kern pairs",
                    strike.name,
                    strike.point_size,
                    strike.scale,
                    weight_name(strike.weight),
                    strike.height,
                    strike.glyphs.len(),
                    charset_note,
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

    if let Some(patches) = &patches {
        let patched = apply_patches(&mut strikes, patches)?;
        println!("applied {patched} patched glyphs");
    }

    fs::write(output, write_bvf_v2(&strikes)).map_err(|e| format!("{output}: {e}"))?;
    println!("wrote {output} ({} strikes)", strikes.len());
    Ok(())
}

fn parse_ttf_options(args: &[String]) -> Result<TtfOptions> {
    let mut options = TtfOptions {
        scales: vec![1, 2],
        bits: 8,
        metrics_mode: MetricsMode::Same,
        gamma: 1.0,
        darken: 1.0,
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
            "--ppem" => {
                options.ppem = Some(
                    parse_list(&option_value(args, &mut at, "--ppem")?)?
                        .into_iter()
                        .map(|value| value.parse::<f32>())
                        .collect::<std::result::Result<_, _>>()
                        .map_err(|_| {
                            "--ppem expects pixel sizes such as 11 or 11,22".to_string()
                        })?,
                );
            }
            "--bits" => {
                options.bits = option_value(args, &mut at, "--bits")?
                    .parse::<u8>()
                    .map_err(|_| "--bits expects 1 or 8".to_string())?;
                if options.bits != 1 && options.bits != 8 {
                    return Err("--bits expects 1 or 8".into());
                }
            }
            "--mono" => options.bits = 1,
            "--hint" => {
                let value = option_value(args, &mut at, "--hint")?;
                options.hint = match value.as_str() {
                    "none" => HintMode::None,
                    "light" => HintMode::Light,
                    "normal" => HintMode::Normal,
                    _ => return Err("--hint expects none, light or normal".into()),
                };
            }
            "--metrics" => {
                let value = option_value(args, &mut at, "--metrics")?;
                options.metrics_mode = match value.as_str() {
                    "same" => MetricsMode::Same,
                    "hinted" => MetricsMode::Hinted,
                    _ => return Err("--metrics expects same or hinted".into()),
                };
            }
            "--gamma" => {
                options.gamma = option_value(args, &mut at, "--gamma")?
                    .parse::<f32>()
                    .map_err(|_| "--gamma expects a number".to_string())?;
                if !options.gamma.is_finite() || options.gamma <= 0.0 {
                    return Err("--gamma must be a positive finite number".into());
                }
            }
            "--darken" => {
                options.darken = option_value(args, &mut at, "--darken")?
                    .parse::<f32>()
                    .map_err(|_| "--darken expects a number".to_string())?;
                if !options.darken.is_finite() || options.darken < 0.0 {
                    return Err("--darken must be a non-negative number".into());
                }
            }
            "--charset" => {
                let name = option_value(args, &mut at, "--charset")?;
                if CharSet::from_name(&name).is_none() {
                    return Err(format!("unknown charset {name:?} (use wgl4 or latin1)"));
                }
                options.charset = Some(CharsetOption::Named(name));
            }
            "--chars" => {
                options.charset =
                    Some(CharsetOption::File(option_value(args, &mut at, "--chars")?));
            }
            "--kern" => options.kern = true,
            "--patch" => options.patch = Some(option_value(args, &mut at, "--patch")?),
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
    if let Some(ppem) = &options.ppem {
        let per_scale = options.scales.len();
        let per_strike = options.sizes.len() * per_scale;
        if ppem.len() != per_scale && ppem.len() != per_strike {
            return Err(if options.sizes.len() > 1 {
                format!(
                    "--ppem needs {per_scale} values (one per --scales entry) or \
                     {per_strike} (one per size and scale)"
                )
            } else {
                "--ppem needs one pixel size per --scales entry".into()
            });
        }
        if ppem.iter().any(|value| !value.is_finite() || *value <= 0.0) {
            return Err("--ppem must be a positive pixel size".into());
        }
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
    bits: u8,
    hint: HintMode,
    metrics_mode: MetricsMode,
    gamma: f32,
    darken: f32,
    charset: Option<&CharSet>,
    include_kerning: bool,
) -> Result<(Strike, usize)> {
    // `auto_fallback` runs the font's own TrueType bytecode when it has any and the automatic
    // hinter when it does not (Wine's Tahoma replacement, for example, has no glyph
    // instructions). `Mono` rounds and grid-fits in both directions, which is what produces
    // the crisp 1-bit advances XP's screenshots show; `Normal` keeps the grayscale shapes for
    // the Vista and caption strikes. `Light` is the automatic hinter's vertical-only mode,
    // and `HintMode::None` skips grid fitting entirely so the outlines keep their subpixel
    // positions in both directions.
    let target = if bits == 1 {
        RasterTarget::Mono
    } else {
        RasterTarget::Normal
    };
    let scaler = match hint {
        HintMode::None => ScalerFont::force_unhinted(font.clone(), Some(ppem as f32)),
        HintMode::Light => ScalerFont::hinted(
            font.clone(),
            ppem as f32,
            HintOptions::auto_fallback().with_target(if bits == 1 {
                RasterTarget::Mono
            } else {
                RasterTarget::Light
            }),
        ),
        HintMode::Normal => ScalerFont::hinted(
            font.clone(),
            ppem as f32,
            HintOptions::auto_fallback().with_target(target),
        ),
    };
    if let Some(error) = scaler.hinting_error() {
        return Err(format!("{path}: hinting setup failed: {error:?}"));
    }
    // A hinted metrics scaler can supply the original advances and cell while the drawing
    // scaler stays unhinted.
    let metrics_scaler =
        (hint == HintMode::None && metrics_mode == MetricsMode::Hinted).then(|| {
            ScalerFont::hinted(
                font.clone(),
                ppem as f32,
                HintOptions::auto_fallback().with_target(target),
            )
        });
    let metrics_source = metrics_scaler.as_ref().unwrap_or(&scaler);
    let metrics = metrics_source.metrics();
    let (ascender, descender) = match (metrics.win_line(), metrics.h_line()) {
        (Some(line), _) => (line.ascender, line.descender),
        (None, Some(line)) => (line.ascender, line.descender),
        (None, None) => {
            return Err(format!("{path}: the font has no horizontal line metrics"));
        }
    };
    // FreeType/Windows round the ascent up and the line height up from the unrounded
    // ascender/descender, so a font whose win metrics sum to 12.8 px gets a 13 px cell with
    // an 11 px ascent (not a 10 px ascent and a 13 px cell). That one pixel is the baseline.
    let ascent = ascender.max(0.0).ceil() as u16;
    let height = (ascender - descender).max(0.0).ceil() as u16;
    let linear = metrics_source.linear_glyph_metrics();

    let mut glyphs = Vec::new();
    let mut char_by_gid: HashMap<u32, char> = HashMap::new();
    for (codepoint, gid) in font.charmap().unicodes() {
        if let Some(charset) = charset
            && !charset.codepoints.contains(&codepoint)
        {
            continue;
        }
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
        let advance = if let Some(metrics_scaler) = &metrics_scaler {
            let Some(outline) = metrics_scaler.outline(gid) else {
                continue;
            };
            let mut metrics_path = Path::default();
            let drawn = outline
                .draw(DrawMemory::Scratch, &mut metrics_path)
                .map_err(|error| format!("{path}: drawing {c:?} failed: {error:?}"))?;
            drawn
                .h_advance
                .unwrap_or_else(|| linear.h_advance(gid))
                .round()
                .max(0.0) as u16
        } else {
            drawn
                .h_advance
                .unwrap_or_else(|| linear.h_advance(gid))
                .round()
                .max(0.0) as u16
        };
        let (mut coverage, width, height, left, top) = if outline_path.0.is_empty() {
            (Vec::new(), 0, 0, 0, 0)
        } else {
            let (mut mask, placement) = Mask::new(&outline_path.0).render();
            // skrifa's outlines are y-up while zeno rasterizes y-down, so the mask comes out
            // upside down. Flip its rows before storing; `placement.top` is already measured
            // upwards from the baseline.
            if placement.width > 0 && placement.height > 1 {
                let stride = placement.width as usize;
                for row in 0..placement.height as usize / 2 {
                    let other = placement.height as usize - 1 - row;
                    for column in 0..stride {
                        mask.swap(row * stride + column, other * stride + column);
                    }
                }
            }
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
        if bits == 1 {
            threshold_one_bit(&mut coverage);
        } else if bits == 8 {
            apply_curve(&mut coverage, gamma, darken);
        }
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
    let missing = charset.map_or(0, |charset| {
        charset.codepoints.len().saturating_sub(glyphs.len())
    });
    Ok((
        Strike {
            name: family.to_owned(),
            point_size,
            height,
            ascent,
            weight,
            scale,
            bits,
            glyphs,
            kerning,
        },
        missing,
    ))
}

/// Applies the grayscale gamma/contrast curve the ClearType captures imply. `gamma` bends
/// the coverage curve (`alpha^gamma`), and `darken` scales it after the bend; both are 1.0
/// for the original strikes. Quantized to the 8-bit mask the strike stores.
fn apply_curve(coverage: &mut [u8], gamma: f32, darken: f32) {
    if gamma == 1.0 && darken == 1.0 {
        return;
    }
    for byte in coverage {
        let alpha = f32::from(*byte) / 255.0;
        let shaped = alpha.powf(gamma) * darken;
        *byte = (shaped.clamp(0.0, 1.0) * 255.0).round() as u8;
    }
}

/// Rounds 8-bit antialiased coverage to full ink or none, the closest match to the mono
/// scan conversion Windows uses for XP UI text. A 50% threshold keeps the grid-fitted stems
/// and removes the gray fringe.
fn threshold_one_bit(coverage: &mut [u8]) {
    for byte in coverage {
        *byte = if *byte >= 128 { 255 } else { 0 };
    }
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

/// Serializes strikes as `.bvf` version 2 with 1-bit or 8-bit coverage and a kerning table.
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
            if strike.bits == 1 {
                data.extend_from_slice(&pack_one_bit(glyph));
            } else {
                data.extend_from_slice(&glyph.coverage);
            }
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

/// Packs one glyph's 0/255 coverage into rows padded to whole bytes, MSB first (the layout
/// the `.bvf` reader expects for `bits = 1`).
fn pack_one_bit(glyph: &Glyph) -> Vec<u8> {
    let width = usize::from(glyph.width);
    let stride = width.div_ceil(8);
    let mut data = Vec::with_capacity(stride * usize::from(glyph.height));
    for row in 0..usize::from(glyph.height) {
        for chunk in (0..width).step_by(8) {
            let mut byte = 0u8;
            for bit in 0..8 {
                let x = chunk + bit;
                if x < width && glyph.coverage[row * width + x] != 0 {
                    byte |= 0x80 >> bit;
                }
            }
            data.push(byte);
        }
    }
    data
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
    fn mono_thresholds_coverage_to_one_bit() {
        let mut coverage = [0, 1, 127, 128, 200, 255];
        threshold_one_bit(&mut coverage);
        assert_eq!(coverage, [0, 0, 0, 255, 255, 255]);
    }

    #[test]
    fn packs_one_bit_rows_msb_first() {
        // 10 px wide, 2 rows: row 0 has pixels 0, 8; row 1 has pixel 9.
        let mut coverage = vec![0; 20];
        coverage[0] = 255;
        coverage[8] = 255;
        coverage[19] = 255;
        let glyph = Glyph {
            c: 'x',
            advance: 10,
            left: 0,
            top: 0,
            width: 10,
            height: 2,
            coverage,
        };
        assert_eq!(
            pack_one_bit(&glyph),
            [0b1000_0000, 0b1000_0000, 0, 0b0100_0000]
        );
    }

    #[test]
    fn parses_mono_and_ppem_options() {
        let options = parse_ttf_options(&[
            "--bits".into(),
            "1".into(),
            "--ppem".into(),
            "11,22".into(),
            "--size".into(),
            "8".into(),
            "-o".into(),
            "out.bvf".into(),
            "in.ttf".into(),
        ])
        .unwrap();
        assert_eq!(options.bits, 1);
        assert_eq!(options.ppem, Some(vec![11.0, 22.0]));

        // One ppem per size and scale, in size-major order.
        let options = parse_ttf_options(&[
            "--size".into(),
            "8,10".into(),
            "--ppem".into(),
            "11,22,13,26".into(),
            "in.ttf".into(),
        ])
        .unwrap();
        assert_eq!(options.ppem, Some(vec![11.0, 22.0, 13.0, 26.0]));

        assert!(
            parse_ttf_options(&[
                "--size".into(),
                "8,10".into(),
                "--ppem".into(),
                "11,22,13".into()
            ])
            .is_err(),
            "a per-strike list must cover every size and scale"
        );

        let options = parse_ttf_options(&[
            "--mono".into(),
            "--size".into(),
            "8".into(),
            "in.ttf".into(),
        ])
        .unwrap();
        assert_eq!(options.bits, 1);
        assert_eq!(options.ppem, None);

        assert!(parse_ttf_options(&["--bits".into(), "4".into()]).is_err());
        assert!(
            parse_ttf_options(&[
                "--ppem".into(),
                "11".into(),
                "--scales".into(),
                "1,2".into()
            ])
            .is_err()
        );
    }

    #[test]
    fn parses_hint_metrics_and_curve_options() {
        let options = parse_ttf_options(&[
            "--size".into(),
            "8".into(),
            "--hint".into(),
            "none".into(),
            "--metrics".into(),
            "hinted".into(),
            "--gamma".into(),
            "0.783".into(),
            "--darken".into(),
            "0.86".into(),
            "in.ttf".into(),
        ])
        .unwrap();
        assert_eq!(options.hint, HintMode::None);
        assert_eq!(options.metrics_mode, MetricsMode::Hinted);
        assert!((options.gamma - 0.783).abs() < 1e-6);
        assert!((options.darken - 0.86).abs() < 1e-6);
        assert_eq!(options.bits, 8, "the default is 8-bit coverage");

        for value in ["light", "normal"] {
            let options = parse_ttf_options(&[
                "--size".into(),
                "8".into(),
                "--hint".into(),
                value.into(),
                "in.ttf".into(),
            ])
            .unwrap();
            assert_eq!(
                options.hint,
                if value == "light" {
                    HintMode::Light
                } else {
                    HintMode::Normal
                }
            );
        }
        assert!(
            parse_ttf_options(&["--size".into(), "8".into(), "--hint".into(), "sharp".into()])
                .is_err()
        );
        assert!(
            parse_ttf_options(&[
                "--size".into(),
                "8".into(),
                "--metrics".into(),
                "other".into()
            ])
            .is_err()
        );
        assert!(
            parse_ttf_options(&["--size".into(), "8".into(), "--gamma".into(), "0".into()])
                .is_err()
        );
        assert!(
            parse_ttf_options(&["--size".into(), "8".into(), "--darken".into(), "-1".into()])
                .is_err()
        );
    }

    #[test]
    fn applies_the_grayscale_curve() {
        let mut coverage = [0, 64, 128, 191, 255];
        apply_curve(&mut coverage, 1.0, 1.0);
        assert_eq!(coverage, [0, 64, 128, 191, 255]);

        let mut coverage = [128];
        apply_curve(&mut coverage, 2.0, 1.0);
        assert_eq!(coverage, [64], "gamma bends the coverage curve");

        let mut coverage = [128, 255];
        apply_curve(&mut coverage, 1.0, 1.08);
        assert_eq!(coverage, [138, 255], "darken scales but clips at full ink");
    }

    #[test]
    fn wgl4_is_the_windows_glyph_list() {
        assert_eq!(WGL4.len(), 650);
        assert!(WGL4.windows(2).all(|pair| pair[0] < pair[1]));
        for c in ['A', 'Ω', '€', '├', '☺'] {
            assert!(WGL4.contains(&(c as u32)), "{c:?}");
        }
        assert!(!WGL4.contains(&0x1F600));
    }

    #[test]
    fn latin1_is_the_printable_range() {
        let charset = CharSet::from_name("latin1").unwrap();
        assert_eq!(charset.codepoints.len(), 95 + 96);
        for c in [' ', '~', '\u{a0}', 'ÿ'] {
            assert!(charset.codepoints.contains(&(c as u32)), "{c:?}");
        }
        assert!(!charset.codepoints.contains(&0x0100));
        assert!(CharSet::from_name("wgl4").is_some());
        assert!(CharSet::from_name("utf8").is_none());
    }

    #[test]
    fn parses_a_chars_file() {
        let text = "# a comment\nU+0041 0x42 0043\ne # trailing comment\nD,E\n";
        let mut codepoints = parse_chars(text).unwrap();
        codepoints.sort_unstable();
        codepoints.dedup();
        assert_eq!(codepoints, [0x41, 0x42, 0x43, 0x44, 0x45, 0x65]);
        assert!(parse_chars("hello").is_err());
        assert!(parse_chars("U+D800").is_err());
        assert!(parse_chars("# only a comment\n").is_err());
    }

    #[test]
    fn parses_charset_options() {
        let options = parse_ttf_options(&[
            "--charset".into(),
            "wgl4".into(),
            "--size".into(),
            "8".into(),
            "in.ttf".into(),
        ])
        .unwrap();
        assert_eq!(options.charset, Some(CharsetOption::Named("wgl4".into())));

        let options = parse_ttf_options(&[
            "--chars".into(),
            "chars.txt".into(),
            "--size".into(),
            "8".into(),
            "in.ttf".into(),
        ])
        .unwrap();
        assert_eq!(
            options.charset,
            Some(CharsetOption::File("chars.txt".into()))
        );

        assert!(
            parse_ttf_options(&[
                "--charset".into(),
                "utf8".into(),
                "--size".into(),
                "8".into()
            ])
            .is_err()
        );
    }

    #[test]
    fn parses_and_applies_a_one_bit_glyph_patch() {
        let patch =
            parse_patch("// hand-drawn glyphs\n@400 1 8\n'x' advance=3 top=4\n#.#\n.#.\n#.#\n")
                .unwrap();
        assert_eq!(patch.len(), 1);
        assert_eq!(patch[0].weight, 400);
        assert_eq!(patch[0].scale, 1);
        assert_eq!(patch[0].point_size, Some(8));
        let mut strike = tiny_strike();
        strike.bits = 1;
        strike.glyphs = vec![Glyph {
            c: 'x',
            advance: 2,
            left: 0,
            top: 0,
            width: 1,
            height: 1,
            coverage: vec![255],
        }];
        let patched = apply_patches(std::slice::from_mut(&mut strike), &patch).unwrap();
        assert_eq!(patched, 1);
        let glyph = &strike.glyphs[0];
        assert_eq!(
            (glyph.advance, glyph.top, glyph.width, glyph.height),
            (3, 4, 3, 3)
        );
        assert_eq!(glyph.coverage, vec![255, 0, 255, 0, 255, 0, 255, 0, 255]);
    }

    #[test]
    fn rejects_bad_patch_files() {
        assert!(parse_patch("'x'\n#.\n").is_err(), "no section");
        assert!(parse_patch("@400 1\n'x'\n#.\n##\n").is_ok());
        assert!(
            parse_patch("@400 1\n'x'\n..#\n##\n").is_err(),
            "ragged rows"
        );
        assert!(parse_patch("@400 3\n'x'\n#\n").is_err(), "bad scale");
        assert!(parse_patch("@400 1\n'x' bogus=1\n#\n").is_err());
        let patch = parse_patch("@400 1 8\n'x'\n#\n").unwrap();
        let mut strike = tiny_strike();
        strike.bits = 1;
        strike.point_size = 9;
        assert!(
            apply_patches(&mut [strike], &patch).is_err(),
            "no matching strike"
        );
    }

    #[test]
    fn parses_patch_option_and_quoted_chars() {
        let options = parse_ttf_options(&[
            "--size".into(),
            "8".into(),
            "--patch".into(),
            "font.patch".into(),
            "in.ttf".into(),
        ])
        .unwrap();
        assert_eq!(options.patch.as_deref(), Some("font.patch"));
        assert_eq!(parse_patch_char("'A'").unwrap(), 'A');
        assert_eq!(parse_patch_char("'\\''").unwrap(), '\'');
        assert_eq!(parse_patch_char("'\\\\'").unwrap(), '\\');
        assert_eq!(parse_patch_char("U+00E9").unwrap(), 'é');
        assert!(parse_patch_char("U+110000").is_err());
    }

    #[test]
    fn derives_bold_from_the_patched_regular_strike() {
        let patch =
            parse_patch("@400 1 8\n'x' advance=4 top=0 left=1\n#..\n.#.\n@700 1 8 derive\n")
                .unwrap();
        let mut regular = tiny_strike();
        regular.weight = 400;
        regular.bits = 1;
        regular.glyphs = vec![
            Glyph {
                c: 'x',
                advance: 4,
                left: 1,
                top: 0,
                width: 3,
                height: 2,
                coverage: vec![0; 6],
            },
            Glyph {
                c: 'y',
                advance: 2,
                left: 1,
                top: 0,
                width: 1,
                height: 1,
                coverage: vec![255],
            },
        ];
        let mut bold = regular.clone();
        bold.weight = 700;
        // The unpatched 'y' keeps its rasterized bold shape.
        bold.glyphs[1].advance = 9;
        let mut strikes = [regular, bold];
        let count = apply_patches(&mut strikes, &patch).unwrap();
        assert_eq!(count, 2, "one regular glyph and one derived bold");
        let bold_x = &strikes[1].glyphs[0];
        assert_eq!(
            (
                bold_x.advance,
                bold_x.left,
                bold_x.top,
                bold_x.width,
                bold_x.height
            ),
            (5, 1, 0, 4, 2)
        );
        // `#..` OR shifted one column right is `##..`; `.#.` becomes `.##.`.
        assert_eq!(bold_x.coverage, vec![255, 255, 0, 0, 0, 255, 255, 0]);
        assert_eq!(strikes[1].glyphs[1].advance, 9);
    }

    #[test]
    fn the_classic_patch_file_parses_and_covers_both_weights() {
        let text = include_str!("../../../crates/bevel-fonts/fonts/bevel-classic-sans.patch");
        let sections = parse_patch(text).unwrap();
        assert_eq!(sections.len(), 6);
        assert_eq!(
            (
                sections[0].weight,
                sections[0].scale,
                sections[0].point_size,
                sections[0].derive
            ),
            (400, 1, Some(8), false)
        );
        assert_eq!(
            (
                sections[1].weight,
                sections[1].scale,
                sections[1].point_size,
                sections[1].derive
            ),
            (400, 1, Some(8), false)
        );
        assert_eq!(
            (
                sections[2].weight,
                sections[2].scale,
                sections[2].point_size,
                sections[2].derive
            ),
            (700, 1, Some(8), true)
        );
        assert_eq!((sections[3].weight, sections[3].scale), (700, 1));
        assert_eq!(
            (
                sections[4].weight,
                sections[4].scale,
                sections[4].glyphs.len()
            ),
            (400, 2, 650)
        );
        assert_eq!(
            (
                sections[5].weight,
                sections[5].scale,
                sections[5].glyphs.len()
            ),
            (700, 2, 650)
        );
        assert_eq!(sections[0].glyphs.len(), 229);
        assert!(
            sections[0]
                .glyphs
                .iter()
                .all(|glyph| !glyph.rows.is_empty())
        );
        assert_eq!(sections[1].glyphs.len(), 293);
        assert!(sections[1].glyphs.iter().all(|glyph| glyph.rows.is_empty()));
        assert_eq!(sections[2].glyphs.len(), 17);
        assert_eq!(sections[3].glyphs.len(), 293);
        assert!(sections[3].glyphs.iter().all(|glyph| glyph.rows.is_empty()));
        assert!(sections[4].glyphs.iter().all(|glyph| glyph.rows.is_empty()));
        assert!(sections[5].glyphs.iter().all(|glyph| glyph.rows.is_empty()));
        for c in [
            '0', '8', 'K', 'W', 'S', 'x', 'w', 'é', 'ż', 'Ł', 'Ś', 'Ŵ', 'К', '½', '¼', '¾', '©',
            '®',
        ] {
            assert!(sections[0].glyphs.iter().any(|glyph| glyph.c == c), "{c:?}");
        }
        for c in ['ä', 'ï', 'ñ', 'Ã', 'Ñ'] {
            assert!(sections[2].glyphs.iter().any(|glyph| glyph.c == c), "{c:?}");
        }
        for c in [' ', '\u{a0}'] {
            assert_eq!(
                sections[0]
                    .glyphs
                    .iter()
                    .find(|glyph| glyph.c == c)
                    .unwrap()
                    .advance,
                Some(3)
            );
            assert_eq!(
                sections[4]
                    .glyphs
                    .iter()
                    .find(|glyph| glyph.c == c)
                    .unwrap()
                    .advance,
                Some(6)
            );
        }
    }

    #[test]
    fn a_metric_only_patch_keeps_the_existing_bitmap_and_does_not_derive_bold() {
        let patch =
            parse_patch("@400 1 8\n'x' advance=7 left=-1\n@700 1 8\n'x' advance=8\n").unwrap();
        let mut regular = tiny_strike();
        regular.weight = 400;
        regular.bits = 1;
        regular.glyphs = vec![Glyph {
            c: 'x',
            advance: 4,
            left: 2,
            top: 3,
            width: 2,
            height: 2,
            coverage: vec![255, 0, 0, 255],
        }];
        let mut bold = regular.clone();
        bold.weight = 700;
        let strikes = &mut [regular, bold];
        let count = apply_patches(strikes, &patch).unwrap();
        assert_eq!(count, 2);
        let glyph = &strikes[0].glyphs[0];
        assert_eq!((glyph.advance, glyph.left, glyph.top), (7, -1, 3));
        assert_eq!((glyph.width, glyph.height), (2, 2));
        assert_eq!(glyph.coverage, vec![255, 0, 0, 255]);
        let bold = &strikes[1].glyphs[0];
        assert_eq!((bold.advance, bold.left, bold.top), (8, 2, 3));
        assert_eq!(bold.coverage, vec![255, 0, 0, 255]);
    }

    #[test]
    fn written_version_two_one_bit_fonts_load_in_bevel() {
        let mut strike = tiny_strike();
        strike.bits = 1;
        threshold_one_bit(&mut strike.glyphs[0].coverage);
        let font = bevel::Font::from_bytes(&write_bvf_v2(&[strike])).unwrap();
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
        let (strike, _) = rasterize(
            &regular,
            "tahoma.ttf",
            "Test",
            8,
            400,
            1,
            14.666,
            8,
            HintMode::Normal,
            MetricsMode::Same,
            1.0,
            1.0,
            None,
            false,
        )
        .unwrap();
        assert!(strike.glyphs.len() > 200);
        assert!(strike.height > 5);
        let (bold_strike, _) = rasterize(
            &bold,
            "tahomabd.ttf",
            "Test",
            8,
            700,
            1,
            14.666,
            8,
            HintMode::Normal,
            MetricsMode::Same,
            1.0,
            1.0,
            None,
            false,
        )
        .unwrap();
        assert_eq!(bold_strike.weight, 700);
        let font = bevel::Font::from_bytes(&write_bvf_v2(&[strike, bold_strike])).unwrap();
        assert_eq!(font.strikes().count(), 2);
    }
}
