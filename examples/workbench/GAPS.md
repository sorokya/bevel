# Bevel Workbench: gaps against a 2002-era .NET IDE

The workbench recreates Visual Studio .NET 2002's *shape* with bevel's widgets. This file lists
the features the real environment has that the demo cannot express, with the behaviour and a
suggested API. It also records the gaps the example closed or narrowed in bevel (categorized
property rows with sorting and category metadata, the description pane, the flat command bars
with the icon gutter, toolbar tooltips, the design surface, the standard Font/Color
editors, and the Solution Explorer's editing menus and Add Reference dialog) so the next
widget can start from them.

The suggestions keep the design rules in `DESIGN.md`: retained widgets, `Handle<W>`, messages
from user actions only, no `Rc<RefCell<…>>` in app code, no new dependencies, and no per-frame
allocation.

## Closed in this example

### 1. Categorized property rows

**Real behaviour.** The Properties window can sort by category. Category headers (Appearance,
Behavior, Layout, …) span both columns, have a `+`/`−` box, and expand to their properties.
The categorized view paints white property rows and a grey header band.

**Now.** `PropertyRow::category(name, rows)` creates a `PropertyKind::Category` row: it spans
both columns, paints `Scheme::button_face` on the window field, starts expanded, and toggles
with its expander box, Enter, or a double-click. A grid that has a category row paints the
VS2002 way (white field, black values); a flat grid keeps the CB5 Object Inspector's grey
field and navy values. The app still chooses the order and the membership; there is no
`sort` option on the grid.

**Now (closed 2026-12-13).** `PropertyGrid::sort(PropertySort::{Name, Category})` with a
stable sort, per-row `PropertyRow::category_of` metadata that builds the bands, and
`PropertyRow::default_value` (a changed property's name is drawn bold, as VS2002 does). The
workbench now supplies one flat row list and lets the grid group it; the Categorized and
Alphabetic toolbar buttons switch the sort. This example still paints the category band from
the Classic/theme face colours; a dedicated XP/Vista category-header part remains optional
polish.

### 2. Property description pane

**Real behaviour.** A pane under the grid shows the selected property's name and a short
description, toggled from the Properties window's context menu.

**Now.** `PropertyGrid::description(true)` reserves a 58 px pane; `PropertyRow::description`
supplies the text; the selected row's name is drawn bold over a wrapped description.
`selected_description()` exposes it, `set_description_visible` toggles it silently, and
`PropertyRow::description_text` reads a row's text. Selecting another row updates the pane
without a message.

**Still wanted.** A draggable divider between grid and pane, a context-menu toggle, rich text
(or at least a second line of help), and `F1` linking the selected property to Help.

### 3. The menu designer

**Real behaviour.** Adding a `MainMenu` puts a "Type Here" strip under the form's caption
and `mainMenu1` in the component tray. Clicking a "Type Here" box edits in place; Enter
creates the item and adds boxes to its right and below. Selecting a top-level item opens its
drop panel, arrow keys move between items, F2/typing renames, Insert/Delete edit, `-` makes a
separator, and the Properties window edits Text/(Name)/Checked/Enabled/Shortcut/Visible.
The designer paints the same bar, items, separators and popup as the running menu.

**Now (closed 2026-12-13).** `MenuBarPreview` is the general design-time painter. The
workbench's `DesignSurface` hosts it inside the designed form, with VS.NET's "Type Here"
boxes, in-place text entry, keyboard navigation and the Properties-window round trip; the C#
`InitializeComponent` lines are regenerated from the item tree. The same widget serves the
Menu Designer tool window (`MenuPreviewStyle::Vcl`).

**Still wanted.** Drag-to-reorder menu items, the context menu's Insert New/Separator and
Cut/Copy/Paste, and the real `.resx`/`InitializeComponent` order (the demo keeps a compact
generated block).

### 4. Tooltips on the toolbars

**Real behaviour.** Resting on a toolbar button shows its caption in a small delayed tooltip.

**Now.** Every widget has `hint`/`set_hint` and `ToolButton` defaults its hint to its caption,
so the workbench's standard, build, Solution Explorer and Properties toolbars have tooltips
without extra code. The delays, placement, dismissal and Classic/XP/Vista drawing are the
library's (M6).

### 5. Solution Explorer project editing (closed 2026-12-14)

**Real behaviour.** The Solution Explorer's toolbar and context menus build, add, remove,
rename, exclude and inspect projects and files; Show All Files reveals `bin`/`obj` and the
form's `.resx`; F2 renames in place; Add Reference opens the three-tab component picker.

**Now.** The tree is model-driven (`src/solution.rs`): the real toolbar's View Code, View
Designer, Refresh, Show All Files and Properties act on the selection, and the solution,
project and file menus carry the VS2002 commands. Show All Files lists `bin`/`obj` and
`Form1.resx` with `TreeNode::dimmed` glyphs. Rename uses `TreeView`'s label editing (Enter
commits, Esc cancels, a message reports the change) and updates the document tab. Properties
shows Build Action, Custom Tool, File Name and Full Path for a file. Add Reference is a real
modal with .NET/COM/Projects tabs, a Component Name/Version/Path list with Browse/Select
beside it, a Selected Components list (Component Name/Type/Source) with Remove, and a
right-aligned OK/Cancel/Help row. Select adds the highlighted rows, Remove takes rows out,
and OK adds the remaining references to the model and the References node.

**Still wanted.** The Add Reference dialog's real assembly enumeration and GAC paths, drag
and drop into the tree, and multi-project build ordering.

## Window management

### 3. Multiple groups per dock zone

**Real behaviour.** VS2002 stacks several tool groups in one dock zone, each with its own
caption and tab strip, separated by splitters.

**Now.** M5's group support is in `DockHost`: each zone holds an ordered list of tabbed
groups, separated by a splitter along the zone's axis (groups stack vertically in left/right
zones and side by side in top/bottom zones). Dropping on a group edge creates a group at that
seam; dropping in its middle joins its tabs; an empty group disappears. `Ui::dock_new_group`
creates one programmatically. `DockLayout` stores each group's weight and active flag (old
layouts load as one group per side), and Reset Layout restores the arrangement. F6 visits
every group. The workbench uses one host with two right groups (55/45), which removed the
nested host and its ~40 px document strip.

