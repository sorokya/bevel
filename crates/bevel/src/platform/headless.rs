//! Running an app without a display, for tests (re-exported as `bevel::testing`).

use std::{cell::RefCell, path::PathBuf, rc::Rc};

use winit::{dpi::PhysicalSize, window::WindowId};

use super::{
    GpuState, Headless, Host, HostKind, HostWindow, Mode, Runner, clipboard::Clipboard,
    form_client, hit_test, layouts, widget_at,
};
use crate::{
    Error, ErrorKind,
    app::{Application, FormId, Ui},
    geometry::{Point, Rect, Size},
    image::Image as Picture,
    input::{Key, KeyEvent, Modifiers},
    render,
    widget::{Accessible, Handle, Widget},
};

/// The editing-shortcut modifier for tests: Command on macOS, Ctrl elsewhere.
///
/// Use this for shortcuts bevel routes through its command-key modifier (select all,
/// copy, cut, paste, undo, Grid's duplicate-row shortcut, ...). Shortcuts that stay Ctrl
/// on macOS (Ctrl+Tab, Ctrl+click, Ctrl+Space, ...) use [`Modifiers::CTRL`] directly.
pub fn command_modifiers() -> Modifiers {
    Modifiers::command_modifier()
}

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
    virtual_clock: Option<(web_time::Instant, std::time::Duration)>,
}

/// Pixels rendered by a [`Harness`]: tightly packed RGBA rows.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Screenshot {
    /// The image's width in pixels.
    pub width: u32,
    /// The image's height in pixels.
    pub height: u32,
    /// RGBA bytes, top row first.
    pub pixels: Vec<u8>,
}

impl<A: Application> Harness<A> {
    /// Starts the app on a `width × height` logical-pixel desktop at scale 1.
    pub fn new(width: u32, height: u32) -> Result<Self, Error> {
        Self::scaled(width, height, 1)
    }

    /// Starts the app on a `width × height` logical-pixel desktop drawn at a whole-number
    /// `scale`.
    pub fn scaled(width: u32, height: u32, scale: u32) -> Result<Self, Error> {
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
        *runner.clipboard.borrow_mut() = Clipboard::memory();
        runner.app = Some(A::init(&mut runner.ui));
        let mut harness = Self {
            runner,
            window,
            virtual_clock: None,
        };
        harness.settle();
        Ok(harness)
    }

    /// Changes the OS scale factor as a monitor change or browser zoom would, keeping the same
    /// logical desktop size (as `WindowEvent::ScaleFactorChanged` does for a window whose
    /// logical size doesn't change).
    ///
    /// Scales are rounded to whole numbers: 1.25 stays 1×, 1.5 and 2 become 2×, and there is
    /// no app-level override. Layout is measured in logical pixels, so widget bounds don't
    /// move; the next frame repaints every quad and glyph at the new device scale.
    pub fn set_scale_factor(&mut self, scale_factor: f64) {
        let scale = super::ui_scale(scale_factor);
        let Some(host) = self.runner.hosts.get_mut(&self.window) else {
            return;
        };
        if scale == host.scale {
            return;
        }
        // Use the window's current size, not the cached one: the cache is about to be replaced
        // along with the window.
        let size = host.window.surface_size();
        let logical = Size::new(
            size.width as i32 / host.scale,
            size.height as i32 / host.scale,
        );
        let id = host.window.id();
        let size = PhysicalSize::new(
            (logical.width.max(1) * scale) as u32,
            (logical.height.max(1) * scale) as u32,
        );
        // A headless window has no OS surface, so the harness resizes the stand-in itself.
        host.window = HostWindow::Headless(Rc::new(Headless {
            id,
            size,
            scale: f64::from(scale),
        }));
        host.scale = scale;
        host.surface_size = size;
        self.settle();
    }

    /// Delivers queued messages and applies changes, as the event loop does after each event.
    fn settle(&mut self) {
        self.runner.flush_clipboard();
        self.runner.update_forms();
        self.runner.flush_clipboard();
        self.runner.ui.sync_dock_windows();
        self.runner.place_virtual_forms();
        self.runner.apply_window_commands();
        self.runner.apply_changes();
        self.runner.ui.sync_dock_windows();
        self.runner.place_virtual_forms();
        self.runner.apply_changes();
        #[cfg(all(feature = "accessibility", not(target_arch = "wasm32")))]
        if let Some(host) = self.runner.hosts.get_mut(&self.window) {
            host.a11y.mark_dirty_always();
        }
    }

    /// The app's state.
    pub fn app(&self) -> &A {
        self.runner.app.as_ref().expect("the app is running")
    }

    /// The app's UI. Changes made here show up in the next render.
    pub fn ui(&mut self) -> &mut Ui<A::Message> {
        &mut self.runner.ui
    }

