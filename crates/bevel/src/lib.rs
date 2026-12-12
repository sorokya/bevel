//! # bevel
//!
//! A cross-platform (desktop + WASM) GUI library for building apps that look and feel like
//! classic 2002-era Win32 applications, with Classic, XP and Vista themes.
//!
//! **Early development:** the API is incomplete and will change. See the
//! [repository](https://github.com/sorokya/bevel) for the design and progress.
//!
//! ```no_run
//! use bevel::{Application, Ui};
//!
//! struct Hello;
//!
//! impl Application for Hello {
//!     type Message = ();
//!
//!     fn init(ui: &mut Ui<()>) -> Self {
//!         ui.form().caption("Hello").size(300, 200);
//!         Hello
//!     }
//!
//!     fn update(&mut self, _message: (), _ui: &mut Ui<()>) {}
//! }
//!
//! fn main() -> Result<(), bevel::Error> {
//!     bevel::run::<Hello>()
//! }
//! ```

mod app;
mod color;
mod error;
mod frame;
mod geometry;
mod paint;
mod platform;
mod render;
mod text;
pub mod theme;
mod widget;
pub mod widgets;

pub use app::{Application, FormBuilder, FormId, Sender, Ui};
pub use color::Color;
pub use error::{Error, ErrorKind};
pub use geometry::{Point, Rect, Size};
pub use platform::run;
#[cfg(target_arch = "wasm32")]
pub use platform::run_in;
pub use text::Font;
pub use widget::{Anchors, Handle, Widget};
pub use widgets::{Button, Label};

/// Testing apps without a display: simulated input and snapshot tests.
#[cfg(not(target_arch = "wasm32"))]
pub mod testing {
    pub use crate::platform::headless::{Harness, Image};
}

/// The version of bevel this app was built with.
pub const VERSION: &str = env!("CARGO_PKG_VERSION");