### 4. Document tabs vs. tool-window tabs

**Real behaviour.** Document tabs are square, sit on the document strip and group source files;
tool windows have captions with pin/close and bottom tabs for sibling windows.

**Now.** M5's `DockHost` does both. The workbench uses document tabs for Start Page/designer/
code and tool captions for the rest. Dragging a tab re-docks it; double-clicking a caption or
floating title bar toggles the pane. The strip has the M6 behaviours: drag-to-reorder
(4 px threshold, Esc cancels), the VS2002 `DirtyMarker::Star` modified marker (`*`), optional
per-tab close glyphs and middle-click (both off in the workbench, as in VS2002), the single ×,
and the ▼ "Active Files" drop-down that lists every open document with the active one checked;
choosing one activates and scrolls it into view. Ctrl+Tab / Ctrl+Shift+Tab walk the documents in
MRU order and Ctrl+F4 closes the active one.

**Still wanted.** A second document group (tile) and a splitter between document groups.

### 5. Office-XP flat menus, toolbars and the icon gutter (closed)

**Real behaviour.** VS2002's menus and toolbars are flat Office-XP style: no 3-D menu border,
a hover highlight, a vertical icon gutter in drop-down menus, toolbar grips and an overflow
chevron. Menus show accelerator underlines only after Alt.

**Now.** `CommandBarStyle::Flat` (opt-in with `Ui::set_command_bar_style`) draws the flat menu
bar, the attached open title, a near-white popup with a 24 px icon gutter, a pale hot row with
a 1 px selection border, boxed checks, separators after the caption column and a soft shadow.
`MenuItem::image` plus one app-wide `Ui::set_menu_images` `ImageList` fills the gutter;
`ToolBar` gets the flat face, bare/hot/pressed/checked button tints and a dotted left gripper.
The workbench turns the style on for its menu bar and all its toolbars and uses its original
16×16 glyphs. The colours are derived from the scheme, so View → Theme keeps the style in
Classic, XP and Vista; Bevel Studio stays native. Accelerator underlines still follow the
theme's `KeyboardCues`. See `docs/milestones/M6.md` for the measurements and sources.

