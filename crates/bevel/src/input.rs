//! Keyboard input (DESIGN.md §10): bevel's own key types, so winit stays out of the public API
//! and tests can simulate keys.

/// A key, as the keyboard layout names it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Key {
    /// A key that produces a character, lowercase and without modifiers applied (Shift+A is
    /// `Char('a')` with `shift`).
    Char(char),
    /// The Tab key.
    Tab,
    /// The Enter or Return key.
    Enter,
    /// The Escape key.
    Escape,
    /// The space bar.
    Space,
    /// The Backspace key.
    Backspace,
    /// The Delete key.
    Delete,
    /// The Insert key.
    Insert,
    /// The left arrow key.
    Left,
    /// The right arrow key.
    Right,
    /// The up arrow key.
    Up,
    /// The down arrow key.
    Down,
    /// The Home key.
    Home,
    /// The End key.
    End,
    /// The Page Up key.
    PageUp,
    /// The Page Down key.
    PageDown,
    /// The Shift key itself.
    Shift,
    /// The Ctrl key itself.
    Control,
    /// The Alt key itself.
    Alt,
    /// The Windows, Command or Super key.
    Super,
    /// The context-menu key (Win32's `VK_APPS`).
    ContextMenu,
    /// Caps Lock (`VK_CAPITAL`). Pressing it toggles the lock.
    CapsLock,
    /// Num Lock (`VK_NUMLOCK`). Pressing it toggles the lock.
    NumLock,
    /// Scroll Lock (`VK_SCROLL`). Pressing it toggles the lock.
    ScrollLock,
    /// F1 to F24.
    F(u8),
    /// Any other key.
    Other,
}

/// Modifier keys held during an event.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub struct Modifiers {
    /// Whether Shift was held.
    pub shift: bool,
    /// Whether Ctrl was held.
    pub ctrl: bool,
    /// Whether Alt was held.
    pub alt: bool,
    /// The Windows, Command or Super key.
    pub logo: bool,
}

impl Modifiers {
    /// No modifier held.
    pub const NONE: Modifiers = Modifiers {
        shift: false,
        ctrl: false,
        alt: false,
        logo: false,
    };
    /// Shift held.
    pub const SHIFT: Modifiers = Modifiers {
        shift: true,
        ..Modifiers::NONE
    };
    /// Ctrl held.
    pub const CTRL: Modifiers = Modifiers {
        ctrl: true,
        ..Modifiers::NONE
    };
    /// Alt held.
    pub const ALT: Modifiers = Modifiers {
        alt: true,
        ..Modifiers::NONE
    };

    /// The platform's command modifier alone: Command on macOS, Ctrl elsewhere.
    pub fn command_modifier() -> Self {
        if crate::is_macos() {
            Modifiers {
                shift: false,
                ctrl: false,
                alt: false,
                logo: true,
            }
        } else {
            Modifiers::CTRL
        }
    }

    /// The modifier for editing shortcuts: Command on macOS, Ctrl elsewhere.
    pub fn command(&self) -> bool {
        if crate::is_macos() {
            self.logo
        } else {
            self.ctrl
        }
    }

    /// The modifier that moves by words: Option on macOS, Ctrl elsewhere.
    pub(crate) fn word(&self) -> bool {
        if crate::is_macos() {
            self.alt
        } else {
            self.ctrl
        }
    }

    /// Whether a drag copies: Command elsewhere; on macOS Option as well, the Mac habit.
    pub(crate) fn drag_copy(&self) -> bool {
        self.command() || (crate::is_macos() && self.alt)
    }
}

/// How a lock key's state is known.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub enum LockKeyState {
    /// Nothing has reported this lock since the app started, and it has not been pressed.
    #[default]
    Unknown,
    /// The app started with the lock off and has tracked its toggles since. The value is
    /// bevel's best guess: the platform never reports the lock itself.
    Inferred,
    /// The platform reported the lock's state directly (the browser's
    /// `KeyboardEvent.getModifierState`).
    Known,
}

