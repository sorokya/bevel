# Bevel Studio: gaps against a 2002-era IDE

Phase 1 builds the *layout* from existing widgets. Everything below is a feature the
reference IDEs have that bevel does not, with the real behaviour and a suggested API. Several
items are visible in the demo as deliberate stand-ins: the form designer is a `Canvas`
drawing, the inspector edits values in one `Edit` below the grid rather than in the grid, and
every pane is a plain `Panel` with a centred caption instead of a docked tool window. The two
code pages are live `Memo` widgets with a line-number gutter; syntax colouring is still
missing.

The suggestions keep the design rules in `DESIGN.md`: retained widgets, `Handle<W>`,
messages from user actions only, no `Rc<RefCell<…>>` in app code, no new dependencies, and
no per-frame allocation.

## Panes and window management

### 1. Docking host and dockable panes

**Real behaviour.** Every tool window (Object Inspector, Project Manager, Messages, the
editor groups) can be dragged by its caption and docked to an edge of the main window, into a
tabbed group, or floated as its own top-level window. Drop guides appear while dragging, and
the layout is remembered per project.

**Needed API.** `DockHost` for the client area and `DockPanel` for each tool window, with
`DockSide::{Left, Right, Top, Bottom, Tabbed, Float}`, `dock_to(panel, target, side)` and
lifecycle messages (`DockDrag`, `DockDrop { target, side }`). `DockLayout::save()` /
`load()` for persistence, as planned in `DESIGN.md` §5.3. The demo fakes this with nested
`Panel`s and `Splitter`s.

### 2. Tool-window captions, close and pin buttons, auto-hide

**Real behaviour.** Docked panes have a small caption (or a tab), a close button, a pin that
collapses the pane to a tab on the window edge, and an auto-hide flyout that slides out on
hover. Floating panes get a normal resizable frame.

**Needed API.** `DockPanel::title`, `closable`, `pinnable`, `auto_hide`, plus `DockPanelState
{ docked, floating, auto_hidden }` and messages for each. The demo uses `Panel::caption`
(Panel paints its caption centred) as a visual stand-in.

### 3. Tabbed document groups

**Real behaviour.** The form designer and source files open as tabs in a shared central
group. Tabs can be reordered, split into a second group, and have close buttons and a
modified marker (`*`). Overflow tabs scroll or move to a dropdown list.

**Needed API.** `DocTabs` (or `TabControl` extensions): `tab(caption).closable(true)
.modified(true).image(…)`, `on_close`, `on_reorder`, `active_group`, and tab overflow. Today
a `PageControl` gives the tabs but no close buttons or reordering.

### 4. Dock layout serialization and per-project restore

**Real behaviour.** The IDE saves pane sizes, docks and floating positions with the project
and restores them on open.

**Needed API.** `DockLayout` (serde RON) with stable pane ids; the app chooses the file. The
demo's fixed pane sizes are constants in `main.rs`.

## Object Inspector and property editing

### 5. A property grid with inline editors

**Real behaviour.** The Object Inspector is a two-column grid. Clicking a value edits it in
place: text for names/captions, a numeric spin for coordinates and sizes, a drop-down for
enums, a colour picker for colours, a modal font dialog for fonts, and a small ellipsis
button for nested editors. Pressing Escape cancels, Enter commits, and Tab moves to the next
row.

**Needed API.** `PropertyGrid` with typed `Property` rows (`Text`, `Integer { min, max }`,
`Bool`, `Enum(&[…])`, `Color`, `Font`, `ReadOnly`), `get`/`set` closures or a `PropertySource`
trait, `on_edit`, and `invalidate`. Until it exists, the demo uses a report `ListView` plus an
`Edit` under it; the gap is called out in the README.

### 6. Grouped, categorised properties

**Real behaviour.** Properties can be grouped by category (Visual, Layout, Events) with
collapsible headers, sorted alphabetically or by category.

**Needed API.** `PropertyGrid::group("Layout", rows)` and `sort(PropertySort::{Name,
Category})`.

### 7. Drop-down and modal value editors

**Real behaviour.** Caption colours, fonts, image lists and event handlers pick from a modal
dialog or a combo box embedded in the cell.

**Needed API.** `PropertyEditor` trait with `paint`, `edit`, `commit` and modal hooks;
`ui.choose_color`, `ui.choose_font` helpers. A `PropertyGrid` should be able to open a
message-box style modal editor anchored to a cell.

### 8. Component box with component hierarchy and event generation

**Real behaviour.** The combo at the top lists every component and nested component (form,
menu, timer, data source) in a tree-like order. Double-clicking an event creates a stub in the
source and jumps to it.

**Needed API.** A `ComboBox` item model that can express hierarchy (indented items or a
`ComboItem { text, level, image }`), plus `PropertyGrid::on_event_activate` for the app to
generate handlers. The demo's flat combo is enough for five controls.