**Still wanted.** The overflow chevron and customisation/drag-to-reorder (GAPS item 6 has the
toolbar combo and split drop-down suggestions), and a per-item "show icons" toggle rather than
the style's always-on gutter.

### 6. Embedded combo boxes and drop-downs in toolbars

**Real behaviour.** The standard toolbar has a Find combo; the debugging toolbar has Solution
Configurations and a Start/Continue drop-down with a green arrow.

**Now.** `ToolBar` has push, check, separator and drop-down (menu) buttons and a fixed 16×16
icon slot. The workbench's build toolbar uses ordinary buttons; there is no embedded combo.
The separate Debug toolbar appears while the simulation is broken (`[break]`) and carries
Continue, Stop, Step Into/Over/Out and Toggle Breakpoint, using the same original glyphs; it
still has no Solution Configurations or Start drop-down.

**Still wanted.** `ToolBar::control(ComboBox::new())` (or a general child slot) and
`ToolButton::drop_down` with a split arrow. This is the last piece that makes the two toolbar
rows look right.

### 7. Auto-hide strips with rotated labels and flyouts

**Real behaviour.** A pinned-off pane collapses to a tab with its title rotated 90°; hovering
opens a flyout over the client area.

**Now.** M5 draws the strip and flyout; the title is rotated a quarter turn clockwise with
the 8×8 window glyph above it, and the workbench starts with both left panes auto-hidden
while the pin/close/flyout gestures work.

**Still wanted.** The little pushpin/close buttons on the strip tab and Alt+- for the window
menu.

## Properties and the object model

### 8. Real property metadata and value editors

**Real behaviour.** A property carries a category, display name, description, default value
and editor, and the grid sorts, bolds changed values and opens modal font/colour editors.
Events are a separate tab with a handler gutter.

**Now.** `PropertyRow` has a kind, id, children, expansion, description, category metadata, a
default value, an optional 16×16 image and per-row spin/dialog flags. The workbench's grid
edits text/integers, booleans, enums and colours, nests Location/Size/Font rows, bolds
changed properties and opens the real `FontDialog` for Font and `ColorDialog` for
BackColor/ForeColor. Font results are applied to the designed control's face and size (the
designer paints it), and colour results to the app model and the designed form's BackColor
where the surface supports it.

**Still wanted.** A `Property`/`PropertySource` trait (get/set/attributes), value copy/paste,
undo, and the Events tab with real handler stubs (the lightning toolbar button is still a
status message here).

### 9. A designer surface

**Real behaviour.** The Windows Forms designer lays out live controls, snaps to a grid, shows
selection/marquee/resize handles, alignment lines and a component tray, and writes
`InitializeComponent`.

**Now.** Form1.cs [Design] uses `bevel::DesignSurface` (done 2026-12-13). The designed
controls are real bevel widgets painted through the normal paint path at design size, so the
form faces look exactly as they will at run time. The designed form is painted by the real
window frame code in the active theme (its gradient/themed caption and caption buttons), not
a mock title bar, around a fixed client area. The client shows the form's BackColor (default
`Control`, the theme face, not white) and the grid's black dots stay visible on it. The surface draws the 8 px dotted grid,
VS.NET-style white-outline handles on the primary selection (black handles on the others), a
marquee, drag/size ghost outlines and a component tray. The document's scroll box fills the
surface to the viewport, so the workspace covers the whole pane rather than only the scrolled
content. Click/Shift/Ctrl
select, dragging and resizing snap to the grid (Alt bypasses), the keyboard uses the VS
conventions (plain arrows nudge, Ctrl+arrows move a grid step, Shift+arrows resize), and
Delete removes. `DesignEvent::{Select, Move, Resize, Delete, Create}` carry selections and
before/after rectangles; the app owns the model and an undo/redo stack. Selecting a Toolbox
item arms the surface; a click or drag on the form places a control. `timer1` is non-visual
and appears in the tray with an original stopwatch glyph, and selecting it fills the
Properties window as any other component.
The Properties grid and the surface stay in sync in both directions.

