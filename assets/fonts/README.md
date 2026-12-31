# Fonts

These fonts are **not part of the `bevel` crate's MIT source**. The freely licensed faces
(Apache-2.0 and OFL-1.1) live in the `bevel-fonts` workspace crate
(`crates/bevel-fonts/fonts/`, published as `bevel-fonts`) and are embedded by `bevel`'s
default `bundled-fonts` feature; the Wine face stays here only for bevel's own tests
(`crates/bevel/tests`), which compare rendering against real Windows pictures, and is
**never** part of `bevel-fonts` or used by the examples. The license texts are in
`crates/bevel-fonts/licenses/` (the Wine text remains in this directory). `assets/fonts/`
holds only the Wine face, its license and this README; apps such as EO Studio depend on
`bevel-fonts` for the free faces and license texts. Every face is licensed separately, as
described below.

No Microsoft font is included. "MS Sans Serif", "Tahoma", "Segoe UI", "Trebuchet MS" and
"Arial" are Microsoft/Monotype trademarks, used only to describe what a face stands in for,
never as branding. The converted files are renamed where a license or a trademark requires it.

## Rebuilding a strike file

`tools/fontgen` writes bevel's pre-drawn `.bvf` strikes. Bitmap `.fon` inputs produce the
original version-1 format with 1-bit glyphs; TrueType/OpenType inputs produce version 2 with a
strike scale (1 = 96 DPI, 2 = 192 DPI), a weight (400 or 700), either 1-bit or 8-bit coverage,
and an optional kerning table.

A `.fon` input uses the original command (the output is byte-for-byte reproducible):

```sh
cargo run -p fontgen -- sserife.fon assets/fonts/wine-ms-sans-serif.bvf
```

TrueType/OpenType inputs are rasterized with the font's own TrueType bytecode when it has any,
falling back to the automatic hinter when it does not. `--size` takes the point sizes at
96 DPI; `--scales 1,2` emits 96 DPI and 192 DPI strikes of the same point size. The weight of
each input comes from its OS/2 table, so a regular and a bold face merge into one family file:

```sh
cargo run -p fontgen -- ttf --family "bevel UI Sans" --size 9 --scales 1,2 \
    --charset wgl4 regular.ttf bold.ttf -o crates/bevel-fonts/fonts/bevel-ui-sans.bvf
```

`--bits 1` (or `--mono`) hints with the mono target (`RasterTarget::Mono`, strong horizontal
and vertical grid-fitting) and thresholds the grayscale mask at 50%, which is how Windows XP's
1-bit TrueType-hinted UI text behaves. `--bits 8` is the default grayscale coverage used by
the Vista and caption strikes.

`--hint none|light|normal` chooses the grid fitting: `normal` (the default) uses the font's
own TrueType bytecode or the normal automatic hinter, `light` uses the automatic hinter's
vertical-only mode, and `none` draws the outlines unhinted so their subpixel positions
survive. `--metrics hinted` keeps the fully hinted advances and cell while still drawing the
chosen hint mode's shapes; `--metrics same` (the default) uses the drawing scaler's metrics.
`--gamma <value>` maps each 8-bit coverage byte through `alpha^gamma` and `--darken <value>`
scales it afterwards, both before the strike is stored; `1.0`/`1.0` is the identity and keeps
the original hinted output byte-for-byte. The Vista faces use `--hint none --gamma 0.783
--darken 0.86`; the rationale and the fitted values are in their sections below and in
`docs/themes.md`.

`--ppem 11,22` overrides the `pt × 96 × scale / 72` pixels-per-em calculation, one value per
`--scales` entry. It exists so a 2× strike can be exactly twice the 1× ppem: 8 pt at 96 DPI is
11.3 px (rounded to 11), while 8 pt at 192 DPI is 22.7 px and would otherwise round to 21.
With several `--size` values it also accepts one value per size and scale, in size-major
order (`--ppem 11,22,13,26` for 8 pt 1×/2× then 10 pt 1×/2×), so every size can keep its
exact doubled ppem. Each shipped family below records the exact `--ppem` it used.

`--charset wgl4` keeps only the 650-character Windows Glyph List 4 that Windows UI fonts of
the XP era covered; `--charset latin1` keeps printable Latin-1 (U+0020–U+007E and
U+00A0–U+00FF). `--chars <file>` takes a custom set: `#` starts a comment and tokens are
separated by whitespace or commas; each token is one character or a hexadecimal code point
(`U+00E9`, `0x00e9` or `00E9`). Characters the source face does not have are skipped and the
converter prints how many of the requested set were missing, per strike. The XP and Vista UI
strikes and bevel Mono are subset to WGL4 to keep the embedded data small.

`--kern` includes the face's legacy `kern` table (format 0) when it has one. It is off by
default because Windows UI text rarely shows a visible difference at 8–9 pt. Fonts whose only
kerning lives in `GPOS` currently produce no table.

TrueType outlines are y-up while the rasterizer is y-down, so `fontgen` mirrors each glyph's
mask rows before storing it; `.bvf` bitmaps are top-down in every strike, matching the classic
`.fon` conversion.