    /// Replaces the native file picker backend, for tests that must not open real dialogs.
    #[cfg(all(feature = "native-dialogs", not(target_arch = "wasm32")))]
    #[cfg_attr(docsrs, doc(cfg(feature = "native-dialogs")))]
    pub fn set_native_picker(&mut self, picker: Box<dyn crate::commdlg::native::PickerBackend>) {
        self.runner.ui.set_native_picker(picker);
    }

    /// Restores the default system picker backend.
    #[cfg(all(feature = "native-dialogs", not(target_arch = "wasm32")))]
    #[cfg_attr(docsrs, doc(cfg(feature = "native-dialogs")))]
    pub fn clear_native_picker(&mut self) {
        self.runner.ui.clear_native_picker();
    }

    /// The window state of `form` as a name (`"normal"`, `"maximized"`, `"minimized"`).
    pub fn form_state(&self, form: FormId) -> Option<&'static str> {
        Some(match self.runner.ui.forms.get(form)?.state {
            crate::frame::WindowState::Normal => "normal",
            crate::frame::WindowState::Maximized => "maximized",
            crate::frame::WindowState::Minimized => "minimized",
        })
    }

    /// Sends a message to the app's `update`, as a background thread or widget would.
    pub fn send(&mut self, message: A::Message) {
        self.runner.ui.queue.push_back(message);
        self.settle();
    }

    /// Moves the pointer to `point` (desktop logical pixels).
    pub fn pointer_move(&mut self, point: Point) {
        self.runner.pointer_moved(self.window, point, true);
        self.settle();
    }

    /// Moves the pointer out of the window, as when it leaves it: sends Leave to the
    /// hovered widget and clears the window's pointer position.
    pub fn pointer_leave(&mut self) {
        self.runner.pointer_left(self.window);
        self.settle();
    }

    /// The pointer ends up over `point` without moving: a window that opened under the
    /// still pointer gets an enter, not a move, from the native backends.
    pub fn pointer_enter(&mut self, point: Point) {
        self.runner.pointer_moved(self.window, point, false);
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

    /// Moves the pointer to `point` and clicks the left button. Clicks from separate calls
    /// never count as a double click.
    pub fn click(&mut self, point: Point) {
        self.forget_clicks();
        self.pointer_move(point);
        self.pointer_down();
        self.pointer_up();
    }

    /// Presses or releases `button` where the pointer is. The left button goes through
    /// [`pointer_down`](Self::pointer_down) and [`pointer_up`](Self::pointer_up); the right
    /// one also asks for a context menu when it is released over a form.
    pub fn mouse_button(&mut self, button: crate::input::MouseButton, pressed: bool) {
        match (button, pressed) {
            (crate::input::MouseButton::Left, true) => self.runner.pointer_pressed(self.window),
            (crate::input::MouseButton::Left, false) => self.runner.pointer_released(self.window),
            (crate::input::MouseButton::Right, _) => self.runner.right_button(self.window, pressed),
            (button, _) => self.runner.widget_button(self.window, button, pressed),
        }
        self.settle();
    }

    /// Moves the pointer to `point` and clicks the right button.
    pub fn right_click(&mut self, point: Point) {
        self.pointer_move(point);
        self.runner.right_button(self.window, true);
        self.settle();
        self.runner.right_button(self.window, false);
        self.settle();
    }

    /// Uses a virtual clock for capture and replay: timers, tooltips and animation
    /// frames read only the elapsed time set with [`Self::set_elapsed`], never the wall
    /// clock. The clock starts at zero.
    pub fn use_virtual_clock(&mut self) {
        let base = web_time::Instant::now();
        self.virtual_clock = Some((base, std::time::Duration::ZERO));
        self.runner.ui.set_clock_override_for_test(Some(base));
    }

    /// Sets the elapsed virtual time (does nothing unless [`Self::use_virtual_clock`]
    /// was called).
    pub fn set_elapsed(&mut self, elapsed: std::time::Duration) {
        let Some((base, current)) = &mut self.virtual_clock else {
            return;
        };
        *current = elapsed;
        self.runner
            .ui
            .set_clock_override_for_test(Some(*base + elapsed));
    }

    /// Fires the timers that are due now, as the event loop does when it wakes for them.
    pub fn run_due_timers(&mut self) {
        let now = self.runner.ui.now();
        self.runner.ui.fire_timers(now);
        self.settle();
    }

    /// Waits up to `timeout` for a message from a background thread or task
    /// ([`Ui::sender`], [`Ui::spawn`]), then delivers every message that has arrived.
    /// Returns whether one came.
    pub fn wait_for_message(&mut self, timeout: std::time::Duration) -> bool {
        let deadline = std::time::Instant::now() + timeout;
        loop {
            let arrived = !self
                .runner
                .ui
                .inbox
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner())
                .is_empty()
                || {
                    #[cfg(all(feature = "native-dialogs", not(target_arch = "wasm32")))]
                    {
                        self.runner.ui.has_pending_native_completion()
                    }
                    #[cfg(not(all(feature = "native-dialogs", not(target_arch = "wasm32"))))]
                    {
                        false
                    }
                };
            if arrived {
                self.settle();
                return true;
            }
            if std::time::Instant::now() >= deadline {
                return false;
            }
            std::thread::sleep(std::time::Duration::from_millis(1));
        }
    }

    /// Fires every pending timer once, however far off it is: a submenu's hover delay, one
    /// auto-repeat of a held scroll arrow, or one tick of each app timer ([`Ui::set_timer`]).
    /// Timers they set again wait for the next call.
    pub fn run_timers(&mut self) {
        if self.runner.ui.next_timer().is_some() {
            let later = self.runner.ui.now() + std::time::Duration::from_secs(3600);
            self.runner.ui.fire_timers(later);
            self.settle();
        }
    }

    /// Fires the timers due after `elapsed`, as if that much real time had passed. Timers
    /// with a later deadline stay pending, so a test can check a delay before it expires
    /// without sleeping.
    pub fn run_timers_after(&mut self, elapsed: std::time::Duration) {
        let now = self.runner.ui.now() + elapsed;
        self.runner.ui.fire_timers(now);
        self.settle();
    }

    /// Turns the mouse wheel at `point` by `notches` (positive: away from the user, which
    /// scrolls up).
    pub fn wheel(&mut self, point: Point, notches: i32) {
        self.wheel_notches(point, notches as f32);
    }

    /// Turns the mouse wheel at `point` by fractional `notches` (positive: away from the
    /// user, which scrolls up), as a high-resolution wheel or touchpad does.
    pub fn wheel_notches(&mut self, point: Point, notches: f32) {
        self.pointer_move(point);
        let delta = winit::event::MouseScrollDelta::LineDelta(0.0, notches);
        self.runner
            .wheel(self.window, delta, crate::input::ScrollSource::Wheel);
        self.settle();
    }

    /// Turns the horizontal wheel at `point` by `notches` (positive: to the right), as a
    /// tilt wheel or a touchpad's sideways swipe does.
    pub fn hwheel(&mut self, point: Point, notches: i32) {
        self.hwheel_notches(point, notches as f32);
    }

    /// Turns the horizontal wheel at `point` by fractional `notches` (positive: to the
    /// right).
    pub fn hwheel_notches(&mut self, point: Point, notches: f32) {
        self.pointer_move(point);
        // winit's horizontal delta is positive where the content moves right, which is
        // scrolling left.
        let delta = winit::event::MouseScrollDelta::LineDelta(-notches, 0.0);
        self.runner
            .wheel(self.window, delta, crate::input::ScrollSource::Wheel);
        self.settle();
    }

    /// Scrolls at `point` by a pixel delta (physical pixels at the window's OS scale):
    /// positive `dx` to the right and positive `dy` away from the user (up), as a smooth
    /// touchpad does on Wayland. Canvas and Viewport receive `MouseKind::WheelPixels` with
    /// the fractional logical-pixel delta; scrolling widgets accumulate it into lines.
    pub fn wheel_pixels(&mut self, point: Point, dx: f64, dy: f64) {
        self.wheel_pixels_from(point, dx, dy, crate::input::ScrollSource::Touchpad);
    }

    /// Scrolls at `point` by a pixel delta and states what produced it, as a platform that
    /// reports the scroll source (Wayland, macOS) does.
    pub fn wheel_pixels_from(
        &mut self,
        point: Point,
        dx: f64,
        dy: f64,
        source: crate::input::ScrollSource,
    ) {
        self.pointer_move(point);
        // winit's deltas are positive for content moving right/down.
        let delta =
            winit::event::MouseScrollDelta::PixelDelta(winit::dpi::PhysicalPosition::new(-dx, dy));
        self.runner.wheel(self.window, delta, source);
        self.settle();
    }

    /// Sends one pinch gesture update at `point`: positive `delta` zooms in, as a two-finger
    /// touchpad pinch reports on Wayland and macOS.
    pub fn pinch(&mut self, point: Point, delta: f64) {
        self.pinch_gesture(point, delta, crate::input::GesturePhase::Moved);
    }

    /// Sends a pinch gesture event at `point` with an explicit phase (`Started`, `Moved`,
    /// `Ended` or `Canceled`).
    pub fn pinch_gesture(&mut self, point: Point, delta: f64, phase: crate::input::GesturePhase) {
        self.pointer_move(point);
        self.runner.zoom(self.window, delta, phase);
        self.settle();
    }

    /// The pointer shape currently set on the window, as the widget under the pointer (or
    /// the app's cursor shape) chose it.
    pub fn cursor(&self) -> crate::Cursor {
        self.runner
            .hosts
            .get(&self.window)
            .map_or(crate::Cursor::Arrow, |host| host.cursor)
    }

    /// Double-clicks the left button at `point`.
    ///
    /// The harness scripts the click counts (1 then 2) rather than relying on wall-clock
    /// time between the two presses, so a busy machine cannot turn it into two single
    /// clicks.
    pub fn double_click(&mut self, point: Point) {
        self.forget_clicks();
        self.pointer_move(point);
        for clicks in [1, 2] {
            if let Some(host) = self.runner.hosts.get_mut(&self.window) {
                host.forced_click_count = Some(clicks);
            }
            self.pointer_down();
            self.pointer_up();
        }
    }

    fn forget_clicks(&mut self) {
        if let Some(host) = self.runner.hosts.get_mut(&self.window) {
            host.last_click = None;
        }
    }

    /// Sets whether Control+left-click asks for a context menu, as a secondary click does on
    /// macOS. Defaults to the host platform, so tests on any platform can exercise the rule.
    pub fn set_control_click_context_menu(&mut self, enabled: bool) {
        if let Some(host) = self.runner.hosts.get_mut(&self.window) {
            host.control_click_context_menu = enabled;
            host.control_click = false;
        }
    }

    /// Holds `modifiers` for the following pointer and wheel events (none releases them).
    pub fn hold(&mut self, modifiers: Modifiers) {
        if let Some(host) = self.runner.hosts.get_mut(&self.window) {
            host.modifiers = modifiers;
        }
    }

    /// Holds Shift for the following pointer events (`true`) or releases it.
    pub fn hold_shift(&mut self, held: bool) {
        if let Some(host) = self.runner.hosts.get_mut(&self.window) {
            host.modifiers.shift = held;
        }
    }

    /// Presses and releases a key with `modifiers` held, in the active form.
    pub fn press_key(&mut self, key: Key, modifiers: Modifiers) {
        let press = KeyEvent::press(key, modifiers);
        self.runner.key_input(self.window, &press);
        self.settle();
        self.runner.key_input(self.window, &press.release());
        self.settle();
    }

    /// Presses and releases `key` with the exact text the platform reports for it. A dead
    /// key is `Key::Other` with no text; the composed character follows on the next key
    /// (`Key::Char('e')` with `Some("é")`) or on Space for an accent alone.
    pub fn press_key_text(&mut self, key: Key, text: Option<&str>) {
        let mut press = KeyEvent::press(key, Modifiers::NONE);
        press.text = text.map(str::to_owned);
        self.runner.key_input(self.window, &press);
        self.settle();
        self.runner.key_input(self.window, &press.release());
        self.settle();
    }

    /// Presses a key without releasing it, for rules about what happens on key-down (Enter
    /// clicking at once) and key-up (Space clicking).
    pub fn key_down(&mut self, key: Key, modifiers: Modifiers) {
        let press = KeyEvent::press(key, modifiers);
        self.runner.key_input(self.window, &press);
        self.settle();
    }

    /// Releases a key pressed with [`key_down`](Self::key_down).
    pub fn key_up(&mut self, key: Key, modifiers: Modifiers) {
        let press = KeyEvent::press(key, modifiers);
        self.runner.key_input(self.window, &press.release());
        self.settle();
    }

    /// Whether the active form currently draws mnemonic underlines and focus rectangles
    /// (`WM_UPDATEUISTATE`'s `UISF_HIDEACCEL`/`UISF_HIDEFOCUS` state, as `(accel, focus)`).
    pub fn cues(&self) -> (bool, bool) {
        let form = self
            .runner
            .hosts
            .get(&self.window)
            .and_then(|host| host.active_form(&self.runner.ui));
        form.map(|form| self.runner.ui.cues(form))
            .map_or((false, false), |cues| (cues.accel, cues.focus))
    }

    /// Whether the active form's focused widget blinks a caret: false when the focus is
    /// elsewhere or the window is not active.
    pub fn is_caret_blinking(&self) -> bool {
        self.runner.caret_window().is_some()
    }

    /// The captions and enabled states of the open menu's deepest level, separators
    /// omitted: `(caption, enabled)`. Empty when no menu is open.
    pub fn menu_items(&self) -> Vec<(String, bool)> {
        let Some(mode) = &self.runner.ui.menu else {
            return Vec::new();
        };
        let Some(level) = mode.levels.len().checked_sub(1) else {
            return Vec::new();
        };
        self.runner
            .ui
            .level_menu(level)
            .map(|menu| {
                menu.items()
                    .iter()
                    .filter(|item| !item.is_separator())
                    .map(|item| (item.caption().to_owned(), item.is_enabled()))
                    .collect()
            })
            .unwrap_or_default()
    }

    /// The open menu's deepest level with each item's shortcut text, for tests that
    /// check a menu shows the command key beside its caption.
    pub fn menu_items_with_shortcuts(&self) -> Vec<(String, Option<String>)> {
        let Some(mode) = &self.runner.ui.menu else {
            return Vec::new();
        };
        let Some(level) = mode.levels.len().checked_sub(1) else {
            return Vec::new();
        };
        self.runner
            .ui
            .level_menu(level)
            .map(|menu| {
                menu.items()
                    .iter()
                    .filter(|item| !item.is_separator())
                    .map(|item| {
                        (
                            item.caption().to_owned(),
                            item.shortcut().map(|shortcut| shortcut.to_string()),
                        )
                    })
                    .collect()
            })
            .unwrap_or_default()
    }

    /// The index of the highlighted menu bar item while the bar is in menu mode.
    pub fn menu_bar_highlight(&self) -> Option<usize> {
        self.runner.ui.menu.as_ref().and_then(|mode| mode.bar)
    }

    /// Marks the harness window as active or inactive, as the window manager does when the
    /// user switches windows. Only the caret and active-form rules look at it; the top form
    /// also receives the focus-change notification used by the picker watchdog.
    pub fn set_window_focus(&mut self, focused: bool) {
        let mut active_form = None;
        if let Some(host) = self.runner.hosts.get_mut(&self.window) {
            host.focused = focused;
            if let HostKind::Desktop { z_order } = &host.kind {
                active_form = z_order.last().copied();
            }
        }
        #[cfg(all(feature = "native-dialogs", not(target_arch = "wasm32")))]
        if let Some(form) = active_form {
            if focused {
                self.runner.ui.native_picker_focus_returned(form);
            } else {
                self.runner.ui.native_picker_focus_lost(form);
            }
        }
        #[cfg(not(all(feature = "native-dialogs", not(target_arch = "wasm32"))))]
        let _ = active_form;
    }

    /// Simulates the keyboard focus returning to `form` while a system picker is pending.
    #[cfg(all(feature = "native-dialogs", not(target_arch = "wasm32")))]
    #[cfg_attr(docsrs, doc(cfg(feature = "native-dialogs")))]
    pub fn form_focus_returned(&mut self, form: FormId) {
        self.runner.ui.native_picker_focus_returned(form);
        self.settle();
    }

    /// Simulates `form` losing the keyboard focus while a system picker is pending.
    #[cfg(all(feature = "native-dialogs", not(target_arch = "wasm32")))]
    #[cfg_attr(docsrs, doc(cfg(feature = "native-dialogs")))]
    pub fn form_focus_lost(&mut self, form: FormId) {
        self.runner.ui.native_picker_focus_lost(form);
        self.settle();
    }

    /// Types `text` one character at a time, as key presses (Shift for capitals).
    pub fn type_text(&mut self, text: &str) {
        for c in text.chars() {
            let lower = c.to_lowercase().next().unwrap_or(c);
            let shift = lower != c;
            let key = if c == ' ' {
                Key::Space
            } else {
                Key::Char(lower)
            };
            let mut press = KeyEvent::press(
                key,
                Modifiers {
                    shift,
                    ..Modifiers::NONE
                },
            );
            press.text = Some(c.to_string());
            self.runner.key_input(self.window, &press);
            self.runner.key_input(self.window, &press.release());
            self.settle();
        }
    }

    /// Sends IME composition text (empty to end it) to the focused widget.
    pub fn ime_preedit(&mut self, text: &str) {
        let ime = winit::event::Ime::Preedit(text.to_owned(), None);
        self.runner.ime_input(self.window, ime);
        self.settle();
    }

    /// Sends text committed by an IME to the focused widget.
    pub fn ime_commit(&mut self, text: &str) {
        let ime = winit::event::Ime::Commit(text.to_owned());
        self.runner.ime_input(self.window, ime);
        self.settle();
    }

    /// Builds a complete AccessKit tree for the harness's desktop. Useful in tests without
    /// an OS accessibility adapter; the app's own state and widget tree supply the nodes.
    #[cfg(all(feature = "accessibility", not(target_arch = "wasm32")))]
    #[cfg_attr(docsrs, doc(cfg(feature = "accessibility")))]
    pub fn accessibility_tree(&self) -> Option<accesskit::TreeUpdate> {
        let host = self.runner.hosts.get(&self.window)?;
        Some(super::a11y::full_tree_update(
            &self.runner.ui,
            host,
            &self.runner.popup_windows,
        ))
    }

    /// Returns the next incremental accessibility update, if the tree changed since the
    /// last call. Idle frames produce `None`.
    #[cfg(all(feature = "accessibility", not(target_arch = "wasm32")))]
    #[cfg_attr(docsrs, doc(cfg(feature = "accessibility")))]
    pub fn accessibility_update(&mut self) -> Option<accesskit::TreeUpdate> {
        let host = self.runner.hosts.get_mut(&self.window)?;
        let mut a11y = std::mem::take(&mut host.a11y);
        let update = a11y.poll_update(&self.runner.ui, host, &self.runner.popup_windows);
        host.a11y = a11y;
        update
    }

    /// Routes an AccessKit action to the last built tree's node, as the platform adapter
    /// does. Returns whether the action changed something.
    #[cfg(all(feature = "accessibility", not(target_arch = "wasm32")))]
    #[cfg_attr(docsrs, doc(cfg(feature = "accessibility")))]
    pub fn accessibility_action(&mut self, request: &accesskit::ActionRequest) -> bool {
        let Some(target) = self
            .runner
            .hosts
            .get(&self.window)
            .and_then(|host| host.a11y.target(request.target_node))
        else {
            return false;
        };
        let handled = super::a11y::perform_action(&mut self.runner.ui, &target, request);
        if handled {
            self.settle();
            if let Some(host) = self.runner.hosts.get_mut(&self.window) {
                host.a11y.mark_dirty_always();
            }
        }
        handled
    }

    /// The text on the harness's clipboard (tests never touch the system clipboard).
    pub fn clipboard(&self) -> String {
        match &*self.runner.clipboard.borrow() {
            Clipboard::Memory(memory) => memory.text.clone(),
            #[allow(unreachable_patterns)]
            _ => String::new(),
        }
    }

    /// Puts `text` on the harness's clipboard.
    pub fn set_clipboard(&mut self, text: &str) {
        *self.runner.clipboard.borrow_mut() = Clipboard::memory();
        if let Clipboard::Memory(memory) = &mut *self.runner.clipboard.borrow_mut() {
            memory.text = text.to_owned();
        }
        self.runner.ui.clipboard_has_text = !text.is_empty();
        self.runner.ui.clipboard_text = text.to_owned();
        self.runner.ui.clipboard_has_image = false;
        self.runner.ui.clipboard_image = None;
    }

    /// The picture on the harness's clipboard (tests never touch the system clipboard).
    pub fn clipboard_image(&self) -> Option<Picture> {
        match &*self.runner.clipboard.borrow() {
            Clipboard::Memory(memory) => memory.image.clone(),
            #[allow(unreachable_patterns)]
            _ => None,
        }
    }

    /// Puts an RGBA picture on the harness's clipboard.
    pub fn set_clipboard_image(&mut self, image: Picture) {
        *self.runner.clipboard.borrow_mut() = Clipboard::memory();
        if let Clipboard::Memory(memory) = &mut *self.runner.clipboard.borrow_mut() {
            memory.image = Some(image.clone());
        }
        self.runner.ui.clipboard_has_text = false;
        self.runner.ui.clipboard_text.clear();
        self.runner.ui.clipboard_has_image = true;
        self.runner.ui.clipboard_image = Some(image);
    }

    /// Gives a widget the keyboard focus, as the app's `ui.focus(handle)` does.
    pub fn focus_widget<W: Widget<A::Message>>(&mut self, widget: Handle<W>) {
        self.runner.ui.focus(widget);
        self.settle();
    }

    /// Whether the widget has the keyboard focus.
    pub fn has_focus<W: Widget<A::Message>>(&self, widget: Handle<W>) -> bool {
        self.runner.ui.has_focus(widget)
    }

    /// What the widget reports to assistive technology.
    pub fn accessible<W: Widget<A::Message>>(&self, widget: Handle<W>) -> Option<Accessible> {
        let entry = self.runner.ui.widgets.get(widget.id)?;
        Some(
            entry
                .widget
                .accessible_info()
                .with_hint(&entry.widget.base().hint),
        )
    }

    /// The first widget of type `W` whose accessible name is `name` (the caption without
    /// its `&`).
    pub fn find<W: Widget<A::Message>>(&self, name: &str) -> Option<Handle<W>> {
        let ui = &self.runner.ui;
        ui.widgets.iter().find_map(|(id, entry)| {
            let any: &dyn std::any::Any = &*entry.widget;
            (any.is::<W>() && entry.widget.accessible_info().name == name).then(|| Handle::new(id))
        })
    }

    /// Every widget of type `W`, in creation order. Useful for controls whose accessible
    /// name is empty (an `Edit` or `ComboBox`): index them the way the form built them.
    pub fn widgets<W: Widget<A::Message>>(&self) -> Vec<Handle<W>> {
        self.runner
            .ui
            .widgets
            .iter()
            .filter_map(|(id, entry)| {
                let any: &dyn std::any::Any = &*entry.widget;
                any.is::<W>().then(|| Handle::new(id))
            })
            .collect()
    }

    /// Every widget tooltip currently set, for tests that audit hint length and line breaks:
    /// `(accessible name, plain hint, rich tooltip lines)` for widgets with a hint or rich
    /// tooltip, in creation order.
    pub fn widget_tooltips(&self) -> Vec<(String, String, Vec<String>)> {
        self.runner
            .ui
            .widgets
            .iter()
            .filter_map(|(_, entry)| {
                let base = entry.widget.base();
                let lines = base
                    .tooltip
                    .as_ref()
                    .map(|tooltip| tooltip.lines().to_vec())
                    .unwrap_or_default();
                if base.hint.is_empty() && lines.is_empty() {
                    return None;
                }
                Some((
                    entry.widget.accessible_info().name,
                    base.hint.clone(),
                    lines,
                ))
            })
            .collect()
    }

    /// Presses at `from`, moves to `to` and releases: dragging a caption, border or widget.
    pub fn drag(&mut self, from: Point, to: Point) {
        self.pointer_move(from);
        self.pointer_down();
        self.pointer_move(to);
        self.pointer_up();
    }

    /// Drops `files` on `point`, as the OS or browser does. Returns whether the widget under
    /// the pointer took them.
    pub fn files_dropped(&mut self, point: Point, files: Vec<crate::DroppedFile>) -> bool {
        let Some(host) = self.runner.hosts.get(&self.window) else {
            return false;
        };
        let Some((form, layout, crate::frame::Part::Client)) =
            hit_test(&self.runner.ui, host, point)
        else {
            return false;
        };
        let Some(widget) = widget_at(&self.runner.ui, form, layout.client, point) else {
            return false;
        };
        let client = form_client(&self.runner.ui, host, form);
        let Some(entry) = self.runner.ui.widgets.get(widget) else {
            return false;
        };
        let local = point - client.origin() - entry.rect.origin();
        let accepted = self.runner.ui.files_dropped(widget, local, &files);
        self.settle();
        accepted
    }

    /// Drops one file from `path` on `point`.
    pub fn file_dropped(&mut self, point: Point, path: impl Into<std::path::PathBuf>) -> bool {
        self.files_dropped(point, vec![crate::DroppedFile::from_path(path.into())])
    }

    /// Reports a file drag over `point` (or leaving it when `hovered` is false), as the
    /// platform does while files are dragged over a window. Returns whether the widget under
    /// the pointer takes files.
    pub fn files_hover(&mut self, point: Point, hovered: bool) -> bool {
        let Some(host) = self.runner.hosts.get(&self.window) else {
            return false;
        };
        let Some((form, layout, crate::frame::Part::Client)) =
            hit_test(&self.runner.ui, host, point)
        else {
            return false;
        };
        let Some(widget) = widget_at(&self.runner.ui, form, layout.client, point) else {
            return false;
        };
        let client = form_client(&self.runner.ui, host, form);
        let Some(entry) = self.runner.ui.widgets.get(widget) else {
            return false;
        };
        let local = point - client.origin() - entry.rect.origin();
        let accepted = self.runner.ui.accepts_files(widget);
        self.runner.ui.files_hover(widget, local, hovered);
        self.settle();
        accepted
    }

    /// Whether an in-app drag is under way.
    pub fn is_dragging(&self) -> bool {
        self.runner.ui.drag_active()
    }

    /// What the current drop target would do with the dragged payload.
    pub fn drag_effect(&self) -> crate::DropEffect {
        self.runner.ui.drag_effect()
    }

    /// The lock keys bevel currently reports.
    pub fn lock_keys(&self) -> crate::LockKeys {
        self.runner.ui.lock_keys()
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

    /// Where a widget is on the desktop, in logical pixels. `None` if it or a parent is
    /// hidden.
    pub fn widget_rect<W: Widget<A::Message>>(&self, widget: Handle<W>) -> Option<Rect> {
        let ui = &self.runner.ui;
        let entry = ui.widgets.get(widget.id)?;
        if !ui.is_shown(widget.id) {
            return None;
        }
        let host = self.runner.hosts.get(&self.window)?;
        let client = form_client(ui, host, entry.form);
        Some(entry.rect.translate(client.origin()))
    }

    /// A form's outer rectangle on the desktop, in logical pixels.
    pub fn form_rect(&self, form: FormId) -> Option<Rect> {
        let host = self.runner.hosts.get(&self.window)?;
        layouts(&self.runner.ui, host)
            .into_iter()
            .find(|(id, _)| *id == form)
            .map(|(_, layout)| layout.outer)
    }

    /// A form's client rectangle on the desktop, in logical pixels. Widget rectangles from
    /// [`widget_rect`](Self::widget_rect) are relative to this origin, so subtract it to get
    /// the bounds a form's builder laid out.
    pub fn form_client_rect(&self, form: FormId) -> Option<Rect> {
        let host = self.runner.hosts.get(&self.window)?;
        Some(form_client(&self.runner.ui, host, form))
    }

    /// The outer rectangle containing every open form and popup on the desktop, in logical
    /// pixels. `None` when no form is open. Captures use it to cut out the active windows
    /// without the desktop background around them.
    pub fn scene_bounds(&self) -> Option<Rect> {
        let host = self.runner.hosts.get(&self.window)?;
        let desktop = Rect::new(0, 0, host.logical_size().width, host.logical_size().height);
        let mut bounds: Option<Rect> = None;
        let mut include = |rect: Rect| {
            bounds = Some(match bounds {
                None => rect,
                Some(current) => {
                    let left = current.x.min(rect.x);
                    let top = current.y.min(rect.y);
                    let right = current.right().max(rect.right());
                    let bottom = current.bottom().max(rect.bottom());
                    Rect::new(left, top, right - left, bottom - top)
                }
            });
        };
        for form in self.runner.ui.open_forms() {
            if let Some(rect) = self.form_rect(form) {
                include(rect);
            }
        }
        for (index, entry) in self.runner.ui.popups.iter().enumerate() {
            if let (Some(client), Some(rect)) = (
                self.form_client_rect(entry.form),
                self.runner.ui.popup_rect(index),
            ) {
                include(rect.translate(client.origin()));
            }
        }
        bounds.map(|rect| {
            let left = rect.x.clamp(desktop.x, desktop.right());
            let top = rect.y.clamp(desktop.y, desktop.bottom());
            let right = rect.right().clamp(left, desktop.right());
            let bottom = rect.bottom().clamp(top, desktop.bottom());
            Rect::new(left, top, right - left, bottom - top)
        })
    }

    /// The desktop rectangles of a toolbar's buttons, in logical pixels. Buttons are not
    /// widgets, so tests use this to assert a measured toolbar's button layout.
    pub fn toolbar_button_rects(
        &self,
        toolbar: Handle<crate::widgets::ToolBar<A::Message>>,
    ) -> Option<Vec<Rect>> {
        let ui = &self.runner.ui;
        let entry = ui.widgets.get(toolbar.id)?;
        let bar = (&*entry.widget as &dyn std::any::Any)
            .downcast_ref::<crate::widgets::ToolBar<A::Message>>()?;
        let host = self.runner.hosts.get(&self.window)?;
        let client = form_client(ui, host, entry.form);
        let origin = Point::new(entry.rect.x + client.x, entry.rect.y + client.y);
        let rects = bar.button_rects(
            ui.ui_font(),
            ui.ui_text_style(),
            &ui.metrics(),
            ui.command_bar_style,
        );
        Some(
            rects
                .into_iter()
                .map(|rect| rect.translate(origin))
                .collect(),
        )
    }

    /// The last frame's draw-list buffer capacities: vertices, indices and batches.
    ///
    /// Tests use it to prove that a frame keeps reusing its allocations.
    #[cfg(all(test, not(target_arch = "wasm32")))]
    pub(crate) fn draw_capacity(&self) -> (usize, usize, usize) {
        self.runner.draw.capacity()
    }

    /// The number of draw-list batches in the last frame.
    #[cfg(all(test, not(target_arch = "wasm32")))]
    pub(crate) fn batch_count(&self) -> usize {
        self.runner.draw.batches().len()
    }

    /// Paints the next frame offscreen without reading the pixels back.
    ///
    /// Use this when a test only needs the frame to run (layout, layout messages,
    /// animations, draw-list and atlas state) and does not inspect the pixels.
    /// [`render`](Self::render) does the same plus the full-target capture and CPU
    /// readback, which is much slower on software GPU adapters such as Windows' WARP.
    pub fn paint(&mut self) {
        self.settle();
        let _ = self
            .runner
            .build_frame(self.window)
            .expect("the harness has its desktop");
    }

    /// Renders the desktop offscreen.
    pub fn render(&mut self) -> Screenshot {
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
        Screenshot {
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
        let expected = Screenshot::load_png(&path).ok();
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

impl Screenshot {
    /// The RGBA value at `x`, `y`.
    pub fn pixel(&self, x: u32, y: u32) -> [u8; 4] {
        let i = ((y * self.width + x) * 4) as usize;
        self.pixels[i..i + 4].try_into().expect("4 bytes")
    }

    /// `None` if the images match within [`TOLERANCE`], otherwise what differs.
    fn difference(&self, expected: &Screenshot) -> Option<String> {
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
    pub fn save_png(&self, path: &std::path::Path) -> Result<(), Error> {
        super::dev::write_png(path, self.width, self.height, &self.pixels).map_err(|error| {
            Error::with_source(ErrorKind::Io, "couldn't write the screenshot", error)
        })
    }

    /// Loads an 8-bit RGBA PNG (as written by [`Screenshot::save_png`]).
    pub fn load_png(path: &std::path::Path) -> Result<Screenshot, Error> {
        let file = std::fs::File::open(path).map_err(|error| {
            Error::with_source(ErrorKind::Io, "couldn't open the screenshot", error)
        })?;
        let decoder = png::Decoder::new(std::io::BufReader::new(file));
        let mut reader = decoder.read_info().map_err(|error| {
            Error::with_source(ErrorKind::Image, "invalid screenshot PNG", error)
        })?;
        let mut pixels = vec![0; reader.output_buffer_size().unwrap_or(0)];
        let info = reader.next_frame(&mut pixels).map_err(|error| {
            Error::with_source(ErrorKind::Image, "invalid screenshot PNG", error)
        })?;
        if info.color_type != png::ColorType::Rgba || info.bit_depth != png::BitDepth::Eight {
            return Err(Error::new(ErrorKind::Image, "not an 8-bit RGBA PNG"));
        }
        pixels.truncate(info.buffer_size());
        Ok(Screenshot {
            width: info.width,
            height: info.height,
            pixels,
        })
    }
}
