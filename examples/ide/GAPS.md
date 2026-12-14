# Bevel Studio: gaps against a 2002-era IDE

Phase 1 builds the *layout* from existing widgets. Everything below is a feature the
reference IDEs have that bevel does not, with the real behaviour and a suggested API. The
form designer is now the general `DesignSurface` widget (items 15–17): live bevel controls
painted at design size, a real 8 px grid, selection, dragging, resizing, snapping, keyboard
edits and a CB5-style non-visual component glyph. The panes are real `DockHost`/`DockPanel`s
(the remaining pane gaps are in items 1–4). The two code pages are live `Memo` widgets with a
breakpoint mark margin and simple C++ syntax colouring through `Memo::highlighter`. The Object
Inspector is a real two-column `PropertyGrid` with inline editors, drop-down lists and nested
rows (item 5). ImageList and ActionList component editors are real dialogs driven by app
models (item 17b), and the Data Access/Data Controls components, the live DBGrid and Fields
Editor run on a fake dataset (item 17c).

The suggestions keep the design rules in `DESIGN.md`: retained widgets, `Handle<W>`,
messages from user actions only, no `Rc<RefCell<…>>` in app code, no new dependencies, and
no per-frame allocation.

## Panes and window management

### 1. Docking host and dockable panes

**Real behaviour.** Every tool window (Object Inspector, Project Manager, Messages, the
editor groups) can be dragged by its caption and docked to an edge of the main window, into a
tabbed group, or floated as its own top-level window. Drop guides appear while dragging, and
the layout is remembered per project.

**Now.** `DockHost` and `DockPanel` exist (M5). The host fills the client area with
left/right/top/bottom tool zones, a central document area and draggable splitters. Panes dock
by dragging a caption or tab, with the library's target highlight, centre cross and edge
markers; dropping on a zone centre joins its bottom-tabbed group, and dropping outside the
host floats the pane as its own tool window. `Ui::dock_tool`, `dock_document`,
`dock_to(panel, target, side)`, `float`, `redock`, `close_panel`, `show_panel` and
`activate_panel` are the API; `on_close`, `on_activate`, `on_state_changed` and
`on_layout_changed` report user actions only. The demo's Object Inspector and Project Manager
share the left zone, Messages is at the bottom, and Form1/Unit1.cpp/Unit1.h are document tabs.
View → Float Active Pane / Dock Active Pane (Ctrl+Shift+F / Ctrl+Shift+D) exercise the API.

**Still wanted.** A second document group (splitting the editor area into tiles).

### 2. Tool-window captions, close and pin buttons, auto-hide

**Real behaviour.** Docked panes have a small caption (or a tab), a close button, a pin that
collapses the pane to a tab on the window edge, and an auto-hide flyout that slides out on
hover. Floating panes get a normal resizable frame.

**Partly.** The VS2002-style caption exists: title, close `×`, pin and active/inactive
caption colours in Classic, XP and Vista. `DockPanel::closable`/`pinnable` are real options
and closing emits `on_close`. The pin now collapses the pane to a tab on its edge's auto-hide
strip; hovering the tab opens a flyout over the client area (400 ms delay), and pointer-leave
(300 ms) or Esc hides it. Floating panes get a small resizable tool-window frame with a title
and one close button; `DockPanelState { Docked, Floating, AutoHidden }` and
`on_state_changed` report the state. The vertical strip labels are rotated a quarter turn
clockwise with the icon above, as VS2002 draws them. The remaining gaps are cosmetic:
Alt+- (the system window menu) is not implemented.

### 3. Tabbed document groups

**Real behaviour.** The form designer and source files open as tabs in a shared central
group. Tabs can be reordered, split into a second group, and have close buttons and a
modified marker (`*`). Overflow tabs scroll or move to a dropdown list.

**Partly.** The central document group is real: `Ui::dock_document` adds VS2002-style flat
top tabs with a raised active tab, grey inactive labels, drag-to-reorder (a 4 px
`SM_CXDRAG` threshold, live as the pointer crosses tab midpoints, Esc cancels, and
`on_document_order_changed` reports the new order), Ctrl+Tab / Ctrl+Shift+Tab in
most-recently-used order, Ctrl+F4 to close, scroll arrows and one active-document close `×` at
the strip's right end. The strip can show VS2002's ▼ "Active Files" list
(`active_files_menu(true)`, choosing a row activates and scrolls it into view) and optional
per-tab close glyphs or middle-click closing (`tab_close_buttons`, `middle_click_closes`); the
C++Builder-style Studio leaves those off, as CB5 did. Documents fill the area below the strip.
A modified marker exists (`Ui::set_panel_dirty`), but the Studio keeps the CB5 default
`DirtyMarker::None` (the Workbench uses the VS2002 `*`). There is still no second document
group (tile) and no splitter between document groups.

### 4. Dock layout serialization and per-project restore

**Real behaviour.** The IDE saves pane sizes, docks and floating positions with the project
and restores them on open.

**Now.** `DockLayout::save()` and `DockLayout::load()` are RON with stable `DockPanel::id`
keys. The layout records each pane's side, document/closed/active flags, group order, the
four zone sizes, floating rectangles and auto-hide state; phase-1 strings still load because
the new fields default. `Ui::save_dock_layout`/`apply_dock_layout` wrap it and
`reset_dock_layout` restores the first arrangement. The IDE uses Reset Layout and does not
write a file by default; setting `BEVEL_DUMP_LAYOUT` logs the RON.

