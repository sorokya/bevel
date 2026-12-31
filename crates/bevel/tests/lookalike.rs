//! Whole-window lookalike comparisons against the reference captures.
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

use bevel::testing::{Harness, Screenshot};
use bevel::{
    Align, Alignment, Anchors, Application, Bevel, BorderStyle, Button, Canvas, CheckBox, Color,
    Column, ComboBox, ComboStyle, Drawing, EdgeStyle, Edit, Font, FormId, GroupBox, Key, Label,
    ListBox, ListGroup, ListItem, ListView, Memo, Menu, MenuItem, Modifiers, Panel, PanelBevel,
    Point, ProgressBar, ProgressStyle, Rect, ScrollBar, ScrollBars, Shortcut, SpinEdit, Splitter,
    StatusBar, StatusPanel, TabControl, TickMarks, ToolBar, ToolButton, TrackBar, TreeNode,
    TreeView, Ui,
};

const UI_FONT: &[u8] = include_bytes!("../../../assets/fonts/wine-ms-sans-serif.bvf");
const XP_FONT: &[u8] = include_bytes!("../../../crates/bevel-fonts/fonts/bevel-xp-sans.bvf");
const CAPTION_FONT: &[u8] =
    include_bytes!("../../../crates/bevel-fonts/fonts/bevel-caption-sans.bvf");
const VISTA_FONT: &[u8] = include_bytes!("../../../crates/bevel-fonts/fonts/bevel-ui-sans.bvf");
const VISTA_UI_FONT: &[u8] =
    include_bytes!("../../../crates/bevel-fonts/fonts/bevel-vista-sans.bvf");
const MONO_FONT: &[u8] = include_bytes!("../../../crates/bevel-fonts/fonts/bevel-mono.bvf");
const MONO_SMOOTH_FONT: &[u8] =
    include_bytes!("../../../crates/bevel-fonts/fonts/bevel-mono-smooth.bvf");

/// The document face of the Notepad captures: Lucida Console 10 pt is 8 px per cell and a
/// 13 px line, while bevel Mono (Courier New metrics) is 8 px and 15 px. One face serves
/// both Notepad and the IDE because Courier New metric compatibility matters most there.
fn mono_font() -> Font {
    Font::from_bytes(MONO_FONT).expect("the bevel Mono strike")
}

/// Vista draws the document with ClearType-style smoothing, so its Notepad uses the 8-bit
/// strike; XP and the classic capture are pure black and white and use the 1-bit one.
fn mono_smooth_font() -> Font {
    Font::from_bytes(MONO_SMOOTH_FONT).expect("the bevel Mono smooth strike")
}

// ---------------------------------------------------------------------------
// Paths and image helpers
// ---------------------------------------------------------------------------

fn review_dir() -> PathBuf {
    // Renders go to the workspace's target/m4-review/lookalike; override with
    // BEVEL_LOOKALIKE_OUT (e.g. when building from a worktree).
    let dir = std::env::var_os("BEVEL_LOOKALIKE_OUT")
        .map(PathBuf::from)
        .unwrap_or_else(|| {
            PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../target/m4-review/lookalike")
        });
    std::fs::create_dir_all(&dir).expect("create target/m4-review/lookalike");
    dir
}

fn reference_dir(kind: &str) -> Option<PathBuf> {
    // Untracked reference screenshots in the workspace's target/reference/<kind>; override
    // with BEVEL_XP_REFERENCE / BEVEL_VISTA_REFERENCE.
    let var = if kind == "xp" {
        "BEVEL_XP_REFERENCE"
    } else {
        "BEVEL_VISTA_REFERENCE"
    };
    let dir = std::env::var_os(var).map(PathBuf::from).unwrap_or_else(|| {
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join(format!("../../target/reference/{kind}"))
    });
    dir.is_dir().then_some(dir)
}

/// Loads an RGB or RGBA PNG and flattens transparency over `background`.
fn load_reference(path: &Path, background: [u8; 3]) -> Option<Screenshot> {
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
    Some(Screenshot {
        width: info.width,
        height: info.height,
        pixels,
    })
}

fn crop(image: &Screenshot, rect: Rect) -> Screenshot {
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
    Screenshot {
        width,
        height,
        pixels,
    }
}

fn paste(canvas: &mut [u8], canvas_width: u32, image: &Screenshot, ox: u32, oy: u32) {
    for y in 0..image.height {
        for x in 0..image.width {
            let source = ((y * image.width + x) * 4) as usize;
            let target = (((oy + y) * canvas_width) + ox + x) as usize * 4;
            canvas[target..target + 4].copy_from_slice(&image.pixels[source..source + 4]);
        }
    }
}

fn zoom(image: &Screenshot, factor: u32) -> Screenshot {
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
    Screenshot {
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

fn label_strip(width: u32, left: &str, right: &str, right_x: i32) -> Screenshot {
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
    reference: &Screenshot,
    bevel_image: &Screenshot,
    gap: u32,
    left: &str,
    right: &str,
) -> Screenshot {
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
    Screenshot {
        width,
        height,
        pixels,
    }
}

fn write_pair(name: &str, reference: &Screenshot, bevel_image: &Screenshot) {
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
    reference: &Screenshot,
    bevel_image: &Screenshot,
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
    ui.set_theme(bevel::Theme::try_xp().expect("the embedded XP theme loads"));
    set_scheme(ui, 0xffffff, None);
}

fn setup_vista(ui: &mut Ui<()>, desktop: u32, face: u32) {
    ui.set_font(Font::from_bytes(UI_FONT).expect("valid font"));
    ui.set_theme_font(
        "bevel UI Sans",
        Font::from_bytes(VISTA_FONT).expect("the Vista UI strike is valid"),
    );
    ui.set_theme_font(
        "bevel Vista UI Sans",
        Font::from_bytes(VISTA_UI_FONT).expect("the Vista UI strike is valid"),
    );
    ui.set_theme(bevel::Theme::try_vista().expect("the embedded Vista theme loads"));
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
                .with_range(0, 10)
                .with_position(6)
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
                .with_selected(0)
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
        let mono = mono_font();
        let space = ui.text_size_with(&mono, " ", 10, false).width.max(1);
        let mut form = ui
            .form()
            .caption("Scheduled - Notepad")
            .position(0, 0)
            .size(600, 404)
            .menu(text_menu());
        // Client origin: (4, 30), then the 19 px menu bar takes the top of the client, so
        // children start at client y 0 (the window client begins at (4, 49)). The document
        // is a multiline edit: a Memo with no word wrap and both bars.
        add_notepad_edit(&mut form, NOTEPAD_LINES, space, 575, 333, mono);
        XpNotepad
    }

    fn update(&mut self, _message: (), _ui: &mut Ui<()>) {}
}

// ---------------------------------------------------------------------------
// 4. XP WordPad (600 x 404, resizable)
// ---------------------------------------------------------------------------

/// WordPad's document body (menu bar supplied by the form), shared by Luna and the classic
/// style. The classic pose is measured from `32-wordpad-toolbar.crop.png`: two 30 px toolbar
/// rows (28 px of buttons over their 2 px bottom edge), the ruler, a 2 px sunken document
/// edge and a 22 px status bar; Luna keeps its original 33/32 px toolbars, scroll bar and
/// status bar.
fn wordpad_body(form: &mut bevel::FormBuilder<'_, ()>, classic: bool) {
    // Client width 592, then the 19 px menu bar takes the top of the client, so children
    // start at client y 0 (the window client begins at (4, 49) on Luna, (4, 42) on classic).
    let (bar1, bar2) = if classic { (30, 30) } else { (33, 32) };
    let combo_y = if classic { 35 } else { 36 };
    form.add(
        ToolBar::<()>::new()
            .align(Align::None)
            .show_captions(false)
            .flat(classic)
            .auto_size(!classic)
            .button_size(48, 28)
            .bounds(0, 0, 592, bar1)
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
            .flat(classic)
            .auto_size(!classic)
            .button_size(26, 24)
            .bounds(0, bar1, 592, bar2),
    );
    // The glyph layer covers the toolbar's buttons but must stop above its top edge line.
    let (glyph_y, glyphs_h) = if classic {
        (bar1 + 2, bar2 - 4)
    } else {
        (bar1, bar2)
    };
    let mut format_glyphs = Canvas::new().bounds(0, glyph_y, 592, glyphs_h);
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
            .with_selected(0)
            .bounds(10, combo_y, 180, 21),
    );
    form.add(
        ComboBox::<()>::new()
            .items(["10"])
            .with_selected(0)
            .bounds(198, combo_y, 54, 21),
    );
    form.add(
        ComboBox::<()>::new()
            .items(["Western"])
            .with_selected(0)
            .bounds(260, combo_y, 120, 21),
    );

    // The ruler stand-in: tick marks and 1-5 numerals.
    let (ruler_y, ruler_h) = if classic { (62, 19) } else { (65, 16) };
    let mut ruler = Canvas::new().bounds(0, ruler_y, 592, ruler_h);
    ruler.draw(move |drawing: &mut Drawing| {
        if classic {
            // A dark top line, a 13 px white scale band, a face row (the parent shows
            // through) and a white row, as measured in the capture.
            drawing.fill_rect(Rect::new(0, 2, 592, 1), Color::rgb(0x808080));
            drawing.fill_rect(Rect::new(0, 3, 592, 1), Color::rgb(0x000000));
            drawing.fill_rect(Rect::new(0, 4, 592, 13), Color::rgb(0xffffff));
            drawing.fill_rect(Rect::new(0, 18, 592, 1), Color::rgb(0xffffff));
            for i in 0..120 {
                let x = 6 + i * 5;
                let h = if i % 10 == 0 {
                    4
                } else if i % 5 == 0 {
                    2
                } else {
                    1
                };
                drawing.fill_rect(Rect::new(x, 7, 1, h), Color::rgb(0x777777));
            }
            for (i, label) in ["1", "2", "3", "4", "5"].iter().enumerate() {
                drawing.text(
                    Point::new(48 + i as i32 * 96, 8),
                    *label,
                    Color::rgb(0x000000),
                );
            }
            // The left margin's hourglass marker, as an original stand-in.
            drawing.fill_rect(Rect::new(8, 4, 13, 1), Color::rgb(0x000000));
            drawing.fill_rect(Rect::new(10, 5, 9, 1), Color::rgb(0x000000));
            drawing.fill_rect(Rect::new(12, 6, 5, 3), Color::rgb(0x808080));
            drawing.fill_rect(Rect::new(12, 9, 5, 3), Color::rgb(0x808080));
            drawing.fill_rect(Rect::new(10, 12, 9, 1), Color::rgb(0x000000));
            drawing.fill_rect(Rect::new(8, 13, 13, 1), Color::rgb(0x000000));
            drawing.fill_rect(Rect::new(8, 14, 13, 1), Color::rgb(0x808080));
            drawing.fill_rect(Rect::new(8, 15, 13, 1), Color::rgb(0x000000));
            drawing.fill_rect(Rect::new(10, 16, 9, 1), Color::rgb(0x000000));
            drawing.fill_rect(Rect::new(8, 17, 13, 1), Color::rgb(0x000000));
        } else {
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
        }
    });
    form.add(ruler);

    if classic {
        let mut edge = Canvas::new().bounds(0, 60, 592, 2);
        edge.draw(|drawing: &mut Drawing| {
            drawing.fill_rect(Rect::new(0, 0, 592, 1), Color::rgb(0x808080));
            drawing.fill_rect(Rect::new(0, 1, 592, 1), Color::rgb(0xffffff));
        });
        form.add(edge);
        // The blank document with the rich edit's 2 px sunken edge (no visible scroll bar
        // and no text in the capture).
        let mut document = Canvas::new().bounds(0, 87, 592, 251);
        document.draw(|drawing: &mut Drawing| {
            drawing.fill_rect(Rect::new(0, 0, 592, 251), Color::rgb(0xffffff));
            drawing.edge(Rect::new(0, 0, 592, 251), EdgeStyle::Sunken);
        });
        form.add(document);
    } else {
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
                .with_position(0)
                .bounds(580, 81, 12, 250),
        );
    }
    form.add(
        StatusBar::new()
            .simple_text("For Help, press F1")
            .bounds(0, 350, 592, 20),
    );
}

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
        wordpad_body(&mut form, false);
        XpWordPad
    }

    fn update(&mut self, _message: (), _ui: &mut Ui<()>) {}
}

/// WordPad in the classic style: the same 600×404 window and client width, seated at the
/// capture's (22,29).
struct ClassicWordPadVm;

impl Application for ClassicWordPadVm {
    type Message = ();

