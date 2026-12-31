//! VS.NET 2002's form-layout tools for the workbench designer: the Format menu, the flat
//! Layout toolbar, its align/size/spacing commands, the Tab Order view's model side and Lock
//! Controls.
//!
//! The primary selection (the last control clicked) is the reference, as in VS: Align and
//! Make Same Size copy its edge, center or size to the other selected controls. Spacing
//! commands order the controls by position and keep the first one still. Order moves the
//! selection to the end (front) or just behind the form (back) of the paint list. Every
//! command works on the app's [`Component`] model and leaves [`apply`] to report whether
//! anything changed, so the caller can push a single undo snapshot only for real edits.
//!
//! Measurements (archived VS.NET 2002 captures used as guidance only): the Layout toolbar is
//! a flat 16×16-image bar whose nine groups are single buttons, triplets, triplets, a
//! triplet, a single button, four-button spacing groups, a pair and a pair. A command that
//! needs several controls is disabled until the selection has them; a locked control is not
//! moved or resized by a layout command.

use bevel::{ImageList, Menu, MenuItem, ToolBar, ToolButton};

use crate::{Component, Kind, Msg, glyphs::icon};

/// One Format-menu or Layout-toolbar command.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Command {
    AlignToGrid,
    AlignLefts,
    AlignCenters,
    AlignRights,
    AlignTops,
    AlignMiddles,
    AlignBottoms,
    SameWidth,
    SameHeight,
    SameSize,
    SizeToGrid,
    SpaceHorizontalEqual,
    SpaceHorizontalIncrease,
    SpaceHorizontalDecrease,
    SpaceHorizontalRemove,
    SpaceVerticalEqual,
    SpaceVerticalIncrease,
    SpaceVerticalDecrease,
    SpaceVerticalRemove,
    CenterHorizontally,
    CenterVertically,
    BringToFront,
    SendToBack,
    LockControls,
}

/// The toolbar's groups, in VS.NET 2002's order. `None` is a separator.
pub const BAR: [Option<Command>; 31] = [
    Some(Command::AlignToGrid),
    None,
    Some(Command::AlignLefts),
    Some(Command::AlignCenters),
    Some(Command::AlignRights),
    None,
    Some(Command::AlignTops),
    Some(Command::AlignMiddles),
    Some(Command::AlignBottoms),
    None,
    Some(Command::SameWidth),
    Some(Command::SameHeight),
    Some(Command::SameSize),
    None,
    Some(Command::SizeToGrid),
    None,
    Some(Command::SpaceHorizontalEqual),
    Some(Command::SpaceHorizontalIncrease),
    Some(Command::SpaceHorizontalDecrease),
    Some(Command::SpaceHorizontalRemove),
    None,
    Some(Command::SpaceVerticalEqual),
    Some(Command::SpaceVerticalIncrease),
    Some(Command::SpaceVerticalDecrease),
    Some(Command::SpaceVerticalRemove),
    None,
    Some(Command::CenterHorizontally),
    Some(Command::CenterVertically),
    None,
    Some(Command::BringToFront),
    Some(Command::SendToBack),
];

/// The six Format submenus, in menu order; the Align submenu has a separator before "Align
/// to Grid".
pub const ALIGN: [Command; 7] = [
    Command::AlignLefts,
    Command::AlignCenters,
    Command::AlignRights,
    Command::AlignTops,
    Command::AlignMiddles,
    Command::AlignBottoms,
    Command::AlignToGrid,
];
pub const SAME: [Command; 4] = [
    Command::SameWidth,
    Command::SameHeight,
    Command::SameSize,
    Command::SizeToGrid,
];
pub const H_SPACE: [Command; 4] = [
    Command::SpaceHorizontalEqual,
    Command::SpaceHorizontalIncrease,
    Command::SpaceHorizontalDecrease,
    Command::SpaceHorizontalRemove,
];
pub const V_SPACE: [Command; 4] = [
    Command::SpaceVerticalEqual,
    Command::SpaceVerticalIncrease,
    Command::SpaceVerticalDecrease,
    Command::SpaceVerticalRemove,
];
pub const CENTER: [Command; 2] = [Command::CenterHorizontally, Command::CenterVertically];
pub const ORDER: [Command; 2] = [Command::BringToFront, Command::SendToBack];

