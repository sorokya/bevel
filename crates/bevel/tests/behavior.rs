//! The behaviour-parity catalogue: one test per rule in `docs/behavior.md`, named after the
//! rule's ID. Each test states the Win32/VCL behaviour it pins down; a failing test is a
//! real difference from the common controls, not a style preference.

#![cfg(not(target_arch = "wasm32"))]

use bevel::{
    Application, Button, CheckBox, CheckState, ComboBox, ComboStyle, Edit, FormId, GroupBox,
    Handle, Key, Label, ListBox, Memo, Menu, MenuItem, Modifiers, NodeId, Point, RadioButton,
    ScrollBar, Shortcut, TrackBar, TreeNode, TreeView, Ui,
    testing::{Harness, Image},
};

const FONT: &[u8] = include_bytes!("../../../assets/fonts/wine-ms-sans-serif.bvf");

fn alt() -> Modifiers {
    Modifiers::ALT
}

fn ctrl() -> Modifiers {
    Modifiers::CTRL
}

/// The editing-shortcut modifier: Ctrl on Windows and Linux, Command on macOS.
fn command() -> Modifiers {
    if cfg!(target_os = "macos") {
        Modifiers {
            logo: true,
            ..Modifiers::NONE
        }
    } else {
        Modifiers::CTRL
    }
}

/// The word-motion modifier: Ctrl on Windows and Linux, Option on macOS (DESIGN.md §9.3).
fn word() -> Modifiers {
    if cfg!(target_os = "macos") {
        Modifiers::ALT
    } else {
        Modifiers::CTRL
    }
}

fn same(a: &Image, b: &Image) -> bool {
    a.width == b.width && a.height == b.height && a.pixels == b.pixels
}

// --- The dialog app: navigation, buttons, cues and edits -------------------------------------

#[derive(Debug, Clone, PartialEq)]
enum DlgMsg {
    Ok,
    Cancel,
    Apply,
    Bold(bool),
    Gray(CheckState),
    Size(&'static str),
}

struct Dialog {
    form: FormId,
    name: Handle<Edit<DlgMsg>>,
    notes: Handle<Memo<DlgMsg>>,
    readonly: Handle<Edit<DlgMsg>>,
    bold: Handle<CheckBox<DlgMsg>>,
    italic: Handle<CheckBox<DlgMsg>>,
    gray: Handle<CheckBox<DlgMsg>>,
    small: Handle<RadioButton<DlgMsg>>,
    medium: Handle<RadioButton<DlgMsg>>,
    large: Handle<RadioButton<DlgMsg>>,
    ok: Handle<Button<DlgMsg>>,
    cancel: Handle<Button<DlgMsg>>,
    apply: Handle<Button<DlgMsg>>,
    log: Vec<DlgMsg>,
}

impl Application for Dialog {
    type Message = DlgMsg;

    fn init(ui: &mut Ui<DlgMsg>) -> Self {
        ui.set_font(bevel::Font::from_bytes(FONT).expect("valid font"));
        let mut form = ui
            .form()
            .caption("Behavior")
            .position(10, 10)
            .size(460, 360);
        form.add(Label::new("&Name:").bounds(8, 11, 40, 13));
        let name = form.add(Edit::new("alpha beta gamma").bounds(56, 8, 180, 21));
        form.add(Label::new("&Notes:").bounds(8, 36, 40, 13));
        let notes = form.add(Memo::new("one\ntwo\nthree").bounds(56, 36, 180, 60));
        let readonly = form.add(
            Edit::new("read only")
                .bounds(250, 40, 180, 21)
                .read_only(true),
        );
        let bold = form.add(
            CheckBox::new("&Bold")
                .bounds(8, 110, 90, 17)
                .on_change(DlgMsg::Bold),
        );
        let italic = form.add(
            CheckBox::new("&Italic")
                .bounds(8, 130, 90, 17)
                .enabled(false),
        );
        let gray = form.add(
            CheckBox::new("&Gray")
                .allow_grayed(true)
                .bounds(8, 150, 90, 17)
                .on_state(DlgMsg::Gray),
        );
        let group = form.add(GroupBox::new("&Size").bounds(8, 175, 150, 82));
        let small = form.add_to(
            group,
            RadioButton::new("S&mall")
                .bounds(8, 16, 120, 17)
                .on_select(DlgMsg::Size("small")),
        );
        let medium = form.add_to(
            group,
            RadioButton::new("Me&dium")
                .bounds(8, 36, 120, 17)
                .checked(true)
                .on_select(DlgMsg::Size("medium")),
        );
        let large = form.add_to(
            group,
            RadioButton::new("&Large")
                .bounds(8, 56, 120, 17)
                .on_select(DlgMsg::Size("large")),
        );
        let ok = form.add(
            Button::new("OK")
                .bounds(250, 280, 75, 25)
                .default(true)
                .on_click(DlgMsg::Ok),
        );
        let cancel = form.add(
            Button::new("Cancel")
                .bounds(330, 280, 75, 25)
                .cancel(true)
                .on_click(DlgMsg::Cancel),
        );
        let apply = form.add(
            Button::new("&Apply")
                .bounds(330, 250, 75, 25)
                .on_click(DlgMsg::Apply),
        );
        let form = form.id();
        Dialog {
            form,
            name,
            notes,
            readonly,
            bold,
            italic,
            gray,
            small,
            medium,
            large,
            ok,
            cancel,
            apply,
            log: Vec::new(),
        }
    }

    fn update(&mut self, message: DlgMsg, _ui: &mut Ui<DlgMsg>) {
        self.log.push(message);
    }
}

fn dialog() -> Harness<Dialog> {
    Harness::new(500, 420).expect("a GPU adapter (or a software one)")
}

// --- The groups app: WS_GROUP and radio groups ------------------------------------------------

#[derive(Debug, Clone, PartialEq)]
enum GrpMsg {
    Red,
    Green,
    Blue,
    Yellow,
    Orange,
}

struct Groups {
    red: Handle<RadioButton<GrpMsg>>,
    green: Handle<RadioButton<GrpMsg>>,
    blue: Handle<RadioButton<GrpMsg>>,
    yellow: Handle<RadioButton<GrpMsg>>,
    orange: Handle<RadioButton<GrpMsg>>,
}

impl Application for Groups {
    type Message = GrpMsg;

    fn init(ui: &mut Ui<GrpMsg>) -> Self {
        ui.set_font(bevel::Font::from_bytes(FONT).expect("valid font"));
        let mut form = ui.form().caption("Groups").position(10, 10).size(260, 180);
        let red = form.add(
            RadioButton::new("&Red")
                .bounds(8, 8, 150, 17)
                .checked(true)
                .on_select(GrpMsg::Red),
        );
        let green = form.add(
            RadioButton::new("&Green")
                .bounds(8, 28, 150, 17)
                .on_select(GrpMsg::Green),
        );
        let blue = form.add(
            RadioButton::new("&Blue")
                .bounds(8, 48, 150, 17)
                .on_select(GrpMsg::Blue),
        );
        // A second radio group on the same parent: WS_GROUP on its first control.
        let yellow = form.add(
            RadioButton::new("&Yellow")
                .bounds(8, 90, 150, 17)
                .start_group(true)
                .on_select(GrpMsg::Yellow),
        );
        let orange = form.add(
            RadioButton::new("&Orange")
                .bounds(8, 110, 150, 17)
                .on_select(GrpMsg::Orange),
        );
        Self {
            red,
            green,
            blue,
            yellow,
            orange,
        }
    }

    fn update(&mut self, _message: GrpMsg, _ui: &mut Ui<GrpMsg>) {}
}

fn groups() -> Harness<Groups> {
    Harness::new(300, 240).expect("a GPU adapter (or a software one)")
}

// --- The lists app: type-ahead, pages, multi-select, trees and combos -------------------------

const FRUIT: [&str; 12] = [
    "Apple",
    "Apricot",
    "Banana",
    "Blueberry",
    "Cherry",
    "Date",
    "Fig",
    "Grape",
    "Kiwi",
    "Lemon",
    "Mango",
    "Orange",
];

#[derive(Debug, Clone, PartialEq)]
enum ListMsg {
    Fruit(Option<usize>),
    Multi(Option<usize>),
    Size(Option<usize>),
    Name(String),
    Tree(Option<NodeId>),
    Double(usize),
}

struct Lists {
    fruit: Handle<ListBox<ListMsg>>,
    multi: Handle<ListBox<ListMsg>>,
    size: Handle<ComboBox<ListMsg>>,
    name: Handle<ComboBox<ListMsg>>,
    tree: Handle<TreeView<ListMsg>>,
    apple: NodeId,
    apricot: NodeId,
    banana: NodeId,
    cherry: NodeId,
    log: Vec<ListMsg>,
}

impl Application for Lists {
    type Message = ListMsg;

    fn init(ui: &mut Ui<ListMsg>) -> Self {
        ui.set_font(bevel::Font::from_bytes(FONT).expect("valid font"));
        let mut form = ui.form().caption("Lists").position(10, 10).size(460, 340);
        form.add(Label::new("&Fruit:").bounds(8, 8, 60, 13));
        let fruit = form.add(
            ListBox::new()
                .items(FRUIT)
                .selected(0)
                .on_change(ListMsg::Fruit)
                .on_double_click(ListMsg::Double)
                .bounds(8, 24, 160, 110),
        );
        let multi = form.add(
            ListBox::new()
                .items(["One", "Two", "Three", "Four", "Five"])
                .multi_select(true)
                .on_change(ListMsg::Multi)
                .bounds(8, 150, 160, 70),
        );
        let size = form.add(
            ComboBox::new()
                .style(ComboStyle::DropDownList)
                .items(["8", "9", "10", "11", "12", "14", "16", "18"])
                .selected(2)
                .on_change(ListMsg::Size)
                .bounds(200, 24, 100, 21),
        );
        let name = form.add(
            ComboBox::new()
                .items(["Arial", "Courier", "MS Sans Serif", "Times"])
                .on_text(ListMsg::Name)
                .bounds(200, 56, 140, 21),
        );
        let mut tree = TreeView::new().on_change(ListMsg::Tree);
        let apple = tree.add_root(TreeNode::new("Apple"));
        let _alpha = tree.add_child(apple, TreeNode::new("Alpha"));
        let _beta = tree.add_child(apple, TreeNode::new("Beta"));
        let apricot = tree.add_root(TreeNode::new("Apricot"));
        let banana = tree.add_root(TreeNode::new("Banana"));
        let cherry = tree
            .add_child(banana, TreeNode::new("Cherry"))
            .expect("child");
        let tree = form.add(tree.bounds(320, 24, 130, 200));
        Self {
            fruit,
            multi,
            size,
            name,
            tree,
            apple,
            apricot,
            banana,
            cherry,
            log: Vec::new(),
        }
    }

