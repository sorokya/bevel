//! Whole-window lookalike comparisons for the M4 review.
//!
//! This test is deliberately ignored: it is a measurement/review tool, not a regression
//! test, and it reads Microsoft's reference screenshots from the untracked
//! `target/reference/` directory. It never writes to the repository; renders go to
//! `$CARGO_TARGET_DIR/m4-review/lookalike/`.
//!
//! ```sh
//! cargo test -p bevel --features theme-xp,theme-vista --test lookalike -- --ignored --nocapture
//! ```
//!
//! It changes no theme art, widget code or snapshots. Missing widget features (icons,
//! rich text, links, tree icons) are plain stand-ins; the report lists them.

#![cfg(all(
    not(target_arch = "wasm32"),
    feature = "theme-xp",
    feature = "theme-vista"
))]

use std::path::{Path, PathBuf};
use std::sync::Mutex;

use bevel::testing::{Harness, Image};
use bevel::{
    Align, Alignment, Anchors, Application, BorderStyle, Button, Canvas, CheckBox, Color, Column,
    ComboBox, Drawing, Edit, Font, FormId, GroupBox, Label, ListItem, ListView, Menu, MenuItem,
    Panel, PanelBevel, Point, Rect, ScrollBar, StatusBar, StatusPanel, TabControl, TickMarks,
    ToolBar, ToolButton, TrackBar, TreeNode, TreeView, Ui,
};

const UI_FONT: &[u8] = include_bytes!("../../../assets/fonts/wine-ms-sans-serif.bvf");
const XP_FONT: &[u8] = include_bytes!("../../../assets/fonts/bevel-xp-sans.bvf");
const CAPTION_FONT: &[u8] = include_bytes!("../../../assets/fonts/bevel-caption-sans.bvf");
const VISTA_FONT: &[u8] = include_bytes!("../../../assets/fonts/bevel-ui-sans.bvf");

// ---------------------------------------------------------------------------
// Paths and image helpers
// ---------------------------------------------------------------------------

fn review_dir() -> PathBuf {
    // The review output deliberately lives in the main target directory, not the
    // separate CARGO_TARGET_DIR used to build this worktree. Override with
    // BEVEL_LOOKALIKE_OUT on another machine.
    let dir = std::env::var_os("BEVEL_LOOKALIKE_OUT")
        .map(PathBuf::from)
        .unwrap_or_else(|| {
            PathBuf::from("/home/sorokya/Projects/EO/unnamed-gui-lib/target/m4-review/lookalike")
        });
    std::fs::create_dir_all(&dir).expect("create target/m4-review/lookalike");
    dir
}

fn reference_dir(kind: &str) -> Option<PathBuf> {
    let var = if kind == "xp" {
        "BEVEL_XP_REFERENCE"
    } else {
        "BEVEL_VISTA_REFERENCE"
    };
    if let Some(dir) = std::env::var_os(var) {
        let dir = PathBuf::from(dir);
        return dir.is_dir().then_some(dir);
    }
    let manifest = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    [
        manifest.join(format!(
            "../../../../unnamed-gui-lib/target/reference/{kind}"
        )),
        manifest.join(format!(
            "../../../../../unnamed-gui-lib/target/reference/{kind}"
        )),
        manifest.join(format!("../../target/reference/{kind}")),
        PathBuf::from(format!(
            "/home/sorokya/Projects/EO/unnamed-gui-lib/target/reference/{kind}"
        )),
    ]
    .into_iter()
    .find(|dir| dir.is_dir())
}

/// Loads an RGB or RGBA PNG and flattens transparency over `background`.
fn load_reference(path: &Path, background: [u8; 3]) -> Option<Image> {
    let decoder = png::Decoder::new(std::io::BufReader::new(std::fs::File::open(path).ok()?));
    let mut reader = decoder.read_info().ok()?;
    let mut bytes = vec![0; reader.output_buffer_size()?];
    let info = reader.next_frame(&mut bytes).ok()?;
    bytes.truncate(info.buffer_size());
    let mut pixels = Vec::with_capacity((info.width * info.height * 4) as usize);
    match info.color_type {
        png::ColorType::Rgba => {
            for rgba in bytes.as_chunks::<4>().0 {
                let alpha = u32::from(rgba[3]);
                for channel in 0..3 {
                    pixels.push(
                        ((u32::from(rgba[channel]) * alpha
                            + u32::from(background[channel]) * (255 - alpha)
                            + 127)
                            / 255) as u8,
                    );
                }
                pixels.push(255);
            }
        }
        png::ColorType::Rgb => {
            for rgb in bytes.as_chunks::<3>().0 {
                pixels.extend_from_slice(&[rgb[0], rgb[1], rgb[2], 255]);
            }
        }
        _ => return None,
    }
    Some(Image {
        width: info.width,
        height: info.height,
        pixels,
    })
}

fn crop(image: &Image, rect: Rect) -> Image {
    let x0 = rect.x.max(0) as u32;
    let y0 = rect.y.max(0) as u32;
    let x1 = (rect.right().max(0) as u32).min(image.width);
    let y1 = (rect.bottom().max(0) as u32).min(image.height);
    let width = x1.saturating_sub(x0);
    let height = y1.saturating_sub(y0);
    let mut pixels = Vec::with_capacity((width * height * 4) as usize);
    for y in y0..y1 {
        let start = ((y * image.width + x0) * 4) as usize;
        pixels.extend_from_slice(&image.pixels[start..start + (width * 4) as usize]);
    }
    Image {
        width,
        height,
        pixels,
    }
}

fn paste(canvas: &mut [u8], canvas_width: u32, image: &Image, ox: u32, oy: u32) {
    for y in 0..image.height {
        for x in 0..image.width {
            let source = ((y * image.width + x) * 4) as usize;
            let target = (((oy + y) * canvas_width) + ox + x) as usize * 4;
            canvas[target..target + 4].copy_from_slice(&image.pixels[source..source + 4]);
        }
    }
}

