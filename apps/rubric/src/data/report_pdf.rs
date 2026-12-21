//! PDF writer for the grouped summary report (spec v0.8.9, gap #10, P1).
//!
//! [`write_report_pdf`] renders a domain [`Report`] as a self-contained PDF
//! built from scratch with `lopdf` and the standard-14 fonts only (Helvetica
//! for headings, Courier for table rows; no font embedding in v1):
//!
//! - **R2**: page 1 is a title page carrying the document name, the export
//!   date and the project's status counts.
//! - **R3**: every non-empty [`ReportSection`] starts on its own page with a
//!   `== value (count) ==` heading (the text report's header format) followed
//!   by one fixed-width table row per [`ReportEntry`], in the text report's
//!   ordering.
//! - **R4**: a section whose rows exceed one page continues on a new page;
//!   every page except the title page carries a `Page N of M` footer.
//! - **R5**: characters outside printable ASCII are substituted with a safe
//!   `?` placeholder rather than emitting bytes the standard-14 fonts cannot
//!   render (strictly stronger than the Latin-1 requirement: emitted text is
//!   pure ASCII).
//! - **R6**: the file is written to a temporary sibling and atomically
//!   renamed; the temp file is removed on every error path, so a failed
//!   export never leaves a partial PDF.
//! - **R8**: all text emitted into the PDF content streams is ASCII; no
//!   U+2192 and no Unicode ellipsis (over-long cells truncate to `...`).
//!
//! This module performs no UI work and imports nothing from `egui`; it is a
//! pure data-layer concern, like [`super::export`].

use std::path::Path;

use chrono::SecondsFormat;
use lopdf::content::Operation;
use lopdf::Object;

use crate::data::error::DataError;
use crate::domain::markup::ReviewStatus;
use crate::domain::report::{Report, ReportEntry};

// --- Page geometry (US Letter, PDF points; spec allows A4/Letter) ---

const PAGE_W: i64 = 612;
const PAGE_H: i64 = 792;
const MARGIN: f64 = 50.0;
/// Baseline of the first title-page line.
const TITLE_TOP: f64 = 720.0;
/// Baseline of the first content line on a section page.
const CONTENT_TOP: f64 = 730.0;
/// Rows stop above this baseline; the footer sits below it.
const BOTTOM_LIMIT: f64 = 64.0;
const ROW_HEIGHT: f64 = 13.0;
const FOOTER_Y: f64 = 36.0;

// --- Table layout (Courier is monospaced: char budget is deterministic) ---

/// Characters per table row at the row font size (504 pt of usable width
/// divided by 5.1 pt per Courier character at 8.5 pt).
const LINE_BUDGET: usize = 100;
/// Fixed prefix width of a row: page(4) + kind(14) + subject(18) +
/// author(12) + status(9) plus five two-space separators = 67.
const ROW_PREFIX_WIDTH: usize = 67;
/// Characters left for the detail column.
const DETAIL_BUDGET: usize = LINE_BUDGET - ROW_PREFIX_WIDTH - 1;

/// Resource names of the three shared standard-14 fonts (`/F1`, `/F2`,
/// `/F3` in the page resources dictionary).
const F_HELV: &str = "F1";
const F_HELV_BOLD: &str = "F2";
const F_COUR: &str = "F3";

/// Write `report` as a grouped summary PDF named after `doc_name`.
///
/// The PDF begins with a title page (document name, export date, status
/// counts), followed by one page group per non-empty report section. Rows
/// flow onto continuation pages, and every page except the title page shows
/// a `Page N of M` footer. The output contains only ASCII text (R5/R8) and
/// is written atomically (R6).
///
/// # Errors
///
/// Returns [`DataError::Io`] when the target or its temporary sibling cannot
/// be created, and [`DataError::Pdf`] when the content streams cannot be
/// encoded or serialised. A failed write leaves no file (partial or
/// temporary) at `path`.
pub fn write_report_pdf(report: &Report, doc_name: &str, path: &Path) -> Result<(), DataError> {
    let pages: Vec<Vec<Operation>> = build_pages(report, doc_name);
    let mut doc = build_document(&pages)?;
    write_atomically(&mut doc, path)
}

