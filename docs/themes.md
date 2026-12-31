# Theme reference measurements and appearance parity

This document records the durable reference measurements for Classic, XP and Vista, the
measurement method, and the widget-by-widget appearance parity matrix. The theme data model,
atlas recipes and recoloring rules are in [DESIGN.md](../DESIGN.md) §7.

This part records the durable reference measurements and the measurement method behind the
Classic, XP Luna and Vista Aero Basic looks: what was measured, where it came from, and which
details are derived rather than seen. The theme data model, parts and states, per-pixel role
map and recoloring formula, atlas-gen recipe format, and the original-art rule are in
`DESIGN.md` §7; widget behavior rules are in `docs/behavior.md`; the VM capture workflow is in
`docs/testing.md` §5. The per-widget appearance parity matrix and ranked gap worklist follow in
the second half of `docs/themes.md`.

All positions and sizes are logical pixels at 96 DPI unless noted. **Measured** means a pixel
count, color or run read from a lossless PNG capture; **estimated** means read from a JPEG or a
visibly scaled screenshot; **derived, not seen** means constructed from measured neighbors, the
scheme palette, another theme or documented Win32/VCL behavior with no matching lossless
capture.

## 1. Method and sources

### Measurement rules

- Measurements were made with Pillow 13.0.0 (in the untracked `target/reference/.venv`).
  Colors are 8-bit sRGB values exactly as stored in the PNG/JPEG.
- Crops were read with nearest-neighbor enlargement; numbers are pixel counts and runs, not
  estimates from a visual scale.
- JPEG values are marked estimated and were used only where no lossless screenshot existed.
  When a lossless VM capture covers the same widget it supersedes the JPEG estimate.
- Reference images are never committed. They stay untracked in `target/reference/` because
  they are Microsoft's images; only measurements and source descriptions are recorded. The
  untracked `target/reference/INDEX.md` holds the source URL, page title, date, pixel size,
  lossless/JPEG status and widget list of every captured image.
- **Original art is a rule, not a preference** (`DESIGN.md` §7.4): screenshots supply
  measurements only — colors, sizes, positions, gradient stops and shapes as numbers. Every
  part is drawn by `tools/atlas-gen` from primitives (rounded rectangles, gradients, bevels,
  ellipses, arcs, polygons, dotted rectangles, small glyph patterns). No pixel grid is
  transcribed or sampled from a reference; a primitive-drawn part that reads the same at a
  glance is preferred over a closer copied one.
- `atlas-gen --check` and its unit tests enforce the boundary: a `Pattern` is at most 16 cells
  wide or tall and has at most four distinct symbols; a gradient has at most eight stops.
  Shading must be primitives. An audit classified glyphs (class a) separately from transcribed
  shading, bevels, faces and antialiasing (class b); every class (b) item was redrawn from
  primitives and any class (a) glyph with antialiasing colors was simplified.
- The role map has at most 255 one-based roles, so an art decision occasionally chooses the
  nearest existing role or retires an unused role instead of adding one. Measured per-scheme
  details that would need extra role slots are recorded below.
- The fidelity harnesses `xp_fidelity`, `vista_fidelity` and `lookalike` render real windows
  and part sheets, crop the untracked references, and print per-region mean/max per-channel
  error. They guide the work and are not acceptance gates for faces and glyphs.
  `BEVEL_XP_REFERENCE` / `BEVEL_VISTA_REFERENCE` override the reference directory;
  `BEVEL_VM_REFERENCE` / `BEVEL_LOOKALIKE_OUT` drive the whole-window lookalike comparison.
- A stretched 9-slice region may use a non-integer scale on an axis only when its texels are
  constant along that axis; otherwise the scale must be an integer multiple and the glyph is a
  separate `sizing: TrueSize` part drawn unscaled at an integer, floored center. Focus
  rectangles are never theme art: every focus ring is drawn as Win32's 1-on/1-off
  `DrawFocusRect` dots. Smooth progress bars use a dedicated part with fixed 7-pixel dark end
  caps so the caps survive the stretch.

### Lossless VM captures

The primary reference for XP and Vista is a QEMU/KVM guest captured at **800×600, 32-bit,
96 DPI, QXL XPDM**. XP is Service Pack 3 (Luna Blue by default plus a Windows Classic-style
set); Vista is Service Pack 2 with the Aero Basic theme. Captures live under
`target/reference/vm/{xp,vista,xp-classic}/` and are never committed.

- **XP SP3 Luna Blue** (`target/reference/vm/xp/`): `01-notepad`,
  `02`/`03` Notepad File/Format menus, `04`–`06` Mouse Properties and Pointer Options,
  `08-display-appearance`, `11`/`12` Olive menus, `13`–`15` Olive mouse dialogs,
  `17`/`18` Silver menus, `19`–`21` Silver mouse dialogs, `22-explorer`, `23-message-box`,
  `24-date-and-time`, `25-run-dialog`, `26-wordpad`, `30-notepad-edit-menu`,
  `31-regedit-tree` (Classic scheme), `32-wordpad-toolbar`, `33`–`35` Classic-scheme
  dialogs, `40`/`41`/`42`/`44`–`46` Notepad frame, scheme, close hot/pressed and maximized
  states, `47-wordpad-tooltip-new`, `50`/`51`/`53` Find/Replace/Open, `60`–`62` Classic
  Find/Replace/Open, `63`–`71` tree/list/header parity, `72`–`84` controls/toolbars/tabs,
  `85`–`102` radio buttons and inactive frames.
- **XP SP3 Windows Classic style** (`xp-classic/`): `01`–`08`, `23`–`25`, `30`–`35`, `47`;
  `01`–`32` use Windows Standard (`d4d0c8` face, `0a246a`→`a6caf0` caption, `404040` dark
  shadow), `33`–`35` use Windows Classic (`c0c0c0` face, `000080`→`1084d0` caption, black
  dark shadow).
- **Vista SP2 Basic** (`target/reference/vm/vista/`): `01-notepad`, `02`/`03` Notepad menus,
  `04`–`06` Mouse Properties/OK hover/Pointer Options, `09-window-color-appearance`,
  `10-explorer-computer`, `11-message-box`, `12-date-and-time`, `13-date-time-time-field`,
  `14-run-dialog`, `15-wordpad`, `17`–`19` menu hot/popup, `40`–`48` Notepad active,
  close normal/pressed, caption hot/pressed, maximized/inactive, `49-wordpad-tooltip-new`,
  `50`–`52` combo states, `53`–`55` scroll bars, `60-notepad-open-new-file-dialog`,
  `61`–`69` tree/list/header parity, `70`–`80` controls/toolbars/tabs, `81`–`85` radios.

### Archived screenshot set

The archived GUIdebook/Wikimedia/archive.org set in `target/reference/{xp,vista}/` supplied
the first measurements; later VM captures refine or supersede it where they overlap. All
entries are exact PNGs unless marked **JPEG — estimated** or **scaled — colors only**.

| Key | File | Key | File |
|---|---|---|---|
| `xp-notepad` | `xp/xp-notepad.png` | `xp-wordpad` | `xp/xp-wordpad.png` |
| `xp-explorer` | `xp/xp-explorer.png` | `xp-display-themes` | `xp/xp-display-themes.png` |
| `xp-display-settings` | `xp/xp-display-settings.png` | `xp-cpl-keyboard` | `xp/xp-cpl-keyboard.png` |
| `xp-cpl-mouse` | `xp/xp-cpl-mouse.png` | `xp-open-file` | `xp/xp-open-file.png` |
| `xp-about` | `xp/xp-about-notepad.png` | `xp-font` | `xp/xp-font-selector.png` |
| `xp-start-settings` | `xp/xp-start-menu-settings.png` | `xp-msgbox` | `xp/xp-msgbox-virtualbox-warning.png` |
| `xp-install-languages` | `xp/xp-progress-install-languages.png` | `xp-desktop-full` | `xp/xp-desktop-full.png` |
| `xp-luna-blue` | `xp/xp-bw-WindowsXP-5.1.2600rtm-blstartmenu.png` | `xp-luna-olive` | `xp/xp-bw-WindowsXP-5.1.2600rtm-oglstartmenu.png` |
| `xp-luna-silver` | `xp/xp-bw-WindowsXP-5.1.2600rtm-slstartmenu.png` | `vista-basic` | `vista/vista-WindowsVista-6.0.6002.18005sp2-BasicTheme.png` |
| `vista-explorer` | `vista/vista-explorer-aerobasic.png` | `vista-about` | `vista/vista-homebasic-rtm-5.png` |
| `vista-welcome` | `vista/vista-homebasic-rtm-3.png` | `vista-start` | `vista/vista-homebasic-rtm-4.png` |
| `vista-start-power` | `vista/vista-homebasic-rtm-6.png` | `vista-msgbox` | `vista/vista-search-online-dialog.png` |
| `vista-active-inactive` | `vista/vista-aero-basic-active-inactive.png` (**scaled — colors only**) | `vista-rtm-corner` | `vista/vista-rtm-basic-gui.png` |
| `vista-5466` | `vista/vista-basic-5466.png` (Beta 3) | `vista-start-5259` | `vista/vista-startmenu-basic-5259.png` (Beta 2) |
| `vista-install` | `vista/vista-installation.png` | `vista-appearance` | `vista/vista-appearance-settings.jpg` (**JPEG — estimated**) |
| `vista-apps` | `vista/vista-apps-basic-2006.jpg` (**JPEG — estimated**) | `vista-window-color` | `vista/vista-window-color.jpg` (**JPEG — estimated**) |

The XP entries are GUIdebook captures except `xp-msgbox` and `xp-install-languages`
(Wikimedia), `xp-desktop-full` (GUIdebook), and the three `xp-luna-*` RTM Start-menu captures
(Betawiki archive). Vista entries are Betawiki archive (`vista-basic`, `vista-explorer`,
`vista-5466`, `vista-start-5259`, `vista-install`), archive.org (the home-basic RTM shots),
Wikimedia (`vista-msgbox`, `vista-active-inactive`), helpwithwindows (`vista-rtm-corner`),
istartedsomething (`vista-apps`) and TechJourney (`vista-appearance`, `vista-window-color`).
Archived non-VM screenshots also supply the Classic reference: Windows 98/2000 captures and
the Windows XP Windows Standard/Classic appearance, plus archived 2002-era VS.NET 2002 and
C++Builder 5 tutorials and documentation for flat command bars, menu designer, design
surface, code insight, property editing, common dialogs, grid and component palette. Those
sources supply measurements and documented behavior only; no product art is copied.

### Scheme sets

| Theme | Schemes | Notes |
|---|---|---|
| Classic | Windows Standard, Windows Classic, Classic Dark | Drawn in code from Win32 system colors. `windows-standard.ron` / `Scheme::windows_standard()` is the Windows 2000/XP Standard scheme (face `d4d0c8`, caption `0a246a`→`a6caf0`, dark shadow `404040`, desktop teal `#008080`); `windows-classic.ron` / `Scheme::windows_classic()` is the older Classic scheme (face `c0c0c0`, caption `000080`→`1084d0`, black dark shadow, desktop blue `#3a6ea5`). Names match Windows; the default is Windows Standard. |
| XP | Luna Blue, Luna Olive Green, Luna Silver | The three measured schemes share geometry and differ only in color. A dark scheme reuses the same measured roles with derived values. |
| Vista | Aero Basic | The measured default and (initially) only Vista scheme; a dark scheme is derived from the same role map. No glass or invented alternates. |

Aero Basic is one entry in the classic Appearance list. The visible list shows, top to bottom:
Windows Aero, **Windows Vista Basic**, Windows Standard, Windows Classic, High Contrast White,
High Contrast Black, High Contrast #2; the list scrolls, so further high-contrast entries may
exist. The Personalization → Window Color and Appearance page offers the Aero **Glass**
colorization presets Default, Graphite, Blue, Teal, Red, Orange, Pink and Frost; these are
glass presets, not Aero Basic schemes, and are not used.

## 2. XP Luna Blue

### Frame, caption and caption buttons

| Measure | Value | Source | Exact? |
|---|---|---|---|
| Resizable frame width | **4 px** each side. Left outer → inner `(0,25,207)`, `(8,49,216)`, `(22,106,238)`, `(8,85,221)`; right and bottom inner → outer `(0,72,241)`, `(0,61,221)`, `(0,30,160)`, `(0,19,140)`. The `(127,157,185)` column just inside the frame is the Edit control's border, not the frame. | `xp-notepad` | exact |
| Fixed-dialog frame width | **3 px** blue gradient, no inner gray. Left `(8,49,216)`, `(22,106,238)`, `(8,85,221)`; right `(0,62,220)`, `(0,30,161)`, `(0,19,140)`; bottom `(0,72,241)`, `(0,30,160)`, `(0,19,140)`. | `xp-display-themes`, `xp-about` | exact |
| Caption height, resizable | **30 px** (rows 0–29, full width). Client origin is (4, 30). | `xp-notepad`, `xp-wordpad`, `xp-explorer` | exact |
| Caption height, fixed dialog | **29 px** (rows 0–28). Client origin is (3, 29). | `xp-display-themes`, `xp-about` | exact |
| Top corner rounding | Caption spans the full window width; rounded top corners are **hard-edged**, about radius 8: transparent at x 0–4 on row 0, 0–2 on row 1, 0–1 on row 2, x 0 on rows 3–4, full width by row 5 (mirrored right). A fresh VM Notepad frame (outer rect (45,59)–(642,467)) measures hard runs 5, 3, 2, 1, 0. | `xp-notepad`, `xp/42-notepad-active` | exact |
| Side bevels, fresh VM capture | Left `#0019cf #0831d9 #166aee #0855dd`; right `#0048f1 #003ddc #001ea0 #00138c`; bottom repeats the right bevel top-to-bottom. At the bottom corners the side band continues and the bottom band meets it along a 45° diagonal miter (first bottom row still shows the right-band columns, then rows take over one column at a time, outer row `#00138c`). Caption side borders rows 5–29 are an 11-column horizontal ramp from the row's edge role (`0018ab → 001abc → 0020c8 → 001fd2 → 0023d6 → 001acf` on Blue) into the row's body role. | `xp/42-notepad-active` | exact (miter shape partially derived) |
| Caption text left inset | **8 px** from the window left. | `xp-notepad` | exact |
| Caption text box | x 8–148, y 12–24: cap top y 12, **baseline y 21**, descender y 24; 10 px cap height, 13 px total text height. The 16 px cell sits at y 8 in a 30 px caption (y 7 in a 29 px fixed dialog, baseline y 20). | `xp-notepad` | exact |
| Caption drop shadow | **1 px** offset down-right; measured shadow pixels `(8,66,150)` … `(62,104,166)` depending on the gradient stop. The theme draws a derived 60% darkening of the caption body (`(0,51,137)` on Blue). | `xp-notepad` | exact shadow, derived role |
| Caption buttons | **21 × 21 px** at y 6–26; x 527–547, 550–570, 573–593 in the Notepad capture; **2 px gaps**; right edge 6 px from the window edge (fixed dialogs 5 px). | `xp-notepad` | exact |
| Button glyphs | Minimize 7 × 3 px at (532,19)–(538,21); maximize 11 × 11 px at (555,11)–(565,21); close 11 × 11 px at (578,11)–(588,21); restore is two overlapping 10 × 10 outlines; help is a 9 × 11 pattern. | `xp-notepad`, `xp/44-notepad-maximized` | exact |
| Button faces | Min/max face blue, close red: `(228,77,34)` / `(227,76,32)` at mid-button, highlights `(233,124,98)`; all have a 1 px white surround and an approximately 3 px corner radius. The active buttons use a diagonal glossy ramp through the top-left `(148,178,249)`, `(95,140,247)`, `(42,110,233)` to bottom-right `(0,58,185)`, with a 5-stop diagonal (`0.0`, `0.22`, `0.55`, `0.85`, `1.0`) and a softer mid-blue border. Close uses the red ramp `(236,141,114)` → `(228,95,62)` → `(170,35,0)`. | `xp-notepad` | exact |
| Caption text color | White `(255,255,255)` on the caption gradient. | `xp-notepad` | exact |

The active caption is stored as a measured per-row ramp (`caption_row_00`…`caption_row_29`) at
the window center: 30 rows for resizable windows, 29 rows for fixed dialogs. The fixed caption
drops one row per scheme (Blue's row 16, Olive's 14, Silver's 11); one atlas recipe cannot
drop a different row per scheme, so the fixed part uses Blue's mapping and Olive/Silver differ
by at most one ramp row. `atlas-gen` caps a gradient at eight stops, so the ramp is painted as
the rounded-rectangle's coarse fill plus four strip gradients (rows 0–7 inset to x 8…56 for
the 8 px corners, then full-width strips for rows 8–15, 16–23 and 24–29); every row is its
measured `#rrggbb`.

### Caption gradient stops (active Luna Blue, x = 300, rows top → bottom)

| Row | RGB | Row | RGB |
|---|---|---|---|
| 0 | `(0,88,238)` | 15–16 | `(0,85,234)` |
| 1 | `(63,151,255)` | 17 | `(0,88,238)` |
| 2 | `(43,144,255)` | 18 | `(0,91,242)` |
| 3 | `(3,114,255)` | 19 | `(0,90,245)` |
| 4 | `(3,101,241)` | 20 | `(0,96,249)` |
| 5 | `(0,92,233)` | 21 | `(1,100,249)` |
| 6 | `(0,88,230)` | 22–25 | `(2,106,254)` |
| 7–9 | `(0,84,227)` | 26 | `(0,101,253)` |
| 10–14 | `(0,85,229)` | 27 | `(0,96,252)` |
| | | 28 | `(0,77,227)` |
| | | 29 | `(0,67,207)` |

**Inactive caption (Luna Blue):** measured from the inactive My Computer window in
`xp-desktop-full`: highlight `(152,178,232)` / `(157,185,235)`, body `(121,150,222)` …
`(125,155,227)`, lower `(128,165,231)` / `(130,169,233)`, bottom `(122,147,223)`. A later
inactive-window preview measures body `#9db9eb → #7b97e0`, top `#98b2e8`. Inactive windows use
a dedicated lighter-blue frame art (`Window.Frame.ResizableInactive` / `FixedInactive`, with
`frame_inactive_*` roles and a measured bottom-band mid role) rather than the active frame.

**Maximized XP:** the caption is **26 visible rows** with square corners, no side/bottom
frame, buttons moved up 2 and in 3 from the right; the client starts at row 26. The measured
caption rows start `3e96ff 2c8aff 0370ff 0465f1 015ce9 005ae7` (theme rows close within one
channel step); a 3 px right border uses the nearest existing roles. The caption art is
redrawn to the visible 26 rows with no bands.

### Caption button states and inactive buttons

- Normal buttons are the measured diagonal ramp above. Hot close (`45`) is a diagonal plate
  `ffb3ab → a23726` with no dark red rim, a white X and a 1 px light surround; theme roles
  `ffb3ab`, `fb8a7a`, `e86552`, `a83a28`, with the top held for 6% before the diagonal.
- Pressed close (`46`) is `5a1d0d → bf3d1c` with no dark rim (`5a1d0d`, `a03216`, `b83b1b`,
  `bf3d1c`).
- Inactive buttons (`40`/`32`/`34`): minimize/maximize plates `bdccf0 → 5580ec` on the white
  surround; close plate `b29aa8 → af7589`. The theme uses `caption_inactive_light →
  caption_inactive_edge` and `caption_button_inactive_top/bottom` for close; the
  `bdccf0` top is approximated by `caption_inactive_light`.
- Hot/pressed caption buttons in Olive/Silver reuse the measured Blue red-plate family; no
  Olive/Silver close hover/press capture exists. Inactive close plates were derived as a 50/50
  blend of each scheme's close top and inactive caption (within 2 per channel of Blue).

### Controls

Measured values below are the durable Luna Blue reference; later VM measurements refine
specific controls where noted.

| Measure | Value | Source | Exact? |
|---|---|---|---|
| Push button height | **21 px** in 404×455 dialogs (Display Properties OK/Cancel); **22 px** including the bottom shadow on the About dialog's OK. | `xp-display-themes`, `xp-about` | exact |
| Push button | Measured 73 × 21: 1 px dark border `#003c74`; face ramp 255→252→246→240→236 with two gray inner-bottom rows 226 and 214; an outer glow **outside** the 73 × 21 box (`#dcd6c2`/`#fafaf6` top/bottom, about `#eae7d9`) drawn as `Button.PushButton.Halo` one pixel inflated. Face stops: 0/0.10 white, 0.17 `#fcfcfb`, 0.31 `button_face_top` shade 249, 0.78 `#f0f0ea`, 0.87 `#ecebe6`, 0.92 `#e2dfd6`, 0.97 `#d6d0c5`. | `xp-display-themes`, VM dialogs | exact |
| Default button | 1 px dark border, then two 1 px light-blue rings, then the normal face. Outer ring top `(206,231,255)` / `#cee7ff` → bottom `(137,173,228)` / `#6982ee`; inner ring `(188,212,246)` / `#bcd4f6` → `(105,130,238)` / `#89ade4`; the face's last row is `#ebebe5`. The four rounded outer corner pixels are a border/dialog-face blend. | `xp-display-themes` | exact |
| Focused button | Same two blue rings as Default plus the dotted focus rectangle. | `xp-display-themes` | exact |
| Disabled button | Flat face `(245,244,234)` with `(201,199,186)` border and `(161,161,146)` text (`#f5f4ea` / `#c9c7ba` on Blue/Olive; Silver `#f1f1ed` / `#c4c3bf`); no gradient. | `xp-display-themes` (Apply) | exact |
| Hot button | Derived: no measured reference (the hover captures hover a disabled Apply). Normal face with a two-ring warm ramp, outer `(255,240,207)` → `(253,216,137)` (`#fff0cf → #f8b019`), inner `(248,179,48)` → `(229,151,0)` (`f8b330 → e59700`), inside the same dark border. | — | derived |
| Pressed button | Derived: no ring, darker top-to-bottom face `(220,220,211)` → `(234,234,228)`; Blue shared Classic gray `dcdcd3 → eaeae4`; Olive `dedfcb → f0edda`, Silver `ddddd5 → c8c7d9` (ratios applied to each measured face). | — | derived |
| Checkbox | **13 × 13 px**; 1 px `#1c5180` border, square corners; diagonal face `#dcdcd7` → `#ffffff` (stops 0.20/0.73); label content left **15 px** (13 px box + 2 px core gap; useful ink starts 1 px later because of left bearing); label glyph height 13 px. Checked mark is a flat `#21a121` (33,161,33) in all three schemes, not a three-tone ramp. | `xp-cpl-mouse`, VM `06`/`15`/`21` | exact |
| Radio button | **13 × 13 px**, 48-point superellipse layers; normal border `#215481`, diagonal inner face `#e0e0db` → `#fdfdfc`. Checked dot is a 5 × 5 glossy green orb (top-left `#4dcb4a`, mid `#2eb32b`, bottom-right `#168f17`, soft cream-blended halo `#abdfa3 → #94c388` and 1 × 1 corner cells `#dae0ce`). Hot: blue border, tan/ochre rim, yellow→orange ring, `#f1efdf` cream center; pressed: `#b7b7ad` → `#edebdb` face. Disabled is derived (shares checkbox disabled roles). | `xp/85`–`xp/89`, `xp/90`–`xp/96` | exact |
| Checkbox states | Hot (unchecked/checked): blue `#1c5180` border, 2 px orange diagonal ring `#fff0cf → #f8b019`, normal cream→white center, green tick `#21a121`. Pressed: full 11 × 11 gray-beige diagonal face `#b0b0a7 → #e3e1d3`, no light center or yellow ring; tick for checked. Disabled is derived: draws the unchecked part and overlays a small text-colored dither. | `xp/72`–`xp/84` | exact |
| Edit height | **23 px** (Keyboard Properties test box): 1 px border `(127,157,185)` (`#7f9db9`), white interior, text left inset 4 px (XP content margin). Focused/hovered field keeps the normal border; selection/caret use scheme colors. | `xp-cpl-keyboard` | exact |
| Combo box | **22 px** (Open dialog): 1 px border `(127,157,185)`, text left inset 4 px, drop-arrow button 15 px wide (XP manifest `combo_button_width: 15`; 15 × 17 TrueSize 2-D art in later pass: 1 px white inset top/right/bottom, `e1eafe → cad8f9 → b0c5f2`, 9 × 6 chevron 6 px down). Resting button colors are per-scheme (see the Olive/Silver table); the open list keeps the resting art. Drop button is the measured light-blue gradient `(202,216,249)` → `(176,197,242)` on Blue, arrow `(77,97,133)`. | `xp-open-file`, `08`, `30`–`35` | exact |
| Tabs | Unselected **19 px** (y 38–56); selected **21 px** (y 36–56; 2 px higher). Selected top has three orange rows: `#e68b2c` then two `#ffc83c` before the `#fcfcfe` face; side borders are page border `#919b9c` (not the warm unselected `#91a7b4`). Unselected ramp is white for four rows, `#f8f8f6` at row 7, `#f0f0eb` near the bottom, `#ecebe6` last row; first unselected tab has rounded top corners, gray 1 px border and a 1 px light halo, no halo on the first tab. Caption content left **8** / top 2 (measured ink at x+9); selected tab width is text + 10 px (`tab_pad` 5). Selected tab overlaps 2 px and paints over the page top border. | `xp-display-themes`, VM `13`/`19` | exact |
| Tab page | XP page is a white-to-face vertical ramp `#fcfcfe → #f4f3ee` (painted by `fill_gradient_v` from `tab_pane_face`/`tab_pane_bottom`, not a stretched 9-slice); `Tab.Pane.Normal` is the 1 px `#919b9c` border plus XP's 2 px right/bottom 3D shadow `#d0cebf`/`#e3e0d0` (`#e3e3df` on Silver); the pane's bottom border lands three rows above the control's bottom. | VM dialogs | exact |
| Vertical scrollbar | **17 px** wide (Notepad x 577–593) including 1 px outer edges. Enabled scroll boxes from `xp-font-selector` are 17 px wide: enabled arrow/thumb face is light blue-white `(230,238,252)` → `(175,197,244)`, 1 px white inner border, mid-blue bottom line `(124,159,211)`, arrow glyph `(77,97,133)`, gripper alternating `(238,244,254)`/`(140,176,248)`, track `(238,237,229)` edges and near-white `(243,241,236)` → `(254,254,251)` interior. Note the Notepad bar is **disabled** (flat gray face/border/arrows). Enabled arrows: 17 × 17 boxes, 9 × 6 chevron; thumb 17 × 22 measured (17 × 11 fixed ends in later pass), gripper 7 × 8 (horizontal 7 × 6) with light ridges one pixel left of dark; thumb edges `(238,237,229)` / `(196,196,175)`. | `xp-notepad`, `xp-font-selector`, `08` | exact (hot/pressed derived) |
| Menu bar | **19 px** face (rows 30–48) + 1 px white + 1 px `(172,168,153)` separator = 21 px total; text baseline y 42, left margin 10 px; item-to-item gap 13–14 px; **item padding 6 px each side**. Explorer menu bar is **22 px** (y 30–51), text left margin 14 px. The bar ends at the item line (`menu_bar_extra: 0`). | `xp-notepad`, `xp-wordpad`, `xp-explorer` | exact |
| Toolbar | WordPad toolbar rows **28 px** each (29 px including the 1 px separator); Explorer command bar **40 px**; address bar **22 px**. Toolbar face `(236,233,216)`. Buttons flat at rest; only Hot/Pressed/Checked draw a frame. | `xp-wordpad`, `xp-explorer` | exact |
| Status bar | **20 px** (y 380–399); text left inset 6 px; glyph box y 387–397. | `xp-wordpad` | exact |
| List row height | **13–14 px** (Font dialog listbox pitch 13, 14, 12, 13, 14); text inset from metrics; rows take the role face's 13 px cell. | `xp-font` | exact |
| Tree row height | Early Explorer navigation pane measured about **20 px**; the later Explorer widget measurement sets XP's `tree_row_height` to **18 px** (Vista also 18, Classic 16 fallback), indent 19 px, 9 × 9 tree boxes. | `xp-explorer`, `xp/22-explorer` | exact (later 18 px value) |
| Header | **18 px** high; normal face `#ebeadb`, right border `#c7c5b2`, square; hot face `#faf8f3` with 1 px orange bottom ramp `#f9cc68 → #f8a900 → #de9600` (single role `#f2a100`); pressed face `#dedfd8`, border `#c7c5b2`; sort arrow in XP is a 7 × 4 solid triangle at the right edge, vertically centered. | `xp/67`–`xp/71` | exact |
| Track bar | Early channel **3 px** measured; later VM channel is **4 rows**: `#9d9c99` top, `#f2f1e9` face, `#f0ede0` fill, white bottom. Thumb is **11 × 21** (11 × 20 pointer) with near-white face `(243,243,239)`, steel left edge `(181,196,205)`, right bevel `(220,220,217)` and `(195,195,192)`, dark right edge `(119,136,146)`, green cap rows 1–3 about `(102,209,100)` → `(33,184,31)`, green outlined taper to the point at row 20 (about `(26,145,24)`). Ticks are **1 px** dots every **9 px**, color `#a1a192`. Rectangular thumb when ticks are on both sides or none. | `xp-cpl-mouse`, `08` | exact (hot/pressed/disabled derived) |
| Group box | 1 px border `(208,208,191)` = `#d0d0bf`; **radius 2** final recipe; top line **5 px** below the control top (`group_box_line_offset: 5`), caption text cell centered one pixel higher (`group_box_caption_offset: 0`, Classic/Vista 1); caption text `#0046d5` = `(0,70,213)`, text origin 8 px from left, ink starts 10 px; line stops 3 px before and resumes 2 px after the caption ink; no fill behind the caption. | `xp-cpl-mouse`, VM `04` | exact |
| Progress bar | No XP Luna progress bar in the collected set; the green chunk ramp is derived from the Luna palette (12 × 12 chunks on a 16 px track; 8 px blocks with 2 px gaps in the widget; smooth mode uses a dedicated uniform middle with 7 px caps). | — | derived |

### XP Luna colors

