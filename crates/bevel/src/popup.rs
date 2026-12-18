//! Popups: menus and dropdown lists (DESIGN.md §5.2, docs/milestones/M2.md item 1).
//!
//! The `Ui` keeps one stack of open popups for the whole app, as Win32 runs one menu loop at a
//! time. Each popup hangs from an anchor rectangle in its parent's coordinates (the owner
//! form's client area, or the parent popup for submenus) and is placed beside it, flipping to
//! the other side when there isn't room. The platform layer shows each popup in its own
//! window where it can (so it can extend outside the owner window), or draws it above the
//! forms on the same surface (web, tests).

use crate::{
    app::{FormId, Ui},
    geometry::{Point, Rect, Size},
    widget::WidgetId,
};

/// Identifies an open popup for the platform layer. Never reused within a run.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub(crate) struct PopupId(pub u64);

/// Where a popup goes relative to its anchor.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Placement {
    /// Below the anchor, left edges lined up (dropdowns, menu bar menus). Flips above.
    Below,
    /// Below the anchor, right edges lined up (a document strip's overflow list). Flips
    /// above.
    BelowRight,
    /// To the right of the anchor, top edges lined up (submenus). Flips to the left.
    Right,
    /// With its top-left corner at the anchor's top-left (context menus). Flips up and left.
    At,
    /// At the anchor's top-left, slid to stay inside the bounds (tooltips).
    Tooltip,
}

/// What a popup shows, and who gets its input.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum PopupOwner {
    /// A widget's dropdown: the widget paints it and gets its pointer events.
    Widget(WidgetId),
    /// A widget's annotation popup (an editor's parameter hint): the widget paints it, but it
    /// takes no pointer input and never steals the keyboard.
    Hint(WidgetId),
    /// A level of the form's open menu (`crate::menu`).
    Menu(usize),
    /// The app's tooltip (`crate::tooltip`).
    Tooltip,
}

#[derive(Debug, Clone)]
pub(crate) struct PopupEntry {
    pub id: PopupId,
    pub form: FormId,
    /// The popup below this one in the stack, which `anchor` is relative to. `None`: the
    /// anchor is in the form's client coordinates.
    pub parent: Option<PopupId>,
    pub anchor: Rect,
    pub placement: Placement,
    pub size: Size,
    pub owner: PopupOwner,
}

/// Places a `size` popup against `anchor`, keeping it inside `bounds` when it can: it flips
/// to the other side of the anchor if it doesn't fit, then slides along the edge. All in the
/// same coordinates.
pub(crate) fn place(anchor: Rect, size: Size, placement: Placement, bounds: Rect) -> Rect {
    let fits_x = |x: i32| x >= bounds.x && x + size.width <= bounds.right();
    let fits_y = |y: i32| y >= bounds.y && y + size.height <= bounds.bottom();
    let slide_x = |x: i32| x.min(bounds.right() - size.width).max(bounds.x);
    let slide_y = |y: i32| y.min(bounds.bottom() - size.height).max(bounds.y);
    let (x, y) = match placement {
        Placement::Below => {
            let below = anchor.bottom();
            let above = anchor.y - size.height;
            let y = if fits_y(below) || !fits_y(above) {
                below
            } else {
                above
            };
            (slide_x(anchor.x), y)
        }
        Placement::BelowRight => {
            let below = anchor.bottom();
            let above = anchor.y - size.height;
            let y = if fits_y(below) || !fits_y(above) {
                below
            } else {
                above
            };
            (slide_x(anchor.right() - size.width), y)
        }
        Placement::Right => {
            // Win32 overlaps a submenu with its parent's border by a few pixels.
            let right = anchor.right();
            let left = anchor.x - size.width;
            let x = if fits_x(right) || !fits_x(left) {
                right
            } else {
                left
            };
            (x, slide_y(anchor.y))
        }
        Placement::At => {
            let x = if fits_x(anchor.x) || !fits_x(anchor.x - size.width) {
                anchor.x
            } else {
                anchor.x - size.width
            };
            let y = if fits_y(anchor.y) || !fits_y(anchor.y - size.height) {
                anchor.y
            } else {
                anchor.y - size.height
            };
            (slide_x(x), slide_y(y))
        }
        Placement::Tooltip => (slide_x(anchor.x), slide_y(anchor.y)),
    };
    Rect::from_origin_size(Point::new(x, y), size)
}

