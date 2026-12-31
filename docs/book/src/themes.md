# Themes, schemes and HiDPI

bevel has two layers of appearance:

- The **theme** chooses how window frames and controls are drawn: Classic (drawn in code)
  or a data-driven XP/Vista theme (an atlas of original art plus a manifest).
- The **scheme** is the colour table: Win32 system colours for Classic, and named roles for
  the data themes.

Both switch at run time, and both relayout the app because a theme can change sizes.

## Classic and its schemes

Classic is the default and always compiled. A `Scheme` is the Windows 98/2000 Appearance
table: system colours such as `button_face`, `active_caption`, `window` and `highlight`, plus
`Metrics` (border width, caption height, caption button width, scroll bar size, menu height).
It also carries the link, validation and general UI colours that Win32 has no system-color
constants for: `link`, `error_text`, `secondary_text`, `warning`/`warning_text`, the code
insight colours (`code_keyword`, `code_type`, `code_function`, `code_template`, `code_muted`,
`code_badge_text`), `value_text`, the capacity progress colours and the built-in MDI icon
colours. All have defaults for scheme files that predate them. `Scheme::windows_standard()`,
`Scheme::windows_classic()` and `Scheme::classic_dark()` are built in; the files in
`assets/schemes/` hold the same values as RON (`windows-standard.ron`, `windows-classic.ron`
and `classic-dark.ron`).

`Classic Dark` keeps the 3-D edge model (a lighter highlight, darker shadow and dark shadow
over dark gray faces), a slightly darker window field, light text and a calm blue caption and
selection. `Scheme::is_dark()` reports the lightness test by the scheme's `window` colour.

Widgets can draw their text in a scheme role with `TextColor::Role(ColorRole::...)` (for
example `ErrorText` or `GrayText`) or an explicit colour with `TextColor::Rgb(Color)`, so
switching schemes recolors validation messages and secondary captions along with the rest of
the UI.

```rust,ignore
ui.set_scheme(Scheme::windows_classic());

// Load a scheme the app wrote or the user edited:
let scheme = Scheme::from_ron(&std::fs::read_to_string("my-scheme.ron")?)?;
ui.set_scheme(scheme);
```

`set_scheme` repaints and relayouts. With a data theme active it also recolors the theme's
atlas for the scheme's named roles (once per distinct palette, then cached) and uploads the
new texture on the next platform update.

## XP and Vista themes

The `theme-xp` and `theme-vista` crate features compile the built-in data themes in.
`Theme::try_xp()` reads the Luna atlas and its Blue, Olive Green, Silver and Dark schemes;
`Theme::try_vista()` reads the Aero Basic atlas and its Aero Basic and Aero Dark schemes. Both
return `Result<Theme, Error>` because their PNGs and RON are decoded and validated. The dark
schemes fill every one of the 255 atlas roles plus the manifest's `extra_roles` (part text
roles and code-drawn chrome), so no role falls back to the light default scheme.

```rust,ignore
#[cfg(feature = "theme-xp")]
{
    ui.set_theme(Theme::try_xp()?);
    // The theme's default scheme is applied automatically. Choose another by name:
    let olive = ui.theme().and_then(|theme| theme.scheme("Luna Olive Green")).cloned();
    if let Some(scheme) = olive {
        ui.set_scheme(scheme);
    }
}

#[cfg(feature = "theme-vista")]
ui.set_theme(Theme::try_vista()?);
```

A data theme carries `ThemeMetrics`, `FontRoles` and `ThemePart`s. Parts the theme does not
define fall back to Classic drawing, so a missing part never leaves a hole. `Theme::classic()`
is a data-less theme that behaves like Classic; `Theme::load(path)` and `Theme::from_bytes`
read a theme directory or in-memory manifest, `Theme::from_static` is the embedded form, and
the `include_theme!` macro compiles a directory's manifest, atlas and schemes into the app.

The gallery's theme switcher shows the API: build the theme, call `set_theme`, then pick a
scheme with `theme.scheme(name)` and `set_scheme`. An app that wants a chooser without
hard-coding the themes can ask for the compiled-in list:

