//! Showing popups (`crate::popup`) and routing pointer input to them and to menus.
//!
//! In native mode each popup gets its own borderless window, so it can extend outside its
//! owner: winit's popup window type with a positioner (an `xdg_popup` on Wayland), or an
//! override-redirect window placed at screen coordinates on X11, where winit has no popup
//! type. If neither works, and always with virtual windows (web, tests), the popup is drawn
//! on top of the forms in its owner's host, clipped to it.

use std::collections::HashMap;

use winit::{
    dpi::{PhysicalPosition, Position, Size as WinitSize},
    event_loop::ActiveEventLoop,
    window::{WindowAttributes, WindowId},
};

use super::{Host, HostKind, HostWindow, Runner, form_client, hit_test, physical};
use crate::{
    app::{Application, FormId, Ui},
    frame::Part,
    geometry::{Point, Rect},
    menu::MenuHit,
    popup::{PopupEntry, PopupId, PopupOwner, place},
    widget::{EventCx, PointerEvent, PointerKind},
};

/// What became of an open popup's window.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum PopupWindow {
    /// Shown in its own window.
    Window(WindowId),
    /// No window could be made: drawn inside the owner's host.
    InHost,
}

/// The popups drawn inside `host`, bottom first, with their rectangles in host logical
/// pixels.
pub(super) fn hosted_popups<M: Send + 'static>(
    ui: &Ui<M>,
    host: &Host,
    windows: &HashMap<PopupId, PopupWindow>,
) -> Vec<(PopupEntry, Rect)> {
    let forms: Vec<FormId> = match &host.kind {
        HostKind::Native(form) => vec![*form],
        HostKind::Desktop { z_order } => z_order.clone(),
        HostKind::Popup(_) => return Vec::new(),
    };
    let bounds = Rect::from_origin_size(Point::default(), host.logical_size());
    let mut placed: Vec<(PopupEntry, Rect)> = Vec::new();
    for entry in &ui.popups {
        if !forms.contains(&entry.form)
            || matches!(windows.get(&entry.id), Some(PopupWindow::Window(_)))
        {
            continue;
        }
        let base = match entry.parent {
            None => form_client(ui, host, entry.form).origin(),
            Some(parent) => match placed.iter().find(|(p, _)| p.id == parent) {
                Some((_, rect)) => rect.origin(),
                // The parent has its own window but this one couldn't get one: skip it.
                None => continue,
            },
        };
        let anchor = entry.anchor.translate(base);
        let rect = place(anchor, entry.size, entry.placement, bounds);
        placed.push((entry.clone(), rect));
    }
    placed
}

impl<A: Application> Runner<A> {
    /// Opens windows for new popups, resizes changed ones and closes those of closed popups.
    pub(super) fn sync_popups(&mut self, event_loop: &dyn ActiveEventLoop) {
        let open: Vec<PopupId> = self.ui.popups.iter().map(|p| p.id).collect();
        self.popup_windows.retain(|id, _| open.contains(id));
        let had = self.hosts.len();
        self.hosts
            .retain(|_, host| !matches!(host.kind, HostKind::Popup(id) if !open.contains(&id)));
        if self.hosts.len() != had {
            // The owner shows through where the popup was.
            for host in self.hosts.values() {
                host.window.request_redraw();
            }
        }
        if !self.is_native() {
            return;
        }
        for entry in self.ui.popups.clone() {
            match self.popup_windows.get(&entry.id) {
                Some(PopupWindow::Window(id)) => {
                    if let Some(host) = self.hosts.get(id)
                        && let Some(window) = host.window.winit()
                    {
                        let want = physical(entry.size, host.scale);
                        if window.surface_size() != want {
                            let _ = window.request_surface_size(want.into());
                        }
                    }
                }
                Some(PopupWindow::InHost) => {}
                None => {
                    let shown = match self.create_popup_window(event_loop, &entry) {
                        Some(host) => {
                            let id = host.window.id();
                            self.hosts.insert(id, host);
                            PopupWindow::Window(id)
                        }
                        None => PopupWindow::InHost,
                    };
                    log::debug!(
                        "popup {:?} shown for {:?}: {shown:?}",
                        entry.id,
                        entry.owner
                    );
                    self.popup_windows.insert(entry.id, shown);
                }
            }
        }
    }

    /// The host window a popup hangs from: its owner form's, or its parent popup's.
    fn popup_parent_host(&self, entry: &PopupEntry) -> Option<&Host> {
        match entry.parent {
            None => self
                .hosts
                .values()
                .find(|h| matches!(h.kind, HostKind::Native(f) if f == entry.form)),
            Some(parent) => match self.popup_windows.get(&parent)? {
                PopupWindow::Window(id) => self.hosts.get(id),
                PopupWindow::InHost => None,
            },
        }
    }