| Role | RGB | Source | Exact? |
|---|---|---|---|
| Caption active, top highlight | `(63,151,255)` / `(43,144,255)` | `xp-notepad` | exact |
| Caption active, mid | `(0,84,227)` … `(0,85,229)` | `xp-notepad` | exact |
| Caption active, lower highlight | `(2,106,254)` | `xp-notepad` | exact |
| Caption active, bottom | `(0,67,207)` | `xp-notepad` | exact |
| Caption inactive, body | `(121,150,222)` … `(125,155,227)` | `xp-desktop-full` (My Computer) | exact |
| Caption inactive, lower | `(128,165,231)` / `(130,169,233)` | `xp-desktop-full` | exact |
| Button face normal | `(252,252,251)` → `(240,240,234)` | `xp-display-themes` | exact |
| Button default highlight | `(206,231,255)` outer, `(188,212,246)` inner | `xp-display-themes` | exact |
| Button disabled | `(245,244,234)` face, `(201,199,186)` border, `(161,161,146)` text | `xp-display-themes` | exact |
| Selection (Start menu left pane) | `(37,115,212)` | `xp-luna-blue` | exact |
| Start menu right pane | `(211,229,250)` | `xp-luna-blue` | exact |
| Start menu header, top | `(30,89,196)` | `xp-luna-blue` | exact |
| Start menu header, middle | `(17,99,204)` … `(27,107,210)` | `xp-luna-blue` | exact |
| Start menu header, bottom | `(68,142,233)` | `xp-luna-blue` | exact |
| Taskbar | `(34,87,213)` top → `(38,98,223)` lower | `xp-luna-blue` | exact |
| Dialog / form / panel `button_face` | `(236,233,216)` = `#ece9d8` (buttons use their own `button_face_*` roles) | VM dialogs | exact |
| Menu bar face | `(236,233,216)` (dialogs/apps); `(241,239,232)` (Explorer) | `xp-notepad`, `xp-explorer` | exact |
| Toolbar face | `(236,233,216)` | `xp-wordpad` | exact |
| Tab page face | `(252,252,254)` | `xp-display-themes` | exact |
| Scrollbar track | `(238,237,229)` → `(254,254,251)` | `xp-notepad` | exact |
| List selection highlight | `(49,106,197)` | `xp-font` | exact |
| Menu hot selection (flat) | `#316ac5` Blue (`#93a070` Olive, `#bbb7c7` Silver) | VM menus | exact |
| Header normal / border | `#ebeadb` / `#c7c5b2` | `xp/67`–`71` | exact |
| Checkbox check mark | `#21a121` | VM `06`/`15`/`21` | exact |
| Group box border / caption | `#d0d0bf` / `#0046d5` | `xp-cpl-mouse` | exact |

### XP Luna menus

- Menu bar is **19 px** and ends at the item line (`menu_bar_extra: 0`; Classic keeps a 1 px
  gap). The hot/open item is a **flat** fill of the scheme's measured selection color
  (`#316ac5` Blue, `#93a070` Olive, `#bbb7c7` Silver) across the full 19 px line. Text is
  white on Blue/Olive and black on Silver (`menu_hot_text`); the bar falls back to
  `highlight_text`, so Silver's black is explicit.
- Popup frame is a 1 px `menu_border` border plus a 2 px white inset (bevel's 3 px
  `Menu.PopupFrame` 9-slice). Items are **17 px** high; separators **9 px** with the separator
  line one pixel of `menu_border` three rows into the separator (rest white). Silver's border
  is `#9d9da1` (not `#aca899`).
- Letter/caption column is **17 px** from the item's left edge (captions start 20 px inside
  the popup); shortcut gutter **10 px**; submenu-arrow column **21 px**; menu check/radio
  cells 13 × 13 drawn in `menu_text` on a normal row and `highlight_text` on a hot row.
- Reference File menu is 150 × 143 px; Format menu 99 × 40 px. Menu-bar ink columns on
  Notepad/WinPad are File/Edit/Format/View/Help = 10/38/68/114/148 and 10/38/68/102/143/189;
  item pitches 28/30/46/34 and 28/30/34/41/46 with 6 px padding (Tahoma-class advances about
  16/18/34/22/21).
- Submenu close delay is **400 ms** (`SPI_GETMENUSHOWDELAY` default) when the pointer leaves or
  moves over a sibling; returning to the item or entering the submenu cancels it.
- A 5 px soft shadow is drawn to the right and below: five one-pixel strips of black at alpha
  **113, 84, 43, 14, 3 of 255** (measured over white as 142, 171, 212, 241, 252). Classic has
  no shadow; Vista uses the same ramp. The right strip runs through the bottom corner and the
  bottom strip stops at the frame so the corner is not blended twice.

## 3. XP Luna Olive Green and Silver

The three RTM 1024×768 desktop screenshots are the same layout; only colors change. All
geometry above is unchanged. Later VM captures measured per-scheme control colors that are
**not** shared with Blue.

### Measured color deltas

| Role | Blue | Olive Green | Silver | Exact? |
|---|---|---|---|---|
| My Documents caption body | `(122,150,222)` | `(212,214,186)` | `(219,221,230)` | exact |
| Caption lower highlight | `(129,167,232)` | `(221,222,193)` | `(252,253,254)` | exact |
| Caption top highlight | `(157,185,235)` | `(241,242,219)` | `(236,238,245)` | exact |
| Caption bottom edge | `(0,67,207)` | `(203,206,182)` | `(204,203,217)` | exact |
| Start menu header top | `(30,89,196)` | `(178,195,149)` | `(102,102,126)` | exact |
| Start menu header mid | `(17,99,204)` | `(173,190,138)` | `(186,187,205)` | exact |
| Start menu header bottom | `(68,142,233)` | `(219,234,189)` | `(255,255,255)` | exact |
| Start menu right pane | `(211,229,250)` | `(242,242,228)` | `(230,231,236)` | exact |
| Start menu selection | `(37,115,212)` | `(179,195,145)` | `(204,204,212)` | exact |
| Taskbar face | `(34,87,213)` → `(38,98,223)` | `(168,182,128)` → `(194,205,149)` | `(158,157,182)` → `(225,224,227)` | exact |

Silver is the outlier: caption/header highlights go almost white (`(252,253,254)` /
`(255,255,255)`) while its caption bottom edge is a darker gray-lilac `(204,203,217)`.

### Per-scheme control colors

| Item | Blue | Olive Green | Silver | Exact? |
|---|---|---|---|---|
| Dialog `button_face` / menu bar | `#ece9d8` | `#ece9d8` | `#e0dfe3` (`#e0e2eb` menu bar) | exact |
| Popup border | `#aca899` | `#aca899` | `#9d9da1` | exact |
| Hot menu text | white | white | black | exact |
| Push button | border `#003c74`; face `#fcfcfb`→`#f0f0ea`; default ring blue | border `#376206`; face `#fefff2`→`#f6f3e0`; default ring green `#c2d18f`/`#b1cb80`, `#90c154`/`#a8a766` | face `#fdfdfd`→`#cdccdf`; low bevels derived `#c4c3d6`/`#bab9ce` | exact (Silver low bevels derived) |
| Normal caption buttons | blue help/min/max, red close ramp | measured green/lighter red ramps | help `#e0dfea`→`#9c9ebe` edge `#6b7590`; close `#ea7973`→`#c6555c` edge `#a63944` | exact |
| Group box frame / caption | `#d0d0bf` / `#0046d5` | `#d0d0bf` / `#99540a` | `#bfb8bf` / `#0046d5` | exact |
| Tab page frame / body bottom | `#919b9c` / `#f4f3ee` | `#919b9c` / `#f4f3ee` | `#919b9c` / `#f5f4f1` | exact |
| Selected tab top rows | `#e68b2c`, then two `#ffc83c` | `#cf7225`, `#e3914f` | same as Blue | exact |
| Unselected tab ramp | white → `#f8f8f6` → `#f0f0eb` → `#ecebe6` | `#fffff6` → `#fcfbed` → `#f7f4e3` → `#f2ecdb` | `#ffffff` → `#faf9fe` → `#eaeaf9` → `#d5d7e9` | exact |
| Combo drop button normal | `#cad8f9` (measured `#c9d8fc`), chevron `#4d6185` | `#a5b78e` (measured `#a2b38d`), chevron `#ffffff` | `#d1d2e0` (measured `#cbccda`), chevron `#3f3d3d` | exact |
| Combo hot face / outline | `#e9faff → #c8e1fb` / `#9db3e6` | `#dae8b9 → #c3d096` / `#9dab77` | `#ffffff → #cfd1e3` / `#5b6665`, arrow `#202020`, bottom `#d9dae4` | exact (Blue hot outline diagonal `cfdbec → 87a0de` simplified to flat `9db3e6`) |
| Checkbox checked mark | `#21a121` | `#21a121` | `#21a121` | exact |
| Trackbar thumb green band / face | `#6fd16e → #21b81f`; cream face; border/edge/shadow blue-gray | `#9ccc70 → #67b221`; cream face | same green as Blue; lavender face `#d4d4e0`, bevels `#c6c6d2`/`#b7b6c4` | exact |
| Disabled push button | `#f5f4ea` / `#c9c7ba` | `#f5f4ea` / `#c9c7ba` | `#f1f1ed` / `#c4c3bf` | exact |
| Disabled scroll bar | flat gray face/border/arrows | face `#fdfdfa`, borders `#eeede5` | face `#fafafd`, borders `#e5e6ee` | exact |
| Enabled scroll bar | measured Blue gloss | derived olive-green face/gripper | derived gray-silver face/gripper | Blue exact; others derived |
| Scrollbar hot/pressed | derived in blue family (no orange on scrollbars) | derived | derived | derived |
| Active/inactive frame bands | measured | active sides/bottom use scheme frame roles; inactive lighter sage bands; dedicated `frame_bottom_mid`/`frame_inactive_*` | active Silver bands; inactive lighter lilac bands; dedicated roles | exact |

The three scheme files were updated so `button_highlight` is `#ffffff` in all three (it had
been the default push button's `#cee7ff` top-ring color, which leaked into 3-D highlights and
the bottom client row); the default push keeps its measured ring roles.

**Not measured for Olive/Silver:** the later VM dialogs showing Appearance, Run and Date/Time
exist only on Blue, so enabled scrollbar, combo drop button, edit border and progress chunk
roles stay the measured Blue values for Olive/Silver. No Olive/Silver capture shows a close
hover or press (they reuse the Blue red-plate family) or an enabled scroll bar (scheme roles
are derived); their inactive close plates are derived blends. All hot/pressed push-button
states and the Blue hot combo outline are derived where noted.

## 4. Vista Aero Basic

Two caption geometries were originally kept apart (resizable and fixed dialogs). Later VM
captures show both use the same measured **28 px** caption and the same caption ramp; the
earlier 34 px resizable reading came from a maximized Explorer window and is superseded.
Vista Basic titles are left-aligned in dialogs; the Explorer reference has no title text so
the title position is from the dialog captures. No centered-title measurement exists.

### Frame and caption

| Measure | Resizable window | Fixed dialog | Source | Exact? |
|---|---|---|---|---|
| Frame | **9 px** total: 1 px black `(52,52,52)` / `#343434`, 1 px white, 6 px `(185,209,234)` band, and 1 px darker client-edge column (`#b5cfe7` left, `#a4c9e3` right). `border_width: 6` (frame adds 3). The frame band is opaque art with a vertical glow: starts `(185,209,234)`, brightens through `(187,211,235)`/`(197,217,237)`/`(212,227,242)`/`(220,232,244)` between rows 52 and 118, returns to `(186,210,234)`. Bottom: 1 px `#b7d9ed` highlight row, 6 `#b9d1ea` band rows, 1 cyan glow row `#28cfe4`, 1 black row. | Same black-outlined structure with white on the light (left/top) inner line and cyan on the dark sides: right `(63,206,242)` `#3fcef2`, bottom `(40,207,228)` `#28cfe4`; roles `#000000`, `#ffffff`, `#b9d1ea`. | `vista/01`, `04`, `40`; `vista-explorer`, `vista-about` | exact |
| Caption total height | **28 px**: row 0 `(52,52,52)`, row 1 white, rows 2–27 the gradient `(152,180,208)` → `(185,209,234)` (26 rows). No bottom highlight/line on a normal window. | **28 px**, same ramp (not the earlier About JPEG `(191,213,235)` ramp). | `01`, `04`, `11`, `12`, `14`, `40` | exact |
| Top corner | Hard staircase: transparent runs **4, 2, 1, 1, 0** logical pixels on rows 0–4; dark rim outline `#343434` with inner glow `#424242`/`#8f8f8f`/`#e4e4e4`/`#f7f7f7`; effective radius 6, hard sampling. The top-right is the top-left mirrored with cyan tints (`dbe9ec`, `d2f0f7`/`a9d6e0`, `c1eef5`, `aee9f4`); the `3fcef2` inner line starts at row 4 and gradients into the right edge. Bottom corners are square; the cyan row and black line reach the side bands. | same | `vista/40`, `vista/41`, `vista-about` | exact (Vista corner uses 1-bit window region; bevel's primitives leave a faint AA blend on the first 3–4 pixels) |
| Caption text | Title ink starts **x 31** with a 16 px form icon at x 8–24; cap top **y 13**. With the 9 pt caption strike's 16 px cell and 13 px ascent the text origin is **31, 9**. A later icon-less pass measured the title at content left **22** (icon at 4–20) and `content.left` was set to 22 for windows without a form icon. Title color `#1e1e1e`; no 1 px drop shadow. | Left inset in dialogs originally measured **10 px**; later VM dialogs use the same 28 px caption and title placement as resizable windows. | `01`, `04`, `11`, `12`, `14`, `vista-about`, `40` | exact (two title insets recorded; see note below) |
| Caption buttons, resizable | **28 × 15 px** each at y 10–24; three buttons at x 646–673, 676–703, 706–733 in the 744 px Explorer capture; **2 px gaps**; right inset **10 px** (close ends x 733; 8 px frame + 2 px). | **28 × 15** single close at y 10, **10 px** from the right (later VM dialog captures supersede the earlier JPEG/About reading of 42 × 15 at y 2, 7 px inset). | `vista/40`, `41`, `04` | exact |
| Caption glyphs | Normal minimize: 11 × 5 at (8,7) with a 9 px white core (XF; earlier 7 × 3/9 × 3 readings superseded); maximize 11 × 9 at (8,3), 9 px `#fcfcfc` body and 3 × 3 hole; restore two overlapping outlines; close X 11 × 9, 3 px strokes at (8,3), 37-pixel white/gray core. | Same glyph shapes; single close uses the same 28 × 15 plate/glyph after the later pass. | `vista/41`, `42`, `47`, `48` | exact |
| Caption button faces, normal | Full 28 × 15 glass plate: border `#5d6f88`, rows `#dfe8f2`, `#c3d4e7`, `#c1d3e7`, `#bed3e8`, `#98b1cc` shelf at row 7, `#9eb7d1 → #b7d0e9`, bottom highlight `#d9e7f4`, last row `#697a92`. | Same. | `vista/41`; `04`, `11` | exact |
| Caption button faces, hot | Maximize cell: border `#838ea8`, `#d6ebfa → #aad5f3 → #7dbee9`, hard `#2d73a3` band at row 7, then `#2c7baf`/`#2c9ad0`/`#24c6eb` and `#85eff9`. Close: `#f4d3cc → #e9a99c → #b8432c → #d58576 → #ecc6c0`, border `#431422`. | Same. | `vista/43`–`46` | exact (minimize/restore hover derived from the maximize plate; no minimize-hot capture) |
| Caption button faces, pressed | Min/max: border `#535f6d`, corners `#8ea6bd`, `#627283`, `#acbec9 → #7f9aac → #5a748a`, hard `#203b52` band row 7, `#278791`/`#27c9c8`/`#67e6e4`. Close: `#e6d0c3 → #cfa38b → #871900 → #934412 → #c4954c → #f5ec6a`. | Same. | `vista/44`, `46`, `42` | exact |
| Caption button faces, inactive | Border `#838ea8` (corners `#bac6d6`/`#949fb5`), rows `#d1dbe5`, `#bdcbda`, `#c4d1e1`, `#cbd9e9`, `#cedceb`, `#dfe8f3`, bottom `#8893ad`; white X on the gray plate. | Same. | `vista/48` | exact (inactive hot/pressed use the normal inactive plate) |
| Inactive caption | Rows `#bfcddb` → `#d4e2ef`, `#d6e3f1`, `#d7e4f2`; top rim `#4d4d4d`; title ink `#434e54`. The earliest inactive measurement (scaled screenshot) was `(191,205,219)` → `(211,225,238)`, colors only. | Same | `vista/48`; `vista-active-inactive` (scaled) | exact from `48`; scaled value estimated |
| Maximized | Visible caption **20 rows**, first face row 20, top rim `#343434`, rows 1..19 `#98b4d0 → #b9d1ea`; caption buttons start two rows down (cell tops y 2) and sit at the right; innermost frame columns kept on left/right (`b5cfe7` left, `a4c9e3` right), bottom `b7d9ed`, inner client rows `c6deee`; inactive maximized uses `c5daed`/`b7d5ea`/`c7e2f1`. | Same; `maximized_caption_height: 20` metric, `maximized_caption_button_top: 2`. | `vista/47`, `48` | exact |
| Caption-to-frame seam | The outline continues through the caption's last row: row 27 is `#343434`/`#ffffff` on the left and `#42cff2`/`#343434` on the right with the face starting two pixels in; row 28 changes to `#000000`/`#ffffff` and `#3fcef2`/`#000000`. The `#343434`→`#000000` change at the seam is correct and must not be unified. The caption part paints its face row only at x 2 width 92 so the frame columns stay continuous. | Same | `vista/01`, `vista/47` | exact |

**Caption gradients.** Active resizable: row 2 `(152,180,208)`, row 10 `(162,188,216)`, row 20
`(177,201,228)`, rows 27–31 `(185,209,234)`, bottom highlight `(207,223,241)`, dark bottom
line `(83,89,94)` (the 34-row Explorer reading; the normal 28-row window has no highlight or
line). Fixed-dialog 34-row reading: row 35 `(191,213,235)`, row 40 `(190,212,234)`, row 50
`(187,210,233)`, row 58 `(185,209,233)`, highlight `(223,234,245)`, dark line `(91,102,113)`;
the later 28-row VM dialogs use the resizable `(152,180,208) → (185,209,234)` ramp instead.

**Frame band profile.** The 24 × 128 resizable and 24 × 137 fixed frame parts carry one common
short top profile measured from the first 100 rows below the caption, then the uniform band
color. The reference's long-range rise/fall, left/right differences and bottom-band horizontal
dip depend on absolute window size/position and are deliberately **not** reproduced; the frame
is opaque art with no glass/transparency except transparent texels outside the rounded top
corners.

### Controls

| Measure | Value | Source | Exact? |
|---|---|---|---|
| Push button | **21 px** high (73 × 21 measured), corner radius 2 (inner radius 1), border `#707070`, inner line `#fcfcfc`, face `#f2f2f2 → #ebebeb` then step `#dddddd → #cfcfcf` (17-row ramp), bottom highlight `#f3f3f3`. The 75 × 25 gallery buttons stretch the flat middle band. | `04` Cancel, `vista-msgbox` | exact |
| Default button | Same 21 px; border `#3c7fb1`, 1 px cyan ring `(53,202,243)`–`(59,214,253)`, inner ring `(191,236,248)`–`(157,211,228)`, light blue face `(238,244,247)` → `(232,239,244)` → `(211,227,236)` → `(195,216,228)` → `(157,211,228)`. | `04` OK, `vista-msgbox` | exact |
| Hot button | Default+hot has border `#3c7fb1` and face `#fafdfe` → `#eaf6fd` → `#e1f3fc` → `#bee6fd` → `#a7d9f5`; the default cyan inner ring is gone while hovered (`Button.PushButton.HotDefault`). General hot is a light-blue glow; pressed is derived `#bcd8ee → #94bcd8`, border `#3f6f9f` (no capture holds a push button down). | `05`, `vista/75` | hot exact; pressed derived |
| Disabled button | Border `#adb2b5`, flat `#f4f4f4` face, light inner line; disabled Apply matches within the flat look. | `vista/75` | exact |
| Checkbox | **13 × 13 px**: border `#8e8f8f`, 1 px `#f4f4f4` inset, 9 × 9 diagonal `#aeb3b9 → #f6f6f6`; checked tick `#455a92` with lighter `#6577a5`–`#7786ab`; caption content left **16 px** (box 13 + 3 px; ink starts at box right + 3). Hot: border `#5586a3`, 1 px cyan ring `#def9fa`, 9 × 9 gradient `check_hot_face → check_hot_ring` with `#79c6f9` edge; tick darkens. Pressed: border `#2c628b`, 1 px `check_hot_ring`, 9 × 9 gradient `check_pressed_face → check_hot_ring` with `#5eb6f7` edge. Disabled not captured; derived. | `04`, `06`, `vista/70`–`75` | exact normal/hot/pressed; disabled derived |
| Radio button | **12 × 12 px** (not 13): normal border `#8e8f8f`, bright ring `#f0f0f0`, inner diagonal face; hot border `#5786a3`, ring `#daf6fa`, blue-ish face; pressed border `#336283`, ring `#c5eff5`, face; checked dot **8 × 8**: soft navy halo, dark ring `#2f5068`→`#183a55`, 4 × 4 glossy blue orb (state-specific). Disabled derived. | `vista/81`–`85` | exact |
| Edit / search field | Explorer breadcrumb/search row **22 px**; themed search field about **20 px** with a 1 px blue focus edge. Run combo/edit **23 px**. Edit field content inset **3 px** (Notepad text pen starts at crop x 16 after outer border x 13 and interior x 14). Unfocused field 1 px `#a9b4bf` top, `#c6deee` inner; focused field border `#646464`; normal combo field light `#b5cfe7` left/right/bottom, white face; focused top `#3d7bad`. | `vista-explorer`, `14`, `13`, `50`–`52` | exact |
| Combo drop button | Normal: white, black 6 × 4 down triangle at x 388–393, no plate; hot: 17 px `#fafdfe → #bce5fc` plate with `#3c7fb1` left/right/top; open: border `#2c628b`, `#deeff8 → #68b3db` face, dark `#6a767d`/`#b9c5cd` top rows. | `50`, `51`, `52` | exact |
| Spin | 16 px buddy in 8+9 px halves (reference buttons 9/9 + 1 px gap, so one row short); face `#fcfcfc → #f1f1f1 → #e8e8e8 → #d1d1d1 → #f3f3f3`, border `#abadb3`, 5 × 3 blue `#7085d1` triangles. | `13` | exact (half heights derived) |
| Tabs | Selected **21 px**, unselected **19 px**, 2 px overlap; square corners; selected white; unselected face `#fcfcfc → #cfcfcf` with `#dddddd` step at y 93; borders `#898c95`; hot derived `#fcfcfc → #e4e4e4`. Widths in the Mouse dialog: 51/48/84/43/57 px for Buttons/Pointers/Pointer Options/Wheel/Hardware (`tab_pad` 5). | `04`, `vista/75`–`76` | exact |
| Vertical scrollbar | **16 px** wide (14 px track/thumb plus 1 px edges): track `#e3e3e5 → #e7e7e9 → #ededef → #f2f2f4` horizontal track; arrow glyphs 7 × 4 filled triangles with a lighter right side, no button plates; thumb horizontal gloss `#e3e3e3` left to `#f2f2f2` right with 1 px `#c8c8c8` border and `#eaeaea` bottom row; gripper 7 × 8; arrows/thumb cells pixel-identical normal/hot. Welcome Center thumb 121 px long, track `(233,233,235)`, thumb `(233,233,235)` → `(199,199,203)`. | `53`–`55`, `vista-welcome` | exact (thumb normal from earlier Welcome capture) |
| Menu bar | **19 px** (rows 143–161), item padding 6 px (`File` ink starts 7 px from client edge); gradient `#fefeff → #f6f8fc → #e8ecf6 → #d4dbed` at 0.39, then `#e1e6f6`, bottom `#b6bccc`; open item is a 30 × 18 rounded box one pixel inset, outline `#4b4d53`, fill `#9fa0a2 → #c8cad0 → #c2c8d9 → #d5d9e9`; hot item uses the bar ramp with `#404247` outline and gray ramp `#9fa0a2 → #b6b8bb → #c8cad0 → #d5dae9`. | `40`, `17`, `vista/04` | exact |
| Popup menu | **194 px** wide, rounded 1 px `#979797` border with 2 px `#f5f5f5` inner line, `(240,240,240)` face; items **22 px**, separators **8 px** with line one row below center indented **28 px**; icon/check gutter **32 px** wide with a 2 px etched line (`#e2e3e3` then white) from first to last item; caption ink 34 px in; shortcut gap **32 px always reserved**; arrow column **18 px**. Hot row 2 px radius, `#ecf2f5 → #daecf3`, border `#a8d8eb`, black text. File menu 194 × 176; Format menu 149 × 50. | `02`, `vista/17`–`19` | exact |
| Toolbar / command bar | Explorer command bar **39 px**; breadcrumb/search row **22 px**; toolbar/command bar face `(236,242,249)`; flat cells. | `vista-explorer` | exact |
| Status bar / pane | Explorer bottom status pane **48 px** (y 474–521); status bar `15`: white 1 px top line, `#f1edec` face, white separator, `#d7e4f2` grip area; grip dots are original art. | `vista-explorer`, `15` | exact |
| List / details / tree | Details header **22 px**; list rows **24 px**; TreeView `tree_row_height` set to **18 px** in the later Explorer measurement (earlier Explorer navigation tree measured 24 px); detail selection uses pale-blue ramp; header normal `#ffffff → #edeef0`, sorted column `#f2f9fc → #d8ecf6` with `#96d9f9` bottom, hot `#e3f7ff → #bbebfe → #b7e7fb` border `#69bbe3`, pressed `#bce4f9 → #8ad1f5` border `#4f8fae`. Sort indicator is a 7 × 4 upward triangle at the **top center** of the header item, 1 px below the top (outline `#406274`, fill approx `#bae2f4`/`#b7d9ed`), unlike XP's right-edge centered triangle. | `vista-explorer`, `vista/64`–`69` | exact |
| Start menu | **406 px** wide (x 0–405); left pane 250 px, right pane 143 px; top border/shadow 9 px; right-pane one-line links about **35 px** pitch; left-pane two-line entries about **43 px**, one-line about **34 px**; search/power row 39 px high (y 699–737). | `vista-basic` | exact |
| Group box | 1 px `(213,223,229)` frame, corner radius 3, top line **5 px** below control top, line gap 3 px before / 4 px after caption, text origin 8 px in (later VM pass sets content left **22 px** for the 23 px caption indent measured on Mouse Properties), no caption fill; caption cell centered one pixel higher than XP (`group_box_caption_offset` default 1). | `vista/04`, `06` | exact |
| Track bar | Channel **4 rows**: `#b0b0b0` top, two `#e7eaea` face rows, `#fcfcfc` bottom, no border. Thumb **10 × 14** rounded rectangle at the cell's second row (not XP's 11 × 21): `#fcfcfc → #d6d6d6` face, `#fbfbfb` inner highlight, three-row soft shadow; drawn inside the 11 × 21 cell with transparent padding. Disabled `#f4f4f4`, border `#adb2b5`. Ticks **1 px** `#c4c4c4` (also `(196,196,196)`) at 9–10 px pitch (`track_tick_length: 1`). | `04`, `06` | exact |
| Progress bar | Standard ProgressBar not found; setup uses a custom segmented bar, not the widget. Capacity style from Explorer: `#f3f3f3` trough, `#b2b2b2` rim, `#78e3f8 → #0aa0b6` fill, `#c8f4fc` highlight. Segmented setup colors (not the widget): green `(153,204,51)`, track `(122,147,177)`, lower bar `(31,92,143)`. | `vista-explorer`, `vista-install` | exact (capacity style from Explorer capture; standard widget derived) |

### Vista Aero Basic colors

| Role | RGB | Source | Exact? |
|---|---|---|---|
| Caption active, top | `(152,180,208)` | `vista-explorer` / VM | exact |
| Caption active, middle | `(177,201,228)` | `vista-explorer` | exact |
| Caption active, bottom | `(185,209,234)` | `vista-explorer` / VM | exact |
| Caption active, bottom highlight / dark line (tall Explorer capture) | `(207,223,241)` / `(83,89,94)` | `vista-explorer` | exact |
| Caption inactive, top/bottom | `(191,205,219)` / `(211,225,238)`; later `48`: `#bfcddb` → `#d4e2ef` | `vista-active-inactive` (scaled), `48` | estimated early; exact later |
| Frame band | `(186,210,234)` (`#b9d1ea`), outer `#343434`, inner white, inner client column `b5cfe7`/`a4c9e3`; fixed right/bottom cyan `#3fcef2`/`#28cfe4` | `vista-explorer`, VM | exact |
| Dialog / control face | `(240,240,240)` `#f0f0f0` | VM `04` | exact |
| Page / list / edit face | white `(255,255,255)` | VM `04` | exact |
| Button face normal | `#f2f2f2 → #cfcfcf` with `#f3f3f3` bottom; earlier sample `(236,241,243)` → `(201,208,210)` | `vista-msgbox`, VM `04` | exact |
| Button default ring | `#3c7fb1` border, `#35caf3`–`#3bd6fd` cyan ring, `#bfecf8`–`#eef4f7` face | `vista-msgbox`, VM `04` | exact |
| Selection (Appearance scheme list) | flat `#3399ff` with white text; earlier JPEG estimate about `(59,142,238)` … `(70,148,223)` | VM `09`, `vista-appearance` | exact from VM `09`; JPEG estimated |
| Menu bar face | `(240,240,240)` with gradient; earlier JPEG estimate `(240,240,240)` | VM `40`, `vista-apps` | exact |
| Toolbar / command bar face | `(236,242,249)` | `vista-explorer` | exact |
| Tab face / page | selected white, unselected `#fcfcfc → #cfcfcf`, borders `#898c95`; JPEG estimate about `(240,240,240)` / `(254,254,254)` | VM `04`, `vista-appearance` | exact from VM; JPEG estimated |
| Scrollbar track / thumb | `(233,233,235)` / `(233,233,235) → (199,199,203)`; later `#e3e3e5 … #f2f2f4` track, thumb `#e3e3e3 → #f2f2f2` | `vista-welcome`, VM `53`–`55` | exact |
| Start menu left / right pane | `(255,255,255)` / `(62,62,62)` | `vista-basic` | exact |
| Start menu top border | `(94,94,94)` / `(182,182,182)` / `(58,58,58)` | `vista-basic` | exact |
| Taskbar | `(189,191,193)` top → `(70,75,80)` bottom | `vista-start` | exact |
| Progress (segmented setup bar) | green `(153,204,51)`, track `(122,147,177)`, lower bar `(31,92,143)` | `vista-install` | exact (segmented only) |
| Tooltip | body `#ffffff → #e5e6f0`, border `#767676` sides/bottom, top edge `#959595` (approx `#9fa0a2`) | VM `49`, `vista/49` | exact (top edge approximation) |

### Vista dialog controls and layout measurements

The later VM dialog pass measured the visible controls in Mouse Properties (`04`/`06`),
Window Color and Appearance (`09`), Computer (`10`), a message box (`11`), Date and Time
(`12`) and Run (`14`). The useful theme/widget facts are captured above; the dialog-specific
references are:

