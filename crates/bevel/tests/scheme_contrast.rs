//! Contrast of every built-in scheme's text and selection colours.
//!
//! The ratios use the WCAG 2 relative-luminance formula. Dark schemes must meet the bar;
//! the light schemes that fail today with measured Windows values are named exceptions and
//! are left unchanged.

#![cfg(not(target_arch = "wasm32"))]

use bevel::{Color, Scheme, Theme};

/// Built-in light schemes whose measured Windows colours fall below the bar today.
const KNOWN_LIGHT_EXCEPTIONS: &[&str] = &[
    "Windows Standard",
    "Windows Classic",
    "Luna Blue",
    "Luna Olive Green",
    "Luna Silver",
    "Aero Basic",
];

fn channel(value: u8) -> f64 {
    let value = f64::from(value) / 255.0;
    if value <= 0.03928 {
        value / 12.92
    } else {
        ((value + 0.055) / 1.055).powf(2.4)
    }
}

fn luminance(color: Color) -> f64 {
    0.2126 * channel(color.r) + 0.7152 * channel(color.g) + 0.0722 * channel(color.b)
}

fn contrast(a: Color, b: Color) -> f64 {
    let la = luminance(a);
    let lb = luminance(b);
    (la.max(lb) + 0.05) / (la.min(lb) + 0.05)
}

fn builtin_schemes() -> Vec<(String, Scheme)> {
    let mut schemes = Vec::new();
    let mut push = |theme: Theme| {
        for scheme in theme.schemes() {
            schemes.push((theme.name().to_owned(), scheme.clone()));
        }
    };
    push(Theme::classic());
    #[cfg(feature = "theme-xp")]
    push(Theme::try_xp().expect("the embedded XP theme loads"));
    #[cfg(feature = "theme-vista")]
    push(Theme::try_vista().expect("the embedded Vista theme loads"));
    schemes
}

/// Every text/background pair and the minimum contrast ratio it needs.
fn checked_pairs(scheme: &Scheme) -> Vec<(&'static str, f64, f64)> {
    let pair = |label, fg: Color, bg: Color, minimum: f64| (label, contrast(fg, bg), minimum);
    vec![
        pair("window text", scheme.window_text, scheme.window, 4.5),
        pair("button text", scheme.button_text, scheme.button_face, 4.5),
        pair("menu text", scheme.menu_text, scheme.menu, 4.5),
        pair("info text", scheme.info_text, scheme.info_background, 4.5),
        pair(
            "caption text",
            scheme.caption_text,
            scheme.active_caption,
            4.5,
        ),
        pair(
            "caption gradient text",
            scheme.caption_text,
            scheme.gradient_active_caption,
            4.5,
        ),
        pair(
            "selection text",
            scheme.highlight_text,
            scheme.highlight,
            4.5,
        ),
        pair("link on window", scheme.link, scheme.window, 4.5),
        pair("link on button face", scheme.link, scheme.button_face, 4.5),
        pair(
            "error text on window",
            scheme.error_text,
            scheme.window,
            4.5,
        ),
        pair(
            "error text on button face",
            scheme.error_text,
            scheme.button_face,
            4.5,
        ),
        pair("gray text on window", scheme.gray_text, scheme.window, 3.0),
        pair(
            "gray text on button face",
            scheme.gray_text,
            scheme.button_face,
            3.0,
        ),
    ]
}

#[test]
fn built_in_schemes_meet_the_contrast_bar_or_are_known_light_exceptions() {
    for (theme, scheme) in builtin_schemes() {
        let failures: Vec<String> = checked_pairs(&scheme)
            .into_iter()
            .filter(|(_, ratio, minimum)| *ratio < *minimum)
            .map(|(label, ratio, minimum)| format!("{label}: {ratio:.2} < {minimum:.1}"))
            .collect();
        if failures.is_empty() {
            continue;
        }
        if scheme.is_dark() {
            panic!(
                "dark scheme {} ({theme}) fails contrast: {}",
                scheme.name,
                failures.join(", ")
            );
        }
        assert!(
            KNOWN_LIGHT_EXCEPTIONS.contains(&scheme.name.as_str()),
            "{} ({theme}) fails contrast and is not a listed exception: {}",
            scheme.name,
            failures.join(", ")
        );
    }
}

#[test]
fn dark_schemes_have_fitting_link_error_gray_and_info_colours() {
    for (_theme, scheme) in builtin_schemes() {
        if !scheme.is_dark() {
            continue;
        }
        assert!(
            scheme.link.b > scheme.link.r && scheme.link.b > scheme.link.g,
            "{} link should stay blue: {:?}",
            scheme.name,
            scheme.link
        );
        assert!(
            scheme.error_text.r > scheme.error_text.g && scheme.error_text.r > scheme.error_text.b,
            "{} error text should stay red: {:?}",
            scheme.name,
            scheme.error_text
        );
        assert!(
            luminance(scheme.info_background) < 0.5,
            "{} tooltip background must be dark",
            scheme.name
        );
        assert!(
            luminance(scheme.gray_text) > luminance(scheme.window),
            "{} gray text must be lighter than the window",
            scheme.name
        );
    }
}
#[test]
fn warning_text_is_readable_on_window_and_button_face() {
    for (theme, scheme) in builtin_schemes() {
        for (surface, background) in [
            ("window", scheme.window),
            ("button face", scheme.button_face),
        ] {
            let ratio = contrast(scheme.warning_text, background);
            assert!(
                ratio >= 4.5,
                "{} ({theme}) warning_text on {surface} is {ratio:.2}, needs 4.5",
                scheme.name
            );
        }
    }
}
