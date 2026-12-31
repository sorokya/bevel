//! An original tile-map-editor-style custom-rendering demo: the map is drawn by the app's own wgpu
//! pipeline in a `Viewport`; the tile palette and the overview are `Canvas`es; File >
//! Generate builds a new map in the background (a thread on desktop, a timer in the
//! browser) behind a progress dialog; File > Open Sample loads a map with `ui.spawn`; View >
//! Animate Water runs the viewport's animation.

mod map;
mod render;

use std::time::Duration;

use bevel::{
    Align, Application, Bevel, BorderStyle, Button, Canvas, Color, Cursor, EdgeStyle, Font, FormId,
    Handle, Key, Label, Menu, MenuItem, MessageButtons, MessageIcon, ModalResult, MouseButton,
    MouseEvent, MouseKind, Panel, Point, ProgressBar, Rect, ScrollBar, Shortcut, Size, Splitter,
    StatusBar, StatusPanel, Theme, TimerId, TrackBar, Ui, Viewport,
};
use map::{Generator, Map, Tile};
use render::{MapRenderer, TILE};

#[path = "../../shared/app_icons.rs"]
mod app_icons;

const FONT: &[u8] = include_bytes!("../../../assets/fonts/wine-ms-sans-serif.bvf");

/// The size of generated maps, in tiles.
const GENERATED: (usize, usize) = (96, 72);
/// Rows generated between progress reports.
const ROWS_PER_STEP: usize = 2;
/// One row of the tile palette.
const PALETTE_ROW: i32 = 26;

#[derive(Debug, Clone)]
enum Msg {
    New,
    OpenSample,
    Loaded(Result<Map, String>),
    Generate,
    /// Desktop: how far the generating thread is (generation id, percent).
    #[cfg_attr(target_arch = "wasm32", allow(dead_code))]
    Progress(u32, u32),
    Generated(u32, Map),
    /// Browser: a timer tick that generates a few more rows.
    #[cfg_attr(not(target_arch = "wasm32"), allow(dead_code))]
    GenerateStep,
    /// The progress dialog closed before the map was done: Cancel, Esc or its close box.
    CancelGenerate,
    ToggleGrid,
    ToggleAnimate,
    ZoomIn,
    ZoomOut,
    /// The zoom track bar moved: 1 to 4.
    Zoom(i32),
    About,
    Exit,
    Ignore,
    ClearHint,
    View(MouseEvent),
    ViewKey(Key),
    ViewResized(Size),
    Frame(Duration),
    Palette(MouseEvent),
    Overview(MouseEvent),
    HScroll(i32),
    VScroll(i32),
}

/// Test seam: holds the generating thread at its start until the test opens it, so a snapshot
/// of the progress dialog cannot race with the first progress message.
#[cfg(all(test, not(target_arch = "wasm32")))]
#[derive(Default)]
struct GenerationGate {
    open: std::sync::Mutex<bool>,
    released: std::sync::Condvar,
}

#[cfg(all(test, not(target_arch = "wasm32")))]
impl GenerationGate {
    /// Blocks until [`open`](Self::open).
    fn wait(&self) {
        let mut open = self
            .open
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        while !*open {
            open = self
                .released
                .wait(open)
                .unwrap_or_else(|poisoned| poisoned.into_inner());
        }
    }

    /// Lets the generating thread go.
    fn open(&self) {
        *self
            .open
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner()) = true;
        self.released.notify_all();
    }
}

#[cfg(all(test, not(target_arch = "wasm32")))]
std::thread_local! {
    /// The gate the next generation started by this test thread waits on.
    static GENERATION_GATE: std::cell::RefCell<Option<std::sync::Arc<GenerationGate>>> =
        const { std::cell::RefCell::new(None) };
}

/// A map being generated behind the progress dialog.
struct Generation {
    id: u32,
    dialog: FormId,
    bar: Handle<ProgressBar>,
    /// Desktop: tells the thread to stop.
    #[cfg(not(target_arch = "wasm32"))]
    cancel: std::sync::Arc<std::sync::atomic::AtomicBool>,
    /// Browser: the generator, stepped by a timer.
    #[cfg(target_arch = "wasm32")]
    steps: Option<(Generator, TimerId)>,
}

