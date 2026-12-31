//! Text colors, TreeView details and image swaps, push-like toggle buttons and LinkLabel
//! images: behavior, messages, theming and Classic/XP/Vista snapshots.

#![cfg(not(target_arch = "wasm32"))]

use bevel::{
    Application, Button, Color, ColorRole, Font, Grid, GridColumn, Handle, Image, ImageList, Key,
    KeyboardCues, LinkLabel, Modifiers, NodeId, Point, TextColor, Theme, TreeNode, TreeView, Ui,
    testing::Harness,
};

const FONT: &[u8] = include_bytes!("../../../assets/fonts/wine-ms-sans-serif.bvf");
#[cfg(any(feature = "theme-xp", feature = "theme-vista"))]
const XP_FONT: &[u8] = include_bytes!("../../../crates/bevel-fonts/fonts/bevel-xp-sans.bvf");
#[cfg(any(feature = "theme-xp", feature = "theme-vista"))]
const CAPTION_FONT: &[u8] =
    include_bytes!("../../../crates/bevel-fonts/fonts/bevel-caption-sans.bvf");
#[cfg(any(feature = "theme-xp", feature = "theme-vista"))]
const VISTA_FONT: &[u8] = include_bytes!("../../../crates/bevel-fonts/fonts/bevel-ui-sans.bvf");
#[cfg(any(feature = "theme-xp", feature = "theme-vista"))]
const VISTA_UI_FONT: &[u8] =
    include_bytes!("../../../crates/bevel-fonts/fonts/bevel-vista-sans.bvf");

fn icon(color: [u8; 4]) -> Image {
    let mut pixels = vec![0u8; 16 * 16 * 4];
    for y in 0..16 {
        for x in 0..16 {
            let pixel = if x == 0 || y == 0 || x == 15 || y == 15 {
                [0, 0, 0, 255]
            } else if (x + y) % 4 == 0 {
                [255, 255, 255, 255]
            } else {
                color
            };
            let at = ((y * 16 + x) * 4) as usize;
            pixels[at..at + 4].copy_from_slice(&pixel);
        }
    }
    Image::from_rgba(16, 16, pixels).expect("a 16×16 icon")
}

fn classic_font<M: Send + 'static>(ui: &mut Ui<M>) {
    ui.set_font(Font::from_bytes(FONT).expect("valid font"));
}

#[cfg(any(feature = "theme-xp", feature = "theme-vista"))]
fn theme_fonts<M: Send + 'static>(ui: &mut Ui<M>) {
    for (family, bytes) in [
        ("bevel XP Sans", XP_FONT),
        ("bevel Caption Sans", CAPTION_FONT),
        ("bevel UI Sans", VISTA_FONT),
        ("bevel Vista UI Sans", VISTA_UI_FONT),
    ] {
        ui.set_theme_font(family, Font::from_bytes(bytes).expect("valid theme font"));
    }
}

fn apply_theme<A: Application>(h: &mut Harness<A>, theme: Option<Theme>) {
    if let Some(theme) = theme {
        #[cfg(any(feature = "theme-xp", feature = "theme-vista"))]
        {
            theme_fonts(h.ui());
            h.ui().set_theme(theme);
        }
        #[cfg(not(any(feature = "theme-xp", feature = "theme-vista")))]
        let _ = (h, theme);
    }
}

// --- Colored labels, links and grid cells -------------------------------------------------

struct TextColorsApp {
    grid: Handle<Grid<()>>,
}

impl Application for TextColorsApp {
    type Message = ();