**Still wanted.** Writing `InitializeComponent`, drag-to-form from the Toolbox (the demo
arms a click/drag tool instead), z-order commands, and the designers' alignment dialogs.

### 10. Live code intelligence

**Real behaviour.** The C# editor has IntelliSense, a navigation bar, outlining, a line/column
status that follows the caret, and a modified marker.

**Now.** Form1.cs is a real `Memo` with a line gutter that follows `on_scroll`, a C# token
highlighter, and a caret jump from the Task List. `Memo` now has `on_caret`, so the Ln/Col/Ch
status follows every user caret move (typing, arrows, clicks) as well as text changes, scrolls
and programmatic jumps. `.` opens a VS.NET-style member list for `this`, `button1`, `label1`,
`textBox1`, `checkBox1`, `MessageBox` and `Console` (16×16 kind glyphs and a grey type column
from `CompletionStyle::IntelliSense`), and `(` shows parameter info with three
`MessageBox.Show` overloads, the current argument bold and a `1 of n` counter. Ctrl+Space
offers the file's types and keywords. Typing marks Form1.cs dirty in the document tab (`*`),
and File > Save clears it. The symbol table is a small fake table in the example.
Edit → Find and Replace → Find in Files (Ctrl+Shift+F) searches Form1.cs,
Form1.Designer.cs and AssemblyInfo.cs and puts the results in Find Results 1; the editor
itself still has no in-editor find bar.

**Still wanted.** A real semantic model (Roslyn/LSP), an outline/fold model, an in-editor find
bar, a navigation bar, and a modified flag the document tab can draw.

## Lists, trees and the start page

### 11. The Toolbox's collapsible category list

**Real behaviour.** The Toolbox has a tab strip of categories, a collapsible list of item
tiles with 16×16 icons and captions, a pointer tool, scroll arrows, and drag-to-form. Its
categories are context-sensitive.

**Now.** The workbench's Toolbox is a `TreeView` with category roots and item nodes; the
flyout shows it. Picking Button, Label, TextBox, CheckBox or Timer arms the `DesignSurface`
and the next click/drag on the form creates the component; Timer goes to the tray. There is
no tile layout, pointer state, scroll arrow pair or drag from the toolbox itself.

**Still wanted.** A `Toolbox` widget (or a `ListBox` tile mode plus collapsible section
headers) with drag-to-form. A categorized `PropertyGrid` could grow a section-list mode, but
the tile layout is list-specific.

### 12. Start Page hyperlinks and the task list's inline editor

**Real behaviour.** The Start Page is an HTML surface with hoverable links; the Task List has
an inline "Click here to add a new task" row and category icons.

**Now.** The Start Page is a `Canvas`; click rectangles are app-side and there is no hover
underline or hand cursor. The Task List is a plain `ListView`; rows jump to code but cannot be
added or edited.

**Still wanted.** Inline links in `Canvas` (a link part or a `LinkLabel`) and an editable list
cell/list header. These are small but general; neither is required for the shell's shape.

## Tests and platform

### 13. What the example tests

The harness covers the first frame in all themes, designer selection and dragging, the
Properties grid in both directions, undo/redo, Toolbox creation (a control and a tray Timer),
Start Page navigation, Solution Explorer switching, Task List jumps, the build timer, sorting,
category expansion, View toggles, Reset Layout, the stacked right groups and the gutter. It
also covers the New Project dialog's live path line, More/Less and large/small-icon toggle,
its project-node/document creation, and the New File dialog. The browser spec covers the first
frame, the designer, selection, the XP theme and a build.

Known limits: the web spec waits 1.2 s for the build's five timer ticks (the harness drives
`run_timers` directly). The status bar's message panel is a spring, with the fixed caret and
insert panels at the right.

### 14. The New Project wizard's extra pages and folder picker

**Real behaviour.** VS.NET's New Project dialog filters the templates by the installed
languages and platforms, remembers the last location, can browse for a folder with the shell's
Browse For Folder dialog, can create a separate solution directory and name, and some
templates continue into a multi-page wizard. New File uses the same two-pane shell with more
categories.

