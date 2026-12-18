# Appearance parity matrix

This is the single source of truth for how close bevel's drawing is to the real operating
systems, widget by widget and state by state. It answers one question: **what has actually been
measured, what is derived, and what is still missing?**

The document is a record, not a gate. Art is drawn from original primitives (DESIGN.md §7.4),
so a *measured* cell means the geometry and colours were read from a lossless capture and the
part was rebuilt from those numbers; it never means pixels were copied. A *derived* cell is a
plausible construction from a measured neighbour, the scheme palette or another theme, with the
basis named. A *missing* cell is a state bevel does not draw distinctly today. Do not promote a
cell to *measured* without a capture file to point at.

## Legend and sources

Columns are the three shipped looks at 1× and at 2×:

- **Classic** — bevel's code-drawn Win32/VCL classic look, with the **Windows Standard** and
  **Windows Classic** schemes.
- **XP** — Luna Blue by default. Olive Green and Silver are noted where they differ; the three
  schemes share geometry, and M4 records their measured colour deltas.
- **Vista** — Windows Vista Basic (Aero Basic) for the XPDM QXL driver. It is the only Vista
  scheme bevel ships.
- **2×** — whole-number `ui_scale = 2` (DESIGN.md §8). There is no 2× OS capture: this column
  records whether the 1× look survives nearest-neighbour scaling, and which test covers it.

Cell notation:

| Cell | Meaning |
| --- | --- |
| `measured (xp/04)` | geometry/colour read from `target/reference/vm/xp/04-*`; the full name is in the capture list below |
| `measured (xp-classic/04)` | read from the Windows Classic scheme capture set |
| `measured (Win98; M2)` | read from an archived Windows 98/2000 screenshot recorded in M2/M3 (Classic has no VM captures of its own) |
| `derived (atlas; M4)` | constructed from measured neighbours or the scheme palette; M4 names it "Derived, not seen" |
| `derived (2× sheet)` | the 1× art is drawn through the 2× path, covered by a committed 2× snapshot |
| `missing` | no distinct drawing or no coverage; a gap |
| `n/a` | the state does not exist for that widget/theme |

Capture numbers are the untracked lossless QEMU sets. `target/reference/vm/INDEX.md` is the
index described in [testing.md](testing.md) §5; it is not committed and was not present in this
worktree, so the capture names below are the ones the repository's tests and milestone notes
actually record. The file suffix is `.png` and the guest resolution is 800×600 at 96 DPI unless
noted.

### Capture list used here

**XP SP3, Luna Blue** (`target/reference/vm/xp/`): `01-notepad`, `02-notepad-file-menu`,
`03-notepad-format-menu`, `04-mouse-buttons`, `05-mouse-buttons-hover-apply`,
`06-mouse-pointer-options`, `08-display-appearance`,
`11-notepad-file-menu-olive`, `12-notepad-format-menu-olive`, `13-mouse-buttons-olive`,
`14-mouse-buttons-hover-apply-olive`, `15-mouse-pointer-options-olive`, `17-notepad-file-menu-silver`,
`18-notepad-format-menu-silver`, `19-mouse-buttons-silver`,
`20-mouse-buttons-hover-apply-silver`, `21-mouse-pointer-options-silver`, `22-explorer`,
`23-message-box`, `24-date-and-time`, `25-run-dialog`, `26-wordpad`,
`30-notepad-edit-menu`, `31-regedit-tree` (Classic-scheme set), `32-wordpad-toolbar`,
`33-notepad-windows-classic-scheme`, `34-notepad-file-menu-windows-classic-scheme`,
`35-mouse-buttons-windows-classic-scheme`, `40-notepad-active`, `41-notepad-open-scheme`,
`42-notepad-active` (frame reference), `44-notepad-maximized`, `45-notepad-close-hot`,
`46-notepad-close-pressed`, `47-wordpad-tooltip-new`, `50-notepad-find`,
`51-notepad-replace`, `53-notepad-open`, `60`–`62` Classic-scheme Find/Replace/Open.

**XP SP3, Windows Classic style** (`target/reference/vm/xp-classic/`): `01`–`08`, `23`–`25`,
`30`–`35`, `47`; 01–32 use the Windows Standard scheme (face `d4d0c8`), 33–35 Windows Classic
(`c0c0c0`).

**Vista SP2 Basic** (`target/reference/vm/vista/`): `01-notepad`, `02-notepad-file-menu`,
`03-notepad-format-menu`, `04-mouse-buttons`, `05-mouse-buttons-ok-hover`,
`06-mouse-pointer-options`, `09-window-color-appearance`,
`10-explorer-computer`, `11-message-box`, `12-date-and-time`, `13-date-time-time-field`,
`14-run-dialog`, `15-wordpad`, `17-menu-bar-hot`, `18-menu-popup`, `19-menu-popup-hot`,
`40-notepad-active`, `41-notepad-close-normal`, `42-notepad-close-pressed`,
`43`–`46` caption-button hot/pressed, `47-notepad-maximized`,
`48-notepad-maximized-inactive`, `49-wordpad-tooltip-new`, `50-combo-normal`,
`51-combo-hot`, `52-combo-open`, `53`–`55` scroll bars, `60-notepad-open-new-file-dialog`.

**Parity round 2 (2026-12-14):** `xp/63`–`xp/71` (Explorer tree hover/selection, Details selection/hover/multi, header hot/pressed/sorted) and `vista/61`–`vista/69` (Computer navigation tree, Details selection/hot/unfocused, header hot/pressed/sorted).

**Parity round 5 (2026-12-15):** `xp/85`–`xp/89` (Luna Blue radio normal/hot/pressed, checked/unchecked), `xp/90`–`xp/95` (Olive Green inactive Notepad frame and radios), `xp/96`–`xp/101` (Silver inactive Notepad frame and radios), `xp/102` (Luna Blue inactive Notepad frame), and `vista/81`–`vista/85` (Vista Basic radio normal/hot/pressed, checked/unchecked).

**Classic measurements** (`docs/milestones/M2.md`, `M3.md`, `M4-measurements.md`): the
archived Windows 98/2000 screenshots and GUIdebook crops recorded there. They are not VM
captures; the cells say `Win98; M2` or `Win98/2000; M3`.

### Harnesses, tests and snapshots used as evidence

- `xp_fidelity` / `vista_fidelity` (`crates/bevel/src/paint.rs`) render real windows and the
  part sheet and print per-region error against `xp-notepad.png`, `xp-display-themes.png`,
  `xp-cpl-mouse.png`, `xp-font-selector.png` and the Vista equivalents. Their region names are
  the source of many `measured` cells.
- `tests/lookalike.rs` recreates the captured windows at their measured rectangles and writes
  side-by-side crops; every `compare_vm`/`compare_vm_as` case is a measured whole-window
  comparison.
- `tests/datetime.rs` has `calendar_xp_at_capture_size` and `calendar_vista_at_capture_size`.
- `tests/themes.rs` has the 2× sheets: `xp_controls_2x`, `xp_frames_2x`, `xp_widgets_2x`,
  `vista_controls_2x`, `vista_frames_2x`, `vista_widgets_2x`, plus the state snapshots named
  in the cells.
- `tests/hidpi.rs` proves Classic 2× is the exact nearest doubling of the 1× render.
- `tests/part_coverage.rs` proves every requested XP/Vista part exists; it says nothing about
  appearance, so it is not used as a measured source here.

