# Gaps in Bevel Spy

The example exercises the widgets it was written for. These are the places where it
deliberately stops, or where bevel's current API shaped the demo.

## The inspected desktop

- **The desktop is a fixed model.** `src/model.rs` is a table of four processes, five threads
  and forty-odd windows. Nothing enumerates the real OS, and there is no refresh or attach to
  a live process. The handles, class names, captions and rectangles are invented.
- **Child windows are screen-coordinate rectangles.** The model stores `GetWindowRect`-style
  screen rectangles rather than parent-relative client rectangles, so the preview can draw
  every frame in one space. A real inspector would ask each window and account for the
  parent chain.
- **The finder previews only top-level frames.** The inline desktop draws the Lumen Editor,
  Shell Window and Figure Calculator frames; their child buttons and edits are in the trees
  and the Windows property page but are not drawn or hit-tested in the preview.
- **There is no cross-process hooking.** A real message tool would inject or use the OS
  message queue. The generator is a local xorshift that picks an enabled message group and a
  window; nothing is observed from a real thread.

## The frame

- **MDI children are ordinary bevel panels.** bevel has no native MDI client, so each child is
  a `Panel` with a Canvas caption bar (gradient, title, minimize/maximize/close marks) and a
  tree or memo inside. Caption buttons close or maximize; dragging a caption does not move the
  window, and activation does not raise a cascaded child above a later one because the widget
  tree has no z-order operation. Cascade therefore overlaps in creation order. A maximized
  child fills the workspace but keeps its own caption bar: its caption buttons cannot merge
  into the frame's menu bar the way a real MDI frame's do.
- **Arrange Icons is disabled in practice.** It reports that the demo has no minimized child
  icons; there is no icon strip along the workspace bottom.
- **The Window menu's child list is static.** It always names the four views; it does not
  renumber, add check marks for the active child or gray unavailable views. The menu is built
  once because a menu's items are not rebuilt from `update`.
- **The status bar is fixed-height.** The right panel shows the window count and the selected
  handle; there is no size grip action beyond the theme's standard drawing.

## The dialogs

- **The finder is modal.** The real tool's Find Window is modeless and stays over the app
  while windows are inspected. Hide Spy toggles a status message only; it does not hide the
  main window, which would need a second form's visibility to be app-controlled.
- **The preview is a schematic.** Windows are scaled rectangles with a caption band, not a
  live thumbnail. The highlight is a two-pixel frame around the hovered frame.
- **Properties are read-only.** The property pages show current values; editing a caption or a
  style flag and writing it back would need an OS window under the model. Synchronize re-reads
  the model and is the only mutation.
- **One process filter exists, but the Windows page's list is selection-based.** "All windows"
  and "selected process" are the two modes; there is no per-window include list.
- **Message groups are the demo's eight.** They cover the common groups but are not the full
  Win32 message range, and a message is logged only from the generator's small table.
- **Line numbers are the memo gutter.** The Output option toggles `Memo::line_numbers`; the
  log text itself does not embed a second number column, and the `<00012>` sequence is the
  message count, not a line number.