```rust,ignore
for builtin in bevel::builtin_themes() {
    let theme = builtin.load()?;      // "Classic", "XP" or "Vista"
    println!("{}", builtin.name());
    for scheme in theme.schemes() {
        println!("  {} (dark: {})", scheme.name, scheme.is_dark());
    }
}
```

`builtin_themes()` returns Classic always, XP with `theme-xp`, and Vista with `theme-vista`,
in that order. Each `BuiltinTheme` loads its `Theme`, whose `schemes()` list
gives every scheme's name and `is_dark()` state. Switching themes and schemes at run time
recolors the atlas, uploads one texture and clears the cached glyphs and themed fonts, so no
widget keeps an old colour.

## Theme roles and text

A data theme's `theme.ron` lists the atlas roles in `roles` (at most 255, because the role
map indexes them in a byte) and any other named colours in `extra_roles`. A part's `text`
field is either a literal `"#rrggbb"` or a role name (for example `"chrome_text"` or the
Classic colour `"window_text"`); real themes use roles so text follows every scheme and stays
readable on dark backgrounds. A scheme provides every atlas role and every extra role it
uses; the palette is recolored once per resolved palette and cached.

## Fonts and their licences

bevel ships no fonts. The app embeds `.bvf` strikes and registers them:

```rust,ignore
ui.set_font(Font::from_bytes(include_bytes!("wine-ms-sans-serif.bvf"))?); // the fallback
ui.set_theme_font("bevel XP Sans", Font::from_bytes(include_bytes!("bevel-xp-sans.bvf"))?);
ui.set_theme_font("bevel Vista UI Sans", Font::from_bytes(include_bytes!("bevel-vista-sans.bvf"))?);
ui.set_theme_font("bevel Caption Sans", Font::from_bytes(include_bytes!("bevel-caption-sans.bvf"))?);
```

A theme's `fonts` roles name the families they need. XP asks for `MS Sans Serif` (the app's
default face is used when it is that family), `bevel XP Sans` for menus and
`bevel Caption Sans` for captions. Vista asks for `bevel Vista UI Sans`, `bevel UI Sans` and
`bevel Caption Sans`. A family that is not supplied falls back to the `set_font` face and logs
a warning once.

The example strikes and their licenses (see `assets/fonts/README.md`):

| Strike | Family | Source | License |
|---|---|---|---|
| `wine-ms-sans-serif.bvf` | MS Sans Serif | Wine `sserife.fon` | LGPL-2.1-or-later |
| `bevel-xp-sans.bvf` | bevel XP Sans | Droid Sans | Apache-2.0 |
| `bevel-vista-sans.bvf` | bevel Vista UI Sans | Droid Sans | Apache-2.0 |
| `bevel-ui-sans.bvf` | bevel UI Sans | Selawik | SIL OFL 1.1 |
| `bevel-caption-sans.bvf` | bevel Caption Sans | Fira Sans Bold | SIL OFL 1.1 |

The `.bvf` files are separate works, not part of bevel's MIT source. An app that embeds a
strike must ship that strike's licence text; the LGPL Wine face also needs a source offer.
No Microsoft font or bitmap is included.

## HiDPI

bevel lays out in logical pixels at 96 DPI and snaps drawing to whole device pixels. The
platform computes a whole-number scale from the OS factor, `max(1, round(scale_factor))`, and
draws everything at that scale: a 2× window gets 2× strikes and a 2× backing store. There is
no fractional scaling, so bevel never blurs classic pixel art with linear filtering.

Apps keep writing 96-DPI coordinates. Canvas and Viewport receive logical sizes; a
`ViewportRenderer` gets `cx.scale` and a device-pixel texture size
(`cx.size`), and should multiply coordinates by `cx.scale` when drawing.

The headless harness can test at 2×:

```rust,ignore
let mut harness = Harness::<App>::with_scale(320, 240, 2).expect("a GPU adapter");
```

Next: [background work](background.md).
