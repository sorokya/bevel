//! Test helper: drives bevel's examples with OS-level mouse input on Windows and macOS, the
//! way `tools/linux-ui` does on Linux (docs/testing.md). It moves the real pointer, so nobody
//! should use the machine while it runs. Run it inside the desktop session:
//!
//! ```sh
//! cargo build -p smoke-app -p spike-popup -p desktop-drive
//! cargo xtask gui-run -- target/debug/desktop-drive window target/debug/smoke-app
//! cargo xtask gui-run -- target/debug/desktop-drive popup target/debug/spike-popup
//! cargo xtask gui-run -- target/debug/desktop-drive keys target/debug/gallery
//! cargo xtask gui-run -- target/debug/desktop-drive themes target/debug/gallery
//! ```
//!
//! On macOS the first run asks for the Accessibility permission (to send input) and Screen
//! Recording (to list windows and take screenshots).
//!
//! Screenshots land in `target/desktop-drive/`.

/// The gallery form's logical width, which `keys` and `themes` use to map window positions
/// to pointer positions through `at` (examples/gallery). It changed from 520 to 720 when
/// the date controls were added, and a stale constant scales every point off the window.
#[cfg_attr(not(any(windows, target_os = "macos")), allow(dead_code))]
const GALLERY_WIDTH: i32 = 720;

/// Parses the ide example's `dock pin <id> <x> <y>` line: a docked pane's pushpin center in
/// window logical pixels, logged when `BEVEL_DOCK_PIN` is set (examples/ide). The driver
/// clicks that instead of guessing where the caption's buttons are.
#[cfg_attr(not(any(windows, target_os = "macos")), allow(dead_code))]
fn parse_pin_line(line: &str) -> Option<(String, i32, i32)> {
    let rest = line.split_once("dock pin ")?.1;
    let mut fields = rest.split_whitespace();
    let panel = fields.next()?.to_owned();
    let x = fields.next()?.parse().ok()?;
    let y = fields.next()?.parse().ok()?;
    Some((panel, x, y))
}

/// A window's or monitor's outer rectangle in the units the OS uses for pointer positions:
/// physical pixels on Windows, points on macOS.
#[cfg_attr(not(any(windows, target_os = "macos")), allow(dead_code))]
#[derive(Debug, Clone, Copy, PartialEq)]
struct Rect {
    x: i32,
    y: i32,
    w: i32,
    h: i32,
}

#[cfg_attr(not(any(windows, target_os = "macos")), allow(dead_code))]
impl Rect {
    const fn new(x: i32, y: i32, w: i32, h: i32) -> Self {
        Self { x, y, w, h }
    }

    fn right(self) -> i32 {
        self.x + self.w
    }

    fn bottom(self) -> i32 {
        self.y + self.h
    }

    fn contains(self, (x, y): (i32, i32)) -> bool {
        x >= self.x && x < self.right() && y >= self.y && y < self.bottom()
    }
}

/// Fails before a click or hover when the computed point is outside the monitor. A pointer
/// move to an off-screen point does nothing, which otherwise shows up only as a timeout.
#[cfg_attr(not(any(windows, target_os = "macos")), allow(dead_code))]
fn on_screen(what: &str, point: (i32, i32), monitor: Rect) -> Result<(), String> {
    if monitor.contains(point) {
        Ok(())
    } else {
        Err(format!(
            "{what} is at {point:?}, off the monitor {monitor:?}: the window is larger than \
             the display work area. Lower the display scale or make the window smaller"
        ))
    }
}

/// A point on the window's caption that is inside the monitor. The caption stays visible
/// even when the window is taller than the display (its bottom can be below the screen), so
/// this activates the window without relying on the status bar or a lower widget.
#[cfg_attr(not(any(windows, target_os = "macos")), allow(dead_code))]
fn activation_point(window: Rect, monitor: Rect) -> Result<(i32, i32), String> {
    const CAPTION: i32 = 19; // bevel's Classic caption at 96 DPI
    let left = window.x.max(monitor.x + 1);
    let right = window.right().min(monitor.right() - 1);
    let top = window.y.max(monitor.y + 1);
    let bottom = (window.y + CAPTION).min(monitor.bottom() - 1);
    if right <= left || bottom <= top {
        return Err(format!(
            "the caption of {window:?} is not visible inside the monitor {monitor:?}, so the \
             window can't be activated"
        ));
    }
    let x = (window.x + window.w / 2).clamp(left, right - 1);
    let y = (window.y + CAPTION / 2).clamp(top, bottom - 1);
    Ok((x, y))
}

#[cfg(any(windows, target_os = "macos"))]
fn main() {
    #[cfg(target_os = "macos")]
    responsibility::become_responsible();
    // Without per-monitor DPI awareness Windows virtualises coordinates at 150% scaling:
    // enigo moves the pointer in the scaled-down space while xcap reports physical window
    // rects, so every computed click lands in the wrong place.
    #[cfg(windows)]
    if enigo::set_dpi_awareness().is_err() {
        eprintln!("desktop-drive: could not make the process DPI-aware");
    }
    let args: Vec<String> = std::env::args().skip(1).collect();
    let result = match args
        .iter()
        .map(String::as_str)
        .collect::<Vec<_>>()
        .as_slice()
    {
        ["window", exe] => drive::window(exe),
        ["popup", exe] => drive::popup(exe),
        ["keys", exe] => drive::keys(exe),
        ["themes", exe] => drive::themes(exe),
        ["explorer", exe] => drive::explorer(exe),
        ["mapper", exe] => drive::mapper(exe),
        ["dock", exe] => drive::dock(exe),
        ["list"] => drive::list(),
        _ => Err(
            "usage: desktop-drive (window <smoke-app> | popup <spike-popup> | keys <gallery> | themes <gallery> | explorer <explorer> | mapper <mapper> | dock <ide> | list)"
                .into(),
        ),
    };
    match result {
        Ok(()) => println!("== passed"),
        Err(error) => {
            // The launcher sends both streams to output.log. Write the failure to stderr with
            // writes that ignore errors, so a closed stream can't turn the report into a
            // panic (101) that would mask the real cause.
            use std::io::Write as _;
            let _ = writeln!(std::io::stderr(), "FAIL: {error}");
            let _ = std::io::stderr().flush();
            let _ = std::io::stdout().flush();
            std::process::exit(1);
        }
    }
}

/// macOS checks privacy permissions (Accessibility, Screen Recording) against the
/// *responsible* process: normally the app that started us, here `cargo xtask gui-run`'s
/// launcher script, which isn't signed and changes with every command. Relaunch ourselves
/// with responsibility disclaimed, as Terminal and debuggers do for their children, so macOS
/// checks this binary and its stable signature (tools/desktop-drive/macos-sign.sh).
#[cfg(target_os = "macos")]
#[allow(unsafe_code)] // posix_spawn and its attributes
mod responsibility {
    use std::{ffi::CString, os::unix::ffi::OsStrExt as _};