struct Mapper {
    main: FormId,
    map: Map,
    name: String,
    selected: Tile,
    zoom: i32,
    scroll: Point,
    view_size: Size,
    grid: bool,
    animate: bool,
    /// Where a right or middle drag started: the mouse and the scroll position.
    panning: Option<(Point, Point)>,
    /// The tile painted last while the left button is held.
    stroke: Option<(i32, i32)>,
    generation: Option<Generation>,
    next_seed: u32,
    hint_timer: Option<TimerId>,
    /// Animation frames counted toward the next once-a-second log line, and their time.
    frames: (u32, Duration),
    view: Handle<Viewport<Msg, MapRenderer>>,
    palette: Handle<Canvas<Msg>>,
    overview: Handle<Canvas<Msg>>,
    zoom_bar: Handle<TrackBar<Msg>>,
    hbar: Handle<ScrollBar<Msg>>,
    vbar: Handle<ScrollBar<Msg>>,
    status: Handle<StatusBar<Msg>>,
}

fn main_menu(grid: bool, animate: bool) -> Menu<Msg> {
    Menu::new()
        .submenu(
            "&File",
            Menu::new()
                .item(
                    MenuItem::new("&New")
                        .with_shortcut(Shortcut::ctrl('n'))
                        .on_click(Msg::New),
                )
                .item(
                    MenuItem::new("&Open Sample")
                        .with_shortcut(Shortcut::ctrl('o'))
                        .on_click(Msg::OpenSample),
                )
                .item(
                    MenuItem::new("&Generate...")
                        .with_shortcut(Shortcut::ctrl('g'))
                        .on_click(Msg::Generate),
                )
                .separator()
                .item(MenuItem::new("E&xit").on_click(Msg::Exit)),
        )
        .submenu(
            "&View",
            Menu::new()
                .item(
                    MenuItem::new("&Grid")
                        .checked(grid)
                        .on_click(Msg::ToggleGrid),
                )
                .item(
                    MenuItem::new("&Animate Water")
                        .checked(animate)
                        .on_click(Msg::ToggleAnimate),
                )
                .separator()
                .item(
                    MenuItem::new("Zoom &In")
                        .with_shortcut(Shortcut::ctrl('='))
                        .on_click(Msg::ZoomIn),
                )
                .item(
                    MenuItem::new("Zoom &Out")
                        .with_shortcut(Shortcut::ctrl('-'))
                        .on_click(Msg::ZoomOut),
                ),
        )
        .submenu(
            "&Help",
            Menu::new().item(MenuItem::new("&About Mapper").on_click(Msg::About)),
        )
}

impl Application for Mapper {
    type Message = Msg;

