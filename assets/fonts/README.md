# Fonts

These fonts are **not part of the `bevel` crate** (which is MIT) and are not published with
it. They are used by the examples and are licensed separately, as described below.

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
cargo run -p fontgen -- sserife.fon wine-ms-sans-serif.bvf
```

TrueType/OpenType inputs are rasterized with the font's own TrueType bytecode when it has any,
falling back to the automatic hinter when it does not. `--size` takes the point sizes at
96 DPI; `--scales 1,2` emits 96 DPI and 192 DPI strikes of the same point size. The weight of
each input comes from its OS/2 table, so a regular and a bold face merge into one family file:

```sh
cargo run -p fontgen -- ttf --family "bevel UI Sans" --size 9 --scales 1,2 \
    --charset wgl4 regular.ttf bold.ttf -o bevel-ui-sans.bvf
```

`--bits 1` (or `--mono`) hints with the mono target (`RasterTarget::Mono`, strong horizontal
and vertical grid-fitting) and thresholds the grayscale mask at 50%, which is how Windows XP's
1-bit TrueType-hinted UI text behaves. `--bits 8` is the default grayscale coverage used by
the Vista and caption strikes.

`--ppem 11,22` overrides the `pt × 96 × scale / 72` pixels-per-em calculation, one value per
`--scales` entry. It exists so a 2× strike can be exactly twice the 1× ppem: 8 pt at 96 DPI is
11.3 px (rounded to 11), while 8 pt at 192 DPI is 22.7 px and would otherwise round to 21.
Each shipped family below records the exact `--ppem` it used.

`--charset wgl4` keeps only the 650-character Windows Glyph List 4 that Windows UI fonts of
the XP era covered; `--charset latin1` keeps printable Latin-1 (U+0020–U+007E and
U+00A0–U+00FF). `--chars <file>` takes a custom set: `#` starts a comment and tokens are
separated by whitespace or commas; each token is one character or a hexadecimal code point
(`U+00E9`, `0x00e9` or `00E9`). Characters the source face does not have are skipped and the
converter prints how many of the requested set were missing, per strike. All four new XP and
Vista strikes are subset to WGL4 to keep the embedded data small.

`--kern` includes the face's legacy `kern` table (format 0) when it has one. It is off by
default because Windows UI text rarely shows a visible difference at 8–9 pt. Fonts whose only
kerning lives in `GPOS` currently produce no table.

TrueType outlines are y-up while the rasterizer is y-down, so `fontgen` mirrors each glyph's
mask rows before storing it; `.bvf` bitmaps are top-down in every strike, matching the classic
`.fon` conversion.

Run `cargo run -p fontgen -- --help` for the full option list. Every shipped `.bvf` below
records the exact command that rebuilds it.

## Distribution obligation

The `.bvf` files are separate works, not part of bevel's MIT source. **An app that embeds a
strike must ship that strike's license text with its program** and keep the copyright and
attribution notices. The licenses are:

| Strike | License | License text |
|---|---|---|
| `bevel-xp-sans.bvf` | Apache License 2.0 | [LICENSE-Apache-2.0-DroidSans.txt](LICENSE-Apache-2.0-DroidSans.txt) |
| `bevel-vista-sans.bvf` | Apache License 2.0 | [LICENSE-Apache-2.0-DroidSans.txt](LICENSE-Apache-2.0-DroidSans.txt) |
| `bevel-ui-sans.bvf` | SIL Open Font License 1.1 | [LICENSE-OFL-1.1-Selawik.txt](LICENSE-OFL-1.1-Selawik.txt) |
| `bevel-caption-sans.bvf` | SIL Open Font License 1.1 | [LICENSE-OFL-1.1-FiraSans.txt](LICENSE-OFL-1.1-FiraSans.txt) |
| `wine-ms-sans-serif.bvf` | LGPL-2.1-or-later | [LICENSE-Wine-fonts.txt](LICENSE-Wine-fonts.txt) |