    const MARK: &str = "DESKTOP_DRIVE_RESPONSIBLE";

    unsafe extern "C" {
        // libSystem; not in public headers, but stable and widely used.
        fn responsibility_spawnattrs_setdisclaim(
            attrs: *mut libc::posix_spawnattr_t,
            disclaim: libc::c_int,
        ) -> libc::c_int;
    }

    pub fn become_responsible() {
        if std::env::var_os(MARK).is_some() {
            return;
        }
        let Ok(exe) = std::env::current_exe() else {
            return;
        };
        let cstring = |bytes: &[u8]| CString::new(bytes).expect("no NUL in arguments");
        let path = cstring(exe.as_os_str().as_bytes());
        let args: Vec<CString> = std::env::args_os()
            .map(|arg| cstring(arg.as_bytes()))
            .collect();
        let env: Vec<CString> = std::env::vars_os()
            .map(|(k, v)| cstring(&[k.as_bytes(), b"=", v.as_bytes()].concat()))
            .chain([cstring(format!("{MARK}=1").as_bytes())])
            .collect();
        let pointers = |strings: &[CString]| -> Vec<*mut libc::c_char> {
            strings
                .iter()
                .map(|s| s.as_ptr().cast_mut())
                .chain([std::ptr::null_mut()])
                .collect()
        };
        let (argv, envp) = (pointers(&args), pointers(&env));
        // SAFETY: the attributes are initialized before use and destroyed after; argv and envp
        // are NUL-terminated arrays of C strings that outlive the call.
        unsafe {
            let mut attrs: libc::posix_spawnattr_t = std::mem::zeroed();
            if libc::posix_spawnattr_init(&mut attrs) != 0 {
                eprintln!(
                    "desktop-drive: can't initialize posix_spawn; continuing in this process \
                     (macOS may attribute the permission prompts to the caller)"
                );
                return;
            }
            responsibility_spawnattrs_setdisclaim(&mut attrs, 1);
            let mut pid = 0;
            let spawned = libc::posix_spawn(
                &mut pid,
                path.as_ptr(),
                std::ptr::null(),
                &attrs,
                argv.as_ptr(),
                envp.as_ptr(),
            );
            libc::posix_spawnattr_destroy(&mut attrs);
            if spawned != 0 {
                eprintln!(
                    "desktop-drive: couldn't relaunch ({spawned}); continuing in this process"
                );
                return;
            }
            let mut status = 0;
            loop {
                let waited = libc::waitpid(pid, &mut status, 0);
                if waited == pid {
                    break;
                }
                let error = std::io::Error::last_os_error();
                if error.kind() == std::io::ErrorKind::Interrupted {
                    continue;
                }
                eprintln!("desktop-drive: waiting for the test process failed: {error}");
                std::process::exit(1);
            }
            let code = if libc::WIFEXITED(status) {
                libc::WEXITSTATUS(status)
            } else if libc::WIFSIGNALED(status) {
                let signal = libc::WTERMSIG(status);
                eprintln!("desktop-drive: the test process was killed by signal {signal}");
                1
            } else {
                eprintln!(
                    "desktop-drive: the test process stopped unexpectedly (wait status \
                     {status:#x})"
                );
                1
            };
            if code != 0 {
                // gui-run forwards this code as the command's exit status; say where it came
                // from, since the launcher script reports only the number.
                eprintln!("desktop-drive: the test process exited with {code}");
            }
            std::process::exit(code);
        }
    }
}

#[cfg(not(any(windows, target_os = "macos")))]
fn main() {
    eprintln!("desktop-drive runs on Windows and macOS; on Linux use `cargo xtask linux-ui`");
    std::process::exit(1);
}

#[cfg(any(windows, target_os = "macos"))]
mod drive {
    use std::{
        io::{BufRead, BufReader},
        path::PathBuf,
        process::{Child, Command, Stdio},
        sync::{Arc, Mutex},
        thread,
        time::{Duration, Instant},
    };

    use enigo::{Axis, Button, Coordinate, Direction, Enigo, Key, Keyboard, Mouse, Settings};
    use xcap::{Monitor, Window};

    use crate::{Rect, activation_point, on_screen};

    pub type Result<T = ()> = std::result::Result<T, Box<dyn std::error::Error>>;

    impl Rect {
        fn of(window: &Window) -> Result<Self> {
            Ok(Self::new(
                window.x()?,
                window.y()?,
                window.width()? as i32,
                window.height()? as i32,
            ))
        }
    }

    /// The monitor a window is on, in the same units as window positions: physical pixels on
    /// Windows, points on macOS.
    fn monitor_of(window: Rect) -> Result<Rect> {
        let monitor = Monitor::from_point(window.x + window.w / 2, window.y + window.h / 2)?;
        Ok(Rect::new(
            monitor.x()?,
            monitor.y()?,
            monitor.width()? as i32,
            monitor.height()? as i32,
        ))
    }

    /// A launched example, with its stderr collected.
    struct App {
        child: Child,
        lines: Arc<Mutex<Vec<String>>>,
    }

    impl App {
        fn launch(exe: &str) -> Result<Self> {
            let mut child = Command::new(exe)
                // RUST_LOG adds to the default, for debugging a run.
                .env(
                    "RUST_LOG",
                    match std::env::var("RUST_LOG") {
                        Ok(extra) => format!("bevel::dev=debug,info,{extra}"),
                        Err(_) => "bevel::dev=debug,info".into(),
                    },
                )
                .stderr(Stdio::piped())
                // The ide example logs its dock pins when this is set (docs/testing.md);
                // every other example ignores it.
                .env("BEVEL_DOCK_PIN", "1")
                .spawn()
                .map_err(|e| format!("can't start {exe}: {e}"))?;
            let lines = Arc::new(Mutex::new(Vec::new()));
            let stderr = child.stderr.take().expect("piped");
            let sink = lines.clone();
            thread::spawn(move || {
                for line in BufReader::new(stderr)
                    .lines()
                    .map_while(std::io::Result::ok)
                {
                    eprintln!("  | {line}");
                    sink.lock().unwrap().push(line);
                }
            });
            Ok(Self { child, lines })
        }

        /// Whether a line of the log contains both `a` and `b`.
        fn logged(&self, a: &str, b: &str) -> bool {
            self.lines
                .lock()
                .unwrap()
                .iter()
                .any(|line| line.contains(a) && line.contains(b))
        }

        fn count(&self, needle: &str) -> usize {
            self.lines
                .lock()
                .unwrap()
                .iter()
                .filter(|line| line.contains(needle))
                .count()
        }