    fn init(ui: &mut Ui<Msg>) -> Self {
        ui.set_font(Font::from_bytes(FONT).expect("the bundled font is valid"));
        let theme = initial_theme();
        ui.set_theme(theme.build());
        let map = Map::parse(map::SAMPLE).expect("the sample map is valid");
        let mut form = ui
            .form()
            .caption("Mapper - sample.map")
            .icon(app_icons::mapper())
            .size(640, 480)
            .menu(main_menu(true, false));
        let main = form.id();
        let status = form.add(
            StatusBar::new()
                .panel(StatusPanel::new("").width(110))
                .panel(StatusPanel::new("").width(80))
                .panel(StatusPanel::new("").width(90))
                .panel(StatusPanel::new("")),
        );
        let side = form.add(
            Panel::new()
                .align(Align::Left)
                .bounds(0, 0, 132, 100)
                .bevel_outer(Bevel::None),
        );
        form.add_to(side, Label::new("Tiles:").bounds(8, 6, 100, 13));
        let palette = form.add_to(
            side,
            Canvas::new()
                .bounds(8, 22, 116, PALETTE_ROW * 6 + 4)
                .color(Color::rgb(0xffffff))
                .on_mouse(|event| match event.kind {
                    MouseKind::Down(MouseButton::Left) => Some(Msg::Palette(event)),
                    _ => None,
                }),
        );
        form.add_to(side, Label::new("Overview:").bounds(8, 190, 100, 13));
        let overview = form.add_to(
            side,
            Canvas::new()
                .bounds(8, 206, 116, 90)
                .on_mouse(|event| match event.kind {
                    MouseKind::Down(MouseButton::Left) => Some(Msg::Overview(event)),
                    MouseKind::Move if event.buttons.left => Some(Msg::Overview(event)),
                    _ => None,
                }),
        );
        form.add_to(side, Label::new("Zoom:").bounds(8, 304, 100, 13));
        let zoom_bar = form.add_to(
            side,
            TrackBar::horizontal()
                .bounds(4, 320, 124, 30)
                .with_range(1, 4)
                .with_position(2)
                .page_size(1)
                .on_change(Msg::Zoom),
        );
        form.add(Splitter::new());
        let area = form.add(
            Panel::new()
                .align(Align::Client)
                .bevel_outer(Bevel::Lowered),
        );
        let bottom = form.add_to(
            area,
            Panel::new()
                .align(Align::Bottom)
                .bounds(0, 0, 100, 16)
                .bevel_outer(Bevel::None),
        );
        // The square where the scroll bars meet.
        form.add_to(
            bottom,
            Panel::new()
                .align(Align::Right)
                .bounds(0, 0, 16, 16)
                .bevel_outer(Bevel::None),
        );
        let hbar = form.add_to(
            bottom,
            ScrollBar::horizontal()
                .align(Align::Client)
                .on_change(Msg::HScroll),
        );
        let vbar = form.add_to(
            area,
            ScrollBar::vertical()
                .align(Align::Right)
                .bounds(0, 0, 16, 100)
                .on_change(Msg::VScroll),
        );
        let view = form.add_to(
            area,
            Viewport::new(MapRenderer::new(&map))
                .align(Align::Client)
                .focusable(true)
                .cursor(Cursor::Crosshair)
                .on_mouse(|event| Some(Msg::View(event)))
                .on_key(|event| {
                    let used = matches!(
                        event.key,
                        Key::Left | Key::Right | Key::Up | Key::Down | Key::Char('+' | '=' | '-')
                    );
                    (event.pressed && used && !event.modifiers.alt && !event.modifiers.ctrl)
                        .then_some(Msg::ViewKey(event.key))
                })
                .on_resize(Msg::ViewResized)
                .on_frame(Msg::Frame),
        );
        let mut app = Self {
            main,
            map,
            name: "sample.map".into(),
            selected: Tile::Grass,
            zoom: 2,
            scroll: Point::default(),
            view_size: Size::default(),
            grid: true,
            animate: false,
            panning: None,
            stroke: None,
            generation: None,
            next_seed: 1,
            hint_timer: None,
            frames: (0, Duration::ZERO),
            view,
            palette,
            overview,
            zoom_bar,
            hbar,
            vbar,
            status,
        };
        app.draw_palette(ui);
        app.map_changed(ui);
        // `cargo xtask measure` starts the animation this way to measure its cost.
        #[cfg(not(target_arch = "wasm32"))]
        if std::env::var_os("MAPPER_ANIMATE").is_some() {
            app.update(Msg::ToggleAnimate, ui);
        }
        app
    }

