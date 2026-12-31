# Docking and MDI

bevel has two ways to partition a form: a `DockHost` with dockable tool windows and document
tabs (the Visual Studio 2002 shell), and an `MdiHost` with classic multiple-document child
windows (the SysEdit/Word 97 model). Both are ordinary widgets.

<img src="images/docking.png" width="768" alt="A Workbench window with a Library tree on the left, a Field Guide.txt document tab marked dirty in the center, and an Inspector property grid on the right.">

```rust
{{#include ../samples/src/bin/docking.rs}}
```

## A docking host

Add a `DockHost` that fills the form, then add panes with `Ui::dock_tool` (a tool window with
a small caption, pinnable and closable) or `Ui::dock_document` (a tab in the central group).
Each call returns the panel handle and the content widget's handle.

- Tool panes live in four zones: `DockSide::Left`, `Right`, `Top` and `Bottom`; documents
  live in the central tabbed group.
- The content widget is automatically aligned `Client` inside the panel. To build a panel
  with several children, pass a `Panel::new().bevel_outer(Bevel::None)` as the content and
  add the children to the returned content handle.
- `DockPanel::new(title)` has `.id("stable-id")`, `.closable(bool)`, `.pinnable(bool)`,
  `.document(bool)`, `.preview(bool)`, `.tab_pinned(bool)`, `.dirty(bool)`,
  `.with_hint(text)` and `.badge(DockBadge)`.
- `DockHost` builders: `.sizes(DockSizes { .. })`, `.with_dirty_marker(DirtyMarker::Star)`,
  `.tab_close_buttons(bool)`, `.middle_click_closes(bool)`, `.active_files_menu(bool)` and the
  callbacks `.on_close`, `.on_close_requested`, `.on_activate`, `.on_state_changed`,
  `.on_layout_changed`/`.on_layout_changed_with`, `.on_document_order_changed`,
  `.on_tab_double_click` and `.on_tab_pin_clicked`.

The host paints a 2 px raised frame around pinned groups, a 2 px sunken client edge around
the document area and a small splitter gap between groups. The user drags captions and tabs
to re-dock, float, auto-hide or close panes, and drags splitters between groups. Pinning a
tool pane collapses it to an edge tab; hovering the tab opens a flyout after a short delay.

### Arrow and close messages

- `on_close(|id| ...)` receives the panel's stable string id. The panel is already hidden
  before the message arrives, as with `Ui::close_panel`. Do not call `close_panel` again in
  the handler.
- `on_close_requested(|id| ...)` replaces the automatic close: the panel stays open until the
  app calls `Ui::remove_panel(panel)`. Use it for a Save changes? prompt.
- `on_activate(|id| ...)` fires when a pane or document becomes active; layout is already
  applied so the handler can focus a control inside it.
- `on_state_changed(|id, state| ...)` passes `DockPanelState::{Docked, Floating,
  AutoHidden}`.
- `on_layout_changed` fires for user moves, splits, closes and pins, not for programmatic
  setters. Save the layout there and when the app exits.
- `on_document_order_changed` passes `&[&str]`; copy the strings before returning.

### Programmatic panel operations

`Ui::set_panel_caption`, `set_dirty`, `set_panel_hint`, `set_panel_badge`,
`set_panel_preview`, `set_panel_tab_pinned`, `activate_panel`, `close_panel`, `show_panel`,
`hide_panel`, `unhide_panel`, `remove_panel`, `set_panel_auto_hidden`, `dock_to`,
`dock_new_group`, `float`, `redock` and `split_document_area` are all silent.

`close_panel` hides a panel and keeps its widgets, so `show_panel` restores the same state.
`remove_panel` destroys the panel and its content subtree: its handles become stale, its
popups close and it leaves the saved layout. `hide_panel` is a temporary hide that keeps
layout state without closing the pane.

Queries include `panel_side`, `panel_state`, `is_panel_closed`, `is_panel_hidden`,
`is_panel_active`, `active_panel_id`, `active_document_id`, `document_order`,
`is_panel_dirty`, `tab_rect`, `close_rect`, `pin_rect`, `tab_pin_rect`, `auto_hide_rect` and
`floating_rect`.

### Document groups and pinned tabs

A `DockHost` supports two side-by-side document groups. `Ui::split_document_area(host)`
moves the active document into a new right-hand group; `Ui::unsplit_document_area(host)`
merges it back; `Ui::move_document_to_other_group(panel)` moves one tab across. Dragging a
tab into the other group does the same. Each group has its own tab strip and active tab.
`active_document_id` is the focused group's active tab; `active_document_id_in_group`,
`document_group_of`, `document_group_order`, `is_document_area_split` and
`document_splitter_rect` describe the split.

`DockPanel::tab_pinned(true)` pins a document tab: pinned tabs sort to the left, show a pin
marker, keep their relative order while dragging and can never be previews (pinning a preview
promotes it). `DockPanel::preview(true)` gives the italic preview tab look; double-clicking a
tab title promotes it (`on_tab_double_click`).

### Saving and restoring the layout

`DockLayout` is serializable as RON:

```rust
{{#include ../samples/src/bin/snippets.rs:dock-layout}}
```

`DockLayout::load` returns `Result<DockLayout, bevel::Error>`. `Ui::apply_dock_layout`
returns whether anything changed. Apply a saved layout after the panels are created; saved
entries for panels created lazily are remembered and applied when the panel is inserted.

### Docking traps

- `DockPanel::set_caption` or `Ui::set_panel_caption` updates the caption everywhere:
  tool caption, tabs, auto-hide strip and floating window. Changing only the panel widget
  with other title APIs is not enough.
- `Ui::remove_panel` makes handles inside the panel stale. Remove any app-side map entries
  for those handles too.
- Do not keep the `id` string only in the closure; keep an id → panel-handle map if the app
  needs to activate, retitle or reopen a document later.
- On Wayland, compositors do not report window positions, so floating panes open where the
  compositor decides and positions are not restored. Re-dock by dragging a pane tab inside
  the client or double-clicking the floating title bar.

## MDI

`MdiHost` is the Win32 `MDICLIENT`: a sunken client area holding framed child windows that
can be cascaded, tiled, minimized to icon bars and maximized into the form's menu bar.

```rust
{{#include ../samples/src/bin/snippets.rs:mdi}}
```

`Ui::mdi_add` returns the `Handle<MdiChild>` frame and its content widget (aligned
`Client`). The stable `MdiWindowId` is reported by `Ui::mdi_windows(host)` and the host's
`on_activate`/`on_close` messages. Use it with `Ui::mdi_activate`, `mdi_close`,
`mdi_set_caption`, `mdi_set_window_state` and the host's `cascade`, `tile_horizontal` and
`tile_vertical` methods. `MdiChild::new(caption).with_icon(image)` sets the caption icon.

Next: [own drawing](custom-drawing.md).
