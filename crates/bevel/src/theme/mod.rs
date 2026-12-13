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
