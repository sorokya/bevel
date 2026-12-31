//! VS2002-style help: Dynamic Help, Contents/Index/Search tool windows, Search Results and
//! topic document tabs.
//!
//! The topic renderer is the shared `examples/shared/topic.rs` file (also used by
//! `examples/helpview`); this module supplies the workbench's original IDE topics and the
//! VS2002-shaped windows around them. Dynamic Help follows user actions only: a selection,
//! a caret move or activating a tool window calls [`HelpSystem::set_component`],
//! [`HelpSystem::set_word`] or [`HelpSystem::set_window`], which redraw its small canvas.
//! Nothing here polls or animates.

#[allow(dead_code)]
#[path = "../../shared/help_content.rs"]
mod content;
#[allow(dead_code)]
#[path = "../../shared/topic.rs"]
mod topic;

use bevel::{
    Align, Bevel, Canvas, CheckBox, Color, Column, ComboBox, ComboStyle, DockHost, DockPanel,
    DockSide, Drawing, Edit, Handle, ImageList, Label, ListBox, ListItem, ListView, MouseButton,
    MouseEvent, MouseKind, NodeId, Panel, Point, Rect, ScrollBar, Size, ToolBar, ToolButton,
    TreeNode, TreeView, Ui,
};

use crate::Msg;
use crate::glyphs::icon;

/// The help windows the Help menu opens.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HelpWindow {
    Dynamic,
    Contents,
    Index,
    Search,
}