## Coverage summary

| Area | Classic | XP | Vista | Worst open gap |
| --- | --- | --- | --- | --- |
| Window frame/caption | measured | measured (all schemes) | measured | tool-window captions derived |
| Menus | measured | measured | measured | disabled/check/radio marks derived |
| Push buttons | measured | mostly measured | mostly measured | XP hot/pressed, Vista disabled |
| Check/radio | measured | all radio states measured (xp/85–89, 91–95, 97–101) | all radio states measured (vista/81–85) | disabled radio/checkbox art derived |
| Edit/Memo | measured | measured | measured | disabled/read-only art partly derived |
| Combo | measured | measured (all schemes) | measured | list popup is composed, not measured |
| Scroll bars | measured | normal measured, hot/pressed derived | normal measured, thumb missing | hot/pressed/disabled thumb and arrows |
| Tabs/pages | measured | measured (selected/normal) | measured (M6; the earlier JPEG estimate is superseded) | XP/Vista hot, pressed and disabled tabs |
| Lists/Tree/Header | measured (Win98 + xp-classic/31) | measured (trees, lists, headers: xp/63–71) | measured (trees, lists, headers: vista/61–69) | large-icon/compact view hot states |
| Toolbar/status | measured | measured | measured | hot/pressed/checked toolbar buttons |
| Progress/trackbar | measured/derived | trackbar measured, progress derived | segmented measured, standard derived | progress states |
| Dock/MDI | code-drawn (Classic) | derived | derived | floating/tool-window chrome |
| Grid/property grid | measured (VCL) | measured (VS2002) | measured (VS2002) | in-cell editor chrome |
| Calendar/date picker | measured | measured | measured | hot/adjacent-month states |
| Dialogs | measured (Classic VM set) | measured | measured | Vista common dialogs stay XP layout (decision) |
| Design surface | derived | derived | derived | 2002 capture is a screenshot, not a VM set |

## Window chrome

Parts: `Window.Frame.{Resizable,Fixed}`, `Window.Caption{,.Fixed,Maximized}.{Active,Inactive}`,
`Window.SmallCaption`, `Window.{Minimize,Maximize,Restore,Close,Help}Button.*`,
`Window.SmallCloseButton.*`, `Window.SizeGrip`, `Window.CloseButtonSingle.*` (Vista).

| Widget / state | Classic 1× | Classic 2× | XP 1× | XP 2× | Vista 1× | Vista 2× |
| --- | --- | --- | --- | --- | --- | --- |
| Resizable frame, active/inactive | measured (xp-classic/01) | derived (hidpi doubling) | measured (xp/10, xp/16, xp/42 active; xp/90, xp/96, xp/102 inactive; M6) | derived (xp_frames_2x) | measured (vista/40; M6) | derived (vista_frames_2x) |
| Fixed-dialog frame | measured (xp-classic/50) | derived (hidpi doubling) | measured (xp/04; xp/50) | derived (xp_frames_2x) | measured (vista/04) | derived (vista_frames_2x) |
| Caption active, resizable | measured (xp-classic/01) | derived (hidpi doubling) | measured (xp/01, xp/42) | derived (xp_frames_2x) | measured (vista/40) | derived (vista_frames_2x) |
| Caption inactive | measured (xp-classic/01) | derived (hidpi doubling) | measured (xp/40 preview; xp/32, xp/34) | derived (xp_frames_2x) | measured (vista/48) | derived (vista_frames_2x) |
| Caption maximized active/inactive | measured (xp-classic/01) | derived (hidpi doubling) | measured (xp/44) | derived (xp_frames_2x) | measured (vista/47, vista/48) | derived (vista_frames_2x) |
| Fixed-dialog caption | measured (xp-classic/50) | derived (hidpi doubling) | measured (xp/04, xp/06) | derived (xp_frames_2x) | measured (vista/04) | derived (vista_frames_2x) |
| Small tool-window caption | missing | missing | derived (atlas comment, M5) | missing | derived (atlas comment, M5) | missing |
| Caption minimize normal | measured (xp-classic/01) | derived (hidpi doubling) | measured (xp/01) | derived (xp_frames_2x) | measured (vista/41) | derived (vista_frames_2x) |
| Caption minimize hot | derived (Win98; M4) | missing | derived (no capture; M6) | missing | derived (43/45 hover maximize; M6) | missing |
| Caption minimize pressed | derived (Win98; M4) | missing | derived (no capture; M6) | missing | measured (vista/44) | derived (vista_frames_2x) |
| Caption minimize disabled | derived (Win98; M4) | missing | derived (atlas; M4) | missing | derived (no capture; M6) | missing |
| Caption minimize inactive | derived (Win98; M4) | missing | measured (xp/40 preview) | derived (xp_frames_2x) | measured (vista/48) | derived (vista_frames_2x) |
| Caption maximize/restore normal | measured (xp-classic/01) | derived (hidpi doubling) | measured (xp/01) | derived (xp_frames_2x) | measured (vista/41) | derived (vista_frames_2x) |
| Caption maximize hot | derived (Win98; M4) | missing | derived (no capture; M6) | missing | measured (vista/43, vista/45) | derived (vista_frames_2x) |
| Caption maximize pressed | derived (Win98; M4) | missing | derived (no capture; M6) | missing | measured (vista/46) | derived (vista_frames_2x) |
| Caption maximize disabled | derived (Win98; M4) | missing | derived (atlas; M4) | missing | derived (no capture; M6) | missing |
| Caption maximize inactive | derived (Win98; M4) | missing | measured (xp/40 preview) | derived (xp_frames_2x) | measured (vista/48) | derived (vista_frames_2x) |
| Caption close normal | measured (xp-classic/01) | derived (hidpi doubling) | measured (xp/42) | derived (xp_frames_2x) | measured (vista/41) | derived (vista_frames_2x) |
| Caption close hot | derived (Win98; M4) | missing | measured (xp/45) | derived (xp_frames_2x) | measured (vista/43–46) | derived (vista_frames_2x) |
| Caption close pressed | derived (Win98; M4) | missing | measured (xp/46) | derived (xp_frames_2x) | measured (vista/42) | derived (vista_frames_2x) |
| Caption close disabled | derived (Win98; M4) | missing | derived (atlas; M4) | missing | derived (no capture; M6) | missing |
| Caption close inactive | derived (Win98; M4) | missing | measured (xp/40 preview) | derived (xp_frames_2x) | measured (vista/48) | derived (vista_frames_2x) |
| Help button normal/hot/pressed/disabled/inactive | derived (Win98; M4) | missing | derived (atlas; M4) | missing | derived (no capture; M6) | missing |
| Small close button normal/hot/pressed/disabled | missing | missing | derived (atlas comment, M5) | missing | derived (atlas comment, M5) | missing |
| Single dialog close (Vista) normal/hot/pressed/inactive | n/a | n/a | n/a | n/a | measured (vista/40, 41, 42, 48) | derived (vista_frames_2x) |
| Size grip | measured (Win98; M2) | derived (hidpi doubling) | measured (xp/26 corner; M4) | derived (xp_widgets_2x) | measured (vista/15 grip area) | derived (vista_widgets_2x) |

## Menus

