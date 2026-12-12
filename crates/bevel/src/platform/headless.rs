//! Running an app without a display, for tests (re-exported as `bevel::testing`).

use std::{cell::RefCell, path::PathBuf, rc::Rc};

use winit::{dpi::PhysicalSize, window::WindowId};

use super::{GpuState, Headless, Host, HostKind, HostWindow, Mode, Runner, layouts, widget_rect};
use crate::{
    Error,
    app::{Application, FormId, Ui},
    geometry::{Point, Rect},
    render,
    widget::{Handle, Widget},
};

/// Runs an [`Application`] in memory: its forms are virtual windows on an in-memory desktop
/// (as in the browser), input is simulated, and frames are rendered offscreen. Input goes
/// through the same hit testing, capture and dispatch as real windows.
///
/// ```no_run
/// # use bevel::{Application, Ui};
/// # struct App;
/// # impl Application for App {
/// #     type Message = ();
/// #     fn init(ui: &mut Ui<()>) -> Self { App }
/// #     fn update(&mut self, _: (), _: &mut Ui<()>) {}
/// # }
/// use bevel::testing::Harness;
///
/// let mut harness = Harness::<App>::new(320, 240).unwrap();
/// harness.click(bevel::Point::new(40, 60));
/// harness.assert_snapshot("after_click");
/// ```
///
/// Needs a GPU adapter; without a GPU, wgpu's software adapters work (lavapipe or llvmpipe on
/// Linux, WARP on Windows).
pub struct Harness<A: Application> {
    runner: Runner<A>,
    window: WindowId,
}

/// Pixels rendered by a [`Harness`]: tightly packed RGBA rows.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Image {
    pub width: u32,
    pub height: u32,
    pub pixels: Vec<u8>,
}

impl<A: Application> Harness<A> {
    /// Starts the app on a `width × height` logical-pixel desktop at scale 1.
    pub fn new(width: u32, height: u32) -> Result<Self, Error> {
        Self::with_scale(width, height, 1)
    }

    /// Starts the app on a `width × height` logical-pixel desktop drawn at a whole-number
    /// `scale` (DESIGN.md §8).
    pub fn with_scale(width: u32, height: u32, scale: u32) -> Result<Self, Error> {
        let scale = scale.max(1);
        let mut runner = Runner::<A>::new(None, Mode::Headless, Rc::new(RefCell::new(None)));
        let window = WindowId::from_raw(1);
        let headless = Headless {
            id: window,
            size: PhysicalSize::new(width * scale, height * scale),
            scale: f64::from(scale),
        };
        runner.hosts.insert(
            window,
            Host::new(
                HostWindow::Headless(Rc::new(headless)),
                HostKind::Desktop {
                    z_order: Vec::new(),
                },
            ),
        );
        runner.gpu = Some(render::init_headless()?);
        runner.gpu_state = GpuState::Ready;
        runner.app = Some(A::init(&mut runner.ui));
        let mut harness = Self { runner, window };
        harness.settle();
        Ok(harness)
    }

    /// Delivers queued messages and applies changes, as the event loop does after each event.
    fn settle(&mut self) {
        self.runner.update_forms();
        self.runner.place_virtual_forms();
        self.runner.apply_changes();
    }

    pub fn app(&self) -> &A {
        self.runner.app.as_ref().expect("the app is running")
    }

    /// The app's UI. Changes made here show up in the next render.
    pub fn ui(&mut self) -> &mut Ui<A::Message> {
        &mut self.runner.ui
    }

    /// Sends a message to the app's `update`, as a background thread or widget would.
    pub fn send(&mut self, message: A::Message) {
        self.runner.ui.queue.push_back(message);
        self.settle();
    }

    /// Moves the pointer to `point` (desktop logical pixels).
    pub fn pointer_move(&mut self, point: Point) {
        self.runner.pointer_moved(self.window, point);
        self.settle();
    }

    /// Presses the left button where the pointer is.
    pub fn pointer_down(&mut self) {
        self.runner.pointer_pressed(self.window);
        self.settle();
    }

    /// Releases the left button.
    pub fn pointer_up(&mut self) {
        self.runner.pointer_released(self.window);
        self.settle();
    }

    /// Moves the pointer to `point` and clicks the left button.
    pub fn click(&mut self, point: Point) {
        self.pointer_move(point);
        self.pointer_down();
        self.pointer_up();
    }

    /// Presses at `from`, moves to `to` and releases: dragging a caption, border or widget.
    pub fn drag(&mut self, from: Point, to: Point) {
        self.pointer_move(from);
        self.pointer_down();
        self.pointer_move(to);
        self.pointer_up();
    }

    /// Clicks the middle of a widget.
    ///
    /// # Panics
    ///
    /// If the widget was removed or is hidden.
    pub fn click_widget<W: Widget<A::Message>>(&mut self, widget: Handle<W>) {
        let rect = self.widget_rect(widget).expect("the widget is shown");
        self.click(Point::new(
            rect.x + rect.width / 2,
            rect.y + rect.height / 2,
        ));
    }

    /// Where a widget is on the desktop, in logical pixels.
    pub fn widget_rect<W: Widget<A::Message>>(&self, widget: Handle<W>) -> Option<Rect> {
        let entry = self.runner.ui.widgets.get(widget.id)?;
        let base = entry.widget.base();
        if !base.visible {
            return None;
        }
        let host = self.runner.hosts.get(&self.window)?;
        let (_, layout) = layouts(&self.runner.ui, host)
            .into_iter()
            .find(|(id, _)| *id == entry.form)?;
        Some(widget_rect(base, layout.client))
    }

