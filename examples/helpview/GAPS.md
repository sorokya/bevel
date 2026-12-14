# Gaps in Bevel Help Viewer

The example is complete enough to exercise the widgets it was written for. These are the
places where it deliberately stops, or where bevel's current API shaped the demo.

## The help file

- **The topics are built in.** They are a Rust module (`src/content.rs`), not a compiled `.chm`
  or a set of HTML files. There is no help compiler, no external topic directory and no
  bookmark window; a real viewer would parse an index, a table of contents and topic HTML.
- **36 fixed topics.** The tree, index, search corpus and every link come from that one table.
  Adding a topic means adding an entry and rebuilding.
- **The index is one table with indented subentries.** There is no hierarchical keyword store,
  no "see also" cross-reference entries and no drag-to-reorder; the order is the table's
  alphabetic group order, with a group's children directly under it.
- **Locations are synthetic.** `bevel.chm::/<id>.htm` is shown in Topics Found and Search so the
  Location column has realistic text; no file by that name exists.
- **Nothing is saved.** Favorites, the last topic, the window size and the theme live only in
  memory. The real viewer remembers favorites and history between runs.

## Search

- **Word search, not a phrase or boolean language.** Words are alphanumeric runs, matched
  case-insensitively. A topic must contain every query word; there is no OR, NEAR, wildcard or
  quoted phrase syntax.
- **"Match similar words" is a small stemmer** (plural, `-ed`, `-ing`, `-er`, `-ies`), not a
  dictionary or a linguistic stemmer. "Search titles only" limits the corpus to the title, and
  "Search previous results" narrows against the last result set (and stays narrowed while it is
  on). Rank is a demo weight, not a relevance model.
- **Highlight is exact-word.** It marks the query words in the displayed topic, but it does not
  follow the similar-word rule and does not mark a stemmed match.

## The topic pane

- **Links have a colour hover, not a hand cursor.** `Canvas` has no cursor setter and bevel's
  cursor enum has no hand, so the pixel change under the pointer is the only affordance. A real
  viewer would set `IDC_HAND`.
- **Italic is synthesized in three bands.** The `.bvf` faces have no italic strike, so the
  renderer shears a run by drawing clipped bands. It reads as italic at 8–9 pt but is not a
  true oblique face and it does not participate in kerning differently.
- **Code blocks are separate mono `Memo` widgets** laid over the Canvas. They are selectable and
  really monospaced, but a selection cannot cross from prose into a code block, the block has
  its own sunken edit border, and long lines are clipped rather than wrapped. Inline `code`
  spans use the UI face with a tinted background because a Canvas draws one face per run.
- **Inline styles are one per run.** There is no underline, strike-through, colour, size or
  nested bold-italic; the markup is deliberately tiny. The renderer does not shape text (no
  bidi or ligatures), matching the library.
- **The whole topic scrolls, including its title band.** There is no fixed header or "in this
  topic" strip, and scrolling is vertical only. There are no page anchors or a Find-in-page.
- **Layout is cached per width only.** A theme or font change rebuilds it; a scroll or hover
  only replays it.

## Behaviour

- **Stop does not cancel anything.** Topics are local and instant, so Stop just reports
  "Stopped". There is no loading state to cancel.
- **Print opens a message box** saying printing is unavailable; there is no print dialog, page
  setup or topic renderer to paper. The Options menu's Internet Options item is disabled.
- **Hide Tabs hides the whole navigation pane,** like the toolbar's Hide, rather than leaving an
  empty tab strip visible. Hide/Show uses two toolbars so the first button's caption can change;
  bevel's `ToolBar` has no `set_button_caption`.
- **The topic tree is not editable.** No bookmarks, annotations or custom topics, and the
  Contents tree does not support drag-to-reorder.
- **The Options menu's highlight item has a fixed caption.** It toggles Search Highlight On/Off
  but cannot show a check mark, because a toolbar drop-down's menu is built once.