/// Caps Lock, Num Lock and Scroll Lock (`GetKeyboardState`'s `VK_CAPITAL`, `VK_NUMLOCK` and
/// `VK_SCROLL` bits), with how well each one is known.
///
/// Windows and macOS do not expose their lock state to winit, so there bevel tracks presses of
/// the lock keys from startup and reports [`LockKeyState::Inferred`] (off until the first
/// press). The browser reports all three through `getModifierState` and gives
/// [`LockKeyState::Known`]. A lock the platform has no key for (Num Lock and Scroll Lock on
/// macOS) stays [`LockKeyState::Unknown`].
///
/// # Examples
///
/// ```rust
/// use bevel::{LockKeyState, LockKeys};
///
/// let mut locks = LockKeys::default();
/// assert!(!locks.any());
/// assert_eq!(locks.caps_state, LockKeyState::Unknown);
///
/// locks.caps = true;
/// assert!(locks.any());
/// ```
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub struct LockKeys {
    /// Caps Lock is on.
    pub caps: bool,
    /// Num Lock is on.
    pub num: bool,
    /// Scroll Lock is on.
    pub scroll: bool,
    /// How well [`caps`](Self::caps) is known.
    pub caps_state: LockKeyState,
    /// How well [`num`](Self::num) is known.
    pub num_state: LockKeyState,
    /// How well [`scroll`](Self::scroll) is known.
    pub scroll_state: LockKeyState,
}

impl LockKeys {
    /// Whether any lock is known to be on.
    pub fn any(self) -> bool {
        self.caps || self.num || self.scroll
    }

    /// Toggles the lock a lock-key press changes, marking it inferred. Returns whether the
    /// value changed.
    pub(crate) fn toggle(&mut self, key: Key) -> bool {
        let (value, state) = match key {
            Key::CapsLock => (&mut self.caps, &mut self.caps_state),
            Key::NumLock => (&mut self.num, &mut self.num_state),
            Key::ScrollLock => (&mut self.scroll, &mut self.scroll_state),
            _ => return false,
        };
        *value = !*value;
        if *state == LockKeyState::Unknown {
            *state = LockKeyState::Inferred;
        }
        true
    }

    /// Replaces the values the browser reports exactly, keeping keys it never mentions.
    #[cfg_attr(not(target_arch = "wasm32"), allow(dead_code))]
    pub(crate) fn report(&mut self, caps: bool, num: bool, scroll: bool) {
        self.caps = caps;
        self.caps_state = LockKeyState::Known;
        self.num = num;
        self.num_state = LockKeyState::Known;
        self.scroll = scroll;
        self.scroll_state = LockKeyState::Known;
    }
}

/// A mouse button.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub enum MouseButton {
    /// The primary (left) button.
    #[default]
    Left,
    /// The secondary (right) button.
    Right,
    /// The middle button or wheel click.
    Middle,
    /// The first side button, usually mapped to Back.
    Back,
    /// The second side button, usually mapped to Forward.
    Forward,
}

/// The mouse buttons held down.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub struct MouseButtons {
    /// Whether the left button is held.
    pub left: bool,
    /// Whether the right button is held.
    pub right: bool,
    /// Whether the middle button is held.
    pub middle: bool,
    /// Whether the Back side button is held.
    pub back: bool,
    /// Whether the Forward side button is held.
    pub forward: bool,
}

impl MouseButtons {
    /// Whether `button` is held.
    pub fn contains(self, button: MouseButton) -> bool {
        match button {
            MouseButton::Left => self.left,
            MouseButton::Right => self.right,
            MouseButton::Middle => self.middle,
            MouseButton::Back => self.back,
            MouseButton::Forward => self.forward,
        }
    }

    pub(crate) fn set(&mut self, button: MouseButton, down: bool) {
        match button {
            MouseButton::Left => self.left = down,
            MouseButton::Right => self.right = down,
            MouseButton::Middle => self.middle = down,
            MouseButton::Back => self.back = down,
            MouseButton::Forward => self.forward = down,
        }
    }

    /// Whether no button is held.
    pub fn is_empty(self) -> bool {
        !(self.left || self.right || self.middle || self.back || self.forward)
    }
}

/// What produced a smooth scroll event: a physical wheel with fine detents, fingers on a
/// touchpad, or the system continuing a touchpad scroll with momentum. Platforms that do not
/// report it use [`ScrollSource::Unknown`].
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub enum ScrollSource {
    /// The platform did not say (X11, Windows, the browser and older Wayland paths).
    #[default]
    Unknown,
    /// A physical wheel, including a high-resolution wheel sending smooth deltas.
    Wheel,
    /// Fingers moving on a touchpad.
    Touchpad,
    /// System momentum after the fingers left a touchpad.
    Momentum,
}

impl ScrollSource {
    pub(crate) fn from_winit(source: winit::event::ScrollSource) -> Self {
        match source {
            winit::event::ScrollSource::Wheel => Self::Wheel,
            winit::event::ScrollSource::Finger => Self::Touchpad,
            winit::event::ScrollSource::Momentum => Self::Momentum,
            _ => Self::Unknown,
        }
    }
}