    fn init(ui: &mut Ui<()>) -> Self {
        classic_font(ui);
        ui.set_keyboard_cues(KeyboardCues::Always);
        let mut form = ui
            .form()
            .caption("Text colors")
            .position(4, 4)
            .size(500, 320);
        form.add(
            bevel::Label::new("Error: missing reference")
                .text_color(ColorRole::ErrorText)
                .bounds(12, 10, 180, 14),
        );
        form.add(
            bevel::Label::new("Explicit blue")
                .text_color(Color::rgb(0x0000aa))
                .bounds(12, 30, 180, 14),
        );
        form.add(
            bevel::Label::new("Secondary gray")
                .text_color(ColorRole::GrayText)
                .bounds(12, 50, 180, 14),
        );
        form.add(
            bevel::Label::new("Disabled error")
                .text_color(TextColor::Role(ColorRole::ErrorText))
                .enabled(false)
                .bounds(12, 70, 180, 14),
        );
        form.add(
            LinkLabel::new("Normal link")
                .bounds(220, 10, 10, 10)
                .on_click(()),
        );
        form.add(
            LinkLabel::new("Error link")
                .text_color(ColorRole::ErrorText)
                .always_underline(true)
                .bounds(220, 30, 10, 10)
                .on_click(()),
        );
        form.add(
            LinkLabel::new("Explicit green")
                .color(Color::rgb(0x008040))
                .always_underline(true)
                .bounds(220, 50, 10, 10)
                .on_click(()),
        );
        let mut grid = Grid::new()
            .row_select(true)
            .hide_selection(false)
            .bounds(12, 96, 416, 160);
        grid = grid
            .column(GridColumn::new("Name").with_width(220))
            .column(GridColumn::new("State").with_width(120));
        grid.set_cells([
            vec!["normal".into(), "ready".into()],
            vec!["missing: key".into(), "error".into()],
            vec!["dangling #3".into(), "error".into()],
            vec!["warning".into(), "check".into()],
            vec!["selected cell".into(), "row".into()],
        ]);
        grid.set_cell_color(1, 0, Some(TextColor::Role(ColorRole::ErrorText)));
        grid.set_cell_color(1, 1, Some(TextColor::Role(ColorRole::ErrorText)));
        grid.set_cell_color(2, 0, Some(TextColor::Rgb(Color::rgb(0xaa0033))));
        grid.set_cell_color(3, 0, Some(TextColor::Rgb(Color::rgb(0x996600))));
        grid.set_cell_color(4, 0, Some(TextColor::Role(ColorRole::ErrorText)));
        grid.set_selected(Some((4, 0)));
        let grid = form.add(grid);
        TextColorsApp { grid }
    }

    fn update(&mut self, _: (), _ui: &mut Ui<()>) {}
}

fn snapshot_text_colors(name: &str, theme: Option<Theme>) {
    let mut h = Harness::<TextColorsApp>::new(530, 380).expect("a GPU adapter");
    apply_theme(&mut h, theme);
    let grid = h.app().grid;
    h.focus_widget(grid);
    h.assert_snapshot(&format!("text_colors_{name}"));
}

// --- LinkLabel images ----------------------------------------------------------------------

struct LinkImageApp {
    focused: Handle<LinkLabel<()>>,
}

impl Application for LinkImageApp {
    type Message = ();

    fn init(ui: &mut Ui<()>) -> Self {
        classic_font(ui);
        ui.set_keyboard_cues(KeyboardCues::Always);
        let mut form = ui
            .form()
            .caption("Link images")
            .position(4, 4)
            .size(320, 180);
        form.add(
            LinkLabel::new("Documentation")
                .image(icon([200, 70, 70, 255]))
                .bounds(12, 12, 10, 10)
                .on_click(()),
        );
        form.add(
            LinkLabel::new("Always underlined")
                .image(icon([70, 130, 210, 255]))
                .always_underline(true)
                .bounds(12, 40, 10, 10)
                .on_click(()),
        );
        let focused = form.add(
            LinkLabel::new("Focused link")
                .image(icon([80, 160, 90, 255]))
                .bounds(12, 68, 10, 10)
                .on_click(()),
        );
        form.add(
            LinkLabel::new("Disabled link")
                .image(icon([180, 150, 70, 255]))
                .enabled(false)
                .bounds(12, 96, 10, 10)
                .on_click(()),
        );
        LinkImageApp { focused }
    }

    fn update(&mut self, _: (), _ui: &mut Ui<()>) {}
}

fn snapshot_link_image(name: &str, theme: Option<Theme>) {
    let mut h = Harness::<LinkImageApp>::new(350, 220).expect("a GPU adapter");
    apply_theme(&mut h, theme);
    let focused = h.app().focused;
    h.focus_widget(focused);
    h.assert_snapshot(&format!("link_image_{name}"));
}

// --- TreeView details and swapped images ---------------------------------------------------

struct TreeDetailApp {
    tree: Handle<TreeView<()>>,
    root: NodeId,
    child: NodeId,
}

impl Application for TreeDetailApp {
    type Message = ();

    fn init(ui: &mut Ui<()>) -> Self {
        classic_font(ui);
        ui.set_keyboard_cues(KeyboardCues::Always);
        let mut form = ui
            .form()
            .caption("Tree detail")
            .position(4, 4)
            .size(330, 220);
        let mut images = ImageList::new(16, 16);
        let first = images.push(icon([200, 70, 70, 255]));
        let mut tree = TreeView::new()
            .with_images(images)
            .hide_selection(false)
            .bounds(8, 8, 280, 144);
        let root = tree.add_root(
            TreeNode::new("Gold")
                .detail("#1")
                .image(first)
                .has_children(true),
        );
        tree.expand(root);
        let child = tree
            .add_child(root, TreeNode::new("Silver").detail("#2").image(first))
            .expect("the root exists");
        let bronze = tree.add_root(TreeNode::new("Bronze").detail("#3").image(first));
        // Extend the list after creation, replace it, and swap one node's image in place.
        let mut images = tree.images().expect("images were set").clone();
        let second = images.push(icon([60, 90, 220, 255]));
        tree.set_images(images);
        tree.set_node_image(child, second);
        tree.set_detail(bronze, "#4");
        tree.set_selected(Some(child));
        let tree = form.add(tree);
        TreeDetailApp { tree, root, child }
    }