## Object Inspector and property editing

### 5. A property grid with inline editors

**Real behaviour.** The Object Inspector is a two-column grid. Clicking a value edits it in
place: text for names/captions, a numeric spin for coordinates and sizes, a drop-down for
enums, a colour picker for colours, a modal font dialog for fonts, and a small ellipsis
button for nested editors. Pressing Escape cancels, Enter commits, and Tab moves to the next
row.

**Now.** `bevel::PropertyGrid` (done 2026-12-13) is the CB5/VS2002 grid: a draggable divider,
16 px rows with dotted Classic/solid themed lines, a Classic `clBtnFace` background and white
selected-row editor (XP/Vista keep the window-coloured field), an inline `Edit` for text and
integers (digits only, clamped on commit), drop-down lists for booleans and enums, a
named-colour list with swatches, a `+`/`−` expander with indented child rows and an ellipsis
button that sends `on_activate` for an app dialog. Only the selected row shows its white value
editor and its drop/ellipsis button; the others are plain values. Up/Down/PgUp/PgDn/Home/End,
typing, Enter/Escape, Tab/Shift+Tab, Alt+Down, Ctrl+Enter and `+`/`-`/Left/Right all work; the
grid is accessible as `Role::PropertyGrid`. `on_change(id, Value)`, `on_select(id)` and
`on_activate(id)` report user actions; `set_value`/`set_rows`/`select` are silent. The demo's
Properties and Events pages are both grids; the Font row has nested Name/Size/Style rows and
its ellipsis opens the new modal `FontDialog`, while the Color row's `…` opens `ColorDialog`.
Both write back into the component model and the inspector. The grid also supports an
optional inline spin (`PropertyRow::integer(..).spin()`, with arrow keys and buttons) and an
app-supplied 16×16 value image; this demo does not use either, because the real CB5
inspector gives Left/Top a plain edit and no value images. Grid-wide sorting and category
metadata (item 6) are library features the CB5 flat inspector leaves off.

**Still wanted.** A generalized `PropertyEditor` trait (item 7), value copy/paste, undo and a
right-click menu. The Event grid also needs the real handler-stub generation of item 8.
`Value` is a plain enum, so an app that needs a custom value type still has to map it to text
or a set.

### 6. Grouped, categorised properties

**Real behaviour.** Properties can be grouped by category (Visual, Layout, Events) with
collapsible headers, sorted alphabetically or by category.

**Now (library).** `PropertyGrid` has nested rows and expanders, per-row `category_of`
metadata and `sort(PropertySort::{Name, Category})` with stable alphabetical grouping. A
manually built category row still works for an app that wants fixed bands. The CB5 Object
Inspector itself has no category headers, so this demo keeps the real inspector's flat
order and leaves the sort off.

### 7. Drop-down and modal value editors

**Real behaviour.** Caption colours, fonts, image lists and event handlers pick from a modal
dialog or a combo box embedded in the cell.

**Now.** `PropertyGrid` opens a list popup anchored under the value cell for booleans, enums
and named colours, and an ellipsis (Font) or colour-dialog `…` sends `on_activate` so the app
can open a modal dialog. `Ui::font_dialog` and `Ui::color_dialog` are the standard choosers,
and both write back to the demo's component model and inspector. Image-list editors and a
general `PropertyEditor` trait for an app-defined cell editor are still wanted.

### 8. Component box with component hierarchy and event generation

**Real behaviour.** The combo at the top lists every component and nested component (form,
menu, timer, data source) in a tree-like order. Double-clicking an event creates a stub in the
source and jumps to it.

**Partly.** The Events page is now a second `PropertyGrid`: its rows show the current handler
and double-clicking one sends `on_activate`, which the demo answers with "would create
handler for …". The component box is still a flat `ComboBox`, no source is edited, and the
grid cannot show a hierarchy in the box itself.

## Code editor

### 9. Multi-line editor (`Memo`)

**Real behaviour.** The code pane is a full editor: caret, selection, word wrap off, line and
column tracking, scrolling, undo/redo, clipboard, find/replace and IME.

**Now.** `Memo` exists (`text`, `lines`, `read_only`, `caret`, `selection`, `scroll_bars`,
`on_change`, `on_scroll`, the same undo/selection model as `Edit`) and both code pages use it
in the fixed-width face (item 13). A `scroll_to_line` helper and a gutter-aware text model are
still wanted; the demo has no find/replace, and long files are stored as one string.

### 10. Line-number gutter, breakpoints and folding

**Real behaviour.** A gutter shows line numbers, breakpoint dots, the current execution line
and folding markers; clicking the gutter toggles a breakpoint.

**Now.** `Memo` has the generic pieces (2026-12-13): `mark_margin(width)` reserves a
face-coloured strip for `set_mark_image(MarkId, Image)` and `set_line_mark`/
`add_line_mark`, separate from the optional line-number gutter; `set_line_highlight(line,
Option<(bg, fg)>)` paints a whole logical line; and `on_gutter_click(line)` reports the
zero-based line without moving the caret. Bevel Studio uses a 26 px C++Builder-style margin
with no line numbers by default, a red filled dot for an enabled breakpoint, a hollow dot for
a disabled one, and a green execution arrow drawn over the dot. The execution row is highlight
navy with white text, while a plain breakpoint is red/white; F5 and a margin click toggle the
breakpoint, F9 runs to the first one, and the Breakpoints window's check boxes disable a row.
Hovering a variable while stopped shows its value through `Memo::hover_hint` and the
app-wide tooltip.