impl Command {
    /// The menu and toolbar caption.
    pub fn label(self) -> &'static str {
        match self {
            Command::AlignToGrid => "Align to Grid",
            Command::AlignLefts => "Align Lefts",
            Command::AlignCenters => "Align Centers",
            Command::AlignRights => "Align Rights",
            Command::AlignTops => "Align Tops",
            Command::AlignMiddles => "Align Middles",
            Command::AlignBottoms => "Align Bottoms",
            Command::SameWidth => "Make Same Width",
            Command::SameHeight => "Make Same Height",
            Command::SameSize => "Make Same Size",
            Command::SizeToGrid => "Size to Grid",
            Command::SpaceHorizontalEqual => "Make Horizontal Spacing Equal",
            Command::SpaceHorizontalIncrease => "Increase Horizontal Spacing",
            Command::SpaceHorizontalDecrease => "Decrease Horizontal Spacing",
            Command::SpaceHorizontalRemove => "Remove Horizontal Spacing",
            Command::SpaceVerticalEqual => "Make Vertical Spacing Equal",
            Command::SpaceVerticalIncrease => "Increase Vertical Spacing",
            Command::SpaceVerticalDecrease => "Decrease Vertical Spacing",
            Command::SpaceVerticalRemove => "Remove Vertical Spacing",
            Command::CenterHorizontally => "Center Horizontally in Form",
            Command::CenterVertically => "Center Vertically in Form",
            Command::BringToFront => "Bring to Front",
            Command::SendToBack => "Send to Back",
            Command::LockControls => "Lock Controls",
        }
    }

    /// The caption in the Format menu (accelerators included).
    fn menu_label(self) -> &'static str {
        match self {
            Command::AlignToGrid => "Align to &Grid",
            Command::AlignLefts => "&Lefts",
            Command::AlignCenters => "&Centers",
            Command::AlignRights => "&Rights",
            Command::AlignTops => "&Tops",
            Command::AlignMiddles => "&Middles",
            Command::AlignBottoms => "&Bottoms",
            Command::SameWidth => "&Width",
            Command::SameHeight => "&Height",
            Command::SameSize => "&Both",
            Command::SizeToGrid => "Size to &Grid",
            Command::SpaceHorizontalEqual => "Make &Equal",
            Command::SpaceHorizontalIncrease => "&Increase",
            Command::SpaceHorizontalDecrease => "&Decrease",
            Command::SpaceHorizontalRemove => "&Remove",
            Command::SpaceVerticalEqual => "Make &Equal",
            Command::SpaceVerticalIncrease => "&Increase",
            Command::SpaceVerticalDecrease => "&Decrease",
            Command::SpaceVerticalRemove => "&Remove",
            Command::CenterHorizontally => "&Horizontally",
            Command::CenterVertically => "&Vertically",
            Command::BringToFront => "Bring to &Front",
            Command::SendToBack => "Send to &Back",
            Command::LockControls => "&Lock Controls",
        }
    }

    /// The 16×16 toolbar glyph's image-list index.
    pub fn glyph(self) -> usize {
        match self {
            Command::AlignToGrid => icon::ALIGN_TO_GRID,
            Command::AlignLefts => icon::ALIGN_LEFTS,
            Command::AlignCenters => icon::ALIGN_CENTERS,
            Command::AlignRights => icon::ALIGN_RIGHTS,
            Command::AlignTops => icon::ALIGN_TOPS,
            Command::AlignMiddles => icon::ALIGN_MIDDLES,
            Command::AlignBottoms => icon::ALIGN_BOTTOMS,
            Command::SameWidth => icon::SAME_WIDTH,
            Command::SameHeight => icon::SAME_HEIGHT,
            Command::SameSize => icon::SAME_SIZE,
            Command::SizeToGrid => icon::SIZE_TO_GRID,
            Command::SpaceHorizontalEqual => icon::H_SPACE_EQUAL,
            Command::SpaceHorizontalIncrease => icon::H_SPACE_INCREASE,
            Command::SpaceHorizontalDecrease => icon::H_SPACE_DECREASE,
            Command::SpaceHorizontalRemove => icon::H_SPACE_REMOVE,
            Command::SpaceVerticalEqual => icon::V_SPACE_EQUAL,
            Command::SpaceVerticalIncrease => icon::V_SPACE_INCREASE,
            Command::SpaceVerticalDecrease => icon::V_SPACE_DECREASE,
            Command::SpaceVerticalRemove => icon::V_SPACE_REMOVE,
            Command::CenterHorizontally => icon::CENTER_HORIZONTALLY,
            Command::CenterVertically => icon::CENTER_VERTICALLY,
            Command::BringToFront => icon::BRING_TO_FRONT,
            Command::SendToBack => icon::SEND_TO_BACK,
            Command::LockControls => icon::SAME_SIZE,
        }
    }

    /// The smallest number of unlocked visual controls the command can act on.
    fn minimum(self) -> usize {
        match self {
            Command::AlignToGrid
            | Command::SizeToGrid
            | Command::CenterHorizontally
            | Command::CenterVertically
            | Command::BringToFront
            | Command::SendToBack
            | Command::LockControls => 1,
            _ => 2,
        }
    }
}

