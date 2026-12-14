//! A minimal uncompressed BMP reader and writer (Win32 `BITMAPFILEHEADER` +
//! `BITMAPINFOHEADER`, 24- or 32-bit `BI_RGB`), implemented in the example so saving and
//! opening documents needs no new dependency.
//!
//! bevel's common file dialogs move file contents as `String`. The example stores the BMP
//! bytes one character per byte (Latin-1) and converts back on read; every byte 0..=255 is a
//! valid scalar value, so the round trip is exact. A real app with a byte-oriented provider
//! would skip this step (see GAPS.md).

use bevel::Color;

use crate::document::Bitmap;

const FILE_HEADER: usize = 14;
const INFO_HEADER: usize = 40;

/// Encodes `image` as a bottom-up 24-bit BMP.
pub fn encode(image: &Bitmap) -> Vec<u8> {
    let row = (image.width as usize * 3).next_multiple_of(4);
    let image_size = row * image.height as usize;
    let file_size = FILE_HEADER + INFO_HEADER + image_size;
    let mut out = Vec::with_capacity(file_size);
    out.extend_from_slice(b"BM");
    out.extend_from_slice(&(file_size as u32).to_le_bytes());
    out.extend_from_slice(&[0, 0, 0, 0]);
    out.extend_from_slice(&((FILE_HEADER + INFO_HEADER) as u32).to_le_bytes());
    out.extend_from_slice(&(INFO_HEADER as u32).to_le_bytes());
    out.extend_from_slice(&image.width.to_le_bytes());
    out.extend_from_slice(&image.height.to_le_bytes());
    out.extend_from_slice(&1u16.to_le_bytes());
    out.extend_from_slice(&24u16.to_le_bytes());
    out.extend_from_slice(&0u32.to_le_bytes());
    out.extend_from_slice(&(image_size as u32).to_le_bytes());
    out.extend_from_slice(&2835u32.to_le_bytes());
    out.extend_from_slice(&2835u32.to_le_bytes());
    out.extend_from_slice(&0u32.to_le_bytes());
    out.extend_from_slice(&0u32.to_le_bytes());
    for y in (0..image.height).rev() {
        let start = out.len();
        for x in 0..image.width {
            let pixel = image.pixel(x, y);
            out.extend_from_slice(&[pixel.b, pixel.g, pixel.r]);
        }
        out.resize(start + row, 0);
    }
    out
}

/// Decodes an uncompressed 24- or 32-bit BMP into RGBA pixels.
pub fn decode(bytes: &[u8]) -> Result<Bitmap, String> {
    if bytes.len() < FILE_HEADER + INFO_HEADER {
        return Err("the file is too short for a BMP header".to_owned());
    }
    if &bytes[0..2] != b"BM" {
        return Err("the file does not start with BM".to_owned());
    }
    let offset = u32::from_le_bytes(bytes[10..14].try_into().unwrap()) as usize;
    let header = u32::from_le_bytes(bytes[14..18].try_into().unwrap()) as usize;
    if header < INFO_HEADER {
        return Err("the bitmap info header is too short".to_owned());
    }
    let width = i32::from_le_bytes(bytes[18..22].try_into().unwrap());
    let height = i32::from_le_bytes(bytes[22..26].try_into().unwrap());
    let planes = u16::from_le_bytes(bytes[26..28].try_into().unwrap());
    let bits = u16::from_le_bytes(bytes[28..30].try_into().unwrap());
    let compression = u32::from_le_bytes(bytes[30..34].try_into().unwrap());
    if planes != 1 {
        return Err("the bitmap has more than one plane".to_owned());
    }
    if compression != 0 {
        return Err("only uncompressed bitmaps are supported".to_owned());
    }
    if !matches!(bits, 24 | 32) {
        return Err(format!("{bits}-bit bitmaps are not supported"));
    }
    if width <= 0 || height == 0 || width > 4096 || height.unsigned_abs() > 4096 {
        return Err("the bitmap has an unsupported size".to_owned());
    }
    let top_down = height < 0;
    let height = height.unsigned_abs() as usize;
    let width = width as usize;
    let bytes_per_pixel = bits as usize / 8;
    let row = (width * bytes_per_pixel).next_multiple_of(4);
    let needed = offset
        .checked_add(row * height)
        .ok_or_else(|| "the bitmap size overflows".to_owned())?;
    if needed > bytes.len() {
        return Err("the pixel data is truncated".to_owned());
    }
    let mut image = Bitmap::new(width as i32, height as i32, Color::rgb(0xffffff));
    for y in 0..height {
        let row_index = if top_down { y } else { height - 1 - y };
        let start = offset + row_index * row;
        for x in 0..width {
            let i = start + x * bytes_per_pixel;
            let (b, g, r) = (bytes[i], bytes[i + 1], bytes[i + 2]);
            let a = if bytes_per_pixel == 4 {
                bytes[i + 3]
            } else {
                255
            };
            image.set_pixel(x as i32, y as i32, Color::new(r, g, b, a));
        }
    }
    Ok(image)
}

/// Packs bytes as a `String` for [`bevel::FileSystem`], one Latin-1 character per byte.
pub fn to_text(bytes: &[u8]) -> String {
    bytes.iter().map(|&byte| char::from(byte)).collect()
}

/// Unpacks a `String` written by [`to_text`].
pub fn from_text(text: &str) -> Vec<u8> {
    text.chars().map(|c| c as u32 as u8).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trip_through_a_24_bit_bmp() {
        let mut image = Bitmap::new(5, 3, Color::rgb(0xffffff));
        image.set_pixel(0, 0, Color::rgb(0x102030));
        image.set_pixel(4, 2, Color::rgb(0xff8000));
        image.set_pixel(2, 1, Color::rgb(0x004080));
        let bytes = encode(&image);
        assert_eq!(&bytes[0..2], b"BM");
        let decayed = decode(&bytes).expect("the file we wrote decodes");
        assert_eq!(decayed, image);
    }

    #[test]
    fn row_padding_and_text_transport_are_exact() {
        // A 3×2 image has one padding byte per row; the transport stores every byte.
        let mut image = Bitmap::new(3, 2, Color::rgb(0x000000));
        image.set_pixel(2, 0, Color::rgb(0xffffff));
        image.set_pixel(0, 1, Color::rgb(0xff0000));
        let bytes = encode(&image);
        assert_eq!(bytes.len(), 14 + 40 + 24, "two padded 12-byte rows");
        assert_eq!(bytes[14 + 40 + 9], 0, "the row is padded");
        let text = to_text(&bytes);
        assert_eq!(from_text(&text), bytes);
        assert_eq!(decode(&from_text(&text)).unwrap(), image);
    }

    #[test]
    fn bad_files_are_rejected() {
        assert!(decode(b"not a bitmap").is_err());
        let mut bytes = encode(&Bitmap::new(2, 2, Color::rgb(0)));
        bytes[28] = 8;
        bytes[29] = 0;
        assert!(decode(&bytes).is_err(), "8-bit bitmaps are not supported");
    }
}
