# bevel examples

Each example is a workspace member exercising one slice of the library. Run one with
`cargo run -p <name>`; every example uses bevel's bundled free faces without font-loading code, so
each can also be built for the browser with `cargo xtask web --example <name> --serve`.

| Example | What it shows |
|---|---|
| `hello` | The smallest app: one form and a counter. |
| `gallery` | The core widgets page by page, the month calendar and date/time picker, with the Classic/XP/Vista theme switcher. |
| `explorer` | App widgets: menus, toolbar, tree, report list view (100 000 virtual rows), splitter, status bar, dialogs. |
| `mapper` | Canvas and Viewport custom rendering, background tasks and timers. |
| `appearance` | Color-scheme editor over the XP/Vista theme data. |
| `ide` | The 2002 C++Builder-style IDE shell: docking, design surface, palette, code editor, the live Code Explorer and the five-pane CPU window. |
| `workbench` | The VS.NET-2002-style IDE shell: flat command bars, docking, design surface, inspector, Class View, Object Browser, Find Symbol, the Disassembly/Registers/Memory views, and the Dynamic Help/Contents/Index/Search help system with topic tabs. |
| `datadesk` | Data grid: an alias/table tree, DB-style grid with indicator column, navigator, field properties, SQL page and theme switcher. |
| `imagedit` | A 2002-era bitmap and icon editor: tools, palette, zoomed canvas with grid, actual-size preview, undo and BMP open/save. |
| `helpview` | A 2002-era compiled-help viewer: Contents/Index/Search/Favorites, a rich-text topic pane with links and history, and 37 original bevel topics. |
| `writepad` | A 2002-era rich-text word processor: standard toolbar, format bar, ruler with indent markers and tab stops, a styled page editor, Paragraph/Tabs/Date/Bullet and Font dialogs, and a sample memo. |
| `resedit` | A 2002-era resource editor: Resource View, dialog designer with alignment and tab order, string/accelerator/menu/version/icon editors and a `.rc` dump. |
| `spy` | A 2002-era window and message inspector: MDI-style window/process/thread trees, a finder with a live preview, tabbed property pages and a timer-driven message log. |
| `notebook` | A SysEdit-style MDI text editor on `MdiHost`: cascaded/tiled framed children, maximize into the menu bar, minimized icon bars, the Window list and Ctrl+F6/Ctrl+F4. |
| `setup` | A 2002-era installer wizard: Welcome, License, Customer, Setup Type, Custom Setup with feature menus and disk-space dialogs, Installing and Finish. |
| `mail` | A 2002-era three-pane mail and news client: large-button toolbar, folder tree, contacts, sortable message list with read timers, preview pane, compose window, Send/Recv progress, Find, Address Book and Options. |
| `reports` | A 2002-era banded report designer and print preview: rulers, seven bands, components, the Orders dataset, pagination and Report Settings. |
| `spike-popup` | Research spike: a popup extending outside its parent window. |
| `baseline-wgpu`, `baseline-softbuffer` | Measurement baselines, not demos. |

The theme examples (`gallery`, `explorer`, `appearance`, `ide`, `workbench`, `datadesk`,
`imagedit`, `helpview`, `writepad`, `resedit`, `spy`, `notebook`, `setup`, `mail`, `reports`)
enable `theme-xp`/`theme-vista` in their own `Cargo.toml` and switch themes at run time;
Classic is always the default so the first frame and the Classic snapshots do not move.

## Tests

Every example with behavior worth asserting has tests beside it (`src/tests.rs`) driven by
`bevel::testing::Harness`, plus committed snapshots under `tests/snapshots/`. The browser specs
live in `tests/web/<example>.spec.ts` and run with `cargo xtask web-test`.
