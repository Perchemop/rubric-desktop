//! Domain tests: geometry, measurements, hit testing, serialization round-trips.

use rubric::data::DataError;
use rubric::domain::{
    geom::{angle_degrees, path_length, polygon_area},
    style::palette,
    units::MeasureUnit,
    Document, Markup, MarkupGeometry, MarkupKind, Page, Project, Pt, Rect, ReviewStatus, Scale,
    CURRENT_SCHEMA_VERSION,
};
use rubric::{load_project, save_project};

fn foot_scale() -> Scale {
    Scale::new(MeasureUnit::Foot, 1.0 / 72.0)
}

#[test]
fn document_lifecycle() {
    let mut doc = Document::empty("Spec Sheet");
    assert_eq!(doc.page_count(), 1);
    doc.add_page(Page::letter(1));
    assert_eq!(doc.page_count(), 2);
    assert_eq!(doc.primary_page().unwrap().width, 595.28); // A4 first; but letter added
    doc.remove_page(0);
    assert_eq!(doc.page_count(), 1);
    assert_eq!(doc.primary_page().unwrap().width, 612.0);
}

#[test]
fn markup_serialization_roundtrip() {
    let geom = MarkupGeometry::Segment {
        a: Pt::new(0.0, 0.0),
        b: Pt::new(100.0, 0.0),
    };
    let m = Markup::new(0, MarkupKind::MeasureLength, geom, "reviewer");
    let json = serde_json::to_string(&m).expect("json");
    let m2: Markup = serde_json::from_str(&json).expect("from_json");
    assert_eq!(m.kind, m2.kind);
    assert_eq!(m.page, m2.page);
    assert_eq!(m.bounds(), m2.bounds());
}

#[test]
fn geometry_calculations() {
    let pts = vec![
        Pt::new(0.0, 0.0),
        Pt::new(72.0, 0.0),
        Pt::new(72.0, 72.0),
        Pt::new(0.0, 72.0),
    ];
    assert!((path_length(&pts) - 216.0).abs() < 1e-4);
    assert!((polygon_area(&pts) - 5184.0).abs() < 1e-4);
    let ang = angle_degrees(Pt::new(0.0, 0.0), Pt::new(1.0, 0.0), Pt::new(1.0, 1.0));
    assert!((ang - 90.0).abs() < 1e-3);
}

#[test]
fn measure_length_and_radius() {
    let mut mlen = Markup::new(
        0,
        MarkupKind::MeasureLength,
        MarkupGeometry::Segment {
            a: Pt::new(0.0, 0.0),
            b: Pt::new(144.0, 0.0),
        },
        "t",
    );
    mlen.recompute_measurement(foot_scale());
    // 144 pt = 2 ft
    assert!((mlen.measurement.unwrap().value - 2.0).abs() < 1e-6);
    let mut mr = Markup::new(
        0,
        MarkupKind::MeasureRadius,
        MarkupGeometry::Segment {
            a: Pt::new(0.0, 0.0),
            b: Pt::new(144.0, 0.0),
        },
        "t",
    );
    mr.recompute_measurement(foot_scale());
    assert!((mr.measurement.unwrap().value - 1.0).abs() < 1e-6); // half
}

#[test]
fn review_status_and_style_defaults() {
    let m = Markup::new(
        0,
        MarkupKind::Highlight,
        MarkupGeometry::Bounds(Rect::new(0.0, 0.0, 10.0, 10.0)),
        "a",
    );
    assert_eq!(m.status, ReviewStatus::Open);
    assert_eq!(m.style.stroke, palette::YELLOW);
}

#[test]
fn project_save_load_roundtrip() {
    let mut proj = Project::new("Test Project");
    let mut doc = Document::empty("Doc1");
    let m = Markup::new(
        0,
        MarkupKind::Rectangle,
        MarkupGeometry::Bounds(Rect::new(0.0, 0.0, 50.0, 40.0)),
        "a",
    );
    doc.add_markup(m);
    proj.add_document(doc);
    let json = serde_json::to_string_pretty(&proj).expect("ser");
    let proj2: Project = serde_json::from_str(&json).expect("de");
    assert_eq!(proj2.name, "Test Project");
    assert_eq!(proj2.documents.len(), 2);
    assert_eq!(proj2.active_document, 1);
}