    fn update(&mut self, message: Msg, ui: &mut Ui<Msg>) {
        // The OS-level tests (tools/linux-ui, desktop-drive) follow the app through these
        // lines; frames and mouse moves would flood them.
        let noisy = match &message {
            Msg::View(event) | Msg::Overview(event) => {
                matches!(
                    event.kind,
                    MouseKind::Move | MouseKind::Enter | MouseKind::Leave
                )
            }
            Msg::Frame(_) | Msg::Progress(..) => true,
            _ => false,
        };
        if !noisy {
            log::info!("{message:?}");
        }
        match message {
            Msg::New => {
                self.set_map(ui, Map::new(48, 32, Tile::Grass), "Untitled");
            }
            Msg::OpenSample => {
                self.hint(ui, "Loading sample.map...");
                // Parsing is quick; a real app would read a file or fetch a URL here.
                ui.spawn(async { Msg::Loaded(Map::parse(map::SAMPLE)) });
            }
            Msg::Loaded(Ok(map)) => {
                self.set_map(ui, map, "sample.map");
                self.hint(ui, "Loaded sample.map");
            }
            Msg::Loaded(Err(error)) => {
                ui.message_dialog(
                    self.main,
                    &format!("The map could not be read.\n\n{error}"),
                    "Mapper",
                    MessageIcon::Error,
                    MessageButtons::Ok,
                    |_| Msg::Ignore,
                );
            }
            Msg::Generate => self.generate(ui),
            Msg::Progress(id, percent) => {
                if let Some(generation) = self.generation.as_ref().filter(|g| g.id == id) {
                    ui[generation.bar].set_position(percent as i32);
                }
            }
            Msg::GenerateStep => self.generate_step(ui),
            Msg::Generated(id, map) => {
                if let Some(generation) = self.generation.take_if(|g| g.id == id) {
                    ui.close(generation.dialog);
                    let name = format!("Generated #{id}");
                    self.set_map(ui, map, &name);
                    self.hint(ui, "Generated a new map");
                }
            }
            Msg::CancelGenerate => self.cancel_generation(ui),
            Msg::ToggleGrid => {
                self.grid = !self.grid;
                ui[self.view].renderer_mut().grid = self.grid;
                self.update_menu(ui);
            }
            Msg::ToggleAnimate => {
                self.animate = !self.animate;
                self.frames = (0, Duration::ZERO);
                ui[self.view].set_animating(self.animate);
                self.update_menu(ui);
            }
            Msg::ZoomIn => self.set_zoom(ui, self.zoom + 1),
            Msg::ZoomOut => self.set_zoom(ui, self.zoom - 1),
            Msg::Zoom(zoom) => self.set_zoom(ui, zoom),
            Msg::About => {
                ui.message_dialog(
                    self.main,
                    "Mapper\nA demo of the bevel toolkit's custom rendering.\n\nThe map is drawn by its own wgpu shader.",
                    "About Mapper",
                    MessageIcon::Information,
                    MessageButtons::Ok,
                    |_| Msg::Ignore,
                );
            }
            Msg::Exit => ui.close(self.main),
            Msg::Ignore => {}
            Msg::ClearHint => {
                if let Some(timer) = self.hint_timer.take() {
                    ui.kill_timer(timer);
                }
                self.update_status(ui);
            }
            Msg::View(event) => self.view_mouse(ui, event),
            Msg::ViewKey(key) => self.view_key(ui, key),
            Msg::ViewResized(size) => {
                self.view_size = size;
                self.scrolled(ui);
            }
            Msg::Frame(since) => {
                ui[self.view].renderer_mut().time += since.as_secs_f32();
                let (count, time) = &mut self.frames;
                *count += 1;
                *time += since;
                if *time >= Duration::from_secs(1) {
                    let fps = f64::from(*count) / time.as_secs_f64();
                    log::info!("Animating at {fps:.1} frames a second");
                    self.frames = (0, Duration::ZERO);
                }
            }
            Msg::Palette(event) => {
                let row = (event.position.y - 2) / PALETTE_ROW;
                if let Some(tile) = usize::try_from(row).ok().and_then(|r| Tile::ALL.get(r)) {
                    self.selected = *tile;
                    self.draw_palette(ui);
                    self.update_status(ui);
                }
            }
            Msg::Overview(event) => {
                let (scale, origin) = self.overview_scale();
                let offset = event.position - origin;
                let tile = Point::new(offset.x.div_euclid(scale), offset.y.div_euclid(scale));
                let size = TILE * self.zoom;
                self.scroll = Point::new(
                    tile.x * size - self.view_size.width / 2,
                    tile.y * size - self.view_size.height / 2,
                );
                self.scrolled(ui);
            }
            Msg::HScroll(position) => {
                self.scroll.x = position;
                self.scrolled(ui);
            }
            Msg::VScroll(position) => {
                self.scroll.y = position;
                self.scrolled(ui);
            }
        }
    }
}

impl Mapper {
    fn set_map(&mut self, ui: &mut Ui<Msg>, map: Map, name: &str) {
        self.map = map;
        self.name = name.into();
        self.scroll = Point::default();
        ui.set_caption(self.main, format!("Mapper - {name}"));
        self.map_changed(ui);
        self.scrolled(ui);
    }

    /// Shows the map's tiles again: the view and the overview.
    fn map_changed(&mut self, ui: &mut Ui<Msg>) {
        ui[self.view].renderer_mut().set_map(&self.map);
        self.draw_overview(ui);
        self.update_status(ui);
    }

    /// The map's size in logical pixels at the current zoom.
    fn map_pixels(&self) -> Size {
        let tile = TILE * self.zoom;
        Size::new(self.map.width as i32 * tile, self.map.height as i32 * tile)
    }

