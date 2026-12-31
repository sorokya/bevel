# Themes, colors, fonts and HiDPI

bevel has two appearance layers:

- The **theme** chooses how frames and controls are drawn: Classic, drawn in code, or a
  data-driven XP or Vista theme (an atlas of original art plus a manifest).
- The **scheme** is the color table: Win32 system colors for Classic, and named color roles
  for the data themes.

Both switch at run time and both relayout the app because a theme can change metrics.

| Classic | XP | Vista |
| --- | --- | --- |
| <img src="images/theme-classic.png" width="468" alt="The Theme sample window in Classic: gray face, navy caption and Classic controls."> | <img src="images/theme-xp.png" width="468" alt="The same window in XP Luna Blue: blue caption, beige face and XP controls."> | <img src="images/theme-vista.png" width="468" alt="The same window in Vista Aero Basic: pale blue glass-style caption and Vista controls."> |

```rust
{{#include ../samples/src/bin/themes.rs}}
```

## Classic and its schemes

Classic is always compiled. `Scheme` is the Windows 98/2000 appearance table: system colors
such as `button_face`, `active_caption`, `window`, `highlight`, `gray_text` and
`window_text`, plus `Metrics` (border width, caption height, caption button width, scroll
bar size, menu height). It also carries roles Win32 has no system-color constants for: `link`,
`error_text`, `secondary_text`, `warning`, `warning_text`, the code insight colors, capacity
colors and MDI icon colors. New fields have defaults so older scheme files still load.

Built-in Classic schemes: `Scheme::windows_standard()`, `Scheme::windows_classic()` and
`Scheme::classic_dark()`. The files in `assets/schemes/` hold the same values as RON
(`windows-standard.ron`, `windows-classic.ron`, `classic-dark.ron`).

```rust
{{#include ../samples/src/bin/snippets.rs:scheme-switch}}
```

Load a scheme file with `Scheme::from_ron(&std::fs::read_to_string("my-scheme.ron")?)` and
pass it to `ui.set_scheme`; the included snippet uses a built-in example file so it compiles
everywhere.

`set_scheme` repaints and relayouts. With a data theme active it recolors the atlas for the
scheme's roles once per distinct palette, then uploads the new texture on the next update.
`Scheme::is_dark()` is the lightness test based on `window`.

Widgets draw text in a scheme role with `TextColor::Role(ColorRole::ErrorText)` (or
`GrayText`, etc.) or an explicit `TextColor::Rgb(Color)`. Because roles follow the active
scheme, a validation label stays readable when the user switches to a dark scheme.

## XP and Vista themes

The `theme-xp` and `theme-vista` crate features compile in the built-in data themes.
`Theme::try_xp()` returns the Luna theme with its Blue, Olive Green, Silver and Dark schemes;
`Theme::try_vista()` returns the Aero Basic theme with Aero Basic and Aero Dark. Both return
`Result<Theme, Error>` because their PNGs and RON are decoded and validated.

```rust
{{#include ../samples/src/bin/snippets.rs:theme-switch}}
```

Choose another scheme by name after `set_theme`:

```rust
{{#include ../samples/src/bin/snippets.rs:scheme-by-name}}
```

A data theme has `ThemeMetrics`, `FontRoles` and `ThemePart`s. Parts the theme does not define
fall back to Classic drawing. `Theme::classic()` is a data-less theme. `Theme::load(path)`
reads a theme directory, `Theme::from_bytes(...)`/`Theme::from_static(...)` build one from
in-memory data, and the `include_theme!` macro compiles a directory's manifest, atlas and
schemes into the app. All return `Result` where they parse files.

For a theme chooser without hard-coded names, `bevel::builtin_themes()` returns the compiled-in
`BuiltinTheme`s in order: Classic, then XP with `theme-xp`, then Vista with `theme-vista`.
Each has `name()` and `load() -> Result<Theme, Error>`; `theme.schemes()` yields each scheme
with its `name` and `is_dark()`.

## Fonts and licenses

