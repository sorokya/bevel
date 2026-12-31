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
    testing::{Harness, Image},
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
    requested.is_empty()
        || requested == "all"
        || requested
            .split(',')
            .map(str::trim)
            .any(|scene| scene == name)
}

/// The whole headless desktop, for a capture at its natural size.
pub fn desktop(width: u32, height: u32) -> Rect {
    Rect::new(0, 0, width as i32, height as i32)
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
        let mut harness = Harness::<A>::with_scale(width, height, scale).expect("a GPU adapter");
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
    }
}

/// Copies the logical `rect` (scaled by the harness scale) out of `image`.
fn crop(image: &Image, rect: Rect, scale: u32) -> Image {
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
    Image {
        width,
        height,
        pixels,
    }
}
