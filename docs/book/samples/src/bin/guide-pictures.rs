//! Renders the README and guide pictures offscreen from the sample apps.

#[cfg(not(target_arch = "wasm32"))]
#[path = "../guide-pictures-impl/main.rs"]
mod desktop;

#[cfg(not(target_arch = "wasm32"))]
fn main() {
    desktop::run();
}

#[cfg(target_arch = "wasm32")]
fn main() {}
