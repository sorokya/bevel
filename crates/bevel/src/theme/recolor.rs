//! CPU recoloring of the neutral theme atlas (DESIGN.md §7.3).
//!
//! The neutral `atlas.png` is a gray "shade" image: its RGB channels carry the luminance of
//! the art and its alpha channel carries coverage. `atlas.roles.png` says, per atlas pixel,
//! which two scheme roles to blend and how far: `R` and `G` are one-based role indices (`0`
//! means "no role") and `B` is the blend from the first role (0) to the second (255).
//!
//! # The math
//!
//! For an atlas pixel with neutral channels `(r, g, b)` and alpha `a`:
//!
//! 1. **Luminance** is integer Rec.601 luma:
//!    `l = (77*r + 150*g + 29*b) >> 8`. The weights sum to 256, so a neutral pixel with
//!    `r == g == b == v` yields exactly `v`; `atlas-gen` writes that neutral value into all
//!    three channels. Reading all three rather than one channel keeps a hand-authored atlas
//!    that is not perfectly gray sensible.
//! 2. **Role color** is the palette color at the role-map index. With one role index present
//!    that role answers; with both, `c = (a*(255-t) + b*t + 127) / 255` where `t` is the
//!    role-map blue byte and `a`/`b` are the first/second role's channels. With neither role
//!    the pixel keeps its neutral RGB and alpha unchanged (the `0/0` case in the Decisions
//!    table).
//! 3. **Shading** multiplies the role color by the luminance:
//!    `out = (c*l + 127) / 255`, per channel. The multiply happens on the **sRGB-encoded**
//!    channel values, not in linear light. The atlas shade stops were authored and measured
//!    from XP's 8-bit screenshots, which are encoded sRGB; multiplying in linear light would
//!    visibly lighten every ramp. Fidelity to the reference screenshots matters more than
//!    physical correctness here, so the encoded multiply is deliberate.
//!
//! Every step rounds half up in `u32`. Blending and shading are two rounded 8-bit steps in
//! the order the Decisions table states (`lerp` first, then the luminance multiply); the
//! combined result is within one unit of a single unrounded computation. The neutral atlas
//! alpha is copied unchanged, so transparent and partially transparent pixels keep exactly
//! their coverage.

use crate::{color::Color, image::Image, theme::roles::RoleMap};

/// How many recolored atlases a theme's most-recently-used cache keeps.
///
/// Live scheme editing (the appearance editor) can produce arbitrarily many palettes. Four
/// keeps switching between the recently previewed looks free while bounding memory at four
/// RGBA copies of the atlas (16 MiB for a 1024×1024 atlas). An evicted palette recolors again.
pub(crate) const CACHE_CAPACITY: usize = 4;

/// Recolors a neutral atlas with `palette`, the resolved scheme colors in role-index order
/// (palette[0] is role index 1).
///
/// `palette` must have one entry per role in the theme; role-map indices are validated when
/// the theme loads. The atlas and role map must have the same dimensions.
pub(crate) fn recolor(atlas: &Image, role_map: &RoleMap, palette: &[Color]) -> Image {
    assert_eq!(
        (atlas.width(), atlas.height()),
        (role_map.width(), role_map.height()),
        "the role map must match the atlas"
    );
    let (width, height) = (atlas.width(), atlas.height());
    let mut rgba = Vec::with_capacity(atlas.rgba().len());
    for y in 0..height {
        for x in 0..width {
            let at = ((y * width + x) * 4) as usize;
            let neutral = &atlas.rgba()[at..at + 4];
            let role = role_map.pixel(x, y);
            let first = role
                .first
                .and_then(|index| palette.get(index as usize - 1))
                .copied();
            let second = role
                .second
                .and_then(|index| palette.get(index as usize - 1))
                .copied();
            let (r, g, b) = match (first, second) {
                (None, None) => {
                    // No role: the neutral art is final.
                    rgba.extend_from_slice(&neutral[..4]);
                    continue;
                }
                (Some(color), None) => (color.r, color.g, color.b),
                (None, Some(color)) => (color.r, color.g, color.b),
                (Some(a), Some(b)) => (
                    lerp(a.r, b.r, role.blend),
                    lerp(a.g, b.g, role.blend),
                    lerp(a.b, b.b, role.blend),
                ),
            };
            let luminance = luminance(neutral[0], neutral[1], neutral[2]);
            rgba.extend_from_slice(&[
                shade(r, luminance),
                shade(g, luminance),
                shade(b, luminance),
                neutral[3],
            ]);
        }
    }
    Image::from_rgba(width, height, rgba).expect("the recolored atlas matches the neutral atlas")
}

