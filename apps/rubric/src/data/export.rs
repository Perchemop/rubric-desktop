//! Export helpers for summary reports (spec F-304) and for flattening markups
//! back into PDF files (gap #1: a path from markups to a real PDF).
//!
//! Writing files is a data-layer concern; the domain [`Report`] stays pure.

use std::path::Path;

use crate::data::error::DataError;
use crate::domain::bates::BatesConfig;
use crate::domain::markup::Markup;
use crate::domain::markup_list::MarkupRow;
use crate::domain::report::Report;

/// Write `report` as plain UTF-8 text using [`Report::to_text`].
pub fn write_report_text(path: &Path, report: &Report) -> Result<(), DataError> {
    std::fs::write(path, report.to_text().as_bytes())?;
    Ok(())
}

/// Write `report` as pretty-printed JSON with a trailing newline.
pub fn write_report_json(path: &Path, report: &Report) -> Result<(), DataError> {
    let mut content = serde_json::to_string_pretty(report)?;
    content.push('\n');
    std::fs::write(path, content.as_bytes())?;
    Ok(())
}

/// Flatten one page of a PDF, with its markups, into a new single-page PDF.
///
/// The page named by `page_index` (0-based, in document order) is copied from
/// `source_pdf` into a new PDF: lopdf loads the source, every other page is
/// unlinked from the page tree, unreferenced objects are pruned and object
/// numbers compacted, and the result is saved to `output_path`. Only markups
/// whose [`Markup::page`] equals `page_index` are rendered, as an appended
/// overlay content stream; a page with no markups passes through unchanged.
///
/// The caller decides which markups to pass, so hidden layers stay the
/// caller's choice — the UI passes the page's paint order (what the canvas
/// shows). The source PDF is opened read-only and never modified.
///
/// # Errors
///
/// Returns [`DataError::Pdf`] when the source cannot be opened or parsed,
/// when `page_index` is out of range, when the overlay cannot be appended,
/// or when `output_path` cannot be written.
pub fn export_page_to_pdf(
    source_pdf: &Path,
    page_index: usize,
    output_path: &Path,
    markups: &[Markup],
    bates: &BatesConfig,
) -> Result<(), DataError> {
    let mut doc = lopdf::Document::load(source_pdf)
        .map_err(|e| DataError::Pdf(format!("could not open PDF {}: {e}", source_pdf.display())))?;

    let pages = doc.get_pages();
    let page_count = pages.len();
    // Domain pages are 0-based; lopdf page numbers from get_pages() are 1-based.
    let page_num = u32::try_from(page_index)
        .ok()
        .and_then(|n| n.checked_add(1))
        .ok_or_else(|| {
            DataError::Pdf(format!(
                "page index {page_index} is out of range for {} ({page_count} page(s))",
                source_pdf.display()
            ))
        })?;
    let page_id = *pages.get(&page_num).ok_or_else(|| {
        DataError::Pdf(format!(
            "page index {page_index} is out of range for {} ({page_count} page(s))",
            source_pdf.display()
        ))
    })?;

    // Overlay first, while the captured page object id is still valid: the
    // deletion step below renumbers objects, which would stale any id held
    // across it.
    let page_markups: Vec<&Markup> = markups.iter().filter(|m| m.page == page_index).collect();
    if !page_markups.is_empty() || bates.enabled {
        let font_id = super::pdf::add_base_font_object(&mut doc);
        super::pdf::overlay_page_with_markups(
            &mut doc,
            page_id,
            font_id,
            page_num,
            &page_markups,
            Some(bates),
        )?;
    }

    // Reduce the loaded document to the requested page: `delete_pages`
    // unlinks the other pages from the page tree, `prune_objects` drops their
    // now unreachable content, and `renumber_objects` compacts object numbers
    // so the saved xref table has no gaps.
    let other_pages: Vec<u32> = pages.keys().copied().filter(|&n| n != page_num).collect();
    if !other_pages.is_empty() {
        doc.delete_pages(&other_pages);
        doc.prune_objects();
        doc.renumber_objects();
    }

    doc.save(output_path).map_err(|e| {
        DataError::Pdf(format!("could not save PDF {}: {e}", output_path.display()))
    })?;

    Ok(())
}

/// Flatten every page of a PDF, with its markups, into a new PDF.
///
/// Every page of `source_pdf` is kept in document order; each page that
/// carries markups receives an appended overlay content stream rendering
/// them, and pages without markups pass through unchanged. This is the
/// all-pages form of [`export_page_to_pdf`] and delegates to the shared
/// lopdf overlay writer [`crate::data::pdf::export_pdf_to`].
///
/// # Errors
///
/// Returns [`DataError::Pdf`] when the source cannot be opened or parsed,
/// when an overlay cannot be appended, or when `output_path` cannot be
/// written.
pub fn export_all_pages_to_pdf(
    source_pdf: &Path,
    output_path: &Path,
    markups: &[Markup],
    bates: &BatesConfig,
) -> Result<(), DataError> {
    crate::data::pdf::export_pdf_to(source_pdf, output_path, markups, bates)
}

/// CSV writer following RFC 4180, with OWASP CSV-injection neutralisation
/// (issue #507).
///
/// A field whose first character is a spreadsheet formula trigger (`=`, `+`,
/// `-`, `@`, TAB or CR) is prefixed with a leading apostrophe so Excel and
/// LibreOffice Calc display it as literal text instead of evaluating it.
/// Fields that contain commas, quotes, LF or CR are then quoted with double
/// quotes, interior double quotes doubled.
fn format_csv_field(s: &str) -> String {
    let neutralised = if s.starts_with(['=', '+', '-', '@', '\t', '\r']) {
        format!("'{s}")
    } else {
        s.to_string()
    };
    let needs_quote = neutralised.contains(['"', ',', '\n', '\r']);
    if needs_quote {
        let escaped: String = neutralised.replace('"', "\"\"");
        format!("\"{}\"", escaped)
    } else {
        neutralised
    }
}

