# Bevel Workbench

A 2002-era .NET-style IDE shell built from bevel's widgets: the flat menu and toolbar rows,
auto-hidden Toolbox and Server Explorer, Start Page, form designer and C# code editor, tabbed
Solution Explorer and Class View, categorized Properties window, Output/Task List/Find Results 1
tabs and status bar of a Visual Studio .NET 2002-era environment, under the original name
**Bevel Workbench**. No product names, logos, icons or splash art are used; every glyph is an
original 16×16 drawing in `src/glyphs.rs`, and the Start Page is an original `Canvas`
illustration. The form designer's form chrome, grid and handles are original drawings; its
controls are live bevel widgets painted at design size.

```sh
cargo run -p workbench
```

Classic is the default theme. **View → Theme** switches the whole window between Classic, XP
and Vista, using the same font strikes as the gallery. Classic returns pixel for pixel, as the
harness test checks. Start in another theme with `cargo run -p workbench -- --theme=xp` or
`BEVEL_WORKBENCH_THEME=vista cargo run -p workbench`.

## What is real and what is a stand-in

The menus, two toolbars, dock hosts, Solution Explorer, Class View, Properties window, Output,
Task List, Find Results 1, status bar, splitters and the code page are real bevel widgets. The
left panes live in a `DockHost` and start **auto-hidden** (the two vertical edge strips);
hover one for its flyout. The right column is a second `DockHost`: Solution Explorer and Class
View share its top group, Properties is its bottom group. The centre documents (Start Page,
Form1.cs [Design], Form1.cs) and the bottom tool tabs are in the first host. Drag a caption or
tab to re-dock a pane, drop one outside a host to float it, pin a pane to collapse it, use
View to reopen a closed pane, and Window → Reset Layout to restore the default arrangement. F6
/ Shift+F6 cycle panes.

The flat top rows are a `ToolBand`: Standard, Build and (while broken) Debug, plus a hidden
Layout band that View → Toolbars or Customize can show. Drag a band by its dotted gripper to
reorder it or make a new row; drop it off the host (or double-click its gripper) to float it,
and double-click the small caption to dock it back. Narrow bands draw the overflow chevron,
whose menu holds the hidden buttons, Add or Remove Buttons and Customize…; right-click a band
or the empty row for the band check-list. Customize's Toolbars and Commands tabs edit, hide,
create and add commands, and Window → Reset Layout resets the bands with the panes.

- **Start Page** is a [`Canvas`] drawing with an original banner, link column and recent
  project list. Clicking the first project row opens the designer; the other rows and links
  report in the status bar.
- **Form1.cs [Design]** is a real `bevel::DesignSurface` with VS.NET's white-outline
  handles and keyboard conventions: a form with a dotted 8 px grid, a Button, Label, TextBox,
  CheckBox and a non-visual `timer1` in the component tray below the form. Designed controls
  are live bevel widgets painted at design size. Click, Shift/Ctrl+click or marquee to select,
  drag to move (grid snap, Alt bypasses), resize from the eight handles, and use arrows,
  Ctrl+arrows, Shift+arrows or Delete. Selecting a Toolbox item arms a creation tool; the next
  click or drag on the form places a component. The object box and Properties window follow
  the primary selection in both directions, and Edit → Undo/Redo uses an app-side snapshot
  stack. The primary selection has black filled handles and the others keep white outline
  handles, as in VS.NET 2002. While the designer is the active document the menu bar gains
  Format between Debug and Tools and a flat Layout toolbar appears below Build (View →
  Toolbars → Layout): Align, Make Same Size, horizontal and vertical spacing, Center in Form,
  Order and Lock Controls act on the app's component model, with the primary selection as the
  reference and one undo step per command. View → Tab Order replaces the handles with blue
  numbered boxes sized to their numbers; the controls start with distinct creation-order
  TabIndex values (0, 1, 2, 3), and clicking assigns 0, 1, 2… in click order and turns each
  box white. Esc, the menu item or the Layout toolbar's pressed Tab Order check button leaves
  the view, and the Properties window shows the new TabIndex. Locked controls show a
  padlock at the north-west handle and cannot be moved. The form has a `mainMenu1` in its
  tray: its "Type Here" strip edits the main menu in
  place (typing, Enter, F2, Insert/Delete, `-` separators and `&` access keys), opens the
  selected item's drop panel, and shows Text/(Name)/Checked/Enabled/Shortcut/Visible in the
  Properties window. The strip is the general `bevel::MenuBarPreview`, painted with the same
  flat or native menu code the running app uses, and its edits regenerate the
  `InitializeComponent` lines in Form1.cs.