#[test]
fn schema_version_roundtrips_and_defaults_to_current() {
    let proj = Project::new("Versioned");
    assert_eq!(proj.schema_version, CURRENT_SCHEMA_VERSION);
    let json = serde_json::to_string_pretty(&proj).expect("ser");
    assert!(
        json.contains("\"schema_version\""),
        "the field must be written: {json}"
    );
    let back: Project = serde_json::from_str(&json).expect("de");
    assert_eq!(back.schema_version, CURRENT_SCHEMA_VERSION);
}

#[test]
fn project_with_newer_schema_version_is_refused_on_disk() {
    let path = temp_project_path("schema_newer");
    let mut proj = Project::new("Future");
    proj.schema_version = CURRENT_SCHEMA_VERSION + 1;
    save_project(&proj, &path).expect("save");
    let err = load_project(&path).expect_err("must refuse a newer schema");
    assert!(
        matches!(err, DataError::UnsupportedSchema { .. }),
        "got {err:?}"
    );
    let _ = std::fs::remove_file(&path);
}

fn rect_markup() -> Markup {
    Markup::new(
        0,
        MarkupKind::Rectangle,
        MarkupGeometry::Bounds(Rect::new(0.0, 0.0, 50.0, 40.0)),
        "a",
    )
}

#[test]
fn legacy_project_without_layer_data_loads_default_layer() {
    let mut proj = Project::new("Legacy");
    let mut doc = Document::empty("Doc");
    doc.add_markup(rect_markup());
    proj.add_document(doc);

    let mut value = serde_json::to_value(&proj).expect("json");
    let docs = value
        .get_mut("documents")
        .and_then(serde_json::Value::as_array_mut)
        .expect("documents");
    for doc in docs {
        let obj = doc.as_object_mut().expect("document");
        obj.remove("layers");
        if let Some(markups) = obj
            .get_mut("markups")
            .and_then(serde_json::Value::as_array_mut)
        {
            for markup in markups {
                if let Some(markup) = markup.as_object_mut() {
                    markup.remove("layer_id");
                }
            }
        }
    }

    let loaded: Project = serde_json::from_value(value).expect("deserialize legacy");
    let active = loaded.active().expect("active document");
    assert_eq!(active.layers.len(), 1);
    let default = active.default_layer_id();
    assert_eq!(active.markups.len(), 1);
    assert_eq!(active.markups[0].layer_id, None);
    assert_eq!(active.layer_id_for(&active.markups[0]), Some(default));
    assert_eq!(active.markups_on_layer(default).len(), 1);
}

#[test]
fn project_layers_and_membership_roundtrip() {
    let mut proj = Project::new("Layered");
    let layer = {
        let doc = proj.active_mut().expect("active document");
        let id = doc.add_layer("Markups");
        doc.set_layer_locked(id, true);
        doc.add_markup(rect_markup().with_layer(id));
        id
    };

    let json = serde_json::to_string_pretty(&proj).expect("ser");
    let back: Project = serde_json::from_str(&json).expect("de");
    let doc = back.active().expect("active document");
    assert_eq!(doc.layers.len(), 2);
    assert_eq!(doc.layer(layer).map(|l| l.locked), Some(true));
    assert_eq!(doc.markups_on_layer(layer).len(), 1);
    assert!(
        doc.is_markup_visible(&doc.markups[0]),
        "locked stays visible"
    );
    assert!(!doc.is_markup_editable(&doc.markups[0]));
}

fn temp_project_path(tag: &str) -> std::path::PathBuf {
    std::env::temp_dir().join(format!(
        "rubric_project_test_{}_{}_{:?}.rubric.json",
        std::process::id(),
        tag,
        std::thread::current().id()
    ))
}

