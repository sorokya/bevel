//! The layout pass (DESIGN.md §4): computes every widget's rectangle from its bounds, anchors,
//! align, autosize and constraints, and caches it until something changes.

use slotmap::SlotMap;

use crate::{
    app::WidgetEntry,
    geometry::{Point, Rect, Size},
    text::TextLayout,
    theme::ThemeMetrics,
    widget::{Align, WidgetId},
};

/// Lays out `children` of a parent whose top-left corner is at `origin` (form client
/// coordinates). `parent` is the parent's size, which anchors refer to, and `area` the part of
/// it aligned widgets share (in the parent's coordinates). `min_child` is the parent's minimum
/// for `Align::None` children (a filled scroll box's viewport).
#[allow(clippy::too_many_arguments)]
pub(crate) fn layout_children<M: 'static>(
    widgets: &mut SlotMap<WidgetId, WidgetEntry<M>>,
    children: &[WidgetId],
    origin: Point,
    parent: Size,
    area: Rect,
    text: TextLayout<'_>,
    metrics: &ThemeMetrics,
    min_child: Option<Size>,
) {
    let mut remaining = area;
    let order = [
        Align::Top,
        Align::Bottom,
        Align::Left,
        Align::Right,
        Align::Client,
        Align::None,
    ];
    for align in order {
        for &id in children {
            let Some(entry) = widgets.get_mut(id) else {
                continue;
            };
            let widget = &mut entry.widget;
            if widget.base().align != align {
                continue;
            }
            // Hidden aligned widgets take no space, as in VCL.
            if align != Align::None && !widget.base().visible {
                continue;
            }
            let base = widget.base();
            let font = base.font.as_ref().or(text.font);
            let style = base.text_style(text.style);
            let mut size = base.bounds.size();
            let has_children = !entry.children.is_empty();
            if base.auto_size
                && let Some(preferred) = widget.preferred_size_themed(font, style, metrics)
            {
                size = preferred;
            }
            let constraints = base.constraints;
            let mut size = constraints.apply(size);
            if align == Align::None
                && let Some(min) = min_child
            {
                size = Size::new(size.width.max(min.width), size.height.max(min.height));
            }
            let r = remaining;
            let rect = match align {
                Align::Top => {
                    let rect = Rect::new(r.x, r.y, r.width, size.height.min(r.height.max(0)));
                    remaining.y += rect.height;
                    remaining.height -= rect.height;
                    with_width(rect, constraints.apply(rect.size()))
                }
                Align::Bottom => {
                    let height = size.height.min(r.height.max(0));
                    let rect = Rect::new(r.x, r.bottom() - height, r.width, height);
                    remaining.height -= height;
                    with_width(rect, constraints.apply(rect.size()))
                }
                Align::Left => {
                    let rect = Rect::new(r.x, r.y, size.width.min(r.width.max(0)), r.height);
                    remaining.x += rect.width;
                    remaining.width -= rect.width;
                    with_height(rect, constraints.apply(rect.size()))
                }
                Align::Right => {
                    let width = size.width.min(r.width.max(0));
                    let rect = Rect::new(r.right() - width, r.y, width, r.height);
                    remaining.width -= width;
                    with_height(rect, constraints.apply(rect.size()))
                }
                Align::Client => {
                    let size = constraints.apply(Size::new(r.width.max(0), r.height.max(0)));
                    Rect::from_origin_size(r.origin(), size)
                }
                Align::None => {
                    let base = widget.base_mut();
                    base.design_parent.get_or_insert(parent);
                    let rect = base.anchored(parent, size);
                    let stretched = constraints.apply(rect.size());
                    Rect::from_origin_size(rect.origin(), stretched)
                }
            };
            entry.rect = rect.translate(origin);
            entry.widget.base_mut().laid_out = Some(rect.size());
            if has_children {
                sync_pages(widgets, id);
            }
            if has_children {
                layout_content(widgets, id, text, metrics);
            }
        }
    }
}