**Still wanted.** Folding markers and folding state (a display-line collapse model), and a
dedicated `CodeEditor` that packages the margin, gutter, highlighter, insight and debugger
hooks so apps do not repeat these calls. The margin is generic rather than a kinded `Gutter`
API; conditional breakpoint editing and per-mark hit kinds are not modelled.

### 11. Syntax colouring and a tokenizer hook

**Real behaviour.** Keywords, strings, comments, preprocessor lines and identifiers are
coloured as you type; the language is chosen per file and the palette follows the theme.

**Now.** `Memo::highlighter(|line, spans| …)` supplies `Span`s (character ranges with a
colour and bold) for one logical line. Spans are cached per line, computed only for lines
that are painted, and invalidated by an edit; the API is general, not C++-specific. The demo
colours C++ keywords bold navy, comments green and strings navy from CB5's derived default
editor colours (comments are green but not italic: bevel has no italic strike). Block
comments are coloured within one line only, and there is no per-file language choice, no
theme-aware palette and no tokenizer trait.

**Needed next.** `CodeEditor::language(...)`/a `SyntaxHighlighter` trait with multi-line
state, and theme roles for the token colours.

### 12. Code completion, parameter hints and code templates

**Real behaviour.** Typing `.` or `->` opens a member list; `Ctrl+Space` opens it anywhere,
`(` shows the parameter list, and `Ctrl+J` inserts a template. All are popups anchored to the
caret, filtered as you type, navigated from the keyboard and committed with Enter/Tab.

**Now.** Bevel Studio's two code pages are live code-insight editors. `Memo::completion_source`
gets the text, caret, typed prefix, receiver and trigger and returns `CompletionItem`s;
`Memo::signature_source` gets the callee and argument index and returns `Signature` overloads.
The memo filters by prefix (the exact match, else the shortest, stays selected), navigates with
Up/Down/PageUp/PageDown/Home/End, commits with Enter/Tab or a click, and closes on Esc, a click
outside, Backspace past the typed word, or a non-identifier character. The list is anchored
under the caret and flips above near the window's bottom, in the two measured 2002 looks:
CB5's plain list with the coloured kind word (`CompletionStyle::CodeInsight`, used here) or
VS.NET's 16×16 kind glyph and grey detail column (`IntelliSense`). Ctrl+Space offers the unit's
globals, `.`/`->` the receiver's members, `Ctrl+J` the for/if/try templates, and `(` the
parameter hint: the current argument bold, a `1 of n` counter, Up/Down to cycle overloads,
closing on `)` or Esc. The demo's symbol table is fake and app-side: Button1, Edit1, Label1,
CheckBox1, Timer1 and Form1 with VCL-ish original names. `Msg::EditorCaret` (from
`Memo::on_caret`) now updates the Ln/Col status panel on every user caret move.

**Still wanted.** A real symbol table or an LSP/compiler bridge, automatic include/namespace
completion, parentheses inserted with a method commit, sorting/scope options on the list, and
the symbol-insight tooltip (hover over an identifier). The list does not truncate a name that
is wider than its column; it clips it under the kind word.

### 12a. Code Explorer and source navigation

**Real behaviour.** C++Builder's Class Explorer (Code Explorer) sits to the left of the
editor and shows the active unit's classes, their `__published:`/`public:`/`protected:`/
`private:` members, the unit's includes and the .cpp's definitions. Double-clicking or Enter
opens the declaration/definition and selects the name, moving the caret in the editor selects
the matching node, typing refreshes the tree after an idle pause, and the context menu adds a
method or renames an identifier in both files.

**Now.** Bevel Studio has a real Code Explorer `DockPanel` and the same interactions. The
scanner is a shared example source file (`examples/shared/outline.rs`), not a parser: it
recognises the demo's line shapes, brace ranges and access labels, and rescans on a 250 ms
app timer after typing. The tree shows `Unit1.h` with Classes and Includes and `Unit1.cpp`
with its out-of-line definitions and Includes; the member glyphs are original 16×16 drawings
with public/protected/private overlays. `TreeView::on_activate` (new in bevel) reports Enter
and a label double-click, and a tree without it keeps its double-click expand. The context
menu's New Method appends a declaration and an empty body; Rename opens a small modal and
rewrites whole identifiers in both Memos; Refresh rescans immediately.

**Still wanted.** A real C++ parser/code model (macros, templates, attributes, conditional
compilation, multi-line declarations), a class-completion dialog with parameters and access,
true solution-wide rename (other units, strings and generated files), a filter/search box
and toolbar on the explorer, call/inheritance graphs, and folding/outlining. The scanner
ignores constructs outside the demo's shapes rather than guessing.

### 13. Monospace and mixed-font text

**Real behaviour.** The editor uses a fixed-pitch font, bold for some keywords, and may mix
faces (comments italic, strings regular).

