//! Feature-combination checks for the built-in theme data (M4 item 2/4/9).
//!
//! The compile checks are run by CI and by the commands in `docs/testing.md`:
//!
//! ```sh
//! cargo check -p bevel --no-default-features
//! cargo check -p bevel --no-default-features --features theme-xp
//! cargo check -p bevel --no-default-features --features theme-vista
//! cargo check -p bevel --all-features
//! ```
//!
//! The `not(any(feature = "theme-xp", feature = "theme-vista"))` test below only compiles in
//! a Classic-only build. Its presence is the proof that `Theme::try_xp`/`Theme::try_vista` and the
//! embedded data are absent: the build would not compile if a constructor or `include_theme!`
//! were unconditional.

#![cfg(not(target_arch = "wasm32"))]

use bevel::Theme;

#[cfg(feature = "theme-xp")]
#[test]
fn xp_theme_has_an_atlas_parts_and_all_three_schemes() {
    let theme = Theme::try_xp().expect("the embedded XP theme loads");
    assert_eq!(theme.name(), "XP Luna");
    assert_eq!(theme.schemes().count(), 4);
    assert_eq!(theme.default_scheme().name, "Luna Blue");
    assert!(theme.scheme("Luna Olive Green").is_some());
    assert!(theme.scheme("Luna Silver").is_some());
    assert!(theme.scheme("Luna Dark").is_some());
    // Luna Dark fills every atlas role and every extra text role itself.
    let roles = &theme.scheme("Luna Dark").unwrap().roles;
    assert_eq!(roles.len(), theme.role_names().count() + 13);
    assert!(theme.atlas().is_some());
    assert!(theme.parts().count() >= 50);
    assert!(theme.resolve("Window.Caption.Active").is_some());
    assert!(theme.resolve("Button.PushButton.Pressed").is_some());
    assert!(theme.resolve("Button.CheckBox.CheckedHot").is_some());
    assert!(theme.resolve("Edit.Field.Disabled").is_some());
    // Role names are declared and the scheme carries them.
    assert!(theme.role_index("caption").is_some());
    assert!(theme.default_scheme().roles.contains_key("caption_row_00"));
}

#[cfg(feature = "theme-xp")]
#[test]
#[ignore = "timing measurement, not a correctness check"]
fn time_xp_theme_load() {
    use std::time::{Duration, Instant};

    let mut best = Duration::MAX;
    for _ in 0..5 {
        let start = Instant::now();
        let theme = Theme::try_xp().expect("the embedded XP theme loads");
        best = best.min(start.elapsed());
        std::hint::black_box(theme);
    }
    println!("Theme::try_xp() load, best of 5: {best:?}");
}

#[cfg(not(any(feature = "theme-xp", feature = "theme-vista")))]
#[test]
fn classic_only_build_has_no_data_theme() {
    // The Classic theme has no atlas, roles or parts, so no XP bytes can be reached.
    let theme = Theme::classic();
    assert!(theme.atlas().is_none());
    assert_eq!(theme.parts().count(), 0);
    assert_eq!(theme.role_names().count(), 0);
    assert!(theme.resolve("Window.Caption.Active").is_none());
}