/// Lays out the children of `id` (whose rectangle is already set), either with the widget's
/// custom placement (the dock host) or the normal align, anchors and scroll-box pass.
fn layout_content<M: 'static>(
    widgets: &mut SlotMap<WidgetId, WidgetEntry<M>>,
    id: WidgetId,
    text: TextLayout<'_>,
    metrics: &ThemeMetrics,
) {
    let Some(entry) = widgets.get(id) else {
        return;
    };
    if entry.children.is_empty() {
        return;
    }
    let children = entry.children.clone();
    let rect = entry.rect;
    let wants_sizes = entry.widget.needs_child_sizes();
    let sizes: Vec<Size> = if wants_sizes {
        children
            .iter()
            .map(|child| {
                let child = &widgets[*child];
                let base = child.widget.base();
                let font = base.font.as_ref().or(text.font);
                let style = base.text_style(text.style);
                child
                    .widget
                    .preferred_size_themed(font, style, metrics)
                    .unwrap_or_else(|| base.size())
            })
            .collect()
    } else {
        Vec::new()
    };
    let custom = {
        let entry = widgets.get_mut(id).expect("the parent is still there");
        entry.widget.custom_layout_sized(
            rect.size(),
            &children,
            &sizes,
            text.font,
            text.style,
            metrics,
        )
    };
    if let Some(placements) = custom {
        for (index, child) in children.iter().enumerate() {
            let Some(placement) = placements.get(index) else {
                continue;
            };
            if let Some(entry) = widgets.get_mut(*child) {
                entry.rect = placement.rect.translate(rect.origin());
                entry.widget.base_mut().laid_out = Some(placement.rect.size());
                entry.widget.base_mut().visible = placement.visible;
                entry.widget.set_dock_hint(
                    placement.active,
                    placement.document,
                    placement.pinned,
                    placement.tabbed,
                );
                if let Some(state) = placement.mdi {
                    entry.widget.set_mdi_hint(placement.active, state);
                }
            }
        }
        for child in &children {
            let has_children = widgets
                .get(*child)
                .is_some_and(|entry| !entry.children.is_empty());
            if !has_children {
                continue;
            }
            sync_pages(widgets, *child);
            layout_content(widgets, *child, text, metrics);
        }
        return;
    }
    // A scroll box lays out its children again if its scroll bars came or went.
    for _ in 0..2 {
        let entry = &widgets[id];
        let base = entry.widget.base();
        let font = base.font.as_ref().or(text.font);
        let style = base.text_style(text.style);
        let inner = entry
            .widget
            .align_rect_themed(rect.size(), font, style, metrics);
        let origin = entry.rect.origin() - entry.widget.scroll_offset();
        let min_child = entry.widget.min_child_size(rect.size());
        layout_children(
            widgets,
            &children,
            origin,
            rect.size(),
            inner,
            text,
            metrics,
            min_child,
        );
        let extent = children
            .iter()
            .filter_map(|c| widgets.get(*c))
            .filter(|c| c.widget.base().visible)
            .fold(Size::default(), |extent, c| {
                let r = c.rect.translate(Point::default() - origin);
                Size::new(
                    extent.width.max(r.right() - inner.x),
                    extent.height.max(r.bottom() - inner.y),
                )
            });
        if !widgets[id].widget.set_content_size(rect.size(), extent) {
            break;
        }
    }
}

/// Gives a page control its children's tab captions and shows only the active page. Returns
/// the active page's widget.
pub(crate) fn sync_pages<M: 'static>(
    widgets: &mut SlotMap<WidgetId, WidgetEntry<M>>,
    id: WidgetId,
) -> Option<WidgetId> {
    let children = widgets.get(id)?.children.clone();
    let pages: Vec<(WidgetId, String)> = children
        .iter()
        .filter_map(|c| Some((*c, widgets.get(*c)?.widget.tab_caption()?)))
        .collect();
    if pages.is_empty() {
        return None;
    }
    let captions = pages.iter().map(|(_, caption)| caption.clone()).collect();
    let active = widgets.get_mut(id)?.widget.set_tab_captions(captions)?;
    for (i, (page, _)) in pages.iter().enumerate() {
        if let Some(entry) = widgets.get_mut(*page) {
            entry.widget.base_mut().visible = i == active;
        }
    }
    pages.get(active).map(|(page, _)| *page)
}

fn with_width(rect: Rect, size: Size) -> Rect {
    Rect::new(rect.x, rect.y, size.width, rect.height)
}

