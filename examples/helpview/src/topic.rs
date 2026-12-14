//! The help viewer's rich-text model, re-exported from the shared copy.
//!
//! The parser and layout live in `examples/shared/topic.rs` so the workbench's topic tabs
//! reuse them. This module only resolves a link id against the viewer's topic table.

#[path = "../../shared/topic.rs"]
mod shared;

pub use shared::*;

use crate::content::TOPICS;

/// Parses a topic body written in the markup described in [`crate::content`].
pub fn parse(body: &str) -> Doc {
    shared::parse_with(body, resolve)
}

/// Link ids come from the static content table, so returning the table's own `'static` id
/// keeps `Style` plain data (it is `Copy` and lives in the cached layout).
fn resolve(id: &str) -> &'static str {
    for topic in TOPICS {
        if topic.id == id {
            return topic.id;
        }
    }
    // An unknown id still needs a `'static` name; link to the first topic rather than panic.
    TOPICS.first().map_or("", |topic| topic.id)
}