    fn create_popup_window(
        &self,
        event_loop: &dyn ActiveEventLoop,
        entry: &PopupEntry,
    ) -> Option<Host> {
        let parent = self.popup_parent_host(entry)?;
        let parent_window = parent.window.winit()?.clone();
        let scale = parent.scale;
        // The anchor in the parent window's surface, in logical pixels.
        let anchor = match entry.parent {
            None => entry
                .anchor
                .translate(form_client(&self.ui, parent, entry.form).origin()),
            Some(_) => entry.anchor,
        };
        let size = physical(entry.size, scale);
        match native_popup(event_loop, &*parent_window, anchor, entry, scale) {
            Ok(window) => {
                let mut host =
                    Host::new(HostWindow::Winit(window.into()), HostKind::Popup(entry.id));
                host.scale = scale;
                #[cfg(all(feature = "accessibility", not(target_arch = "wasm32")))]
                self.init_host_a11y(&mut host);
                if let Some(window) = host.window.winit() {
                    window.set_visible(true);
                }
                Some(host)
            }
            Err(error) => {
                log::debug!("popup window: {error}; trying the fallback");
                let window =
                    fallback_popup(event_loop, &*parent_window, anchor, entry, scale, size)?;
                let mut host =
                    Host::new(HostWindow::Winit(window.into()), HostKind::Popup(entry.id));
                host.scale = scale;
                #[cfg(all(feature = "accessibility", not(target_arch = "wasm32")))]
                self.init_host_a11y(&mut host);
                if let Some(window) = host.window.winit() {
                    window.set_visible(true);
                }
                Some(host)
            }
        }
    }

    /// Where `popup`'s top-left corner is in `window`'s logical coordinates, if it can be
    /// known (Wayland doesn't tell clients where their windows are).
    pub(super) fn popup_origin(&self, window: WindowId, popup: PopupId) -> Option<Point> {
        let host = self.hosts.get(&window)?;
        if let HostKind::Popup(id) = host.kind
            && id == popup
        {
            return Some(Point::default());
        }
        if let Some((_, rect)) = hosted_popups(&self.ui, host, &self.popup_windows)
            .into_iter()
            .find(|(p, _)| p.id == popup)
        {
            return Some(rect.origin());
        }
        let Some(PopupWindow::Window(popup_window)) = self.popup_windows.get(&popup) else {
            return None;
        };
        let theirs = surface_origin(self.hosts.get(popup_window)?)?;
        let ours = surface_origin(host)?;
        let scale = host.scale;
        Some(Point::new(
            (theirs.x - ours.x) / scale,
            (theirs.y - ours.y) / scale,
        ))
    }

    /// The popup under the pointer in `window` and the point relative to it.
    pub(super) fn popup_at(&self, window: WindowId, point: Point) -> Option<(PopupId, Point)> {
        let host = self.hosts.get(&window)?;
        if let HostKind::Popup(id) = host.kind {
            let size = self.ui.popup(id)?.size;
            let rect = Rect::from_origin_size(Point::default(), size);
            return rect.contains(point).then_some((id, point));
        }
        hosted_popups(&self.ui, host, &self.popup_windows)
            .into_iter()
            .rev()
            .find(|(_, rect)| rect.contains(point))
            .map(|(entry, rect)| (entry.id, point - rect.origin()))
    }

    /// What the pointer at `point` in `window` is over, for the menu loop, and the form
    /// whose menu bar it is over.
    fn menu_hit(&self, window: WindowId, point: Point) -> (Option<FormId>, MenuHit) {
        if let Some((id, local)) = self.popup_at(window, point) {
            return match self.ui.popup(id).map(|p| p.owner) {
                Some(PopupOwner::Menu(level)) => (
                    None,
                    MenuHit::Popup {
                        level,
                        item: self.ui.popup_item_at(level, local),
                    },
                ),
                _ => (None, MenuHit::Outside),
            };
        }
        let Some(host) = self.hosts.get(&window) else {
            return (None, MenuHit::Outside);
        };
        if let Some((form, layout, Part::Menu)) = hit_test(&self.ui, host, point)
            && let Some(bar) = layout.menu
        {
            let local = point - bar.origin();
            if let Some(button) = self.ui.bar_button_at(form, bar, local) {
                return (Some(form), MenuHit::BarButton(button));
            }
            let item = self.ui.bar_item_at(form, bar.width, local);
            return (Some(form), MenuHit::Bar(item));
        }
        (None, MenuHit::Outside)
    }