fn with_height(rect: Rect, size: Size) -> Rect {
    Rect::new(rect.x, rect.y, rect.width, size.height)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        app::Ui,
        widget::{Anchors, Constraints, Handle},
        widgets::{Label, Panel},
    };

    fn ui() -> Ui<()> {
        Ui::new(None)
    }

    fn rect<W: crate::Widget<()>>(ui: &Ui<()>, handle: Handle<W>) -> Rect {
        ui.widgets[handle.id].rect
    }

    #[test]
    fn align_takes_space_in_order_and_client_fills_the_rest() {
        let mut ui = ui();
        let mut form = ui.form().size(208, 127); // client 200 × 100
        let client = form.add(Panel::new().align(Align::Client));
        let top = form.add(Panel::new().bounds(0, 0, 10, 20).align(Align::Top));
        let left = form.add(Panel::new().bounds(0, 0, 30, 10).align(Align::Left));
        let bottom = form.add(Panel::new().bounds(0, 0, 10, 15).align(Align::Bottom));
        let id = form.id();
        ui.layout(id);
        assert_eq!(rect(&ui, top), Rect::new(0, 0, 200, 20));
        assert_eq!(rect(&ui, bottom), Rect::new(0, 85, 200, 15));
        assert_eq!(rect(&ui, left), Rect::new(0, 20, 30, 65));
        assert_eq!(rect(&ui, client), Rect::new(30, 20, 170, 65));
    }

    #[test]
    fn hidden_aligned_widgets_take_no_space() {
        let mut ui = ui();
        let mut form = ui.form().size(208, 127);
        form.add(
            Panel::new()
                .bounds(0, 0, 10, 20)
                .align(Align::Top)
                .visible(false),
        );
        let client = form.add(Panel::new().align(Align::Client));
        let id = form.id();
        ui.layout(id);
        assert_eq!(rect(&ui, client), Rect::new(0, 0, 200, 100));
    }

    #[test]
    fn children_are_positioned_inside_their_parent() {
        let mut ui = ui();
        let mut form = ui.form().size(208, 127);
        let panel = form.add(Panel::new().bounds(10, 10, 100, 50));
        let child = form.add_to(panel, Panel::new().bounds(5, 6, 20, 10));
        let filler = form.add_to(panel, Panel::new().align(Align::Client));
        let id = form.id();
        ui.layout(id);
        assert_eq!(rect(&ui, child), Rect::new(15, 16, 20, 10));
        // The panel's single-pixel bevel is outside the aligned area.
        assert_eq!(rect(&ui, filler), Rect::new(11, 11, 98, 48));
    }

    #[test]
    fn anchors_inside_an_aligned_container_follow_it() {
        let mut ui = ui();
        let mut form = ui.form().size(208, 127);
        let panel = form.add(Panel::new().align(Align::Client));
        let button = form.add_to(
            panel,
            Panel::new()
                .bounds(150, 70, 40, 20)
                .anchors(Anchors::RIGHT | Anchors::BOTTOM),
        );
        let id = form.id();
        ui.layout(id);
        assert_eq!(rect(&ui, button), Rect::new(150, 70, 40, 20));
        ui.layout_at(id, Size::new(300, 150));
        assert_eq!(rect(&ui, button), Rect::new(250, 120, 40, 20));
    }

    #[test]
    fn set_bounds_takes_the_current_size_as_reference() {
        let mut ui = ui();
        let mut form = ui.form().size(208, 127);
        let panel = form.add(
            Panel::new()
                .bounds(150, 70, 40, 20)
                .anchors(Anchors::RIGHT | Anchors::BOTTOM),
        );
        let id = form.id();
        ui.layout_at(id, Size::new(300, 150));
        ui[panel].set_bounds(10, 10, 40, 20);
        ui.layout_at(id, Size::new(300, 150));
        assert_eq!(rect(&ui, panel), Rect::new(10, 10, 40, 20));
        ui.layout_at(id, Size::new(310, 150));
        assert_eq!(rect(&ui, panel), Rect::new(20, 10, 40, 20));
    }

    #[test]
    fn constraints_limit_stretching() {
        let mut ui = ui();
        let mut form = ui.form().size(208, 127);
        let panel = form.add(
            Panel::new()
                .bounds(0, 0, 100, 20)
                .anchors(Anchors::LEFT | Anchors::RIGHT | Anchors::TOP)
                .constraints(Constraints {
                    max_width: 120,
                    ..Constraints::default()
                }),
        );
        let id = form.id();
        ui.layout(id);
        ui.layout_at(id, Size::new(400, 100));
        assert_eq!(rect(&ui, panel).width, 120);
    }

    #[test]
    fn auto_size_uses_the_preferred_size() {
        let mut ui = ui();
        ui.set_font(crate::text::tiny_font());
        let mut form = ui.form().size(208, 127);
        let label = form.add(Label::new("AA").bounds(10, 10, 100, 50));
        let fixed = form.add(Label::new("AA").bounds(10, 30, 100, 50).auto_size(false));
        let id = form.id();
        ui.layout(id);
        assert_eq!(rect(&ui, label), Rect::new(10, 10, 6, 4));
        assert_eq!(rect(&ui, fixed), Rect::new(10, 30, 100, 50));
    }
}