**Now.** `examples/workbench/src/new_project.rs` recreates the two-pane dialog with original
project types and templates, the large/small-icon toggle, the description line, Name,
Location, the live generated path and More/Less. OK adds the project node and default files
and opens the main document; New File opens the chosen file kind. The location is a plain
edit, Browse reports a status line, More/Less reserves its row instead of growing the window,
and there is no on-disk project writer or template wizard.

**Needed API.** No new widget API for the dialog shape. The missing pieces are a folder-picker
common dialog, a form-resize request (the same gap as the expanding Color dialog), and app
model work for a real project system.

### 15. The rest of the VS.NET Options tree

**Real behaviour.** The Options dialog's tree holds dozens of pages across Environment,
Source Control, Text Editor, Debugging, HTML Designer, Projects, Windows Forms Designer and
more. Each page persists independently, some pages have nested sub-pages, and a "Show all
settings" check reveals the full list.

**Now.** `examples/workbench/src/options.rs` builds the category tree with the generic
descriptive names and implements Environment > General, Environment > Fonts and Colors, Text
Editor > All Languages and Windows Forms Designer. OK applies the status bar, the code Memo's
face/colours/gutter/word wrap/tab stops and the `DesignSurface` grid/snap; Custom… opens the
real Color dialog, and Use Defaults restores the original text-editor palette. Every other
leaf selects a placeholder page titled after its node.

**Still wanted.** A settings store with per-page persistence (and the real pages behind the
placeholders), bold fixed-width entries inside the font ComboBox (the demo marks the mono face
with a "(fixed width)" suffix because `ComboBox` has no per-item style), and tabbed/MDI window
management behind the General page's layout radio. No new widget API is required for the
dialog shell: it is a `TreeView`, `Panel` pages, `ComboBox`, `ListBox`, `SpinEdit`, `CheckBox`,
`RadioButton`, `Memo`, `Label`, `Button` and `Canvas` swatch.

### 16. Code browsers and Find Symbol

**Real behaviour.** The Class View is a solution-wide, namespace-categorised tree of classes,
bases/interfaces and members with access badges; its toolbar sorts by type, alphabetically or
by access and creates folders, double-click opens the source, and selecting a member fills the
Properties window with its read-only attributes. The Object Browser is a document with a
Browse combo, reference assemblies, an objects tree, a member list and a signature/summary
pane. Find Symbol (Alt+F12) searches symbols with Find what, Look in, Match case and whole
word and fills Find Symbol Results.

**Now (closed 2026-12-13).** Both demos share a line-based outline scanner in
`examples/shared/outline.rs`. The workbench's Class View reads the real `Form1.cs`, shows
`BevelApp1 → {} BevelApp1 → Form1 → Bases and Interfaces`, groups members under
Public/Protected/Private for By Access, and rescans on the same 250 ms idle timer after
typing. The toolbar's dropdown switches the three sort orders and New Folder adds a folder
node. Opening a member activates the code document and selects the name; the Properties
window shows read-only Name, Access, Type and Line rows (new `prop::CLASS_*` ids). The Object
Browser is created on first use from View → Other Windows (Ctrl+Alt+J) and has a Browse combo
(Active Project/Selected Components), the three demo assemblies from a hand-written catalogue,
a member ListView and a bold-signature/indented-summary pane. Find Symbol (Alt+F12) searches
that catalogue and fills a Find Symbol Results bottom tool window. Find in Files
(Ctrl+Shift+F) uses the shared `examples/shared/search.rs` matcher over Form1.cs and the two
generated source files and writes VS2002's criteria/hit/total lines to Find Results 1.
Each matching source line is one row (the totals count all matches, and F4/Shift+F4 jump to
the first match on each line); double-click or F4/Shift+F4 opens the file, selects the match
and leaves the caret there. The status bar acknowledges the search briefly and the dialog is
sized from its content with the measured bottom margin. The shared `TreeView::on_activate` is
the only library API added.