    /// Keeps the scroll position inside the map and updates everything that shows it.
    fn scrolled(&mut self, ui: &mut Ui<Msg>) {
        let total = self.map_pixels();
        let (w, h) = (self.view_size.width, self.view_size.height);
        self.scroll.x = self.scroll.x.clamp(0, (total.width - w).max(0));
        self.scroll.y = self.scroll.y.clamp(0, (total.height - h).max(0));
        let renderer = ui[self.view].renderer_mut();
        renderer.scroll = self.scroll;
        renderer.zoom = self.zoom;
        let hbar = &mut ui[self.hbar];
        hbar.set_range(total.width, w);
        hbar.set_position(self.scroll.x);
        let vbar = &mut ui[self.vbar];
        vbar.set_range(total.height, h);
        vbar.set_position(self.scroll.y);
        self.draw_overview(ui);
        self.update_status(ui);
    }

    fn set_zoom(&mut self, ui: &mut Ui<Msg>, zoom: i32) {
        let zoom = zoom.clamp(1, 4);
        if zoom == self.zoom {
            return;
        }
        // Keep the middle of the view where it is.
        let (w, h) = (self.view_size.width, self.view_size.height);
        let center = Point::new(self.scroll.x + w / 2, self.scroll.y + h / 2);
        self.scroll = Point::new(
            center.x * zoom / self.zoom - w / 2,
            center.y * zoom / self.zoom - h / 2,
        );
        self.zoom = zoom;
        log::info!("Zoom {}%", zoom * 100);
        ui[self.zoom_bar].set_position(zoom);
        self.scrolled(ui);
    }

    /// The tile under `position` in the view.
    fn tile_at(&self, position: Point) -> (i32, i32) {
        let tile = TILE * self.zoom;
        let world = position + self.scroll;
        (world.x.div_euclid(tile), world.y.div_euclid(tile))
    }

    fn view_mouse(&mut self, ui: &mut Ui<Msg>, event: MouseEvent) {
        match event.kind {
            MouseKind::Down(MouseButton::Left) => {
                self.stroke = None;
                self.paint(ui, event.position);
            }
            MouseKind::Up(MouseButton::Left) => self.stroke = None,
            MouseKind::Down(MouseButton::Right | MouseButton::Middle) => {
                self.panning = Some((event.position, self.scroll));
                ui[self.view].set_cursor(Cursor::Grabbing);
            }
            MouseKind::Up(_) if !(event.buttons.right || event.buttons.middle) => {
                if self.panning.take().is_some() {
                    ui[self.view].set_cursor(Cursor::Crosshair);
                    log::info!("Panned to {:?}", (self.scroll.x, self.scroll.y));
                }
            }
            MouseKind::Move => {
                if let Some((start, scroll)) = self.panning {
                    self.scroll = scroll - (event.position - start);
                    self.scrolled(ui);
                } else if event.buttons.left {
                    self.paint(ui, event.position);
                }
                let hover = self.tile_at(event.position);
                let hover = self.map.get(hover.0, hover.1).map(|_| hover);
                if ui[self.view].renderer().hover != hover {
                    ui[self.view].renderer_mut().hover = hover;
                    self.update_status(ui);
                }
            }
            MouseKind::Leave if event.buttons.is_empty() => {
                ui[self.view].renderer_mut().hover = None;
                self.update_status(ui);
            }
            // A tilt wheel or a sideways swipe (Shift and the wheel, on macOS).
            MouseKind::HorizontalWheel(columns) => {
                self.scroll.x += columns * TILE;
                self.scrolled(ui);
            }
            MouseKind::Wheel(lines) => {
                if event.modifiers.ctrl {
                    self.set_zoom(ui, self.zoom + lines.signum());
                } else if event.modifiers.shift {
                    self.scroll.x -= lines * TILE;
                    self.scrolled(ui);
                } else {
                    self.scroll.y -= lines * TILE;
                    self.scrolled(ui);
                }
            }
            // A touchpad's smooth two-finger scroll: pan by the fractional logical pixels, or
            // zoom with Ctrl held as the wheel does.
            MouseKind::WheelPixels { x, y, .. } => {
                if event.modifiers.ctrl {
                    let sign = if y < 0.0 {
                        1
                    } else if y > 0.0 {
                        -1
                    } else {
                        0
                    };
                    if sign != 0 {
                        self.set_zoom(ui, self.zoom + sign);
                    }
                } else if event.modifiers.shift {
                    self.scroll.x += x.round() as i32 - y.round() as i32;
                    self.scrolled(ui);
                } else {
                    self.scroll.x += x.round() as i32;
                    self.scroll.y -= y.round() as i32;
                    self.scrolled(ui);
                }
            }
            // A two-finger pinch: positive delta zooms in.
            MouseKind::Zoom { delta, .. } => {
                if delta > 0.0 {
                    self.set_zoom(ui, self.zoom + 1);
                } else if delta < 0.0 {
                    self.set_zoom(ui, self.zoom - 1);
                }
            }
            _ => {}
        }
    }