#[test]
fn from_pdf_pages_default_to_paper_scale_calibration() {
    let project = Project::from_pdf(
        "Site Plan",
        "plans/site.pdf",
        &[(612.0, 792.0), (595.28, 841.89)],
    );

    let document = &project.documents[0];
    assert_eq!(document.pages.len(), 2);
    for (index, page) in document.pages.iter().enumerate() {
        assert_eq!(page.index, index, "page keeps its document-order index");
        assert_eq!(page.rotation, 0);
        // `from_pdf` must leave a real paper-space calibration: 1 pt = 1 pt.
        assert_eq!(page.scale, Scale::PAPER, "page {index} scale");
        assert_eq!(page.scale.unit, MeasureUnit::Point);
        assert_eq!(page.scale.units_per_point, 1.0);
    }
}

#[test]
fn from_pdf_project_with_markup_survives_save_load_on_disk() {
    let mut project = Project::from_pdf(
        "Site Plan",
        "plans/site.pdf",
        &[(612.0, 792.0), (595.28, 841.89)],
    );
    project
        .active_mut()
        .expect("active document")
        .add_markup(rect_markup());

    let path = temp_project_path("from_pdf_roundtrip");
    save_project(&project, &path).expect("save project");
    let loaded = load_project(&path).expect("load project");
    let _ = std::fs::remove_file(&path);

    // Whole-project equality: ids, timestamps, pages, scale, source_pdf and
    // the markup all survive the on-disk JSON roundtrip.
    assert_eq!(loaded, project);

    // Field-wise checks for clearer failure messages on regressions.
    assert_eq!(loaded.source_pdf.as_deref(), Some("plans/site.pdf"));
    assert_eq!(loaded.name, "Site Plan");
    let document = loaded.active().expect("active document");
    assert_eq!(document.source_path.as_deref(), Some("plans/site.pdf"));
    assert_eq!(document.page_count(), 2);
    assert_eq!(document.pages[0].index, 0);
    assert_eq!(document.pages[0].width, 612.0);
    assert_eq!(document.pages[0].height, 792.0);
    assert_eq!(document.pages[0].scale, Scale::PAPER);
    assert_eq!(document.pages[1].index, 1);
    assert!((document.pages[1].width - 595.28).abs() < 1e-3);
    assert!((document.pages[1].height - 841.89).abs() < 1e-3);
    assert_eq!(document.pages[1].scale, Scale::PAPER);
    assert_eq!(document.markups.len(), 1);
    assert_eq!(document.markups[0].kind, MarkupKind::Rectangle);
    assert_eq!(document.markups[0].page, 0);
}

#[test]
fn markup_list_filter_and_sort_from_document() {
    use rubric::domain::{MarkupList, MarkupListFilter, MarkupListSort};

    let mut doc = Document::empty("Review");
    doc.add_page(Page::a4(1));
    let mut approved = Markup::new(
        0,
        MarkupKind::Highlight,
        MarkupGeometry::Bounds(Rect::new(0.0, 0.0, 10.0, 10.0)),
        "Alice",
    );
    approved.status = ReviewStatus::Approved;
    doc.add_markup(approved);
    doc.add_markup(Markup::new(
        1,
        MarkupKind::Rectangle,
        MarkupGeometry::Bounds(Rect::new(5.0, 5.0, 10.0, 10.0)),
        "Bob",
    ));

    let list = MarkupList::from_document(&doc);
    assert_eq!(list.rows.len(), 2);

    let mut filter = MarkupListFilter::default();
    filter.statuses = Some([ReviewStatus::Open].into_iter().collect());
    assert_eq!(list.filter(&filter).rows.len(), 1);
    assert_eq!(list.filter(&filter).rows[0].author, "Bob");

    let mut sorted = list.rows.clone();
    MarkupListSort::PageAsc.apply(&mut sorted);
    assert_eq!(sorted[0].page, 0);

    // Serde round trip through the re-exported type.
    let json = serde_json::to_string(&list).unwrap();
    let back: MarkupList = serde_json::from_str(&json).unwrap();
    assert_eq!(list, back);
}