    /// Pointer input while a menu or popup is open, and on menu bars. Returns whether the
    /// event was used (and must not reach the forms' widgets).
    pub(super) fn popup_pointer(&mut self, window: WindowId, kind: PointerKind) -> bool {
        let Some(host) = self.hosts.get(&window) else {
            return false;
        };
        let point = host.pointer;
        let modifiers = host.modifiers;
        let is_popup_host = matches!(host.kind, HostKind::Popup(_));

        // No menu or popup open: only the menu bar's hot tracking and clicks.
        if self.ui.menu.is_none() && !self.ui.has_non_tooltip_popup() {
            let (form, hit) = match point {
                Some(point) => self.menu_hit(window, point),
                None => (None, MenuHit::Outside),
            };
            let hover = match (form, hit) {
                (Some(form), MenuHit::Bar(Some(item))) => Some((form, item)),
                _ => None,
            };
            let button_hover = match (form, hit) {
                (Some(form), MenuHit::BarButton(index)) => Some((form, index)),
                _ => None,
            };
            if hover != self.ui.menu_hover || button_hover != self.ui.menu_button_hover {
                for form in [self.ui.menu_hover, hover].into_iter().flatten() {
                    self.ui.request_redraw(form.0);
                }
                for form in [self.ui.menu_button_hover, button_hover]
                    .into_iter()
                    .flatten()
                {
                    self.ui.request_redraw(form.0);
                }
                self.ui.menu_hover = hover;
                self.ui.menu_button_hover = button_hover;
            }
            if kind == PointerKind::Down
                && let (Some(form), MenuHit::Bar(_) | MenuHit::BarButton(_)) = (form, hit)
            {
                self.ui.menu_hover = None;
                self.ui.menu_button_hover = None;
                self.ui.menu_pointer_down(form, hit);
                return true;
            }
            return false;
        }

        if self.ui.menu.is_some() {
            let (form, hit) = match point {
                Some(point) => self.menu_hit(window, point),
                None => (None, MenuHit::Outside),
            };
            match kind {
                PointerKind::Move | PointerKind::Enter | PointerKind::Leave => {
                    self.ui.menu_pointer_move(hit);
                }
                PointerKind::Down => {
                    let form = form.or(self.ui.menu.as_ref().map(|m| m.form));
                    if let Some(form) = form {
                        self.ui.menu_pointer_down(form, hit);
                    }
                }
                PointerKind::Up => self.ui.menu_pointer_up(hit),
            }
            if let Some(host) = self.hosts.get_mut(&window) {
                host.capture = None;
            }
            return true;
        }

        // A widget's dropdown: its owner gets the pointer until it closes.
        let Some((popup, widget, size)) = self.ui.popups.iter().rev().find_map(|p| match p.owner {
            PopupOwner::Widget(widget) => Some((p.id, widget, p.size)),
            PopupOwner::Hint(_) | PopupOwner::Menu(_) | PopupOwner::Tooltip => None,
        }) else {
            return false;
        };
        let local = point.and_then(|point| {
            let origin = self.popup_origin(window, popup)?;
            Some(point - origin)
        });
        let inside =
            local.is_some_and(|p| Rect::from_origin_size(Point::default(), size).contains(p));
        if kind == PointerKind::Down && !inside {
            // A click outside closes the dropdown and goes no further (Win32).
            self.ui.close_all_popups();
            if let Some(host) = self.hosts.get_mut(&window) {
                host.capture = None;
            }
            return true;
        }
        if is_popup_host && local.is_none() {
            return true;
        }
        if let Some(local) = local {
            let event = PointerEvent {
                kind,
                position: local,
                inside,
                clicks: 1,
                shift: modifiers.shift,
                ctrl: modifiers.ctrl,
                alt: false,
                logo: modifiers.logo,
                button: crate::input::MouseButton::Left,
            };
            self.ui
                .with_widget(widget, |w, cx: &mut EventCx<'_, A::Message>| {
                    w.popup_pointer(event, cx);
                });
        }
        if kind == PointerKind::Up
            && let Some(host) = self.hosts.get_mut(&window)
        {
            host.capture = None;
        }
        true
    }
}

/// The top-left corner of a host's surface on screen, in physical pixels.
fn surface_origin(host: &Host) -> Option<PhysicalPosition<i32>> {
    let window = host.window.winit()?;
    let outer = window.outer_position().ok()?;
    let inset = window.surface_position();
    Some(PhysicalPosition::new(outer.x + inset.x, outer.y + inset.y))
}