    fn update(&mut self, message: ListMsg, _ui: &mut Ui<ListMsg>) {
        self.log.push(message);
    }
}

fn lists() -> Harness<Lists> {
    Harness::new(500, 400).expect("a GPU adapter (or a software one)")
}

// --- The menu app ----------------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq)]
enum MenuMsg {
    New,
    Open,
    Exit,
    Recent(u8),
    Status,
    About,
}

struct Menus {
    form: FormId,
    log: Vec<MenuMsg>,
}

fn menu_bar() -> Menu<MenuMsg> {
    Menu::new()
        .submenu(
            "&File",
            Menu::new()
                .item(MenuItem::new("&New").on_click(MenuMsg::New))
                .item(MenuItem::new("&Open...").on_click(MenuMsg::Open))
                .submenu(
                    "&Recent Files",
                    Menu::new()
                        .item(MenuItem::new("&1 notes.txt").on_click(MenuMsg::Recent(1)))
                        .item(MenuItem::new("&2 todo.txt").on_click(MenuMsg::Recent(2))),
                )
                .separator()
                .item(MenuItem::new("E&xit").on_click(MenuMsg::Exit)),
        )
        .submenu(
            "&View",
            Menu::new()
                .item(MenuItem::new("&Unavailable").enabled(false))
                .item(MenuItem::new("&Status Bar").on_click(MenuMsg::Status)),
        )
        .submenu(
            "&Help",
            Menu::new().item(MenuItem::new("&About").on_click(MenuMsg::About)),
        )
}

impl Application for Menus {
    type Message = MenuMsg;

    fn init(ui: &mut Ui<MenuMsg>) -> Self {
        ui.set_font(bevel::Font::from_bytes(FONT).expect("valid font"));
        let mut form = ui
            .form()
            .caption("Menus")
            .position(4, 4)
            .size(300, 200)
            .menu(menu_bar());
        form.add(Edit::new("text").bounds(8, 8, 150, 21));
        let form = form.id();
        Self {
            form,
            log: Vec::new(),
        }
    }

    fn update(&mut self, message: MenuMsg, _ui: &mut Ui<MenuMsg>) {
        self.log.push(message);
    }
}

fn menus() -> Harness<Menus> {
    Harness::new(400, 300).expect("a GPU adapter (or a software one)")
}

/// Opens the menu bar item with mnemonic `c`: Alt+letter on Windows/Linux, or F10 then the
/// letter on macOS, where Option+letter types in the focused text box.
fn open_menu(h: &mut Harness<Menus>, c: char) {
    if cfg!(target_os = "macos") {
        h.press_key(Key::F(10), Modifiers::NONE);
        h.press_key(Key::Char(c), Modifiers::NONE);
    } else {
        h.press_key(Key::Char(c), alt());
    }
}

/// The form's frame is 4 px and its caption 19, so the menu bar starts at y = 4 + 4 + 19.
const BAR_Y: i32 = 27;
const FILE: Point = Point::new(14, BAR_Y + 9);

/// A desktop point over item `item` of the open menu at `level` (0 is the top popup).
fn menu_point(h: &mut Harness<Menus>, level: usize, item: usize) -> Point {
    let popup = h
        .ui()
        .popup_rect(level)
        .unwrap_or_else(|| panic!("menu level {level} is open"));
    let origin = h
        .form_client_rect(h.app().form)
        .expect("the form is open")
        .origin();
    Point::new(popup.x + 40, popup.y + 3 + 17 * item as i32 + 8) + origin
}

// --- Duplicate mnemonics: bar items and dialog buttons ---------------------------------------

#[derive(Debug, Clone, PartialEq)]
enum DupMsg {
    Same1,
    Same2,
    Only,
    FileItem,
    FormatItem,
    HelpItem,
}

struct Duplicates {
    first: Handle<Button<DupMsg>>,
    second: Handle<Button<DupMsg>>,
    log: Vec<DupMsg>,
}

impl Application for Duplicates {
    type Message = DupMsg;

    fn init(ui: &mut Ui<DupMsg>) -> Self {
        ui.set_font(bevel::Font::from_bytes(FONT).expect("valid font"));
        let mut form = ui
            .form()
            .caption("Duplicates")
            .position(10, 10)
            .size(360, 220)
            .menu(
                Menu::new()
                    .submenu(
                        "&File",
                        Menu::new().item(MenuItem::new("&File Item").on_click(DupMsg::FileItem)),
                    )
                    .submenu(
                        "&Format",
                        Menu::new()
                            .item(MenuItem::new("F&ormat Item").on_click(DupMsg::FormatItem)),
                    )
                    .submenu(
                        "&Help",
                        Menu::new().item(MenuItem::new("&Help Item").on_click(DupMsg::HelpItem)),
                    ),
            );
        let first = form.add(
            Button::new("&Same")
                .bounds(8, 60, 90, 25)
                .on_click(DupMsg::Same1),
        );
        let second = form.add(
            Button::new("&Same")
                .bounds(110, 60, 90, 25)
                .on_click(DupMsg::Same2),
        );
        form.add(
            Button::new("&Only")
                .bounds(212, 60, 80, 25)
                .on_click(DupMsg::Only),
        );
        Self {
            first,
            second,
            log: Vec::new(),
        }
    }

    fn update(&mut self, message: DupMsg, _ui: &mut Ui<DupMsg>) {
        self.log.push(message);
    }
}

fn duplicates() -> Harness<Duplicates> {
    Harness::new(400, 280).expect("a GPU adapter (or a software one)")
}

// --- The mouse app: capture, auto-repeat, the wheel and double clicks ------------------------

#[derive(Debug, Clone, PartialEq)]
enum MouseMsg {
    Scrolled(i32),
    Track(i32),
    Wheel(Option<usize>),
    Double(usize),
}

struct MouseApp {
    bar: Handle<ScrollBar<MouseMsg>>,
    repeat: Handle<ScrollBar<MouseMsg>>,
    track: Handle<TrackBar<MouseMsg>>,
    list: Handle<ListBox<MouseMsg>>,
    log: Vec<MouseMsg>,
}

impl Application for MouseApp {
    type Message = MouseMsg;

    fn init(ui: &mut Ui<MouseMsg>) -> Self {
        ui.set_font(bevel::Font::from_bytes(FONT).expect("valid font"));
        let mut form = ui.form().caption("Mouse").position(10, 10).size(400, 280);
        let bar = form.add(
            ScrollBar::horizontal()
                .range(100, 20)
                .position(40)
                .on_change(MouseMsg::Scrolled)
                .bounds(8, 8, 160, 16),
        );
        let repeat = form.add(
            ScrollBar::horizontal()
                .range(100, 20)
                .position(40)
                .bounds(200, 8, 160, 16),
        );
        let track = form.add(
            TrackBar::horizontal()
                .range(0, 10)
                .position(5)
                .on_change(MouseMsg::Track)
                .bounds(8, 40, 160, 30),
        );
        let list = form.add(
            ListBox::new()
                .virtual_rows(100, |row| format!("Row {row}"))
                .on_change(MouseMsg::Wheel)
                .on_double_click(MouseMsg::Double)
                .bounds(8, 90, 160, 100),
        );
        Self {
            bar,
            repeat,
            track,
            list,
            log: Vec::new(),
        }
    }

    fn update(&mut self, message: MouseMsg, _ui: &mut Ui<MouseMsg>) {
        self.log.push(message);
    }
}

fn mouse_app() -> Harness<MouseApp> {
    Harness::new(440, 340).expect("a GPU adapter (or a software one)")
}

#[derive(Debug, Clone, PartialEq)]
enum SlowClickMsg {
    Changed(Option<usize>),
    Double(usize),
}

struct SlowClickApp {
    list: Handle<ListBox<SlowClickMsg>>,
    log: Vec<SlowClickMsg>,
}

impl Application for SlowClickApp {
    type Message = SlowClickMsg;

    fn init(ui: &mut Ui<SlowClickMsg>) -> Self {
        ui.set_font(bevel::Font::from_bytes(FONT).expect("valid font"));
        let mut form = ui
            .form()
            .caption("Slow clicks")
            .position(10, 10)
            .size(300, 220);
        let list = form.add(
            ListBox::new()
                .virtual_rows(10, |row| format!("Row {row}"))
                .on_change(SlowClickMsg::Changed)
                .on_double_click(SlowClickMsg::Double)
                .bounds(8, 8, 180, 140),
        );
        Self {
            list,
            log: Vec::new(),
        }
    }