fn zoom(image: &Image, factor: u32) -> Image {
    let width = image.width * factor;
    let height = image.height * factor;
    let mut pixels = vec![0u8; (width * height * 4) as usize];
    for y in 0..height {
        for x in 0..width {
            let source = (((y / factor) * image.width + x / factor) * 4) as usize;
            let target = ((y * width + x) * 4) as usize;
            pixels[target..target + 4].copy_from_slice(&image.pixels[source..source + 4]);
        }
    }
    Image {
        width,
        height,
        pixels,
    }
}

// ---------------------------------------------------------------------------
// Label strips: the reviewer's column captions, drawn with bevel's own Canvas
// ---------------------------------------------------------------------------

const STRIP_HEIGHT: i32 = 20;
static STRIP_LABELS: Mutex<Vec<(i32, String)>> = Mutex::new(Vec::new());

struct LabelStrip;

impl Application for LabelStrip {
    type Message = ();

    fn init(ui: &mut Ui<()>) -> Self {
        ui.set_font(Font::from_bytes(UI_FONT).expect("valid font"));
        let labels = STRIP_LABELS.lock().expect("label lock").clone();
        let width = labels
            .iter()
            .map(|(x, text)| *x + text.len() as i32 * 6 + 8)
            .max()
            .unwrap_or(100);
        let mut form = ui
            .form()
            .caption("")
            .position(0, 0)
            .size(width + 6, 29 + STRIP_HEIGHT + 3)
            .border(BorderStyle::Dialog);
        let mut canvas =
            Canvas::new()
                .color(Color::rgb(0xf4f3ee))
                .bounds(0, 0, width, STRIP_HEIGHT);
        canvas.draw(move |drawing: &mut Drawing| {
            for (x, text) in &labels {
                drawing.text(Point::new(*x, 4), text.clone(), Color::rgb(0x101010));
            }
        });
        form.add(canvas);
        LabelStrip
    }

    fn update(&mut self, _message: (), _ui: &mut Ui<()>) {}
}

fn label_strip(width: u32, left: &str, right: &str, right_x: i32) -> Image {
    *STRIP_LABELS.lock().expect("label lock") =
        vec![(4, left.to_owned()), (right_x.max(4), right.to_owned())];
    let mut harness = Harness::<LabelStrip>::new(width.max(20) + 6, 29 + STRIP_HEIGHT as u32 + 3)
        .expect("a GPU adapter for the label strip");
    let rendered = harness.render();
    crop(
        &rendered,
        Rect::new(
            3,
            29,
            width.min(rendered.width.saturating_sub(3)) as i32,
            STRIP_HEIGHT,
        ),
    )
}

/// reference | bevel, separated by `gap`, with a small label row above.
fn side_by_side(
    reference: &Image,
    bevel_image: &Image,
    gap: u32,
    left: &str,
    right: &str,
) -> Image {
    let width = reference.width + gap + bevel_image.width;
    let height = STRIP_HEIGHT as u32 + reference.height.max(bevel_image.height);
    let mut pixels = vec![0xffu8; (width * height * 4) as usize];
    let strip = label_strip(width, left, right, (reference.width + gap + 4) as i32);
    paste(&mut pixels, width, &strip, 0, 0);
    paste(&mut pixels, width, reference, 0, STRIP_HEIGHT as u32);
    paste(
        &mut pixels,
        width,
        bevel_image,
        reference.width + gap,
        STRIP_HEIGHT as u32,
    );
    Image {
        width,
        height,
        pixels,
    }
}

fn write_pair(name: &str, reference: &Image, bevel_image: &Image) {
    let dir = review_dir().join(format!("{name}-blink"));
    std::fs::create_dir_all(&dir).expect("create blink directory");
    reference
        .save_png(&dir.join("reference.png"))
        .expect("write reference.png");
    bevel_image
        .save_png(&dir.join("bevel.png"))
        .expect("write bevel.png");
}

fn write_comparisons(
    name: &str,
    reference: &Image,
    bevel_image: &Image,
    reference_title: &str,
    zoom_rect: Rect,
) {
    assert_eq!(
        (reference.width, reference.height),
        (bevel_image.width, bevel_image.height),
        "{name}: the reference crop and the bevel render must be the same size"
    );
    write_pair(name, reference, bevel_image);

    let gap = 12;
    let side = side_by_side(reference, bevel_image, gap, reference_title, "bevel");
    side.save_png(&review_dir().join(format!("{name}-side.png")))
        .expect("write side image");

    let zoom_rect = Rect::new(
        zoom_rect.x,
        zoom_rect.y,
        zoom_rect.width.min(reference.width as i32),
        zoom_rect.height.min(reference.height as i32),
    );
    let zoomed = side_by_side(
        &zoom(&crop(reference, zoom_rect), 3),
        &zoom(&crop(bevel_image, zoom_rect), 3),
        gap,
        reference_title,
        "bevel",
    );
    zoomed
        .save_png(&review_dir().join(format!("{name}-zoom.png")))
        .expect("write zoom image");
}

// ---------------------------------------------------------------------------
// Theme setup
// ---------------------------------------------------------------------------

fn set_scheme<M: Send + 'static>(ui: &mut Ui<M>, desktop: u32, face: Option<u32>) {
    let theme = ui.theme().expect("the theme was set first");
    let mut scheme = theme.default_scheme().clone();
    scheme.desktop = Color::rgb(desktop);
    if let Some(face) = face {
        scheme.button_face = Color::rgb(face);
    }
    ui.set_scheme(scheme);
}

fn setup_xp(ui: &mut Ui<()>) {
    ui.set_font(Font::from_bytes(UI_FONT).expect("valid font"));
    ui.set_theme_font(
        "bevel XP Sans",
        Font::from_bytes(XP_FONT).expect("the XP UI strike is valid"),
    );
    ui.set_theme_font(
        "bevel Caption Sans",
        Font::from_bytes(CAPTION_FONT).expect("the XP caption strike is valid"),
    );
    ui.set_theme(bevel::Theme::xp().expect("the embedded XP theme loads"));
    set_scheme(ui, 0xffffff, None);
}

