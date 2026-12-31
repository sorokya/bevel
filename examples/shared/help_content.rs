//! The bundled help topics: an original, hand-written guide to bevel.
//!
//! The bodies use a tiny markup that the topic renderer parses:
//!
//! - a blank line separates paragraphs;
//! - `## ` starts a subheading, `- ` a bullet and a fenced block (three backticks) a code
//!   block;
//! - `**bold**`, `*italic*` and `` `code` `` mark inline runs;
//! - `[[topic-id|label]]` is a link to another topic.
//!
//! Nothing here is copied from Microsoft or Borland documentation; the wording, examples and
//! layout are original and checked against the crate's public API.

/// One help topic: a page in the Contents tree and a target for index, search and links.
pub struct Topic {
    pub id: &'static str,
    pub title: &'static str,
    /// The parent topic, or `None` for a top-level page.
    pub parent: Option<&'static str>,
    pub body: &'static str,
}

/// Every topic, in Contents order. A topic with children is a book in the tree.
pub const TOPICS: &[Topic] = &[
    Topic {
        id: "getting-started",
        title: "Getting started",
        parent: None,
        body: "
bevel is a small, retained-mode GUI library for desktop and browser applications. It draws
itself: every window frame, button and scroll bar is painted from bevel's own theme data, so
an application looks the same on Windows, macOS, Linux and in a WebAssembly build.

This tour is the shortest path from an empty crate to a window with working widgets. It starts
with [[first-window|Your first window]], then [[widgets|Widgets]] and
[[messages|Messages and update]].

## The shape of an application

An application implements the `Application` trait. `init` builds the forms and widgets and
returns the application state; `update` handles the messages that user actions send.

```
struct Counter {
    form: FormId,
    button: Handle<Button<Msg>>,
    count: i32,
}

impl Application for Counter {
    type Message = Msg;

    fn init(ui: &mut Ui<Msg>) -> Self { /* build the form */ }

    fn update(&mut self, message: Msg, ui: &mut Ui<Msg>) {
        match message {
            Msg::Clicked => self.count += 1,
        }
    }
}
```

`bevel::run::<Counter>()` opens the main form and runs the event loop. On the web,
`bevel::run_in` attaches the same application to an element on the page.

## The parts of the library

- **Widgets** are added to a form with `form.add` and changed through a typed `Handle`.
- **Layout** uses anchors, alignment and automatic sizing, measured in logical pixels at
  96 DPI.
- **Messages** come from user actions; `update` changes state and the next frame paints it.
- **Themes** switch between the Classic, XP and Vista looks at run time.

## Where to go next

Start with [[first-window|Your first window]], then read [[widgets|Widgets]] for the control
set and [[messages|Messages and update]] for the event model. [[themes|Themes]] explains the
data-driven XP and Vista looks, and [[docking|Docking]] covers the IDE-style shells.
",
    },
    Topic {
        id: "first-window",
        title: "Your first window",
        parent: Some("getting-started"),
        body: "
A form is the top-level window an application owns. `ui.form()` starts a builder; setting the
caption, size and close message and then adding widgets describes the whole window.

```
let mut form = ui.form()
    .caption(\"Hello\")
    .size(320, 180)
    .on_close(Msg::Exit);
let main = form.id();

let label = form.add(Label::new(\"Press the button\").bounds(16, 20, 280, 18));
let button = form.add(
    Button::new(\"&Press me\")
        .bounds(16, 60, 96, 25)
        .on_click(Msg::Pressed),
);
```

Widgets start with an `Align::None` position and size, so `bounds` places them exactly. A form
can also use alignment: a toolbar aligned `Top`, a status bar aligned `Bottom`, and the main
content aligned `Client`. The layout pass runs when a widget's bounds or alignment changes,
not on every frame.

## A counter

The smallest complete application keeps its state in a struct and handles one message. A
button click sends `Msg::Pressed`; `update` increments the count and sets the label. Calling a
setter such as `set_caption` does not send a message, so `update` cannot loop on itself (see
[[setters|Programmatic setters]]).

## Closing

`on_close` names the message the window's close button and the system menu send. Call
`ui.close(form)` from `update` to actually close the form, so the application can ask about
unsaved work first. Closing the last form ends the event loop.

See also [[layout|Layout]], [[button|Button]] and [[messages|Messages and update]].
",
    },
    Topic {
        id: "run-examples",
        title: "Running the examples",
        parent: Some("getting-started"),
        body: "
The repository's examples are workspace members. Each one exercises a slice of the library
and can be run natively or in a browser.

```
cargo run -p hello
cargo run -p gallery
cargo run -p workbench
cargo xtask web --serve --example helpview
```

`cargo xtask web --serve` builds the examples for `wasm32-unknown-unknown`, serves the
workspace root and prints the local address. A single example is served under its own name,
for example `/helpview/`.

## Themes in the examples

The examples that show XP and Vista enable the `theme-xp` and `theme-vista` features in their
own `Cargo.toml`. Classic is always the default, so the first frame and the Classic snapshots
do not move when theme art changes. They set no fonts: bevel's default `bundled-fonts`
feature draws Classic, XP and Vista text with the free faces from `bevel-fonts`; see
[[theme-fonts|Theme fonts]].

## Tests

Every example with behavior worth asserting has a `src/tests.rs` driven by
`bevel::testing::Harness`. The harness runs the real application on an in-memory desktop,
sends input through the same hit testing as a window, renders offscreen and compares PNG
snapshots. `BEVEL_UPDATE_SNAPSHOTS=1` rewrites snapshots; review the images before committing
them.

The browser specs live in `tests/web/` and run with `cargo xtask web-test`.
",
    },
    Topic {
        id: "widgets",
        title: "Widgets",
        parent: None,
        body: "
bevel's widgets are ordinary retained objects. You create one, configure it with chained
builders, add it to a form or container, and keep the returned `Handle<W>` to read or change it
later.

```
let edit = form.add(Edit::new(\"\").bounds(72, 12, 180, 21).on_change(Msg::Name));
// later
let name = ui[edit].text().to_owned();
```

`ui[handle]` borrows the widget directly. There are no `Rc<RefCell<...>>` wrappers in
application code, and each setter is typed: `Edit::set_text` takes a string, a check box's
`set_checked` takes a bool.

## The common set

- [[button|Button]], [[edit-box|Edit]] and [[memo|Memo]] for commands and text.
- [[list-box|List box]], [[combo-box|Combo box]] and [[list-view|List view]] for collections.
- [[tree-view|Tree view]] and [[page-control|Page control]] for structure.
- [[grid|Grid]] for tabular data with editing, checks and columns.
- [[canvas|Canvas and Viewport]] for application drawing and GPU content.

## Containers and decoration

Panels group widgets and draw a bevel; group boxes add a caption and an etched frame; splitters
resize an aligned neighbor; scroll boxes scroll their children; toolbars and status bars align
themselves to an edge. Menus, tooltips and message boxes are owned by the UI rather than
placed on a form.

## Behavior and accessibility

Widgets implement the keyboard, mouse, focus and popup behavior of their Win32 and VCL
counterparts. Every widget also exposes an accessible role, name, value, state and bounds from
day one; AccessKit wiring is available behind the opt-in `accessibility` feature.

See also [[layout|Layout]], [[messages|Messages and update]] and [[themes|Themes]].
",
    },
    Topic {
        id: "button",
        title: "Button",
        parent: Some("widgets"),
        body: "
`Button` is a push button (Win32's `BUTTON`, VCL's `TButton`). Its caption may contain an `&`
accelerator, and a click sends the message given to `on_click`.

```
let ok = form.add(
    Button::new(\"&OK\")
        .bounds(180, 240, 75, 23)
        .default(true)
        .on_click(Msg::Accept),
);
```

## Default and cancel

`default(true)` draws the dark outline and makes Enter press the button. `cancel(true)` makes
Escape press it. In a dialog, pair the two with `modal_result(ModalResult::Ok)` and
`ModalResult::Cancel` so the dialog closes with the right result without an app message.

## State

`set_caption` changes the text, `set_default` moves the default outline and `set_enabled` grays
the button. Like every setter, they are *silent*: the application drives them, they never send a
message back.

## Keyboard cues

When the user reaches the form with the keyboard, bevel underlines the accelerator letters in
button captions. Mouse users see the plain caption. The window's keyboard-cue setting follows
`Ui::set_keyboard_cues`.

A button that stays down is a `ToolButton::check` on a toolbar, or a check box; buttons
themselves do not latch.
",
    },
    Topic {
        id: "edit-box",
        title: "Edit",
        parent: Some("widgets"),
        body: "
`Edit` is the single-line edit box (Win32's `EDIT`, VCL's `TEdit`). It owns the text, the
caret, the selection, undo, the clipboard and IME composition.

```
let name = form.add(
    Edit::new(\"\")
        .max_length(40)
        .bounds(72, 12, 180, 21)
        .on_change(Msg::Name),
);
```

## Reading and writing

`text()` returns the current text, `selected_text()` the selection and `selection()` a pair of
character offsets. `set_text`, `select`, `select_all` and `set_caret` are programmatic and
silent. `on_change` fires after a user edit, once per change, which is the right place to
filter or validate.

## Keyboard

The control implements the Windows key set: Home and End, Shift+arrows, Ctrl+Left/Right by
word, Ctrl+A, Ctrl+X/C/V, Ctrl+Z for undo, Delete and Backspace, with Shift+Delete and
Ctrl+Insert following the old clipboard conventions.

## Passwords and read-only boxes

`password('*')` paints every character as the mask while `text()` still returns the real
string. `read_only(true)` keeps selection, scrolling and copying available but refuses edits.
The read-only look uses the window background, not the grayed disabled color.
",
    },
    Topic {
        id: "memo",
        title: "Memo",
        parent: Some("widgets"),
        body: "
`Memo` is the multiline edit box (Win32's multiline `EDIT`, VCL's `TMemo`). It adds wrapping,
scroll bars, line numbers, tab stops, compiler-style decorations and a per-line highlighter.

```
let code = form.add(
    Memo::new(\"fn main() {}\")
        .align(Align::Client)
        .want_return(true)
        .scroll_bars(ScrollBars::Both)
        .highlighter(|line, spans| { /* colors */ }),
);
```

## The highlighter

The highlighter receives one logical line and fills a list of `Span`s: a character range, an
optional color and a bold flag. A span replaces only the properties it names. The result is
cached per line and recomputed only when the text changes or the line scrolls into view, so a
large file does not recolor per frame.

`set_decorations` adds squiggles, underlines or boxes over a range, with an optional hover
hint. `set_mark_image` draws a gutter mark such as a breakpoint. These are the hooks the IDE
examples use; the widget does not know what an error or a breakpoint means.

## Scrolling and the gutter

`scroll_bars` selects none, horizontal, vertical or both; `word_wrap` disables the horizontal
bar. The mouse wheel and the caret both scroll. `line_numbers(true)` reserves a gutter and
`tab_stops` sets the tab width.

## Read-only use

A read-only memo is a convenient rich, selectable text surface: the SQL page in the Data Desk
and the scheme listing in the Appearance editor both use one.
",
    },
    Topic {
        id: "list-box",
        title: "List box",
        parent: Some("widgets"),
        body: "
`ListBox` shows a vertical list of strings and reports the selected row (VCL's `TListBox`).
It can own its items, take a fixed list at construction, or ask a callback for rows as they
scroll into view.

```
let list = form.add(
    ListBox::new()
        .items([\"Alpha\", \"Bravo\", \"Charlie\"])
        .with_selected(0)
        .on_change(Msg::Picked),
);
```

## Owned and virtual

`items` and `set_items` copy strings. `virtual_rows(count, text)` instead asks the callback for
row text while painting, so a hundred thousand rows cost nothing until they are visible. The
Data Desk's table tree uses the owned form; the Explorer's folder list uses the virtual one.

## Selection

`select(Some(row))` and `select(None)` are silent; `selection()` reads the current row.
`multi_select(true)` allows several rows and `selected_rows()` returns them in order. Keyboard
navigation follows the list box conventions: arrows, Home/End, PageUp/PageDown, typing a letter
to jump, and Ctrl+click or Shift+click for multiple selection.

## Drawing

Rows are a fixed height taken from the font. Long items are clipped, not wrapped; the list box
has no horizontal bar. Indentation in the text is preserved, which is enough for an incremental
index or a small outline.
",
    },
    Topic {
        id: "combo-box",
        title: "Combo box",
        parent: Some("widgets"),
        body: "
`ComboBox` is the drop-down list with an edit field (Win32's `COMBOBOX`, VCL's `TComboBox`).
It has three styles: drop-down with an editable field, drop-down list with a fixed field, and
a simple list that is always open.

```
let kind = form.add(
    ComboBox::new()
        .items([\"Document\", \"Picture\", \"Application\"])
        .with_selected(0)
        .bounds(72, 12, 160, 21)
        .on_change(Msg::Kind),
);
```

## Items and selection

`items` replaces the list, `selected` chooses a row and `text` reads the visible text. An
editable combo reports the typed text as well as the selected row. The popup list is bevel's
menu system, so it gets the theme's list colors, keyboard navigation and click-away routing
without a second popup implementation.

## Keyboard

Alt+Down opens the list, Alt+Up closes it, arrows move, Enter accepts and Escape restores the
previous text. Typing in an editable field filters nothing by default; a completion list is a
separate helper (`completion`) used by the code editor.

## When not to use one

A combo box is for a single choice from a short, stable list. For a long or dynamic list use a
list box or a list view; for a yes/no decision use a check box.
",
    },
    Topic {
        id: "list-view",
        title: "List view",
        parent: Some("widgets"),
        body: "
`ListView` is the report-style list with columns, optional icons, row selection and a header
(Win32's `SysListView32`, VCL's `TListView`). It is the control behind file lists, search
results and the Data Desk's catalog.

```
let results = form.add(
    ListView::new()
        .column(Column::new(\"Title\").width(180))
        .column(Column::new(\"Location\").width(240))
        .column(Column::new(\"Rank\").width(50))
        .row_select(true)
        .on_activate(Msg::Open),
);
```

## Items and columns

Each `ListItem` has a caption and subitems, one per column after the first. `Column` sets the
caption, width, alignment and initial sort arrow. `set_column_width` changes a width without
sending a message; a drag on the header changes it with the mouse. `on_column_click` reports a
header click so the application can sort.

`virtual_rows(count, item)` is the large-list form: the callback builds only the visible rows.
`small_images` supplies 16×16 icons for the items; the image index is stored on the item.

## Styles

`ListViewStyle::Report` is the default. Icons, small icons and list styles are available for
file-browser panes. Groups (a titled band of rows) are supported with `groups`.

## Selection

`row_select(true)` selects whole rows; otherwise the caret is a cell. `on_change` reports the
selection and `on_activate` a double click. Programmatic `select` is silent.
",
    },
    Topic {
        id: "tree-view",
        title: "Tree view",
        parent: Some("widgets"),
        body: "
`TreeView` shows a hierarchy with expand buttons and optional lines (Win32's `SysTreeView32`,
VCL's `TTreeView`). Nodes are added through the widget, and each node gets a stable `NodeId`.

```
let tree = form.add(TreeView::new().on_change(Msg::Picked));
ui[tree].add_root(TreeNode::new(\"Workspace\").key(\"root\").has_children(true));
let root = ui[tree].roots()[0];
ui[tree].add_child(root, TreeNode::new(\"Source\").key(\"src\"));
ui[tree].expand(root);
```

## Keys and images

`key` is the application's identifier for a node; `find(key)` returns its `NodeId` later.
`image` and `selected_image` index an `ImageList`, which is how the help viewer's closed book,
open book and page glyphs are drawn.

## Expanding and selecting

`expand` and `collapse` are silent. `selection()` reads the selected node and `select` sets it
without sending a message, so an application can follow a document without echo messages. The
user's click or arrow key sends `on_change`; the expand button sends `on_expand` and
`on_collapse`. `visible_nodes()` gives the rows in display order, for hit testing or a custom
renderer.

## Appearance

`show_lines` draws the dotted hierarchy lines, `show_buttons` the plus/minus boxes and
`show_root(false)` hides a synthetic root so top-level pages look like a forest.
",
    },
    Topic {
        id: "page-control",
        title: "Page control",
        parent: Some("widgets"),
        body: "
`PageControl` is the tabbed notebook (Win32's `SysTabControl32` with pages, VCL's
`TPageControl`). Each `TabSheet` is a normal container; widgets are added to the sheet.

```
let pages = form.add(PageControl::new().align(Align::Client).on_change(Msg::Page));
let general = form.add_to(pages, TabSheet::new(\"&General\"));
let advanced = form.add_to(pages, TabSheet::new(\"&Advanced\"));
form.add_to(general, Label::new(\"General settings\").bounds(8, 8, 180, 16));
```

## Changing pages

`set_active_page(index)` is silent; `active_page()` reads the current index and
`on_change` reports a user switch. The tab strip wraps or scrolls when the tabs do not fit,
following the 2002 common control.

## In a help viewer

The Bundled Help Viewer uses a page control for Contents, Index, Search and Favorites. The
contents page is a tree view, the index page an edit and a list box, the search page a form
and a list view, and the favorites page an edit and a list box, which keeps each pane small
and independent.

## Layout

The page area is the control's client area below the tab strip. Children of a sheet align to
that rectangle, so a client-aligned list fills the sheet even when the window resizes.
",
    },
    Topic {
        id: "grid",
        title: "Grid",
        parent: Some("widgets"),
        body: "
`Grid` is the tabular control for the data tools. One widget covers the string grid
and the database grid looks: columns come from `GridColumn`, rows are cells, and an optional
indicator column marks the current row.

```
let grid = form.add(
    Grid::new()
        .align(Align::Client)
        .row_select(true)
        .column(GridColumn::new(\"Id\").width(70).read_only())
        .column(GridColumn::new(\"Name\").width(180))
        .on_select(Msg::Row)
        .on_edit(Msg::Edited),
);
```

## Cell kinds

A column can be read-only, a check box for bools, or a combo list backed by the menu system.
`on_edit` reports a committed edit as `(row, column, text)`; the application writes the value
back, because a virtual grid cannot write what it does not own. `on_activate` reports a double
click and check cells toggle on a click or Space.

## Virtual rows

`virtual_cells(count, cell)` asks the application for a cell only when it paints. That is how
the Data Desk shows hundreds of generated records and the Explorer shows a hundred thousand
rows without storing a cell matrix.

## Navigation and appearance

Arrows move the caret, PageUp/PageDown page, Home/End jump, typing starts an edit, Escape
cancels and Enter commits. Header clicks report a column for sorting; the Classic arrow is
drawn by the grid and XP/Vista use the themed header arrow.
",
    },
    Topic {
        id: "canvas",
        title: "Canvas and Viewport",
        parent: Some("widgets"),
        body: "
Two widgets exist for application drawing. `Canvas` records GDI-shaped drawing commands and
replays them; `Viewport` hands the application a GPU texture it can render into every frame.

```
let chart = form.add(
    Canvas::new()
        .align(Align::Client)
        .on_mouse(Msg::ChartMouse)
        .on_resize(Msg::ChartResize),
);
ui[chart].draw(|d| {
    d.fill_rect(Rect::new(8, 8, 120, 60), Color::rgb(0xffffff));
    d.text(Point::new(12, 12), \"Sales\", Color::rgb(0x000000));
    d.line(Point::new(12, 64), Point::new(128, 64), Color::rgb(0x808080));
});
```

## The drawing API

`Drawing` offers `fill_rect`, `frame_rect`, `rectangle`, `line`, `pixel`, `text`, `bold_text`,
`image`, `image_stretched`, `image_part`, `edge`, and a clip stack. Coordinates are logical
pixels from the canvas's top-left corner. `draw` replaces the recorded list and repaints;
`draw_more` appends. The list is recorded only when the application changes it, so idle frames
cost nothing.

## Input

`on_mouse` sends down, up, move, enter, leave, wheel and double-click events with modifiers and
the buttons held. `on_key` sends keys while the canvas has focus if `focusable(true)`. The
canvas is one widget, so it receives all buttons and can implement a drag over its whole area.

## Viewport

`Viewport` is for continuous GPU content such as a map or a 3D view. The application draws into
`bevel::wgpu` with a texture supplied by the viewport, then calls its update method. Animation
is explicit (`set_animating(true)`), so an idle viewport still uses no CPU.
",
    },
    Topic {
        id: "layout",
        title: "Layout",
        parent: None,
        body: "
bevel measures in logical pixels at 96 DPI and snaps geometry to whole device pixels when it
paints. A window's scale is a whole number derived from the OS scale factor, so a 1.5× display
uses the 2× art and a 1.25× display still uses 1×.

## Bounds or alignment

A widget has bounds (x, y, width, height) and an alignment. With `Align::None` the bounds are
authoritative. With `Align::Top`, `Bottom`, `Left`, `Right` or `Client`, the parent's layout
places it in the remaining space, in the order the widgets were added:

```
toolbar   Align::Top      // takes a strip across the top
status    Align::Bottom   // takes a strip across the bottom
sidebar   Align::Left     // takes a column
splitter  Align::Left     // the next 3-pixel column
content   Align::Client   // everything left over
```

`Client` should be added last. Hidden and disabled widgets still exist but a hidden aligned
widget does not take space, which is how Hide collapses the navigation pane in this viewer.

## Automatic size

`auto_size(true)` lets a widget pick its own size from its content where the widget supports
it (a toolbar, a label, a status bar). `constraints` sets minimum and maximum sizes. Layout
runs only when something that affects it changes: a bounds or alignment setter, a caption that
changes an auto-sized widget, a font or theme change. It never runs per frame.

See also [[anchors|Anchors]], [[alignment|Alignment and autosize]] and
[[constraints|Constraints]].
",
    },
    Topic {
        id: "anchors",
        title: "Anchors",
        parent: Some("layout"),
        body: "
Anchors keep a widget's edges a fixed distance from its parent's edges when the parent
resizes. They are the direct alternative to alignment for forms whose children should move
independently.

```
form.add(Edit::new(\"\").bounds(72, 12, 180, 21).anchors(Anchors::TOP_LEFT | Anchors::RIGHT));
form.add(Memo::new(\"\").bounds(8, 40, 320, 160).anchors(Anchors::ALL));
```

`Anchors::ALL` makes all four edges follow the parent, so the widget grows both ways. Anchoring
the left edge only keeps a fixed width; anchoring left and right makes the width follow.
`Anchors::NONE` is the same as `Align::None` with fixed bounds.

## Anchors and alignment together

Alignment runs first and gives the widget a rectangle; anchors then adjust it inside that
rectangle. In practice an application uses one or the other per widget. A design surface
stores anchors as bits and shows a small anchor editor; the examples use them for dialogs
whose edit boxes stretch with the window.

## Minimums

Anchoring both edges of a small widget can make it collide with its neighbors. Add
`constraints` with a minimum width or height so the layout stops shrinking at a usable size.
",
    },
    Topic {
        id: "alignment",
        title: "Alignment and autosize",
        parent: Some("layout"),
        body: "
Alignment is the coarse layout tool. `Align::Top` and `Bottom` claim full-width strips;
`Left` and `Right` claim full-height columns; `Client` takes what remains. The order of
addition is the order the strips are claimed, so the usual pattern is toolbar, status bar,
side panels, splitters, then the client.

```
form.add(toolbar);                 // Align::Top by default
form.add(status_bar);              // Align::Bottom
form.add(nav);                     // Align::Left
form.add(Splitter::new());         // Align::Left
form.add(topic_pane);              // Align::Client
```

## Automatic size

A toolbar lays its buttons out and asks for the height its captions need. A status bar sizes
itself to its font and panels. A label with `auto_size(true)` grows to its caption. For
widgets that do not size themselves, `constraints` provides a minimum and maximum.

## Hiding

`set_visible(false)` removes a widget from layout and painting. The navigation pane in the
help viewer does exactly this: Hide hides the page control and the splitter, Show brings them
back, and the client pane takes the wider space without a relayout loop.

## Themes and fonts

A theme can change the UI font and the metrics of common controls. Those changes mark layout
dirty once, then the new sizes settle before the next frame. They are not measured per frame.
",
    },
    Topic {
        id: "constraints",
        title: "Constraints",
        parent: Some("layout"),
        body: "
`Constraints` sets the smallest and largest size a widget may take during layout. It is how a
splitter stops at a usable width and how an anchored edit box avoids collapsing to zero.

```
let side = form.add(
    Panel::new()
        .align(Align::Left)
        .bounds(0, 0, 220, 100)
        .constraints(Constraints::new().min_width(140).max_width(420)),
);
```

## With splitters

`Splitter` itself has `min_size`, which limits the widget before it and the space left over.
The splitter's `auto_snap(true)` (the default) collapses the neighbor when the drag goes below
that minimum, matching the VCL splitter's behavior.

## With autosize

An auto-sized label or toolbar gets its natural size first, then constraints clamp it. The
painted content is clipped to the resulting rectangle; the widget does not scale its font.

## Sizes are logical pixels

All constraints are in logical pixels at 96 DPI. At a whole-number UI scale the device size is
the logical size multiplied by the scale, so a 140 px minimum is 280 device pixels at 2×.
",
    },
    Topic {
        id: "messages",
        title: "Messages and update",
        parent: None,
        body: "
bevel follows the Elm-style loop: widgets describe user intent as messages, the application
handles them in one place, and the next frame paints the new state. There are no callbacks
that mutate application state directly and no observer graphs.

```
enum Msg {
    Save,
    Name(String),
    Exit,
}

fn update(&mut self, message: Msg, ui: &mut Ui<Msg>) {
    match message {
        Msg::Save => self.save(ui),
        Msg::Name(name) => self.name = name,
        Msg::Exit => ui.close(self.main),
    }
}
```

## Only user actions send

A message means the user did something: clicked, typed, chose a menu item, dropped a file,
pressed a key. Programmatic setters (`set_checked`, `set_text`, `select`, `set_caption`) do not
send messages. That rule prevents update loops and lets the application drive a control without
receiving its own changes back. See [[setters|Programmatic setters]].

## Long work

`update` must be quick. Start a future with `ui.spawn`, send messages through `ui.sender()`, or
schedule a timer with `ui.set_timer`. The UI thread never reads a file or waits on a network
call. See [[timers|Timers and tasks]].

## Menus, dialogs and popups

Menus, message boxes and common dialogs take message constructors or messages directly. A
modal form has an `on_result` message so the caller learns how it closed. Popups are routed by
the UI, so a menu item can live in a toolbar button without extra state.
",
    },
    Topic {
        id: "update",
        title: "The update method",
        parent: Some("messages"),
        body: "
`Application::update` is the only place application state changes in response to the user. It
receives one message and a `&mut Ui<M>`, and returns nothing. Requests for a redraw, a focus
change or a new timer happen through the UI methods it calls.

```
fn update(&mut self, message: Msg, ui: &mut Ui<Msg>) {
    // Log the flow for the OS-level test drivers.
    log::info!(\"{message:?}\");
    match message {
        Msg::Open => self.open(ui),
        Msg::Close => ui.close(self.main),
        Msg::Ignore => {}
    }
    self.sync(ui);
}
```

## Keeping widgets in step

Only state changes that affect widgets need a sync step. A common pattern is to handle the
message, change the model, then call a private `sync` that writes captions, enabled states,
selection and the status bar. Because setters are silent, `sync` can run after every message
without feedback.

## Requesting a frame

Normally the frame is implicit: setting a property marks the widget and its form for repaint.
Continuous animation is explicit with `ui.request_animation_frame` or a `Viewport`'s
`set_animating(true)`; nothing repaints on its own and idle CPU stays at zero.

## Errors and logging

The examples log each handled message at info level, which is how the Linux and desktop test
drivers follow an application. `bevel` itself uses the `log` facade and never prints to stdout.
",
    },
    Topic {
        id: "setters",
        title: "Programmatic setters",
        parent: Some("messages"),
        body: "
Every widget has two faces: user input, which sends messages, and programmatic setters, which
do not. `Edit::set_text` changes the text silently; typing in the edit sends `on_change`.
`TreeView::select` selects a row silently; clicking a row sends `on_change`.

## Why

If setters sent messages, `update` would receive the same change it just made and could loop.
The UI would also be unable to restore state while handling another message without re-entering
the application. Silent setters keep a single direction: widgets to application for user
intent, application to widgets for presentation.

## What counts as user input

- A click, double click, drag or wheel over a widget.
- A key the widget handles, including clipboard and navigation keys.
- A menu item, toolbar button, tab switch or dialog result.
- A timer or a future's completion message.

## What is silent

- `set_text`, `set_checked`, `set_enabled`, `set_visible`, `set_bounds`, `select`, `expand`,
  `scroll_to`, `set_items`, `set_range` and every other setter.
- Theme, scheme and font changes.
- Opening a popup or message box, except when the user later chooses a result.

This split is recorded in the design decisions and every widget follows it, including the grid
and the dock host.
",
    },
    Topic {
        id: "timers",
        title: "Timers and tasks",
        parent: Some("messages"),
        body: "
Long work never blocks `update`. bevel offers two patterns: a timer that sends a message on a
fixed interval, and a future that runs off the UI thread and sends messages through a sender.

```
let id = ui.set_timer(Duration::from_millis(250), Msg::Tick);
ui.kill_timer(id);

let sender = ui.sender();
ui.spawn(async move {
    let result = load().await;
    sender.send(Msg::Loaded(result));
});
```

## Timers

`set_timer` returns a `TimerId`; kill it with `kill_timer` or when its form closes. Timers
fire a message, never call application code. A repeating progress animation uses a timer and
`request_redraw`; when the work ends, kill the timer so idle CPU returns to zero.

## Futures

`ui.spawn` takes a future and polls it as part of the event loop. `ui.sender()` gives a cloneable
sender that wakes the loop. In the browser there are no threads, so the future runs on the
event loop; on the desktop it may be polled alongside other tasks. File and network work should
go through a runtime the application chooses, not through `update`.

## Cancellation

Closing a form does not automatically cancel an arbitrary future. Send a cancellation message
or check a shared flag when the result arrives, and ignore results for a closed form.

The Data Desk's generated catalog and the Explorer's virtual rows are synchronous because
they are tiny; the Map Viewer is the timer and future example.
",
    },
    Topic {
        id: "keyboard",
        title: "Keyboard and focus",
        parent: Some("messages"),
        body: "
Focus belongs to a widget in the active form. Tab and Shift+Tab move it in tab order, skipping
widgets with `tab_stop(false)`, disabled widgets and hidden widgets. Clicking a widget focuses
it. A form that loses activation remembers the widget to restore.

## Keys

Each widget implements its own keys. Edit and Memo own text navigation, selection and the
clipboard. Lists handle arrows, Home/End, PageUp/PageDown and type-ahead. A page control
handles Ctrl+Tab. Buttons take Space, and a default button takes Enter even when another
widget has focus.

## Mnemonics and menus

`&` in a caption marks an accelerator letter. Alt plus that letter focuses the control or
opens the menu. Alt alone enters the menu bar; arrows move between menus; Escape closes one
level. Shortcuts such as Ctrl+S or Alt+Left are `Shortcut`s on menu items and work while the
menu is closed.

## Canvas widgets

A canvas receives keys only if it asks to be focusable. `on_key` sees arrows and typing, while
Tab, Enter, Escape and Alt+letter keep their form-level meanings. A custom control can use
that hook for a grid or a chart.

## Accessibility

Focus is also an accessibility state: a widget's accessible value and state include whether
it has focus and whether it is checked or selected.
",
    },
    Topic {
        id: "themes",
        title: "Themes",
        parent: None,
        body: "
bevel ships three looks. Classic is drawn in code from the Windows 98/2000 color scheme and
metrics. XP and Vista are data: a manifest, a neutral atlas, a role map that gives every pixel
two color roles and a blend, and color scheme files.

Switch at run time with `ui.set_theme(Theme::try_xp()?)`, `Theme::try_vista()?` or `Theme::classic()`.
The XP and Vista themes are behind the `theme-xp` and `theme-vista` features; the default
feature set is Classic-only for size and startup.

## What is themed

Window frames and captions, buttons, edits, scroll bars, tab strips, headers, toolbars, menus,
tooltips, splitters and status bars. A part the theme does not provide falls back to Classic,
and a test fails if a widget asks for a part the theme is missing, so a new widget cannot
silently lose its XP look.

## Color schemes

A scheme resolves the theme's roles to colors. Changing the scheme recolors the atlas once on
the CPU (lerp between the two roles, multiply by the sRGB luminance), caches by the resolved
palette and uploads one texture. There is no per-widget color computation.

## Switching cost

Theme loading decodes the embedded atlas and prepares the role map; scheme changes only
recolor. Both are measured in `docs/performance.md`, and the examples' snapshots cover
Classic, XP and Vista.

See also [[theme-data|Classic, XP and Vista]], [[schemes|Color schemes]] and
[[theme-fonts|Theme fonts]].
",
    },
    Topic {
        id: "theme-data",
        title: "Classic, XP and Vista",
        parent: Some("themes"),
        body: "
Classic is code. Its `Scheme` holds the system colors and metrics; its painting functions
draw the 3D edges, scroll bar arrows, caption gradient and menu glyphs directly. It has no
atlas and no feature gate.

XP and Vista are data in `crates/bevel/themes/{xp,vista}/`:

```
manifest.ron    parts, states and atlas recipes
atlas.png       the neutral art, generated by atlas-gen
atlas.roles.png the two roles and blend for every atlas pixel
schemes/        the color schemes (Luna Blue, Olive, Silver, Aero Basic, ...)
```

## The atlas

`atlas-gen` turns the recipes in `atlas.ron` into the two PNGs. A recipe is drawn from
primitives: patterns of at most sixteen cells per side and four symbols, and gradients of at
most eight stops. The generator refuses a hand-edited PNG and a recipe outside those limits,
which keeps the art original and reproducible.

## Nine-slice parts

A part has margins and can stretch; `atlas-gen --check` regenerates both themes and byte-compares
them. Widgets request a part by name and state (`Button.Normal`, `Edit.Focused`,
`Header.SortArrow.*`). `part_coverage` records every requested name and fails if XP or Vista
lacks one, with an explicit allow-list for intentional Classic fallbacks.

## Fidelity

The art is original. Reference screenshots supply measurements and shapes, never pixels:
docs/themes.md marks each detail as measured or derived. It records the XP and Vista
matrices; the appearance example is the scheme editor over the same data.
",
    },
    Topic {
        id: "schemes",
        title: "Color schemes",
        parent: Some("themes"),
        body: "
A scheme is a named set of colors. Classic schemes are RON files in `assets/schemes/`; XP and
Vista schemes live with their theme and fill the roles the theme declares.

```
let mut scheme = Scheme::windows_standard();
scheme.highlight = Color::rgb(0x000080);
ui.set_scheme(scheme);
```

## Classic fields

`Scheme` exposes the Windows system colors: desktop, button face, highlight and highlight
text, window and window text, caption colors, menu colors, gray text, the scroll-bar track
and the info background. Metrics carry the caption height, border width, scroll-bar size and
menu height.

## Theme roles

A data theme's scheme also has a `roles` map from role name to color. The atlas's role map
names two roles per pixel plus a blend; recoloring lerps them and multiplies by the sRGB
luminance. A pixel that names no role keeps its neutral atlas color.

## Switching

`ui.set_scheme` recolors once and repaints. The Appearance example edits the fields live and
can load or save a scheme; `Theme::from_ron` / `Scheme::from_ron` read the same format. Missing
roles fall back to the manifest's defaults, and a missing part falls back to Classic.

## When to add a field

Only colors that a real scheme could change belong in `Scheme`. Widget-internal detail colors
are derived from the scheme or the theme's art so a scheme change remains one operation.
",
    },
    Topic {
        id: "theme-fonts",
        title: "Theme fonts",
        parent: Some("themes"),
        body: "
bevel does not ship a text rasterizer. Fonts are pre-drawn `.bvf` strikes produced by
`tools/fontgen` from open-source TrueType faces. A strike stores glyph bitmaps, advances,
metrics, optional kerning and either 1-bit or 8-bit coverage, at 96 DPI and 192 DPI.

## The faces

- **bevel Classic Sans** (Liberation Sans) for Classic and XP's MS Sans Serif role.
- **bevel XP Sans** (Droid Sans) for XP menus.
- **bevel Caption Sans** (Fira Sans Bold) for XP window captions.
- **bevel Vista UI Sans** (Droid Sans) for Vista's controls.
- **bevel UI Sans** (Selawik) for Vista's menus and captions.
- **bevel Mono** and **bevel Mono Smooth** (Cousine) for code and fixed-width text.

The WGL4 subset keeps the faces small. By default (`bundled-fonts`) bevel embeds the faces of
the compiled-in themes, so an app sets no font and still draws Classic, XP and Vista text; a
runtime `set_theme` switches the faces with the theme. The faces come from the `bevel-fonts`
crate under Apache-2.0 and SIL OFL-1.1; see `assets/fonts/README.md`.

## Supplying your own

```
ui.set_font(Font::from_bytes(bevel_fonts::CLASSIC_SANS)?);
ui.set_theme_font(\"bevel XP Sans\", Font::from_bytes(bevel_fonts::XP_SANS)?);
```

An app can embed its own `.bvf` strikes (the `bevel-fonts` crate exports the free faces as
constants) and register them with `set_font` and `set_theme_font`; the same code works in the
browser. A family that is not supplied falls back to the scheme's default face and is logged.

## Styles

`TextStyle` selects a role (UI, menu or caption), a point size and bold. There is no italic
strike; italic is a layout concept each renderer either synthesizes or leaves to the face.
Captions are bold, menus use the menu role, and code uses a fixed-width face.
",
    },
    Topic {
        id: "docking",
        title: "Docking",
        parent: None,
        body: "
bevel's docking model builds IDE-style shells inside one window. A `DockHost` owns four
tool zones (left, right, bottom, top) and a document area; `DockPanel`s are moved between them
by drag and drop, by a layout, or by application messages.

```
let host = form.add(DockHost::new().align(Align::Client));
let (panel, tree) = ui.dock_tool(host, \"Project\", DockSide::Left, TreeView::new());
```

## Panels and documents

A tool panel has a small caption, a close button and an optional pin. A document panel sits in
the document area with a top tab strip. Each panel can have a client widget and a set of state
flags (dirty, closable, floatable). State changes are reported as messages so the application
can keep its own menu and layout in step.

## What docking does not do

It does not use native child windows. Panels are widgets inside the form's widget tree, so
clipping, focus and theming are ordinary. Floating panels can be virtual windows (used by the
browser, the harness and the `BEVEL_VIRTUAL_WINDOWS=1` desktop mode) or native small windows.

See also [[dock-panels|Tool panels]], [[dock-floating|Floating windows]] and
[[dock-layout|Saving a layout]].
",
    },
    Topic {
        id: "dock-panels",
        title: "Tool panels",
        parent: Some("docking"),
        body: "
`ui.dock_tool` creates a panel and returns both the panel handle and the handle of the widget
inside it. `ui.dock_document` does the same in the document area. Panels are added to a zone in
order; the zone lays them out with splitters between them.

```
let (panel, outline) = ui.dock_tool(host, \"Outline\", DockSide::Right, TreeView::new());
ui.set_dirty(panel, true);
ui.close_panel(panel);
ui.show_panel(panel);
```

## Zones

`DockSide::Left`, `Right`, `Top` and `Bottom` are the tool zones. The bottom zone can show tab
captions for several panels, as the 2002 IDEs do for Messages and Watch. The document area has
a top tab strip and supports several open documents.

## State and messages

A panel's state includes whether it is visible, floating, auto-hidden, active and dirty.
Messages report close, activate, float, redock and state changes, so the application can update
its Window menu and save the layout. Setting state programmatically is silent, as everywhere.

## The examples

The IDE example uses four tool zones with the classic IDE arrangement; the Workbench uses the
same host with .NET-style flat command bars. The dock harness tests drag-to-dock, the tab
strips and the floating and auto-hide phases.
",
    },
    Topic {
        id: "dock-floating",
        title: "Floating windows",
        parent: Some("docking"),
        body: "
A docked panel can float. `ui.float(panel, rect)` gives it its own small window with a tool
caption; `ui.redock(panel)` returns it to its zone. The user can float a panel by dragging its
caption out of the dock host.

## Native and virtual

On the desktop, floating panels are native top-level windows with a small caption, a close
button and no minimize or maximize buttons. In the browser, the harness and
`BEVEL_VIRTUAL_WINDOWS=1` they are virtual windows drawn over the main form's client area. Both
paths use the same panel state and messages.

## Auto-hide

Pinning is opt-in. An unpinned panel can collapse to a strip at the edge with a rotated
vertical caption. Hovering the strip shows a flyout with the panel's content; moving away
hides it again. The strip, caption rotation, flyout and pin state are widget painting, so they
follow the theme.

## Wayland

Wayland does not provide a standard child-popup drag protocol here
(`xdg-toplevel-drag-v1` is documented as not used). The in-client tab and caption gestures are
the fallback, and the floating windows behave as virtual windows there. `docs/themes.md` records
the decision.
",
    },
    Topic {
        id: "dock-layout",
        title: "Saving a layout",
        parent: Some("docking"),
        body: "
`DockLayout` describes the zones, panel order, floating rectangles, auto-hide strips and active
tabs. The host can produce one and apply one, and applications can store it as RON.

```
if let Some(text) = ui.save_dock_layout(host) {
    std::fs::write(\"layout.ron\", text)?;
}
if let Some(layout) = DockLayout::from_ron(&text) {
    ui.apply_dock_layout(host, layout);
}
```

## Reset

`ui.reset_dock_layout(host)` restores the arrangement the host was built with. The IDE's
View → Reset Layout command does that after a user has moved panels around.

## What is saved

The layout stores panel identifiers chosen by the application, their zone, order, size, float
rectangle and visibility. Widget contents are not saved; each panel's widget is created by the
application as usual. A layout that names an unknown panel is ignored for that panel rather
than failing the whole restore.

## Browser and tests

The browser build stores nothing by default; the examples keep the RON in memory and the dock
harness saves, resets and reapplies a layout to check round trips.
",
    },
    Topic {
        id: "text",
        title: "Text and fonts",
        parent: None,
        body: "
Text drawing is a small pipeline: a `TextStyle` names a role, size and weight; the role picks a
face; the face provides a pre-drawn strike at the current UI scale; and the renderer copies
glyph coverage into the frame's atlas.

## Measuring

`Ui::text_size` and `Ui::text_size_with` measure a run in logical pixels. Widgets measure during
layout and store the result, so painting does not remeasure. Mnemonics are parsed once: the
`&` is removed from the drawn caption and the following character is underlined while keyboard
cues are on.

## Roles

- **UI** for labels, buttons, edits, lists and most widget text.
- **Menu** for the menu bar and popup items.
- **Caption** for window and dialog captions.

A theme chooses point sizes and faces per role. Classic's UI face is 8 pt, XP's is 8 pt Droid
Sans, Vista's is 9 pt Selawik.

## No shaping

bevel does not do complex text shaping: no bidi, no ligatures, no combining-mark positioning.
The `.bvf` strikes carry WGL4 glyphs and simple advances plus optional kerning. That is enough
for the 2002 Windows look and keeps the library small; see [[theme-fonts|Theme fonts]].

## Rich text

There is no rich-text widget. A highlighter can color and bold ranges of a memo ([[memo|Memo]]
has the hook), and an application can draw styled runs on a `Canvas`. The help viewer lays out
its own paragraphs, links and code blocks to show how.
",
    },
    Topic {
        id: "images",
        title: "Images and art",
        parent: None,
        body: "
`Image` is an RGBA bitmap shared by reference count, created from raw pixels, a PNG or the
theme atlas. `ImageList` is an indexed set of same-sized images for trees, lists and toolbars.

```
let mut icons = ImageList::new(16, 16);
icons.add(&Image::from_rgba(16, 16, pixels)?);
let list = ListView::new().small_images(icons);
```

## Where images are used

Toolbar buttons, tree nodes, list view items, buttons with glyphs, image views, menu icons and
canvas drawing. The image index is a plain usize; the widget does not own the list's meaning.

## Pixel rules

Classic and 9-slice art use nearest-neighbor sampling so a 1-pixel border stays one pixel.
Scaled photographs and viewports may use linear filtering. Coordinates are snapped to whole
device pixels, and `ui_scale` is a whole number, so 2× art is selected rather than stretched.

## Original art

All art in the repository is original: theme parts come from `atlas.ron` recipes, example
glyphs are drawn from primitives in the example's `glyphs.rs`, and no Microsoft or Borland
bitmap is copied. Reference screenshots supply measurements only. `atlas-gen --check` enforces
the recipe limits (16 cells, four symbols, eight gradient stops).

## GPU content

A `Viewport` is the exception: its application-rendered texture is displayed scaled and may be
filtered. Applications use bevel's re-exported `bevel::wgpu` so the version cannot drift.
",
    },
    Topic {
        id: "web",
        title: "Building for the browser",
        parent: None,
        body: "
The library and examples build for `wasm32-unknown-unknown`. `cargo xtask web --serve` builds
the selected examples, copies the HTML shells and serves them; `--release` uses the
size-optimized wasm profile and runs `wasm-opt` when it is installed.

```
rustup target add wasm32-unknown-unknown
cargo xtask web --serve --example helpview
cargo xtask web-test
```

## What changes

The platform layer uses the browser's canvas and WebAssembly event loop. There are no native
windows or file dialogs: examples use virtual windows and an in-memory `FileSystem`. bevel's
bundled faces need no filesystem; an app that supplies its own faces embeds them with
`include_bytes!` (the `bevel-fonts` constants already do).

## Rendering

WebGL2 or WebGPU is selected through the same wgpu boundary as the desktop. `WGPU_BACKEND` and
`BEVEL_VIRTUAL_WINDOWS` still apply. The canvas backing store is CSS size times `ui_scale`;
`image-rendering: pixelated` keeps fractional device pixel ratios crisp.

## Tests

Playwright drives the browser examples in Chromium with WebGL2 and WebGPU. Specs click and type
with real browser input, wait for the frame counter, compare screenshots and fail on console
errors. `cargo xtask web-test --update` accepts new screenshots; inspect them before committing.

Firefox is not automated; check it by hand with `cargo xtask web --serve`.
",
    },
    Topic {
        id: "licensing",
        title: "Licensing",
        parent: None,
        body: "
The `bevel` crate is MIT licensed. It has no runtime dependency on a rasterizer and ships no
font or theme art that carries another license.

## Fonts

bevel's default `bundled-fonts` feature embeds the free faces from the `bevel-fonts` crate
under Apache-2.0 (XP and Vista Sans) and SIL OFL-1.1 (Classic, UI, Caption and Mono). An
application shipping the bundled faces ships those license texts, which `bevel-fonts` offers
as constants and through `embedded_license_notices()`. See `assets/fonts/README.md`.

## Art

Theme art is generated from the repository's own recipes and example glyphs are drawn in code,
so the atlas and the examples are original. Product names in the examples describe their
influences, not their origin: no Microsoft or Borland name, logo or bitmap is used as branding.

## Dependencies

The library keeps its dependency set small and disables default features where possible. New
dependencies need a recorded reason and a size and startup measurement. `atlas-gen` and
`fontgen` dependencies stay in their tools, so the crate's tree and the WASM build do not grow.

## Unsafe

Workspace lints deny unsafe code. The one planned exception is winit's raw parent-handle call
for Wayland popups; it is narrowly scoped and documented in the design notes.
",
    },
    Topic {
        id: "about",
        title: "About this viewer",
        parent: None,
        body: "
**Bevel Help Viewer** is an original demonstration of bevel's app widgets and polish. Its
layout follows the compiled-help viewers that shipped with 2000-era systems and IDEs: a four-
button navigation pane, a splitter, a topic pane and a toolbar whose buttons have captions
below their icons.

The name, colors, icons and every line of text are original. No Microsoft or Borland bitmap,
topic file, name or logo is copied; the shape of the window is the only reference.

## What is real

- The Contents tree, index, word search, favorites and history are real widget behavior.
- Search is a word search over the bundled topics with word matching, phrase-type ranking and
  the three options.
- Links, the wheel, the scroll bar and Alt+Left/Right navigate for real.
- The topics document bevel's own APIs; the code samples are checked against the crate.

## What is not

Printing is a message box rather than a print-out, the topics are a fixed built-in set rather
than a compiled `.chm` file, and the Options menu's Internet Options item is disabled. The
viewer keeps no settings on disk. The example's README lists these limits in detail.

Use the Contents pane, the index or the search box, or press Alt+Left to go back in history.
",
    },
];

/// A top-level index keyword and the subentries shown indented under it.
pub struct IndexGroup {
    pub label: &'static str,
    /// Topics the keyword itself displays.
    pub topics: &'static [&'static str],
    pub children: &'static [IndexChild],
}

pub struct IndexChild {
    pub label: &'static str,
    pub topics: &'static [&'static str],
}