// --- Layout pass: report + document name -> per-page operations ---

/// Lay the report out into one operation list per PDF page.
///
/// Page 1 is the title page (R2); every non-empty section then starts on a
/// fresh page (R3) and flows over continuation pages (R4). Empty sections
/// are skipped, exactly like the text report.
fn build_pages(report: &Report, doc_name: &str) -> Vec<Vec<Operation>> {
    let mut pages: Vec<Vec<Operation>> = Vec::new();
    pages.push(title_page_ops(report, doc_name));

    for section in &report.sections {
        if section.entries.is_empty() {
            continue;
        }

        let mut ops: Vec<Operation> = Vec::new();
        let mut y = CONTENT_TOP;
        let heading = format!("== {} ({}) ==", section.value, section.entries.len());
        ops.extend(text_op(F_HELV_BOLD, 13.0, MARGIN, y, &heading));
        y -= 18.0;
        y = emit_column_header(&mut ops, y);

        for entry in &section.entries {
            if y < BOTTOM_LIMIT {
                pages.push(std::mem::take(&mut ops));
                ops = Vec::new();
                y = CONTENT_TOP;
                y = emit_column_header(&mut ops, y);
            }
            let line = entry_row(entry);
            ops.extend(text_op(F_COUR, 8.5, MARGIN, y, &line));
            y -= ROW_HEIGHT;
        }
        pages.push(ops);
    }

    // Footers (R4): every page except the title page reads "Page N of M".
    // This runs after layout so the total page count is known.
    let total = pages.len();
    for (index, ops) in pages.iter_mut().enumerate() {
        if index >= 1 {
            let footer = format!("Page {} of {}", index + 1, total);
            ops.extend(text_op(F_COUR, 9.0, MARGIN, FOOTER_Y, &footer));
        }
    }

    pages
}

/// Operations for the title page: report heading, document name, export
/// date and the status counts (R2).
fn title_page_ops(report: &Report, doc_name: &str) -> Vec<Operation> {
    let mut ops: Vec<Operation> = Vec::new();
    let mut y = TITLE_TOP;

    ops.extend(text_op(
        F_HELV_BOLD,
        18.0,
        MARGIN,
        y,
        "Rubric Summary Report",
    ));
    y -= 28.0;
    let name = truncate_ellipsis(&collapse(doc_name), 60);
    ops.extend(text_op(
        F_HELV,
        12.0,
        MARGIN,
        y,
        &format!("Document: {name}"),
    ));
    y -= 16.0;
    let generated = report
        .generated_at
        .to_rfc3339_opts(SecondsFormat::Secs, true);
    ops.extend(text_op(
        F_HELV,
        12.0,
        MARGIN,
        y,
        &format!("Generated: {generated}"),
    ));
    y -= 24.0;
    ops.extend(text_op(
        F_HELV,
        12.0,
        MARGIN,
        y,
        &format!("Total markups: {}", report.total_markups),
    ));
    y -= 16.0;

    for status in ReviewStatus::ALL {
        let line = format!("{}: {}", status.label(), report.status_counts.count(status));
        ops.extend(text_op(F_HELV, 12.0, MARGIN, y, &line));
        y -= 16.0;
    }

    ops
}

/// Emit the fixed-width column header row, returning the next baseline.
fn emit_column_header(ops: &mut Vec<Operation>, y: f64) -> f64 {
    let header = format!(
        "{page}  {kind}  {subject}  {author}  {status}",
        page = pad_left("Page", 4),
        kind = pad_right("Kind", 14),
        subject = pad_right("Subject", 18),
        author = pad_right("Author", 12),
        status = pad_right("Status", 9),
    );
    ops.extend(text_op(F_COUR, 8.5, MARGIN, y, &header));
    y - ROW_HEIGHT
}