    fn init(ui: &mut Ui<()>) -> Self {
        setup_classic_vm(ui, "Windows Standard");
        let mut form = ui
            .form()
            .caption("Document - WordPad")
            .position(22, 29)
            .size(600, 404)
            .icon(wordpad_icon())
            .menu(wordpad_menu());
        wordpad_body(&mut form, true);
        ClassicWordPadVm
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
                .with_selected(0)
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
                .bounds(0, 86, 158, 112)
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
            drawing.text(Point::new(11, 8), "Favorite Links", Color::rgb(0x6a6a6a));
            drawing.text(Point::new(11, 125), "Folders", Color::rgb(0x6a6a6a));
        });
        form.add(headings);

        // Details list with its header. The real control groups its rows (headings that
        // span columns and embedded progress bars), which ListView cannot express, so the
        // rows are blank and the text is drawn as Labels at the measured positions.
        form.add(
            ListView::<()>::new()
                .column(Column::new("Name").with_width(92))
                .column(Column::new("Type").with_width(72))
                .column(Column::new("Total Size").with_width(78))
                .column(Column::new("Free Space").with_width(86))
                .column(Column::new("").with_width(200))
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
// VM reference captures: lossless XP SP3 / Vista SP2 800x600, 96 DPI
//
// The `.crop.png` files are the reviewer's left-hand images; every recreation is
// placed at the window rectangle measured in the full capture, rendered on an
// 800x600 desktop, and cropped with the same rectangle the capture used.
// Reference images stay measurement-only and are never written to the repository.
// ---------------------------------------------------------------------------

const VM_WIDTH: u32 = 800;
const VM_HEIGHT: u32 = 600;

/// Untracked VM reference directory; override with `BEVEL_VM_REFERENCE`.
fn vm_reference_dir() -> Option<PathBuf> {
    let dir = std::env::var_os("BEVEL_VM_REFERENCE")
        .map(PathBuf::from)
        .unwrap_or_else(|| {
            PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../target/reference/vm")
        });
    dir.is_dir().then_some(dir)
}

fn vm_out_dir() -> PathBuf {
    let dir = review_dir().join("vm");
    std::fs::create_dir_all(&dir).expect("create target/m4-review/lookalike/vm");
    dir
}

fn xp_theme(ui: &mut Ui<()>) {
    ui.set_font(Font::from_bytes(UI_FONT).expect("valid font"));
    ui.set_theme_font(
        "bevel XP Sans",
        Font::from_bytes(XP_FONT).expect("the XP UI strike is valid"),
    );
    ui.set_theme_font(
        "bevel Caption Sans",
        Font::from_bytes(CAPTION_FONT).expect("the XP caption strike is valid"),
    );
    ui.set_theme(bevel::Theme::try_xp().expect("the embedded XP theme loads"));
}

fn setup_xp_vm(ui: &mut Ui<()>, scheme_name: &str, desktop: u32) {
    xp_theme(ui);
    let mut scheme = ui
        .theme()
        .expect("the theme was set first")
        .scheme(scheme_name)
        .unwrap_or_else(|| panic!("the XP scheme {scheme_name} exists"))
        .clone();
    scheme.desktop = Color::rgb(desktop);
    ui.set_scheme(scheme);
}

/// Renders bevel's built-in Classic theme (no atlas) with one of its two schemes.
///
/// The scheme names match Windows 2000/XP: **Windows Standard** is the default classic look
/// (d4d0c8 face, 0a246a→a6caf0 caption, 404040 dark shadow) and **Windows Classic** the
/// older gray look (c0c0c0 face, 000080→1084d0 caption, black dark shadow).
fn setup_classic_vm(ui: &mut Ui<()>, scheme_name: &str) {
    ui.set_font(Font::from_bytes(UI_FONT).expect("valid font"));
    ui.set_theme(bevel::Theme::classic());
    let scheme = ui
        .theme()
        .expect("the theme was set first")
        .scheme(scheme_name)
        .unwrap_or_else(|| panic!("the Classic scheme {scheme_name} exists"))
        .clone();
    ui.set_scheme(scheme);
}

fn setup_vista_vm(ui: &mut Ui<()>, desktop: u32) {
    ui.set_font(Font::from_bytes(UI_FONT).expect("valid font"));
    ui.set_theme_font(
        "bevel UI Sans",
        Font::from_bytes(VISTA_FONT).expect("the Vista UI strike is valid"),
    );
    ui.set_theme_font(
        "bevel Vista UI Sans",
        Font::from_bytes(VISTA_UI_FONT).expect("the Vista UI strike is valid"),
    );
    ui.set_theme(bevel::Theme::try_vista().expect("the embedded Vista theme loads"));
    let mut scheme = ui
        .theme()
        .expect("the theme was set first")
        .default_scheme()
        .clone();
    scheme.desktop = Color::rgb(desktop);
    ui.set_scheme(scheme);
}

// --- small Canvas glyphs used as icon stand-ins ---------------------------------

fn warning_triangle(drawing: &mut Drawing, x: i32, y: i32, w: i32, h: i32) {
    for row in 0..h {
        let half = row * w / (2 * h);
        drawing.fill_rect(
            Rect::new(x + w / 2 - half, y + row, half * 2 + 1, 1),
            Color::rgb(0xffd400),
        );
    }
    drawing.fill_rect(
        Rect::new(x + w / 2 - 2, y + h * 2 / 5, 4, h * 2 / 5),
        Color::rgb(0),
    );
    drawing.fill_rect(Rect::new(x + w / 2 - 2, y + h - 7, 4, 4), Color::rgb(0));
}

fn run_icon(drawing: &mut Drawing, x: i32, y: i32) {
    drawing.fill_rect(Rect::new(x, y + 4, 34, 24), Color::rgb(0xd8d8e8));
    drawing.frame_rect(Rect::new(x, y + 4, 34, 24), Color::rgb(0x606078));
    drawing.fill_rect(Rect::new(x + 3, y + 8, 28, 16), Color::rgb(0x2c5aa0));
    drawing.fill_rect(Rect::new(x + 4, y + 9, 26, 14), Color::rgb(0x7fa8e0));
    drawing.fill_rect(Rect::new(x + 14, y + 18, 8, 6), Color::rgb(0xffffff));
    drawing.fill_rect(Rect::new(x + 8, y + 28, 18, 2), Color::rgb(0x606078));
}

fn shield_icon(drawing: &mut Drawing, x: i32, y: i32) {
    for row in 0..16 {
        let inset = (row / 5).min(4);
        drawing.fill_rect(
            Rect::new(x + inset, y + row, 16 - 2 * inset, 1),
            if row < 11 {
                Color::rgb(0x2f6da8)
            } else {
                Color::rgb(0x4f8a3f)
            },
        );
    }
    drawing.fill_rect(Rect::new(x + 4, y + 3, 3, 6), Color::rgb(0xffffff));
    drawing.fill_rect(Rect::new(x + 9, y + 3, 3, 6), Color::rgb(0xffffff));
    drawing.fill_rect(Rect::new(x + 4, y + 11, 8, 3), Color::rgb(0xffffff));
}

/// An original 16×16 caption icon for the classic Notepad lookalike: a white page with a
/// blue border and gray text lines.
fn notepad_icon() -> bevel::Image {
    icon_image(&[
        "................",
        "..BBBBBBBBBB....",
        "..BWWWWWWWWB....",
        "..BWWWWWWWWB....",
        "..BWWWWWWWWB....",
        "..BWGGGGGGWB....",
        "..BWWWWWWWWB....",
        "..BWGGGGGGWB....",
        "..BWWWWWWWWB....",
        "..BWGGGGGWWB....",
        "..BWWWWWWWWB....",
        "..BWWWWWWWWB....",
        "..BWWWWWWWWB....",
        "..BBBBBBBBBB....",
        "................",
        "................",
    ])
}

/// An original 16×16 caption icon for the classic Registry Editor lookalike: a small
/// monitor over a stand.
fn regedit_icon() -> bevel::Image {
    icon_image(&[
        "................",
        "................",
        "..BBBBBBBBBBBB..",
        "..BGGGGGGGGGGB..",
        "..BGGGGGGGGGGB..",
        "..BGGGGGGGGGGB..",
        "..BGGGGGGGGBGB..",
        "..BGGGGGGGGGGB..",
        "..BBBBBBBBBBBB..",
        "....BBBBBBBB....",
        "......BBBB......",
        "....BBBBBBBB....",
        "................",
        "................",
        "................",
        "................",
    ])
}

/// An original 16×16 caption icon for the classic WordPad lookalike: a white page with a
/// blue "W".
fn wordpad_icon() -> bevel::Image {
    icon_image(&[
        "................",
        "..BBBBBBBBBB....",
        "..BWWWWWWWWB....",
        "..BWWWWWWWWB....",
        "..BWWBWWBWWB....",
        "..BWWBWWBWWB....",
        "..BWWBWBWBWB....",
        "..BWWBWBWBWB....",
        "..BWWBWBWBWB....",
        "..BWWBBBBWWB....",
        "..BWWWWWWWWB....",
        "..BWWWWWWWWB....",
        "..BWWWWWWWWB....",
        "..BBBBBBBBBB....",
        "................",
        "................",
    ])
}

/// Builds a 16×16 icon from character rows: `.` is transparent, `B` #000080, `W` white and
/// `G` #808080. bevel embeds no icons, so every one here is drawn from these primitives.
fn icon_image(rows: &[&str; 16]) -> bevel::Image {
    let mut rgba = Vec::with_capacity(16 * 16 * 4);
    for row in rows {
        let chars: Vec<char> = row.chars().collect();
        for x in 0..16 {
            let (r, g, b, a) = match chars.get(x).copied().unwrap_or('.') {
                'B' => (0x00, 0x00, 0x80, 0xff),
                'W' => (0xff, 0xff, 0xff, 0xff),
                'G' => (0x80, 0x80, 0x80, 0xff),
                _ => (0, 0, 0, 0),
            };
            rgba.extend_from_slice(&[r, g, b, a]);
        }
    }
    bevel::Image::from_rgba(16, 16, rgba).expect("a 16×16 RGBA icon")
}

/// An original stand-in for the capture's 3-D mouse picture, at the measured 93×100 box.
/// The capture's tilted outline and its gray banding were measured row by row; the art is
/// built from fill rectangles, not sampled pixels.
fn draw_mouse_picture(drawing: &mut Drawing) {
    let spans: &[(i32, i32, i32)] = &[
        (16, 46, 52),
        (20, 44, 51),
        (25, 39, 68),
        (30, 35, 77),
        (35, 31, 81),
        (40, 24, 81),
        (45, 18, 76),
        (50, 12, 71),
        (55, 7, 66),
        (60, 5, 62),
        (65, 5, 59),
        (70, 7, 56),
        (75, 12, 53),
        (80, 22, 48),
        (83, 27, 45),
    ];
    let span = |y: i32| -> (i32, i32) {
        for pair in spans.windows(2) {
            let (y0, l0, r0) = pair[0];
            let (y1, l1, r1) = pair[1];
            if (y0..=y1).contains(&y) {
                let t = (y - y0) as f32 / (y1 - y0).max(1) as f32;
                return (
                    (l0 as f32 + (l1 - l0) as f32 * t) as i32,
                    (r0 as f32 + (r1 - r0) as f32 * t) as i32,
                );
            }
        }
        (46, 52)
    };
    drawing.fill_rect(Rect::new(0, 0, 93, 100), Color::rgb(0xf0f0f0));
    for y in 16..84 {
        let (left, right) = span(y);
        drawing.fill_rect(
            Rect::new(left, y, right - left + 1, 1),
            Color::rgb(0xbcbcbc),
        );
        if (30..76).contains(&y) {
            drawing.fill_rect(
                Rect::new(left + 5, y, right - left - 9, 1),
                Color::rgb(0xd8d8d8),
            );
        }
        if (40..74).contains(&y) {
            drawing.fill_rect(
                Rect::new(left + 11, y, right - left - 21, 1),
                Color::rgb(0xececec),
            );
        }
        if (52..70).contains(&y) {
            drawing.fill_rect(
                Rect::new(left + 19, y, right - left - 37, 1),
                Color::rgb(0xffffff),
            );
        }
        if (28..72).contains(&y) {
            drawing.fill_rect(Rect::new(right - 2, y, 2, 1), Color::rgb(0x787878));
        }
    }
    // The blue thumb button and the dark side notch at the top right.
    drawing.fill_rect(Rect::new(43, 17, 25, 13), Color::rgb(0x3399ff));
    drawing.frame_rect(Rect::new(42, 16, 27, 15), Color::rgb(0x000080));
    drawing.fill_rect(Rect::new(53, 17, 2, 13), Color::rgb(0x7c7c7c));
    drawing.fill_rect(Rect::new(69, 44, 11, 12), Color::rgb(0x000080));
    drawing.fill_rect(Rect::new(72, 47, 6, 6), Color::rgb(0x202020));
}

/// An original folder icon stand-in at the capture's measured 28×30 box, (322,206).
fn draw_folder_picture(drawing: &mut Drawing) {
    drawing.fill_rect(Rect::new(2, 7, 13, 6), Color::rgb(0xd6b45a));
    drawing.fill_rect(Rect::new(2, 11, 24, 16), Color::rgb(0xf0d27a));
    drawing.fill_rect(Rect::new(3, 12, 22, 14), Color::rgb(0xffe8a0));
    drawing.frame_rect(Rect::new(2, 11, 24, 16), Color::rgb(0xb08c32));
    drawing.fill_rect(Rect::new(3, 7, 12, 5), Color::rgb(0xffe8a0));
    drawing.frame_rect(Rect::new(2, 7, 13, 5), Color::rgb(0xb08c32));
}

fn circle(drawing: &mut Drawing, cx: i32, cy: i32, radius: i32, color: Color) {
    let (mut x, mut y, mut err) = (radius, 0, 1 - radius);
    while x >= y {
        for (dx, dy) in [
            (x, y),
            (y, x),
            (-x, y),
            (-y, x),
            (x, -y),
            (y, -x),
            (-x, -y),
            (-y, -x),
        ] {
            drawing.pixel(Point::new(cx + dx, cy + dy), color);
        }
        y += 1;
        if err < 0 {
            err += 2 * y + 1;
        } else {
            x -= 1;
            err += 2 * (y - x) + 1;
        }
    }
}

fn line_of(drawing: &mut Drawing, from: Point, to: Point, color: Color) {
    drawing.line(from, to, color);
}

// --- shared menus ---------------------------------------------------------------

/// Notepad's menu bar with the shortcuts the captures show.
fn vm_notepad_menu() -> Menu<()> {
    Menu::new()
        .submenu(
            "&File",
            Menu::new()
                .item(MenuItem::new("&New").with_shortcut(Shortcut::ctrl('N')))
                .item(MenuItem::new("&Open...").with_shortcut(Shortcut::ctrl('O')))
                .item(MenuItem::new("&Save").with_shortcut(Shortcut::ctrl('S')))
                .item(MenuItem::new("Save &As..."))
                .separator()
                .item(MenuItem::new("Page Set&up..."))
                .item(MenuItem::new("&Print...").with_shortcut(Shortcut::ctrl('P')))
                .separator()
                .item(MenuItem::new("E&xit")),
        )
        .submenu(
            "&Edit",
            Menu::new()
                .item(MenuItem::new("&Undo").with_shortcut(Shortcut::ctrl('Z')))
                .separator()
                .item(MenuItem::new("Cu&t").with_shortcut(Shortcut::ctrl('X')))
                .item(MenuItem::new("&Copy").with_shortcut(Shortcut::ctrl('C')))
                .item(MenuItem::new("&Paste").with_shortcut(Shortcut::ctrl('V')))
                .item(MenuItem::new("De&lete").with_shortcut(Shortcut::key(Key::Delete)))
                .separator()
                .item(MenuItem::new("Select &All").with_shortcut(Shortcut::ctrl('A')))
                .item(MenuItem::new("Time/&Date").with_shortcut(Shortcut::key(Key::F(5)))),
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
                .separator()
                .item(MenuItem::new("&About Notepad")),
        )
}

/// The three document lines in each guest's Notepad capture and their x offsets.
const VM_XP_NOTEPAD: &[(i32, &str)] = &[
    (3, "Reference text for bevel XP theme measurements."),
    (3, "Line two: 0123456789 ABCDEFG."),
    (
        3,
        "Line three: The quick brown fox jumps over the lazy dog.",
    ),
];
const VM_VISTA_NOTEPAD: &[(i32, &str)] = &[
    (3, "Vista reference capture for bevel."),
    (3, "The quick brown fox jumps over the lazy dog."),
    (3, "0123456789 ABC abc"),
];

fn notepad_text(lines: &[(i32, &str)], space: i32) -> String {
    // The captures put the indented lines 65 pixels after the left edge. A Memo keeps the
    // same look with leading spaces, measured in the UI face.
    lines
        .iter()
        .map(|(x, text)| {
            let indent = ((x - 3).max(0) / space) as usize;
            format!("{}{text}", " ".repeat(indent))
        })
        .collect::<Vec<_>>()
        .join("\r\n")
}

fn add_notepad_edit(
    form: &mut bevel::FormBuilder<'_, ()>,
    lines: &'static [(i32, &'static str)],
    space: i32,
    width: i32,
    height: i32,
    font: Font,
) {
    form.add(
        Memo::new(notepad_text(lines, space))
            .font(font)
            .font_size(10)
            .line_pitch(13)
            .word_wrap(false)
            .with_scroll_bars(ScrollBars::Both)
            .bounds(0, 0, width + 17, height + 17),
    );
}

// --- XP Notepad -----------------------------------------------------------------

/// The Notepad document shared by the XP and classic lookalikes: the menu bar is 19 px
/// in both Luna and the classic style, so only the Memo's height differs.
fn add_notepad_document(form: &mut bevel::FormBuilder<'_, ()>, memo_height: i32, font: Font) {
    let space = form.ui().text_size_with(&font, " ", 10, false).width.max(1);
    add_notepad_edit(form, VM_XP_NOTEPAD, space, 575, memo_height, font);
}

fn build_xp_notepad(ui: &mut Ui<()>, scheme: &str, desktop: u32) {
    setup_xp_vm(ui, scheme, desktop);
    let mut form = ui
        .form()
        .caption("Untitled - Notepad")
        .position(44, 58)
        .size(600, 404)
        .menu(vm_notepad_menu());
    add_notepad_document(&mut form, 333, mono_font());
}

/// XP's classic style keeps the same 600×404 Notepad window (and its 19 px menu bar) but
/// has a 4 px frame and an 18 px caption, so the client is 6 px taller and the Memo fills it.
fn build_classic_notepad(ui: &mut Ui<()>, scheme: &str) {
    setup_classic_vm(ui, scheme);
    let mut form = ui
        .form()
        .caption("Untitled - Notepad")
        .position(44, 58)
        .size(600, 404)
        .icon(notepad_icon())
        .menu(vm_notepad_menu());
    add_notepad_document(&mut form, 341, mono_font());
}

/// The classic Notepad pose fills its client with the Memo, so the memo's scroll-bar size
/// box owns the window's bottom-right corner and carries the 12×12 grip. The capture has it
/// at window (582,386); the form sits at (44,58) in this harness.
#[test]
fn the_notepad_pose_puts_the_grip_in_the_memo_corner() {
    let mut h = Harness::<ClassicNotepadVm>::new(800, 600).expect("a GPU adapter");
    let image = h.render();
    // The glyph's top-right highlight.
    assert_eq!(
        image.pixel(44 + 593, 58 + 386),
        [0xff, 0xff, 0xff, 0xff],
        "the memo's size box shows the window grip"
    );
    // One pixel to its left is the plain size box face.
    assert_eq!(image.pixel(44 + 581, 58 + 386), [0xd4, 0xd0, 0xc8, 0xff],);
}

struct XpNotepadVm;

impl Application for XpNotepadVm {
    type Message = ();

    fn init(ui: &mut Ui<()>) -> Self {
        build_xp_notepad(ui, "Luna Blue", 0x4f7be9);
        XpNotepadVm
    }

    fn update(&mut self, _message: (), _ui: &mut Ui<()>) {}
}

struct XpNotepadOliveVm;

impl Application for XpNotepadOliveVm {
    type Message = ();

    fn init(ui: &mut Ui<()>) -> Self {
        build_xp_notepad(ui, "Luna Olive Green", 0x4f7be9);
        XpNotepadOliveVm
    }

    fn update(&mut self, _message: (), _ui: &mut Ui<()>) {}
}

struct XpNotepadSilverVm;

impl Application for XpNotepadSilverVm {
    type Message = ();

    fn init(ui: &mut Ui<()>) -> Self {
        build_xp_notepad(ui, "Luna Silver", 0x4f7be9);
        XpNotepadSilverVm
    }

    fn update(&mut self, _message: (), _ui: &mut Ui<()>) {}
}

// --- XP Mouse Properties, Buttons tab (blue / olive / silver) -------------------

// --- Dialog command buttons ------------------------------------------------------

/// Command-button geometry for the two dialog poses. Windows' dialog buttons are 50×14
/// dialog units: 73×21 at XP's 8 pt Tahoma in the Luna captures, 75×23 in the classic-style
/// captures (and VCL's 75×25 `TButton` default is a different, form-designer size).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Buttons {
    Luna,
    Classic,
}

impl Buttons {
    /// The OK/Cancel/Apply row at `y` (client coordinates).
    fn row(self, y: i32) -> [Rect; 3] {
        match self {
            Self::Luna => [
                Rect::new(156, y, 73, 21),
                Rect::new(237, y, 73, 21),
                Rect::new(318, y, 73, 21),
            ],
            Self::Classic => [
                Rect::new(155, y, 75, 23),
                Rect::new(236, y, 75, 23),
                Rect::new(317, y, 75, 23),
            ],
        }
    }

    /// The Run dialog's OK/Cancel/Browse row, right-aligned at the measured margins.
    fn run_row(self) -> [Rect; 3] {
        match self {
            Self::Luna => [
                Rect::new(94, 115, 73, 21),
                Rect::new(177, 115, 73, 21),
                Rect::new(260, 115, 73, 21),
            ],
            Self::Classic => [
                Rect::new(93, 114, 75, 23),
                Rect::new(174, 114, 75, 23),
                Rect::new(255, 114, 75, 23),
            ],
        }
    }
}

/// The Buttons tab's client layout, shared by Luna and the classic style (both have a
/// 398×423 client).
fn mouse_buttons_body(form: &mut bevel::FormBuilder<'_, ()>, buttons: Buttons) {
    form.add(
        TabControl::<()>::new()
            .tabs([
                "Buttons",
                "Pointers",
                "Pointer Options",
                "Wheel",
                "Hardware",
            ])
            .bounds(6, 7, 386, 380),
    );

    form.add(GroupBox::new("Button configuration").bounds(21, 41, 357, 114));
    form.add(CheckBox::new("Switch primary and secondary buttons").bounds(30, 60, 240, 17));
    form.add(
        Label::new(
            "Select this check box to make the button on the\n\
             right the one you use for primary functions such\n\
             as selecting and dragging.",
        )
        .bounds(30, 83, 240, 45),
    );
    // The empty picture stand-ins use fixed grays so they stay scheme-neutral; a themed
    // edge would take the scheme's highlight (blue on Olive/Silver).
    let mut mouse_picture = Canvas::new().bounds(303, 50, 74, 97);
    mouse_picture.draw(|drawing: &mut Drawing| {
        drawing.fill_rect(Rect::new(0, 0, 74, 97), Color::rgb(0xf5f4f0));
        drawing.fill_rect(Rect::new(0, 0, 74, 1), Color::rgb(0x808080));
        drawing.fill_rect(Rect::new(0, 0, 1, 97), Color::rgb(0x808080));
        drawing.fill_rect(Rect::new(0, 96, 74, 1), Color::rgb(0xffffff));
        drawing.fill_rect(Rect::new(73, 0, 1, 97), Color::rgb(0xffffff));
    });
    form.add(mouse_picture);

    form.add(GroupBox::new("Double-click speed").bounds(21, 158, 357, 106));
    form.add(
        Label::new(
            "Double-click the folder to test your setting. If the\n\
             folder does not open or close, try using a slower\n\
             setting.",
        )
        .bounds(30, 174, 240, 45),
    );
    form.add(Label::new("Speed:").bounds(30, 222, 45, 17));
    form.add(Label::new("Slow").bounds(78, 222, 35, 17));
    form.add(
        TrackBar::<()>::horizontal()
            .with_range(0, 10)
            .with_position(6)
            .frequency(1)
            .wide_channel(false)
            .tick_marks(TickMarks::BottomRight)
            .bounds(105, 223, 117, 30),
    );
    form.add(Label::new("Fast").bounds(222, 222, 40, 17));
    let mut folder = Canvas::new().bounds(307, 204, 60, 59);
    folder.draw(|drawing: &mut Drawing| {
        drawing.fill_rect(Rect::new(0, 0, 60, 59), Color::rgb(0xf5f4f0));
        drawing.fill_rect(Rect::new(0, 0, 60, 1), Color::rgb(0x808080));
        drawing.fill_rect(Rect::new(0, 0, 1, 59), Color::rgb(0x808080));
        drawing.fill_rect(Rect::new(0, 58, 60, 1), Color::rgb(0xffffff));
        drawing.fill_rect(Rect::new(59, 0, 1, 59), Color::rgb(0xffffff));
    });
    form.add(folder);

    form.add(GroupBox::new("ClickLock").bounds(21, 267, 357, 105));
    form.add(CheckBox::new("Turn on ClickLock").bounds(30, 285, 140, 17));
    let settings = if buttons == Buttons::Classic {
        Rect::new(271, 283, 95, 23)
    } else {
        Rect::new(272, 284, 93, 21)
    };
    form.add(
        Button::new("Settings...")
            .bounds(settings.x, settings.y, settings.width, settings.height)
            .enabled(false),
    );
    form.add(
        Label::new(
            "Enables you to highlight or drag without holding down the mouse\n\
             button. To set, briefly press the mouse button. To release, click the\n\
             mouse button again.",
        )
        .bounds(30, 310, 330, 45),
    );

    let [ok, cancel, apply] = buttons.row(if buttons == Buttons::Classic {
        393
    } else {
        394
    });
    form.add(
        Button::new("OK")
            .bounds(ok.x, ok.y, ok.width, ok.height)
            .default(true),
    );
    form.add(Button::new("Cancel").bounds(cancel.x, cancel.y, cancel.width, cancel.height));
    form.add(
        Button::new("Apply")
            .bounds(apply.x, apply.y, apply.width, apply.height)
            .enabled(false),
    );
}