fn setup_vista(ui: &mut Ui<()>, desktop: u32, face: u32) {
    ui.set_font(Font::from_bytes(UI_FONT).expect("valid font"));
    ui.set_theme_font(
        "bevel UI Sans",
        Font::from_bytes(VISTA_FONT).expect("the Vista UI strike is valid"),
    );
    ui.set_theme(bevel::Theme::vista().expect("the embedded Vista theme loads"));
    set_scheme(ui, desktop, Some(face));
}

// ---------------------------------------------------------------------------
// 1. XP Mouse Properties (404 x 455, fixed dialog)
// ---------------------------------------------------------------------------

struct XpMouse;

impl Application for XpMouse {
    type Message = ();

    fn init(ui: &mut Ui<()>) -> Self {
        setup_xp(ui);
        let mut form = ui
            .form()
            .caption("Mouse Properties")
            .position(0, 0)
            .size(404, 455)
            .border(BorderStyle::Dialog)
            .help(true);
        // Client origin: (3, 29). Bounds below are client pixels.
        form.add(
            TabControl::<()>::new()
                .tabs([
                    "Buttons",
                    "Pointers",
                    "Pointer Options",
                    "Wheel",
                    "Hardware",
                ])
                .bounds(6, 7, 384, 380),
        );

        form.add(GroupBox::new("Button configuration").bounds(21, 41, 357, 113));
        form.add(CheckBox::new("Switch primary and secondary buttons").bounds(30, 60, 240, 17));
        form.add(
            Label::new(
                "Select this check box to make the button on the\n\
             right the one you use for primary functions such\n\
             as selecting and dragging.",
            )
            .bounds(31, 82, 240, 45),
        );
        // A blank sunken box where the mouse picture sits (no icon).
        let mut mouse_picture = Canvas::new().bounds(303, 50, 74, 97);
        mouse_picture.draw(|drawing: &mut Drawing| {
            drawing.fill_rect(Rect::new(0, 0, 74, 97), Color::rgb(0xf5f4f0));
            drawing.edge(Rect::new(0, 0, 74, 97), bevel::EdgeStyle::Sunken);
        });
        form.add(mouse_picture);

        form.add(GroupBox::new("Double-click speed").bounds(21, 158, 357, 105));
        form.add(
            Label::new(
                "Double-click the folder to test your setting. If the\n\
             folder does not open or close, try using a slower\n\
             setting.",
            )
            .bounds(31, 175, 240, 45),
        );
        form.add(Label::new("Speed:").bounds(31, 219, 45, 17));
        form.add(Label::new("Slow").bounds(79, 219, 35, 17));
        form.add(
            TrackBar::<()>::horizontal()
                .range(0, 10)
                .position(6)
                .frequency(1)
                .wide_channel(false)
                .tick_marks(TickMarks::BottomRight)
                .bounds(105, 224, 115, 30),
        );
        form.add(Label::new("Fast").bounds(223, 219, 40, 17));
        // A blank sunken box where the folder preview sits (no icons).
        let mut folder = Canvas::new().bounds(307, 204, 60, 59);
        folder.draw(|drawing: &mut Drawing| {
            drawing.fill_rect(Rect::new(0, 0, 60, 59), Color::rgb(0xf5f4f0));
            drawing.edge(Rect::new(0, 0, 60, 59), bevel::EdgeStyle::Sunken);
        });
        form.add(folder);

        form.add(GroupBox::new("ClickLock").bounds(21, 267, 357, 104));
        form.add(CheckBox::new("Turn on ClickLock").bounds(30, 287, 140, 17));
        form.add(
            Button::new("Settings...")
                .bounds(272, 284, 93, 21)
                .enabled(false),
        );
        form.add(
            Label::new(
                "Enables you to highlight or drag without holding down the mouse\n\
             button. To set, briefly press the mouse button. To release, click the\n\
             mouse button again.",
            )
            .bounds(31, 311, 330, 45),
        );

        form.add(Button::new("OK").bounds(156, 394, 73, 21).default(true));
        form.add(Button::new("Cancel").bounds(237, 394, 73, 21));
        form.add(Button::new("Apply").bounds(318, 394, 73, 21).enabled(false));
        XpMouse
    }

    fn update(&mut self, _message: (), _ui: &mut Ui<()>) {}
}

// ---------------------------------------------------------------------------
// 2. XP Display Properties, Themes tab (404 x 455, fixed dialog)
// ---------------------------------------------------------------------------

struct XpDisplayThemes;

impl Application for XpDisplayThemes {
    type Message = ();

