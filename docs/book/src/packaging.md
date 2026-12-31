# Packaging an app

This chapter covers the details that make a bevel binary into a real desktop app: the window
icons, the Linux desktop id, the Windows console subsystem, font notices and package size.

```rust
{{#include ../samples/src/bin/packaging.rs}}
```

## Window icons

bevel ships no application artwork. Give the form original `Image` data:

- `.icon(image)` sets the 16×16 picture in the caption's system-menu cell. Clicking it opens
  the window system menu (Restore, Move, Size, Minimize, Maximize, Close); double-clicking it
  closes the window. Dialog and tool-window frames show no caption icon.
- `.taskbar_icon(image)` gives the OS its large icon at its own size, unscaled. On Windows it
  is the `ICON_BIG` picture for the taskbar and Alt+Tab (256×256 is the largest Windows uses);
  on X11 and Wayland, which have one window icon, it is the picture the desktop scales for
  its taskbar. Without `taskbar_icon`, the caption image is used as the OS icon and doubled
  to 32×32 when smaller.
- `MdiChild::with_icon(image)` sets the icon for an MDI child caption cell and its system
  menu.

## Linux desktop id

On Linux, name the application's desktop id on the `Application` implementation:

Inside `impl Application for App`, the complete program at the top of this chapter returns
`Some("notes")` from the `app_id()` method.

Wayland receives it as the `xdg_toplevel` app id and X11 as both parts of `WM_CLASS`. Name
the packaged `.desktop` file and its `Icon=` entry after the same id, and install the icon
in the hicolor theme:

```text
[Desktop Entry]
Type=Application
Name=Notes
Exec=notes
Icon=notes
StartupWMClass=notes
Categories=Utility;
```

Wayland also passes the window icon through the compositor's
`xdg_toplevel_icon_manager_v1` when it is offered; when it is not, the desktop uses the app
id to find the `.desktop` file and installed icon.

## Windows console and manifest

bevel does not generate installers, Windows manifests or platform resource files. Use the
standard tooling for the target. To build a release binary without a console window on
Windows, put this attribute at the top of `main.rs`:

The complete program starts with `#![cfg_attr(all(not(debug_assertions), target_os = "windows"), windows_subsystem = "windows")]`, so release Windows builds have no console while other targets and debug builds keep it.

Debug builds keep the console for logs; release builds have no console window. A Windows
manifest, version resource or installer can be added with the usual Rust/Windows resource
tooling. bevel draws its own controls and window frames, so it needs no common-controls
manifest for its widgets. The app itself should still be DPI aware through its manifest; bevel
lays out at 96 DPI and asks the window for its scale factor.

## Fonts and licenses

bevel itself is MIT licensed. The bundled free faces from `bevel-fonts` are separate works:

- bevel Classic Sans and bevel Metric Sans: SIL OFL 1.1 (Liberation Sans)
- bevel XP Sans and bevel Vista UI Sans: Apache-2.0 (Droid Sans)
- bevel UI Sans: SIL OFL 1.1 (Selawik)
- bevel Caption Sans: SIL OFL 1.1 (Fira Sans Bold)
- bevel Mono and bevel Mono Smooth: SIL OFL 1.1 (Cousine)

An app that ships font data must ship the licenses and notices for the faces it embeds.
`bevel-fonts` exposes the texts as constants and helpers (`Face::license`, `license_texts`,
`embedded_license_texts`) for an About box or a `licenses/` folder. The Wine face in
`assets/fonts/` is used by the repository examples and snapshots, not by the `bevel-fonts`
crate; it is LGPL-2.1-or-later and needs a source offer if shipped. No Microsoft font or
artwork is included.

If you set your own font with `Ui::set_font` or `set_theme_font`, ship that `.bvf` file and
its license. With `default-features = false` bevel embeds no font data at all.

## Size and startup

Build release binaries with `cargo build --release`. For the browser, `cargo xtask web
--release --example <name>` builds the `wasm-release` profile and runs `wasm-opt -Oz` when it
is available. `cargo xtask size` reports native and WASM sizes and their gzip sizes;
[docs/performance.md](../../../docs/performance.md) records current numbers, startup times
and idle memory for `hello` and the examples, including the cost of the XP/Vista themes and
of the optional `accessibility` feature.

A minimal app only links the theme data its features enable. `bundled-fonts` embeds the faces
for compiled-in themes; adding `theme-xp` and `theme-vista` adds their atlases, schemes and
font faces, and `accessibility` adds AccessKit (about 3.95 MB native on Linux). Measure before
choosing features for a small tool.

## Traps

- `icon(Image)` is the 16×16 caption art; `taskbar_icon(Image)` is the large OS icon. Giving
  only a 32×32 `icon` shrinks the caption picture.
- `taskbar_icon` is passed to the OS at its own size; it is not resized by bevel.
- `app_id` is used on Linux only; set the same name in the `.desktop` file and desktop icon.
- The debug console stays visible on Windows when only `windows_subsystem` is set behind
  `not(debug_assertions)`; that is deliberate for logs.
- The build profile in the workspace optimizes dependencies in dev builds; a release build is
  still much smaller and faster to start.