fn build_xp_mouse(ui: &mut Ui<()>, scheme: &str, desktop: u32, x: i32, y: i32) {
    setup_xp_vm(ui, scheme, desktop);
    let mut form = ui
        .form()
        .caption("Mouse Properties")
        .position(x, y)
        .size(404, 455)
        .border(BorderStyle::Dialog)
        .help(true);
    mouse_buttons_body(&mut form, Buttons::Luna);
}

/// The classic-style property sheet: same client, a 3 px dialog frame and an 18 px caption,
/// so the window is 404×448 instead of Luna's 404×455.
fn build_classic_mouse(ui: &mut Ui<()>, scheme: &str, x: i32, y: i32) {
    setup_classic_vm(ui, scheme);
    let mut form = ui
        .form()
        .caption("Mouse Properties")
        .position(x, y)
        .size(404, 448)
        .border(BorderStyle::Dialog)
        .help(true);
    mouse_buttons_body(&mut form, Buttons::Classic);
}

struct XpMouseBlue;

impl Application for XpMouseBlue {
    type Message = ();

    fn init(ui: &mut Ui<()>) -> Self {
        build_xp_mouse(ui, "Luna Blue", 0x487aeb, 66, 87);
        XpMouseBlue
    }

    fn update(&mut self, _message: (), _ui: &mut Ui<()>) {}
}

struct XpMouseOlive;

impl Application for XpMouseOlive {
    type Message = ();

    fn init(ui: &mut Ui<()>) -> Self {
        build_xp_mouse(ui, "Luna Olive Green", 0x487aeb, 66, 87);
        XpMouseOlive
    }

    fn update(&mut self, _message: (), _ui: &mut Ui<()>) {}
}

struct XpMouseSilver;

impl Application for XpMouseSilver {
    type Message = ();

    fn init(ui: &mut Ui<()>) -> Self {
        build_xp_mouse(ui, "Luna Silver", 0x4d7eec, 44, 58);
        XpMouseSilver
    }

    fn update(&mut self, _message: (), _ui: &mut Ui<()>) {}
}

// --- XP Mouse Properties, Pointer Options tab -----------------------------------

/// The Pointer Options tab's client layout, shared by Luna and the classic style.
fn pointer_options_body(form: &mut bevel::FormBuilder<'_, ()>, buttons: Buttons) {
    let tabs = form.add(
        TabControl::<()>::new()
            .tabs([
                "Buttons",
                "Pointers",
                "Pointer Options",
                "Wheel",
                "Hardware",
            ])
            .bounds(6, 7, 386, 380),
    );
    form.ui()[tabs].set_selected_index(2);

    form.add(GroupBox::new("Motion").bounds(21, 40, 357, 98));
    let mut pointer = Canvas::new().bounds(30, 60, 52, 40);
    pointer.draw(|drawing: &mut Drawing| {
        for i in 0..4 {
            line_of(
                drawing,
                Point::new(20 - i * 3, 6 + i * 2),
                Point::new(6, 18 + i * 2),
                Color::rgb(0xc00000),
            );
        }
        drawing.fill_rect(Rect::new(24, 12, 5, 18), Color::rgb(0xffffff));
        drawing.frame_rect(Rect::new(24, 12, 5, 18), Color::rgb(0x000000));
    });
    form.add(pointer);
    form.add(Label::new("Select a pointer speed:").bounds(76, 60, 160, 17));
    form.add(Label::new("Slow").bounds(76, 88, 35, 17));
    form.add(
        TrackBar::<()>::horizontal()
            .with_range(0, 10)
            .with_position(5)
            .frequency(1)
            .wide_channel(false)
            .tick_marks(TickMarks::BottomRight)
            .bounds(102, 82, 120, 30),
    );
    form.add(Label::new("Fast").bounds(232, 88, 40, 17));
    form.add(
        CheckBox::new("Enhance pointer precision")
            .checked(true)
            .bounds(73, 114, 194, 17),
    );

    form.add(GroupBox::new("Snap To").bounds(21, 145, 357, 61));
    let mut snap = Canvas::new().bounds(29, 161, 38, 42);
    snap.draw(|drawing: &mut Drawing| {
        drawing.fill_rect(Rect::new(0, 0, 20, 20), Color::rgb(0xc8c8c8));
        drawing.frame_rect(Rect::new(0, 0, 20, 20), Color::rgb(0x808080));
        drawing.fill_rect(Rect::new(20, 20, 10, 14), Color::rgb(0xffffff));
        drawing.frame_rect(Rect::new(20, 20, 10, 14), Color::rgb(0));
    });
    form.add(snap);
    form.add(
        CheckBox::new("Automatically move pointer to the default button in a")
            .bounds(73, 163, 324, 17),
    );
    form.add(Label::new("dialog box").bounds(96, 177, 100, 17));

    form.add(GroupBox::new("Visibility").bounds(21, 214, 357, 158));
    let mut trails = Canvas::new().bounds(29, 261, 40, 38);
    trails.draw(|drawing: &mut Drawing| {
        for i in 0..3 {
            drawing.fill_rect(Rect::new(6 + i * 7, 4, 4, 18), Color::rgb(0x404040));
        }
        drawing.fill_rect(Rect::new(2, 26, 30, 4), Color::rgb(0x808080));
    });
    form.add(trails);
    form.add(CheckBox::new("Display pointer trails").bounds(77, 236, 170, 17));
    form.add(Label::new("Short").bounds(76, 261, 35, 17).enabled(false));
    form.add(
        TrackBar::<()>::horizontal()
            .with_range(0, 10)
            .with_position(10)
            .frequency(2)
            .wide_channel(false)
            .tick_marks(TickMarks::BottomRight)
            .enabled(false)
            .bounds(102, 256, 119, 30),
    );
    form.add(Label::new("Long").bounds(226, 261, 35, 17).enabled(false));
    let mut hide = Canvas::new().bounds(29, 296, 40, 34);
    hide.draw(|drawing: &mut Drawing| {
        drawing.fill_rect(Rect::new(6, 2, 4, 24), Color::rgb(0x404040));
        drawing.fill_rect(Rect::new(10, 22, 12, 4), Color::rgb(0x808080));
    });
    form.add(hide);
    form.add(
        CheckBox::new("Hide pointer while typing")
            .checked(true)
            .bounds(77, 296, 190, 17),
    );
    let mut locate = Canvas::new().bounds(29, 337, 40, 40);
    locate.draw(|drawing: &mut Drawing| {
        circle(drawing, 20, 20, 15, Color::rgb(0x008000));
        circle(drawing, 20, 20, 10, Color::rgb(0x008000));
        drawing.fill_rect(Rect::new(18, 8, 4, 24), Color::rgb(0x008000));
    });
    form.add(locate);
    form.add(
        CheckBox::new("Show location of pointer when I press the CTRL key")
            .bounds(77, 337, 320, 17),
    );

    let [ok, cancel, apply] = buttons.row(if buttons == Buttons::Classic {
        393
    } else {
        394
    });
    form.add(
        Button::new("OK")
            .bounds(ok.x, ok.y, ok.width, ok.height)
            .default(true),
    );
    form.add(Button::new("Cancel").bounds(cancel.x, cancel.y, cancel.width, cancel.height));
    form.add(
        Button::new("Apply")
            .bounds(apply.x, apply.y, apply.width, apply.height)
            .enabled(false),
    );
}

fn build_xp_pointer_options(ui: &mut Ui<()>, scheme: &str, desktop: u32, x: i32, y: i32) {
    setup_xp_vm(ui, scheme, desktop);
    let mut form = ui
        .form()
        .caption("Mouse Properties")
        .position(x, y)
        .size(404, 455)
        .border(BorderStyle::Dialog)
        .help(true);
    pointer_options_body(&mut form, Buttons::Luna);
}

fn build_classic_pointer_options(ui: &mut Ui<()>, scheme: &str, x: i32, y: i32) {
    setup_classic_vm(ui, scheme);
    let mut form = ui
        .form()
        .caption("Mouse Properties")
        .position(x, y)
        .size(404, 448)
        .border(BorderStyle::Dialog)
        .help(true);
    pointer_options_body(&mut form, Buttons::Classic);
}

struct XpPointerOptionsVm;

impl Application for XpPointerOptionsVm {
    type Message = ();

    fn init(ui: &mut Ui<()>) -> Self {
        build_xp_pointer_options(ui, "Luna Blue", 0x4e7fef, 88, 111);
        XpPointerOptionsVm
    }

    fn update(&mut self, _message: (), _ui: &mut Ui<()>) {}
}

struct XpPointerOptionsOliveVm;

impl Application for XpPointerOptionsOliveVm {
    type Message = ();

    fn init(ui: &mut Ui<()>) -> Self {
        build_xp_pointer_options(ui, "Luna Olive Green", 0x487aeb, 66, 87);
        XpPointerOptionsOliveVm
    }

    fn update(&mut self, _message: (), _ui: &mut Ui<()>) {}
}

struct XpPointerOptionsSilverVm;

impl Application for XpPointerOptionsSilverVm {
    type Message = ();

    fn init(ui: &mut Ui<()>) -> Self {
        build_xp_pointer_options(ui, "Luna Silver", 0x4d7eec, 44, 58);
        XpPointerOptionsSilverVm
    }

    fn update(&mut self, _message: (), _ui: &mut Ui<()>) {}
}

// --- XP Display Properties, Appearance tab --------------------------------------

fn draw_xp_appearance_preview(drawing: &mut Drawing) {
    // Measured from xp/08-display-appearance.crop.png: a 354x189 sunken preview whose
    // desktop is (0,78,152), with an inactive lavender window, a Luna active window, the
    // message-box sample and the right scroll bar. Colors and rectangles are measured;
    // the glyphs are bevel's own text.
    drawing.fill_rect(Rect::new(0, 0, 354, 189), Color::rgb(0xe8e5d8));
    drawing.fill_rect(Rect::new(1, 1, 352, 187), Color::rgb(0xaca899));
    drawing.fill_rect(Rect::new(2, 2, 350, 185), Color::rgb(0x716f64));
    drawing.fill_rect(Rect::new(3, 3, 347, 185), Color::rgb(0x004e98));
    // Inactive window behind: lavender frame, lighter caption, white client.
    drawing.fill_rect(Rect::new(14, 12, 306, 138), Color::rgb(0x7a96df));
    drawing.fill_rect(Rect::new(16, 14, 302, 22), Color::rgb(0x9ab4e9));
    drawing.fill_rect(Rect::new(16, 36, 302, 112), Color::rgb(0xffffff));
    for (x, c) in [(268, 0xd4d0c8), (286, 0xd4d0c8), (304, 0xd44a3a)] {
        drawing.fill_rect(Rect::new(x, 17, 12, 12), Color::rgb(c));
        drawing.frame_rect(Rect::new(x, 17, 12, 12), Color::rgb(0xffffff));
    }
    drawing.text(Point::new(30, 19), "Inactive Window", Color::rgb(0xd8d8d8));
    // Active window: Luna blue frame, gradient caption and a white client.
    drawing.fill_rect(Rect::new(24, 36, 318, 128), Color::rgb(0x0055e5));
    drawing.fill_rect(Rect::new(24, 36, 318, 2), Color::rgb(0x0073fd));
    drawing.fill_rect(Rect::new(24, 38, 318, 3), Color::rgb(0x0372ff));
    drawing.fill_rect(Rect::new(24, 41, 318, 8), Color::rgb(0x0055e5));
    drawing.fill_rect(Rect::new(24, 49, 318, 6), Color::rgb(0x005aee));
    drawing.fill_rect(Rect::new(24, 55, 318, 6), Color::rgb(0x026afe));
    drawing.fill_rect(Rect::new(24, 61, 318, 2), Color::rgb(0x0065fd));
    drawing.fill_rect(Rect::new(27, 63, 312, 98), Color::rgb(0xffffff));
    drawing.text(Point::new(62, 50), "Active Window", Color::rgb(0xffffff));
    for (x, c) in [(274, 0x3f8bf0), (292, 0x3f8bf0), (310, 0xe05050)] {
        drawing.fill_rect(Rect::new(x, 40, 13, 13), Color::rgb(c));
        drawing.frame_rect(Rect::new(x, 40, 13, 13), Color::rgb(0xffffff));
    }
    drawing.text(Point::new(30, 68), "Window Text", Color::rgb(0x000000));
    // Message box sample: Luna caption over the face body, with the default OK button.
    drawing.fill_rect(Rect::new(104, 72, 144, 78), Color::rgb(0x0055e5));
    drawing.fill_rect(Rect::new(104, 72, 144, 2), Color::rgb(0x0372ff));
    drawing.fill_rect(Rect::new(104, 74, 144, 9), Color::rgb(0x0055e5));
    drawing.fill_rect(Rect::new(104, 83, 144, 5), Color::rgb(0x005aee));
    drawing.fill_rect(Rect::new(104, 88, 144, 4), Color::rgb(0x026afe));
    drawing.fill_rect(Rect::new(107, 92, 138, 55), Color::rgb(0xece9d8));
    drawing.text(Point::new(110, 77), "Message Box", Color::rgb(0xffffff));
    drawing.fill_rect(Rect::new(229, 76, 13, 13), Color::rgb(0xe05050));
    drawing.frame_rect(Rect::new(229, 76, 13, 13), Color::rgb(0xffffff));
    drawing.fill_rect(Rect::new(139, 106, 76, 21), Color::rgb(0x89ade4));
    drawing.fill_rect(Rect::new(140, 107, 74, 19), Color::rgb(0xbcd4f6));
    drawing.fill_rect(Rect::new(141, 108, 72, 17), Color::rgb(0xf5f5f1));
    drawing.text(Point::new(170, 111), "OK", Color::rgb(0x000000));
    // Scroll bar at the right: white track, blue arrows and a raised thumb.
    drawing.fill_rect(Rect::new(321, 69, 21, 98), Color::rgb(0xffffff));
    for y in [69, 148] {
        drawing.fill_rect(Rect::new(322, y, 19, 19), Color::rgb(0xe6eefc));
        drawing.frame_rect(Rect::new(322, y, 19, 19), Color::rgb(0x8ba4cf));
        let mid = y + 9;
        for i in 0..4 {
            drawing.fill_rect(
                Rect::new(328 - i, mid - 3 + i, 7 + 2 * i, 1),
                Color::rgb(0x4d6185),
            );
        }
    }
    drawing.fill_rect(Rect::new(323, 92, 17, 50), Color::rgb(0xcfdcf5));
    drawing.frame_rect(Rect::new(323, 92, 17, 50), Color::rgb(0x7c9fd3));
    for y in [99, 103, 107] {
        drawing.fill_rect(Rect::new(327, y, 9, 1), Color::rgb(0xeef4fe));
        drawing.fill_rect(Rect::new(327, y + 1, 9, 1), Color::rgb(0x8cb0f8));
    }
}

/// The Appearance tab's client layout. Only the preview art and the two combo texts differ
/// between Luna and the classic style (the client is 398×423 in both).
fn appearance_body(
    form: &mut bevel::FormBuilder<'_, ()>,
    preview: fn(&mut Drawing),
    style: &str,
    scheme: &str,
    buttons: Buttons,
) {
    let tabs = form.add(
        TabControl::<()>::new()
            .tabs([
                "Themes",
                "Desktop",
                "Screen Saver",
                "Appearance",
                "Settings",
            ])
            .bounds(6, 7, 386, 380),
    );
    form.ui()[tabs].set_selected_index(3);
    let mut sample = Canvas::new().bounds(23, 39, 354, 189);
    sample.draw(preview);
    form.add(sample);

    form.add(Label::new("Windows and buttons:").bounds(21, 242, 160, 17));
    let style_combo = form.add(
        ComboBox::<()>::new()
            .style(ComboStyle::DropDownList)
            .items([style])
            .with_selected(0)
            .bounds(21, 258, 197, 21),
    );
    form.ui().focus(style_combo);
    form.add(Label::new("Color scheme:").bounds(21, 287, 120, 17));
    form.add(
        ComboBox::<()>::new()
            .style(ComboStyle::DropDownList)
            .items([scheme])
            .with_selected(0)
            .bounds(21, 304, 197, 21),
    );
    form.add(Label::new("Font size:").bounds(21, 327, 100, 17));
    form.add(
        ComboBox::<()>::new()
            .style(ComboStyle::DropDownList)
            .items(["Normal"])
            .with_selected(0)
            .bounds(21, 351, 197, 21),
    );
    let (effects, advanced) = match buttons {
        Buttons::Luna => (Rect::new(296, 323, 81, 21), Rect::new(296, 352, 81, 21)),
        Buttons::Classic => (Rect::new(295, 322, 83, 23), Rect::new(295, 351, 83, 23)),
    };
    form.add(Button::new("Effects...").bounds(effects.x, effects.y, effects.width, effects.height));
    form.add(Button::new("Advanced").bounds(
        advanced.x,
        advanced.y,
        advanced.width,
        advanced.height,
    ));

    let [ok, cancel, apply] = buttons.row(if buttons == Buttons::Classic {
        393
    } else {
        394
    });
    form.add(
        Button::new("OK")
            .bounds(ok.x, ok.y, ok.width, ok.height)
            .default(true),
    );
    form.add(Button::new("Cancel").bounds(cancel.x, cancel.y, cancel.width, cancel.height));
    form.add(
        Button::new("Apply")
            .bounds(apply.x, apply.y, apply.width, apply.height)
            .enabled(false),
    );
}