`--patch <file>` applies a 1-bit glyph patch after rasterizing. A patch file selects
strikes with `@<weight> <scale> [<point_size>] [derive]` sections (for example `@400 1 8`),
then lists each glyph as `'c'` (or `U+XXXX`) with optional `advance=N`, `top=N` and
`left=N`, followed by its rows of `.` (empty) and `#` (ink). A glyph line with metric
overrides but no rows (for example `'x' advance=3 left=-1`) keeps its existing bitmap and
only adjusts the metrics. A section marked `derive` rebuilds each glyph with pixel rows from
the 400-weight strike of the same size and scale: the regular pixels OR the same pixels moved
one column right, one column wider, with the advance raised by one; glyphs listed in the
derive section then replace those derived bitmaps, while metric-only glyphs keep their
rasterized bold bitmaps. It is used for the metrics and hand-drawn 1× regular strike of
`bevel-classic-sans.bvf` (`crates/bevel-fonts/fonts/bevel-classic-sans.patch`); its 1× bold
strike follows by derivation, with separated umlaut dots and tilde waves, and the 2× strikes
keep their rasterized smooth outlines with metric-only advances.

Run `cargo run -p fontgen -- --help` for the full option list. Every shipped `.bvf` below
records the exact command that rebuilds it.

## Distribution obligation

The `.bvf` files are separate works, not part of bevel's MIT source. **An app that embeds a
strike must ship that strike's license text with its program** and keep the copyright and
attribution notices. The licenses are:

| Strike | License | License text |
|---|---|---|
| `bevel-classic-sans.bvf` | SIL Open Font License 1.1 | [LICENSE-OFL-1.1-Liberation.txt](../../crates/bevel-fonts/licenses/LICENSE-OFL-1.1-Liberation.txt) |
| `bevel-xp-sans.bvf` | Apache License 2.0 | [LICENSE-Apache-2.0-DroidSans.txt](../../crates/bevel-fonts/licenses/LICENSE-Apache-2.0-DroidSans.txt) |
| `bevel-vista-sans.bvf` | Apache License 2.0 | [LICENSE-Apache-2.0-DroidSans.txt](../../crates/bevel-fonts/licenses/LICENSE-Apache-2.0-DroidSans.txt) |
| `bevel-ui-sans.bvf` | SIL Open Font License 1.1 | [LICENSE-OFL-1.1-Selawik.txt](../../crates/bevel-fonts/licenses/LICENSE-OFL-1.1-Selawik.txt) |
| `bevel-caption-sans.bvf` | SIL Open Font License 1.1 | [LICENSE-OFL-1.1-FiraSans.txt](../../crates/bevel-fonts/licenses/LICENSE-OFL-1.1-FiraSans.txt) |
| `bevel-arial-metric.bvf` | SIL Open Font License 1.1 | [LICENSE-OFL-1.1-Liberation.txt](../../crates/bevel-fonts/licenses/LICENSE-OFL-1.1-Liberation.txt) |
| `bevel-mono.bvf` | SIL Open Font License 1.1 | [LICENSE-OFL-1.1-Cousine.txt](../../crates/bevel-fonts/licenses/LICENSE-OFL-1.1-Cousine.txt) |
| `bevel-mono-smooth.bvf` | SIL Open Font License 1.1 | [LICENSE-OFL-1.1-Cousine.txt](../../crates/bevel-fonts/licenses/LICENSE-OFL-1.1-Cousine.txt) |
| `wine-ms-sans-serif.bvf` | LGPL-2.1-or-later | [LICENSE-Wine-fonts.txt](LICENSE-Wine-fonts.txt) |

Apache-2.0 also asks that modified files carry a prominent notice that they were changed; the
changes are listed in the family sections below. For the LGPL Wine face, an app that
distributes the strike must additionally offer the corresponding source: Wine's
`fonts/ms_sans_serif.sfd` and the rules that build `sserife.fon`, plus `tools/fontgen` in this
repository. The Apache-2.0 and OFL faces do not require a source offer, but the conversion is
reproducible with the commands and input hashes below anyway.

`bevel-fonts` offers each license text as a `LICENSE_*` constant, on `Face::license`, and
through `license_texts(&faces)` and `embedded_license_notices()` so an app can show them in
an About box or ship them in a license file. `bevel`'s default `bundled-fonts` feature embeds
the faces of the compiled-in themes; an app using it ships the matching Apache-2.0 and
OFL-1.1 texts from `bevel-fonts`.

## bevel-classic-sans.bvf

The free Classic UI face: a stand-in for MS Sans Serif 8 pt at 96 DPI (11 px), regular and
bold, at 1× (11 px) and 2× (22 px), 1-bit with TrueType hinting. Windows 98/2000 dialogs draw
MS Sans Serif as a crisp bitmap; this face has the same 13 px cell, 8 px cap and 6 px
x-height as the Wine reference and covers all 650 WGL4 characters.