**Now.** Every widget has `font(Font)` and `font_size(pt)` from the shared base, so an app can
give a `Memo`, `Edit`, `Label`, `ListView` or `Canvas` a face of its own; the app still
supplies and licenses the file. The demo embeds `bevel-mono.bvf` (Cousine/Courier New
metrics, 8 and 10 pt, 1×/2×, regular and bold) and gives the code panes and their gutters
10 pt bevel Mono. `Canvas::text` follows the canvas's own font, so the gutter aligns with the
editor. Comments cannot be italic (no italic strike); the highlighter uses green instead.
There is still no mixed-face run inside one widget and no explicit family/size on
`TextStyle`.

### 14. Find/replace and search results

**Real behaviour.** Find, replace, find-in-files and a results pane; jumping to a result opens
the file at the line.

**Now.** Search → Find (Ctrl+F) opens a modeless, tabbed **Find Text** dialog with CB5's Find
and Find in Files pages. The Find page has Text to find (with history), Case sensitive, Whole
words only, Regular expressions, Forward/Backward and Find Next; it selects through the active
code page and reports a wrapped search. Search → Find in Files opens the second page: the
same text and option fields plus Search all files in project, Search all open files
and Search in directories, and a disabled Directory options group. OK searches Unit1.cpp,
Unit1.h and every unit the New Item dialog created, using the shared
`examples/shared/search.rs` matcher (literal text or `. * ^ $ []` regular expressions), and
appends `[Grep] Searching for '…'…`, one `[Grep] file(line): text` row per match and a
`[Grep] n matching line(s) in n file(s)` line to the Messages pane. Double-click or Enter on a
result activates the file's tab, selects the match and puts the caret there, so the Ln/Col
status follows. Search → Replace still uses bevel's modeless common dialog over the active
code page: it replaces the selection when it is the match, and Replace All reports the count
on the status line and in Messages. Match case, whole word and Up/Down are live in Replace; a
miss shows the standard "Cannot find …" box. File → Open/Save As use the same Open and Save As
dialogs over the demo's in-memory file system, so the actions work in the browser too.

**Still wanted.** A persistent SearchResults model shared with the Messages pane (the demo
keeps its grep rows in the Messages list itself), a Replace in Files page, `\b`, `+`, `?`,
`{n}` and alternation in the regex subset, and a directory tree for Search in directories.

## Form designer

### 15. Designer interaction: drag, resize, snap and alignment guides

**Real behaviour.** Controls are dragged and resized on the form with eight handles, snap to
an 8 px grid, show alignment guides against other controls, and support multi-select,
z-order, alignment tools and undo.

**Now.** `bevel::DesignSurface` (done 2026-12-13) hosts an app-owned component model. Each
visual item carries a real bevel widget, which the surface paints through the normal widget
paint path at the item's rectangle, without focus or input, so a designed `Button` looks
exactly like a live one in Classic/XP/Vista. The designed form's frame, gradient/themed
caption and caption buttons come from the real `frame::paint`, not a mock title bar. Its
client uses the form's `Color` (default `clBtnFace`, not white) and the 8 px grid's black
dots stay visible on it. It draws the CB5 eight black handles (VS2002's white outline handles
are a style option), a dotted selection outline, the rubber band and the live drag/size ghost
outline.
Click selects; Shift/Ctrl+click toggles; a background drag marquee-selects everything it
touches; eight handles resize the single selected item; dragging moves the selection with
grid snap (Alt bypasses); Delete removes; plain arrows nudge and Shift+arrows resize, with
the tools' Ctrl conventions selected by `DesignKeyboard`; `guides(true)` adds optional
VS2005-style alignment lines (off by default because they did not exist in 2002). The app
gets `DesignEvent::{Select, Move, Resize, Delete, Create}`; moves and resizes are sent after
mouse-up (or a key press) with before/after rectangles, and the demo's undo stack consumes
them. Bevel Studio and Bevel Workbench both use it, with the Object Inspector/Properties
grid and the surface staying in sync; the form's Color row shows `clBtnFace` and the
surface follows it, including a theme change or an inspector edit.

### 16. Design-time component layer

**Real behaviour.** The form displays non-visual components (timers, data sources) in a tray
below the form and component glyphs; breakpoints, tab order and hints can be shown as
overlays.

**Now.** `DesignItem::tray(id, name)` puts a non-visual component in a 24 px strip under the
form, VS.NET style, and `DesignItem::component(id, rect, name)` draws CB5's 32×32 glyph with
the name underneath on the form itself. Both are selectable, paint a supplied `Image` glyph
when the app has one, and are movable (the CB5 glyph) or fixed (the tray). Bevel Studio shows
its `Timer1` as a CB5 stopwatch glyph; Bevel Workbench shows `timer1` in the tray. A component
without a supplied picture gets a neutral generic tile, never a help/question marker.

### 17. Rulers, zoom and the scrollable design surface

**Real behaviour.** The designer scrolls and zooms (50–200%), with optional rulers and
alignment palette windows.

**Now.** `DesignSurface` sizes itself to its form plus margins (`auto_size(true)`), so putting
it in a `ScrollBox` gives real scroll bars and coordinate-correct hit testing. Both examples
use `ScrollBox::fill_viewport(true)`, which stretches the surface to at least the pane so the
workspace colour covers the whole document and workspace clicks reach the surface. Grid dots,
handles and hit tests stay in logical pixels.
**Still wanted.** `zoom` (50–200%), optional rulers and the alignment palette window.