/// A classic-style appearance sample: the same sunken preview with gray sample windows and
/// the Windows Standard scheme's navy caption (0a246a→a6caf0) over a #3a6ea5 desktop.
/// Rectangles are measured from `08-display-appearance.crop.png`; the glyphs are bevel's.
fn draw_classic_appearance_preview(drawing: &mut Drawing) {
    drawing.fill_rect(Rect::new(0, 0, 354, 189), Color::rgb(0xd4d0c8));
    drawing.frame_rect(Rect::new(1, 1, 352, 187), Color::rgb(0x404040));
    drawing.fill_rect(Rect::new(2, 2, 350, 185), Color::rgb(0x3a6ea5));
    // Inactive window behind (14,10): gray 3-D frame and an 80→c0 caption gradient.
    drawing.fill_rect(Rect::new(14, 10, 306, 130), Color::rgb(0xd4d0c8));
    for i in 0..6 {
        let t = i as f32 / 5.0;
        let mix = |a: u8, b: u8| (a as f32 + (b as f32 - a as f32) * t) as u32;
        let color = Color::rgb(mix(0x80, 0xc0) << 16 | mix(0x80, 0xc0) << 8 | mix(0x80, 0xc0));
        drawing.fill_rect(Rect::new(16 + i * 50, 12, 51, 17), color);
    }
    drawing.fill_rect(Rect::new(16, 29, 302, 109), Color::rgb(0xffffff));
    drawing.text(Point::new(24, 16), "Inactive Window", Color::rgb(0xc0c0c0));
    for x in [262, 280, 298] {
        drawing.fill_rect(Rect::new(x, 14, 15, 13), Color::rgb(0xd4d0c8));
        drawing.frame_rect(Rect::new(x, 14, 15, 13), Color::rgb(0x000000));
    }
    // Active window (26,33): navy gradient caption, face frame, white client, menu bar.
    drawing.fill_rect(Rect::new(26, 33, 318, 140), Color::rgb(0xd4d0c8));
    for i in 0..6 {
        let t = i as f32 / 5.0;
        let mix = |a: u8, b: u8| (a as f32 + (b as f32 - a as f32) * t) as u32;
        let color = Color::rgb(mix(0x0a, 0xa6) << 16 | mix(0x24, 0xca) << 8 | mix(0x6a, 0xf0));
        drawing.fill_rect(Rect::new(29 + i * 52, 36, 53, 17), color);
    }
    drawing.text(Point::new(34, 40), "Active Window", Color::rgb(0xffffff));
    for x in [296, 314, 332] {
        drawing.fill_rect(Rect::new(x, 39, 15, 13), Color::rgb(0xd4d0c8));
        drawing.frame_rect(Rect::new(x, 39, 15, 13), Color::rgb(0x000000));
    }
    drawing.fill_rect(Rect::new(29, 53, 312, 19), Color::rgb(0xd4d0c8));
    drawing.fill_rect(Rect::new(29, 73, 300, 84), Color::rgb(0xffffff));
    drawing.text(Point::new(34, 76), "Window Text", Color::rgb(0x000000));
    // Message box sample (104,72): navy caption over a face body and a default OK.
    drawing.fill_rect(Rect::new(104, 72, 144, 78), Color::rgb(0xd4d0c8));
    for i in 0..4 {
        let t = i as f32 / 3.0;
        let mix = |a: u8, b: u8| (a as f32 + (b as f32 - a as f32) * t) as u32;
        let color = Color::rgb(mix(0x0a, 0xa6) << 16 | mix(0x24, 0xca) << 8 | mix(0x6a, 0xf0));
        drawing.fill_rect(Rect::new(107 + i * 36, 75, 36, 17), color);
    }
    drawing.text(Point::new(112, 79), "Message Box", Color::rgb(0xffffff));
    drawing.fill_rect(Rect::new(139, 112, 76, 21), Color::rgb(0xd4d0c8));
    drawing.frame_rect(Rect::new(139, 112, 76, 21), Color::rgb(0x000000));
    drawing.text(Point::new(168, 116), "OK", Color::rgb(0x000000));
    // The active window's scroll bar on its right edge, classic gray track and thumb.
    drawing.fill_rect(Rect::new(321, 69, 21, 98), Color::rgb(0xd4d0c8));
    for y in [69, 148] {
        drawing.fill_rect(Rect::new(322, y, 19, 19), Color::rgb(0xd4d0c8));
        drawing.frame_rect(Rect::new(322, y, 19, 19), Color::rgb(0x808080));
    }
    drawing.fill_rect(Rect::new(323, 92, 17, 50), Color::rgb(0xd4d0c8));
    drawing.frame_rect(Rect::new(323, 92, 17, 50), Color::rgb(0x000000));
}

struct XpDisplayAppearanceVm;

impl Application for XpDisplayAppearanceVm {
    type Message = ();

    fn init(ui: &mut Ui<()>) -> Self {
        setup_xp_vm(ui, "Luna Blue", 0x5d8ced);
        let mut form = ui
            .form()
            .caption("Display Properties")
            .position(22, 29)
            .size(404, 455)
            .border(BorderStyle::Dialog)
            .help(true);
        appearance_body(
            &mut form,
            draw_xp_appearance_preview,
            "Windows XP style",
            "Default (blue)",
            Buttons::Luna,
        );
        XpDisplayAppearanceVm
    }

    fn update(&mut self, _message: (), _ui: &mut Ui<()>) {}
}

struct ClassicDisplayAppearanceVm;

impl Application for ClassicDisplayAppearanceVm {
    type Message = ();

    fn init(ui: &mut Ui<()>) -> Self {
        setup_classic_vm(ui, "Windows Standard");
        let mut form = ui
            .form()
            .caption("Display Properties")
            .position(22, 29)
            .size(404, 448)
            .border(BorderStyle::Dialog)
            .help(true);
        appearance_body(
            &mut form,
            draw_classic_appearance_preview,
            "Windows Classic style",
            "Windows Standard",
            Buttons::Classic,
        );
        ClassicDisplayAppearanceVm
    }

    fn update(&mut self, _message: (), _ui: &mut Ui<()>) {}
}

// --- XP / Vista message boxes ---------------------------------------------------

fn message_box_form<'a>(
    ui: &'a mut Ui<()>,
    caption: &str,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
) -> bevel::FormBuilder<'a, ()> {
    ui.form()
        .caption(caption)
        .position(x, y)
        .size(w, h)
        .border(BorderStyle::Dialog)
}

fn add_warning_message(
    form: &mut bevel::FormBuilder<'_, ()>,
    icon: Rect,
    text_x: i32,
    text_y: i32,
    button: Rect,
) -> bevel::Handle<Button<()>> {
    let mut warning = Canvas::new().bounds(icon.x, icon.y, icon.width, icon.height);
    warning.draw(move |drawing: &mut Drawing| {
        warning_triangle(drawing, 0, 0, icon.width, icon.height);
    });
    form.add(warning);
    form.add(
        Label::new("Reference message box")
            .bounds(text_x, text_y, icon.width + 120, 17)
            .show_accel_char(false),
    );
    form.add(
        Button::new("OK")
            .bounds(button.x, button.y, button.width, button.height)
            .default(true),
    )
}

struct XpMessageBoxVm;

impl Application for XpMessageBoxVm {
    type Message = ();

    fn init(ui: &mut Ui<()>) -> Self {
        setup_xp_vm(ui, "Luna Blue", 0x6f99eb);
        let mut form = message_box_form(ui, "HTML Application", 308, 250, 191, 126);
        let _ = add_warning_message(
            &mut form,
            Rect::new(11, 12, 28, 29),
            61,
            20,
            Rect::new(57, 61, 73, 21),
        );
        XpMessageBoxVm
    }

    fn update(&mut self, _message: (), _ui: &mut Ui<()>) {}
}

// --- XP Date and Time -----------------------------------------------------------

fn draw_calendar(drawing: &mut Drawing, selected_day: u32) {
    drawing.fill_rect(Rect::new(0, 0, 159, 128), Color::rgb(0xffffff));
    drawing.frame_rect(Rect::new(0, 0, 159, 128), Color::rgb(0x7f9db9));
    drawing.fill_rect(Rect::new(1, 1, 157, 18), Color::rgb(0xc8d6ea));
    let names = ["S", "M", "T", "W", "T", "F", "S"];
    for (i, name) in names.iter().enumerate() {
        drawing.text(
            Point::new(10 + i as i32 * 22, 4),
            *name,
            Color::rgb(0x303030),
        );
    }
    // December 2026 starts on a Tuesday.
    let mut day = 1;
    for row in 0..5 {
        for col in 0..7 {
            if row == 0 && col < 2 {
                continue;
            }
            if day > 31 {
                break;
            }
            let x = 8 + col * 22;
            let y = 24 + row * 22;
            if day == selected_day {
                drawing.fill_rect(Rect::new(x - 3, y - 2, 17, 17), Color::rgb(0x0a246a));
                drawing.text(Point::new(x, y + 1), day.to_string(), Color::rgb(0xffffff));
            } else {
                drawing.text(Point::new(x, y + 1), day.to_string(), Color::rgb(0x000000));
            }
            day += 1;
        }
    }
}

fn draw_clock(drawing: &mut Drawing, size: i32, hour: f64, minute: f64, second: f64) {
    let c = size / 2;
    circle(drawing, c, c, c - 4, Color::rgb(0x808080));
    circle(drawing, c, c, c - 6, Color::rgb(0xd0d0d0));
    for tick in 0..60 {
        let angle = tick as f64 * std::f64::consts::TAU / 60.0;
        let (sin, cos) = angle.sin_cos();
        let outer = (c - 8) as f64;
        let inner = if tick % 5 == 0 {
            (c - 16) as f64
        } else {
            (c - 11) as f64
        };
        let color = if tick % 5 == 0 {
            Color::rgb(0x606060)
        } else {
            Color::rgb(0xa0a0a0)
        };
        drawing.line(
            Point::new(c + (sin * inner) as i32, c - (cos * inner) as i32),
            Point::new(c + (sin * outer) as i32, c - (cos * outer) as i32),
            color,
        );
    }
    let hand = |drawing: &mut Drawing, angle: f64, length: f64, color: Color| {
        let (sin, cos) = angle.sin_cos();
        drawing.line(
            Point::new(c, c),
            Point::new(c + (sin * length) as i32, c - (cos * length) as i32),
            color,
        );
    };
    // The capture's hands.
    let hour = (hour + minute / 60.0) / 12.0 * std::f64::consts::TAU;
    let minute = minute / 60.0 * std::f64::consts::TAU;
    let second = second / 60.0 * std::f64::consts::TAU;
    hand(drawing, hour, (c - 34) as f64, Color::rgb(0x008080));
    hand(drawing, minute, (c - 22) as f64, Color::rgb(0x008080));
    hand(drawing, second, (c - 18) as f64, Color::rgb(0x000000));
    drawing.fill_rect(Rect::new(c - 2, c - 2, 4, 4), Color::rgb(0x404040));
}

/// The Vista capture's photorealistic clock: a pale blue face, a 3-D rim and 10:58:22 hands.
fn draw_clock_vista(drawing: &mut Drawing, size: i32) {
    let c = size / 2;
    let r = c - 4;
    for y in 3..size - 3 {
        let dy = (y - c) as f32;
        let half = ((r * r) as f32 - dy * dy).max(0.0).sqrt() as i32;
        let t = (y - 3) as f32 / (size - 6) as f32;
        let shade = |top: u8, bottom: u8| -> u8 {
            (f32::from(top) + (f32::from(bottom) - f32::from(top)) * t) as u8
        };
        let (red, green, blue) = (shade(248, 219), shade(251, 232), shade(253, 241));
        drawing.fill_rect(
            Rect::new(c - half, y, half * 2, 1),
            Color::rgb(u32::from(red) << 16 | u32::from(green) << 8 | u32::from(blue)),
        );
    }
    circle(drawing, c, c, r, Color::rgb(0x8d9aa6));
    circle(drawing, c, c, r - 1, Color::rgb(0xffffff));
    circle(drawing, c, c, r - 2, Color::rgb(0xc8d6e2));
    circle(drawing, c, c, r - 3, Color::rgb(0xf4f8fb));
    for tick in 0..60 {
        let angle = tick as f64 * std::f64::consts::TAU / 60.0;
        let (sin, cos) = angle.sin_cos();
        let outer = (r - 4) as f64;
        let inner = if tick % 5 == 0 {
            (r - 12) as f64
        } else {
            (r - 7) as f64
        };
        let color = if tick % 5 == 0 {
            Color::rgb(0x5d6a76)
        } else {
            Color::rgb(0xa8b4be)
        };
        drawing.line(
            Point::new(c + (sin * inner) as i32, c - (cos * inner) as i32),
            Point::new(c + (sin * outer) as i32, c - (cos * outer) as i32),
            color,
        );
    }
    let hand = |drawing: &mut Drawing, angle: f64, length: f64, color: Color| {
        let (sin, cos) = angle.sin_cos();
        drawing.line(
            Point::new(c, c),
            Point::new(c + (sin * length) as i32, c - (cos * length) as i32),
            color,
        );
    };
    let hour = (10.0 + 58.0 / 60.0) / 12.0 * std::f64::consts::TAU;
    let minute = 58.0 / 60.0 * std::f64::consts::TAU;
    let second = 22.0 / 60.0 * std::f64::consts::TAU;
    hand(drawing, hour, (c - 34) as f64, Color::rgb(0x66727e));
    hand(drawing, minute, (c - 18) as f64, Color::rgb(0x66727e));
    hand(drawing, second, (c - 12) as f64, Color::rgb(0xb07050));
    drawing.fill_rect(Rect::new(c - 2, c - 2, 4, 4), Color::rgb(0x404040));
}

/// The capture's calendar selection and clock hands. The XP Luna capture shows 10:04:01 PM
/// on the 12th; the classic-style capture 4:12:08 AM on the 14th.
#[derive(Clone, Copy)]
struct DateTimePose {
    selected_day: u32,
    time: &'static str,
    hour: f64,
    minute: f64,
    second: f64,
}

const XP_DATE_TIME: DateTimePose = DateTimePose {
    selected_day: 12,
    time: "10:04:01 PM",
    hour: 10.0,
    minute: 4.0,
    second: 1.0,
};

const CLASSIC_DATE_TIME: DateTimePose = DateTimePose {
    selected_day: 14,
    time: "4:12:08 AM",
    hour: 4.0,
    minute: 12.0,
    second: 8.0,
};

/// The Date & Time tab's client layout, shared by Luna and the classic style (both have a
/// 398×316 client). `pose` carries the capture's selected day and clock time, which differ
/// between the Luna and classic-style references.
fn date_time_body(form: &mut bevel::FormBuilder<'_, ()>, buttons: Buttons, pose: DateTimePose) {
    form.add(
        TabControl::<()>::new()
            .tabs(["Date & Time", "Time Zone", "Internet Time"])
            .bounds(6, 7, 386, 273),
    );
    form.add(GroupBox::new("Date").bounds(20, 38, 183, 204));
    form.add(GroupBox::new("Time").bounds(213, 38, 173, 204));
    form.add(
        ComboBox::<()>::new()
            .style(ComboStyle::DropDownList)
            .items(["December"])
            .with_selected(0)
            .bounds(27, 57, 75, 21),
    );
    // The real spin widget: its 63 px field plus the 16 px up-down buddy match the
    // capture's year field and spinner exactly (the text is left-aligned, the capture's
    // centered).
    form.add(
        SpinEdit::<()>::new()
            .range(0, 9999)
            .with_value(2026)
            .bounds(112, 57, 79, 21),
    );
    let mut calendar = Canvas::new().bounds(28, 82, 159, 128);
    calendar.draw(move |drawing: &mut Drawing| draw_calendar(drawing, pose.selected_day));
    form.add(calendar);
    let mut clock = Canvas::new().bounds(238, 46, 124, 132);
    clock.draw(move |drawing: &mut Drawing| {
        draw_clock(drawing, 124, pose.hour, pose.minute, pose.second)
    });
    form.add(clock);
    form.add(Edit::new(pose.time).bounds(249, 200, 86, 20));
    let mut time_spin = Canvas::new().bounds(335, 200, 18, 20);
    time_spin.draw(|drawing: &mut Drawing| {
        drawing.fill_rect(Rect::new(0, 0, 17, 21), Color::rgb(0xf5f4f0));
        drawing.edge(Rect::new(0, 0, 17, 21), EdgeStyle::Raised);
        drawing.fill_rect(Rect::new(6, 5, 5, 4), Color::rgb(0x404040));
        drawing.fill_rect(Rect::new(6, 12, 5, 4), Color::rgb(0x404040));
    });
    form.add(time_spin);
    form.add(Label::new("Current time zone:  Eastern Standard Time").bounds(16, 250, 340, 17));
    let [ok, cancel, apply] = buttons.row(if buttons == Buttons::Classic {
        286
    } else {
        287
    });
    form.add(
        Button::new("OK")
            .bounds(ok.x, ok.y, ok.width, ok.height)
            .default(true),
    );
    form.add(Button::new("Cancel").bounds(cancel.x, cancel.y, cancel.width, cancel.height));
    form.add(
        Button::new("Apply")
            .bounds(apply.x, apply.y, apply.width, apply.height)
            .enabled(false),
    );
}

struct XpDateTimeVm;

impl Application for XpDateTimeVm {
    type Message = ();

    fn init(ui: &mut Ui<()>) -> Self {
        setup_xp_vm(ui, "Luna Blue", 0x4c7bee);
        let mut form = ui
            .form()
            .caption("Date and Time Properties")
            .position(88, 116)
            .size(404, 348)
            .border(BorderStyle::Dialog)
            .help(true);
        date_time_body(&mut form, Buttons::Luna, XP_DATE_TIME);
        XpDateTimeVm
    }

    fn update(&mut self, _message: (), _ui: &mut Ui<()>) {}
}

struct ClassicDateTimeVm;

impl Application for ClassicDateTimeVm {
    type Message = ();

    fn init(ui: &mut Ui<()>) -> Self {
        setup_classic_vm(ui, "Windows Standard");
        let mut form = ui
            .form()
            .caption("Date and Time Properties")
            .position(110, 110)
            .size(404, 341)
            .border(BorderStyle::Dialog)
            .help(true);
        date_time_body(&mut form, Buttons::Classic, CLASSIC_DATE_TIME);
        ClassicDateTimeVm
    }

    fn update(&mut self, _message: (), _ui: &mut Ui<()>) {}
}

// --- XP Run ---------------------------------------------------------------------

/// The Run dialog's client layout, shared by Luna and the classic style (both have a
/// 341×154 client).
fn run_body(form: &mut bevel::FormBuilder<'_, ()>, buttons: Buttons) {
    let mut icon = Canvas::new().bounds(7, 14, 34, 32);
    icon.draw(|drawing: &mut Drawing| run_icon(drawing, 2, 2));
    form.add(icon);
    form.add(
        Label::new(
            "Type the name of a program, folder, document, or\n\
             Internet resource, and Windows will open it for you.",
        )
        .bounds(54, 18, 285, 34),
    );
    form.add(Label::new("Open:").bounds(9, 64, 40, 17));
    form.add(
        ComboBox::<()>::new()
            .items(["notepad"])
            .with_selected(0)
            .bounds(54, 60, 275, 21),
    );
    let [ok, cancel, browse] = buttons.run_row();
    form.add(
        Button::new("OK")
            .bounds(ok.x, ok.y, ok.width, ok.height)
            .default(true),
    );
    form.add(Button::new("Cancel").bounds(cancel.x, cancel.y, cancel.width, cancel.height));
    form.add(Button::new("&Browse...").bounds(browse.x, browse.y, browse.width, browse.height));
}

struct XpRunVm;

impl Application for XpRunVm {
    type Message = ();

    fn init(ui: &mut Ui<()>) -> Self {
        setup_xp_vm(ui, "Luna Blue", 0x6f931a);
        let mut form = ui
            .form()
            .caption("Run")
            .position(3, 380)
            .size(347, 186)
            .border(BorderStyle::Dialog)
            .help(true);
        run_body(&mut form, Buttons::Luna);
        XpRunVm
    }