#[test]
fn diff_documents_reports_add_remove_change() {
    use rubric::domain::diff_documents;
    use uuid::Uuid;

    let mut a = Document::empty("A");
    let mut highlight = Markup::new(
        0,
        MarkupKind::Highlight,
        MarkupGeometry::Bounds(Rect::new(0.0, 0.0, 10.0, 10.0)),
        "Alice",
    );
    highlight.id = Uuid::from_u128(1);
    a.add_markup(highlight);

    let mut b = Document::empty("B");
    b.add_page(Page::a4(1));
    let mut reviewed = Markup::new(
        0,
        MarkupKind::Highlight,
        MarkupGeometry::Bounds(Rect::new(0.0, 0.0, 10.0, 10.0)),
        "Alice",
    );
    reviewed.id = Uuid::from_u128(1);
    reviewed.status = ReviewStatus::Approved;
    b.add_markup(reviewed);
    let mut fresh = Markup::new(
        1,
        MarkupKind::Rectangle,
        MarkupGeometry::Bounds(Rect::new(0.0, 0.0, 5.0, 5.0)),
        "Bob",
    );
    fresh.id = Uuid::from_u128(2);
    b.add_markup(fresh);

    let diff = diff_documents(&a, &b);
    assert_eq!(diff.added.len(), 1, "the page-1 rectangle is new");
    assert_eq!(diff.added[0].id, Uuid::from_u128(2));
    assert_eq!(diff.removed.len(), 0);
    assert_eq!(diff.changed.len(), 1, "status changed on the highlight");
    assert_eq!(diff.changed[0].id, Uuid::from_u128(1));
    assert_eq!(
        diff.changed[0].after.as_ref().unwrap().status,
        ReviewStatus::Approved
    );
    assert_eq!(diff.total_changes(), 2);
}

#[test]
fn style_preset_apply_and_roundtrip() {
    use rubric::domain::StylePreset;

    let mut source = Markup::new(
        0,
        MarkupKind::Highlight,
        MarkupGeometry::Bounds(Rect::new(0.0, 0.0, 1.0, 1.0)),
        "Carol",
    );
    source.style = source.style.with_stroke(palette::GREEN);

    let preset = StylePreset::from_markup(&source, "Keep");
    let mut target = Markup::new(
        0,
        MarkupKind::Rectangle,
        MarkupGeometry::Bounds(Rect::new(2.0, 2.0, 1.0, 1.0)),
        "David",
    );
    preset.apply_to(&mut target);
    assert_eq!(target.style, source.style);
    assert_eq!(target.status, source.status);

    let json = serde_json::to_string(&preset).unwrap();
    let back: StylePreset = serde_json::from_str(&json).unwrap();
    assert_eq!(preset, back);
}

#[test]
fn remove_page_keeps_and_shifts_later_page_markups() {
    let mut doc = Document::empty("Doc");
    doc.add_page(Page::letter(1));
    doc.add_page(Page::legal(2));
    let mut on_removed = Markup::new(
        0,
        MarkupKind::Highlight,
        MarkupGeometry::Bounds(Rect::new(0.0, 0.0, 1.0, 1.0)),
        "a",
    );
    let mut on_middle = Markup::new(
        1,
        MarkupKind::Note,
        MarkupGeometry::Bounds(Rect::new(0.0, 0.0, 1.0, 1.0)),
        "b",
    );
    let mut on_last = Markup::new(
        2,
        MarkupKind::Rectangle,
        MarkupGeometry::Bounds(Rect::new(0.0, 0.0, 1.0, 1.0)),
        "c",
    );
    on_removed.page = 0;
    on_middle.page = 1;
    on_last.page = 2;
    let (removed_id, middle_id, last_id) = (on_removed.id, on_middle.id, on_last.id);
    for m in [on_removed, on_middle, on_last] {
        doc.add_markup(m);
    }

    doc.remove_page(0);

    assert_eq!(doc.page_count(), 2);
    assert!(
        doc.find_markup(removed_id).is_none(),
        "the removed page's markups go with it"
    );
    assert!(
        doc.find_markup(middle_id).is_some() && doc.find_markup(last_id).is_some(),
        "no markup on a later page is lost"
    );
    // Survivors shift up with the renumbering instead of being re-pointed
    // onto the wrong page.
    let pages: Vec<usize> = doc.markups.iter().map(|m| m.page).collect();
    assert_eq!(pages, vec![0, 1]);
    assert_eq!(doc.markups_on_page(0).len(), 1);
    assert_eq!(doc.markups_on_page(1).len(), 1);
}