    fn update(&mut self, message: SlowClickMsg, _ui: &mut Ui<SlowClickMsg>) {
        // Simulate a busy computer where the app takes more than the system double-click
        // time to process the first click before the second arrives.
        if self.log.is_empty() {
            std::thread::sleep(std::time::Duration::from_millis(600));
        }
        self.log.push(message);
    }
}

// ==== Dialog navigation ======================================================================

/// KB-001: Tab moves to the next tab stop in tab order and wraps at the end
/// (`IsDialogMessage`, `VCL TabStop`/`TabOrder`).
#[test]
fn kb_001_tab_forward_walks_the_tab_order_and_wraps() {
    let mut h = dialog();
    let (name, notes, apply) = (h.app().name, h.app().notes, h.app().apply);
    h.focus_widget(name);
    h.press_key(Key::Tab, Modifiers::NONE);
    assert!(h.has_focus(notes), "the memo after the edit box");
    h.focus_widget(apply);
    h.press_key(Key::Tab, Modifiers::NONE);
    assert!(h.has_focus(name), "Tab wraps to the first stop");
}

/// KB-002: Shift+Tab moves to the previous tab stop and wraps
/// (`IsDialogMessage` with `VK_TAB` and Shift).
#[test]
fn kb_002_shift_tab_walks_backwards_and_wraps() {
    let mut h = dialog();
    let (name, cancel, apply) = (h.app().name, h.app().cancel, h.app().apply);
    h.focus_widget(apply);
    h.press_key(Key::Tab, Modifiers::SHIFT);
    assert!(h.has_focus(cancel));
    h.focus_widget(name);
    h.press_key(Key::Tab, Modifiers::SHIFT);
    assert!(h.has_focus(apply), "Shift+Tab wraps to the last stop");
}

/// KB-003: the arrow keys move the focus among a radio group and check the radio they land
/// on (`BS_AUTORADIOBUTTON`, `IsDialogMessage`'s group navigation; VCL `TRadioButton`).
#[test]
fn kb_003_arrows_move_within_a_radio_group_and_check() {
    let mut h = dialog();
    let (small, medium, large) = (h.app().small, h.app().medium, h.app().large);
    h.focus_widget(medium);
    h.press_key(Key::Down, Modifiers::NONE);
    assert!(h.has_focus(large));
    assert!(h.ui()[large].is_checked());
    assert!(!h.ui()[medium].is_checked());
    h.press_key(Key::Down, Modifiers::NONE);
    assert!(h.has_focus(small), "the group wraps");
    assert!(h.ui()[small].is_checked());
    h.press_key(Key::Up, Modifiers::NONE);
    assert!(h.has_focus(large));
}

/// KB-004: Tab enters a radio group at its checked radio, or its first one if none is
/// checked (`WS_TABSTOP` on the checked button only).
#[test]
fn kb_004_tab_enters_a_radio_group_at_the_checked_radio() {
    let mut h = groups();
    let (red, yellow) = (h.app().red, h.app().yellow);
    assert!(h.has_focus(red), "the checked radio is the first tab stop");
    h.ui().focus(yellow);
    h.press_key(Key::Tab, Modifiers::SHIFT);
    assert!(
        h.has_focus(red),
        "back to the checked radio of the first group"
    );
    h.press_key(Key::Tab, Modifiers::NONE);
    assert!(
        h.has_focus(yellow),
        "the second group has none checked: its first radio is the stop"
    );
}

/// KB-005: `WS_GROUP` starts a keyboard group: the plain arrow keys move the focus inside
/// it and wrap there, never crossing into the next group; Tab still crosses.
#[test]
fn kb_005_ws_group_keeps_arrows_inside_a_group() {
    let mut h = groups();
    let (red, green, blue, yellow, orange) = (
        h.app().red,
        h.app().green,
        h.app().blue,
        h.app().yellow,
        h.app().orange,
    );
    h.focus_widget(red);
    h.press_key(Key::Down, Modifiers::NONE);
    assert!(h.has_focus(green));
    h.press_key(Key::Down, Modifiers::NONE);
    assert!(h.has_focus(blue));
    h.press_key(Key::Down, Modifiers::NONE);
    assert!(
        h.has_focus(red),
        "the arrows wrap inside the first group, not into the second"
    );
    h.focus_widget(yellow);
    h.press_key(Key::Down, Modifiers::NONE);
    assert!(h.has_focus(orange));
    h.press_key(Key::Down, Modifiers::NONE);
    assert!(h.has_focus(yellow), "wrap inside the second group");
    h.focus_widget(blue);
    h.press_key(Key::Tab, Modifiers::NONE);
    assert!(h.has_focus(yellow), "Tab crosses groups");
}

/// KB-006: Enter clicks the default button when the focus is on something else
/// (`IsDialogMessage` `VK_RETURN` with no focused push button, `DM_GETDEFID`;
/// VCL `TButton.Default`).
#[test]
fn kb_006_enter_clicks_the_default_button_from_another_control() {
    let mut h = dialog();
    let name = h.app().name;
    h.focus_widget(name);
    h.press_key(Key::Enter, Modifiers::NONE);
    assert_eq!(h.app().log, [DlgMsg::Ok]);
    assert!(h.has_focus(name), "the focus stays where it was");
}

/// KB-007: Enter clicks the focused push button, which acts as the default while it has the
/// focus (`IsDialogMessage`, `DM_GETDEFID` returns the focused button).
#[test]
fn kb_007_enter_clicks_the_focused_button() {
    let mut h = dialog();
    let apply = h.app().apply;
    h.focus_widget(apply);
    h.key_down(Key::Enter, Modifiers::NONE);
    assert_eq!(h.app().log, [DlgMsg::Apply], "Enter clicks on key-down");
    h.key_up(Key::Enter, Modifiers::NONE);
}

/// KB-008: Esc clicks the form's cancel button (`IsDialogMessage` `VK_ESCAPE`,
/// `IDCANCEL`; VCL `TButton.Cancel`).
#[test]
fn kb_008_escape_clicks_the_cancel_button() {
    let mut h = dialog();
    let name = h.app().name;
    h.focus_widget(name);
    h.press_key(Key::Escape, Modifiers::NONE);
    assert_eq!(h.app().log, [DlgMsg::Cancel]);
}

/// KB-009: Alt plus an underlined letter activates that control and reveals the underlines
/// (`WM_SYSKEYDOWN`/`WM_SYSCHAR`, `UISF_HIDEACCEL`).
#[test]
fn kb_009_alt_letter_activates_a_mnemonic() {
    let mut h = dialog();
    let (medium, bold) = (h.app().medium, h.app().bold);
    h.focus_widget(medium);
    h.press_key(Key::Char('b'), alt());
    assert!(h.ui()[bold].is_checked());
    assert!(h.has_focus(bold));
    assert!(h.cues().0, "Alt shows the underlines");
}

/// KB-010: a plain letter activates a mnemonic when the focused control doesn't take
/// characters; a text box types it instead (`WM_CHAR` in `IsDialogMessage`; VCL
/// `CM_DIALOGCHAR`).
#[test]
fn kb_010_plain_letters_are_mnemonics_outside_text_boxes() {
    let mut h = dialog();
    let (name, medium, bold) = (h.app().name, h.app().medium, h.app().bold);
    h.focus_widget(medium);
    h.press_key(Key::Char('b'), Modifiers::NONE);
    assert!(h.ui()[bold].is_checked());
    assert!(h.has_focus(bold));
    h.focus_widget(name);
    h.ui()[name].set_text("");
    h.type_text("b");
    assert_eq!(h.ui()[name].text(), "b", "the edit box takes the letter");
    assert!(h.ui()[bold].is_checked(), "typing doesn't toggle it back");
}

/// KB-011: a label's mnemonic moves the focus to the next control, without clicking it
/// (`SS_`? static text accelerators; VCL `TLabel.FocusControl`).
#[test]
fn kb_011_a_label_mnemonic_focuses_the_next_control() {
    let mut h = dialog();
    let (name, medium) = (h.app().name, h.app().medium);
    h.focus_widget(medium);
    h.press_key(Key::Char('n'), alt());
    assert!(h.has_focus(name));
    assert_eq!(h.ui()[name].selected_text(), "alpha beta gamma");
}

/// KB-012: disabled and hidden controls are skipped by Tab, the arrows and their mnemonics
/// (`WS_DISABLED`, `IsDialogMessage`'s skip of unusable controls).
#[test]
fn kb_012_disabled_controls_are_skipped() {
    let mut h = dialog();
    let (bold, italic, gray) = (h.app().bold, h.app().italic, h.app().gray);
    h.focus_widget(bold);
    h.press_key(Key::Tab, Modifiers::NONE);
    assert!(h.has_focus(gray), "the disabled Italic box is skipped");
    h.press_key(Key::Char('i'), alt());
    assert!(!h.ui()[italic].is_checked());
    assert!(h.has_focus(gray), "its mnemonic does nothing");
}

// ==== Buttons ================================================================================

/// BT-001: Space pushes a button down on key-down and clicks it on key-up
/// (`WM_KEYDOWN`/`WM_KEYUP` `VK_SPACE`, `BM_SETSTATE`).
#[test]
fn bt_001_space_pushes_on_down_and_clicks_on_up() {
    let mut h = dialog();
    let ok = h.app().ok;
    h.focus_widget(ok);
    h.key_down(Key::Space, Modifiers::NONE);
    assert!(h.app().log.is_empty(), "key-down only shows it pushed");
    h.key_up(Key::Space, Modifiers::NONE);
    assert_eq!(h.app().log, [DlgMsg::Ok]);
}

/// BT-002: Enter clicks a focused button immediately on key-down
/// (`IsDialogMessage` sends `BM_CLICK` from `WM_KEYDOWN`).
#[test]
fn bt_002_enter_clicks_immediately_on_key_down() {
    let mut h = dialog();
    let ok = h.app().ok;
    h.focus_widget(ok);
    h.key_down(Key::Enter, Modifiers::NONE);
    assert_eq!(
        h.app().log,
        [DlgMsg::Ok],
        "the click comes before the key-up"
    );
    h.key_up(Key::Enter, Modifiers::NONE);
}

/// BT-003: pressing a button and dragging off releases its pushed look, and releasing
/// outside doesn't click (`WM_LBUTTONDOWN` capture, `BM_SETSTATE`).
#[test]
fn bt_003_dragging_off_a_button_cancels_the_click() {
    let mut h = dialog();
    let ok = h.app().ok;
    let rect = h.widget_rect(ok).unwrap();
    let inside = Point::new(rect.x + 20, rect.y + 12);
    let outside = Point::new(rect.x - 40, rect.y + 12);
    h.pointer_move(inside);
    h.pointer_down();
    let pressed = h.render();
    h.pointer_move(outside);
    let released = h.render();
    assert!(!same(&pressed, &released), "the pushed look is released");
    h.pointer_up();
    assert!(h.app().log.is_empty(), "a release outside doesn't click");
}

/// BT-004: dragging back onto a held button pushes it again, so a release there clicks
/// (`WM_MOUSEMOVE` restores the pressed state under the capture).
#[test]
fn bt_004_dragging_back_on_re_presses_the_button() {
    let mut h = dialog();
    let ok = h.app().ok;
    let rect = h.widget_rect(ok).unwrap();
    let inside = Point::new(rect.x + 20, rect.y + 12);
    h.pointer_move(inside);
    h.pointer_down();
    let pressed = h.render();
    h.pointer_move(Point::new(rect.x - 40, rect.y + 12));
    h.pointer_move(inside);
    assert!(same(&pressed, &h.render()), "pressing again looks pressed");
    h.pointer_up();
    assert_eq!(h.app().log, [DlgMsg::Ok]);
}

/// BT-005: a check box or radio button toggles on Space key-up, not on key-down
/// (`BS_AUTOCHECKBOX`/`BS_AUTORADIOBUTTON` handle `WM_KEYUP`).
#[test]
fn bt_005_space_toggles_checks_and_radios_on_key_up() {
    let mut h = dialog();
    let (bold, small, medium) = (h.app().bold, h.app().small, h.app().medium);
    h.focus_widget(bold);
    h.key_down(Key::Space, Modifiers::NONE);
    assert!(!h.ui()[bold].is_checked(), "key-down only pushes the box");
    h.key_up(Key::Space, Modifiers::NONE);
    assert!(h.ui()[bold].is_checked());
    h.focus_widget(small);
    h.key_down(Key::Space, Modifiers::NONE);
    assert!(!h.ui()[small].is_checked());
    h.key_up(Key::Space, Modifiers::NONE);
    assert!(h.ui()[small].is_checked());
    assert!(!h.ui()[medium].is_checked());
}

/// BT-006: a three-state check box cycles unchecked → indeterminate → checked → unchecked
/// (`BS_AUTO3STATE`; VCL `TCheckBox.AllowGrayed`).
#[test]
fn bt_006_three_state_checks_cycle_through_grayed() {
    let mut h = dialog();
    let gray = h.app().gray;
    h.focus_widget(gray);
    h.press_key(Key::Space, Modifiers::NONE);
    assert_eq!(h.ui()[gray].check_state(), CheckState::Grayed);
    h.press_key(Key::Space, Modifiers::NONE);
    assert_eq!(h.ui()[gray].check_state(), CheckState::Checked);
    h.press_key(Key::Space, Modifiers::NONE);
    assert_eq!(h.ui()[gray].check_state(), CheckState::Unchecked);
}

// ==== Focus cues =============================================================================

/// FC-001: focus rectangles are hidden until the keyboard is used; a mouse click doesn't
/// bring them back (`WM_UPDATEUISTATE` `UISF_HIDEFOCUS`, Windows 2000 and later).
#[test]
fn fc_001_mouse_clicks_hide_the_focus_rectangles() {
    let mut h = dialog();
    let (bold, apply) = (h.app().bold, h.app().apply);
    assert_eq!(
        h.cues(),
        (false, false),
        "nothing shown when the form opens"
    );
    h.press_key(Key::Tab, Modifiers::NONE);
    assert!(h.cues().1, "Tab shows the focus rectangle");
    h.click_widget(apply);
    assert_eq!(
        h.cues(),
        (false, false),
        "using the mouse hides the focus cues again"
    );
    h.focus_widget(bold);
    assert!(!h.cues().1, "programmatic focus is not a keyboard cue");
}

/// FC-002: Alt shows the mnemonic underlines (`WM_UPDATEUISTATE` with `UISF_HIDEACCEL`
/// cleared).
#[test]
fn fc_002_alt_shows_the_mnemonic_underlines() {
    let mut h = dialog();
    assert!(!h.cues().0);
    h.press_key(Key::Alt, alt());
    assert!(h.cues().0);
}

/// FC-003: using the mouse hides the underlines and focus rectangles again
/// (`WM_UPDATEUISTATE` with `UISF_HIDEACCEL`|`UISF_HIDEFOCUS`).
#[test]
fn fc_003_a_mouse_click_hides_both_cues() {
    let mut h = dialog();
    let apply = h.app().apply;
    h.press_key(Key::Tab, Modifiers::NONE);
    h.press_key(Key::Alt, alt());
    assert_eq!(h.cues(), (true, true));
    h.click_widget(apply);
    assert_eq!(h.cues(), (false, false));
}

// ==== Edits ==================================================================================

/// ED-001: Ctrl+Left and Ctrl+Right move by words (the edit control's word motion).
#[test]
fn ed_001_ctrl_arrows_move_by_words() {
    let mut h = dialog();
    let name = h.app().name;
    h.focus_widget(name);
    h.ui()[name].set_text("alpha beta gamma");
    h.press_key(Key::End, Modifiers::NONE);
    h.press_key(Key::Left, word());
    assert_eq!(h.ui()[name].caret(), 11, "the start of gamma");
    h.press_key(Key::Left, word());
    assert_eq!(h.ui()[name].caret(), 6, "the start of beta");
    h.press_key(Key::Right, word());
    assert_eq!(h.ui()[name].caret(), 11);
}

/// ED-002: Shift with the movement keys extends the selection (`WM_KEYDOWN` with Shift,
/// `EM_SETSEL`).
#[test]
fn ed_002_shift_extends_the_selection() {
    let mut h = dialog();
    let name = h.app().name;
    h.focus_widget(name);
    h.ui()[name].set_text("alpha beta gamma");
    h.press_key(Key::Home, Modifiers::NONE);
    h.press_key(Key::Right, Modifiers::SHIFT);
    h.press_key(Key::Right, Modifiers::SHIFT);
    h.press_key(Key::Right, Modifiers::SHIFT);
    assert_eq!(h.ui()[name].selected_text(), "alp");
    h.press_key(Key::Right, Modifiers::SHIFT);
    h.press_key(Key::Left, Modifiers::SHIFT);
    assert_eq!(h.ui()[name].selected_text(), "alp");
}

/// ED-003: Home and End go to the line's ends; a multiline edit goes to the line's ends,
/// not the document's (`WM_KEYDOWN` `VK_HOME`/`VK_END`).
#[test]
fn ed_003_home_and_end_are_line_ends() {
    let mut h = dialog();
    let (name, notes) = (h.app().name, h.app().notes);
    h.focus_widget(name);
    h.ui()[name].set_text("alpha beta");
    h.press_key(Key::End, Modifiers::NONE);
    assert_eq!(h.ui()[name].caret(), 10);
    h.press_key(Key::Home, Modifiers::NONE);
    assert_eq!(h.ui()[name].caret(), 0);
    h.focus_widget(notes);
    h.press_key(Key::End, Modifiers::NONE);
    assert_eq!(h.ui()[notes].caret(), 3, "the end of the first line");
    h.press_key(Key::Home, Modifiers::NONE);
    assert_eq!(h.ui()[notes].caret(), 0);
}

/// ED-004: a double click selects the word and the spaces after it, and in a memo the word
/// stops at the line break (`WM_LBUTTONDBLCLK`, `EM_GETSEL`).
#[test]
fn ed_004_double_click_selects_a_word() {
    let mut h = dialog();
    let name = h.app().name;
    h.ui()[name].set_text("one two three");
    let rect = h.widget_rect(name).unwrap();
    let x = rect.x + 3 + 30;
    h.double_click(Point::new(x, rect.y + 10));
    assert_eq!(h.ui()[name].selected_text(), "two ");

    let notes = h.app().notes;
    h.ui()[notes].set_text("one\ntwo\nthree");
    let rect = h.widget_rect(notes).unwrap();
    h.double_click(Point::new(rect.x + 15, rect.y + 2 + 13 + 6));
    assert_eq!(h.ui()[notes].selected_text(), "two", "not across the break");
}

/// ED-005: in a multiline edit a triple click selects the whole line; a single-line edit
/// selects all (`WM_LBUTTONDOWN` with the click count).
#[test]
fn ed_005_triple_click_selects_a_memo_line() {
    let mut h = dialog();
    let (name, notes) = (h.app().name, h.app().notes);
    h.ui()[notes].set_text("one\ntwo\nthree");
    let rect = h.widget_rect(notes).unwrap();
    let point = Point::new(rect.x + 15, rect.y + 2 + 13 + 6);
    h.pointer_move(point);
    for _ in 0..3 {
        h.pointer_down();
        h.pointer_up();
    }
    assert_eq!(h.ui()[notes].selected_text(), "two\n");

    // A single-line edit has one line: a triple click selects all of it.
    h.ui()[name].set_text("hello world");
    let rect = h.widget_rect(name).unwrap();
    h.pointer_move(Point::new(rect.x + 20, rect.y + 10));
    for _ in 0..3 {
        h.pointer_down();
        h.pointer_up();
    }
    assert_eq!(h.ui()[name].selected_text(), "hello world");
}

/// ED-006: Ctrl+A selects all in a multiline edit. On Windows XP and Classic a single-line
/// edit ignores it (the shortcut is documented for multiline edits); Vista's EDIT supports
/// it. macOS Command+A selects all everywhere.
#[test]
fn ed_006_ctrl_a_is_ignored_before_vista() {
    let mut h = dialog();
    let (name, notes) = (h.app().name, h.app().notes);
    // A multiline edit always supports Ctrl+A.
    h.focus_widget(notes);
    h.press_key(Key::Char('a'), command());
    assert_eq!(h.ui()[notes].selected_text(), "one\ntwo\nthree");
    if cfg!(target_os = "macos") {
        // The macOS convention wins over the Windows-version rule: Command+A selects all
        // in a single-line edit under every theme.
        h.focus_widget(name);
        h.ui()[name].set_text("hello");
        h.press_key(Key::Home, Modifiers::NONE);
        h.press_key(Key::Char('a'), command());
        assert_eq!(h.ui()[name].selected_text(), "hello");
        return;
    }
    h.focus_widget(name);
    h.ui()[name].set_text("hello");
    h.press_key(Key::Home, Modifiers::NONE);
    h.press_key(Key::Char('a'), ctrl());
    assert_eq!(
        h.ui()[name].selected_text(),
        "",
        "Classic's single-line edit ignores Ctrl+A"
    );
    #[cfg(feature = "theme-xp")]
    {
        h.ui().set_theme(bevel::Theme::xp().expect("the XP theme"));
        h.press_key(Key::Home, Modifiers::NONE);
        h.press_key(Key::Char('a'), ctrl());
        assert_eq!(
            h.ui()[name].selected_text(),
            "",
            "XP's single-line edit ignores Ctrl+A too"
        );
    }
}

/// ED-006 (Vista): Vista's EDIT control added Ctrl+A to single-line edits.
#[test]
#[cfg(feature = "theme-vista")]
fn ed_006_vista_ctrl_a_selects_all_in_a_single_line_edit() {
    let mut h = dialog();
    let name = h.app().name;
    h.ui()
        .set_theme(bevel::Theme::vista().expect("the Vista theme"));
    h.focus_widget(name);
    h.ui()[name].set_text("hello");
    h.press_key(Key::Home, Modifiers::NONE);
    h.press_key(Key::Char('a'), command());
    assert_eq!(h.ui()[name].selected_text(), "hello");
}

/// ED-007: the caret blinks only while its control has the focus (the system caret,
/// `CreateCaret`/`ShowCaret` on `WM_SETFOCUS`/`WM_KILLFOCUS`).
#[test]
fn ed_007_the_caret_blinks_only_when_focused() {
    let mut h = dialog();
    let (name, bold) = (h.app().name, h.app().bold);
    h.set_window_focus(true);
    h.focus_widget(name);
    assert!(h.caret_blinking());
    h.focus_widget(bold);
    assert!(!h.caret_blinking());
    h.focus_widget(name);
    h.set_window_focus(false);
    assert!(!h.caret_blinking(), "an inactive window blinks nothing");
}

/// The enabled state of one item in the open text menu, by caption.
fn menu_flag(h: &Harness<Dialog>, caption: &str) -> bool {
    h.menu_items()
        .into_iter()
        .find(|(c, _)| c == caption)
        .unwrap_or_else(|| panic!("no {caption:?} item in the open menu"))
        .1
}

/// Undo, Cut, Copy, Paste, Delete, Select All, in Win32's order.
fn menu_flags(h: &Harness<Dialog>) -> [bool; 6] {
    [
        menu_flag(h, "&Undo"),
        menu_flag(h, "Cu&t"),
        menu_flag(h, "&Copy"),
        menu_flag(h, "&Paste"),
        menu_flag(h, "&Delete"),
        menu_flag(h, "Select &All"),
    ]
}

/// Right-clicks the middle-left of `rect`, where the text area starts.
fn right_click_widget<W: bevel::Widget<DlgMsg>>(
    h: &mut Harness<Dialog>,
    widget: Handle<W>,
) -> Point {
    let rect = h.widget_rect(widget).expect("shown");
    let point = Point::new(rect.x + 20, rect.y + 10);
    h.right_click(point);
    point
}

/// ED-008: right-clicking an edit control shows the system EDIT menu: Undo, separator, Cut,
/// Copy, Paste, Delete, separator, Select All (`WM_CONTEXTMENU` and the edit control's
/// built-in menu). With nothing selected, nothing to undo and an empty clipboard only Select
/// All is enabled.
#[test]
fn ed_008_edit_context_menu_and_enabled_states() {
    let mut h = dialog();
    let name = h.app().name;
    h.ui()[name].set_text("text");
    h.focus_widget(name);
    h.press_key(Key::Home, Modifiers::NONE);
    let point = right_click_widget(&mut h, name);
    assert!(h.ui().has_popup(), "right-click shows the edit menu");
    assert_eq!(
        h.menu_items()
            .into_iter()
            .map(|(caption, _)| caption)
            .collect::<Vec<_>>(),
        ["&Undo", "Cu&t", "&Copy", "&Paste", "&Delete", "Select &All"]
    );
    assert_eq!(menu_flags(&h), [false, false, false, false, false, true]);

    // The menu opens at the pointer, in the form's client coordinates.
    let popup = h.ui().popup_rect(0).expect("the menu has a rectangle");
    let client = h
        .form_client_rect(h.app().form)
        .expect("the form is open")
        .origin();
    assert_eq!((popup.x, popup.y), (point.x - client.x, point.y - client.y));
}

/// ED-008 (enabled state): Undo is enabled only when there is something to undo.
#[test]
fn ed_008_undo_is_enabled_only_with_history() {
    let mut h = dialog();
    let name = h.app().name;
    h.focus_widget(name);
    h.ui()[name].set_text("one");
    // A user edit creates the single undo step; set_text alone clears it.
    h.press_key(Key::End, Modifiers::NONE);
    h.type_text("!");
    assert!(h.ui()[name].can_undo());
    right_click_widget(&mut h, name);
    assert!(menu_flag(&h, "&Undo"));
}

/// ED-008 (enabled state): Cut, Copy and Delete need a selection; Select All stays enabled
/// until everything is selected. Select All is disabled for an empty control.
#[test]
fn ed_008_selection_enables_cut_copy_and_delete() {
    let mut h = dialog();
    let name = h.app().name;
    h.focus_widget(name);
    h.ui()[name].set_text("hello");
    h.press_key(Key::Home, Modifiers::NONE);
    h.press_key(Key::Right, Modifiers::SHIFT);
    h.press_key(Key::Right, Modifiers::SHIFT);
    right_click_widget(&mut h, name);
    assert_eq!(
        menu_flags(&h),
        [false, true, true, false, true, true],
        "Cut, Copy, Delete and Select All are enabled"
    );
    h.press_key(Key::Escape, Modifiers::NONE);

    h.ui()[name].select_all();
    right_click_widget(&mut h, name);
    assert_eq!(
        menu_flags(&h),
        [false, true, true, false, true, false],
        "everything selected disables Select All"
    );
    h.press_key(Key::Escape, Modifiers::NONE);

    h.ui()[name].set_text("");
    right_click_widget(&mut h, name);
    assert!(
        !menu_flag(&h, "Select &All"),
        "an empty edit enables nothing"
    );
}

/// ED-008 (enabled state): Paste is enabled only when the clipboard has text.
#[test]
fn ed_008_paste_needs_clipboard_text() {
    let mut h = dialog();
    let name = h.app().name;
    h.ui()[name].set_text("text");
    h.focus_widget(name);
    h.press_key(Key::Home, Modifiers::NONE);
    h.set_clipboard("from the clipboard");
    right_click_widget(&mut h, name);
    assert!(menu_flag(&h, "&Paste"));
    h.press_key(Key::Escape, Modifiers::NONE);
    h.set_clipboard("");
    right_click_widget(&mut h, name);
    assert!(!menu_flag(&h, "&Paste"));
}

/// ED-008 (enabled state): a read-only edit keeps Copy but disables Undo, Cut, Paste and
/// Delete, even with a selection and clipboard text.
#[test]
fn ed_008_read_only_disables_editing_items() {
    let mut h = dialog();
    let readonly = h.app().readonly;
    h.focus_widget(readonly);
    h.ui()[readonly].set_text("read only");
    h.press_key(Key::Home, Modifiers::NONE);
    h.press_key(Key::Right, Modifiers::SHIFT);
    h.press_key(Key::Right, Modifiers::SHIFT);
    h.press_key(Key::Right, Modifiers::SHIFT);
    h.press_key(Key::Right, Modifiers::SHIFT);
    h.set_clipboard("clip");
    right_click_widget(&mut h, readonly);
    assert_eq!(
        menu_flags(&h),
        [false, false, true, false, false, true],
        "only Copy and Select All are enabled"
    );
}

/// ED-008: a Memo has the same menu and actions.
#[test]
fn ed_008_memo_has_the_same_menu() {
    let mut h = dialog();
    let notes = h.app().notes;
    h.focus_widget(notes);
    h.press_key(Key::Char('a'), command());
    right_click_widget(&mut h, notes);
    assert_eq!(
        menu_flags(&h),
        [false, true, true, false, true, false],
        "all selected: Cut/Copy/Delete on, Select All off"
    );
}

/// ED-008 (commands): Select All and Undo act on the control and report user changes.
#[test]
fn ed_008_menu_commands_act_on_the_edit() {
    let mut h = dialog();
    let name = h.app().name;
    h.focus_widget(name);
    h.ui()[name].set_text("hello");
    h.press_key(Key::Home, Modifiers::NONE);
    right_click_widget(&mut h, name);
    h.press_key(Key::Char('a'), Modifiers::NONE); // Select &All
    assert_eq!(h.ui()[name].selected_text(), "hello");
    assert!(!h.ui().has_popup());

    h.type_text("x");
    assert_eq!(h.ui()[name].text(), "x");
    h.press_key(Key::End, Modifiers::NONE);
    right_click_widget(&mut h, name);
    h.press_key(Key::Char('u'), Modifiers::NONE); // &Undo
    assert_eq!(h.ui()[name].text(), "hello");
}

/// ED-008 (opening): Shift+F10 and the Apps key open the menu at the caret, not at the
/// pointer or the widget's centre.
#[test]
fn ed_008_keyboard_opens_at_the_caret() {
    let mut h = dialog();
    let name = h.app().name;
    h.focus_widget(name);
    h.ui()[name].set_text("alpha beta gamma");
    h.press_key(Key::Home, Modifiers::NONE);
    h.render();
    h.press_key(Key::F(10), Modifiers::SHIFT);
    assert!(h.ui().has_popup(), "Shift+F10 opens the edit menu");
    let left = h.ui().popup_rect(0).expect("open").x;
    h.press_key(Key::Escape, Modifiers::NONE);

    h.press_key(Key::End, Modifiers::NONE);
    h.render();
    h.press_key(Key::ContextMenu, Modifiers::NONE);
    assert!(h.ui().has_popup(), "the Apps key opens the edit menu");
    let right = h.ui().popup_rect(0).expect("open").x;
    assert!(
        right > left + 20,
        "the menu follows the caret from the start to the end of the text"
    );
}

/// ED-008 (app menus): a menu set on the widget replaces the built-in one.
#[test]
fn ed_008_app_menu_replaces_the_builtin_one() {
    let mut h = dialog();
    let name = h.app().name;
    h.ui().set_widget_context_menu(
        name,
        Some(
            Menu::new()
                .item(MenuItem::new("App &Item").on_click(DlgMsg::Apply))
                .item(MenuItem::new("&Other").on_click(DlgMsg::Ok)),
        ),
    );
    right_click_widget(&mut h, name);
    assert_eq!(
        h.menu_items(),
        [("App &Item".to_owned(), true), ("&Other".to_owned(), true)],
        "the app's items replace Undo/Cut/Copy/Paste/Delete/Select All"
    );
    h.press_key(Key::Down, Modifiers::NONE);
    h.press_key(Key::Enter, Modifiers::NONE);
    assert_eq!(h.app().log, [DlgMsg::Apply]);
}

// ==== Lists, trees and combos ===============================================================

/// LS-001: typing letters searches the list incrementally, building a prefix until a pause
/// (Windows' list box incremental search; the list view's interval is fixed at one
/// second).
#[test]
fn ls_001_type_ahead_builds_a_prefix_and_times_out() {
    let mut h = lists();
    let fruit = h.app().fruit;
    h.focus_widget(fruit);
    h.ui()[fruit].select(None);
    h.type_text("bl");
    assert_eq!(
        h.ui()[fruit].selection(),
        Some(3),
        "the prefix 'bl' picks Blueberry, not Banana"
    );
    std::thread::sleep(std::time::Duration::from_millis(1100));
    h.type_text("c");
    assert_eq!(
        h.ui()[fruit].selection(),
        Some(4),
        "after the timeout 'c' starts a new search from Blueberry"
    );
}

/// LS-002: Home and End select the first and last row (`WM_KEYDOWN` `VK_HOME`/`VK_END`).
#[test]
fn ls_002_home_and_end_select_the_ends() {
    let mut h = lists();
    let fruit = h.app().fruit;
    h.focus_widget(fruit);
    h.press_key(Key::End, Modifiers::NONE);
    assert_eq!(h.ui()[fruit].selection(), Some(11));
    h.press_key(Key::Home, Modifiers::NONE);
    assert_eq!(h.ui()[fruit].selection(), Some(0));
}

/// LS-003: PageDown goes to the bottom of the page first, then down a page; PageUp is the
/// mirror (`WM_KEYDOWN` `VK_NEXT`/`VK_PRIOR`).
#[test]
fn ls_003_page_keys_go_to_the_page_edge_then_a_page() {
    let mut h = lists();
    let fruit = h.app().fruit;
    h.focus_widget(fruit);
    h.press_key(Key::PageDown, Modifiers::NONE);
    assert_eq!(h.ui()[fruit].selection(), Some(7), "the bottom of the page");
    h.press_key(Key::PageDown, Modifiers::NONE);
    assert_eq!(
        h.ui()[fruit].selection(),
        Some(11),
        "a page further, clamped"
    );
    h.press_key(Key::PageUp, Modifiers::NONE);
    assert_eq!(
        h.ui()[fruit].selection(),
        Some(4),
        "back to the top of the scrolled page"
    );
    h.press_key(Key::PageUp, Modifiers::NONE);
    assert_eq!(h.ui()[fruit].selection(), Some(0), "and then to the top");
}

/// LS-004: in a multi-select list Ctrl+arrow moves the caret without changing the selection
/// (`LBS_EXTENDEDSEL`).
#[test]
fn ls_004_ctrl_arrows_move_the_caret_alone() {
    let mut h = lists();
    let multi = h.app().multi;
    h.focus_widget(multi);
    h.press_key(Key::Down, Modifiers::NONE);
    assert_eq!(h.ui()[multi].selected_rows(), [0]);
    h.press_key(Key::Down, ctrl());
    h.press_key(Key::Down, ctrl());
    assert_eq!(
        h.ui()[multi].selected_rows(),
        [0],
        "Ctrl+Down moves the focus rectangle only"
    );
}

/// LS-005: Ctrl+Space toggles the caret row in a multi-select list (`LBS_EXTENDEDSEL`).
#[test]
fn ls_005_ctrl_space_toggles_the_caret_row() {
    let mut h = lists();
    let multi = h.app().multi;
    h.focus_widget(multi);
    h.press_key(Key::Down, Modifiers::NONE);
    h.press_key(Key::Down, ctrl());
    h.press_key(Key::Down, ctrl());
    h.press_key(Key::Space, ctrl());
    assert_eq!(h.ui()[multi].selected_rows(), [0, 2]);
    h.press_key(Key::Space, ctrl());
    assert_eq!(h.ui()[multi].selected_rows(), [0]);
}

/// LS-006: a tree view expands with Right or '+', collapses with Left or '-', moves to the
/// parent with Left, and expands all with '*' (`TVM_EXPAND`, `TVS_HASBUTTONS`).
#[test]
fn ls_006_tree_keys_expand_collapse_and_expand_all() {
    let mut h = lists();
    let (tree, apple, banana, cherry) =
        (h.app().tree, h.app().apple, h.app().banana, h.app().cherry);
    h.focus_widget(tree);
    h.press_key(Key::End, Modifiers::NONE);
    assert_eq!(h.ui()[tree].selection(), Some(banana), "the last root");
    h.press_key(Key::Right, Modifiers::NONE);
    assert!(h.ui()[tree].is_expanded(banana));
    h.press_key(Key::Down, Modifiers::NONE);
    assert_eq!(h.ui()[tree].selection(), Some(cherry), "the first child");
    h.press_key(Key::Left, Modifiers::NONE);
    assert_eq!(
        h.ui()[tree].selection(),
        Some(banana),
        "Left goes to the parent"
    );
    h.press_key(Key::Left, Modifiers::NONE);
    assert!(!h.ui()[tree].is_expanded(banana), "Left collapses it");
    h.focus_widget(tree);
    h.press_key(Key::Home, Modifiers::NONE);
    h.press_key(Key::Char('*'), Modifiers::NONE);
    assert!(
        h.ui()[tree].is_expanded(apple),
        "'*' expands all from Apple"
    );
    h.press_key(Key::Char('-'), Modifiers::NONE);
    assert!(!h.ui()[tree].is_expanded(apple), "'-' collapses it");
}

/// LS-007: a tree view's type-ahead builds a prefix from the visible labels
/// (`TVM_...` keyboard search; VCL `TTreeView`).
#[test]
fn ls_007_tree_type_ahead_builds_a_prefix() {
    let mut h = lists();
    let (tree, apricot) = (h.app().tree, h.app().apricot);
    h.focus_widget(tree);
    h.type_text("apr");
    assert_eq!(
        h.ui()[tree].selection(),
        Some(apricot),
        "'apr' picks Apricot over Apple"
    );
}

/// LS-008: F4 and Alt+Down open a combo box's list, and F4 closes it
/// (`WM_KEYDOWN` `VK_F4`, `WM_SYSKEYDOWN` Alt+Down).
#[test]
fn ls_008_f4_and_alt_down_open_the_combo_list() {
    let mut h = lists();
    let size = h.app().size;
    h.focus_widget(size);
    h.press_key(Key::F(4), Modifiers::NONE);
    assert!(h.ui().has_popup());
    h.press_key(Key::F(4), Modifiers::NONE);
    assert!(!h.ui().has_popup());
    h.press_key(Key::Down, alt());
    assert!(h.ui().has_popup());
}

/// LS-009: Esc closes a combo box's list without changing the selection or the text
/// (`WM_KEYDOWN` `VK_ESCAPE` in the dropped list).
#[test]
fn ls_009_escape_closes_the_combo_without_change() {
    let mut h = lists();
    let (size, name) = (h.app().size, h.app().name);
    h.focus_widget(size);
    h.press_key(Key::F(4), Modifiers::NONE);
    h.press_key(Key::Down, Modifiers::NONE);
    h.press_key(Key::Escape, Modifiers::NONE);
    assert!(!h.ui().has_popup());
    assert_eq!(
        h.ui()[size].selection(),
        Some(2),
        "the selection is put back"
    );
    h.focus_widget(name);
    h.ui()[name].set_text("Arial");
    h.press_key(Key::F(4), Modifiers::NONE);
    h.type_text("x");
    assert_eq!(h.ui()[name].text(), "Arialx");
    h.press_key(Key::Escape, Modifiers::NONE);
    assert_eq!(h.ui()[name].text(), "Arial", "the typed text is put back");
}

/// LS-010: with the list closed the arrow keys move the selection and report it
/// (`WM_KEYDOWN` `VK_UP`/`VK_DOWN` on a combo box).
#[test]
fn ls_010_closed_combo_arrows_change_the_selection() {
    let mut h = lists();
    let size = h.app().size;
    h.focus_widget(size);
    h.press_key(Key::Down, Modifiers::NONE);
    assert_eq!(h.ui()[size].selection(), Some(3));
    assert_eq!(h.app().log, [ListMsg::Size(Some(3))]);
    h.press_key(Key::Up, Modifiers::NONE);
    assert_eq!(h.ui()[size].selection(), Some(2));
}

// ==== Menus =================================================================================

/// MN-001: Alt or F10 highlights the menu bar and Down opens it (`WM_SYSKEYDOWN` `VK_MENU`,
/// `VK_F10`; `WM_MENUCHAR`/the menu loop).
#[test]
fn mn_001_alt_or_f10_enters_the_menu_bar() {
    let mut h = menus();
    h.press_key(Key::F(10), Modifiers::NONE);
    h.press_key(Key::Down, Modifiers::NONE);
    assert!(h.ui().has_popup(), "F10 then Down opens File");
    h.press_key(Key::Escape, Modifiers::NONE);
    h.press_key(Key::Escape, Modifiers::NONE);
    h.press_key(Key::Alt, Modifiers::NONE);
    h.press_key(Key::Down, Modifiers::NONE);
    assert!(h.ui().has_popup(), "Alt then Down opens File");
}

/// MN-002: Alt pressed and released alone toggles the menu bar's highlight
/// (`WM_SYSKEYUP` `VK_MENU` in the menu loop).
#[test]
fn mn_002_alt_alone_toggles_the_menu_bar() {
    let mut h = menus();
    h.press_key(Key::Alt, Modifiers::NONE);
    h.press_key(Key::Alt, Modifiers::NONE);
    h.press_key(Key::Down, Modifiers::NONE);
    assert!(!h.ui().has_popup(), "the second Alt left the menu bar");
}

/// MN-003: the arrows wrap around within a menu and along the menu bar (`WM_KEYDOWN` in the
/// menu loop).
#[test]
fn mn_003_menu_arrows_wrap() {
    let mut h = menus();
    h.press_key(Key::F(10), Modifiers::NONE);
    h.press_key(Key::Left, Modifiers::NONE);
    h.press_key(Key::Down, Modifiers::NONE);
    h.press_key(Key::Enter, Modifiers::NONE);
    assert_eq!(h.app().log, [MenuMsg::About], "Left wraps to Help");
    h.press_key(Key::F(10), Modifiers::NONE);
    h.press_key(Key::Down, Modifiers::NONE);
    h.press_key(Key::Up, Modifiers::NONE);
    h.press_key(Key::Enter, Modifiers::NONE);
    assert_eq!(h.app().log.last(), Some(&MenuMsg::Exit), "Up wraps to Exit");
}

/// MN-004: Esc closes one level at a time: a submenu, then the menu, then the bar highlight
/// (`WM_KEYDOWN` `VK_ESCAPE` in the menu loop).
#[test]
fn mn_004_escape_closes_one_level() {
    let mut h = menus();
    h.press_key(Key::F(10), Modifiers::NONE);
    h.press_key(Key::Down, Modifiers::NONE);
    assert_eq!(h.ui().popup_count(), 1, "File is open");
    h.press_key(Key::Char('r'), Modifiers::NONE);
    assert_eq!(h.ui().popup_count(), 2, "Recent Files is open");
    h.press_key(Key::Escape, Modifiers::NONE);
    assert_eq!(h.ui().popup_count(), 1, "Esc closes the submenu");
    h.press_key(Key::Escape, Modifiers::NONE);
    assert_eq!(h.ui().popup_count(), 0, "Esc closes File");
    h.press_key(Key::Escape, Modifiers::NONE);
    h.press_key(Key::Down, Modifiers::NONE);
    assert_eq!(h.ui().popup_count(), 0, "Esc leaves the menu bar");
}

/// MN-005: an item's underlined letter runs it, and a bar item's letter opens its menu
/// (`WM_MENUCHAR`, the menu loop's mnemonic handling).
#[test]
fn mn_005_menu_mnemonics_choose_items() {
    let mut h = menus();
    if cfg!(target_os = "macos") {
        // Option+letter types in the focused edit instead of opening a bar menu.
        h.press_key(Key::Char('f'), alt());
        assert!(!h.ui().has_popup(), "Option+F does not open File on macOS");
    }
    open_menu(&mut h, 'f');
    assert!(h.ui().has_popup(), "File opens");
    h.press_key(Key::Char('o'), Modifiers::NONE);
    assert_eq!(h.app().log, [MenuMsg::Open]);
}

/// MN-006: pressing on a menu bar item, dragging down into its menu and releasing on an
/// item runs it (the menu loop's mouse capture, as `TrackPopupMenu`).
#[test]
fn mn_006_press_drag_and_release_on_an_item() {
    let mut h = menus();
    h.pointer_move(FILE);
    h.pointer_down();
    h.pointer_move(Point::new(40, BAR_Y + 19 + 3 + 8));
    h.pointer_up();
    assert_eq!(h.app().log, [MenuMsg::New]);
}

/// MN-007: a click outside an open menu closes it without running anything
/// (`WM_LBUTTONDOWN` outside the tracked popup).
#[test]
fn mn_007_clicking_outside_closes_without_activating() {
    let mut h = menus();
    h.click(FILE);
    assert!(h.ui().has_popup());
    h.click(Point::new(250, 200));
    assert!(!h.ui().has_popup());
    assert!(h.app().log.is_empty());
}

/// MN-008: duplicate mnemonics in a dialog cycle the focus without activating anything
/// (`WM_SYSKEYDOWN`/`WM_SYSCHAR`; VCL's accelerator search).
#[test]
fn mn_008_duplicate_dialog_mnemonics_cycle_without_activating() {
    let mut h = duplicates();
    let (first, second) = (h.app().first, h.app().second);
    h.focus_widget(first);
    h.press_key(Key::Char('s'), alt());
    assert!(h.has_focus(second), "Alt+S moves to the other Same button");
    assert!(h.app().log.is_empty(), "it does not click either");
    h.press_key(Key::Char('s'), alt());
    assert!(h.has_focus(first), "the next press wraps back");
    assert!(h.app().log.is_empty());
    // A unique mnemonic still activates its control.
    h.press_key(Key::Char('o'), alt());
    assert_eq!(h.app().log, [DupMsg::Only]);
}

/// MN-009: duplicate mnemonics on the menu bar cycle the highlight without opening a menu;
/// Enter opens the highlighted one (`WM_MENUCHAR`, the menu loop).
#[test]
fn mn_009_duplicate_bar_mnemonics_cycle_without_opening() {
    let mut h = duplicates();
    h.press_key(Key::Char('f'), alt());
    assert_eq!(h.menu_bar_highlight(), Some(0), "File is highlighted");
    assert!(!h.ui().has_popup(), "the first press only highlights");
    h.press_key(Key::Char('f'), alt());
    assert_eq!(h.menu_bar_highlight(), Some(1), "Format is next");
    assert!(!h.ui().has_popup());
    // Enter opens Format; its first item is the Format command, not File's.
    h.press_key(Key::Enter, Modifiers::NONE);
    h.press_key(Key::Down, Modifiers::NONE);
    h.press_key(Key::Enter, Modifiers::NONE);
    assert_eq!(h.app().log, [DupMsg::FormatItem]);
}

/// MN-010: a disabled menu item can be highlighted by the arrows but does not activate.
#[test]
fn mn_010_disabled_items_highlight_but_do_not_activate() {
    let mut h = menus();
    open_menu(&mut h, 'v');
    assert!(h.ui().has_popup(), "View opens");
    assert_eq!(
        h.menu_items().first(),
        Some(&("&Unavailable".to_owned(), false)),
        "the first item is the disabled one"
    );
    h.press_key(Key::Enter, Modifiers::NONE);
    assert!(
        h.ui().has_popup(),
        "Enter on a disabled item keeps the menu open"
    );
    assert!(h.app().log.is_empty());
    h.press_key(Key::Down, Modifiers::NONE);
    h.press_key(Key::Enter, Modifiers::NONE);
    assert_eq!(h.app().log, [MenuMsg::Status]);
}

/// MN-011: Left/Right in an open menu moves to the previous/next menu bar item, wrapping at
/// the ends (`WM_KEYDOWN` in the menu loop).
#[test]
fn mn_011_left_and_right_move_between_bar_menus() {
    let mut h = menus();
    open_menu(&mut h, 'f');
    assert!(h.ui().has_popup(), "File is open");
    h.press_key(Key::Right, Modifiers::NONE);
    h.press_key(Key::Char('s'), Modifiers::NONE);
    assert_eq!(h.app().log, [MenuMsg::Status], "Right moved to View");

    open_menu(&mut h, 'f');
    h.press_key(Key::Left, Modifiers::NONE);
    h.press_key(Key::Char('a'), Modifiers::NONE);
    assert_eq!(
        h.app().log.last(),
        Some(&MenuMsg::About),
        "Left wrapped from File to Help"
    );
}

/// MN-012: Right on a submenu item in an open menu opens the submenu.
#[test]
fn mn_012_right_opens_a_submenu_item() {
    let mut h = menus();
    open_menu(&mut h, 'f');
    h.press_key(Key::Down, Modifiers::NONE); // Open
    h.press_key(Key::Down, Modifiers::NONE); // Recent Files
    assert_eq!(h.ui().popup_count(), 1);
    h.press_key(Key::Right, Modifiers::NONE);
    assert_eq!(h.ui().popup_count(), 2, "Right opens Recent Files");
}

/// MN-013: hovering a submenu item opens its submenu after the system menu-show delay
/// (`SPI_GETMENUSHOWDELAY`, 400 ms).
#[test]
fn mn_013_submenu_opens_after_the_menu_show_delay() {
    let mut h = menus();
    h.click(FILE);
    assert_eq!(h.ui().popup_count(), 1);
    let recent = menu_point(&mut h, 0, 2);
    h.pointer_move(recent);
    h.run_timers_after(std::time::Duration::from_millis(350));
    assert_eq!(h.ui().popup_count(), 1, "still inside the delay");
    h.run_timers_after(std::time::Duration::from_millis(450));
    assert_eq!(h.ui().popup_count(), 2, "the submenu opened after 400 ms");
}

/// MN-014: a submenu stays open while the pointer moves diagonally toward it, even though
/// it leaves the parent menu for a moment.
#[test]
fn mn_014_diagonal_move_keeps_the_submenu_open() {
    let mut h = menus();
    h.click(FILE);
    let recent = menu_point(&mut h, 0, 2);
    h.pointer_move(recent);
    h.run_timers();
    assert_eq!(h.ui().popup_count(), 2);
    let submenu = menu_point(&mut h, 1, 0);
    h.pointer_move(Point::new(350, 250));
    h.run_timers_after(std::time::Duration::from_millis(200));
    h.pointer_move(submenu);
    h.run_timers_after(std::time::Duration::from_secs(1));
    assert_eq!(
        h.ui().popup_count(),
        2,
        "the submenu survives the diagonal move"
    );
}

// ==== Mouse =================================================================================

/// MO-001: a widget keeps the pointer during a drag, so a scroll bar's thumb and a track
/// bar's slider follow it outside their bounds (`SetCapture` in `WM_LBUTTONDOWN`).
#[test]
fn mo_001_drags_keep_the_mouse_captured() {
    let mut h = mouse_app();
    let (bar, track) = (h.app().bar, h.app().track);
    let rect = h.widget_rect(bar).unwrap();
    let grab = Point::new(rect.x + 85, rect.y + 8);
    h.pointer_move(grab);
    h.pointer_down();
    h.pointer_move(Point::new(rect.x + 125, rect.y - 50));
    h.pointer_up();
    assert!(
        h.ui()[bar].get_position() > 40,
        "the thumb follows the pointer above the bar"
    );

    let rect = h.widget_rect(track).unwrap();
    let grab = Point::new(rect.x + rect.width / 2, rect.y + rect.height / 2);
    h.pointer_move(grab);
    h.pointer_down();
    h.pointer_move(Point::new(
        rect.x + rect.width / 2 + 40,
        rect.y + rect.height + 50,
    ));
    h.pointer_up();
    assert!(
        h.ui()[track].get_position() > 5,
        "the slider follows the pointer below the track bar"
    );
}

/// MO-002: a held scroll-bar arrow repeats after 200 ms at 50 ms intervals (`WM_TIMER` in
/// the scroll bar; Wine's `SCROLL_...` timings).
#[test]
fn mo_002_scroll_arrow_auto_repeat_timing() {
    let mut h = mouse_app();
    let repeat = h.app().repeat;
    let rect = h.widget_rect(repeat).unwrap();
    let more = Point::new(rect.right() - 8, rect.y + 8);
    h.pointer_move(more);
    h.pointer_down();
    assert_eq!(h.ui()[repeat].get_position(), 41, "the first click steps");
    h.run_timers_after(std::time::Duration::from_millis(150));
    assert_eq!(h.ui()[repeat].get_position(), 41, "still inside the delay");
    h.run_timers_after(std::time::Duration::from_millis(250));
    assert_eq!(h.ui()[repeat].get_position(), 42, "the first repeat");
    h.run_timers_after(std::time::Duration::from_millis(60));
    assert_eq!(h.ui()[repeat].get_position(), 43, "the next repeat");
    h.pointer_up();
}

/// MO-003: one wheel notch scrolls three lines, `SPI_GETWHEELSCROLLLINES`'s default
/// (`WM_MOUSEWHEEL`).
#[test]
fn mo_003_the_wheel_scrolls_three_lines() {
    let mut h = mouse_app();
    let list = h.app().list;
    let rect = h.widget_rect(list).unwrap();
    h.wheel(Point::new(rect.x + 30, rect.y + 30), -1);
    assert_eq!(h.ui()[list].top_row(), 3);
}

/// MO-004: a second press within 500 ms (`GetDoubleClickTime`) and 4 px
/// (`SM_CXDOUBLECLK`/`SM_CYDOUBLECLK`) of the first is a double click.
#[test]
fn mo_004_double_click_time_and_distance() {
    let mut h = mouse_app();
    let list = h.app().list;
    let rect = h.widget_rect(list).unwrap();
    let point = Point::new(rect.x + 20, rect.y + 2 + 13 + 6);

    // The same spot twice: a double click.
    h.pointer_move(point);
    h.pointer_down();
    h.pointer_up();
    h.pointer_down();
    h.pointer_up();
    assert!(h.app().log.contains(&MouseMsg::Double(1)));

    // Two pixels away, inside the 4 px rectangle: still a double click.
    h.click(Point::new(rect.right() + 60, rect.bottom() + 20));
    let before = h
        .app()
        .log
        .iter()
        .filter(|m| matches!(m, MouseMsg::Double(_)))
        .count();
    h.pointer_move(point);
    h.pointer_down();
    h.pointer_up();
    h.pointer_move(Point::new(point.x + 2, point.y));
    h.pointer_down();
    h.pointer_up();
    let after = h
        .app()
        .log
        .iter()
        .filter(|m| matches!(m, MouseMsg::Double(_)))
        .count();
    assert_eq!(
        after,
        before + 1,
        "2 px is inside the double-click rectangle"
    );

    // Three pixels away: not a double click.
    h.click(Point::new(rect.right() + 60, rect.bottom() + 20));
    let before = after;
    h.pointer_move(point);
    h.pointer_down();
    h.pointer_up();
    h.pointer_move(Point::new(point.x + 3, point.y));
    h.pointer_down();
    h.pointer_up();
    let after = h
        .app()
        .log
        .iter()
        .filter(|m| matches!(m, MouseMsg::Double(_)))
        .count();
    assert_eq!(after, before, "3 px is outside the double-click rectangle");

    // More than half a second apart: not a double click.
    h.click(Point::new(rect.right() + 60, rect.bottom() + 20));
    let before = after;
    h.pointer_move(point);
    h.pointer_down();
    h.pointer_up();
    std::thread::sleep(std::time::Duration::from_millis(600));
    h.pointer_down();
    h.pointer_up();
    let after = h
        .app()
        .log
        .iter()
        .filter(|m| matches!(m, MouseMsg::Double(_)))
        .count();
    assert_eq!(after, before, "600 ms is too late");
}

/// `Harness::double_click` scripts the click count, so a slow app between the two
/// presses still receives a double click; only two real presses use the clock.
#[test]
fn harness_double_click_does_not_depend_on_elapsed_time() {
    let mut h = Harness::<SlowClickApp>::new(320, 260).expect("a GPU adapter");
    let list = h.app().list;
    let rect = h.widget_rect(list).expect("list visible");
    let point = Point::new(rect.x + 20, rect.y + 2 + 13 + 6);
    h.double_click(point);
    assert!(
        h.app()
            .log
            .iter()
            .any(|message| matches!(message, SlowClickMsg::Double(_))),
        "slow update between clicks still produces a double click: {:?}",
        h.app().log
    );
}

// ==== Keyboard focus gaps ====================================================================

#[derive(Debug, Clone, PartialEq)]
enum EscNavMsg {
    Clear,
    FormKey,
    Cancel,
}

struct EscNav {
    filter: Handle<Edit<EscNavMsg>>,
    plain: Handle<Edit<EscNavMsg>>,
    log: Vec<EscNavMsg>,
}

impl Application for EscNav {
    type Message = EscNavMsg;