Parts: `Menu.Bar.Normal`, `Menu.BarItem.{Hot,Pressed}`, `Menu.PopupFrame`,
`Menu.PopupBackground`, `Menu.PopupItem.{Normal,Hot}`, `Menu.CheckMark.*`, `Menu.RadioMark.*`,
`Menu.Separator`, `Menu.SubmenuArrow`, `Menu.Gutter` (Vista), the five-step shadow, and the
opt-in flat command-bar style (`CommandBarStyle::Flat`, M6).

| Widget / state | Classic 1× | Classic 2× | XP 1× | XP 2× | Vista 1× | Vista 2× |
| --- | --- | --- | --- | --- | --- | --- |
| Menu bar normal | measured (xp-classic/02) | derived (hidpi doubling) | measured (xp/02, 11, 17) | derived (xp_widgets_2x) | measured (vista/40, 17) | derived (vista_widgets_2x) |
| Menu bar hot/open item | measured (xp-classic/34) | missing | measured (xp/02, 11, 17) | derived (xp_menu_open) | measured (vista/17) | missing |
| Menu bar pressed item | measured (xp-classic/34) | missing | measured (xp/02) | missing | measured (vista/17) | missing |
| Menu bar disabled item | n/a (no disabled top item) | n/a | n/a | n/a | n/a | n/a |
| Popup frame/background | measured (xp-classic/03) | derived (hidpi doubling) | measured (xp/02, 03) | derived (xp_widgets_2x) | measured (vista/18, 19) | derived (vista_widgets_2x) |
| Popup item normal | measured (xp-classic/03) | derived (hidpi doubling) | measured (xp/02, 03) | derived (xp_widgets_2x) | measured (vista/18) | derived (vista_widgets_2x) |
| Popup item hot | measured (xp-classic/03) | missing | measured (xp/02, 11, 17) | derived (xp_menu_open_*) | measured (vista/19) | derived (vista_flat_menu_file) |
| Popup item disabled text/icon | derived (M2 text rules) | missing | derived (M2 text rules) | missing | derived (M6 grey text) | missing |
| Check mark normal/hot | derived (no capture; M6 Classic notes) | missing | derived (atlas; M4/M6) | missing | derived (atlas; M4/M6) | missing |
| Radio mark normal/hot | derived (no capture; M6 Classic notes) | missing | derived (atlas; M4/M6) | missing | derived (atlas; M4/M6) | missing |
| Separator | measured (xp-classic/03) | derived (hidpi doubling) | measured (xp/02; M4) | derived (xp_widgets_2x) | measured (vista/18; M4) | derived (vista_widgets_2x) |
| Submenu arrow | derived (no capture; M6 Classic notes) | missing | measured (xp/02; M4) | derived (xp_widgets_2x) | measured (vista/18; M4) | derived (vista_widgets_2x) |
| Shortcut text column | measured (xp-classic/03) | derived (hidpi doubling) | measured (xp/02) | derived (xp_widgets_2x) | measured (vista/18) | derived (vista_widgets_2x) |
| Icon/check gutter + etched line | n/a | n/a | n/a | n/a | measured (vista/18; M4) | derived (vista_widgets_2x) |
| Popup shadow | measured (Win98; M2) | derived (hidpi doubling) | measured (xp/02; M4) | derived (xp_widgets_2x) | measured (vista/18/19; M6) | derived (vista_widgets_2x) |
| Flat menu bar (command style) | derived (VS2002 screenshot; M6) | derived (flat_menu_file_2x) | derived (VS2002 screenshot; M6) | derived (flat_menu_file_2x) | derived (VS2002 screenshot; M6) | derived (flat_menu_file_2x) |
| Flat popup, hot/checked/disabled rows | derived (VS2002 screenshot; M6) | derived (flat_menu_file_2x) | derived (VS2002 screenshot; M6) | derived (flat_menu_file_2x) | derived (VS2002 screenshot; M6) | derived (flat_menu_file_2x) |

## Tooltips

| Widget / state | Classic 1× | Classic 2× | XP 1× | XP 2× | Vista 1× | Vista 2× |
| --- | --- | --- | --- | --- | --- | --- |
| Tooltip box | measured (Win98; M2) | derived (tooltip_2x) | measured (xp/47; M6) | derived (tooltip_2x) | measured (vista/49; M6) | derived (tooltip_2x) |
| Tooltip shadow | measured (Win98; M2) | derived (tooltip_2x) | measured (xp/47; M6) | derived (tooltip_2x) | measured (vista/49; M6) | derived (tooltip_2x) |

## Push buttons, check boxes and radio buttons

Parts: `Button.PushButton.{Normal,Hot,Pressed,Disabled,Default,Focused,Halo}` and Vista's
`HotDefault`; `Button.CheckBox.{Unchecked,Checked}{Normal,Hot,Pressed,Disabled}`;
`Button.RadioButton.*`; `Button.GroupBox.Normal`.

| Widget / state | Classic 1× | Classic 2× | XP 1× | XP 2× | Vista 1× | Vista 2× |
| --- | --- | --- | --- | --- | --- | --- |
| Push button normal | measured (xp-classic/04) | derived (hidpi doubling) | measured (xp/40; M4) | derived (xp_controls_2x) | measured (vista/04) | derived (vista_controls_2x) |
| Push button hot | measured (Win98; M2) | derived (hidpi doubling) | derived (05 hovers a disabled Apply; M6) | derived (xp_controls_2x) | measured (vista/05) | derived (vista_controls_hot_button) |
| Push button pressed | measured (Win98; M2) | derived (hidpi doubling) | derived (no capture; M6) | derived (xp_controls_pressed_button) | derived (no capture; M6) | derived (vista_controls_pressed_button) |
| Push button disabled | measured (Win98; M2) | derived (hidpi doubling) | measured (xp/77) | derived (xp_controls_2x) | measured (vista/75) | derived (vista_controls_2x) |
| Push button default | measured (Win98; M2) | derived (hidpi doubling) | measured (xp/40; M6) | derived (xp_controls_2x) | measured (vista/04; M6) | derived (vista_controls_2x) |
| Push button focused (keyboard) | derived (M1) | missing | derived (no capture; M6) | missing | derived (no capture; M6) | missing |
| Push button with image (enabled/disabled) | derived (M6) | missing | derived (M6) | missing | derived (M6) | missing |
| Push-like toggle button off/on | derived (M6: sunken edge + checker) | missing | derived (M6: Pressed part) | missing | derived (M6: Pressed part) | missing |
| Push-like toggle button disabled/focused | derived (M6) | missing | derived (M6) | missing | derived (M6) | missing |
| Push button default + hot | n/a | n/a | n/a (no part; falls back) | n/a | measured (vista/05) | derived (vista_controls_hot_default_button) |
| Check box unchecked normal | measured (Win98; M1) | derived (hidpi doubling) | measured (xp/72) | derived (xp_controls_2x) | measured (vista/70) | derived (vista_controls_2x) |
| Check box checked normal | measured (Win98; M1) | derived (hidpi doubling) | measured (xp/75) | derived (xp_controls_2x) | measured (vista/73) | derived (vista_controls_2x) |
| Check box hot (checked/unchecked) | derived (M1) | missing | measured (xp/73, xp/76) | derived (xp_controls_hot_check) | measured (vista/71, vista/74) | derived (vista_controls_hot_check) |
| Check box pressed | derived (M1) | missing | measured (xp/74) | missing | measured (vista/72) | missing |
| Check box disabled | derived (Win98; M6 Classic notes) | missing | derived (atlas; M4) | missing | derived (atlas; M4) | missing |
| Check box focused | derived (M1) | missing | derived (M6) | missing | derived (M6) | missing |
| Radio button checked/unchecked normal | measured (Win98; M1) | derived (hidpi doubling) | measured (xp/85, xp/91, xp/97; M6) | derived (xp_controls_2x) | measured (vista/81; M6) | derived (vista_controls_2x) |
| Radio button hot/pressed | derived (M1) | missing | measured (xp/86–89, xp/92–95, xp/98–101; M6) | derived (xp_controls_hot_radio, xp_controls_pressed_radio) | measured (vista/82–85; M6) | derived (vista_controls_hot_radio, vista_controls_pressed_radio) |
| Radio button disabled | derived (Win98; M6 Classic notes) | missing | derived (atlas; M4) | missing | derived (atlas; M4) | missing |
| Group box normal | measured (Win98; M2) | derived (hidpi doubling) | measured (xp/04; M6) | derived (xp_controls_2x) | measured (vista/04; M6) | derived (vista_controls_2x) |