/// One fixed-width table row for `entry`, with the text report's fields and
/// ordering: page, kind, subject, author, status, detail (R3).
fn entry_row(entry: &ReportEntry) -> String {
    let page = pad_left(&entry.page.to_string(), 4);
    let kind = pad_right(&truncate_ellipsis(entry.kind.label(), 14), 14);
    let subject = pad_right(&truncate_ellipsis(&collapse(&entry.subject), 18), 18);
    let author = pad_right(&truncate_ellipsis(&collapse(&entry.author), 12), 12);
    let status = pad_right(&truncate_ellipsis(entry.status.label(), 9), 9);
    let detail = entry
        .detail
        .as_deref()
        .map(|d| truncate_ellipsis(&collapse(d), DETAIL_BUDGET))
        .unwrap_or_default();
    format!("{page}  {kind}  {subject}  {author}  {status} {detail}")
}

// --- Text helpers (R5/R8) ---

/// Replace every character outside printable ASCII with `?`.
///
/// The standard-14 fonts cannot render arbitrary Unicode, and the spec (R8)
/// requires all emitted text to be ASCII, so every user-derived string passes
/// through this filter exactly once, inside [`text_op`].
fn sanitize_ascii(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for ch in text.chars() {
        if ('\u{20}'..='\u{7E}').contains(&ch) {
            out.push(ch);
        } else {
            out.push('?');
        }
    }
    out
}

/// Truncate `text` to `max_chars` characters, marking the cut with `...`
/// (R8: ASCII ellipsis only).
fn truncate_ellipsis(text: &str, max_chars: usize) -> String {
    if text.chars().count() <= max_chars {
        return text.to_string();
    }
    if max_chars < 3 {
        return String::new();
    }
    let kept: String = text.chars().take(max_chars - 3).collect();
    format!("{kept}...")
}