    fn init(ui: &mut Ui<()>) -> Self {
        setup_xp(ui);
        let mut form = ui
            .form()
            .caption("Display Properties")
            .position(0, 0)
            .size(404, 455)
            .border(BorderStyle::Dialog)
            .help(true);
        form.add(
            TabControl::<()>::new()
                .tabs([
                    "Themes",
                    "Desktop",
                    "Screen Saver",
                    "Appearance",
                    "Settings",
                ])
                .bounds(6, 7, 384, 380),
        );

        form.add(
            Label::new(
                "A theme is a background plus a set of sounds, icons, and other elements\n\
             to help you personalize your computer with one click.",
            )
            .bounds(21, 39, 350, 28),
        );
        form.add(Label::new("Theme:").bounds(21, 80, 60, 17));
        let combo = form.add(
            ComboBox::<()>::new()
                .items(["Windows XP"])
                .selected(0)
                .bounds(21, 97, 192, 21),
        );
        form.ui().focus(combo);
        form.add(Button::new("Save As...").bounds(221, 95, 73, 21));
        form.add(Button::new("Delete").bounds(302, 95, 73, 21).enabled(false));
        form.add(Label::new("Sample:").bounds(21, 130, 60, 17));

        let mut sample = Canvas::new().bounds(23, 145, 353, 225);
        sample.draw(|drawing: &mut Drawing| {
            // Wallpaper stand-in: sky, hill, and the sample window.
            drawing.fill_rect(Rect::new(0, 0, 353, 225), Color::rgb(0x3d7fd7));
            drawing.fill_rect(Rect::new(0, 120, 353, 105), Color::rgb(0x5aa64a));
            drawing.fill_rect(Rect::new(0, 140, 353, 85), Color::rgb(0x4c9a3f));
            for (x, y, w, h) in [
                (10, 136, 120, 2),
                (35, 154, 200, 2),
                (0, 174, 280, 2),
                (60, 196, 260, 2),
            ] {
                drawing.fill_rect(Rect::new(x, y, w, h), Color::rgb(0x87c56b));
            }
            // The sample window: blue frame, caption, client and scroll bar.
            drawing.fill_rect(Rect::new(36, 56, 217, 135), Color::rgb(0x0054e3));
            drawing.fill_rect(Rect::new(39, 59, 211, 27), Color::rgb(0x0a6bea));
            drawing.fill_rect(Rect::new(39, 86, 211, 102), Color::rgb(0xffffff));
            drawing.fill_rect(Rect::new(236, 86, 14, 102), Color::rgb(0xeef2f7));
            drawing.fill_rect(Rect::new(237, 87, 12, 12), Color::rgb(0xeef2f7));
            drawing.fill_rect(Rect::new(237, 175, 12, 12), Color::rgb(0xeef2f7));
            drawing.fill_rect(Rect::new(240, 105, 6, 30), Color::rgb(0x7a96c2));
            drawing.text(Point::new(43, 64), "Active Window", Color::rgb(0xffffff));
            drawing.text(Point::new(43, 91), "Window Text", Color::rgb(0x000000));
            for x in [206, 219, 232] {
                drawing.fill_rect(Rect::new(x, 61, 13, 13), Color::rgb(0x3f8bf0));
                drawing.frame_rect(Rect::new(x, 61, 13, 13), Color::rgb(0xffffff));
            }
        });
        form.add(sample);

        form.add(Button::new("OK").bounds(156, 394, 73, 21).default(true));
        form.add(Button::new("Cancel").bounds(237, 394, 73, 21));
        form.add(Button::new("Apply").bounds(318, 394, 73, 21).enabled(false));
        XpDisplayThemes
    }

    fn update(&mut self, _message: (), _ui: &mut Ui<()>) {}
}

// ---------------------------------------------------------------------------
// 3. XP Notepad (600 x 404, resizable)
// ---------------------------------------------------------------------------

/// The Notepad log lines, with the x offset of their first glyph. The reference's
/// indented "Started"/"Exited" lines start 65 px after the left edge.
const NOTEPAD_LINES: &[(i32, &str)] = &[
    (3, "\"Task Scheduler Service\""),
    (68, "Started at 3/4/2003 11:04:36 AM"),
    (3, "\"Task Scheduler Service\""),
    (68, "Exited at 3/4/2003 11:33:56 AM"),
    (3, "\"Task Scheduler Service\""),
    (68, "Started at 3/4/2003 3:32:30 PM"),
    (3, "\"Task Scheduler Service\""),
    (68, "Started at 3/4/2003 3:36:19 PM"),
    (3, "\"Task Scheduler Service\""),
    (68, "Exited at 3/4/2003 3:43:03 PM"),
    (3, "\"Task Scheduler Service\""),
    (68, "Started at 3/9/2003 10:25:08 AM"),
    (3, "\"Task Scheduler Service\""),
    (68, "Started at 3/11/2003 1:45:02 PM"),
    (3, "\"Task Scheduler Service\""),
    (68, "Exited at 3/11/2003 10:07:45 PM"),
    (3, "\"Task Scheduler Service\""),
    (68, "Started at 3/12/2003 9:50:17 AM"),
    (3, "\"Task Scheduler Service\""),
    (68, "Exited at 3/12/2003 9:56:07 AM"),
    (3, "\"Task Scheduler Service\""),
    (68, "Started at 4/15/2003 11:17:55 AM"),
    (3, "[ ***** Most recent entry is above this line ***** ]"),
];

fn text_menu() -> Menu<()> {
    Menu::new()
        .submenu(
            "&File",
            Menu::new()
                .item(MenuItem::new("&New"))
                .item(MenuItem::new("&Open..."))
                .item(MenuItem::new("&Save"))
                .item(MenuItem::new("Save &As..."))
                .item(MenuItem::new("Page Set&up..."))
                .item(MenuItem::new("&Print..."))
                .item(MenuItem::new("E&xit")),
        )
        .submenu(
            "&Edit",
            Menu::new()
                .item(MenuItem::new("&Undo"))
                .item(MenuItem::new("Cu&t"))
                .item(MenuItem::new("&Copy"))
                .item(MenuItem::new("&Paste"))
                .item(MenuItem::new("De&lete"))
                .item(MenuItem::new("Select &All"))
                .item(MenuItem::new("Time/&Date")),
        )
        .submenu(
            "F&ormat",
            Menu::new()
                .item(MenuItem::new("&Word Wrap"))
                .item(MenuItem::new("&Font...")),
        )
        .submenu("&View", Menu::new().item(MenuItem::new("&Status Bar")))
        .submenu(
            "&Help",
            Menu::new()
                .item(MenuItem::new("&Help Topics"))
                .item(MenuItem::new("&About Notepad")),
        )
}