## Edit, Memo and spin edit

Parts: `Edit.Field.{Normal,Focused,Disabled,ReadOnly}`, `Spin.{Up,Down}.*`; Memo reuses the
edit field plus its gutter, marks and decorations (code-drawn).

| Widget / state | Classic 1× | Classic 2× | XP 1× | XP 2× | Vista 1× | Vista 2× |
| --- | --- | --- | --- | --- | --- | --- |
| Edit normal | measured (Win98; M1) | derived (hidpi doubling) | measured (xp/04, xp/50) | derived (xp_controls_2x) | measured (vista/50; M6) | derived (vista_controls_2x) |
| Edit focused | measured (Win98; M1) | derived (hidpi doubling) | measured (xp/50 field; M6) | derived (xp_edit_selection) | measured (vista/13, 14; M6) | derived (vista_edit_selection) |
| Edit read-only | derived (M1) | missing | derived (atlas; M4) | missing | derived (atlas; M4) | missing |
| Edit disabled | measured (Win98; M1) | derived (hidpi doubling) | derived (atlas; M4) | missing | derived (atlas; M4) | missing |
| Edit selection | measured (Win98; M1) | derived (hidpi doubling) | measured (xp/50; M6 selection colour) | derived (xp_edit_selection) | measured (vista/13/14; M6) | derived (vista_edit_selection) |
| Memo field/scroll bars | measured (Win98; M2) | derived (hidpi doubling) | measured (xp/01) | derived (memo_xp_2x) | measured (vista/15) | derived (memo_vista_2x) |
| Memo line-number gutter | derived (code; M6) | missing | derived (code; M6) | derived (memo_gutter_xp) | derived (code; M6) | derived (memo_gutter_vista) |
| Memo marks/decorations | derived (code; M6) | missing | derived (code; M6) | derived (memo_marks_xp) | derived (code; M6) | derived (memo_marks_vista) |
| Spin up/down normal | measured (Win98; M1) | derived (hidpi doubling) | measured (xp/24 time field; M6) | derived (propedit_spin_edit_classic) | measured (vista/13; M6) | derived (vista_widgets_2x) |
| Spin up/down hot | derived (M1) | missing | derived (no capture; M4) | missing | derived (no capture; M4) | missing |
| Spin up/down pressed | derived (M1) | missing | derived (no capture; M4) | missing | derived (no capture; M4) | missing |
| Spin up/down disabled | derived (M1) | missing | derived (atlas; M4) | missing | derived (atlas; M4) | missing |

## Static text, labels and images

Labels are unframed text drawn in the scheme/theme text role; ImageView hosts an app image.

| Widget / state | Classic 1× | Classic 2× | XP 1× | XP 2× | Vista 1× | Vista 2× |
| --- | --- | --- | --- | --- | --- | --- |
| Label normal text | measured (Win98; M1) | derived (hidpi doubling) | measured (xp/04; M4) | derived (xp_widgets_2x) | measured (vista/04; M4) | derived (vista_widgets_2x) |
| Label disabled text | derived (M1) | missing | derived (scheme button shadow/highlight; M4) | missing | derived (M4) | missing |
| Label background/transparent | measured (Win98; M1) | derived (hidpi doubling) | measured (xp/04; M4) | derived (xp_widgets_2x) | measured (vista/04; M4) | derived (vista_widgets_2x) |
| Wrap/clip/alignment | measured (Win32 metrics; M1) | derived (hidpi doubling) | derived (same metrics) | missing | derived (same metrics) | missing |
| Image label (optional image left) | derived (M6) | missing | derived (M6) | missing | derived (M6) | missing |
| LinkLabel normal/hover/focused | derived (M6 scheme link) | missing | derived (M6) | missing | derived (M6) | missing |
| ImageView scaling/filtering | n/a (app image) | n/a | n/a | n/a | n/a | n/a |

## Combo boxes

Parts: `ComboBox.Field.{Normal,Hot,Focused,Disabled}`, `ComboBox.DropButton.*`,
`ComboBox.Arrow.*`, and the popup list (ListBox/menu painting).

| Widget / state | Classic 1× | Classic 2× | XP 1× | XP 2× | Vista 1× | Vista 2× |
| --- | --- | --- | --- | --- | --- | --- |
| Combo field normal | measured (Win98; M2) | derived (hidpi doubling) | measured (xp/30 blue, 31 olive, 34 silver) | derived (xp_widgets_2x) | measured (vista/50; M6) | derived (vista_widgets_2x) |
| Combo field hot | measured (Win98; M2) | derived (hidpi doubling) | measured (xp/31, 34; M6) | derived (xp_combo_hot_*) | measured (vista/51; M6) | derived (vista_combo_hot) |
| Combo field focused | measured (Win98; M2) | derived (hidpi doubling) | derived (M6 field border) | derived (xp_combo_hot_*) | measured (vista/14; M6) | derived (vista_combo_open) |
| Combo field disabled | measured (Win98; M2) | derived (hidpi doubling) | derived (atlas; M4) | missing | derived (atlas; M4) | missing |
| Drop button normal | measured (Win98; M2) | derived (hidpi doubling) | measured (xp/30; M4) | derived (xp_widgets_2x) | measured (vista/50; M6) | derived (vista_widgets_2x) |
| Drop button hot | derived (M2) | missing | measured (xp/31; M6) | derived (xp_combo_hot_*) | measured (vista/51; M6) | derived (vista_combo_hot) |
| Drop button pressed/open | derived (M2) | missing | measured (xp/32, 33, 35; M6) | derived (xp_combo_open_*) | measured (vista/52; M6) | derived (vista_combo_open) |
| Drop button disabled | derived (M2) | missing | derived (atlas; M4) | missing | derived (atlas; M4) | missing |
| Arrow glyph normal/hot/pressed/disabled | derived (M2) | missing | measured (xp/30; M5 arrow) | derived (xp_widgets_2x) | measured (vista/50; M6) | derived (vista_widgets_2x) |
| Drop-down list (rows, selection) | measured (Win98; M2) | derived (hidpi doubling) | derived (uses ListBox parts) | missing | derived (uses ListBox parts) | missing |
| Folder-tree drop-down (common dialogs) | n/a | n/a | derived (flattened combo; M6) | missing | derived (flattened combo; M6) | missing |