- **License:** SIL Open Font License 1.1, with Reserved Font Name "Liberation". See
  [LICENSE-OFL-1.1-Liberation.txt](../../crates/bevel-fonts/licenses/LICENSE-OFL-1.1-Liberation.txt).
- **Copyright:** Digitized data copyright © 2010 Google Corporation, with Reserved Font
  Arimo, Tinos and Cousine. Copyright © 2012 Red Hat, Inc., with Reserved Font Name
  Liberation.
- **Source:** the official Liberation Fonts 2.1.5 release archive,
  `liberation-fonts-ttf-2.1.5.tar.gz` from
  `https://github.com/liberationfonts/liberation-fonts/files/7261482/liberation-fonts-ttf-2.1.5.tar.gz`
  (release tag `2.1.5`), SHA-256
  `7191c669bf38899f73a2094ed00f7b800553364f90e2637010a69c0e268f25d0`. From it:
  - `LiberationSans-Regular.ttf`, SHA-256
    `76d04c18ea243f426b7de1f3ad208e927008f961dc5945e5aad352d0dfde8ee8`.
  - `LiberationSans-Bold.ttf`, SHA-256
    `788abee4c806d660e8aee46689dd8540cd4bb98da03dcc9d171ce3efd99a9173`.
  - `LICENSE`, SHA-256
    `93fed46019c38bbe566b479d22148e2e8a1e85ada614accb0211c37b2c61c19b`.
- **Choosing the face (2026-12-31):** candidates were rasterized to the same 8 pt, 1-bit,
  1×/2× WGL4 specification from Droid Sans, Liberation Sans and Selawik and rendered in a
  real Classic dialog beside `wine-ms-sans-serif.bvf` (`target/review/classic-font-*.png`).
  Liberation Sans matched the Wine face's compact dialog texture most closely; Droid Sans
  read more like Tahoma and would duplicate the XP face, and Selawik has a 15 px cell and
  only 324 WGL4 glyphs. Liberation Sans was chosen.
- **Modifications (2026-12-31; glyph patch added 2026-12-31; round-3 derived bold;
  round-4 spacing/accents; round-5 MS Sans Serif metrics):** subset to WGL4, rasterized by
  `tools/fontgen` at ppem 11 and 22 with the mono hinting target and 1-bit thresholding, and
  the family name changed from "Liberation Sans" to "bevel Classic Sans". The 1× regular
  strike is then patched with `crates/bevel-fonts/fonts/bevel-classic-sans.patch`: 229
  regular entries (227 hand-drawn 1-bit glyph grids covering printable ASCII, Latin-1, the
  Polish WGL4 letters, the extended punctuation/fractions and the accented/Cyrillic K, W, S
  and x relatives, plus the two space advances) plus metric-only lines for rasterized glyphs
  (extended shared symbols and non-Wine Greek, Cyrillic and other letters). Advance widths of the 1× regular strike equal
  the metric-compatible Wine MS Sans Serif face for every character both have (217
  characters); space is 3 px, and bearings follow one column (left 0 or 1, right the rest;
  zero-gap pairs only where the Wine face has them). Narrower drawings keep that rhythm
  (`s`/`x`/`y`/`z` 4 px, `t`/`f` 2 px, wider `W`/`B`/`D`/`K`/`P`, narrower `O`/`Q`/`S`/`G`,
  redrawn `@`, `%`, parentheses and dashes). The K, W, S and x drawings keep their round-4
  shapes where those fit the advance (K 5 px inside 7, W 9 px inside 11 with one column on
  each side, symmetric S top/bottom and two-row x diagonals); accented/Cyrillic relatives
  (`К Ķ Ќ Ŵ Ś Š Ş …`) are built from those repaired bases. Accented letters take their base
  letter's advance; non-Wine Greek and Cyrillic letters use the same one-column rule. The 1× bold
  strike is derived by `fontgen` from the finished regular glyphs (OR with the glyph moved
  one column right, one column wider, advance + 1), with separated bold umlaut dots (1px
  for the narrow ï/Ï), 1px tilde waves, two-mark quotation marks and space/no-break space
  advance 3 regular and 4 bold. The 2× strikes keep their rasterized smooth Liberation
  outlines; metric-only lines set their advances to exactly twice the 1× advance where the
  outline fits without touching, and only slightly wider where it does not. The grids are
  original pixel drawings derived from measured proportions, not traced from any bitmap
  face. The tests in `crates/bevel/src/text/font.rs` check the checked-in 217-character
  advance table, twenty caption sums, the 0/1 bearings and space advances, separate accent
  dots, every ASCII letter pair's gap against the Wine face (no pair touches where Wine has
  a gap; pairs differing by more than one column are listed, four from W's narrower drawing)
  and the 2× advances. `tools/fontgen --patch` parses
  the patch, replaces regular glyphs, applies metric-only lines and derives bold sections.
  OFL-1.1 §3 forbids a Modified Version from using the Reserved Font Name "Liberation"; the
  new name also avoids using the Arial trademark as branding. The outlines are not retained.
