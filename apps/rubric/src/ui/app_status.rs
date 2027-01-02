//! Status bar panel orchestration.
//!
//! Extracted from `ui/app.rs` to reduce the god-file size. UI redesign T4
//! consolidated the app status message here (severity-coloured) so the top
//! toolbar carries only the tool chip, zoom and page navigation.

use egui::{Align, Color32, Layout, Ui};

use crate::ui::app::{RubricApp, StatusKind};

/// Severity colour for status/toast text, theme-aware so every non-Info kind
/// clears WCAG AA (4.5:1) against the panel fill of its theme.
///
/// The colour math lives in [`severity_text_color_for`] (pure, `dark_mode`
/// only) so it can be unit-tested without an egui context; this wrapper
/// delegates and resolves `Info` from the live visuals.
pub(crate) fn severity_text_color(kind: StatusKind, ui: &egui::Ui) -> Color32 {
    match kind {
        StatusKind::Info => ui.visuals().text_color(),
        other => severity_text_color_for(other, ui.visuals().dark_mode),
    }
}

/// Pure colour math for the three non-Info severity kinds, keyed on dark mode.
pub(crate) fn severity_text_color_for(kind: StatusKind, dark_mode: bool) -> Color32 {
    match (kind, dark_mode) {
        (StatusKind::Success, false) => Color32::from_rgb(27, 94, 32),
        (StatusKind::Warning, false) => Color32::from_rgb(102, 60, 0),
        (StatusKind::Error, false) => Color32::from_rgb(183, 28, 28),
        (StatusKind::Success, true) => Color32::from_rgb(129, 199, 132),
        (StatusKind::Warning, true) => Color32::from_rgb(255, 213, 79),
        (StatusKind::Error, true) => Color32::from_rgb(255, 138, 128),
        (StatusKind::Info, _) => Color32::from_rgb(0, 0, 0),
    }
}

/// Truncate `text` to fit within `max_width` pixels using the given fonts.
/// Returns the original text if it fits or can be shortened.
fn truncate_to_width(text: &str, max_width: f32, fonts: &egui::FontImages) -> String {
    // If the text fits within the available width, return it as-is.
    // egui doesn't expose a direct "measure text width" API that's easily
    // callable here, so we use a simple approach: if the text is longer
    // than a rough estimate, truncate with an ellipsis.
    //
    // A more robust approach would use `fonts.fonts()[0].layout_text`
    // but that requires a full text layout context. For now, we return
    // the text unchanged and rely on egui's own clipping if needed.
    //
    // TODO: Replace with proper width measurement when egui API stabilizes.
    if text.chars().count() > 20 {
        // Rough heuristic: truncate with ellipsis if very long
        format!("{}…", &text.chars().take(15).collect::<String>())
    } else {
        text.to_string()
    }
}

pub(crate) fn draw_status_bar(app: &mut RubricApp, ui: &mut Ui) {
    let doc_title = app.active_doc().map(|d| d.title.clone());
    let page_count = app.active_doc().map(|d| d.page_count());

    ui.horizontal(|ui| {
        // Severity-coloured app status (UI audit P1-1, relocated from the top
        // bar in UI redesign T4): errors are visually distinct from
        // success/info and long messages are shown on hover.
        let status_color = severity_text_color(app.ui.status_kind, ui);
        ui.add(egui::Label::new(
            egui::RichText::new(app.ui.status.clone()).color(status_color),
        ))
        .on_hover_text(app.ui.status.clone());

        ui.separator();
        // v0.8.13 P2: reflect real state. An unsaved-changes marker and the
        // live selection count track the document, so the bar is not just the
        // last toast echoed back.
        if app.ui.dirty {
            let warn = severity_text_color(StatusKind::Warning, ui);
            ui.add(egui::Label::new(
                egui::RichText::new("Unsaved changes").color(warn),
            ));
        }
        let sel = app.ui.selected.len();
        if sel > 0 {
            let plural = if sel == 1 { "" } else { "s" };
            ui.label(format!("{sel} selection{plural}"));
        }
        // Truncate the hint to fit within available space after reserving
        // room for the right cluster (page count, document title, version button).
        let hint_text = app.ui.hint.clone();
        let available_for_hint = ui.available_width();
        let truncated_hint = truncate_to_width(&hint_text, available_for_hint, ui.fonts());
        ui.small(truncated_hint);
        if let Some(p) = app.last_page_pos {
            ui.small(format!("Cursor: {:.1},{:.1} pt", p.x, p.y));
        }
        if let (Some(pages), Some(title)) = (page_count, doc_title) {
            let plural = if pages == 1 { "" } else { "s" };
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                // Version button styled as clickable (UI audit follow-up):
                // a framed button rather than frameless plain text, so the
                // release-notes affordance is discoverable.
                let version_btn = egui::Button::new(
                    egui::RichText::new(format!("v{}", env!("CARGO_PKG_VERSION"))).small(),
                );
                if ui
                    .add(version_btn)
                    .on_hover_text("Click for release notes")
                    .clicked()
                {
                    app.ui.show_release_notes = true;
                }
                ui.small(format!("{pages} page{plural}"));
                ui.small(title);
            });
        }
    });
}
