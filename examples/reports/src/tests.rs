//! The report designer driven through the harness: band geometry, placing and editing
//! components, pagination and the preview navigation, the settings dialog and the snapshots.

use bevel::{Point, testing::Harness};

use super::{BandKind, Msg, Reports, Selection};

fn harness() -> Harness<Reports> {
    let mut h = Harness::new(1140, 740).expect("a GPU adapter");
    h.send(Msg::Ignore);
    h
}

fn page_point(h: &Harness<Reports>, point: Point) -> Point {
    let rect = h
        .widget_rect(h.app().page)
        .expect("the design page is shown");
    Point::new(rect.x + point.x, rect.y + point.y)
}

fn band_point(h: &Harness<Reports>, band: BandKind) -> Point {
    let rect = h.app().band_rect(band.index());
    page_point(h, Point::new(rect.x + 20, rect.y + 20))
}

#[test]
fn bands_stack_from_the_top_margin_to_the_printable_width() {
    let h = harness();
    let app = h.app();
    let printable = app.settings.printable();
    for (index, band) in app.bands.iter().enumerate() {
        assert_eq!(app.band_rect(index).width, printable.width);
        assert_eq!(app.band_rect(index).height, band.height);
    }
    assert_eq!(
        app.band_rect(BandKind::PageHeader.index()).y,
        50 + app.settings.margin_px().1
    );
    let detail = app.band_rect(BandKind::Detail.index());
    let group = app.band_rect(BandKind::GroupFooter.index());
    assert_eq!(group.y, detail.bottom());
    assert_eq!(
        app.band_rect(BandKind::PageFooter.index()).x,
        app.band_rect(BandKind::PageHeader.index()).x
    );
}

#[test]
fn places_a_label_on_the_detail_band_and_moves_and_resizes_it() {
    let mut h = harness();
    let detail = BandKind::Detail.index();
    let before = h.app().bands[detail].components.len();
    h.send(Msg::PickTool(Some(super::Kind::Label)));
    let point = band_point(&h, BandKind::Detail);
    h.click(point);
    assert_eq!(h.app().bands[detail].components.len(), before + 1);
    assert!(matches!(h.app().selection, Selection::Component(b, _) if b == detail));
    assert!(h.app().pending_tool.is_none());

    let component = h.app().bands[detail].components.last().unwrap();
    let name = component.name.clone();
    assert!(name.starts_with("Label"));
    let rect = h.app().comp_rect(detail, before);
    let corner = page_point(&h, Point::new(rect.right() - 2, rect.bottom() - 2));
    let bigger = page_point(&h, Point::new(rect.right() + 16, rect.bottom() + 8));
    h.drag(corner, bigger);
    let after = &h.app().bands[detail].components[before];
    assert!(after.width > rect.width);
    assert!(after.height > rect.height);

    let rect = h.app().comp_rect(detail, before);
    let centre = page_point(
        &h,
        Point::new(rect.x + rect.width / 2, rect.y + rect.height / 2),
    );
    let moved = page_point(
        &h,
        Point::new(rect.x + rect.width / 2 + 32, rect.y + rect.height / 2),
    );
    h.drag(centre, moved);
    let after = &h.app().bands[detail].components[before];
    assert_eq!(after.left, rect.x - h.app().band_rect(detail).x + 32);
    assert_eq!(after.top, rect.y - h.app().band_rect(detail).y);
}

#[test]
fn binds_a_db_field_and_resolves_it_in_the_detail() {
    let mut h = harness();
    let detail = BandKind::Detail.index();
    let customer = h.app().find_component(detail, "CustomerField").unwrap();
    let rect = h.app().comp_rect(detail, customer);
    h.click(page_point(
        &h,
        Point::new(rect.x + rect.width / 2, rect.y + rect.height / 2),
    ));
    h.send(Msg::PropertyChanged(
        super::prop::DATA_FIELD,
        bevel::Value::Text("Amount".into()),
    ));
    assert_eq!(h.app().bands[detail].components[customer].data, "Amount");
    let rows = super::orders();
    assert_eq!(
        super::field_value(&rows[0], "Amount"),
        super::money(rows[0].amount)
    );
    assert_eq!(
        super::field_value(&rows[0], &h.app().bands[detail].components[customer].data),
        super::money(rows[0].amount)
    );
}