- **Rebuild:**
  ```sh
  cargo run -p fontgen -- ttf --family "bevel Classic Sans" --size 8 --scales 1,2 \
      --ppem 11,22 --bits 1 --charset wgl4 \
      --patch crates/bevel-fonts/fonts/bevel-classic-sans.patch \
      LiberationSans-Regular.ttf LiberationSans-Bold.ttf \
      -o crates/bevel-fonts/fonts/bevel-classic-sans.bvf
  ```
  Output SHA-256 `dd0eecfa997c75f81fbe7f96919c2b3f67d0cdbe0bc3cf81a02628f87b5cc511`
  (97,262 bytes). Each of the four strikes has all 650 WGL4 characters and no kerning
  pairs.
- **Measured 1× regular:** 13 px cell, 10 px ascent, cap height 8 px, x-height 6 px, 1 px
  stems. Advances match the Wine MS Sans Serif face: File 16, Edit 18, Format 32, View 23,
  Help 22 px (bold 20/22/38/27/26); classic captions measure Object Inspector 78 (bold 94),
  Project Manager 78 (93), Code Explorer 66 (79), Windows Standard 90 (106) and The quick
  brown fox jumps over the lazy dog 211 (254) px. The 2× strikes are drawn at ppem 22.
  Compared with the Wine face's compact 11 px ascent, the 10 px ascent sits one pixel higher
  in the cell.

## bevel-xp-sans.bvf

The XP UI face: a stand-in for Tahoma 8 pt at 96 DPI (11 px), regular and bold, at 1× (11 px)
and 2× (22 px). XP renders this text 1-bit with TrueType hinting (no grayscale antialiasing),
so the strikes are `--bits 1`.

- **License:** Apache License 2.0. See
  [LICENSE-Apache-2.0-DroidSans.txt](../../crates/bevel-fonts/licenses/LICENSE-Apache-2.0-DroidSans.txt).
- **Copyright:** Digitized data copyright © 2007, Google Corporation. The AOSP font
  distribution also carries "Copyright (c) 2005-2008, The Android Open Source Project".
- **Source:** Droid Sans from the Android Open Source Project, tag `android-4.4_r1`:
  - `https://android.googlesource.com/platform/frameworks/base/+/refs/tags/android-4.4_r1/data/fonts/DroidSans.ttf?format=TEXT`
    (the URL returns base64; the hash is of the decoded TTF), SHA-256
    `f51b88945f4c1b236f44b8d55a2d304316869127e95248c435c23f1e4142a7db`.
  - `https://android.googlesource.com/platform/frameworks/base/+/refs/tags/android-4.4_r1/data/fonts/DroidSans-Bold.ttf?format=TEXT`,
    decoded SHA-256
    `2f529a3e60c007979d95d29794c3660694217fb882429fb33919d2245fe969e9`.
- **Modifications (2026-12-12):** the base64 payloads were decoded to TTF, subset to WGL4,
  rasterized by `tools/fontgen` with the mono hinting target at ppem 11 and 22 and thresholded
  to 1-bit coverage, and the family name changed from "Droid Sans" to "bevel XP Sans". The
  outlines are not retained. This is the statement of changes required by Apache-2.0 §4(b).
  The rename also avoids suggesting that the file is the upstream Droid Sans or that Google
  endorses bevel.
- **Rebuild:**
  ```sh
  cargo run -p fontgen -- ttf --family "bevel XP Sans" --size 8 --scales 1,2 \
      --ppem 11,22 --bits 1 --charset wgl4 \
      DroidSans.ttf DroidSans-Bold.ttf -o crates/bevel-fonts/fonts/bevel-xp-sans.bvf
  ```
  Output SHA-256 `fa3cfcbe2bc0a61d5d0c001ab67f10a77070e559ac08380831a35db6b6236a36`
  (84,441 bytes). Each 1× and 2× strike has 560 glyphs; Droid Sans lacks 90 of WGL4's 650
  characters (arrows, U+221F/U+2229/U+2261, box drawing, blocks and geometric symbols).
  Latin, Greek, Cyrillic and punctuation, including all characters used by the UI, are
  present.
- **Measured 1× regular:** 13 px cell, 11 px ascent, cap height 8 px, x-height 6 px, 1 px
  stems. Ink widths (advance sums in parentheses) are File 13 (15), Edit 16 (18), Format 33
  (35), View 22 (23), Help 20 (22). XP's Tahoma measures File 15, Edit 17, Format 33, View 21,
  Help 20 ink; Droid is 99.6% of Tahoma's total width. Bold is ~91.5% wide with 2 px stems.

Apache-2.0 does not require a rename and has no Reserved Font Name; the new name is a
trademark/attribution choice, not a license condition.

## bevel-vista-sans.bvf

The Vista dialog/control face: a stand-in for Tahoma 8 pt at 96 DPI (11 px), regular and bold,
at 1× (11 px) and 2× (22 px). Vista draws this text with ClearType, so the strikes approximate
the capture's six-level per-channel ramp in grayscale: unhinted outlines (ClearType hints to a
3× horizontal grid, which keeps stems at fractional positions) with a fitted gamma/contrast
curve. The horizontal subpixel filter itself is not modeled; the grayscale curve is described
below and in `docs/themes.md`. Captions and menus do not use this face: Vista draws
them in Segoe UI 9 pt, which `bevel-ui-sans.bvf` supplies.