/// A visual control: the kinds the designer draws on the form, not tray components.
fn visual(kind: Kind) -> bool {
    matches!(
        kind,
        Kind::Button | Kind::Label | Kind::TextBox | Kind::CheckBox
    )
}

/// The selected visual components' indices, in selection order (the last is primary).
fn selected(components: &[Component], selection: &[u32], include_locked: bool) -> Vec<usize> {
    selection
        .iter()
        .filter_map(|id| {
            components
                .iter()
                .position(|component| component.id == *id && visual(component.kind))
        })
        .filter(|index| include_locked || !components[*index].locked)
        .collect()
}

/// Whether `command` can act on the current selection (the toolbar button and menu item
/// state).
pub fn enabled(command: Command, components: &[Component], selection: &[u32]) -> bool {
    let include_locked = matches!(
        command,
        Command::LockControls | Command::BringToFront | Command::SendToBack
    );
    selected(components, selection, include_locked).len() >= command.minimum()
}

/// The toolbar button index for a command (separators count, as in `ToolBar`).
pub fn button_index(command: Command) -> Option<usize> {
    BAR.iter().position(|entry| *entry == Some(command))
}

/// The Tab Order check button, after the command groups and their last separator.
pub fn tab_order_button_index() -> usize {
    BAR.len() + 1
}

/// Whether a component kind is a visual control shown on the form.
pub fn is_visual(kind: Kind) -> bool {
    visual(kind)
}

/// Gives the visual controls distinct creation-order `TabIndex` values (0, 1, 2…), as a new
/// form has before the designer edits them.
pub fn assign_default_tab_order(components: &mut [Component]) {
    for (next, component) in components.iter_mut().filter(|c| visual(c.kind)).enumerate() {
        component.tab_index = next as i32;
    }
}

/// The index a newly created control takes: one past the highest visual control's index.
pub fn next_tab_index(components: &[Component]) -> i32 {
    components
        .iter()
        .filter(|component| visual(component.kind))
        .map(|component| component.tab_index + 1)
        .max()
        .unwrap_or(0)
}

/// The result of one command: whether the model changed and the status caption.
pub struct Outcome {
    pub changed: bool,
    pub description: String,
}

impl Outcome {
    fn unchanged(command: Command) -> Self {
        Self {
            changed: false,
            description: command.label().to_owned(),
        }
    }
}