    fn update(&mut self, _: (), _ui: &mut Ui<()>) {}
}

fn snapshot_tree_detail(name: &str, theme: Option<Theme>) {
    let mut h = Harness::<TreeDetailApp>::new(360, 260).expect("a GPU adapter");
    apply_theme(&mut h, theme);
    let tree = h.app().tree;
    h.focus_widget(tree);
    h.assert_snapshot(&format!("tree_detail_{name}"));
}

// --- Toggle buttons ------------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq)]
enum ToggleMsg {
    Toggled(bool),
}

struct ToggleApp {
    off: Handle<Button<ToggleMsg>>,
    on: Handle<Button<ToggleMsg>>,
    disabled: Handle<Button<ToggleMsg>>,
    focused: Handle<Button<ToggleMsg>>,
    log: Vec<ToggleMsg>,
}

impl Application for ToggleApp {
    type Message = ToggleMsg;

    fn init(ui: &mut Ui<ToggleMsg>) -> Self {
        classic_font(ui);
        ui.set_keyboard_cues(KeyboardCues::Always);
        let mut form = ui
            .form()
            .caption("Toggle buttons")
            .position(4, 4)
            .size(360, 160);
        let off = form.add(
            Button::new("&Bold")
                .toggle(true)
                .bounds(12, 12, 90, 25)
                .on_toggle(ToggleMsg::Toggled),
        );
        let on = form.add(
            Button::new("&Italic")
                .toggle(true)
                .checked(true)
                .bounds(108, 12, 90, 25)
                .on_toggle(ToggleMsg::Toggled),
        );
        let disabled = form.add(
            Button::new("Disabled")
                .toggle(true)
                .enabled(false)
                .bounds(204, 12, 110, 25)
                .on_toggle(ToggleMsg::Toggled),
        );
        let focused = form.add(
            Button::new("Focused")
                .toggle(true)
                .bounds(12, 48, 90, 25)
                .on_toggle(ToggleMsg::Toggled),
        );
        form.add(
            Button::new("Disabled on")
                .toggle(true)
                .checked(true)
                .enabled(false)
                .bounds(108, 48, 110, 25)
                .on_toggle(ToggleMsg::Toggled),
        );
        ToggleApp {
            off,
            on,
            disabled,
            focused,
            log: Vec::new(),
        }
    }

    fn update(&mut self, message: ToggleMsg, _ui: &mut Ui<ToggleMsg>) {
        self.log.push(message);
    }
}

fn snapshot_toggle(name: &str, theme: Option<Theme>) {
    let mut h = Harness::<ToggleApp>::new(390, 200).expect("a GPU adapter");
    apply_theme(&mut h, theme);
    let focused = h.app().focused;
    h.focus_widget(focused);
    h.assert_snapshot(&format!("toggle_buttons_{name}"));
}

// --- Tests and snapshots -------------------------------------------------------------------

#[test]
fn toggle_buttons_flip_from_mouse_and_space() {
    let mut h = Harness::<ToggleApp>::new(390, 200).expect("a GPU adapter");
    let (off, on, disabled, focused) = (h.app().off, h.app().on, h.app().disabled, h.app().focused);
    // Mouse click toggles and reports the new state.
    let rect = h.widget_rect(off).unwrap();
    let center = Point::new(rect.x + rect.width / 2, rect.y + rect.height / 2);
    h.click(center);
    assert!(h.ui()[off].is_checked());
    assert_eq!(h.app().log, [ToggleMsg::Toggled(true)]);
    h.click(center);
    assert!(!h.ui()[off].is_checked());
    assert_eq!(
        h.app().log,
        [ToggleMsg::Toggled(true), ToggleMsg::Toggled(false)]
    );

    // Space pushes on key-down and toggles on key-up.
    h.focus_widget(focused);
    h.key_down(Key::Space, Modifiers::NONE);
    assert!(!h.ui()[focused].is_checked(), "key-down only pushes");
    h.key_up(Key::Space, Modifiers::NONE);
    assert!(h.ui()[focused].is_checked());
    assert_eq!(h.app().log.last(), Some(&ToggleMsg::Toggled(true)));

    // Clicking the already-checked button turns it off.
    let rect = h.widget_rect(on).unwrap();
    h.click(Point::new(rect.x + 10, rect.y + 10));
    assert!(!h.ui()[on].is_checked());
    assert_eq!(h.app().log.last(), Some(&ToggleMsg::Toggled(false)));

    // Disabled buttons ignore input; programmatic setters stay silent.
    let before = h.app().log.len();
    let rect = h.widget_rect(disabled).unwrap();
    h.click(Point::new(rect.x + 10, rect.y + 10));
    assert!(!h.ui()[disabled].is_checked());
    assert_eq!(h.app().log.len(), before);
    h.ui()[off].set_checked(true);
    assert!(h.ui()[off].is_checked());
    assert_eq!(h.app().log.len(), before, "set_checked is silent");
}