fn wordpad_menu() -> Menu<()> {
    Menu::new()
        .submenu(
            "&File",
            Menu::new()
                .item(MenuItem::new("&New"))
                .item(MenuItem::new("&Open..."))
                .item(MenuItem::new("&Save"))
                .item(MenuItem::new("Save &As..."))
                .item(MenuItem::new("&Print..."))
                .item(MenuItem::new("Print Pre&view"))
                .item(MenuItem::new("Page Se&tup..."))
                .item(MenuItem::new("E&xit")),
        )
        .submenu(
            "&Edit",
            Menu::new()
                .item(MenuItem::new("&Undo"))
                .item(MenuItem::new("&Cut"))
                .item(MenuItem::new("&Copy"))
                .item(MenuItem::new("&Paste"))
                .item(MenuItem::new("&Delete"))
                .item(MenuItem::new("Select &All")),
        )
        .submenu(
            "&View",
            Menu::new()
                .item(MenuItem::new("&Toolbars"))
                .item(MenuItem::new("&Ruler"))
                .item(MenuItem::new("&Status Bar")),
        )
        .submenu(
            "&Insert",
            Menu::new()
                .item(MenuItem::new("&Date and Time..."))
                .item(MenuItem::new("&Object...")),
        )
        .submenu(
            "F&ormat",
            Menu::new()
                .item(MenuItem::new("&Font..."))
                .item(MenuItem::new("&Bullet Style"))
                .item(MenuItem::new("&Paragraph...")),
        )
        .submenu(
            "&Help",
            Menu::new()
                .item(MenuItem::new("&Help Topics"))
                .item(MenuItem::new("&About WordPad")),
        )
}

struct XpNotepad;

impl Application for XpNotepad {
    type Message = ();

    fn init(ui: &mut Ui<()>) -> Self {
        setup_xp(ui);
        let mut form = ui
            .form()
            .caption("Scheduled - Notepad")
            .position(0, 0)
            .size(600, 404)
            .menu(text_menu());
        // Client origin: (4, 30), then the 19 px menu bar takes the top of the client, so
        // children start at client y 0 (the window client begins at (4, 49)). The edit area
        // is a white Canvas with a Label stand-in (bevel's Edit is single-line) plus real
        // scroll bars.
        let mut edit = Canvas::new()
            .color(Color::rgb(0xffffff))
            .bounds(0, 0, 575, 333);
        edit.draw(|drawing: &mut Drawing| {
            for (line, (x, text)) in NOTEPAD_LINES.iter().enumerate() {
                let y = 3 + line as i32 * 13;
                drawing.text(Point::new(*x, y), *text, Color::rgb(0x000000));
            }
        });
        form.add(edit);
        form.add(
            ScrollBar::<()>::vertical()
                .range(0, 20)
                .position(0)
                .bounds(575, 0, 17, 333),
        );
        form.add(
            ScrollBar::<()>::horizontal()
                .range(0, 40)
                .position(0)
                .bounds(0, 333, 575, 17),
        );
        let mut corner = Canvas::new().bounds(575, 333, 17, 17);
        corner.draw(|drawing: &mut Drawing| {
            drawing.fill_rect(Rect::new(0, 0, 17, 17), Color::rgb(0xf5f4f0));
            for (x, y) in [(9, 9), (11, 9), (13, 9), (9, 11), (11, 11), (9, 13)] {
                drawing.fill_rect(Rect::new(x, y, 2, 2), Color::rgb(0xd8d5c8));
            }
        });
        form.add(corner);
        XpNotepad
    }

    fn update(&mut self, _message: (), _ui: &mut Ui<()>) {}
}

// ---------------------------------------------------------------------------
// 4. XP WordPad (600 x 404, resizable)
// ---------------------------------------------------------------------------

struct XpWordPad;

impl Application for XpWordPad {
    type Message = ();

    fn init(ui: &mut Ui<()>) -> Self {
        setup_xp(ui);
        let mut form = ui
            .form()
            .caption("Document - WordPad")
            .position(0, 0)
            .size(600, 404)
            .menu(wordpad_menu());
        // Client origin: (4, 30), then the 19 px menu bar takes the top of the client, so
        // children start at client y 0 (the window client begins at (4, 49)).
        form.add(
            ToolBar::<()>::new()
                .align(Align::None)
                .show_captions(false)
                .button_size(48, 28)
                .bounds(0, 0, 592, 33)
                .button(ToolButton::new("New"))
                .button(ToolButton::new("Open"))
                .button(ToolButton::new("Save"))
                .button(ToolButton::new("Print"))
                .button(ToolButton::new("Preview"))
                .button(ToolButton::new("Find"))
                .button(ToolButton::divider())
                .button(ToolButton::new("Cut"))
                .button(ToolButton::new("Copy"))
                .button(ToolButton::new("Paste"))
                .button(ToolButton::new("Undo"))
                .button(ToolButton::new("Redo")),
        );

        form.add(
            ToolBar::<()>::new()
                .align(Align::None)
                .show_captions(true)
                .button_size(26, 24)
                .bounds(0, 33, 592, 32),
        );
        let mut format_glyphs = Canvas::new().bounds(0, 33, 592, 32);
        format_glyphs.draw(|drawing: &mut Drawing| {
            for (x, text) in [
                (369, "B"),
                (396, "I"),
                (421, "U"),
                (456, "A"),
                (483, "L"),
                (511, "C"),
                (539, "R"),
                (567, "*"),
            ] {
                drawing.text(Point::new(x, 9), text, Color::rgb(0x000000));
            }
        });
        form.add(format_glyphs);
        form.add(
            ComboBox::<()>::new()
                .items(["Arial"])
                .selected(0)
                .bounds(10, 36, 180, 21),
        );
        form.add(
            ComboBox::<()>::new()
                .items(["10"])
                .selected(0)
                .bounds(198, 36, 54, 21),
        );
        form.add(
            ComboBox::<()>::new()
                .items(["Western"])
                .selected(0)
                .bounds(260, 36, 120, 21),
        );

        // The ruler stand-in: tick marks and 1-5 numerals.
        let mut ruler = Canvas::new().bounds(0, 65, 592, 16);
        ruler.draw(|drawing: &mut Drawing| {
            drawing.fill_rect(Rect::new(0, 0, 592, 16), Color::rgb(0xffffff));
            drawing.fill_rect(Rect::new(0, 0, 592, 1), Color::rgb(0xaca899));
            drawing.fill_rect(Rect::new(0, 1, 592, 1), Color::rgb(0x000000));
            for i in 0..120 {
                let x = 6 + i * 5;
                let h = if i % 10 == 0 {
                    5
                } else if i % 5 == 0 {
                    3
                } else {
                    1
                };
                drawing.fill_rect(Rect::new(x, 2, 1, h), Color::rgb(0x777777));
            }
            for (i, label) in ["1", "2", "3", "4", "5"].iter().enumerate() {
                drawing.text(
                    Point::new(48 + i as i32 * 96, 7),
                    *label,
                    Color::rgb(0x000000),
                );
            }
            drawing.fill_rect(Rect::new(0, 15, 592, 1), Color::rgb(0xaca899));
        });
        form.add(ruler);

        form.add(
            Canvas::new()
                .color(Color::rgb(0xffffff))
                .bounds(0, 81, 580, 250),
        );
        form.add(
            Label::new("This is a text editor test.")
                .bounds(18, 94, 400, 17)
                .show_accel_char(false),
        );
        form.add(
            ScrollBar::<()>::vertical()
                .range(0, 60)
                .position(0)
                .bounds(580, 81, 12, 250),
        );
        form.add(
            StatusBar::new()
                .simple_text("For Help, press F1")
                .bounds(0, 350, 592, 20),
        );
        XpWordPad
    }