/// Applies `command` to the model. `form` is the designed form's client size and `grid` the
/// designer's grid step.
pub fn apply(
    command: Command,
    components: &mut Vec<Component>,
    selection: &[u32],
    form: (i32, i32),
    grid: i32,
) -> Outcome {
    let grid = grid.max(2);
    if command == Command::LockControls {
        let indices = selected(components, selection, true);
        if indices.is_empty() {
            return Outcome::unchanged(command);
        }
        let lock = !indices.iter().all(|index| components[*index].locked);
        for index in indices {
            components[index].locked = lock;
        }
        return Outcome {
            changed: true,
            description: if lock {
                "Locked Controls".to_owned()
            } else {
                "Unlocked Controls".to_owned()
            },
        };
    }
    if matches!(command, Command::BringToFront | Command::SendToBack) {
        let ids: Vec<u32> = selected(components, selection, true)
            .into_iter()
            .map(|index| components[index].id)
            .collect();
        if ids.is_empty() {
            return Outcome::unchanged(command);
        }
        let mut form_parts = Vec::new();
        let mut moved = Vec::new();
        let mut rest = Vec::new();
        for component in components.drain(..) {
            if component.kind == Kind::Form {
                form_parts.push(component);
            } else if ids.contains(&component.id) {
                moved.push(component);
            } else {
                rest.push(component);
            }
        }
        if command == Command::BringToFront {
            form_parts.extend(rest);
            form_parts.extend(moved);
        } else {
            form_parts.extend(moved);
            form_parts.extend(rest);
        }
        *components = form_parts;
        return Outcome {
            changed: true,
            description: command.label().to_owned(),
        };
    }

    let indices = selected(components, selection, false);
    if indices.len() < command.minimum() {
        return Outcome::unchanged(command);
    }
    let primary = *indices.last().expect("at least one control");
    let target = components[primary].rect();
    let mut changed = false;
    match command {
        Command::AlignToGrid => {
            for index in indices {
                let c = &mut components[index];
                let left = snap(c.left, grid);
                let top = snap(c.top, grid);
                changed |= (c.left, c.top) != (left, top);
                c.left = left;
                c.top = top;
            }
        }
        Command::AlignLefts
        | Command::AlignCenters
        | Command::AlignRights
        | Command::AlignTops
        | Command::AlignMiddles
        | Command::AlignBottoms => {
            for index in indices {
                if index == primary {
                    continue;
                }
                let c = &mut components[index];
                let (left, top) = match command {
                    Command::AlignLefts => (target.x, c.top),
                    Command::AlignCenters => (target.x + (target.width - c.width) / 2, c.top),
                    Command::AlignRights => (target.right() - c.width, c.top),
                    Command::AlignTops => (c.left, target.y),
                    Command::AlignMiddles => (c.left, target.y + (target.height - c.height) / 2),
                    Command::AlignBottoms => (c.left, target.bottom() - c.height),
                    _ => unreachable!(),
                };
                changed |= (c.left, c.top) != (left, top);
                c.left = left.max(0);
                c.top = top.max(0);
            }
        }
        Command::SameWidth | Command::SameHeight | Command::SameSize => {
            for index in indices {
                if index == primary {
                    continue;
                }
                let c = &mut components[index];
                match command {
                    Command::SameWidth => {
                        changed |= c.width != target.width;
                        c.width = target.width;
                    }
                    Command::SameHeight => {
                        changed |= c.height != target.height;
                        c.height = target.height;
                    }
                    _ => {
                        changed |= (c.width, c.height) != (target.width, target.height);
                        c.width = target.width;
                        c.height = target.height;
                    }
                }
            }
        }
        Command::SizeToGrid => {
            for index in indices {
                let c = &mut components[index];
                let width = snap_size(c.width, grid);
                let height = snap_size(c.height, grid);
                changed |= (c.width, c.height) != (width, height);
                c.width = width;
                c.height = height;
            }
        }
        Command::SpaceHorizontalEqual
        | Command::SpaceHorizontalIncrease
        | Command::SpaceHorizontalDecrease
        | Command::SpaceHorizontalRemove => {
            let mut order = indices;
            order.sort_by_key(|index| (components[*index].left, *index));
            changed |= space_horizontal(command, components, &order, grid);
        }
        Command::SpaceVerticalEqual
        | Command::SpaceVerticalIncrease
        | Command::SpaceVerticalDecrease
        | Command::SpaceVerticalRemove => {
            let mut order = indices;
            order.sort_by_key(|index| (components[*index].top, *index));
            changed |= space_vertical(command, components, &order, grid);
        }
        Command::CenterHorizontally | Command::CenterVertically => {
            for index in indices {
                let c = &mut components[index];
                match command {
                    Command::CenterHorizontally => {
                        let left = ((form.0 - c.width) / 2).max(0);
                        changed |= c.left != left;
                        c.left = left;
                    }
                    _ => {
                        let top = ((form.1 - c.height) / 2).max(0);
                        changed |= c.top != top;
                        c.top = top;
                    }
                }
            }
        }
        Command::BringToFront | Command::SendToBack | Command::LockControls => unreachable!(),
    }
    Outcome {
        changed,
        description: command.label().to_owned(),
    }
}