## Scroll bars, scroll box and splitters

Parts: `ScrollBar.{ArrowBtn.{Up,Down,Left,Right},ThumbVert,ThumbHorz,Track,GripperHorz,GripperVert}.*`,
`Window.SizeGrip`, `Splitter.{Horiz,Vert}.Normal`, `Splitter.Grip{Horz,Vert}.Normal`.

| Widget / state | Classic 1× | Classic 2× | XP 1× | XP 2× | Vista 1× | Vista 2× |
| --- | --- | --- | --- | --- | --- | --- |
| Vertical track | measured (Win98; M2) | derived (hidpi doubling) | measured (xp/08; M4) | derived (xp_widgets_2x) | measured (vista/53; M6) | derived (vista_widgets_2x) |
| Horizontal track | measured (Win98; M2) | derived (hidpi doubling) | measured (xp/font selector; M4) | derived (xp_widgets_2x) | measured (vista/53; M6) | derived (vista_widgets_2x) |
| Arrow buttons normal (4 directions) | measured (Win98; M2) | derived (hidpi doubling) | measured (xp/08; M4) | derived (xp_widgets_2x) | measured (vista/53; M6) | derived (vista_widgets_2x) |
| Arrow buttons hot/pressed/disabled | derived (M2) | missing | derived (no capture; M4) | derived (xp_scrollbar_hot, xp_scrollbar_pressed) | derived (53–55 show no state change; M6) | derived (vista_scrollbar_hot, vista_scrollbar_pressed) |
| Vertical thumb normal | measured (Win98; M2) | derived (hidpi doubling) | measured (xp/08; M4) | derived (xp_widgets_2x) | derived (no thumb in 53–55; M6) | derived (vista_widgets_2x) |
| Horizontal thumb normal | measured (Win98; M2) | derived (hidpi doubling) | measured (xp/font selector; M4) | derived (xp_widgets_2x) | derived (no thumb in 53–55; M6) | derived (vista_widgets_2x) |
| Thumb hot/pressed/disabled | derived (M2) | missing | derived (no capture; M4) | derived (xp_scrollbar_hot, xp_scrollbar_pressed) | derived (no capture; M6) | derived (vista_scrollbar_hot, vista_scrollbar_pressed) |
| Gripper dots | measured (Win98; M2) | derived (hidpi doubling) | measured (xp/08; M4) | derived (xp_widgets_2x) | derived (art kept; M6) | derived (vista_widgets_2x) |
| Scroll-box / size-box corner | derived (Win98; M2) | missing | derived (M4 note) | missing | derived (M4 note) | missing |
| Splitter horiz/vert | measured (Win98; M2) | derived (hidpi doubling) | derived (no capture; M4) | missing | derived (no capture; M4) | missing |
| Splitter grip | measured (Win98; M2) | missing | derived (no capture; M4) | missing | derived (no capture; M4) | missing |
| ScrollBox frame | measured (Win98; M2) | derived (hidpi doubling) | derived (uses edit/panel frame) | missing | derived (uses edit/panel frame) | missing |

## Tabs and pages

Parts: `Tab.Pane.Normal`, `Tab.TabItem{First,Last}.{Normal,Hot,Selected}`, `Tab.TabItem.{Normal,Hot,Selected}`.

| Widget / state | Classic 1× | Classic 2× | XP 1× | XP 2× | Vista 1× | Vista 2× |
| --- | --- | --- | --- | --- | --- | --- |
| Tab strip, selected tab | measured (Win98; M2) | derived (hidpi doubling) | measured (xp/78) | derived (xp_widgets_2x) | measured (vista/75, vista/76) | derived (vista_widgets_2x) |
| Tab strip, unselected tab | measured (Win98; M2) | derived (hidpi doubling) | measured (xp/78) | derived (xp_widgets_2x) | measured (vista/75, vista/76) | derived (vista_widgets_2x) |
| Tab hot | derived (M2) | missing | measured (xp/79) | derived (xp_tabs_hot) | derived (no capture; M4; no visible hot on Mouse Properties) | derived (vista_tabs_hot) |
| Tab pressed | derived (M2) | missing | derived (M6) | missing | derived (M6) | missing |
| Tab disabled | derived (M2) | missing | derived (M6) | missing | derived (M6) | missing |
| First/last tab corners | measured (Win98; M2) | derived (hidpi doubling) | measured (xp/04; M6) | derived (xp_widgets_2x) | measured (vista/04; M6) | derived (vista_widgets_2x) |
| Page/pane body | measured (Win98; M2) | derived (hidpi doubling) | measured (xp/04; M6) | derived (xp_widgets_2x) | measured (vista/04; M6) | derived (vista_widgets_2x) |

## Lists, ListView and headers

Parts: `ListBox.Field.*`, `ListBox.Item.Selected`, `ListView.Field.Normal`,
`ListView.Item.Selected`, `Header.Item.{Normal,Hot,Pressed}`, `Header.SortArrow.{Up,Down}`.

| Widget / state | Classic 1× | Classic 2× | XP 1× | XP 2× | Vista 1× | Vista 2× |
| --- | --- | --- | --- | --- | --- | --- |
| ListBox field normal/disabled | measured (Win98; M2) | derived (hidpi doubling) | derived (atlas; M4) | missing | derived (atlas; M4) | missing |
| ListBox row selected (focused) | measured (xp-classic/31) | derived (hidpi doubling) | measured (xp/53 list; M6) | missing | measured (vista/10; M6) | missing |
| ListBox row selected (unfocused) | derived (M2) | missing | missing | missing | missing | missing |
| ListBox row hot | missing | missing | missing | missing | missing | missing |
| PickList popup (empty/filtered/images) | derived (list/combo parts; M6) | missing | derived (composed; M6) | missing | derived (composed; M6) | missing |
| ListView field normal | measured (xp-classic/31) | derived (hidpi doubling) | derived (explorer icon view only; M4) | missing | measured (vista/10; M6) | missing |
| ListView row selected (focused) | measured (xp-classic/31) | derived (hidpi doubling) | measured (xp/66, xp/68) | missing | measured (vista/64) | missing |
| ListView row selected (unfocused) | derived (M2) | missing | missing | missing | measured (vista/66) | missing |
| ListView row hot | missing | missing | n/a (confirmed xp/67: no Details hot-tracking) | n/a | measured (vista/65) | missing |
| ListView Ctrl multi-selection | measured (xp-classic/31) | missing | measured (xp/68) | missing | missing | missing |
| ListView large-icon label wrap | derived (Win32 metric; M6) | missing | derived (M6) | missing | derived (M6) | missing |
| Header item normal | measured (Win98; M2) | derived (hidpi doubling) | measured (xp/63, xp/71) | missing | measured (vista/61) | missing |
| Header item hot | derived (M2) | missing | measured (xp/69) | missing | measured (vista/67) | missing |
| Header item pressed | derived (M2) | missing | measured (xp/70) | missing | measured (vista/68) | missing |
| Header sort arrows up/down | derived (Classic code; M6) | missing | measured (xp/71: 7×4 right of caption) | missing | measured (vista/61, vista/69: 7×4 top-centre, 1 px from top, light blue-grey) | missing |
| Header sorted column highlight | n/a (Classic/XP normal face) | n/a | n/a | n/a | measured (vista/61) | missing |