Apache-2.0 also asks that modified files carry a prominent notice that they were changed; the
changes are listed in the family sections below. For the LGPL Wine face, an app that
distributes the strike must additionally offer the corresponding source: Wine's
`fonts/ms_sans_serif.sfd` and the rules that build `sserife.fon`, plus `tools/fontgen` in this
repository. The Apache-2.0 and OFL faces do not require a source offer, but the conversion is
reproducible with the commands and input hashes below anyway.

## bevel-xp-sans.bvf

The XP UI face: a stand-in for Tahoma 8 pt at 96 DPI (11 px), regular and bold, at 1× (11 px)
and 2× (22 px). XP renders this text 1-bit with TrueType hinting (no grayscale antialiasing),
so the strikes are `--bits 1`.

- **License:** Apache License 2.0. See
  [LICENSE-Apache-2.0-DroidSans.txt](LICENSE-Apache-2.0-DroidSans.txt).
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
      DroidSans.ttf DroidSans-Bold.ttf -o bevel-xp-sans.bvf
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
at 1× (11 px) and 2× (22 px). Vista draws this text with ClearType-style smoothing, so the
strikes are 8-bit grayscale coverage (the horizontal subpixel filter itself is not modelled).
Captions and menus do not use this face: Vista draws them in Segoe UI 9 pt, which
`bevel-ui-sans.bvf` supplies.

- **License:** Apache License 2.0. See
  [LICENSE-Apache-2.0-DroidSans.txt](LICENSE-Apache-2.0-DroidSans.txt).
- **Copyright:** Digitized data copyright © 2007, Google Corporation. The AOSP font
  distribution also carries "Copyright (c) 2005-2008, The Android Open Source Project".
- **Source:** the same pinned Droid Sans faces as `bevel-xp-sans.bvf` (AOSP
  `android-4.4_r1`): `DroidSans.ttf` SHA-256
  `f51b88945f4c1b236f44b8d55a2d304316869127e95248c435c23f1e4142a7db` and
  `DroidSans-Bold.ttf` `2f529a3e60c007979d95d29794c3660694217fb882429fb33919d2245fe969e9`.
- **Modifications (2026-12-13):** subset to WGL4, rasterized by `tools/fontgen` at ppem 11
  and 22 with the hinted 8-bit grayscale path, and the family name changed from "Droid Sans"
  to "bevel Vista UI Sans". The outlines are not retained. This is the statement of changes
  required by Apache-2.0 §4(b). The rename also avoids suggesting that the file is the
  upstream Droid Sans or that Google endorses bevel.
- **Rebuild:**
  ```sh
  cargo run -p fontgen -- ttf --family "bevel Vista UI Sans" --size 8 --scales 1,2 \
      --ppem 11,22 --bits 8 --charset wgl4 \
      DroidSans.ttf DroidSans-Bold.ttf -o bevel-vista-sans.bvf
  ```
  Output SHA-256 `29af6f99df0b687c2acae0efd767286f555db23f9e9a44ca80a9ee91e34ca405`
  (307,882 bytes). Each 1× and 2× strike has 560 glyphs; Droid Sans lacks 90 of WGL4's 650
  characters (arrows, U+221F/U+2229/U+2261, box drawing, blocks and geometric symbols).