    fn update(&mut self, _message: (), _ui: &mut Ui<()>) {}
}

struct ClassicRunVm;

impl Application for ClassicRunVm {
    type Message = ();

    fn init(ui: &mut Ui<()>) -> Self {
        setup_classic_vm(ui, "Windows Standard");
        let mut form = ui
            .form()
            .caption("Run")
            .position(5, 389)
            .size(347, 179)
            .border(BorderStyle::Dialog)
            .help(true);
        run_body(&mut form, Buttons::Classic);
        ClassicRunVm
    }

    fn update(&mut self, _message: (), _ui: &mut Ui<()>) {}
}

// --- Vista Notepad --------------------------------------------------------------

struct VistaNotepadVm;

impl Application for VistaNotepadVm {
    type Message = ();

    fn init(ui: &mut Ui<()>) -> Self {
        setup_vista_vm(ui, 0x3a876c);
        let mono = mono_smooth_font();
        let space = ui.text_size_with(&mono, " ", 10, false).width.max(1);
        let mut form = ui
            .form()
            .caption("Untitled - Notepad")
            .position(115, 115)
            .size(600, 409)
            .menu(vm_notepad_menu());
        add_notepad_edit(&mut form, VM_VISTA_NOTEPAD, space, 567, 328, mono);
        VistaNotepadVm
    }

    fn update(&mut self, _message: (), _ui: &mut Ui<()>) {}
}

// --- Vista Mouse Properties, Buttons tab ----------------------------------------

struct VistaMouseButtonsVm;

impl Application for VistaMouseButtonsVm {
    type Message = ();

    fn init(ui: &mut Ui<()>) -> Self {
        setup_vista_vm(ui, 0x1c7d76);
        let mut form = ui
            .form()
            .caption("Mouse Properties")
            .position(46, 46)
            .size(414, 459)
            .border(BorderStyle::Dialog);
        // The client area is the same 398x423 as the XP dialog, so the measured
        // client layout is shared.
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
        let mut mouse_picture = Canvas::new()
            .color(Color::rgb(0xf0f0f0))
            .bounds(275, 50, 93, 100);
        mouse_picture.draw(draw_mouse_picture);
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
                .with_range(0, 10)
                .with_position(6)
                .frequency(1)
                .wide_channel(false)
                .tick_marks(TickMarks::BottomRight)
                .bounds(106, 222, 116, 30),
        );
        form.add(Label::new("Fast").bounds(223, 219, 40, 17));
        let mut folder = Canvas::new().bounds(322, 206, 28, 30);
        folder.draw(draw_folder_picture);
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
        VistaMouseButtonsVm
    }

    fn update(&mut self, _message: (), _ui: &mut Ui<()>) {}
}

// --- Vista Mouse Properties, Pointer Options tab --------------------------------

struct VistaPointerOptionsVm;

impl Application for VistaPointerOptionsVm {
    type Message = ();

    fn init(ui: &mut Ui<()>) -> Self {
        setup_vista_vm(ui, 0x1c7d76);
        let mut form = ui
            .form()
            .caption("Mouse Properties")
            .position(46, 46)
            .size(414, 459)
            .border(BorderStyle::Dialog);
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
        form.add(GroupBox::new("Motion").bounds(21, 41, 355, 87));
        let mut pointer = Canvas::new().bounds(30, 56, 52, 40);
        pointer.draw(|drawing: &mut Drawing| {
            for i in 0..4 {
                line_of(
                    drawing,
                    Point::new(20 - i * 3, 6 + i * 2),
                    Point::new(6, 18 + i * 2),
                    Color::rgb(0xc00000),
                );
            }
            drawing.fill_rect(Rect::new(24, 12, 5, 18), Color::rgb(0xffffff));
            drawing.frame_rect(Rect::new(24, 12, 5, 18), Color::rgb(0x000000));
        });
        form.add(pointer);
        form.add(Label::new("Select a pointer speed:").bounds(81, 62, 160, 17));
        form.add(Label::new("Slow").bounds(77, 87, 35, 17));
        form.add(
            TrackBar::<()>::horizontal()
                .with_range(0, 10)
                .with_position(6)
                .frequency(1)
                .wide_channel(false)
                .tick_marks(TickMarks::BottomRight)
                .bounds(103, 81, 118, 30),
        );
        form.add(Label::new("Fast").bounds(226, 87, 40, 17));
        form.add(
            CheckBox::new("Enhance pointer precision")
                .checked(true)
                .bounds(73, 114, 190, 17),
        );
        form.add(GroupBox::new("Snap To").bounds(21, 145, 357, 60));
        let mut snap = Canvas::new().bounds(29, 151, 38, 42);
        snap.draw(|drawing: &mut Drawing| {
            drawing.fill_rect(Rect::new(0, 0, 20, 20), Color::rgb(0xc8c8c8));
            drawing.frame_rect(Rect::new(0, 0, 20, 20), Color::rgb(0x808080));
            drawing.fill_rect(Rect::new(20, 20, 10, 14), Color::rgb(0xffffff));
            drawing.frame_rect(Rect::new(20, 20, 10, 14), Color::rgb(0));
        });
        form.add(snap);
        form.add(
            CheckBox::new("Automatically move pointer to the default button in a")
                .bounds(73, 163, 320, 17),
        );
        form.add(Label::new("dialog box").bounds(89, 180, 100, 17));
        form.add(GroupBox::new("Visibility").bounds(21, 214, 357, 157));
        let mut trails = Canvas::new().bounds(29, 236, 40, 38);
        trails.draw(|drawing: &mut Drawing| {
            for i in 0..3 {
                drawing.fill_rect(Rect::new(6 + i * 7, 4, 4, 18), Color::rgb(0x404040));
            }
            drawing.fill_rect(Rect::new(2, 26, 30, 4), Color::rgb(0x808080));
        });
        form.add(trails);
        form.add(CheckBox::new("Display pointer trails").bounds(73, 236, 170, 17));
        form.add(Label::new("Short").bounds(73, 260, 35, 17).enabled(false));
        form.add(
            TrackBar::<()>::horizontal()
                .with_range(0, 10)
                .with_position(10)
                .frequency(1)
                .wide_channel(false)
                .tick_marks(TickMarks::BottomRight)
                .enabled(false)
                .bounds(103, 255, 118, 30),
        );
        form.add(Label::new("Long").bounds(226, 260, 35, 17).enabled(false));
        let mut hide = Canvas::new().bounds(29, 296, 40, 34);
        hide.draw(|drawing: &mut Drawing| {
            drawing.fill_rect(Rect::new(6, 2, 4, 24), Color::rgb(0x404040));
            drawing.fill_rect(Rect::new(10, 22, 12, 4), Color::rgb(0x808080));
        });
        form.add(hide);
        form.add(
            CheckBox::new("Hide pointer while typing")
                .checked(true)
                .bounds(73, 296, 190, 17),
        );
        let mut locate = Canvas::new().bounds(29, 330, 40, 40);
        locate.draw(|drawing: &mut Drawing| {
            circle(drawing, 20, 20, 15, Color::rgb(0x008000));
            circle(drawing, 20, 20, 10, Color::rgb(0x008000));
            drawing.fill_rect(Rect::new(18, 8, 4, 24), Color::rgb(0x008000));
        });
        form.add(locate);
        form.add(
            CheckBox::new("Show location of pointer when I press the CTRL key")
                .bounds(73, 337, 320, 17),
        );
        form.add(Button::new("OK").bounds(156, 394, 73, 21).default(true));
        form.add(Button::new("Cancel").bounds(237, 394, 73, 21));
        form.add(Button::new("Apply").bounds(318, 394, 73, 21).enabled(false));
        VistaPointerOptionsVm
    }

    fn update(&mut self, _message: (), _ui: &mut Ui<()>) {}
}

// --- Vista Appearance Settings --------------------------------------------------

fn draw_vista_appearance_preview(drawing: &mut Drawing) {
    let fill = |drawing: &mut Drawing, x: i32, y: i32, w: i32, h: i32, c: u32| {
        drawing.fill_rect(Rect::new(x, y, w, h), Color::rgb(c));
    };
    // The capture's preview is a black sheet with a 2 px bevel around it.
    fill(drawing, 0, 0, 351, 188, 0x000000);
    fill(drawing, 0, 0, 351, 1, 0xa0a0a0);
    fill(drawing, 0, 1, 350, 1, 0x696969);
    fill(drawing, 0, 0, 1, 188, 0xa0a0a0);
    fill(drawing, 1, 0, 1, 188, 0x696969);
    fill(drawing, 349, 0, 1, 188, 0xe3e3e3);
    fill(drawing, 350, 0, 1, 188, 0xffffff);
    fill(drawing, 0, 187, 349, 1, 0xe3e3e3);

    // Inactive window behind (10,10); the active window covers most of it.
    fill(drawing, 11, 11, 312, 140, 0xd6e2ef);
    fill(drawing, 12, 12, 310, 22, 0xbfd0e0);
    fill(drawing, 12, 34, 310, 116, 0xffffff);
    drawing.frame_rect(Rect::new(10, 10, 314, 142), Color::rgb(0x4d4d4d));
    drawing.text(Point::new(20, 16), "Inactive Window", Color::rgb(0x444444));
    for x in [228, 258, 288] {
        fill(drawing, x, 16, 25, 16, 0xe6edf5);
        drawing.frame_rect(Rect::new(x, 16, 25, 16), Color::rgb(0x8c9ab0));
    }

    // Active window at (21,33), 320x128.
    fill(drawing, 22, 34, 318, 131, 0xc6d9ec);
    fill(drawing, 22, 34, 318, 10, 0x98b4d0);
    fill(drawing, 22, 44, 318, 21, 0xb9d1ea);
    fill(drawing, 22, 65, 318, 94, 0xffffff);
    fill(drawing, 22, 159, 318, 6, 0xb9d1ea);
    drawing.frame_rect(Rect::new(21, 33, 320, 133), Color::rgb(0x343434));
    fill(drawing, 21, 165, 320, 1, 0x28cfe4);
    drawing.text(Point::new(30, 40), "Active Window", Color::rgb(0x1e1e1e));
    drawing.text(Point::new(30, 71), "Window Text", Color::rgb(0x000000));
    for x in [286, 304] {
        fill(drawing, x, 38, 16, 14, 0xe6edf5);
        drawing.frame_rect(Rect::new(x, 38, 16, 14), Color::rgb(0x8c9ab0));
    }
    fill(drawing, 322, 38, 16, 14, 0xe05050);
    drawing.frame_rect(Rect::new(322, 38, 16, 14), Color::rgb(0xa03030));
    drawing.text(Point::new(327, 40), "x", Color::rgb(0xffffff));

    // Message box at (103,59), 142x89.
    fill(drawing, 104, 60, 140, 88, 0xf0f0f0);
    fill(drawing, 104, 60, 140, 20, 0x98b4d0);
    drawing.frame_rect(Rect::new(103, 59, 142, 90), Color::rgb(0x343434));
    drawing.text(Point::new(112, 65), "Message Box", Color::rgb(0x1e1e1e));
    fill(drawing, 212, 62, 20, 14, 0xe05050);
    drawing.frame_rect(Rect::new(212, 62, 20, 14), Color::rgb(0xa03030));
    fill(drawing, 149, 111, 90, 24, 0xe8f2fb);
    drawing.frame_rect(Rect::new(149, 111, 90, 24), Color::rgb(0x60a0d0));
    drawing.text(Point::new(184, 117), "OK", Color::rgb(0x000000));

    // The active window's scroll bar on its right edge.
    fill(drawing, 316, 60, 17, 96, 0xf0f0f0);
    fill(drawing, 317, 61, 15, 10, 0xf8f8f8);
    fill(drawing, 317, 145, 15, 10, 0xf8f8f8);
    fill(drawing, 318, 78, 13, 46, 0xc8d6ea);
    drawing.frame_rect(Rect::new(316, 60, 17, 96), Color::rgb(0xa8b4c4));
}

const VISTA_SCHEMES: [&str; 7] = [
    "Windows Vista Basic",
    "Windows Standard",
    "Windows Classic",
    "High Contrast White",
    "High Contrast Black",
    "High Contrast #2",
    "High Contrast #1",
];

struct VistaAppearanceVm;

impl Application for VistaAppearanceVm {
    type Message = ();

    fn init(ui: &mut Ui<()>) -> Self {
        setup_vista_vm(ui, 0xb9d1ea);
        let mut form = ui
            .form()
            .caption("Appearance Settings")
            .position(115, 107)
            .size(414, 459)
            .border(BorderStyle::Dialog);
        form.add(
            TabControl::<()>::new()
                .tabs(["Appearance"])
                .bounds(6, 7, 384, 380),
        );
        let mut preview = Canvas::new().bounds(24, 40, 351, 188);
        preview.draw(draw_vista_appearance_preview);
        form.add(preview);
        form.add(Label::new("Color scheme:").bounds(21, 258, 150, 17));
        let schemes = form.add(
            ListBox::<()>::new()
                .items(VISTA_SCHEMES)
                .with_selected(0)
                .bounds(21, 274, 197, 95),
        );
        form.ui().focus(schemes);
        form.add(Button::new("Effects...").bounds(297, 323, 79, 21));
        form.add(Button::new("Advanced...").bounds(297, 352, 79, 21));
        form.add(Button::new("OK").bounds(156, 394, 73, 21).default(true));
        form.add(Button::new("Cancel").bounds(237, 394, 73, 21));
        form.add(Button::new("Apply").bounds(318, 394, 73, 21).enabled(false));
        VistaAppearanceVm
    }

    fn update(&mut self, _message: (), _ui: &mut Ui<()>) {}
}

// --- XP My Computer (Explorer) ---------------------------------------------------

struct XpExplorerVm;

impl Application for XpExplorerVm {
    type Message = ();

    fn init(ui: &mut Ui<()>) -> Self {
        setup_xp(ui);
        ui.set_font(Font::from_bytes(XP_FONT).expect("the XP UI strike"));
        let menu = Menu::new()
            .item(MenuItem::new("&File"))
            .item(MenuItem::new("&Edit"))
            .item(MenuItem::new("&View"))
            .item(MenuItem::new("F&avorites"))
            .item(MenuItem::new("&Tools"))
            .item(MenuItem::new("&Help"));
        // A maximized 800×570 window: the caption's top four rows hang off-screen so the
        // client lands at (0, 26), as the capture's does.
        let mut form = ui
            .form()
            .caption("My Computer")
            .position(-4, -4)
            .size(808, 578)
            .menu(menu);
        form.add(
            ToolBar::<()>::new()
                .show_captions(true)
                .button_size(64, 26)
                .flat(true)
                .bounds(0, 0, 800, 39)
                .button(ToolButton::new("Back"))
                .button(ToolButton::new("Forward"))
                .button(ToolButton::new("Up"))
                .button(ToolButton::divider())
                .button(ToolButton::new("Search"))
                .button(ToolButton::new("Folders"))
                .button(ToolButton::divider())
                .button(ToolButton::new("Move to")),
        );

        let address = form.add(Panel::new().bevel_outer(Bevel::None).bounds(0, 39, 800, 23));
        form.add_to(address, Label::new("A&ddress").bounds(6, 5, 44, 13));
        form.add_to(
            address,
            ComboBox::<()>::new()
                .style(ComboStyle::DropDownList)
                .items(["My Computer"])
                .with_selected(0)
                .bounds(56, 1, 686, 21)
                .anchors(Anchors::LEFT | Anchors::TOP | Anchors::RIGHT),
        );
        form.add_to(
            address,
            ToolBar::<()>::new()
                .flat(true)
                .show_captions(true)
                .button_size(44, 21)
                .button(ToolButton::new("Go"))
                .bounds(746, 1, 46, 21)
                .anchors(Anchors::TOP | Anchors::RIGHT),
        );

        let tree = form.add(
            TreeView::<()>::new()
                .hide_selection(false)
                .show_buttons(true)
                .show_lines(true)
                .bounds(0, 62, 200, 482),
        );
        form.add(Splitter::new().bounds(200, 62, 3, 482));
        form.add(
            ListView::<()>::new()
                .column(Column::new("Name").with_width(120))
                .column(Column::new("Type").with_width(190))
                .column(Column::new("Total Size").with_width(84))
                .column(Column::new("Free Space").with_width(72))
                .column(Column::new("Comments").with_width(100))
                .items([
                    ListItem::new("Shared Documents").subitem("File Folder"),
                    ListItem::new("John's Documents").subitem("File Folder"),
                    ListItem::new("Local Disk (C:)")
                        .subitem("Local Disk")
                        .subitem("15.9 GB")
                        .subitem("13.2 GB"),
                    ListItem::new("3\u{bd} Floppy (A:)")
                        .subitem("3\u{bd}-Inch Floppy Disk")
                        .subitem("")
                        .subitem("589 MB"),
                    ListItem::new("GRTMPVOL_EN (D:)")
                        .subitem("CD Drive")
                        .subitem("")
                        .subitem("0 bytes"),
                ])
                .groups([
                    ListGroup::new("Files Stored on This Computer").items(2),
                    ListGroup::new("Hard Disk Drives").items(1),
                    ListGroup::new("Devices with Removable Storage").items(2),
                ])
                .bounds(203, 62, 597, 482),
        );
        for node in [
            TreeNode::new("Desktop"),
            TreeNode::new("My Documents"),
            TreeNode::new("My Computer")
                .has_children(true)
                .key("computer"),
            TreeNode::new("3\u{bd} Floppy (A:)"),
            TreeNode::new("Local Disk (C:)"),
            TreeNode::new("GRTMPVOL_EN (D:)"),
            TreeNode::new("Control Panel"),
            TreeNode::new("Shared Documents"),
            TreeNode::new("John's Documents"),
            TreeNode::new("My Network Places"),
            TreeNode::new("Recycle Bin"),
        ] {
            let id = ui[tree].add_root(node);
            let computer = ui[tree].key(id) == Some("computer");
            if computer {
                ui[tree].set_selected(Some(id));
                ui[tree].expand(id);
            }
        }
        XpExplorerVm
    }

    fn update(&mut self, _message: (), _ui: &mut Ui<()>) {}
}

// --- Vista Computer (Explorer) --------------------------------------------------

struct VistaComputerVm;

impl Application for VistaComputerVm {
    type Message = ();

