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
It also carries the link and validation colours `link` and `error_text` that Win32 has no
system-color constants for; both have sensible defaults for scheme files that predate them
(`error_text` defaults to `#cc0000`). `Scheme::windows_standard()` and
`Scheme::windows_classic()` are built in; the files in `assets/schemes/` hold the same values
as RON.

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
`Theme::xp()` reads the Luna atlas and its Blue, Olive and Silver schemes; `Theme::vista()`
reads the Aero Basic atlas and its single scheme. Both return `Result<Theme, Error>` because
their PNGs and RON are decoded and validated.

```rust,ignore
#[cfg(feature = "theme-xp")]
{
    ui.set_theme(Theme::xp()?);
    // The theme's default scheme is applied automatically. Choose another by name:
    let olive = ui.theme().and_then(|theme| theme.scheme("Luna Olive Green")).cloned();
    if let Some(scheme) = olive {
        ui.set_scheme(scheme);
    }
}

#[cfg(feature = "theme-vista")]
ui.set_theme(Theme::vista()?);
```

A data theme carries `ThemeMetrics`, `FontRoles` and `ThemePart`s. Parts the theme does not
define fall back to Classic drawing, so a missing part never leaves a hole. `Theme::classic()`
is a data-less theme that behaves like Classic; `Theme::load(path)` and `Theme::from_bytes`
read a theme directory or in-memory manifest, `Theme::from_static` is the embedded form, and
the `include_theme!` macro compiles a directory's manifest, atlas and schemes into the app.

The gallery's theme switcher shows the API: build the theme, call `set_theme`, then pick a
scheme with `theme.scheme(name)` and `set_scheme`.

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
