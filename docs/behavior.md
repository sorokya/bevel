# Behaviour parity catalogue

This is the rule book for bevel's keyboard, mouse and focus behaviour. It states what the
real Win32 common controls and VCL do, names the message or style each rule comes from, notes
where bevel stands, and points at the test that checks it. The rules are the acceptance
criteria for "behaviour parity": a difference from a real control is either fixed here or
listed as a gap, not left to taste.

The tests are in [`crates/bevel/tests/behavior.rs`](../crates/bevel/tests/behavior.rs), named
after the rule's ID (`kb_001_...`, `bt_003_...`); rules with platform or state variants have
several tests under the same ID (ED-006 and ED-008). Simulated input goes through
`bevel::testing::Harness`, the same hit testing, capture and dispatch a real window uses.

Status meanings:

- **pass** — bevel already behaved this way; the test pins it down.
- **fixed** — bevel differed and the code was changed for this catalogue.
- **gap** — the fix is larger than a behaviour correction; an `#[ignore = "gap: ..."]` test
  describes the expected behaviour and the rule is in [Gaps](#gaps).

Counts: **45 pass**, **14 fixed**, **0 gaps**.

Sources use the Win32 name where one exists (`IsDialogMessage`, `WM_UPDATEUISTATE`,
`BS_AUTORADIOBUTTON`, `TrackPopupMenu`, and so on) and the VCL property or event otherwise
(`TButton.Default`, `TMemo`, `TabOrder`). "Measured" and "derived" details behind the numbers
are recorded in the milestone notes; this file is about observable behaviour.

## Dialog navigation

| ID | Rule (Win32/VCL behaviour) | Source | Status | Test |
|---|---|---|---|---|
| KB-001 | Tab moves the focus to the next control in tab order; past the last stop it wraps to the first. Disabled and hidden controls are not stops. | `IsDialogMessage` handles `WM_KEYDOWN` `VK_TAB`; `WS_TABSTOP`/`WS_GROUP` tabbing; VCL `TabStop`/`TabOrder` | pass | `kb_001_tab_forward_walks_the_tab_order_and_wraps` |
| KB-002 | Shift+Tab moves to the previous stop, wrapping backwards the same way. | `IsDialogMessage` with `VK_TAB` and Shift; VCL `TabOrder` | pass | `kb_002_shift_tab_walks_backwards_and_wraps` |
| KB-003 | The plain arrow keys move the focus among the radio buttons of a group and check the button they land on; moving off the end wraps inside the group. | `BS_AUTORADIOBUTTON`, `IsDialogMessage`'s `GetNextDlgGroupItem`, `BM_CLICK`; VCL `TRadioButton` | pass | `kb_003_arrows_move_within_a_radio_group_and_check` |
| KB-004 | Tab enters a radio group at its checked radio button; if none is checked it enters at the first one. The unchecked radios in the group are not tab stops. | `WS_TABSTOP` on the checked `BS_AUTORADIOBUTTON` (the dialog template convention); VCL `TRadioButton` | fixed | `kb_004_tab_enters_a_radio_group_at_the_checked_radio` |
| KB-005 | `WS_GROUP` starts an arrow-key group. The plain arrows move the focus among the controls from a `WS_GROUP` control to the next one and wrap inside that group; Tab still crosses groups. The first control of a container starts a group implicitly. | `WS_GROUP`, `GetNextDlgGroupItem`; VCL group boxes and `TabOrder` | fixed | `kb_005_ws_group_keeps_arrows_inside_a_group` |
| KB-006 | Enter clicks the form's default button when the focus is on a control that doesn't take Enter itself. | `IsDialogMessage` handles `WM_KEYDOWN` `VK_RETURN` with `DM_GETDEFID`; VCL `TButton.Default` | pass | `kb_006_enter_clicks_the_default_button_from_another_control` |
| KB-007 | Enter clicks a focused push button on key-down; that button acts as the default while it has the focus. | `IsDialogMessage` `VK_RETURN` + `DM_GETDEFID`/`DM_SETDEFID`; VCL `TButton.Default` | pass | `kb_007_enter_clicks_the_focused_button` |
| KB-008 | Esc clicks the form's cancel button (the button with `IDCANCEL` or VCL `Cancel`). | `IsDialogMessage` handles `VK_ESCAPE`; `IDCANCEL`; VCL `TButton.Cancel` | pass | `kb_008_escape_clicks_the_cancel_button` |
| KB-009 | Alt plus an underlined letter activates that control (a button clicks, a check toggles, a radio checks) and reveals the underlines. | `WM_SYSKEYDOWN`/`WM_SYSCHAR`, `WM_UPDATEUISTATE` `UISF_HIDEACCEL`; VCL `&` in a caption | pass | `kb_009_alt_letter_activates_a_mnemonic` |
| KB-010 | A plain letter activates a mnemonic when the focused control does not take characters; a text box types the letter instead. | Dialog manager's `WM_CHAR` to `WM_COMMAND` mnemonic conversion; VCL `CM_DIALOGCHAR` | pass | `kb_010_plain_letters_are_mnemonics_outside_text_boxes` |
| KB-011 | A label's mnemonic moves the focus to the next control in tab order; it does not click the label or select text. | Static-control mnemonics/VCL `TLabel.FocusControl` | pass | `kb_011_a_label_mnemonic_focuses_the_next_control` |
| KB-012 | Disabled and hidden controls are skipped by Tab, the arrow keys and their mnemonics. | `WS_DISABLED`; `IsDialogMessage` skips unusable controls | pass | `kb_012_disabled_controls_are_skipped` |
| KB-013 | Esc is offered first to the focused widget (a text control's `on_escape` or `on_key` hook) and then to the form's `on_key` handler, before the dialog's cancel button is clicked; an open menu, drop-down or popup still closes on Esc first. When nobody handles Esc the cancel button still clicks. | `WM_KEYDOWN` `VK_ESCAPE` routed to the focused control before `IsDialogMessage`'s `IDCANCEL`; VCL `CM_DIALOGKEY` | fixed | `kb_013_escape_reaches_widget_and_form_before_cancel` |

## Buttons

| ID | Rule (Win32/VCL behaviour) | Source | Status | Test |
|---|---|---|---|---|
| BT-001 | Space pushes a focused button down on key-down and clicks it on key-up; a repeat while held doesn't click. | `WM_KEYDOWN`/`WM_KEYUP` `VK_SPACE`, `BM_SETSTATE`; VCL `TButton` | pass | `bt_001_space_pushes_on_down_and_clicks_on_up` |
| BT-002 | Enter clicks a focused button immediately on key-down, without waiting for the key-up. | `IsDialogMessage` `VK_RETURN` sends `BM_CLICK`; VCL `TButton.Default` | pass | `bt_002_enter_clicks_immediately_on_key_down` |
| BT-003 | Pressing a button shows it pressed; dragging the held pointer off releases the look, and releasing outside does not click. | `WM_LBUTTONDOWN` + `SetCapture`, `WM_MOUSEMOVE`, `BM_SETSTATE`; VCL `OnMouseDown`/`OnMouseUp` | pass | `bt_003_dragging_off_a_button_cancels_the_click` |
| BT-004 | Dragging a held pointer back onto the button pushes it again, so a release there clicks. | `WM_MOUSEMOVE` under the button's capture | pass | `bt_004_dragging_back_on_re_presses_the_button` |
| BT-005 | Check boxes and radio buttons toggle on Space key-up, not key-down. | `BS_AUTOCHECKBOX`/`BS_AUTORADIOBUTTON` handle `WM_KEYUP` `VK_SPACE` | pass | `bt_005_space_toggles_checks_and_radios_on_key_up` |
| BT-006 | A three-state check box cycles unchecked → indeterminate (grayed) → checked → unchecked. | `BS_AUTO3STATE`, `BST_INDETERMINATE`; VCL `TCheckBox.AllowGrayed` | pass | `bt_006_three_state_checks_cycle_through_grayed` |

## Focus cues

Windows 2000 introduced the per-window UI state that hides focus rectangles and accelerator
underlines until the keyboard is used (`WM_UPDATEUISTATE`, `WM_CHANGEUISTATE`,
`UISF_HIDEFOCUS`, `UISF_HIDEACCEL`). The default look targets that behaviour.

| ID | Rule (Win32/VCL behaviour) | Source | Status | Test |
|---|---|---|---|---|
| FC-001 | Focus rectangles are hidden while the form opens and after the user works with the mouse; Tab or an arrow key shows them. | `WM_UPDATEUISTATE` `UISF_HIDEFOCUS`; `WM_CHANGEUISTATE` from the dialog manager | fixed | `fc_001_mouse_clicks_hide_the_focus_rectangles` |
| FC-002 | Pressing Alt shows the mnemonic underlines. | `WM_UPDATEUISTATE` clears `UISF_HIDEACCEL`; `WM_SYSKEYDOWN` `VK_MENU` | pass | `fc_002_alt_shows_the_mnemonic_underlines` |
| FC-003 | Using the mouse hides the underlines and the focus rectangles again until the keyboard is used. | `WM_UPDATEUISTATE` sets `UISF_HIDEACCEL` and `UISF_HIDEFOCUS` on mouse input | fixed | `fc_003_a_mouse_click_hides_both_cues` |

## Edits

| ID | Rule (Win32/VCL behaviour) | Source | Status | Test |
|---|---|---|---|---|
| ED-001 | Ctrl+Left moves to the start of the previous word and Ctrl+Right to the start of the next one; Shift extends the selection. | `WM_KEYDOWN` with `VK_LEFT`/`VK_RIGHT` and Ctrl, `EM_GETSEL`/`EM_SETSEL`; VCL `TMemo`/`TEdit` | pass | `ed_001_ctrl_arrows_move_by_words` |
| ED-002 | Shift with a movement key extends the selection instead of collapsing it; the anchor stays put. | `WM_KEYDOWN` with Shift, `EM_SETSEL` | pass | `ed_002_shift_extends_the_selection` |
| ED-003 | Home and End go to the ends of the line; in a multiline edit that is the line's ends, not the document's. | `WM_KEYDOWN` `VK_HOME`/`VK_END`, `EM_LINEINDEX`/`EM_LINELENGTH` | pass | `ed_003_home_and_end_are_line_ends` |
| ED-004 | A double click selects the word under the pointer and the spaces after it; in a multiline edit the word stops at the line break. | `WM_LBUTTONDBLCLK`, `EM_GETSEL` | pass | `ed_004_double_click_selects_a_word` |
| ED-005 | A triple click in a multiline edit selects the whole line (with its break); in a single-line edit it selects all the text. | `WM_LBUTTONDOWN` with the click count, `EM_SETSEL` line range | fixed | `ed_005_triple_click_selects_a_memo_line` |
| ED-006 | Ctrl+A selects all in a multiline edit. A single-line edit follows the active theme's OS generation: Classic and XP ignore it (the key is documented for multiline edits; comctl32 v5/v6 on XP), Vista's EDIT supports it. macOS uses Command+A everywhere. | The Edit control's documented keyboard interface lists Ctrl+A only for multiline edits; Vista's `EDIT` added single-line select-all; `EM_SETSEL` | fixed | `ed_006_ctrl_a_is_ignored_before_vista`, `ed_006_vista_ctrl_a_selects_all_in_a_single_line_edit` |
| ED-007 | The caret blinks only in the focused control of the active window. | The system caret (`CreateCaret`/`ShowCaret`) shown on `WM_SETFOCUS` and hidden on `WM_KILLFOCUS` | pass | `ed_007_the_caret_blinks_only_when_focused` |
| ED-008 | Right-clicking an edit control, or pressing the Apps key/Shift+F10, shows the system EDIT menu at the pointer or the caret: Undo, Cut, Copy, Paste, Delete, Select All. Undo needs undo history; Cut/Copy/Delete need a selection; Paste needs clipboard text; Select All needs text that is not all selected; read-only keeps Copy and disables Cut/Paste/Delete. An app-set menu on the widget replaces it. | `WM_CONTEXTMENU`, the system edit control's built-in menu and `WM_COMMAND` ids | fixed | `ed_008_edit_context_menu_and_enabled_states`, `ed_008_undo_is_enabled_only_with_history`, `ed_008_selection_enables_cut_copy_and_delete`, `ed_008_paste_needs_clipboard_text`, `ed_008_read_only_disables_editing_items`, `ed_008_memo_has_the_same_menu`, `ed_008_menu_commands_act_on_the_edit`, `ed_008_keyboard_opens_at_the_caret`, `ed_008_app_menu_replaces_the_builtin_one` |

## Lists, trees and combos

| ID | Rule (Win32/VCL behaviour) | Source | Status | Test |
|---|---|---|---|---|
| LS-001 | Typing a letter in a list selects the next row starting with it, wrapping; letters typed within the timeout extend the prefix, so "bl" picks Blueberry after Banana. A pause starts a new search after the current row. | List box `WM_CHAR` incremental search (`LB_...`); the list view documents its interval as one second; VCL `TListBox` | fixed | `ls_001_type_ahead_builds_a_prefix_and_times_out` |
| LS-002 | Home selects the first row and End the last one. | `WM_KEYDOWN` `VK_HOME`/`VK_END`, `LB_SETCURSEL` | pass | `ls_002_home_and_end_select_the_ends` |
| LS-003 | PageDown selects the bottom row of the current page first, then moves a page further; PageUp is the mirror and stops at the top of the page. | `WM_KEYDOWN` `VK_NEXT`/`VK_PRIOR`, `LB_SETCURSEL`/`LB_SETTOPINDEX` | pass | `ls_003_page_keys_go_to_the_page_edge_then_a_page` |
| LS-004 | In a multi-select list Ctrl+arrow moves the focus rectangle without changing the selection. | `LBS_EXTENDEDSEL`, `WM_KEYDOWN` with Ctrl | pass | `ls_004_ctrl_arrows_move_the_caret_alone` |
| LS-005 | In a multi-select list Ctrl+Space toggles the selection of the focus rectangle's row. | `LBS_EXTENDEDSEL`, `WM_KEYDOWN` `VK_SPACE` with Ctrl | pass | `ls_005_ctrl_space_toggles_the_caret_row` |
| LS-006 | A tree expands with Right or `+`, collapses with Left or `-`, moves to the parent with Left on a leaf, and `*` expands the selected node and all its descendants. | `TVS_HASBUTTONS`, `TVM_EXPAND`, the tree view's keyboard interface; VCL `TTreeView` | pass | `ls_006_tree_keys_expand_collapse_and_expand_all` |
| LS-007 | Typing letters in a tree searches the visible labels incrementally, building a prefix until the timeout; a new search starts after the selected row. | `TVS_...` keyboard search, `TVM_GETISEARCHSTRING`/the tree view's incremental search | fixed | `ls_007_tree_type_ahead_builds_a_prefix` |
| LS-008 | F4 toggles a combo box's drop-down list; Alt+Down opens it. | `WM_KEYDOWN` `VK_F4`, `WM_SYSKEYDOWN` Alt+Down, `CBN_DROPDOWN` | pass | `ls_008_f4_and_alt_down_open_the_combo_list` |
| LS-009 | Esc closes the drop-down without changing the selection or the text typed into the field. | `WM_KEYDOWN` `VK_ESCAPE` in the drop list (`CBN_SELENDCANCEL`) | fixed | `ls_009_escape_closes_the_combo_without_change` |
| LS-010 | With the list closed the Up and Down arrows step the selection and report it. | `WM_KEYDOWN` `VK_UP`/`VK_DOWN`, `CBN_SELCHANGE` | pass | `ls_010_closed_combo_arrows_change_the_selection` |

## Menus

| ID | Rule (Win32/VCL behaviour) | Source | Status | Test |
|---|---|---|---|---|
| MN-001 | Alt or F10 highlights the menu bar; Down opens the highlighted item's menu. | `WM_SYSKEYDOWN` `VK_MENU`/`VK_F10`, the menu loop | pass | `mn_001_alt_or_f10_enters_the_menu_bar` |
| MN-002 | Alt pressed and released alone toggles the menu bar's highlight on and off. | `WM_SYSKEYUP` `VK_MENU`; the menu loop's `VK_MENU` handling | pass | `mn_002_alt_alone_toggles_the_menu_bar` |
| MN-003 | The arrow keys wrap around within a popup and along the menu bar. | `WM_KEYDOWN` in the menu loop (`TrackPopupMenu` keyboard navigation) | pass | `mn_003_menu_arrows_wrap` |
| MN-004 | Esc closes one menu level: a submenu first, then the popup (returning to the highlighted bar item), then the bar highlight. | `WM_KEYDOWN` `VK_ESCAPE` in the menu loop | pass | `mn_004_escape_closes_one_level` |
| MN-005 | An item's underlined letter runs it; a bar item's unique Alt+letter opens its menu; several matches in an open popup cycle the highlight. | `WM_MENUCHAR`, menu-loop mnemonics | pass | `mn_005_menu_mnemonics_choose_items` |
| MN-006 | Pressing on a menu-bar item, dragging down into its menu and releasing on an item runs that item. | The menu loop's `TrackPopupMenu`-style capture: `WM_LBUTTONDOWN` on the bar, `WM_MOUSEMOVE`, `WM_LBUTTONUP` on the item | pass | `mn_006_press_drag_and_release_on_an_item` |
| MN-007 | Pressing outside an open menu closes it without running an item. | `WM_LBUTTONDOWN` outside the tracked popup | pass | `mn_007_clicking_outside_closes_without_activating` |
| MN-008 | Alt+letter with several dialog controls sharing the letter moves the focus to the next one without activating it; a unique letter still activates. Proxy mnemonics (labels) keep their first match. | `WM_SYSKEYDOWN`/`WM_SYSCHAR`, the dialog manager's accelerator search; VCL accelerator lookup | fixed | `mn_008_duplicate_dialog_mnemonics_cycle_without_activating` |
| MN-009 | Alt+letter with several menu bar items sharing the letter cycles the bar highlight without opening a menu; Enter then opens the highlighted one. | `WM_MENUCHAR`, the menu loop's mnemonic handling | fixed | `mn_009_duplicate_bar_mnemonics_cycle_without_opening` |
| MN-010 | A disabled item can be reached by the arrows (and hover) and stays highlighted, but Enter or a mnemonic does not activate it. | `WM_KEYDOWN` in the menu loop; grayed items keep the highlight | pass | `mn_010_disabled_items_highlight_but_do_not_activate` |
| MN-011 | Left and Right in an open menu move to the previous/next menu bar item, wrapping at the ends. | `WM_KEYDOWN` in the menu loop | pass | `mn_011_left_and_right_move_between_bar_menus` |
| MN-012 | Right on a submenu item opens its submenu. | `WM_KEYDOWN` in the menu loop, `TrackPopupMenu`-style submenu navigation | pass | `mn_012_right_opens_a_submenu_item` |
| MN-013 | Hovering a submenu item opens its submenu after `SPI_GETMENUSHOWDELAY` (400 ms). | The menu loop's timer, `SPI_GETMENUSHOWDELAY` | pass | `mn_013_submenu_opens_after_the_menu_show_delay` |
| MN-014 | A submenu stays open while the pointer moves diagonally toward it, even after briefly leaving the parent menu. | The menu loop's menu-show delay (as `TrackPopupMenu`) | pass | `mn_014_diagonal_move_keeps_the_submenu_open` |
| MN-015 | Menu shortcuts run after a focused text control's editing keys by default. With `FormBuilder::accelerators_first(true)` the form's menu shortcuts and `on_key` handler run first, like `TranslateAccelerator`; plain typing and the clipboard/select-all keys (`Ctrl/Cmd+A/C/X/V`, Shift+Delete, Ctrl+Insert, Shift+Insert) stay local, and the control's own undo still runs when no accelerator matches. | `TranslateAccelerator` before `DispatchMessage`; EDIT's `WM_KEYDOWN` clipboard/undo keys | fixed | `mn_015_accelerators_first_routes_undo_but_keeps_clipboard_local` |

## Mouse

| ID | Rule (Win32/VCL behaviour) | Source | Status | Test |
|---|---|---|---|---|
| MO-001 | A widget that starts a drag keeps the pointer until the button is released, so a scroll bar's thumb and a track bar's slider follow it outside their bounds. | `SetCapture`/`ReleaseCapture` on `WM_LBUTTONDOWN`/`WM_LBUTTONUP`; VCL `OnMouseDown` capture | pass | `mo_001_drags_keep_the_mouse_captured` |
| MO-002 | A held scroll-bar arrow repeats after an initial delay (200 ms), then at the repeat rate (50 ms). | The scroll bar's auto-repeat `WM_TIMER`; Wine's `SCROLL_...` timings | pass | `mo_002_scroll_arrow_auto_repeat_timing` |
| MO-003 | One wheel notch scrolls the system's "lines per notch" setting, 3 by default. | `WM_MOUSEWHEEL`, `SPI_GETWHEELSCROLLLINES`; `Ui::set_wheel_lines` overrides it app-wide | pass | `mo_003_the_wheel_scrolls_three_lines` |
| MO-004 | A second press within 500 ms and inside the 4 px double-click rectangle of the first is a double click. | `GetDoubleClickTime`, `SM_CXDOUBLECLK`/`SM_CYDOUBLECLK` | pass | `mo_004_double_click_time_and_distance` |

## Gaps

None. ED-008 (the system edit context menu) closed the catalogue's last gap; its tests are
listed in the Edits table.

## Notes on the fixes

- **Group boundaries (KB-004, KB-005).** `Base` gained a `start_group` flag (Win32's
  `WS_GROUP`) and the plain-arrow navigation now walks the tab order only from the previous
  group start to the next. The checked-radio tab-stop rule uses the same range, so two radio
  groups on one parent no longer collapse into one. `Tab` is unchanged and still crosses
  groups.
- **Mouse-used cue hiding (FC-001, FC-003).** A mouse press in the client now clears the
  form's `UISF_HIDEFOCUS`/`UISF_HIDEACCEL` state in one place, the pointer-press path; a
  programmatic `ui.focus` is not a keyboard cue. Existing snapshots were unchanged because
  the tests that click before snapshotting had not shown the cues.
- **Triple click (ED-005).** `EditText::select_line` selects `line_bounds` plus the trailing
  `\n`, so typing replaces the whole line; single-line `Edit` still selects all.
- **Ctrl+A (ED-006).** The single-line `Edit` now follows the active theme: Classic and XP
  ignore Ctrl+A, Vista's EDIT selects all. macOS Command+A still selects all, and multiline
  `Memo` is unchanged. The theme's generation is read from its name (`Vista Aero Basic`).
- **Built-in text menus (ED-008).** `Edit` and `Memo` implement `WidgetImpl::context_menu`
  with the system EDIT menu and act on its commands through `menu_command`, so no app
  message is needed. A widget menu set with `Ui::set_widget_context_menu` replaces it, and a
  form-level `on_context_menu` still takes precedence, as before. Right clicks open at the
  pointer; the Apps key and Shift+F10 use the caret (or the widget's centre without one).
  Paste is enabled from a clipboard read made just before the menu opens; the web's
  asynchronous clipboard leaves it enabled and a paste from an empty clipboard does nothing.
- **Duplicate mnemonics (MN-008, MN-009).** Controls sharing a click mnemonic cycle the
  focus without clicking; menu bar items sharing a letter cycle the highlight without
  opening a menu. Labels and group boxes keep their `FocusNext` action, so a label whose
  letter a control also uses still moves the focus.
- **Incremental search (LS-001, LS-007).** `ListCore` (list boxes, combo dropdowns, list
  views) and `TreeView` keep the typed prefix and the row it started after for one second.
  A later letter starts a new search after the current row. The rows are searched from the
  stored start so a growing prefix can move backwards to a better match.
- **Esc in a combo (LS-009).** `ComboBox` remembers the field's text when the list opens and
  restores it on a cancelled close, as well as the selection.
- **Esc order (KB-013).** `Ui::key_event` no longer intercepts plain Esc before the focused
  widget. The widget's `key` runs (so `Edit::on_escape`, `Memo::on_key`, an open combo and
  the grid/tree editors see it), then the form's `on_key`, and only if neither handles it
  does `VK_ESCAPE` click the form's cancel button; widgets whose `Wants::all_keys` opts out
  still keep the old no-cancel behaviour. Menus, drags and ancestor `dialog_key` handlers
  still see Esc first.
- **Accelerator priority (MN-015).** `FormBuilder::accelerators_first(true)` offers the
  form's menu shortcuts and `on_key` handler before a focused text control (`Edit`, `Memo`,
  `SpinEdit`, a drop-down combo or an inline grid/tree editor) for accelerator keys, skipping
  plain typing and the clipboard/select-all keys so copy, cut, paste, select-all and typing
  stay with the control. With the flag off, the existing order is unchanged, and with it on
  an unmatched Ctrl+Z still reaches the control's local undo.
- **Deterministic browser screenshots.** `Ui::set_caret_blink(false)` keeps the caret visible
  instead of blinking; the notebook web example honours a `?noblink` query so its Playwright
  snapshots cannot catch the caret in either half of the blink.

## macOS

- **ED-006.** macOS uses Command+A everywhere, including single-line edits under Classic
  and XP; Ctrl+A is not the select-all shortcut there.
- **ED-008.** The edit shortcuts and the context menu's Select All use the platform command
  modifier, so the Memo menu test selects all with Command+A on macOS.
- **MN-005.** Option+letter types in a focused text box instead of opening a menu bar item;
  F10 then the mnemonic letter opens the menu bar item on macOS.
- **MN-010.** On macOS the menu is entered with F10 then the mnemonic letter; the disabled
  item still highlights but does not activate.
- **MN-011.** On macOS the bar menus are opened with F10 then the mnemonic letter; Left and
  Right still move and wrap between them.
- **MN-012.** On macOS the submenu is opened with F10 then the mnemonic letter; Right still
  opens the submenu item.

## Derived and deliberate differences

- The incremental-search pause is one second (the interval the list view documents); the list
  box's own interval is not documented, and Wine's Windows test only establishes that it is
  short. One second is used for every list-like control.
- The double-click rectangle is treated as 4 px on each axis, so a second press up to 2 px
  away on an axis is a double click. This matches `SM_CXDOUBLECLK` = 4, the width of the
  rectangle centred on the first click.
- Windows XP's single-line Ctrl+A behaviour comes from the documented keyboard interface
  (multiline only) and Vista's from the EDIT control's later select-all support; the catalogue
  does not boot a VM to re-measure it.
- On macOS the editing shortcuts follow the platform: Command+A selects all even in a
  single-line edit, and Option+letter types instead of acting as a mnemonic in a text box
  (DESIGN.md §10).