**Still wanted.** A compiler/CodeDOM-backed symbol model and real metadata for referenced
assemblies (the catalogue is original demo data); a full Browse combo with custom component
sets; reference filters and "Browse:" persistence; Class View folders that can be renamed,
dragged and nested; the real Find Symbol scope list, recent-query combo and result columns
(Name/Assembly/Type/Member); and navigation for framework symbols into object-browser docs.
The Class View's By Type grouping and the scanner's member kinds are deliberate
approximations, recorded in `docs/milestones/M6.md`.

### 17. Build errors, the Task List filter and editor squiggles (closed)

**Real behaviour.** Build Solution writes the `.NET` build header, one line per compiler
diagnostic and the `Build: n succeeded, n failed, n skipped` result to Output. The Task List
filters to "Build Error tasks", shows error/warning glyphs with Description/File/Line, and
double-clicking a row opens the file at the line. Failed diagnostics mark the editor with red
and green squiggles whose tooltips carry the compiler message; F8/Shift+F8 visit the errors.

**Now (closed 2026-12-13).** The workbench runs the shared `examples/shared/check.rs` checker
over the real Form1.cs, writes the measured VS.NET output shape, fills the Task List from a
filter combo (Build Error tasks, All Tasks, Comment, Task; default All Tasks, switched to Build
Error tasks by a failed build), draws the red/green `Memo` decorations and puts the message in
their tooltips. Task rows jump, F8/Shift+F8 cycle errors, and a rebuild clears the previous
build's tasks, squiggles and filter rows. Tools → Introduce Errors (demo) supplies one error
and one warning for the first build. The error/warning badges are original 16×16 drawings.

**Still wanted.** A real compiler-backed error model (warnings from the project's actual
options), column-based navigation rather than line/column text, a Task List toolbar with its
Show Tasks and filter icons, severity glyphs inside the Output text, and a build progress
indicator/Cancel in the status bar. The filter is a demo-level combo rather than the real
Task List toolbar, and only the Workbench's Form1.cs is checked (designer-generated code is
not).

### 18. QuickWatch, editable Watch 1 cells and data tips (done)

**Real behaviour.** Debug → QuickWatch (Shift+F9, also on the editor's context menu) opens a
small window with an expression combo, Recalculate / Add Watch / Close / Help and a
"Current value:" Name / Value / Type grid. An object row expands with `+`/`-`; the Value cell
can be edited to change the variable. Watch 1 lets the user type a new expression in the
blank last row, and editing an expression or value re-evaluates it. While broken, hovering an
identifier in the editor shows a `name = value` data tip.

**Now (2026-12-14).** The workbench uses the shared `examples/shared/eval.rs` evaluator and
`debug.rs`'s original object catalogue. QuickWatch is built from `ComboBox`, `Grid`, `Label`
and `Button`; its expanded rows are app state, the Value cell edits through the same assignment
path as the evaluator, and Add Watch fills Watch 1's first empty row. Watch 1's value cells are
editable too, and both windows are fed by one override list so Locals, Autos, Watch and the data
tips stay in step. The editor's `Memo::hover_hint` shows the data tip only while the scripted
run is broken. A context menu with QuickWatch is registered on the form. When nothing is
broken, QuickWatch's value row says `Unable to evaluate expression.`

**Still wanted.** A real managed debugger/expression service (methods, properties with
side effects, indexers, generics, casts, string interpolation, format specifiers and
exception-aware evaluation); the real QuickWatch's group rows (`this`, static members), its
modal frame and its Recent expressions list; a full tree-style value pane (the grid now draws
the VS2002 9×9 +/- boxes through `GridRowDetail`, but it is still a flat row model and the app
owns the expansion state); and a context menu limited to the editor's own rectangle (the
form-level registration also appears over other client areas). The object catalogue and .NET
type names are representative demo data, not reflection over the sample program.

### 19. Disassembly, Registers and Memory windows (done)

**Real behaviour.** Debug → Windows opens VS.NET 2002's low-level views: Disassembly (Alt+8)
as a document tab with black source lines, `00401A3C  push ebp` rows, a yellow
current-statement arrow in the gutter, red breakpoint dots and an Address combo on its toolbar;
Registers (Alt+5) as wrapped `EAX = 0012F5A0  EBX = …` text with changed values red; and
Memory (Alt+6) → Memory 1 with an Address combo, rows of
`0x0012F5A0  48 65 6c 6c 6f 00 … Hello.` and a Columns context menu.

