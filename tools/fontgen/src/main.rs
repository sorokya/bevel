//! Converts fonts into bevel's pre-drawn strike format (`.bvf`, specified in
//! `crates/bevel/src/text/font.rs`).
//!
//! Supported inputs: Windows bitmap fonts (`.fon`: an NE executable holding FNT 2.0/3.0
//! resources), such as Wine's replacements for the classic Windows UI fonts.
//!
//! Usage: `cargo run -p fontgen -- <input.fon> <output.bvf>`

use std::{fs, process};

type Result<T> = std::result::Result<T, String>;

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let [input, output] = args.as_slice() else {
        eprintln!("usage: fontgen <input.fon> <output.bvf>");
        process::exit(2);
    };
    if let Err(error) = run(input, output) {
        eprintln!("error: {error}");
        process::exit(1);
    }
}

fn run(input: &str, output: &str) -> Result<()> {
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
    fs::write(output, write_bvf(&strikes)).map_err(|e| format!("{output}: {e}"))?;
    println!("wrote {output}");
    Ok(())
}

/// One size of a typeface, with 1-bit glyphs.
#[derive(Debug, Clone, PartialEq)]
struct Strike {
    name: String,
    point_size: u16,
    height: u16,
    ascent: u16,
    glyphs: Vec<Glyph>,
}

#[derive(Debug, Clone, PartialEq)]
struct Glyph {
    c: char,
    width: u16,
    /// Rows of pixels, `true` = ink.
    rows: Vec<Vec<bool>>,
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
        let rows = (0..usize::from(height))
            .map(|y| {
                (0..usize::from(width))
                    .map(|x| {
                        let byte = fnt
                            .get(offset + (x / 8) * usize::from(height) + y)
                            .copied()
                            .unwrap_or(0);
                        byte & (0x80 >> (x % 8)) != 0
                    })
                    .collect()
            })
            .collect();
        glyphs.push(Glyph { c, width, rows });
    }
    Ok(Strike {
        name,
        point_size,
        height,
        ascent,
        glyphs,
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

/// Serializes strikes as `.bvf` version 1 with 1-bit glyphs.
fn write_bvf(strikes: &[Strike]) -> Vec<u8> {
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
            for row in &glyph.rows {
                for chunk in row.chunks(8) {
                    let byte = chunk
                        .iter()
                        .enumerate()
                        .fold(0u8, |byte, (i, ink)| byte | (u8::from(*ink) << (7 - i)));
                    data.push(byte);
                }
            }
            out.extend_from_slice(&(glyph.c as u32).to_le_bytes());
            out.extend_from_slice(&glyph.width.to_le_bytes()); // advance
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cp1252_maps_the_windows_range() {
        assert_eq!(cp1252(b'A'), Some('A'));
        assert_eq!(cp1252(0x80), Some('€'));
        assert_eq!(cp1252(0x81), None);
        assert_eq!(cp1252(0xe9), Some('é'));
    }

    #[test]
    fn written_fonts_load_in_bevel() {
        let strike = Strike {
            name: "Test".into(),
            point_size: 8,
            height: 2,
            ascent: 2,
            glyphs: vec![Glyph {
                c: 'x',
                width: 9,
                rows: vec![vec![true; 9], vec![false; 9]],
            }],
        };
        let font = bevel::Font::from_bytes(&write_bvf(&[strike])).unwrap();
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
            glyph.rows[0],
            [true, true, true, true, true, true, true, true, false]
        );
        assert_eq!(
            glyph.rows[1],
            [false, false, false, false, false, false, false, false, true]
        );
    }
}