    fn update(&mut self, _message: (), _ui: &mut Ui<()>) {}
}

// ---------------------------------------------------------------------------
// 5. Vista Explorer (744 x 530, resizable, Aero Basic)
// ---------------------------------------------------------------------------

struct VistaExplorer;

impl Application for VistaExplorer {
    type Message = ();

    fn init(ui: &mut Ui<()>) -> Self {
        setup_vista(ui, 0x000000, 0xf0f0f0);
        let mut form = ui.form().caption("").position(0, 0).size(744, 530);
        // Client origin: (8, 34). Address bar (28 px), command bar (31 px), content,
        // then the 48 px status area.

        // Address bar background and its back/forward buttons.
        form.add(
            Canvas::new()
                .color(Color::rgb(0xb9d1ea))
                .bounds(0, 0, 728, 28),
        );
        form.add(Button::new("<").bounds(4, 1, 28, 26));
        form.add(Button::new(">").bounds(34, 1, 28, 26));
        form.add(
            ComboBox::<()>::new()
                .items(["Computer"])
                .selected(0)
                .bounds(135, 4, 340, 21),
        );
        form.add(Edit::new("Search").bounds(500, 4, 224, 21));

        form.add(
            ToolBar::<()>::new()
                .align(Align::None)
                .show_captions(true)
                .button_size(92, 26)
                .flat(true)
                .bounds(0, 28, 728, 31)
                .button(ToolButton::new("Organize"))
                .button(ToolButton::new("Views"))
                .button(ToolButton::divider())
                .button(ToolButton::new("Properties"))
                .button(ToolButton::new("System properties"))
                .button(ToolButton::new("Uninstall or change a program")),
        );

        // The navigation pane: one white surface, two headings, two trees.
        form.add(
            Canvas::new()
                .color(Color::rgb(0xffffff))
                .bounds(0, 59, 158, 381),
        );
        form.add(
            TreeView::<()>::new()
                .show_buttons(false)
                .show_lines(false)
                .show_root(true)
                .bounds(0, 87, 158, 112)
                .root(TreeNode::new("Documents"))
                .root(TreeNode::new("Pictures"))
                .root(TreeNode::new("Music"))
                .root(TreeNode::new("More")),
        );
        form.add(
            TreeView::<()>::new()
                .show_buttons(true)
                .show_lines(true)
                .show_root(true)
                .bounds(0, 260, 158, 150)
                .root(TreeNode::new("Desktop"))
                .root(TreeNode::new("Sam-Cool039"))
                .root(TreeNode::new("Public"))
                .root(TreeNode::new("Computer").has_children(true).key("computer"))
                .root(TreeNode::new("Network"))
                .root(TreeNode::new("Control Panel"))
                .root(TreeNode::new("Recycle Bin")),
        );
        // Drawn after the trees so the headings are not covered by the white tree
        // surfaces.
        let mut headings = Canvas::new().bounds(0, 59, 158, 381);
        headings.draw(|drawing: &mut Drawing| {
            drawing.text(Point::new(11, 9), "Favorite Links", Color::rgb(0x6a6a6a));
            drawing.text(Point::new(11, 126), "Folders", Color::rgb(0x6a6a6a));
        });
        form.add(headings);

        // Details list with its header. The real control groups its rows (headings that
        // span columns and embedded progress bars), which ListView cannot express, so the
        // rows are blank and the text is drawn as Labels at the measured positions.
        form.add(
            ListView::<()>::new()
                .column(Column::new("Name").width(92))
                .column(Column::new("Type").width(72))
                .column(Column::new("Total Size").width(78))
                .column(Column::new("Free Space").width(86))
                .column(Column::new("").width(200))
                .items((0..12).map(|_| ListItem::new("")))
                .bounds(159, 59, 569, 381),
        );
        let mut details = Canvas::new().bounds(159, 59, 569, 381);
        details.draw(|drawing: &mut Drawing| {
            for y in [111, 171] {
                drawing.fill_rect(Rect::new(14, y, 555, 1), Color::rgb(0x96d9f9));
            }
        });
        form.add(details);
        for (x, y, text) in [
            (172, 85, "Hard Disk Drives (1)"),
            (172, 107, "Local Disk (C:)"),
            (172, 139, "29.7 GB free of 39.9 GB"),
            (172, 163, "Devices with Removable Storage (1)"),
            (172, 191, "DVD Drive (D:) 07_09_2021"),
            (172, 212, "0 bytes free of 362 KB"),
        ] {
            form.add(
                Label::new(text)
                    .bounds(x, y, 520, 17)
                    .show_accel_char(false),
            );
        }

        // The status area: a plain Canvas stand-in for Vista's gradient status pane.
        let mut status = Canvas::new().bounds(0, 440, 728, 48);
        status.draw(|drawing: &mut Drawing| {
            drawing.fill_rect(Rect::new(0, 0, 728, 48), Color::rgb(0xe8f6fc));
            drawing.fill_rect(Rect::new(0, 0, 728, 1), Color::rgb(0xb9d1ea));
            drawing.text(
                Point::new(70, 7),
                "Local Disk (C:)   Space used: [=========]   File system: NTFS",
                Color::rgb(0x1e1e1e),
            );
            drawing.text(
                Point::new(90, 23),
                "Space free:  29.7 GB",
                Color::rgb(0x1e1e1e),
            );
            drawing.text(
                Point::new(90, 34),
                "Total size:  39.9 GB",
                Color::rgb(0x1e1e1e),
            );
        });
        form.add(status);
        VistaExplorer
    }