**Now (2026-12-14).** All three are real docked windows: Disassembly is a central document,
Registers and Memory 1 are bottom tool tabs beside Autos, Locals, Watch 1, Call Stack and
Breakpoints, and all start closed until Debug → Windows asks for them. They read the shared
`examples/shared/cpu.rs` snapshot per script step, use 10 pt bevel Mono, the existing mark
margin and the same yellow arrow/maroon dot drawings as the code editor. The Address combos
jump to a script step or memory address; the memory context menu switches 8, 16 or 32 columns;
the disassembly context menu toggles a breakpoint on the selected source line, opens a Go to
Address dialog and follows ESP. Stepping refreshes all three and marks the changed registers.

**Still wanted.** A real managed disassembly (JIT code or IL), a register edit mode, an
editable memory pane, a memory search, and arbitrary-address browsing rather than the fixed
sample listing. The source lines come from the example's C# text while the instruction rows
are the shared sample x86 listing, which a real .NET debugger would not mix.

### 20. Command Window, Server Explorer and Macro Explorer (done)

**Real behaviour.** View → Other Windows → Command Window (Ctrl+Alt+A) is a console-like
`Memo` with a `>` prompt: typing a command opens the IntelliSense list, Enter runs it, `bld`
and `of` are aliases, `immed` switches to the Immediate window (whose caption becomes
"Command Window - Immediate"), `>cmd` returns, `? expression` evaluates while broken, and
Up/Down recall earlier lines. View → Server Explorer (Ctrl+Alt+S) is a machine/database tree
with Refresh, Stop Refresh, Connect to Database and Connect to Server; Data Link Properties
is a four-page modal that adds a connection; expanding a table lists columns and opening one
shows its rows. Tools → Macros → Macro Explorer (Alt+F8) is the Macros → MyMacros → Module1
tree with Run, Edit, Rename, Delete, New Module… and New Macro Project…; running a macro writes
its output.

**Now (2026-12-14).** `src/command_window.rs`, `src/server_explorer.rs` and
`src/macro_explorer.rs` own the new windows. The Command Window reuses `Memo`'s
IntelliSense-style completion popup over a 74-name command table, showing eight scrolling rows
in the UI face with no descriptions; mapped commands reach the real app actions, and the rest
report that they are unavailable. Aliases reach Open, Find, Build, Start, Output, Close All
Documents, Options and About.
Server Explorer's connections and servers are original sample data, and a table opens a
read-only `Grid` in a document tab. Macro Explorer's macros are fixed sample scripts that log
to Output. The Data Link dialog's Provider, Connection, Advanced and All pages are real
widgets; Test Connection only checks that a server name is present.

**Still wanted.** A real command parser and shell/IDE command catalogue (arguments, named
aliases, command-line editing beyond the last line), a live data provider (the database, its
schema and rows are fake), a Data Link advanced property editor and validation, and a real
macro language/runtime (recording, editing and persistence are placeholders). The macro tree's
Rename/Delete/New commands change only the demo model.

### 21. Dynamic Help and the help tool windows (done)

**Real behaviour.** Help → Dynamic Help (Ctrl+F1) opens a tool window tabbed with Properties.
It lists context links under Help, Samples and Getting Started headings; the links follow the
selected designer control, the word under the editor caret, the active tool window or the Start
Page, and clicking one opens its topic in a document tab. Help → Contents, Index and Search
open the remaining help windows beside Solution Explorer and Class View: a book tree with a
collection filter, an incremental Look for list, and a word search with its filter, options
and a Search Results pane (Title, Location, Rank). Topic tabs and the Web toolbar's Back and
Forward walk the history.

