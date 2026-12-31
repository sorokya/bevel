//! Developer hooks, enabled with environment variables (desktop only).
//!
//! - `BEVEL_SCREENSHOT=<dir>`: render each window's first frame offscreen, save it as
//!   `<dir>/<caption>.png` (`desktop.png` for a virtual-window desktop), then exit. Nothing is
//!   read back from the screen.
//! - `RUST_LOG=bevel::dev=debug`: log each message dispatched to `update` (with a running
//!   count), so scripted end-to-end tests can tell that input reached the app.

use std::{
    collections::HashSet,
    fs::File,
    io::BufWriter,
    path::{Path, PathBuf},
    time::Instant,
};

use winit::window::WindowId;

pub(super) struct DevHooks {
    started: Instant,
    first_frame_reported: bool,
    screenshot_dir: Option<PathBuf>,
    captured: HashSet<WindowId>,
    dispatched: u64,
}

impl DevHooks {
    pub fn from_env(started: Instant) -> Self {
        Self {
            started,
            first_frame_reported: false,
            screenshot_dir: std::env::var_os("BEVEL_SCREENSHOT").map(PathBuf::from),
            captured: HashSet::new(),
            dispatched: 0,
        }
    }

    /// Called before each message is handed to `update`.
    pub fn dispatched(&mut self) {
        self.dispatched += 1;
        log::debug!(target: "bevel::dev", "dispatched message {}", self.dispatched);
    }

    /// Called after a frame was presented.
    pub fn presented(&mut self) {
        if !self.first_frame_reported {
            self.first_frame_reported = true;
            log::info!(
                "first frame presented {:.1} ms after start",
                self.started.elapsed().as_secs_f64() * 1000.0
            );
        }
    }

    /// Whether frames are being captured for `BEVEL_SCREENSHOT`.
    pub fn screenshot_mode(&self) -> bool {
        self.screenshot_dir.is_some()
    }

    /// Whether `window`'s frame should be captured now.
    pub fn wants_capture(&self, window: WindowId) -> bool {
        self.screenshot_dir.is_some() && !self.captured.contains(&window)
    }

    pub fn save_capture(
        &mut self,
        window: WindowId,
        name: &str,
        (width, height): (u32, u32),
        rgba: &[u8],
    ) {
        self.captured.insert(window);
        let Some(dir) = &self.screenshot_dir else {
            return;
        };
        let name: String = name
            .chars()
            .map(|c| if c.is_alphanumeric() { c } else { '_' })
            .collect();
        let path = dir.join(format!("{name}.png"));
        match write_png(&path, width, height, rgba) {
            Ok(()) => log::info!("saved {}", path.display()),
            Err(error) => log::error!("couldn't save {}: {error}", path.display()),
        }
    }

    /// Whether screenshot mode has captured every window and the app should exit.
    pub fn done(&self, windows: usize) -> bool {
        self.screenshot_dir.is_some() && windows > 0 && self.captured.len() >= windows
    }
}

pub(super) fn write_png(path: &Path, width: u32, height: u32, rgba: &[u8]) -> std::io::Result<()> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let mut encoder = png::Encoder::new(BufWriter::new(File::create(path)?), width, height);
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    let mut writer = encoder.write_header().map_err(std::io::Error::other)?;
    writer
        .write_image_data(rgba)
        .map_err(std::io::Error::other)?;
    writer.finish().map_err(std::io::Error::other)
}