- **Date and Time (Vista):** tab page 433 × 381 at (6,7); clock (24,50,126,126); Date/Time
  labels at x 172; Change buttons 166 × 21 at y 165 and 249; `Time zone` rule at (89,207);
  check box at (28,337); link at (29,363).
- **Run (Vista):** white sheet ends at y 136; combo **320 × 23** at (63,69); buttons
  **86 × 24** at y 155.
- **Appearance page (Vista):** preview (24,40,351,188); scheme list (21,274,197,95);
  Effects/Advanced buttons 79 × 21 at x 297.
- **Message box (Vista):** OK **86 × 24** at (131,97); warning triangle is an original
  stand-in; body is a white sheet for 84 rows above a gray command strip.
- **Mouse Properties (Vista):** mouse picture is an original 93 × 100 gray-band drawing at
  (275,50); folder glyph 28 × 30 at (322,206); Pointer Options groups/sliders re-laid out from
  the capture (Visibility slider at y 255).
- **Explorer computer (Vista):** maximized 800 × 570 over a 30 px taskbar; the maximized
  Explorer form is offset so its 800 × 542 client lands at the crop's (0,28) rather than
  drawing a normal frame.

### Where Vista Aero Basic differs from XP Luna

| Measure | XP Luna Blue | Vista Aero Basic | Notes |
|---|---|---|---|
| Caption height, resizable | **30 px** | **28 px** | Vista: 1 px dark + 1 px white + 26 gradient rows. |
| Caption height, fixed dialog | **29 px** | **28 px** | Same 1 + 1 + 26 + structure. |
| Frame width, resizable | **4 px** | **9 px** (1 dark + 1 white + 6 band + 1 inner client column) | Vista frames are visibly thicker. |
| Caption buttons | **21 × 21 px**, 2 px gaps | **28 × 15 px**, 2 px gaps, **28 × 15** single close | Vista buttons are wider and shorter; the single close is the same size after the later VM pass. |
| Caption text | white, **8 px** left inset, baseline 21 px, 1 px shadow | dark near-black `#1e1e1e`, ink x 31 with icon or content left 22 icon-less, cap top y 13 / origin 31, 9 (or 22, 9); no shadow | Text-only measurement; reference also has a 16 px form icon. |
| Caption glyph height | 10 px (cap) | 9 px (cap) | |
| Push button height | **21–22 px** | **21 px** | Different art and default ring. |
| Tabs | **19 px** unselected / **21 px** selected | **19 px** unselected / **21 px** selected | Same heights, different face and orange top rows; Vista square corners. |
| Scrollbar width | **17 px** | **16 px** | Vista track/thumb narrower. |
| Menu bar height | **19 px** (22 px Explorer) | **19 px** | Vista ends with `#b6bccc` bottom line. |
| Tree row height | Early **≈20 px**; final metric **18 px** | Final metric **18 px** (early Explorer reading 24 px) | Later Explorer widget measurement sets both to 18. |
| List row / header | 13–14 px listbox | 24 px list row / 22 px details header | Different controls measured. |

## 5. Interactive states, parity rounds and inactive frames

### XP/Vista button, checkbox and toolbar states

- **XP checkbox:** normal `#1c5180` border + diagonal `#dcdcd7 → #ffffff`; hot is a 2 px
  orange diagonal ring `#fff0cf → #f8b019` around the normal face; pressed is a full 11 × 11
  gray-beige diagonal `#b0b0a7 → #e3e1d3` with no ring; checked mark `#21a121`. Disabled
  checkboxes were not captured; XP draws the unchecked part plus a text-colored dither.
- **Vista checkbox:** normal `#8e8f8f` border + 9 × 9 inner diagonal; hot `#5586a3` border,
  `#def9fa` ring, gradient edge `#79c6f9`; pressed `#2c628b` border, `#5eb6f7` edge; tick
  `#455a92`/lighter. Disabled checkboxes were not captured.
- **XP toolbar buttons:** Folders hot face `#ffffff`/`#fefefe`, edge `#e4ded8`; pressed
  `#dcdad1 → #ebeae5`, border `#9d9d92`; checked `#f1f1ea → #efeee4`.
- **Vista toolbar buttons:** Views hot blue-gray glass `#d9e5ec`/`#a5c1cf` with `#547283`
  edge is kept as derived (palette close); pressed dark blue-gray glass and drop-down arrow
  hot captured for a later role-map pass.
- **XP tabs:** hot tab keeps the unselected face plus selected-style orange top (measured `0`
  difference); selected vs unselected measured in `xp/78`, `vista/75`, `vista/76`.

### XP radio button and frame parity measurements

- XP radio **13 × 13**, 48-point superellipse layers: normal border `#215481`, inner diagonal
  `#e0e0db → #fdfdfc`; hot blue border + tan/ochre rim + yellow→orange diagonal ring +
  `#f1efdf` radial center; pressed `#b7b7ad → #edebdb` two-layer face. Checked dot 5 × 5
  glossy green orb (`#4dcb4a`, `#2eb32b`, `#168f17`) with soft halo `#abdfa3 → #94c388` and
  cream corner cells `#dae0ce`.
- XP resizable frame active/inactive: 4 px side/bottom bands per scheme; Olive/Silver active
  sides/bottom use scheme frame roles; inactive frames have dedicated lighter blue/sage/lilac
  bands. Left outer→inner, right/bottom inner→outer, 45° bottom miters; dedicated
  `frame_bottom_mid` and `frame_inactive_*` roles. Blue active bottom row corrected by
  measured bottom-band roles.
- XP/Vista disabled radio buttons were not captured; XP reuses the shared checkbox disabled
  roles and Vista keeps derived disabled art. The checked disabled dot is derived. No 2× VM
  capture exists; 2× radio/frame art is nearest-scaled from measured 1× art. XP bottom-corner
  miters use hard per-pixel role selection; native GDI corners blend the diagonals slightly
  (derived limitation).

### Vista radio button parity measurements

Vista radio is **12 × 12**: normal border `#8e8f8f`, ring `#f0f0f0`, diagonal face; hot border
`#5786a3`, ring `#daf6fa`, blue face; pressed border `#336283`, ring `#c5eff5`, blue face.
Checked dot is 8 × 8: soft navy halo, ring `#2f5068` → `#183a55`, 4-stop diagonal orb
(state-specific cyan/dark palette). Disabled derived.

### XP/Vista tree, list and header parity measurements

| Item | Measured | Notes |
|---|---|---|
| XP tree hover | White background; navy `#000080` label with a 1 px underline under the text | `TreeView.Item.Hot` text color + underline; pointer-only hover, no keyboard hot state |
| XP tree/list focused selection | Flat `#316ac5` fill over icon+label, white text; 1 px orange/black dotted focus outline | Fill measured; dotted marching-ants outline is animated shell behavior and is not drawn; later tree-detail pass notes the selection/hover highlight is painted before the image and uses the label rectangle (caption plus detail), never the image column |
| XP tree/list unfocused selection | Flat `#ece9d8` face fill, black text | Rect includes icon; selection part |
| XP header normal | Face `#ebeadb`, right border `#c7c5b2`, square, height 18 | Exact |
| XP header hot | Face `#faf8f3`; 1 px orange bottom ramp `#f9cc68 → #f8a900 → #de9600` | Theme uses one `header_hot_line` role `#f2a100` (mid color) |
| XP header pressed | Face `#dedfd8`; border `#a5a597`; inner bevel rows `#c1c2b8`/`#d0d1c9` | Normal/pressed share `header_border` `#c7c5b2` |
| Vista tree hot | Rounded 3 px box x 10–126, y 384–402: border `#d8f0fa`, fill `#f4fafd → #e8f5fd` | New `TreeView.Item.Hot` 9-slice; only Report rows and tree hot implemented, not icon views |
| Vista tree selected | Rounded 3 px box, border `#99ddfd`, fill `#f0f8fd → #d6effc`, black text | Cell extents icon+label |
| Vista tree unfocused | Face-colored box | Same `button_face` rule |
| Vista Details hot | Name cell x 166–384, y 208–257: border `#d8f0fa`, fill `#f5fafd → #e8f5fd` | New `ListView.Item.Hot` 9-slice; first-column cell rect |
| Vista Details selected | Same rounded selected art; unfocused keeps pale selection | First-column cell rect when theme has `ListView.Item.Hot` |
| Vista header normal/sorted | Normal `#ffffff → #edeef0`; sorted column x 241–318 `#f2f9fc → #d8ecf6`, bottom `#96d9f9` | New `Header.Item.Sorted` reuses `list_sel_*` roles |
| Vista header hot | `#e3f7ff → #bbebfe → #b7e7fb`, border `#69bbe3` | Exact |
| Vista header pressed | `#bce4f9 → #8ad1f5`, border `#4f8fae` | Exact |

XP selection roles are flat in all three Luna schemes (Blue measured `#316ac5`; Olive/Silver
use their highlight role, derived). Vista sorted header roles reuse `list_sel_*`; the measured
values differ by at most 6 per channel.

## 6. Fonts, text metrics, rasterization and HiDPI

### Strike format and fontgen

`.bvf` v2 stores a header (`BVLF`), version and strike count. Each strike keeps the v1
fields (face name, point size, cell height, ascent, bit depth), then scale (1 or 2), weight
(400/700), the glyph metrics and packed bitmaps, and an optional kerning table. A version-1
file loads as scale 1, weight 400, no kerning. Advances, bearings and bitmaps are in strike
pixels; runtime layout divides by the scale. `tools/fontgen` uses `skrifa` and `zeno` (tool
dependencies only): it uses the font's TrueType bytecode when present, otherwise the automatic
hinter. `--bits 1` (`--mono`) thresholds the 8-bit mask for 1-bit strikes; `--bits 8` keeps
grayscale coverage. `--ppem` overrides the point-size conversion so 2× strikes match exactly
double the 1× ppem (8 pt gives 11/22 px, not 11/21). Ascent is `ceil(ascender)` and cell
height `ceil(ascender - descender)`. `--charset wgl4` keeps the exact 650-character WGL4 set;
missing characters are skipped and counted.

### Faces and strikes

The `bevel` crate ships no font data. Apps embed `.bvf` strikes and register them with
`Ui::set_theme_font`; the family names are app-facing roles. Every shipped family is a
look-alike from an open source face with its license, provenance and exact rebuild command in
`assets/fonts/README.md`.

| Family / file | Stands in for | Source / license | Strikes and measured metrics |
|---|---|---|---|
| `wine-ms-sans-serif.bvf` (MS Sans Serif) | MS Sans Serif 8/10/12 pt at 96 DPI, bitmap | Wine `sserife.fon`, LGPL-2.1-or-later | Version-1 1-bit bitmap; cells 13/16/20 px; the Classic face and the XP "MS Shell Dlg" dialog face. 7 pt maps to the 8 pt strike. |
| `bevel-xp-sans.bvf` (bevel XP Sans) | Tahoma 8 pt regular + bold, 11 px/22 px | Droid Sans (Android 4.4_r1), Apache-2.0 | Version-2, 1-bit hinted (`--bits 1`, ppem 11/22, WGL4, 560 glyphs); 1× cell 13/11, cap 8, x-height 6, 1 px stems; ink widths File 13 (advance 15), Edit 16 (18), Format 33 (35), View 22 (23), Help 20 (22); XP Tahoma ink 15/17/33/21/20; bold ~91.5% wide, 2 px stems; 2× exactly double (26/21). |
| `bevel-caption-sans.bvf` (bevel Caption Sans) | Trebuchet MS Bold 10 pt, 13 px/26 px | Fira Sans Bold v4.203, OFL-1.1 | Bold only, 8-bit hinted (`--bits 8`, ppem 13/26, WGL4, 556 glyphs); 1× cell 16/13; advances File 21, Edit 24, Format 42, View 28, Help 28; about 97% of Trebuchet MS Bold width; 2× 32/25. |
| `bevel-vista-sans.bvf` (bevel Vista UI Sans) | Tahoma-metric control text 8 pt, 11 px/22 px | Droid Sans, Apache-2.0 | 8-bit unhinted with fitted curve (`--hint none --gamma 0.783 --darken 0.86`, ppem 11/22, WGL4, 560 glyphs); 1× cell 13/11, cap 8, x-height 6; advances File 17, Edit 19, Format 35, View 23, Help 23; bold 18/21/39/25/24; reference line "Select this check box to make the button on the" 216 px, strike 213 px; checkbox caption 181 vs 184 px. Vista's `ui` role. |
| `bevel-ui-sans.bvf` (bevel UI Sans) | Segoe UI 9 pt regular + bold, 12 px/24 px | Selawik 1.01, OFL-1.1 | 8-bit unhinted with curve, ppem 12/24, WGL4, 324 glyphs (Selawik lacks Greek/Cyrillic: 326 missing); 1× cell 16/13; advances File 18, Edit 20, Format 37, View 25, Help 25; bold 19/21/40/28/26; 2× 32/26. Vista `menu` and `caption` role. |
| `bevel-mono.bvf` / `bevel-mono-smooth.bvf` (bevel Mono / bevel Mono Smooth) | Courier New 10 pt (and 8 pt), 8 px cell | Cousine, OFL-1.1 | 1-bit hinted and 8-bit unhinted-curve variants, sizes 8/10 pt, ppem 11/22 and 13/26, WGL4, 650 glyphs; 10 pt advance 8 px, cell 15, ascent 11, cap 9, x-height 7; 8 pt advance 7, cell 13, ascent 10, cap 7, x-height 6. Reference XP Notepad is Lucida Console 10 pt: 8 px cell, 13 px line, cap 10, x-height 7; Courier New metrics kept for the IDEs, Notepad lookalikes set `Memo::line_pitch(13)`. Smooth 10 pt cap 8, x-height 6; lowers Vista Notepad error. |
| `bevel-arial-metric.bvf` (bevel Metric Sans) | Arial 6/7/8/9/10/16/20 pt | Liberation Sans 2.1.5, OFL-1.1 | 1-bit mono-hinted at ppem 8/9/11/12/13/21/27, WGL4, 650 glyphs; zero width delta against 11,793 text records; cells 11/9, 13/10, 14/11, 15/12, 24/20, 31/25. General app face. |

Licensing/distribution: the `.bvf` files are separate works, not part of the MIT crate. An app
that embeds a strike must ship that strike's license text and keep attribution; the LGPL Wine
face also requires offering corresponding source (Wine's `ms_sans_serif.sfd` plus
`tools/fontgen`). The Apache-2.0 and OFL faces need no source offer. `assets/fonts/README.md`
records input/output hashes, modifications notices and rebuild commands. Fonts are subset to
WGL4 (650 characters) and missing characters are skipped and reported; bevel adds no fonts,
scripts or bidi support.

### Theme font roles and text positions