    fn init(ui: &mut Ui<()>) -> Self {
        setup_vista_vm(ui, 0x1c7d76);
        // The capture is a maximized 800×570 window. Compose it from the real widgets:
        // an address Panel, a flat command ToolBar, two TreeViews, a grouped ListView and
        // a StatusBar; the capacity bar is the ProgressBar's Capacity style.
        let mut form = ui.form().caption("Computer").position(-8, 0).size(816, 578);
        form.add(Panel::new().bevel_outer(Bevel::None).bounds(0, 0, 800, 20));
        form.add(Button::new("<").bounds(4, 1, 26, 18));
        form.add(Button::new(">").bounds(32, 1, 26, 18));
        form.add(
            ComboBox::<()>::new()
                .items(["Computer"])
                .with_selected(0)
                .bounds(62, 1, 290, 18),
        );
        form.add(Edit::new("Search").bounds(430, 1, 122, 18));
        form.add(
            ToolBar::<()>::new()
                .show_captions(true)
                .button_size(92, 26)
                .flat(true)
                .bounds(0, 20, 800, 38)
                .button(ToolButton::new("Organize"))
                .button(ToolButton::new("Views"))
                .button(ToolButton::divider())
                .button(ToolButton::new("System properties"))
                .button(ToolButton::new("Uninstall or change a program"))
                .button(ToolButton::new("Map network drive")),
        );

        form.add(Label::new("Favorite Links").bounds(8, 62, 140, 17));
        form.add(
            TreeView::<()>::new()
                .show_buttons(false)
                .show_lines(false)
                .hide_selection(false)
                .bounds(0, 80, 158, 100)
                .root(TreeNode::new("Documents"))
                .root(TreeNode::new("Pictures"))
                .root(TreeNode::new("Music"))
                .root(TreeNode::new("More")),
        );
        form.add(Label::new("Folders").bounds(8, 184, 140, 17));
        form.add(
            TreeView::<()>::new()
                .show_buttons(true)
                .show_lines(false)
                .show_root(true)
                .hide_selection(false)
                .bounds(0, 202, 158, 240)
                .root(TreeNode::new("Desktop"))
                .root(TreeNode::new("John"))
                .root(TreeNode::new("Public"))
                .root(TreeNode::new("Computer").has_children(true).key("computer"))
                .root(TreeNode::new("Floppy Disk Drive (A:)"))
                .root(TreeNode::new("Local Disk (C:)"))
                .root(TreeNode::new("CD Drive (D:) FRTM"))
                .root(TreeNode::new("Network"))
                .root(TreeNode::new("Control Panel"))
                .root(TreeNode::new("Recycle Bin")),
        );

        form.add(
            ListView::<()>::new()
                .column(Column::new("Name").with_width(92))
                .column(Column::new("Type").with_width(72))
                .column(Column::new("Total Size").with_width(78))
                .column(Column::new("Free Space").with_width(86))
                .column(Column::new("").with_width(216))
                .items([
                    ListItem::new("Local Disk (C:)")
                        .subitem("Local Disk")
                        .subitem("39.9 GB")
                        .subitem("27.3 GB"),
                    ListItem::new("Floppy Disk Drive (A:)")
                        .subitem("3\u{bd} Inch Floppy Disk")
                        .subitem("1.44 MB")
                        .subitem("0 bytes"),
                    ListItem::new("CD Drive (D:)")
                        .subitem("CD Drive")
                        .subitem("")
                        .subitem("0 bytes"),
                ])
                .groups([
                    ListGroup::new("Hard Disk Drives (1)").items(1),
                    ListGroup::new("Devices with Removable Storage (2)").items(2),
                ])
                .bounds(159, 58, 641, 414),
        );
        form.add(
            ProgressBar::horizontal()
                .with_style(ProgressStyle::Capacity)
                .with_range(0, 399)
                .with_position(273)
                .bounds(221, 132, 157, 13),
        );

        form.add(
            Panel::new()
                .bevel_outer(Bevel::None)
                .bounds(0, 472, 800, 70),
        );
        form.add(Label::new("John-PC   Workgroup:   WORKGROUP").bounds(82, 482, 400, 17));
        form.add(
            Label::new("Processor:  Intel(R) Core(TM)2 Duo   2.00 GB").bounds(92, 500, 500, 17),
        );
        form.add(Label::new("Memory:  2.00 GB").bounds(92, 516, 300, 17));
        VistaComputerVm
    }

    fn update(&mut self, _message: (), _ui: &mut Ui<()>) {}
}

// --- Vista message box ----------------------------------------------------------

struct VistaMessageBoxVm;

impl Application for VistaMessageBoxVm {
    type Message = ();

    fn init(ui: &mut Ui<()>) -> Self {
        setup_vista_vm(ui, 0x11807b);
        let mut form = message_box_form(ui, "HTML Application", 287, 229, 242, 169);
        // The message body is a white sheet above the measured gray command strip.
        form.add(
            Canvas::new()
                .color(Color::rgb(0xffffff))
                .bounds(0, 0, 226, 84),
        );
        let ok = add_warning_message(
            &mut form,
            Rect::new(24, 29, 42, 30),
            73,
            37,
            Rect::new(131, 97, 86, 24),
        );
        form.ui().focus(ok);
        VistaMessageBoxVm
    }

    fn update(&mut self, _message: (), _ui: &mut Ui<()>) {}
}

// --- Vista Date and Time --------------------------------------------------------

struct VistaDateTimeVm;

impl Application for VistaDateTimeVm {
    type Message = ();

    fn init(ui: &mut Ui<()>) -> Self {
        setup_vista_vm(ui, 0x1b786c);
        let mut form = ui
            .form()
            .caption("Date and Time")
            .position(23, 23)
            .size(463, 461)
            .border(BorderStyle::Dialog);
        form.add(
            TabControl::<()>::new()
                .tabs(["Date and Time", "Additional Clocks", "Internet Time"])
                .bounds(6, 7, 433, 381),
        );
        let mut clock = Canvas::new().bounds(24, 50, 126, 126);
        clock.draw(|drawing: &mut Drawing| draw_clock_vista(drawing, 126));
        form.add(clock);
        form.add(Label::new("Date:").bounds(172, 67, 60, 17));
        form.add(
            Label::new("Saturday, December 12, 2026")
                .bounds(173, 85, 250, 17)
                .show_accel_char(false),
        );
        form.add(Label::new("Time:").bounds(172, 123, 60, 17));
        form.add(
            Label::new("10:58:22 PM")
                .bounds(173, 142, 150, 17)
                .show_accel_char(false),
        );
        form.add(
            Button::new("Change date and time...")
                .bounds(256, 165, 166, 21)
                .default(true),
        );
        let mut shield = Canvas::new().bounds(259, 169, 15, 16);
        shield.draw(|drawing: &mut Drawing| shield_icon(drawing, 0, 0));
        form.add(shield);
        form.add(Label::new("Time zone").bounds(31, 200, 60, 17));
        let mut rule = Canvas::new().bounds(89, 207, 334, 1);
        rule.draw(|drawing: &mut Drawing| {
            drawing.fill_rect(Rect::new(0, 0, 334, 1), Color::rgb(0xa0a0a0));
        });
        form.add(rule);
        form.add(
            Label::new("(GMT-05:00) Eastern Time (US & Canada)")
                .bounds(28, 226, 340, 17)
                .show_accel_char(false),
        );
        form.add(Button::new("Change time zone...").bounds(256, 249, 166, 21));
        form.add(
            Label::new(
                "Daylight Saving Time begins on Sunday, March 14, 2027 at 2:00 AM. The\n\
                 clock is set to go forward 1 hour at this time.",
            )
            .bounds(29, 290, 410, 34),
        );
        form.add(
            CheckBox::new("Remind me one week before this change occurs")
                .checked(true)
                .bounds(28, 337, 335, 17),
        );
        let mut link = Canvas::new().bounds(29, 363, 300, 17);
        link.draw(|drawing: &mut Drawing| {
            drawing.text(
                Point::new(0, 1),
                "How do I set the clock and time zone?",
                Color::rgb(0x0645ad),
            );
        });
        form.add(link);
        form.add(Button::new("OK").bounds(204, 396, 73, 21));
        form.add(Button::new("Cancel").bounds(285, 396, 73, 21));
        form.add(Button::new("Apply").bounds(366, 396, 73, 21).enabled(false));
        VistaDateTimeVm
    }

    fn update(&mut self, _message: (), _ui: &mut Ui<()>) {}
}

// --- Vista Run ------------------------------------------------------------------

struct VistaRunVm;

impl Application for VistaRunVm {
    type Message = ();

    fn init(ui: &mut Ui<()>) -> Self {
        setup_vista_vm(ui, 0x419176);
        let mut form = ui
            .form()
            .caption("Run")
            .position(8, 333)
            .size(427, 233)
            .border(BorderStyle::Dialog);
        // The capture's body is a white sheet inset one pixel; the command area at the
        // bottom is the dialog face.
        form.add(
            Canvas::new()
                .color(Color::rgb(0xffffff))
                .bounds(1, 0, 409, 136),
        );
        let mut icon = Canvas::new().bounds(12, 21, 38, 36);
        icon.draw(|drawing: &mut Drawing| run_icon(drawing, 2, 2));
        form.add(icon);
        form.add(
            Label::new(
                "Type the name of a program, folder, document, or Internet\n\
                 resource, and Windows will open it for you.",
            )
            .bounds(64, 21, 350, 34),
        );
        form.add(Label::new("Open:").bounds(12, 73, 40, 17));
        form.add(
            ComboBox::<()>::new()
                .items(["notepad"])
                .with_selected(0)
                .bounds(63, 69, 320, 23),
        );
        let mut shield = Canvas::new().bounds(64, 96, 20, 20);
        shield.draw(|drawing: &mut Drawing| shield_icon(drawing, 2, 2));
        form.add(shield);
        form.add(
            Label::new("This task will be created with administrative privileges.")
                .bounds(89, 99, 320, 17),
        );
        let ok = form.add(Button::new("OK").bounds(110, 155, 86, 24).default(true));
        form.ui().focus(ok);
        form.add(Button::new("Cancel").bounds(204, 155, 86, 24));
        form.add(Button::new("&Browse...").bounds(298, 155, 86, 24));
        VistaRunVm
    }

    fn update(&mut self, _message: (), _ui: &mut Ui<()>) {}
}

// --- Windows XP SP3, Windows Classic style --------------------------------------
//
// Captures 01–32 in the xp-classic set use XP's "Windows Standard" scheme (d4d0c8 face,
// 0a246a→a6caf0 caption), which is bevel's `Windows Standard` scheme; 33–35 use XP's
// "Windows Classic" scheme (c0c0c0, 000080→1084d0), bevel's `Windows Classic`.

const CLASSIC_STANDARD: &str = "Windows Standard";
const CLASSIC_OLD: &str = "Windows Classic";

struct ClassicNotepadVm;

impl Application for ClassicNotepadVm {
    type Message = ();

    fn init(ui: &mut Ui<()>) -> Self {
        build_classic_notepad(ui, CLASSIC_STANDARD);
        ClassicNotepadVm
    }

    fn update(&mut self, _message: (), _ui: &mut Ui<()>) {}
}

struct ClassicNotepadFileMenuVm;

impl Application for ClassicNotepadFileMenuVm {
    type Message = ();

    fn init(ui: &mut Ui<()>) -> Self {
        build_classic_notepad(ui, CLASSIC_STANDARD);
        ClassicNotepadFileMenuVm
    }

    fn update(&mut self, _message: (), _ui: &mut Ui<()>) {}
}

struct ClassicNotepadFormatMenuVm;

impl Application for ClassicNotepadFormatMenuVm {
    type Message = ();

    fn init(ui: &mut Ui<()>) -> Self {
        build_classic_notepad(ui, CLASSIC_STANDARD);
        ClassicNotepadFormatMenuVm
    }

    fn update(&mut self, _message: (), _ui: &mut Ui<()>) {}
}

struct ClassicNotepadEditMenuVm;

impl Application for ClassicNotepadEditMenuVm {
    type Message = ();

    fn init(ui: &mut Ui<()>) -> Self {
        build_classic_notepad(ui, CLASSIC_STANDARD);
        ClassicNotepadEditMenuVm
    }

    fn update(&mut self, _message: (), _ui: &mut Ui<()>) {}
}

struct ClassicNotepadOldVm;

impl Application for ClassicNotepadOldVm {
    type Message = ();

    fn init(ui: &mut Ui<()>) -> Self {
        build_classic_notepad(ui, CLASSIC_OLD);
        ClassicNotepadOldVm
    }

    fn update(&mut self, _message: (), _ui: &mut Ui<()>) {}
}

struct ClassicNotepadFileMenuOldVm;

impl Application for ClassicNotepadFileMenuOldVm {
    type Message = ();

    fn init(ui: &mut Ui<()>) -> Self {
        build_classic_notepad(ui, CLASSIC_OLD);
        ClassicNotepadFileMenuOldVm
    }

    fn update(&mut self, _message: (), _ui: &mut Ui<()>) {}
}

struct ClassicMouseButtonsVm;

impl Application for ClassicMouseButtonsVm {
    type Message = ();

    fn init(ui: &mut Ui<()>) -> Self {
        build_classic_mouse(ui, CLASSIC_STANDARD, 44, 44);
        ClassicMouseButtonsVm
    }

    fn update(&mut self, _message: (), _ui: &mut Ui<()>) {}
}

struct ClassicPointerOptionsVm;

impl Application for ClassicPointerOptionsVm {
    type Message = ();

    fn init(ui: &mut Ui<()>) -> Self {
        build_classic_pointer_options(ui, CLASSIC_STANDARD, 44, 44);
        ClassicPointerOptionsVm
    }

    fn update(&mut self, _message: (), _ui: &mut Ui<()>) {}
}

struct ClassicMouseOldVm;

impl Application for ClassicMouseOldVm {
    type Message = ();

    fn init(ui: &mut Ui<()>) -> Self {
        build_classic_mouse(ui, CLASSIC_OLD, 44, 44);
        ClassicMouseOldVm
    }

    fn update(&mut self, _message: (), _ui: &mut Ui<()>) {}
}

struct ClassicMessageBoxVm;

impl Application for ClassicMessageBoxVm {
    type Message = ();

    fn init(ui: &mut Ui<()>) -> Self {
        setup_classic_vm(ui, CLASSIC_STANDARD);
        // Luna's message box and this one have the same 185×94 client; only the caption is
        // shorter in the classic style (119 rather than 126 window rows).
        let mut form = message_box_form(ui, "HTML Application", 308, 249, 191, 119);
        let _ = add_warning_message(
            &mut form,
            Rect::new(11, 12, 28, 29),
            61,
            20,
            Rect::new(56, 60, 75, 23),
        );
        ClassicMessageBoxVm
    }

    fn update(&mut self, _message: (), _ui: &mut Ui<()>) {}
}

/// A simple Registry Editor: menu bar, key tree, value list and status bar. The capture's
/// hives are shown as children of "My Computer"; icons and the real registry content are
/// out of scope for this measurement render.
struct ClassicRegeditVm;

impl Application for ClassicRegeditVm {
    type Message = ();

    fn init(ui: &mut Ui<()>) -> Self {
        setup_classic_vm(ui, CLASSIC_STANDARD);
        let mut form = ui
            .form()
            .caption("Registry Editor")
            .position(132, 132)
            .size(600, 406)
            .icon(regedit_icon())
            .menu(
                Menu::new()
                    .submenu(
                        "&File",
                        Menu::new()
                            .item(MenuItem::new("&Import..."))
                            .item(MenuItem::new("&Export..."))
                            .separator()
                            .item(MenuItem::new("&Print"))
                            .separator()
                            .item(MenuItem::new("E&xit")),
                    )
                    .submenu(
                        "&Edit",
                        Menu::new()
                            .item(MenuItem::new("&New"))
                            .separator()
                            .item(MenuItem::new("&Modify"))
                            .item(MenuItem::new("&Delete"))
                            .item(MenuItem::new("Rena&me")),
                    )
                    .submenu(
                        "&View",
                        Menu::new()
                            .item(MenuItem::new("&Status Bar"))
                            .item(MenuItem::new("&Refresh")),
                    )
                    .submenu("&Favorites", Menu::new())
                    .submenu("&Help", Menu::new().item(MenuItem::new("&Help Topics"))),
            );
        // Client origin (4, 23); the 19 px menu bar takes the top of the client, so the panes
        // start at client y 0. A sunken splitter at client x 220 and a 20 px status bar.
        let tree = form.add(
            TreeView::<()>::new()
                .show_buttons(true)
                .show_lines(true)
                .show_root(true)
                .bounds(0, 0, 220, 336)
                .root(TreeNode::new("HKEY_CLASSES_ROOT").has_children(true)),
        );
        let root = form.ui()[tree].roots()[0];
        // The capture shows HKEY_CLASSES_ROOT selected and expanded, scrolled so its
        // subkeys fill the pane. Only the visible names are reproduced; the folder icons
        // and the rest of the tree are outside this measurement.
        for key in [
            "*", ".323", ".386", ".aca", ".acf", ".acs", ".acw", ".ai", ".aif", ".aifc", ".aiff",
            ".ani", ".apk", ".aps", ".asa", ".asc", ".ascx", ".asf", ".asm", ".asmx", ".asp",
            ".aspx", ".asx",
        ] {
            let _ = form.ui()[tree].add_child(root, TreeNode::new(key).has_children(true));
        }
        form.ui()[tree].expand(root);
        form.ui()[tree].set_selected(Some(root));
        form.add(
            ListView::<()>::new()
                .column(Column::new("Name").with_width(120))
                .column(Column::new("Type").with_width(120))
                .column(Column::new("Data").with_width(132))
                .items([ListItem::new("(Default)")
                    .subitem("REG_SZ")
                    .subitem("(value not set)")])
                .bounds(220, 0, 372, 336),
        );
        form.add(
            StatusBar::new()
                .panel(StatusPanel::new("My Computer\\HKEY_CLASSES_ROOT"))
                .bounds(0, 355, 592, 22),
        );
        ClassicRegeditVm
    }

    fn update(&mut self, _message: (), _ui: &mut Ui<()>) {}
}

// ---------------------------------------------------------------------------
// The VM comparison driver
// ---------------------------------------------------------------------------

struct VmRow {
    case: String,
    window: Rect,
    crop: Rect,
    mean_error: f64,
    differing: usize,
    standins: String,
    deltas: String,
}

fn mean_abs_error(reference: &Screenshot, ours: &Screenshot) -> (f64, usize) {
    let mut sum = 0u64;
    let mut pixels = 0u64;
    let mut differing = 0usize;
    for (a, b) in reference
        .pixels
        .as_chunks::<4>()
        .0
        .iter()
        .zip(ours.pixels.as_chunks::<4>().0)
    {
        let mut differs = false;
        for channel in 0..3 {
            let error = a[channel].abs_diff(b[channel]);
            sum += u64::from(error);
            differs |= error > 2;
        }
        differing += usize::from(differs);
        pixels += 1;
    }
    (sum as f64 / (pixels.max(1) as f64 * 3.0), differing)
}

fn render_on_desktop<A: Application>(after: impl FnOnce(&mut Harness<A>)) -> Screenshot {
    let mut harness =
        Harness::<A>::new(VM_WIDTH, VM_HEIGHT).expect("a GPU adapter for the VM desktop");
    after(&mut harness);
    harness.render()
}

fn open_file_menu<A: Application>(harness: &mut Harness<A>) {
    harness.press_key(Key::Alt, Modifiers::NONE);
    harness.press_key(Key::Down, Modifiers::NONE);
}

/// Alt, then Format's `&o` mnemonic: opens the Format menu with its first item hot, as the
/// capture does.
fn open_format_menu<A: Application>(harness: &mut Harness<A>) {
    harness.press_key(Key::Alt, Modifiers::NONE);
    harness.press_key(Key::Char('o'), Modifiers::NONE);
}