/// Messages from the help windows' widgets.
#[derive(Debug, Clone, PartialEq)]
pub enum HelpMsg {
    Show(HelpWindow),
    DynamicMouse(MouseEvent),
    DynamicResize(Size),
    /// Opens a topic by id in a document tab and records it in the history.
    Open(&'static str),
    ContentsFilter(Option<usize>),
    ContentsPicked(Option<NodeId>),
    ContentsActivated(NodeId),
    IndexTyped(String),
    IndexPicked(Option<usize>),
    IndexActivated(usize),
    SearchTyped(String),
    SearchFilter(Option<usize>),
    SearchFlag(usize, bool),
    SearchRun,
    SearchActivated(usize),
    TopicMouse(usize, MouseEvent),
    TopicResize(usize, Size),
    TopicScroll(usize, i32),
    /// Enter reached the form (no focused control used it): Index/Search act on it.
    Enter,
    Back,
    Forward,
}

/// The workbench's original topic bodies. The markup is the shared renderer's: blank lines
/// separate paragraphs, `## ` is a subheading, `- ` a bullet, `**bold**`/`*italic*`/`` `code` ``
/// inline runs and `[[id|label]]` a link. Nothing is copied from a product's help.
const WORKBENCH_TOPICS: &[content::Topic] = &[
    content::Topic {
        id: "workbench-home",
        title: "Bevel Workbench Help",
        parent: None,
        body: "
The workbench is a 2002-era .NET-style development shell built from bevel widgets. Its
windows, toolbars and documents are real widgets; the solution is a demonstration model and
the code page is a live editor.

Use the tool windows to move around the project. [[solution-explorer|Solution Explorer]] lists
the solution's files, [[class-view|Class View]] reads the code page's classes and members, and
[[properties-window|The Properties window]] edits the selected designer control. The
[[start-page|Start Page]] opens the designer and recent projects.

## Finding help

[[dynamic-help|Dynamic Help]] follows the focus, the designer selection or the word under the
code editor's caret. Use Help > Contents for the book tree, Help > Index for an alphabetical
list, or Help > Search for a word search over every bundled topic.

## Documents

Topics open in document tabs beside the Start Page, the designer and Form1.cs. Back and Forward
on the Standard toolbar, or Alt+Left and Alt+Right, walk the topic history.
",
    },
    content::Topic {
        id: "design-surface",
        title: "Design surface",
        parent: Some("workbench-home"),
        body: "
The design surface is a live bevel `DesignSurface` showing Form1 at its design size. Controls
on it are ordinary bevel widgets painted at design time, so their faces, borders and text match
what the running program will draw.

Click a control to select it. Shift+click or Ctrl+click extends the selection, a marquee over
empty form space selects several controls, and the eight white handles resize the primary
control. Dragging moves the selection on the eight-pixel grid; hold Alt to bypass snapping.
Arrow keys move by one pixel, Ctrl+arrows by the grid step and Shift+arrows resize.

## Placing controls

Selecting a Toolbox item arms a creation tool. The next click on the form places the control at
a default size, and dragging draws the rectangle. Non-visual components, such as `Timer` and
`MainMenu`, land in the component tray below the form instead of on its client area.

The selection is also the Dynamic Help context: selecting a `Button` offers the
[[button-class|Button Class]] and its members, while the form itself offers
[[form-class|Form Class]].
",
    },
    content::Topic {
        id: "tool-windows",
        title: "Tool windows",
        parent: Some("workbench-home"),
        body: "
Tool windows share docked tab groups around the document area. The left strip holds the
auto-hidden Toolbox and Server Explorer; the right column has [[solution-explorer|Solution
Explorer]] and [[class-view|Class View]] above [[properties-window|the Properties window]].

Drag a caption or tab to re-dock a window. Dropping a pane over a group's tab strip joins that
group; dropping it on an edge creates a new group there; dropping it outside the host floats it
as a tool window. The pin button collapses a pane to an edge tab and its flyout. F6 and Shift+F6
cycle the panes, and Window > Reset Layout restores the default arrangement.

[[dynamic-help|Dynamic Help]] shares the bottom-right group with the Properties window.
Contents, Index and Search share the top-right group with Solution Explorer and Class View.
",
    },
    content::Topic {
        id: "dynamic-help",
        title: "Dynamic Help",
        parent: Some("tool-windows"),
        body: "
Dynamic Help shows a short list of links for whatever has the focus. The list is grouped under
**Help**, **Samples** and **Getting Started** headings; each link opens a topic document.

The context is taken from user actions, not a timer. Selecting a control in the designer lists
that control's class, members and event topics. Moving the caret in Form1.cs looks at the word
under the caret; **Form** and **Button** are recognized class names, and C# keywords lead to
the [[code-editor|Code editor]] topic. Activating [[solution-explorer|Solution Explorer]] or
[[task-list|the Task List]] shows the links for that window, and the
[[start-page|Start Page]] has its own set.

## The toolbar

The small toolbar at the top of the window opens the [[contents-window|Contents]],
[[index-window|Index]] and [[search-window|Search]] windows. Ctrl+F1 reopens Dynamic Help at any
time. A link opens its page in a document tab; Back and Forward revisit the pages in the order
they were opened.
",
    },
    content::Topic {
        id: "contents-window",
        title: "Contents",
        parent: Some("workbench-home"),
        body: "
Contents is a book tree of every bundled topic. A filter at the top chooses the whole
collection, the workbench's IDE topics or the bevel library. A book expands with its plus box;
selecting a page opens it in a document tab.

The workbench's reference lives under **Bevel Workbench Help**: the design surface, tool
windows, the code editor and the class topics for the controls the designer can place. The
bevel library pages cover the library itself, from the first window through widgets, layout,
messages, themes and docking.
",
    },
    content::Topic {
        id: "index-window",
        title: "Index",
        parent: Some("workbench-home"),
        body: "
Index is an alphabetical list of help keywords. Type in **Look for:** and the list narrows to
the matching entries as you type; clear the box to see the whole index. Double-click an entry
or select it and press Enter to open its topic.

Index entries are generated from the titles of every topic in the collection, so the list
always matches what Contents and Search can find.
",
    },
    content::Topic {
        id: "search-window",
        title: "Search",
        parent: Some("workbench-home"),
        body: "
Search looks for words across topic titles and bodies. Type a word or phrase in **Look for:**,
choose a collection filter, then press Search. Results appear in the **Search Results** tool
window at the bottom with Title, Location and Rank columns; double-click a row to open it.

**Search in titles only** ignores body text. **Match related words** also matches simple plural
and participle forms. **Search in previous results** restricts the next search to the rows that
are already listed. **Highlight search hits** tints matching words in the topic you open from
the results.
",
    },
    content::Topic {
        id: "solution-explorer",
        title: "Solution Explorer",
        parent: Some("workbench-home"),
        body: "
Solution Explorer is the project's tree. The solution node contains the project, the project
contains its references, source files, folders and the generated `bin` and `obj` entries when
Show All Files is on.

The toolbar views code or the designer, refreshes the tree, toggles Show All Files and shows a
file's properties. Selecting `Form1.cs` opens the designer; selecting `AssemblyInfo.cs` opens
the code page. F2 renames the selected node in place, and the context menus carry the project
commands: build, add items and references, exclude or delete files and set the startup project.

## Files

[[projects-files|Projects and files]] describes the demonstration model. The file contents live
in a memory file system, so Open, Save As and Add Existing Item work without touching the disk.
",
    },
    content::Topic {
        id: "projects-files",
        title: "Projects and files",
        parent: Some("solution-explorer"),
        body: "
A project is a list of source files, folders and assembly references. The demonstration keeps
one solution with one project; File > New > Project adds another below it and opens its main
source file as a document.

The model drives the tree, the document tabs and the Properties window. Adding a file creates a
real editor document, excluding a file leaves a dimmed entry behind when Show All Files is on,
and deleting a file removes it from the project. Renaming follows the same model, so the tree
and the open document keep the same name.

Builds read the live editor text and the two generated source files, so a change in Form1.cs is
checked by the next [[build-output|build]].
",
    },
    content::Topic {
        id: "class-view",
        title: "Class View",
        parent: Some("workbench-home"),
        body: "
Class View reads the actual text of Form1.cs with the shared outline scanner. The tree starts at
the namespace, lists its classes and shows each class's bases, interfaces, fields, methods and
properties with access-badged glyphs.

The toolbar sorts by type, alphabetically or by access; New Folder adds an app-side folder for
organizing the demo tree. Selecting a member fills the Properties window with its read-only
name, access, type and line. Double-clicking a member or pressing Enter opens Form1.cs and
selects the member's name.

The scanner runs after editing stops, using a short idle timer; typing does not rebuild the
tree on every keystroke.
",
    },
    content::Topic {
        id: "properties-window",
        title: "Properties window",
        parent: Some("workbench-home"),
        body: "
The Properties window edits the object selected in the designer or the file selected in
Solution Explorer. The object box names the current subject. Categorized groups the rows into
Appearance, Behavior, Layout and Misc bands; Alphabetic shows one flat name-ordered list.

Editing a value updates the designed control immediately. Location and Size move and resize the
control on the design surface, BackColor and ForeColor open the colour dialog, Font opens the
font dialog, and Text changes the control's caption. A value that differs from the original is
drawn bold. The description pane under the grid explains the selected property.

For a file, the grid shows its build action, custom tool, file name and full path. For a Class
View member it shows a read-only summary.
",
    },
    content::Topic {
        id: "task-list",
        title: "Task List",
        parent: Some("workbench-home"),
        body: "
The Task List collects the build's errors and warnings. The filter above the grid selects Build
Error tasks or All Tasks; failed builds fill the list with the compiler's messages, their file
and line, and an original red or yellow badge.

Double-click a row or press Enter to open Form1.cs at the reported line. F8 and Shift+F8 move
to the next and previous error, and the editor tints the offending lines with red or green
squiggles that show the message on hover. A successful rebuild clears the rows, squiggles and
badges.

See [[build-output|Build output]] for the text the compiler writes to the Output window.
",
    },
    content::Topic {
        id: "build-output",
        title: "Build output",
        parent: Some("task-list"),
        body: "
Build > Build Solution checks the project's source files with the shared C# checker and writes
the .NET-style log to the Output window: the build header, resource and reference lines, the
compile lines and a summary of succeeded, failed and skipped projects.

The log is appended by an application timer, one line per tick, so the event loop stays idle
between lines and the window keeps repainting smoothly. A failed build also fills
[[task-list|the Task List]] and tints the code page.

Tools > Introduce Errors adds one deliberate error and one warning to the demo's source so the
next build exercises the error path.
",
    },
    content::Topic {
        id: "start-page",
        title: "Start Page",
        parent: Some("workbench-home"),
        body: "
The Start Page is the first document. It is an original canvas drawing with a banner, a column
of links and a recent-project list.

Clicking the first recent-project row opens Form1.cs [Design]; the second row is a second demo
project. The New Project and Open Project buttons and the link column report in the status bar,
like a stand-in for the real start page's online content.

The Start Page is also a Dynamic Help context: while it is active, Dynamic Help lists its own
topics, including [[projects-files|Projects and files]] and
[[dynamic-help|Dynamic Help]].
",
    },
    content::Topic {
        id: "code-editor",
        title: "Code editor",
        parent: Some("workbench-home"),
        body: "
Form1.cs is edited in a live Memo with a VS-style indicator margin, line-number gutter and C#
colouring. Keywords are blue, comments green and strings dark red. The fixed-width bevel Mono
face gives the code its 2002 look.

Typing a dot after an identifier opens a member list with 16x16 kind glyphs and a grey type
column; an opening parenthesis shows parameter information. The caret's line and column stay in
the status bar. F9 toggles a breakpoint on the caret line, F5 starts the scripted run, and the
gutter's maroon dot is the breakpoint marker.

Moving the caret also updates [[dynamic-help|Dynamic Help]]: the word under the caret is matched
against the class and keyword topics.
",
    },
    content::Topic {
        id: "button-class",
        title: "Button Class",
        parent: Some("workbench-home"),
        body: "
A `Button` is a push button. In bevel a button is a widget added to a form or panel through a
typed handle; its caption comes from the Text property and its click message comes from the
application's own message type.

```
let ok = form.add(Button::new(\"OK\").default(true));
```

The designer's Button is the same widget at design time. Select it on the
[[design-surface|design surface]] to show its properties and use the Toolbox to place another.
Buttons take part in layout through anchors and alignment, and a form can nominate a default
button for Enter and a cancel button for Escape.

## Members and events

[[button-members|Button Members]] lists the properties and methods the Properties window can
edit. [[button-events|Handling Button Events]] describes the click path from the pointer to the
application's update method.
",
    },
    content::Topic {
        id: "button-members",
        title: "Button Members",
        parent: Some("button-class"),
        body: "
The Properties window shows the button's design-time members in categories:

- **Appearance**: Text, BackColor, ForeColor, Font, BorderStyle and Enabled.
- **Behavior**: the default and cancel roles, the click message and whether the button can
  receive focus.
- **Layout**: Location, Size, Anchor and Dock.
- **Misc**: (Name), Tag and Visible.

Changing Text or Font repaints the designer button immediately. Location and Size edit the
same rectangle the surface's drag and resize handles use, so the grid and the form never
disagree. BackColor and ForeColor open the colour dialog, and Font opens the font dialog.

The (Name) member is the identifier the generated code uses. Rename it before writing event
handlers so the handler's name and the designer's code stay in step.
",
    },
    content::Topic {
        id: "button-events",
        title: "Handling Button Events",
        parent: Some("button-class"),
        body: "
A button sends a message when the user releases the left mouse button over it, presses Space
while it has focus, or presses Enter when it is the form's default button.

## The click path

1. The platform layer delivers the pointer or key event to the form.
2. The form's hit test finds the button and asks it to handle the event.
3. The button decides that a click completed and returns the message supplied by its click
   handler.
4. The event loop passes that message to the application's `update` method.
5. `update` changes application state. The next frame paints the result.

Programmatic setters such as `set_text` and `set_checked` do not send messages, so update code
can change controls without starting a message loop. Long work belongs in a background task or
a timer, never directly in `update`.

## Example

```
Msg::Clicked => {
    self.count += 1;
    ui[self.label].set_text(format!(\"Clicks: {}\", self.count));
}
```
",
    },
    content::Topic {
        id: "form-class",
        title: "Form Class",
        parent: Some("workbench-home"),
        body: "
A `Form` is a top-level window with a caption, a border style, a menu and a client area. The
workbench's Form1 is shown in the designer at 460 by 300 pixels, with a dotted eight-pixel grid
and a component tray below its frame.

Forms own their widgets. `form.add` returns a typed handle; `form.add_to` puts a widget in a
container. The application implements `init` to build the form and `update` to handle the
messages its controls send.

## Properties and events

[[form-members|Form Members]] covers the caption, size, colour and menu the Properties window
edits. [[form-events|Handling Form Events]] describes the load, closing and resize path a form
follows.
",
    },
    content::Topic {
        id: "form-members",
        title: "Form Members",
        parent: Some("form-class"),
        body: "
The form's design-time members are grouped in the Properties window:

- **Appearance**: Text is the caption shown in the title bar; BackColor and ForeColor set the
  client colours; Font is inherited by controls that do not set their own.
- **Behavior**: the border style chooses a normal, dialog or tool-window frame.
- **Layout**: the client size and the start position.
- **Misc**: (Name), the main menu and the form's icon.

The designer's frame draws these values directly. Changing the caption repaints the frame's
title bar, changing the client size changes the white design area, and adding a MainMenu puts
its strip under the caption and its component in the tray.

The object box at the top of the Properties window switches between the form and the controls
it contains.
",
    },
    content::Topic {
        id: "form-events",
        title: "Handling Form Events",
        parent: Some("form-class"),
        body: "
A form's life starts when the platform creates its native window and calls the application's
`init`. Controls are built there; layout runs once the tree is complete. The first frame is
painted only after the window is ready.

Closing follows the reverse path. The close request becomes a message; the application can
accept it, cancel it or show a confirmation dialog. Destroying the form destroys its widgets and
any timers or background tasks it owns.

Resizing sends the form's resize message once a layout change settles. Anchors and alignment
recompute the affected widgets' rectangles; painting then uses the new bounds. The design
surface uses the same model when its handles resize a control.

## Message discipline

Only user actions send messages. A property set from `update` is silent, which keeps an
`update` from re-entering itself. Timers and background tasks deliver their own messages back
to the event loop.
",
    },
    content::Topic {
        id: "control-class",
        title: "Control Class",
        parent: Some("workbench-home"),
        body: "
The designer can place a `Label`, `TextBox`, `CheckBox`, `Timer` or `MainMenu` as well as a
button. They share the base control members: name, text, bounds, colours, font and enabled and
visible state.

- A **Label** draws one line of static text and does not take focus.
- A **TextBox** edits a single line; the designer shows its sunken border.
- A **CheckBox** toggles a check mark and sends its changed message.
- A **Timer** is a non-visual component. It sits in the tray, has an interval and sends a tick.
- A **MainMenu** is edited on the form's menu strip and generates the menu code.

Selecting any of them updates the Properties window and Dynamic Help. The class topics for the
button are the most detailed example: [[button-class|Button Class]],
[[button-members|Button Members]] and [[button-events|Handling Button Events]].
",
    },
];

/// One row in the Index list.
struct IndexRow {
    label: String,
    id: &'static str,
}

/// One Search result.
struct SearchHit {
    id: &'static str,
    rank: i32,
}

/// A topic document: its canvas, scroll bar, cached layout and history highlight.
struct TopicDoc {
    id: &'static str,
    panel: Handle<DockPanel>,
    canvas: Handle<Canvas<Msg>>,
    scrollbar: Handle<ScrollBar<Msg>>,
    layout: Option<topic::Layout>,
    view: Size,
    scroll: i32,
    hover: Option<&'static str>,
    highlight: Option<String>,
}

type Group = (&'static str, &'static [&'static str]);

const HOME_GROUPS: &[Group] = &[
    ("Help", &["workbench-home", "dynamic-help"]),
    ("Samples", &["design-surface"]),
    ("Getting Started", &["start-page", "tool-windows"]),
];
const BUTTON_GROUPS: &[Group] = &[
    ("Help", &["button-class", "button-members"]),
    ("Samples", &["button-events"]),
    ("Getting Started", &["design-surface", "tool-windows"]),
];
const FORM_GROUPS: &[Group] = &[
    ("Help", &["form-class", "form-members"]),
    ("Samples", &["form-events"]),
    ("Getting Started", &["design-surface", "start-page"]),
];
const CONTROL_GROUPS: &[Group] = &[
    ("Help", &["control-class", "tool-windows"]),
    ("Samples", &["form-events"]),
    ("Getting Started", &["design-surface"]),
];
const SOLUTION_GROUPS: &[Group] = &[
    ("Help", &["solution-explorer", "projects-files"]),
    ("Samples", &["build-output"]),
    ("Getting Started", &["start-page", "tool-windows"]),
];
const CLASS_GROUPS: &[Group] = &[
    ("Help", &["class-view", "code-editor"]),
    ("Samples", &["button-class"]),
    ("Getting Started", &["design-surface", "tool-windows"]),
];
const TASK_GROUPS: &[Group] = &[
    ("Help", &["task-list", "build-output"]),
    ("Samples", &["solution-explorer"]),
    ("Getting Started", &["tool-windows"]),
];
const OUTPUT_GROUPS: &[Group] = &[
    ("Help", &["build-output", "task-list"]),
    ("Getting Started", &["solution-explorer"]),
];
const PROPERTIES_GROUPS: &[Group] = &[
    ("Help", &["properties-window", "design-surface"]),
    ("Getting Started", &["button-class", "form-class"]),
];
const START_GROUPS: &[Group] = &[
    ("Help", &["start-page", "projects-files"]),
    ("Getting Started", &["design-surface", "dynamic-help"]),
];
const CODE_GROUPS: &[Group] = &[
    ("Help", &["code-editor", "class-view"]),
    ("Samples", &["form-class"]),
    ("Getting Started", &["dynamic-help"]),
];

/// The Dynamic Help context. It changes only when a user action calls one of the setters.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Context {
    Home,
    Component(&'static str),
    Word(String),
    Window(&'static str),
    Page(&'static str),
}

/// All help windows and their state.
pub struct HelpSystem {
    outer: Handle<DockHost<Msg>>,
    dynamic_panel: Handle<DockPanel>,
    dynamic_canvas: Handle<Canvas<Msg>>,
    dynamic_view: Size,
    dynamic_hits: Vec<(Rect, &'static str)>,
    groups: &'static [Group],
    hover: Option<&'static str>,
    context: Context,
    contents_panel: Handle<DockPanel>,
    contents_filter: Handle<ComboBox<Msg>>,
    contents_tree: Handle<TreeView<Msg>>,
    contents_filter_index: usize,
    index_panel: Handle<DockPanel>,
    index_list: Handle<ListBox<Msg>>,
    index_rows: Vec<IndexRow>,
    search_panel: Handle<DockPanel>,
    search_edit: Handle<Edit<Msg>>,
    search_filter: Handle<ComboBox<Msg>>,
    search_filter_index: usize,
    search_checks: [Handle<CheckBox<Msg>>; 4],
    search_titles: bool,
    search_similar: bool,
    search_previous: bool,
    search_highlight: bool,
    results_panel: Handle<DockPanel>,
    results_list: Handle<ListView<Msg>>,
    hits: Vec<SearchHit>,
    previous_hits: Vec<&'static str>,
    last_query: String,
    docs: Vec<TopicDoc>,
    history: Vec<&'static str>,
    position: usize,
    current: Option<&'static str>,
}

#[allow(dead_code)]
impl HelpSystem {
    /// Builds every help window. Called after the Properties window has its own group: Dynamic
    /// Help joins it, while Contents/Index/Search are moved beside Solution Explorer.
    pub fn build(
        ui: &mut Ui<Msg>,
        outer: Handle<DockHost<Msg>>,
        solution: Handle<DockPanel>,
        images: ImageList,
    ) -> Self {
        let (dynamic_panel, dynamic_body) = ui.dock_tool(
            outer,
            DockPanel::new("Dynamic Help").id("dynamic_help"),
            DockSide::Right,
            Panel::new().bevel_outer(Bevel::None),
        );
        ui.add(
            dynamic_body,
            ToolBar::new()
                .flat(true)
                .align(Align::Top)
                .with_images(images.clone())
                .button(
                    ToolButton::new("Contents")
                        .image(icon::BOOK)
                        .hint("Contents")
                        .on_click(Msg::Help(HelpMsg::Show(HelpWindow::Contents))),
                )
                .button(
                    ToolButton::new("Index")
                        .image(icon::INDEX_LIST)
                        .hint("Index")
                        .on_click(Msg::Help(HelpMsg::Show(HelpWindow::Index))),
                )
                .button(
                    ToolButton::new("Search")
                        .image(icon::SEARCH)
                        .hint("Search")
                        .on_click(Msg::Help(HelpMsg::Show(HelpWindow::Search))),
                ),
        );
        let dynamic_canvas = ui.add(
            dynamic_body,
            Canvas::new()
                .align(Align::Client)
                .on_mouse(|event| Some(Msg::Help(HelpMsg::DynamicMouse(event))))
                .on_resize(|size| Msg::Help(HelpMsg::DynamicResize(size))),
        );

        // Contents: filter over a book tree.
        let (contents_panel, contents_body) = ui.dock_tool(
            outer,
            DockPanel::new("Contents").id("help_contents"),
            DockSide::Right,
            Panel::new().bevel_outer(Bevel::None),
        );
        let contents_filter = ui.add(
            contents_body,
            ComboBox::new()
                .style(ComboStyle::DropDownList)
                .items(["(no filter)", "Visual C#", ".NET Framework"])
                .with_selected(0)
                .align(Align::Top)
                .on_change(|index| Msg::Help(HelpMsg::ContentsFilter(index))),
        );
        let contents_tree = ui.add(
            contents_body,
            TreeView::new()
                .with_images(images.clone())
                .align(Align::Client)
                .on_change(|node| Msg::Help(HelpMsg::ContentsPicked(node)))
                .on_activate(|node| Msg::Help(HelpMsg::ContentsActivated(node))),
        );

        // Index: Look for plus an incremental list.
        let (index_panel, index_body) = ui.dock_tool(
            outer,
            DockPanel::new("Index").id("help_index"),
            DockSide::Right,
            Panel::new().bevel_outer(Bevel::None),
        );
        let index_top = ui.add(
            index_body,
            Panel::new()
                .align(Align::Top)
                .bounds(0, 0, 0, 28)
                .bevel_outer(Bevel::None),
        );
        ui.add(index_top, Label::new("&Look for:").bounds(6, 7, 60, 14));
        ui.add(
            index_top,
            Edit::new("")
                .bounds(68, 4, 160, 21)
                .anchors(bevel::Anchors::LEFT | bevel::Anchors::TOP | bevel::Anchors::RIGHT)
                .on_change(|text| Msg::Help(HelpMsg::IndexTyped(text))),
        );
        let index_list = ui.add(
            index_body,
            ListBox::new()
                .align(Align::Client)
                .on_change(|row| Msg::Help(HelpMsg::IndexPicked(row)))
                .on_double_click(|row| Msg::Help(HelpMsg::IndexActivated(row))),
        );

        // Search: Look for, filter, Search button and its four options.
        let (search_panel, search_body) = ui.dock_tool(
            outer,
            DockPanel::new("Search").id("help_search"),
            DockSide::Right,
            Panel::new().bevel_outer(Bevel::None),
        );
        let search_top = ui.add(
            search_body,
            Panel::new()
                .align(Align::Top)
                .bounds(0, 0, 0, 28)
                .bevel_outer(Bevel::None),
        );
        ui.add(search_top, Label::new("&Look for:").bounds(6, 7, 60, 14));
        let search_edit = ui.add(
            search_top,
            Edit::new("")
                .bounds(66, 4, 80, 21)
                .anchors(bevel::Anchors::LEFT | bevel::Anchors::TOP),
        );
        let search_filter = ui.add(
            search_top,
            ComboBox::new()
                .style(ComboStyle::DropDownList)
                .items(["(no filter)", "Visual C#", ".NET Framework"])
                .with_selected(0)
                .bounds(150, 4, 72, 21)
                .anchors(bevel::Anchors::LEFT | bevel::Anchors::TOP),
        );
        ui.add(
            search_top,
            bevel::Button::new("&Search")
                .bounds(226, 4, 54, 21)
                .anchors(bevel::Anchors::LEFT | bevel::Anchors::TOP)
                .on_click(Msg::Help(HelpMsg::SearchRun)),
        );
        let options = ui.add(
            search_body,
            Panel::new()
                .align(Align::Top)
                .bounds(0, 0, 0, 78)
                .bevel_outer(Bevel::None),
        );
        let titles = ui.add(
            options,
            CheckBox::new("Search in &titles only")
                .bounds(6, 2, 250, 17)
                .on_change(|on| Msg::Help(HelpMsg::SearchFlag(0, on))),
        );
        let similar = ui.add(
            options,
            CheckBox::new("Match &related words")
                .bounds(6, 21, 250, 17)
                .on_change(|on| Msg::Help(HelpMsg::SearchFlag(1, on))),
        );
        let previous = ui.add(
            options,
            CheckBox::new("Search in &previous results")
                .bounds(6, 40, 250, 17)
                .on_change(|on| Msg::Help(HelpMsg::SearchFlag(2, on))),
        );
        let highlight = ui.add(
            options,
            CheckBox::new("&Highlight search hits")
                .bounds(6, 59, 250, 17)
                .on_change(|on| Msg::Help(HelpMsg::SearchFlag(3, on))),
        );

        // Search Results: a bottom tool tab with the VS2002 columns.
        let mut results_view =
            ListView::new().on_activate(|row| Msg::Help(HelpMsg::SearchActivated(row)));
        for (caption, width) in [("Title", 260), ("Location", 220), ("Rank", 60)] {
            results_view = results_view.column(Column::new(caption).with_width(width));
        }
        let (results_panel, results_list) = ui.dock_tool(
            outer,
            DockPanel::new("Search Results").id("help_search_results"),
            DockSide::Bottom,
            results_view,
        );

        // The help panes share the top-right group; they start closed and open from Help.
        ui.dock_to(contents_panel, Some(solution), DockSide::Tabbed);
        ui.dock_to(index_panel, Some(solution), DockSide::Tabbed);
        ui.dock_to(search_panel, Some(solution), DockSide::Tabbed);
        ui.close_panel(contents_panel);
        ui.close_panel(index_panel);
        ui.close_panel(search_panel);
        ui.close_panel(results_panel);

        let mut help = Self {
            outer,
            dynamic_panel,
            dynamic_canvas,
            dynamic_view: Size::new(280, 180),
            dynamic_hits: Vec::new(),
            groups: HOME_GROUPS,
            hover: None,
            context: Context::Home,
            contents_panel,
            contents_filter,
            contents_tree,
            contents_filter_index: 0,
            index_panel,
            index_list,
            index_rows: Vec::new(),
            search_panel,
            search_edit,
            search_filter,
            search_filter_index: 0,
            search_checks: [titles, similar, previous, highlight],
            search_titles: false,
            search_similar: false,
            search_previous: false,
            search_highlight: false,
            results_panel,
            results_list,
            hits: Vec::new(),
            previous_hits: Vec::new(),
            last_query: String::new(),
            docs: Vec::new(),
            history: Vec::new(),
            position: 0,
            current: None,
        };
        help.rebuild_contents(ui);
        help.rebuild_index(ui, "");
        help.rebuild_dynamic(ui);
        help
    }

    pub fn dynamic_panel(&self) -> Handle<DockPanel> {
        self.dynamic_panel
    }

    pub fn contents_panel(&self) -> Handle<DockPanel> {
        self.contents_panel
    }

    pub fn contents_tree(&self) -> Handle<TreeView<Msg>> {
        self.contents_tree
    }

    pub fn index_panel(&self) -> Handle<DockPanel> {
        self.index_panel
    }

    pub fn search_panel(&self) -> Handle<DockPanel> {
        self.search_panel
    }

    pub fn results_panel(&self) -> Handle<DockPanel> {
        self.results_panel
    }

    pub fn dynamic_canvas(&self) -> Handle<Canvas<Msg>> {
        self.dynamic_canvas
    }

    pub fn search_edit(&self) -> Handle<Edit<Msg>> {
        self.search_edit
    }

    /// Re-measures every topic and repaints Dynamic Help after a theme or font change.
    pub fn retheme(&mut self, ui: &mut Ui<Msg>) {
        for index in 0..self.docs.len() {
            self.relayout(index, ui);
            self.render_topic(index, ui);
        }
        self.rebuild_dynamic(ui);
    }

    /// The window point of a Dynamic Help link, for tests and accessibility tooling.
    pub fn link_rect(&self, canvas: Rect, label: &str) -> Option<Rect> {
        self.dynamic_hits
            .iter()
            .find(|(_, id)| title_of(id) == label)
            .map(|(rect, _)| rect.translate(Point::new(canvas.x, canvas.y)))
    }

    /// The Dynamic Help links, in display order.
    pub fn dynamic_links(&self) -> Vec<&'static str> {
        let mut links = Vec::new();
        for (_, ids) in self.groups {
            links.extend(ids.iter().copied());
        }
        links
    }

    /// The Dynamic Help link captions, in display order.
    pub fn dynamic_titles(&self) -> Vec<&'static str> {
        self.dynamic_links().into_iter().map(title_of).collect()
    }

    /// The context's first group label, used by tests to tell contexts apart.
    pub fn context_label(&self) -> String {
        match &self.context {
            Context::Home => "Home".to_owned(),
            Context::Component(kind) => (*kind).to_owned(),
            Context::Word(word) => word.clone(),
            Context::Window(window) => (*window).to_owned(),
            Context::Page(page) => (*page).to_owned(),
        }
    }

    /// The Index rows currently listed.
    pub fn index_labels(&self) -> Vec<String> {
        self.index_rows
            .iter()
            .map(|row| row.label.clone())
            .collect()
    }

    /// The Search Results titles currently listed.
    pub fn search_titles(&self) -> Vec<&'static str> {
        self.hits.iter().map(|hit| title_of(hit.id)).collect()
    }

    /// The most recently opened topic document.
    pub fn current_topic(&self) -> Option<&'static str> {
        self.current
    }

    /// The document id of the active topic tab, if one is active.
    pub fn active_topic(&self, ui: &Ui<Msg>) -> Option<&'static str> {
        let active = ui[self.outer].active_document_id()?;
        self.docs
            .iter()
            .find(|doc| doc.id == active)
            .map(|doc| doc.id)
    }

    pub fn handle(&mut self, message: HelpMsg, ui: &mut Ui<Msg>) {
        match message {
            HelpMsg::Show(window) => self.show_window(window, ui),
            HelpMsg::DynamicMouse(event) => self.dynamic_mouse(event, ui),
            HelpMsg::DynamicResize(size) => {
                self.dynamic_view = size;
                self.rebuild_dynamic(ui);
            }
            HelpMsg::Open(id) => self.open_topic(id, ui, true, None),
            HelpMsg::ContentsFilter(index) => {
                self.contents_filter_index = index.unwrap_or(0);
                ui[self.contents_filter].set_selected(Some(self.contents_filter_index));
                self.rebuild_contents(ui);
            }
            HelpMsg::ContentsPicked(node) => {
                if let Some(node) = node
                    && let Some(id) = ui[self.contents_tree].key(node).map(str::to_owned)
                    && let Some(topic) = find(&id)
                {
                    self.open_topic(topic.id, ui, true, None);
                }
            }
            HelpMsg::ContentsActivated(node) => {
                if let Some(id) = ui[self.contents_tree].key(node).map(str::to_owned)
                    && let Some(topic) = find(&id)
                {
                    self.open_topic(topic.id, ui, true, None);
                }
            }
            HelpMsg::IndexTyped(text) => self.rebuild_index(ui, &text),
            HelpMsg::IndexPicked(_) => {}
            HelpMsg::IndexActivated(row) => {
                if let Some(entry) = self.index_rows.get(row) {
                    self.open_topic(entry.id, ui, true, None);
                }
            }
            HelpMsg::SearchTyped(_) => {}
            HelpMsg::SearchFilter(index) => {
                self.search_filter_index = index.unwrap_or(0);
                ui[self.search_filter].set_selected(Some(self.search_filter_index));
            }
            HelpMsg::SearchFlag(flag, on) => {
                match flag {
                    0 => self.search_titles = on,
                    1 => self.search_similar = on,
                    2 => self.search_previous = on,
                    _ => self.search_highlight = on,
                }
                if let Some(check) = self.search_checks.get(flag) {
                    ui[*check].set_checked(on);
                }
            }
            HelpMsg::SearchRun => self.run_search(ui),
            HelpMsg::SearchActivated(row) => {
                if let Some(hit) = self.hits.get(row) {
                    let query = self.last_query.clone();
                    let highlight = self.search_highlight.then_some(query);
                    self.open_topic(hit.id, ui, true, highlight);
                }
            }
            HelpMsg::TopicMouse(index, event) => self.topic_mouse(index, event, ui),
            HelpMsg::TopicResize(index, size) => self.topic_resized(index, size, ui),
            HelpMsg::TopicScroll(index, position) => self.topic_scrolled(index, position, ui),
            HelpMsg::Enter => match ui[self.outer].active_panel_id() {
                Some("help_index") => {
                    if let Some(row) = ui[self.index_list].selected()
                        && let Some(entry) = self.index_rows.get(row)
                    {
                        self.open_topic(entry.id, ui, true, None);
                    }
                }
                Some("help_search") => self.run_search(ui),
                _ => {}
            },
            HelpMsg::Back => self.walk(-1, ui),
            HelpMsg::Forward => self.walk(1, ui),
        }
    }

    fn show_window(&mut self, window: HelpWindow, ui: &mut Ui<Msg>) {
        let (panel, id) = match window {
            HelpWindow::Dynamic => (self.dynamic_panel, "dynamic_help"),
            HelpWindow::Contents => (self.contents_panel, "help_contents"),
            HelpWindow::Index => (self.index_panel, "help_index"),
            HelpWindow::Search => (self.search_panel, "help_search"),
        };
        if ui[self.outer].is_panel_closed(id).unwrap_or(false) {
            ui.show_panel(panel);
        }
        ui.activate_panel(panel);
        if window == HelpWindow::Dynamic {
            self.rebuild_dynamic(ui);
        }
    }

    /// Selecting a designer control changes the Dynamic Help links.
    pub fn set_component(&mut self, ui: &mut Ui<Msg>, kind: &'static str) {
        let groups = match kind {
            "Button" => BUTTON_GROUPS,
            "Form" => FORM_GROUPS,
            "Label" | "TextBox" | "CheckBox" | "Timer" | "MainMenu" => CONTROL_GROUPS,
            _ => HOME_GROUPS,
        };
        self.set_groups(ui, Context::Component(kind), groups);
    }

    /// A caret move in the code editor changes the links to the word's topic.
    pub fn set_word(&mut self, ui: &mut Ui<Msg>, word: &str) {
        let groups = word_groups(word);
        self.set_groups(ui, Context::Word(word.to_owned()), groups);
    }

    /// Activating a tool window shows that window's links.
    pub fn set_window(&mut self, ui: &mut Ui<Msg>, window: &'static str) {
        let groups = window_groups(window);
        self.set_groups(ui, Context::Window(window), groups);
    }

    /// The Start Page and topic documents have their own contexts.
    pub fn set_page(&mut self, ui: &mut Ui<Msg>, page: &'static str) {
        let groups = if page == "start" {
            START_GROUPS
        } else {
            HOME_GROUPS
        };
        self.set_groups(ui, Context::Page(page), groups);
    }

    fn set_groups(&mut self, ui: &mut Ui<Msg>, context: Context, groups: &'static [Group]) {
        if self.context == context && std::ptr::eq(self.groups, groups) {
            return;
        }
        self.context = context;
        self.groups = groups;
        self.hover = None;
        self.rebuild_dynamic(ui);
    }

    fn rebuild_dynamic(&mut self, ui: &mut Ui<Msg>) {
        let scheme = ui.scheme().clone();
        let view = self.dynamic_view;
        let groups = self.groups;
        let hover = self.hover;
        let row = 17;
        let mut hits = Vec::new();
        let canvas = self.dynamic_canvas;
        ui[canvas].draw(|d| {
            d.fill_rect(
                Rect::new(0, 0, view.width.max(1), view.height.max(1)),
                scheme.window,
            );
            let mut y = 3;
            for (header, ids) in groups {
                d.bold_text(Point::new(6, y), *header, scheme.window_text);
                y += row;
                for id in *ids {
                    let title = title_of(id);
                    let rect = Rect::new(2, y - 1, (view.width - 4).max(40), row);
                    if hover == Some(*id) {
                        d.fill_rect(rect, scheme.highlight);
                    }
                    draw_book(d, Point::new(6, y + 2), Color::rgb(0x000080));
                    let color = if hover == Some(*id) {
                        Color::rgb(0x990000)
                    } else {
                        Color::rgb(0x0000cc)
                    };
                    d.text(Point::new(22, y), title, color);
                    if hover == Some(*id) {
                        d.line(
                            Point::new(22, y + 13),
                            Point::new(22 + title.len() as i32 * 6, y + 13),
                            color,
                        );
                    }
                    hits.push((rect, *id));
                    y += row;
                }
                y += 5;
            }
        });
        self.dynamic_hits = hits;
    }

    fn dynamic_mouse(&mut self, event: MouseEvent, ui: &mut Ui<Msg>) {
        match event.kind {
            MouseKind::Down(MouseButton::Left) => {
                if let Some((_, id)) = self
                    .dynamic_hits
                    .iter()
                    .find(|(rect, _)| rect.contains(event.position))
                {
                    let id = *id;
                    self.open_topic(id, ui, true, None);
                }
            }
            MouseKind::Move | MouseKind::Enter => {
                let hover = self
                    .dynamic_hits
                    .iter()
                    .find(|(rect, _)| rect.contains(event.position))
                    .map(|(_, id)| *id);
                if hover != self.hover {
                    self.hover = hover;
                    self.rebuild_dynamic(ui);
                }
            }
            MouseKind::Leave if self.hover.is_some() => {
                self.hover = None;
                self.rebuild_dynamic(ui);
            }
            _ => {}
        }
    }

    fn rebuild_contents(&mut self, ui: &mut Ui<Msg>) {
        let filter = self.contents_filter_index;
        let roots: Vec<&'static content::Topic> = all_topics()
            .filter(|topic| match filter {
                1 => is_workbench(topic.id),
                2 => !is_workbench(topic.id),
                _ => true,
            })
            .filter(|topic| {
                topic
                    .parent
                    .is_none_or(|parent| keep_for_filter(parent, filter))
            })
            .filter(|topic| topic.parent.is_none())
            .collect();
        let tree = self.contents_tree;
        ui[tree].clear();
        for topic in roots {
            let node = add_topic_node(ui, tree, None, topic, filter);
            if let Some(node) = node {
                ui[tree].expand(node);
            }
        }
    }

    fn rebuild_index(&mut self, ui: &mut Ui<Msg>, filter: &str) {
        let needle = filter.trim().to_lowercase();
        let mut rows: Vec<IndexRow> = all_topics()
            .map(|topic| IndexRow {
                label: topic.title.to_owned(),
                id: topic.id,
            })
            .filter(|row| needle.is_empty() || row.label.to_lowercase().contains(&needle))
            .collect();
        rows.sort_by_key(|a| a.label.to_lowercase());
        let labels: Vec<String> = rows.iter().map(|row| row.label.clone()).collect();
        ui[self.index_list].set_items(labels);
        ui[self.index_list].set_selected((!rows.is_empty()).then_some(0));
        self.index_rows = rows;
    }

    fn run_search(&mut self, ui: &mut Ui<Msg>) {
        let query = ui[self.search_edit].text().trim().to_owned();
        if query.is_empty() {
            ui[self.results_list].set_items(Vec::<ListItem>::new());
            self.hits.clear();
            return;
        }
        let words = topic::words(&query);
        let candidates: Vec<&'static content::Topic> =
            if self.search_previous && !self.previous_hits.is_empty() {
                self.previous_hits
                    .iter()
                    .filter_map(|id| find(id))
                    .collect()
            } else {
                all_topics()
                    .filter(|topic| match self.search_filter_index {
                        1 => is_workbench(topic.id),
                        2 => !is_workbench(topic.id),
                        _ => true,
                    })
                    .collect()
            };
        let mut hits = Vec::new();
        for candidate in candidates {
            let mut total = 0;
            let mut matched = true;
            for word in &words {
                let in_title = topic::words(candidate.title)
                    .iter()
                    .filter(|candidate| topic::word_matches(candidate, word, self.search_similar))
                    .count();
                let in_body = if self.search_titles {
                    0
                } else {
                    topic::words(candidate.body)
                        .iter()
                        .filter(|candidate| {
                            topic::word_matches(candidate, word, self.search_similar)
                        })
                        .count()
                };
                if in_title + in_body == 0 {
                    matched = false;
                    break;
                }
                total += in_title * 45 + in_body * 22;
            }
            if matched {
                hits.push(SearchHit {
                    id: candidate.id,
                    rank: (10 + total).min(100) as i32,
                });
            }
        }
        hits.sort_by(|a, b| {
            b.rank
                .cmp(&a.rank)
                .then_with(|| title_of(a.id).cmp(title_of(b.id)))
        });
        let items: Vec<ListItem> = hits
            .iter()
            .map(|hit| {
                ListItem::new(title_of(hit.id))
                    .subitem(location_of(hit.id))
                    .subitem(hit.rank.to_string())
            })
            .collect();
        ui[self.results_list].set_items(items);
        if !hits.is_empty() {
            ui[self.results_list].set_selected(Some(0));
        }
        self.previous_hits = hits.iter().map(|hit| hit.id).collect();
        self.last_query = query;
        self.hits = hits;
        if ui[self.outer]
            .is_panel_closed("help_search_results")
            .unwrap_or(false)
        {
            ui.show_panel(self.results_panel);
        }
        ui.activate_panel(self.results_panel);
    }

    fn open_topic(
        &mut self,
        id: &'static str,
        ui: &mut Ui<Msg>,
        record: bool,
        highlight: Option<String>,
    ) {
        let Some(topic) = find(id) else {
            return;
        };
        let id = topic.id;
        if let Some(index) = self.docs.iter().position(|doc| doc.id == id) {
            let panel = self.docs[index].panel;
            if ui[self.outer].is_panel_closed(id).unwrap_or(false) {
                ui.show_panel(panel);
            }
            if let Some(query) = highlight {
                self.docs[index].highlight = Some(query);
            }
            ui.activate_panel(panel);
            self.render_topic(index, ui);
        } else {
            self.create_topic(id, ui, highlight);
        }
        self.current = Some(id);
        if record {
            self.history.truncate(self.position + 1);
            self.history.push(id);
            self.position = self.history.len() - 1;
        }
    }

    fn create_topic(&mut self, id: &'static str, ui: &mut Ui<Msg>, highlight: Option<String>) {
        let Some(topic) = find(id) else {
            return;
        };
        let index = self.docs.len();
        let (panel, page) = ui.dock_document(
            self.outer,
            DockPanel::new(topic.title).id(topic.id),
            Panel::new().bevel_outer(Bevel::None),
        );
        let scrollbar = ui.add(
            page,
            ScrollBar::vertical()
                .align(Align::Right)
                .range(100, 10)
                .small_change(16)
                .large_change(80)
                .on_change(move |position| Msg::Help(HelpMsg::TopicScroll(index, position))),
        );
        let canvas = ui.add(
            page,
            Canvas::new()
                .align(Align::Client)
                .on_mouse(move |event| Some(Msg::Help(HelpMsg::TopicMouse(index, event))))
                .on_resize(move |size| Msg::Help(HelpMsg::TopicResize(index, size))),
        );
        self.docs.push(TopicDoc {
            id: topic.id,
            panel,
            canvas,
            scrollbar,
            layout: None,
            view: Size::new(620, 420),
            scroll: 0,
            hover: None,
            highlight,
        });
        self.relayout(index, ui);
        self.render_topic(index, ui);
        ui.activate_panel(panel);
    }

    fn walk(&mut self, step: i32, ui: &mut Ui<Msg>) {
        if self.history.is_empty() {
            return;
        }
        let next = (self.position as i32 + step).clamp(0, self.history.len() as i32 - 1);
        if next == self.position as i32 {
            return;
        }
        self.position = next as usize;
        let id = self.history[self.position];
        self.open_topic(id, ui, false, None);
    }

    fn relayout(&mut self, index: usize, ui: &mut Ui<Msg>) {
        let Some(doc) = self.docs.get(index) else {
            return;
        };
        let Some(topic) = find(doc.id) else {
            return;
        };
        let line = ui.text_size("Ag", false).height + 2;
        let width = doc.view.width.max(120);
        let doc = &mut self.docs[index];
        let layout = topic::layout(
            &doc_body(topic),
            width,
            |text, bold| ui.text_size(text, bold).width,
            line,
            line,
        );
        doc.layout = Some(layout);
        let height = doc.layout.as_ref().map_or(1, |layout| layout.height);
        ui[doc.scrollbar].set_range(height.max(1), doc.view.height.max(1));
        doc.scroll = doc.scroll.clamp(0, (height - doc.view.height).max(0));
        ui[doc.scrollbar].set_position(doc.scroll);
    }

    fn render_topic(&mut self, index: usize, ui: &mut Ui<Msg>) {
        let Some(doc) = self.docs.get(index) else {
            return;
        };
        let Some(layout) = doc.layout.as_ref() else {
            return;
        };
        let Some(topic) = find(doc.id) else {
            return;
        };
        let scheme = ui.scheme().clone();
        let line = ui.text_size("Ag", false).height + 2;
        let scroll = doc.scroll;
        let hover = doc.hover;
        let view = doc.view;
        let title = topic.title;
        let highlight = doc.highlight.clone();
        let highlights = highlight
            .as_deref()
            .map(|query| highlight_rects(ui, layout, query, line))
            .unwrap_or_default();
        let canvas = doc.canvas;
        ui[canvas].draw(|d| {
            d.fill_rect(
                Rect::new(0, 0, view.width.max(1), view.height.max(1)),
                scheme.window,
            );
            d.fill_rect(
                Rect::new(0, -scroll, layout.width, topic::HEADING_HEIGHT),
                scheme.info_background,
            );
            d.fill_rect(
                Rect::new(0, topic::HEADING_HEIGHT - 1 - scroll, layout.width, 1),
                scheme.button_shadow,
            );
            d.bold_text(
                Point::new(topic::MARGIN, 8 - scroll),
                title,
                scheme.window_text,
            );
            for rect in &highlights {
                d.fill_rect(rect.translate(Point::new(0, -scroll)), Color::rgb(0xfff080));
            }
            for line_info in &layout.lines {
                let y = line_info.y - scroll;
                if line_info.bullet {
                    d.fill_rect(
                        Rect::new(topic::MARGIN + 4, y + 5, 3, 3),
                        scheme.window_text,
                    );
                }
                for run in &line_info.runs {
                    let color = match run.style {
                        topic::Style::Link(target) if hover == Some(target) => Color::rgb(0x990000),
                        topic::Style::Link(_) => Color::rgb(0x0000cc),
                        topic::Style::Code => Color::rgb(0x000080),
                        _ => scheme.window_text,
                    };
                    match run.style {
                        topic::Style::Bold => {
                            d.bold_text(Point::new(run.x, y), &run.text, color);
                        }
                        topic::Style::Italic => {
                            for (from, to, shift) in [(0, 5, 2), (5, 9, 1), (9, line, 0)] {
                                d.push_clip(Rect::new(
                                    run.x - 1,
                                    y + from,
                                    run.width + 5,
                                    to - from,
                                ));
                                d.text(Point::new(run.x + shift, y), &run.text, color);
                                d.pop_clip();
                            }
                        }
                        topic::Style::Code => {
                            d.fill_rect(
                                Rect::new(run.x - 2, y, run.width + 4, line - 2),
                                Color::rgb(0xf2f2f2),
                            );
                            d.text(Point::new(run.x, y), &run.text, color);
                        }
                        _ => {
                            d.text(Point::new(run.x, y), &run.text, color);
                        }
                    }
                    if matches!(run.style, topic::Style::Link(_)) {
                        let underline = y + line - 4;
                        d.line(
                            Point::new(run.x, underline),
                            Point::new(run.x + run.width, underline),
                            color,
                        );
                    }
                }
            }
            for block in &layout.code {
                let top = block.y - scroll;
                d.fill_rect(
                    Rect::new(
                        topic::MARGIN - 2,
                        top,
                        layout.width - topic::MARGIN * 2 + 4,
                        block.height,
                    ),
                    Color::rgb(0xf2f2f2),
                );
                for (row, text) in block.text.lines().enumerate() {
                    d.text(
                        Point::new(topic::MARGIN + 2, top + 3 + row as i32 * line),
                        text,
                        Color::rgb(0x000080),
                    );
                }
            }
        });
    }

    fn topic_mouse(&mut self, index: usize, event: MouseEvent, ui: &mut Ui<Msg>) {
        let Some(doc) = self.docs.get(index) else {
            return;
        };
        match event.kind {
            MouseKind::Down(MouseButton::Left) => {
                let point = Point::new(event.position.x, event.position.y + doc.scroll);
                let target = doc
                    .layout
                    .as_ref()
                    .and_then(|layout| layout.links.iter().find(|link| link.rect.contains(point)))
                    .map(|link| link.target);
                if let Some(target) = target {
                    self.open_topic(target, ui, true, None);
                }
            }
            MouseKind::Move | MouseKind::Enter => {
                let point = Point::new(event.position.x, event.position.y + doc.scroll);
                let hover = doc.layout.as_ref().and_then(|layout| {
                    layout
                        .links
                        .iter()
                        .find(|link| link.rect.contains(point))
                        .map(|link| link.target)
                });
                if hover != doc.hover {
                    self.docs[index].hover = hover;
                    self.render_topic(index, ui);
                }
            }
            MouseKind::Leave => {
                if doc.hover.is_some() {
                    self.docs[index].hover = None;
                    self.render_topic(index, ui);
                }
            }
            MouseKind::Wheel(lines) => {
                let line = ui.text_size("Ag", false).height + 2;
                let height = doc.layout.as_ref().map_or(1, |layout| layout.height);
                let max = (height - doc.view.height).max(0);
                let scroll = (doc.scroll - lines * line * 3).clamp(0, max);
                self.docs[index].scroll = scroll;
                ui[self.docs[index].scrollbar].set_position(scroll);
                self.render_topic(index, ui);
            }
            _ => {}
        }
    }

    fn topic_resized(&mut self, index: usize, size: Size, ui: &mut Ui<Msg>) {
        if let Some(doc) = self.docs.get_mut(index) {
            doc.view = size;
        }
        self.relayout(index, ui);
        self.render_topic(index, ui);
    }

    fn topic_scrolled(&mut self, index: usize, position: i32, ui: &mut Ui<Msg>) {
        if let Some(doc) = self.docs.get_mut(index) {
            doc.scroll = position.max(0);
            doc.hover = None;
        }
        self.render_topic(index, ui);
    }
}

/// The word under the caret, with a trailing generated suffix removed (`Form1` → `Form`).
pub fn word_at(text: &str, caret: usize) -> String {
    let caret = caret.min(text.len());
    let bytes = text.as_bytes();
    let is_word = |byte: u8| byte.is_ascii_alphanumeric() || byte == b'_' || byte == b'.';
    let mut start = caret;
    while start > 0 && is_word(bytes[start - 1]) {
        start -= 1;
    }
    let mut end = caret;
    while end < bytes.len() && is_word(bytes[end]) {
        end += 1;
    }
    let word = text[start..end].trim_matches('.');
    let word = word.rsplit('.').next().unwrap_or(word);
    word.trim_end_matches(|c: char| c.is_ascii_digit())
        .to_owned()
}

fn word_groups(word: &str) -> &'static [Group] {
    match word.to_lowercase().as_str() {
        "form" => FORM_GROUPS,
        "button" => BUTTON_GROUPS,
        "label" | "textbox" | "checkbox" | "timer" | "mainmenu" => CONTROL_GROUPS,
        "class" | "public" | "private" | "protected" | "void" | "string" | "int" | "namespace"
        | "using" | "new" | "event" | "override" => CODE_GROUPS,
        "solution" => SOLUTION_GROUPS,
        "task" => TASK_GROUPS,
        "build" => OUTPUT_GROUPS,
        "help" => HOME_GROUPS,
        _ => HOME_GROUPS,
    }
}