**Now (done 2026-12-14).** The workbench builds all of it from real widgets: a `Canvas` paints
Dynamic Help's bold headers, original book glyphs and blue hot-underlined links and stores the
hit rectangles it drew; `ComboBox`/`TreeView`/`Edit`/`ListBox`/`ListView`/`CheckBox`/`Button`
fill the other windows, and every topic is a dock document. The topic renderer and the help
viewer's original guide moved to `examples/shared/topic.rs` and
`examples/shared/help_content.rs`; the workbench adds its own IDE topic table, so Contents and
Search show both collections while the viewer keeps its exact contents and snapshots. The
context is updated only from selection, caret and dock-activation messages, so the window does
not poll or redraw when idle. Back/Forward are appended to the Standard toolbar, with
Alt+Left/Right as the document shortcut.

**Still wanted.** A compiled `.chm`-style help collection or a real F1 context map (the demo
links are a small hand-written table), a documentation build over the actual API, filters
derived from the project's language and references, external help providers and online
content, a contents tree with synchronization between topics and the selected page, and search
ranking or stemming beyond the simple word rules. The Index and Search columns and the Dynamic
Help row metrics are recorded as Derived in `docs/milestones/M6.md`; no lossless Dynamic Help
capture was available.

### 22. Form layout tools, Tab Order and Lock Controls (done)

**Real behaviour.** VS.NET 2002's Windows Forms designer adds a Format menu between Debug and
Tools and a flat Layout toolbar while a designer is active. Format → Align (Lefts, Centers,
Rights, Tops, Middles, Bottoms, to Grid), Make Same Size (Width, Height, Both, Size to Grid),
Horizontal/Vertical Spacing (Make Equal, Increase, Decrease, Remove), Center in Form,
Order (Bring to Front, Send to Back) and Lock Controls act on the selection with the primary
control as the reference. The Layout toolbar repeats the commands, disables those the
selection cannot use, and View → Toolbars → Layout toggles it. View → Tab Order draws a small
blue numbered box at each control's top-left corner; clicking in order assigns 0, 1, 2… and
turns each box white, Esc leaves, and the control's TabIndex appears in the Properties window.
A locked control shows a small padlock where its sizing handles were and cannot be moved or
resized.

**Now (2026-12-14).** `src/layout_tools.rs` owns the command enum, the alignment/size/spacing
arithmetic, the Format menu and the Layout toolbar, and reuses the existing component model
and app-side undo stack: each command that changes the model is one undo step, and the
Properties window's Location/Size names follow immediately. The toolbar is built from 24
original 16×16 glyphs in `src/glyphs.rs`, in VS2002's nine-group order, and ends with a
pressed-in Tab Order check button that stays enabled while the layout commands are disabled
in that view. The form's visual controls start with distinct creation-order `TabIndex`
values (button1 0, label1 1, textBox1 2, checkBox1 3); a control created later takes the next
value. `DesignSurface` gained the Tab Order view (`tab_order_view`,
`DesignItem::tab_index`/`tab_assigned`, `DesignEvent::TabOrder`/`TabOrderDone`) and the
locked-control padlock; a multi-selection now fills the primary's eight handles black and
leaves the others hollow white, as the task's VS2002 reference describes.

**Measured vs Derived.** Measured from archived VS.NET 2002 captures: the menu position
between Debug and Tools, the toolbar's button order and grouping, the 5×5 handle boxes, the
blue/white tab-order boxes and the padlock's place at the north-west handle. **Derived:** the
single-grid-step (8 px) increase/decrease of spacing, nearest-grid rounding for Align to Grid
and Size to Grid, integer truncation for centre alignment, keeping the leftmost/topmost
control fixed for spacing, "Remove" closing the gap to touching edges, and the tab-order box
measure: 13 px high, the number's measured width plus 4 px with a two-digit minimum, a 1 px
inset, and the box clamped to stay inside the form client (the captures are too small to read
exact pixel sizes).

**Still wanted.** The real Format menu's temporary bitmap previews and toolbar overflow
customisation; alignment snaplines (VS2005-and-later, deliberately absent here); Tab Order
assignment for container controls and its numbered button strip; locking through the
designer's context menu as well as Format; and the real `.resx`/`InitializeComponent`
`TabIndex` emission (the demo updates the model and Properties window, not the generated
code block). Per-control lock also remains only a demo property rather than serialized state.