- **XP roles:** the UI role is **MS Sans Serif** (the applet dialogs use `MS Shell Dlg` →
  MS Sans Serif; e.g. "Switch"/"primary"/"secondary" match the Classic strike); the menu role
  is **bevel XP Sans** (Notepad's menus are Tahoma); the caption role is **bevel Caption
  Sans**. An app whose default font is already the Classic strike needs no change. Apps still
  supply all faces through `Ui::set_theme_font`.
- **Vista roles:** `ui = bevel Vista UI Sans 8 pt`, `menu = bevel UI Sans 9 pt`,
  `caption = bevel UI Sans 9 pt`; dialog/control text is 8 pt Tahoma-metric (measured 13 px
  control-text cell, cap 8), captions/menus are 9 pt Segoe-like (16 px cell).
- **Classic:** Wine MS Sans Serif 8 pt is the one face; its 1× strike is pixel-doubled at 2×
  because it has no 2× strike.
- **XP caption text:** 8 px from the left, 16 px cell at y 8 in a 30 px caption (y 7 in
  29 px), putting the 13 px ascent's baseline at measured y 21 (20); 1 px down-right shadow
  only for XP caption role. Glyph edges are grayscale-blended in the capture, hence 8-bit
  caption coverage.
- **Vista caption text:** 16 px cell at content left 31 / top 9 (title ink x 31, cap y 13),
  or content left 22 for icon-less windows; dark text, no shadow; 9 px cap. Native title
  measurements from the four VM dialog captures give ink x 31 (Notepad 146−115, Mouse
  77−46, Date 54−23, Run 39−8) and cap top y 13.
- **Tabs:** XP caption content left 8 / top 2 (measured ink x+9), same content top for selected
  and unselected so the selected text sits 2 px higher; baseline measured y 49/51.
- **Menu bars:** text baseline 12 through the 19 px bar and 8 pt ascent; Vista cold and hot
  bar labels both use the menu style (not the smaller UI font) so advance and baseline stay
  identical; disabled items are flat gray, not embossed.
- **Push buttons:** text centers on y 429 as measured; check box caption gap is 4 px in the
  role content margin (XP content left 15, Vista 16, Classic `TEXT_X` 18 / 5 px gap); group
  box captions stay on the top border.
- **List rows:** height comes from the role face; XP face 13 px cell matches the measured
  13–14 px row pitch; Vista's 16 px cell feeds the 24 px list/tree rows where not overridden.
- **Dialog metrics:** `ThemeMetrics` carries dialog button width/height (21 px button height
  for XP/Vista), margin, icon, text x, right margin, button gap and content-to-buttons
  spacing; Classic values are the defaults. The message box measures with the theme UI and
  caption faces.

### Vista text rasterization

- The three Vista faces (`bevel-vista-sans`, `bevel-ui-sans`, `bevel-mono-smooth`) use
  **unhinted** outlines plus a fitted grayscale gamma/contrast curve (`--hint none
  --gamma 0.783 --darken 0.86`, equivalent to `alpha^0.7828 × 0.8595`). ClearType hints to a
  3× horizontal grid, so whole-pixel hinted stems sit at the wrong phase; unhinted outlines
  keep fractional positions. The curve approximates the capture's six-level per-channel ramp
  without modeling the horizontal subpixel filter.
- Mean error over the ten Vista lookalike cases (0–255): full hinting 10.225, light/vertical
  hinting 10.202, unhinted 10.148, unhinted with the fitted curve 10.017; stem darkening
  `--darken 1.08` scored 10.286 and stronger gamma/darken was rejected as overfitting. 2×
  strikes use the same unhinted outlines and curve at doubled ppem (consistent, not exact
  pixel doubles).
- Vista's capture measures the control text cell at 13 px, cap height 8 px, and the
  reference line 216 px; the 8-bit strike renders 213 px. The Edit content inset is **3 px**
  on Vista (not 4) because the Notepad text pen sits 1 px left of bevel's original art; XP
  and Classic keep 4 / their own insets. Vista's control face and menus are 8 pt/9 pt as
  above; the original 9 pt Selawik UI face gave 16 px cells and was too wide for control text.

### HiDPI and native frames

- `ui_scale = max(1, round(os_scale_factor))`; 100%/125% → 1×, 150%/200% → 2×. No app-level
  override. Built-in atlases ship at 1× and pixel-double at 2× with nearest sampling; text
  uses a 2× strike where the theme has one (XP and Vista ship 1× and 2×), otherwise the 1×
  strike is pixel-doubled (Classic). Layout stays in logical pixels; glyph bitmaps sit at
  whole device-pixel positions. Full rules are in `DESIGN.md` §8.
- Browser: the canvas backing store is CSS content size × `ui_scale` while CSS size stays the
  layout size, and `image-rendering: pixelated` is set, so fractional DPRs scale nearest. At
  125% the backing store stays CSS-sized and the browser upscales; at 150% a 2× backing store
  is sampled down to 1.5× device pixels.
- Native XP/Vista top corners stay transparent on composited surfaces. On non-composited X11
  the window is clipped with a SHAPE bounding region derived from the painted caption part's
  atlas alpha and 9-slice margins at the current `ui_scale`: XP leaves transparent runs
  **5, 3, 2, 1, 1** logical pixels on its first five rows (10, 6, 4, 2, 2 at 2×); Vista leaves
  **4, 2, 1, 1** (8, 4, 2, 2 at 2×). Classic, minimized/maximized and square-corner parts
  reset the shape. Native transparency prefers premultiplied alpha, then postmultiplied,
  then opaque; opaque surfaces clear to the active/inactive border color.
- macOS capture note: bevel's Metal surface renders sRGB; `desktop-drive` converts captured
  `CGImage` bytes from Display P3 to sRGB before reading. Classic button face `(212,208,200)`
  and calendar header navy `(10,36,106)` are exact sRGB scheme values; the P3-shifted
  capture values `(211,208,201)` and `(17,35,102)` were a capture-space artifact.
- 2× and 1× should match nearest doubling for art; centered stretched gradient slices can
  sample different source rows at 2× when the stretch ratio is not 1:1, which is nearest
  sampling, not filtering.

## 7. Command bars, menus and toolbar bands

### Flat command-bar style

The opt-in 2001–2002 flat command-bar style (`CommandBarStyle::Flat`) is original drawing,
not theme data; every color is derived from the active `Scheme` so Classic Standard, the
three Luna schemes and Aero Basic all work. The color formulas and API behavior are in
`DESIGN.md` §7.6. Measured geometry and references (VS.NET 2002 Classic File menu capture,
352 × 448 at 1:1; Excel 2002 / Office XP screenshot for the dotted grippers; XP visual
guidelines and Office XP color rules for cross-checks):

| Item | Measured | In bevel |
|---|---|---|
| Popup frame | 1 px `#666666` | 1 px, `lerp(button_shadow, button_text, 0.30)` |
| Popup body | near white, `#fcfcfa` after GIF dithering | `lerp(window, face, 0.06)` |
| Icon gutter | 24 px wide, light warm gray | `lerp(face, window, 0.40)` |
| Caption column | 32 px from body left | 32 px (`gutter + 8`) |
| Item height | 22 px | 22 px |
| Separator height | 3 px (line + 1 px either side) | 3 px, starting at the caption column (32 px), aligned with captions |
| Hot row fill / border | `#b6bed2` on Classic `#0a246a` highlight / 1 px `#0a246a` | `lerp(highlight, window, 0.70)` → `#b6bed3` / the highlight color; hot text `highlight_text` |
| Checked box | bordered pale square in the gutter | 18 × 18, `lerp(highlight, window, 0.87)` |
| Toolbar buttons | 23 × 22 with 16 × 16 icons | unchanged from native toolbar metrics |
| Toolbar gripper | about 9 px reserved at left, two staggered dotted columns | 9 px, 1 px dots every 2 px |
| Command bar / toolbar background | slightly lighter than face | `lerp(face, window, 0.10)` |
| Toolbar pressed / checked | deeper highlight tint | `lerp(highlight, window, 0.50)` / 0.87 |
| Open bar title | framed on three sides, fill continues through a gap in popup top border | 1 px popup frame; menu-bar open title; hot bar item pale rectangle with 1 px highlight border |
| Shadow | VS.NET Classic capture has no visible shadow (clipped); reuses XP/Vista 5 px ramp | 5 px soft shadow on every theme, alpha 113/84/43/14/3 over white |

Derived details: the 5 px shadow is derived for Classic; exact checkerboard dithering makes the
body/gutter colors ambiguous by 1–2 levels, so formulas were chosen to land on the measured
hot row and frame (the exact `#fcfcf9`/`#efedde` pair is from the documented XP rule, marked
derived for Classic); the 18 × 18 checked box and 1 px margin around a 16 × 16 icon are
derived (capture has no checked item with icon); pressed/checked toolbar tints use the same
50%/87% highlight tints; the popup frame blends `button_shadow` toward `button_text` rather
than `button_dark_shadow` (which is a dark accent blue in XP schemes); gripper dots are a drawn
interpretation of the 1366 × 768 Excel capture. The top-level hot item and hot popup row are
pale rectangles with dark text (`Scheme::menu_text` on a hot/selected item in flat style; the
native Classic/XP/Vista popup still uses `highlight_text`). The first four rows to the right
of the popup top are unchanged by the shadow (it starts five pixels below the top).

### Menu designer references

| Detail | Measured / documented | In bevel |
|---|---|---|
| VS.NET empty top-level slot | gray 1 px box with "Type Here" after the last item | `MenuBarPreview`, `MenuPreviewStyle::Windows`; box height is bar line minus 1 px inset |
| VS.NET empty drop slot | "Type Here" below the last item and right-hand box beside each item for a submenu | same widget; right slot creates the first child and opens its panel |
| VS.NET panel before children | selected top-level item shows drop panel with Type Here | synthetic empty panel painted by popup code |
| VS.NET inline text | typed into box; Enter commits and opens next Type Here | in-preview editor |
| CB5 Menu Designer | separate sizable window titled with component (`Form1->MainMenu1`), menu bar and drop panels | floating 300 × 200 tool window, same title, resizable |
| CB5 empty slot | dotted 1 px outline at end of each list | `MenuPreviewStyle::Vcl`, `DrawFocusRect` dots |
| CB5 caption entry | select placeholder, type in Object Inspector's Caption; Name derived | `SelectEmpty` scans blank item, focuses grid Caption row, Name derives on commit |
| CB5 commands | Ins inserts before, Del deletes, context menu Insert/Delete/Create Submenu, `-` separator | implemented; context menu is form right-click while designer open |
| Menu geometry | runtime metrics: Classic 18 px bar / 17 px items; XP/Vista 19 px bar; flat 22 px items, 24 px gutter, 32 px caption column | reused through runtime paint |

Derived: Type Here minimum width **64 px** and 2 px gap from item/panel are read at 1:1 from
archived figures; drop panel keeps runtime popup width; selected item's submenu Type Here sits
just outside its right edge; CB5 dotted slot dimensions are runtime item height/width; the
300 × 200 floating size is a convenient tool-window size, not a measured CB5 rectangle.

### Toolbar bands

Base metrics are the measured toolbar 23 × 22 button and 29/27 px row. New band parts continue
those pixels; overflow and Classic grip shapes are derived from archived 2002 screenshots and
the existing gripper.

| Part | Measurement | Kind |
|---|---|---|
| Overflow chevron | 13 px wide, full 22 px button height; two stacked 5 × 3 down chevrons 1 px apart, centered | width from adjacent VS2002 drop-down part; chevron derived |
| Classic grip | 7 px wide, two columns of 1 px highlight/shadow dots every 3 px | derived from VCL `TControlBar` and flat gutter |
| Flat grip | 9 px dotted gutter | measured |
| New-row drop strip | 24 px below last row | derived |
| Customize dialog | 466 × 350 outer; 22 px tabs; 18 px list rows; 13 px check boxes; 72 × 22 OK/Cancel | follows common-dialog text/button metrics; dialog size derived |
| Add or Remove check | 13 px box with 7 px tick | same mark as font/color dialogs |

The Classic grip shows on hover only to keep existing 2002 frames byte-identical (real
`TControlBar` always shows it). Overflow menu is an ordinary command-bar menu with images.
Customize has Commands/Options behavior without true cross-window drag; new bands start empty.

## 8. Widget reference measurements

### Date and time controls

Both calendars were measured from lossless VM captures. XP's Date and Time Properties shows
the classic control with its title hidden and separate month combo/year spin controls; Vista's
change dialog shows the themed calendar with its title.

| Item | XP (`24-date-and-time`) | Bevel XP | Vista (`13-date-and-time-change`) | Bevel Vista |
|---|---|---|---|---|
| Outer size | **161 × 129** incl. frame (x 118–278, y 234–362) | 160 × 129 titleless | **176 × 143** incl. frame (x 53–228, y 147–289) | 176 × 143 with title |
| Frame | 1 px `#aca899`, then 1 px `#716f64` top/left; 1 px `#f1efe2` right/bottom | `MonthCalendar.Field.Normal` 9-slice, margins 2/2/1/1 | 1 px `#979797` all round | same part, 1 px gray |
| Title band | not shown (`MCS_NOTITLE`; dialog combo/spin replace it) | `show_title(false)` in reference snapshot | **25 px** white, black centered `December, 2026`, 4 × 7 black arrows 9 px in | 25 px, `calendar_title_comma` / `calendar_header_two_letters` |
| Weekday band | **18 px**, `#7a96df`, `#d8e4f8` single letters | 18 px, `#7a96df`, same text color | **23 px** white, `#f5f5f5` rule under `Su Mo …` | 23 px, white, `calendar_rule` |
| Week rows | **18 px**, six rows, 22.5 px columns | 18 px, six rows | **15 px**, six rows, 24–25 px columns | 15 px, six rows |
| Day text | black, selected day white | centered | black; adjacent months `#646464`; measured today box | centered |
| Selection | `#0054e3` box, 12 × 12 measured | 13 × 13 centered box | derived rounded light-blue box | `calendar_selected` |
| Today | selected in capture, no separate ring visible | red 1 px ring by default (`today_circle`, derived); off in capture-size snapshot | **21 × 14** box `#9adffe → #e8f6fe`, dotted `#6d6d6d` outline | `calendar_today_top` fill + dotted code outline (gradient flattened) |
| Arrows | title hidden | white 4 × 7 | 4 × 7 black at x 62–65 / 216–219 | `menu_text` pattern |

Measured: sizes, band/row heights, cell pitch, frame colors, selection color, Vista title,
rule, adjacent-day gray, today-box geometry/colors, arrow positions, XP dialog calendar has
no title band. Derived: the Classic calendar (blue header, red today ring, sunken field);
`MCS_NOTODAYCIRCLE` equivalent opt-out `today_circle(false)` (on by default; the small-month
rule that hides a today circle when today is selected is not modeled); XP's title band and
arrows (dialog hides them) including the twelve-month title menu; XP's dialog reaches months
and years through separate controls, the calendar folds them into the title band (month text
opens the twelve-month menu; arrows/Ctrl+PageUp/PageDown step months/years); Vista selection
color (capture has today selected, not separate selection); Vista hot-cell color; year
Ctrl+PageUp/PageDown and Home/End month bounds; `DTS_SHOWNONE` 13 × 13 box position; US
date formats; reading "today" as UTC.

### Tooltips

Lossless QEMU captures at 96 DPI: XP Luna `47-wordpad-tooltip-new`, XP Classic
`xp-classic/47-wordpad-tooltip-new`, Vista Basic `49-wordpad-tooltip-new`.

| Item | XP / XP Classic | Vista Basic | In bevel |
|---|---|---|---|
| Box for "New" | **27 × 17** | **37 × 20** | computed from font and content margins |
| Frame | 1 px black `#000000` | 1 px `#767676`, 2 px rounded corners | XP code/part black; Vista part border `#767676` (top edge approx `#9fa0a2`) |
| Face | `#ffffe1` (`COLOR_INFOBK`) | vertical `#ffffff` → `#e5e6f0` | XP `info_background`; Vista `window` → `tooltip_bottom` |
| Text | black 8 pt Tahoma | black 9 pt Segoe-like | `menu_text`; bevel XP Sans 8 / bevel UI Sans 9 |
| Text origin from box | (3, 5) top of glyphs; content 3 px sides, 3 px top/bottom | (6, 5); content 6 px sides, 2 px top/bottom | same content margins in `theme.ron`; Classic 3/2 |
| Shadow | 5 px right/bottom, ramp 142/171/212/241/252 | 5 px, same ramp | `tooltip_shadow: 5`, same alpha ramp as menus (113/84/43/14/3) |
| Pointer to box | x 0, y +15 (XP), +21 (XP Classic) | x 0, y +18 | `CURSOR_RIGHT = 2`, `CURSOR_DOWN = 20` (derived from brief and captures) |

Timing defaults are documented Win32 `TTM` values: initial **500 ms** (double-click time),
autopop 10× that (**5 s**), reshow 1/5 (**100 ms**); rich tooltip images cap at
`TOOLTIP_IMAGE_MAX` **256 px** with a **6 px** image/text gap; content is laid out from
picture and wrapped lines so placement, clamping, delay and dismissal are unchanged. XP and
XP Classic boxes are the same measured box; XP's `CS_DROPSHADOW` explains the shadow remaining
in classic style; bevel's Classic (Win98/2000) has no shadow. Vista gradient stops are derived
from the measured top `#ffffff` and bottom `#e5e6f0` using the nine-stop menu-gradient
technique, drawn as a two-role blend. Vista content margins come from the glyph origins in
the 37 × 20 "New" box; the 1 px inset around the text is derived from rounded corner art.
Wrapping is off by default; `TooltipOptions::max_width` turns on word wrap.

### Design surface and form layout tools

Archived 2002-era tutorials and screenshots supplied guidance only; all art is original
primitives. Measured/documented: grid step **8 px** both axes (CB5/Delphi and VS.NET 2002
default); grid mark one black pixel at each point (archived GIF quantizes `#1a0837`; first
about 4 px inside CB5 client, drawn at `client + 4 + 8k` in `button_text`); new form client is
`clBtnFace` (CB5/Classic Standard `#d4d0c8`) or `Control` (VS.NET/Luna Blue `#ece9d8`), not
white, so bevel uses the active scheme's `button_face` (overridable); CB5 single selection
"eight black sizing handles" (8 solid black 5 × 5 squares), group selection four gray corner
marks (`button_shadow` 5 × 5, no resize); VS.NET single selection 5 × 5 white square with 1 px
black border (`mvs_0711.gif`; bevel `HandleStyle::Outline`), group selection primary handles
filled black and others hollow white; Tab Order view blue numbered box at each control's
top-left, click assigns next index and box turns white, Esc leaves (bevel 13 px high, measured
text + 4 px, two-digit minimum, 1 px inset, clamped inside client); locked control small
padlock at north-west handle, no move/resize (bevel dotted outline + 7 × 8 original padlock);
selection outline 1 px dotted rectangle; rubber band 1 px broken/dotted rectangle selecting
every touched control; drag/size rectangle follows mouse and commits on release (one message
on mouse-up); component frame/caption is a real themed window (`frame::paint` in active theme
around a fixed client area); component tray under the VS.NET form with 16 px component icons
(bevel 24 px strip, 16 × 16 icons, 6 px gap, 12 px below client, 8 px past each side); CB5
component glyph 32 × 32 icon with name underneath; Alt bypasses grid snap in both tools;
snaplines arrived in VS2005 (`guides(false)` default).

Form layout tools (Format menu / Layout toolbar / Tab Order): Format menu sits between Debug
and Tools while a designer is active; 23 buttons and 8 separators (Align to Grid; Align
Lefts/Centers/Rights; Tops/Middles/Bottoms; Make Same Width/Height/Size; Size to Grid;
Horizontal spacing ×4; Vertical spacing ×4; Center Horizontally/Vertically; Bring to Front/Send
to Back). Fewer than 2 unlocked controls disable align/same-size/spacing; grid/size/center/
order/lock need 1; alignment reference is last non-locked selected control; spacing changes by
8 px and clamps at touching edges with leftmost/topmost fixed; Center in Form is integer
`(form - control) / 2`; Tab Order boxes are 13 px high, tab indexes default to creation order
(button1 0, label1 1, textBox1 2, checkBox1 3); lock padlock 7 × 8; multi-selection primary
black handles / others white outline. Keyboard: CB5 Ctrl+arrows move 1 px, Shift+arrows resize
1 px, Ctrl+Shift+arrows move one grid step, Alt bypasses snap; VS.NET plain arrows move,
Ctrl+arrows move more precisely (one grid step), Shift+arrows resize, Ctrl+Shift resizes one
pixel (exact mapping derived from shortcut names/guidance).

Derived: CB5 5 × 5 black handles (archived screenshots show 8 × 8 form handles and 7 × 7 XP
blue designer handle; selected-control handles documented only as "small black squares");
multi-selection gray and CB5 dotted outline; tray dimensions and generic tile inner square;
design-time frame client inset **10 px sides, 32 px above, 12 px below** (fits Vista 8 px border
and XP 30 px caption); Timer 16 × 16 stopwatch original art; plain 1 px arrows in VCL style;
~4 px grid inset; black dot color (archived GIF `#1a0837` is palette-limited); tab-order box
height/inset, min width/clamp, nearest-grid rounding, fixed first control in spacing, Make
Equal integer gap rounding, 7 × 8 padlock, disabled thresholds; 24 layout glyphs original.

### Code insight

The archived 2002 documentation fixes behavior and color rules; pixel metrics below are
derived from documented look, measured list/menu rows and Classic/themed text metrics.

| Item | Source / measurement | In bevel |
|---|---|---|
| Invocation | Typing `.`/`->` (Auto Invoke), Ctrl+Space anywhere, `(` for parameters, Ctrl+J templates; Esc/Backspace cancels | same; non-identifier typed char also closes list |
| List keyboard | Up/Down/PageUp/PageDown/Home/End move; Enter inserts; typing filters | same; Tab also commits |
| Name weight/color | Procedures, functions, properties black and bold; keywords dark blue; Delphi procedures/properties teal, functions blue | method/property names bold; keyword names navy; kind word teal (method/property), navy (field/keyword), green (type), purple (template) |
| Kind column | 2002 completion window is list of names with right-hand kind word in kind color | 14 px Classic rows, 3 px left/right text inset, kind column measured from widest word |
| Parameter hint | Code Parameters shows argument syntax; argument about to be typed is bold, then next; disappears when done | same, plus `1 of n` counter and Up/Down overload cycling; closes on `)`, Esc or leaving call |
| Hint box | 2002 hint window is yellow info box | `ToolTip.Background.Normal` (Classic `#ffffe1` + black frame, XP/Vista themed) with 3/2 px padding and 5 px shadow |
| VS.NET look | IntelliSense 16 × 16 kind icon, member name, later type | original 16 × 16 lettered/page badges, 18 px rows, name at 21 px, gray right-aligned detail column |
| List frame | plain window with 1 px frame and scroll bar when overflowing | `window` body, `window_frame` frame, measured Classic scroll bar, row selection `highlight`/`highlight_text` |
| Anchoring | Hint window at caret, stays on screen | caret line rectangle, `Placement::Below`, flips above near bottom and slides along edge |

Derived, not seen: 14 px Classic list row (13 px measured list row + 1) and 18 px
IntelliSense row (smallest row fitting a 16 × 16 badge); 3 px text inset and 120/160 px
minimum widths; 16 × 16 kind glyphs are original art; VS.NET gray type column (2002 member
list showed only icons and names); Up/Down overload cycling, `1 of n` position and
non-identifier close rule follow later VS.NET conventions/classic list behavior; parameter
hint stays on the open parenthesis's line until `)`/Esc/leaving call.

### Document tabs

The document strip uses the docking geometry (theme `tab_top + tab_height`, 5 × 5 close
glyph, 7 × 5 scroll arrows); this item adds behavior/options around it.

| Item | Measured | In bevel |
|---|---|---|
| Drag threshold | `SM_CXDRAG` = 4 px on Windows 2000/XP | 4 px, `>= 4` starts gesture |
| Modified caption | VS2002 appends a space and `*`; C++Builder 5 editor tabs have no mark | `name *` with `DirtyMarker::Star`, unchanged with `None` (default) |
| Strip controls, from right | single × (rightmost), then ▼ list button, then ◀ and ▶ | ×, ▼, ◀, ▶; each `tool_caption_height.clamp(14, 20)` wide with 2 px gaps |
| Per-tab close glyph | none in VS2002; VS2003+ adds one at tab right end | `(tab_height − 6).clamp(8, 12)` px, 2 px from tab edge, off by default |
| List row | strip's own tab height, at least 16 px | `tab_height.clamp(14, 28).max(16)` |
| List check | 7 × 7 Win32 `DFCS_MENUCHECK` mark | same 7 × 7 pattern in row's left gutter |
| Shortcuts | Ctrl+Tab / Ctrl+Shift+Tab and Ctrl+F4 (Window → Close) | same; Ctrl+F4 host's, Shift not required |
| Middle-click | closes tab from VS2003 on | opt-in, off by default |

Derived: exact gaps between ×, ▼ and arrows (2 px, from caption-button metrics); ▼ arrow is
an original 7 × 4 down triangle; list 96 px minimum width, 28 px text inset, 3 px frame/top
pad (fit longest document name and check column); middle-click closing (VS2003+, off by
default); MRU Ctrl+Tab sequence and "clear on any other activation" rule (bevel has no
held-key navigator, so a fixed per-sequence list is closest keyboard-only equivalent).

### Property editing, standard dialogs and PropertyGrid

**Font dialog** measured from lossless XP Luna Blue capture of Notepad Format → Font
(`xp-font-dialog.png`, outer (68,196), client origin (71,222)); Notepad shows partial
ChooseFont (Font/Style/Size lists, Sample, Script, OK/Cancel) but no Effects/Color group, so
effect layout is derived from Win32 `ChooseFont` and standard full-dialog arrangement.

| Item | Measured in XP capture | In bevel |
|---|---|---|
| Dialog outer rect | **443 × 360** | 443 × 360 outer; content widget client 437 × 334 |
| Font / Style / Size edit + list x | x 85 / 239 / 359 (client 14 / 168 / 288) | 14 / 168 / 288 |
| Font / Style / Size list sizes | 145 × 93 / 109 × 93 / 52 × 93 | same |
| Simple-combo edit height | **19 px**, list directly below | 19 px, list 2 px below |
| List row pitch | **13 px**, seven visible rows | 13 px, seven visible rows |
| OK / Cancel | **66 × 21** at client x 351, y 31 and 56 | same |
| Sample group | **174 × 64** at client (167,169) | same |
| Sample field | **150 × 37** at client (179,185) | 150 × 37 via `sample_field` (+12,+16) |
| Script | label above 172 × 19 combo at client (168,261) | same |
| Effects group | not in Notepad partial dialog | derived 148 × 92 at (14,160), left of Sample |
| Selected face text | white on `#316ac5`-style highlight | `ListBox.Item.Selected` / `highlight` + `highlight_text` |

Font dialog fields are Win32 simple combos: edit with always-visible list; typing starts a
fresh prefix search (first focus keypress clears text), selects matching row, list pick fills
edit; losing focus restores selected row's text.

**Color dialog** has no usable capture; layout derived from Microsoft `ChooseColor` and the
published 48-color Windows palette: basic palette 8 × 6 cells, **16 × 16** px with 2 px gaps
(48-color list); custom palette 8 × 2 cells same pitch (16 entries); spectrum hue across,
saturation down, luminosity on separate bar (2 × 2 HSL blocks at fixed mid luminance, bar
carries chosen L); HSL ranges Hue 0–239, Sat/Lum 0–240 (six `SpinEdit` fields); RGB 0–255;
Color/Solid two framed **60 × 32** previews, Solid nearest basic color; expanded dialog grows
in place (form cannot resize from a widget yet, derived limitation); crosshair is a 5-pixel
plus rather than full-height guide lines.

**SpinEdit:** 16 px buddy uses `SM_CXVSCROLL`, Classic arrow art reuses measured scroll bar
glyphs; 200 ms initial delay then 50 ms repeat is the scroll-bar timing; PgUp/PgDn step 10
default; XP/Vista original `Spin.Up`/`Spin.Down` recipes four states each; text measured
XP spin 15 × 8 / 15 × 9 with 7 × 4 chevrons; Vista 15 × (9+9) with 5 × 3 blue triangles.
Changed-property bolding follows VS2002: property name bold, not value; spin editor is opt-in
and not used on coordinate rows.

**PropertyGrid** (C++Builder 5/Delphi Object Inspector and VS2002 Properties window):

- Rows **16 px** at 96 DPI: UI face 13 px line + 3 px (derived; classic grid measured row
  pitch is 16 px, no capture shows build-up); XP/Vista follow control strike and stay 16 px
  for their 8 pt faces.
- No column header. Divider is a 2 px `Edge::Etched` line (one-pixel 3-D light/shadow pair,
  derived). Default split **45%** of width, clamped to leave a **42 px** value column;
  divider draggable with a **3 px** hit zone, clamps to 32 px name column. Reference screens
  put divider a little left of center; exact default not observable.
- Row lines: Classic light-gray dotted line at each row bottom on button-face background, one
  pixel in `button_shadow` every two pixels; XP/Vista solid one-pixel 3-D light line in same
  color once theme has `ListView.Field.Normal`; `Theme::classic()` gets dotted line. Dotted
  style derived from CB5 look; exact dot phase not measured.
- Background: Classic `clBtnFace` gray; XP/Vista window-colored `ListView.Field.Normal` field
  (decided after trying face); blank area below rows same choice. Categorized grid is VS2002
  view: white window field, gray category bands, window-text values; flat grid keeps CB5 face
  and navy values.
- Category row spans both columns at 16 px, starts expanded, band `button_face`, name
  `gray_text`; description pane reserves **58 px** (measured from 2003 Properties-window
  capture: name line + two wrapped lines), etched top line, selected name bold, description
  wrapped in `window_text`; category weight/color derived from compressed reference.
- Colors: names window text black, unselected values navy `#000080` (`clNavy`); read-only
  rows/disabled grids both `gray_text`; selected value cell white editor with `window_text`;
  selected name cell two-pixel sunken frame (outer `button_shadow`/`button_highlight`, inner
  `window_frame`/`button_face`, derived from CB5 description). Selection is name-cell frame,
  not highlight fill, so value stays readable.
- Inline editor is standard `Edit`: 16 px tall `Edit.Field.Normal`/`ReadOnly` or Classic
  sunken white field; painted for selected row even without grid focus, caret only during
  active edit while grid focused; text kept at value start while passive; Tab/Enter selects
  all; typing replaces; integers accept digits (leading `-` only when minimum negative),
  reject other input on type/paste, clamp on commit, empty/unparsable reverts.
- Drop buttons: only selected Bool/enum/color row shows **16 px** button inside right end of
  white editor (`combo_button_width`), drawn from `ComboBox.DropButton.*` + TrueSize
  `ComboBox.Arrow.*`; Classic raised 16 px arrow button; list opens below value cell (flips
  above), at least **90 px** wide, at most **8 rows** with scroll bar, opens scrolled to
  current choice, follows pointer while open; Bool lists True/False, enum options, color list
  16 VGA named colors with **13 × 9** swatches and 3D border.
- Ellipsis: selected row small push button inside white editor, three one-pixel dots; only
  selected row shows it; click/double-click/Ctrl+Enter (Cmd+Enter macOS) sends `on_activate`;
  grid opens nothing.
- Nesting: row with children gets **9 × 9** `+`/`−` box (`TreeView.Glyph.Closed`/`Open` or
  Classic box); children indented **11 px** per level (derived; box is measured 9 px tree box,
  indent chosen for alignment); collapsed parent shows own value, expanded lists children;
  `+`/`-` expand/collapse, Right expands then steps to first child, Left collapses then returns.
- Keyboard/mouse: Up/Down/PgUp/PgDn/Home/End move selection/scroll; typing starts editing
  replacing value; Enter edits/toggles/opens/activates; Escape reverts; Tab/Shift+Tab walk rows
  and leave at ends; Alt+Down opens drop-down; Ctrl+Enter/double-click activates ellipsis;
  `+`/`-`/Right/Left work tree; Space toggles bool; name click selects; value click selects
  and starts editor (or opens list when already selected); expander toggles; divider drags
  with resize cursor; wheel scrolls **3 rows** per notch; vertical scroll bar appears only on
  overflow at theme scrollbar width; read-only rows selectable but never edit.
- Theme: Classic code-drawn from scheme colors on button face; XP/Vista same grid over
  window-colored `ListView.Field.Normal`, `Edit.Field.Normal`, `ComboBox.Field.*`/`DropButton.*`/
  `Arrow.*`, `Button.PushButton.Normal` (ellipsis), `ListBox.Field.Normal`/`Item.Selected`
  (drop list), theme 3-D light/shadow colors for divider/row lines/selected frame.

**Grid:** follows VCL measured defaults and DB-grid documented look; no VM capture:
default column **64 px** (`TStringGrid.DefaultColWidth`), default row **24 px**
(`DefaultRowHeight`), rows resize by drag; fixed rows/cols `clBtnFace` cannot scroll (bevel:
one fixed header row from column captions plus optional fixed indicator column, raised in
Classic and `Header.Item.Normal` in XP/Vista); grid lines 1 px `GridLineColor` (`clSilver`
`#c0c0c0`) horizontal/vertical over selected cell too (bevel draws 1 px `button_face` lines
across data area); field color `clWindow` white (`Scheme::window`), fixed `FixedColor`
`button_face`/headers; focus current cell dotted focus rectangle (`focus_rect_over`); row
select `dgRowSelect` highlights whole row, `dgAlwaysShowSelection` keeps while unfocused
(`row_select(true)`, `hide_selection(false)`); indicator `dgIndicator` marks current row with
triangle, selected rows add dot (bevel `▶` current row; `I` while cell edited, `*` insert
row); editing `dgEditing`, F2/Enter, `goEditing`, `goTabs` Tab/Shift+Tab; edits post when
moving to another record (bevel F2/Enter/typing starts, Enter commits, Escape cancels, Tab
commits and moves, up/down commit and move); column/row sizing `goColSizing`/`goRowSizing` drag
fixed dividers (bevel header 5 px divider zone columns, fixed column 4 px zone rows);
navigator ten buttons First/Prior/Next/Last/Insert/Delete/Edit/Post/Cancel/Refresh (bevel Data
Desk ten 16 × 16 original glyphs, solid 7 px triangles with 1 px bars, 1× demo triangles about
8 px tall); scroll bars measured 16 px proportional thumb; grid border 2 px sunken field
(list view border, themed `ListView.Field.Normal`).
Derived grid: `I`/`*` indicator glyphs (original text glyphs; no selected-row dot drawn);
**22 px** indicator column and **4 px** row-divider zone (no lossless 2002 DB grid indicator
width; 22 fits 7 px triangle + header cell); check-cell 13 × 13 box with 7 × 7 original check
mark; combo button 17 px wide with 7 × 4 arrow and Alt+Down; dragged row heights per-row in
widget, not persisted by app.

### Common dialogs

Measured on XP SP3 (Luna Blue and Windows Classic, 96 DPI, 32-bit QXL) from Notepad's own
dialogs, captured as `50`–`58` in `target/reference/vm/xp/`:

- **Find:** 360 × 135 outer at (94,227) in Luna Blue, 354 × 100 client. `Find what:` at
  client (4,12); edit (72,8) 189 × 21; `Find Next`/`Cancel` column x 270, 77 × 21 buttons at
  y 8 and 36; `Match case` at (4,64); `Direction` group at (162,30) 99 × 55 with Up/Down
  radios at y 53. Windows Classic 360 × 125 (3 px frame, 19 px caption).
- **Replace:** 351 × 186 outer at (103,180), 345 × 151 client; second field row y 36; four
  77 × 21 buttons at x 262 and y 8/36/64/92; `Match case` y 100; empty band below. Notepad's
  template has only `Match case`; WordPad-style `Match whole word only` row added above at
  y 46 (Find) and 82 (Replace), so WordPad-style dialog is 100/151 client pixels tall with
  both rows; Direction group is Find-only.
- **Open:** 562 × 450 outer at (49,100), 556 × 415 client; places bar 100 px wide; Look in
  row y 6; file list from (103,33) to bottom rows; `File name:` at (103,336); 236 px
  file-name combo at x 194; 73 × 21 Open/Cancel column x 462 at y 336/364; `Files of type:` y
  364. Save As swaps `Look in:` → `Save in:`, `Files of type:` → `Save as type:`, button →
  `Save`. XP capture used List view (no header); dialog starts in Details and can switch.
- **Places bar:** five rows, each 32 × 32 icon above centered two-line label; selection pale
  blue `#d6e5fa` with 1 px `#7f9db9` border; bevel glyphs original primitives (clock, monitor,
  folder+page, tower, two linked monitors). Places toolbar fixed **71 px** button pitch;
  selected panel one pixel wider each side and starts four rows above the button; labels on
  capture ink rows. Classic file-dialog toolbar is flat at rest like `TBSTYLE_FLAT` (no edge
  until hot, sunken while pressed); Views arrow part of same flat drop-down button; four
  measured button origins x 375, 398, 421, 444 at y 27 with 23 px buttons before theme's
  11 px arrow.

Measured control rectangles in **dialog-client** coordinates (outer frame removed):

| Control | XP | Classic |
|---|---|---|
| Find client | (3,30) 354 × 101 | (1,22) 357 × 103 |
| Find `Find what` edit | (71,11) 192 × 20 | (72,12) 192 × 20 |
| Find buttons | (273,9) 75 × 21, (273,37) 75 × 23 | (274,10) 75 × 21, (274,38) 75 × 23 |
| Find `Match case` | (7,66) 13 × 13 | (9,72) 13 × 13 |
| Find `Direction` frame | line (163,48), 100 × 39; radios (167,65)/(208,65) | (161,46), 103 × 45; radios (173,66)/(205,66) |
| Replace client | (3,30) 345 × 153 | (1,21) 348 × 155 |
| Replace edits | (81,11), (81,39) 171 × 20 | (82,12), (82,40) |
| Replace buttons | (262,8) 73 × 21, y 35, 63, (262,89) 73 × 23 | (263,9), y 36, 64, 90 |
| Replace `Match case` | (8,104) 13 × 13 | (10,102) 13 × 13 |
| Open client | (4,27) 555 × 421 | (3,22) 556 × 424 |
| Places bar | (5,36) 85 × 337 | (5,34) 88 × 344 |
| File list | (99,36) 450 × 283 | (98,33) 450 × 290 |
| Look in combo | (99,7) 261 × 22; label text x 55 | (99,5) 261 × 22 |
| Toolbar | four 23 px buttons from x 367, y 6 | same |
| File name field | (195,328) 246 × 22; label x 102 | (195,326) 246 × 22 |
| Files of type field | (195,356) 246 × 22 | (195,354) 246 × 22 |
| Open/Cancel buttons | (474,328) 75 × 22, (474,356) 75 × 22 | (477,326) 75 × 22, (477,354) 75 × 22 |

Outer-coordinate comparison against XP VM captures (same dialogs rendered at capture size):
XP Find outer 360 × 135; Find what ink (10,45); edit (74,41) 192 × 20 vs bevel 192 × 21;
Find Next (276,39) 75 × 23; Cancel (276,67) 75 × 23; Match case glyph (9,101) 13 × 13;
Up/Down (170,95)/(210,95); Direction frame (164,73) 102 × 45. Classic Find outer 360 × 125:
Find what ink (10,37); edit (74,33) 192 × 20 vs 21; Find Next (276,30), Cancel (276,59);
Match case (9,93); Up/Down (171,88)/(209,88); Direction (164,68) 103 × 45. Replace XP outer
351 × 186: Find what edit (84,41) 171 × 20 vs 21; Replace with (84,69) 171 × 20 vs 21;
Find Next (265,38), Replace (265,65), Replace All (265,93), Cancel (265,119) each 73 × 23;
Match case (11,134). Replace Classic outer 351 × 177: edits (85,33)/(85,61); buttons x 266
at y 29/56/84/111; Match case (12,126). Open/Save As outer 562 × 450 (XP): Look in (103,34)
261 × 22; toolbar (371,33) 108 × 29; places column (9,65) 85 × 338; places label ink rows
105/176/247/318/389; selected places panel (13,208) 81 × 67 (bevel 81 × 65 at y 209); file
list (103,63) 450 × 283 (bevel 449 × 284 at 103,62); File name (199,355) 246 × 22; Files of
type (199,383); Notepad's Encoding row (199,412) 246 × 22 (app-specific, through
`FileDialogOptions::show_encoding`; values ANSI/Unicode/UTF-8 UI-only); Open/Save and Cancel
(478,355)/(478,383) 75 × 22. Classic Open: Look in (102,27); flat toolbar buttons at
375/398/421/444, y 27; places (9,55) 88 × 344; file list (102,56) 450 × 292; File name
(199,357); Files of type (199,385); Encoding (199,413); buttons same x at y 357/385.

Derived common-dialog details: folder-tree drop-down is a flattened, indented ComboBox list
(real control is a TreeView in a popup); Back/Forward omitted from toolbar (no navigation
history in API); places labels are generic ("Recent", "Desktop", "Documents", "Computer",
"Network") with provider paths, not shell CSIDL locations; Vista keeps the XP layout with
Vista art (Vista Notepad opens the newer shell file dialog, capture `60`, a different
navigation model); Classic Open capture is inset about 3 px at left/top from outer frame;
demo file list and "Confirm Save As" wording are bevel's; Save As appends filter's first
extension when typed name has none. Folder picker (`FolderDialog`) copies the file dialog's
resizable 500 × 360 layout constants; geometry is derived from the file dialog, not a fresh
`SHBrowseForFolder` capture.

### Explorer widgets

Measured against VM captures `xp/22-explorer` (XP SP3 Luna Blue, maximized 800 × 570 over
30 px taskbar) and `vista/10-explorer-computer` (Vista Basic, maximized 800 × 570; last five
crop rows show taskbar top edge).

- **TreeView rows:** XP `tree_row_height` **18 px** (was 20); Vista gains **18 px** metric
  (previously fell back to font height); indent unchanged at 19 px; Classic 16 px fallback.
  Both keep label-only selection; later note clarifies selection/hover highlight is painted
  before the image and uses label rectangle (caption plus detail), never image column.
- **ListView groups:** contiguous `ListGroup`s; headings are display rows that scroll with
  items, are not selectable and are skipped by keyboard; XP paints bold black heading and
  `#4097ff → #ffffff` rule; Vista paints blue heading and `#b0bfde` rule (bevel uses scheme
  highlight `#3399ff`, nearest available role to measured `#003399`, and fades rule with same
  gradient because Vista 255-role budget is full); Classic falls back to scheme highlight;
  heading height is one list row so headings fit uniform-row scrolling.
- **ProgressBar capacity style:** `ProgressStyle::Capacity` is Vista Explorer capacity bar:
  trough `#f3f3f3`, rim `#b2b2b2`, fill `#78e3f8 → #0aa0b6`, highlight `#c8f4fc`; opt-in,
  leaves VCL block/smooth styles alone.
- XP Explorer Details/header/tree captures `63`–`71` and Vista `61`–`69` tabulate hover,
  focused/unfocused selection, header normal/hot/pressed/sorted in the parity table above.
- XP Explorer form uses frame, Menu, flat ToolBar, address Panel (Label, ComboBox, Go Button),
  TreeView, Splitter, grouped ListView; Vista uses address Panel, flat ToolBar, two TreeViews,
  grouped ListView, Capacity ProgressBar and status Panel with Labels. Shell icons and
  taskbar are not part of the pose; remaining large deltas are shell art and ClearType text.
- Derived: Vista rule gradient and Classic group colors; group heading height; icon-less
  XP/Vista rows.

### Component palette

No tracked archived C++Builder 5 palette capture; tab row/strip reuse measured bevel
geometry, palette-specific parts derived from the CB5 brief and archived Bevel Studio 2002
frames.

| Part | Measurement | Kind |
|---|---|---|
| Page tabs | 2 px top, 18 px tall (19 XP/Vista), text + 2 × 6 px padding, 16 px scroll arrows at right | measured tabs reused |
| Component button | 28 × 28 with 16 × 16 image centered; one row 33 px = 2 px etched top line + 28 + 3 px face foot | measured on archived palette; same as flat ToolBar |
| Fixed pointer | 28 × 28 at strip left, aligned with first row | position measured; pressed frame derived |
| Strip scroll arrows | 11 px wide × 28 px tall, scroll one button | derived |
| Page body under strip | button face (old TabSheet painting; Vista `Tab.Pane` interior white) | measured; preserves frames |
| Palette height | 64 px for one row; +28 px per extra row | 64 px measured from old fixed palette; pitch derived |
| Palette Properties dialog | 456 × 480 outer; 18 px list rows; 150 × 132 Pages list; 84 × 22 buttons; 72 × 22 OK/Cancel | derived from CB5 brief/common-dialog metrics |

Derived: pointer down frame is 1 px sunken edge (flat toolbar pressed state) with image moved
1 px down-right; strip scroll arrows raised 11 px VCL-style buttons with scroll bar 4 × 7
left/right glyphs; dragging palette bottom edge has no splitter bar, cursor changes to
vertical resize over last four rows; Properties dialog arrangement and hidden marker; page
tabs that do not fit are paged by existing tab arrows one at a time.

### MDI and Notebook

Measured frame geometry reused (Classic 4 px border, 18 px caption, 16 × 14 caption buttons
inset 2 px from border, caption ramp ending at leftmost button; XP 30 px caption / 21 px
buttons; Vista 28 px caption / 28 × 15 buttons, 9 px frame). `MdiHost`/`MdiChild` children are
widgets inside one form, painted through `FrameLayout`/`frame::paint` with the main window's
`Window.Caption`, `Window.*Button`, `Window.Frame.Resizable` parts; menu-bar leading icon
cell 20 px and trailing small caption buttons 16 × 14 at right with 1 px gap and 2 px margin;
Vista/XP stretch their `Window.*Button` parts into the small cell, Classic draws the same
bevel/glyphs. Derived (from documented Win32 MDI behavior, no fresh VM capture): cascade step
one caption height + frame width (**22 px** at Classic 96 DPI) and each window about three
quarters of client in each direction (actual Windows `MDICascade` step not in measured
tables); tile grid columns/rows `ceil(sqrt(n))` for vertical/horizontal with each cell a
proportional client fraction, incomplete last row keeps empty cells; minimized icon-title bar
**160 px × theme caption height**, 4 px gaps along bottom from client left; default 16 × 16
child system-menu icon original drawing (navy title bar over white page, dark outline).