/// The nearest grid point on one axis, relative to the designer's 4 px grid inset.
fn snap(value: i32, grid: i32) -> i32 {
    let origin = 4;
    (origin + ((value - origin) as f64 / grid as f64).round() as i32 * grid).max(0)
}

/// The nearest whole number of grid steps, never smaller than one step.
fn snap_size(value: i32, grid: i32) -> i32 {
    ((value.max(1) as f64 / grid as f64).round() as i32).max(1) * grid
}

fn space_horizontal(
    command: Command,
    components: &mut [Component],
    order: &[usize],
    grid: i32,
) -> bool {
    let first = order[0];
    let last = *order.last().expect("at least two controls");
    let span = components[last].left + components[last].width - components[first].left;
    let total: i32 = order.iter().map(|index| components[*index].width).sum();
    let gap = ((span - total).max(0) / (order.len() as i32 - 1)).max(0);
    let mut changed = false;
    let mut x = components[first].left + components[first].width + gap;
    let mut previous_right = components[first].left + components[first].width;
    let mut shift = 0;
    for (position, index) in order.iter().enumerate() {
        let c = &mut components[*index];
        if position == 0 {
            previous_right = c.left + c.width;
            continue;
        }
        let left = match command {
            Command::SpaceHorizontalEqual => x,
            Command::SpaceHorizontalIncrease => {
                shift += grid;
                c.left + shift
            }
            Command::SpaceHorizontalDecrease => {
                shift += grid;
                (c.left - shift).max(previous_right)
            }
            _ => previous_right,
        }
        .max(0);
        changed |= c.left != left;
        c.left = left;
        previous_right = c.left + c.width;
        x = c.left + c.width + gap;
    }
    changed
}

fn space_vertical(
    command: Command,
    components: &mut [Component],
    order: &[usize],
    grid: i32,
) -> bool {
    let first = order[0];
    let last = *order.last().expect("at least two controls");
    let span = components[last].top + components[last].height - components[first].top;
    let total: i32 = order.iter().map(|index| components[*index].height).sum();
    let gap = ((span - total).max(0) / (order.len() as i32 - 1)).max(0);
    let mut changed = false;
    let mut y = components[first].top + components[first].height + gap;
    let mut previous_bottom = components[first].top + components[first].height;
    let mut shift = 0;
    for (position, index) in order.iter().enumerate() {
        let c = &mut components[*index];
        if position == 0 {
            previous_bottom = c.top + c.height;
            continue;
        }
        let top = match command {
            Command::SpaceVerticalEqual => y,
            Command::SpaceVerticalIncrease => {
                shift += grid;
                c.top + shift
            }
            Command::SpaceVerticalDecrease => {
                shift += grid;
                (c.top - shift).max(previous_bottom)
            }
            _ => previous_bottom,
        }
        .max(0);
        changed |= c.top != top;
        c.top = top;
        previous_bottom = c.top + c.height;
        y = c.top + c.height + gap;
    }
    changed
}