/// A popup through winit's popup window type, positioned relative to `parent`.
#[allow(unsafe_code)] // `with_parent_window`, see below.
fn native_popup(
    event_loop: &dyn ActiveEventLoop,
    parent: &dyn winit::window::Window,
    anchor: Rect,
    entry: &PopupEntry,
    scale: i32,
) -> Result<Box<dyn winit::window::Window>, String> {
    use crate::popup::Placement;
    use winit::{
        raw_window_handle::HasWindowHandle,
        window::{
            WindowAnchor, WindowConstraintAdjustment as Adjust, WindowGravity, WindowPositioner,
            WindowType,
        },
    };

    let (corner, adjust) = match entry.placement {
        Placement::Below => (WindowAnchor::BottomLeft, Adjust::SLIDE_X | Adjust::FLIP_Y),
        Placement::BelowRight => (WindowAnchor::BottomRight, Adjust::SLIDE_X | Adjust::FLIP_Y),
        Placement::Right => (WindowAnchor::TopRight, Adjust::FLIP_X | Adjust::SLIDE_Y),
        Placement::At => (
            WindowAnchor::TopLeft,
            Adjust::FLIP_X | Adjust::FLIP_Y | Adjust::SLIDE_X | Adjust::SLIDE_Y,
        ),
        Placement::Tooltip => (WindowAnchor::TopLeft, Adjust::SLIDE_X | Adjust::SLIDE_Y),
    };
    let px = |v: i32| v * scale;
    // xdg_positioner wants an anchor rectangle at least 1×1.
    let rect = (
        Position::Physical(PhysicalPosition::new(px(anchor.x), px(anchor.y))),
        WinitSize::Physical(winit::dpi::PhysicalSize::new(
            px(anchor.width).max(1) as u32,
            px(anchor.height).max(1) as u32,
        )),
    );
    let positioner = WindowPositioner::new(
        corner,
        rect,
        Position::Physical(PhysicalPosition::new(0, 0)),
        WindowGravity::BottomRight,
        adjust,
    );
    let handle = parent.window_handle().ok().map(|h| h.as_raw());
    // SAFETY: `handle` is the parent's live window handle. The parent outlives the popup:
    // popups close before their owner form (and parent popups before their children).
    let attributes = unsafe {
        WindowAttributes::default()
            .with_title("popup")
            .with_visible(false)
            .with_decorations(false)
            .with_surface_size(physical(entry.size, scale))
            .with_parent_window(handle)
    };
    #[cfg(windows)]
    let attributes = {
        use winit::platform::windows::WindowAttributesWindows;
        attributes.with_platform_attributes(Box::new(
            WindowAttributesWindows::default().with_use_system_scroll_speed(false),
        ))
    };
    let attributes = attributes
        .with_window_type(WindowType::Popup)
        .with_positioner(positioner)
        .with_active(false);
    event_loop
        .create_window(attributes)
        .map_err(|error| error.to_string())
}

/// X11 has no popup window type in winit: an override-redirect window at screen
/// coordinates, placed by bevel within the monitor.
#[cfg(any(
    target_os = "linux",
    target_os = "freebsd",
    target_os = "netbsd",
    target_os = "openbsd"
))]
fn fallback_popup(
    event_loop: &dyn ActiveEventLoop,
    parent: &dyn winit::window::Window,
    anchor: Rect,
    entry: &PopupEntry,
    scale: i32,
    size: winit::dpi::PhysicalSize<u32>,
) -> Option<Box<dyn winit::window::Window>> {
    use winit::platform::x11::{ActiveEventLoopExtX11, WindowAttributesX11, WindowType};
    if !event_loop.is_x11() {
        return None;
    }
    let outer = parent.outer_position().ok()?;
    let inset = parent.surface_position();
    let origin = Point::new((outer.x + inset.x) / scale, (outer.y + inset.y) / scale);
    let screen = parent
        .current_monitor()
        .and_then(|m| {
            let p = m.position()?;
            let s = m.current_video_mode()?.size();
            Some(Rect::new(
                p.x / scale,
                p.y / scale,
                s.width as i32 / scale,
                s.height as i32 / scale,
            ))
        })
        .unwrap_or(Rect::new(0, 0, i32::MAX / 4, i32::MAX / 4));
    let rect = place(
        anchor.translate(origin),
        entry.size,
        entry.placement,
        screen,
    );
    let platform = WindowAttributesX11::default()
        .with_override_redirect(true)
        .with_x11_window_type(vec![WindowType::PopupMenu]);
    let attributes = WindowAttributes::default()
        .with_title("popup")
        .with_visible(false)
        .with_decorations(false)
        .with_surface_size(size)
        .with_position(PhysicalPosition::new(rect.x * scale, rect.y * scale))
        .with_platform_attributes(Box::new(platform));
    event_loop
        .create_window(attributes)
        .map_err(|error| log::warn!("no popup window: {error}"))
        .ok()
}

#[cfg(not(any(
    target_os = "linux",
    target_os = "freebsd",
    target_os = "netbsd",
    target_os = "openbsd"
)))]
fn fallback_popup(
    _event_loop: &dyn ActiveEventLoop,
    _parent: &dyn winit::window::Window,
    _anchor: Rect,
    _entry: &PopupEntry,
    _scale: i32,
    _size: winit::dpi::PhysicalSize<u32>,
) -> Option<Box<dyn winit::window::Window>> {
    None
}
