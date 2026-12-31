# Bevel Write

A 2002-era rich-text word processor built from bevel's common widgets, in the shape of the
stock word processor that shipped with Windows XP and Vista. The menus, glyphs, sample memo
and the name are original; no Microsoft name, icon or bitmap is used. The window's
measurements come from lossless reference captures, but its art is drawn from primitives.

```sh
cargo run -p writepad
```

View → Theme switches Classic, XP and Vista; start in another theme with `--theme=xp` or
`BEVEL_WRITEPAD_THEME=vista`.

## What it shows

- **The window**: File, Edit, View, Insert, Format and Help menus; a flat standard toolbar
  (New, Open, Save, Print, Print Preview, Find, Cut, Copy, Paste, Undo, Date/Time) with
  original 16×16 glyphs, tooltips, 8 px separators and no gripper; a format bar with a font
  list, a size list and a script list, Bold/Italic/Underline toggles, a color menu,
  Left/Center/Right alignment and Bullets; a ruler; the page and a status bar ("For Help,
  press F1", NUM/CAPS/SCRL lock panes and the theme's size grip). The lock panes come from
  `Ui::lock_keys`: exact in the browser, inferred from lock-key presses on the desktop (see
  [docs/themes.md](../../docs/themes.md)).
- **Measurements**: the toolbar and format bar are 28 px rows joined by full-width 2 px
  etched lines, toolbar cells are 23 px with 8 px separators, the font/size/script lists are
  160/50/120 px wide and 21 px high, the ruler is 19 px high with a white 12 px strip, 96 px
  inches and 12 px eighth ticks, and the status bar is 20 px. Ruler 0 sits 19 px into the
  window, exactly on the text's left edge; the page begins 5 px below the ruler in a 2 px
  sunken frame whose top/left colors are the capture's #aca899 and #716f64.
- **The editor**: paragraphs with alignment, left/right/first-line indents, bullets and tab
  stops, and runs with a face, point size, bold, italic, underline and color. Typing,
  selection (mouse drag, double-click a word, Shift+arrows), Backspace/Delete, Enter, Tab,
  Ctrl+B/I/U, Ctrl+L/E/R, Ctrl+A/C/X/V/Z and Ctrl+Home/End all work. Typing keeps its own
  style when the caret is between runs, and the format bar follows the caret.
- **The ruler**: a white scale strip with single-dot eighth ticks, short half-inch lines and
  inch numbers, draggable first-line, left and right indent markers, and tab-stop marks. Clicking the ruler adds an eighth-inch tab stop;
  dragging a marker changes the current paragraph. Layout is cached per page width and
  redrawn only when the document, selection, size or theme changes.
- **The sample memo**: original text with a Caption Sans heading, a centered italic line,
  mixed bold/italic/underlined/colored runs, a bulleted list, an XP Sans subheading and a
  mono run.
- **Dialogs**: Format → Font uses bevel's common Font dialog; Paragraph edits indents and
  alignment; Tabs has a stop list with Set/Clear/Clear All; Date and Time lists eight
  formats; Bullet Style offers none, round, square and arrow. Find, Find Next (F3) and
  Replace use bevel's common dialogs and search the paragraph/run text.
- **Themes**: View → Theme switches Classic, XP Luna and Vista at run time. The document's
  own faces do not change with the theme; the chrome, ruler and status bar do.
- **Files**: dropping a text file from the operating system (or the browser) on the page
  replaces the document with its text.

## Keys

| Key | Action |
|---|---|
| Ctrl+N / Ctrl+O / Ctrl+S / Ctrl+P | New / Open / Save / Print (the demo notes these are unavailable) |
| Ctrl+Z | Undo |
| Ctrl+X / Ctrl+C / Ctrl+V | Cut / Copy / Paste (the demo's own clipboard) |
| Ctrl+A | Select all |
| Ctrl+B / Ctrl+I / Ctrl+U | Bold / Italic / Underline |
| Ctrl+L / Ctrl+E / Ctrl+R | Left / Center / Right alignment |
| Ctrl+F / F3 / Ctrl+H | Find / Find Next / Replace |
| Ctrl+Home / Ctrl+End | Start / end of the document |
| Shift+arrows, double-click | Extend the selection, select a word |
| F1 | The demo's small "no help file" note |
| Ctrl+Shift+T | Cycle Classic → XP → Vista (for tests and the browser build) |

## Fixed clock

The demo has one in-memory document and a **fixed clock** (9:30 on 14 December 2026) so the
sample, the Date and Time dialog and the snapshots are deterministic. Insert Date and Time
uses that clock; nothing reads the system time.

## Fonts

bevel ships no font data. The example enables `theme-xp` and `theme-vista` and loads the
strikes from `crates/bevel-fonts/fonts/`: `bevel-ui-sans.bvf` (the default face), `bevel-xp-sans.bvf`,
`bevel-caption-sans.bvf` and `bevel-mono.bvf`. Native builds search `$BEVEL_FONTS`, the
current directory's `crates/bevel-fonts/fonts/`, the workspace's `crates/bevel-fonts/fonts/` and the executable's
`crates/bevel-fonts/fonts`/`fonts`; the browser embeds the same strikes. A missing family falls back to
the embedded UI face. **Distribution:** shipping the app means shipping the strikes'
licenses (Apache-2.0 for the XP face, OFL-1.1 for the UI, caption and mono faces); see
`assets/fonts/README.md`.

## The editor module

`src/editor.rs` is the example's own document model and layout pass, not a library widget:
each paragraph stores one styled cell per character (so splitting and joining paragraphs
never has to repair a run table), and layout groups equal adjacent styles into draw runs,
wraps words, expands tabs to the paragraph's stops, aligns lines and records each run's
character-boundary x offsets for the caret and selection. `Canvas` gained one small API for
this: `Drawing::text_with` draws a run in an app-supplied face and point size, the GDI
`SelectObject` + `TextOut` pair; italic is synthesized in three sheared bands because the
strikes have no italic face.

## Tests

`cargo test -p writepad` drives the demo through the harness:

- typing and Undo;
- Bold toggling with the format bar following the caret;
- Ctrl+L/E/R alignment and the alignment buttons;
- dragging the ruler's left marker;
- clicking the ruler to add a tab stop;
- the Paragraph dialog applying indents, first line and alignment;
- Date and Time with the fixed clock;
- Toolbar, Ruler and Status Bar toggles relaying out the page;
- Find and F3;
- the Classic/XP/Vista snapshots, the Classic Font and Paragraph dialogs and an XP toolbar
  tooltip.

`tests/web/writepad.spec.ts` takes the Classic and XP browser snapshots.
