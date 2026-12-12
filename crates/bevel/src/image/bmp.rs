//! A BMP decoder: 1, 4, 8, 16, 24 and 32 bits per pixel, uncompressed, RLE4, RLE8 and bit
//! fields, with every header version Windows writes (`BITMAPCOREHEADER` to
//! `BITMAPV5HEADER`), bottom-up or top-down.

/// The largest width or height accepted, so a corrupt header can't ask for gigabytes.
const MAX_SIDE: u32 = 16384;

const BI_RGB: u32 = 0;
const BI_RLE8: u32 = 1;
const BI_RLE4: u32 = 2;
const BI_BITFIELDS: u32 = 3;
const BI_ALPHABITFIELDS: u32 = 6;

/// Decodes a `.bmp` file into top-down RGBA rows.
pub(crate) fn decode(bytes: &[u8]) -> Result<(u32, u32, Vec<u8>), String> {
    let r = Reader(bytes);
    if r.bytes(0, 2)? != b"BM" {
        return Err("not a BMP file".into());
    }
    let data_offset = r.u32(10)? as usize;
    let header = 14;
    let header_size = r.u32(header)? as usize;
    let core = header_size == 12;
    let (width, height, bpp, compression);
    if core {
        width = i32::from(r.u16(header + 4)?);
        height = i32::from(r.u16(header + 6)?);
        bpp = r.u16(header + 10)?;
        compression = BI_RGB;
    } else if header_size >= 40 {
        width = r.i32(header + 4)?;
        height = r.i32(header + 8)?;
        bpp = r.u16(header + 14)?;
        compression = r.u32(header + 16)?;
    } else {
        return Err(format!("unsupported BMP header of {header_size} bytes"));
    }
    let top_down = height < 0;
    let (width, height) = (width.unsigned_abs(), height.unsigned_abs());
    if width == 0 || height == 0 || width > MAX_SIDE || height > MAX_SIDE {
        return Err(format!("unsupported BMP size {width}×{height}"));
    }

    // Bit fields: inside the header from version 2 on, else three masks right after it.
    let mut masks = None;
    if matches!(compression, BI_BITFIELDS | BI_ALPHABITFIELDS) {
        let at = header + 40;
        let alpha = if header_size >= 56 || compression == BI_ALPHABITFIELDS {
            r.u32(at + 12)?
        } else {
            0
        };
        masks = Some([r.u32(at)?, r.u32(at + 4)?, r.u32(at + 8)?, alpha]);
    }

    // The palette follows the header (and the three masks of a 40-byte header).
    let mut palette = Vec::new();
    if bpp <= 8 {
        let entry = if core { 3 } else { 4 };
        let used = if core {
            0
        } else {
            r.u32(header + 32)? as usize
        };
        let count = if used == 0 || used > 256 {
            1 << bpp
        } else {
            used
        };
        let start = header + header_size;
        for i in 0..count {
            let at = start + i * entry;
            // Short palettes happen; missing entries are black.
            match r.bytes(at, 3) {
                Ok(bgr) => palette.push([bgr[2], bgr[1], bgr[0], 0xff]),
                Err(_) => palette.push([0, 0, 0, 0xff]),
            }
        }
    }

    let (w, h) = (width as usize, height as usize);
    let mut out = vec![0u8; w * h * 4];
    let pixels = bytes
        .get(data_offset..)
        .ok_or("the BMP pixel data is missing")?;
    // Rows as stored: row 0 is the bottom one unless the image is top-down.
    let row_index = |stored: usize| if top_down { stored } else { h - 1 - stored };

    match compression {
        BI_RLE8 | BI_RLE4 => {
            if !matches!((compression, bpp), (BI_RLE8, 8) | (BI_RLE4, 4)) {
                return Err("bad RLE BMP".into());
            }
            rle(pixels, compression == BI_RLE4, w, h, |x, y, index| {
                let color = palette
                    .get(index as usize)
                    .copied()
                    .unwrap_or([0, 0, 0, 0xff]);
                let at = (row_index(y) * w + x) * 4;
                out[at..at + 4].copy_from_slice(&color);
            })?;
        }
        BI_RGB | BI_BITFIELDS | BI_ALPHABITFIELDS => {
            let stride = (w * usize::from(bpp)).div_ceil(32) * 4;
            if pixels.len() < stride * (h - 1) + (w * usize::from(bpp)).div_ceil(8) {
                return Err("the BMP pixel data is cut short".into());
            }
            let masks = masks.unwrap_or(match bpp {
                16 => [0x7c00, 0x03e0, 0x001f, 0],
                _ => [0x00ff_0000, 0x0000_ff00, 0x0000_00ff, 0],
            });
            let fields = masks.map(Field::new);
            // BI_RGB 32-bit files keep the fourth byte unused, but some tools put alpha in
            // it: use it only if any pixel has a nonzero value.
            let guess_alpha = bpp == 32 && compression == BI_RGB;
            let mut any_alpha = false;
            for stored in 0..h {
                let row = &pixels[stored * stride..];
                let y = row_index(stored);
                for x in 0..w {
                    let color = match bpp {
                        1 | 4 | 8 => {
                            let bits = usize::from(bpp);
                            let bit = x * bits;
                            let byte = row[bit / 8];
                            let shift = 8 - bits - bit % 8;
                            let index = (byte >> shift) & ((1u16 << bits) - 1) as u8;
                            palette
                                .get(index as usize)
                                .copied()
                                .unwrap_or([0, 0, 0, 0xff])
                        }
                        16 | 32 => {
                            let value = if bpp == 16 {
                                u32::from(u16::from_le_bytes([row[x * 2], row[x * 2 + 1]]))
                            } else {
                                u32::from_le_bytes(row[x * 4..x * 4 + 4].try_into().unwrap())
                            };
                            let alpha = if guess_alpha {
                                let a = (value >> 24) as u8;
                                any_alpha |= a != 0;
                                a
                            } else if fields[3].mask == 0 {
                                0xff
                            } else {
                                fields[3].get(value)
                            };
                            [
                                fields[0].get(value),
                                fields[1].get(value),
                                fields[2].get(value),
                                alpha,
                            ]
                        }
                        24 => [row[x * 3 + 2], row[x * 3 + 1], row[x * 3], 0xff],
                        _ => return Err(format!("unsupported BMP depth of {bpp} bits")),
                    };
                    let at = (y * w + x) * 4;
                    out[at..at + 4].copy_from_slice(&color);
                }
            }
            if guess_alpha && !any_alpha {
                for pixel in out.as_chunks_mut::<4>().0 {
                    pixel[3] = 0xff;
                }
            }
        }
        _ => return Err(format!("unsupported BMP compression {compression}")),
    }
    Ok((width, height, out))
}