## TreeView

Parts: `TreeView.Field.Normal`, `TreeView.Item.Selected`, `TreeView.Glyph.{Closed,Open}`,
`TreeView.Line.Normal`.

| Widget / state | Classic 1× | Classic 2× | XP 1× | XP 2× | Vista 1× | Vista 2× |
| --- | --- | --- | --- | --- | --- | --- |
| Tree field normal | measured (xp-classic/31) | derived (hidpi doubling) | measured (xp/63) | missing | measured (vista/61) | missing |
| Item selected (focused) | measured (xp-classic/31) | derived (hidpi doubling) | measured (xp/65) | missing | measured (vista/63) | missing |
| Item selected (unfocused) | derived (M2) | missing | measured (xp/66) | missing | measured (vista/64) | missing |
| Item hot | missing | missing | measured (xp/64) | missing | measured (vista/62) | missing |
| Expanded/collapsed glyph | measured (Win98; M2) | derived (hidpi doubling) | measured (xp/63) | missing | measured (vista/61) | missing |
| Tree lines/dotted connectors | measured (Win98; M2) | derived (hidpi doubling) | measured (xp/63) | missing | measured (vista/61) | missing |
| Tree horizontal connector shadow | derived (M2) | missing | derived (M4 note) | missing | derived (M4 note) | missing |
| Node detail caption + in-place image swap | derived (M6) | missing | derived (M6) | missing | derived (M6) | missing |

## Toolbar, tool bands and status bar

Parts: `ToolBar.Background`, `ToolBar.Button.{Normal,Hot,Pressed,Checked,Disabled}`,
`ToolBar.DropdownArrow`, `ToolBar.Separator`, the flat command-bar toolbar, band grippers and
chevrons; `StatusBar.{Background,PanelSeparator,SizeGrip}`.

| Widget / state | Classic 1× | Classic 2× | XP 1× | XP 2× | Vista 1× | Vista 2× |
| --- | --- | --- | --- | --- | --- | --- |
| Toolbar background | measured (Win98; M2) | derived (hidpi doubling) | measured (xp/26 WordPad; M6) | derived (xp_widgets_2x) | measured (vista/15; M6) | derived (vista_widgets_2x) |
| Toolbar button normal | measured (Win98; M2) | derived (hidpi doubling) | measured (xp/26; M6) | derived (xp_widgets_2x) | measured (vista/15; M6) | derived (vista_widgets_2x) |
| Toolbar button hot | derived (M2) | missing | measured (xp/81; Folders) | derived (xp_toolbar_hot) | measured (vista/78; Views) | derived (vista_toolbar_hot) |
| Toolbar button pressed | derived (M2) | missing | measured (xp/82; Folders) | derived (xp_toolbar_pressed) | measured (vista/79; Views) | derived (vista_toolbar_pressed) |
| Toolbar button checked | derived (M2) | missing | measured (xp/83; Folders) | missing | derived (M6 flat style) | missing |
| Toolbar button disabled | derived (M2) | missing | derived (M2) | missing | derived (M2) | missing |
| Toolbar dropdown arrow | derived (M2) | missing | measured (xp/84; Views) | missing | measured (vista/80; Views arrow) | missing |
| Toolbar separator | measured (Win98; M2) | derived (hidpi doubling) | measured (xp/26; M6) | derived (xp_widgets_2x) | measured (vista/15; M6) | derived (vista_widgets_2x) |
| Flat toolbar/gripper | derived (VS2002 screenshot; M6) | derived (workbench/flat snapshots) | derived (VS2002 screenshot; M6) | derived (workbench/flat snapshots) | derived (VS2002 screenshot; M6) | derived (workbench/flat snapshots) |
| ToolBand background/gripper | n/a (M5) | n/a | derived (VS2002 screenshot; M6) | missing | derived (VS2002 screenshot; M6) | missing |
| ToolBand chevron/overflow | n/a | n/a | derived (M6) | missing | derived (M6) | missing |
| ToolBar customize dialog | n/a | n/a | derived (466×350 measured dialog; M6) | missing | derived (M6) | missing |
| Status bar background | measured (xp-classic/32; M6) | derived (hidpi doubling) | measured (xp/26; M6) | derived (xp_widgets_2x) | measured (vista/15; M6) | derived (vista_widgets_2x) |
| Status panel separator | measured (Win98; M2) | derived (hidpi doubling) | measured (xp/26; M6) | derived (xp_widgets_2x) | measured (vista/15; M6) | derived (vista_widgets_2x) |
| Status size grip | measured (Win98; M2) | derived (hidpi doubling) | measured (xp/26; M6) | derived (xp_widgets_2x) | measured (vista/15; M6) | derived (vista_widgets_2x) |

## Progress bars and track bars

Parts: `Progress.Track.{Normal,Vertical}`, `Progress.Chunk.{Normal,Smooth,SmoothVertical,Vertical}`;
`TrackBar.Track.{Horiz,Vert}{Normal,Disabled}`, `TrackBar.Tick.{Horiz,Vert}`,
`TrackBar.Thumb{Up,Left,Right,Rect,Vert,}.*`.

| Widget / state | Classic 1× | Classic 2× | XP 1× | XP 2× | Vista 1× | Vista 2× |
| --- | --- | --- | --- | --- | --- | --- |
| Progress track horiz/vert | measured (Win98; M3) | derived (hidpi doubling) | derived (no Luna progress capture; M4) | derived (xp_widgets_2x) | derived (standard bar not captured; M6) | derived (vista_widgets_2x) |
| Progress chunk normal | measured (Win98; M3) | derived (hidpi doubling) | derived (M4) | derived (xp_widgets_2x) | measured (installer segmented art; M4) | derived (vista_widgets_2x) |
| Progress smooth chunk | derived (M3) | missing | derived (M4) | derived (xp_widgets_2x) | derived (M6) | derived (vista_widgets_2x) |
| Progress vertical | derived (M3) | missing | derived (M4) | missing | derived (M6) | missing |
| Trackbar groove horiz/vert | measured (Win98/2000; M3) | derived (hidpi doubling) | measured (xp/04; M4) | derived (xp_widgets_2x) | measured (vista/06; M6) | derived (vista_widgets_2x) |
| Trackbar ticks | measured (Win98/2000; M3) | derived (hidpi doubling) | measured (xp/04; M4) | derived (xp_widgets_2x) | measured (vista/06; M6) | derived (vista_widgets_2x) |
| Trackbar thumb normal | measured (Win98/2000; M3) | derived (hidpi doubling) | measured (xp/04; M4) | derived (xp_widgets_2x) | measured (vista/06; M6) | derived (vista_widgets_2x) |
| Trackbar thumb hot/pressed/disabled | derived (M3) | missing | derived (no capture; M4) | derived (xp_trackbar_hot, xp_trackbar_pressed, xp_trackbar_disabled) | derived (no capture; M6) | derived (vista_trackbar_hot, vista_trackbar_pressed, vista_trackbar_disabled) |
| Pointed up/left/right thumbs | derived (M3) | missing | derived (M4) | missing | derived (M4) | missing |

