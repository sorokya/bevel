//! Shared helper for the examples' ignored `site_capture` tests. `cargo xtask site capture`
//! sets `BEVEL_SITE_OUT` and `BEVEL_SITE_SCENES` and runs them in release; each scene is
//! rendered through the headless test harness once at 1x and once at 2x, with a virtual clock
//! and no blinking caret, so the output is deterministic.

use std::{
    env, fs,
    path::{Path, PathBuf},
};

use bevel::{
    Application, Rect,
    testing::{Harness, Screenshot},
};

/// The folder `cargo xtask site capture` asked captures to be written to, if any.
pub fn output_dir() -> Option<PathBuf> {
    env::var_os("BEVEL_SITE_OUT").map(PathBuf::from)
}

/// Whether `name` was requested by the current capture run.
pub fn wanted(name: &str) -> bool {
    let Ok(requested) = env::var("BEVEL_SITE_SCENES") else {
        return false;
    };
    let requested = requested.trim();
    if requested.is_empty() || requested == "all" {
        return true;
    }
    let index_alias = name
        .strip_prefix("examples/")
        .map(|example| format!("index/{example}"));
    requested
        .split(',')
        .map(str::trim)
        .any(|scene| scene == name || index_alias.as_deref() == Some(scene))
}

/// The whole headless desktop, for a capture at its natural size.
#[allow(dead_code)]
pub fn desktop(width: u32, height: u32) -> Rect {
    Rect::new(0, 0, width as i32, height as i32)
}

/// The active windows (and any popups) on the headless desktop, without the desk around them.
pub fn scene<A: Application>(harness: &Harness<A>) -> Rect {
    harness.scene_bounds().expect("an open window")
}

/// The top-left `width × height` cut-out of `rect`.
#[allow(dead_code)]
pub fn cut(rect: Rect, width: i32, height: i32) -> Rect {
    Rect::new(
        rect.x,
        rect.y,
        width.min(rect.width).max(0),
        height.min(rect.height).max(0),
    )
}

/// Grows `rect` on every side by `margin`, kept inside `bounds`.
#[allow(dead_code)]
pub fn around(rect: Rect, margin: i32, bounds: Rect) -> Rect {
    let left = (rect.x - margin).max(bounds.x);
    let top = (rect.y - margin).max(bounds.y);
    let right = (rect.right() + margin).min(bounds.right());
    let bottom = (rect.bottom() + margin).min(bounds.bottom());
    Rect::new(left, top, right - left, bottom - top)
}

/// Renders `name` at 1x and 2x. `drive` builds the scene on the harness and returns the
/// logical-pixel rectangle to cut out of the desktop (usually the whole desktop or a widget
/// with a small margin).
pub fn capture<A: Application>(
    out: &Path,
    name: &str,
    width: u32,
    height: u32,
    drive: impl Fn(&mut Harness<A>) -> Rect,
) {
    for scale in [1u32, 2] {
        let mut harness = Harness::<A>::scaled(width, height, scale).expect("a GPU adapter");
        harness.use_virtual_clock();
        harness.ui().set_caret_blink(false);
        let rect = drive(&mut harness);
        let bounds = Rect::new(0, 0, width as i32, height as i32);
        let rect = Rect::new(
            rect.x.clamp(bounds.x, bounds.right()),
            rect.y.clamp(bounds.y, bounds.bottom()),
            rect.width.max(0),
            rect.height.max(0),
        );
        assert!(
            !rect.is_empty(),
            "site capture `{name}` returned an empty crop"
        );
        let image = harness.render();
        let cropped = crop(&image, rect, scale);
        let file = if scale == 1 {
            format!("{name}.png")
        } else {
            format!("{name}@2x.png")
        };
        let path = out.join(file);
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).expect("create capture folder");
        }
        cropped.save_png(&path).expect("write capture png");
        eprintln!(
            "site capture: {} -> {} ({}x{})",
            name,
            path.display(),
            cropped.width,
            cropped.height
        );
        if let Some(example) = name.strip_prefix("examples/") {
            let index = cut(rect, 280, 180);
            assert!(
                index.width == 280 && index.height == 180,
                "example `{example}` is too small for its 280x180 index cut-out"
            );
            let index_cropped = crop(&image, index, scale);
            let index_file = if scale == 1 {
                format!("index/{example}.png")
            } else {
                format!("index/{example}@2x.png")
            };
            let index_path = out.join(index_file);
            if let Some(parent) = index_path.parent() {
                fs::create_dir_all(parent).expect("create index capture folder");
            }
            index_cropped
                .save_png(&index_path)
                .expect("write index capture png");
            eprintln!(
                "site capture: index/{example} -> {} ({}x{})",
                index_path.display(),
                index_cropped.width,
                index_cropped.height
            );
        }
    }
}

/// Copies the logical `rect` (scaled by the harness scale) out of `image`.
fn crop(image: &Screenshot, rect: Rect, scale: u32) -> Screenshot {
    let x = rect.x as u32 * scale;
    let y = rect.y as u32 * scale;
    let width = rect.width as u32 * scale;
    let height = rect.height as u32 * scale;
    assert!(
        x + width <= image.width && y + height <= image.height,
        "crop {rect:?} at scale {scale} is outside {}x{}",
        image.width,
        image.height
    );
    let stride = image.width as usize * 4;
    let row = width as usize * 4;
    let mut pixels = Vec::with_capacity(row * height as usize);
    for line in y..y + height {
        let start = line as usize * stride + x as usize * 4;
        pixels.extend_from_slice(&image.pixels[start..start + row]);
    }
    Screenshot {
        width,
        height,
        pixels,
    }
}