/// The Format menu, shown while the designer is the active document.
pub fn format_menu() -> Menu<Msg> {
    fn group(commands: &[Command], separator_before: Option<usize>) -> Menu<Msg> {
        let mut menu = Menu::new();
        for (index, command) in commands.iter().enumerate() {
            if separator_before == Some(index) {
                menu = menu.separator();
            }
            menu = menu.item(MenuItem::new(command.menu_label()).on_click(Msg::Layout(*command)));
        }
        menu
    }
    Menu::new()
        .submenu("&Align", group(&ALIGN, Some(6)))
        .submenu("Make Same &Size", group(&SAME, None))
        .submenu("&Horizontal Spacing", group(&H_SPACE, None))
        .submenu("&Vertical Spacing", group(&V_SPACE, None))
        .submenu("Center in &Form", group(&CENTER, None))
        .submenu("&Order", group(&ORDER, None))
        .separator()
        .item(MenuItem::new("&Lock Controls").on_click(Msg::Layout(Command::LockControls)))
}

/// The flat Layout toolbar, in VS.NET 2002's button and separator order, with its final
/// Tab Order check button.
pub fn toolbar(images: ImageList) -> ToolBar<Msg> {
    let mut bar = ToolBar::new().flat(true).with_images(images);
    for entry in BAR {
        bar = match entry {
            Some(command) => bar.button(
                ToolButton::new(command.label())
                    .image(command.glyph())
                    .hint(command.label())
                    .on_click_with(move || Msg::Layout(command)),
            ),
            None => bar.button(ToolButton::separator()),
        };
    }
    bar.button(ToolButton::separator()).button(
        ToolButton::check("Tab Order")
            .image(icon::TAB_ORDER)
            .hint("Tab Order")
            .on_click(Msg::ToggleTabOrder),
    )
}

/// Updates the Format submenu's enabled and Lock Controls check state.
pub fn refresh_menu(format: &mut Menu<Msg>, components: &[Component], selection: &[u32]) {
    for (index, commands) in [
        &ALIGN[..],
        &SAME[..],
        &H_SPACE[..],
        &V_SPACE[..],
        &CENTER[..],
        &ORDER[..],
    ]
    .into_iter()
    .enumerate()
    {
        let Some(submenu) = format
            .items_mut()
            .get_mut(index)
            .and_then(MenuItem::submenu_mut)
        else {
            continue;
        };
        let mut commands = commands.iter();
        for item in submenu.items_mut() {
            if item.is_separator() {
                continue;
            }
            let Some(command) = commands.next() else {
                break;
            };
            item.set_enabled(enabled(*command, components, selection));
        }
    }
    if let Some(item) = format.items_mut().get_mut(7) {
        let selected = selected(components, selection, true);
        item.set_enabled(!selected.is_empty());
        item.set_checked(all_locked(components, selection));
    }
}

/// Updates the Layout toolbar's button states. The Tab Order button stays enabled and shows
/// the view's state; the layout commands are all disabled while that view is open.
pub fn refresh_toolbar(
    bar: &mut ToolBar<Msg>,
    components: &[Component],
    selection: &[u32],
    tab_order: bool,
) {
    for entry in BAR {
        if let Some(command) = entry
            && let Some(index) = button_index(command)
        {
            bar.set_button_enabled(index, !tab_order && enabled(command, components, selection));
        }
    }
    let tab = tab_order_button_index();
    bar.set_button_enabled(tab, true);
    bar.set_down(tab, tab_order);
}

