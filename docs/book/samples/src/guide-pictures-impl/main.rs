//! Renders the README and guide pictures offscreen from the sample apps and writes
//! deterministic palette PNGs. Run with `cargo xtask guide-pictures [--check]`.

#[allow(dead_code)]
#[path = "../bin/background.rs"]
mod background;
#[allow(dead_code)]
#[path = "../bin/canvas.rs"]
mod canvas;
#[allow(dead_code)]
#[path = "../bin/close_confirm.rs"]
mod close_confirm;
#[allow(dead_code)]
#[path = "../bin/dialogs.rs"]
mod dialogs;
#[allow(dead_code)]
#[path = "../bin/docking.rs"]
mod docking;
#[allow(dead_code)]
#[path = "../bin/drag_drop.rs"]
mod drag_drop;
#[allow(dead_code)]
#[path = "../bin/grid_property.rs"]
mod grid_property;
#[allow(dead_code)]
#[path = "../bin/keyboard.rs"]
mod keyboard;
#[allow(dead_code)]
#[path = "../bin/layout.rs"]
mod layout;
#[allow(dead_code)]
#[path = "../bin/list_tree.rs"]
mod list_tree;
#[allow(dead_code)]
#[path = "../bin/menus_toolbar.rs"]
mod menus_toolbar;
#[allow(dead_code)]
#[path = "../bin/pick_list.rs"]
mod pick_list;
#[allow(dead_code)]
#[path = "../bin/reading_list.rs"]
mod reading_list;
#[allow(dead_code)]
#[path = "../bin/themes.rs"]
mod themes;
#[allow(dead_code)]
#[path = "../bin/translation.rs"]
mod translation;
#[allow(dead_code)]
#[path = "../bin/viewport.rs"]
mod viewport;
#[allow(dead_code)]
#[path = "../bin/widgets_buttons.rs"]
mod widgets_buttons;
#[allow(dead_code)]
#[path = "../bin/widgets_choices.rs"]
mod widgets_choices;
#[allow(dead_code)]
#[path = "../bin/widgets_dates.rs"]
mod widgets_dates;
#[allow(dead_code)]
#[path = "../bin/widgets_tabs.rs"]
mod widgets_tabs;
#[allow(dead_code)]
#[path = "../bin/widgets_text.rs"]
mod widgets_text;

use std::collections::HashMap;
use std::io::{Read as _, Write as _};
use std::path::{Path, PathBuf};

use bevel::testing::{Harness, Screenshot};
use bevel::{Application, Button, Point};

/// The hello example's app, kept here so the README picture shows the real program.
mod hello_picture {
    use bevel::{Application, Button, Handle, Label, Ui};

    #[derive(Clone)]
    pub enum Msg {
        Increment,
    }

    pub struct App {
        pub count: i32,
        pub label: Handle<Label>,
    }

    impl Application for App {
        type Message = Msg;

        fn init(ui: &mut Ui<Msg>) -> Self {
            let mut form = ui.form().caption("Hello").size(300, 200);
            let label = form.add(Label::new("0").bounds(10, 10, 100, 20));
            form.add(
                Button::new("&Increment")
                    .bounds(10, 40, 75, 23)
                    .on_click(Msg::Increment),
            );
            App { count: 0, label }
        }

        fn update(&mut self, message: Msg, ui: &mut Ui<Msg>) {
            match message {
                Msg::Increment => {
                    self.count += 1;
                    ui[self.label].set_caption(self.count.to_string());
                }
            }
        }
    }
}

const SCALE: u32 = 1;

type Picture = (&'static str, fn() -> Screenshot);

pub fn run() {
    let mut args = std::env::args().skip(1);
    let mut check = false;
    let mut out = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../src/images");
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--check" => check = true,
            "--out" => out = args.next().expect("--out needs a directory").into(),
            other => {
                eprintln!("unknown argument: {other}");
                std::process::exit(2);
            }
        }
    }
    if let Err(error) = run_pictures(&out, check) {
        eprintln!("guide-pictures: {error}");
        std::process::exit(1);
    }
}