- **License:** Apache License 2.0. See
  [LICENSE-Apache-2.0-DroidSans.txt](../../crates/bevel-fonts/licenses/LICENSE-Apache-2.0-DroidSans.txt).
- **Copyright:** Digitized data copyright © 2007, Google Corporation. The AOSP font
  distribution also carries "Copyright (c) 2005-2008, The Android Open Source Project".
- **Source:** the same pinned Droid Sans faces as `bevel-xp-sans.bvf` (AOSP
  `android-4.4_r1`): `DroidSans.ttf` SHA-256
  `f51b88945f4c1b236f44b8d55a2d304316869127e95248c435c23f1e4142a7db` and
  `DroidSans-Bold.ttf` `2f529a3e60c007979d95d29794c3660694217fb882429fb33919d2245fe969e9`.
- **Modifications (2026-12-13):** subset to WGL4, rasterized by `tools/fontgen` at ppem 11
  and 22 with the unhinted 8-bit grayscale path and the fitted Vista curve, and the family
  name changed from "Droid Sans" to "bevel Vista UI Sans". The outlines are not retained.
  This is the statement of changes required by Apache-2.0 §4(b). The rename also avoids
  suggesting that the file is the upstream Droid Sans or that Google endorses bevel.
- **Rebuild:**
  ```sh
  cargo run -p fontgen -- ttf --family "bevel Vista UI Sans" --size 8 --scales 1,2 \
      --ppem 11,22 --bits 8 --hint none --gamma 0.783 --darken 0.86 \
      --charset wgl4 DroidSans.ttf DroidSans-Bold.ttf -o crates/bevel-fonts/fonts/bevel-vista-sans.bvf
  ```
  Output SHA-256 `6c06b0d70495f8c18ef365d3501dd8760c2e098c0ad6a4a2f5eeb06ee37553bd`
  (319,022 bytes). Each 1× and 2× strike has 560 glyphs; Droid Sans lacks 90 of WGL4's 650
  characters (arrows, U+221F/U+2229/U+2261, box drawing, blocks and geometric symbols).
- **Measured 1× regular:** 13 px cell, 11 px ascent, cap height 8 px, x-height 6 px, 1 px
  stems. Regular advances are File 17, Edit 19, Format 35, View 23, Help 23 px; bold is
  18/21/39/25/24. The Vista mouse-properties label line "Select this check box to make the
  button on the" measures 216 px in the reference and 213 px with this strike, and the
  checkbox caption 181 vs 184 px. The 2× strikes use the same unhinted outlines and curve;
  their advances are not exactly double because the outline is rasterized at 22 px and not
  hinted.
- **Vista curve.** `--hint none` removes whole-pixel grid fitting. `--gamma 0.783
  --darken 0.86` is the grayscale equivalent of the capture's six-level ClearType ramp:
  binned log-log regression of the capture's text luminance against the strike's coverage
  over the ten Vista lookalike cases gives `alpha^0.7828 × 0.8595`. It lifts the low and mid
  edge coverage and scales full ink to 86%, matching the capture's average text luminance.
  The mean lookalike error over `vista-*` is 10.017 with this curve, 10.148 unhinted without
  it, and 10.225 with the old hinted strikes (0–255 scale, after the Edit-inset fix below).
  Stronger `--gamma`/`--darken` values score lower only by thinning the text against the
  capture's wider ClearType stems; they were rejected as overfitting. Stem darkening
  (`--darken 1.08`) was measured too and raised the mean to 10.286.

## bevel-ui-sans.bvf

The Vista UI face: a stand-in for Segoe UI 9 pt at 96 DPI (12 px), regular and bold, at 1×
(12 px) and 2× (24 px). Vista uses ClearType; like `bevel-vista-sans.bvf` the strikes are
unhinted 8-bit grayscale with the fitted gamma/contrast curve.

- **License:** SIL Open Font License 1.1, with Reserved Font Name "Selawik". See
  [LICENSE-OFL-1.1-Selawik.txt](../../crates/bevel-fonts/licenses/LICENSE-OFL-1.1-Selawik.txt).
- **Copyright:** © 2015 Microsoft Corporation (www.microsoft.com), with Reserved Font Name
  Selawik. Selawik is a trademark of Microsoft Corporation in the United States and/or other
  countries.
- **Source:** Selawik 1.01 release,
  `https://github.com/microsoft/Selawik/releases/download/1.01/Selawik_Release.zip`
  (SHA-256 `3f62c51e05e3b5a1e6241cf92a371f0be2ea1183aa87b30718bbd40832a8d423`), from which
  `selawk.ttf` has SHA-256
  `e9d98518d8ac2817782a9a382430463a2e0793ea68350b695bb727d9a830ee1c` and `selawkb.ttf`
  `f0db5e174a90e0956ad7d2844bdca1d5e6da92ec65b2c04e57ba9b180668c904`.