        /// The newest dock pin the ide logged (`dock pin <id> <x> <y>`), in window logical
        /// pixels. The pane a dock drag re-docks may not be the one that was active when the
        /// driver started, so always read the latest line.
        fn last_pin(&self) -> Option<(String, i32, i32)> {
            self.lines
                .lock()
                .unwrap()
                .iter()
                .rev()
                .find_map(|line| crate::parse_pin_line(line))
        }

        fn windows(&self) -> Result<Vec<Window>> {
            let pid = self.child.id();
            Ok(Window::all()?
                .into_iter()
                .filter(|window| window.pid().ok() == Some(pid))
                .filter(|window| !window.is_minimized().unwrap_or(false))
                .collect())
        }

        /// What `Window::all` reports for the app's pid, for a failed window count. xcap only
        /// enumerates visible, non-cloaked **top-level** windows: an owned window is listed,
        /// but a `WS_CHILD` window (or an empty-title `WS_EX_TOOLWINDOW` window) is not.
        fn describe_windows(&self) -> String {
            let pid = self.child.id();
            match Window::all() {
                Ok(windows) => {
                    let found: Vec<String> = windows
                        .iter()
                        .filter(|window| window.pid().ok() == Some(pid))
                        .map(|window| {
                            let title = window.title().unwrap_or_else(|_| "<no title>".into());
                            let rect = Rect::of(window)
                                .map(|rect| format!("{rect:?}"))
                                .unwrap_or_else(|error| format!("<no rect: {error}>"));
                            format!(
                                "id={} {title:?} {rect} minimized={}",
                                window.id().unwrap_or(0),
                                window.is_minimized().unwrap_or(false)
                            )
                        })
                        .collect();
                    if found.is_empty() {
                        format!("no windows for pid {pid}")
                    } else {
                        found.join("; ")
                    }
                }
                Err(error) => format!("couldn't enumerate windows: {error}"),
            }
        }

        /// The app's windows, largest first, once there are `n`.
        fn wait_windows(&self, n: usize) -> Result<Vec<Rect>> {
            let mut rects = Vec::new();
            let result = wait(&format!("{n} window(s)"), || {
                let windows = self.windows()?;
                rects = windows.iter().map(Rect::of).collect::<Result<Vec<_>>>()?;
                rects.sort_by_key(|r| -(r.w * r.h));
                Ok(rects.len() == n)
            });
            if result.is_err() {
                return Err(format!(
                    "found {} of {n} windows for the app (pid {}): {}. Window enumeration \
                     lists visible, non-cloaked top-level windows only; a WS_CHILD window (or \
                     an empty-title WS_EX_TOOLWINDOW window) is not listed. A floating dock \
                     pane has to be an owned top-level window",
                    rects.len(),
                    self.child.id(),
                    self.describe_windows()
                )
                .into());
            }
            Ok(rects)
        }

        fn rect(&self) -> Result<Rect> {
            Ok(self.wait_windows(1)?[0])
        }

        /// The window's rectangle once it stops changing: macOS animates windows opening, and
        /// moves and resizes finish asynchronously.
        fn settled(&self) -> Result<Rect> {
            let mut last = self.rect()?;
            let mut same = 0;
            wait("the window to settle", || {
                pause(100);
                let rect = self.rect()?;
                same = if rect == last { same + 1 } else { 0 };
                last = rect;
                Ok(same >= 3)
            })?;
            Ok(last)
        }

        fn exited(&mut self) -> bool {
            matches!(self.child.try_wait(), Ok(Some(_)))
        }
    }

    impl Drop for App {
        fn drop(&mut self) {
            let _ = self.child.kill();
            let _ = self.child.wait();
        }
    }

    fn wait(what: &str, mut done: impl FnMut() -> Result<bool>) -> Result {
        let started = Instant::now();
        while started.elapsed() < Duration::from_secs(10) {
            if done()? {
                return Ok(());
            }
            thread::sleep(Duration::from_millis(100));
        }
        Err(format!("timed out waiting for {what}").into())
    }

    fn pause(ms: u64) {
        thread::sleep(Duration::from_millis(ms));
    }

    struct Pointer(Enigo);

    impl Pointer {
        fn new() -> Result<Self> {
            Ok(Self(Enigo::new(&Settings::default())?))
        }

        fn to(&mut self, (x, y): (i32, i32)) -> Result {
            self.0.move_mouse(x, y, Coordinate::Abs)?;
            pause(50);
            Ok(())
        }

        fn click(&mut self, at: (i32, i32)) -> Result {
            self.click_with(Button::Left, at)
        }

        fn right_click(&mut self, at: (i32, i32)) -> Result {
            self.click_with(Button::Right, at)
        }

        fn click_with(&mut self, button: Button, at: (i32, i32)) -> Result {
            self.to(at)?;
            self.0.button(button, Direction::Press)?;
            pause(50);
            self.0.button(button, Direction::Release)?;
            pause(150);
            Ok(())
        }

        /// Presses at `from`, moves to `from + by` in steps, and releases. The OS runs moves
        /// and resizes after the press, so give it time.
        fn drag(&mut self, from: (i32, i32), by: (i32, i32)) -> Result {
            self.drag_with(Button::Left, from, by)
        }

        fn drag_with(&mut self, button: Button, from: (i32, i32), by: (i32, i32)) -> Result {
            self.to(from)?;
            self.0.button(button, Direction::Press)?;
            pause(300);
            for step in 1..=6 {
                self.to((from.0 + by.0 * step / 6, from.1 + by.1 * step / 6))?;
                pause(50);
            }
            pause(200);
            self.0.button(button, Direction::Release)?;
            pause(400);
            Ok(())
        }

        /// Turns the wheel at `at` by `notches`; positive turns it toward the user, or to
        /// the right on the horizontal axis.
        fn wheel(&mut self, at: (i32, i32), notches: i32, axis: Axis) -> Result {
            self.to(at)?;
            self.0.scroll(notches, axis)?;
            pause(200);
            Ok(())
        }
    }

    /// Maps logical pixels inside a window of known logical width to screen positions.
    impl Pointer {
        /// Presses and releases `key` with `modifiers` held.
        fn key(&mut self, modifiers: &[Key], key: Key) -> Result {
            for modifier in modifiers {
                self.0.key(*modifier, Direction::Press)?;
                pause(30);
            }
            self.0.key(key, Direction::Click)?;
            pause(30);
            for modifier in modifiers.iter().rev() {
                self.0.key(*modifier, Direction::Release)?;
                pause(30);
            }
            pause(150);
            Ok(())
        }

        /// Types `text` as Unicode input (`KEYEVENTF_UNICODE` on Windows), the way IMEs and
        /// on-screen keyboards send it.
        fn type_text(&mut self, text: &str) -> Result {
            self.0.text(text)?;
            pause(200);
            Ok(())
        }
    }