/// Integer Rec.601 luma; the weights sum to 256 so neutral pixels are unchanged.
fn luminance(r: u8, g: u8, b: u8) -> u8 {
    ((77 * u32::from(r) + 150 * u32::from(g) + 29 * u32::from(b)) >> 8) as u8
}

/// Rounds `a + (b - a) * t / 255` to the nearest integer channel. `t == 0`/`255` return the
/// end points exactly.
fn lerp(a: u8, b: u8, t: u8) -> u8 {
    let t = u32::from(t);
    ((u32::from(a) * (255 - t) + u32::from(b) * t + 127) / 255) as u8
}

/// Multiplies an sRGB-encoded channel by a 0–255 luminance, rounding half up.
fn shade(channel: u8, luminance: u8) -> u8 {
    ((u32::from(channel) * u32::from(luminance) + 127) / 255) as u8
}

#[cfg(all(test, not(target_arch = "wasm32"), bevel_repo_tests))]
mod tests {
    use std::time::Instant;

    use super::*;
    use crate::{
        app::{Application, Ui},
        testing::Harness,
        theme::{Theme, classic::Scheme},
    };

    fn image(width: u32, height: u32, pixels: &[[u8; 4]]) -> Image {
        Image::from_rgba(width, height, pixels.iter().flatten().copied().collect()).unwrap()
    }

    fn role_map(width: u32, height: u32, pixels: &[[u8; 4]]) -> RoleMap {
        RoleMap::from_image(image(width, height, pixels))
    }

    /// The same rounding the implementation uses, written out for the test predictions.
    fn shaded(channel: u8, luminance: u8) -> u8 {
        ((u32::from(channel) * u32::from(luminance) + 127) / 255) as u8
    }

    #[test]
    fn pixels_without_roles_keep_their_neutral_color() {
        let atlas = image(
            2,
            2,
            &[
                [64, 64, 64, 255],
                [128, 128, 128, 17],
                [200, 200, 200, 0],
                [9, 9, 9, 3],
            ],
        );
        let roles = role_map(
            2,
            2,
            &[
                [0, 0, 0, 255],
                [0, 0, 255, 255],
                [0, 0, 128, 255],
                [0, 0, 1, 255],
            ],
        );
        let out = recolor(&atlas, &roles, &[Color::rgb(0xff0000)]);
        assert_eq!(out.rgba(), atlas.rgba());
    }

    #[test]
    fn alpha_is_preserved_exactly() {
        let atlas = image(2, 1, &[[100, 100, 100, 0], [200, 200, 200, 128]]);
        let roles = role_map(2, 1, &[[1, 0, 0, 0], [1, 0, 255, 0]]);
        let out = recolor(&atlas, &roles, &[Color::rgb(0x336699)]);
        assert_eq!(out.pixel(0, 0).a, 0);
        assert_eq!(out.pixel(1, 0).a, 128);
        // The color is still computed; only coverage decides what is visible.
        assert_eq!(out.pixel(1, 0), Color::new(40, 80, 120, 128));
    }

    #[test]
    fn blend_end_points_are_the_two_role_colors() {
        let atlas = image(2, 1, &[[255, 255, 255, 255], [64, 64, 64, 255]]);
        let roles = role_map(2, 1, &[[1, 2, 0, 0], [1, 2, 255, 0]]);
        let palette = [Color::rgb(0x102030), Color::rgb(0xf0e0d0)];
        let out = recolor(&atlas, &roles, &palette);
        // 255 gives the first role unchanged, 0 would give the second; and vice versa.
        assert_eq!(out.pixel(0, 0), Color::new(0x10, 0x20, 0x30, 255));
        assert_eq!(
            out.pixel(1, 0),
            Color::new(shaded(0xf0, 64), shaded(0xe0, 64), shaded(0xd0, 64), 255)
        );
    }

