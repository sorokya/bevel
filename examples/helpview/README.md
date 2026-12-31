# Bevel Help Viewer

A 2002-era compiled-help viewer built from bevel's common widgets, in the shape of the HTML
Help viewers that shipped with Windows 2000/XP and with the IDEs of the time. The name,
layout, icons and every topic are original; no Microsoft or Borland bitmap, topic file, name
or logo is copied.

```sh
cargo run -p helpview
```

View → Theme switches Classic, XP and Vista; start in another theme with `--theme=xp` or
`BEVEL_HELPVIEW_THEME=vista`.

## What it shows

- **The window**: File / View / Go / Help menus, a large-button toolbar with captions below the
  icons (Hide/Show, Back, Forward, Stop, Refresh, Home, Print, Options), a four-tab navigation
  pane, a draggable splitter, the topic pane and a status bar. The caption follows the topic.
- **Contents**: a tree of closed/open book and page glyphs. A single click expands a book and
  shows its own page; navigating from a link, the index, search or history expands the
  ancestors and selects the page in the tree.
- **Index**: "Type in the keyword to find:" selects the first matching keyword as you type. The
  list has indented subentries; Display on a keyword with several pages opens the real **Topics
  Found** dialog (Title and Location columns, Display and Cancel), and Display on a single page
  goes straight there.
- **Search**: a real word search over the bundled topics with the three options — previous
  results, similar words (simple plural/past/participle stems) and titles only. Results show
  Title, Location and Rank, sorted by rank; the hit words are highlighted in the topic pane
  while Search Highlight is on.
- **Favorites**: the current topic's title fills the edit; Add appends it, the list displays and
  removes favorites.
- **The topic pane**: a small rich-text renderer over a `Canvas`. It wraps paragraphs with bold
  and italic spans and inline code, draws bulleted lists, sets block code in a read-only mono
  `Memo`, and draws blue underlined links that turn dark red under the pointer. A vertical
  scroll bar and the wheel scroll the page; layout is cached per pane width.
- **History**: Back and Forward (and Alt+Left / Alt+Right, Alt+Home) walk the visited topics.
  Hide collapses the navigation pane and its splitter and the first toolbar button becomes
  Show. Options offers Hide Tabs, Back, Forward, Home, Stop, Refresh, Internet Options
  (disabled), Print and Search Highlight On/Off.
- **Content**: 36 original topics documenting bevel itself — getting started, every common
  widget, layout and anchors, messages and update, timers and tasks, themes and fonts, docking,
  images, the browser build and licensing. They live in `src/content.rs`.

## Keys

| Key | Action |
|---|---|
| Alt+Left / Alt+Right | Back / Forward in history |
| Alt+Home | The Getting started topic |
| F5 | Refresh the current topic |
| Ctrl+P | Print (the demo explains that printing is unavailable) |
| Alt+letter | Menus and the accelerators on buttons and labels |

## The rich-text model

`src/topic.rs` parses a tiny markup — blank-line paragraphs, `##` subheadings, `-` bullets,
fenced code, `**bold**`, `*italic*`, `` `code` `` and `[[topic-id|label]]` links — and lays it
out for one width. Word wrapping keeps link runs together, records a hit rectangle per link
run, and caches the lines, links and code-block slots. `render_topic` replays that layout into
the Canvas every time the state changes (never per frame), so scrolling and hovering allocate
nothing while the frame is painted.

There is no italic strike in bevel's pre-drawn `.bvf` faces, so italic runs are **synthesized**:
the run is drawn in three clipped horizontal bands, the top shifted two pixels and the middle
one. Block code is a real mono `Memo` (`bevel-mono.bvf`) positioned over the canvas, which is
why code is monospace and selectable.

## Theme fonts

bevel is MIT and ships no font data. This example enables `theme-xp` and `theme-vista` and loads
the strikes from `crates/bevel-fonts/fonts/` (`bevel-xp-sans.bvf`, `bevel-ui-sans.bvf`,
`bevel-vista-sans.bvf`, `bevel-caption-sans.bvf`, `bevel-mono.bvf`). Native builds search
`$BEVEL_FONTS`, the current directory's `crates/bevel-fonts/fonts/`, the workspace's `crates/bevel-fonts/fonts/`, and
the executable's `crates/bevel-fonts/fonts/` or `fonts/`; a missing family falls back to MS Sans Serif and
is logged. The browser build embeds the same strikes. **Distribution:** shipping the app means
shipping the strikes' licenses (Apache-2.0 for the XP face, OFL-1.1 for the Vista, caption and
mono faces); see `assets/fonts/README.md`.

## Tests

`cargo test -p helpview` drives the viewer through the harness: contents expansion and sync,
Back/Forward and their Alt shortcuts, incremental index selection and the Topics Found dialog,
word search with each option, previous-result narrowing, link clicks, mouse wheel and scroll
bar, Hide/Show, favorites, the Print message, and Classic/XP/Vista snapshots plus the Search
view with its highlight. `cargo xtask web-test` runs the browser spec, which clicks a Contents
book, the opening page, the first link and Back.

See `GAPS.md` for what the demo deliberately leaves out.