#[test]
fn preview_paginates_group_headers_footers_and_the_summary() {
    let mut h = harness();
    h.send(Msg::Preview);
    let app = h.app();
    let pages = app.pages.clone();
    assert!(pages.len() >= 3, "got {} pages", pages.len());
    let kinds: Vec<super::FlowKind> = pages
        .iter()
        .flat_map(|p| p.items.iter().map(|i| i.kind))
        .collect();
    let title = kinds
        .iter()
        .filter(|k| **k == super::FlowKind::Title)
        .count();
    assert_eq!(title, 1);
    let headers = kinds
        .iter()
        .filter(|k| matches!(k, super::FlowKind::GroupHeader(_)))
        .count();
    let footers = kinds
        .iter()
        .filter(|k| matches!(k, super::FlowKind::GroupFooter(_)))
        .count();
    assert_eq!(headers, 4);
    assert_eq!(footers, 4);
    let rows = kinds
        .iter()
        .filter(|k| matches!(k, super::FlowKind::Detail(_)))
        .count();
    assert_eq!(rows, 40);
    assert!(
        pages
            .last()
            .unwrap()
            .items
            .iter()
            .any(|i| i.kind == super::FlowKind::Summary)
    );
    assert_eq!(app.preview.as_ref().unwrap().page, 0);
}

#[test]
fn next_last_and_prior_move_between_preview_pages() {
    let mut h = harness();
    h.send(Msg::Preview);
    let total = h.app().pages.len();
    h.send(Msg::PreviewGo(super::PreviewNav::Next));
    assert_eq!(h.app().preview.as_ref().unwrap().page, 1);
    h.send(Msg::PreviewGo(super::PreviewNav::Last));
    assert_eq!(h.app().preview.as_ref().unwrap().page, total - 1);
    h.send(Msg::PreviewGo(super::PreviewNav::Next));
    assert_eq!(h.app().preview.as_ref().unwrap().page, total - 1);
    h.send(Msg::PreviewGo(super::PreviewNav::First));
    assert_eq!(h.app().preview.as_ref().unwrap().page, 0);
    h.send(Msg::PreviewGo(super::PreviewNav::Prior));
    assert_eq!(h.app().preview.as_ref().unwrap().page, 0);
}

#[test]
fn landscape_orientation_flips_the_page_and_the_printable_area() {
    let mut h = harness();
    let before = h.app().settings.page_size();
    let width = h.app().band_rect(0).width;
    h.send(Msg::SettingsOpen);
    let landscape = h.app().settings_dialog.as_ref().unwrap().landscape;
    h.click_widget(landscape);
    h.send(Msg::SettingsOk);
    h.render();
    let after = h.app().settings.page_size();
    assert_eq!(after.width, before.height);
    assert_eq!(after.height, before.width);
    assert_ne!(h.app().band_rect(0).width, width);
    assert!(h.app().settings_dialog.is_none());
}

#[test]
fn margins_move_the_bands_printable_area() {
    let mut h = harness();
    let before = h.app().band_rect(0).x;
    h.send(Msg::SettingsOpen);
    h.send(Msg::SettingsMargin(super::Margin::Left, 25));
    h.send(Msg::SettingsOk);
    h.render();
    assert_eq!(h.app().settings.margins.left, 25);
    assert!(h.app().band_rect(0).x > before);
}

#[test]
fn property_edits_change_the_band_and_the_component_geometry() {
    let mut h = harness();
    let detail = BandKind::Detail.index();
    h.send(Msg::PropertyChanged(
        super::prop::HEIGHT,
        bevel::Value::Integer(72),
    ));
    assert_eq!(h.app().bands[detail].height, 72);
    let group = h.app().band_rect(BandKind::GroupFooter.index());
    assert_eq!(group.y, h.app().band_rect(detail).bottom());

    let order = h.app().find_component(detail, "OrderNoField").unwrap();
    let rect = h.app().comp_rect(detail, order);
    h.click(page_point(
        &h,
        Point::new(rect.x + rect.width / 2, rect.y + rect.height / 2),
    ));
    h.send(Msg::PropertyChanged(
        super::prop::WIDTH,
        bevel::Value::Integer(140),
    ));
    h.send(Msg::PropertyChanged(
        super::prop::ALIGN,
        bevel::Value::Enum(2),
    ));
    let component = &h.app().bands[detail].components[order];
    assert_eq!(component.width, 140);
    assert_eq!(component.align, bevel::Alignment::Right);
    assert_eq!(h.app().comp_rect(detail, order).width, 140);
}

#[test]
fn the_band_splitter_resizes_a_band_and_pushes_the_bands_below() {
    let mut h = harness();
    let detail = BandKind::Detail.index();
    let before = h.app().bands[detail].height;
    let rect = h.app().band_rect(detail);
    let from = page_point(&h, Point::new(rect.x + 40, rect.bottom() - 1));
    let to = page_point(&h, Point::new(rect.x + 40, rect.bottom() + 15));
    h.drag(from, to);
    assert!(h.app().bands[detail].height > before);
    assert_eq!(
        h.app().band_rect(BandKind::GroupFooter.index()).y,
        h.app().band_rect(detail).bottom()
    );
}