/// Alt, then Edit's `&e` mnemonic: opens the Edit menu as the classic capture does.
fn open_edit_menu<A: Application>(harness: &mut Harness<A>) {
    harness.press_key(Key::Alt, Modifiers::NONE);
    harness.press_key(Key::Char('e'), Modifiers::NONE);
}

#[allow(clippy::too_many_arguments)]
fn compare_vm<A: Application>(
    rows: &mut Vec<VmRow>,
    guest: &str,
    name: &str,
    window: Rect,
    crop_rect: Rect,
    after: impl FnOnce(&mut Harness<A>),
    standins: &str,
    deltas: &str,
) {
    compare_vm_as(
        rows, guest, guest, name, window, crop_rect, after, standins, deltas,
    );
}

/// [`compare_vm`] with a separate output case prefix, so the `xp-classic` reference
/// directory produces `classic-NN-…` case names.
#[allow(clippy::too_many_arguments)]
fn compare_vm_as<A: Application>(
    rows: &mut Vec<VmRow>,
    case_prefix: &str,
    guest: &str,
    name: &str,
    window: Rect,
    crop_rect: Rect,
    after: impl FnOnce(&mut Harness<A>),
    standins: &str,
    deltas: &str,
) {
    let reference_dir = vm_reference_dir().expect("the VM references exist");
    let reference = load_reference(
        &reference_dir.join(guest).join(format!("{name}.crop.png")),
        [255, 255, 255],
    )
    .unwrap_or_else(|| panic!("{guest}/{name}.crop.png"));
    let desktop = render_on_desktop::<A>(after);
    let ours = crop(&desktop, crop_rect);
    assert_eq!(
        (reference.width, reference.height),
        (ours.width, ours.height),
        "{guest}-{name}: the reference crop and the bevel crop must be the same size"
    );

    let case = format!("{case_prefix}-{name}");
    let out = vm_out_dir();
    let blink = out.join(format!("{case}-blink"));
    std::fs::create_dir_all(&blink).expect("create VM blink directory");
    reference
        .save_png(&blink.join("reference.png"))
        .expect("write VM reference.png");
    ours.save_png(&blink.join("bevel.png"))
        .expect("write VM bevel.png");

    let title = format!("reference: {guest}/{name}.crop.png");
    let gap = 12;
    let side = side_by_side(&reference, &ours, gap, &title, "bevel");
    side.save_png(&out.join(format!("{case}-side.png")))
        .expect("write VM side image");

    let zoom_rect = Rect::new(
        0,
        0,
        200.min(reference.width as i32),
        150.min(reference.height as i32),
    );
    let zoomed = side_by_side(
        &zoom(&crop(&reference, zoom_rect), 3),
        &zoom(&crop(&ours, zoom_rect), 3),
        gap,
        &title,
        "bevel",
    );
    zoomed
        .save_png(&out.join(format!("{case}-zoom.png")))
        .expect("write VM zoom image");

    let (mean_error, differing) = mean_abs_error(&reference, &ours);
    rows.push(VmRow {
        case,
        window,
        crop: crop_rect,
        mean_error,
        differing,
        standins: standins.to_owned(),
        deltas: deltas.to_owned(),
    });
}

/// [`compare_vm`] for a pose compared to a sub-rectangle of the capture (the Explorer
/// captures include the taskbar, which is outside the application window).
#[allow(clippy::too_many_arguments)]
fn compare_vm_ref<A: Application>(
    rows: &mut Vec<VmRow>,
    guest: &str,
    name: &str,
    window: Rect,
    reference_crop: Rect,
    after: impl FnOnce(&mut Harness<A>),
    standins: &str,
    deltas: &str,
) {
    let reference_dir = vm_reference_dir().expect("the VM references exist");
    let full = load_reference(
        &reference_dir.join(guest).join(format!("{name}.crop.png")),
        [255, 255, 255],
    )
    .unwrap_or_else(|| panic!("{guest}/{name}.crop.png"));
    let reference = crop(&full, reference_crop);
    let desktop = render_on_desktop::<A>(after);
    let ours = crop(&desktop, window);
    assert_eq!(
        (reference.width, reference.height),
        (ours.width, ours.height),
        "{guest}-{name}: the reference crop and the bevel crop must be the same size"
    );

    let case = format!("{guest}-{name}");
    let out = vm_out_dir();
    let blink = out.join(format!("{case}-blink"));
    std::fs::create_dir_all(&blink).expect("create VM blink directory");
    reference
        .save_png(&blink.join("reference.png"))
        .expect("write VM reference.png");
    ours.save_png(&blink.join("bevel.png"))
        .expect("write VM bevel.png");

    let title = format!("reference: {guest}/{name}.crop.png (window)");
    let gap = 12;
    let side = side_by_side(&reference, &ours, gap, &title, "bevel");
    side.save_png(&out.join(format!("{case}-side.png")))
        .expect("write VM side image");

    let zoom_rect = Rect::new(
        0,
        0,
        200.min(reference.width as i32),
        150.min(reference.height as i32),
    );
    let zoomed = side_by_side(
        &zoom(&crop(&reference, zoom_rect), 3),
        &zoom(&crop(&ours, zoom_rect), 3),
        gap,
        &title,
        "bevel",
    );
    zoomed
        .save_png(&out.join(format!("{case}-zoom.png")))
        .expect("write VM zoom image");

    let (mean_error, differing) = mean_abs_error(&reference, &ours);
    rows.push(VmRow {
        case,
        window,
        crop: window,
        mean_error,
        differing,
        standins: standins.to_owned(),
        deltas: deltas.to_owned(),
    });
}

// ---------------------------------------------------------------------------
// Common dialogs: Find, Replace and Open (XP Luna and Windows Classic)
// ---------------------------------------------------------------------------

macro_rules! find_dialog_vm {
    ($name:ident, $setup:ident, $replace:expr) => {
        struct $name;

        impl Application for $name {
            type Message = ();

            fn init(ui: &mut Ui<()>) -> Self {
                $setup(ui);
                let owner = ui
                    .form()
                    .caption("Owner")
                    .position(0, 0)
                    .size(800, 600)
                    .id();
                let options = bevel::FindDialogOptions::new().show_whole_word(false);
                if $replace {
                    ui.replace_dialog(owner, options, |_| ());
                } else {
                    ui.find_dialog(owner, options, |_| ());
                }
                $name
            }

            fn update(&mut self, _message: (), _ui: &mut Ui<()>) {}
        }
    };
}

find_dialog_vm!(XpFindVm, xp_look_setup, false);
find_dialog_vm!(ClassicFindVm, classic_look_setup, false);
find_dialog_vm!(XpReplaceVm, xp_look_setup, true);
find_dialog_vm!(ClassicReplaceVm, classic_look_setup, true);

fn xp_look_setup(ui: &mut Ui<()>) {
    setup_xp_vm(ui, "Luna Blue", 0x6f99eb);
}

fn classic_look_setup(ui: &mut Ui<()>) {
    setup_classic_vm(ui, "Windows Standard");
}

macro_rules! open_dialog_vm {
    ($name:ident, $setup:ident) => {
        struct $name;

        impl Application for $name {
            type Message = ();

            fn init(ui: &mut Ui<()>) -> Self {
                $setup(ui);
                let owner = ui
                    .form()
                    .caption("Owner")
                    .position(0, 0)
                    .size(800, 600)
                    .id();
                let options = bevel::FileDialogOptions::new()
                    .caption("Open")
                    .initial_dir("/Documents")
                    .view(bevel::FileView::List)
                    .filters([
                        bevel::FileFilter::new("Text Documents (*.txt)", ["*.txt"]),
                        bevel::FileFilter::new("All Files (*.*)", ["*.*"]),
                    ]);
                // The Open dialog is modal to the owner and centered on the desktop.
                let _ = bevel::FileDialog::open(
                    ui,
                    owner,
                    options,
                    Box::new(bevel::MemoryFileSystem::demo()),
                    |_| (),
                    |_: bevel::FileDialogResult| (),
                );
                $name
            }

            fn update(&mut self, _message: (), _ui: &mut Ui<()>) {}
        }
    };
}

open_dialog_vm!(XpOpenVm, xp_look_setup);
open_dialog_vm!(ClassicOpenVm, classic_look_setup);

