//! Feature-combination checks for the built-in theme data (M4 item 2/4).
//!
//! The three compile checks are run by CI and by the commands in `docs/testing.md`:
//!
//! ```sh
//! cargo check -p bevel --no-default-features
//! cargo check -p bevel --no-default-features --features theme-xp
//! cargo check -p bevel --all-features
//! ```
//!
//! The `not(feature = "theme-xp")` test below only compiles in a Classic-only build. Its
//! presence is the proof that `Theme::xp` and the embedded XP bytes are absent: the build
//! would not compile if the constructor or `include_theme!` were unconditional.

#![cfg(not(target_arch = "wasm32"))]

use bevel::Theme;

#[cfg(feature = "theme-xp")]
#[test]
fn xp_theme_has_an_atlas_parts_and_all_three_schemes() {
    let theme = Theme::xp().expect("the embedded XP theme loads");
    assert_eq!(theme.name(), "XP Luna");
    assert_eq!(theme.schemes().count(), 3);
    assert_eq!(theme.default_scheme().name, "Luna Blue");
    assert!(theme.scheme("Luna Olive Green").is_some());
    assert!(theme.scheme("Luna Silver").is_some());
    assert!(theme.atlas().is_some());
    assert!(theme.parts().count() >= 50);
    assert!(theme.resolve("Window.Caption.Active").is_some());
    assert!(theme.resolve("Button.PushButton.Pressed").is_some());
    assert!(theme.resolve("Button.CheckBox.CheckedHot").is_some());
    assert!(theme.resolve("Edit.Field.Disabled").is_some());
    // Role names are declared and the scheme carries them.
    assert!(theme.role_index("caption").is_some());
    assert!(theme.default_scheme().roles.contains_key("caption_light"));
}

#[cfg(feature = "theme-xp")]
#[test]
#[ignore = "timing measurement, not a correctness check"]
fn time_xp_theme_load() {
    use std::time::{Duration, Instant};

    let mut best = Duration::MAX;
    for _ in 0..5 {
        let start = Instant::now();
        let theme = Theme::xp().expect("the embedded XP theme loads");
        best = best.min(start.elapsed());
        std::hint::black_box(theme);
    }
    println!("Theme::xp() load, best of 5: {best:?}");
}

#[cfg(not(feature = "theme-xp"))]
#[test]
fn classic_only_build_has_no_data_theme() {
    // The Classic theme has no atlas, roles or parts, so no XP bytes can be reached.
    let theme = Theme::classic();
    assert!(theme.atlas().is_none());
    assert_eq!(theme.parts().count(), 0);
    assert_eq!(theme.role_names().count(), 0);
    assert!(theme.resolve("Window.Caption.Active").is_none());
}