/// The index, grouped the way a compiled-help index shows a main keyword with subentries.
pub const INDEX: &[IndexGroup] = &[
    IndexGroup {
        label: "Anchors",
        topics: &["anchors"],
        children: &[],
    },
    IndexGroup {
        label: "Buttons",
        topics: &["button"],
        children: &[
            IndexChild {
                label: "Default and cancel",
                topics: &["button"],
            },
            IndexChild {
                label: "Toolbar buttons",
                topics: &["dock-panels"],
            },
        ],
    },
    IndexGroup {
        label: "Canvas",
        topics: &["canvas"],
        children: &[IndexChild {
            label: "Drawing commands",
            topics: &["canvas"],
        }],
    },
    IndexGroup {
        label: "Docking",
        topics: &["docking"],
        children: &[
            IndexChild {
                label: "Floating windows",
                topics: &["dock-floating"],
            },
            IndexChild {
                label: "Layouts",
                topics: &["dock-layout"],
            },
            IndexChild {
                label: "Tool panels",
                topics: &["dock-panels"],
            },
        ],
    },
    IndexGroup {
        label: "Fonts",
        topics: &["theme-fonts", "text"],
        children: &[
            IndexChild {
                label: "Strikes",
                topics: &["theme-fonts"],
            },
            IndexChild {
                label: "Theme faces",
                topics: &["theme-fonts"],
            },
        ],
    },
    IndexGroup {
        label: "Getting started",
        topics: &["getting-started"],
        children: &[
            IndexChild {
                label: "Examples",
                topics: &["run-examples"],
            },
            IndexChild {
                label: "First window",
                topics: &["first-window"],
            },
        ],
    },
    IndexGroup {
        label: "Grid",
        topics: &["grid"],
        children: &[IndexChild {
            label: "Virtual rows",
            topics: &["grid"],
        }],
    },
    IndexGroup {
        label: "Images",
        topics: &["images"],
        children: &[IndexChild {
            label: "Glyphs",
            topics: &["images"],
        }],
    },
    IndexGroup {
        label: "Keyboard",
        topics: &["keyboard"],
        children: &[
            IndexChild {
                label: "Mnemonics",
                topics: &["keyboard"],
            },
            IndexChild {
                label: "Shortcuts",
                topics: &["keyboard"],
            },
        ],
    },
    IndexGroup {
        label: "Layout",
        topics: &["layout"],
        children: &[
            IndexChild {
                label: "Alignment",
                topics: &["alignment"],
            },
            IndexChild {
                label: "Constraints",
                topics: &["constraints"],
            },
        ],
    },
    IndexGroup {
        label: "Lists",
        topics: &["list-box", "list-view"],
        children: &[
            IndexChild {
                label: "Columns",
                topics: &["list-view"],
            },
            IndexChild {
                label: "Virtual rows",
                topics: &["list-box", "list-view"],
            },
        ],
    },
    IndexGroup {
        label: "Messages",
        topics: &["messages", "update", "setters"],
        children: &[
            IndexChild {
                label: "Setters",
                topics: &["setters"],
            },
            IndexChild {
                label: "Update",
                topics: &["update"],
            },
        ],
    },
    IndexGroup {
        label: "Search",
        topics: &["about"],
        children: &[],
    },
    IndexGroup {
        label: "Themes",
        topics: &["themes"],
        children: &[
            IndexChild {
                label: "Scheme files",
                topics: &["schemes"],
            },
            IndexChild {
                label: "XP and Vista data",
                topics: &["theme-data"],
            },
        ],
    },
    IndexGroup {
        label: "Timers",
        topics: &["timers"],
        children: &[IndexChild {
            label: "Tasks",
            topics: &["timers"],
        }],
    },
    IndexGroup {
        label: "Widgets",
        topics: &["widgets"],
        children: &[
            IndexChild {
                label: "Button",
                topics: &["button"],
            },
            IndexChild {
                label: "Combo box",
                topics: &["combo-box"],
            },
            IndexChild {
                label: "Edit",
                topics: &["edit-box"],
            },
            IndexChild {
                label: "List view",
                topics: &["list-view"],
            },
            IndexChild {
                label: "Memo",
                topics: &["memo"],
            },
            IndexChild {
                label: "Page control",
                topics: &["page-control"],
            },
            IndexChild {
                label: "Tree view",
                topics: &["tree-view"],
            },
        ],
    },
    IndexGroup {
        label: "Windows",
        topics: &["first-window", "dock-floating"],
        children: &[],
    },
];