    fn update(&mut self, _message: (), _ui: &mut Ui<()>) {}
}

// ---------------------------------------------------------------------------
// 6. Vista search-online dialog (481 x 174)
// ---------------------------------------------------------------------------

struct VistaSearchDialog;

impl Application for VistaSearchDialog {
    type Message = ();

    fn init(ui: &mut Ui<()>) -> Self {
        setup_vista(ui, 0x000000, 0xffffff);
        let mut form = ui
            .form()
            .caption("Microsoft Windows")
            .position(0, 0)
            .size(481, 174);
        // Client origin: (8, 34) for the resizable frame. The reference is a fixed
        // dialog (28 px caption); the six-pixel difference is compensated in the
        // widget rows below.

        // Warning icon stand-in: a yellow triangle with an exclamation mark.
        let mut icon = Canvas::new().bounds(12, 8, 38, 38);
        icon.draw(|drawing: &mut Drawing| {
            for row in 0..30 {
                let w = row * 2 + 8;
                drawing.fill_rect(Rect::new(19 - row, 6 + row, w, 1), Color::rgb(0xffd92e));
            }
            drawing.fill_rect(Rect::new(18, 18, 3, 10), Color::rgb(0x000000));
            drawing.fill_rect(Rect::new(18, 30, 3, 3), Color::rgb(0x000000));
        });
        form.add(icon);

        let mut heading = Canvas::new().bounds(48, 4, 410, 40);
        heading.draw(|drawing: &mut Drawing| {
            drawing.text(
                Point::new(0, 5),
                "Windows wird nach unerwartetem Herunterfahren wieder",
                Color::rgb(0x0000c8),
            );
            drawing.text(Point::new(0, 24), "ausgeführt.", Color::rgb(0x0000c8));
        });
        form.add(heading);
        form.add(
            Label::new("Windows kann online nach einer Lösung für das Problem suchen.")
                .bounds(48, 64, 410, 17),
        );

        // The lower band and its two push buttons.
        form.add(
            Canvas::new()
                .color(Color::rgb(0xf0f0f0))
                .bounds(0, 106, 465, 28),
        );
        let mut details = Canvas::new().bounds(0, 103, 200, 26);
        details.draw(|drawing: &mut Drawing| {
            drawing.fill_rect(Rect::new(0, 3, 18, 18), Color::rgb(0xffffff));
            drawing.frame_rect(Rect::new(0, 3, 18, 18), Color::rgb(0x8a8a8a));
            drawing.text(Point::new(4, 5), "v", Color::rgb(0x303030));
            drawing.text(
                Point::new(26, 5),
                "Problemdetails anzeigen",
                Color::rgb(0x000000),
            );
        });
        form.add(details);
        form.add(Button::new("Nach Lösung suchen").bounds(218, 103, 141, 23));
        form.add(
            Button::new("Abbrechen")
                .bounds(368, 103, 83, 23)
                .default(true),
        );
        VistaSearchDialog
    }

    fn update(&mut self, _message: (), _ui: &mut Ui<()>) {}
}

// ---------------------------------------------------------------------------
// 7. Vista About Windows (429 x 423, fixed dialog)
// ---------------------------------------------------------------------------

struct VistaAbout;

impl Application for VistaAbout {
    type Message = ();