### Memo

- Line breaks normalized to `\n`; Win32 stores CRLF, `TMemo.Lines` is a list, but Rust caller
  has `\n`; `lines()` splits without allocating whole document and treats empty memo as one
  empty line; copying writes same `\n`. Defaults follow `TMemo`: word wrap on, scroll bars
  `None`, `WantReturns` on, `WantTabs` off, not read-only; focus keeps caret/selection (no
  select-all; derived, no capture of tabbed-into multiline edit).
- Navigation/wrapping: Up/Down, PageUp/PageDown move display lines when wrap on, logical lines
  when off, sticky x until horizontal motion/edit; Home/End display line ends, Ctrl+Home/End
  document ends; greedy word wrap breaks after last space fitting, splits overlong word, keeps
  break space at end of earlier display line; tab stops every **8** space widths; wrapped text
  measured per character without kerning, drawn run keeps kerning (rare 1 px drift accepted);
  with wrap on horizontal bar suppressed and pinned at 0.
- Scrolling: vertical bar counts display lines (thumb/track same units), wheel scrolls **3
  lines** (`SPI_GETWHEELSCROLLLINES`), horizontal bar counts pixels and arrows move **8**;
  manual wheel/bar wins over pending caret reveal; bars use existing 16 px `scroll::SIZE`
  (XP capture bar is 17 px, Vista metric 16; `ScrollBox` makes same 16 px choice for XP).
  User scroll actions update position immediately and send `on_scroll()`; never from `paint`
  or programmatic setters; schedule/resize caret reveals happen in paint and send no message.
- Margins/art: Memo reuses `Edit.Field.{Normal,ReadOnly,Disabled}`; VM Notepad first glyph ink
  is **3 px** from edit outer edge (1 px client edge + 1 px text margin); Classic 2 px sunken
  edge + 1 px margin puts cell same place; XP/Vista use 4/3 px content margins; bars sit inside
  those margins. Focused selections use scheme highlight; unfocused selection not drawn as in
  `Edit`. Vista Notepad uses 8 pt `bevel Vista UI Sans` control font through `ui_style`
  (13 px cells); Vista `edit_height` is single-line AutoSize metric, multiline Memo keeps
  app-given height. Scroll bars sit against inner edge inset by `field_border` (2 Classic,
  1 XP/Vista); ListBox/ListView/TreeView/Grid use same inset; corner square when both bars
  meet filled with `button_face` (`Memo`, ListView, TreeView, Grid, ScrollBox).
- Editing: typing grouped into one undo step; Enter/Tab/paste start new step; second Ctrl+Z
  redoes (single-level swap as `Edit`); Backspace/Delete join lines; Ctrl+Backspace/Delete
  word; Ctrl+A/C/X/V, Shift+Del, Ctrl+Ins, Shift+Ins; no context menu (app-level
  `on_context_menu` place); max length; programmatic `set_text` silent and caret at start.
- Memo line pitch: Notepad lookalikes set `Memo::line_pitch(13)` to captured 13 px line while
  bevel Mono's cell is 15 px; IDE keeps face's 15 px line.

### Other widget measurements

- **Rotated text:** `TextRotation::{None, Cw90, Ccw90}` is a quarter turn; each glyph bitmap
  is transposed on whole device pixels (GDI 900/2700 escapements); `Cw90` reads top-to-bottom
  and grows right, `Ccw90` bottom-to-top and grows left; no filtering; auto-hide labels use
  `Cw90` with 8 × 8 window glyph above. `Ccw90` derived from GDI escapement (no reference
  label).
- **Flexible status panels:** `Fixed(w)` default 50, `Auto` = text width + one
  `status_text_left` margin each side, `Spring` shares left width (several springs split
  equally, odd pixels to earlier springs); last fixed panel still stretches when no spring;
  once any spring exists fixed last panel stays fixed.
- **Rich tooltip content:** `Tooltip` lines + optional image above/left; images over
  `TOOLTIP_IMAGE_MAX` 256 px scale down proportionally; layout includes image and wrapped
  lines (6 px gap); no new atlas parts.
- **Tree details / toggle buttons:** detail string gray with **4 px** gap after caption
  (selection text when selected), same UI face; adds width to label rectangle for hit testing
  and horizontal scrolling; no per-cell ellipsis. Toggle button checked uses `Pressed` part
  (Classic sunken edge + toolbar checked dither), shifts content 1 px, disabled checked keeps
  pressed look with gray text; states derived (reuse measured pressed/disabled/focus).
- **PickList:** derived popup: 1 px outer frame (`ListBox.Field.Normal` XP/Vista, window fill
  + 1 px `window_frame` Classic), framed `Edit` standard height (21 Classic/XP, 23 Vista) at
  top, 18 px rows Classic/XP (34 px with 32 px images) below; row primary/detail in theme UI
  face, 4 px left/right padding, 6 px image/text gap, 10 px detail gap; detail right-aligned
  gray; selection `ListBox.Item.Selected`/scheme highlight + `highlight_text`; defaults 8
  visible rows, 16 px image slot, min width 160, max 480 + scroll bar; `Placement::Below`
  flip/slide.
- **LinkLabel / image labels/buttons:** images at own pixel size, 4 px from caption; button
  centers image+caption together and grays disabled image through Win2000 embossed mask;
  Label AutoSize image width + gap + widest line, height max(line height, image height);
  `Scheme::link` defaults `#0000ff` Windows Standard/Classic and XP Blue/Olive/Silver,
  `#0066cc` Vista Aero Basic; hover/always underline is 1 px line on text cell's last row;
  text inside 1 px widget padding (focus rect fully inside). Toggle/link states derived.
- **Build decorations:** VS.NET error squiggle is 1 px zigzag, 2 px period, 1 px amplitude,
  in two rows under glyph baseline; warning squiggle same shape green; CB5 error mark is
  jumped-to row tinted red `#ffc8c8` (derived) while text stays black, no squiggle; CB5
  Messages row format `[C++ Error] Unit1.cpp(23): E2451 Undefined symbol 'Foo'`; VS.NET
  Output header/compile/result lines and Task List filter combo are documented formats;
  squares/badges original art. All exact RGB and timing values for decorations are derived
  from archived captures' shapes and public docs.
- **Design-time theme metrics:** XP Calendar title/header/row heights and Vista look flags
  (`calendar_title_comma`, `calendar_header_two_letters`, `calendar_show_adjacent`,
  `calendar_today_box`) are theme metrics, not code constants; XP/Vista calendar art uses
  eight parts with reused scheme roles to stay under the 255-role cap.

## 9. Derived, not seen, and known gaps

### Derived, not seen

- **Radio buttons:** originally derived for XP/Vista from the measured 13 × 13 checkbox;
  later parity captures measured XP 13 × 13 and Vista 12 × 12 radio normal/hot/pressed and
  checked dots (see above). **Disabled radio buttons remain derived** for both themes; the
  checked disabled dot is derived. No 2× VM radio/frame capture exists.
- **XP progress bar:** no XP Luna progress bar in the lossless set; green chunk ramp derived
  from Luna palette. **Vista standard ProgressBar:** only the custom segmented setup bar is
  measured; standard widget derived; capacity style measured from Explorer.
- **XP button states:** hot and pressed push-button faces are derived (hover captures only
  hover a disabled Apply; hot ring `#f8b330 → #e59700`; pressed faces per scheme derived by
  ratios). Default+focused and disabled+? combinations not separately captured. Focused keeps
  default rings + dotted focus cue (derived). Disabled checkbox derived (unchecked part +
  text-colored dither). Disabled caption buttons derived/use measured disabled button gray.
  Group box content margins, disabled group box/label text, help glyph derived from normal.
- **XP scrollbar/header/menu/tab states:** enabled scrollbar face/gripper measured from
  `xp-font-selector`; hot/pressed scrollbar derived in blue family (no orange); pressed track
  keeps normal track; header hot uses single-role approximation of orange ramp, pressed border
  shares normal value; tab hot keeps unselected face + orange top; list/header/listview row
  hover or pressed art absent, rows stay Normal and only selection changes; tree horizontal
  connector lines keep Classic shadow color (vertical dotted cells and boxed glyphs themed);
  menu check/radio marks are themed in menu text color; accelerator underline row derived;
  scrollbar arrow chevrons hand-authored 9 × 6 rather than XP antialiased 3D chevron; XP
  bottom-corner miters hard per-pixel; inactive caption corner/old inactive edge derived in
  early passes but inactive frames/buttons later measured.
- **Olive/Silver derived values:** active/inactive frame roles, caption-button faces and
  hot/pressed states, per-row caption roles, button hot/pressed faces, disabled/track/scrollbar
  colors in schemes without captures, close hot/pressed reuse Blue family, inactive close
  plates derived blends, Blue hot combo outline simplified to flat role, hover/pressed
  scrollbars derived. Enabled scrollbar/combo drop/edit/progress roles for Olive/Silver stay
  Blue measured values (no captures). Inactive captions for Olive/Silver were later captured
  (`xp/90`–`101`), but some inactive corner/button details remain derived.
- **Vista states:** push-button pressed derived (no capture holds button down); minimize/
  restore hover derived from maximize plate; inactive hot/pressed buttons use normal inactive
  plate; disabled checkbox/radio not captured; inactive caption buttons now measured;
  inactive maximized edge colors use nearest roles within ~3 per channel; tooltip top edge
  approximated (`959595` vs `9fa0a2`); 5 px shadow ramp shared with menus is slightly lighter
  in Vista capture; scrollbar thumb had no Vista capture in Notepad (content fits), so 16 × 16
  9-slice art is from earlier Welcome capture and only its border was darkened; group-box
  caption indent 22 px from Mouse Properties applied to every Vista group box (short captions
  look wider); combo button height 22 px reference but bevel's 22 px combo uses 2 px border
  leaving 18 px button so plate compressed; spin halves one row short; push button 75 × 25
  gallery stretches 21 px art; Vista menu/caption font metrically compatible substitutes;
  maximized caption 20 px (vs formula 19) metric; Vista corner primitives leave faint AA
  blend vs 1-bit region; Vista frame bands use one common top-glow profile; Vista 2-D
  caption-button/single-close gloss not reproducible with 255 roles/linear primitives.
- **Vista early JPEG estimates superseded:** tab 25 px, menu 19–20 px, inactive caption colors,
  Explorer title alignment (no centered-title measurement exists), fixed-dialog 28/34 px
  caption ramp, 42 × 15 single close; the later 800 × 600 VM captures measure 28 px caption,
  19/21 px tabs, 19 px menu, 28 × 15 single close and the same caption ramp; use the measured
  values.
- **Classic limits:** no Classic VM captures of its own; Classic measurements are archived
  Windows 98/2000 GUIdebook/Wikimedia screenshots and XP Windows Classic-style captures.
  Pressed caption buttons, pressed/default push-button focus rectangle, disabled check/radio
  boxes, radio buttons and disabled edits have no Windows Classic capture and keep older
  Win98/2000 measurements; menu check marks/submenu arrows not visible in captures; caption
  title rule inferred from two frame widths; status bar white top row drawn for every Classic
  bar; scroll-corner grip owner found by exact bottom-right match (1 px inset memo keeps
  plain size box).
- **Text/glyph stand-ins:** XP Tahoma/Caption and Vista Segoe/Tahoma are open look-alikes
  (Droid Sans/Fira Sans Bold/Selawik), not Microsoft fonts; advances differ by 1–3 px and
  glyph shapes differ; Windows ClearType subpixel fringes and Droid-vs-Tahoma glyph shapes
  remain the main text error; native `TextPainter` uses no runtime rasterizer; no shaping,
  bidi or italic face (italic synthesized in three clipped bands); WGL4 coverage only.
- **Icons/stand-ins:** message-box warning triangle, mouse/folder pictures, Appearance preview,
  Date/Time clock and calendar, shell icons, document/help icons and other product glyphs are
  original primitive drawings or blank stand-ins, never copied bitmaps; system-menu form icon
  is not drawn (reference's 16 px icon is a visible stand-in causing title alignment
  differences); default MDI icon original.
- **Other derived layouts:** property grid divider/split/row lines/category/color details,
  Font Effects group, Color dialog palette/spectrum, SpinEdit spacing, common-dialog places
  labels/folder-tree flattened list/Back-Forward omission/Vista old layout, Explorer group
  heading/Vista group rule, design surface handles/tray/frame inset, form layout tool disabled
  thresholds/spacing rounding, code insight row heights/paddings, document tab gaps/list
  metrics, grid indicator column/island glyphs, component palette scroll arrows/pointer
  pressed/dialog sizes, toolband overflow/grips/customize dialog, toolbar increased image
  size caption spacing, menu designer Type Here sizes, flat command-bar shadow and checked
  box, tooltip content margins/cursor offsets; see each subsection.

### Known gaps (could not find in the lossless set)

- **XP Luna:** no Paint and no standard message-box capture (the closest lossless
  message-box-like image is a custom "Software Installation" dialog; a login balloon and a
  Classic-styled Cancel/Try Again/Continue box were rejected as not Luna). No successful
  lossless standard XP progress bar; no XP hot/pressed push button, checkbox, radio or
  scrollbar art; no disabled checkbox/radio; no hover pressed paint-button states; no
  centered-title capture for Vista.
- **Vista Aero Basic:** no lossless Control Panel Home/Classic View screenshot and no lossless
  Vista Notepad/Paint screenshot (RC1 JPEG and a Control Panel applet substitute); no
  lossless Personalization page (the Basic Appearance dialog is JPEG only; the Aero Glass
  Window Color page is JPEG); no lossless standard progress bar; no hot/pressed/disabled push
  buttons beyond the ones noted; no radio buttons before the parity round, disabled radios
  still uncaptured; no 2× VM captures at all; no lossless Vista Start menu earlier than RTM
  SP2 Basic (a Beta 2 capture kept for comparison only).
- **Classic/XP/Vista cross-theme:** no lossless reference for 2× OS rendering, no lossless
  Classic Date/Time/Analog clock, no progress-bar mid-run capture (Disk Cleanup completed too
  quickly to intercept), no shell icon captures usable for original art, and no standard
  Vista shell file dialog modeled (bevel keeps XP layout with Vista art).
- **Archived-only controls:** some 2002-era layouts (flat command bars, menu designer, design
  surface, code insight, color dialog, grid, component palette, property grid, export/print
  preview, example dialogs) are derived from archived JPEG/GIF tutorials and documented
  behavior; their pixel coordinates and art are original without lossless captures.

### Residual art compromises

The deliberately original primitive art accepts a few known differences: XP/Vista caption
button 2-D gloss/radial sheen is approximated with linear gradients and limited roles (XP
caption-button radial gloss best diagonal fit ~10 per channel, bilinear ~9; a 32-color 2-D
palette would need ~2.6; Vista 42-wide single close 2-D specular field measured ~30.8 mean
radial, ~11.5 horizontal overlay, ~7.76 vertical ramp kept); Vista long-range frame sheen and
bottom-band dip depend on absolute window position and are replaced by a common short profile
(fixed part 24 × 137 with 128-row top margin; resizable 24 × 128 with 119-row margin); XP
caption corners are hard pixel runs, Vista corners are antialiased primitives against a 1-bit
reference; XP scrollbar arrow chevrons and Vista gripper are hand-authored patterns; fixed
width panels and status bar white rows follow documented behavior even where a pane hides
them; group box caption gap on a tab page uses the scheme face because a widget does not know
whether its parent is a page or dialog. These are recorded as honest residuals rather than
gates, consistent with the original-art rule in `DESIGN.md` §7.4.

## 10. Classic measured details and bevel-only derived layouts

### Classic measured details

These Classic metrics are read from Windows 98/2000 screenshots and used by code-drawn
widgets:

- Push button captions sit 1 px above the bottom shadow row; a check box has a 6 px caption
  gap and a 16 px tall focus rectangle; a group box caption starts 10 px in and its etched
  line stops 3 px before the text; edit text is top-aligned; read-only edits use the face
  color.
- Menu bar: 19 px bar with 17 px items 1 px down, 17 px popup items with text 21 px in, 9 px
  separators, and submenus overlapping their parent by 6 px.
- Tree lines are dotted where `x + y` is even counted from the tree's content origin, so with
  the 19 px indent the phase alternates by level.
- A combo box focus ring sets every pixel, alternating black and the highlight's inverse.
- Tabs: a selected tab erases the page's top two rows across its whole width, but its side
  columns stop after the first; the caption's cap height is 5 px below the tab's top;
  selecting the first tab leaves the page's left edge unbroken.
- Scroll bars: arrow auto-repeat is 200 ms initially then every 50 ms; a thumb snaps back when
  dragged far enough. A splitter keeps a minimum neighbor and AutoSnap (dragging the neighbor
  below the minimum collapses it); Esc cancels the drag.
- Message box text wraps at 568 px (4/5 of an 800 px screen less margins), so a box looks the
  same on every platform.
- Tabs, tracks and progress bars: track-bar ticks are black, start a pixel below the thumb's
  tip and round to the nearest pixel; VCL track bars default to the wide selection-range
  groove and a 20 px thumb (`wide_channel(false)` gives Control Panel's look). Segmented
  progress blocks are two-thirds of the bar's thickness, 2 px apart, in the highlight color on
  the face. A held click on the groove pages every 500 ms (Wine timing). The disabled thumb's
  dither is anchored to the thumb.
- GDI lines match Windows 10 for 52 lines in every octant: Bresenham with the halfway rule
  choosing the smaller coordinate, so a line and its reverse can differ. `LineTo` excludes
  its end point and `Rectangle` draws inside its rectangle.

### Dock, MDI and bevel-only derived metrics

These values are derived from the 2002 reference layouts and theme metrics; no lossless
VS2002 capture backs them:

- **Tool captions.** Height is the theme's tab height clamped to 16–24 px (18 px Classic,
  19 px XP and Vista): one text line with 3 px above and below. Close and pin buttons are
  `height - 4` square, inset 2 px from the right and top; close is on the right, pin
  immediately left. The pin is a 7×2 head, 3×4 body, 5×1 collar and 4×1 needle pointing left
  (down when pinned).
- **Tabs.** Tool-zone bottom tabs are the theme tab height (14–28 px) plus a 2 px band for the
  active tab to rise into the pane, with `tab_pad` on either side and gray inactive text. Top
  document tabs are `tab_top + tab_height` (20 px Classic, 21 px XP/Vista), text 3 px in; the
  active tab rises 2 px and is outlined on its left, bottom and right. The strip's right end
  has two `tab_height`-sized arrows and one close button separated by 2 px.
- **Drop guides.** A 2 px border, a translucent highlight fill at alpha 64, a center cross
  with arm `min(width, height) / 6` clamped to 6–16 px, and 7×7 edge markers.
- **Tool windows.** Classic has a 15 px caption plus its 1 px separator (16 px total), a 12×12
  3D close button and 8 pt normal text. XP uses a 17 px Luna small caption, a 15×15 red close
  and bold UI text. Vista uses an 18 px small caption, a 15×15 close and normal UI text. The
  XP/Vista small-caption art is `Window.SmallCaption.{Active,Inactive}` and
  `Window.SmallCloseButton.{Normal,Hot,Pressed,Disabled}`, derived from the main caption's
  measured roles.
- **Auto-hide.** The outer edge reserves a strip of tool-caption height plus 4 px. Hovering
  the tab opens a flyout after 400 ms; pointer-leave starts a 300 ms hide timer; Esc hides at
  once. Vertical strip labels are rotated 90° clockwise (top-to-bottom on both edges) with an
  8×8 window glyph upright at the top. Horizontal tabs use 3 px pad + 8 px glyph + 3 px gap +
  title + 4 px pad.
- **MDI geometry.** Cascade offsets each child by one caption plus frame and sizes it to
  three quarters of the client; tile splits the client into a nearly square grid; minimized
  children are 160 px icon-title bars along the bottom. These Win32 conventions are Derived
  until a reference capture records them.

## 11. Widget, dialog and example reference measurements

### Data access at design time and data grid

CB5 database screenshots (no VM):

- Palette pages Data Access (DataSource, Table, Query) then Data Controls (DBGrid, DBNavigator,
  DBEdit, DBText), original 16×16 glyphs.
- TTable inspector rows: DatabaseName, TableName (combos), Active (boolean). DBGrid:
  `indicator(true)`, `row_select(true)`, 18 px rows, 72 px columns; header, sunken field,
  ▶ current-row marker. DBNavigator: ten 24×25 `ToolButton`s `button_faces(true)` in order
  First, Prior, Next, Last, Insert, Delete, Edit, Post, Cancel, Refresh; Classic raised bevel,
  XP/Vista push button; disabled embosses glyph.
- Fields Editor floating DockPanel 300×190, 24 px navigator strip, FieldName/DisplayLabel/Width
  list. Add Fields 300×260 with multi-select and OK/Cancel. Data Module white DesignSurface
  280×160, 32 px component glyphs + captions. Running form 440×320, grid 416×220.
- **Derived:** list column widths, button size, window sizes, schemas/aliases, insert/delete
  semantics, enable rules beyond First/Prior/Next/Last/Post/Cancel.

Grid defaults (VCL/Delphi docs; no VM):

| Item | Documented | In bevel |
|---|---|---|
| Column width | 64 px (`DefaultColWidth`) | 64 px |
| Row height | 24 px (`DefaultRowHeight`) | 24 default, drag resizable |
| Fixed cells | `clBtnFace`, cannot scroll | fixed header row + optional indicator column; raised in Classic, `Header.Item.Normal` XP/Vista |
| Grid lines | 1 px `#c0c0c0` (`clSilver`) across data | 1 px `Scheme::button_face` |
| Cell color | `clWindow` white; fixed `FixedColor` | `Scheme::window`; `button_face`/header |
| Focus | dotted rect inside current cell | `focus_rect_over` |
| Row select | `dgRowSelect`; `dgAlwaysShowSelection` keeps while unfocused | `row_select(true)`, `hide_selection(false)` |
| Indicator | ▶ current row; selected dot in Delphi discussion | `▶`; `I` editing, `*` insert row |
| Editing | F2/Enter, `goEditing`, `goTabs`; post on record change | F2/Enter/typing start; Enter commit; Esc cancel; Tab commit+move; up/down commit+move |
| Sizing | drag fixed dividers | header 5 px divider zone resizes columns; fixed column 4 px zone resizes rows |
| Navigator | ten buttons enabled per dataset state; 1× capture triangles ~8 px tall | ten 16×16 original glyphs: solid 7 px triangles with 1 px bars |
| Scroll/border | 16 px bars; 2 px sunken field | same; themed `ListView.Field.Normal` XP/Vista |

- **Derived:** 22 px indicator column, 4 px row divider zone, 13×13 check box + 7×7 mark,
  17 px combo button + 7×4 arrow, Alt+Down open, `I`/`*` glyphs, per-row drag heights stored
  in widget without persistence.

#### Grid images and app-driven cell editors

- Images stored per `(row, col)` beside text; painted at own pixel size inside cell clip,
  vertically centered `(row_h − image_h) / 2`, 4 px gap before text; alignment applies to
  remaining text rect. Selected row uses same image (no tint). Row keys shift on insert/remove;
  data replacement clears. 4 px gap **Derived**.
- `GridEdit::App` reuses 17 px drop-button paint/show on focused (`focused && caret == cell`)
  or hovered cell; F2/Enter/double-click/drop press/Alt+Down/typing route through
  `begin_edit`; app arm sends `on_app_edit(row, col, rect)` or `on_app_edit_text` when typing
  and callback exists without setting `editing()`. `EventCx::widget_origin` is widget rect
  origin relative to form client; translate local cell rect for `Ui::open_pick_list`.
- Horizontal scrolling never moves a fully visible cell, or a partially visible cell wider
  than the viewport or the last/fill column; a wide off-screen cell aligns left edge; otherwise
  minimum scroll keeping left edge visible.

### Date and time controls

Measured from XP `24-date-and-time` and Vista `13-date-and-time-change`.

| Item | XP | In bevel | Vista | In bevel |
|---|---|---|---|---|
| Outer size | 161×129 incl. frame (x118–278, y234–362) | 160×129 titleless | 176×143 incl. frame (x53–228, y147–289) | 176×143 with title |
| Frame | 1 px `#aca899`, then 1 px `#716f64` top/left; 1 px `#f1efe2` right/bottom | `MonthCalendar.Field.Normal` 9-slice, margins 2/2/1/1 | 1 px `#979797` all round | same part, 1 px gray |
| Title band | hidden (`MCS_NOTITLE`) | `show_title(false)` in reference snapshot | 25 px white, black centered `December, 2026`, 4×7 black arrows 9 px in | 25 px, `calendar_title_comma`, `calendar_header_two_letters` |
| Weekday band | 18 px, `#7a96df`, `#d8e4f8` single letters | 18 px, same | 23 px white, `#f5f5f5` rule under `Su Mo …` | 23 px, white, `calendar_rule` |
| Week rows | 18 px, six rows, 22.5 px columns | 18 px, six rows | 15 px, six rows, 24–25 px columns | 15 px, six rows |
| Day text | black, selected white, centered | centered | black; adjacent month `#646464`; measured today box | centered |
| Selection | `#0054e3` box, 12×12 measured | 13×13 centered | derived rounded light-blue | `calendar_selected` |
| Today | selected in capture, no separate ring | red 1 px ring by default (`today_circle`, **Derived**); off in capture-size snapshot | 21×14 box, `#9adffe` → `#e8f6fe`, dotted `#6d6d6d` outline | `calendar_today_top` fill + dotted code outline (gradient flattened to flat fill) |
| Arrows | title hidden | white 4×7 | 4×7 black at x62–65/216–219 | `menu_text` pattern |

- **Derived:** Classic calendar (blue header, red today ring, sunken field); `today_circle(false)`
  opt-out (small-month rule hiding today when selected not modeled); XP title band/arrows and
  twelve-month title menu (XP dialog folds month/year into title band; arrows and
  Ctrl+PageUp/PageDown step months/years); Vista selection/hot-cell colors; Ctrl+PageUp/Down
  year and Home/End month bounds; `DTS_SHOWNONE` 13×13 box position; US formats; UTC today.

### MDI and Notebook

**Measured:** Classic frame 4 px border, 18 px caption, 16×14 caption buttons inset 2 px,
caption ramp ends at leftmost button. XP Luna 30 px caption, 21 px buttons; Vista Basic 30 px
caption, 28 px buttons, 9 px frame; caption/button part names and margins are the main
window's (`Window.Caption`, `Window.*Button`, `Window.Frame.Resizable`).

**Derived (Win32 MDI behavior):**
- Cascade step = caption height + frame width (22 px Classic at 96 DPI); window about 3/4
  client in each direction.
- Tile grid: columns `ceil(sqrt(n))` for `tile_vertical`, rows `ceil(sqrt(n))` for
  `tile_horizontal`; cells proportional fractions; incomplete last row keeps empty cells.
- Minimized icon-title bar 160 px wide × caption height, 4 px gaps, along bottom from left.
- Menu-bar MDI controls: 20 px leading icon cell; 16×14 small caption buttons at right with
  1 px gap, 2 px margin; XP/Vista stretch `Window.*Button`; Classic draws caption bevel/glyphs.
- Default 16×16 child system-menu icon is original art (navy title bar over white page, dark
  outline); replaceable via `MdiChild::icon`.

### Toolbars and tool bands

- Built-in toolbar: 23×22 button, 29/27 px row; flat layout metrics: 22 px strip, 16×16 icons,
  9 px dotted gripper, 2 px separators.
- Band overflow chevron 13 px wide (full 22 px height), two stacked 5×3 down chevrons 1 px
  apart; Classic grip 7 px wide, two columns 1 px dots every 3 px.
- New-row drop strip 24 px below last row. Customize dialog 466×350 outer, 22 px tabs, 18 px
  list rows, 13 px check boxes, 72×22 OK/Cancel; Add or Remove check 13 px box with 7 px tick.
- **Derived:** band chevron width/glyph, Classic grip, new-row strip, Customize metrics;
  overflow opens ordinary image menu; Options tab omitted (modal cannot drag onto bands;
  Commands tab supplies band strip); Classic raised grip only on hover.
- Flexible status panels: `Fixed(w)` default 50, `Auto` = text width + `status_text_left`
  each side, `Spring` shares remaining width (multiple springs equal, odd pixels to earlier).
  Without a spring the last fixed panel stretches; with any spring fixed panels keep width.

### Component palette

| Part | Value | Kind |
|---|---|---|
| Page tabs | 2 px top, 18 px tall (19 XP/Vista), text + 6 px padding each side, 16 px scroll arrows at right | measured, reused |
| Component button | 28×28, 16×16 image centered; row 33 px = 2 px etched top + 28 + 3 px foot | measured |
| Fixed pointer | 28×28 at strip left, aligned with first row | position measured; pressed frame **Derived** |
| Strip scroll arrows | 11×28 px, scroll one button | **Derived** |
| Page body | button face under strip | measured |
| Palette height | 64 px for one row; +28 px per row | 64 measured; pitch **Derived** |
| Properties dialog | 456×480 outer, 18 px list rows, 150×132 Pages list, 84×22 buttons, 72×22 OK/Cancel | **Derived** |

- Pointer down frame = 1 px sunken edge with 1 px down-right image shift; strip arrows raised
  VCL buttons with 4×7 scroll-bar glyphs; bottom edge resize cursor over last four rows;
  overflowing tabs paged one at a time by strip arrows.

### Code insight

| Item | Source | In bevel |
|---|---|---|
| Invocation | `.`/`->`, Ctrl+Space, `(` parameters, Ctrl+J templates; Esc/Backspace cancel | same; non-identifier also closes |
| Keyboard | Up/Down/PgUp/PgDn/Home/End, Enter inserts, typing filters | same; Tab commits |
| Name style | procedures/functions/properties black bold; keywords dark blue; Delphi teal/blue | method/property bold; keyword navy; kind word teal (method/property), navy (field/keyword), green (type), purple (template) |
| Kind column | right-hand kind word in kind color | 14 px Classic rows, 3 px text inset, kind column from widest word |
| Parameter hint | yellow info box; next argument bold, disappears when done | + `1 of n` counter, Up/Down overload cycling; closes on `)`, Esc, leaving call |
| Hint box | yellow info box | `ToolTip.Background.Normal` (Classic `#ffffe1` + black frame), 3/2 px padding, XP/Vista 5-step shadow |
| VS.NET list | 16×16 kind icon, name, type | original 16×16 badges, 18 px rows, name x 21, gray right-aligned detail |
| List frame | 1 px frame, scroll bar when overflowing | `window` body, `window_frame` frame, 16 px scroll bar, `highlight`/`highlight_text` selection |
| Anchoring | at caret, stays on screen | caret line rect, `Placement::Below`, flip/slide at edges |