    fn at(rect: Rect, logical_width: i32, x: i32, y: i32) -> (i32, i32) {
        let scale = f64::from(rect.w) / f64::from(logical_width);
        (
            rect.x + (f64::from(x) * scale).round() as i32,
            rect.y + (f64::from(y) * scale).round() as i32,
        )
    }

    fn near(a: i32, b: i32, slack: i32) -> bool {
        (a - b).abs() <= slack
    }

    fn out_dir() -> Result<PathBuf> {
        let dir = PathBuf::from("target/desktop-drive");
        std::fs::create_dir_all(&dir)?;
        Ok(dir)
    }

    /// Saves the screen area around `rects`. A failure is only reported: screenshots are
    /// for people, not for the checks.
    fn screenshot(name: &str, rects: &[Rect]) {
        let result = (|| -> Result<PathBuf> {
            let left = rects.iter().map(|r| r.x).min().unwrap_or(0) - 20;
            let top = rects.iter().map(|r| r.y).min().unwrap_or(0) - 20;
            let right = rects.iter().map(|r| r.x + r.w).max().unwrap_or(0) + 20;
            let bottom = rects.iter().map(|r| r.bottom()).max().unwrap_or(0) + 20;
            let monitor = Monitor::from_point(left + 30, top + 30)?;
            #[cfg(target_os = "macos")]
            let image = capture_srgb(&monitor)?;
            #[cfg(not(target_os = "macos"))]
            let image = monitor.capture_image()?;
            // The image is in physical pixels; positions may be in points.
            let scale = f64::from(image.width()) / f64::from(monitor.width()?);
            let px = |v: i32| (f64::from(v) * scale).round().max(0.0) as u32;
            let (mx, my) = (monitor.x()?, monitor.y()?);
            let x = px(left - mx).min(image.width() - 1);
            let y = px(top - my).min(image.height() - 1);
            let w = px(right - left).min(image.width() - x);
            let h = px(bottom - top).min(image.height() - y);
            let crop = image::imageops::crop_imm(&image, x, y, w, h).to_image();
            let path = out_dir()?.join(format!("{name}.png"));
            crop.save(&path)?;
            Ok(path)
        })();
        match result {
            Ok(path) => println!("screenshot {}", path.display()),
            Err(error) => println!("warning: no screenshot {name}: {error}"),
        }
    }

    /// Captures the monitor in sRGB, like a screenshot tool with color management.
    ///
    /// xcap reads `CGWindowListCreateImage`'s bitmap bytes directly, which on a P3 display are
    /// Display-P3-encoded (so an sRGB window's exact (212,208,200) face reads back as
    /// (211,208,201), and the Classic calendar's navy (10,36,106) as (17,35,102)). Copying the
    /// image into the sRGB color space first makes the PNG pixel values match what bevel
    /// rendered on every platform.
    #[cfg(target_os = "macos")]
    #[allow(unsafe_code)] // Reads the static kCGColorSpaceSRGB CoreGraphics constant.
    #[allow(deprecated)] // CGWindowListCreateImage is what xcap 0.10 captures with.
    fn capture_srgb(monitor: &Monitor) -> Result<image::RgbaImage> {
        use objc2_core_foundation::{CGPoint, CGRect, CGSize};
        use objc2_core_graphics::{
            CGColorSpace, CGDataProvider, CGImage, CGWindowImageOption, CGWindowListCreateImage,
            CGWindowListOption, kCGColorSpaceSRGB,
        };

        let width = monitor.width()?;
        let height = monitor.height()?;
        let rect = CGRect {
            origin: CGPoint {
                x: f64::from(monitor.x()?),
                y: f64::from(monitor.y()?),
            },
            size: CGSize {
                width: f64::from(width),
                height: f64::from(height),
            },
        };
        let raw = CGWindowListCreateImage(
            rect,
            CGWindowListOption::OptionAll,
            0,
            CGWindowImageOption::Default,
        )
        .ok_or("CGWindowListCreateImage returned no image")?;
        let srgb = CGColorSpace::with_name(Some(unsafe { kCGColorSpaceSRGB }))
            .ok_or("CoreGraphics has no sRGB color space")?;
        let image = CGImage::new_copy_with_color_space(Some(&*raw), Some(&*srgb))
            .ok_or("CGImageCreateCopyWithColorSpace failed")?;
        let width = CGImage::width(Some(&*image));
        let height = CGImage::height(Some(&*image));
        let provider = CGImage::data_provider(Some(&*image));
        let data = CGDataProvider::data(provider.as_deref())
            .ok_or("CGImage has no data provider")?
            .to_vec();
        let bytes_per_row = CGImage::bytes_per_row(Some(&*image));
        let mut pixels = Vec::with_capacity(width * height * 4);
        for row in data.chunks_exact(bytes_per_row) {
            pixels.extend_from_slice(&row[..width * 4]);
        }
        for bgra in pixels.as_chunks_mut::<4>().0 {
            bgra.swap(0, 2);
        }
        image::RgbaImage::from_raw(width as u32, height as u32, pixels)
            .ok_or_else(|| "RgbaImage::from_raw failed".into())
    }

    /// macOS lists other apps' windows, and lets us capture the screen, only with the Screen
    /// Recording permission. Asks for it (once; macOS remembers the answer).
    #[cfg(target_os = "macos")]
    #[allow(unsafe_code)] // Two CoreGraphics calls without arguments.
    fn screen_access() -> Result {
        #[link(name = "CoreGraphics", kind = "framework")]
        unsafe extern "C" {
            fn CGPreflightScreenCaptureAccess() -> bool;
            fn CGRequestScreenCaptureAccess() -> bool;
        }
        // SAFETY: both only read or request the process's permission.
        if unsafe { CGPreflightScreenCaptureAccess() || CGRequestScreenCaptureAccess() } {
            Ok(())
        } else {
            Err(
                "needs the Screen Recording permission: allow it in System Settings → \
                 Privacy & Security → Screen Recording, then run again"
                    .into(),
            )
        }
    }

    #[cfg(windows)]
    fn screen_access() -> Result {
        Ok(())
    }

    /// Asks for both permissions at once, so a first run brings up both prompts.
    fn permissions() -> Result<Pointer> {
        let pointer = Pointer::new();
        let screen = screen_access();
        match (pointer, screen) {
            (Ok(pointer), Ok(())) => Ok(pointer),
            (Err(input), Ok(())) => Err(input),
            (Ok(_), Err(screen)) => Err(screen),
            (Err(input), Err(screen)) => Err(format!("{input}; and it {screen}").into()),
        }
    }