    /// A form's outer rectangle on the desktop, in logical pixels.
    pub fn form_rect(&self, form: FormId) -> Option<Rect> {
        let host = self.runner.hosts.get(&self.window)?;
        layouts(&self.runner.ui, host)
            .into_iter()
            .find(|(id, _)| *id == form)
            .map(|(_, layout)| layout.outer)
    }

    /// Renders the desktop offscreen.
    pub fn render(&mut self) -> Image {
        self.settle();
        let clear = self
            .runner
            .build_frame(self.window)
            .expect("the harness has its desktop");
        let size = self.runner.hosts[&self.window].window.surface_size();
        let runner = &mut self.runner;
        let gpu = runner.gpu.as_mut().expect("the harness has a GPU");
        let pixels = gpu.capture(
            &runner.draw,
            &mut runner.atlas,
            (size.width, size.height),
            clear,
        );
        Image {
            width: size.width,
            height: size.height,
            pixels,
        }
    }

    /// Renders the desktop and compares it with `tests/snapshots/<name>.png` in the crate
    /// being tested.
    ///
    /// Run with `BEVEL_UPDATE_SNAPSHOTS=1` to write new or changed snapshots instead.
    ///
    /// # Panics
    ///
    /// If the snapshot is missing or differs by more than a rounding error (some GPUs
    /// interpolate gradients slightly differently). The rendered image is saved next to it as
    /// `<name>.new.png` for inspection.
    pub fn assert_snapshot(&mut self, name: &str) {
        let image = self.render();
        let dir = snapshot_dir();
        let path = dir.join(format!("{name}.png"));
        let new_path = dir.join(format!("{name}.new.png"));
        let update = std::env::var_os("BEVEL_UPDATE_SNAPSHOTS").is_some_and(|v| v != "0");
        let expected = Image::load_png(&path).ok();
        let problem = match &expected {
            None => Some("no snapshot yet".to_owned()),
            Some(expected) => image.difference(expected),
        };
        let Some(problem) = problem else {
            let _ = std::fs::remove_file(&new_path);
            return;
        };
        std::fs::create_dir_all(&dir).expect("create the snapshot directory");
        if update {
            image.save_png(&path).expect("write the snapshot");
            let _ = std::fs::remove_file(&new_path);
            return;
        }
        image.save_png(&new_path).expect("write the new image");
        panic!(
            "snapshot `{name}`: {problem}\n  expected: {}\n  actual:   {}\n\
             Rerun with BEVEL_UPDATE_SNAPSHOTS=1 to accept the new image.",
            path.display(),
            new_path.display()
        );
    }
}

fn snapshot_dir() -> PathBuf {
    let root = std::env::var_os("CARGO_MANIFEST_DIR")
        .map(PathBuf::from)
        .unwrap_or_default();
    root.join("tests").join("snapshots")
}

/// The largest per-channel difference two renders of the same frame may have.
const TOLERANCE: u8 = 2;

impl Image {
    /// The RGBA value at `x`, `y`.
    pub fn pixel(&self, x: u32, y: u32) -> [u8; 4] {
        let i = ((y * self.width + x) * 4) as usize;
        self.pixels[i..i + 4].try_into().expect("4 bytes")
    }

    /// `None` if the images match within [`TOLERANCE`], otherwise what differs.
    fn difference(&self, expected: &Image) -> Option<String> {
        if (self.width, self.height) != (expected.width, expected.height) {
            return Some(format!(
                "size {}×{}, expected {}×{}",
                self.width, self.height, expected.width, expected.height
            ));
        }
        let mut differing = 0usize;
        let mut first = None;
        for (i, (a, b)) in self
            .pixels
            .as_chunks::<4>()
            .0
            .iter()
            .zip(expected.pixels.as_chunks::<4>().0)
            .enumerate()
        {
            if a.iter().zip(b).any(|(a, b)| a.abs_diff(*b) > TOLERANCE) {
                differing += 1;
                first.get_or_insert(i as u32);
            }
        }
        let first = first?;
        let (x, y) = (first % self.width, first / self.width);
        Some(format!(
            "{differing} pixels differ, the first at ({x}, {y}): {:?}, expected {:?}",
            self.pixel(x, y),
            expected.pixel(x, y)
        ))
    }

    /// Saves the image as an 8-bit RGBA PNG.
    pub fn save_png(&self, path: &std::path::Path) -> std::io::Result<()> {
        super::dev::write_png(path, self.width, self.height, &self.pixels)
    }

    /// Loads an 8-bit RGBA PNG (as written by [`Image::save_png`]).
    pub fn load_png(path: &std::path::Path) -> std::io::Result<Image> {
        let decoder = png::Decoder::new(std::io::BufReader::new(std::fs::File::open(path)?));
        let mut reader = decoder.read_info().map_err(std::io::Error::other)?;
        let mut pixels = vec![0; reader.output_buffer_size().unwrap_or(0)];
        let info = reader
            .next_frame(&mut pixels)
            .map_err(std::io::Error::other)?;
        if info.color_type != png::ColorType::Rgba || info.bit_depth != png::BitDepth::Eight {
            return Err(std::io::Error::other("not an 8-bit RGBA PNG"));
        }
        pixels.truncate(info.buffer_size());
        Ok(Image {
            width: info.width,
            height: info.height,
            pixels,
        })
    }
}