    #[test]
    fn the_two_roles_may_be_equal() {
        let atlas = image(2, 1, &[[255, 255, 255, 255], [100, 100, 100, 255]]);
        let roles = role_map(2, 1, &[[1, 2, 0, 0], [1, 2, 200, 0]]);
        let palette = [Color::rgb(0x123456), Color::rgb(0x123456)];
        let out = recolor(&atlas, &roles, &palette);
        assert_eq!(out.pixel(0, 0), Color::rgb(0x123456));
        assert_eq!(
            out.pixel(1, 0),
            Color::new(shaded(0x12, 100), shaded(0x34, 100), shaded(0x56, 100), 255)
        );
    }

    #[test]
    fn a_single_role_ignores_the_blend_byte() {
        let atlas = image(2, 1, &[[255, 255, 255, 255], [255, 255, 255, 255]]);
        let roles = role_map(2, 1, &[[1, 0, 0, 0], [0, 2, 255, 0]]);
        let palette = [Color::rgb(0x112233), Color::rgb(0x445566)];
        let out = recolor(&atlas, &roles, &palette);
        assert_eq!(out.pixel(0, 0), Color::rgb(0x112233));
        assert_eq!(out.pixel(1, 0), Color::rgb(0x445566));
    }

    #[test]
    fn luminance_is_the_neutral_shade() {
        // Rec.601 with weights summing to 256 leaves a gray pixel exactly as it was.
        for value in 0..=255u8 {
            assert_eq!(luminance(value, value, value), value);
        }
        // And a non-gray pixel is a luma, never a per-channel maximum.
        assert_eq!(luminance(255, 0, 0), 76);
        assert_eq!(luminance(0, 255, 0), 149);
    }

    // --- The theme-level palette, caching and fallback -------------------------------

    const ATLAS: &[u8] = include_bytes!("../../tests/fixtures/tiny/atlas.png");
    const ROLES: &[u8] = include_bytes!("../../tests/fixtures/tiny/atlas.roles.png");