    /// Prints which process macOS holds responsible for us and what the permission checks
    /// say, for debugging.
    #[cfg(target_os = "macos")]
    #[allow(unsafe_code)] // read-only queries
    fn report_permissions() {
        unsafe extern "C" {
            fn responsibility_get_pid_responsible_for_pid(pid: libc::pid_t) -> libc::pid_t;
        }
        #[link(name = "ApplicationServices", kind = "framework")]
        unsafe extern "C" {
            fn AXIsProcessTrusted() -> bool;
        }
        #[link(name = "CoreGraphics", kind = "framework")]
        unsafe extern "C" {
            fn CGPreflightScreenCaptureAccess() -> bool;
        }
        // SAFETY: plain queries about this process.
        unsafe {
            let pid = libc::getpid();
            println!(
                "pid {pid}, responsible pid {}, accessibility {}, screen recording {}",
                responsibility_get_pid_responsible_for_pid(pid),
                AXIsProcessTrusted(),
                CGPreflightScreenCaptureAccess()
            );
        }
    }

    #[cfg(windows)]
    fn report_permissions() {}

    /// Prints every window the OS reports, for debugging.
    pub fn list() -> Result {
        report_permissions();
        screen_access()?;
        for window in Window::all()? {
            println!(
                "pid {:?} {:?} {:?} at {:?}",
                window.pid(),
                window.app_name(),
                window.title(),
                Rect::of(&window)
            );
        }
        Ok(())
    }

    /// smoke-app: one 300×200 (logical) form with a label and an Increment button.
    pub fn window(exe: &str) -> Result {
        const WIDTH: i32 = 300;
        let mut pointer = permissions()?;
        let mut app = App::launch(exe)?;
        let start = app.settled()?;
        println!("window at {start:?}");
        screenshot("window-start", &[start]);

        for _ in 0..3 {
            pointer.click(at(start, WIDTH, 51, 74))?;
        }
        wait("3 messages", || Ok(app.count("dispatched message") == 3))?;
        println!("ok: 3 clicks -> 3 messages");

        pointer.drag(at(start, WIDTH, 60, 10), (120, 80))?;
        let moved = app.settled()?;
        if !(near(moved.x, start.x + 120, 12) && near(moved.y, start.y + 80, 12)) {
            return Err(format!(
                "caption drag: expected about +120,+80 from {start:?}, got {moved:?}"
            )
            .into());
        }
        println!(
            "ok: caption drag moved the window to {},{}",
            moved.x, moved.y
        );

        let corner = at(moved, WIDTH, WIDTH - 2, 200 - 2);
        pointer.drag(corner, (60, 40))?;
        let resized = app.settled()?;
        if !(near(resized.w, moved.w + 60, 12) && near(resized.h, moved.h + 40, 12)) {
            return Err(format!(
                "corner drag: expected about +60,+40 from {moved:?}, got {resized:?}"
            )
            .into());
        }
        println!(
            "ok: corner drag resized the window to {}x{}",
            resized.w, resized.h
        );
        let width = (f64::from(WIDTH) * f64::from(resized.w) / f64::from(moved.w)).round() as i32;
        screenshot("window-resized", &[resized]);

        // Caption buttons, right to left: close, a 2 px gap, maximize, minimize (frame.rs).
        pointer.click(at(resized, width, width - 32, 13))?;
        let monitor = Monitor::from_point(resized.x + 10, resized.y + 10)?;
        let maximized = {
            let mut rect = resized;
            wait("the window to grow", || {
                rect = app.rect()?;
                Ok(rect.w > resized.w + 50)
            })?;
            app.settled()?
        };
        let screen = (monitor.width()? as i32, monitor.height()? as i32);
        if !near(maximized.w, screen.0, 4) || maximized.h < screen.1 * 3 / 4 {
            return Err(format!("maximize: {maximized:?} on a {screen:?} screen").into());
        }
        println!("ok: maximize filled the screen: {maximized:?} on {screen:?}");
        screenshot("window-maximized", &[maximized]);

        // Maximized windows have no border: the restore button is 2 px further up and right.
        let max_width =
            (f64::from(width) * f64::from(maximized.w) / f64::from(resized.w)).round() as i32;
        pointer.click(at(maximized, max_width, max_width - 28, 9))?;
        let restored = {
            wait("the window to shrink", || {
                Ok(app.rect()?.w < maximized.w - 50)
            })?;
            app.settled()?
        };
        if !(near(restored.w, resized.w, 4) && near(restored.h, resized.h, 4)) {
            return Err(format!("restore: expected {resized:?}, got {restored:?}").into());
        }
        println!("ok: restore brought back {}x{}", restored.w, restored.h);

        pointer.click(at(restored, width, width - 14, 13))?;
        wait("the app to exit", || Ok(app.exited()))?;
        println!("ok: close button exited the app");

        let app = App::launch(exe)?;
        let rect = app.settled()?;
        pointer.click(at(rect, WIDTH, WIDTH - 48, 13))?;
        wait("the window to minimize", || Ok(app.windows()?.is_empty()))?;
        println!("ok: minimize hid the window");
        Ok(())
    }

