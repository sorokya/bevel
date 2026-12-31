# Bevel Setup

An original 2002-era installer wizard built entirely on bevel, in the shape of the Windows
Installer and InstallShield wizards that installed C++Builder 5 and Visual Studio .NET. The
name, artwork, licence text and every glyph are original; no Microsoft, Borland or
InstallShield bitmap, icon or logo is copied.

```sh
cargo run -p setup
cargo run -p setup -- --theme=xp
```

## What it shows

- **The window**: one fixed 503×385 dialog (the standard Windows Installer size at 96 DPI),
  a caption icon, and a navigation row with `< Back`, `Next >` and `Cancel` at 75×23.
- **Welcome and Finish**: a full-height 164 px left panel drawn from primitives at runtime (a
  blue gradient, an abstract disc and white wordmark) beside a white text page. Finish has the
  `Launch the program` check box.
- **Interior pages**: a 58 px white banner with a bold title, an indented description, an
  original 48×48 glyph and an etched line, then the page content and the etched separator
  above the buttons.
- **License Agreement**: a read-only, scrolling `Memo` with the original licence text; its
  section headings are bold and blue through a memo highlighter. Next is enabled only after
  `I accept`.
- **Customer Information**: User Name and Organization edits and the all-users / only-me
  radios.
- **Setup Type**: Typical, Complete and Custom, each with a large original symbol, a title and
  a description.
- **Custom Setup**: a feature `TreeView` with original drive glyphs (a drive with stacked
  sub-items for a parent, a crossed-out drive when unavailable). Each row's drive glyph is a
  small canvas button that opens the classic drop-down menu below the node (install on the
  local hard drive, install this feature and all subfeatures, or make the feature unavailable).
  Its three items carry original drive, drive-with-subfeatures and red-X icons and no check
  marks; the node glyph is the only state indicator. The Feature Description and
  required-space lines follow the selection, `Install to:` has a working `Change...` folder
  dialog, and `Help` / `Space` sit at the bottom right. Space opens the Disk Space Requirements
  dialog with Volume, Disk Size, Available, Required and Difference columns and an OK button.
- **Ready to Install**: the chosen setup type, destination and required space.
- **Installing**: a status line, a `ProgressBar` and a changing file path, driven by an app
  timer. The timer is killed when it reaches 100% or when the user confirms cancellation, so
  idle CPU stays at 0%.
- **Finish**: the completion page and the launch check box.

## Keys and the theme cycle

A wizard has no menu bar, so there is no View menu. The theme cycles Classic → XP → Vista
through the hidden **Ctrl+Shift+T** accelerator (the form's own key handler), or is chosen at
start-up:

```sh
cargo run -p setup -- --theme=classic   # also xp, vista
BEVEL_SETUP_THEME=vista cargo run -p setup
```

In the browser, append `?theme=xp` (or `classic`/`vista`) to the page URL. The initial theme is
read before the pages are built, so the dialog's client area and anchored controls start in the
right frame.

| Key | Action |
|---|---|
| Enter | The default button (`Next >`, `Install` or `Finish`) |
| Esc | Cancel (asks first while installing) |
| Ctrl+Shift+T | Classic → XP → Vista |

## Theme fonts

bevel is MIT and ships no font data. This example enables `theme-xp` and `theme-vista` and loads
the strikes from `crates/bevel-fonts/fonts/` (`bevel-xp-sans.bvf`, `bevel-ui-sans.bvf`,
`bevel-vista-sans.bvf`, `bevel-caption-sans.bvf`). Native builds search `$BEVEL_FONTS`, the
current directory's `crates/bevel-fonts/fonts/`, the workspace's `crates/bevel-fonts/fonts/`, and the executable's
`crates/bevel-fonts/fonts/` or `fonts/`; a missing family falls back to MS Sans Serif and is logged. The
browser build embeds the same strikes. **Distribution:** shipping the app means shipping the
strikes' licences (Apache-2.0 for the XP face, OFL-1.1 for the Vista and caption faces); see
`assets/fonts/README.md`.

## Tests

`cargo test -p setup` drives the wizard through the harness: the page flow and the skipped
Custom page, the licence gate, the feature menu changing a node's state and the required space,
the Change folder and Disk Space dialogs, the install timer stopping at 100%, cancel
confirmation with No and Yes, Enter/Esc, the hidden theme accelerator, and the Classic/XP/Vista
Welcome snapshots plus Custom Setup with the menu open (XP), Installing at 40% (Classic) and
Disk Space Requirements (Vista). `cargo xtask web-test` runs the browser spec, which walks from
Welcome through the licence to Customer Information.

See `GAPS.md` for what the demo deliberately leaves out.