fn run_pictures(out: &Path, check: bool) -> Result<(), String> {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../..");
    let stale_readme = sync_readmes(&root, check)?;
    let pictures: Vec<Picture> = vec![
        ("hello.png", hello),
        ("reading-list.png", reading_list),
        ("close-confirm.png", close_confirm),
        ("layout.png", layout),
        ("widgets-text.png", widgets_text),
        ("widgets-buttons.png", widgets_buttons),
        ("widgets-choices.png", widgets_choices),
        ("widgets-tabs.png", widgets_tabs),
        ("widgets-dates.png", widgets_dates),
        ("menus-toolbar.png", menus_toolbar),
        ("menus-context.png", menus_context),
        ("dialogs.png", dialogs),
        ("lists.png", lists),
        ("lists-context.png", lists_context),
        ("grid.png", grid),
        ("picker.png", picker),
        ("docking.png", docking),
        ("canvas.png", canvas),
        ("viewport.png", viewport),
        ("keyboard.png", keyboard),
        ("drag-drop.png", drag_drop),
        ("background.png", background_work),
        ("translation.png", translation),
        ("theme-classic.png", theme_classic),
        ("theme-xp.png", theme_xp),
        ("theme-vista.png", theme_vista),
        ("hidpi-1x.png", hidpi_1x),
        ("hidpi-2x.png", hidpi_2x),
    ];
    if check {
        let mut stale = usize::from(stale_readme);
        for (name, render) in &pictures {
            let path = out.join(name);
            let image = render();
            let fresh = encode_png(&image).map_err(|error| format!("{name}: {error}"))?;
            match std::fs::read(&path) {
                Ok(expected) if expected == fresh || picture_matches(&expected, &image) => {}
                Ok(_) => {
                    println!("out of date: docs/book/src/images/{name}");
                    stale += 1;
                }
                Err(_) => {
                    println!("missing: docs/book/src/images/{name}");
                    stale += 1;
                }
            }
        }
        if stale > 0 {
            return Err(format!(
                "{stale} item(s) out of date; run `cargo xtask guide-pictures`"
            ));
        }
        println!("{} pictures are up to date", pictures.len());
        return Ok(());
    }
    std::fs::create_dir_all(out).map_err(|error| format!("{}: {error}", out.display()))?;
    for (name, render) in &pictures {
        let image = render();
        let bytes = encode_png(&image).map_err(|error| format!("{name}: {error}"))?;
        let path = out.join(name);
        std::fs::write(&path, bytes).map_err(|error| format!("{}: {error}", path.display()))?;
        println!(
            "wrote {} ({}×{})",
            path.display(),
            image.width,
            image.height
        );
    }
    Ok(())
}

fn harness<A: Application>(width: u32, height: u32) -> Harness<A> {
    Harness::scaled(width, height, SCALE).expect("a GPU adapter")
}

/// Double each logical pixel into a 2×2 block so the 1× Classic-style rendering stays
/// crisp on a HiDPI display when the HTML shows the image at half this width.
fn doubled(image: Screenshot) -> Screenshot {
    let mut pixels = Vec::with_capacity(image.pixels.len() * 4);
    for y in 0..image.height {
        for _ in 0..2 {
            for x in 0..image.width {
                let at = ((y * image.width + x) * 4) as usize;
                let pixel = &image.pixels[at..at + 4];
                pixels.extend_from_slice(pixel);
                pixels.extend_from_slice(pixel);
            }
        }
    }
    Screenshot {
        width: image.width * 2,
        height: image.height * 2,
        pixels,
    }
}

fn window(image: &Screenshot) -> Screenshot {
    doubled(crop_window(image))
}

/// Crop to the drawn window (and any dialog) on the plain desktop.
fn crop_window(image: &Screenshot) -> Screenshot {
    let background = image.pixel(0, 0);
    let mut min_x = image.width;
    let mut min_y = image.height;
    let mut max_x = 0;
    let mut max_y = 0;
    for y in 0..image.height {
        for x in 0..image.width {
            if image.pixel(x, y) != background {
                min_x = min_x.min(x);
                min_y = min_y.min(y);
                max_x = max_x.max(x);
                max_y = max_y.max(y);
            }
        }
    }
    if min_x > max_x {
        return image.clone();
    }
    let width = max_x - min_x + 1;
    let height = max_y - min_y + 1;
    let mut pixels = Vec::with_capacity((width * height * 4) as usize);
    for y in min_y..=max_y {
        let start = ((y * image.width + min_x) * 4) as usize;
        pixels.extend_from_slice(&image.pixels[start..start + (width * 4) as usize]);
    }
    Screenshot {
        width,
        height,
        pixels,
    }
}