- **Modifications (2026-12-13):** subset to WGL4, rasterized by `tools/fontgen` at ppem 12
  and 24 with unhinted 8-bit coverage and the fitted Vista curve, and the family name changed
  from "Selawik" to "bevel UI Sans". OFL FAQ 2.2 treats format conversion as creating a
  Modified Version, and OFL-1.1 §3 forbids a Modified Version from using the Reserved Font
  Name, hence "bevel UI Sans, derived from Selawik" rather than "Selawik".
- **Rebuild:**
  ```sh
  cargo run -p fontgen -- ttf --family "bevel UI Sans" --size 9 --scales 1,2 \
      --ppem 12,24 --bits 8 --hint none --gamma 0.783 --darken 0.86 \
      --charset wgl4 selawk.ttf selawkb.ttf -o crates/bevel-fonts/fonts/bevel-ui-sans.bvf
  ```
  Output SHA-256 `6537881046a0e42d580bf9696d5155aa6e1947a01d0410af0fdfe6bea416eead`
  (207,450 bytes). Each strike has 324 glyphs: Selawik 1.01 covers only 324 of WGL4's 650
  characters, so 326 (including Greek and Cyrillic) are missing and skipped. That is the
  upstream face's coverage, not a conversion error.
- **Measured 1×:** 16 px cell, 13 px ascent in both weights. Regular advances are File 18,
  Edit 20, Format 37, View 25, Help 25 px; bold 19/21/40/28/26. The 2× strikes are 32 px/26 px
  and use the same unhinted outlines and curve.

## bevel-caption-sans.bvf

The XP window-caption face: a stand-in for Trebuchet MS Bold 10 pt at 96 DPI (13 px), bold
only, at 1× (13 px) and 2× (26 px). It ships 8-bit coverage because the lossless XP Luna
caption is not pure 1-bit: its white glyph edges blend into the gradient, for example
(240,245,253), (226,230,244) and (169,194,243) beside the white strokes, with the
(10,24,131) drop shadow one pixel down and right.

- **License:** SIL Open Font License 1.1. See
  [LICENSE-OFL-1.1-FiraSans.txt](../../crates/bevel-fonts/licenses/LICENSE-OFL-1.1-FiraSans.txt). OFL-1.1 declares no Reserved
  Font Name for this release.
- **Copyright:** Digitized data copyright 2012-2016, The Mozilla Foundation and Telefonica
  S.A.
- **Source:** Fira Sans Bold v4.203 from `google/fonts` commit
  `ed7143b8f0c9587f9dcfbcdf5b34ec1a7bc07fca` (the commit that added 4.203), pinned rather
  than `main`:
  `https://raw.githubusercontent.com/google/fonts/ed7143b8f0c9587f9dcfbcdf5b34ec1a7bc07fca/ofl/firasans/FiraSans-Bold.ttf`,
  SHA-256 `a4d8e149ecdd4874a0726eb0af894488b3b31c423d6b0017c8f415ed1b795b45`.
- **Modifications (2026-12-12):** subset to WGL4, rasterized by `tools/fontgen` at ppem 13
  and 26 with hinted 8-bit coverage, bold only, and the family name changed from "Fira Sans"
  to "bevel Caption Sans". "Fira Sans" is a Mozilla trademark, so the rename is a trademark
  caution, not an OFL obligation (this release has no Reserved Font Name).
- **Rebuild:**
  ```sh
  cargo run -p fontgen -- ttf --family "bevel Caption Sans" --size 10 --scales 1,2 \
      --ppem 13,26 --bits 8 --charset wgl4 \
      FiraSans-Bold.ttf -o crates/bevel-fonts/fonts/bevel-caption-sans.bvf
  ```
  Output SHA-256 `9c3b5a2e144d6b3ee609151401345e1ba168f2be00fdcc54de9389f865376610`
  (217,574 bytes). Each strike has 556 glyphs; Fira Sans Bold lacks 94 of WGL4's 650
  characters (mostly box drawing, blocks and legacy symbols).
- **Measured 1× bold:** 16 px cell, 13 px ascent. Advances are File 21, Edit 24, Format 42,
  View 28, Help 28 px; the 2× strikes are 32 px/25 px.

## bevel-arial-metric.bvf

The client GUI face for Arial: Liberation Sans at the Endless Online client's Arial point
sizes (6, 7, 8, 9, 10, 16 and 20 pt at 96 DPI), regular and bold, at 1× (96 DPI), in 1-bit
coverage with the mono hinting target. Liberation Sans is metric-compatible with Arial, so
the advances match Windows' Arial at the same size.

- **License:** SIL Open Font License 1.1, with Reserved Font Name "Liberation". See
  [LICENSE-OFL-1.1-Liberation.txt](../../crates/bevel-fonts/licenses/LICENSE-OFL-1.1-Liberation.txt).
- **Copyright:** Digitized data copyright © 2010 Google Corporation, with Reserved Font
  Arimo, Tinos and Cousine. Copyright © 2012 Red Hat, Inc., with Reserved Font Name
  Liberation.