- **Form1.cs** is a live [`Memo`] with a VS-style 20 px indicator margin left of its
  line-number gutter, 10 pt bevel Mono (Courier New
  metrics), and a C# token pass: keywords blue, comments green, strings dark red (VS2002's
  defaults, marked **Derived** below). Member lists on `.` use the VS.NET-style 16×16 kind
  glyphs and grey type column, `(` shows parameter info (three `MessageBox.Show` overloads),
  and `Memo::on_caret` keeps the Ln/Col/Ch status in step with the keyboard and mouse.
- **Solution Explorer** is a model-driven `TreeView` (`src/solution.rs`). Its toolbar really
  views code/designer, refreshes, toggles Show All Files and shows file properties; selecting
  `Form1.cs` opens the designer and shows the form's properties, `AssemblyInfo.cs` opens the
  code page. The solution, project and file context menus carry the VS2002 commands (Build
  Solution; Add > New Project/Existing Project; project Build/Add > New Item/Existing Item/
  New Folder/Add Class/Add Reference/Set as StartUp Project/Remove/Rename/Properties; file
  Open/Open With/View Code/View Designer/Exclude From Project/Delete/Rename/Properties).
  F2 renames any node in place (Enter commits, Esc cancels), Show All Files lists `bin`,
  `obj` and `Form1.resx` with dimmed glyphs, and a file's Properties rows are Build Action,
  Custom Tool, File Name and Full Path. Add Reference… is a real modal: .NET/COM/Projects
  tabs, a Component Name/Version/Path list with Browse/Select beside it, a Selected
  Components list (Component Name/Type/Source) with Remove, and a right-aligned
  OK/Cancel/Help row with 7 px margins; Select adds the highlighted rows, Remove takes rows
  out, and OK adds the remaining references to the References node.
- **Class View** is a real code browser next to Solution Explorer in the top-right group. Its
  toolbar has a Sort By Type / Alphabetically / By Access dropdown and a New Folder button.
  The tree comes from the actual `Form1.cs` text: `BevelApp1 → {} BevelApp1 → Form1 →
  Bases and Interfaces → Form`, then the members with original access-badged 16×16 glyphs.
  By Access groups them under Public/Protected/Private. Enter or a double-click opens a
  member's line and selects its name; selecting one fills the Properties window with read-only
  Name, Access, Type and Line rows. Typing in the editor rescans the tree after a 250 ms idle
  timer. The scanner is the shared `examples/shared/outline.rs`.
- **Object Browser** is a document opened by View → Other Windows → Object Browser
  (Ctrl+Alt+J): a Browse combo (Active Project/Selected Components), the BevelApp1, System
  and System.Windows.Forms assemblies with a hand-written catalogue of types, a member
  ListView, and a description pane whose signature line is bold above an indented summary.
  **Find Symbol** (Edit → Find Symbol, Alt+F12) has Find what, Look in, Match case and whole
  word, and lists its matches in the Find Symbol Results bottom tool window.
- **Command Window** (View → Other Windows → Command Window, Ctrl+Alt+A) is a bottom tool
  tab beside Output: a `Memo` console with a `>` prompt, IntelliSense-style completion of a
  realistic File/Edit/View/Project/Build/Debug/Tools/Window/Help command table (command names
  only, eight scrolling rows in the UI face), Enter to run it, `bld`/`of` aliases, `immed` and
  `>cmd` mode switches, `? expression` through the shared evaluator while broken, and Up/Down
  history. Commands without a demo action report that they are not available.