By default (`bundled-fonts`) bevel embeds the free faces of the compiled-in themes from the
[`bevel-fonts`](../../../crates/bevel-fonts/README.md) crate. An app that sets no font draws
text in Classic, XP and Vista and follows runtime theme switches. A `Memo` uses the UI face by
default; `.monospace(true)` (`is_monospace()` / `set_monospace()`) selects the bundled
fixed-width face at 10 pt when no app font is set, and an explicit widget font wins over both.
Only faces of compiled-in themes are linked, so a Classic-only app does not embed XP or Vista
data. Without `bundled-fonts`, no data is embedded; without a font set, bevel logs how to
supply one and draws no text.

Calling `Ui::set_font` or `Ui::set_theme_font` makes the app's own faces the font source and
turns off mixing in bundled defaults. The free faces are also available as constants:

| Face | Family | Source | License |
| --- | --- | --- | --- |
| `CLASSIC_SANS` | bevel Classic Sans | Liberation Sans | SIL OFL 1.1 |
| `XP_SANS` | bevel XP Sans | Droid Sans | Apache-2.0 |
| `CAPTION_SANS` | bevel Caption Sans | Fira Sans Bold | SIL OFL 1.1 |
| `VISTA_SANS` | bevel Vista UI Sans | Droid Sans | Apache-2.0 |
| `UI_SANS` | bevel UI Sans | Selawik | SIL OFL 1.1 |
| `MONO` / `MONO_SMOOTH` | bevel Mono / bevel Mono Smooth | Cousine | SIL OFL 1.1 |
| `ARIAL_METRIC` | bevel Metric Sans | Liberation Sans | SIL OFL 1.1 |

```rust
{{#include ../samples/src/bin/snippets.rs:font-set}}
```

`Font::from_bytes` returns `Result<Font, Error>` because the `.bvf` data is validated. A
widget can take its own face with `.font(font)` and `.font_size(10)`. The free faces are
separate works with their own licenses; `bevel-fonts` offers the license texts as constants
and helpers (`Face::license`, `license_texts`, `embedded_license_texts`) so an app can ship
notices. The Wine face stays in `assets/fonts/` for rendering tests and projects that need
the original metrics and is not part of the `bevel-fonts` crate; it is LGPL-2.1-or-later and
needs a source offer. No Microsoft font or artwork is included.

The bundled faces cover **WGL4** (Latin, Greek, Cyrillic and Turkish). bevel does no complex
shaping, bidirectional text or font fallback; supply your own strikes for other scripts.

## HiDPI

bevel lays out in logical pixels at 96 DPI and snaps drawing to whole device pixels. The
platform computes a whole-number scale from the OS factor, `max(1, round(scale_factor))`,
and draws everything at that scale: 2× windows get 2× strikes and a 2× backing store. There
is no fractional scaling, so pixel art stays crisp with nearest-neighbor sampling.

Apps keep writing 96-DPI coordinates. Canvas and Viewport receive logical sizes; a
`ViewportRenderer` gets `cx.scale` and a device-pixel `cx.size` and multiplies coordinates by
`cx.scale`. The test harness can render at 2× with `Harness::<App>::scaled(width, height, 2)`.

The same Classic form rendered with the 1× strike (left, doubled to whole pixels for the
picture) and the 2× strike (right, native 2× pixels), both shown at the same logical width:

| 1× strike | 2× strike |
| --- | --- |
| <img src="images/hidpi-1x.png" width="488" alt="The Classic text sample rendered from the 1× strike and doubled to whole pixels."> | <img src="images/hidpi-2x.png" width="488" alt="The Classic text sample rendered from the 2× strike at native 192 DPI."> |

## Traps

- `Theme::try_xp()` and `try_vista()` require their Cargo features and return a `Result`; use
  `Theme::classic()` for the always-available theme.
- `ui.set_theme(...)` applies the theme's default scheme; select another with
  `theme.scheme("...")` and `ui.set_scheme(...)`.
- Calling `set_font` or `set_theme_font` opts out of bundled faces; set all families the app's
  themes need or missing families fall back to the default face and log a warning.
- A scheme switch can change metrics, so do not cache widget pixel rectangles across a theme
  or scheme change; query geometry again.
- The themes are original art and some states are derived rather than measured; see
  [docs/parity.md](../../../docs/parity.md) for the open appearance worklist.

Next: [background work](background.md).