#[cfg(feature = "theme-vista")]
#[test]
fn vista_theme_has_aero_basic_aero_dark_and_the_vista_parts() {
    let theme = Theme::try_vista().expect("the embedded Vista theme loads");
    assert_eq!(theme.name(), "Vista Aero Basic");
    assert_eq!(theme.schemes().count(), 2);
    assert_eq!(theme.default_scheme().name, "Aero Basic");
    assert!(theme.scheme("Aero Basic").is_some());
    assert!(theme.scheme("Aero Dark").is_some());
    assert!(theme.atlas().is_some());
    assert!(theme.parts().count() >= 158);
    assert!(theme.resolve("Window.Caption.Active").is_some());
    assert!(theme.resolve("Window.CaptionFixed.Active").is_some());
    assert!(theme.resolve("Window.CloseButtonSingle.Normal").is_some());
    assert!(theme.resolve("Button.PushButton.Default").is_some());
    assert!(theme.resolve("Button.CheckBox.CheckedHot").is_some());
    assert!(theme.resolve("ScrollBar.ThumbVert.Normal").is_some());
    // The Vista metrics come from the measured Aero Basic frame and caption.
    assert_eq!(theme.metrics().caption_height, 28);
    assert_eq!(theme.metrics().border_width, 6); // Metrics::frame() adds 3 → 9 px
    assert_eq!(theme.metrics().caption_button_width, 28);
    assert_eq!(theme.metrics().scrollbar_size, 16);
    // Both schemes declare every role the art uses.
    assert!(theme.role_index("cap_grad_top").is_some());
    assert!(theme.default_scheme().roles.contains_key("cap_grad_top"));
    let dark = theme.scheme("Aero Dark").expect("Aero Dark");
    assert!(dark.roles.contains_key("cap_grad_top"));
    assert_eq!(dark.roles.len(), theme.role_names().count() + 14);
}

/// Every XP part name must have a Vista counterpart so the paint code never forks. A
/// deliberate fallback belongs in this allow-list, with a comment saying why.
#[cfg(all(feature = "theme-xp", feature = "theme-vista"))]
const VISTA_FALLBACKS: &[&str] = &[
    // XP's push buttons sit in a one-pixel outer glow (`button_halo`); Vista's do not, so
    // Vista has no counterpart and never asks for it (`button_halo: 0` there).
    "Button.PushButton.Halo",
];

#[cfg(all(feature = "theme-xp", feature = "theme-vista"))]
#[test]
fn every_xp_part_has_a_vista_counterpart() {
    let xp = Theme::try_xp().expect("the embedded XP theme loads");
    let vista = Theme::try_vista().expect("the embedded Vista theme loads");
    let mut missing = Vec::new();
    for part in xp.parts() {
        let name = part.name();
        if vista.resolve(name).is_none() {
            missing.push(name.to_owned());
        }
    }
    for name in &missing {
        assert!(
            VISTA_FALLBACKS.contains(&name.as_str()),
            "Vista has no counterpart for XP part {name:?} and it is not in VISTA_FALLBACKS"
        );
    }

    // Vista-only names: the fixed dialog's single close button (XP resolves it to its
    // CloseButton part, the fallback documented in `theme::data`), the icon/check gutter
    // line its menus draw (XP's menus have no gutter line and `paint_popup` skips the
    // part), the focused-field and open-button combo states measured on Vista, the
    // Details-row hot cell (XP has no Details hot-tracking) and the sorted-column header
    // highlight measured on Vista (`Header.Item.Sorted`; XP's sorted header stays normal).
    let xp_names: std::collections::BTreeSet<&str> = xp.parts().map(|part| part.name()).collect();
    let vista_only: Vec<&str> = vista
        .parts()
        .map(|part| part.name())
        .filter(|name| !xp_names.contains(name))
        .collect();
    let expected_vista_only = [
        "ComboBox.DropButton.Open",
        "ComboBox.Field.Focused",
        "Header.Item.Sorted",
        "ListView.Item.Hot",
        "Menu.Gutter.Normal",
        "Window.CloseButtonSingle.Normal",
        "Window.CloseButtonSingle.Hot",
        "Window.CloseButtonSingle.Pressed",
        "Window.CloseButtonSingle.Disabled",
        "Window.CloseButtonSingle.Inactive",
        "Button.PushButton.HotDefault",
    ];
    assert_eq!(
        vista_only.len(),
        expected_vista_only.len(),
        "{vista_only:?}"
    );
    for name in expected_vista_only {
        assert!(vista_only.contains(&name), "missing Vista-only part {name}");
    }
    for state in ["Normal", "Hot", "Pressed", "Disabled", "Inactive"] {
        let name = format!("Window.CloseButtonSingle.{state}");
        assert_eq!(vista.resolve(&name).unwrap().name(), name);
        assert_eq!(
            xp.resolve(&name).unwrap().name(),
            format!("Window.CloseButton.{state}")
        );
    }
    assert!(vista_only.contains(&"Menu.Gutter.Normal"));
}