- **Server Explorer** (View → Server Explorer, Ctrl+Alt+S) is a left-zone `TreeView` with
  Refresh, Stop Refresh, Connect to Database and Connect to Server. Its Data Connections and
  Servers are original fake data; expanding a table lists its columns, double-clicking one
  opens a read-only result `Grid` document, and Connect to Database shows a four-page Data Link
  Properties dialog (Provider, Connection, Advanced, All). Connection has a server combo and
  Refresh, the log-on radios with indented credentials and password check boxes, and two
  database radios (server database plus an attach-file row), with Test Connection.
- **Macro Explorer** (Tools → Macros → Macro Explorer, Alt+F8) is a right-zone tree
  (Macros → MyMacros → Module1 → RecordingModule / Samples → VSDebugger / Utilities). Its
  context menu has Run, Edit, Rename, Delete, New Module… and New Macro Project…; running a
  macro writes its sample output to Output.
- **Help** is VS.NET 2002's help system. Help → Dynamic Help (Ctrl+F1) is a tab beside
  Properties in the bottom-right group: a small Contents/Index/Search toolbar over bold **Help**,
  **Samples** and **Getting Started** link groups, each link an original book glyph, blue text
  and a hot underline. The links follow the selected designer control (Button → Button Class,
  Button Members, Handling Button Events), the word under the code editor's caret (`Form` →
  Form Class and friends), the active tool window (Solution Explorer, Class View, Task List,
  Output, Properties) or the Start Page. Clicking a link opens a topic document with an original
  body rendered by the shared `examples/shared/topic.rs` renderer. Contents, Index and Search
  are tabs beside Solution Explorer and Class View: Contents filters a book tree by
  `(no filter)`/`Visual C#`/`.NET Framework`, Index narrows its Look for list as the user types,
  and Search has Look for, the filter, Search and the four options, filling a Search Results
  bottom tool window with Title/Location/Rank. Back/Forward on the Standard toolbar (or
  Alt+Left/Right) walk the topic history. All help context changes come from user actions.
- **Properties** has the object combo, a Categorized/Alphabetic toolbar, a real
  [`PropertyGrid`] with category rows and a description pane, and the form/control properties.
  The grid uses the new categorized row API: category bands span both columns, expand and
  collapse, and the pane under the grid shows the selected row's description. Alphabetic sort
  flattens the same rows and sorts them by name.
- **Debugging** uses VS.NET 2002's bindings over a scripted `Form1.cs` run in `src/debug.rs`:
  F9 toggles a maroon breakpoint dot and row, F5 starts/continues, F10 steps over, F11 steps
  into, Shift+F11 steps out and Shift+F5 stops. The caption gains `[break]` and a flat Debug
  toolbar appears while broken with distinct Step Into/Over/Out, Show Next Statement,
  Restart and Break All glyphs and tooltips. Autos, Locals, Watch 1, Call Stack (a yellow
  arrow on the current frame) and Breakpoints are real bottom tool tabs beside Output; Watch
  1's Name and Value cells are editable (a new expression in the blank last row, and value
  edits re-evaluate) and the Breakpoints grid has enabled check boxes, double-click jumps and
  Edit → Delete removes the selected row. Debug → QuickWatch (Shift+F9, also the editor's
  context menu) evaluates through the same shared `examples/shared/eval.rs`: its Current value
  grid has Name/Value/Type columns with .NET type names, objects expand with the VS2002 9×9
  +/- box, and its Value cell edits the variable. Hovering an identifier while broken shows a
  `name = value` data tip. The stopped
  row is yellow with black text and a yellow arrow over the maroon dot. Output gains the
  `'BevelApp1.exe': Loaded …` and breakpoint lines. The status bar keeps its normal colours.
  **Debug → Windows** adds the low-level views: Disassembly (Alt+8) is a document tab with an
  Address combo, black source lines on the theme's white window background,
  `00401A3C  push ebp` rows, a yellow current-statement arrow and maroon breakpoint dots;
  Registers (Alt+5) is wrapped `EAX = … EBX = …` text with
  changed values red on the window colour; Memory (Alt+6) → Memory 1 has an Address combo,
  `0x…  48 65 6c 6c 6f …`
  rows and a Columns context menu (8/16/32). All three start closed and read the shared
  deterministic `examples/shared/cpu.rs` snapshot per script step.