### 17a. Main menu and the Menu Designer

**Real behaviour.** A `TMainMenu` component is a non-visual 32×32 glyph on the form.
Double-clicking it opens a sizable Menu Designer window titled `Form1->MainMenu1`, with a
menu bar, drop panels and a dotted placeholder at the end of each list. Selecting a
placeholder and typing fills the Object Inspector's `Caption`; Name is derived from it.
`Ins` inserts, `Del` deletes, the context menu offers Insert/Delete/Create Submenu, `-` is a
separator, and Unit1.h gains `TMenuItem *File1;` declarations. The form shows the menu live.

**Now (closed 2026-12-13).** The example has a `MainMenu1` glyph; double-clicking it opens a
floating 300×200 `Form1->MainMenu1` Menu Designer tool window containing the shared
`MenuBarPreview` (`MenuPreviewStyle::Vcl`). Its dotted slots create blank items and focus the
Object Inspector's Caption row; right-click shows the real Insert/Delete/Create Submenu menu;
the header declarations are regenerated. The designed form paints only the real menu bar (no
slots or panels), and its controls start below it.

**Still wanted.** Drag-to-reorder and template/RC import.

### 17b. Non-visual component editors (ImageList and ActionList)

**Real behaviour.** Double-clicking a non-visual component glyph, or choosing its editor verb
in the designer's context menu, opens the component's editor. `TImageList` opens a fixed
`Form1->ImageList1 ImageList` dialog with a selected-image preview, Transparent/Fill colour
combos, Crop/Stretch/Center options, the image strip with its indexes, Add/Delete/Clear/
Export and OK/Cancel/Apply/Help. `TActionList` opens a resizable
`Editing Form1->ActionList1` tool window with New Action/New Standard Action, Delete, Move
Up/Down, the category list and the action list; the Standard Action Classes dialog is a
multi-select category tree. The Object Inspector shows the ImageList's Count/Height/Width/
Masked/BkColor and the ActionList's Images link, gives every control an Action combo, and
follows an action selection with Caption/Category/Checked/Enabled/Hint/ImageIndex/ShortCut/
Visible/OnExecute.

**Now (closed 2026-12-14).** `src/comp_editors.rs` contains the models and dialogs; the demo
form carries `ImageList1` and `ActionList1` beside `Timer1`/`MainMenu1`, and the Win32 and
Standard palette pages carry their original glyphs. Add… uses bevel's fake-file-system Open
dialog and generates an original 16×16 sample picture; the framed picture strip is drawn by
the app on a `Canvas`. Assigning Button1's Action copies Caption/Enabled/Hint from the action,
as VCL does. The editors are app code on the public widgets, not new common dialogs.

**Still wanted.** Real image decoding/export and a file-backed image list; action
`OnExecute` handler stubs in the generated source; action links to other live controls'
properties; standard action classes beyond the Edit/Window/Help sample; ImageList overlay
images; and a drag/move UI for images inside the strip.

### 17c. Data access and data controls at design time

**Real behaviour.** The Data Access palette page carries TDataSource, TTable and TQuery, and
the Data Controls page TDBGrid, TDBNavigator, TDBEdit and TDBText. The Object Inspector edits
TTable's DatabaseName, TableName and Active; activating the table at design time fills a
connected DBGrid in the form designer. Double-clicking the table opens the Fields Editor
(`Form1->Table1`) with its navigator bar, persistent-field list and Add fields…/New field…/
Add all fields/Select All/Delete menu; a persistent TField exposes FieldName, DisplayLabel,
DisplayWidth, Alignment, ReadOnly and Visible, and DisplayLabel/Visible change the grid's
columns live. Run → Run shows the designed form with a live DBNavigator.

**Now (closed 2026-12-14).** `src/data_access.rs` owns three original in-memory tables
(`customer.db`, `orders.db`, `parts.db`, thirty deterministic rows each), the table's
DatabaseName/TableName/Active state, the persistent fields and the Fields Editor/Add Fields
dialogs. The Object Inspector lists the full alphabetic CB5 published rows for TTable,
TDataSource and TDBGrid; only DatabaseName, TableName and Active (and the DataSet/DataSource
links) are functional, the rest hold and display their values. The DBGrid is bevel's `Grid` (the Data Desk's widget) and the navigator is a
`ToolBar` of ten raised original 16×16 glyphs, disabled by the browse/edit state. The designer and the running form rebuild from the
same model, so Active, field edits and navigator buttons stay in step.

**Still wanted.** A real BDE/provider and database file I/O; calculated/aggregate fields with
their expression editor; lookup fields and their `LookupDataSet` links; DBGrid column
reordering and the Fields Editor's drag-to-reorder; master/detail and parameterised queries;
and dataset-state rules beyond the demo's browse/edit enablement (for example Insert/Delete
on an empty or read-only table).

### 18. Component palette scrolling and multiple rows

**Real behaviour.** Each palette page is a multi-row, scrollable strip. Arrows scroll the
strip sideways; drag the splitter above it to show more rows; hover shows the component name.

