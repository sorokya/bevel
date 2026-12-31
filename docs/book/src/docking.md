# Docking and MDI

bevel has two ways to partition a form: a `DockHost` with dockable tool windows and document
tabs (the Visual Studio 2002 shell) and an `MdiHost` with classic multiple-document child
windows (the SysEdit/Word 97 model). Both are ordinary widgets added to a form.

## A docking shell

Add a `DockHost` that fills the form, then add panels with `Ui::dock_tool` (a tool window
with a small caption, pinnable and closable) or `Ui::dock_document` (a document tab in the
center group, no tool caption). Each call returns the panel handle and the content handle.

```rust,ignore
let mut form = ui.form().caption("Workbench").size(1024, 700);
let dock = form.add(
    DockHost::new()
        .align(Align::Client)
        .with_dirty_marker(DirtyMarker::Star)
        .on_close(|id| Msg::ClosePanel(id.to_owned()))
        .on_layout_changed(Msg::LayoutChanged),
);

let (project_panel, project_tree) = form.ui().dock_tool(
    dock,
    DockPanel::new("Project Manager").id("project"),
    DockSide::Right,
    TreeView::new(),
);
let (inspector_panel, inspector) = form.ui().dock_tool(
    dock,
    DockPanel::new("Object Inspector").id("inspector"),
    DockSide::Right,
    PropertyGrid::new(),
);
ui.dock_new_group(inspector_panel, DockSide::Right); // a second group below the first

let (doc_panel, editor) = form.ui().dock_document(
    dock,
    DockPanel::new("Unit1.cpp").id("unit1").dirty(true),
    Memo::new("// ..."),
);
```

The tool panes live in four zones (`DockSide::Left`, `Right`, `Top`, `Bottom`); documents
live in the central tabbed group. Each pinned tool pane carries a 2 px classic raised frame
around its whole rectangle (including its caption), the central document client area sits in
a 2 px sunken client edge, and a 3–4 px plain button-face splitter gap separates panes and the
document area. Auto-hide flyouts use the same raised frame while shown. The user can drag
captions and tabs to re-dock, float, auto-hide and close panes, and drag the splitters between
groups. `DockPanel` options are
`id`, `closable`, `pinnable`, `document`, `dirty`, `preview` and `tab_pinned`; a panel's
title and state can be changed later with `Ui::set_panel_caption`, `Ui::set_dirty`,
`Ui::set_panel_preview`, `Ui::set_panel_tab_pinned`, `Ui::close_panel`, `Ui::show_panel` and
`Ui::activate_panel`. Changing the title with either `Ui::set_panel_caption` or
`DockPanel::set_caption` updates the docked tool caption, bottom tabs, document tab (keeping
the dirty marker), auto-hide tab and floating window caption.

`Ui::close_panel` hides a panel so `Ui::show_panel` can restore the same widgets.
`Ui::remove_panel` destroys the panel and its content subtree instead: its handles become
stale, its popups close and it leaves the host's groups, documents and saved layout.

Results of user actions arrive as messages:

- `on_close(|id| ...)` where `id` is the panel's stable string id. The panel is hidden before
  the message arrives, as with `Ui::close_panel`.
- `on_close_requested(|id| ...)` replaces that automatic close: the panel stays open until the
  app calls `Ui::remove_panel(panel)` (or ignores the message to refuse the close). Use it for
  a "Save changes?" prompt before destroying a document:

```rust,ignore
let dock = form.add(
    DockHost::new()
        .on_close_requested(|id| Msg::CloseRequested(id.to_owned()))
        .on_layout_changed(Msg::LayoutChanged),
);
// In update:
Msg::CloseRequested(id) => {
    if let Some(&panel) = self.docs.get(&id) {
        if self.is_dirty(id) {
            self.confirm_close(ui, id, panel);
        } else {
            ui.remove_panel(panel);
        }
    }
}
```

- `on_activate(|id| ...)` when a pane or document is activated. The newly active panel is
  already visible (its layout has been applied), so the handler can call `Ui::focus` on a
  widget inside it synchronously, for example focusing a document's editor after Ctrl+Tab or
  a tab click.