**Derived:** 14 px Classic row (13 px list + 1), 18 px IntelliSense row (fits 16 px badge),
3 px text inset, 120/160 px min widths, original glyphs, overload cycling, `1 of n` position,
non-identifier close rule, hint stays on open parenthesis's line.

### Accessibility and strings

- AccessKit 0.25.2 (per-platform adapters: `accesskit_unix` 0.24.2, `accesskit_windows`
  0.35.3; no macOS adapter attached). Form maps to Window (Dialog for dialog borders); widgets
  map Role/Accessible; composites contribute visible rows/nodes/tabs/cells/tool buttons/combo
  rows; menus map MenuBar/MenuItem; popups own tree with Menu root or List/Window root;
  hosted headless/virtual popups attach under owner form tree.
- Bounds = logical layout rect × whole-number UI scale (physical px). Focused node sent via
  `TreeUpdate::focus`. Toggled for checks/radios/menu checks; Selected for list/tree/tab/grid
  selection; Expanded for tree nodes/submenus; hidden widgets omitted.
- Actions: Focus, Click/Default (buttons, checks, radios, list/tree/tab/grid/toolbar/combo
  items, menu items), SetValue (Edit/Memo/SpinEdit/ComboBox), Expand/Collapse (tree/submenu),
  ScrollIntoView. All emit normal app messages.
- Windows are created hidden (`with_visible(false)`), adapter attached, then shown.
- Size cost on Linux x86_64 `hello`: feature adds ~3.95 MB (~3947 KiB, ~1186 KiB gz); WASM
  unaffected (target-gated off wasm32).

### New items, new project and options dialogs

Proportions from archived CB5/VS.NET screenshots; frame allowances **Derived**.

| Dialog / part | Value |
|---|---|
| Studio New Items client | 420×340 (outer 426×366); PageControl 408×280 at (6,6), 8 tabs, 20–22 px strip |
| New Items large list | 5 columns of 75×75 px cells, 32 px images, 8 pt text wrapped ~71 px; selected label one unwrapped highlighted line + dotted focus |
| New Items radio row | Copy/Inherit/Use at y 292, 17 px high, 68 px pitch (**Derived**) |
| New Items buttons | OK/Cancel/Help 75×23 at x 177/258/339, y 311, 6 px gaps, 6 px right margin |
| New Items access | New none; Project Inherit; Projects Copy; repository pages all three |
| Workbench New Project client | 536×420 (outer 542×446); New File same width, 300 px client |
| Project Types tree | 168×208 at (10,22) |
| Templates list | 334×208 at (190,22), 32 px images in 75 px cells; 30 px description below |
| View toggles | two 24×22 check buttons in transparent toolbar at list top right |
| Name / Location | 21 px edits at y 270/298; Browse 80×23 |
| Generated path | line at y 326: `Project will be created at <Location>\<Name>` |
| More/Less | 75×23 at (10,346); reveals reserved row y 346 without growing |
| Workbench buttons | OK/Cancel/Help 75×23 at x 293/374/455, 30 px above bottom |
| Studio Project Options | ~440×390 client (446×416 outer); PageControl 432×358 at (6,6), 12 tabs; Forms combo 180×21 at (78,6), two 184–188×258 lists, four 26×23 movers; buttons 75×23 at x 167/248/329, y 370; Default check (10,372); Application title 260×21, help 220×21 + 26 px Browse, icon group 312×88 |
| Studio Environment Options | ~520×400 client (526×436 outer); face combo 220×21, size spin 54×21, Display group 480×120; Colors element list 140×248, 16-color grid 246×42, weight checks y 98, sample 344×190; buttons at x 247/328/409, y 390 |
| Workbench Options | ~600×380 client (606×406 outer); category tree 178×336 at (8,8); pages 400×336 at (194,8); Fonts and Colors items 160×130, sample 384×92; buttons x 347/428/509, y 352 |

- Each dialog keeps one outer size across themes (**Derived** frame allowance). More/Less and
  Send/Receive-style dialogs do not grow because a widget cannot request form resize; extra
  row is reserved and shown/hidden.
- **Derived example data:** original tab/page/component/template names, 32×32 and 16×16
  glyphs, descriptions, status text, default source files, placeholder pages.

### Debugger UI

Archived 2002 material (shapes, placement, keys measured; exact pixels/RGBA **Derived**).

| Part | Value |
|---|---|
| Mark margin | CB5 24–28 px gray strip left of editor (no line numbers by default); VS.NET 20 px indicator strip left of line numbers |
| Breakpoint dot | 12–13 px circle, centered, one per logical line; filled red (CB5) or maroon (VS.NET) with darker rim |
| Breakpoint row | full-width band over code row, white text; red (CB5) / maroon (VS.NET) |
| Execution point | solid right-pointing arrow over dot; CB5 green-ish on navy/white row, VS.NET yellow on yellow/black row |
| Disabled breakpoint | hollow ring, no row band |
| Breakpoints window | columns Enabled / Filename (file) / Line / Condition / Pass Count; check box first column; double-click opens line |
| Debug windows | CB5 Watch List, Local Variables, Call Stack, Breakpoints, Event Log; VS.NET Autos, Locals, Watch 1, Call Stack, Breakpoints, Output |
| Caption suffix | Studio `[Stopped]`, Workbench `[break]` (and `[run]`) |
| Keys | CB5 F5 toggle, F9 run, F8/F7 step/trace, Ctrl+F2 reset; VS.NET F9 toggle, F5/F10/F11/Shift+F11/Shift+F5 |
| Hover value | delayed tooltip, app-wide 500 ms/5 s timing, format `name = value` (**Derived**) |

- Debug toolbar appears only while broken (Workbench); status bar color unchanged while broken.
  Inactive/error markers use original 13×13 art. PASS COUNT starts 0 and increments when a run
  stops there.

#### Expression evaluation

- CB5 Evaluate/Modify: modeless, Expression combo with history, read-only Result memo, New
  value edit, Evaluate/Modify/Watch/Inspect/Help; Ctrl+F7, Ctrl+F5, Alt+F5. Derived layout
  418×286, 398 px fields, 72×23 button row. Idle text `Process not accessible`; errors
  `Undefined symbol 'x'`, `Expression syntax`.
- CB5 Debug Inspector: per-object narrow tool window, read-only object combo, Data/Methods/
  Properties, type status line; 260×320, ~45/55 Name/Value split, 18 px rows, fake addresses
  (**Derived**).
- VS.NET QuickWatch: Shift+F9 and editor context menu; Expression combo, Recalculate / Add
  Watch / Close / Help, Name/Value/Type grid with expandable objects and editable Value;
  520×322, 9×9 box glyph (**Derived**). Watch 1 has a blank trailing row.
- Evaluator has no calls, casts, arrays, records, float, pointer arithmetic, string methods
  or side effects.

#### CPU, memory, disassembly, registers, flags

- CB5 CPU window: five panes — Disassembly (top left), Registers (top middle), Flags (top
  right), Memory (bottom left), Machine Stack (bottom right), draggable splitters, white panes
  with black text. Caption `CPU - Thread #0x0F2C`. Derived: 800×520, top widths 360/200,
  top band 228, memory width 540. Disassembly: source line headers, address / instruction
  bytes / mnemonic rows, green arrow on current instruction, red breakpoint rows, navy
  selected row; uppercase hex, 14-char bytes field (**Derived**). Registers: EAX…EDI, EBP, ESP,
  EIP, EFLAGS one per line, changed values red. Flags: c/p/a/z/s/t/i/d/o 0/1, changed red.
  Memory: address, eight hex bytes, ASCII column; Display As Bytes/Words/DWords. Stack:
  address + dword; 12 rows at `0x0012FF60` (**Derived**); memory base `0x0012F5A0`.
- VS.NET Disassembly: document/tool window, black source line, `00401A3C  push ebp`, yellow
  current-statement arrow gutter, red breakpoint dots, Address combo toolbar; 20 px mark
  margin and two-space address gap (**Derived**). Registers: wrapped `EAX = 0012F5A0  EBX = …`,
  changed red. Memory: Address combo, `0x0012F5A0  48 65 6c 6c 6f 00 … Hello.`, Columns
  context command (8/16/32).
- Keys: F7 Trace Into, F8 Step Over; CPU context Run to Current, Go to Address, Toggle
  Breakpoint, Follow; Registers Increment/Decrement/Zero/Change; small dialogs 304×128
  (**Derived**).

#### Code browser

- Code Explorer docked left of editor, tree rooted at project/unit; classes with
  `__published:`, `public:`, `private:` groups and includes section; existing 16 px rows,
  19 px indent, +/- boxes, 16 px image slot, 3 px caption gap.
- Class View: solution-wide tree by namespace, methods/properties, base-class drill-down;
  toolbar sort By Type / Alphabetically / By Access and New Folder. Object Browser: Browse
  combo, tree left (210 px **Derived**), member list right, description pane below (66 px
  **Derived**); signature line above summary. Find Symbol: 430×210 dialog (**Derived**) and
  results window.
- **Derived:** 250 ms rescan delay; original 16×16 member glyphs (class box, method box,
  field dot, property key, event bolt, namespace folder) with green public dot, yellow
  protected diamond, red private square; Sort By Type order methods/properties/fields/events
  then name; Bases and Interfaces first child; demo symbol catalog.

### IDE shell tools: project pane, command window, server explorer, spy, dynamic help

- Project Manager: left dock, two-row command strip; existing Win2000 tree metrics (16 px
  rows at 8 pt, 19 px per level, 19 px image step, 3 px caption gap); toolbar 22 px with 16×16
  glyphs, Target label/combo row 21 px; modified unit bold. Remove From Project modal 470×260
  client with Unit/Form/Path list and OK/Cancel. Solution Explorer uses the 22 px flat Office
  XP toolbar and same tree metrics; startup project bold, hidden entries use disabled image
  mask.
- Add Reference: 527×395 client, 7 px margins; three-tab PageControl (.NET/COM/Projects);
  component list columns 160/70/180 px with Browse…/Select in 76 px column; Selected Components
  columns 210/105/95 px with Remove; OK/Cancel/Help right-aligned 7 px from right/bottom.
- Spy-style tool: client 960×600 (frame 980×630); flat toolbar 23×22 buttons, 29 px bar;
  caption 18 px five-band gradient, 14 px caption cells; workspace `app_workspace`
  (`#808080` Classic); status panels 260 help, spring message, 190 handle; tree 9 px indent,
  16×16 glyphs; mono 8 pt message font; log paper `Scheme::window`; desktop preview
  1024×768; finder preview 204×172 with 2 px inset, 56×56 sunken well, 10 px crosshair;
  property tabs 5 pages in 454×348; log timer 160 ms, 2 lines/tick, 500-line cap; message
  counter five digits wrapping at 100 000. Inactive/child frame and finder preview derived.
- Command Window: bottom tool group tab; `> ` prompt before editable last line, finished
  lines read-only; completion list command names only, 18 px IntelliSense rows, 16×16 kind
  glyph, eight rows + scroll bar; Immediate caption `Command Window - Immediate`, `>cmd`
  returns; aliases `bld`, `of`, `immed`, `>cmd`, `?`; 74-name command table derived.
- Server Explorer toolbar: Refresh, Stop Refresh, Connect to Database, Connect to Server in
  a 24 px flat row; tree Data Connections → database → Tables/Views/Stored Procedures and
  Servers → machine → Event Logs/Message Queues/Performance Counters/Services.
- Data Link Properties: 404×404 client, four 390×360 pages, 75×23 OK/Cancel/Help with 7 px
  margins; Provider list, server combo with Refresh, log-on radios with indented edits and
  check boxes, database/attach radios and edits, Test Connection, Advanced/All lists. Two
  independent radio groups (integrated security default; server database default).
- Macro Explorer: Macros → MyMacros → Module1 → RecordingModule and Samples →
  VSDebugger/Utilities; 16×16 module/macro/folder glyphs.
- Dynamic Help: right tool column 288 px; top-right group Solution Explorer + Class View,
  bottom-right Properties + Dynamic Help; tool tab strip ~20 px; document tab strip ~21 px;
  topic body margin 14 px; heading band 30 px; search results Title/Location/Rank; history
  Back/Forward Alt+Left/Right. **Derived:** link row 17 px, group gap 5 px, 16×16 book glyph,
  underline hot state, 16 px flat toolbar buttons, 10–100 rank score, app-wide history.

### Example snapshots: reference geometry

#### Help viewer

| Part | Value | Kind |
|---|---|---|
| Desktop / window | 760×540 desktop at (8,8); outer 740×510 at 96 DPI | **Derived** proportions |
| Toolbar | 8 commands: Hide/Show, Back, Forward, Stop, Refresh, Home, Print, Options drop-down; 16×16 glyphs, captions below | command set measured; cell **Derived** |
| Toolbar cell | 56×52 px, 3 px above 16 px image, 1 px to caption, 3 px below | **Derived** |
| Navigation pane | 260 px wide, 3 px splitter, four tabs Contents/Index/Search/Favorites | pane/tabs measured; width **Derived** |
| Contents rows | 18 px, 19 px indent, 16×16 images, no grid lines | measured tree metrics; root hidden **Derived** |
| Topic heading | 30 px band, 14 px left margin, bold UI title, 1 px bottom shadow | **Derived** |
| Topic text | 8 pt UI face, 15 px line step Classic/XP, 14 px margins | line step from font, margins **Derived** |
| Paragraph spacing | 8 px between paragraphs, 6 px before subheading, 3 px after bullet | **Derived** |
| Code blocks | read-only mono 8 pt Memo, 12 px inset, 3 px padding, sunken border | **Derived** |
| Links | `#0000cc`, underlined, hover `#990000`, no hand cursor | colors **Derived** |
| Search highlight | `#fff080`, exact-word match | **Derived** |
| Search rank | start 10, +45 per title hit, +22 per body hit, cap 100 | **Derived** |
| History | unlimited, Back/Forward, Alt+Left/Right, Alt+Home | shortcuts measured; depth **Derived** |

- Italic synthesized in three clipped bands (no italic `.bvf` face). Block code is read-only
  mono Memo over canvas. Topics original prose.

#### Resource editor

| Detail | Value | Basis |
|---|---:|---|
| Main window | 900×620 outer | measured 2002 shell proportions |
| Left zone (Resource View/Controls) | 196 px | ~200 px VS.NET |
| Right Properties zone | 216 px | ~210–220 px VS.NET |
| Toolbar button cell | 23×22, 16×16 image | measured toolbar |
| Design grid | 8 px, 4 px inset | measured designer |
| Sizing handles | 5×5 solid black | CB5 solid style (VS.NET outline available) |
| Dialog templates | ~220×120; Settings 240×160 | original demo content |
| Controls palette | 190×20 rows, 20 px pitch | VS.NET Toolbox proportions |
| String table columns | ID 120, Value 60, Caption 280 | demo layout |
| Status bar | 3 panels: spring message, active document 210, theme 90 | VS2002/Data Desk conventions |
| Tab-order badge | 16×13 | **Derived** |

- Properties grid edits control ID, Caption, Visible, Disabled, Tabstop, Group and dialog ID,
  caption, System menu, Minimize, Maximize, Context help. Format: Align Left/Right/Top/Bottom,
  Make Same Width/Height, Center in Dialog against primary/last selected control; Ctrl+D
  numbered locked badges; testing builds modal form from model. String table rows: ID symbol
  (`IDS_APP_TITLE`), numeric Value, Caption; script writes `IDS_APP_TITLE "..."`. Icon editor
  32×32 over original 16-color palette.

#### Installer wizard

| Part | Value | Kind |
|---|---|---|
| Window | 503×385 outer at 96 DPI; clients 497×360 Classic (3 px border, 18 px caption, 1 px separator), 497×353 XP (29 px caption), 487×349 Vista (8 px frame, 28 px caption) | size measured; split **Derived** |
| Banner | 58 px high white; bold title (16,11), description (40,32), 48×48 glyph 16 px from right, etched line y 56/57 | height measured; offsets/art **Derived** |
| Left panel | 164 px wide, full client height, white wordmark, gradient disc | width measured; art original |
| Navigation row | `< Back`, `Next >`/`Install`/`Finish`, `Cancel` 75×23; 7 px gaps, 9 px right margin, 8 px above bottom; etched separator 40 px above bottom | size measured; margins **Derived** |
| Pages | Welcome, License, Customer, Setup Type, Custom Setup, Ready, Installing, Finish | page set measured; content original |
| Feature tree | 16 px rows Classic, 18 px XP/Vista, 16×16 drive glyphs; four root features, one sublevel | tree metrics; content **Derived** |
| Feature menu | flat 3-item menu with 16×16 drive / drive-with-subfeatures / red-X icons, no check marks; unavailable node red-X drive | meanings measured; art **Derived** |
| License pane | read-only wrapped Memo 190 px high, bold blue headings | shape **Derived** |
| Install timer | 80 ms, +4%/tick, 25 ticks, eight sample paths | pacing **Derived** |
| Disk Space dialog | 480×320 outer, five columns (Volume, Disk Size, Available, Required, Difference), three drives, OK; numeric right-aligned, 16×16 drive icons | columns measured; size/data **Derived** |
| Folder dialog | 380×360 outer, folder list + name edit, OK/Cancel | **Derived** |
| Theme cycle | Ctrl+Shift+T; `--theme=`, env, browser query | **Derived** |

#### Word processor

Measured from XP `26-wordpad` crop (23,30 591×400) and Vista `15-wordpad` (16,19 608×415).

| Region (XP, window-relative) | Measurement |
|---|---|
| Caption | 29 px (rows 0–28) |
| Menu bar | 19 px (29–47), then 3 px separator band |
| Standard toolbar | 28 px (51–78); 16 px images, 23 px button pitch, 8 px separators after Save/Preview/Find/Undo, 2 px divider after Date/Time |
| Toolbar/format edge | full-width 2 px etched line (row 79 `#aca899`, row 80 `#ffffff`) |
| Format bar | 28 px (81–108); 21 px controls from y=3 |
| Font/size/script lists | 160 px (x 9–168), 50 px (177–226), 120 px (235–354) wide |
| Bold/Italic/Underline/Color | 23 px cells at x 360, 383, 406, 429 |
| Alignment/Bullets | 23 px cells x 460, 483, 506; Bullets at 536 |
| Ruler | 19 px (113–131); white 12 px strip, black line y=1; eighth ticks 1×2 dots y=7–8; half-inch 5 px lines; inches numbers; 0 at x=19, inches at 115, 211, 307, 403, 499 (96 px) |
| Format/ruler gap | 2 px etched line (109–110), 2 px face gap |
| Ruler/page gap | 5 px then 2 px sunken frame (136 `#aca899`, 137 `#716f64`, white from 138) |
| Page | white from y=138, wider than window, scrolled |
| Status bar | 21 px (379–399); "For Help, press F1" left, empty NUM pane in narrow right pane, 13×13 size grip |

- Vista repeats bands at 595 px content: toolbar 28 (54–81), format 28 (84–111), ruler 19
  (114–132), 2 px page frame 139–140, status 20. XP positions used for both.
- Bevel frame: caption 30 px, menu 19, toolbar panel 28 (27 content) + 2 etched, format 28 +
  1, 2 px face gap, ruler 19, 5 px gap, 2 px frame, status 20 (bands from toolbar down sit
  two rows higher; heights identical).
- **Derived:** page margins 14 px left/right inside 2 px frame (text/ruler 0 at 19 px),
  24 px top margin; NUM pane 46 px, first pane springs, empty content; toolbar rest/hover/
  check states; paragraph/tab dialogs; date formats and fixed 14 December 2026 09:30 clock;
  bevel strike lists (size list 8–36 pt); three-band synthesized italic; original 16×16 find
  glyph and 19 glyphs.

#### Mail client

- Main window 900×600; folder bar strip 20 px; report rows and preview header 17 px (theme);
  status bar 20 px.
- Large flat toolbar uses 24×24 image list: image starts 3 px below button top, caption 1 px
  below image, 3 px under caption (row ~44 px); same 3/1/3 rule for 32×32 lists.
- Preview band 58 px: three 18 px text lines from 6 px, then 1 px rule. Compose 620×500,
  flat 23×22 small toolbar, text-only format bar 22 px.
- Message columns 22/20/20/20/140/300/110 px. Send/Receive dialog 400×300, Options dialog
  480×440 (eight tabs, 366 px page).
- **Derived:** large-toolbar proportions, folder-bar gradient, preview band/labels, 5 s read
  delay, presentational B/I/U format bar, flattened news threads, original art/data, dialog
  wording and tab order; Send/Receive keeps full height when Details hidden.

#### Report designer

- Paper at 96 DPI: A4 794×1123 px (210×297 mm), US Letter 816×1056 px. Default margins
  15 mm left/right, 12 mm top/bottom → 680×1011 px printable area; 680×1011 at A4.
- Bands flush from top margin to printable width:

| Band | Height | Tab color (original) |
|---|---:|---|
| Page Header | 40 px | `#3f67a8` |
| Title | 60 px | `#8350a0` |
| Column Header | 26 px | `#2f7d52` |
| Detail | 44 px | `#b08018` |
| Group Footer | 36 px | `#a84c44` |
| Summary | 72 px | `#5f6c7a` |
| Page Footer | 32 px | `#606060` |

- 8 px grid/snap, 5×5 solid black handles, Alt bypasses snap (measured designer
  conventions). Ruler: labeled major tick every centimeter (37.795 px = 10×96/25.4), half-cm
  minor tick, or labeled inch/half-inch when units inches. Tab strip 28 px; paper starts
  36/50 px into canvas.
- A4 pagination: first page header/title/column-header area 126 px, later pages 66 px,
  footer 32 px, group header 24 px. 40 detail rows + 4 group headers/footers + summary = 3
  pages: page 1 shows 17 detail rows, page 2 18, page 3 last 5 + fourth group footer +
  summary. Maximized preview at 1140×740: Fit 55%, sheet ~437×618 centered on `#6e6e6e`
  workspace; 100% = 794×1123 with vertical scroll bar. Cached raster by page + revision.
- **Derived:** 12 px band tab, two vertical letters, seven tab colors, band heights,
  100% raster upscaling on 2×, 55% zoom, column guides only, single-face bold preview,
  synthetic group headers.

#### Image editor

- Window: menu, standard toolbar, two-column tool palette (select, pencil, brush, eraser,
  bucket, color picker, line, rectangle outline/filled, ellipse outline/filled, text),
  28-color palette strip with primary/secondary swatches, zoomed Canvas in ScrollBox
  (1×–16×, pixel grid from 4×), actual-size preview, four-panel status bar.
- Example-owned RGBA buffer; Bresenham lines, square brushes, four-connected flood fill,
  scanline ellipses, nearest-neighbor resize, horizontal flip, quarter-turn rotation,
  source-over blits. Rubber-band preview commits on mouse up; selection supports Delete,
  Ctrl+X/C/V, Select All, arrow movement, edge clamp. BMP codec 24-bit write, 24/32-bit read.
  Fixed 5×7 Text glyph; metadata-only color depth.

#### Build errors and squiggles

| Part | Value | Kind |
|---|---|---|
| VS.NET error squiggle | 1 px zigzag, 2 px period, 1 px amplitude, in two rows under glyph baseline | shape measured; exact row **Derived** from 13 px cell |
| Warning squiggle | same shape in green | measured convention |
| CB5 error mark | jumped-to source row tinted `#ffc8c8`, text black; no squiggle | behavior measured; color **Derived** |
| CB5 Messages row | header-less single line, `[C++ Error] Unit1.cpp(23): E2451 Undefined symbol 'Foo'`; `[C++ Warning]`; also `[C++ Hint]`, `[Hint]`, `[Run]`, `[Find]` | format measured; wording original |
| CB5 progress box | Project, Done/Compiling, Current line, Total lines, Hints/Warnings/Errors, OK on errors; 368×176, 30 ms tick | control set measured; layout **Derived** |
| VS.NET Output header | `------ Build started: Project: BevelApp1, Configuration: Debug .NET ------` | measured shape |
| VS.NET compile line | `Form1.cs(23,9): error CS0103: The name … does not exist in the current context` (and warning form) | measured format |
| VS.NET result line | `Build: 0 succeeded, 1 failed, 0 skipped` / `1 succeeded, 0 failed` | measured |
| VS.NET Task List | filter combo above `!/Description/File/Line` rows; red error and yellow warning 16×16 badges | layout measured; badges original |

- **Derived:** checker subset, missing-semicolon and unused-local rules, build tick 30 ms
  Studio / 120 ms Workbench, original band/progress/badge art, compile progress only in
  progress box. F8/Shift+F8 and Alt+F8/Alt+F7 follow 2002 bindings.

#### Find in Files

| Part | Value | Kind |
|---|---|---|
| CB5 Find Text | modeless dialog with Find and Find in Files tabs; Text to find, Case sensitive, Whole words only, Regular expressions, Direction (Forward/Backward), Find Next; 450×310 | control set measured; size/coords **Derived** |
| CB5 Find in Files page | same text/options; Where (project/open files/directories), Directory options group, OK/Cancel/Help (72×23) | control set/modal measured; disabled group/size **Derived** |
| CB5 messages row | `file(line): line text`, one line per hit; `[Grep]` tag | shape measured; tag/count **Derived** |
| VS.NET Find in Files | Find what, Look in, Match case, Match whole word, Use regex + syntax combo, Look in subfolders, File types, Display in Find 2, Find/Stop/Close/Help | controls measured; layout/button row **Derived** |
| VS.NET dialog margin | ~7–8 px below button row; outer size from content bottom 225 + 8 px | margin measured; sizing **Derived** |
| VS.NET criteria line | `Find all "x", Match case, Current Project` listing checked options + Look in | shape measured; order/commas **Derived** |
| VS.NET hit line | two-space indent, `C:\…\File.cs(23):` + two spaces + source line; one row per matching line | shape/grouping measured |
| VS.NET totals | `Total found: n    Matching files: n    Total files searched: n`; Total found counts matches | shape/counting measured; four-space separators **Derived** |
| Find Results 1 | read-only text window bottom tool group; double-click hit opens file line | behavior measured |

- Outer size in bevel: content edges 10 px inside client, button row ends y 225, 8 px bottom
  margin → 476×258 Classic, 476×265 XP, 486×269 Vista.
- **Derived:** regex subset (`.`, `*`, `^`, `$`, `[...]`, `[^...]`, `\`, rest literal);
  directory search disabled in Studio; Workbench Stop disabled and Find 2 not modeled;
  read-only designer/assembly files; Studio summary wording; status `Search complete`.
  F4/Shift+F4 cycle Find Results (Properties pane opens from View).

### Lock keys, drag and drop, IME, keyboard behavior

- Lock keys: browser exact (`Known`) after first key event via `getModifierState`; Windows,
  X11/Wayland, macOS inferred from presses; macOS Num/Scroll Lock `Unknown` without key.
  Initial value reports `false` with `Unknown` then `Inferred`; first press of already-on lock
  is one step behind.
- File drop: native `text/uri-list`, percent-decoded `file:` URIs, leading `/` before Windows
  drive removed; only `DndAction::Copy`; refusing widget rejects drag (OS no-drop cursor).
  Browser dropped files are names + UTF-8 bytes; `text` returns `None` for non-UTF-8.
- In-app drag: threshold `SM_CXDRAG`/`SM_CYDRAG` = 4 px (4 px jitter still a click); Ctrl =
  Copy, otherwise Move, refusing target NoDrop; Esc cancels. Tree feedback uses selection
  colors; text feedback draws 1 px insertion caret in text color. Payload moves within same
  text control, copies between controls.
- IME: enabled only when focused widget `has_caret()` and window focused; cursor area updated
  when caret rect changes; disabled when focus leaves text widget. Browser uses transparent
  `<textarea>` at caret, re-dispatching key events on canvas and mapping composition events to
  Ime Preedit/Commit; capture listener suppresses canvas blur. Notebook clipboard uses
  `Ui::set_clipboard_text`/`Ui::paste_into`; writes during `update` flush after update.
- Keyboard/focus rules: `Form::accelerators_first` offers focused caret widget the menu
  shortcut then `Form::on_key` first, except plain typing and text-local keys
  (`Ctrl/Cmd+A/C/X/V`, Shift+Delete, Ctrl+Insert, Shift+Insert); Esc excluded. Esc order:
  `menu_key`, drag cancellation, splitter cancellation, ancestor `dialog_key`, then focused
  widget, `Form::on_key`, cancel button when `!wants.all_keys`. Composite dialogs convert idle
  Esc to Cancel. `DesignSurface` keeps `Wants::all_keys = true`.
- Behavior values: scroll arrow repeat 200 ms initial / 50 ms repeat; wheel 3 lines per notch
  (`SPI_GETWHEELSCROLLLINES` default, overridable); double-click 500 ms, 4 px rectangle
  (2 px each axis); incremental search 1 s pause; single-line Ctrl+A absent Classic/XP, present
  Vista; caret blinks only in focused control of active window. `WS_GROUP` arrows move/wrap
  within range to next control. Drag/context-menu messages carry widget-local points and do
  not change selection.
- Wheel: Windows asks winit for raw notches and reads `SPI_GETWHEELSCROLLLINES` at startup
  (default 3, min 1). Linux non-value120 wheel click = 15 logical px, line = 15 px /
  wheel_lines (5 px default); other platforms 13 logical px text line. ScrollBox increment 8 px
  (VCL `TControlScrollBar.Increment`). Browser `DOM_DELTA_PAGE` handled as viewport height of
  13 px lines.
- Auto-hide flyouts stay open while pointer is inside flyout/edge tab/owned popups or keyboard
  focus is inside; click outside closes immediately.
- Toolbar large-button caption spacing 3/1/3; `TooltipImagePosition` gap 6 px, image cap
  256 px.

### Frame and control fidelity: Classic, XP, Vista

**Classic** (XP SP3 Windows Standard face `#d4d0c8`, caption `#0a246a → #a6caf0`;
Windows Classic face `#c0c0c0`):

- Frame 4 px (`face,white,face,face` top/left; `face,face,808080,404040` right/bottom),
  18 px caption, 16×13 buttons, 16×14 metric? caption button 16×13.
- Title centered over caption plus fixed 3 px top border:
  `caption.y + (18 − 13 + 1)/2 − (caption.y − outer.y − 3)`; resizable titles move up 1 px.
- Caption glyphs: Minimize 6×2 bar at +4,+9; Maximize 9×9 box at +3,+2; Close 7-row X at
  +4,+3; Help 10×9 "?" at +3,+2; disabled/embossed uses `808080` + white.
- Size grip 12×12 white/`808080` diagonals in the size box of whichever scrolled control
  owns client bottom-right corner, only with both bars, resizable and unmaximized.