**Now (closed 2026-12-14).** `bevel::ComponentPalette` is the CB5 palette: a tab row drawn
by the existing tab strip (with the tab row's own scroll arrows) over a flat strip of 28×28
component buttons, the fixed pointer at the left, and 11 px scroll arrows at the strip's ends
when the buttons overflow. `on_pick(page, component)` arms a component; clicking the pointer
clears it, and a Shift+click keeps the pick armed through `clear_pick` for repeated
placement. `rows(n)` (or dragging the palette's bottom edge) wraps the strip into more rows
instead of scrolling. A right-click menu has Properties… (the Palette Properties dialog:
page Add/Delete/Rename/Move Up/Move Down, components with images, Hide/Show, drag to reorder
or move to a page), Show Hints and Hide. `PaletteLayout` is RON; Bevel Studio applies edits
live and dumps it beside the dock and band layouts under `BEVEL_DUMP_LAYOUT`. The widget's
roles are the tab list, toolbar and buttons; arrow keys move between buttons. Hints go
through the app-wide tooltip. The default Studio frame is pixel-identical (the pointer uses
`PointerStyle::Flat` to keep the archived 2002 frames).

**Still wanted.** Installing component packages, the large/small icon choice, and a real
splitter row above the palette (the bottom-edge drag and `rows(n)` cover the behaviour; no
extra 3 px row is inserted so the default frame stays pixel-identical).

### 19. Palette customization, component install and hints

**Real behaviour.** Right-clicking the palette opens a menu to configure pages, show/hide
components, install packages and choose between large/small icons. Tooltips name each
component.

**Now (closed 2026-12-14).** `ComponentPalette` buttons carry their own hints (the component
name by default) and the app-wide tooltip shows them; Show Hints in the palette's context
menu suppresses them. The right-click menu and the Palette Properties dialog
(`PaletteProperties`, `Ui::palette_properties`) cover pages and components: Add/Delete/Rename
and Move Up/Move Down for pages, Hide/Show and Move Up/Move Down for components, and dragging
a component row onto a page row moves it there (onto the component list reorders it). Every
edit applies live; Cancel restores the arrangement the dialog opened with. `PaletteLayout`
persists pages, visibility, order, rows and hints as RON.

**Still wanted.** Component packages and the large/small icon choice.

### 20. Toolbar customization, docking, floating and overflow

**Real behaviour.** Toolbars can be dragged to another edge, floated, hidden from a
check-list, customized with add/remove buttons, and show a chevron when their buttons don't
fit.

**Now (2026-12-14).** `bevel::ToolBand` is a top-edge host for named `ToolBar` bands. Drag a
gripper along its row, before another band or into a new row below the last; drop it farther
away to float it in the dock system's small-caption tool window (double-click the caption to
dock it back). A narrow band draws the 13 px overflow chevron, whose menu lists the hidden
buttons with images, an Add or Remove Buttons check-list and Customize…. Right-click a band or
the empty row for the band check-list and Customize…; the modal dialog has Toolbars
(check-list with New/Rename/Delete/Reset) and Commands (Categories, image-bearing Commands,
and a band strip to drop a command on) tabs. `ToolBandLayout` is RON like `DockLayout`, and
both examples reset and (under `BEVEL_DUMP_LAYOUT`) dump it beside the dock layout. Bevel
Studio uses Standard, View, Debug and Custom bands; Bevel Workbench uses Standard, Build,
Debug and a hidden Layout band. The default frames and all existing snapshots are unchanged.

**Still wanted.** A modeless Customize dialog that can drag a command straight onto the live
bands (the modal dialog supplies a band strip instead), and the Options tab (omitted).

## Lists, trees and messages

### 21. Editable list and tree labels (closed for trees)

**Real behaviour.** Renaming a file or a project item edits the label in place; the tree also
supports checkboxes, drag-and-drop and multi-column report mode.

**Now (2026-12-14).** `TreeView::editable_labels(true)` plus `on_label_edit(node, text)`
start an in-place edit with F2 (or `begin_edit`), commit with Enter or a lost focus, cancel
with Esc and report only user-committed changes. The Project Manager's Rename uses the same
API from its context menu, so the tree, editor tab and .cpp `#include` stay in step;
`TreeNode::bold` draws a changed unit's caption bold and `TreeNode::dimmed` grays a hidden
file's glyph. `TreeView::hit_test` and `Ui::theme_metrics` let an app build the right-click
menu for the node under the pointer.

**Still wanted.** Tree checkboxes and drag-and-drop, a multi-column report tree, and
`ListView` cell editors. The project tree itself is no longer read-only.

### 22. Message pane behaviour

**Real behaviour.** Build messages have severity icons and colour, are grouped by file, can be
filtered, and double-clicking one opens the file at the line. A build progress bar and a
cancel button appear in the status bar.

**Now (2026-12-13).** Make (Ctrl+F9) and Project → Build run the example's simulated C++
checker over the live Unit1.cpp text (undefined member calls, missing `;`, unbalanced braces,
unused locals). Make clears the Messages list first, then adds one header-less single-column
line per diagnostic (`[C++ Error] Unit1.cpp(13): E2451 …`, `[C++ Warning] …`); compile and link
progress stays in the progress box, so a fresh pane holds only `[Hint] The designer …` and a
clean Make only its `[C++ Hint]` line. `on_activate`
jumps to the line, the first error is selected and the editor jumps there with its red line
band and the caret. CB5 has no squiggles, so Studio paints none. The shared
`examples/shared/check.rs` scanner supplies the diagnostics, the CB5 progress dialog
(Project/Status/Current/Total/Hints/Warnings/Errors, progress bar, OK after errors) is driven by
an app timer, and the Ln/Col panel follows the error, breakpoint and Code Explorer jumps.
Alt+F8/Alt+F7 cycle errors. **Still wanted.** Per-row severity colours/icons in `ListView`, a
message filter, a build progress panel in the status bar with Cancel, and grouping by file.

**Needed API.** Per-row/per-cell colours and images in `ListView` (owner-draw rows), a
filtered row model, and `StatusBar` progress panels.

### 23. List view details

**Real behaviour.** Report lists auto-size and reorder columns, group rows, show tooltips for
clipped cells, support drag selection and inline editing.

**Now.** `ListViewStyle::{Report, LargeIcon, SmallIcon, List}` covers the four Win32 view
modes: large icons wrap labels and unwrap the selected label, small/list views use a separate
16×16 image list, and icon views move the caret in two dimensions. Report columns still
resize. **Needed API.** `Column::auto_size`, `Column::reorderable`, `ListView::cell_edit`,
cell tooltips and owner-draw callbacks; drag selection is still pointer-only, not a marquee.

### 24. Tooltips and hints

**Real behaviour.** Every toolbar button, palette glyph, status panel and clipped tree label
shows a small delayed tooltip.

**Now.** Every widget has `hint`/`set_hint` through `Base`; the hint is also its accessible
description. `ToolButton::new(caption)` uses the caption as its hint unless `ToolButton::hint`
overrides it, so the main toolbar and the component palette show theirs without per-button
code. The app-wide tooltip uses Win32's 500 ms initial delay, 5 s autopop and 100 ms reshow;
`Ui::set_tooltip_options` changes them and `Ui::set_tooltips_enabled` turns them off. Tooltips
are popups (their own windows on the desktop), so they can extend past the form; they hide on
press, key, wheel, leave, menu or drag. Classic, XP and Vista Basic each draw their measured
box. Status-panel and clipped-tree hints are still app work: the widgets have the API, but the
examples do not set hints on those parts yet.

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

**Status.** bevel now has `MdiHost`/`MdiChild` (framed child windows, activation, cascade/
tile/arrange icons, maximize into the menu bar, minimized icon bars, Ctrl+F6 and Ctrl+F4) and
`MdiHost::window_menu_items` builds the numbered Window menu with its check and *More
Windows...*. This demo still has a single top-level form and does not use them; see
`examples/notebook` for an MDI app.

## Cross-cutting

### 28. Undo/redo framework

**Real behaviour.** Every designer move, property edit and text edit is undoable with a
description shown in the Edit menu ("Undo Move Button1").

**Now.** Both examples have a simple app-side undo/redo stack: a snapshot of the component
model before each designer move/resize/create/delete/property edit, restored by Edit →
Undo/Redo (the menu items enable and disable). The `DesignSurface` messages carry before and
after rectangles, so an app that wants command objects can build them instead of snapshots.
**Still wanted.** A shared `UndoStack` trait/helper for `Edit`/`Memo`/designer commands with
the action name in the menu, and merging property-edit commands.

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

**Needed API.** AccessKit wiring (`DESIGN.md` §11) and keyboard navigation in the
`DesignSurface`. The `PropertyGrid` is fully keyboard-navigable (arrows, pages, Home/End,
typing, Enter/Escape, Tab, Alt+Down, Ctrl+Enter and the tree keys) and exposes its role, name,
value and a boolean row's checked state. `DesignSurface` is focusable, exposes
`Role::DesignSurface`, takes arrows/Delete/Escape, and lets Shift/Ctrl modify a click or a
marquee; screen-reader wiring is still missing.

### 32. Object repository management

**Real behaviour.** File → New Items reads the installed repository, lets the user add,
delete and describe pages and items, persists the package list, sorts by name/description/
date/author in Details view, and the Copy/Inherit/Use choice changes what is created (a copy,
a derived class, or a direct edit of the repository item). The wizards are multi-page flows.

**Now.** `examples/ide/src/new_items.rs` recreates the dialog's shape with original pages,
items and glyphs: page tabs, the four list views, the per-page radio enablement and real
Form/Frame/Unit/Data Module/Thread Object creation. The project page's Inherit and the
repository's Use are enablement only; this demo has no on-disk repository to derive from or
open.

**Needed API.** No new widget API is needed for the dialog: it is built from `PageControl`,
`ListView`, `RadioButton`, `Button` and `Menu`. The missing pieces are app/model work (a
repository store and wizard pages) and `ListView` Details sorting (column clicks are exposed
through `on_column_click`, but sorting is app-side).

### 33. Project Options beyond the demo's model

**Real behaviour.** C++Builder's Project Options dialog writes every page into the project
file: the Forms page's main form and auto-create list, Application title/help/icon, compiler
and linker switches, include/lib/object/output paths, conditional defines, version resource
keys, runtime packages and IDL/assembler settings. The Default check box also writes the
current pages to the default-project template, and node-level options override individual
units.

**Now.** `examples/ide/src/project_options.rs` recreates the dialog with twelve neutral tabs,
the Forms page's real dual-list mover and main-form combo, and an Application title that
reaches the demo's Run message. Every other page is representative: the compiler radios and
warning checks, paths and package list are editable controls with no build behind them, Load
Icon and the path Browse buttons report a status line, and Default is a check box only.

**Still wanted.** A project model and writer for every page, a node-level override dialog, an
icon picker, and a folder picker for the directory rows. The dialog itself needs no new widget
API; it uses `PageControl`, `ComboBox`, `ListBox`, `Edit`, `CheckBox`, `RadioButton`, `Label`,
`GroupBox` and `Button`.

### 34. Environment Options beyond the Editor page

**Real behaviour.** C++Builder's Environment Options has pages for editor display and colours,
code insight, form designer, palette, library, environment variables, explorer, international
settings and more. The editor's colour page can set foreground and background per element, and
the font picker previews the fixed-width face.

**Now.** `examples/ide/src/env_options.rs` implements the Editor page: Display (face, size,
gutter, right margin) and Colors (element list, 16-colour foreground/background grid,
Bold/Italic/Underline and a live sample). OK applies the face, size, gutter, foreground colours
and bold to the real code Memos. The **Derived** limits are: `Span` has a foreground colour and
bold only, so background and italic/underline are stored but not painted; the right margin is a
stored guide rather than a painted column; and the dialog covers only the Editor page of the
real multi-page Environment Options.

**Still wanted.** Background/italic/underline spans in `Memo`, a painted right-margin guide,
and the remaining Environment Options pages. Those are app/model work on top of the existing
widgets.

### 35. Expression evaluation and the Debug Inspector (done)

**Real behaviour.** Run → Evaluate/Modify (Ctrl+F7) opens the small modeless
Evaluate/Modify window: an expression combo with history, a read-only Result memo, a New value
field and Evaluate / Modify / Watch / Inspect / Help. Evaluate shows a value or a compiler-like
error; Modify writes the value back and every debug window follows; Watch appends the
expression to the Watch List. Run → Inspect (Alt+F5) opens one Debug Inspector per object, with
Data, Methods and Properties pages and the object's type in a status line. While the program is
stopped, hovering an identifier in the editor shows a `name = value` data tip. When nothing is
stopped the dialog says `Process not accessible`.

**Now (2026-12-14).** `examples/shared/eval.rs` is the small shared evaluator: integer, boolean
and quoted-string literals, `+ - * / % == != < > && || !`, parentheses, member paths
(`Edit1->Text`, `this.button1.Text`), and a single assignment for Modify, with
`Undefined symbol 'x'`, `Expression syntax` and `Division by zero` results. It is included by
both examples and unit-tested. Bevel Studio's Evaluate/Modify window and Debug Inspector are
built from `ComboBox`, `Memo`, `Edit`, `Button`, `PageControl`, `TabSheet` and `Grid`; the
narrow inspector has a read-only `Edit1: TEdit $00A3F2C0`-style combo, Data/Methods/Properties
tabs filled from the demo's original TEdit catalogue, a two-column grid and a type status line,
and an object-valued row opens another inspector. Modify updates Local Variables, Watch List
and the editor tips through one override list, and history survives closing the dialog. The
editor's existing `Memo::hover_hint` supplies the data tip while the scripted run is stopped.

**Still wanted.** A real debugger/type system instead of the demo catalogue: casts, pointer
arithmetic, arrays/records, function calls, side effects, floating point, overloads and enum
names; a separate Modify error state; expression breakpoint conditions; and additional
inspector pages (Events, nested object drill-down in the inspector grid). The catalogue's
types and member lists are representative original demo data.

### 36. CPU, disassembly, registers, flags, memory and stack windows (done)

**Real behaviour.** View → Debug Windows → CPU (Ctrl+Alt+C) opens C++Builder's CPU window: a
resizable tool window with Disassembly, Registers, Flags, Memory dump and Machine Stack panes
separated by splitters. The Disassembly interleaves the program's source lines with address,
instruction-byte and mnemonic rows and marks the current instruction with a green arrow and
breakpoints with red rows. The Registers and Flags panes colour the values the last step
changed; the Memory pane shows an address, eight hex bytes and ASCII, and the Stack pane an
address and dword. Each pane has its real context menu, and F7/F8 step while the window has
the focus.

**Now (2026-12-14).** `examples/shared/cpu.rs` supplies a deterministic register snapshot, a
short instruction listing, a memory image and a stack per debug-script step. The CPU window is
an 800×520 `ToolWindow` form built from five read-only `Memo`s and ordinary `Splitter`s, with
10 pt bevel Mono. `Memo::highlighter` colours changed register values and flags red through a
shared changed set; the disassembly uses the same mark margin, dot/arrow images and row
highlights as the code editor. The context menus run to the current line, open a small
`Go to Address` dialog, toggle a breakpoint, follow ESP into the memory pane, increment,
decrement, zero or change a register, and switch the memory between bytes, words and dwords.
`FormBuilder::on_key` (new, generic) keeps F7/F8 working while a CPU pane holds the focus.

**Still wanted.** A real decoder and process: the listing is fixed sample data, editing a
register does not feed the source-level Locals or evaluator, Go to Address browses the fixed
listing rather than arbitrary memory, and Run to Current/Follow use the script's source line
and ESP instead of a decoded operand. The real window also offers a search in memory, a
floating-point view and editable memory bytes; none is modelled.