/// Crop to a form's outer rectangle in logical desktop coordinates.
fn crop_rect(image: &Screenshot, rect: bevel::Rect, scale: u32) -> Screenshot {
    let x0 = (rect.x.max(0) as u32 * scale).min(image.width);
    let y0 = (rect.y.max(0) as u32 * scale).min(image.height);
    let x1 = (((rect.x + rect.width).max(0) as u32) * scale).min(image.width);
    let y1 = (((rect.y + rect.height).max(0) as u32) * scale).min(image.height);
    let width = x1.saturating_sub(x0).max(1);
    let height = y1.saturating_sub(y0).max(1);
    let mut pixels = Vec::with_capacity((width * height * 4) as usize);
    for y in y0..y0 + height {
        let start = ((y * image.width + x0) * 4) as usize;
        pixels.extend_from_slice(&image.pixels[start..start + (width * 4) as usize]);
    }
    Screenshot {
        width,
        height,
        pixels,
    }
}

fn hello() -> Screenshot {
    let mut harness = harness::<hello_picture::App>(340, 240);
    let button = harness
        .find::<Button<hello_picture::Msg>>("Increment")
        .expect("the Increment button");
    harness.click_widget(button);
    harness.click_widget(button);
    window(&harness.render())
}

fn reading_list() -> Screenshot {
    let mut harness = harness::<reading_list::App>(620, 440);
    window(&harness.render())
}

fn close_confirm() -> Screenshot {
    let mut harness = harness::<close_confirm::App>(620, 420);
    harness.send(close_confirm::Msg::Changed);
    harness.send(close_confirm::Msg::CloseRequested);
    window(&harness.render())
}

fn layout() -> Screenshot {
    let mut harness = harness::<layout::App>(720, 480);
    window(&harness.render())
}

fn widgets_text() -> Screenshot {
    let mut harness = harness::<widgets_text::App>(500, 380);
    window(&harness.render())
}

fn widgets_buttons() -> Screenshot {
    let mut harness = harness::<widgets_buttons::App>(460, 320);
    window(&harness.render())
}

fn widgets_choices() -> Screenshot {
    let mut harness = harness::<widgets_choices::App>(520, 380);
    window(&harness.render())
}

fn widgets_tabs() -> Screenshot {
    let mut harness = harness::<widgets_tabs::App>(460, 320);
    window(&harness.render())
}

fn widgets_dates() -> Screenshot {
    let mut harness = harness::<widgets_dates::App>(480, 360);
    window(&harness.render())
}

fn menus_toolbar() -> Screenshot {
    let mut harness = harness::<menus_toolbar::App>(660, 440);
    window(&harness.render())
}

fn menus_context() -> Screenshot {
    let mut harness = harness::<menus_toolbar::App>(660, 440);
    harness.send(menus_toolbar::Msg::ContextMenu(Point::new(120, 120)));
    window(&harness.render())
}

fn dialogs() -> Screenshot {
    let mut harness = harness::<dialogs::App>(520, 340);
    harness.send(dialogs::Msg::OpenOptions);
    let form = harness.app().dialog.expect("the options dialog");
    let rect = harness.form_rect(form).expect("the dialog rect");
    doubled(crop_rect(&harness.render(), rect, SCALE))
}

fn lists() -> Screenshot {
    let mut harness = harness::<list_tree::App>(780, 500);
    window(&harness.render())
}

fn lists_context() -> Screenshot {
    let mut harness = harness::<list_tree::App>(780, 500);
    harness.send(list_tree::Msg::ContextMenu(2, Point::new(120, 46)));
    window(&harness.render())
}

fn grid() -> Screenshot {
    let mut harness = harness::<grid_property::App>(740, 400);
    window(&harness.render())
}

fn picker() -> Screenshot {
    let mut harness = harness::<pick_list::App>(440, 260);
    harness.send(pick_list::Msg::Open);
    window(&harness.render())
}

fn docking() -> Screenshot {
    let mut harness = harness::<docking::App>(840, 560);
    window(&harness.render())
}