    fn init(ui: &mut Ui<EscNavMsg>) -> Self {
        ui.set_font(bevel::Font::from_bytes(FONT).expect("valid font"));
        let mut form = ui
            .form()
            .caption("Esc navigation")
            .position(10, 10)
            .size(300, 150)
            .on_key(|event| {
                (event.pressed && event.key == Key::Escape).then_some(EscNavMsg::FormKey)
            });
        let filter = form.add(
            Edit::new("filter")
                .on_escape(EscNavMsg::Clear)
                .bounds(8, 8, 160, 21),
        );
        let plain = form.add(Edit::new("plain").bounds(8, 36, 160, 21));
        form.add(
            Button::new("Cancel")
                .cancel(true)
                .bounds(8, 80, 75, 25)
                .on_click(EscNavMsg::Cancel),
        );
        Self {
            filter,
            plain,
            log: Vec::new(),
        }
    }

    fn update(&mut self, message: EscNavMsg, _ui: &mut Ui<EscNavMsg>) {
        self.log.push(message);
    }
}

/// KB-013: Esc reaches the focused widget first, then the form's on_key handler, and only
/// then the dialog's cancel button (`WM_KEYDOWN` `VK_ESCAPE` before `IsDialogMessage`'s
/// `IDCANCEL`).
#[test]
fn kb_013_escape_reaches_widget_and_form_before_cancel() {
    let mut h = Harness::<EscNav>::new(320, 190).expect("a GPU adapter");
    let (filter, plain) = (h.app().filter, h.app().plain);
    h.focus_widget(filter);
    h.press_key(Key::Escape, Modifiers::NONE);
    assert_eq!(h.app().log, [EscNavMsg::Clear]);
    h.focus_widget(plain);
    h.press_key(Key::Escape, Modifiers::NONE);
    assert_eq!(
        h.app().log,
        [EscNavMsg::Clear, EscNavMsg::FormKey],
        "the form handler ran before the cancel button"
    );
    assert!(!h.app().log.contains(&EscNavMsg::Cancel));
}

#[derive(Debug, Clone, PartialEq)]
enum AccelBehaviorMsg {
    Undo,
    Copy,
}

struct AccelBehavior {
    form: FormId,
    edit: Handle<Edit<AccelBehaviorMsg>>,
    log: Vec<AccelBehaviorMsg>,
}

impl Application for AccelBehavior {
    type Message = AccelBehaviorMsg;