- **Source:** the official Liberation Fonts 2.1.5 release archive,
  `liberation-fonts-ttf-2.1.5.tar.gz` from
  `https://github.com/liberationfonts/liberation-fonts/files/7261482/liberation-fonts-ttf-2.1.5.tar.gz`
  (release tag `2.1.5`), SHA-256
  `7191c669bf38899f73a2094ed00f7b800553364f90e2637010a69c0e268f25d0`. From it:
  - `LiberationSans-Regular.ttf`, SHA-256
    `76d04c18ea243f426b7de1f3ad208e927008f961dc5945e5aad352d0dfde8ee8`.
  - `LiberationSans-Bold.ttf`, SHA-256
    `788abee4c806d660e8aee46689dd8540cd4bb98da03dcc9d171ce3efd99a9173`.
  - `LICENSE`, SHA-256
    `93fed46019c38bbe566b479d22148e2e8a1e85ada614accb0211c37b2c61c19b`.
- **Modifications (2026-12-29):** subset to WGL4, rasterized by `tools/fontgen` at the
  Windows `lfHeight` pixel sizes 8, 9, 11, 12, 13, 21 and 27 px (6/7/8/9/10/16/20 pt),
  1-bit with mono hinting, and the family name changed from "Liberation Sans" to "bevel
  Metric Sans". OFL-1.1 §3 forbids a Modified Version from using the Reserved Font Name
  "Liberation"; the new name also avoids using the Arial trademark as branding. The
  outlines are not retained.
- **Rebuild:**
  ```sh
  cargo run -p fontgen -- ttf --family "bevel Metric Sans" --size 6,7,8,9,10,16,20 \
      --scales 1 --ppem 8,9,11,12,13,21,27 --bits 1 --charset wgl4 \
      LiberationSans-Regular.ttf LiberationSans-Bold.ttf -o crates/bevel-fonts/fonts/bevel-arial-metric.bvf
  ```
  Output SHA-256 `ee2330caa599d2cb7a0fec1e8abbf91a7293c62035e6c603705283c3c49630df`
  (316,507 bytes). Each of the 14 strikes has all 650 WGL4 characters and no kerning pairs.
- **Measured against the reference captures:** over all 11,793 `kind = "text"` records in
  `target/gui-reference` and `target/gui-reference-0.0.28` (Arial 7/9/10/16/20 pt), the
  width delta is 0 px on every record (average and worst 0). The Windows Arial cells are
  7 pt 12/9, 8 pt 14/11, 9 pt 15/12, 10 pt 16/13, 16 pt 24/19 and 20 pt 32/26 px
  (height/ascent; bold is 11/9 at 7 pt and 32/25 at 20 pt); these strikes are 11/9, 13/10,
  14/11, 15/12, 24/20 and 31/25 for both weights, so the line cell is at most 1 px shorter
  (and the ascent at 16 pt is 1 px taller). Bold is the real Liberation Sans Bold face
  (Windows Arial bold has no synthetic overhang). MS Sans Serif
  (`wine-ms-sans-serif.bvf`) is unchanged and exact: 7 pt maps to the 8 pt strike, 8/10/12
  pt heights are 13/16/20 px and all widths match with 0 px delta; GDI synthetic bold
  (advance +1 px per glyph, overhang +1 px per string) matches the four bold help-heading
  records in the 0.0.28 capture exactly.

## bevel-mono.bvf

The fixed-width document/editor face: a stand-in for Courier New 10 pt at 96 DPI (13 px
em, 8 px cell), used by Notepad-style `Memo` documents and the IDE's code panes. It is
Cousine, which is metric-compatible with Courier New: a 0.6 em advance and the same 1.133 em
line metrics. Two sizes (8 and 10 pt), regular and bold, at 1× (96 DPI) and 2× (192 DPI),
hinted with the mono target and thresholded to 1-bit coverage for the XP and classic look.

