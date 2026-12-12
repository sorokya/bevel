# Fonts

These fonts are **not part of the `bevel` crate** (which is MIT) and are not published with
it. They are used by the examples and are licensed separately, as described below.

No Microsoft font is included. "MS Sans Serif" is a Microsoft trademark and appears here only
as the functional name of the face that the replacement stands in for.

## Rebuilding a strike file

`tools/fontgen` writes bevel's pre-drawn `.bvf` strikes. Bitmap `.fon` inputs produce the
original version-1 format with 1-bit glyphs; TrueType/OpenType inputs produce version 2 with
8-bit grayscale coverage, a strike scale (1 = 96 DPI, 2 = 192 DPI) and a weight (400 or 700).
The version-2 reader also accepts an optional kerning table.

A `.fon` input uses the original command (the output is byte-for-byte reproducible):

```sh
cargo run -p fontgen -- sserife.fon wine-ms-sans-serif.bvf
```

TrueType/OpenType inputs are rasterized with the font's own TrueType bytecode when it has any,
falling back to the automatic hinter when it does not. `--scales 1,2` emits 96 DPI and 192 DPI
strikes of the same point size; `--size` accepts a comma-separated list. The weight of each
input comes from its OS/2 table, so a regular and a bold face merge into one family file:

```sh
cargo run -p fontgen -- ttf --family "bevel UI Sans" --size 8,9 --scales 1,2 \
    regular.ttf bold.ttf -o bevel-ui-sans.bvf
```

`--kern` includes the face's legacy `kern` table (format 0) when it has one. It is off by
default because Windows UI text rarely shows a visible difference at 8–9 pt. Fonts whose only
kerning lives in `GPOS` (Wine's Tahoma stand-in, for example) currently produce no table.

Run `cargo run -p fontgen -- --help` for the full option list. Every shipped `.bvf` below
records the exact command that rebuilds it.

## wine-ms-sans-serif.bvf

A replacement for the Windows bitmap font MS Sans Serif (8, 10 and 12 pt at 96 DPI;
13, 16 and 20 px), used by bevel's Classic theme.

- **License:** GNU Lesser General Public License, version 2.1 or later. See
  [LICENSE-Wine-fonts.txt](LICENSE-Wine-fonts.txt).
- **Copyright:** © 2004 Huw D M Davies, Dmitry Timoshkov, and the Wine project authors.
- **Source:** Wine's `sserife.fon`, taken from the Arch Linux package `wine-staging` 11.23-1
  (`/usr/share/wine/fonts/sserife.fon`,
  SHA-256 `cc9359d812d2cf98be82af39f837fc8785862b0d78690922abb11a649ef8d4e6`).
  Wine builds that file from `fonts/ms_sans_serif.sfd` in the Wine source tree:
  <https://gitlab.winehq.org/wine/wine> (tag `wine-11.23`).
- **Modifications (2026-12-11):** converted from FNT resources to bevel's `.bvf` strike format
  by `tools/fontgen` in this repository; the glyph bitmaps are unchanged. Characters are
  mapped from Windows-1252 to Unicode.
- **Rebuild:** `cargo run -p fontgen -- sserife.fon wine-ms-sans-serif.bvf`
  (output SHA-256 `4bef598dcdc60c1a7857221092cae77fad0a41aa4efb5934d150130eb11ad95e`).
- **Corresponding source:** the Wine source above (`fonts/ms_sans_serif.sfd` and the build
  rules that produce `sserife.fon`) plus `tools/fontgen` in this repository.

If you modify this font, it stays under the LGPL and you must make your changes available
under it too.
