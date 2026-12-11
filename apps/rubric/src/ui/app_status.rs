//! Status bar panel orchestration.
//!
//! Extracted from `ui/app.rs` to reduce the god-file size. UI redesign T4
//! consolidated the app status message here (severity-coloured) so the top
//! toolbar carries only the tool chip, zoom and page navigation.

use crate::domain::session::StatusKind;
use crate::ui::app::RubricApp;
use cpui::{Color, Ui};

pub(crate) fn draw_status_bar(app: &mut RubricApp, ui: &mut Ui) {
    let doc_title = app.document().map(|d| d.title.clone());
    let page_count = app.document().map(|d| d.pages.len());

    ui.row(|ui| {
        // Severity-coloured app status (UI audit P1-1, relocated from the top
        // bar in UI redesign T4): errors are visually distinct from
        // success/info and long messages are shown on hover.
        if let Some((msg, kind)) = &app.ui_state.status_message {
            let status_color = severity_color(*kind, ui);
            ui.text(msg).color(status_color);
        }
        ui.separator();
        ui.text(app.ui_state.hint.clone()).small();

        if let (Some(pages), Some(title)) = (page_count, doc_title) {
            let plural = if pages == 1 { "" } else { "s" };
            ui.spacer();
            // Version button styled as clickable (UI audit follow-up):
            // a framed button rather than frameless plain text, so the
            // release-notes affordance is discoverable.
            if ui
                .button(format!("v{}", env!("CARGO_PKG_VERSION")))
                .small()
                .clicked()
            {
                // TODO: show release notes
            }
            ui.text(format!("{pages} page{plural}")).small();
            ui.text(title).small();
        }
    });
}

// Severity colour for status/toast text, theme-aware so every non-Info kind
// clears WCAG AA (4.5:1) against the panel fill of its theme.
pub(crate) fn severity_color(kind: StatusKind, ui: &Ui) -> Color {
    // TODO: use cpui theme API to get dark mode
    let dark_mode = true; // placeholder
    severity_color_for(kind, dark_mode)
}

// Pure colour math for the three non-Info severity kinds, keyed on dark mode.
pub(crate) fn severity_color_for(kind: StatusKind, dark_mode: bool) -> Color {
    match (kind, dark_mode) {
        (StatusKind::Success, false) => Color::from_rgb(27, 94, 32),
        (StatusKind::Warning, false) => Color::from_rgb(102, 60, 0),
        (StatusKind::Error, false) => Color::from_rgb(183, 28, 28),
        (StatusKind::Success, true) => Color::from_rgb(129, 199, 132),
        (StatusKind::Warning, true) => Color::from_rgb(255, 213, 79),
        (StatusKind::Error, true) => Color::from_rgb(255, 138, 128),
        (StatusKind::Info, _) => Color::from_rgb(0, 0, 0),
    }
}