- **Output** is a read-only `Memo`. Build → Build Solution runs the shared
  `examples/shared/check.rs` checker over the real Form1.cs and appends the `.NET` build
  header, compile lines and `Build: 0 succeeded, 1 failed, 0 skipped` through an app timer
  (not in `update`).
- **Task List** is a `ListView` with `!/Description/File/Line` columns and a `Build Error
  tasks` filter combo above them. Error and warning rows carry original red/yellow 16×16
  glyphs; double-clicking a row opens Form1.cs and puts the caret on that line. Failed builds
  tint the code with red error and green warning squiggles that show the compiler message on
  hover; F8/Shift+F8 move to the next/previous error. **Find Results 1** is a read-only
  `ListBox`, as VS.NET's result pane was a text window: Edit → Find and Replace → Find in Files
  (Ctrl+Shift+F) writes `Find all "…", Match case, Current Project`, two-space-indented
  `C:\Projects\BevelApp1\Form1.cs(23):  …` lines and the
  `Total found: n    Matching files: n    Total files searched: n` line. Each matching source
  line appears once even when it holds several matches; the totals count every match, while
  F4/Shift+F4 step through the lines and select the first match on each. Double-click or
  F4/Shift+F4 opens the file (a generated file opens as a read-only tab) and leaves the caret
  there; the status bar just says `Search complete`, as VS kept the totals in the pane. The
  dialog is sized from its content with an 8 px bottom margin in every theme. Tools →
  Introduce Errors (demo) seeds one error and one warning.
- **File → New → Project… / File…** are the 2002 two-pane creation dialogs: a 536×420 client
  modal with a project-types tree, a templates `ListView` (32×32 original glyphs and 16×16
  small icons toggled from the two small buttons), a description line, Name and Location,
  the live "Project will be created at …" line and a More/Less section. OK really adds a
  project node with its default files to Solution Explorer and opens the main file as a
  document; New File opens the chosen file kind. The measurements and derived details are in
  [docs/milestones/M6.md](../../docs/milestones/M6.md).

