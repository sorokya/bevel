# Bevel Image Editor

A 2002-era icon and bitmap editor built from bevel's Canvas, menu, toolbar, scroll box, status
bar and common dialogs, in the spirit of the resource image editors bundled with IDEs of the
time. The name, layout, palette and every glyph are original; no product names, icons or
screenshots are copied.

```sh
cargo run -p imagedit
```

View → Theme switches Classic, XP and Vista; start in another theme with `--theme=xp` or
`BEVEL_IMAGEDIT_THEME=vista`.

## What it shows

- **The window**: File / Edit / View / Image / Help, a standard toolbar (New, Open, Save, Undo,
  Redo, Cut, Copy, Paste, Zoom In/Out, Grid), a two-column tool palette of original 16×16
  glyphs, a 28-colour palette strip with primary and secondary swatches, and a status bar with
  the last action, the pointer's image coordinates, the document size and the zoom.
- **The editing surface**: a `Canvas` in a `ScrollBox` that shows the document as a nearest-
  neighbour image at 1×–16×. From 4× a one-pixel grid traces the pixel boundaries. A separate
  `Canvas` in the right panel shows the document at actual size.
- **The tools**: rectangle select (move, Delete, Ctrl+X/C/V, Select All, arrow nudges), pencil
  (left = primary, right = secondary), square brush with `[`/`]` sizes, eraser to the secondary
  colour, four-connected bucket fill, colour picker, line, rectangle outline/filled, ellipse
  outline/filled with a rubber band that only commits on mouse up, and a Text tool that stamps
  a 5×7 `A`. The picker's colour and palette clicks feed the primary/secondary swatches;
  double-clicking a swatch opens bevel's `ColorDialog`.
- **The document**: an RGBA buffer with real drawing primitives, per-stroke undo/redo, Image →
  Resize (nearest neighbour), Flip Horizontal, Rotate 90 and Invert Colors. File → New opens a
  dialog with width/height spin edits and 1/4/8/24-bit radios; File → Open and Save As go
  through bevel's common file dialogs and a small uncompressed BMP codec in the example
  (`src/bmp.rs`, 24-bit write, 24- and 32-bit read).
- **The demonstration**: the app opens on a 64×48 original landscape drawn with the same
  primitives as the tools. The file system is bevel's in-memory demo provider on every
  platform, so the browser build behaves like the native one and the tests are deterministic;
  it contains `demo.bmp` (the landscape) and a small `sketch.bmp`.

## Keys

| Key | Action |
|---|---|
| `S`, `P`, `B`, `E`, `F`, `K`, `L`, `R`, `O`, `T` | Select, Pencil, Brush, Eraser, Fill, Picker, Line, Rectangle, Ellipse, Text |
| `+` / `-` | Zoom in / out (menu: View → Zoom In/Out, Actual Size) |
| `[` / `]` | Smaller / larger brush |
| Ctrl+Z / Ctrl+Y | Undo / redo one stroke |
| Ctrl+X / Ctrl+C / Ctrl+V | Cut / copy / paste the selection |
| Ctrl+A | Select the whole image |
| Delete, arrows | Clear the selection; move its pixels |

## Theme fonts

bevel is MIT and ships no font data. This example enables `theme-xp` and `theme-vista` and
loads the strikes from `crates/bevel-fonts/fonts/` (`bevel-xp-sans.bvf`, `bevel-ui-sans.bvf`,
`bevel-vista-sans.bvf`, `bevel-caption-sans.bvf`). Native builds search `$BEVEL_FONTS`, the
current directory's `crates/bevel-fonts/fonts/`, the workspace's `crates/bevel-fonts/fonts/`, and the executable's
`crates/bevel-fonts/fonts/` or `fonts/`; a missing family falls back to MS Sans Serif and is logged. The
browser build embeds the same strikes. **Distribution:** shipping the app means shipping the
strikes' licenses (Apache-2.0 for the XP face, OFL-1.1 for the Vista and caption faces); see
`assets/fonts/README.md`.

## Tests

`cargo test -p imagedit` drives the app through the harness: every tool's effect on the buffer,
that the rubber band is not committed until mouse up, flood-fill bounds, selection
move/copy/paste/cut/delete, per-stroke undo/redo, tool shortcuts and zoom keys, grid rendering
at 8×, the BMP round trip through the demo file system, palette left/right clicks and the Color
dialog, New/Resize, and Classic/XP/Vista snapshots. `cargo xtask web-test` runs the browser
spec.

See `GAPS.md` for what the demo cannot express yet.
