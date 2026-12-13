# Bevel Studio

A 2002-era IDE shell built from bevel's existing widgets: the menu bar, toolbar, component
palette, Object Inspector, form designer, code editor, project tree, message pane and status
bar of a classic C++ development tool, under the original name **Bevel Studio**. No product
names, logos, icons or splash art are used; every glyph is an original 16×16 drawing in
`src/glyphs.rs`.

```sh
cargo run -p ide
```

Classic is the default theme. **View → Theme** switches the whole window between Classic, XP
and Vista, using the same font strikes as the gallery. Classic returns pixel for pixel, as
the harness test checks.

## What is real and what is a stand-in

The toolbar, menus, palette, Object Inspector, project tree, message list, status bar,
splitters and the two code pages are real bevel widgets. Only the form designer and the
inspector's value cell are [`Canvas`] drawings:

- **Form1**: a dotted design grid with a Button, Edit, Label and CheckBox. Clicking a control
  selects it (eight resize handles); clicking the form background selects the form. The
  Object Inspector's component box follows, and its Properties page lists Name, Caption,
  Left, Top, Width, Height, Visible and Enabled. The selected value cell is painted as a
  read-only edit field; pick a property, edit the value in the edit under the list, and the
  designer repaints.
- **Unit1.cpp / Unit1.h**: live [`Memo`] widgets with the sample source and a line-number
  gutter that follows their scroll position through the Memo's user-action `on_scroll`
  message. They edit, select, scroll and undo like a Win32 multiline edit; syntax colouring
  and find/replace are still missing, and the UI face stands in for a monospace strike.

`GAPS.md` lists everything the real tools do that this demo cannot, with an API suggestion
for each: docking, tool-window captions, a property grid with inline editors, a real code
editor, toolbar customization, palette scrolling, designer drag/resize, and so on.

## Theme fonts

bevel is MIT and ships no font data. This example enables `theme-xp` and `theme-vista` and
loads `bevel-xp-sans.bvf`, `bevel-ui-sans.bvf`, `bevel-vista-sans.bvf` and
`bevel-caption-sans.bvf` from `assets/fonts/`. Native builds search `$BEVEL_FONTS`, the current directory's
`assets/fonts/`, the workspace's `assets/fonts/`, and the executable's `assets/fonts/` or
`fonts/`; a missing family falls back to MS Sans Serif and is logged. The browser build embeds
the same strikes with `include_bytes!`.

**Distribution:** shipping the app means shipping the strikes' licenses: Apache-2.0 for the XP
and Vista UI faces and OFL-1.1 for the Vista menu/caption faces. See
`assets/fonts/README.md`.

## Tests

`cargo test -p ide` drives the app through the harness:

- `ide`, `ide_xp` and `ide_vista` snapshots, and a check that switching back to Classic is
  pixel-identical to the first frame;
- clicking Button1 in the designer selects it, fills the component box and shows its
  properties and caption;
- editing the Caption value in the Object Inspector updates the component and the list;
- the project tree switches the code pages and selects the form;
- the line-number gutter follows a scroll to the end of the code (`ide_scrolled`);
- the View menu's Theme submenu switches to XP (asserted through the status bar);
- hiding the palette reflows the designer and showing it restores the layout.

`cargo xtask web-test` runs `tests/web/ide.spec.ts` in Chromium: the first frame, selecting
Button1, and the menu-driven XP switch.