fn canvas() -> Screenshot {
    let mut harness = harness::<canvas::App>(540, 360);
    window(&harness.render())
}

fn viewport() -> Screenshot {
    let mut harness = harness::<viewport::App>(480, 360);
    window(&harness.render())
}

fn keyboard() -> Screenshot {
    let mut harness = harness::<keyboard::App>(500, 320);
    harness.send(keyboard::Msg::Clear);
    window(&harness.render())
}

fn drag_drop() -> Screenshot {
    let mut harness = harness::<drag_drop::App>(640, 380);
    window(&harness.render())
}

fn background_work() -> Screenshot {
    let mut harness = harness::<background::App>(460, 220);
    window(&harness.render())
}

fn translation() -> Screenshot {
    let mut harness = harness::<translation::App>(500, 360);
    window(&harness.render())
}

fn hidpi_1x() -> Screenshot {
    let mut harness = Harness::<widgets_text::App>::scaled(520, 380, 1).expect("a GPU adapter");
    doubled(crop_window(&harness.render()))
}

fn hidpi_2x() -> Screenshot {
    let mut harness = Harness::<widgets_text::App>::scaled(520, 380, 2).expect("a GPU adapter");
    crop_window(&harness.render())
}

fn theme_classic() -> Screenshot {
    let mut harness = harness::<themes::App>(520, 340);
    window(&harness.render())
}

fn theme_xp() -> Screenshot {
    let mut harness = harness::<themes::App>(520, 340);
    harness.send(themes::Msg::Theme(themes::ThemeChoice::Xp));
    window(&harness.render())
}

fn theme_vista() -> Screenshot {
    let mut harness = harness::<themes::App>(520, 340);
    harness.send(themes::Msg::Theme(themes::ThemeChoice::Vista));
    window(&harness.render())
}

/// Replaces the first fenced Rust block in both READMEs with the hello example's text.
fn sync_readmes(root: &Path, check: bool) -> Result<bool, String> {
    let hello = std::fs::read_to_string(root.join("examples/hello/src/main.rs"))
        .map_err(|error| format!("examples/hello/src/main.rs: {error}"))?;
    let mut stale = false;
    for relative in ["README.md", "crates/bevel/README.md"] {
        let path = root.join(relative);
        let text = std::fs::read_to_string(&path)
            .map_err(|error| format!("{}: {error}", path.display()))?;
        let Some(open) = text.find("```rust\n") else {
            return Err(format!("{relative}: no Rust code block"));
        };
        let content_start = open + "```rust\n".len();
        let Some(close) = text[content_start..].find("```") else {
            return Err(format!("{relative}: unterminated Rust code block"));
        };
        let content_end = content_start + close;
        let updated = format!(
            "{}{}{}",
            &text[..content_start],
            hello,
            &text[content_end..]
        );
        if updated != text {
            stale = true;
            if check {
                println!("out of date: {relative}");
            } else {
                std::fs::write(&path, updated)
                    .map_err(|error| format!("{}: {error}", path.display()))?;
                println!("updated {relative} from examples/hello/src/main.rs");
            }
        }
    }
    Ok(stale)
}

/// Compares a committed palette PNG with a fresh screenshot. Snapshot tests allow ±2 per
/// channel for GPU gradient differences; palette quantization can turn a small gradient
/// difference into a slightly larger color shift, so pictures use a 16-level tolerance.
fn picture_matches(png: &[u8], image: &Screenshot) -> bool {
    let Some((width, height, palette, rows)) = decode_palette_png(png) else {
        return false;
    };
    if width != image.width || height != image.height {
        return false;
    }
    let row_len = width as usize;
    for y in 0..height as usize {
        let row = &rows[y * (row_len + 1)..(y + 1) * (row_len + 1)];
        if row[0] != 0 {
            return false;
        }
        for x in 0..row_len {
            let Some(color) = palette.get(usize::from(row[x + 1])) else {
                return false;
            };
            let at = (y * row_len + x) * 4;
            let pixel = &image.pixels[at..at + 4];
            const TOLERANCE: u8 = 16;
            for channel in 0..3 {
                if pixel[channel].abs_diff(color[channel]) > TOLERANCE {
                    return false;
                }
            }
        }
    }
    true
}