/// Runs an RLE4 or RLE8 stream, calling `put(x, stored_row, palette_index)` for each pixel.
/// Pixels the stream skips stay transparent.
fn rle(
    data: &[u8],
    four: bool,
    w: usize,
    h: usize,
    mut put: impl FnMut(usize, usize, u8),
) -> Result<(), String> {
    let (mut x, mut y, mut i) = (0usize, 0usize, 0usize);
    let next = |i: &mut usize| -> Result<u8, String> {
        let b = *data.get(*i).ok_or("the RLE data is cut short")?;
        *i += 1;
        Ok(b)
    };
    let mut emit = |x: &mut usize, y: usize, index: u8| {
        if *x < w && y < h {
            put(*x, y, index);
        }
        *x += 1;
    };
    while y < h {
        let count = next(&mut i)?;
        let value = next(&mut i)?;
        if count > 0 {
            // An encoded run: `count` pixels of one index, or of two alternating nibbles.
            for n in 0..count {
                let index = if four {
                    if n % 2 == 0 { value >> 4 } else { value & 0xf }
                } else {
                    value
                };
                emit(&mut x, y, index);
            }
            continue;
        }
        match value {
            0 => {
                x = 0;
                y += 1;
            }
            1 => break,
            2 => {
                x += usize::from(next(&mut i)?);
                y += usize::from(next(&mut i)?);
            }
            literal => {
                // Absolute mode: `literal` indices, padded to a whole 16-bit word.
                let literal = usize::from(literal);
                let bytes = if four { literal.div_ceil(2) } else { literal };
                for n in 0..literal {
                    let index = if four {
                        let b = *data.get(i + n / 2).ok_or("the RLE data is cut short")?;
                        if n % 2 == 0 { b >> 4 } else { b & 0xf }
                    } else {
                        *data.get(i + n).ok_or("the RLE data is cut short")?
                    };
                    emit(&mut x, y, index);
                }
                i += bytes + bytes % 2;
            }
        }
    }
    Ok(())
}

