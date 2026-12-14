# Gaps in Bevel Setup

The example is complete enough to exercise the widgets it was written for. These are the
places where it deliberately stops, or where bevel's current API shaped the demo.

## The installation

- **Nothing is installed.** The wizard writes no files, changes no registry values and starts
  no services. Every file path, feature size, drive volume and destination folder is sample
  data chosen to exercise the dialogs; the progress timer only advances the bar.
- **No rollback or repair mode.** There is no uninstall entry, maintenance wizard, repair,
  modify or resume after a reboot. Cancel closes the wizard rather than removing installed
  files, because there are none.
- **The launch check box does not launch anything.** Finish logs that the program would start
  and closes the dialog; there is no separate process to start from the browser build.

## The Custom Setup page

- **The tree has one level of subfeatures.** Examples is a parent with Hello Window and Mapper
  below it. The drop-down's "and all subfeatures" and "not available" entries apply to that
  whole subtree; a parent's own state is not derived from its children when they are changed
  individually, and there is no third level.
- **Each drive glyph is a 16×16 `Canvas` button over the tree's node image.** `TreeView` has no
  embedded button or per-row widget; the example overlays one small canvas per visible row and
  positions it from the theme's tree metrics and the row's depth. Because the tree has six rows
  and does not scroll, the overlay stays aligned; a long scrolling tree would need a different
  approach.
- **The glyph is redrawn by rebuilding the tree node list.** bevel's `TreeView` has no
  `set_image` setter, so a state change clears and re-adds the roots and subfeatures and
  restores the selection. Expansion, scroll position and per-node state would need more care
  in a real feature model.
- **The feature menu uses bevel's flat command-bar style.** Item images are drawn by the flat
  2002 menu path; the native menu painter ignores `MenuItem::image`, so the drop-down opts the
  app into that style. The three items carry original drive, drive-with-subfeatures and red-X
  icons and no check marks, as Windows Installer's feature menu did; the node glyph is the only
  state indicator.
- **The folder dialog is the example's own.** bevel has no folder-browser common dialog (its
  File dialog is file-oriented), so `Change...` opens a small original "Change Current
  Destination Folder" form with a folder list, a folder-name edit and OK/Cancel. There is no
  drive tree, New Folder button or network browse.
- **The Disk Space dialog is static sample data.** It lists three made-up drives and the
  current total required; it does not measure free space, resolve per-drive feature
  destinations, or change a feature's destination.

## The wizard shell

- **The theme cycle is hidden.** A wizard has no menu bar, so Ctrl+Shift+T uses the form-level
  key handler added for this example; there is no visible View menu, toolbar or options dialog.
  The command line (`--theme=`), `BEVEL_SETUP_THEME` and the browser's `?theme=` query set the
  starting theme.
- **The left graphic is generated, not a bitmap asset.** It is a runtime gradient with an
  abstract disc and white wordmark. The historical wizards used a 164 px product bitmap; this
  demo keeps the proportions and draws original primitives so no product artwork is copied.
- **The banner art is 48×48 and shared per page kind.** There is no per-page animation, and the
  banner title is one bold face rather than a separate larger display face (bevel's `Canvas`
  text uses the active UI strike).
- **Pages are separate `Panel`s, not a `PageControl`.** The wizard's navigation row and page
  order are app state; this keeps the Welcome/Finish left panel and the interior banners
  independent. A `PageControl` would add tabs the wizard should not have.
- **The dialog's client area differs by theme.** The outer window is always 503×385; Classic
  has a 497×360 client, XP 497×353 and Vista 487×349. Anchors keep the button row, separators
  and the left panel on the client edges.