## Panels, group boxes, splitters and scrolling containers

| Widget / state | Classic 1× | Classic 2× | XP 1× | XP 2× | Vista 1× | Vista 2× |
| --- | --- | --- | --- | --- | --- | --- |
| Panel bevel/edge | measured (Win98; M2) | derived (hidpi doubling) | derived (uses scheme face) | missing | derived (uses scheme face) | missing |
| Group box | measured (Win98; M2) | derived (hidpi doubling) | measured (xp/04; M6) | derived (xp_controls_2x) | measured (vista/04; M6) | derived (vista_controls_2x) |
| Splitter/grip | measured (Win98; M2) | derived (hidpi doubling) | derived (no capture; M4) | missing | derived (no capture; M4) | missing |
| ScrollBox/client frame | measured (Win98; M2) | derived (hidpi doubling) | derived (M4) | missing | derived (M4) | missing |

## Dock host

M5 parts: tool captions, bottom tool tabs, document tabs, zone splitters, auto-hide strips,
flyout captions with rotated labels, floating tool windows, drag guides and the dirty marker.

| Widget / state | Classic 1× | Classic 2× | XP 1× | XP 2× | Vista 1× | Vista 2× |
| --- | --- | --- | --- | --- | --- | --- |
| Docked pane frame / splitter gap | derived (VS6/Office 2000; raised 2 px, face gap) | derived (dock_2x) | derived (frame uses scheme palette) | derived (dock_2x) | derived (frame uses scheme palette) | derived (dock_2x) |
| Tool caption active/inactive | derived (code; M5) | derived (dock_2x) | derived (small-caption parts, M5) | derived (dock_2x) | derived (small-caption parts, M5) | derived (dock_2x) |
| Tool caption close hot/pressed | derived (code; M5) | derived (dock_2x) | derived (small-close parts, M5) | missing | derived (small-close parts, M5) | missing |
| Bottom tool tabs | derived (VS2002 screenshot; M5) | derived (dock_2x) | derived (VS2002 screenshot; M5) | derived (dock_2x) | derived (VS2002 screenshot; M5) | derived (dock_2x) |
| Document tabs, dirty marker | derived (VS2002 screenshot; M5/M6) | derived (dock_2x) | derived (M5/M6) | derived (dock_2x) | derived (M5/M6) | derived (dock_2x) |
| Unpinned auto-hide strip | derived (VS2002 screenshot; M5) | derived (dock_autohide_2x) | derived (M5) | derived (dock_autohide_2x) | derived (M5) | derived (dock_autohide_2x) |
| Flyout with rotated vertical label | derived (VS2002 screenshot; M5) | missing | derived (M5) | missing | derived (M5) | missing |
| Floating tool window frame/caption | derived (VS2002 screenshot; M5) | derived (dock_floating_2x) | derived (small-caption; M5) | derived (dock_floating_2x) | derived (small-caption; M5) | derived (dock_floating_2x) |
| Drag-to-dock guides | derived (VS2002 screenshot; M5) | missing | derived (M5) | missing | derived (M5) | missing |

## MDI host

| Widget / state | Classic 1× | Classic 2× | XP 1× | XP 2× | Vista 1× | Vista 2× |
| --- | --- | --- | --- | --- | --- | --- |
| MDI client background | measured (Win98; M2) | derived (hidpi doubling) | derived (no MDI capture; M6) | missing | derived (no MDI capture; M6) | missing |
| Child window frame active | measured (Win98; M2) | derived (hidpi doubling) | derived (no MDI capture; M6) | missing | derived (no MDI capture; M6) | missing |
| Child window frame inactive | measured (Win98; M2) | derived (hidpi doubling) | derived (no MDI capture; M6) | missing | derived (no MDI capture; M6) | missing |
| Child minimize/maximize/close buttons | measured (Win98; M2) | derived (hidpi doubling) | derived (no MDI capture; M6) | missing | derived (no MDI capture; M6) | missing |
| Child system menu | measured (Win98; M2) | missing | derived (M6) | missing | derived (M6) | missing |

## Grid and property grid

| Widget / state | Classic 1× | Classic 2× | XP 1× | XP 2× | Vista 1× | Vista 2× |
| --- | --- | --- | --- | --- | --- | --- |
| Property grid background/rows | measured (VS2002 screenshot; M6) | derived (property_grid_2x) | measured (xp/regedit; M6) | derived (property_grid_2x) | measured (vista; M6) | derived (property_grid_2x) |
| Property row selection | measured (VS2002 screenshot; M6) | derived (property_grid_2x) | measured (M6) | derived (property_grid_2x) | measured (M6) | derived (property_grid_2x) |
| Category header | measured (VS2002 screenshot; M6) | derived (property_grid_2x) | measured (M6) | derived (property_grid_categories_xp) | measured (M6) | derived (property_grid_categories_vista) |
| Value editor (edit/combo/spin) | measured (VS2002 screenshot; M6) | derived (property_grid_2x) | measured (M6) | derived (property_grid_2x) | measured (M6) | derived (property_grid_2x) |
| Grid header/fixed cells | measured (VCL 2002 screenshot; M6) | derived (grid snapshots) | measured (VS2002 screenshot; M6) | derived (grid_xp) | measured (VS2002 screenshot; M6) | derived (grid_vista) |
| Grid selection / current-row indicator | measured (VCL 2002 screenshot; M6) | missing | measured (M6) | missing | measured (M6) | missing |
| Grid in-cell editor/check/combo | measured (VCL 2002 screenshot; M6) | missing | measured (M6) | missing | measured (M6) | missing |
| Grid sort arrow | derived (M6) | missing | derived (Header.SortArrow; M6) | missing | derived (Header.SortArrow; M6) | missing |
| Grid cell text colours (role/explicit, selected keeps selection text) | derived (M6) | missing | derived (M6) | missing | derived (M6) | missing |

## Month calendar and date/time picker

Parts: `MonthCalendar.{Field,Title,DayHeader,Day,DrayLeft,DayRight,ArrowLeft,ArrowRight}.*`.

| Widget / state | Classic 1× | Classic 2× | XP 1× | XP 2× | Vista 1× | Vista 2× |
| --- | --- | --- | --- | --- | --- | --- |
| Calendar field/title | measured (Win98; M2) | derived (hidpi doubling) | measured (xp/24; M6) | derived (calendar_xp_at_capture_size) | measured (vista/12; M6) | derived (calendar_vista_at_capture_size) |
| Calendar day normal/today | measured (Win98; M2) | derived (hidpi doubling) | measured (xp/24; M6) | derived (calendar_xp_at_capture_size) | measured (vista/12; M6) | derived (calendar_vista_at_capture_size) |
| Calendar day selected | measured (Win98; M2) | derived (hidpi doubling) | measured (xp/24; M6) | derived (calendar_xp_at_capture_size) | measured (vista/12; M6) | derived (calendar_vista_at_capture_size) |
| Calendar day hot | missing | missing | missing | missing | measured (vista/12; M6) | derived (calendar_vista_at_capture_size) |
| Adjacent-month days | derived (M2) | missing | missing (XP leaves blank) | missing | measured (vista/12; M6) | derived (calendar_vista_at_capture_size) |
| Prev/next arrows | measured (Win98; M2) | derived (hidpi doubling) | measured (xp/24; M6) | derived (calendar_xp_at_capture_size) | measured (vista/12; M6) | derived (calendar_vista_at_capture_size) |
| Date/time field normal/focused | measured (Win98; M2) | derived (hidpi doubling) | measured (xp/24; M6) | missing | measured (vista/13/14; M6) | missing |
| Time field segments + spin | measured (Win98; M2) | derived (hidpi doubling) | measured (xp/24; M6) | missing | measured (vista/13; M6) | missing |
| Drop-down calendar | derived (M2) | missing | derived (uses MonthCalendar; M6) | derived (datetime_drop_down_xp) | derived (uses MonthCalendar; M6) | derived (datetime_drop_down_vista) |