    fn init(ui: &mut Ui<AccelBehaviorMsg>) -> Self {
        ui.set_font(bevel::Font::from_bytes(FONT).expect("valid font"));
        let menu = Menu::new().submenu(
            "&Edit",
            Menu::new()
                .item(
                    MenuItem::new("&Undo")
                        .shortcut(Shortcut::command('z'))
                        .on_click(AccelBehaviorMsg::Undo),
                )
                .item(
                    MenuItem::new("&Copy")
                        .shortcut(Shortcut::command('c'))
                        .on_click(AccelBehaviorMsg::Copy),
                ),
        );
        let mut form = ui
            .form()
            .caption("Accelerators")
            .position(10, 10)
            .size(300, 160)
            .menu(menu);
        let edit = form.add(Edit::new("abc").bounds(8, 8, 160, 21));
        Self {
            form: form.id(),
            edit,
            log: Vec::new(),
        }
    }

    fn update(&mut self, message: AccelBehaviorMsg, _ui: &mut Ui<AccelBehaviorMsg>) {
        self.log.push(message);
    }
}

/// MN-015: menu shortcuts normally run after a focused text control's editing keys; a form
/// can opt into `TranslateAccelerator`-style priority with `accelerators_first`, while
/// clipboard keys and plain typing stay local.
#[test]
fn mn_015_accelerators_first_routes_undo_but_keeps_clipboard_local() {
    let mut h = Harness::<AccelBehavior>::new(320, 200).expect("a GPU adapter");
    let (form, edit) = (h.app().form, h.app().edit);
    h.focus_widget(edit);
    h.press_key(Key::End, Modifiers::NONE);
    h.type_text("d");
    h.press_key(Key::Char('z'), command());
    assert_eq!(h.ui()[edit].text(), "abc", "default: the edit's undo ran");
    assert!(h.app().log.is_empty());
    h.ui()[edit].select(0, 3);
    h.press_key(Key::Char('c'), command());
    assert_eq!(h.clipboard(), "abc");
    assert!(h.app().log.is_empty());

    h.ui().set_accelerators_first(form, true);
    assert!(h.ui().accelerators_first(form));
    h.ui()[edit].set_text("abc");
    h.focus_widget(edit);
    h.press_key(Key::End, Modifiers::NONE);
    h.type_text("d");
    h.press_key(Key::Char('z'), command());
    assert_eq!(h.app().log, [AccelBehaviorMsg::Undo]);
    assert_eq!(h.ui()[edit].text(), "abcd", "the menu undo ran instead");
    h.ui()[edit].select(0, 4);
    h.set_clipboard("");
    h.press_key(Key::Char('c'), command());
    assert_eq!(h.clipboard(), "abcd", "copy stays with the edit");
    assert_eq!(h.app().log, [AccelBehaviorMsg::Undo]);
}

#[derive(Debug, Clone, PartialEq)]
enum FirstKeyMsg {
    First,
    Button,
}

struct FirstKeyApp {
    button: Handle<Button<FirstKeyMsg>>,
    log: Vec<FirstKeyMsg>,
}

impl Application for FirstKeyApp {
    type Message = FirstKeyMsg;