/// Write quantity rows as RFC 4180 compliant CSV.
///
/// Columns: Condition,Kind,Unit,Quantity,Items,Height,Notes
/// - Quantity uses full precision with '.' as decimal separator
/// - Height is written as-is for WallSurface conditions, empty otherwise
/// - Notes is quoted if it contains special characters
/// - Uses LF line endings (consistent with platform)
/// - Unassigned row is excluded (spec: "never exported")
pub fn write_quantities_csv(
    path: &Path,
    rows: &[crate::domain::takeoff::QuantityRow],
) -> Result<(), DataError> {
    use std::io::Write;

    let mut content = String::new();

    // Header
    content.push_str("Condition,Kind,Unit,Quantity,Items,Height,Notes\n");

    // Data rows - exclude Unassigned (spec R-20, line 137: "never exported")
    for row in rows {
        // Skip Unassigned row
        if row.condition.name == "Unassigned" && row.condition.id == uuid::Uuid::nil() {
            continue;
        }

        let condition = &row.condition;
        let name = format_csv_field(&condition.name);
        let kind = format_csv_field(condition.kind.label());
        let unit = format_csv_field(row.unit.suffix());
        let quantity = format!("{:.15}", row.total)
            .trim_end_matches('0')
            .trim_end_matches('.')
            .to_string();
        let items = row.item_count.to_string();
        let height_str = if let Some(h) = condition.height {
            let s = format!("{:.15}", h);
            s.trim_end_matches('0').trim_end_matches('.').to_string()
        } else {
            String::new()
        };
        let height = &height_str;
        let notes = if let Some(ref n) = condition.notes {
            format_csv_field(n)
        } else {
            String::new()
        };

        content.push_str(&format!(
            "{},{},{},{},{},{},{}\n",
            name, kind, unit, quantity, items, height, notes
        ));
    }

    // Atomic write: write to temp file then rename
    let tmp = path.with_extension(format!(
        "{}.tmp",
        path.extension()
            .map(|e| e.to_string_lossy().to_string())
            .unwrap_or_default()
    ));

    let write_result = (|| -> Result<(), DataError> {
        let mut file = std::fs::File::create(&tmp)?;
        file.write_all(content.as_bytes())?;
        file.sync_all()?;
        std::fs::rename(&tmp, path)?;
        Ok(())
    })();

    if let Err(e) = write_result {
        let _ = std::fs::remove_file(&tmp);
        return Err(e);
    }

    Ok(())
}

/// Write a project diff as RFC 4180 compliant CSV (v0.8.2 P3).
///
/// Columns: `change,page,kind,author,subject,status_before,status_after,id`
/// - `change` is `added`, `removed`, or `changed`
/// - `status_before`/`status_after` are empty for added/removed rows; for
///   changed rows they carry the before / after review status
/// - Fields containing `"`, `,`, LF or CR are quoted with doubled quotes
/// - Uses LF line endings (consistent with platform)
/// - Atomic write: temp file + rename, mirroring [`write_quantities_csv`],
///   and the temp file is removed on every error path (no partial file)
pub fn write_diff_csv(
    path: &Path,
    diff: &crate::domain::diff::DiffResult,
) -> Result<(), DataError> {
    use std::io::Write;

    let mut content = String::new();

    // Header (spec AC6).
    content.push_str("change,page,kind,author,subject,status_before,status_after,id\n");

    let push_row = |content: &mut String,
                    change: &str,
                    page: usize,
                    kind: &str,
                    author: &str,
                    subject: &str,
                    status_before: &str,
                    status_after: &str,
                    id: uuid::Uuid| {
        content.push_str(&format!(
            "{},{},{},{},{},{},{},{}\n",
            format_csv_field(change),
            page + 1,
            format_csv_field(kind),
            format_csv_field(author),
            format_csv_field(subject),
            format_csv_field(status_before),
            format_csv_field(status_after),
            id
        ));
    };

    for row in &diff.added {
        push_row(
            &mut content,
            "added",
            row.page,
            row.kind.label(),
            &row.author,
            &row.subject,
            "",
            row.status.label(),
            row.id,
        );
    }
    for row in &diff.removed {
        push_row(
            &mut content,
            "removed",
            row.page,
            row.kind.label(),
            &row.author,
            &row.subject,
            row.status.label(),
            "",
            row.id,
        );
    }
    for change in &diff.changed {
        let page = change
            .after
            .as_ref()
            .map(|r| r.page)
            .or_else(|| change.before.as_ref().map(|r| r.page))
            .unwrap_or(0);
        let (kind, author, subject) = match (&change.before, &change.after) {
            (Some(_), Some(a)) => (a.kind.label(), a.author.clone(), a.subject.clone()),
            (Some(b), None) => (b.kind.label(), b.author.clone(), b.subject.clone()),
            (None, Some(a)) => (a.kind.label(), a.author.clone(), a.subject.clone()),
            (None, None) => continue,
        };
        let status_before = change
            .before
            .as_ref()
            .map(|r| r.status.label())
            .unwrap_or("");
        let status_after = change
            .after
            .as_ref()
            .map(|r| r.status.label())
            .unwrap_or("");
        push_row(
            &mut content,
            "changed",
            page,
            kind,
            &author,
            &subject,
            status_before,
            status_after,
            change.id,
        );
    }

    // Atomic write: write to temp file then rename (NFR3), same pattern as
    // write_quantities_csv; the temp sibling is removed on error.
    let tmp = path.with_extension(format!(
        "{}.tmp",
        path.extension()
            .map(|e| e.to_string_lossy().to_string())
            .unwrap_or_default()
    ));

    let write_result = (|| -> Result<(), DataError> {
        let mut file = std::fs::File::create(&tmp)?;
        file.write_all(content.as_bytes())?;
        file.sync_all()?;
        std::fs::rename(&tmp, path)?;
        Ok(())
    })();

    if let Err(e) = write_result {
        let _ = std::fs::remove_file(&tmp);
        return Err(e);
    }

    Ok(())
}