## Code editor

### 9. Multi-line editor (`Memo`)

**Real behaviour.** The code pane is a full editor: caret, selection, word wrap off, line and
column tracking, scrolling, undo/redo, clipboard, find/replace and IME.

**Now.** `Memo` exists (`text`, `lines`, `read_only`, `caret`, `selection`, `scroll_bars`,
`on_change`, `on_scroll`, the same undo/selection model as `Edit`) and both code pages use it.
A `scroll_to_line` helper and a gutter-aware text model are still wanted; the demo has no
find/replace, and long files are stored as one string.

### 10. Line-number gutter, breakpoints and folding

**Real behaviour.** A gutter shows line numbers, breakpoint dots, the current execution line
and folding markers; clicking the gutter toggles a breakpoint.

**Needed API.** `CodeEditor::gutter(Gutter::Numbers | Breakpoints | Folding)`,
`on_gutter_click(line, kind)` and `set_line_marker(line, Marker::Breakpoint | Current |
Error)`. The demo has a plain line-number `Canvas` that follows the Memo's scroll through
`on_scroll`; breakpoints, folding, the current-line marker and gutter clicks are missing.

### 11. Syntax colouring and a tokenizer hook

**Real behaviour.** Keywords, strings, comments, preprocessor lines and identifiers are
coloured as you type; the language is chosen per file and the palette follows the theme.

**Needed API.** `CodeEditor::highlight(|text, range| -> Vec<Span>)` or a small
`SyntaxHighlighter` trait, with spans carrying a text role. The demo showed one static
colouring pass on a `Canvas`; `Memo` edits plain text, so the code pages are now uncoloured.

### 12. Code completion, parameter hints and code templates

**Real behaviour.** Typing `.` or `(` opens a completion list, shows parameter hints, and
templates expand abbreviations. All are popups anchored to the caret.

**Needed API.** `CodeEditor::show_completion(items, anchor)`, `on_accept`, and a generic
`ui.popup_at(widget, rect, content)` for editor-relative popups. The current popup API only
supports menus and combo dropdowns.

### 13. Monospace and mixed-font text

**Real behaviour.** The editor uses a fixed-pitch font, bold for some keywords, and may mix
faces (comments italic, strings regular).

**Needed API.** A `.bvf` monospace strike and `TextStyle::family`/`size`/`italic` or a
`Canvas::text_styled` that takes an explicit `Font` and `TextStyle`. `Canvas` currently paints
every run in the theme's UI face at the theme's UI size.

### 14. Find/replace and search results

**Real behaviour.** Find, replace, find-in-files and a results pane; jumping to a result opens
the file at the line.

**Needed API.** `CodeEditor::find` / `replace` and a `SearchResults` model shared with the
message pane. The demo only shows the menu items.

## Form designer

### 15. Designer interaction: drag, resize, snap and alignment guides

**Real behaviour.** Controls are dragged and resized on the form with eight handles, snap to
an 8 px grid, show alignment guides against other controls, and support multi-select,
z-order, alignment tools and undo.

**Needed API.** A `DesignSurface` widget (or a designer mode on `Canvas`) with
`on_select`, `on_move { delta }`, `on_resize { edge }`, grid/snap settings, selection handles
and guide painting. The demo hit-tests clicks itself and paints eight handles; it cannot drag
or resize.

### 16. Design-time component layer

**Real behaviour.** The form displays non-visual components (timers, data sources) in a tray
below the form and component glyphs; breakpoints, tab order and hints can be shown as
overlays.

**Needed API.** `DesignSurface::component_tray(items)` and an overlay layer that paints
without becoming a child widget. The demo only draws the four visible controls.

### 17. Rulers, zoom and the scrollable design surface

**Real behaviour.** The designer scrolls and zooms (50–200%), with optional rulers and
alignment palette windows.

**Needed API.** `ScrollBox`-backed design surface with `zoom: f32`, `origin`, `rulers(bool)`,
and hit testing in logical coordinates. `Canvas` clips to its own rectangle and has no zoom
or scroll model today.

### 18. Component palette scrolling and multiple rows

**Real behaviour.** Each palette page is a multi-row, scrollable strip. Arrows scroll the
strip sideways; drag the splitter above it to show more rows; hover shows the component name.

**Needed API.** A `Palette` widget (or `ToolBar` overflow/scrolling) with
`PalettePage { caption, components }`, scroll arrows, multi-row wrapping and `on_pick`.
`PageControl` + `ToolBar` shows one row and clips anything past the width; the demo has ten
buttons per page and no scrolling.

### 19. Palette customization, component install and hints

**Real behaviour.** Right-clicking the palette opens a menu to configure pages, show/hide
components, install packages and choose between large/small icons. Tooltips name each
component.