fn vm_review() {
    let Some(_dir) = vm_reference_dir() else {
        println!("no VM references found; skipped the VM lookalike cases");
        return;
    };
    println!(
        "writing VM lookalike comparisons to {}",
        vm_out_dir().display()
    );
    let mut rows = Vec::new();

    // ----- Common dialogs -------------------------------------------------------
    compare_vm_as::<XpFindVm>(
        &mut rows,
        "xp",
        "xp",
        "50-notepad-find",
        Rect::new(94, 227, 360, 135),
        Rect::new(50, 150, 360, 135),
        |_| {},
        "Find is real bevel widgets; Notepad has no whole-word row and the capture is the XP Luna fixed dialog.",
        "Unmeasured: whole-word row (hidden here, WordPad's option) and the places/toolbar layout use measured XP sizes.",
    );
    compare_vm_as::<ClassicFindVm>(
        &mut rows,
        "xp-classic",
        "xp",
        "60-notepad-find-classic",
        Rect::new(94, 220, 360, 125),
        Rect::new(50, 150, 360, 125),
        |_| {},
        "The same Find layout in the Windows Standard Classic scheme.",
        "Classic's caption is drawn in code with the scheme's measured colors.",
    );
    compare_vm_as::<XpReplaceVm>(
        &mut rows,
        "xp",
        "xp",
        "51-notepad-replace",
        Rect::new(103, 180, 351, 186),
        Rect::new(50, 150, 351, 186),
        |_| {},
        "Replace is real bevel widgets; the four buttons and two fields are at the capture's positions.",
        "Unmeasured: the empty band below Match case is the template's WordPad reserve.",
    );
    compare_vm_as::<ClassicReplaceVm>(
        &mut rows,
        "xp-classic",
        "xp",
        "61-notepad-replace-classic",
        Rect::new(102, 173, 351, 177),
        Rect::new(50, 150, 351, 177),
        |_| {},
        "The same Replace layout in Windows Classic.",
        "Classic's caption and button bevels are drawn in code.",
    );
    compare_vm_as::<XpOpenVm>(
        &mut rows,
        "xp",
        "xp",
        "53-notepad-open",
        Rect::new(49, 100, 562, 450),
        Rect::new(119, 75, 562, 450),
        |_| {},
        "The places bar, folder combo, Up/New Folder/Views toolbar, file list, file name and filter combos and buttons are real bevel widgets; glyphs are original.",
        "Derived: the fake folder tree is a flat demo tree, not the guest's shell folders; places labels are generic.",
    );
    compare_vm_as::<ClassicOpenVm>(
        &mut rows,
        "xp-classic",
        "xp",
        "62-notepad-open-classic",
        Rect::new(50, 100, 562, 450),
        Rect::new(119, 75, 562, 450),
        |_| {},
        "The XP common-dialog layout in Windows Classic, with Classic widget drawing.",
        "Classic's places bar selection and list selection use the scheme colors.",
    );

    // ----- Windows XP SP3, Luna -------------------------------------------------
    let xp_note = Rect::new(44, 58, 600, 404);
    let xp_note_crop = Rect::new(43, 56, 602, 408);
    compare_vm::<XpNotepadVm>(
        &mut rows,
        "xp",
        "01-notepad",
        xp_note,
        xp_note_crop,
        |_| {},
        "The document is a Memo (multiline edit) with both bars, drawn in 10 pt bevel Mono (Courier New metrics: 8 px cells against the capture's 8 px; `line_pitch(13)` matches Lucida Console's 13 px line; cap 9 vs 10).",
        "None measured: the window rectangle and client origin match; the caption/menu/edit geometry is the same as the earlier XP case.",
    );
    compare_vm::<XpNotepadVm>(
        &mut rows,
        "xp",
        "02-notepad-file-menu",
        xp_note,
        Rect::new(43, 56, 602, 192),
        open_file_menu::<XpNotepadVm>,
        "The document is a Memo; the File menu is opened with Alt+Down and uses bevel menu art.",
        "None measured: the menu bar and File menu items/shortcuts are drawn at the capture's positions.",
    );
    compare_vm::<XpNotepadVm>(
        &mut rows,
        "xp",
        "03-notepad-format-menu",
        xp_note,
        Rect::new(43, 56, 602, 151),
        open_format_menu::<XpNotepadVm>,
        "The document text is painted on a white Canvas; the Format menu is opened with Alt and the `&o` mnemonic.",
        "None measured: the flat Format bar highlight, two-item popup and its shadow are drawn at the capture's positions.",
    );
    compare_vm::<XpNotepadOliveVm>(
        &mut rows,
        "xp",
        "11-notepad-file-menu-olive",
        xp_note,
        Rect::new(43, 56, 602, 192),
        open_file_menu::<XpNotepadOliveVm>,
        "Same as 02, with the Luna Olive Green scheme.",
        "The olive menu highlight is the measured flat (147,160,112) with white text.",
    );
    compare_vm::<XpNotepadOliveVm>(
        &mut rows,
        "xp",
        "12-notepad-format-menu-olive",
        xp_note,
        Rect::new(43, 56, 602, 151),
        open_format_menu::<XpNotepadOliveVm>,
        "Same as 03, with the Luna Olive Green scheme.",
        "The olive menu highlight is the measured flat (147,160,112) with white text.",
    );
    compare_vm::<XpNotepadSilverVm>(
        &mut rows,
        "xp",
        "17-notepad-file-menu-silver",
        xp_note,
        Rect::new(43, 56, 602, 192),
        open_file_menu::<XpNotepadSilverVm>,
        "Same as 02, with the Luna Silver scheme.",
        "The silver menu highlight is the measured flat (187,183,199) with black text; the popup border is (157,157,161).",
    );
    compare_vm::<XpNotepadSilverVm>(
        &mut rows,
        "xp",
        "18-notepad-format-menu-silver",
        xp_note,
        Rect::new(43, 56, 602, 151),
        open_format_menu::<XpNotepadSilverVm>,
        "Same as 03, with the Luna Silver scheme.",
        "The silver menu highlight is the measured flat (187,183,199) with black text.",
    );

    compare_vm::<XpMouseBlue>(
        &mut rows,
        "xp",
        "04-mouse-buttons",
        Rect::new(66, 87, 404, 455),
        Rect::new(67, 90, 399, 455),
        |_| {},
        "The mouse picture and folder preview are blank sunken Canvas boxes; buttons, tabs, group boxes, slider and check boxes are real bevel widgets.",
        "The capture crop is 1 px inside the left border and cuts the right border, as measured; the bevel crop uses the same rectangle.",
    );
    compare_vm::<XpPointerOptionsVm>(
        &mut rows,
        "xp",
        "06-mouse-pointer-options",
        Rect::new(88, 111, 404, 455),
        Rect::new(90, 109, 400, 456),
        |_| {},
        "Pointer, Snap To and Visibility icons are simple Canvas glyphs; sliders and check boxes are real widgets.",
        "The capture crop starts 2 px inside the window on the left and 2 px above on top.",
    );
    compare_vm::<XpDisplayAppearanceVm>(
        &mut rows,
        "xp",
        "08-display-appearance",
        Rect::new(22, 29, 404, 455),
        Rect::new(23, 29, 402, 456),
        |_| {},
        "The appearance preview (inactive/active windows, message box, scroll bar) is drawn with Canvas primitives; the three combo boxes, buttons and tabs are real widgets.",
        "The preview is an original primitive drawing, not the capture's pixels.",
    );
    compare_vm::<XpMessageBoxVm>(
        &mut rows,
        "xp",
        "23-message-box",
        Rect::new(308, 250, 191, 126),
        Rect::new(307, 248, 186, 127),
        |_| {},
        "The warning icon is a Canvas triangle with an exclamation mark; the text and OK button are real widgets.",
        "The capture crop is 6 px narrower than the window (the right border is outside it); the same crop is used for bevel.",
    );
    compare_vm::<XpDateTimeVm>(
        &mut rows,
        "xp",
        "24-date-and-time",
        Rect::new(88, 116, 404, 348),
        Rect::new(89, 117, 401, 348),
        |_| {},
        "The month calendar and analog clock are Canvas stand-ins; the year/time spin buttons are Canvas glyphs; combos, edit fields, labels and buttons are real widgets.",
        "Calendar day layout and clock hands are approximate primitive drawings.",
    );
    compare_vm::<XpRunVm>(
        &mut rows,
        "xp",
        "25-run-dialog",
        Rect::new(3, 380, 347, 186),
        Rect::new(5, 381, 345, 184),
        |_| {},
        "The Run icon is a simple Canvas glyph; the text, Open combo and buttons are real widgets.",
        "The capture crop starts 2 px inside the left border and 1 px below the top.",
    );
    compare_vm::<XpMouseOlive>(
        &mut rows,
        "xp",
        "13-mouse-buttons-olive",
        Rect::new(66, 87, 404, 455),
        Rect::new(66, 89, 400, 455),
        |_| {},
        "Same as 04: blank mouse/folder Canvas boxes, real widgets elsewhere.",
        "Luna Olive Green scheme; the wallpaper stays the blue desktop, so the flat background is the blue sample.",
    );
    compare_vm::<XpMouseOlive>(
        &mut rows,
        "xp",
        "14-mouse-buttons-hover-apply-olive",
        Rect::new(66, 87, 404, 455),
        Rect::new(66, 89, 400, 455),
        |_| {},
        "Same as 13; the OS pointer over the disabled Apply button is not drawn.",
        "Luna Olive Green; Apply is disabled in the capture too, so there is no hot button state.",
    );
    compare_vm::<XpPointerOptionsOliveVm>(
        &mut rows,
        "xp",
        "15-mouse-pointer-options-olive",
        Rect::new(66, 87, 404, 455),
        Rect::new(66, 89, 400, 455),
        |_| {},
        "Same as 06, with the Luna Olive Green scheme.",
        "Pointer, Snap To and Visibility icons are simple Canvas glyphs.",
    );
    compare_vm::<XpMouseSilver>(
        &mut rows,
        "xp",
        "19-mouse-buttons-silver",
        Rect::new(44, 58, 404, 455),
        Rect::new(45, 57, 400, 455),
        |_| {},
        "Same as 04: blank mouse/folder Canvas boxes, real widgets elsewhere.",
        "Luna Silver scheme; the wallpaper stays the blue desktop.",
    );
    compare_vm::<XpMouseSilver>(
        &mut rows,
        "xp",
        "20-mouse-buttons-hover-apply-silver",
        Rect::new(44, 58, 404, 455),
        Rect::new(45, 57, 400, 455),
        |_| {},
        "Same as 19; the OS pointer over the disabled Apply button is not drawn.",
        "Luna Silver; Apply is disabled in the capture too.",
    );
    compare_vm::<XpPointerOptionsSilverVm>(
        &mut rows,
        "xp",
        "21-mouse-pointer-options-silver",
        Rect::new(44, 58, 404, 455),
        Rect::new(45, 57, 400, 455),
        |_| {},
        "Same as 06, with the Luna Silver scheme.",
        "Pointer, Snap To and Visibility icons are simple Canvas glyphs.",
    );

    compare_vm_ref::<XpExplorerVm>(
        &mut rows,
        "xp",
        "22-explorer",
        Rect::new(0, 0, 800, 570),
        Rect::new(0, 0, 800, 570),
        |_| {},
        "The window is the XP frame and caption, a Menu, a flat ToolBar, an address Panel (Label, ComboBox, Go ToolBar), a TreeView, a Splitter, a grouped ListView and no status bar.",
        "The capture includes a 30 px taskbar below the maximized window, so the comparison is the 800×570 window only. Tree rows use the theme's 18 px metric and 19 px indent; list groups use the new ListView group style.",
    );

    // ----- Windows XP SP3, Windows Classic style --------------------------------
    //
    // The crops are the measured window rectangles only, so no desktop margin is compared.
    // 01–32 were captured with XP's "Windows Standard" scheme and 33–35 with "Windows
    // Classic"; bevel's scheme names now match XP's.
    let classic_note = Rect::new(44, 58, 600, 404);
    compare_vm_as::<ClassicNotepadVm>(
        &mut rows,
        "classic",
        "xp-classic",
        "01-notepad",
        classic_note,
        classic_note,
        |_| {},
        "The document is a Memo in 10 pt bevel Mono (8 px cells, `line_pitch(13)` against the capture's 13 px; cap 9 vs 10).",
        "Same 600×404 window as Luna 01: a 4 px frame and 18 px caption give a 6 px taller client, so the Memo is 341 (outer 358) rather than Luna's 333.",
    );
    compare_vm_as::<ClassicNotepadFileMenuVm>(
        &mut rows,
        "classic",
        "xp-classic",
        "02-notepad-file-menu",
        classic_note,
        classic_note,
        open_file_menu::<ClassicNotepadFileMenuVm>,
        "The document is a Memo; the File menu is opened with Alt+Down and uses bevel menu art.",
        "The crop is the full window rectangle (the classic menu popup sits inside it); the menu bar is the measured 19 px.",
    );
    compare_vm_as::<ClassicNotepadFormatMenuVm>(
        &mut rows,
        "classic",
        "xp-classic",
        "03-notepad-format-menu",
        classic_note,
        classic_note,
        open_format_menu::<ClassicNotepadFormatMenuVm>,
        "The Format menu is opened with Alt and the `&o` mnemonic.",
        "The crop is the full window rectangle; the classic menu bar and popup are bevel menu art.",
    );
    compare_vm_as::<ClassicMouseButtonsVm>(
        &mut rows,
        "classic",
        "xp-classic",
        "04-mouse-buttons",
        Rect::new(44, 44, 404, 448),
        Rect::new(44, 44, 404, 448),
        |_| {},
        "The mouse picture and folder preview are blank sunken Canvas boxes; buttons, tabs, group boxes, slider and check boxes are real bevel widgets.",
        "The client is the same 398×423 as Luna 04; the window is 404×448 with the classic 3 px dialog frame and 18 px caption, seated at (44,44).",
    );
    compare_vm_as::<ClassicMouseButtonsVm>(
        &mut rows,
        "classic",
        "xp-classic",
        "05-mouse-buttons-hover-apply",
        Rect::new(44, 44, 404, 448),
        Rect::new(44, 44, 404, 448),
        |_| {},
        "Same as 04; the OS pointer is not drawn and Apply is disabled in the capture.",
        "The only pixel differences from 04 are outside the window, so this case reuses the 04 render.",
    );
    compare_vm_as::<ClassicPointerOptionsVm>(
        &mut rows,
        "classic",
        "xp-classic",
        "06-mouse-pointer-options",
        Rect::new(44, 44, 404, 448),
        Rect::new(44, 44, 404, 448),
        |_| {},
        "Pointer, Snap To and Visibility icons are simple Canvas glyphs; sliders and check boxes are real widgets.",
        "Same 398×423 client as Luna 06, re-seated to (44,44); the window is 404×448.",
    );
    compare_vm_as::<ClassicDisplayAppearanceVm>(
        &mut rows,
        "classic",
        "xp-classic",
        "08-display-appearance",
        Rect::new(22, 29, 404, 448),
        Rect::new(22, 29, 404, 448),
        |_| {},
        "The appearance preview is an original Canvas drawing of the classic sample (gray frames, navy caption, face message box); the combo boxes, buttons and tabs are real widgets.",
        "Same origin as Luna 08 and the same 398×423 client; the window is 7 px shorter. The preview layout reuses the XP sample rectangles with the Windows Standard colors, so its pixels are a stand-in, not a measured copy.",
    );
    compare_vm_as::<ClassicMessageBoxVm>(
        &mut rows,
        "classic",
        "xp-classic",
        "23-message-box",
        Rect::new(308, 249, 191, 119),
        Rect::new(308, 249, 191, 119),
        |_| {},
        "The warning icon is a Canvas triangle with an exclamation mark; the text and OK button are real widgets.",
        "Same 185×94 client as Luna 23 (1 px higher, 7 px shorter window); the icon, text and 73×21 OK sit at the same client coordinates.",
    );
    compare_vm_as::<ClassicDateTimeVm>(
        &mut rows,
        "classic",
        "xp-classic",
        "24-date-and-time",
        Rect::new(110, 110, 404, 341),
        Rect::new(110, 110, 404, 341),
        |_| {},
        "The month calendar and analog clock are Canvas stand-ins; the year/time spin buttons are Canvas glyphs; combos, edit fields, labels and buttons are real widgets.",
        "Same 398×316 client as Luna 24, re-seated to (110,110); the window is 404×341.",
    );
    compare_vm_as::<ClassicRunVm>(
        &mut rows,
        "classic",
        "xp-classic",
        "25-run-dialog",
        Rect::new(5, 389, 347, 179),
        Rect::new(5, 389, 347, 179),
        |_| {},
        "The Run icon is a simple Canvas glyph; the text, Open combo and buttons are real widgets.",
        "Same 341×154 client as Luna 25, re-seated to (5,389); the window is 347×179.",
    );
    compare_vm_as::<ClassicNotepadEditMenuVm>(
        &mut rows,
        "classic",
        "xp-classic",
        "30-notepad-edit-menu",
        classic_note,
        classic_note,
        open_edit_menu::<ClassicNotepadEditMenuVm>,
        "The document is a Memo; the Edit menu is opened with Alt and the `&e` mnemonic.",
        "The crop is the full 600×404 window; the measured 19 px menu bar and the Edit popup are bevel menu art.",
    );
    compare_vm_as::<ClassicRegeditVm>(
        &mut rows,
        "classic",
        "xp-classic",
        "31-regedit-tree",
        Rect::new(132, 132, 600, 406),
        Rect::new(132, 132, 600, 406),
        |_| {},
        "A simple Registry Editor: menu bar, TreeView of the five hives under My Computer, a ListView value pane and a status bar. No icons or real registry content.",
        "The measured panes are a 220 px tree, a sunken splitter at client x 220 and a 20 px status bar at client y 355. The tree's hive rows are added programmatically; regedit's own toolbar/state is not reproduced.",
    );
    compare_vm_as::<ClassicWordPadVm>(
        &mut rows,
        "classic",
        "xp-classic",
        "32-wordpad-toolbar",
        Rect::new(22, 29, 600, 404),
        Rect::new(22, 29, 600, 404),
        |_| {},
        "Menu bar, two ToolBars, three ComboBoxes, a Canvas ruler, a white document Canvas, a scroll bar and a status bar; the glyphs are Canvas text.",
        "Seated at (22,29) with the same 600×404 window and 592 px client width as the Luna WordPad builder; the classic client is 6 px taller.",
    );
    compare_vm_as::<ClassicNotepadOldVm>(
        &mut rows,
        "classic",
        "xp-classic",
        "33-notepad-windows-classic-scheme",
        classic_note,
        classic_note,
        |_| {},
        "Same Notepad builder as 01, with the Windows Classic scheme (the older gray look).",
        "The c0c0c0 face, 000080→1084d0 caption and black 3-D dark shadow are the measured scheme colors.",
    );
    compare_vm_as::<ClassicNotepadFileMenuOldVm>(
        &mut rows,
        "classic",
        "xp-classic",
        "34-notepad-file-menu-windows-classic-scheme",
        classic_note,
        classic_note,
        open_file_menu::<ClassicNotepadFileMenuOldVm>,
        "Same as 02 with the Windows Classic scheme (the older gray look).",
        "The menu highlight and popup border take the c0c0c0/000080 scheme colors.",
    );
    compare_vm_as::<ClassicMouseOldVm>(
        &mut rows,
        "classic",
        "xp-classic",
        "35-mouse-buttons-windows-classic-scheme",
        Rect::new(44, 44, 404, 448),
        Rect::new(44, 44, 404, 448),
        |_| {},
        "Same as 04 with the Windows Classic scheme (the older gray look).",
        "The c0c0c0 face, 000080→1084d0 caption and black dark shadow are the measured scheme colors.",
    );

    // ----- Windows Vista SP2, Vista Basic ---------------------------------------
    let vista_note = Rect::new(115, 115, 600, 409);
    let vista_note_crop = Rect::new(110, 110, 606, 417);
    compare_vm::<VistaNotepadVm>(
        &mut rows,
        "vista",
        "01-notepad",
        vista_note,
        vista_note_crop,
        |_| {},
        "The document is a Memo in 10 pt bevel Mono (8 px cells, `line_pitch(13)` against the capture's 13 px; cap 9 vs 10).",
        "None measured: the capture's 28 px resizable caption and frame match the theme's.",
    );
    compare_vm::<VistaNotepadVm>(
        &mut rows,
        "vista",
        "02-notepad-file-menu",
        vista_note,
        vista_note_crop,
        open_file_menu::<VistaNotepadVm>,
        "The document is a Memo; the File menu is opened with Alt+Down.",
        "As 01: the capture's caption and frame match the theme's.",
    );
    compare_vm::<VistaNotepadVm>(
        &mut rows,
        "vista",
        "03-notepad-format-menu",
        vista_note,
        vista_note_crop,
        open_format_menu::<VistaNotepadVm>,
        "The Format menu is opened with Alt and the `&o` mnemonic; the menu bar shows the pressed box.",
        "As 01: the capture's 28 px caption and frame match the theme's.",
    );
    compare_vm::<VistaMouseButtonsVm>(
        &mut rows,
        "vista",
        "04-mouse-buttons",
        Rect::new(46, 46, 414, 459),
        Rect::new(46, 46, 418, 463),
        |_| {},
        "The mouse picture is an original 93×100 gray-band stand-in at (275,50); the folder is a 28×30 glyph at (322,206); all other controls are real widgets.",
        "The client area is 398×423 (shared with the XP dialog). The measured Vista metrics put the push buttons at 73×21, the trackbar at (106,222,116,30) and the check box at x=30.",
    );
    compare_vm::<VistaPointerOptionsVm>(
        &mut rows,
        "vista",
        "06-mouse-pointer-options",
        Rect::new(46, 46, 414, 459),
        Rect::new(46, 46, 418, 463),
        |_| {},
        "Pointer, Snap To and Visibility icons are Canvas glyphs; sliders and check boxes are real widgets.",
        "The Motion/Snap To/Visibility group boxes are the measured (21,40,357,97), (21,145,357,60) and (21,214,357,157); the slider channels sit at y=91 and 265.",
    );
    compare_vm::<VistaAppearanceVm>(
        &mut rows,
        "vista",
        "09-window-color-appearance",
        Rect::new(115, 107, 414, 459),
        Rect::new(111, 106, 422, 458),
        |_| {},
        "The window preview is an original primitive drawing at the measured (24,40,351,188); the color-scheme list is a ListBox; buttons and tabs are real widgets.",
        "The list is (21,274,197,95) with the measured flat #3399ff selection; Effects/Advanced are 79×21 at x=297.",
    );
    compare_vm_ref::<VistaComputerVm>(
        &mut rows,
        "vista",
        "10-explorer-computer",
        Rect::new(0, 0, 800, 570),
        Rect::new(0, 0, 800, 570),
        |_| {},
        "The address band is a Panel with Back/Forward Buttons, a ComboBox and a Search Edit; the command band is a flat ToolBar; the left pane is two TreeViews; the details view is a ListView with groups; the capacity bar is a ProgressBar in Capacity style; the status pane is a Panel with Labels.",
        "The capture is maximized and its crop includes five taskbar rows below the window, so the comparison is the 800×570 window only. Icons are omitted; the form is offset so its 800×542 client lands at the crop's (0,28).",
    );
    compare_vm::<VistaMessageBoxVm>(
        &mut rows,
        "vista",
        "11-message-box",
        Rect::new(287, 229, 242, 169),
        Rect::new(286, 226, 247, 176),
        |_| {},
        "The warning icon is a Canvas triangle; text and OK are real widgets.",
        "The white body is 84 rows and the gray command strip the rest; the 86×24 OK sits at (131,97).",
    );
    compare_vm::<VistaDateTimeVm>(
        &mut rows,
        "vista",
        "12-date-and-time",
        Rect::new(23, 23, 463, 461),
        Rect::new(19, 19, 471, 465),
        |_| {},
        "The analog clock is an original stand-in at (24,50,126,126); the date/time text, buttons, check box and blue help link are real widgets.",
        "The measured Date/Time labels, the 166×21 Change buttons at y=165/249 and the (89,207) rule replace the XP property-sheet layout.",
    );
    compare_vm::<VistaRunVm>(
        &mut rows,
        "vista",
        "14-run-dialog",
        Rect::new(8, 333, 427, 233),
        Rect::new(6, 329, 433, 235),
        |_| {},
        "The Run icon and UAC shield are Canvas glyphs; text, combo and buttons are real widgets.",
        "The white sheet ends at y=136; the combo is 320×23 at (63,69) and the 86×24 buttons sit at y=155. The crop includes 2 px of wallpaper left of the frame and 4 px above.",
    );

    write_vm_summary(&rows);
    println!("VM lookalike comparisons: {} cases", rows.len());
}

fn write_vm_summary(rows: &[VmRow]) {
    let mut text = String::new();
    text.push_str("# VM reference lookalike comparisons\n\n");
    text.push_str(
        "Generated by `cargo test -p bevel --features theme-xp,theme-vista --test lookalike -- --ignored --nocapture`.\n\
         Left column of each `-side.png` is the untracked lossless VM capture crop; right column is bevel.\n\
         References are measurement-only and never copied into the repository.\n\n",
    );
    text.push_str(&format!(
        "References: `{}` (override with `BEVEL_VM_REFERENCE`).\n\n",
        vm_reference_dir()
            .map(|p| p.display().to_string())
            .unwrap_or_default()
    ));
    text.push_str(
        "| case | window (x,y w×h) | crop (x,y w×h) | mean abs err (0-255) | pixels >2 |\n\
         |------|------------------|----------------|---------------------:|----------:|\n",
    );
    for row in rows {
        text.push_str(&format!(
            "| {} | {},{} {}×{} | {},{} {}×{} | {:.2} | {} |\n",
            row.case,
            row.window.x,
            row.window.y,
            row.window.width,
            row.window.height,
            row.crop.x,
            row.crop.y,
            row.crop.width,
            row.crop.height,
            row.mean_error,
            row.differing
        ));
    }
    text.push_str(
        "\n`mean abs err` and `pixels >2` compare the two crops numerically as guidance only; \
         the request is a review render, not an art acceptance gate.\n\n",
    );
    text.push_str(
        "Each bevel form is positioned at the window rectangle measured in the full 800×600 capture, \
         so the window origin/size itself has no delta; the crop rectangle below is the capture's \
         own crop and is applied to both images. Client coordinates of controls are measured from \
         the capture's client origin. Where a pose cannot reproduce the capture (notably the \
         maximized Explorer window), the following notes record it.\n\n",
    );
    text.push_str("## Stand-ins and measured deltas\n\n");
    for row in rows {
        text.push_str(&format!("### {}\n\n", row.case));
        text.push_str(&format!("- Stand-ins: {}\n", row.standins));
        text.push_str(&format!("- Deltas: {}\n\n", row.deltas));
    }
    std::fs::write(vm_out_dir().join("summary.md"), text).expect("write VM summary.md");
}

// ---------------------------------------------------------------------------
// The review itself
// ---------------------------------------------------------------------------

fn render<A: Application>(width: u32, height: u32) -> Screenshot {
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

    // Comparison renders against the lossless XP SP3 / Vista SP2 VM captures.
    vm_review();

    println!("done");
}

// Keep the imports that only some layouts use from tripping `-D warnings`.
#[allow(dead_code)]
fn _unused(_: Alignment, _: Anchors, _: FormId, _: Panel, _: PanelBevel, _: StatusPanel) {}

// ---------------------------------------------------------------------------
// Font dialog lookalike
// ---------------------------------------------------------------------------

struct FontLookalike;

impl Application for FontLookalike {
    type Message = ();

    fn init(ui: &mut Ui<()>) -> Self {
        setup_xp(ui);
        let families = ui.font_families();
        let mut form = ui.form().caption("Font").position(0, 0).size(430, 300);
        form.add(
            bevel::FontDialog::new(families, bevel::FontChoice::new("MS Sans Serif", 8))
                .bounds(0, 0, 424, 272),
        );
        Self
    }

    fn update(&mut self, _message: (), _ui: &mut Ui<()>) {}
}

/// The XP Notepad Font dialog capture (untracked) versus bevel's dialog. This is a
/// measurement case, not a regression test: the capture is the partial ChooseFont (no
/// Effects/Color), so the shared 424×272 client area is compared from its first label.
#[test]
#[ignore]
fn font_dialog_lookalike() {
    let Some(dir) = reference_dir("xp") else {
        eprintln!("no XP reference directory; skipping the Font dialog lookalike");
        return;
    };
    let path = dir.join("xp-font-dialog.png");
    if !path.is_file() {
        eprintln!(
            "missing {}; skipping the Font dialog lookalike",
            path.display()
        );
        return;
    }
    let Some(reference) = load_reference(&path, [255, 255, 255]) else {
        eprintln!("could not read {}; skipping", path.display());
        return;
    };
    let mut h = Harness::<FontLookalike>::new(430, 300).expect("a GPU adapter");
    let rendered = h.render();
    let dialog = h
        .find::<bevel::FontDialog<()>>("Font")
        .expect("the font dialog is up");
    let rect = h.widget_rect(dialog).expect("the dialog is laid out");
    let bevel_image = crop(&rendered, rect);
    let reference = crop(
        &reference,
        Rect::new(72, 227, bevel_image.width as i32, bevel_image.height as i32),
    );
    let count = (bevel_image.pixels.len()).min(reference.pixels.len());
    let mut total = 0u64;
    let mut channels = 0u64;
    for (a, b) in bevel_image
        .pixels
        .as_chunks::<4>()
        .0
        .iter()
        .zip(reference.pixels.as_chunks::<4>().0)
        .take(count / 4)
    {
        for channel in 0..3 {
            total += u64::from(a[channel].abs_diff(b[channel]));
            channels += 1;
        }
    }
    let mean = total as f64 / channels.max(1) as f64;
    println!("font dialog lookalike mean error: {mean:.2}/255");
    write_comparisons(
        "font-dialog",
        &reference,
        &bevel_image,
        "XP Notepad ChooseFont",
        Rect::new(0, 0, 200, 140),
    );
}