- **Tools → Options…** is the VS.NET 2002 category-tree dialog: Environment (General,
  Documents, Dynamic Help, Fonts and Colors, Help, International Settings, Keyboard, Projects
  and Solutions, Task List, Web Browser), Source Control, Text Editor (All Languages, C#),
  Debugging, HTML Designer, Projects and Windows Forms Designer. The right page follows the
  tree. General, Fonts and Colors, All Languages and Windows Forms Designer are real:
  tabbed/MDI, status bar and recent-files settings; Show settings for, the fixed-width-marked
  font and size, Display items, Item foreground/background with Custom… opening the Color
  dialog, Bold and a live sample; line numbers, word wrap, tab/indent size and spaces/tabs;
  and the grid size plus snap-to-grid. OK applies the status bar, code face/colours, gutter,
  word wrap, tab stops and designer grid/snap; every other leaf is a titled placeholder, and
  Cancel discards.

`GAPS.md` lists everything the real environment does that this demo cannot, with an API
suggestion for each, and separates the gaps this example closed in bevel from the ones it only
documents.

## Flat command bars

The workbench opts into bevel's 2001–2002 flat command-bar style with
`ui.set_command_bar_style(CommandBarStyle::Flat)`; Bevel Studio stays on the default native
style. Every menu bar and toolbar in the window shares it, so the standard, build, Solution
Explorer and Properties bars all get the flat face, bare buttons and left gripper, and every
popup gets the icon gutter and pale hot row. Menu icons come from one shared `ImageList`
(`ui.set_menu_images`) and `MenuItem::image`: the File/Open/Save, edit, find, view-pane,
build, debug and help items reuse the example's original 16×16 glyphs. No product icons or
names are used.

The look is original drawing derived from the active colour scheme, not copied pixels. The
main VS.NET 2002 reference is a 1:1 File-menu capture on a Classic desktop; the Excel 2002
(Office XP) capture shows the same flat bars and dotted grips on Luna. Measurements and the
exact colour formulas are in `docs/milestones/M6.md`; the short version is a 1 px dark frame,
near-white body, 24 px gutter, 32 px caption column, 22 px items, 3 px separators, 9 px
gripper and `lerp(highlight, window, 0.70)` for the hot fill. Because the colours are blends
of the scheme, View → Theme keeps the style recognizable in Classic, XP and Vista.

## Measurements

The layout was checked against archived 2002/2003 screenshots at 96 DPI: Code Magazine's
January 2002 "20 Cool Visual Studio .NET IDE Features" figures (the IDE shell and tool
windows) and InformIT's *Sams Teach Yourself Visual C# .NET* Properties-window figure. Only
measurements and colours were taken; no pixels or artwork were copied.

| Item | Measured | In Bevel Workbench |
|---|---:|---|
| Caption bar (XP Luna) | 20 px | 19 px (`ThemeMetrics` caption) |
| Menu bar | 20 px | 19–21 px (theme menu metrics) |
| Each toolbar row | 24 px | 24 px (16 px glyph + padding) |
| Document tab strip | ~21 px, 20 px tabs | theme `tab_height` + 2 px |
| Left auto-hide strip | 26 px | theme caption height + 4 (≥16) |
| Tool-window caption | 18–20 px | theme tool-caption height |
| Status bar | 22 px | 20 px (`StatusBar` default; difference **Derived**) |
| Property grid row | 16 px | 16 px (13 px cell + 3, all themes) |
| Property name/value split | ~48 % name | 45 % (bevel default) |
| Description pane | ~58 px, name + 2 wrapped lines | 58 px |
| Categorized header band | ~`#D0D0D0` on white rows | `Scheme::button_face` on `window` |
| Selected property name cell | dark fill, white value cell | sunken name frame, white editor (**Derived**) |
| Flat popup frame | 1 px dark grey | 1 px, `lerp(button_shadow, button_text, 0.30)` |
| Flat popup gutter | 24 px | 24 px |
| Flat popup caption column | 32 px | 32 px |
| Flat popup item | 22 px | 22 px |
| Flat separator | 3 px, starts at the caption column | 3 px, 32 px in |
| Flat hot fill | `#b6bed2` on Classic `#0a246a` | `lerp(highlight, window, 0.70)` |
| Toolbar gripper | ~9 px, two dotted columns | 9 px, 1 px dots every 2 px |
| Flat toolbar background | slightly lighter than the face | `lerp(button_face, window, 0.10)` |
| New Project client | ~536×420, project-types tree ~168 wide, templates list ~334 wide | 536×420 (form 542×446 outer) |
| New Project template cell | 32 px icon, 75 px Win32 spacing, description line under the lists | 75×75 cell, 30 px description |
| New Project Name/Location rows | 21 px edits at y 270/298, Browse 80×23 | same |
| New Project buttons | 75×23 at x 293/374/455 | same |

Derived, not seen in the references:

- The status bar is the widget's 20 px default rather than a measured 22 px; the workbench
  keeps the cross-app status bar metrics.
- Category names are drawn in `gray_text` at the ordinary UI weight; the reference makes their
  exact weight/colour hard to read through JPEG/GIF compression.
- The C# editor colours are the 2002 defaults recorded in Microsoft's documentation (blue
  keywords, green comments, dark-red strings), because no lossless editor capture was
  available. Comments are not italic: bevel has no italic strike.
- The Start Page's banner, link column and project table are an original design; VS2002's
  Start Page art is deliberately not reproduced.
- The flat popup's 5 px soft shadow is **Derived**: the Classic VS.NET capture is clipped at
  the popup edge, so the ramp reuses bevel's XP/Vista five-step shadow.
- The checked box and pressed/checked toolbar tints are **Derived** from the Office XP colour
  rules; the references have no checked item with an icon and are too compressed to separate
  the pressed tints exactly.
- The right column's two groups use the new per-zone group support: the group tab strip and a
  3 px splitter separate Solution Explorer from Properties, as VS2002 does.
- The New Project dialog's exact inner offsets are derived from the published screenshots'
  proportions (no lossless capture was used); the outer frame/caption allowance is the Classic
  theme's. More/Less reserves a fixed row instead of growing the form, and Browse reports a
  status line because bevel has no folder picker. The project-type/template names, glyphs and
  descriptions are original stand-ins.