**Needed API.** `ToolBar`/`Palette` item visibility and reordering APIs, and a working tooltip
system (see item 25). The demo's `ToolButton::hint` is stored but not shown yet.

### 20. Toolbar customization, docking, floating and overflow

**Real behaviour.** Toolbars can be dragged to another edge, floated, hidden from a
check-list, customized with add/remove buttons, and show a chevron when their buttons don't
fit.

**Needed API.** `ToolBar::dockable`, `Float`, `customize`, overflow menus, and persistence.
The demo only shows/hides the main toolbar from View → Toolbars.

## Lists, trees and messages

### 21. Editable list and tree labels

**Real behaviour.** Renaming a file or a project item edits the label in place; the tree also
supports checkboxes, drag-and-drop and multi-column report mode.

**Needed API.** `TreeView::editable_labels`, `on_label_edit`, `checkboxes`,
`on_check`, `drag_and_drop`, and `ListView` cell editors. The project tree is read-only.

### 22. Message pane behaviour

**Real behaviour.** Build messages have severity icons and colour, are grouped by file, can be
filtered, and double-clicking one opens the file at the line. A build progress bar and a
cancel button appear in the status bar.

**Needed API.** Per-row/per-cell colours and images in `ListView` (owner-draw rows), row
double-click (already present via `on_activate`), and `StatusBar` progress panels. The demo's
messages are one flat list with a Type column.

### 23. List view details

**Real behaviour.** Report lists auto-size and reorder columns, group rows, show tooltips for
clipped cells, support drag selection and inline editing.

**Needed API.** `Column::auto_size`, `Column::reorderable`, `ListView::groups`,
`ListView::cell_edit`, and owner-draw callbacks. The current `ListView` has resizable columns
and per-row selection only.

### 24. Tooltips and hints

**Real behaviour.** Every toolbar button, palette glyph, status panel and clipped tree label
shows a small delayed tooltip.

**Needed API.** `ToolTip` popup plus `Widget::hint`/`set_hint`, as planned for a later
milestone. `ToolButton::hint` already stores the text but nothing paints it.

## Menus and commands

### 25. Menu item images and MRU lists

**Real behaviour.** Menus show icons for New/Open/Save, a most-recently-used file list rebuilt
at runtime, and check marks for window lists.

**Needed API.** `MenuItem::image(index)` with an `ImageList`, and a menu builder that can be
rebuilt from a dynamic list (the demo already rebuilds theme checks through `menu_mut`). No
menu images exist today.

### 26. Shortcut customization and menu editing

**Real behaviour.** Users can remap shortcuts, hide menu items and create toolbar buttons
from menu commands; the settings persist per user.

**Needed API.** A command id on `MenuItem`/`ToolButton`, a `ShortcutMap` owned by the app, and
`MenuItem::command(id)`. Today `Shortcut` is display-and-dispatch only, with no id to remap.

### 27. Window list and MDI/multiple forms

**Real behaviour.** The Window menu lists open forms/documents with radio checks; forms can be
tiled, cascaded or maximised inside an MDI host.

**Needed API.** `WindowList` support in `Menu` and the already-planned MDI/virtual-window
support. The demo has a single top-level form.

## Cross-cutting

### 28. Undo/redo framework

**Real behaviour.** Every designer move, property edit and text edit is undoable with a
description shown in the Edit menu ("Undo Move Button1").

**Needed API.** An app-level `UndoStack` (bevel should not own app state) with
`Edit`/`Memo`/designer actions recording commands; the menu should expose the action name.
The demo leaves Undo/Redo disabled to avoid pretending.

### 29. Nested splitters and pane minimums

**Real behaviour.** Splitters divide docked panes at any nesting depth, remember their
positions, and double-clicking resets them; a pane's minimum size is enforced.

**Needed API.** Splitter support for splitter groups (siblings between two splitters) and a
`Splitter::reset`/`on_double_click`. The demo nests `Panel`s by hand because `Splitter`
resizes only the aligned widget before it.

### 30. Owner-drawn and virtual widgets

**Real behaviour.** Lists, trees and menus are owner-drawn for severity colours, icons,
progress bars and custom cell editors; large projects stay virtual.

**Needed API.** A general `OwnerDraw` callback on `ListView`, `TreeView` and `Menu`, plus
virtual row/child models (ListView and TreeView already have virtual data). The demo uses the
built-in drawing only.

### 31. Accessibility and keyboard parity

**Real behaviour.** The IDE is fully usable by keyboard, including the designer (arrow keys
move controls, Tab cycles), and exposes roles and names to screen readers.

**Needed API.** AccessKit wiring (`DESIGN.md` §11) and keyboard navigation in the new
`DesignSurface`/`PropertyGrid`. The demo's Canvas designer takes mouse clicks only and has no
Accessible name beyond its role.