/// Write the Markups List's active filtered view as RFC 4180 compliant CSV
/// (v0.8.3 P2, spec R5 / AC4).
///
/// Columns (unchanged from the previous in-panel writer):
/// `Page,Kind,Author,Subject,Status,Measurement,Comments`
/// - `Page` is written 1-based
/// - `Measurement` is empty for unmeasured rows; measured rows are labelled
///   with the owning page's scale unit and `project`'s precision, exactly as
///   the list shows them
/// - `Comments` joins comment texts with "; "
/// - `rows` must be the caller's already-filtered, already-sorted view: the
///   writer emits exactly those rows in the given order
/// - Fields containing `"`, `,`, LF or CR are quoted with doubled quotes via
///   [`format_csv_field`], which also neutralises formula-leading cells
///   (issue #507)
/// - Atomic write: temp file + rename, mirroring [`write_diff_csv`], and the
///   temp file is removed on every error path (no partial file, NFR3)
pub fn write_markups_list_csv(
    path: &Path,
    project: &crate::domain::project::Project,
    rows: &[MarkupRow],
) -> Result<(), DataError> {
    use std::io::Write;

    let doc = project.active();
    let mut content = String::new();

    // Header (spec AC4).
    content.push_str("Page,Kind,Author,Subject,Status,Measurement,Comments\n");

    for row in rows {
        let markup = doc.and_then(|d| d.markups.iter().find(|m| m.id == row.id));
        let measurement = markup
            .and_then(|m| m.measurement.as_ref())
            .map(|me| {
                let scale = doc
                    .and_then(|d| d.pages.get(row.page))
                    .map(|p| p.scale)
                    .unwrap_or(crate::domain::units::Scale::PAPER);
                me.label_with(scale.unit, project.settings.precision)
            })
            .unwrap_or_default();
        let comments = markup
            .map(|m| {
                m.comments
                    .iter()
                    .map(|c| c.text.clone())
                    .collect::<Vec<_>>()
                    .join("; ")
            })
            .unwrap_or_default();

        content.push_str(&format!(
            "{},{},{},{},{},{},{}\n",
            row.page + 1,
            format_csv_field(row.kind.label()),
            format_csv_field(&row.author),
            format_csv_field(&row.subject),
            format_csv_field(row.status.label()),
            format_csv_field(&measurement),
            format_csv_field(&comments),
        ));
    }

    // Atomic write: write to temp file then rename (NFR3), same pattern as
    // write_quantities_csv / write_diff_csv; the temp sibling is removed on
    // error.
    let tmp = path.with_extension(format!(
        "{}.tmp",
        path.extension()
            .map(|e| e.to_string_lossy().to_string())
            .unwrap_or_default()
    ));

    let write_result = (|| -> Result<(), DataError> {
        let mut file = std::fs::File::create(&tmp)?;
        file.write_all(content.as_bytes())?;
        file.sync_all()?;
        std::fs::rename(&tmp, path)?;
        Ok(())
    })();

    if let Err(e) = write_result {
        let _ = std::fs::remove_file(&tmp);
        return Err(e);
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::path::PathBuf;

    use super::*;
    use crate::data::pdf::page_dimensions;
    use crate::domain::bates::{BatesConfig, BatesCorner};
    use crate::domain::geom::{Pt, Rect};
    use crate::domain::markup::{Markup, MarkupGeometry, MarkupKind};
    use crate::domain::project::Project;
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::sync::Arc;
    use std::thread;

    #[test]
    fn writes_text_and_round_trips() {
        let project = Project::new("Export Test");
        let report = Report::from_project(&project, crate::domain::report::ReportGroupKey::Status);
        let path = std::env::temp_dir().join(format!(
            "rubric_export_text_{}_{}.txt",
            std::process::id(),
            uuid::Uuid::new_v4()
        ));
        write_report_text(&path, &report).expect("write text");
        let content = std::fs::read_to_string(&path).expect("read text");
        assert!(content.starts_with("Rubric Summary Report"));
        assert_eq!(content, report.to_text());
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn writes_json_and_round_trips() {
        let project = Project::new("Export Test");
        let report = Report::from_project(&project, crate::domain::report::ReportGroupKey::Status);
        let path = std::env::temp_dir().join(format!(
            "rubric_export_json_{}_{}.json",
            std::process::id(),
            uuid::Uuid::new_v4()
        ));
        write_report_json(&path, &report).expect("write json");
        let content = std::fs::read_to_string(&path).expect("read json");
        let back: Report = serde_json::from_str(&content).expect("parse json");
        assert_eq!(back, report);
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn impossible_path_returns_err() {
        let project = Project::new("Export Test");
        let report = Report::from_project(&project, crate::domain::report::ReportGroupKey::Status);
        // A directory path cannot be written as a file.
        let dir = std::env::temp_dir();
        assert!(write_report_text(&dir, &report).is_err());
        assert!(write_report_json(&dir, &report).is_err());
        // A path in a non-existent subdirectory.
        let missing = std::env::temp_dir()
            .join("rubric_no_such_dir_xyz")
            .join("report.txt");
        assert!(write_report_text(&missing, &report).is_err());
    }

    // --- Flatten-to-PDF tests (helpers follow the pattern of the
    // `minimal_pdf` helper in data/pdf.rs tests) ---

    /// Assemble a minimal, valid PDF with one page per given media box.
    ///
    /// Object offsets are computed while writing, so the xref table stays
    /// correct even if the object bodies change.
    fn minimal_pdf(pages: &[(f32, f32)]) -> Vec<u8> {
        let kids = (0..pages.len())
            .map(|i| format!("{} 0 R", i + 3))
            .collect::<Vec<_>>()
            .join(" ");
        let mut objects = vec![
            "<< /Type /Catalog /Pages 2 0 R >>".to_string(),
            format!("<< /Type /Pages /Kids [{kids}] /Count {} >>", pages.len()),
        ];
        for (width, height) in pages {
            objects.push(format!(
                "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 {width} {height}] \
                 /Resources << >> >>"
            ));
        }

        let mut bytes = Vec::new();
        // ASCII-only header keeps byte offsets stable.
        bytes.extend_from_slice(b"%PDF-1.4\n");

        let mut offsets = Vec::with_capacity(objects.len());
        for (index, body) in objects.iter().enumerate() {
            offsets.push(bytes.len());
            bytes.extend_from_slice(format!("{} 0 obj\n{}\nendobj\n", index + 1, body).as_bytes());
        }

        let xref_offset = bytes.len();
        bytes.extend_from_slice(format!("xref\n0 {}\n", objects.len() + 1).as_bytes());
        bytes.extend_from_slice(b"0000000000 65535 f \n");
        for offset in offsets {
            bytes.extend_from_slice(format!("{offset:010} 00000 n \n").as_bytes());
        }
        bytes.extend_from_slice(
            format!(
                "trailer\n<< /Size {} /Root 1 0 R >>\nstartxref\n{xref_offset}\n%%EOF\n",
                objects.len() + 1
            )
            .as_bytes(),
        );

        bytes
    }

    /// Path for a per-test temporary PDF, unique per process and thread.
    fn temp_pdf_path(tag: &str) -> PathBuf {
        std::env::temp_dir().join(format!(
            "rubric_export_pdf_{}_{}_{:?}.pdf",
            std::process::id(),
            tag,
            std::thread::current().id()
        ))
    }

    /// Write a temporary test PDF with one page per given media box.
    fn write_test_pdf(tag: &str, pages: &[(f32, f32)]) -> PathBuf {
        let path = temp_pdf_path(tag);
        fs::write(&path, minimal_pdf(pages)).expect("write test PDF");
        path
    }

    /// A text markup whose string lands verbatim in the overlay content
    /// stream, so tests can assert its presence or absence.
    fn text_markup(page: usize, text: &str) -> Markup {
        Markup::new(
            page,
            MarkupKind::Text,
            MarkupGeometry::Text {
                at: Pt::new(60.0, 70.0),
                wrap: 200.0,
                text: text.to_string(),
            },
            "test",
        )
    }

    #[test]
    fn export_page_to_pdf_produces_one_page_with_overlay() {
        let source = write_test_pdf("page0", &[(612.0, 792.0), (400.0, 300.0)]);
        let output = temp_pdf_path("page0_out");
        let _ = fs::remove_file(&output);

        let markups = vec![
            text_markup(0, "PAGE-ZERO-MARKER"),
            Markup::new(
                0,
                MarkupKind::Rectangle,
                MarkupGeometry::Bounds(Rect::new(50.0, 50.0, 100.0, 60.0)),
                "test",
            ),
            text_markup(1, "PAGE-ONE-MARKER"),
        ];

        export_page_to_pdf(&source, 0, &output, &markups, &BatesConfig::default())
            .expect("export page 0");

        // The output re-loads as a valid PDF with exactly one page, and that
        // page is the requested one (the second page's size would be a mixup).
        let out = lopdf::Document::load(&output).expect("re-load exported PDF");
        let pages = out.get_pages();
        assert_eq!(
            pages.len(),
            1,
            "export must contain only the requested page"
        );
        let page_id = *pages.values().next().expect("one page");
        let (width, height) = page_dimensions(&out, page_id).expect("page dimensions");
        assert!((width - 612.0).abs() < 0.01, "width was {width}");
        assert!((height - 792.0).abs() < 0.01, "height was {height}");

        // The overlay content stream is stored as plain-text ops, so both the
        // marker string and the rectangle operator must be present.
        let content_bytes = out.get_page_content(page_id);
        let content = String::from_utf8_lossy(&content_bytes);
        assert!(
            content.contains("PAGE-ZERO-MARKER"),
            "overlay text missing: {content}"
        );
        assert!(content.contains("re"), "rectangle op missing: {content}");
        // The other page's markup must not leak into a single-page export.
        assert!(!content.contains("PAGE-ONE-MARKER"));

        let _ = fs::remove_file(&source);
        let _ = fs::remove_file(&output);
    }

    #[test]
    fn export_page_to_pdf_exports_the_second_page_when_asked() {
        let source = write_test_pdf("page1", &[(612.0, 792.0), (400.0, 300.0)]);
        let output = temp_pdf_path("page1_out");
        let _ = fs::remove_file(&output);

        let markups = vec![
            text_markup(0, "PAGE-ZERO-MARKER"),
            text_markup(1, "PAGE-ONE-MARKER"),
        ];

        export_page_to_pdf(&source, 1, &output, &markups, &BatesConfig::default())
            .expect("export page 1");

        let out = lopdf::Document::load(&output).expect("re-load exported PDF");
        let pages = out.get_pages();
        assert_eq!(
            pages.len(),
            1,
            "export must contain only the requested page"
        );
        let page_id = *pages.values().next().expect("one page");
        let (width, height) = page_dimensions(&out, page_id).expect("page dimensions");
        assert!((width - 400.0).abs() < 0.01, "width was {width}");
        assert!((height - 300.0).abs() < 0.01, "height was {height}");

        let content_bytes = out.get_page_content(page_id);
        let content = String::from_utf8_lossy(&content_bytes);
        assert!(content.contains("PAGE-ONE-MARKER"), "content: {content}");
        assert!(!content.contains("PAGE-ZERO-MARKER"), "content: {content}");

        let _ = fs::remove_file(&source);
        let _ = fs::remove_file(&output);
    }

    #[test]
    fn export_page_to_pdf_passes_an_unmarked_page_through_unchanged() {
        let source = write_test_pdf("unmarked", &[(612.0, 792.0), (400.0, 300.0)]);
        let output = temp_pdf_path("unmarked_out");
        let _ = fs::remove_file(&output);

        // Page 1 carries a markup, but only page 0 is exported — and page 0
        // has none, so it must pass through with no overlay at all. Passing
        // the full list also exercises the per-page filter.
        let markups = vec![text_markup(1, "PAGE-ONE-MARKER")];

        export_page_to_pdf(&source, 0, &output, &markups, &BatesConfig::default())
            .expect("export unmarked page 0");

        let out = lopdf::Document::load(&output).expect("re-load exported PDF");
        let pages = out.get_pages();
        assert_eq!(
            pages.len(),
            1,
            "export must contain only the requested page"
        );
        let page_id = *pages.values().next().expect("one page");
        let (width, height) = page_dimensions(&out, page_id).expect("page dimensions");
        assert!((width - 612.0).abs() < 0.01 && (height - 792.0).abs() < 0.01);
        let content = out.get_page_content(page_id);
        assert!(
            content.is_empty(),
            "unmarked page must have no overlay: {}",
            String::from_utf8_lossy(&content)
        );

        let _ = fs::remove_file(&source);
        let _ = fs::remove_file(&output);
    }

    #[test]
    fn export_page_to_pdf_handles_a_single_page_source_without_deletions() {
        let source = write_test_pdf("single", &[(300.0, 400.0)]);
        let output = temp_pdf_path("single_out");
        let _ = fs::remove_file(&output);

        export_page_to_pdf(
            &source,
            0,
            &output,
            &[text_markup(0, "ONLY-MARKER")],
            &BatesConfig::default(),
        )
        .expect("export the only page");

        let out = lopdf::Document::load(&output).expect("re-load exported PDF");
        let pages = out.get_pages();
        assert_eq!(
            pages.len(),
            1,
            "export must contain only the requested page"
        );
        let page_id = *pages.values().next().expect("one page");
        let (width, height) = page_dimensions(&out, page_id).expect("page dimensions");
        assert!((width - 300.0).abs() < 0.01 && (height - 400.0).abs() < 0.01);
        let content_bytes = out.get_page_content(page_id);
        let content = String::from_utf8_lossy(&content_bytes);
        assert!(content.contains("ONLY-MARKER"), "content: {content}");

        let _ = fs::remove_file(&source);
        let _ = fs::remove_file(&output);
    }

    #[test]
    fn export_all_pages_to_pdf_keeps_every_page_with_its_overlay() {
        let source = write_test_pdf("all", &[(612.0, 792.0), (400.0, 300.0)]);
        let output = temp_pdf_path("all_out");
        let _ = fs::remove_file(&output);

        let markups = vec![
            text_markup(0, "PAGE-ZERO-MARKER"),
            text_markup(1, "PAGE-ONE-MARKER"),
        ];

        export_all_pages_to_pdf(&source, &output, &markups, &BatesConfig::default())
            .expect("export all pages");

        let out = lopdf::Document::load(&output).expect("re-load exported PDF");
        let pages = out.get_pages();
        assert_eq!(pages.len(), 2, "all pages must be kept");
        for (page_num, page_id) in &pages {
            let content_bytes = out.get_page_content(*page_id);
            let content = String::from_utf8_lossy(&content_bytes);
            let marker = if *page_num == 1 {
                "PAGE-ZERO-MARKER"
            } else {
                "PAGE-ONE-MARKER"
            };
            assert!(
                content.contains(marker),
                "page {page_num} missing {marker}: {content}"
            );
        }

        let _ = fs::remove_file(&source);
        let _ = fs::remove_file(&output);
    }

    #[test]
    fn export_all_pages_to_pdf_stamps_bates_on_every_in_range_page() {
        let source = write_test_pdf("bates", &[(612.0, 792.0), (400.0, 300.0)]);
        let output = temp_pdf_path("bates_out");
        let _ = fs::remove_file(&output);

        // No markups at all: the only overlay on each page is the Bates stamp.
        let bates = BatesConfig {
            enabled: true,
            prefix: "RUB".to_string(),
            start: 1,
            digits: 3,
            corner: BatesCorner::BottomRight,
            ..BatesConfig::default()
        };

        export_all_pages_to_pdf(&source, &output, &[], &bates).expect("export all pages");

        let out = lopdf::Document::load(&output).expect("re-load exported PDF");
        let pages = out.get_pages();
        assert_eq!(pages.len(), 2, "all pages must be kept");
        for (page_num, page_id) in &pages {
            let expected = format!("RUB{:03}", page_num);
            let content_bytes = out.get_page_content(*page_id);
            let content = String::from_utf8_lossy(&content_bytes);
            assert!(
                content.contains(expected.as_str()),
                "page {page_num} missing Bates stamp {expected}: {content}"
            );
            // A stamp needs the shared font resource on the page.
            assert!(
                content.contains("/F1"),
                "page {page_num} missing font resource: {content}"
            );
        }

        let _ = fs::remove_file(&source);
        let _ = fs::remove_file(&output);
    }

    #[test]
    fn export_all_pages_to_pdf_skips_pages_without_markups() {
        let source = write_test_pdf("all_partial", &[(612.0, 792.0), (400.0, 300.0)]);
        let output = temp_pdf_path("all_partial_out");
        let _ = fs::remove_file(&output);

        export_all_pages_to_pdf(
            &source,
            &output,
            &[text_markup(0, "PAGE-ZERO-MARKER")],
            &BatesConfig::default(),
        )
        .expect("export all pages");

        let out = lopdf::Document::load(&output).expect("re-load exported PDF");
        let pages = out.get_pages();
        assert_eq!(pages.len(), 2);
        // Page 1 keeps its overlay; page 2 (no markups) stays content-free.
        let second = *pages.get(&2).expect("second page");
        let content = out.get_page_content(second);
        assert!(
            content.is_empty(),
            "unmarked page must pass through unchanged: {}",
            String::from_utf8_lossy(&content)
        );

        let _ = fs::remove_file(&source);
        let _ = fs::remove_file(&output);
    }

    #[test]
    fn export_page_to_pdf_rejects_an_out_of_range_page() {
        let source = write_test_pdf("range", &[(612.0, 792.0)]);
        let output = temp_pdf_path("range_out");
        let _ = fs::remove_file(&output);

        let error = export_page_to_pdf(&source, 5, &output, &[], &BatesConfig::default())
            .expect_err("page 5 must not export");
        match &error {
            DataError::Pdf(message) => {
                assert!(message.contains("out of range"), "message: {message}");
            }
            other => panic!("expected DataError::Pdf, got {other:?}"),
        }
        assert!(!output.exists(), "a failed export must write no output");

        let _ = fs::remove_file(&source);
    }

    #[test]
    fn export_page_to_pdf_reports_a_missing_source() {
        let missing = temp_pdf_path("does_not_exist");
        let _ = fs::remove_file(&missing);
        let output = temp_pdf_path("missing_out");
        let _ = fs::remove_file(&output);

        let error = export_page_to_pdf(&missing, 0, &output, &[], &BatesConfig::default())
            .expect_err("missing source must fail");
        assert!(matches!(error, DataError::Pdf(_)), "got {error:?}");
        assert!(!output.exists(), "a failed export must write no output");
    }

    // =========================================================================
    // AC-13: CSV header and content with correct columns
    // =========================================================================

    #[test]
    fn ac13_csv_header_and_content() {
        use crate::domain::takeoff::{ConditionKind, QuantityRow, TakeoffCondition};
        use crate::domain::units::MeasureUnit;

        let temp_path = temp_csv_path();

        let condition = TakeoffCondition {
            id: uuid::Uuid::new_v4(),
            name: "Skirting".to_string(),
            kind: ConditionKind::Linear,
            height: None,
            colour: crate::domain::style::Color::rgb(0, 128, 255),
            notes: None,
            created: chrono::Utc::now(),
            modified: chrono::Utc::now(),
        };

        let rows = vec![QuantityRow {
            condition,
            total: 5.4,
            unit: MeasureUnit::Meter,
            item_count: 2,
            mixed_units: false,
        }];

        write_quantities_csv(&temp_path, &rows).expect("write CSV");
        let content = fs::read_to_string(&temp_path).expect("read CSV");

        // Header must match spec
        assert!(
            content.starts_with("Condition,Kind,Unit,Quantity,Items,Height,Notes\n"),
            "unexpected header: {}",
            content.lines().next().unwrap_or("")
        );

        // Content row must match AC-13: Skirting,Linear,m,5.4,2,
        let lines: Vec<&str> = content.lines().collect();
        assert_eq!(lines.len(), 2, "expected header + one data row");
        assert_eq!(lines[1], "Skirting,Linear,m,5.4,2,,");

        let _ = fs::remove_file(&temp_path);
    }

    // =========================================================================
    // AC-14: RFC 4180 quoting for fields with commas, quotes, newlines
    // =========================================================================

    #[test]
    fn ac14_csv_quoting_fields_with_special_characters() {
        use crate::domain::takeoff::{ConditionKind, QuantityRow, TakeoffCondition};
        use crate::domain::units::MeasureUnit;

        let temp_path = temp_csv_path();

        let condition = TakeoffCondition {
            id: uuid::Uuid::new_v4(),
            name: "Carpet, red".to_string(), // comma in name
            kind: ConditionKind::Area,
            height: None,
            colour: crate::domain::style::Color::rgb(255, 165, 0),
            notes: Some("A note with \"quotes\" and, commas".to_string()), // quotes and commas in notes
            created: chrono::Utc::now(),
            modified: chrono::Utc::now(),
        };

        let rows = vec![QuantityRow {
            condition,
            total: 10.5,
            unit: MeasureUnit::Meter,
            item_count: 1,
            mixed_units: false,
        }];

        write_quantities_csv(&temp_path, &rows).expect("write CSV");
        let content = fs::read_to_string(&temp_path).expect("read CSV");

        let lines: Vec<&str> = content.lines().collect();
        assert_eq!(lines.len(), 2, "expected header + one data row");

        // Name with comma must be quoted: "Carpet, red"
        assert!(
            lines[1].starts_with("\"Carpet, red\""),
            "name not quoted: {}",
            lines[1]
        );

        // Notes with quotes and commas must be quoted with doubled quotes
        // Format: "A note with ""quotes"" and, commas"
        assert!(
            lines[1].contains("\"A note with \"\"quotes\"\" and, commas\""),
            "notes not properly quoted: {}",
            lines[1]
        );

        let _ = fs::remove_file(&temp_path);
    }

    // =========================================================================
    // AC-15: Failed export leaves no partial file
    // =========================================================================

    #[test]
    fn ac15_failed_export_leaves_no_file() {
        use crate::domain::takeoff::{ConditionKind, QuantityRow, TakeoffCondition};
        use crate::domain::units::MeasureUnit;

        // Create a path in a non-existent directory to force failure
        let temp_base = std::env::temp_dir();
        let nonexistent_dir = temp_base
            .join("rubric_nonexistent_dir_xyz")
            .join("test.csv");

        let condition = TakeoffCondition {
            id: uuid::Uuid::new_v4(),
            name: "Test".to_string(),
            kind: ConditionKind::Linear,
            height: None,
            colour: crate::domain::style::Color::rgb(0, 128, 255),
            notes: None,
            created: chrono::Utc::now(),
            modified: chrono::Utc::now(),
        };

        let rows = vec![QuantityRow {
            condition,
            total: 1.0,
            unit: MeasureUnit::Meter,
            item_count: 1,
            mixed_units: false,
        }];

        let result = write_quantities_csv(&nonexistent_dir, &rows);
        assert!(result.is_err(), "should fail on nonexistent path");

        // No .csv or .tmp file should remain
        assert!(
            !nonexistent_dir.exists(),
            "main file should not exist after failure"
        );
        let tmp_path = nonexistent_dir.with_extension("csv.tmp");
        assert!(
            !tmp_path.exists(),
            "temp file should not exist after failure"
        );
    }

    fn temp_csv_path() -> PathBuf {
        std::env::temp_dir().join(format!(
            "rubric_quantities_{}_{}.csv",
            std::process::id(),
            uuid::Uuid::new_v4()
        ))
    }

    // =========================================================================
    // v0.8.2 P3: write_diff_csv tests (AC6: header + row count = added+removed+changed)
    // =========================================================================

    fn temp_diff_csv_path() -> PathBuf {
        std::env::temp_dir().join(format!(
            "rubric_diff_{}_{}.csv",
            std::process::id(),
            uuid::Uuid::new_v4()
        ))
    }

    fn sample_diff() -> crate::domain::diff::DiffResult {
        use crate::domain::diff::{DiffResult, MarkupChange, MarkupSummaryRow};
        use crate::domain::geom::Rect;
        use crate::domain::markup::{Markup, MarkupGeometry, MarkupKind, ReviewStatus};

        let mut doc = crate::domain::document::Document::empty("chosen");
        doc.add_markup(Markup::new(
            0,
            MarkupKind::Highlight,
            MarkupGeometry::Bounds(Rect::new(0.0, 0.0, 1.0, 1.0)),
            "Alice",
        ));
        let base = MarkupSummaryRow::from_markup(&doc.markups[0]);

        let mut added = base.clone();
        added.id = uuid::Uuid::new_v4();
        added.subject = "new, note".to_string(); // comma forces quoting

        let mut removed = base.clone();
        removed.id = uuid::Uuid::new_v4();
        removed.status = ReviewStatus::Rejected;

        let mut after = base.clone();
        after.status = ReviewStatus::Approved;
        let changed = MarkupChange {
            id: base.id,
            before: Some(base.clone()),
            after: Some(after),
        };

        DiffResult {
            added: vec![added],
            removed: vec![removed],
            changed: vec![changed],
        }
    }

    #[test]
    fn diff_csv_header_and_row_count() {
        let diff = sample_diff();
        let path = temp_diff_csv_path();

        write_diff_csv(&path, &diff).expect("write diff CSV");
        let content = fs::read_to_string(&path).expect("read diff CSV");

        let lines: Vec<&str> = content.lines().collect();
        assert_eq!(
            lines[0], "change,page,kind,author,subject,status_before,status_after,id",
            "header must match spec AC6"
        );
        // Row count = added + removed + changed (AC6).
        assert_eq!(
            lines.len(),
            1 + diff.added.len() + diff.removed.len() + diff.changed.len(),
            "row count must equal added+removed+changed plus header"
        );

        let added = lines[1];
        assert!(
            added.starts_with("added,1,Highlight,Alice,\"new, note\",,Open,"),
            "added row: page 1-based, subject quoted, status in status_after: {added}"
        );
        let removed = lines[2];
        assert!(
            removed.starts_with("removed,1,Highlight,Alice,Highlight,Rejected,,"),
            "removed row: status in status_before, status_after empty: {removed}"
        );
        let changed = lines[3];
        assert!(
            changed.starts_with("changed,1,Highlight,Alice,Highlight,Open,Approved,"),
            "changed row carries before and after status: {changed}"
        );

        let _ = fs::remove_file(&path);
    }

    #[test]
    fn diff_csv_quotes_fields_with_special_characters() {
        use crate::domain::diff::{DiffResult, MarkupSummaryRow};
        use crate::domain::geom::Rect;
        use crate::domain::markup::{Markup, MarkupGeometry, MarkupKind};

        let mut doc = crate::domain::document::Document::empty("chosen");
        doc.add_markup(Markup::new(
            2,
            MarkupKind::Callout,
            MarkupGeometry::Bounds(Rect::new(0.0, 0.0, 1.0, 1.0)),
            "Bob \"Bobby\", Jr.",
        ));
        let mut row = MarkupSummaryRow::from_markup(&doc.markups[0]);
        row.subject = "line1\nline2".to_string(); // embedded newline
        let diff = DiffResult {
            added: vec![row],
            removed: vec![],
            changed: vec![],
        };
        let path = temp_diff_csv_path();

        write_diff_csv(&path, &diff).expect("write diff CSV");
        let raw = fs::read_to_string(&path).expect("read diff CSV");

        // RFC 4180: quotes doubled, field wrapped in quotes.
        assert!(
            raw.contains("\"Bob \"\"Bobby\"\", Jr.\""),
            "author with quotes and comma must be quoted with doubled quotes: {raw}"
        );
        assert!(
            raw.contains("\"line1\nline2\""),
            "subject with newline must be quoted: {raw}"
        );
        // Page is written 1-based, but Document::add_markup clamps the
        // markup's page index to the last page: the empty test document has
        // one auto-added page, so page 2 clamps to 0 and writes as 1.
        assert!(
            raw.contains(",1,Callout,"),
            "page clamped to the document's last page (0) must be written as 1: {raw}"
        );

        let _ = fs::remove_file(&path);
    }

    #[test]
    fn diff_csv_failed_write_leaves_no_partial_file() {
        let diff = sample_diff();
        let nonexistent = std::env::temp_dir()
            .join("rubric_nonexistent_dir_xyz_diff")
            .join("diff.csv");

        let result = write_diff_csv(&nonexistent, &diff);
        assert!(result.is_err(), "should fail on nonexistent directory");
        assert!(
            !nonexistent.exists(),
            "main file must not exist after failure"
        );
        let tmp = nonexistent.with_extension("csv.tmp");
        assert!(!tmp.exists(), "temp file must not remain after failure");
    }

    // =========================================================================
    // v0.8.3 P2: write_markups_list_csv tests (spec R5 / AC4: exact header,
    // RFC 4180 quoting, atomic temp+rename, filtered rows round-trip)
    // =========================================================================

    fn temp_list_csv_path() -> PathBuf {
        std::env::temp_dir().join(format!(
            "rubric_list_{}_{}.csv",
            std::process::id(),
            uuid::Uuid::new_v4()
        ))
    }

    fn list_project() -> crate::domain::project::Project {
        use crate::domain::geom::Pt;
        use crate::domain::markup::{Markup, MarkupGeometry, MarkupKind, ReviewStatus};
        use crate::domain::project::Project;

        let mut project = Project::new("List");
        let doc = project.active_mut().expect("new project has one document");
        // Document::empty already carries one page; every markup clamps to it.
        let mut plain = Markup::new(
            0,
            MarkupKind::Highlight,
            MarkupGeometry::Bounds(Rect::new(0.0, 0.0, 10.0, 10.0)),
            "Alice",
        );
        plain.subject = "plain".to_string();
        doc.add_markup(plain);

        let mut special = Markup::new(
            0,
            MarkupKind::Callout,
            MarkupGeometry::Bounds(Rect::new(0.0, 0.0, 10.0, 10.0)),
            "Bob \"Bobby\", Jr.",
        );
        special.subject = "line1\nline2".to_string();
        special
            .add_comment("Reviewer", "keep, honestly")
            .expect("non-empty comment");
        doc.add_markup(special);

        let mut measured = Markup::new(
            0,
            MarkupKind::MeasureLength,
            MarkupGeometry::Segment {
                a: Pt::new(0.0, 0.0),
                b: Pt::new(100.0, 0.0),
            },
            "Cara",
        );
        measured.status = ReviewStatus::Rejected;
        measured.recompute_measurement(crate::domain::units::Scale::PAPER);
        doc.add_markup(measured);

        project
    }

    #[test]
    fn list_csv_header_and_quoting() {
        let project = list_project();
        let doc = project.active().expect("document");
        let rows = crate::domain::markup_list::MarkupList::from_document(doc);
        let path = temp_list_csv_path();

        write_markups_list_csv(&path, &project, rows.rows()).expect("write list CSV");
        let raw = fs::read_to_string(&path).expect("read list CSV");

        let lines: Vec<&str> = raw.lines().collect();
        assert_eq!(
            lines[0], "Page,Kind,Author,Subject,Status,Measurement,Comments",
            "header must match spec AC4 exactly"
        );
        let lines1 = lines[1];
        assert!(
            lines1.starts_with("1,Highlight,Alice,plain,Open,,"),
            "plain row: page 1-based, empty measurement and comments: {lines1}"
        );
        assert!(
            raw.contains("\"Bob \"\"Bobby\"\", Jr.\""),
            "author with quote and comma must be quoted with doubled quotes: {raw}"
        );
        assert!(
            raw.contains("\"line1\nline2\""),
            "subject with an embedded newline must be quoted: {raw}"
        );
        assert!(
            raw.contains("\"keep, honestly\""),
            "comment containing a comma must be quoted: {raw}"
        );
        assert!(
            raw.contains(",100.000 pt,"),
            "measured row carries its measurement label: {raw}"
        );

        let _ = fs::remove_file(&path);
    }

    #[test]
    fn list_csv_round_trips_filtered_rows_in_order() {
        use crate::domain::markup::ReviewStatus;
        use crate::domain::markup_list::{MarkupListFilter, MarkupListSort};
        use std::collections::HashSet;

        let mut project = list_project();
        let doc = project.active_mut().expect("document");

        let all = crate::domain::markup_list::MarkupList::from_document(doc);
        let mut filter = MarkupListFilter::default();
        let mut statuses = HashSet::new();
        statuses.insert(ReviewStatus::Rejected);
        filter.statuses = Some(statuses);

        let mut filtered = all.filter(&filter);
        filtered.sort(MarkupListSort::ModifiedDesc);
        assert_eq!(
            filtered.len(),
            1,
            "only the Rejected row survives the filter"
        );

        let path = temp_list_csv_path();
        write_markups_list_csv(&path, &project, filtered.rows()).expect("write filtered CSV");
        let raw = fs::read_to_string(&path).expect("read filtered CSV");

        let lines: Vec<&str> = raw.lines().collect();
        assert_eq!(
            lines.len(),
            1 + filtered.len(),
            "the file holds exactly the filtered rows plus the header"
        );
        let lines1 = lines[1];
        assert!(
            lines1.starts_with("1,Length,Cara,"),
            "the exported row is the one filtered row, unchanged and in order: {lines1}"
        );
        assert!(
            !raw.contains("Alice"),
            "rows outside the filtered view must not be written: {raw}"
        );

        let _ = fs::remove_file(&path);
    }

    #[test]
    fn list_csv_failed_write_leaves_no_partial_file() {
        let project = list_project();
        let doc = project.active().expect("document");
        let rows = crate::domain::markup_list::MarkupList::from_document(doc);
        let nonexistent = std::env::temp_dir()
            .join("rubric_nonexistent_dir_xyz_list")
            .join("list.csv");

        let result = write_markups_list_csv(&nonexistent, &project, rows.rows());
        assert!(result.is_err(), "should fail on nonexistent directory");
        assert!(
            !nonexistent.exists(),
            "main file must not exist after failure"
        );
        let tmp = nonexistent.with_extension("csv.tmp");
        assert!(!tmp.exists(), "temp file must not remain after failure");
    }

    #[test]
    fn list_csv_empty_rows_write_header_only() {
        let project = list_project();
        let path = temp_list_csv_path();

        write_markups_list_csv(&path, &project, &[]).expect("write empty list CSV");
        let raw = fs::read_to_string(&path).expect("read list CSV");
        assert_eq!(
            raw, "Page,Kind,Author,Subject,Status,Measurement,Comments\n",
            "no rows means the header only (spec error-handling table)"
        );

        let _ = fs::remove_file(&path);
    }

    /// Issue #507: every text cell starting with a spreadsheet formula trigger
    /// is neutralised with a leading apostrophe (OWASP CSV injection), while
    /// ordinary text and RFC 4180 quoting behave as before.
    #[test]
    fn csv_field_neutralises_formula_triggers() {
        assert_eq!(format_csv_field("=SUM(A1)"), "'=SUM(A1)");
        assert_eq!(format_csv_field("=1+1"), "'=1+1");
        assert_eq!(format_csv_field("+1"), "'+1");
        assert_eq!(format_csv_field("-1"), "'-1");
        assert_eq!(format_csv_field("@cmd"), "'@cmd");
        assert_eq!(format_csv_field("\tx"), "'\tx");
        assert_eq!(format_csv_field("\rx"), "\"'\rx\"");
        assert_eq!(format_csv_field("hello, world"), "\"hello, world\"");
        assert_eq!(format_csv_field("a\"b"), "\"a\"\"b\"");
        assert_eq!(format_csv_field("plain"), "plain");
    }

    /// Issue #507: end-to-end — a markup whose author, subject and comment
    /// start with a formula trigger is exported as literal text.
    #[test]
    fn list_csv_neutralises_formula_cells() {
        use crate::domain::markup::{Markup, MarkupGeometry, MarkupKind};
        let mut project = crate::domain::project::Project::new("Injection");
        let doc = project.active_mut().expect("document");
        let mut markup = Markup::new(
            0,
            MarkupKind::Callout,
            MarkupGeometry::Bounds(Rect::new(0.0, 0.0, 10.0, 10.0)),
            "=cmd|'/c calc'!A0",
        );
        markup.subject = "=1+1".to_string();
        markup
            .add_comment("Reviewer", "+SUM(A1:A2)")
            .expect("non-empty comment");
        doc.add_markup(markup);
        let rows = crate::domain::markup_list::MarkupList::from_document(doc);
        let path = temp_list_csv_path();
        write_markups_list_csv(&path, &project, rows.rows()).expect("write list CSV");
        let raw = fs::read_to_string(&path).expect("read list CSV");
        assert!(
            raw.contains(",'=cmd|'/c calc'!A0,"),
            "formula author must be prefixed with an apostrophe: {raw}"
        );
        assert!(
            raw.contains(",'=1+1,"),
            "formula subject must be prefixed with an apostrophe: {raw}"
        );
        assert!(
            raw.contains(",'+SUM(A1:A2)"),
            "formula comment must be prefixed with an apostrophe: {raw}"
        );
        // The page column is numeric and must stay unprefixed.
        assert!(
            raw.lines().nth(1).is_some_and(|l| l.starts_with("1,")),
            "numeric page column must not be prefixed: {raw}"
        );
        let _ = fs::remove_file(&path);
    }

    // --- Export worker tests ---

    #[test]
    fn export_worker_success() {
        let source = write_test_pdf("worker_success", &[(612.0, 792.0), (400.0, 300.0)]);
        let output = temp_pdf_path("worker_success_out");
        let _ = fs::remove_file(&output);

        let markups = vec![text_markup(0, "WORKER-SUCCESS-MARKER")];
        let bates = BatesConfig::default();
        let (handle, progress_rx, _cancel_flag) = crate::ui::app::RubricApp::spawn_export_worker(
            source.clone(),
            vec![0],
            markups,
            bates,
            output.clone(),
        );

        // Collect progress updates
        let mut progress_updates = Vec::new();
        while let Ok(progress) = progress_rx.recv() {
            progress_updates.push(progress);
        }

        let result = handle.join().expect("worker thread panicked");
        assert!(result.is_ok(), "worker should succeed: {result:?}");

        // Verify progress was emitted
        assert_eq!(progress_updates.len(), 1, "should have one progress update");
        assert_eq!(progress_updates[0].page, 0);
        assert_eq!(progress_updates[0].total, 1);

        // Verify output PDF exists and has correct content
        assert!(output.exists(), "output PDF should exist");
        let out = lopdf::Document::load(&output).expect("re-load exported PDF");
        let pages = out.get_pages();
        assert_eq!(
            pages.len(),
            1,
            "export must contain only the requested page"
        );
        let page_id = *pages.values().next().expect("one page");
        let content_bytes = out.get_page_content(page_id);
        let content = String::from_utf8_lossy(&content_bytes);
        assert!(
            content.contains("WORKER-SUCCESS-MARKER"),
            "overlay text missing: {content}"
        );

        let _ = fs::remove_file(&source);
        let _ = fs::remove_file(&output);
    }

    #[test]
    fn export_worker_cancel() {
        let source = write_test_pdf("worker_cancel", &[(612.0, 792.0), (400.0, 300.0)]);
        let output = temp_pdf_path("worker_cancel_out");
        let _ = fs::remove_file(&output);

        let markups = vec![text_markup(0, "MARKER")];
        let bates = BatesConfig::default();
        let (handle, progress_rx, cancel_flag) = crate::ui::app::RubricApp::spawn_export_worker(
            source.clone(),
            vec![0, 1], // Two pages to allow time for cancellation
            markups,
            bates,
            output.clone(),
        );

        // Cancel immediately after spawning
        cancel_flag.store(true, Ordering::Relaxed);

        // Drain progress channel
        let _ = progress_rx.iter().collect::<Vec<_>>();

        let result = handle.join().expect("worker thread panicked");
        assert!(matches!(result, Err(crate::data::DataError::Cancelled)));

        // Output file should not exist (cleaned up on cancel)
        assert!(
            !output.exists(),
            "output should not exist after cancellation"
        );
        let tmp = output.with_extension("pdf.tmp");
        assert!(
            !tmp.exists(),
            "temp file should be cleaned up after cancellation"
        );

        let _ = fs::remove_file(&source);
    }

    #[test]
    fn export_worker_progress_emission() {
        let source = write_test_pdf(
            "worker_progress",
            &[(612.0, 792.0), (400.0, 300.0), (300.0, 400.0)],
        );
        let output = temp_pdf_path("worker_progress_out");
        let _ = fs::remove_file(&output);

        let markups = vec![
            text_markup(0, "PAGE-0"),
            text_markup(1, "PAGE-1"),
            text_markup(2, "PAGE-2"),
        ];
        let bates = BatesConfig::default();
        let (handle, progress_rx, _cancel_flag) = crate::ui::app::RubricApp::spawn_export_worker(
            source.clone(),
            vec![0, 1, 2],
            markups,
            bates,
            output.clone(),
        );

        // Collect all progress updates
        let progress_updates: Vec<_> = progress_rx.iter().collect();

        let result = handle.join().expect("worker thread panicked");
        assert!(result.is_ok(), "worker should succeed: {result:?}");

        // Verify progress was emitted for each page
        assert_eq!(
            progress_updates.len(),
            3,
            "should have three progress updates"
        );
        assert_eq!(
            progress_updates[0],
            crate::data::ExportProgress { page: 0, total: 3 }
        );
        assert_eq!(
            progress_updates[1],
            crate::data::ExportProgress { page: 1, total: 3 }
        );
        assert_eq!(
            progress_updates[2],
            crate::data::ExportProgress { page: 2, total: 3 }
        );

        // Verify output PDF
        assert!(output.exists(), "output PDF should exist");
        let out = lopdf::Document::load(&output).expect("re-load exported PDF");
        let pages = out.get_pages();
        assert_eq!(pages.len(), 3, "all pages must be kept");

        let _ = fs::remove_file(&source);
        let _ = fs::remove_file(&output);
    }
}