type PalettePng = (u32, u32, Vec<[u8; 3]>, Vec<u8>);

fn decode_palette_png(png: &[u8]) -> Option<PalettePng> {
    if png.len() < 8 || &png[..8] != b"\x89PNG\r\n\x1a\n" {
        return None;
    }
    let mut at = 8;
    let mut width = 0;
    let mut height = 0;
    let mut palette = Vec::new();
    let mut compressed = Vec::new();
    while at + 12 <= png.len() {
        let length = u32::from_be_bytes(png[at..at + 4].try_into().ok()?) as usize;
        let kind = &png[at + 4..at + 8];
        let data = png.get(at + 8..at + 8 + length)?;
        at += 12 + length;
        match kind {
            b"IHDR" if data.len() >= 10 => {
                if data[8] != 8 || data[9] != 3 {
                    return None;
                }
                width = u32::from_be_bytes(data[0..4].try_into().ok()?);
                height = u32::from_be_bytes(data[4..8].try_into().ok()?);
            }
            b"PLTE" => palette = data.as_chunks::<3>().0.to_vec(),
            b"IDAT" => compressed.extend_from_slice(data),
            b"IEND" => break,
            _ => {}
        }
    }
    if width == 0 || height == 0 || palette.is_empty() {
        return None;
    }
    let mut rows = Vec::new();
    flate2::read::ZlibDecoder::new(compressed.as_slice())
        .read_to_end(&mut rows)
        .ok()?;
    if rows.len() != (width as usize + 1) * height as usize {
        return None;
    }
    Some((width, height, palette, rows))
}

// Palette PNG encoding, deterministic for the same pixels.
fn encode_png(image: &Screenshot) -> Result<Vec<u8>, String> {
    let (palette, indices) = palette(image);
    let mut out = Vec::new();
    out.extend_from_slice(&[137, 80, 78, 71, 13, 10, 26, 10]);

    let mut ihdr = Vec::new();
    ihdr.extend_from_slice(&image.width.to_be_bytes());
    ihdr.extend_from_slice(&image.height.to_be_bytes());
    ihdr.push(8); // bit depth
    ihdr.push(3); // indexed color
    ihdr.push(0); // compression
    ihdr.push(0); // filter
    ihdr.push(0); // interlace
    write_chunk(&mut out, b"IHDR", &ihdr);

    let mut plte = Vec::with_capacity(palette.len() * 3);
    for color in &palette {
        plte.extend_from_slice(color);
    }
    write_chunk(&mut out, b"PLTE", &plte);

    let mut raw = Vec::with_capacity((image.width as usize + 1) * image.height as usize);
    for y in 0..image.height as usize {
        raw.push(0);
        let row = &indices[y * image.width as usize..(y + 1) * image.width as usize];
        raw.extend_from_slice(row);
    }
    let mut zlib = flate2::write::ZlibEncoder::new(Vec::new(), flate2::Compression::best());
    zlib.write_all(&raw).map_err(|error| error.to_string())?;
    let compressed = zlib.finish().map_err(|error| error.to_string())?;
    write_chunk(&mut out, b"IDAT", &compressed);
    write_chunk(&mut out, b"IEND", &[]);
    Ok(out)
}

fn palette(image: &Screenshot) -> (Vec<[u8; 3]>, Vec<u8>) {
    let mut counts: HashMap<u32, u32> = HashMap::new();
    for pixel in image.pixels.as_chunks::<4>().0 {
        let key = (u32::from(pixel[0]) << 16) | (u32::from(pixel[1]) << 8) | u32::from(pixel[2]);
        *counts.entry(key).or_insert(0) += 1;
    }
    let mut colors: Vec<(u32, u32)> = counts.into_iter().collect();
    colors.sort_by_key(|(key, _)| *key);
    let palette: Vec<[u8; 3]> = if colors.len() <= 256 {
        colors.iter().map(|(key, _)| rgb(*key)).collect()
    } else {
        median_cut(colors)
    };
    let mut lookup: HashMap<u32, u8> = HashMap::new();
    let mut indices = Vec::with_capacity((image.width * image.height) as usize);
    for pixel in image.pixels.as_chunks::<4>().0 {
        let key = (u32::from(pixel[0]) << 16) | (u32::from(pixel[1]) << 8) | u32::from(pixel[2]);
        let index = *lookup.entry(key).or_insert_with(|| nearest(&palette, key));
        indices.push(index);
    }
    (palette, indices)
}