fn window_groups(window: &str) -> &'static [Group] {
    match window {
        "solution" => SOLUTION_GROUPS,
        "class" => CLASS_GROUPS,
        "task" => TASK_GROUPS,
        "output" => OUTPUT_GROUPS,
        "properties" => PROPERTIES_GROUPS,
        "start" => START_GROUPS,
        "code" => CODE_GROUPS,
        _ => HOME_GROUPS,
    }
}

fn draw_book(d: &mut Drawing, at: Point, color: Color) {
    let (x, y) = (at.x, at.y);
    d.fill_rect(Rect::new(x, y + 1, 5, 7), color);
    d.fill_rect(Rect::new(x + 6, y + 1, 5, 7), color);
    d.fill_rect(Rect::new(x, y + 1, 1, 8), color);
    d.fill_rect(Rect::new(x + 10, y + 1, 1, 8), color);
    d.fill_rect(Rect::new(x + 5, y, 1, 10), color);
    d.fill_rect(Rect::new(x + 2, y + 3, 2, 1), Color::rgb(0xff_ff_ff));
    d.fill_rect(Rect::new(x + 7, y + 3, 2, 1), Color::rgb(0xff_ff_ff));
}

fn all_topics() -> impl Iterator<Item = &'static content::Topic> {
    WORKBENCH_TOPICS.iter().chain(content::TOPICS.iter())
}