- Menu bar item box rows 23–39, `808080` top/left + white bottom/right; Classic
  `menu_bar_item_inset` 0, non-themed title cell at `y + 2`. Menu check column 17 px (text at
  x 17 in item). Classic menu/tooltip shadow 5 px with alpha ramp over white 142/171/212/
  241/252 (measured `8e8e8e ababab d4d4d4 f1f1f1 fcfcfc`).
- Trackbar: channel at client row +8 (`808080`, `404040`, face, white), thumb top +1, ticks
  uniform 2 px tall, 6 ticks for frequency-2 0..10; `thumb_across` 1, TopLeft 9.
- Status bar: bar top face, one white row at y+1, panes start 4 px down (`808080` top/left,
  white bottom/right), text ink 8 px below bar top, Classic status text top-aligned
  (`panel.y + 2`); `status_top` 4, `status_text_left` 2; Vista pinned `status_top: 2`,
  `status_text_left: 4`, `menu_bar_item_inset: 1`.
- Spin: buddy flush with edit right edge, 16 px wide, full height minus 1 row; halves
  `[face, dark_shadow]` + `[highlight, shadow]`, arrows 3×2 (`.#.`/`###`); edit border covers
  `width − 16`. Captured buttons 16×10 with 1 px face margin, `808080`/`404040` shadow.
- Push buttons, check boxes (13×13, `808080` top/left, `404040` inner, white face, black
  check), group boxes (etched y68, 7 px caption gap, ink rows 65–73), edits (2 px sunken
  `808080`/`404040`/light/white), combo (raised button 1 px face margin, white highlight,
  `808080`+`404040` shadow, 7×4 chevron), scroll bars (up/down glyphs, 4-row channel, 16 px
  dithered track, white inset), tabs (2-row page join), tree (9×9 +/- boxes, 5 px signs,
  dotted guides), toolbar (23/24 px grid, raised separators), tooltip (1 px black frame on
  `#ffffe1`) match pixel evidence.

**XP** (Luna captures; schemes Blue/Olive/Silver).

- Caption: 30 px; side borders rows 5–29 use 11-column horizontal ramp from edge roles into
  body (Blue edge ramp `0018ab → 001abc → 0020c8 → 001fd2 → 0023d6 → 001acf`); top corners
  hard radius 7, transparent run 5,3,2,1,1 per row, row 0 `004bcd → 005ae4`; ten one-row
  corner patterns. Restore glyph two overlapping 10×10 outlines (2 px top edges, 1 px
  sides/bottom). Maximized: sits at `(-frame,-frame)`; visible caption `caption_height −
  border` = 26 rows, client starts row 26, buttons move up by frame and in all but last
  outline pixel (top 2, right 3), caption rows `3f97ff 2b90ff 0372ff 0365f1 025fec 015ae8`
  approximate reference, 3 px max right border.
- Controls: combo button TrueSize 15×17 (`combo_button_width: 15`), 1 px white inset
  top/right/bottom, `e1eafe → cad8f9 → b0c5f2`, 9×6 chevron 6 px down; combo field normal
  border `#7f9db9`, hot button scheme roles (`combo_button_hot_*`). Spin 15×8/15×9 halves
  with diagonal gloss, white right column, 7×4 chevrons 3 px in. Scroll track 17 px, edges
  `eeede5`, cream `f3f1ec → fefefb`, no rules; arrows 17×17 cell, 13×13 face, 1 px white
  inset, 9×6 `4d6185` chevron; thumb 17×11 vertical / 11×17 horizontal with 5 px fixed ends,
  blue gloss + gripper, `7c9fd3` line below face. Selected tab `e68b2c` row then two `ffc83c`
  rows, white face. Trackbar green top `6fd16e → 21b81f` 4 px band, channel `b5c4cd`, thumb
  11×20. Checkbox 13×13 `e2e2dd → ffffff`, `#1c5180` border, `#21a121` mark.
- `field_border` 1 px XP/Vista (Classic 2): scroll bars inset against field border; 17 px XP
  bar touches 1 px `7f9db9` border with bar's 1 px white inset; scroll corner square filled
  `Scheme::button_face`. Scroll-bar button face square inside 1 px white inset.
- Top-corner resize hit zone = `max(16, caption_button_width)` square each top corner (21 px
  XP, 28 Vista), after button and icon checks.
- Interactive states: close hot plate `ffb3ab`/`fb8a7a`/`e86552`/`a83a28` (top 6% hold then
  diagonal, no dark rim); close pressed `5a1d0d`/`a03216`/`b83b1b`/`bf3d1c`; inactive caption
  buttons use `caption_inactive_light → caption_inactive_edge` (min/max/restore/help) and
  `caption_button_inactive_top/bottom` (close); close inactive plate `b29aa8 → af7589`.
  Inactive captions Blue `9db9eb → 7b97e0` with `98b2e8` top, Olive `edebd3 → d4d7bb`,
  Silver `ffffff`/`eceef5 → d7d7e3`/`dbdde6`. Menu bar Blue/Olive `ece9d8`, Silver `e0e2eb`;
  popup white, border `aca899`/`9d9da1`; hot item `316ac5`/`93a070`/`bbb7c7`; Silver hot ink
  black, Blue/Olive white. Combo hot Silver border `5b6665`, white face with `d9dae4` bottom,
  arrow `202020`; Blue border ramp `cfdbec → 87a0de` (bevel flat `9db3e6`) face
  `fdffff → c8e1fb`; Olive flat border `9dab77`, ring `dae8b9`, face `c8d5aa → c3d096`. Open
  combo keeps normal/hot art. Push buttons OK default `003c74`/`cee7ff`/`bcd4f6` face
  `fcfcfb → f0f0ea` with `89ade4`/`6982ee`/`003c74`; Blue hot ring `f8b330 → e59700`;
  pressed faces Olive `dedfcb → f0edda`, Silver `ddddd5 → c8c7d9`; normal pressed
  `dcdcd3 → eaeae4`. Scroll bars Olive `e6ecd0 → c4d1a4`, Silver `ebedf2 → c6cad6`.
  Tabs selected top lines Olive `cf7225`+`e3914f`, Silver `e68b2c`+`ffc83c`, face `fcfcfe`,
  side `919b9c`.
- **Derived:** XP inactive caption edge art; hot/pressed caption variants per scheme; Blue
  hot combo outline gradient; Olive/Silver close plates; inactive close plate blends
  (`d7b092`/`a86f84` Olive, `dea5a9`/`c98f95` Silver); spin halves one row short (17 px
  buddy 8+9 vs 18 px reference); scrollbar chevrons rotated; trackbar 11×20 thumb; status
  bar inner line.

**Vista Basic** (Aero Basic):

- Frame: 9 px total (`border_width: 6` plus bands): black outline, white, six `bad2ea`
  columns, darker inner edge (`b5cfe7` left, `a4c9e3` right), bottom `b7d9ed` row, six
  `b9d1ea` rows, `28cfe4`, black. Caption 30 px, buttons 28×15 glass plates. Top-left
  staircase `(4,0) (2,1) (1,2) (1,3) (0,4)` with `424242`/`8f8f8f`/`e4e4e4` inner glow;
  top-right radius 6 mirrored, per-row rim offsets 4,2,1,1,0, cyan tints `dbe9ec`, `d2f0f7`,
  `a9d6e0`, `aee9f4`, clipped `3fcef2` inner line starting row 4. Bottom corners square.
  Caption text ink starts 22 px from outer left (icon at 4–20), lowercase cell 9 px below
  top (`content.left` 22). Caption rim `#343434`, inner highlight `#424242`/`#8f8f8f`/
  `#e4e4e4`/`#f7f7f7`; caption/frame seam keeps `#343434`→`#000000`.
- Maximized: 20 visible caption rows (`maximized_caption_height: 20`), first face row 20,
  rim `343434`, rows 1..19 `98b4d0 → b9d1ea`, buttons start 2 rows down
  (`maximized_caption_button_top: 2`), keep inner frame edges (`b5cfe7`/`a4c9e3`),
  `b7d9ed` bottom row, `c6deee` inner column first/last client rows, close cell ends 3 px
  from right.
- Caption buttons normal plate border `5d6f88`, rows `dfe8f2`, `c3d4e7`, `c1d3e7`,
  `bed3e8`, `98b1cc` shelf row 7, `9eb7d1`→`b7d0e9`, `d9e7f4` bottom highlight, `697a92`
  last row; minimize 11×5 plate at (8,7) with 9 px white core; maximize 11×9 window at
  (8,3), 9 px `fcfcfc` body, 3×3 face hole; close X 11×9 3 px strokes at (8,3) with 37-pixel
  core; single close 42×15 centered at (16,2). Hot plate border `838ea8`, `d6ebfa`→
  `aad5f3`→`7dbee9`, hard `2d73a3` row 7, `2c7baf`/`2c9ad0`/`24c6eb`/`85eff9`; hot close
  `f4d3cc`→`e9a99c`→`b8432c`→`d58576`→`ecc6c0`. Pressed border `535f6d`, corners
  `8ea6bd`, `627283`, `acbec9`→`7f9aac`→`5a748a`, row-7 `203b52`, `278791`→`27c9c8`→
  `67e6e4`; close pressed `e6d0c3`→`cfa38b`→`871900`→`934412`→`c4954c`→`f5ec6a`. Inactive
  buttons border `838ea8` (corners `bac6d6`/`949fb5`), rows `d1dbe5`, `bdcbda`, `c4d1e1`,
  `cbd9e9`, `cedceb`, `dfe8f3`, bottom `8893ad`; inactive close plate `f4d3cc → b8432c →
  ecc6c0`. Inactive title `434e54`; caption `bfcddb`→`d4e2ef`, `d6e3f1`, `d7e4f2`, rim
  `4d4d4d`; inactive maximized `c5daed`/`b7d5ea`/`c7e2f1`.
- Controls: push buttons 21 px reference: 1 px `707070`, `fcfcfc` inset, 17-row `f2f2f2 →
  cfcfcf`, `f3f3f3` bottom highlight, corner radius 2/inner 1. Default OK outer `3c7fb1`,
  inner `3bd6fd`, face `bfecf8`/`eef4f7`. Hot default uses `Button.PushButton.HotDefault`:
  outer `3c7fb1`, `fafdfe`→`eaf6fd`→`e1f3fc`→`bee6fd`→`a7d9f5`. Unchecked checkbox 13×13
  border `8e8f8f`, 1 px `f4f4f4` inset, 9×9 diagonal `aeb3b9 → f6f6f6`; checked blue tick
  `455a92`/`6577a5` on `f4f4f4`. Group box caption indent 22 px (`content.left`), line
  `d5dfe5` at +5. Edits: 1 px `a9b4bf` top, `c6deee` inner; focused `646464` box.
- Combo: normal field `b5cfe7` left/right/bottom, white face; focused top `3d7bad`. Drop
  button normal has no plate, black 6×4 filled triangle; hot 17 px `fafdfe → a7d9f5` plate
  with `3c7fb1` border; open border `2c628b`, top `6a767d`/`b9c5cd`, body `ddeef7`, bottom
  `68b3db`. Spin buttons 15×(9+9) face `fcfcfc → f1f1f1 → e8e8e8 → d1d1d1 → f3f3f3`, border
  `abadb3`, 5×3 blue `7085d1` triangles.
- Scroll bars: track `e3e3e5 → e7e7e9 → ededef → f2f2f4`; 16 arrow parts draw track with
  7×4 filled chevron lighter right side; thumb border `c8c8c8`, normal face horizontal
  `e3e3e3 → f2f2f2` rim `#e2e2e2`, bottom row `#eaeaea`. Tabs: selected starts 2 px higher,
  white face, no bottom border; unselected 19-row `fcfcfc → cfcfcf` with `dddddd` step at
  y93, borders `898c95`; hot `fcfcfc → e4e4e4`. Trackbar groove `b0b0b0`, 2×`e7eaea`,
  `fcfcfc`, ticks `c4c4c4` 10 px, thumb 11×20 pointed outline `707070`. Menu bar 18 rows
  `fefeff → f6f8fc → e8ecf6 → d4dbed` at 0.39 → `e1e6f6`, 1 px `b6bccc`; hot item 1 px
  `404247` outline, `9fa0a2 → b6b8bb → c8cad0 → d5dae9`; popup hot item `a8d8eb` left line,
  `ecf2f5 → dbecf4`. Tooltip border `767676`, white→`e5e6f0`, 5 px shadow. Status bar white
  1 px top, `f1edec` face, white separator, `d7e4f2` grip area.
- **Derived:** hot/pressed caption variants (minimize/restore hover reuse maximize plate,
  close hot lighter version), inactive hot/pressed same as normal, inactive maximized edge
  roles within 2–3 per channel, push button pressed `bcd8ee → 94bcd8` border `3f6f9f`,
  spin 8/9 halves one row short, 25 px stretched push button, tooltip shadow ramp, 22 px
  combo button compressed to 18 px, menu font substitution, maximized 8-stop gradients,
  scrollbar thumb 16×16 9-slice from earlier measurement.

### Rotated text and misc app-facing helpers

- `TextRotation::{None, Cw90, Ccw90}`: quarter-turn transposes glyph quads (GDI 900/2700
  escapements); Cw90 reads top-to-bottom and grows right, Ccw90 bottom-to-top grows left;
  no filtering. Auto-hide left/right labels use Cw90 with 8×8 glyph above; Ccw90 **Derived**.
- Hover/focus: `Ui::focused()` newest open form focused widget; `Ui::hovered()` widget under
  pointer cleared over popups/outside windows; `FormBuilder::on_focus_change` fires only for
  user focus changes. Tree/list hover clears on header/scrollbar early exits.
- Bold labels set `TextStyle::bold` on existing UI face/size; wrap and AutoSize measure with
  bold strike.

## Appearance parity

This section is the single source of truth for how close bevel's drawing is to the real operating
systems, widget by widget and state by state. It answers one question: **what has actually been
measured, what is derived, and what is still missing?**

This section is a record, not a gate. Art is drawn from original primitives (DESIGN.md §7.4),
so a *measured* cell means the geometry and colors were read from a lossless capture and the
part was rebuilt from those numbers; it never means pixels were copied. A *derived* cell is a
plausible construction from a measured neighbor, the scheme palette or another theme, with the
basis named. A *missing* cell is a state bevel does not draw distinctly today. Do not promote a
cell to *measured* without a capture file to point at.

### Legend and sources

Columns are the three shipped looks at 1× and at 2×:

- **Classic** — bevel's code-drawn Win32/VCL classic look, with the **Windows Standard** and
  **Windows Classic** schemes.
- **XP** — Luna Blue by default. Olive Green and Silver are noted where they differ; the three
  schemes share geometry, and their measured color deltas are recorded here.
- **Vista** — Windows Vista Basic (Aero Basic) for the XPDM QXL driver. It is the only Vista
  scheme bevel ships.
- **2×** — whole-number `ui_scale = 2` (DESIGN.md §8). There is no 2× OS capture: this column
  records whether the 1× look survives nearest-neighbor scaling, and which test covers it.

Cell notation:

| Cell | Meaning |
| --- | --- |
| `measured (xp/04)` | geometry/color read from `target/reference/vm/xp/04-*`; the full name is in the capture list below |
| `measured (xp-classic/04)` | read from the Windows Classic scheme capture set |
| `measured (Win98; Classic)` | read from an archived Windows 98/2000 screenshot recorded in the Classic measurement rounds (Classic has no VM captures of its own) |
| `derived (derived)` | constructed from measured neighbors or the scheme palette; the measurement notes call it "Derived, not seen" |
| `derived (2× sheet)` | the 1× art is drawn through the 2× path, covered by a committed 2× snapshot |
| `missing` | no distinct drawing or no coverage; a gap |
| `n/a` | the state does not exist for that widget/theme |

Capture numbers are the untracked lossless QEMU sets. `target/reference/vm/INDEX.md` is the
index described in [docs/testing.md](testing.md) §5; it is not committed and was not present
in this worktree, so the capture names below are the ones the repository's tests and
measurement notes actually record. The file suffix is `.png` and the guest resolution is 800×600 at 96 DPI unless
noted.

#### Capture list used here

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

**Classic measurements**: the archived Windows 98/2000 screenshots and GUIdebook crops recorded
in the measurement notes. They are not VM captures; the cells say `Win98; Classic` or
`Win98/2000; Classic`.

#### Harnesses, tests and snapshots used as evidence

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

### Coverage summary

| Area | Classic | XP | Vista | Worst open gap |
| --- | --- | --- | --- | --- |
| Window frame/caption | measured | measured (all schemes) | measured | tool-window captions derived |
| Menus | measured | measured | measured | disabled/check/radio marks derived |
| Push buttons | measured | mostly measured | mostly measured | XP hot/pressed, Vista disabled |
| Check/radio | measured | all radio states measured (xp/85–89, 91–95, 97–101) | all radio states measured (vista/81–85) | disabled radio/checkbox art derived |
| Edit/Memo | measured | measured | measured | disabled/read-only art partly derived |
| Combo | measured | measured (all schemes) | measured | list popup is composed, not measured |
| Scroll bars | measured | normal measured, hot/pressed derived | normal measured, thumb missing | hot/pressed/disabled thumb and arrows |
| Tabs/pages | measured | measured (selected/normal) | measured (; the earlier JPEG estimate is superseded) | XP/Vista hot, pressed and disabled tabs |
| Lists/Tree/Header | measured (Win98 + xp-classic/31) | measured (trees, lists, headers: xp/63–71) | measured (trees, lists, headers: vista/61–69) | large-icon/compact view hot states |
| Toolbar/status | measured | measured | measured | hot/pressed/checked toolbar buttons |
| Progress/trackbar | measured/derived | trackbar measured, progress derived | segmented measured, standard derived | progress states |
| Dock/MDI | code-drawn (Classic) | derived | derived | floating/tool-window chrome |
| Grid/property grid | measured (VCL) | measured (VS2002) | measured (VS2002) | in-cell editor chrome |
| Calendar/date picker | measured | measured | measured | hot/adjacent-month states |
| Dialogs | measured (Classic VM set) | measured | measured | Vista common dialogs stay XP layout (decision) |
| Design surface | derived | derived | derived | 2002 capture is a screenshot, not a VM set |

### Window chrome

Parts: `Window.Frame.{Resizable,Fixed}`, `Window.Caption{,.Fixed,Maximized}.{Active,Inactive}`,
`Window.SmallCaption`, `Window.{Minimize,Maximize,Restore,Close,Help}Button.*`,
`Window.SmallCloseButton.*`, `Window.SizeGrip`, `Window.CloseButtonSingle.*` (Vista).

| Widget / state | Classic 1× | Classic 2× | XP 1× | XP 2× | Vista 1× | Vista 2× |
| --- | --- | --- | --- | --- | --- | --- |
| Resizable frame, active/inactive | measured (xp-classic/01) | derived (hidpi doubling) | measured (xp/10, xp/16, xp/42 active; xp/90, xp/96, xp/102 inactive) | derived (xp_frames_2x) | measured (vista/40) | derived (vista_frames_2x) |
| Fixed-dialog frame | measured (xp-classic/50) | derived (hidpi doubling) | measured (xp/04; xp/50) | derived (xp_frames_2x) | measured (vista/04) | derived (vista_frames_2x) |
| Caption active, resizable | measured (xp-classic/01) | derived (hidpi doubling) | measured (xp/01, xp/42) | derived (xp_frames_2x) | measured (vista/40) | derived (vista_frames_2x) |
| Caption inactive | measured (xp-classic/01) | derived (hidpi doubling) | measured (xp/40 preview; xp/32, xp/34) | derived (xp_frames_2x) | measured (vista/48) | derived (vista_frames_2x) |
| Caption maximized active/inactive | measured (xp-classic/01) | derived (hidpi doubling) | measured (xp/44) | derived (xp_frames_2x) | measured (vista/47, vista/48) | derived (vista_frames_2x) |
| Fixed-dialog caption | measured (xp-classic/50) | derived (hidpi doubling) | measured (xp/04, xp/06) | derived (xp_frames_2x) | measured (vista/04) | derived (vista_frames_2x) |
| Small tool-window caption | missing | missing | derived (atlas comment) | missing | derived (atlas comment) | missing |
| Caption minimize normal | measured (xp-classic/01) | derived (hidpi doubling) | measured (xp/01) | derived (xp_frames_2x) | measured (vista/41) | derived (vista_frames_2x) |
| Caption minimize hot | derived (Win98) | missing | derived (no capture) | missing | derived (43/45 hover maximize) | missing |
| Caption minimize pressed | derived (Win98) | missing | derived (no capture) | missing | measured (vista/44) | derived (vista_frames_2x) |
| Caption minimize disabled | derived (Win98) | missing | derived (derived) | missing | derived (no capture) | missing |
| Caption minimize inactive | derived (Win98) | missing | measured (xp/40 preview) | derived (xp_frames_2x) | measured (vista/48) | derived (vista_frames_2x) |
| Caption maximize/restore normal | measured (xp-classic/01) | derived (hidpi doubling) | measured (xp/01) | derived (xp_frames_2x) | measured (vista/41) | derived (vista_frames_2x) |
| Caption maximize hot | derived (Win98) | missing | derived (no capture) | missing | measured (vista/43, vista/45) | derived (vista_frames_2x) |
| Caption maximize pressed | derived (Win98) | missing | derived (no capture) | missing | measured (vista/46) | derived (vista_frames_2x) |
| Caption maximize disabled | derived (Win98) | missing | derived (derived) | missing | derived (no capture) | missing |
| Caption maximize inactive | derived (Win98) | missing | measured (xp/40 preview) | derived (xp_frames_2x) | measured (vista/48) | derived (vista_frames_2x) |
| Caption close normal | measured (xp-classic/01) | derived (hidpi doubling) | measured (xp/42) | derived (xp_frames_2x) | measured (vista/41) | derived (vista_frames_2x) |
| Caption close hot | derived (Win98) | missing | measured (xp/45) | derived (xp_frames_2x) | measured (vista/43–46) | derived (vista_frames_2x) |
| Caption close pressed | derived (Win98) | missing | measured (xp/46) | derived (xp_frames_2x) | measured (vista/42) | derived (vista_frames_2x) |
| Caption close disabled | derived (Win98) | missing | derived (derived) | missing | derived (no capture) | missing |
| Caption close inactive | derived (Win98) | missing | measured (xp/40 preview) | derived (xp_frames_2x) | measured (vista/48) | derived (vista_frames_2x) |
| Help button normal/hot/pressed/disabled/inactive | derived (Win98) | missing | derived (derived) | missing | derived (no capture) | missing |
| Small close button normal/hot/pressed/disabled | missing | missing | derived (atlas comment) | missing | derived (atlas comment) | missing |
| Single dialog close (Vista) normal/hot/pressed/inactive | n/a | n/a | n/a | n/a | measured (vista/40, 41, 42, 48) | derived (vista_frames_2x) |
| Size grip | measured (Win98; Classic) | derived (hidpi doubling) | measured (xp/26 corner) | derived (xp_widgets_2x) | measured (vista/15 grip area) | derived (vista_widgets_2x) |

### Menus

Parts: `Menu.Bar.Normal`, `Menu.BarItem.{Hot,Pressed}`, `Menu.PopupFrame`,
`Menu.PopupBackground`, `Menu.PopupItem.{Normal,Hot}`, `Menu.CheckMark.*`, `Menu.RadioMark.*`,
`Menu.Separator`, `Menu.SubmenuArrow`, `Menu.Gutter` (Vista), the five-step shadow, and the
opt-in flat command-bar style (`CommandBarStyle::Flat`, opt-in).

| Widget / state | Classic 1× | Classic 2× | XP 1× | XP 2× | Vista 1× | Vista 2× |
| --- | --- | --- | --- | --- | --- | --- |
| Menu bar normal | measured (xp-classic/02) | derived (hidpi doubling) | measured (xp/02, 11, 17) | derived (xp_widgets_2x) | measured (vista/40, 17) | derived (vista_widgets_2x) |
| Menu bar hot/open item | measured (xp-classic/34) | missing | measured (xp/02, 11, 17) | derived (xp_menu_open) | measured (vista/17) | missing |
| Menu bar pressed item | measured (xp-classic/34) | missing | measured (xp/02) | missing | measured (vista/17) | missing |
| Menu bar disabled item | n/a (no disabled top item) | n/a | n/a | n/a | n/a | n/a |
| Popup frame/background | measured (xp-classic/03) | derived (hidpi doubling) | measured (xp/02, 03) | derived (xp_widgets_2x) | measured (vista/18, 19) | derived (vista_widgets_2x) |
| Popup item normal | measured (xp-classic/03) | derived (hidpi doubling) | measured (xp/02, 03) | derived (xp_widgets_2x) | measured (vista/18) | derived (vista_widgets_2x) |
| Popup item hot | measured (xp-classic/03) | missing | measured (xp/02, 11, 17) | derived (xp_menu_open_*) | measured (vista/19) | derived (vista_flat_menu_file) |
| Popup item disabled text/icon | derived (Classic text rules) | missing | derived (Classic text rules) | missing | derived (gray text) | missing |
| Check mark normal/hot | derived (no capture Classic notes) | missing | derived (derived) | missing | derived (derived) | missing |
| Radio mark normal/hot | derived (no capture Classic notes) | missing | derived (derived) | missing | derived (derived) | missing |
| Separator | measured (xp-classic/03) | derived (hidpi doubling) | measured (xp/02) | derived (xp_widgets_2x) | measured (vista/18) | derived (vista_widgets_2x) |
| Submenu arrow | derived (no capture Classic notes) | missing | measured (xp/02) | derived (xp_widgets_2x) | measured (vista/18) | derived (vista_widgets_2x) |
| Shortcut text column | measured (xp-classic/03) | derived (hidpi doubling) | measured (xp/02) | derived (xp_widgets_2x) | measured (vista/18) | derived (vista_widgets_2x) |
| Icon/check gutter + etched line | n/a | n/a | n/a | n/a | measured (vista/18) | derived (vista_widgets_2x) |
| Popup shadow | measured (Win98; Classic) | derived (hidpi doubling) | measured (xp/02) | derived (xp_widgets_2x) | measured (vista/18/19) | derived (vista_widgets_2x) |
| Flat menu bar (command style) | derived (VS2002 screenshot) | derived (flat_menu_file_2x) | derived (VS2002 screenshot) | derived (flat_menu_file_2x) | derived (VS2002 screenshot) | derived (flat_menu_file_2x) |
| Flat popup, hot/checked/disabled rows | derived (VS2002 screenshot) | derived (flat_menu_file_2x) | derived (VS2002 screenshot) | derived (flat_menu_file_2x) | derived (VS2002 screenshot) | derived (flat_menu_file_2x) |

### Tooltips

| Widget / state | Classic 1× | Classic 2× | XP 1× | XP 2× | Vista 1× | Vista 2× |
| --- | --- | --- | --- | --- | --- | --- |
| Tooltip box | measured (Win98; Classic) | derived (tooltip_2x) | measured (xp/47) | derived (tooltip_2x) | measured (vista/49) | derived (tooltip_2x) |
| Tooltip shadow | measured (Win98; Classic) | derived (tooltip_2x) | measured (xp/47) | derived (tooltip_2x) | measured (vista/49) | derived (tooltip_2x) |

### Push buttons, check boxes and radio buttons

Parts: `Button.PushButton.{Normal,Hot,Pressed,Disabled,Default,Focused,Halo}` and Vista's
`HotDefault`; `Button.CheckBox.{Unchecked,Checked}{Normal,Hot,Pressed,Disabled}`;
`Button.RadioButton.*`; `Button.GroupBox.Normal`.

| Widget / state | Classic 1× | Classic 2× | XP 1× | XP 2× | Vista 1× | Vista 2× |
| --- | --- | --- | --- | --- | --- | --- |
| Push button normal | measured (xp-classic/04) | derived (hidpi doubling) | measured (xp/40) | derived (xp_controls_2x) | measured (vista/04) | derived (vista_controls_2x) |
| Push button hot | measured (Win98; Classic) | derived (hidpi doubling) | derived (05 hovers a disabled Apply) | derived (xp_controls_2x) | measured (vista/05) | derived (vista_controls_hot_button) |
| Push button pressed | measured (Win98; Classic) | derived (hidpi doubling) | derived (no capture) | derived (xp_controls_pressed_button) | derived (no capture) | derived (vista_controls_pressed_button) |
| Push button disabled | measured (Win98; Classic) | derived (hidpi doubling) | measured (xp/77) | derived (xp_controls_2x) | measured (vista/75) | derived (vista_controls_2x) |
| Push button default | measured (Win98; Classic) | derived (hidpi doubling) | measured (xp/40) | derived (xp_controls_2x) | measured (vista/04) | derived (vista_controls_2x) |
| Push button focused (keyboard) | derived  | missing | derived (no capture) | missing | derived (no capture) | missing |
| Push button with image (enabled/disabled) | derived  | missing | derived  | missing | derived  | missing |
| Push-like toggle button off/on | derived (sunken edge + checker) | missing | derived (Pressed part) | missing | derived (Pressed part) | missing |
| Push-like toggle button disabled/focused | derived  | missing | derived  | missing | derived  | missing |
| Push button default + hot | n/a | n/a | n/a (no part; falls back) | n/a | measured (vista/05) | derived (vista_controls_hot_default_button) |
| Check box unchecked normal | measured (Win98) | derived (hidpi doubling) | measured (xp/72) | derived (xp_controls_2x) | measured (vista/70) | derived (vista_controls_2x) |
| Check box checked normal | measured (Win98) | derived (hidpi doubling) | measured (xp/75) | derived (xp_controls_2x) | measured (vista/73) | derived (vista_controls_2x) |
| Check box hot (checked/unchecked) | derived  | missing | measured (xp/73, xp/76) | derived (xp_controls_hot_check) | measured (vista/71, vista/74) | derived (vista_controls_hot_check) |
| Check box pressed | derived  | missing | measured (xp/74) | missing | measured (vista/72) | missing |
| Check box disabled | derived (Win98 Classic notes) | missing | derived (derived) | missing | derived (derived) | missing |
| Check box focused | derived  | missing | derived  | missing | derived  | missing |
| Radio button checked/unchecked normal | measured (Win98) | derived (hidpi doubling) | measured (xp/85, xp/91, xp/97) | derived (xp_controls_2x) | measured (vista/81) | derived (vista_controls_2x) |
| Radio button hot/pressed | derived  | missing | measured (xp/86–89, xp/92–95, xp/98–101) | derived (xp_controls_hot_radio, xp_controls_pressed_radio) | measured (vista/82–85) | derived (vista_controls_hot_radio, vista_controls_pressed_radio) |
| Radio button disabled | derived (Win98 Classic notes) | missing | derived (derived) | missing | derived (derived) | missing |
| Group box normal | measured (Win98; Classic) | derived (hidpi doubling) | measured (xp/04) | derived (xp_controls_2x) | measured (vista/04) | derived (vista_controls_2x) |