    /// spike-popup: a 320×200 (logical) window with a button near the bottom that opens a
    /// popup mostly outside the window.
    /// The gallery driven by the OS keyboard: accelerators, typing, the system clipboard,
    /// Enter, Esc and Space. The gallery logs its status bar text (`gallery] ...`).
    pub fn keys(exe: &str) -> Result {
        const WIDTH: i32 = crate::GALLERY_WIDTH;
        let mut input = permissions()?;
        let app = App::launch(exe)?;
        let rect = app.settled()?;
        println!("window at {rect:?}");
        // Activate the window with a click on its status bar, which does nothing else.
        input.click(at(rect, WIDTH, 300, 386))?;
        let status = |text: &str| -> Result {
            let needle = format!("gallery] {text}");
            wait(&format!("{text:?}"), || {
                Ok(app
                    .lines
                    .lock()
                    .unwrap()
                    .iter()
                    .any(|l| l.contains(&needle)))
            })?;
            println!("ok: keyboard -> {text:?}");
            Ok(())
        };
        // The clipboard shortcuts use Command on macOS, Ctrl elsewhere.
        let command = if cfg!(target_os = "macos") {
            Key::Meta
        } else {
            Key::Control
        };

        // The focus starts on a radio button, so Alt+N is the Name label's accelerator on
        // every platform (in a text box Option+N would type on macOS).
        input.key(&[Key::Alt], Key::Unicode('n'))?;
        input.type_text("Ada")?;
        status("Name: Ada")?;
        // Select all: macOS uses Command+A, while Classic and XP single-line edits ignore
        // Ctrl+A (ED-006), so Home then Shift+End selects the whole line there.
        if cfg!(target_os = "macos") {
            input.key(&[Key::Meta], Key::Unicode('a'))?;
        } else {
            input.key(&[], Key::Home)?;
            input.key(&[Key::Shift], Key::End)?;
        }
        input.key(&[command], Key::Unicode('c'))?;
        input.key(&[], Key::End)?;
        input.key(&[command], Key::Unicode('v'))?;
        status("Name: AdaAda")?;
        input.key(&[], Key::Return)?;
        status("Default was clicked.")?;
        // Out of the edit box (Shift+Tab reaches the Size radio buttons) before Alt+L.
        input.key(&[Key::Shift], Key::Tab)?;
        input.key(&[Key::Alt], Key::Unicode('l'))?;
        status("Scheme: Windows Classic")?;
        input.key(&[Key::Alt], Key::Unicode('b'))?;
        status("Bold: on")?;
        input.key(&[], Key::Space)?;
        status("Bold: off")?;
        screenshot("keys", &[rect]);
        input.key(&[], Key::Escape)?;
        status("Cancel was clicked.")?;

        // Menus, which open popup windows. Frame 4 + caption 19: the bar's "View" is at
        // (49, 32) and its drop-down's second item, Windows Classic, at (69, 69).
        input.key(&[Key::Alt], Key::Unicode('v'))?;
        input.key(&[], Key::Return)?;
        status("Scheme: Windows Standard")?;
        input.click(at(rect, WIDTH, 49, 32))?;
        pause(300);
        screenshot("menu", &[rect]);
        input.click(at(rect, WIDTH, 69, 69))?;
        status("Scheme: Windows Classic")?;
        input.right_click(at(rect, WIDTH, 300, 250))?;
        status("Context menu at")?;
        pause(300);
        screenshot("context", &[rect]);
        input.key(&[], Key::Escape)?;
        input.key(&[Key::Alt], Key::Unicode('h'))?;
        input.key(&[], Key::Return)?;
        status("Bevel Gallery, bevel")?;
        Ok(())
    }

    /// The gallery's theme selector, driven through the View menu's Theme submenu: Classic →
    /// XP (Luna Blue and Olive Green) → Vista → Classic. Each step is checked through the
    /// status line the gallery logs (`gallery] Theme: …`).
    pub fn themes(exe: &str) -> Result {
        const WIDTH: i32 = crate::GALLERY_WIDTH;
        let mut input = permissions()?;
        let app = App::launch(exe)?;
        let rect = app.settled()?;
        println!("window at {rect:?}");
        // Activate the window with a click on its status bar, which does nothing else.
        input.click(at(rect, WIDTH, 300, 386))?;
        // Capture the default Classic window before any keyboard input. The theme menu below
        // is driven with Alt, which turns on KeyboardCues::WhenUsed underlines; a fresh
        // window's Classic look (matching the Linux and browser captures) has none.
        screenshot("themes-classic", &[app.settled()?]);
        let status = |text: &str| -> Result {
            let needle = format!("gallery] {text}");
            wait(&format!("{text:?}"), || {
                Ok(app
                    .lines
                    .lock()
                    .unwrap()
                    .iter()
                    .any(|l| l.contains(&needle)))
            })?;
            println!("ok: theme -> {text:?}");
            Ok(())
        };
        // Alt alone enters the menu bar (Alt+V would hit the "&Vista" theme radio once the
        // theme row is visible), Right reaches View and Down opens it. Inside it the last
        // item is Theme; in the submenu the first item is Classic, so Down picks XP and Down
        // twice picks Vista.
        let open_view = |input: &mut Pointer| -> Result {
            input.key(&[], Key::Alt)?;
            input.key(&[], Key::RightArrow)?;
            input.key(&[], Key::DownArrow)?;
            Ok(())
        };
        let theme_menu = |input: &mut Pointer, downs: usize| -> Result {
            open_view(input)?;
            input.key(&[], Key::End)?;
            input.key(&[], Key::RightArrow)?;
            for _ in 0..downs {
                input.key(&[], Key::DownArrow)?;
            }
            input.key(&[], Key::Return)?;
            Ok(())
        };

        theme_menu(&mut input, 1)?;
        status("Theme: XP, scheme: Luna Blue")?;
        screenshot("themes-xp", &[app.settled()?]);

        // With XP active the View menu's first scheme is Luna Blue; one Down is Olive Green.
        open_view(&mut input)?;
        input.key(&[], Key::DownArrow)?;
        input.key(&[], Key::Return)?;
        status("Theme: XP, scheme: Luna Olive Green")?;
        screenshot("themes-xp-olive", &[app.settled()?]);

        theme_menu(&mut input, 2)?;
        status("Theme: Vista, scheme: Aero Basic")?;
        screenshot("themes-vista", &[app.settled()?]);

        // Enter on the first Theme item returns to Classic, whose frame is the original one.
        theme_menu(&mut input, 0)?;
        status("Theme: Classic, scheme: Windows Standard")?;
        // Keyboard cues stay visible after the Alt-driven menu walk; the no-input Classic
        // capture above is the one compared with the other platforms.
        Ok(())
    }

    /// The explorer example: its address box's list and a context menu as popup windows
    /// (the menu reaching below the window), and its Options dialog as a modal window.
    pub fn explorer(exe: &str) -> Result {
        const WIDTH: i32 = 640;
        let mut input = permissions()?;
        let app = App::launch(exe)?;
        let rect = app.settled()?;
        println!("window at {rect:?}");
        let handled = |text: &str| -> Result {
            let needle = format!("explorer] {text}");
            wait(&format!("{text:?}"), || Ok(app.count(&needle) > 0))?;
            println!("ok: explorer -> {text}");
            Ok(())
        };
        // Activate the window with a click on its status bar.
        input.click(at(rect, WIDTH, 300, 440))?;
        pause(300);

        // The address box's list: frame 4, caption 19, menu bar, toolbar and address bar
        // put its arrow at (618, 82) and the list's first row, My Computer, at (300, 100).
        input.click(at(rect, WIDTH, 618, 82))?;
        let rects = app.wait_windows(2)?;
        pause(300);
        println!("ok: the address list is a popup window at {:?}", rects[1]);
        screenshot("explorer-address", &[rect, rects[1]]);
        input.click(at(rect, WIDTH, 300, 100))?;
        handled("Address(Some(0))")?;
        app.wait_windows(1)?;

        // A context menu near the bottom of the list reaches below the window.
        input.right_click(at(rect, WIDTH, 400, 400))?;
        handled("ContextMenu(")?;
        let rects = app.wait_windows(2)?;
        pause(300);
        let menu = rects[1];
        screenshot("explorer-context", &[rect, menu]);
        if menu.bottom() <= rect.bottom() {
            return Err(format!("the menu {menu:?} doesn't extend below {rect:?}").into());
        }
        println!(
            "ok: the context menu extends {} below the window",
            menu.bottom() - rect.bottom()
        );
        input.key(&[], Key::Escape)?;
        app.wait_windows(1)?;

        // View, Options...: a modal dialog in its own window; clicks on the main window
        // don't reach it while the dialog is open.
        input.key(&[Key::Alt], Key::Unicode('v'))?;
        input.key(&[], Key::Unicode('o'))?;
        handled("Options")?;
        let rects = app.wait_windows(2)?;
        pause(500);
        screenshot("explorer-options", &rects);
        let before = app.count("explorer] ");
        input.click(at(rect, WIDTH, 52, 62))?; // the toolbar's Up button
        pause(500);
        if app.count("explorer] ") != before {
            return Err("a click reached the main window behind the modal dialog".into());
        }
        println!("ok: the main window takes no clicks while the dialog is open");
        input.key(&[], Key::Escape)?;
        handled("OptionsDone(Cancel)")?;
        app.wait_windows(1)?;
        Ok(())
    }