fn find(id: &str) -> Option<&'static content::Topic> {
    all_topics().find(|topic| topic.id == id)
}

fn title_of(id: &str) -> &'static str {
    find(id).map_or("", |topic| topic.title)
}

fn location_of(id: &str) -> &'static str {
    if is_workbench(id) {
        "Bevel Workbench"
    } else {
        "Bevel library"
    }
}

fn is_workbench(id: &str) -> bool {
    WORKBENCH_TOPICS.iter().any(|topic| topic.id == id)
}

fn keep_for_filter(id: &str, filter: usize) -> bool {
    match filter {
        1 => is_workbench(id),
        2 => !is_workbench(id),
        _ => true,
    }
}

fn resolve(id: &str) -> &'static str {
    find(id).map_or("workbench-home", |topic| topic.id)
}

fn doc_body(topic: &'static content::Topic) -> topic::Doc {
    topic::parse_with(topic.body, resolve)
}

fn add_topic_node(
    ui: &mut Ui<Msg>,
    tree: Handle<TreeView<Msg>>,
    parent: Option<NodeId>,
    topic: &'static content::Topic,
    filter: usize,
) -> Option<NodeId> {
    let children: Vec<&'static content::Topic> = all_topics()
        .filter(|candidate| candidate.parent == Some(topic.id))
        .filter(|candidate| keep_for_filter(candidate.id, filter))
        .collect();
    let image = if children.is_empty() {
        icon::NEW_FILE
    } else {
        icon::FOLDER
    };
    let node = TreeNode::new(topic.title).key(topic.id).image(image);
    let node = match parent {
        Some(parent) => ui[tree].add_child(parent, node),
        None => Some(ui[tree].add_root(node)),
    };
    if let Some(node) = node {
        for child in children {
            add_topic_node(ui, tree, Some(node), child, filter);
        }
        ui[tree].set_selected_image(node, Some(image));
    }
    node
}

fn highlight_rects(
    ui: &Ui<Msg>,
    layout: &topic::Layout,
    query: &str,
    line_height: i32,
) -> Vec<Rect> {
    let words = topic::words(query);
    if words.is_empty() {
        return Vec::new();
    }
    let mut rects = Vec::new();
    for line in &layout.lines {
        for run in &line.runs {
            let mut last = 0;
            for (from, to) in topic::word_ranges(&run.text) {
                let word = run.text[from..to].to_lowercase();
                if !words
                    .iter()
                    .any(|query| topic::word_matches(&word, query, false))
                {
                    continue;
                }
                let prefix = &run.text[last..from];
                let x = run.x + ui.text_size(prefix, false).width;
                let width = ui.text_size(&run.text[from..to], false).width.max(1);
                rects.push(Rect::new(x, line.y, width, line_height - 1));
                last = to;
            }
        }
    }
    rects
}