### Edit, Memo and spin edit

Parts: `Edit.Field.{Normal,Focused,Disabled,ReadOnly}`, `Spin.{Up,Down}.*`; Memo reuses the
edit field plus its gutter, marks and decorations (code-drawn).

| Widget / state | Classic 1× | Classic 2× | XP 1× | XP 2× | Vista 1× | Vista 2× |
| --- | --- | --- | --- | --- | --- | --- |
| Edit normal | measured (Win98) | derived (hidpi doubling) | measured (xp/04, xp/50) | derived (xp_controls_2x) | measured (vista/50) | derived (vista_controls_2x) |
| Edit focused | measured (Win98) | derived (hidpi doubling) | measured (xp/50 field) | derived (xp_edit_selection) | measured (vista/13, 14) | derived (vista_edit_selection) |
| Edit read-only | derived  | missing | derived (derived) | missing | derived (derived) | missing |
| Edit disabled | measured (Win98) | derived (hidpi doubling) | derived (derived) | missing | derived (derived) | missing |
| Edit selection | measured (Win98) | derived (hidpi doubling) | measured (xp/50 selection color) | derived (xp_edit_selection) | measured (vista/13/14) | derived (vista_edit_selection) |
| Memo field/scroll bars | measured (Win98; Classic) | derived (hidpi doubling) | measured (xp/01) | derived (memo_xp_2x) | measured (vista/15) | derived (memo_vista_2x) |
| Memo line-number gutter | derived (code) | missing | derived (code) | derived (memo_gutter_xp) | derived (code) | derived (memo_gutter_vista) |
| Memo marks/decorations | derived (code) | missing | derived (code) | derived (memo_marks_xp) | derived (code) | derived (memo_marks_vista) |
| Spin up/down normal | measured (Win98) | derived (hidpi doubling) | measured (xp/24 time field) | derived (propedit_spin_edit_classic) | measured (vista/13) | derived (vista_widgets_2x) |
| Spin up/down hot | derived  | missing | derived (no capture) | missing | derived (no capture) | missing |
| Spin up/down pressed | derived  | missing | derived (no capture) | missing | derived (no capture) | missing |
| Spin up/down disabled | derived  | missing | derived (derived) | missing | derived (derived) | missing |

### Static text, labels and images

Labels are unframed text drawn in the scheme/theme text role; ImageView hosts an app image.

| Widget / state | Classic 1× | Classic 2× | XP 1× | XP 2× | Vista 1× | Vista 2× |
| --- | --- | --- | --- | --- | --- | --- |
| Label normal text | measured (Win98) | derived (hidpi doubling) | measured (xp/04) | derived (xp_widgets_2x) | measured (vista/04) | derived (vista_widgets_2x) |
| Label disabled text | derived  | missing | derived (scheme button shadow/highlight) | missing | derived (derived) | missing |
| Label background/transparent | measured (Win98) | derived (hidpi doubling) | measured (xp/04) | derived (xp_widgets_2x) | measured (vista/04) | derived (vista_widgets_2x) |
| Wrap/clip/alignment | measured (Win32 metrics) | derived (hidpi doubling) | derived (same metrics) | missing | derived (same metrics) | missing |
| Image label (optional image left) | derived  | missing | derived  | missing | derived  | missing |
| LinkLabel normal/hover/focused | derived (scheme link) | missing | derived  | missing | derived  | missing |
| ImageView scaling/filtering | n/a (app image) | n/a | n/a | n/a | n/a | n/a |

### Combo boxes

Parts: `ComboBox.Field.{Normal,Hot,Focused,Disabled}`, `ComboBox.DropButton.*`,
`ComboBox.Arrow.*`, and the popup list (ListBox/menu painting).

| Widget / state | Classic 1× | Classic 2× | XP 1× | XP 2× | Vista 1× | Vista 2× |
| --- | --- | --- | --- | --- | --- | --- |
| Combo field normal | measured (Win98; Classic) | derived (hidpi doubling) | measured (xp/30 blue, 31 olive, 34 silver) | derived (xp_widgets_2x) | measured (vista/50) | derived (vista_widgets_2x) |
| Combo field hot | measured (Win98; Classic) | derived (hidpi doubling) | measured (xp/31, 34) | derived (xp_combo_hot_*) | measured (vista/51) | derived (vista_combo_hot) |
| Combo field focused | measured (Win98; Classic) | derived (hidpi doubling) | derived (field border) | derived (xp_combo_hot_*) | measured (vista/14) | derived (vista_combo_open) |
| Combo field disabled | measured (Win98; Classic) | derived (hidpi doubling) | derived (derived) | missing | derived (derived) | missing |
| Drop button normal | measured (Win98; Classic) | derived (hidpi doubling) | measured (xp/30) | derived (xp_widgets_2x) | measured (vista/50) | derived (vista_widgets_2x) |
| Drop button hot | derived (Classic) | missing | measured (xp/31) | derived (xp_combo_hot_*) | measured (vista/51) | derived (vista_combo_hot) |
| Drop button pressed/open | derived (Classic) | missing | measured (xp/32, 33, 35) | derived (xp_combo_open_*) | measured (vista/52) | derived (vista_combo_open) |
| Drop button disabled | derived (Classic) | missing | derived (derived) | missing | derived (derived) | missing |
| Arrow glyph normal/hot/pressed/disabled | derived (Classic) | missing | measured (xp/30; arrow) | derived (xp_widgets_2x) | measured (vista/50) | derived (vista_widgets_2x) |
| Drop-down list (rows, selection) | measured (Win98; Classic) | derived (hidpi doubling) | derived (uses ListBox parts) | missing | derived (uses ListBox parts) | missing |
| Folder-tree drop-down (common dialogs) | n/a | n/a | derived (flattened combo) | missing | derived (flattened combo) | missing |

### Scroll bars, scroll box and splitters

Parts: `ScrollBar.{ArrowBtn.{Up,Down,Left,Right},ThumbVert,ThumbHorz,Track,GripperHorz,GripperVert}.*`,
`Window.SizeGrip`, `Splitter.{Horiz,Vert}.Normal`, `Splitter.Grip{Horz,Vert}.Normal`.

| Widget / state | Classic 1× | Classic 2× | XP 1× | XP 2× | Vista 1× | Vista 2× |
| --- | --- | --- | --- | --- | --- | --- |
| Vertical track | measured (Win98; Classic) | derived (hidpi doubling) | measured (xp/08) | derived (xp_widgets_2x) | measured (vista/53) | derived (vista_widgets_2x) |
| Horizontal track | measured (Win98; Classic) | derived (hidpi doubling) | measured (xp/font selector) | derived (xp_widgets_2x) | measured (vista/53) | derived (vista_widgets_2x) |
| Arrow buttons normal (4 directions) | measured (Win98; Classic) | derived (hidpi doubling) | measured (xp/08) | derived (xp_widgets_2x) | measured (vista/53) | derived (vista_widgets_2x) |
| Arrow buttons hot/pressed/disabled | derived (Classic) | missing | derived (no capture) | derived (xp_scrollbar_hot, xp_scrollbar_pressed) | derived (53–55 show no state change) | derived (vista_scrollbar_hot, vista_scrollbar_pressed) |
| Vertical thumb normal | measured (Win98; Classic) | derived (hidpi doubling) | measured (xp/08) | derived (xp_widgets_2x) | derived (no thumb in 53–55) | derived (vista_widgets_2x) |
| Horizontal thumb normal | measured (Win98; Classic) | derived (hidpi doubling) | measured (xp/font selector) | derived (xp_widgets_2x) | derived (no thumb in 53–55) | derived (vista_widgets_2x) |
| Thumb hot/pressed/disabled | derived (Classic) | missing | derived (no capture) | derived (xp_scrollbar_hot, xp_scrollbar_pressed) | derived (no capture) | derived (vista_scrollbar_hot, vista_scrollbar_pressed) |
| Gripper dots | measured (Win98; Classic) | derived (hidpi doubling) | measured (xp/08) | derived (xp_widgets_2x) | derived (art kept) | derived (vista_widgets_2x) |
| Scroll-box / size-box corner | derived (Win98; Classic) | missing | derived (derived note) | missing | derived (derived note) | missing |
| Splitter horiz/vert | measured (Win98; Classic) | derived (hidpi doubling) | derived (no capture) | missing | derived (no capture) | missing |
| Splitter grip | measured (Win98; Classic) | missing | derived (no capture) | missing | derived (no capture) | missing |
| ScrollBox frame | measured (Win98; Classic) | derived (hidpi doubling) | derived (uses edit/panel frame) | missing | derived (uses edit/panel frame) | missing |

### Tabs and pages

Parts: `Tab.Pane.Normal`, `Tab.TabItem{First,Last}.{Normal,Hot,Selected}`, `Tab.TabItem.{Normal,Hot,Selected}`.

| Widget / state | Classic 1× | Classic 2× | XP 1× | XP 2× | Vista 1× | Vista 2× |
| --- | --- | --- | --- | --- | --- | --- |
| Tab strip, selected tab | measured (Win98; Classic) | derived (hidpi doubling) | measured (xp/78) | derived (xp_widgets_2x) | measured (vista/75, vista/76) | derived (vista_widgets_2x) |
| Tab strip, unselected tab | measured (Win98; Classic) | derived (hidpi doubling) | measured (xp/78) | derived (xp_widgets_2x) | measured (vista/75, vista/76) | derived (vista_widgets_2x) |
| Tab hot | derived (Classic) | missing | measured (xp/79) | derived (xp_tabs_hot) | derived (no capture; derived; no visible hot on Mouse Properties) | derived (vista_tabs_hot) |
| Tab pressed | derived (Classic) | missing | derived  | missing | derived  | missing |
| Tab disabled | derived (Classic) | missing | derived  | missing | derived  | missing |
| First/last tab corners | measured (Win98; Classic) | derived (hidpi doubling) | measured (xp/04) | derived (xp_widgets_2x) | measured (vista/04) | derived (vista_widgets_2x) |
| Page/pane body | measured (Win98; Classic) | derived (hidpi doubling) | measured (xp/04) | derived (xp_widgets_2x) | measured (vista/04) | derived (vista_widgets_2x) |

### Lists, ListView and headers

Parts: `ListBox.Field.*`, `ListBox.Item.Selected`, `ListView.Field.Normal`,
`ListView.Item.Selected`, `Header.Item.{Normal,Hot,Pressed}`, `Header.SortArrow.{Up,Down}`.

| Widget / state | Classic 1× | Classic 2× | XP 1× | XP 2× | Vista 1× | Vista 2× |
| --- | --- | --- | --- | --- | --- | --- |
| ListBox field normal/disabled | measured (Win98; Classic) | derived (hidpi doubling) | derived (derived) | missing | derived (derived) | missing |
| ListBox row selected (focused) | measured (xp-classic/31) | derived (hidpi doubling) | measured (xp/53 list) | missing | measured (vista/10) | missing |
| ListBox row selected (unfocused) | derived (Classic) | missing | missing | missing | missing | missing |
| ListBox row hot | missing | missing | missing | missing | missing | missing |
| PickList popup (empty/filtered/images) | derived (list/combo parts) | missing | derived (composed) | missing | derived (composed) | missing |
| ListView field normal | measured (xp-classic/31) | derived (hidpi doubling) | derived (explorer icon view only) | missing | measured (vista/10) | missing |
| ListView row selected (focused) | measured (xp-classic/31) | derived (hidpi doubling) | measured (xp/66, xp/68) | missing | measured (vista/64) | missing |
| ListView row selected (unfocused) | derived (Classic) | missing | missing | missing | measured (vista/66) | missing |
| ListView row hot | missing | missing | n/a (confirmed xp/67: no Details hot-tracking) | n/a | measured (vista/65) | missing |
| ListView Ctrl multi-selection | measured (xp-classic/31) | missing | measured (xp/68) | missing | missing | missing |
| ListView large-icon label wrap | derived (Win32 metric) | missing | derived  | missing | derived  | missing |
| Header item normal | measured (Win98; Classic) | derived (hidpi doubling) | measured (xp/63, xp/71) | missing | measured (vista/61) | missing |
| Header item hot | derived (Classic) | missing | measured (xp/69) | missing | measured (vista/67) | missing |
| Header item pressed | derived (Classic) | missing | measured (xp/70) | missing | measured (vista/68) | missing |
| Header sort arrows up/down | derived (Classic code) | missing | measured (xp/71: 7×4 right of caption) | missing | measured (vista/61, vista/69: 7×4 top-center, 1 px from top, light blue-gray) | missing |
| Header sorted column highlight | n/a (Classic/XP normal face) | n/a | n/a | n/a | measured (vista/61) | missing |

### TreeView

Parts: `TreeView.Field.Normal`, `TreeView.Item.Selected`, `TreeView.Glyph.{Closed,Open}`,
`TreeView.Line.Normal`.

| Widget / state | Classic 1× | Classic 2× | XP 1× | XP 2× | Vista 1× | Vista 2× |
| --- | --- | --- | --- | --- | --- | --- |
| Tree field normal | measured (xp-classic/31) | derived (hidpi doubling) | measured (xp/63) | missing | measured (vista/61) | missing |
| Item selected (focused) | measured (xp-classic/31) | derived (hidpi doubling) | measured (xp/65) | missing | measured (vista/63) | missing |
| Item selected (unfocused) | derived (Classic) | missing | measured (xp/66) | missing | measured (vista/64) | missing |
| Item hot | missing | missing | measured (xp/64) | missing | measured (vista/62) | missing |
| Expanded/collapsed glyph | measured (Win98; Classic) | derived (hidpi doubling) | measured (xp/63) | missing | measured (vista/61) | missing |
| Tree lines/dotted connectors | measured (Win98; Classic) | derived (hidpi doubling) | measured (xp/63) | missing | measured (vista/61) | missing |
| Tree horizontal connector shadow | derived (Classic) | missing | derived (derived note) | missing | derived (derived note) | missing |
| Node detail caption + in-place image swap | derived  | missing | derived  | missing | derived  | missing |

### Toolbar, tool bands and status bar

Parts: `ToolBar.Background`, `ToolBar.Button.{Normal,Hot,Pressed,Checked,Disabled}`,
`ToolBar.DropdownArrow`, `ToolBar.Separator`, the flat command-bar toolbar, band grippers and
chevrons; `StatusBar.{Background,PanelSeparator,SizeGrip}`.

| Widget / state | Classic 1× | Classic 2× | XP 1× | XP 2× | Vista 1× | Vista 2× |
| --- | --- | --- | --- | --- | --- | --- |
| Toolbar background | measured (Win98; Classic) | derived (hidpi doubling) | measured (xp/26 WordPad) | derived (xp_widgets_2x) | measured (vista/15) | derived (vista_widgets_2x) |
| Toolbar button normal | measured (Win98; Classic) | derived (hidpi doubling) | measured (xp/26) | derived (xp_widgets_2x) | measured (vista/15) | derived (vista_widgets_2x) |
| Toolbar button hot | derived (Classic) | missing | measured (xp/81; Folders) | derived (xp_toolbar_hot) | measured (vista/78; Views) | derived (vista_toolbar_hot) |
| Toolbar button pressed | derived (Classic) | missing | measured (xp/82; Folders) | derived (xp_toolbar_pressed) | measured (vista/79; Views) | derived (vista_toolbar_pressed) |
| Toolbar button checked | derived (Classic) | missing | measured (xp/83; Folders) | missing | derived ( flat style) | missing |
| Toolbar button disabled | derived (Classic) | missing | derived (Classic) | missing | derived (Classic) | missing |
| Toolbar dropdown arrow | derived (Classic) | missing | measured (xp/84; Views) | missing | measured (vista/80; Views arrow) | missing |
| Toolbar separator | measured (Win98; Classic) | derived (hidpi doubling) | measured (xp/26) | derived (xp_widgets_2x) | measured (vista/15) | derived (vista_widgets_2x) |
| Flat toolbar/gripper | derived (VS2002 screenshot) | derived (workbench/flat snapshots) | derived (VS2002 screenshot) | derived (workbench/flat snapshots) | derived (VS2002 screenshot) | derived (workbench/flat snapshots) |
| ToolBand background/gripper | n/a | n/a | derived (VS2002 screenshot) | missing | derived (VS2002 screenshot) | missing |
| ToolBand chevron/overflow | n/a | n/a | derived  | missing | derived  | missing |
| ToolBar customize dialog | n/a | n/a | derived (466×350 measured dialog) | missing | derived  | missing |
| Status bar background | measured (xp-classic/32) | derived (hidpi doubling) | measured (xp/26) | derived (xp_widgets_2x) | measured (vista/15) | derived (vista_widgets_2x) |
| Status panel separator | measured (Win98; Classic) | derived (hidpi doubling) | measured (xp/26) | derived (xp_widgets_2x) | measured (vista/15) | derived (vista_widgets_2x) |
| Status size grip | measured (Win98; Classic) | derived (hidpi doubling) | measured (xp/26) | derived (xp_widgets_2x) | measured (vista/15) | derived (vista_widgets_2x) |

### Progress bars and track bars

Parts: `Progress.Track.{Normal,Vertical}`, `Progress.Chunk.{Normal,Smooth,SmoothVertical,Vertical}`;
`TrackBar.Track.{Horiz,Vert}{Normal,Disabled}`, `TrackBar.Tick.{Horiz,Vert}`,
`TrackBar.Thumb{Up,Left,Right,Rect,Vert,}.*`.

| Widget / state | Classic 1× | Classic 2× | XP 1× | XP 2× | Vista 1× | Vista 2× |
| --- | --- | --- | --- | --- | --- | --- |
| Progress track horiz/vert | measured (Win98; Classic) | derived (hidpi doubling) | derived (no Luna progress capture) | derived (xp_widgets_2x) | derived (standard bar not captured) | derived (vista_widgets_2x) |
| Progress chunk normal | measured (Win98; Classic) | derived (hidpi doubling) | derived (derived) | derived (xp_widgets_2x) | measured (installer segmented art) | derived (vista_widgets_2x) |
| Progress smooth chunk | derived (Classic) | missing | derived (derived) | derived (xp_widgets_2x) | derived  | derived (vista_widgets_2x) |
| Progress vertical | derived (Classic) | missing | derived (derived) | missing | derived  | missing |
| Trackbar groove horiz/vert | measured (Win98/2000; Classic) | derived (hidpi doubling) | measured (xp/04) | derived (xp_widgets_2x) | measured (vista/06) | derived (vista_widgets_2x) |
| Trackbar ticks | measured (Win98/2000; Classic) | derived (hidpi doubling) | measured (xp/04) | derived (xp_widgets_2x) | measured (vista/06) | derived (vista_widgets_2x) |
| Trackbar thumb normal | measured (Win98/2000; Classic) | derived (hidpi doubling) | measured (xp/04) | derived (xp_widgets_2x) | measured (vista/06) | derived (vista_widgets_2x) |
| Trackbar thumb hot/pressed/disabled | derived (Classic) | missing | derived (no capture) | derived (xp_trackbar_hot, xp_trackbar_pressed, xp_trackbar_disabled) | derived (no capture) | derived (vista_trackbar_hot, vista_trackbar_pressed, vista_trackbar_disabled) |
| Pointed up/left/right thumbs | derived (Classic) | missing | derived (derived) | missing | derived (derived) | missing |

### Panels, group boxes, splitters and scrolling containers

| Widget / state | Classic 1× | Classic 2× | XP 1× | XP 2× | Vista 1× | Vista 2× |
| --- | --- | --- | --- | --- | --- | --- |
| Panel bevel/edge | measured (Win98; Classic) | derived (hidpi doubling) | derived (uses scheme face) | missing | derived (uses scheme face) | missing |
| Group box | measured (Win98; Classic) | derived (hidpi doubling) | measured (xp/04) | derived (xp_controls_2x) | measured (vista/04) | derived (vista_controls_2x) |
| Splitter/grip | measured (Win98; Classic) | derived (hidpi doubling) | derived (no capture) | missing | derived (no capture) | missing |
| ScrollBox/client frame | measured (Win98; Classic) | derived (hidpi doubling) | derived (derived) | missing | derived (derived) | missing |

### Dock host

Docking parts: tool captions, bottom tool tabs, document tabs, zone splitters, auto-hide strips,
flyout captions with rotated labels, floating tool windows, drag guides and the dirty marker.

| Widget / state | Classic 1× | Classic 2× | XP 1× | XP 2× | Vista 1× | Vista 2× |
| --- | --- | --- | --- | --- | --- | --- |
| Docked pane frame / splitter gap | derived (VS6/Office 2000; raised 2 px, face gap) | derived (dock_2x) | derived (frame uses scheme palette) | derived (dock_2x) | derived (frame uses scheme palette) | derived (dock_2x) |
| Tool caption active/inactive | derived (code) | derived (dock_2x) | derived (small-caption parts) | derived (dock_2x) | derived (small-caption parts) | derived (dock_2x) |
| Tool caption close hot/pressed | derived (code) | derived (dock_2x) | derived (small-close parts) | missing | derived (small-close parts) | missing |
| Bottom tool tabs | derived (VS2002 screenshot) | derived (dock_2x) | derived (VS2002 screenshot) | derived (dock_2x) | derived (VS2002 screenshot) | derived (dock_2x) |
| Document tabs, dirty marker | derived (VS2002 screenshot) | derived (dock_2x) | derived (derived) | derived (dock_2x) | derived (derived) | derived (dock_2x) |
| Unpinned auto-hide strip | derived (VS2002 screenshot) | derived (dock_autohide_2x) | derived (derived) | derived (dock_autohide_2x) | derived (derived) | derived (dock_autohide_2x) |
| Flyout with rotated vertical label | derived (VS2002 screenshot) | missing | derived (derived) | missing | derived (derived) | missing |
| Floating tool window frame/caption | derived (VS2002 screenshot) | derived (dock_floating_2x) | derived (small-caption) | derived (dock_floating_2x) | derived (small-caption) | derived (dock_floating_2x) |
| Drag-to-dock guides | derived (VS2002 screenshot) | missing | derived (derived) | missing | derived (derived) | missing |

### MDI host

| Widget / state | Classic 1× | Classic 2× | XP 1× | XP 2× | Vista 1× | Vista 2× |
| --- | --- | --- | --- | --- | --- | --- |
| MDI client background | measured (Win98; Classic) | derived (hidpi doubling) | derived (no MDI capture) | missing | derived (no MDI capture) | missing |
| Child window frame active | measured (Win98; Classic) | derived (hidpi doubling) | derived (no MDI capture) | missing | derived (no MDI capture) | missing |
| Child window frame inactive | measured (Win98; Classic) | derived (hidpi doubling) | derived (no MDI capture) | missing | derived (no MDI capture) | missing |
| Child minimize/maximize/close buttons | measured (Win98; Classic) | derived (hidpi doubling) | derived (no MDI capture) | missing | derived (no MDI capture) | missing |
| Child system menu | measured (Win98; Classic) | missing | derived  | missing | derived  | missing |

### Grid and property grid

| Widget / state | Classic 1× | Classic 2× | XP 1× | XP 2× | Vista 1× | Vista 2× |
| --- | --- | --- | --- | --- | --- | --- |
| Property grid background/rows | measured (VS2002 screenshot) | derived (property_grid_2x) | measured (xp/regedit) | derived (property_grid_2x) | measured (vista) | derived (property_grid_2x) |
| Property row selection | measured (VS2002 screenshot) | derived (property_grid_2x) | measured  | derived (property_grid_2x) | measured  | derived (property_grid_2x) |
| Category header | measured (VS2002 screenshot) | derived (property_grid_2x) | measured  | derived (property_grid_categories_xp) | measured  | derived (property_grid_categories_vista) |
| Value editor (edit/combo/spin) | measured (VS2002 screenshot) | derived (property_grid_2x) | measured  | derived (property_grid_2x) | measured  | derived (property_grid_2x) |
| Grid header/fixed cells | measured (VCL 2002 screenshot) | derived (grid snapshots) | measured (VS2002 screenshot) | derived (grid_xp) | measured (VS2002 screenshot) | derived (grid_vista) |
| Grid selection / current-row indicator | measured (VCL 2002 screenshot) | missing | measured  | missing | measured  | missing |
| Grid in-cell editor/check/combo | measured (VCL 2002 screenshot) | missing | measured  | missing | measured  | missing |
| Grid sort arrow | derived  | missing | derived (Header.SortArrow) | missing | derived (Header.SortArrow) | missing |
| Grid cell text colors (role/explicit, selected keeps selection text) | derived  | missing | derived  | missing | derived  | missing |

### Month calendar and date/time picker

Parts: `MonthCalendar.{Field,Title,DayHeader,Day,DrayLeft,DayRight,ArrowLeft,ArrowRight}.*`.

| Widget / state | Classic 1× | Classic 2× | XP 1× | XP 2× | Vista 1× | Vista 2× |
| --- | --- | --- | --- | --- | --- | --- |
| Calendar field/title | measured (Win98; Classic) | derived (hidpi doubling) | measured (xp/24) | derived (calendar_xp_at_capture_size) | measured (vista/12) | derived (calendar_vista_at_capture_size) |
| Calendar day normal/today | measured (Win98; Classic) | derived (hidpi doubling) | measured (xp/24) | derived (calendar_xp_at_capture_size) | measured (vista/12) | derived (calendar_vista_at_capture_size) |
| Calendar day selected | measured (Win98; Classic) | derived (hidpi doubling) | measured (xp/24) | derived (calendar_xp_at_capture_size) | measured (vista/12) | derived (calendar_vista_at_capture_size) |
| Calendar day hot | missing | missing | missing | missing | measured (vista/12) | derived (calendar_vista_at_capture_size) |
| Adjacent-month days | derived (Classic) | missing | missing (XP leaves blank) | missing | measured (vista/12) | derived (calendar_vista_at_capture_size) |
| Prev/next arrows | measured (Win98; Classic) | derived (hidpi doubling) | measured (xp/24) | derived (calendar_xp_at_capture_size) | measured (vista/12) | derived (calendar_vista_at_capture_size) |
| Date/time field normal/focused | measured (Win98; Classic) | derived (hidpi doubling) | measured (xp/24) | missing | measured (vista/13/14) | missing |
| Time field segments + spin | measured (Win98; Classic) | derived (hidpi doubling) | measured (xp/24) | missing | measured (vista/13) | missing |
| Drop-down calendar | derived (Classic) | missing | derived (uses MonthCalendar) | derived (datetime_drop_down_xp) | derived (uses MonthCalendar) | derived (datetime_drop_down_vista) |

### Completion lists, parameter hints and menu previews

| Widget / state | Classic 1× | Classic 2× | XP 1× | XP 2× | Vista 1× | Vista 2× |
| --- | --- | --- | --- | --- | --- | --- |
| Completion list | derived (VS2002 screenshot) | missing | derived  | missing | derived  | missing |
| Completion selected row | derived  | missing | derived  | missing | derived  | missing |
| Parameter hint | derived ( tooltip look) | missing | derived  | missing | derived  | missing |
| Menu preview (designer) | measured menu parts  | missing | measured menu parts  | missing | measured menu parts  | missing |
| Empty menu slot ("Type Here"/dotted) | derived (2002 screenshots) | missing | derived  | missing | derived  | missing |

### Dialogs

Message boxes, the common file/find/replace dialogs, and the custom Font/Color dialogs are
compositions of the controls above and the window chrome; the dialog-level measurements are
listed here.

| Dialog / state | Classic 1× | Classic 2× | XP 1× | XP 2× | Vista 1× | Vista 2× |
| --- | --- | --- | --- | --- | --- | --- |
| Message box | measured (Win98; Classic) | derived (hidpi doubling) | measured (xp/23; lookalike) | missing | measured (vista/11; lookalike) | missing |
| Message box disabled close | derived (Classic) | missing | measured (xp/23; snapshot) | derived (xp_message_box_disabled_close) | measured (vista/11; snapshot) | derived (vista_message_box_disabled_close) |
| Find dialog | measured (xp-classic/60) | missing | measured (xp/50) | missing | derived (XP layout with Vista art; decision) | missing |
| Replace dialog | measured (xp-classic/61) | missing | measured (xp/51) | missing | derived (decision) | missing |
| Open/Save As dialog | measured (xp-classic/62) | missing | measured (xp/53) | missing | measured (vista/60) | missing |
| Font dialog | derived  | missing | measured (xp-font-dialog) | missing | derived (XP layout) | missing |
| Color dialog | derived  | missing | derived  | missing | derived  | missing |
| Modal shadow/dim | derived (Classic) | missing | derived (Classic) | missing | derived (Classic) | missing |

### Design surface, Canvas, ImageView and Viewport

| Widget / part | Classic 1× | Classic 2× | XP 1× | XP 2× | Vista 1× | Vista 2× |
| --- | --- | --- | --- | --- | --- | --- |
| Design surface frame/caption | derived  | missing | derived  | missing | derived  | missing |
| 8 px design grid | derived  | missing | derived  | missing | derived  | missing |
| Selection handles (CB5 black/VS.NET white) | derived (2002 screenshots) | missing | derived  | missing | derived  | missing |
| Marquee/drag ghost/guides | derived  | missing | derived  | missing | derived  | missing |
| Component glyphs/tray | derived (2002 screenshots) | missing | derived  | missing | derived  | missing |
| Canvas (app drawing) | n/a (app pixels) | n/a | n/a | n/a | n/a | n/a |
| ImageView scaled image | n/a (app image) | n/a | n/a | n/a | n/a | n/a |
| Viewport (GPU content) | n/a (app pixels) | n/a | n/a | n/a | n/a | n/a |

### Worklist: the worst gaps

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
| 7 | Menu disabled text, check mark and radio mark | XP and Vista | hot/normal measured; disabled/check/radio derived | A menu with a grayed command, a checked command and a radio submenu |
| 8 | MDI child window captions, buttons and client background | XP and Vista | derived (no MDI capture) | SysEdit with two child windows, one active and one inactive |
| 9 | Dock tool captions, floating windows, auto-hide strips and flyouts | XP and Vista | derived (small-caption art is itself derived) | A 2002 IDE with a floating tool window and an auto-hidden panel, plus a docked tool caption |
| 10 | Tool-window (small) caption and close button | XP and Vista | derived (atlas comment) | Any 2002 tool window with a small caption, active and inactive |

### Maintenance

- When a capture closes a cell, replace `derived`/`missing` with
  `measured (<new capture name>)` and add the file to the capture list here and to the VM
  `INDEX.md`.
- When a new part or widget lands, add its rows before or with the implementation; an empty
  row is better than an implied measurement.
- Update this section in `docs/themes.md` when the "Derived, not seen" measurement notes
  change.