    fn view_key(&mut self, ui: &mut Ui<Msg>, key: Key) {
        let step = TILE * self.zoom;
        match key {
            Key::Left => self.scroll.x -= step,
            Key::Right => self.scroll.x += step,
            Key::Up => self.scroll.y -= step,
            Key::Down => self.scroll.y += step,
            Key::Char('+' | '=') => return self.set_zoom(ui, self.zoom + 1),
            Key::Char('-') => return self.set_zoom(ui, self.zoom - 1),
            _ => return,
        }
        self.scrolled(ui);
    }

    /// Paints the selected tile under `position`, and every tile on the way from the last
    /// one painted: the mouse can move several tiles between two events.
    fn paint(&mut self, ui: &mut Ui<Msg>, position: Point) {
        let to = self.tile_at(position);
        let from = self.stroke.unwrap_or(to);
        let steps = (to.0 - from.0).abs().max((to.1 - from.1).abs()).max(1);
        let mut changed = false;
        for i in 0..=steps {
            let x = from.0 + (to.0 - from.0) * i / steps;
            let y = from.1 + (to.1 - from.1) * i / steps;
            changed |= self.map.set(x, y, self.selected);
        }
        self.stroke = Some(to);
        if changed {
            log::info!("Painted to {to:?} from {from:?}");
            self.map_changed(ui);
        }
    }

    fn draw_palette(&self, ui: &mut Ui<Msg>) {
        let scheme = ui.scheme();
        let (highlight, highlight_text, text) =
            (scheme.highlight, scheme.highlight_text, scheme.window_text);
        let selected = self.selected;
        ui[self.palette].draw(|d| {
            d.edge(Rect::new(0, 0, 116, PALETTE_ROW * 6 + 4), EdgeStyle::Sunken);
            for (row, tile) in Tile::ALL.into_iter().enumerate() {
                let y = 2 + row as i32 * PALETTE_ROW;
                let color = if tile == selected {
                    d.fill_rect(Rect::new(2, y, 112, PALETTE_ROW), highlight);
                    highlight_text
                } else {
                    text
                };
                swatch(d, Rect::new(5, y + 3, 20, 20), tile);
                d.text(Point::new(31, y + 7), tile.name(), color);
            }
        });
    }

    /// Pixels per tile in the overview, and where the map starts in it.
    fn overview_scale(&self) -> (i32, Point) {
        let (w, h) = (112, 86);
        let scale = (w / self.map.width.max(1) as i32)
            .min(h / self.map.height.max(1) as i32)
            .max(1);
        let size = Size::new(
            self.map.width as i32 * scale,
            self.map.height as i32 * scale,
        );
        (
            scale,
            Point::new(2 + (w - size.width) / 2, 2 + (h - size.height) / 2),
        )
    }

    fn draw_overview(&self, ui: &mut Ui<Msg>) {
        let (scale, origin) = self.overview_scale();
        let map = &self.map;
        let tile = TILE * self.zoom;
        let visible = Rect::new(
            origin.x + self.scroll.x * scale / tile,
            origin.y + self.scroll.y * scale / tile,
            (self.view_size.width * scale / tile).max(1),
            (self.view_size.height * scale / tile).max(1),
        );
        ui[self.overview].draw(|d| {
            d.fill_rect(Rect::new(0, 0, 116, 90), Color::rgb(0x808080))
                .edge(Rect::new(0, 0, 116, 90), EdgeStyle::Sunken)
                .push_clip(Rect::new(2, 2, 112, 86));
            for y in 0..map.height {
                // One rectangle per run of equal tiles.
                let row = &map.tiles[y * map.width..(y + 1) * map.width];
                let mut x = 0;
                while x < row.len() {
                    let start = x;
                    while x < row.len() && row[x] == row[start] {
                        x += 1;
                    }
                    d.fill_rect(
                        Rect::new(
                            origin.x + start as i32 * scale,
                            origin.y + y as i32 * scale,
                            (x - start) as i32 * scale,
                            scale,
                        ),
                        Color::rgb(row[start].color()),
                    );
                }
            }
            d.frame_rect(visible, Color::rgb(0xffffff)).pop_clip();
        });
    }