impl<M: Send + 'static> Ui<M> {
    /// Opens a popup on top of the stack and returns its id.
    pub(crate) fn push_popup(
        &mut self,
        form: FormId,
        anchor: Rect,
        placement: Placement,
        size: Size,
        owner: PopupOwner,
    ) -> PopupId {
        self.next_popup += 1;
        let id = PopupId(self.next_popup);
        let parent = self.popups.last().map(|p| p.id);
        self.popups.push(PopupEntry {
            id,
            form,
            parent,
            anchor,
            placement,
            size,
            owner,
        });
        self.request_redraw(form);
        id
    }

    /// Closes the popup `id` and every popup above it.
    pub(crate) fn close_popups_from(&mut self, id: PopupId) {
        if let Some(index) = self.popups.iter().position(|p| p.id == id) {
            self.truncate_popups(index);
        }
    }

    /// Removes one popup from the stack without telling its owner. A widget that is
    /// replacing its own popup uses this: it has already set up the replacement's state, and
    /// the close callback would clear it.
    pub(crate) fn remove_popup(&mut self, id: PopupId) {
        if let Some(index) = self.popups.iter().position(|p| p.id == id) {
            let entry = self.popups.remove(index);
            self.request_redraw(entry.form);
        }
    }

    /// Closes every popup (and with them any open menu).
    pub(crate) fn close_all_popups(&mut self) {
        self.tooltip = None;
        self.truncate_popups(0);
        self.end_menu();
    }

    /// Keeps the bottom `len` popups, telling the owners of the others.
    pub(crate) fn truncate_popups(&mut self, len: usize) {
        while self.popups.len() > len {
            let popup = self.popups.pop().expect("longer than len");
            self.request_redraw(popup.form);
            match popup.owner {
                PopupOwner::Widget(widget) => {
                    self.with_widget(widget, |widget, cx| widget.popup_closed(cx));
                }
                PopupOwner::Hint(widget) => {
                    self.with_widget(widget, |widget, cx| widget.hint_closed(cx));
                }
                PopupOwner::Menu(_) | PopupOwner::Tooltip => {}
            }
            if matches!(popup.owner, PopupOwner::Tooltip)
                && let Some(tooltip) = &mut self.tooltip
            {
                tooltip.popup = None;
            }
        }
    }

    pub(crate) fn popup(&self, id: PopupId) -> Option<&PopupEntry> {
        self.popups.iter().find(|p| p.id == id)
    }

    /// The popup a widget has open, if any.
    pub(crate) fn widget_popup(&self, widget: WidgetId) -> Option<PopupId> {
        self.popups
            .iter()
            .find(|p| p.owner == PopupOwner::Widget(widget))
            .map(|p| p.id)
    }

    /// The annotation popup a widget has open, if any.
    pub(crate) fn widget_hint(&self, widget: WidgetId) -> Option<PopupId> {
        self.popups
            .iter()
            .find(|p| p.owner == PopupOwner::Hint(widget))
            .map(|p| p.id)
    }

    /// The placed rectangle of the open popup at `index` (the bottom popup is 0), in its
    /// form's client coordinates, using the form's window size as the flip bound (as the
    /// in-window drawing path does). `None` when `index` is not an open popup.
    ///
    /// The platform's native popup windows are placed by the window system with the same
    /// placement and flip rules; this is the rectangle the generated frame uses.
    pub fn popup_rect(&self, index: usize) -> Option<Rect> {
        let entry = self.popups.get(index)?;
        let form = self.forms.get(entry.form)?;
        let bounds = Rect::from_origin_size(Point::default(), form.bounds.size());
        let base = match entry.parent {
            None => Point::default(),
            Some(parent) => {
                let parent = self.popups.iter().position(|p| p.id == parent)?;
                self.popup_rect(parent)?.origin()
            }
        };
        Some(place(
            entry.anchor.translate(base),
            entry.size,
            entry.placement,
            bounds,
        ))
    }

    /// The anchor rectangle of the open popup at `index`, in its form's client coordinates:
    /// where the popup hangs from before placement (for a completion list, the caret's line).
    pub fn popup_anchor(&self, index: usize) -> Option<Rect> {
        let entry = self.popups.get(index)?;
        let base = match entry.parent {
            None => Point::default(),
            Some(parent) => {
                let parent = self.popups.iter().position(|p| p.id == parent)?;
                self.popup_anchor(parent)?.origin()
            }
        };
        Some(entry.anchor.translate(base))
    }

    /// Whether any popup is open.
    pub fn has_popup(&self) -> bool {
        !self.popups.is_empty()
    }

    /// How many popups are open: a widget's drop-down counts as one, and an open menu as
    /// one per level. Useful to tests that follow a menu's submenus.
    pub fn popup_count(&self) -> usize {
        self.popups.len()
    }

    /// Opens or closes popups that widgets asked for through their `EventCx`.
    pub(crate) fn apply_popup_request(&mut self, widget: WidgetId, request: PopupRequest) {
        match request {
            PopupRequest::Open {
                anchor,
                size,
                placement,
            } => {
                let Some((form, origin)) =
                    self.widgets.get(widget).map(|e| (e.form, e.rect.origin()))
                else {
                    return;
                };
                // A widget's dropdown replaces its own earlier one and dismisses any
                // tooltip; another widget's annotation popup (a parameter hint) can stay.
                self.dismiss_tooltip();
                if let Some(id) = self.widget_popup(widget) {
                    self.remove_popup(id);
                }
                let anchor = anchor.translate(origin);
                self.push_popup(form, anchor, placement, size, PopupOwner::Widget(widget));
            }
            PopupRequest::OpenHint { anchor, size } => {
                let Some((form, origin)) =
                    self.widgets.get(widget).map(|e| (e.form, e.rect.origin()))
                else {
                    return;
                };
                // A hint replaces the widget's list and any earlier hint, but not a menu.
                if let Some(id) = self.widget_popup(widget) {
                    self.close_popups_from(id);
                }
                if let Some(id) = self.widget_hint(widget) {
                    self.remove_popup(id);
                }
                let anchor = anchor.translate(origin);
                self.push_popup(
                    form,
                    anchor,
                    Placement::Below,
                    size,
                    PopupOwner::Hint(widget),
                );
            }
            PopupRequest::CloseHint => {
                if let Some(id) = self.widget_hint(widget) {
                    self.close_popups_from(id);
                }
            }
            PopupRequest::CloseAll => {
                self.close_all_popups();
            }
            PopupRequest::Resize { size } => {
                let Some(id) = self.widget_popup(widget) else {
                    return;
                };
                let Some(entry) = self.popups.iter_mut().find(|popup| popup.id == id) else {
                    return;
                };
                if entry.size != size {
                    entry.size = size;
                    let form = entry.form;
                    self.request_redraw(form);
                }
            }
            PopupRequest::Redraw => {
                if let Some(form) = self.widgets.get(widget).map(|e| e.form) {
                    self.request_redraw(form);
                }
            }
            PopupRequest::Close => {
                if let Some(id) = self.widget_popup(widget) {
                    self.close_popups_from(id);
                }
            }
        }
    }
}