    fn init(ui: &mut Ui<()>) -> Self {
        setup_vista(ui, 0x1b6e72, 0xf0f0f0);
        let mut form = ui
            .form()
            .caption("About Windows")
            .position(0, 0)
            .size(429, 423)
            .border(BorderStyle::Dialog);
        // Client origin: (8, 28), client body background (240,240,240).

        // The banner: blue field, orange rule, four-square logo stand-in and title.
        let mut banner = Canvas::new().bounds(0, 0, 413, 68);
        banner.draw(|drawing: &mut Drawing| {
            drawing.fill_rect(Rect::new(0, 0, 413, 63), Color::rgb(0x1d708a));
            drawing.fill_rect(Rect::new(0, 63, 413, 5), Color::rgb(0xd87900));
            for (x, y, color) in [
                (52, 15, 0xf25022),
                (65, 15, 0x7fba00),
                (52, 28, 0x00a4ef),
                (65, 28, 0xffb900),
            ] {
                drawing.fill_rect(Rect::new(x, y, 11, 11), Color::rgb(color));
            }
            drawing.text(
                Point::new(110, 20),
                "Windows Vista(TM) Home Basic",
                Color::rgb(0xffffff),
            );
            drawing.text(
                Point::new(232, 47),
                "(C) 2006 Microsoft Corporation",
                Color::rgb(0xd0e2e8),
            );
        });
        form.add(banner);

        form.add(Label::new("Microsoft® Windows®").bounds(53, 90, 330, 17));
        form.add(Label::new("Version 6.0 (Build 6000)").bounds(53, 108, 330, 17));
        form.add(
            Label::new("Copyright © 2006 Microsoft Corporation.  All rights reserved.")
                .bounds(53, 123, 350, 17),
        );
        form.add(
            Label::new("The Windows Vista™ Home Basic operating system and its user")
                .bounds(53, 140, 350, 17),
        );
        form.add(
            Label::new("interface are protected by trademark and other pending or")
                .bounds(53, 155, 350, 17),
        );
        form.add(
            Label::new("existing intellectual property rights in the United States and other")
                .bounds(53, 170, 350, 17),
        );
        form.add(Label::new("countries.").bounds(53, 185, 350, 17));

        form.add(
            Label::new("This product is licensed under the Microsoft Software")
                .bounds(53, 238, 350, 17),
        );
        form.add(Label::new("License Terms to:").bounds(53, 253, 350, 17));
        form.add(Label::new("User").bounds(76, 272, 350, 17));

        let mut separator = Canvas::new().bounds(19, 294, 375, 1);
        separator.draw(|drawing: &mut Drawing| {
            drawing.fill_rect(Rect::new(0, 0, 375, 1), Color::rgb(0xc8c8c8));
        });
        form.add(separator);

        form.add(
            Label::new("Physical memory available to Windows®: 2,096,000 KB")
                .bounds(53, 314, 350, 17),
        );

        form.add(Button::new("OK").bounds(332, 354, 70, 23).default(true));
        VistaAbout
    }

    fn update(&mut self, _message: (), _ui: &mut Ui<()>) {}
}

// ---------------------------------------------------------------------------
// The review itself
// ---------------------------------------------------------------------------

fn render<A: Application>(width: u32, height: u32) -> Image {
    let mut harness = Harness::<A>::new(width, height).expect("a GPU adapter");
    harness.render()
}

#[test]
#[ignore = "review renders, not a regression test"]
fn lookalike_review() {
    let out = review_dir();
    println!("writing lookalike review to {}", out.display());

    // 1. XP Mouse Properties.
    if let Some(dir) = reference_dir("xp") {
        let reference = load_reference(&dir.join("xp-cpl-mouse.png"), [255, 255, 255])
            .expect("xp-cpl-mouse.png");
        let ours = render::<XpMouse>(404, 455);
        write_comparisons(
            "xp-mouse",
            &crop(&reference, Rect::new(0, 0, 404, 455)),
            &ours,
            "reference: xp-cpl-mouse.png",
            Rect::new(0, 0, 340, 180),
        );

        // 2. XP Display Properties, Themes tab.
        let reference = load_reference(&dir.join("xp-display-themes.png"), [255, 255, 255])
            .expect("xp-display-themes.png");
        let ours = render::<XpDisplayThemes>(404, 455);
        write_comparisons(
            "xp-display-themes",
            &crop(&reference, Rect::new(0, 0, 404, 455)),
            &ours,
            "reference: xp-display-themes.png",
            Rect::new(0, 0, 404, 200),
        );

        // 3. XP Notepad.
        let reference =
            load_reference(&dir.join("xp-notepad.png"), [255, 255, 255]).expect("xp-notepad.png");
        let ours = render::<XpNotepad>(600, 404);
        write_comparisons(
            "xp-notepad",
            &crop(&reference, Rect::new(0, 0, 600, 404)),
            &ours,
            "reference: xp-notepad.png",
            Rect::new(0, 0, 360, 150),
        );

        // 4. XP WordPad.
        let reference =
            load_reference(&dir.join("xp-wordpad.png"), [255, 255, 255]).expect("xp-wordpad.png");
        let ours = render::<XpWordPad>(600, 404);
        write_comparisons(
            "xp-wordpad",
            &crop(&reference, Rect::new(0, 0, 600, 404)),
            &ours,
            "reference: xp-wordpad.png",
            Rect::new(0, 0, 400, 160),
        );
    } else {
        println!("no XP references found; skipped the XP windows");
    }

    // 5. Vista Explorer.
    if let Some(dir) = reference_dir("vista") {
        let reference = load_reference(&dir.join("vista-explorer-aerobasic.png"), [0, 0, 0])
            .expect("vista-explorer-aerobasic.png");
        let ours = render::<VistaExplorer>(744, 530);
        write_comparisons(
            "vista-explorer",
            &crop(&reference, Rect::new(0, 0, 744, 530)),
            &ours,
            "reference: vista-explorer-aerobasic.png",
            Rect::new(0, 0, 460, 190),
        );

        // 6. Vista search-online dialog.
        let reference = load_reference(&dir.join("vista-search-online-dialog.png"), [0, 0, 0])
            .expect("vista-search-online-dialog.png");
        let ours = render::<VistaSearchDialog>(481, 174);
        write_comparisons(
            "vista-search-dialog",
            &crop(&reference, Rect::new(0, 0, 481, 174)),
            &ours,
            "reference: vista-search-online-dialog.png",
            Rect::new(0, 0, 481, 174),
        );

        // 7. Vista About Windows, cropped out of the desktop screenshot.
        let reference = load_reference(&dir.join("vista-homebasic-rtm-5.png"), [0, 0, 0])
            .expect("vista-homebasic-rtm-5.png");
        let ours = render::<VistaAbout>(429, 423);
        write_comparisons(
            "vista-about",
            &crop(&reference, Rect::new(30, 33, 429, 423)),
            &ours,
            "reference: vista-homebasic-rtm-5.png (crop)",
            Rect::new(0, 0, 429, 210),
        );
    } else {
        println!("no Vista references found; skipped the Vista windows");
    }

    println!("done");
}

// Keep the imports that only some layouts use from tripping `-D warnings`.
#[allow(dead_code)]
fn _unused(_: Alignment, _: Anchors, _: FormId, _: Panel, _: PanelBevel, _: StatusPanel) {}
