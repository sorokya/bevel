# Bevel Studio

A 2002-era IDE shell built from bevel's widgets: the menu bar, toolbar, component palette,
docked Object Inspector and Project Manager, Messages pane, tabbed form designer and code
editor, and status bar of a classic C++ development tool, under the original name **Bevel
Studio**. No product names, logos, icons or splash art are used; every glyph is an original
16×16 drawing in `src/glyphs.rs`.

```sh
cargo run -p ide
```

Classic is the default theme. **View → Theme** switches the whole window between Classic, XP
and Vista, using the same font strikes as the gallery. Classic returns pixel for pixel, as
the harness test checks. Start in another theme with `cargo run -p ide -- --theme=xp` or
`BEVEL_IDE_THEME=vista cargo run -p ide`.

## What is real and what is a stand-in

The toolbar, menus, palette, dock host, Object Inspector, project tree, message list, status
bar, splitters and the two code pages are real bevel widgets. The panes live in a
`DockHost`: Object Inspector and Project Manager share the bottom-tabbed left zone, Messages
is in the bottom zone, and Form1, Unit1.cpp and Unit1.h are document tabs in the center. Drag
a pane's caption or tab to re-dock it; drop it outside the host to float it as its own tool
window, double-click a caption or a floating title bar to toggle, pin a pane to collapse it to
an edge tab (hover for the flyout), and use View → Float/Dock Active Pane or View → Reset
Layout. F6 / Shift+F6 cycle panes. Set `BEVEL_DUMP_LAYOUT=1` to log the RON layout instead of
writing it to disk, including floating rectangles and auto-hide state.

The top-left toolbars are bands of one `ToolBand`: Standard, View, Debug and Custom on one
row, continuing the same 2002 toolbar pixels. Drag a band's gripper along the row or into a
new row below it; drag it farther away (or double-click the gripper) to float it in a small
tool window, and double-click that caption to dock it back. A narrow band shows the overflow
chevron with its hidden buttons, an Add or Remove Buttons check-list and Customize….
Right-click any band or the empty row area for the band check-list. The two-tab Customize
dialog adds/renames/deletes/hides bands and drags commands onto a band strip. View → Reset
Layout resets the bands with the panes, and `BEVEL_DUMP_LAYOUT` logs the band RON as well.

- **Form1** is a real `bevel::DesignSurface`: a designed form with a dotted 8 px grid, a
  Button, Edit, Label, CheckBox and non-visual Timer, MainMenu, ImageList and ActionList
  components shown as CB5 component glyphs. The controls are the live bevel widgets painted
  at design size. Click a control to select it,
  Shift/Ctrl+click to add or remove, drag on the empty grid for a marquee, drag a control to
  move it (snap to the grid; Alt bypasses), drag one of its eight black handles to resize,
  and press Delete, the arrow keys or Ctrl+arrows to edit from the keyboard. Escape cancels a
  drag. The object inspector tracks the primary selection, and an app-side undo/redo stack
  covers moves, resizes, creation, deletion and property edits. The Object Inspector's
  component box follows, and its Properties page is a real `PropertyGrid`
  with no column header: the selected row's value cell is a white editor and the others are
  plain values. Click a value to edit text and numbers in place, use the drop-down for
  booleans, `Align`/`Cursor` enums and colors (it appears on the selected row), double-click
  a boolean or enum to toggle/cycle, drag the divider, and expand the Font row for its nested
  Name/Size/Style rows. Values commit on Enter and revert on Escape; the designer repaints
  from the committed values. The Font row's ellipsis reports that it would open a font
  dialog. The Events page is a second grid; double-clicking a handler row reports that it
  would create the handler. Picking Button, Label, Edit, CheckBox or Timer on the palette
  arms the designer; the next click or drag on the form places a component and adds its
  declaration to Unit1.h. The form's `MainMenu1` glyph double-clicks open the floating
  300×200 `Form1->MainMenu1` Menu Designer tool window: a menu bar and drop panels painted by the
  shared `bevel::MenuBarPreview`, with dotted empty slots. Selecting a slot creates a blank
  item and focuses the Object Inspector's Caption row; right-click offers
  Insert/Delete/Create Submenu; the selected item's Caption/Name/Checked/Enabled/ShortCut/
  Visible show in the Object Inspector, and Unit1.h gains `TMenuItem *File1;` declarations.