#[test]
fn the_preview_toolbar_button_opens_the_preview_at_the_browser_coordinates() {
    let mut h = harness();
    let rects = h
        .toolbar_button_rects(h.app().std_toolbar)
        .expect("the standard toolbar is shown");
    let preview = rects[super::tool_button::PREVIEW];
    let centre = Point::new(
        preview.x + preview.width / 2,
        preview.y + preview.height / 2,
    );
    assert_eq!(
        centre,
        Point::new(128, 65),
        "tests/web/reports.spec.ts clicks this point"
    );
    h.click(centre);
    assert!(h.app().preview.is_some());
    assert_eq!(h.app().pages.len(), 3);
}

#[test]
fn preview_rules_stay_out_of_every_text_box_on_page_one() {
    let mut h = harness();
    h.send(Msg::Preview);
    let scene = h.app().page_scene(0);
    let boxes: Vec<bevel::Rect> = scene
        .ops
        .iter()
        .filter_map(|op| match op {
            super::SceneOp::Text { rect, .. } => Some(*rect),
            super::SceneOp::Line { .. } => None,
        })
        .collect();
    for op in &scene.ops {
        let super::SceneOp::Line { from, to } = op else {
            continue;
        };
        if from.y != to.y {
            continue;
        }
        let (x0, x1) = (from.x.min(to.x), from.x.max(to.x));
        for line in &boxes {
            let overlaps = x0 < line.right() && x1 > line.x;
            let inside = from.y >= line.y && from.y < line.bottom();
            assert!(
                !(overlaps && inside),
                "rule at y {} crosses a text box {line:?}",
                from.y
            );
        }
    }
}

#[test]
fn preview_renders_the_page_at_100_percent_and_caches_it() {
    let mut h = harness();
    h.send(Msg::Preview);
    let page = h.app().page_size();
    h.send(Msg::PreviewZoom(super::Zoom::OneToOne));
    h.render();
    let cache = h.app().preview.as_ref().unwrap().cache.as_ref().unwrap();
    assert_eq!(cache.scale_milli, 1000);
    assert_eq!(cache.source.width(), page.width as u32);
    assert_eq!(cache.source.height(), page.height as u32);
    assert_eq!(cache.display, page);
    assert_eq!(cache.page_rect.size(), page);
    assert_eq!(cache.page_rect.width, page.width);
    assert!(cache.canvas.width >= page.width + 80);
    assert!(cache.canvas.height >= page.height + 80);
    let pointer = cache.source.rgba().as_ptr();
    let source = cache.source.clone();
    let page_view = h.app().preview.as_ref().unwrap().page_view;
    let rect = h.widget_rect(page_view).expect("the page view is shown");
    let rendered = h.render();
    for y in (0..500).step_by(7) {
        for x in (0..page.width).step_by(11) {
            let page = source.pixel(x as u32, y as u32);
            assert_eq!(
                rendered.pixel((rect.x + x) as u32, (rect.y + y) as u32),
                [page.r, page.g, page.b, page.a],
                "at 100% the preview pixel ({x}, {y}) matches the page raster"
            );
        }
    }
    h.render();
    let again = h.app().preview.as_ref().unwrap().cache.as_ref().unwrap();
    assert_eq!(
        pointer,
        again.source.rgba().as_ptr(),
        "the rendered page stays cached across frames"
    );

    h.send(Msg::PreviewZoom(super::Zoom::Fit));
    h.render();
    let fit = h.app().preview.as_ref().unwrap().cache.as_ref().unwrap();
    assert!(fit.scale_milli < 1000);
    assert!(fit.display.width < page.width);
    assert_eq!(
        fit.source.rgba().as_ptr(),
        pointer,
        "a zoom change reuses the 100% page raster"
    );
}

#[test]
fn preview_opens_maximized_over_the_designer() {
    let mut h = harness();
    h.send(Msg::Preview);
    let form = h.app().preview.as_ref().unwrap().form;
    let rect = h.form_rect(form).expect("the preview is shown");
    assert_eq!(rect, bevel::Rect::new(0, 0, 1140, 740));
}

#[test]
fn renders_the_designer_in_every_theme() {
    let mut h = harness();
    h.assert_snapshot("reports_designer_classic");
    h.send(Msg::Theme(super::ThemeChoice::Xp));
    h.assert_snapshot("reports_designer_xp");
    h.send(Msg::Theme(super::ThemeChoice::Vista));
    h.assert_snapshot("reports_designer_vista");
}

#[test]
fn renders_preview_page_one_and_the_last_page() {
    let mut h = harness();
    h.send(Msg::Preview);
    h.assert_snapshot("reports_preview_classic");
    h.send(Msg::PreviewGo(super::PreviewNav::Last));
    h.assert_snapshot("reports_preview_last_classic");
}

#[test]
fn renders_report_settings_in_classic() {
    let mut h = harness();
    h.send(Msg::SettingsOpen);
    h.assert_snapshot("reports_settings_classic");
}