    fn update_status(&self, ui: &mut Ui<Msg>) {
        let hover = ui[self.view].renderer().hover;
        let (position, tile) = match hover {
            Some((x, y)) => (
                format!("X: {x}  Y: {y}"),
                self.map.get(x, y).map_or("", Tile::name).to_string(),
            ),
            None => (String::new(), String::new()),
        };
        let zoom = format!("Zoom: {}%", self.zoom * 100);
        let status = &mut ui[self.status];
        status.set_text(0, position);
        status.set_text(1, tile);
        status.set_text(2, zoom);
        if self.hint_timer.is_none() {
            let text = format!(
                "{} × {} tiles, painting {}",
                self.map.width,
                self.map.height,
                self.selected.name()
            );
            status.set_text(3, text);
        }
    }

    /// Shows `text` in the status bar for three seconds.
    fn hint(&mut self, ui: &mut Ui<Msg>, text: &str) {
        if let Some(timer) = self.hint_timer.take() {
            ui.kill_timer(timer);
        }
        ui[self.status].set_text(3, text);
        self.hint_timer = Some(ui.set_timer(Duration::from_secs(3), Msg::ClearHint));
    }

    fn update_menu(&self, ui: &mut Ui<Msg>) {
        ui.set_menu(self.main, Some(main_menu(self.grid, self.animate)));
    }

    /// Opens the progress dialog and starts generating a map.
    fn generate(&mut self, ui: &mut Ui<Msg>) {
        if self.generation.is_some() {
            return;
        }
        let id = self.next_seed;
        self.next_seed += 1;
        let mut form = ui
            .form()
            .caption("Generate Map")
            .size(300, 136)
            .border(BorderStyle::Dialog)
            .modal(self.main)
            .centered()
            .on_result(|_| Msg::CancelGenerate);
        let dialog = form.id();
        form.add(Label::new(format!("Seed: {id}")).bounds(12, 12, 200, 13));
        form.add(Label::new("Generating terrain...").bounds(12, 30, 260, 13));
        let bar = form.add(ProgressBar::horizontal().bounds(12, 48, 270, 16));
        form.add(
            Button::new("Cancel")
                .bounds(112, 74, 75, 23)
                .cancel(true)
                .modal_result(ModalResult::Cancel),
        );
        let (width, height) = GENERATED;
        let generator = Generator::new(u64::from(id), width, height);
        #[cfg(not(target_arch = "wasm32"))]
        {
            use std::sync::{
                Arc,
                atomic::{AtomicBool, Ordering},
            };
            let cancel = Arc::new(AtomicBool::new(false));
            let stop = cancel.clone();
            let sender = ui.sender();
            #[cfg(test)]
            let gate = GENERATION_GATE.with(|cell| cell.borrow_mut().take());
            std::thread::spawn(move || {
                // In tests, hold the thread here until the test has taken its snapshot.
                #[cfg(test)]
                if let Some(gate) = gate {
                    gate.wait();
                }
                let mut generator = generator;
                while !generator.is_done() {
                    if stop.load(Ordering::Relaxed) {
                        return;
                    }
                    let percent = generator.step(ROWS_PER_STEP);
                    sender.send(Msg::Progress(id, percent));
                    // A stand-in for slow work, so the progress shows.
                    std::thread::sleep(Duration::from_millis(12));
                }
                sender.send(Msg::Generated(id, generator.finish()));
            });
            self.generation = Some(Generation {
                id,
                dialog,
                bar,
                cancel,
            });
        }
        #[cfg(target_arch = "wasm32")]
        {
            // No threads in the browser: a timer steps the generator between frames.
            let timer = ui.set_timer(Duration::from_millis(12), Msg::GenerateStep);
            self.generation = Some(Generation {
                id,
                dialog,
                bar,
                steps: Some((generator, timer)),
            });
        }
    }