/// Collapse all whitespace runs into single spaces (mirrors the domain
/// report's one-line rendering of multi-line text).
fn collapse(value: &str) -> String {
    value.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Left-align `value` in a column `width` characters wide (never truncates).
fn pad_right(value: &str, width: usize) -> String {
    let len = value.chars().count();
    if len >= width {
        value.to_string()
    } else {
        let mut padded = value.to_string();
        padded.push_str(&" ".repeat(width - len));
        padded
    }
}

/// Right-align `value` in a column `width` characters wide (never truncates).
fn pad_left(value: &str, width: usize) -> String {
    let len = value.chars().count();
    if len >= width {
        value.to_string()
    } else {
        let mut padded = " ".repeat(width - len);
        padded.push_str(value);
        padded
    }
}

// --- PDF assembly ---

/// One text object: a `BT /Tf /Td (Tj) ET` block at (`x`, `y`) in PDF user
/// space. The text is sanitised to ASCII here, the single emission point
/// (R5/R8). Parentheses and backslashes are escaped by lopdf's literal-string
/// writer, the same path the flatten export uses for user text.
fn text_op(font: &str, size: f64, x: f64, y: f64, text: &str) -> Vec<Operation> {
    vec![
        Operation::new("BT", vec![]),
        Operation::new(
            "Tf",
            vec![Object::Name(font.as_bytes().to_vec()), Object::Real(size)],
        ),
        Operation::new("Td", vec![Object::Real(x), Object::Real(y)]),
        Operation::new("Tj", vec![Object::string_literal(sanitize_ascii(text))]),
        Operation::new("ET", vec![]),
    ]
}

/// Assemble the in-memory PDF from the per-page operation lists: three
/// standard-14 font objects, one shared resources dictionary, one content
/// stream and page object per page, a page tree and a catalog (R1's `.pdf`
/// file body).
fn build_document(pages: &[Vec<Operation>]) -> Result<lopdf::Document, DataError> {
    let mut doc = lopdf::Document::with_version("1.4");

    let pages_id = doc.new_object_id();
    let f1 = doc.add_object(type1_font("Helvetica"));
    let f2 = doc.add_object(type1_font("Helvetica-Bold"));
    let f3 = doc.add_object(type1_font("Courier"));

    let mut fonts = lopdf::Dictionary::new();
    fonts.set(F_HELV, Object::Reference(f1));
    fonts.set(F_HELV_BOLD, Object::Reference(f2));
    fonts.set(F_COUR, Object::Reference(f3));
    let mut resources = lopdf::Dictionary::new();
    resources.set("Font", Object::Dictionary(fonts));
    let resources_id = doc.add_object(Object::Dictionary(resources));

    let mut kids: Vec<Object> = Vec::with_capacity(pages.len());
    for ops in pages {
        let content = lopdf::content::Content {
            operations: ops.clone(),
        };
        let encoded = content
            .encode()
            .map_err(|e| DataError::Pdf(format!("could not encode report page content: {e}")))?;
        let content_id = doc.add_object(lopdf::Stream::new(lopdf::Dictionary::new(), encoded));
        let page_id = doc.add_object(page_dict(pages_id, content_id));
        kids.push(Object::Reference(page_id));
    }

    let mut pages_dict = lopdf::Dictionary::new();
    pages_dict.set("Type", "Pages");
    pages_dict.set("Kids", kids);
    pages_dict.set("Count", pages.len() as i64);
    pages_dict.set("Resources", Object::Reference(resources_id));
    pages_dict.set(
        "MediaBox",
        Object::Array(vec![
            Object::Integer(0),
            Object::Integer(0),
            Object::Integer(PAGE_W),
            Object::Integer(PAGE_H),
        ]),
    );
    doc.objects.insert(pages_id, Object::Dictionary(pages_dict));

    let catalog_id = doc.add_object(catalog_dict(pages_id));
    doc.trailer.set("Root", catalog_id);
    Ok(doc)
}

/// A standard-14 Type1 font dictionary with WinAnsi encoding (no embedding,
/// per spec R5).
fn type1_font(base_font: &str) -> lopdf::Dictionary {
    let mut dict = lopdf::Dictionary::new();
    dict.set("Type", "Font");
    dict.set("Subtype", "Type1");
    dict.set("BaseFont", base_font);
    dict.set("Encoding", "WinAnsiEncoding");
    dict
}

/// A minimal page dictionary pointing at the shared page tree and content.
fn page_dict(parent: lopdf::ObjectId, contents: lopdf::ObjectId) -> lopdf::Dictionary {
    let mut dict = lopdf::Dictionary::new();
    dict.set("Type", "Page");
    dict.set("Parent", Object::Reference(parent));
    dict.set("Contents", Object::Reference(contents));
    dict
}

/// The document catalog rooted at the page tree.
fn catalog_dict(pages_id: lopdf::ObjectId) -> lopdf::Dictionary {
    let mut dict = lopdf::Dictionary::new();
    dict.set("Type", "Catalog");
    dict.set("Pages", Object::Reference(pages_id));
    dict
}

// --- Atomic write (R6) ---

/// Serialise `doc` to a temporary sibling of `path` and rename it into
/// place, mirroring [`super::export::write_quantities_csv`]. The temp file
/// is removed on every error path, so a failed export never leaves a
/// partial PDF.
fn write_atomically(doc: &mut lopdf::Document, path: &Path) -> Result<(), DataError> {
    let extension = path
        .extension()
        .map(|e| e.to_string_lossy().to_string())
        .unwrap_or_default();
    let tmp = path.with_extension(format!("{extension}.tmp"));

    let result = (|| -> Result<(), DataError> {
        let mut file = std::fs::File::create(&tmp)?;
        doc.save_to(&mut file).map_err(|e| {
            DataError::Pdf(format!(
                "could not serialise report PDF {}: {e}",
                path.display()
            ))
        })?;
        file.sync_all()?;
        std::fs::rename(&tmp, path)?;
        Ok(())
    })();

    if let Err(e) = result {
        let _ = std::fs::remove_file(&tmp);
        return Err(e);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    use std::fs;
    use std::path::PathBuf;

    use chrono::{DateTime, Utc};
    use uuid::Uuid;

    use crate::domain::geom::Rect;
    use crate::domain::markup::{Markup, MarkupGeometry, MarkupKind};
    use crate::domain::project::Project;
    use crate::domain::report::ReportGroupKey;

    fn fixed_time() -> DateTime<Utc> {
        "2026-01-02T03:04:05Z"
            .parse()
            .expect("fixed timestamp parses")
    }

    /// A plain markup with a deterministic id and explicit review metadata.
    fn markup_at(
        id: u128,
        page: usize,
        kind: MarkupKind,
        author: &str,
        subject: &str,
        status: ReviewStatus,
    ) -> Markup {
        let mut markup = Markup::new(
            page,
            kind,
            MarkupGeometry::Bounds(Rect::new(0.0, 0.0, 10.0, 10.0)),
            author,
        );
        markup.id = Uuid::from_u128(id);
        markup.subject = subject.to_string();
        markup.status = status;
        markup
    }

    fn add(project: &mut Project, markup: Markup) {
        project.documents[0].add_markup(markup);
    }

    fn temp_pdf_path(tag: &str) -> PathBuf {
        std::env::temp_dir().join(format!(
            "rubric_report_pdf_{}_{}_{:?}.pdf",
            std::process::id(),
            tag,
            std::thread::current().id()
        ))
    }

    // --- AC-1: page count >= 1 + non-empty sections; page 1 carries the
    // document name and the status counts; the title page has no footer. ---

    #[test]
    fn ac1_title_page_and_page_count() {
        let mut project = Project::new("Plan");
        add(
            &mut project,
            markup_at(
                1,
                0,
                MarkupKind::Highlight,
                "Alice",
                "General",
                ReviewStatus::Approved,
            ),
        );
        add(
            &mut project,
            markup_at(
                2,
                0,
                MarkupKind::Highlight,
                "Alice",
                "General",
                ReviewStatus::Open,
            ),
        );
        add(
            &mut project,
            markup_at(
                3,
                0,
                MarkupKind::Highlight,
                "Bob",
                "General",
                ReviewStatus::Open,
            ),
        );
        let report = Report::from_project_at(&project, ReportGroupKey::Status, fixed_time());
        let non_empty = report
            .sections
            .iter()
            .filter(|section| !section.entries.is_empty())
            .count();
        assert_eq!(non_empty, 2, "fixture: Approved and Open sections");

        let path = temp_pdf_path("ac1");
        write_report_pdf(&report, "Report PDF Test", &path).expect("write report PDF");

        let doc = lopdf::Document::load(&path).expect("re-load exported PDF");
        let page_count = doc.get_pages().len();
        assert!(
            page_count >= 1 + non_empty,
            "expected at least {} pages, got {page_count}",
            1 + non_empty
        );

        let page1 = doc.extract_text(&[1]).expect("extract title page");
        assert!(page1.contains("Report PDF Test"), "doc name: {page1}");
        assert!(page1.contains("Total markups: 3"), "counts: {page1}");
        assert!(page1.contains("Open: 2"), "status counts: {page1}");
        assert!(page1.contains("In review: 0"), "status counts: {page1}");
        assert!(page1.contains("Approved: 1"), "status counts: {page1}");
        assert!(page1.contains("Rejected: 0"), "status counts: {page1}");
        assert!(
            !page1.contains("Page 1 of"),
            "the title page must not carry a footer: {page1}"
        );

        let _ = fs::remove_file(&path);
    }

    // --- AC-2: more entries than fit one page -> multi-page PDF with
    // "Page N of M" footers on pages 2..M. ---

    #[test]
    fn ac2_many_entries_yield_multipage_pdf_with_footers() {
        let mut project = Project::new("Big");
        for i in 0..80u128 {
            add(
                &mut project,
                markup_at(
                    i + 1,
                    0,
                    MarkupKind::Highlight,
                    "Alice",
                    "General",
                    ReviewStatus::Open,
                ),
            );
        }
        let report = Report::from_project_at(&project, ReportGroupKey::Author, fixed_time());

        let path = temp_pdf_path("ac2");
        write_report_pdf(&report, "Report PDF Test", &path).expect("write report PDF");

        let doc = lopdf::Document::load(&path).expect("re-load exported PDF");
        let total = doc.get_pages().len();
        assert!(total >= 2, "80 entries must span pages, got {total}");

        let page2 = doc.extract_text(&[2]).expect("extract page 2");
        let expected = format!("Page 2 of {total}");
        assert!(
            page2.contains(&expected),
            "page 2 must read {expected:?}, got: {page2}"
        );
        assert!(page2.contains("Highlight"), "row fields present: {page2}");

        let last = doc
            .extract_text(&[total as u32])
            .expect("extract last page");
        assert!(
            last.contains(&format!("Page {total} of {total}")),
            "last page footer: {last}"
        );

        let _ = fs::remove_file(&path);
    }

    // --- AC-3: a label with non-Latin-1 text exports Ok and the extracted
    // text shows the substituted placeholder. ---

    #[test]
    fn ac3_non_latin1_label_exports_with_placeholder() {
        let mut project = Project::new("Uni");
        let mut markup = markup_at(
            1,
            0,
            MarkupKind::Text,
            "Alice",
            "General",
            ReviewStatus::Open,
        );
        markup.subject = "Japanese \u{65E5}\u{672C}".to_string();
        add(&mut project, markup);
        let report = Report::from_project_at(&project, ReportGroupKey::Subject, fixed_time());

        let path = temp_pdf_path("ac3");
        let result = write_report_pdf(&report, "Report PDF Test", &path);
        assert!(
            result.is_ok(),
            "non-Latin-1 labels must export without error: {result:?}"
        );

        let doc = lopdf::Document::load(&path).expect("re-load exported PDF");
        // One non-empty section: the section table lives on page 2.
        let page2 = doc.extract_text(&[2]).expect("extract section page");
        assert!(
            page2.contains("Japanese ??"),
            "each non-Latin-1 character must become the placeholder: {page2}"
        );
        assert!(
            page2.chars().all(|ch| ch.is_ascii()),
            "R8: extracted text must be ASCII: {page2:?}"
        );

        let _ = fs::remove_file(&path);
    }

    // --- Helper behaviour: sanitisation and truncation (R5/R8). ---

    #[test]
    fn sanitize_maps_non_ascii_including_arrows_to_placeholder() {
        assert_eq!(sanitize_ascii("a\u{2192}b"), "a?b", "R8: no U+2192");
        assert_eq!(sanitize_ascii("caf\u{00E9}"), "caf?");
        assert_eq!(sanitize_ascii("\u{65E5}\u{672C}"), "??");
        assert_eq!(sanitize_ascii("plain (text)"), "plain (text)");
        assert_eq!(sanitize_ascii(""), "");
    }

    #[test]
    fn truncation_uses_ascii_ellipsis_only() {
        assert_eq!(truncate_ellipsis("short", 10), "short");
        assert_eq!(truncate_ellipsis("abcdef", 6), "abcdef", "exact fit");
        assert_eq!(truncate_ellipsis("abcdefghij", 6), "abc...");
        assert_eq!(truncate_ellipsis("abc", 3), "abc");
        assert_eq!(truncate_ellipsis("abcd", 3), "...");
        assert_eq!(truncate_ellipsis("abcd", 2), "", "degenerate budget");
    }

    #[test]
    fn entry_row_keeps_fixed_width_and_detail_budget() {
        let markup = markup_at(
            1,
            3,
            MarkupKind::MeasureLength,
            "Alice",
            "Electrical",
            ReviewStatus::Open,
        );
        let entry = ReportEntry {
            markup_id: markup.id,
            document_title: "Plan".to_string(),
            page: 4,
            kind: markup.kind,
            status: markup.status,
            author: markup.author.clone(),
            subject: markup.subject.clone(),
            detail: Some("very long detail ".repeat(6)),
        };
        let row = entry_row(&entry);
        let expected = format!(
            "{}  {}  {}  {}  {} ",
            pad_left("4", 4),
            pad_right("Length", 14),
            pad_right("Electrical", 18),
            pad_right("Alice", 12),
            pad_right("Open", 9),
        );
        assert!(
            row.starts_with(&expected),
            "fixed columns in order: {row:?}"
        );
        assert!(
            row.chars().count() <= LINE_BUDGET,
            "row must fit the line budget: {} chars",
            row.chars().count()
        );
        assert!(
            row.ends_with("..."),
            "over-long detail is truncated: {row:?}"
        );
    }
}