#[test]
fn tree_image_swap_and_list_replacement_keep_expansion_and_selection() {
    let mut h = Harness::<TreeDetailApp>::new(360, 260).expect("a GPU adapter");
    let (tree, root, child) = (h.app().tree, h.app().root, h.app().child);
    let rows = h.ui()[tree].visible_nodes();
    assert_eq!(rows.len(), 3);
    assert!(h.ui()[tree].is_expanded(root));
    assert_eq!(h.ui()[tree].selected(), Some(child));
    assert_eq!(h.ui()[tree].detail(root), Some("#1"));
    assert_eq!(h.ui()[tree].caption(child), Some("Silver"));

    let mut list = h.ui()[tree].images().expect("images").clone();
    let fresh = list.push(icon([40, 180, 120, 255]));
    h.ui()[tree].set_images(list);
    h.ui()[tree].set_node_image(root, fresh);
    assert_eq!(h.ui()[tree].node_image(root), Some(fresh));
    assert_eq!(h.ui()[tree].node_image(child), Some(1));
    assert!(h.ui()[tree].is_expanded(root));
    assert_eq!(h.ui()[tree].selected(), Some(child));
    assert_eq!(h.ui()[tree].visible_nodes(), rows);

    // Clearing a node image is silent too and keeps the tree intact.
    h.ui()[tree].set_node_image(root, None);
    assert_eq!(h.ui()[tree].node_image(root), None);
    assert_eq!(h.ui()[tree].selected(), Some(child));
    assert_eq!(h.ui()[tree].visible_nodes(), rows);

    // The detail is part of the row's label rectangle: clicking past the caption but on the
    // gray "#1" selects the root row.
    let rect = h.widget_rect(tree).unwrap();
    let detail_point = Point::new(rect.x + 2 + 70, rect.y + 2 + 8);
    h.click(detail_point);
    assert_eq!(h.ui()[tree].selected(), Some(root));
}

#[cfg(any(feature = "theme-xp", feature = "theme-vista"))]
fn assert_selected_tree_image_visible(theme: Theme) {
    let mut h = Harness::<TreeDetailApp>::new(360, 260).expect("a GPU adapter");
    apply_theme(&mut h, Some(theme));
    let tree = h.app().tree;
    h.focus_widget(tree);
    let image = h.render();
    let rect = h.widget_rect(tree).expect("the tree is laid out");
    let blue_icon = (rect.y..rect.bottom()).any(|y| {
        (rect.x..rect.right()).any(|x| {
            let p = image.pixel(x as u32, y as u32);
            (55..=65).contains(&p[0]) && (85..=95).contains(&p[1]) && (215..=225).contains(&p[2])
        })
    });
    assert!(
        blue_icon,
        "the selected Silver node's swapped blue image must stay visible"
    );
}

#[cfg(feature = "theme-xp")]
#[test]
fn selected_tree_image_is_visible_in_xp() {
    assert_selected_tree_image_visible(Theme::try_xp().expect("the XP theme"));
}

#[cfg(feature = "theme-vista")]
#[test]
fn selected_tree_image_is_visible_in_vista() {
    assert_selected_tree_image_visible(Theme::try_vista().expect("the Vista theme"));
}

#[test]
fn snapshots_in_classic() {
    snapshot_text_colors("classic", None);
    snapshot_link_image("classic", None);
    snapshot_tree_detail("classic", None);
    snapshot_toggle("classic", None);
}

#[cfg(feature = "theme-xp")]
#[test]
fn snapshots_in_xp() {
    let theme = Theme::try_xp().expect("the XP theme");
    snapshot_text_colors("xp", Some(theme.clone()));
    snapshot_link_image("xp", Some(theme.clone()));
    snapshot_tree_detail("xp", Some(theme.clone()));
    snapshot_toggle("xp", Some(theme));
}

#[cfg(feature = "theme-vista")]
#[test]
fn snapshots_in_vista() {
    let theme = Theme::try_vista().expect("the Vista theme");
    snapshot_text_colors("vista", Some(theme.clone()));
    snapshot_link_image("vista", Some(theme.clone()));
    snapshot_tree_detail("vista", Some(theme.clone()));
    snapshot_toggle("vista", Some(theme));
}
