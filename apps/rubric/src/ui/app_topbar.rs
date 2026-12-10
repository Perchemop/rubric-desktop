//! Top bar (toolbar + active-tool chip + status + page nav).
//!
//! Extracted from `ui/app.rs` to reduce the god-file size.

use cpui::{Align, Color, Ui};

use crate::domain::session::StatusKind;
use crate::ui::app::RubricApp;
use crate::ui::app_status::severity_text_color;
use crate::ui::icon_button::{triangle_button, TriangleDir};
use crate::ui::toolbar_runtime::ToolbarDock;

/// Draw the top bar: document tabs, main toolbar, quick access, active-tool chip, status, zoom, page nav.
pub(crate) fn draw_top_bar(app: &mut RubricApp, ui: &mut Ui) {
    // Document tab bar (Bluebeam audit gap #11): one tab per document.
    ui.row().gap(4).children(|ui| {
        let docs: Vec<(uuid::Uuid, String)> = app
            .history
            .current()
            .documents
            .iter()
            .map(|d| (d.id, d.title.clone()))
            .collect();
        let active_index = app.history.current().active_document;
        let active_id = app
            .history
            .current()
            .documents
            .get(active_index)
            .map(|d| d.id);
        let count = docs.len();
        for (id, title) in &docs {
            let selected = Some(*id) == active_id;
            let label = if title.chars().count() > 18 {
                format!("{}...", title.chars().take(15).collect::<String>())
            } else {
                title.clone()
            };
            let btn = ui.button(label);
            if selected {
                btn.primary();
            } else {
                btn.ghost();
            }
            if btn.clicked() {
                app.switch_active_document(*id);
            }
            btn.tooltip(title);
            if count > 1 {
                if ui.button("x")
                    .small()
                    .icon_only()
                    .tooltip("Close document")
                    .clicked()
                {
                    app.close_document_tab(*id);
                }
            }
        }
        if ui.button("+").small().icon_only().tooltip("New document").clicked() {
            app.add_new_document();
        }
    });
    ui.separator();

    // Render the main toolbar and quick access area from the new toolbar runtime.
    let mut active_command: Option<String> = None;
    app.toolbar_manager
        .render_main_toolbar(ui, &mut active_command);
    app.toolbar_manager
        .render_quick_access(ui, &mut active_command);

    // Properties Toolbar (F-608): auto-shows when a markup is selected,
    // offering the edit/modify commands that act on the selection.
    if !app.ui.selected.is_empty() {
        ui.separator();
        app.toolbar_manager
            .render_properties_toolbar(ui, &mut active_command);
    }

    // Top-docked custom toolbars (F-608) render after the predefined ones.
    let custom_top: Vec<String> = app
        .toolbar_manager
        .toolbars
        .iter()
        .filter(|t| !t.predefined && t.visible && t.dock == ToolbarDock::Top)
        .map(|t| t.id.clone())
        .collect();
    for id in custom_top {
        app.toolbar_manager
            .render_custom_toolbar(ui, &id, &mut active_command);
    }

    // Execute any activated command.
    if let Some(cmd_id) = active_command {
        // NOTE: execute_toolbar_command signature needs to accept &mut Ui instead of &Context
        app.execute_toolbar_command(ui, &cmd_id);
    }

    // Active-tool chip (P0-4): a persistent pill showing what tool is
    // currently active, with its shortcut key. Always visible so the
    // user never has to hunt through the left panel to know the mode.
    // Uses a neutral chip style (not the selection orange) so the
    // active tool is distinct from selected markups.
    ui.separator();
    let tool_name = app.ui.active_tool.label();
    let shortcut = app
        .ui
        .active_tool
        .shortcut_key()
        .map(|k| format!(" ({})", k.to_ascii_uppercase()))
        .unwrap_or_default();
    let label = match &app.ui.pending_style_preset {
        Some(armed) => format!("{} (style: {})", tool_name, armed.name),
        None => format!("{}{}", tool_name, shortcut),
    };
    let theme = ui.theme();
    ui.container(
        cpui::Style::row()
            .gap(8)
            .bg(theme.muted)
            .rounded(6)
            .px(6)
            .py(2),
    )
    .children(|ui| {
        ui.text(label).text_color(theme.foreground);
    });

    // Right-aligned section: zoom, page nav, toast
    ui.row()
        .w_fill()
        .justify_end()
        .gap(8)
        .children(|ui| {
            // Zoom percentage
            ui.text(format!("{:.0}%", app.ui.zoom * 100.0));

            // Page navigation chrome.
            let count = app.active_doc().map(|d| d.page_count()).unwrap_or(0);
            if count > 0 {
                let current = app.ui.current_page.min(count - 1);
                if triangle_button(ui, TriangleDir::Right, current + 1 < count, "Next page") {
                    app.jump_to_page(current + 1);
                }
                ui.text(format!("Page {}/{}", current + 1, count));
                if triangle_button(ui, TriangleDir::Left, current > 0, "Previous page") {
                    app.jump_to_page(current.saturating_sub(1));
                }
            }

            // Toast notification (UI audit P1-1-b): transient, auto-clears after 3s.
            if let Some(toast) = &mut app.toast {
                let (kind, msg, instant) = toast;
                let age = instant.elapsed().as_secs_f32();
                if age >= RubricApp::TOAST_DURATION_SECS {
                    app.toast = None;
                } else {
                    let prefixed = match kind {
                        StatusKind::Info => msg.clone(),
                        StatusKind::Success => format!("Success: {}", msg),
                        StatusKind::Warning => format!("Warning: {}", msg),
                        StatusKind::Error => format!("Error: {}", msg),
                    };
                    // NOTE: severity_text_color needs cpui version; using theme colors directly for now
                    let theme = ui.theme();
                    let toast_color = match kind {
                        StatusKind::Info => theme.foreground,
                        StatusKind::Success => theme.success,
                        StatusKind::Warning => theme.warning,
                        StatusKind::Error => theme.danger,
                    };
                    ui.text(prefixed).text_color(toast_color);
                }
            }
        });
}