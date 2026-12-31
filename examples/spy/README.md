# Bevel Spy

A 2002-era window and message inspector in the spirit of the system tools that shipped with
desktop IDEs, built from bevel's trees, MDI-style frame, finder popup, tabbed property pages
and message log. The name, the desktop it inspects, every class and caption, and every glyph
are original; no product names, icons or screenshots are copied.

```sh
cargo run -p spy
```

View → Theme switches Classic, XP and Vista; start in another theme with `--theme=xp` or
`BEVEL_SPY_THEME=vista`.

## What it shows

- **The frame**: Spy / Tree / Search / View / Messages / Window / Help, a flat icon toolbar,
  a status bar with the fixed `For Help, press F1` panel, and overlapping MDI-style children
  that can be maximized, cascaded or tiled. Window → Cascade / Tile / Arrange Icons and the
  numbered child list act on them.
- **The fake desktop**: four processes (`Bevel Desktop`, `Lumen Editor`, `Shell Window`,
  `Figure Calculator`), five threads and forty-odd windows with their handles, classes,
  captions, styles and rectangles. The data is a fixed Rust table in `src/model.rs`, so the
  trees, finder preview, property pages and log are deterministic on every platform.
- **Windows view** (the default child): a tree rooted at `Desktop` whose rows read
  `Window 000A01F2 "Document1 - Lumen Editor" LumenFrame`, with an original 16×16 glyph per
  window kind. Tree → Expand All / Collapse All, and double-clicking a window opens its
  properties.
- **Processes and Threads views**: process → thread → window and thread → window trees.
- **Window Search** (Search → Find Window, Alt+F3): a finder tool (an original crosshair in a
  sunken box that empties while the crosshair becomes the drag cursor), an inline preview of
  the desktop, read-only Handle / Caption / Class / Style / Rect fields that update while the
  finder is dragged over the preview, a thick black frame around the hovered window, Show
  Properties / Show Messages radios, Hide Spy, and OK / Cancel / Help.
- **Window Properties**: General, Styles, Windows, Class and Process pages. The Styles page
  lists the Win32 style and extended-style flags (`WS_CHILD`, `WS_VISIBLE`, …) in list boxes
  with a Synchronize button; double-clicking a node opens the same dialog.
- **Messages view** (Spy → Log Messages, Ctrl+M): a read-only mono log with lines such as
  `<00012> 000A01F2 P WM_MOUSEMOVE fwKeys:0000 xPos:120 yPos:43`, including posted, sent and
  returned codes. A deterministic generator fed by an app timer adds lines; the timer is
  killed when logging stops, so an idle paused inspector keeps its 0% CPU.
- **Message Options**: Windows, Messages and Output pages. The Messages page has a checkable
  group list (DDE, Clipboard, Mouse, Keyboard, Non-Client, Window, System, Timer) with All and
  None; Output toggles line numbers, raw parameters and decoded parameters; Windows limits the
  log to one process.

## Keys

| Key | Action |
|---|---|
| Alt+F3 | Window Search |
| Ctrl+M | Open the message log child |
| F8 | Start or stop logging |
| Delete | Clear the message log |
| Ctrl+Tab | Move between a page control's tabs |

## Theme fonts

bevel is MIT and ships no font data. This example enables `theme-xp` and `theme-vista` and
loads the strikes from `crates/bevel-fonts/fonts/` (`bevel-xp-sans.bvf`, `bevel-ui-sans.bvf`,
`bevel-vista-sans.bvf`, `bevel-caption-sans.bvf`, and `bevel-mono.bvf` for the log). Native
builds search `$BEVEL_FONTS`, the current directory's `crates/bevel-fonts/fonts/`, the workspace's
`crates/bevel-fonts/fonts/`, and the executable's `crates/bevel-fonts/fonts/` or `fonts/`; a missing family falls back
to MS Sans Serif and is logged. The browser build embeds the same strikes. **Distribution:**
shipping the app means shipping the strikes' licenses (Apache-2.0 for the XP face, OFL-1.1
for the Vista, caption and mono faces); see `assets/fonts/README.md`.

## Tests

`cargo test -p spy` drives the app through the harness: the Windows tree's labels and
Expand/Collapse All, a finder drag that updates every field and the highlight, the five
property tabs and their style/child/class/process rows, logging start/stop and the timer
stopping, the message-group filter, raw output and line numbers, Clear, the keyboard shortcuts,
and Classic/XP/Vista snapshots of the frame plus the finder mid-drag and Message Options.
`cargo xtask web-test` runs the browser spec.

See `GAPS.md` for what the demo cannot express yet.