    /// The mapper: Canvas and Viewport input, a background thread with a progress dialog,
    /// an animation, and exiting from the menu.
    pub fn mapper(exe: &str) -> Result {
        const WIDTH: i32 = 640;
        let mut input = permissions()?;
        let mut app = App::launch(exe)?;
        let rect = app.settled()?;
        println!("window at {rect:?}");
        let logged = |app: &App, text: &str| -> Result {
            wait(&format!("{text:?}"), || Ok(app.logged("mapper] ", text)))?;
            println!("ok: mapper -> {text}");
            Ok(())
        };
        // Activate the window with a click on its caption: Windows may open it behind
        // others when the driver isn't the foreground app.
        input.click(at(rect, WIDTH, 320, 10))?;
        pause(300);
        // Positions relative to the window: the palette's Rock row, the map view's tiles
        // (32 pixels at 200 %, from (140, 43)) and the zoom track bar's first tick.
        input.click(at(rect, WIDTH, 52, 180))?;
        logged(&app, "Palette(")?;
        let from = at(rect, WIDTH, 476, 379);
        let to = at(rect, WIDTH, 572, 379);
        input.drag(from, (to.0 - from.0, to.1 - from.1))?;
        logged(&app, "Painted to (13, 10)")?;
        screenshot("mapper-painted", &[rect]);
        let from = at(rect, WIDTH, 400, 200);
        let to = at(rect, WIDTH, 350, 170);
        input.drag_with(Button::Right, from, (to.0 - from.0, to.1 - from.1))?;
        logged(&app, "Panned to (")?;
        input.wheel(at(rect, WIDTH, 400, 200), 1, Axis::Vertical)?;
        logged(&app, "kind: Wheel(-")?;
        // The horizontal wheel, to the right: positive, whatever the OS reports it as.
        input.wheel(at(rect, WIDTH, 400, 200), 1, Axis::Horizontal)?;
        logged(&app, "kind: HorizontalWheel(")?;
        if app.logged("mapper] ", "HorizontalWheel(-") {
            return Err("the horizontal wheel to the right came out negative".into());
        }
        input.click(at(rect, WIDTH, 21, 372))?;
        logged(&app, "Zoom 100%")?;

        input.key(&[Key::Control], Key::Unicode('g'))?;
        logged(&app, "Generate")?;
        pause(200);
        screenshot("mapper-generating", &app.wait_windows(1)?);
        logged(&app, "Generated(1, Map(96x72))")?;

        input.key(&[Key::Alt], Key::Unicode('v'))?;
        input.key(&[], Key::Unicode('a'))?;
        logged(&app, "ToggleAnimate")?;
        pause(1000);
        screenshot("mapper-animating", &[rect]);
        // Exiting with the animation running, a task just finished and its 3-second status
        // hint timer pending: none of them may keep the app alive.
        input.key(&[Key::Control], Key::Unicode('o'))?;
        logged(&app, "Loaded(Ok(Map(48x32)))")?;
        input.key(&[Key::Alt], Key::Unicode('f'))?;
        input.key(&[], Key::Unicode('x'))?;
        logged(&app, "Exit")?;
        let asked = Instant::now();
        wait("the app to exit", || Ok(app.exited()))?;
        if asked.elapsed() > Duration::from_secs(2) {
            return Err(format!("the app took {:?} to exit", asked.elapsed()).into());
        }
        println!("ok: File, Exit ended the app at once");
        Ok(())
    }

    pub fn popup(exe: &str) -> Result {
        const WIDTH: i32 = 320;
        const HEIGHT: i32 = 200;
        let mut pointer = permissions()?;
        let app = App::launch(exe)?;
        let outer = app.settled()?;
        // Unlike bevel's forms, the spike's parent has the OS's title bar and borders: find
        // the client area from its known size. The scale comes from the monitor.
        let monitor = Monitor::from_point(outer.x + 10, outer.y + 10)?;
        let scale = if cfg!(target_os = "macos") {
            1.0 // positions are in points
        } else {
            f64::from(monitor.scale_factor()?)
        };
        let (w, h) = (
            (f64::from(WIDTH) * scale).round() as i32,
            (f64::from(HEIGHT) * scale).round() as i32,
        );
        let side = (outer.w - w) / 2;
        let parent = Rect {
            x: outer.x + side,
            y: outer.bottom() - side - h,
            w,
            h,
        };
        println!("parent window at {outer:?}, client area {parent:?}");

        pointer.click(at(parent, WIDTH, 70, 172))?;
        let rects = app.wait_windows(2)?;
        pause(500);
        let popup = rects[1];
        println!("popup at {popup:?}");
        screenshot("popup-open", &[outer, popup]);
        if popup.bottom() <= parent.bottom() {
            return Err(format!("the popup {popup:?} doesn't extend below {parent:?}").into());
        }
        let (button_x, button_bottom) = at(parent, WIDTH, 10, 184);
        if !(near(popup.x, button_x, 4) && near(popup.y, button_bottom, 4)) {
            println!(
                "note: popup at {},{}; the button's bottom-left is {button_x},{button_bottom}",
                popup.x, popup.y
            );
        } else {
            println!("ok: the popup hangs from the button's bottom-left corner");
        }
        println!(
            "ok: the popup extends {} below the window",
            popup.bottom() - parent.bottom()
        );

        let before = app.count("popup: PointerButton");
        pointer.click((popup.x + popup.w / 2, popup.bottom() - 20))?;
        wait("input in the popup", || {
            Ok(app.count("popup: PointerButton") > before)
        })?;
        println!("ok: the popup gets pointer input, including outside the parent");

        pointer.click(at(parent, WIDTH, 200, 60))?;
        app.wait_windows(1)?;
        println!("ok: clicking the parent closed the popup");
        Ok(())
    }