    fn init(ui: &mut Ui<FirstKeyMsg>) -> Self {
        ui.set_font(bevel::Font::from_bytes(FONT).expect("valid font"));
        let mut form = ui
            .form()
            .position(0, 0)
            .size(260, 160)
            .on_key_first(|event| {
                (event.pressed && event.key == Key::Enter && event.modifiers == Modifiers::CTRL)
                    .then_some(FirstKeyMsg::First)
            });
        let button = form.add(
            Button::new("&Go")
                .bounds(10, 10, 75, 23)
                .on_click(FirstKeyMsg::Button),
        );
        FirstKeyApp {
            button,
            log: Vec::new(),
        }
    }

    fn update(&mut self, message: FirstKeyMsg, _ui: &mut Ui<FirstKeyMsg>) {
        self.log.push(message);
    }
}

#[test]
fn form_on_key_first_runs_before_the_focused_control() {
    let mut h = Harness::<FirstKeyApp>::new(280, 180).expect("a GPU adapter");
    let button = h.app().button;
    h.focus_widget(button);
    h.click_widget(button);
    assert_eq!(h.app().log.last(), Some(&FirstKeyMsg::Button));
    h.press_key(Key::Enter, Modifiers::CTRL);
    assert_eq!(
        h.app().log.last(),
        Some(&FirstKeyMsg::First),
        "the pre-widget handler handles Ctrl+Enter before the focused button"
    );
}