fn rgb(key: u32) -> [u8; 3] {
    [
        ((key >> 16) & 0xff) as u8,
        ((key >> 8) & 0xff) as u8,
        (key & 0xff) as u8,
    ]
}

fn nearest(palette: &[[u8; 3]], key: u32) -> u8 {
    let [r, g, b] = rgb(key);
    let mut best = 0usize;
    let mut best_distance = u32::MAX;
    for (index, color) in palette.iter().enumerate() {
        let dr = i32::from(r) - i32::from(color[0]);
        let dg = i32::from(g) - i32::from(color[1]);
        let db = i32::from(b) - i32::from(color[2]);
        let distance = (dr * dr + dg * dg + db * db) as u32;
        if distance < best_distance {
            best_distance = distance;
            best = index;
        }
    }
    best as u8
}

fn median_cut(colors: Vec<(u32, u32)>) -> Vec<[u8; 3]> {
    let mut boxes: Vec<Vec<(u32, u32)>> = vec![colors];
    while boxes.len() < 256 {
        let Some((box_index, channel)) = boxes
            .iter()
            .enumerate()
            .filter_map(|(index, colors)| {
                if colors.len() < 2 {
                    return None;
                }
                let mut min = [255i32; 3];
                let mut max = [0i32; 3];
                for (key, _) in colors {
                    let [r, g, b] = rgb(*key);
                    let values = [i32::from(r), i32::from(g), i32::from(b)];
                    for c in 0..3 {
                        min[c] = min[c].min(values[c]);
                        max[c] = max[c].max(values[c]);
                    }
                }
                let ranges = [max[0] - min[0], max[1] - min[1], max[2] - min[2]];
                let channel = (0..3).max_by_key(|&c| ranges[c]).unwrap_or(0);
                (ranges[channel] > 0).then_some(((ranges[channel] as u64) << 20, index, channel))
            })
            .max_by_key(|(score, _, _)| *score)
            .map(|(_, index, channel)| (index, channel))
        else {
            break;
        };
        let mut colors = boxes.swap_remove(box_index);
        colors.sort_by_key(|(key, _)| {
            let [r, g, b] = rgb(*key);
            [r, g, b][channel]
        });
        let total: u64 = colors.iter().map(|(_, count)| u64::from(*count)).sum();
        let mut running = 0u64;
        let mut split = 1usize;
        for (index, (_, count)) in colors.iter().enumerate() {
            running += u64::from(*count);
            if running * 2 >= total {
                split = (index + 1).clamp(1, colors.len() - 1);
                break;
            }
        }
        let right = colors.split_off(split);
        boxes.push(colors);
        boxes.push(right);
    }
    boxes
        .into_iter()
        .map(|colors| {
            let mut totals = [0u64; 3];
            let mut count_total = 0u64;
            for (key, count) in colors {
                let [r, g, b] = rgb(key);
                let count = u64::from(count);
                totals[0] += u64::from(r) * count;
                totals[1] += u64::from(g) * count;
                totals[2] += u64::from(b) * count;
                count_total += count;
            }
            let denominator = count_total.max(1);
            [
                ((totals[0] + denominator / 2) / denominator) as u8,
                ((totals[1] + denominator / 2) / denominator) as u8,
                ((totals[2] + denominator / 2) / denominator) as u8,
            ]
        })
        .collect()
}

fn write_chunk(out: &mut Vec<u8>, kind: &[u8; 4], data: &[u8]) {
    out.extend_from_slice(&(data.len() as u32).to_be_bytes());
    out.extend_from_slice(kind);
    out.extend_from_slice(data);
    out.extend_from_slice(&crc32(kind, data).to_be_bytes());
}

fn crc32(kind: &[u8; 4], data: &[u8]) -> u32 {
    let mut crc = 0xffff_ffffu32;
    for byte in kind.iter().chain(data) {
        crc ^= u32::from(*byte);
        for _ in 0..8 {
            crc = if crc & 1 != 0 {
                (crc >> 1) ^ 0xedb8_8320
            } else {
                crc >> 1
            };
        }
    }
    !crc
}
