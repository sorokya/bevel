//! The counter example from DESIGN.md §3.1.
//!
//! Placeholder until M0 item 8; for now it only exercises the build, CI and size reporting.

fn main() {
    let message = format!("bevel {}", bevel::VERSION);

    #[cfg(not(target_arch = "wasm32"))]
    println!("{message}");

    #[cfg(target_arch = "wasm32")]
    web_sys::console::log_1(&message.into());
}