## Theme fonts

bevel is MIT and ships no font data. This example enables `theme-xp` and `theme-vista` and
loads `bevel-xp-sans.bvf`, `bevel-ui-sans.bvf`, `bevel-vista-sans.bvf`,
`bevel-caption-sans.bvf` and the editor's `bevel-mono.bvf` from `crates/bevel-fonts/fonts/`. Native builds
search `$BEVEL_FONTS`, the current directory's `crates/bevel-fonts/fonts/`, the workspace's
`crates/bevel-fonts/fonts/`, and the executable's `crates/bevel-fonts/fonts/` or `fonts/`; a missing family falls back
to the classic UI face and is logged. The browser build embeds the same strikes with
`include_bytes!`.

**Distribution:** shipping the app means shipping the strikes' licenses: Apache-2.0 for the XP
and Vista UI faces and OFL-1.1 for the Vista menu/caption faces and bevel Mono. See
`assets/fonts/README.md`.

## Tests

`cargo test -p workbench` drives the app through the harness:

- `workbench`, `workbench_xp` and `workbench_vista` snapshots, and a check that switching back
  to Classic is pixel-identical to the first frame; the frames use the flat command-bar style
  and its menu icons/grippers, so they are the style's integration check;
- selecting button1 fills the object box and Properties grid, and the description pane follows
  the selected `Text` row (`workbench_selected`);
- Ctrl+clicking button1, label1 and textBox1 leaves three selected controls with black
  primary handles and white hollow handles on the others, shows the Layout toolbar and the
  Format menu, and snapshots them in Classic/XP/Vista (`workbench_layout_multiselect`);
- the Format families act on three controls (the unit tests cover every align, same-size and
  spacing command), Align Rights/Make Same Width/Center in Form update the Properties
  Location and Size, each command is one undo step, and toolbar buttons disable with fewer
  than two controls;
- View → Tab Order shows blue numbered boxes with distinct creation-order defaults (0, 1,
  2, 3), clicks assign in click order and turn the boxes white, the TabIndex row follows, and
  Esc or the Layout toolbar's pressed Tab Order button leaves (`workbench_tab_order`);
- Lock Controls locks a control, its padlock replaces the sizing handles, a drag leaves its
  Location alone, and undo unlocks it;
- editing `Text` through the grid's inline editor updates the component and the status line;
- the menu strip creates `&File` and `E&xit` from its Type Here boxes, renames with F2,
  inserts and deletes, turns `-` into a separator, edits Checked/Shortcut in the Properties
  window, and regenerates the C# `MenuItem` lines (`workbench_menu_designer` in each theme);
- dragging a control updates X/Y and the grid follows, undo restores it; selecting Toolbox
  items places a control and a tray Timer, and undo/redo round-trip them;
- the shared C# scanner finds the namespace, usings, Form1, its base and members; the Class
  View tree shows BevelApp1/{} BevelApp1/Form1/Bases and Interfaces and the member captions,
  opening a member selects `button1_Click`, and By Type/Alphabetically/By Access reorder it;
- editing Form1.cs adds a Class View member after the 250 ms timer; the Object Browser lists
  the three assemblies, Button's members and the bold `PerformClick` description, and Find
  Symbol lists the `Button`/`button1` matches in its results window;
  `workbench_class_view` and `workbench_object_browser` (plus `_xp`/`_vista`) snapshot them;
- Find in Files writes the criteria, one row per matching line and the totals to Find Results
  1; a line with two matches is one row and the totals still count both; a result on
  AssemblyInfo.cs opens the generated file as a read-only tab, selects the name and reports
  Ln/Col; a miss writes the zero totals; F4/Shift+F4 cycle the lines and select their first
  match; every child fits the dialog's client with an 8 px bottom margin in all three themes;
  the dialog and results have Classic/XP/Vista snapshots (`workbench_find_files`,
  `workbench_find_results`);
- the Start Page's recent-project row opens the designer, the Solution Explorer switches
  documents, and the Task List jumps the code caret;