## Completion lists, parameter hints and menu previews

| Widget / state | Classic 1× | Classic 2× | XP 1× | XP 2× | Vista 1× | Vista 2× |
| --- | --- | --- | --- | --- | --- | --- |
| Completion list | derived (VS2002 screenshot; M6) | missing | derived (M6) | missing | derived (M6) | missing |
| Completion selected row | derived (M6) | missing | derived (M6) | missing | derived (M6) | missing |
| Parameter hint | derived (M6 tooltip look) | missing | derived (M6) | missing | derived (M6) | missing |
| Menu preview (designer) | measured menu parts (M6) | missing | measured menu parts (M6) | missing | measured menu parts (M6) | missing |
| Empty menu slot ("Type Here"/dotted) | derived (2002 screenshots; M6) | missing | derived (M6) | missing | derived (M6) | missing |

## Dialogs

Message boxes, the common file/find/replace dialogs, and the custom Font/Color dialogs are
compositions of the controls above and the window chrome; the dialog-level measurements are
listed here.

| Dialog / state | Classic 1× | Classic 2× | XP 1× | XP 2× | Vista 1× | Vista 2× |
| --- | --- | --- | --- | --- | --- | --- |
| Message box | measured (Win98; M2) | derived (hidpi doubling) | measured (xp/23; lookalike) | missing | measured (vista/11; lookalike) | missing |
| Message box disabled close | derived (M2) | missing | measured (xp/23; snapshot) | derived (xp_message_box_disabled_close) | measured (vista/11; snapshot) | derived (vista_message_box_disabled_close) |
| Find dialog | measured (xp-classic/60; M6) | missing | measured (xp/50; M6) | missing | derived (XP layout with Vista art; decision) | missing |
| Replace dialog | measured (xp-classic/61; M6) | missing | measured (xp/51; M6) | missing | derived (decision) | missing |
| Open/Save As dialog | measured (xp-classic/62; M6) | missing | measured (xp/53; M6) | missing | measured (vista/60; M6) | missing |
| Font dialog | derived (M6) | missing | measured (xp-font-dialog; M6) | missing | derived (XP layout; M6) | missing |
| Color dialog | derived (M6) | missing | derived (M6) | missing | derived (M6) | missing |
| Modal shadow/dim | derived (M2) | missing | derived (M2) | missing | derived (M2) | missing |

## Design surface, Canvas, ImageView and Viewport

| Widget / part | Classic 1× | Classic 2× | XP 1× | XP 2× | Vista 1× | Vista 2× |
| --- | --- | --- | --- | --- | --- | --- |
| Design surface frame/caption | derived (M6) | missing | derived (M6) | missing | derived (M6) | missing |
| 8 px design grid | derived (M6) | missing | derived (M6) | missing | derived (M6) | missing |
| Selection handles (CB5 black/VS.NET white) | derived (2002 screenshots; M6) | missing | derived (M6) | missing | derived (M6) | missing |
| Marquee/drag ghost/guides | derived (M6) | missing | derived (M6) | missing | derived (M6) | missing |
| Component glyphs/tray | derived (2002 screenshots; M6) | missing | derived (M6) | missing | derived (M6) | missing |
| Canvas (app drawing) | n/a (app pixels) | n/a | n/a | n/a | n/a | n/a |
| ImageView scaled image | n/a (app image) | n/a | n/a | n/a | n/a | n/a |
| Viewport (GPU content) | n/a (app pixels) | n/a | n/a | n/a | n/a | n/a |

## Worklist: the worst gaps

Closed in parity round 2 (2026-12-14): the XP and Vista tree, Details-list and header states
above are now measured from `xp/63`–`xp/71` and `vista/61`–`vista/69`; the previous five
worklist items were removed. Ranked remaining gaps:

| # | Gap | Theme(s) | Current | Capture that closes it |
| --- | --- | --- | --- | --- |
| 1 | Disabled radio buttons and disabled checkboxes (checked/unchecked) | XP and Vista | checkbox normal/hot/pressed/checked measured (xp/72–76, vista/70–74); radios normal/hot/pressed/checked measured (xp/85–101, vista/81–85); disabled boxes and disabled radios still derived | Display Properties with a disabled checkbox, plus a disabled checked box and disabled radio pair |
| 2 | Check/radio and push-button disabled states, disabled edit | Vista | derived | A Vista dialog with disabled OK/Apply, a disabled checkbox and a disabled edit |
| 3 | Progress bar mid-run/complete/disabled | XP and Vista | capture attempted via Disk Cleanup but its calculation window was too short to catch; still derived | A file copy or installer capture with an active progress bar |
| 4 | Toolbar hot, pressed, checked, disabled buttons and dropdown arrows | XP and Vista | XP hot/pressed derived; normal measured | WordPad's toolbar with one button hovered, one pressed, a checked toggle and a disabled button |
| 5 | Tab hot (Vista), pressed/disabled, tab strip overflow | XP and Vista | XP hot/selected/unselected measured (xp/78–79); Vista selected/unselected measured (vista/75–76), no visible hot on Mouse Properties | Display Properties with a hovered and disabled tab, plus a tab strip with overflow arrows |
| 6 | Scroll-bar thumb hot/pressed/disabled, horizontal thumb and both grippers | XP and Vista | XP thumb normal measured, states derived; no Vista thumb capture | A scrolled Explorer/WordPad with the pointer on the thumb, a horizontal bar and a disabled bar |
| 7 | Menu disabled text, check mark and radio mark | XP and Vista | hot/normal measured; disabled/check/radio derived | A menu with a greyed command, a checked command and a radio submenu |
| 8 | MDI child window captions, buttons and client background | XP and Vista | derived (no MDI capture) | SysEdit with two child windows, one active and one inactive |
| 9 | Dock tool captions, floating windows, auto-hide strips and flyouts | XP and Vista | derived (small-caption art is itself derived) | A 2002 IDE with a floating tool window and an auto-hidden panel, plus a docked tool caption |
| 10 | Tool-window (small) caption and close button | XP and Vista | derived (atlas comment) | Any 2002 tool window with a small caption, active and inactive |

## Maintenance

- When a capture closes a cell, replace `derived`/`missing` with
  `measured (<new capture name>)` and add the file to the capture list here and to the VM
  `INDEX.md`.
- When a new part or widget lands, add its rows before or with the implementation; an empty
  row is better than an implied measurement.
- Update this file when a milestone's "Derived, not seen" list changes, and link the change
  from that milestone's Notes. The links from [AGENTS.md](../AGENTS.md) and
  [M6.md](milestones/M6.md) point here.