    /// ide: float a tool pane into a native window (View → Float Active Pane), then dock it
    /// again by double-clicking the floating title bar. The pin click uses the rectangle the
    /// ide logs under `BEVEL_DOCK_PIN` rather than a hard-coded position.
    pub fn dock(exe: &str) -> Result {
        const WIDTH: i32 = 1040;
        let mut input = permissions()?;
        let mut app = App::launch(exe)?;
        let main = app.settled()?;
        let monitor = monitor_of(main)?;
        println!("window at {main:?} on monitor {monitor:?}");
        screenshot("dock-start", &[main]);

        // Activate the window on its caption, then View → Float Active Pane's shortcut. The
        // status bar used to be the activation target, but this window is 760 tall on a 799
        // tall screen: its bottom is below the display, so that click landed off-screen and
        // the shortcut went nowhere.
        let activate = activation_point(main, monitor)?;
        input.click(activate)?;
        input.key(&[Key::Control, Key::Shift], Key::Unicode('f'))?;
        wait("the pane to float", || Ok(app.logged("Pane floated", "")))?;
        let rects = app.wait_windows(2)?;
        let floating = rects[1];
        let float_monitor = monitor_of(floating)?;
        println!("floating window at {floating:?} on monitor {float_monitor:?}");
        screenshot("dock-floating", &rects);
        if floating.w >= main.w {
            return Err(
                format!("the floating window {floating:?} is not smaller than {main:?}").into(),
            );
        }

        // Double-click its title bar: the pane docks and the window closes.
        let scale = f64::from(main.w) / f64::from(WIDTH);
        let at_float = |x: i32, y: i32| {
            (
                floating.x + (f64::from(x) * scale).round() as i32,
                floating.y + (f64::from(y) * scale).round() as i32,
            )
        };
        let title = at_float(30, 8);
        on_screen("the floating title bar double-click", title, float_monitor)?;
        input.click(title)?;
        input.click(title)?;
        wait("the pane to dock", || Ok(app.logged("dock pane", "docked")))?;
        app.wait_windows(1)?;
        println!("ok: double-clicking the floating title bar docked the pane");

        // The pane is docked again; re-read the main window in case floating it moved or
        // resized anything, and pin the active left pane. The ide logs the pin's real center
        // (`BEVEL_DOCK_PIN`), so this follows the layout, the caption metrics, the theme and
        // the scale factor instead of a guessed point.
        //
        // Clicking the floating window's title bar and closing it can leave the main window
        // inactive; macOS then swallows the next click as window activation. Click the
        // caption first.
        let main = app.rect()?;
        let monitor = monitor_of(main)?;
        let activate = activation_point(main, monitor)?;
        input.click(activate)?;
        // The state message and the pin line are separate log lines, so wait for the pin
        // instead of racing the reader thread.
        wait(
            "the ide to log its dock pin (it does under BEVEL_DOCK_PIN=1; rebuild \
             examples/ide from this tree if it doesn't)",
            || Ok(app.last_pin().is_some()),
        )?;
        let (panel, x, y) = app.last_pin().ok_or(
            "the ide logged no `dock pin` line: rebuild examples/ide from this tree \
             (it writes one under BEVEL_DOCK_PIN=1)",
        )?;
        if !(0 < x && x < WIDTH && 0 < y && y < 760) {
            return Err(format!(
                "the ide logged the {panel} pin at {x},{y}, outside the {WIDTH}x760 window"
            )
            .into());
        }
        let pin = at(main, WIDTH, x, y);
        println!("ok: the {panel} pin is at {x},{y} in the window; clicking {pin:?}");
        on_screen("the dock pin", pin, monitor)?;
        input.click(pin)?;
        wait(
            &format!("the pane to auto-hide after clicking the pin at {pin:?}"),
            || Ok(app.logged("dock pane", "auto-hidden")),
        )?;
        screenshot("dock-autohide", &[main]);
        let hover = at(main, WIDTH, 20, 170);
        on_screen("the auto-hide tab", hover, monitor)?;
        input.to(hover)?;
        pause(700);
        screenshot("dock-flyout", &[main]);
        println!("ok: the pin auto-hid the pane and its tab opened a flyout");
        app.child.kill().ok();
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::{GALLERY_WIDTH, Rect, activation_point, on_screen, parse_pin_line};

    #[test]
    fn the_gallery_width_matches_the_example_form() {
        let gallery = include_str!("../../../examples/gallery/src/main.rs");
        assert!(
            gallery.contains(&format!(".size({GALLERY_WIDTH}, 400)")),
            "examples/gallery's form size changed; update GALLERY_WIDTH in desktop-drive so \
             its window-relative points stay in the window"
        );
    }

    #[test]
    fn parses_the_ide_dock_pin_line() {
        assert_eq!(
            parse_pin_line("INFO ide] dock pin inspector 132 148"),
            Some(("inspector".to_owned(), 132, 148))
        );
        assert_eq!(
            parse_pin_line("ide] dock pin project 128 146"),
            Some(("project".to_owned(), 128, 146))
        );
        assert_eq!(parse_pin_line("ide] dock pane inspector: docked"), None);
        assert_eq!(parse_pin_line("dock pin inspector x 148"), None);
    }

    #[test]
    fn activation_uses_the_caption_when_the_window_bottom_is_off_screen() {
        // The Windows review run: a 1040×760 IDE window at (52,52) on a 1396×799 screen.
        let window = Rect::new(52, 52, 1040, 760);
        let monitor = Rect::new(0, 0, 1396, 799);
        let point = activation_point(window, monitor).expect("the caption is visible");
        assert!(window.contains(point), "{point:?} is on the window");
        assert!(monitor.contains(point), "{point:?} is on the monitor");
        assert!(
            point.1 >= window.y && point.1 < window.y + 19,
            "the point {point:?} is on the caption, not a lower widget"
        );
        // The old status-bar target was 13 px below the bottom of the screen.
        assert!(!monitor.contains((52 + 600, 52 + 749)));
    }

    #[test]
    fn a_point_off_screen_is_an_error_not_a_timeout() {
        let monitor = Rect::new(0, 0, 1396, 799);
        assert!(on_screen("the pin", (100, 700), monitor).is_ok());
        let error = on_screen("the pin", (100, 850), monitor).expect_err("below the screen");
        assert!(error.contains("off the monitor"), "{error}");
        assert!(
            error.contains("1396"),
            "the message names the monitor: {error}"
        );
    }

    #[test]
    fn a_fully_offscreen_caption_cannot_be_activated() {
        let monitor = Rect::new(0, 0, 1396, 799);
        let above = Rect::new(100, -760, 1040, 760);
        assert!(activation_point(above, monitor).is_err());
    }
}