/// One color channel of a bit-field pixel.
#[derive(Clone, Copy)]
struct Field {
    mask: u32,
    shift: u32,
    bits: u32,
}

impl Field {
    fn new(mask: u32) -> Self {
        if mask == 0 {
            return Self {
                mask,
                shift: 0,
                bits: 0,
            };
        }
        let shift = mask.trailing_zeros();
        let bits = (mask >> shift).trailing_ones().min(8);
        Self { mask, shift, bits }
    }

    /// The channel scaled to 8 bits (5-bit 31 becomes 255).
    fn get(self, value: u32) -> u8 {
        if self.bits == 0 {
            return 0;
        }
        let full = (value & self.mask) >> self.shift;
        let v = full >> ((self.mask >> self.shift).trailing_ones() - self.bits);
        let max = (1u32 << self.bits) - 1;
        ((v * 255 + max / 2) / max) as u8
    }
}

struct Reader<'a>(&'a [u8]);

impl Reader<'_> {
    fn bytes(&self, at: usize, len: usize) -> Result<&[u8], String> {
        self.0
            .get(at..at + len)
            .ok_or_else(|| "the BMP file is cut short".to_string())
    }

    fn u16(&self, at: usize) -> Result<u16, String> {
        Ok(u16::from_le_bytes(self.bytes(at, 2)?.try_into().unwrap()))
    }

    fn u32(&self, at: usize) -> Result<u32, String> {
        Ok(u32::from_le_bytes(self.bytes(at, 4)?.try_into().unwrap()))
    }

    fn i32(&self, at: usize) -> Result<i32, String> {
        Ok(self.u32(at)? as i32)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Builds a BMP with a 40-byte header.
    fn bmp(
        width: i32,
        height: i32,
        bpp: u16,
        compression: u32,
        palette: &[[u8; 4]],
        data: &[u8],
    ) -> Vec<u8> {
        let offset = 14 + 40 + palette.len() * 4;
        let mut f = Vec::new();
        f.extend_from_slice(b"BM");
        f.extend_from_slice(&((offset + data.len()) as u32).to_le_bytes());
        f.extend_from_slice(&[0; 4]);
        f.extend_from_slice(&(offset as u32).to_le_bytes());
        f.extend_from_slice(&40u32.to_le_bytes());
        f.extend_from_slice(&width.to_le_bytes());
        f.extend_from_slice(&height.to_le_bytes());
        f.extend_from_slice(&1u16.to_le_bytes());
        f.extend_from_slice(&bpp.to_le_bytes());
        f.extend_from_slice(&compression.to_le_bytes());
        f.extend_from_slice(&(data.len() as u32).to_le_bytes());
        f.extend_from_slice(&[0; 8]);
        f.extend_from_slice(&(palette.len() as u32).to_le_bytes());
        f.extend_from_slice(&[0; 4]);
        for entry in palette {
            f.extend_from_slice(entry);
        }
        f.extend_from_slice(data);
        f
    }

    fn pixel(rgba: &[u8], width: u32, x: u32, y: u32) -> [u8; 4] {
        let at = ((y * width + x) * 4) as usize;
        rgba[at..at + 4].try_into().unwrap()
    }

    const RED: [u8; 4] = [0, 0, 0xff, 0];
    const BLUE: [u8; 4] = [0xff, 0, 0, 0];

    #[test]
    fn twenty_four_bits_bottom_up_with_padding() {
        // 2×2: bottom row red, white; top row blue, black. Rows padded to 8 bytes.
        let data = [
            0, 0, 255, 255, 255, 255, 0, 0, //
            255, 0, 0, 0, 0, 0, 0, 0,
        ];
        let (w, h, rgba) = decode(&bmp(2, 2, 24, BI_RGB, &[], &data)).unwrap();
        assert_eq!((w, h), (2, 2));
        assert_eq!(pixel(&rgba, w, 0, 0), [0, 0, 255, 255], "top-left is blue");
        assert_eq!(pixel(&rgba, w, 1, 0), [0, 0, 0, 255]);
        assert_eq!(
            pixel(&rgba, w, 0, 1),
            [255, 0, 0, 255],
            "bottom-left is red"
        );
        assert_eq!(pixel(&rgba, w, 1, 1), [255, 255, 255, 255]);
    }

    #[test]
    fn top_down_one_and_four_bits() {
        let (w, _, rgba) = decode(&bmp(
            9,
            -1,
            1,
            BI_RGB,
            &[RED, BLUE],
            &[0b0101_0101, 0b1000_0000, 0, 0],
        ))
        .unwrap();
        let row: Vec<_> = (0..9).map(|x| pixel(&rgba, w, x, 0)[0]).collect();
        assert_eq!(row, [255, 0, 255, 0, 255, 0, 255, 0, 0]);
        let (w, _, rgba) =
            decode(&bmp(3, -1, 4, BI_RGB, &[RED, BLUE], &[0x01, 0x10, 0, 0])).unwrap();
        let row: Vec<_> = (0..3).map(|x| pixel(&rgba, w, x, 0)[2]).collect();
        assert_eq!(row, [0, 255, 255]);
    }

    #[test]
    fn rle8_runs_literals_and_deltas() {
        // Row 0 (bottom): 3×index 1, then literal [0, 1, 0]; row 1: delta to x 2, end.
        let data = [3, 1, 0, 3, 0, 1, 0, 0, 0, 0, 0, 2, 2, 0, 1, 1, 0, 1];
        let (w, h, rgba) = decode(&bmp(6, 2, 8, BI_RLE8, &[RED, BLUE], &data)).unwrap();
        let bottom: Vec<_> = (0..6).map(|x| pixel(&rgba, w, x, h - 1)[2]).collect();
        assert_eq!(bottom, [255, 255, 255, 0, 255, 0]);
        assert_eq!(
            pixel(&rgba, w, 0, 0)[3],
            0,
            "skipped pixels are transparent"
        );
        assert_eq!(pixel(&rgba, w, 2, 0)[2], 255);
    }

    #[test]
    fn rle4_alternates_nibbles() {
        let data = [5, 0x10, 0, 1];
        let (w, _, rgba) = decode(&bmp(5, 1, 4, BI_RLE4, &[RED, BLUE], &data)).unwrap();
        let row: Vec<_> = (0..5).map(|x| pixel(&rgba, w, x, 0)[2]).collect();
        assert_eq!(row, [255, 0, 255, 0, 255]);
    }

    #[test]
    fn sixteen_bits_and_bitfields() {
        // 555: pure red is 0x7c00.
        let (w, _, rgba) = decode(&bmp(1, 1, 16, BI_RGB, &[], &[0x00, 0x7c, 0, 0])).unwrap();
        assert_eq!(pixel(&rgba, w, 0, 0), [255, 0, 0, 255]);
        // 565 bit fields after a 40-byte header: green 0x07e0.
        let masks: Vec<u8> = [0xf800u32, 0x07e0, 0x001f]
            .iter()
            .flat_map(|m| m.to_le_bytes())
            .collect();
        let mut file = bmp(1, 1, 16, BI_BITFIELDS, &[], &[]);
        let offset = file.len() + 12;
        file[10..14].copy_from_slice(&(offset as u32).to_le_bytes());
        file.extend_from_slice(&masks);
        file.extend_from_slice(&[0xe0, 0x07, 0, 0]);
        let (w, _, rgba) = decode(&file).unwrap();
        assert_eq!(pixel(&rgba, w, 0, 0), [0, 255, 0, 255]);
    }

    #[test]
    fn thirty_two_bits_alpha_only_when_present() {
        let (w, _, rgba) = decode(&bmp(1, 1, 32, BI_RGB, &[], &[1, 2, 3, 0])).unwrap();
        assert_eq!(
            pixel(&rgba, w, 0, 0),
            [3, 2, 1, 255],
            "a zero fourth byte is unused"
        );
        let (w, _, rgba) = decode(&bmp(1, 1, 32, BI_RGB, &[], &[1, 2, 3, 128])).unwrap();
        assert_eq!(pixel(&rgba, w, 0, 0), [3, 2, 1, 128]);
    }

    #[test]
    fn rejects_garbage() {
        assert!(decode(b"PK\x03\x04").is_err());
        assert!(decode(&bmp(100_000, 1, 24, BI_RGB, &[], &[])).is_err());
        assert!(
            decode(&bmp(4, 4, 24, BI_RGB, &[], &[0; 8])).is_err(),
            "cut short"
        );
    }
}