/// What a widget asked for about its popup during an event.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum PopupRequest {
    /// Open the widget's popup against `anchor` (widget-relative).
    Open {
        anchor: Rect,
        size: Size,
        placement: Placement,
    },
    /// Open the widget's annotation popup (a parameter hint) below `anchor`
    /// (widget-relative), flipping above when there is no room.
    OpenHint {
        anchor: Rect,
        size: Size,
    },
    /// Close the widget's annotation popup.
    CloseHint,
    /// Close every popup (the widget lost the focus and its own may not be the top one).
    CloseAll,
    /// Change the widget's open popup size (keeps its anchor and placement).
    Resize {
        size: Size,
    },
    /// Repaint the popup.
    Redraw,
    Close,
}

#[cfg(test)]
mod tests {
    use super::*;

    const SCREEN: Rect = Rect::new(0, 0, 640, 480);

    #[test]
    fn below_flips_above_when_there_is_no_room() {
        let anchor = Rect::new(100, 100, 80, 20);
        let size = Size::new(120, 200);
        assert_eq!(
            place(anchor, size, Placement::Below, SCREEN),
            Rect::new(100, 120, 120, 200)
        );
        let low = Rect::new(100, 400, 80, 20);
        assert_eq!(
            place(low, size, Placement::Below, SCREEN),
            Rect::new(100, 200, 120, 200)
        );
    }

    #[test]
    fn below_slides_left_at_the_right_edge() {
        let anchor = Rect::new(600, 10, 30, 20);
        let rect = place(anchor, Size::new(100, 50), Placement::Below, SCREEN);
        assert_eq!(rect, Rect::new(540, 30, 100, 50));
    }

    #[test]
    fn submenus_open_to_the_right_or_flip_left() {
        let item = Rect::new(100, 50, 150, 18);
        let size = Size::new(120, 100);
        assert_eq!(place(item, size, Placement::Right, SCREEN).x, 250);
        let item = Rect::new(450, 50, 150, 18);
        assert_eq!(place(item, size, Placement::Right, SCREEN).x, 330);
        // Near the bottom it slides up instead of flipping.
        let item = Rect::new(100, 450, 150, 18);
        assert_eq!(place(item, size, Placement::Right, SCREEN).y, 380);
    }

    #[test]
    fn context_menus_flip_up_and_left_in_the_corner() {
        let at = Rect::new(600, 450, 0, 0);
        let rect = place(at, Size::new(100, 80), Placement::At, SCREEN);
        assert_eq!(rect, Rect::new(500, 370, 100, 80));
    }

    #[test]
    fn a_popup_bigger_than_the_screen_starts_at_its_edge() {
        let anchor = Rect::new(10, 10, 10, 10);
        let rect = place(anchor, Size::new(100, 900), Placement::Below, SCREEN);
        assert_eq!(rect.origin(), Point::new(10, 20));
    }
}