- the Solution Explorer's context commands open, add, exclude, delete and rename entries, its
  in-place F2 rename commits on Enter and cancels on Esc, Show All Files reveals the dimmed
  `bin`/`obj`/`Form1.resx` rows, a file's Properties rows name its build action and paths, and
  Add Reference selects from its tabs and updates the References node
  (`workbench_show_all_files`, `workbench_add_reference` and `_xp`/`_vista`);
- Build → Build Solution appends to Output on the timer and reaches the success line
  (`workbench_build`);
- Tools → Introduce Errors then Build Solution writes the `.NET` header, the CS0103 error and
  CS0219 warning, switches the Task List filter to Build Error tasks and fills it with the two
  rows, draws the red/green squiggles with their hover hints, and jumps from a Task List row;
  F8/Shift+F8 cycle two errors, and fixing/rebuilding clears the rows and squiggles
  (`workbench_build_errors`, `_xp` and `_vista`);
- Categorized/Alphabetic sorting keeps the selected row, categories collapse and expand, View
  reopens a closed pane, and Window → Reset Layout restores the auto-hidden left panes;
- the two right groups are stacked with only their tab strip and splitter between them, the
  status panel fits the longest theme text in every face, the auto-hidden strips leave the
  designer room, and the gutter follows the code page;
- F9 and a gutter click toggle a breakpoint and render a maroon row; F5 stops at it and shows
  the Debug toolbar; F10/F11/Shift+F11 step and update Locals, Shift+F5 returns to the idle
  caption without changing the status bar's look; the Breakpoints grid jumps and deletes;
  Watch 1's editable Name cell evaluates against the stopped locals and a new expression can
  be typed in the blank last row; QuickWatch evaluates `this.button1`, expands its properties,
  adds it to Watch 1 and edits its Text value; the untouched window reports
  `Unable to evaluate expression.`; `workbench_debug`, `workbench_debug_xp` and
  `workbench_debug_vista` show the broken debugger in each theme and `workbench_quick_watch*`
  the expanded QuickWatch;
- Debug → Windows opens Disassembly, Registers and Memory 1; stepping marks the changed
  registers, the Address combos jump the listing and dump, a breakpoint toggled in the
  disassembly stops the run, the memory Columns command switches 8/16/32, and
  `workbench_disasm`, `_xp` and `_vista` show Disassembly with Registers in each theme;
- the Command Window opens its completion list as a command name is typed, runs `bld`
  through Build Solution, recalls history with Up/Down, switches to Immediate mode and
  evaluates `? 1 + 2` while broken; `workbench_command`, `_xp` and `_vista` snapshot the list;
- Server Explorer refreshes and expands a table to its four columns, Connect to Database adds
  a second connection through the four-page dialog, and `workbench_server_explorer*` and
  `workbench_datalink` snapshot the expanded tree and Classic dialog;
- the Macro Explorer runs RecordingModule into Output and adds a module from its context menu;
- Help → Dynamic Help follows a selected Button and the editor word `Form`, and clicking its
  Button Class link opens the topic tab; the Index narrows as the user types and opens its
  row; Search over `button` fills the Search Results window; the topic tabs walk Back and
  Forward. `workbench_dynamic_help`, `_xp` and `_vista` show Dynamic Help with a Button Class
  topic, and `workbench_search` shows Classic Search with results;
- the New Project dialog updates its generated path as Name changes, More shows the extra
  solution row, and the second toolbar button switches the templates to small icons
  (`workbench_new_project`, `workbench_new_project_more`, `workbench_new_project_small`);
  OK adds a project node with its files and opens `Form1.cs`; the New File dialog opens a
  document (`workbench_new_file`);
- Tools → Options switches pages through the category tree, selects an element and sets its
  foreground and Bold, shows a placeholder page title, applies line numbers/word wrap/tab
  stops and the designer grid/snap on OK, and discards on Cancel (snapshots in every theme).

`cargo xtask web-test` runs `tests/web/workbench.spec.ts` in Chromium (WebGL2 and WebGPU): the
first frame, opening the designer from the Start Page, selecting button1, View → Theme → XP,
and Build → Build Solution in Classic.