- **Component editors**: double-click the `ImageList1` or `ActionList1` glyph (or choose its
  editor verb in the designer's context menu). The ImageList editor is the fixed
  `Form1->ImageList1 ImageList` dialog: a selected-image preview with Transparent/Fill color
  combos and Crop/Stretch/Center, the image strip with indexes, Add…/Delete/Clear/Export… and
  OK/Cancel/Apply/Help. Add… uses bevel's fake-file-system Open dialog and generates an
  original 16×16 picture. The ActionList editor is the resizable
  `Editing Form1->ActionList1` tool window: New Action/New Standard Action…, Delete, Move
  Up/Down, the category list and the action list with ImageList1 pictures. Standard Action
  Classes is a multi-select category tree (Edit/Window/Help). The Object Inspector shows the
  ImageList's Count/Height/Width/Masked/BkColor, the ActionList's Images link and, for the
  selected action, Caption/Category/Checked/Enabled/Hint/ImageIndex/ShortCut/Visible/
  OnExecute. Every control has an Action combo; assigning Button1's action copies the
  action's Caption/Enabled/Hint. The models and dialogs are `src/comp_editors.rs`; the
  layout is measured where an archived CB5 screenshot showed it, with derived details noted
  in [docs/themes.md](../../docs/themes.md).
- **Data access at design time**: the **Data Access** page carries DataSource, Table and Query,
  and the new **Data Controls** page DBGrid, DBNavigator, DBEdit and DBText, each with an
  original 16×16 glyph. Form1 starts with Table1, DataSource1, DBGrid1, DBNavigator1,
  DBEdit1 and DBText1 already connected. Table1's Object Inspector shows DatabaseName
  (`BevelDemo`/`Sales`), TableName (`customer.db`/`orders.db`/`parts.db`, ~30 deterministic
  rows each) and Active; toggling Active fills the designer's live DBGrid immediately, with
  column headers and the ▶ current-row marker. The DBNavigator's ten original glyph buttons
  (First, Prior, Next, Last, Insert, Delete, Edit, Post, Cancel, Refresh) move the current
  row at run time after **Run → Run** on the designer. Double-clicking Table1 opens the
  resizable `Form1->Table1` Fields Editor: a navigator bar, the persistent-field list, and a
  context menu with Add fields… (a multi-select dialog), New field…, Add all fields, Select
  All and Delete. Selecting a field shows FieldName/DisplayLabel/DisplayWidth/Alignment/
  ReadOnly/Visible; DisplayLabel and Visible change the designer grid's columns live.
  **File → New Data Module** creates DataModule2 in Unit2: a white design surface with
  non-visual component glyphs and captions, its own document tab and a Project Manager entry.
  The model, dialogs and running form live in `src/data_access.rs`.
- **Unit1.cpp / Unit1.h**: live [`Memo`] widgets with the sample source, a C++Builder-style
  face-colored breakpoint margin (`Memo::mark_margin`) and no line numbers by default; the
  margin follows their scroll position through the Memo's user-action `on_scroll`
  message. They edit, select, scroll and undo like a Win32 multiline edit, use 10 pt bevel
  Mono (a fixed-width strike with Courier New metrics), and color C++ keywords, comments
  and strings through `Memo::highlighter`. They also have 2002 Code Insight: `.`/`->` and
  Ctrl+Space list members from a fake symbol table (with CB5's colored kind column), Ctrl+J
  inserts for/if/try templates, `(` shows the parameter list with the current argument bold,
  and the Ln/Col status follows the caret through `Memo::on_caret`. Search → Find (Ctrl+F)
  opens the tabbed Find Text dialog; its Find in Files page searches Unit1.cpp,
  Unit1.h and any created units through the shared `examples/shared/search.rs` matcher, writes
  `[Grep]` rows to Messages, and a result's double-click/Enter selects the match in its file.
- **Code Explorer** is a real left `DockPanel` (docked beside the editor and movable like
  any pane) driven by the actual Unit1.h/Unit1.cpp text. `Unit1.h` shows Classes → Form1 →
  Published/Public/Private member groups and an Includes node; `Unit1.cpp` shows the
  definitions it contains and its Includes. Enter or a double-click jumps the matching code
  page to the line and selects the name; moving the caret selects the matching node. A
  250 ms idle timer rescans after typing, so a new method or field appears when you pause.
  Right-click offers New Method (adds a declaration and an empty body to both files), Rename
  (a small modal that rewrites the identifier in both files) and Refresh. The outline scanner
  is the shared `examples/shared/outline.rs`; it is a small line recognizer, not a parser.
  The 16×16 class/method/field/property/event/namespace glyphs and their public/protected/
  private badges are original drawings in `src/glyphs.rs`.
- **Debugging** is a scripted simulation over the same Unit1.cpp text. F5 or a gutter click
  toggles a red breakpoint dot in a 26 px mark margin; the breakpoint row is painted red with
  white text through `Memo::set_line_mark`/`set_line_highlight`, and a stopped line turns
  navy with a green arrow drawn over the dot. F9 runs to the first enabled breakpoint, F8
  steps over and F7 traces into the scripted line sequence, and Ctrl+F2 resets; the caption
  gains `[Stopped]`, and the Run/Pause/Step/Program Reset toolbar buttons follow the state.
  The Watch List, Local Variables, Call Stack, Breakpoints and Event Log are real bottom
  dock tabs. Ctrl+F5 opens an Add Watch dialog; the Breakpoints grid has enabled check boxes,
  jumps on a double-click and deletes the selected row with Edit → Delete. Run →
  Evaluate/Modify (Ctrl+F7) opens the modeless CB5 window: an expression combo with history, a
  read-only gray Result memo, a New value field and Evaluate / Modify / Watch / Inspect / Help.
  Modify updates Local Variables, the Watch List and the editor tips; Inspect (Alt+F5) opens a
  narrow Debug Inspector tool window per object with a read-only `Edit1: TEdit $00A3F2C0`
  combo, Data/Methods/Properties tabs and its type in a status line, and double-clicking an
  object-valued row opens another inspector. The shared `examples/shared/eval.rs` supplies the
  small expression language; nothing is stopped it reports `Process not accessible`. Hovering
  a variable in the stopped editor shows its value through the memo's per-word tooltip. The
  script, locals and call stack live in `src/debug.rs`; it is a simulation, not an interpreter.
  **View → Debug Windows → CPU** (Ctrl+Alt+C) opens C++Builder's five-pane CPU window: a
  resizable `CPU - Thread #0x0F2C` tool window split into Disassembly, Registers, Flags,
  Memory and Machine Stack, all in 10 pt bevel Mono on the theme's white window background.
  The Disassembly interleaves `Unit1.cpp.22: …` source headers with
  address/bytes/mnemonic rows, a green arrow on the current instruction, a navy selection on
  a non-breakpoint current row and red breakpoint rows; changed registers and flags are red;
  the memory dump shows eight hex bytes and ASCII;
  the stack shows addresses and dwords. Each pane's context menu runs to the selected line,
  opens a Go to Address dialog, toggles a breakpoint, follows ESP, edits a register
  (Increment/Decrement/Zero/Change) or switches the memory display. F7 and F8 step and refresh
  every pane while the CPU window has the focus. The deterministic machine state per script
  step is the shared `examples/shared/cpu.rs`.
- **Build errors** are a simulation over the real Unit1.cpp text. Ctrl+F9 (Make) or Project →
  Build runs the shared `examples/shared/check.rs` checker: an undefined member call, a
  missing `;`, an unbalanced brace or an unused local. The header-less single-column Messages
  pane shows one full C++Builder-style line per diagnostic, `[C++ Error] Unit1.cpp(23): E2451 …`
  or `[C++ Warning] …`; the first error is selected, the editor jumps to it and tints its row
  (CB5 has no squiggles), and double-clicking any row jumps there.
  A modal 368×176 compile box shows the project, `Compiling…`/`Done`, current and total
  lines, hint/warning/error counts and a progress bar, all advanced by an app timer, with OK
  enabled when errors remain. Alt+F8/Alt+F7 cycle the errors. Tools → Introduce Errors
  (demo) inserts one error and one warning for the first build. Compile/link progress is only
  in the box; the default Messages pane holds the single `[Hint] The designer …` note.
- **File → New Items…** is the 2002 object-repository dialog: a 420×340 client modal with
  eight original tabs, a large-icon `ListView` (32×32 original glyphs, wrapped labels), the
  Large Icons/Small Icons/List/Details right-click menu, and Copy/Inherit/Use enabled by the
  page's access rules. Double-click, Enter or OK really runs the item: Form/Frame add a
  `DesignSurface` document, Unit/Data Module/Thread Object add a `UnitN.cpp`/`UnitN.h` pair,
  and both add their Project Manager nodes; the wizards only report a status line. The
  measurements and the details derived from the archived screenshots are in
  [docs/themes.md](../../docs/themes.md).

- **Project Manager** is a model-driven `TreeView` (`src/project.rs`) with CB5's shape:
  `ProjectGroup1 → Project1.exe → Unit1.cpp`, with `Unit1.h` and `Form1` under the unit and
  every New Items unit added beside it. Its toolbar has New, Remove and Activate, and a
  Target combo names the executable. The project's context menu offers Add…, Remove File…,
  Save, Options…, Compile, Make and Build; a file's offers Open, Remove From Project, Save,
  Save As… and Rename. Add… uses bevel's Open dialog, while Remove File… is a CB5-style modal
  with Unit/Form/Path columns and a multi-select list. Rename edits the label in place
  (`TreeView` F2 editing), renames the editor tab and rewrites the .cpp's `#include`; a
  changed unit's caption is bold. The Project Manager and Code Explorer refresh together.
- **Project → Options…** is a 440×390-class modal with twelve original tabs. The Forms page
  has the Main form combo and the Auto-create/Available dual lists; the four mover buttons
  really move the selected form (or all forms) between them, and the main-form choice
  follows. The Application page edits the title, help file and icon; OK makes the title the
  running app's name in the Run message and status, and reopening the dialog keeps it along
  with the main-form and list state. Cancel discards. Compiler, Advanced, C++, Pascal,
  Linker, Directories, Version Info, Packages, Assembler and IDL pages show representative
  controls with product-neutral tab names.
- **Tools → Environment Options…** opens the Editor page with Display and Colors tabs. Display
  chooses the editor face and size, the line-number gutter and a right-margin guide. Colors
  edits seven elements (Whitespace, Comment, Reserved word, String, Number, Symbol, Plain
  text) through the element list, a 16-color foreground/background grid, and Bold/Italic/
  Underline checks, with a live sample Memo. OK applies the face, size, gutter and element
  colors to both real code Memos and their highlighter; Cancel leaves them alone.

The demo stops at a flat Object Inspector, one document group, a scripted debugger and a
small line-based outline scanner; `README.md` describes what it does. The missing pieces are
document tab groups, grouped property sorting, modal font/color pickers, a real code model,
palette packages and large icons, and designer zoom and rulers.

## Theme fonts

bevel is MIT and ships no font data. This example enables `theme-xp` and `theme-vista` and
loads `bevel-xp-sans.bvf`, `bevel-ui-sans.bvf`, `bevel-vista-sans.bvf`,
`bevel-caption-sans.bvf` and the editor's `bevel-mono.bvf` from `crates/bevel-fonts/fonts/`. Native builds search `$BEVEL_FONTS`, the current directory's
`crates/bevel-fonts/fonts/`, the workspace's `crates/bevel-fonts/fonts/`, and the executable's `crates/bevel-fonts/fonts/` or
`fonts/`; a missing family falls back to MS Sans Serif and is logged. The browser build embeds
the same strikes with `include_bytes!`.

**Distribution:** shipping the app means shipping the strikes' licenses: Apache-2.0 for the XP
and Vista UI faces and OFL-1.1 for the Vista menu/caption faces and bevel Mono. See
`assets/fonts/README.md`.

## Tests

`cargo test -p ide` drives the app through the harness:

- `ide`, `ide_xp` and `ide_vista` snapshots, and a check that switching back to Classic is
  pixel-identical to the first frame;
- dragging the Object Inspector to the right re-docks it, and View → Reset Layout restores
  the left group and the form document;
- clicking Button1 in the designer selects it, fills the component box and shows its
  properties and caption in the Properties grid;
- editing the Caption value through the grid's inline editor updates the component and the
  grid;
- the Project Manager's toolbar and context commands open, save, remove and add entries, its
  in-place rename renames the tab and the .cpp include, and the Remove From Project and
  Open (Add…) dialogs really change the model; the project menu and the Remove dialog have
  Classic/XP/Vista snapshots (`ide_project_menu*`, `ide_remove_from_project`);
- double-clicking the Events grid's OnClick row reports that it would create a handler;
- dragging a control updates Left/Top and the grid follows, and Edit → Undo restores it;
- a palette tool places a Button, selects it, fills the inspector and adds its header
  declaration; Shift+click multi-selects, Delete removes both controls, and Undo restores
  them;
- double-clicking `MainMenu1` opens the Menu Designer, its dotted slots create `File` and
  `Exit` through the Object Inspector, the context commands insert and delete, and Unit1.h
  gains the `TMenuItem` declarations (`ide_menu_designer` in each theme);
- double-clicking `ImageList1` opens its fixed dialog and the context verb opens the
  ActionList tool window; ImageList Add/Delete/Clear update Count, Add uses the Open dialog
  and generates original pictures; the ActionList editor creates plain and standard actions,
  filters by category, moves rows and copies an action's Caption/Enabled/Hint to Button1;
  `ide_image_list*` and `ide_action_list` snapshot both editors (the latter with the Standard
  Action Classes dialog open);
- the shared scanner finds Form1, its access groups and the six .cpp definitions in the demo
  sources, and the Code Explorer tree has the expected class/access/member/include keys;
- Enter and a double-click on Code Explorer nodes open the right page and select the name,
  the caret selects the matching node, and an edited header appears after the 250 ms timer;
- New Method adds `NewMethod` to Unit1.h and Unit1.cpp, and Rename rewrites
  `Button1Click`/`void Form1::Button1Click()` in both texts; `ide_code_explorer`,
  `_xp` and `_vista` snapshot the pane in each theme;
- the project tree switches the code pages and selects the form;
- Project Options moves forms between the dual lists, applies the Application title to the
  Run status, and keeps the committed state across reopening while Cancel discards it;
- Environment Options switches Display/Colors, selects an element, picks a foreground swatch
  and Bold, applies the face/size/gutter to the code Memo on OK, and discards on Cancel;
- the line-number gutter follows a scroll to the end of the code (`ide_scrolled`);
- F5 and a gutter click toggle a breakpoint, render a red row, and keep the caret still;
  F9 stops at the breakpoint, F8 updates Locals and the yellow execution row, and Ctrl+F2
  clears the caption and toolbar state; the Breakpoints grid jumps and deletes; Ctrl+F5 adds
  a watch; the stopped locals feed the editor's hover table; Ctrl+F7 evaluates and modifies
  `Edit1->Text` and updates Locals and the Watch List, Ctrl+F5/Add Watch appends, and Inspect
  opens the Debug Inspector's Data/Methods/Properties pages; the idle dialog says
  `Process not accessible`; `ide_debug`, `ide_debug_xp` and `ide_debug_vista` show the stopped
  debugger in each theme, `ide_evaluate*` the dialog and `ide_inspector*` the inspector;
- View → Debug Windows → CPU opens the five panes, F8 steps and marks the changed registers,
  Go to Address moves the memory/disassembly selection, a breakpoint toggled in the
  disassembly stops the run, and `ide_cpu`, `ide_cpu_xp` and `ide_cpu_vista` show the paused
  CPU window in each theme;
- the View menu's Theme submenu switches to XP (asserted through the status bar);
- Tools → Introduce Errors then Ctrl+F9 Make runs the checker, clears and fills the
  single-column Messages pane with one full line per diagnostic, opens and finishes the
  progress box on its timer, selects and jumps to the first error with its red row, and leaves
  no squiggles (as CB5 did); Alt+F8/Alt+F7 cycle two errors; fixing the text and rebuilding
  clears the rows and leaves the clean-build hint (`ide_build`, `_xp` and `_vista`);
- the Find Text dialog's Find in Files page writes the searching/count lines and one `[Grep]`
  row per match; activating a row opens its tab, selects the match and updates Ln/Col; a miss
  writes the zero count; the Find page selects forward through the document; the dialog and
  the grep pane have Classic/XP/Vista snapshots (`ide_find_files`, `ide_grep`);
- hiding the palette reflows the designer and showing it restores the layout;
- the New Items dialog's page tabs switch the Copy/Inherit/Use enablement, the view menu
  changes every page's list style, and icon-view arrows move in two dimensions; Enter on Form
  adds a design document and on Unit adds the `.cpp`/`.h` pair; Escape cancels;
  `ide_new_items`, `ide_new_items_forms`, `ide_new_items_small`, `ide_new_items_xp` and
  `ide_new_items_vista` cover the dialog.

`cargo xtask web-test` runs `tests/web/ide.spec.ts` in Chromium: the first frame, selecting
Button1, and the menu-driven XP switch.