#[test]
fn diff_documents_detects_layer_move() {
    use rubric::domain::diff_documents;
    use uuid::Uuid;

    let mut a = Document::empty("A");
    let layer = a.add_layer("Notes");
    let mut original = Markup::new(
        0,
        MarkupKind::Highlight,
        MarkupGeometry::Bounds(Rect::new(0.0, 0.0, 10.0, 10.0)),
        "Alice",
    );
    original.id = Uuid::from_u128(1);
    a.add_markup(original);

    let mut b = Document::empty("B");
    let mut moved = Markup::new(
        0,
        MarkupKind::Highlight,
        MarkupGeometry::Bounds(Rect::new(0.0, 0.0, 10.0, 10.0)),
        "Alice",
    );
    moved.id = Uuid::from_u128(1);
    moved.layer_id = Some(layer);
    b.add_markup(moved);

    let diff = diff_documents(&a, &b);
    assert_eq!(
        diff.changed.len(),
        1,
        "moving a markup between layers must not read as no change"
    );
    assert_eq!(diff.changed[0].before.as_ref().unwrap().layer_id, None);
    assert_eq!(
        diff.changed[0].after.as_ref().unwrap().layer_id,
        Some(layer)
    );
}

#[test]
fn style_preset_never_captures_or_imposes_lock() {
    use rubric::domain::StylePreset;

    let mut locked_source = Markup::new(
        0,
        MarkupKind::Highlight,
        MarkupGeometry::Bounds(Rect::new(0.0, 0.0, 1.0, 1.0)),
        "Carol",
    );
    locked_source.locked = true;
    let preset = StylePreset::from_markup(&locked_source, "From Locked");
    assert!(!preset.locked, "lock state is not style");

    // An unlocked target is styled but never locked by the preset.
    let mut target = Markup::new(
        0,
        MarkupKind::Rectangle,
        MarkupGeometry::Bounds(Rect::new(2.0, 2.0, 1.0, 1.0)),
        "David",
    );
    preset.apply_to(&mut target);
    assert!(!target.locked, "a preset must not impose lock state");

    // A locked target is skipped entirely, like `Document::apply_style_to`.
    let mut locked_target = Markup::new(
        0,
        MarkupKind::Rectangle,
        MarkupGeometry::Bounds(Rect::new(3.0, 3.0, 1.0, 1.0)),
        "Eve",
    );
    locked_target.locked = true;
    let before_style = locked_target.style;
    let before_modified = locked_target.modified;
    preset.apply_to(&mut locked_target);
    assert_eq!(locked_target.style, before_style);
    assert!(locked_target.locked);
    assert_eq!(
        locked_target.modified, before_modified,
        "a locked target must not be touched"
    );
}

#[test]
fn markup_list_filters_fold_case_beyond_ascii() {
    use rubric::domain::{MarkupList, MarkupListFilter};

    let mut doc = Document::empty("Review");
    let mut m = Markup::new(
        0,
        MarkupKind::Note,
        MarkupGeometry::Bounds(Rect::new(0.0, 0.0, 1.0, 1.0)),
        "José",
    );
    m.subject = "Änderung".to_string();
    doc.add_markup(m);

    let list = MarkupList::from_document(&doc);
    let mut filter = MarkupListFilter::default();
    filter.authors = Some(["josé".to_string()].into_iter().collect());
    assert_eq!(
        list.filter(&filter).rows.len(),
        1,
        "é folds case-insensitively (ASCII-only folding would miss it)"
    );

    let mut filter = MarkupListFilter::default();
    filter.subjects = Some(["änderung".to_string()].into_iter().collect());
    assert_eq!(
        list.filter(&filter).rows.len(),
        1,
        "Ä folds to ä via Unicode lowercase"
    );
}