    fn manifest(default_scheme: &str, schemes: &[&str]) -> String {
        let list = schemes
            .iter()
            .map(|name| format!("{name:?}"))
            .collect::<Vec<_>>()
            .join(", ");
        format!(
            r##"ThemeManifest(
                name: "Colors",
                default_scheme: "{default_scheme}",
                roles: ["caption", "face"],
                metrics: ThemeMetrics(
                    border_width: 1,
                    caption_height: 18,
                    caption_button_width: 16,
                    scrollbar_size: 16,
                    menu_height: 18,
                    toolbar_height: 22,
                    status_height: 20,
                    tab_height: 20,
                    row_height: 17,
                ),
                fonts: FontRoles(
                    ui: FontRole(family: "MS Sans Serif", point_size: 8, bold: false),
                    menu: FontRole(family: "MS Sans Serif", point_size: 8, bold: false),
                    caption: FontRole(family: "MS Sans Serif", point_size: 8, bold: true),
                ),
                parts: {{
                    "Button.PushButton.Normal": (
                        rect: (x: 0, y: 0, width: 2, height: 2),
                    ),
                }},
                schemes: [{list}],
            )"##
        )
    }

    fn scheme(name: &str, caption: Option<u32>, face: Option<u32>) -> String {
        let mut scheme = Scheme::windows_standard();
        scheme.name = name.to_owned();
        scheme.roles.clear();
        if let Some(color) = caption {
            scheme.roles.insert("caption".to_owned(), Color::rgb(color));
        }
        if let Some(color) = face {
            scheme.roles.insert("face".to_owned(), Color::rgb(color));
        }
        scheme.to_ron()
    }

    fn theme(default: &str, schemes: &[(&str, String)]) -> Theme {
        let names: Vec<&str> = schemes.iter().map(|(name, _)| *name).collect();
        let sources: Vec<(&str, &str)> = schemes
            .iter()
            .map(|(name, text)| (*name, text.as_str()))
            .collect();
        Theme::from_bytes(&manifest(default, &names), ATLAS, ROLES, &sources).unwrap()
    }

    fn three_schemes() -> Theme {
        theme(
            "Blue",
            &[
                ("Blue", scheme("Blue", Some(0x000080), Some(0xc0c0c0))),
                ("Olive", scheme("Olive", Some(0x808000), Some(0xece9d8))),
                ("Silver", scheme("Silver", Some(0xc0c0c0), Some(0xffffff))),
            ],
        )
    }

    #[test]
    fn blue_olive_and_silver_recolor_to_distinct_exact_pixels() {
        // Pixel (0, 0) of the tiny fixture: role 1 → role 2 at blend 128, luminance 64.
        let mut theme = three_schemes();
        let mut colors = Vec::new();
        for name in ["Blue", "Olive", "Silver"] {
            let scheme = theme.scheme(name).unwrap().clone();
            let out = theme.recolored_atlas(&scheme).unwrap().clone();
            colors.push(out.pixel(0, 0));
        }
        assert_eq!(
            colors,
            [
                Color::new(24, 24, 40, 255),
                Color::new(46, 45, 27, 255),
                Color::new(56, 56, 56, 255),
            ]
        );
        assert_ne!(colors[0], colors[1]);
        assert_ne!(colors[1], colors[2]);
        assert_ne!(colors[0], colors[2]);
    }

    #[test]
    fn identical_palettes_are_cached() {
        let mut theme = three_schemes();
        let blue = theme.scheme("Blue").unwrap().clone();
        let olive = theme.scheme("Olive").unwrap().clone();

        let first = theme.recolored_atlas(&blue).unwrap().clone();
        assert_eq!(theme.recolor_count(), 1);
        let again = theme.recolored_atlas(&blue).unwrap().clone();
        assert_eq!(theme.recolor_count(), 1);
        // Cloning a cached `Image` shares one pixel buffer.
        assert_eq!(first, again);

        theme.recolored_atlas(&olive).unwrap();
        assert_eq!(theme.recolor_count(), 2);
        // Switching back to Blue resolves to the same palette and is a cache hit.
        theme.recolored_atlas(&blue).unwrap();
        assert_eq!(theme.recolor_count(), 2);
    }

    #[test]
    fn editing_a_role_color_under_the_same_scheme_name_recolors() {
        let mut theme = three_schemes();
        let blue = theme.scheme("Blue").unwrap().clone();
        let first = theme.recolored_atlas(&blue).unwrap().clone();
        assert_eq!(theme.recolor_count(), 1);

        // The appearance editor keeps the scheme name and changes one role color. The cache
        // is keyed by the resolved palette, so this must not return the stale atlas.
        let mut edited = blue.clone();
        edited
            .roles
            .insert("caption".to_owned(), Color::rgb(0x800000));
        let second = theme.recolored_atlas(&edited).unwrap().clone();
        assert_eq!(theme.recolor_count(), 2);
        // Caption #800000 to face #c0c0c0 at blend 128, luminance 64.
        assert_eq!(second.pixel(0, 0), Color::new(40, 24, 24, 255));
        assert_ne!(first.pixel(0, 0), second.pixel(0, 0));

        // Changing the color back is a cache hit for the original palette.
        let again = theme.recolored_atlas(&blue).unwrap().clone();
        assert_eq!(theme.recolor_count(), 2);
        assert_eq!(again, first);
    }

    #[test]
    fn the_recolor_cache_keeps_only_the_most_recent_palettes() {
        let mut theme = three_schemes();
        let base = theme.scheme("Blue").unwrap().clone();
        let mut first = base.clone();
        first.roles.insert("face".to_owned(), Color::rgb(0x010203));
        theme.recolored_atlas(&first).unwrap();
        assert_eq!(theme.recolor_count(), 1);

        // Fill the cache and push the first palette out. All names stay "Blue" to prove the
        // key is the palette, not the name.
        for i in 1..=CACHE_CAPACITY as u32 {
            let mut scheme = base.clone();
            scheme
                .roles
                .insert("face".to_owned(), Color::rgb(0x100000 | i));
            theme.recolored_atlas(&scheme).unwrap();
        }
        assert_eq!(theme.recolor_count(), 1 + CACHE_CAPACITY as u64);

        // The oldest palette was evicted, so it recolors once more.
        theme.recolored_atlas(&first).unwrap();
        assert_eq!(theme.recolor_count(), 2 + CACHE_CAPACITY as u64);
    }

    #[test]
    fn a_missing_role_falls_back_to_the_default_scheme() {
        // Pixel (2, 0): role 2 only (face), luminance 80.
        let mut theme = theme(
            "Blue",
            &[
                ("Blue", scheme("Blue", Some(0x000080), Some(0x204060))),
                ("Olive", scheme("Olive", Some(0x808000), None)),
            ],
        );
        let olive = theme.scheme("Olive").unwrap().clone();
        let out = theme.recolored_atlas(&olive).unwrap().clone();
        // Blue's face #204060 at luminance 80.
        assert_eq!(out.pixel(2, 0), Color::new(10, 20, 30, 255));
        assert_eq!(theme.missing_role_warning_count(), 1);
    }

    #[test]
    fn a_role_missing_everywhere_falls_back_to_the_classic_system_color() {
        let mut theme = theme(
            "Blue",
            &[
                ("Blue", scheme("Blue", None, None)),
                ("Olive", scheme("Olive", None, None)),
            ],
        );
        // `Scheme::windows_standard`'s active caption is #0a246a; its button face is #d4d0c8.
        let olive = theme.scheme("Olive").unwrap().clone();
        let out = theme.recolored_atlas(&olive).unwrap().clone();
        // Caption blended into face at pixel (0, 0), luminance 64.
        assert_eq!(out.pixel(0, 0), Color::new(28, 31, 38, 255));
        // Face alone at pixel (2, 0), luminance 80.
        assert_eq!(out.pixel(2, 0), Color::rgb(0x43413f));
        // Two roles were missing, so two warnings, not one per pixel or per frame.
        assert_eq!(theme.missing_role_warning_count(), 2);
    }

    #[test]
    fn fallback_warnings_are_logged_once_per_scheme_and_role() {
        let mut theme = theme(
            "Blue",
            &[
                ("Blue", scheme("Blue", None, None)),
                ("Olive", scheme("Olive", None, None)),
            ],
        );
        let olive = theme.scheme("Olive").unwrap().clone();
        let blue = theme.scheme("Blue").unwrap().clone();
        for _ in 0..4 {
            theme.palette(&olive);
        }
        assert_eq!(theme.missing_role_warning_count(), 2);
        // The other scheme has its own (scheme, role) pairs.
        theme.palette(&blue);
        assert_eq!(theme.missing_role_warning_count(), 4);
    }

    // --- A harness test: switching the scheme rewrites the theme texture ---------------

    struct Part;

    impl Application for Part {
        type Message = ();

        fn init(ui: &mut Ui<()>) -> Self {
            let mut theme = three_schemes();
            let blue = theme.default_scheme().clone();
            theme.recolored_atlas(&blue);
            ui.set_theme(theme);
            ui.form().caption("Colors").size(20, 20);
            Part
        }

        fn update(&mut self, _message: (), _ui: &mut Ui<()>) {}
    }

    /// No widget asks for a part yet (items 6–9 wire them up), so this test drives the
    /// platform upload path directly through `Harness::new`/`render` and only reads counters.
    #[test]
    fn repeated_frames_neither_recolor_nor_upload() {
        let mut harness = Harness::<Part>::new(20, 20).expect("a GPU adapter");
        assert_eq!(harness.ui().theme_recolor_count(), 1);
        assert_eq!(harness.ui().theme_upload_count(), 1);
        for frame in 1..5 {
            harness.render();
            assert_eq!(harness.ui().theme_recolor_count(), 1, "frame {frame}");
            assert_eq!(harness.ui().theme_upload_count(), 1, "frame {frame}");
        }

        let mut edited = harness.ui().scheme().clone();
        edited.name = "Edited".to_owned();
        edited.roles.insert("face".to_owned(), Color::rgb(0xffffff));
        harness.ui().set_scheme(edited);
        harness.render();
        assert_eq!(harness.ui().theme_recolor_count(), 2);
        assert_eq!(harness.ui().theme_upload_count(), 2);
        harness.render();
        assert_eq!(harness.ui().theme_recolor_count(), 2);
        assert_eq!(harness.ui().theme_upload_count(), 2);

        // A different scheme name with the same resolved palette reuses the recolor but still
        // uploads the texture, because the GPU currently holds another one.
        let mut same_colors = harness.ui().scheme().clone();
        same_colors.name = "Same Colors".to_owned();
        harness.ui().set_scheme(same_colors);
        harness.render();
        assert_eq!(harness.ui().theme_recolor_count(), 2);
        assert_eq!(harness.ui().theme_upload_count(), 3);
    }

    // --- Switching between built-in themes ---------------------------------------------

    #[cfg(all(feature = "theme-xp", feature = "theme-vista"))]
    struct Blank;

    #[cfg(all(feature = "theme-xp", feature = "theme-vista"))]
    impl Application for Blank {
        type Message = ();

        fn init(ui: &mut Ui<()>) -> Self {
            ui.form().caption("Blank").size(20, 20);
            Blank
        }

        fn update(&mut self, _message: (), _ui: &mut Ui<()>) {}
    }

    /// A theme switch recolors its own atlas once, uploads one texture and leaves nothing
    /// behind: later frames do no work, and every switch still costs exactly one upload.
    #[cfg(all(feature = "theme-xp", feature = "theme-vista"))]
    #[test]
    fn switching_themes_uploads_once_per_switch_and_never_per_frame() {
        let mut harness = Harness::<Blank>::new(40, 40).expect("a GPU adapter");
        assert_eq!(harness.ui().theme_upload_count(), 0);

        let xp = Theme::try_xp().expect("the XP theme");
        let vista = Theme::try_vista().expect("the Vista theme");
        for cycle in 0..4 {
            harness.ui().set_theme(xp.clone());
            harness.render();
            assert_eq!(harness.ui().theme_recolor_count(), 1, "cycle {cycle}");
            assert_eq!(
                harness.ui().theme_upload_count(),
                cycle * 3 + 1,
                "cycle {cycle}"
            );
            harness.render();
            assert_eq!(
                harness.ui().theme_upload_count(),
                cycle * 3 + 1,
                "an idle frame must not upload the texture again"
            );

            harness.ui().set_theme(vista.clone());
            harness.render();
            assert_eq!(harness.ui().theme_recolor_count(), 1, "cycle {cycle}");
            assert_eq!(
                harness.ui().theme_upload_count(),
                cycle * 3 + 2,
                "cycle {cycle}"
            );

            harness.ui().set_theme(Theme::classic());
            harness.render();
            assert_eq!(
                harness.ui().theme_upload_count(),
                cycle * 3 + 3,
                "clearing the theme texture is one upload"
            );
        }
        // Nothing grew: twelve switches, twelve uploads, no extra recolor or retained
        // texture (each switch replaced or cleared the previous one).
        assert_eq!(harness.ui().theme_upload_count(), 12);
    }

    // --- Timing (ignored; run with `--ignored --release --nocapture`) -----------------

    /// Times a realistic recoloring: 512×512 and 1024×1024 atlases with every pixel
    /// role-mapped. This is a one-off cost per (theme, scheme), never a frame cost.
    #[test]
    #[ignore = "timing measurement, not a correctness check"]
    fn time_realistic_recolors() {
        for size in [512u32, 1024u32] {
            let mut atlas = Vec::with_capacity((size * size * 4) as usize);
            let mut roles = Vec::with_capacity((size * size * 4) as usize);
            for i in 0..size * size {
                let shade = (i % 251) as u8;
                atlas.extend_from_slice(&[shade, shade, shade, 0xff]);
                roles.extend_from_slice(&[(i % 2 + 1) as u8, ((i + 1) % 2 + 1) as u8, 0x80, 0xff]);
            }
            let atlas = image(size, size, atlas.as_chunks::<4>().0);
            let role_map = role_map(size, size, roles.as_chunks::<4>().0);
            let palette = [Color::rgb(0x0054e3), Color::rgb(0xece9d8)];

            // Warm up once, then time a few runs and report the best.
            let _ = recolor(&atlas, &role_map, &palette);
            let mut best = std::time::Duration::MAX;
            for _ in 0..5 {
                let start = Instant::now();
                let out = recolor(&atlas, &role_map, &palette);
                best = best.min(start.elapsed());
                std::hint::black_box(out);
            }
            println!(
                "{size}×{size} ({} pixels): {:?} best of 5",
                size * size,
                best
            );
        }
    }

    /// Times the built-in XP and Vista themes the way an app pays for them: decoding the
    /// manifest and both PNGs, the first recolored atlas upload (a recolored frame minus an
    /// idle frame), and a scheme switch (recolor plus upload). This is a one-off cost per
    /// theme or scheme, never a frame cost. Run in release:
    /// `cargo test --release -p bevel --all-features theme::recolor::tests::time_builtin_theme_load_and_scheme_switch -- --ignored --nocapture`
    #[cfg(all(feature = "theme-xp", feature = "theme-vista"))]
    #[test]
    #[ignore = "timing measurement, not a correctness check"]
    fn time_builtin_theme_load_and_scheme_switch() {
        let mut harness = Harness::<Blank>::new(240, 140).expect("a GPU adapter");
        harness.render();

        /// Best of five runs of one step, in this thread's clock.
        fn best(mut step: impl FnMut()) -> std::time::Duration {
            let mut best = std::time::Duration::MAX;
            for _ in 0..5 {
                let start = Instant::now();
                step();
                best = best.min(start.elapsed());
            }
            best
        }

        let decode = |theme: fn() -> Result<Theme, crate::Error>| {
            let mut best = std::time::Duration::MAX;
            for _ in 0..5 {
                let start = Instant::now();
                let theme = theme().expect("the built-in theme");
                best = best.min(start.elapsed());
                std::hint::black_box(theme);
            }
            best
        };
        let xp_decode = decode(Theme::try_xp);
        let vista_decode = decode(Theme::try_vista);

        let idle = best(|| {
            harness.render();
        });

        let xp_first = best(|| {
            harness.ui().set_theme(Theme::classic());
            harness.render();
            harness
                .ui()
                .set_theme(Theme::try_xp().expect("the XP theme"));
            harness.render();
        });
        let vista_first = best(|| {
            harness.ui().set_theme(Theme::classic());
            harness.render();
            harness
                .ui()
                .set_theme(Theme::try_vista().expect("the Vista theme"));
            harness.render();
        });

        // Blue is the active scheme. An edited role is a palette the cache has not seen, so
        // each run pays the recolor a real switch pays (switching back to a cached palette
        // would only upload); the appearance editor edits roles exactly like this.
        harness
            .ui()
            .set_theme(Theme::try_xp().expect("the XP theme"));
        let base = harness.ui().scheme().clone();
        let scheme_switch = {
            let mut best = std::time::Duration::MAX;
            for i in 0..5 {
                let mut edited = base.clone();
                edited
                    .roles
                    .insert("caption".to_owned(), Color::rgb(0x101010 + i));
                let start = Instant::now();
                harness.ui().set_scheme(edited);
                harness.render();
                best = best.min(start.elapsed());
            }
            best
        };

        let subtract = |total: std::time::Duration| total.saturating_sub(idle);
        let xp_above = subtract(xp_first);
        let vista_above = subtract(vista_first);
        let switch_above = subtract(scheme_switch);
        println!(
            "idle frame: {idle:?}\n\
             XP decode (manifest + 2 PNGs): {xp_decode:?}\n\
             Vista decode: {vista_decode:?}\n\
             XP first themed frame (recolor + upload + paint): {xp_first:?} → {xp_above:?} above idle\n\
             Vista first themed frame: {vista_first:?} → {vista_above:?} above idle\n\
             XP scheme switch (recolor + upload + paint): {scheme_switch:?} → {switch_above:?} above idle",
        );
    }
}