    /// Browser: one timer tick of generation.
    fn generate_step(&mut self, ui: &mut Ui<Msg>) {
        #[cfg(target_arch = "wasm32")]
        {
            let Some(generation) = self.generation.as_mut() else {
                return;
            };
            let Some((generator, _)) = generation.steps.as_mut() else {
                return;
            };
            let percent = generator.step(ROWS_PER_STEP);
            let id = generation.id;
            ui[generation.bar].set_position(percent as i32);
            if generator.is_done()
                && let Some((generator, timer)) = generation.steps.take()
            {
                ui.kill_timer(timer);
                self.update(Msg::Generated(id, generator.finish()), ui);
            }
        }
        #[cfg(not(target_arch = "wasm32"))]
        let _ = ui;
    }

    /// The dialog was canceled (or closed): stop generating.
    fn cancel_generation(&mut self, ui: &mut Ui<Msg>) {
        let Some(generation) = self.generation.take() else {
            return;
        };
        #[cfg(not(target_arch = "wasm32"))]
        generation
            .cancel
            .store(true, std::sync::atomic::Ordering::Relaxed);
        #[cfg(target_arch = "wasm32")]
        if let Some((_, timer)) = generation.steps {
            ui.kill_timer(timer);
        }
        let _ = generation.dialog;
        self.hint(ui, "Generation canceled");
    }
}

/// A tile's swatch in the palette: the tile color with a black frame.
fn swatch(d: &mut bevel::Drawing, rect: Rect, tile: Tile) {
    d.rectangle(rect, Color::rgb(0x000000), Color::rgb(tile.color()));
    // A hint of the detail the map view draws.
    let detail = Color::rgb(tile.detail());
    for (x, y) in [(4, 5), (12, 9), (7, 13)] {
        d.fill_rect(Rect::new(rect.x + x, rect.y + y, 3, 2), detail);
    }
}

/// The themes the example can wear. Classic is the default.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ThemeChoice {
    Classic,
    Xp,
    Vista,
}

impl ThemeChoice {
    fn build(self) -> Theme {
        match self {
            ThemeChoice::Classic => Theme::classic(),
            ThemeChoice::Xp => Theme::try_xp().expect("the embedded XP theme loads"),
            ThemeChoice::Vista => Theme::try_vista().expect("the embedded Vista theme loads"),
        }
    }
}

fn theme_named(name: &str) -> Option<ThemeChoice> {
    match name.trim().to_ascii_lowercase().as_str() {
        "classic" | "98" | "2000" => Some(ThemeChoice::Classic),
        "xp" | "luna" => Some(ThemeChoice::Xp),
        "vista" | "aero" => Some(ThemeChoice::Vista),
        _ => None,
    }
}

/// The theme named by `BEVEL_MAPPER_THEME` or `--theme=<name>`.
fn initial_theme() -> ThemeChoice {
    if let Ok(name) = std::env::var("BEVEL_MAPPER_THEME")
        && let Some(theme) = theme_named(&name)
    {
        return theme;
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        for arg in std::env::args().skip(1) {
            if let Some(name) = arg.strip_prefix("--theme=")
                && let Some(theme) = theme_named(name)
            {
                return theme;
            }
        }
    }
    ThemeChoice::Classic
}

#[cfg(not(target_arch = "wasm32"))]
fn main() -> Result<(), bevel::Error> {
    env_logger::Builder::from_env(env_logger::Env::default().default_filter_or("info,wgpu=warn"))
        .init();
    bevel::run::<Mapper>()
}

#[cfg(target_arch = "wasm32")]
fn main() {
    use wasm_bindgen::JsCast;
    let element = web_sys::window()
        .and_then(|window| window.document())
        .and_then(|document| document.get_element_by_id("app"))
        .and_then(|element| element.dyn_into::<web_sys::HtmlElement>().ok())
        .expect("the page has a #app element");
    if let Err(error) = bevel::run_in::<Mapper>(element) {
        web_sys::console::error_1(&format!("{error}").into());
    }
}

#[cfg(all(test, not(target_arch = "wasm32")))]
mod tests;

#[cfg(all(test, not(target_arch = "wasm32")))]
mod site;
