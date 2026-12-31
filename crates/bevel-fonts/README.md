# bevel-fonts

Freely licensed pre-drawn `.bvf` font strikes for [bevel](../bevel) apps, as `&'static [u8]`
constants. No dependency on bevel and no LGPL Wine face: the Classic and XP "MS Sans Serif"
roles use the free `bevel Classic Sans` (Liberation Sans) face.

Enable one Cargo feature per face so the app embeds only the bytes it uses:

| Feature | Constant | Family | Size | License |
|---|---|---|---|---|
| `classic-sans` | `CLASSIC_SANS` | bevel Classic Sans | 8 pt, regular/bold, 1×/2×, 1-bit | OFL-1.1 (Liberation Sans) |
| `xp-sans` | `XP_SANS` | bevel XP Sans | 8 pt, regular/bold, 1×/2×, 1-bit | Apache-2.0 (Droid Sans) |
| `caption-sans` | `CAPTION_SANS` | bevel Caption Sans | 10 pt, bold, 1×/2×, 8-bit | OFL-1.1 (Fira Sans) |
| `vista-sans` | `VISTA_SANS` | bevel Vista UI Sans | 8 pt, regular/bold, 1×/2×, 8-bit | Apache-2.0 (Droid Sans) |
| `ui-sans` | `UI_SANS` | bevel UI Sans | 9 pt, regular/bold, 1×/2×, 8-bit | OFL-1.1 (Selawik) |
| `arial-metric` | `ARIAL_METRIC` | bevel Metric Sans | 6/7/8/9/10/16/20 pt, regular/bold, 1×, 1-bit | OFL-1.1 (Liberation Sans) |
| `mono` | `MONO` | bevel Mono | 8/10 pt, regular/bold, 1×/2×, 1-bit | OFL-1.1 (Cousine) |
| `mono-smooth` | `MONO_SMOOTH` | bevel Mono Smooth | 8/10 pt, regular/bold, 1×/2×, 8-bit | OFL-1.1 (Cousine) |

`all` enables every face; `default` enables none.

## Licenses

The crate's own code is MIT (see `LICENSE`). The faces are separate works:

- `LICENSE_APACHE_2_0_DROID_SANS` — Apache-2.0 with the Droid Sans copyright notice.
- `LICENSE_OFL_1_1_SELAWIK` — OFL-1.1 with the Selawik Reserved Font Name notice.
- `LICENSE_OFL_1_1_FIRA_SANS` — OFL-1.1 with the Fira Sans copyright notice.
- `LICENSE_OFL_1_1_LIBERATION` — OFL-1.1 with the Liberation Reserved Font Name notice.
- `LICENSE_OFL_1_1_COUSINE` — OFL-1.1 with the Cousine copyright notice.

An app that embeds a face must ship that face's license text and notices. The texts are
also offered as `LICENSE_*` constants, `Face::license`, `license_texts(&faces)` and
`embedded_license_notices()` for an About box or a license file. The full provenance, input
hashes and rebuild commands live in the repository's
[font documentation](https://github.com/sorokya/bevel/blob/master/assets/fonts/README.md);
the license texts are also in `licenses/` in the package.