- **License:** SIL Open Font License 1.1. See
  [LICENSE-OFL-1.1-Cousine.txt](../../crates/bevel-fonts/licenses/LICENSE-OFL-1.1-Cousine.txt). The release declares no
  Reserved Font Name; "Cousine" is a trademark of Google (the face's nameID 7 says so), so
  the converted family is named "bevel Mono" rather than "Cousine".
- **Copyright:** Copyright 2026 The Cousine Project Authors
  (<https://github.com/googlefonts/cousine>).
- **Source:** Cousine from Google Fonts, pinned to commit
  `ab75f7cf3e87c9ba8663f431f2ee4279c6406ee3` (2026), at `ofl/cousine/`:
  - `https://raw.githubusercontent.com/google/fonts/ab75f7cf3e87c9ba8663f431f2ee4279c6406ee3/ofl/cousine/Cousine-Regular.ttf`,
    SHA-256 `1da22250675fc4c42fcf3a9736c44bc0570516105331443b663fd5cfbd1412fe`.
  - `https://raw.githubusercontent.com/google/fonts/ab75f7cf3e87c9ba8663f431f2ee4279c6406ee3/ofl/cousine/Cousine-Bold.ttf`,
    SHA-256 `17c8a7245156d2253531c9e529474937b09d9f641c5ae7695c5e33f22822eef4`.
  - The license text at the same commit, SHA-256
    `b81c4d4dc0a9f72c9155e78187316e016e2012a8102468804173dc61468b906d`.
- **Modifications (2026-12-13):** subset to WGL4, rasterized by `tools/fontgen` at ppem
  11/22 (8 pt) and 13/26 (10 pt) with the mono hinting target and 1-bit thresholding, and the
  family name changed from "Cousine" to "bevel Mono". The source TTFs are not committed, like
  the other faces above; the outlines are not retained. The rename is a trademark caution,
  not an OFL obligation (this release names no Reserved Font Name).
- **Rebuild:**
  ```sh
  cargo run -p fontgen -- ttf --family "bevel Mono" --size 8,10 --scales 1,2 \
      --ppem 11,22,13,26 --bits 1 --charset wgl4 \
      Cousine-Regular.ttf Cousine-Bold.ttf -o crates/bevel-fonts/fonts/bevel-mono.bvf
  ```
  Output SHA-256 `2e49519e99cb16daa2e9db848ac41d27923fb9a24a217fa3572d3c254d2b9650`
  (199,359 bytes). Every strike has all 650 WGL4 characters and no kerning pairs (kerning is
  off, as fixed-pitch layout must not move a cell).
- **Measured 1× regular:** 8 px advance, 15 px cell, 11 px ascent, cap height 9 px, x-height
  7 px, 1 px stems. The 8 pt strike is 7 px advance, 13 px cell, 10 px ascent, cap 7, x-height
  6. The 2× strikes are drawn at twice the ppem (22 and 26 px), so the runtime's divide-by-two
  rounds them back to the same logical measurements (8 pt: 13 px advance and 25 px cell divide
  to 7 and 13).
- **Measured deltas against the captures:** XP Notepad's Lucida Console 10 pt advances 8 px
  and a document line of 46 characters is 371 px of ink; bevel Mono at 10 pt is 8 px and
  373 px. Lucida Console's cell is 13 px (line pitch 13) and its cap height 10 px; Courier
  New's line metrics give bevel Mono a 15 px cell and a 9 px cap. The 2 px pitch difference
  is the deliberate trade: Courier New metric compatibility matters most for the
  C++Builder 5/VS2002 editors, whose default is Courier New 10 pt, while Notepad's reference
  face is Lucida Console. The Notepad lookalikes set `Memo::line_pitch(13)` to the captured
  13 px pitch (the glyphs keep their 10 pt size), so the three lines align; the IDE keeps the
  face's 15 px line. The cap-height delta (9 vs 10) remains.

## bevel-mono-smooth.bvf

The same Cousine strikes with unhinted 8-bit grayscale coverage and the fitted Vista curve,
for Vista's ClearType document text. The Vista Notepad capture is ClearType subpixel text
(54 colors in the document area) while the XP and classic captures are pure 1-bit; measured
against the Vista capture, the unhinted curve lowers the mean error of the three Notepad
cases from 5.66/6.17/5.35 to 4.96/5.83/5.04 (0–255 scale, after the Edit-inset fix). The
horizontal subpixel filter itself is not modeled. Rebuild it with the same inputs, the
family name "bevel Mono Smooth", `--hint none --gamma 0.783 --darken 0.86`:

```sh
cargo run -p fontgen -- ttf --family "bevel Mono Smooth" --size 8,10 --scales 1,2 \
    --ppem 11,22,13,26 --bits 8 --hint none --gamma 0.783 --darken 0.86 \
    --charset wgl4 Cousine-Regular.ttf Cousine-Bold.ttf -o crates/bevel-fonts/fonts/bevel-mono-smooth.bvf
```

Output SHA-256 `a1b1c33098f76759cd331b134c1a60c04767592e18c3436c9452287e1d7b59d4`
(804,140 bytes). The 10 pt 1× advances stay 8 px and the 15 px cell/11 px ascent; unhinted
ink is one pixel shorter than the hinted face (cap 8 vs 9, x-height 6 vs 7), which matches
the capture's thinner Lucida-style strokes better. The 2× strikes use the same settings.

## wine-ms-sans-serif.bvf

A replacement for the Windows bitmap font MS Sans Serif (8, 10 and 12 pt at 96 DPI;
13, 16 and 20 px), used by bevel's Classic theme and by XP dialogs that use "MS Shell Dlg".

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
- **Rebuild:** `cargo run -p fontgen -- sserife.fon assets/fonts/wine-ms-sans-serif.bvf`
  (output SHA-256 `4bef598dcdc60c1a7857221092cae77fad0a41aa4efb5934d150130eb11ad95e`).
- **Corresponding source:** the Wine source above (`fonts/ms_sans_serif.sfd` and the build
  rules that produce `sserife.fon`) plus `tools/fontgen` in this repository.

If you modify this font, it stays under the LGPL and you must make your changes available
under it too.
