# Bevel Reports

An original 2002-era banded report designer and print previewer built entirely on bevel, in
the spirit of the report components that shipped with the rapid-application tools of the time
and the Crystal-style designers of the era. The name, report, dataset, artwork and every glyph
are original; no report product's bitmap, icon, logo or sample report is copied.

```sh
cargo run -p reports
cargo run -p reports -- --theme=xp
```

## What it shows

- **The window**: File / Edit / View / Insert / Format / Report / Help menus, a standard
  toolbar (New, Open, Save, Print, Preview, Cut, Copy, Paste, Undo, Redo), a component toolbar
  (Pointer, Label, DB Field, Expression, System Data, Shape, Image, Rich Text, Child Band,
  Group Band), a report tree at the left with the Object Inspector under it, the design page
  in the centre and a three-panel status bar.
- **The design page**: a white A4 page at 96 DPI on a `#808080` workspace with a drop shadow,
  centimetre or inch rulers, dotted page-margin guides and seven stacked bands: Page Header,
  Title, Column Header, Detail, Group Footer, Summary and Page Footer. Every band has a
  coloured two-letter label tab at its left edge, an 8 px dotted grid and a three-pixel
  splitter at its bottom edge.
- **Components**: choose a component-toolbar button, then click a band to place it. Click to
  select (eight 5×5 black handles), drag to move, drag a handle to resize; Alt bypasses the
  8 px snap. Delete removes the selected component. The Insert menu and the toolbox share
  the same one-shot placement.
- **The data**: a deterministic fake Orders table — 40 rows in four customer groups (Aurora
  Supply, Bluewave Ltd, Cedar & Pine, Delta Systems). DB Field components bind to OrderNo,
  Customer, Date or Amount; Expression components show `SUM(Amount)` and `COUNT`; System Data
  components show the page number, the print date and "Page n of m". The demo's clock is fixed
  at 17 May 2002 so every run is identical.
- **The preview**: Report → Preview (F9 or the toolbar) opens the print-preview window
  maximized over the designer's work area, with a toolbar for Zoom to fit / 100% / Zoom width,
  First / Prior / Next / Last, Print and Close. Each page is rasterized once at 100% and
  uploaded to a `Viewport`, whose linear sampler scales the whole page — text included — for
  Fit and Zoom width; at 100% the viewport and the raster are the same size, so the page is
  pixel-identical. The raster is cached until the report or page changes; zooming reuses it.
  Pages are rendered from the bands: the title once, the page header and column header on
  every page, a group header and footer per customer, the detail rows paginated across pages,
  the summary on the last page and the page footer on every page. The status bar shows the
  page count.
- **Properties**: selecting a band or component fills the Object Inspector with Name, Left,
  Top, Width, Height, Caption/DataField/Expression/SystemData, Font, Size, Bold, Italic,
  Alignment, AutoSize and Frame. Edits update the page at once; AutoSize measures the caption
  with the UI face.
- **Report settings**: Report → Report Settings opens the tabbed dialog with Paper (A4 or
  Letter), Orientation, Margins, Columns and Title/page numbering. Landscape swaps the paper's
  width and height, margins move the printable area and every band with it, and the title edit
  changes the Title band's label.

## Keys

| Key | Action |
|---|---|
| F9 | Print preview |
| Delete | Delete the selected component |
| Alt while dragging | Do not snap to the 8 px grid |
| Alt+letter | Menus and accelerators |

## Theme fonts

bevel is MIT and ships no font data. This example enables `theme-xp` and `theme-vista` and loads
the strikes from `crates/bevel-fonts/fonts/` (`bevel-xp-sans.bvf`, `bevel-ui-sans.bvf`,
`bevel-vista-sans.bvf`, `bevel-caption-sans.bvf`). Native builds search `$BEVEL_FONTS`, the
current directory's `crates/bevel-fonts/fonts/`, the workspace's `crates/bevel-fonts/fonts/`, and the executable's
`crates/bevel-fonts/fonts/` or `fonts/`; a missing family falls back to MS Sans Serif and is logged. The
browser build embeds the same strikes. **Distribution:** shipping the app means shipping the
strikes' licences (Apache-2.0 for the XP face, OFL-1.1 for the Vista and caption faces); see
`assets/fonts/README.md`.

The View → Theme submenu cycles Classic → XP → Vista, or pick a start-up theme with
`--theme=classic|xp|vista`, `BEVEL_REPORTS_THEME`, or (in the browser) `?theme=xp`.

## Limits the demo keeps

The page is a Canvas, not bevel's `DesignSurface`: a report is a stack of independently
resizable bands with rulers, margin guides and label tabs, while `DesignSurface` paints one
framed form client. The example reuses the measured designer conventions instead — the 8 px
grid and snap, the 5×5 solid handles, the rubber-band-style dots and Alt to bypass snapping.

The Columns setting draws the column guides on the page; detail rows stay in the first column.
Font family, size and italic are recorded and shown in the Object Inspector, but the raster
uses one face and only realises bold. Child Band and Group Band are placeholders on the page;
the demo's grouping is fixed to Customer.

The preview's offscreen raster uses two small additions to bevel: `Font::line_size` and
`Font::render_line` measure and rasterize one line of the app's own face into an image
(transparent coverage), and `FormBuilder::maximized` opens a form filling its work area. The
page raster is drawn by the example and sampled by a `Viewport` renderer with wgpu; no
report-specific code enters the library.

## Tests

`cargo test -p reports` drives the designer through the harness: band stacking from the top
margin to the printable width, placing a label on the Detail band with the component toolbar,
moving and resizing it, the band splitter pushing the bands below, binding a DB Field and
resolving it from the dataset, the preview's page count and pagination (four group headers and
footers, 40 detail rows, one title, the summary on the last page), Next/Last/Prior/First
navigation, the Landscape settings change, property edits to band and component geometry, and
the preview toolbar's measured browser point. Snapshots cover the designer in Classic, XP and
Vista, preview page 1 and the last page in Classic, and Report Settings in Classic.
`cargo xtask web-test` runs the browser spec, which opens the designer and its preview.