#[test]
fn image_stamp_resize_bounds_aspect_locked_without_shift() {
    let mut m = Markup::new(
        0,
        MarkupKind::Stamp,
        MarkupGeometry::Bounds(Rect::new(0.0, 0.0, 100.0, 50.0)),
        "tester",
    );
    m.stamp_image = Some(egui::ColorImage::new(
        [10, 5],
        vec![egui::Color32::WHITE; 50],
    ));

    let changed = m.resize_bounds(Corner::BottomRight, Pt::new(200.0, 200.0), false);
    assert!(changed);
    let bounds = m.bounds();
    assert!((bounds.w - 200.0).abs() < 1e-3, "width should be 200");
    assert!(
        (bounds.h - 100.0).abs() < 1e-3,
        "height should be 100 (aspect locked)"
    );
}

#[test]
fn image_stamp_resize_bounds_aspect_unlocked_with_shift() {
    let mut m = Markup::new(
        0,
        MarkupKind::Stamp,
        MarkupGeometry::Bounds(Rect::new(0.0, 0.0, 100.0, 50.0)),
        "tester",
    );
    m.stamp_image = Some(egui::ColorImage::new(
        [10, 5],
        vec![egui::Color32::WHITE; 50],
    ));

    let changed = m.resize_bounds(Corner::BottomRight, Pt::new(200.0, 200.0), true);
    assert!(changed);
    let bounds = m.bounds();
    assert!((bounds.w - 200.0).abs() < 1e-3, "width should be 200");
    assert!(
        (bounds.h - 200.0).abs() < 1e-3,
        "height should be 200 (aspect unlocked)"
    );
}

#[test]
fn non_image_stamp_resize_bounds_unaffected_by_shift() {
    let mut m = Markup::new(
        0,
        MarkupKind::Rectangle,
        MarkupGeometry::Bounds(Rect::new(0.0, 0.0, 100.0, 50.0)),
        "tester",
    );

    let changed = m.resize_bounds(Corner::BottomRight, Pt::new(200.0, 200.0), false);
    assert!(changed);
    let bounds = m.bounds();
    assert!((bounds.w - 200.0).abs() < 1e-3);
    assert!((bounds.h - 200.0).abs() < 1e-3);
}

#[test]
fn image_stamp_resize_bounds_all_corners_aspect_locked() {
    let corners = [
        Corner::TopLeft,
        Corner::TopRight,
        Corner::BottomLeft,
        Corner::BottomRight,
    ];
    for corner in corners {
        let mut m = Markup::new(
            0,
            MarkupKind::Stamp,
            MarkupGeometry::Bounds(Rect::new(0.0, 0.0, 100.0, 50.0)),
            "tester",
        );
        m.stamp_image = Some(egui::ColorImage::new(
            [10, 5],
            vec![egui::Color32::WHITE; 50],
        ));

        let target = match corner {
            Corner::TopLeft => Pt::new(-100.0, -100.0),
            Corner::TopRight => Pt::new(200.0, -100.0),
            Corner::BottomLeft => Pt::new(-100.0, 200.0),
            Corner::BottomRight => Pt::new(200.0, 200.0),
        };

        let changed = m.resize_bounds(corner, target, false);
        assert!(changed, "resize should succeed for {:?}", corner);

        let bounds = m.bounds();
        let aspect = bounds.w / bounds.h;
        assert!(
            (aspect - 2.0).abs() < 1e-3,
            "aspect locked for {:?}: got {}",
            corner,
            aspect
        );
    }
}