- `on_state_changed(|id, state| ...)` with `DockPanelState::Docked`, `Floating` or
  `AutoHidden`.
- `on_layout_changed(Msg::...)` (or `on_layout_changed_with(|| ...)` for a computed message) after a drop, splitter drag, close or pin, for persistence.
- `on_document_order_changed(|ids| ...)` after the user reorders document tabs.

Programmatic moves are silent: `Ui::dock_to`, `Ui::dock_new_group`, `Ui::float`,
`Ui::redock`, `Ui::close_panel`, `Ui::remove_panel`, `Ui::show_panel`, `Ui::activate_panel`
and `Ui::set_panel_caption`.

### Document groups and pinned tabs

A `DockHost` shows side-by-side document groups: `Ui::split_document_area(host)` moves the
active document into a new right-hand group, `Ui::unsplit_document_area(host)` merges it
back, and `Ui::move_document_to_other_group(panel)` moves one tab across (dragging a tab
from one strip into the other group does the same). Each group has its own tab strip and
active tab; `active_document_id` is the focused group's active tab, while
`active_document_id_in_group`, `document_group_of`, `document_group_order`,
`is_document_area_split` and `document_splitter_rect` describe the split. Closing the last
tab of a group collapses the split. `DockPanel::tab_pinned(true)` (or
`Ui::set_panel_tab_pinned(panel, true)`) pins a document tab: pinned tabs sort to the left of
their group, show a pin marker, keep their relative order while dragging, and can never be
previews (pinning a preview promotes it). The split, group membership, active tabs and
pinned flags round-trip through `DockLayout` and `DockPanelLayout::pinned` (with
`DockGroupLayout` entries for `DockSide::Center` carrying the group weights).

## Auto-hide flyouts

Pinning a tool panel collapses it to an edge tab. Hovering the tab opens a flyout over the
client area after a short delay. The flyout stays open while the pointer is anywhere over
it — over its caption, child widgets, scrollbars, or a popup or menu opened from it — and
while keyboard focus is inside it. Leaving both the flyout and its edge tab starts the
300 ms hide delay; returning cancels it. A click outside the flyout (and its attached
popups), Esc, keyboard focus moving outside it, or the window losing focus closes it
without waiting for the delay.

## Saving and restoring the layout

`Ui::dock_layout` returns a `DockLayout`; `save`/`load` turn it into RON text. Apply it with
`Ui::apply_dock_layout`, or reset to the arrangement at the host's first layout with
`Ui::reset_dock_layout`.

```rust,ignore
if let Some(text) = ui.save_dock_layout(dock) {
    std::fs::write("layout.ron", text).ok();
}
// On startup:
if let Ok(text) = std::fs::read_to_string("layout.ron") {
    if let Ok(layout) = DockLayout::load(&text) {
        ui.apply_dock_layout(dock, &layout);
    }
}
```

`DockLayout` is `Serialize`/`Deserialize` (RON), so the app can store it in its own settings
instead of using the string helpers.

## MDI

`MdiHost` is the Win32 `MDICLIENT`: a sunken client area holding framed child windows that
can be cascaded, tiled, minimized to icon bars and maximized into the form's menu bar.

```rust,ignore
let mdi = form.add(MdiHost::new().on_activate(Msg::Activate).on_close(Msg::CloseDocument));
let (child, editor) = ui.mdi_add(
    mdi,
    MdiChild::new("Untitled"),
    Memo::new("").scroll_bars(ScrollBars::Both),
);
ui.mdi_set_caption(mdi, child, "Notes.txt");
```

`Ui::mdi_add` returns the `MdiChild` frame and its content widget (aligned `Client`).
`MdiWindowId` is the stable id used by `Ui::mdi_activate`, `Ui::mdi_close`,
`Ui::mdi_set_window_state`, `Ui::mdi_set_caption` and `Ui::mdi_windows`; `MdiHost::cascade`,
`tile_horizontal` and `tile_vertical` arrange the children.

Next: [custom drawing](custom-drawing.md).