/// The phase of a continuous gesture such as a touchpad pinch.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum GesturePhase {
    /// The gesture began.
    Started,
    /// The gesture changed (a pinch or pan update).
    Moved,
    /// The gesture ended normally.
    Ended,
    /// The gesture was cancelled.
    Cancelled,
}

impl GesturePhase {
    pub(crate) fn from_winit(phase: winit::event::TouchPhase) -> Self {
        match phase {
            winit::event::TouchPhase::Started => Self::Started,
            winit::event::TouchPhase::Moved => Self::Moved,
            winit::event::TouchPhase::Ended => Self::Ended,
            winit::event::TouchPhase::Cancelled => Self::Cancelled,
        }
    }
}

/// What happened to the mouse over a [`Canvas`](crate::Canvas) or
/// [`Viewport`](crate::Viewport).
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum MouseKind {
    /// A button went down (VCL `OnMouseDown`). The widget keeps getting the mouse's moves,
    /// even outside it, until every button is up again.
    Down(MouseButton),
    /// A button went up (`OnMouseUp`).
    Up(MouseButton),
    /// The mouse moved over the widget, or anywhere while a button is held (`OnMouseMove`).
    Move,
    /// The mouse came over the widget (`OnMouseEnter`).
    Enter,
    /// The mouse left the widget (`OnMouseLeave`).
    Leave,
    /// A notched wheel turned by this many lines: positive away from the user
    /// (`OnMouseWheel`).
    Wheel(i32),
    /// The horizontal wheel (a tilt wheel or a touchpad's sideways swipe; Shift and the
    /// wheel on macOS) turned by this many columns: positive to the right
    /// (`WM_MOUSEHWHEEL`).
    HorizontalWheel(i32),
    /// A smooth scroll delta in logical pixels from a touchpad or high-resolution device:
    /// positive `x` to the right and positive `y` away from the user (up). Unlike
    /// [`Wheel`](Self::Wheel), the values are fractional and are delivered for every event
    /// instead of accumulating into whole lines, so a map editor can zoom or pan smoothly.
    WheelPixels {
        /// Horizontal delta in logical pixels, positive to the right.
        x: f64,
        /// Vertical delta in logical pixels, positive away from the user (up).
        y: f64,
        /// What produced the smooth scroll, when the platform knows.
        source: ScrollSource,
    },
    /// A touchpad pinch gesture (Wayland and macOS).
    Zoom {
        /// The change in scale; positive zooms in.
        delta: f64,
        /// The gesture's start, updates or end.
        phase: GesturePhase,
    },
}

/// Mouse input on a [`Canvas`](crate::Canvas) or [`Viewport`](crate::Viewport), in the
/// widget's logical pixels from its top-left corner.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MouseEvent {
    /// What happened.
    pub kind: MouseKind,
    /// The pointer's position relative to the widget's top-left corner.
    pub position: crate::geometry::Point,
    /// The buttons held after the event.
    pub buttons: MouseButtons,
    /// The modifier keys held.
    pub modifiers: Modifiers,
    /// For `Down`: 1 for a single click, 2 for a double click, 3 for a triple click.
    pub clicks: u8,
}

/// A key going down or up.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KeyEvent {
    /// The key involved.
    pub key: Key,
    /// The modifier keys held.
    pub modifiers: Modifiers,
    /// Whether the key went down (`true`) or up.
    pub pressed: bool,
    /// Whether this is an auto-repeat while the key is held.
    pub repeat: bool,
    /// The text the key types, if it types any with these modifiers.
    pub text: Option<String>,
}

impl KeyEvent {
    /// A synthetic key press, as the test harness sends it.
    pub fn press(key: Key, modifiers: Modifiers) -> Self {
        let text = match key {
            Key::Char(c) if !modifiers.ctrl && !modifiers.alt && !modifiers.logo => {
                let c = if modifiers.shift {
                    c.to_uppercase().next().unwrap_or(c)
                } else {
                    c
                };
                Some(c.to_string())
            }
            Key::Space if !modifiers.ctrl && !modifiers.alt && !modifiers.logo => {
                Some(" ".to_owned())
            }
            _ => None,
        };
        Self {
            key,
            modifiers,
            pressed: true,
            repeat: false,
            text,
        }
    }

    /// The key-up event that releases the key this event pressed.
    pub fn release(&self) -> Self {
        Self {
            pressed: false,
            text: None,
            ..self.clone()
        }
    }
}

