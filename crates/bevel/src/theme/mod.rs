//! Themes and color schemes (DESIGN.md §7).
//!
//! [`classic`] draws the Windows 98/2000 look in code from system colors and metrics. A
//! [`Theme`] is the data-driven model for XP and Vista: a `theme.ron` manifest, one neutral
//! atlas, one role map and one or more schemes. Data themes are embedded with
//! [`include_theme!`](crate::include_theme) or loaded at runtime with [`Theme::load`].
//!
//! Classic remains the default. [`Theme::classic`] is a data-less theme whose missing parts
//! fall back to Classic drawing, so an app that never calls
//! [`Ui::set_theme`](crate::Ui::set_theme) behaves exactly as before.

pub mod classic;
#[cfg(not(target_arch = "wasm32"))]
pub(crate) mod coverage;
mod data;
mod include;
mod recolor;
mod roles;

pub use data::{FontRole, FontRoles, PartMargins, PartState, Theme, ThemeMetrics, ThemePart};

pub(crate) use classic::{Edge, Metrics, Scheme, draw_edge, frame_rect};

/// One built-in theme a chooser can offer, compiled in by the crate features.
#[derive(Debug, Clone, Copy)]
pub struct BuiltinTheme {
    name: &'static str,
    load: fn() -> Result<Theme, crate::Error>,
}

impl BuiltinTheme {
    /// The theme's short chooser name: `"Classic"`, `"XP"` or `"Vista"`.
    pub fn name(&self) -> &'static str {
        self.name
    }

    /// Decodes the theme's manifest, atlas and schemes. Its [`Theme::schemes`] are the
    /// schemes to offer for it.
    pub fn load(&self) -> Result<Theme, crate::Error> {
        (self.load)()
    }
}

fn load_classic() -> Result<Theme, crate::Error> {
    Ok(Theme::classic())
}

#[cfg(feature = "theme-xp")]
fn load_xp() -> Result<Theme, crate::Error> {
    Theme::try_xp()
}

#[cfg(feature = "theme-vista")]
fn load_vista() -> Result<Theme, crate::Error> {
    Theme::try_vista()
}

/// Every built-in theme enabled by the crate features, in chooser order: Classic, then XP
/// (with `theme-xp`), then Vista (with `theme-vista`). Each entry loads its
/// [`Theme`] and lists its schemes through [`Theme::schemes`].
pub fn builtin_themes() -> Vec<BuiltinTheme> {
    let themes = [
        BuiltinTheme {
            name: "Classic",
            load: load_classic,
        },
        #[cfg(feature = "theme-xp")]
        BuiltinTheme {
            name: "XP",
            load: load_xp,
        },
        #[cfg(feature = "theme-vista")]
        BuiltinTheme {
            name: "Vista",
            load: load_vista,
        },
    ];
    themes.to_vec()
}