- **Measured 1× regular:** 13 px cell, 11 px ascent, cap height 8 px, x-height 6 px, 1 px
  stems. Advances are File 17, Edit 19, Format 35, View 23, Help 23 px (the grayscale hinter
  rounds 1–2 px wider than the 1-bit XP strike's 15/18/35/23/22). The Vista mouse-properties
  label line "Select this check box to make the button on the" measures 216 px in the
  reference and 213 px with this strike, and the checkbox caption 181 vs 184 px. The 2×
  strikes are exactly double.

## bevel-ui-sans.bvf

The Vista UI face: a stand-in for Segoe UI 9 pt at 96 DPI (12 px), regular and bold, at 1×
(12 px) and 2× (24 px). Vista uses smoothed text, so the strikes keep 8-bit grayscale coverage.

- **License:** SIL Open Font License 1.1, with Reserved Font Name "Selawik". See
  [LICENSE-OFL-1.1-Selawik.txt](LICENSE-OFL-1.1-Selawik.txt).
- **Copyright:** © 2015 Microsoft Corporation (www.microsoft.com), with Reserved Font Name
  Selawik. Selawik is a trademark of Microsoft Corporation in the United States and/or other
  countries.
- **Source:** Selawik 1.01 release,
  `https://github.com/microsoft/Selawik/releases/download/1.01/Selawik_Release.zip`
  (SHA-256 `3f62c51e05e3b5a1e6241cf92a371f0be2ea1183aa87b30718bbd40832a8d423`), from which
  `selawk.ttf` has SHA-256
  `e9d98518d8ac2817782a9a382430463a2e0793ea68350b695bb727d9a830ee1c` and `selawkb.ttf`
  `f0db5e174a90e0956ad7d2844bdca1d5e6da92ec65b2c04e57ba9b180668c904`.
- **Modifications (2026-12-12):** subset to WGL4, rasterized by `tools/fontgen` at ppem 12
  and 24 with hinted 8-bit coverage, and the family name changed from "Selawik" to "bevel UI
  Sans". OFL FAQ 2.2 treats format conversion as creating a Modified Version, and OFL-1.1 §3
  forbids a Modified Version from using the Reserved Font Name, hence "bevel UI Sans, derived
  from Selawik" rather than "Selawik".
- **Rebuild:**
  ```sh
  cargo run -p fontgen -- ttf --family "bevel UI Sans" --size 9 --scales 1,2 \
      --ppem 12,24 --bits 8 --charset wgl4 \
      selawk.ttf selawkb.ttf -o bevel-ui-sans.bvf
  ```
  Output SHA-256 `7d6412c7a4a2e19494c6482c174f12cb1dd75ac7bca0538e58c71b55deecf296`
  (195,902 bytes). Each strike has 324 glyphs: Selawik 1.01 covers only 324 of WGL4's 650
  characters, so 326 (including Greek and Cyrillic) are missing and skipped. That is the
  upstream face's coverage, not a conversion error.
- **Measured 1×:** 16 px cell, 13 px ascent in both weights. Regular advances are File 19,
  Edit 21, Format 39, View 26, Help 25 px; bold 22/25/45/29/28. The 2× strikes are 32 px/26 px.

## bevel-caption-sans.bvf

The XP window-caption face: a stand-in for Trebuchet MS Bold 10 pt at 96 DPI (13 px), bold
only, at 1× (13 px) and 2× (26 px). It ships 8-bit coverage because the lossless XP Luna
caption is not pure 1-bit: its white glyph edges blend into the gradient, for example
(240,245,253), (226,230,244) and (169,194,243) beside the white strokes, with the
(10,24,131) drop shadow one pixel down and right.

- **License:** SIL Open Font License 1.1. See
  [LICENSE-OFL-1.1-FiraSans.txt](LICENSE-OFL-1.1-FiraSans.txt). OFL-1.1 declares no Reserved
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
      FiraSans-Bold.ttf -o bevel-caption-sans.bvf
  ```
  Output SHA-256 `9c3b5a2e144d6b3ee609151401345e1ba168f2be00fdcc54de9389f865376610`
  (217,574 bytes). Each strike has 556 glyphs; Fira Sans Bold lacks 94 of WGL4's 650
  characters (mostly box drawing, blocks and legacy symbols).
- **Measured 1× bold:** 16 px cell, 13 px ascent. Advances are File 21, Edit 24, Format 42,
  View 28, Help 28 px; the 2× strikes are 32 px/25 px.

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
- **Rebuild:** `cargo run -p fontgen -- sserife.fon wine-ms-sans-serif.bvf`
  (output SHA-256 `4bef598dcdc60c1a7857221092cae77fad0a41aa4efb5934d150130eb11ad95e`).
- **Corresponding source:** the Wine source above (`fonts/ms_sans_serif.sfd` and the build
  rules that produce `sserife.fon`) plus `tools/fontgen` in this repository.

If you modify this font, it stays under the LGPL and you must make your changes available
under it too.