/// Whether typed text should be inserted: not while a shortcut modifier is held. Ctrl+Alt is
/// AltGr on Windows, and Option types characters on macOS.
pub(crate) fn types_text(modifiers: Modifiers) -> bool {
    if modifiers.logo {
        return false;
    }
    match (modifiers.ctrl, modifiers.alt) {
        (false, false) | (true, true) => true,
        (true, false) => false,
        (false, true) => crate::is_macos(),
    }
}

/// Whether `text` is something to insert rather than a control character.
pub(crate) fn is_printable(text: &str) -> bool {
    !text.is_empty() && !text.chars().any(char::is_control)
}

pub(crate) fn from_winit_modifiers(state: winit::keyboard::ModifiersState) -> Modifiers {
    Modifiers {
        shift: state.shift_key(),
        ctrl: state.control_key(),
        alt: state.alt_key(),
        logo: state.meta_key(),
    }
}

pub(crate) fn from_winit_key(event: &winit::event::KeyEvent, modifiers: Modifiers) -> KeyEvent {
    use winit::keyboard::{Key as WKey, NamedKey};

    let key = match &event.key_without_modifiers {
        WKey::Named(named) => match named {
            NamedKey::Tab => Key::Tab,
            NamedKey::Enter => Key::Enter,
            NamedKey::Escape => Key::Escape,
            NamedKey::Backspace => Key::Backspace,
            NamedKey::Delete => Key::Delete,
            NamedKey::Insert => Key::Insert,
            NamedKey::ArrowLeft => Key::Left,
            NamedKey::ArrowRight => Key::Right,
            NamedKey::ArrowUp => Key::Up,
            NamedKey::ArrowDown => Key::Down,
            NamedKey::Home => Key::Home,
            NamedKey::End => Key::End,
            NamedKey::PageUp => Key::PageUp,
            NamedKey::PageDown => Key::PageDown,
            NamedKey::Shift => Key::Shift,
            NamedKey::Control => Key::Control,
            NamedKey::Alt | NamedKey::AltGraph => Key::Alt,
            NamedKey::Meta => Key::Super,
            NamedKey::ContextMenu => Key::ContextMenu,
            NamedKey::CapsLock => Key::CapsLock,
            NamedKey::NumLock => Key::NumLock,
            NamedKey::ScrollLock => Key::ScrollLock,
            NamedKey::F1 => Key::F(1),
            NamedKey::F2 => Key::F(2),
            NamedKey::F3 => Key::F(3),
            NamedKey::F4 => Key::F(4),
            NamedKey::F5 => Key::F(5),
            NamedKey::F6 => Key::F(6),
            NamedKey::F7 => Key::F(7),
            NamedKey::F8 => Key::F(8),
            NamedKey::F9 => Key::F(9),
            NamedKey::F10 => Key::F(10),
            NamedKey::F11 => Key::F(11),
            NamedKey::F12 => Key::F(12),
            _ => Key::Other,
        },
        WKey::Character(text) => {
            let mut chars = text.chars();
            match (chars.next(), chars.next()) {
                // The web reports Space as a character.
                (Some(' '), None) => Key::Space,
                (Some(c), None) => Key::Char(c.to_lowercase().next().unwrap_or(c)),
                _ => Key::Other,
            }
        }
        _ => Key::Other,
    };
    let text = event
        .text
        .as_ref()
        .map(|text| text.to_string())
        .filter(|text| is_printable(text));
    KeyEvent {
        key,
        modifiers,
        pressed: event.state.is_pressed(),
        repeat: event.repeat,
        text,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shortcuts_dont_type() {
        assert!(types_text(Modifiers::NONE));
        assert!(types_text(Modifiers::SHIFT));
        assert!(!types_text(Modifiers::CTRL));
        // AltGr on Windows.
        assert!(types_text(Modifiers {
            ctrl: true,
            alt: true,
            ..Modifiers::NONE
        }));
        assert_eq!(types_text(Modifiers::ALT), crate::is_macos());
    }

    #[test]
    fn synthetic_presses_type_shifted_letters() {
        let event = KeyEvent::press(Key::Char('a'), Modifiers::SHIFT);
        assert_eq!(event.text.as_deref(), Some("A"));
        assert_eq!(KeyEvent::press(Key::Char('a'), Modifiers::CTRL).text, None);
        assert_eq!(KeyEvent::press(Key::Tab, Modifiers::NONE).text, None);
    }

    #[test]
    fn control_characters_are_not_text() {
        assert!(is_printable("a"));
        assert!(!is_printable("\r"));
        assert!(!is_printable("\u{8}"));
        assert!(!is_printable(""));
    }
}