/// Whether every selected visual control is locked (the Lock Controls check mark).
pub fn all_locked(components: &[Component], selection: &[u32]) -> bool {
    let selected = selected(components, selection, true);
    !selected.is_empty() && selected.iter().all(|index| components[*index].locked)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn components() -> Vec<Component> {
        vec![
            Component::new(Kind::Form, "Form1", "Form1", 0, 0, 460, 300).with_id(0),
            Component::new(Kind::Button, "button1", "button1", 24, 24, 120, 27).with_id(1),
            Component::new(Kind::Label, "label1", "label1", 180, 66, 80, 14).with_id(2),
            Component::new(Kind::TextBox, "textBox1", "textBox1", 300, 120, 160, 21).with_id(3),
        ]
    }

    fn three() -> (Vec<Component>, Vec<u32>) {
        (components(), vec![1, 2, 3])
    }

    #[test]
    fn alignment_uses_the_primary_control() {
        for (command, expected) in [
            (Command::AlignLefts, [(300, 24), (300, 66)]),
            (Command::AlignCenters, [(320, 24), (340, 66)]),
            (Command::AlignRights, [(340, 24), (380, 66)]),
            (Command::AlignTops, [(24, 120), (180, 120)]),
            (Command::AlignMiddles, [(24, 117), (180, 123)]),
            (Command::AlignBottoms, [(24, 114), (180, 127)]),
        ] {
            let (mut components, selection) = three();
            let outcome = apply(command, &mut components, &selection, (460, 300), 8);
            assert!(outcome.changed, "{command:?}");
            assert_eq!(components[1].left, expected[0].0, "{command:?}");
            assert_eq!(components[1].top, expected[0].1, "{command:?}");
            assert_eq!(components[2].left, expected[1].0, "{command:?}");
            assert_eq!(components[2].top, expected[1].1, "{command:?}");
            // The primary never moves.
            assert_eq!((components[3].left, components[3].top), (300, 120));
        }
    }

    #[test]
    fn align_to_grid_snaps_every_control() {
        let (mut components, selection) = three();
        assert!(
            apply(
                Command::AlignToGrid,
                &mut components,
                &selection,
                (460, 300),
                8
            )
            .changed
        );
        assert_eq!((components[1].left, components[1].top), (28, 28));
        assert_eq!((components[2].left, components[2].top), (180, 68));
        assert_eq!((components[3].left, components[3].top), (300, 124));
        components[1].left = 27;
        apply(
            Command::AlignToGrid,
            &mut components,
            &selection,
            (460, 300),
            8,
        );
        assert_eq!(components[1].left, 28);
    }

    #[test]
    fn make_same_size_and_size_to_grid() {
        let (mut components, selection) = three();
        apply(
            Command::SameWidth,
            &mut components,
            &selection,
            (460, 300),
            8,
        );
        assert_eq!((components[1].width, components[2].width), (160, 160));
        apply(
            Command::SameHeight,
            &mut components,
            &selection,
            (460, 300),
            8,
        );
        assert_eq!((components[1].height, components[2].height), (21, 21));
        components[2].width = 10;
        components[2].height = 10;
        apply(
            Command::SameSize,
            &mut components,
            &selection,
            (460, 300),
            8,
        );
        assert_eq!((components[2].width, components[2].height), (160, 21));

        let (mut components, selection) = three();
        apply(
            Command::SizeToGrid,
            &mut components,
            &selection,
            (460, 300),
            8,
        );
        assert_eq!((components[1].width, components[1].height), (120, 24));
        assert_eq!((components[2].width, components[2].height), (80, 16));
        assert_eq!((components[3].width, components[3].height), (160, 24));
    }

    #[test]
    fn horizontal_spacing_makes_equal_increases_decreases_and_removes_gaps() {
        let (mut components, selection) = three();
        apply(
            Command::SpaceHorizontalEqual,
            &mut components,
            &selection,
            (460, 300),
            8,
        );
        assert_eq!(components[1].left, 24);
        assert_eq!(components[2].left, 182);
        assert_eq!(components[3].left, 300);
        assert_eq!(components[2].left - (components[1].left + 120), 38);
        assert_eq!(components[3].left - (components[2].left + 80), 38);

        let (mut components, selection) = three();
        apply(
            Command::SpaceHorizontalIncrease,
            &mut components,
            &selection,
            (460, 300),
            8,
        );
        assert_eq!((components[2].left, components[3].left), (188, 316));

        let (mut components, selection) = three();
        apply(
            Command::SpaceHorizontalDecrease,
            &mut components,
            &selection,
            (460, 300),
            8,
        );
        assert_eq!((components[2].left, components[3].left), (172, 284));

        let (mut components, selection) = three();
        apply(
            Command::SpaceHorizontalRemove,
            &mut components,
            &selection,
            (460, 300),
            8,
        );
        assert_eq!((components[2].left, components[3].left), (144, 224));
    }

    #[test]
    fn vertical_spacing_makes_equal_increases_decreases_and_removes_gaps() {
        let (mut components, selection) = three();
        apply(
            Command::SpaceVerticalEqual,
            &mut components,
            &selection,
            (460, 300),
            8,
        );
        assert_eq!(components[1].top, 24);
        assert_eq!(components[2].top, 78);
        assert_eq!(components[3].top, 119);
        assert_eq!(components[2].top - (components[1].top + 27), 27);
        assert_eq!(components[3].top - (components[2].top + 14), 27);

        let (mut components, selection) = three();
        apply(
            Command::SpaceVerticalIncrease,
            &mut components,
            &selection,
            (460, 300),
            8,
        );
        assert_eq!((components[2].top, components[3].top), (74, 136));

        let (mut components, selection) = three();
        apply(
            Command::SpaceVerticalDecrease,
            &mut components,
            &selection,
            (460, 300),
            8,
        );
        assert_eq!((components[2].top, components[3].top), (58, 104));

        let (mut components, selection) = three();
        apply(
            Command::SpaceVerticalRemove,
            &mut components,
            &selection,
            (460, 300),
            8,
        );
        assert_eq!((components[2].top, components[3].top), (51, 65));
    }

    #[test]
    fn center_in_form_and_order() {
        let (mut components, selection) = three();
        apply(
            Command::CenterHorizontally,
            &mut components,
            &selection,
            (460, 300),
            8,
        );
        assert_eq!(
            (components[1].left, components[2].left, components[3].left),
            (170, 190, 150)
        );
        apply(
            Command::CenterVertically,
            &mut components,
            &selection,
            (460, 300),
            8,
        );
        assert_eq!(
            (components[1].top, components[2].top, components[3].top),
            (136, 143, 139)
        );

        let (mut components, _) = three();
        apply(Command::BringToFront, &mut components, &[2], (460, 300), 8);
        let ids: Vec<u32> = components.iter().map(|component| component.id).collect();
        assert_eq!(ids, [0, 1, 3, 2]);
        apply(Command::SendToBack, &mut components, &[3], (460, 300), 8);
        let ids: Vec<u32> = components.iter().map(|component| component.id).collect();
        assert_eq!(ids, [0, 3, 1, 2]);
    }

    #[test]
    fn lock_controls_toggles_and_disables_layout() {
        let (mut components, selection) = three();
        assert!(
            apply(
                Command::LockControls,
                &mut components,
                &selection,
                (460, 300),
                8
            )
            .changed
        );
        assert!(all_locked(&components, &selection));
        assert!(!enabled(Command::AlignLefts, &components, &selection));
        assert!(
            !apply(
                Command::AlignLefts,
                &mut components,
                &selection,
                (460, 300),
                8
            )
            .changed
        );
        apply(
            Command::LockControls,
            &mut components,
            &selection,
            (460, 300),
            8,
        );
        assert!(!all_locked(&components, &selection));
        assert!(enabled(Command::AlignLefts, &components, &selection));
    }

    #[test]
    fn availability_needs_the_right_number_of_controls() {
        let (components, _) = three();
        for command in [
            Command::AlignLefts,
            Command::SameWidth,
            Command::SpaceHorizontalEqual,
            Command::SpaceVerticalRemove,
        ] {
            assert!(!enabled(command, &components, &[1]), "{command:?}");
            assert!(enabled(command, &components, &[1, 2]), "{command:?}");
        }
        for command in [
            Command::AlignToGrid,
            Command::SizeToGrid,
            Command::CenterHorizontally,
            Command::BringToFront,
            Command::LockControls,
        ] {
            assert!(!enabled(command, &components, &[]), "{command:?}");
            assert!(enabled(command, &components, &[1]), "{command:?}");
        }
        assert!(!enabled(Command::LockControls, &components, &[]));
    }
}
