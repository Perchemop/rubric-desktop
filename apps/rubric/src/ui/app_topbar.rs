//! Top bar (toolbar + active-tool chip + status + page nav).
//!
//! Extracted from `ui/app.rs` to reduce the god-file size.

use eframe::egui::{self, Align, Ui};

use crate::ui::app::{RubricApp, StatusKind};
use crate::ui::app_status::severity_text_color;
use crate::ui::icon_button::{triangle_button, TriangleDir};
use crate::ui::toolbar_runtime::ToolbarDock;

/// Stable id salt for the page-entry field (spec v0.8.11 R1, gap #15).
const PAGE_ENTRY_ID_SALT: &str = "page_number_entry";

/// Accessible name of the page-entry field (spec R4); kittest and screen
/// readers query it by this label.
const PAGE_ENTRY_A11Y_LABEL: &str = "Page number";

/// Draw the small editable page-number field at the end of the page nav
/// (spec v0.8.11 R1, gap #15).
///
/// The draft text mirrors the current 1-based page whenever the field is not
/// focused, so prev/next, canvas scrolling and jumps all reflect instantly.
/// Enter commits (clamped by `jump_to_page`), Escape cancels, blur alone
/// just resyncs the draft; invalid or empty input does nothing (R5).
fn draw_page_entry(app: &mut RubricApp, ui: &mut Ui, current: usize, count: usize) {
    // Frame-stable, ui-scoped id for the page-entry TextEdit (spec v0.8.11 R1):
    // the topbar Ui's id + salt (the repo's `id_salt` derivation) so focus
    // tracking (Enter-to-commit) works across frames. `Id::new` is deprecated
    // (denied) and a NULL-base id leaked painted state into the legend test.
    let field_id = ui.scope_id().with(egui::IdSalt::new(PAGE_ENTRY_ID_SALT));
    let focused = ui.ctx().memory(|mem| mem.has_focus(field_id));
    if !focused {
        app.ui.page_entry = (current + 1).to_string();
    }
    let response = ui.add(
        egui::TextEdit::singleline(&mut app.ui.page_entry)
            .id(field_id)
            .desired_width(48.0)
            .hint_text((current + 1).to_string()),
    );
    // The field's accessible name is "Page number" (R4). `WidgetInfo`
    // overrides registered earlier in the frame win over egui's own
    // `text_edit` info (label None), and the value/selection details stay
    // intact because the override only sets the label.
    response.widget_info(|| {
        let enabled = response.enabled();
        let current_text = app.ui.page_entry.clone();
        let mut info = egui::WidgetInfo::text_edit(enabled, &current_text, &current_text, "");
        info.label = Some(PAGE_ENTRY_A11Y_LABEL.to_owned());
        info
    });
    // `response.has_focus()` cannot gate the Enter commit: a singleline
    // TextEdit treats Enter as its `return_key` and surrenders focus *inside*
    // `ui.add`, so a live focus read afterwards is always false (and in a
    // headless kittest harness `input.focused` may be false regardless). The
    // `focused` snapshot captured before `ui.add` is the focus state the key
    // press actually lands on, matching the `escape` branch below.
    let enter = focused && ui.input(|i| i.key_pressed(egui::Key::Enter));
    let escape = ui.ctx().input(|i| i.key_pressed(egui::Key::Escape));
    if escape && focused {
        app.ui.page_entry = (current + 1).to_string();
        ui.ctx().memory_mut(|mem| mem.surrender_focus(field_id));
    } else if enter {
        let requested = app.ui.page_entry.trim().parse::<usize>().ok();
        if let Some(page_1based) = requested {
            let target = page_1based.saturating_sub(1).min(count - 1);
            app.jump_to_page(target);
        }
        ui.ctx().memory_mut(|mem| mem.surrender_focus(field_id));
    }
}

/// Draw the top bar: document tabs, main toolbar, active-tool chip, status, zoom, page nav.
pub(crate) fn draw_top_bar(app: &mut RubricApp, ui: &mut Ui) {
    // Document tab bar (Bluebeam audit gap #11): one tab per document.
    ui.horizontal(|ui| {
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
            let resp = ui.selectable_label(selected, label);
            if resp.clicked() {
                app.switch_active_document(*id);
            }
            resp.on_hover_text(title);
            if count > 1
                && ui
                    .add(egui::Button::new("x").min_size(egui::vec2(24.0, 24.0)))
                    .clicked()
            {
                app.close_document_tab(*id);
            }
        }
        if ui.button("+").clicked() {
            app.add_new_document();
        }
    });
    ui.separator();

    // Render the main toolbar from the toolbar runtime (v0.8.13 P2: the Quick
    // Access Area was merged into Main, so there is no separate pass here).
    // The state feeds the real button states: the active tool paints the
    // selected button, and Save/Paste disable when they cannot act.
    let mut active_command: Option<String> = None;
    let toolbar_state = crate::ui::toolbar_runtime::ToolbarState {
        active_tool: Some(app.ui.active_tool),
        dirty: app.ui.dirty,
        has_style_clipboard: app.ui.style_clipboard.is_some(),
    };
    app.toolbar_manager
        .render_main_toolbar(ui, &toolbar_state, &mut active_command);

    // Properties Toolbar (F-608): auto-shows when a markup is selected,
    // offering the edit/modify commands that act on the selection.
    if !app.ui.selected.is_empty() {
        ui.separator();
        app.toolbar_manager
            .render_properties_toolbar(ui, &toolbar_state, &mut active_command);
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
            .render_custom_toolbar(ui, &id, &toolbar_state, &mut active_command);
    }

    // Execute any activated command.
    if let Some(cmd_id) = active_command {
        app.execute_toolbar_command(ui.ctx(), &cmd_id);
    }

    // Active-tool chip (P0-4): a persistent pill showing what tool is
    // currently active, with its shortcut key. Always visible so the
    // user never has to hunt through the left panel to know the mode.
    // Uses a neutral chip style (not the selection orange) so the
    // active tool is distinct from selected markups.
    ui.separator();
    egui::Frame::new()
        .fill(ui.visuals().widgets.active.bg_fill)
        .stroke(ui.visuals().widgets.active.bg_stroke)
        .corner_radius(egui::CornerRadius::same(6))
        .inner_margin(egui::vec2(6.0, 2.0))
        .show(ui, |ui| {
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
            ui.label(egui::RichText::new(label).color(ui.visuals().widgets.active.text_color()));
        });

    ui.with_layout(egui::Layout::right_to_left(Align::Center), |ui| {
        // Status text lives in the bottom status bar (UI redesign T4);
        // the top bar keeps only zoom, page nav and the transient toast.

        ui.label(format!("{:.0}%", app.ui.zoom * 100.0));
        // Page navigation chrome.
        let count = app.active_doc().map(|d| d.page_count()).unwrap_or(0);
        if count > 0 {
            let current = app.ui.current_page.min(count - 1);
            if triangle_button(ui, TriangleDir::Right, current + 1 < count, "Next page") {
                app.jump_to_page(current + 1);
            }
            ui.label(format!("Page {}/{}", current + 1, count));
            if triangle_button(ui, TriangleDir::Left, current > 0, "Previous page") {
                app.jump_to_page(current.saturating_sub(1));
            }
            // Editable page-number entry (spec v0.8.11 R1, gap #15). Sits left
            // of the arrows in this right-to-left layout; commits through the
            // existing jump_to_page path so text edits, snapshots and prefs
            // saving stay on one route.
            draw_page_entry(app, ui, current, count);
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
                let toast_color = severity_text_color(*kind, ui);
                ui.add(egui::Label::new(
                    egui::RichText::new(prefixed).color(toast_color),
                ));
            }
        }
    });
}

/// Draw the find-bar overlay (v0.8.12 P2).
///
/// The overlay floats over the top bar as an `egui::Area` (no 7th chrome band,
/// owner directive). It contains: query field, prev/next buttons, hit counter,
/// close button. All controls carry accessible names for screen readers.
pub(crate) fn draw_find_bar(app: &mut RubricApp, ui: &mut Ui) {
    use egui::Area;
    // Position the overlay just below the menu bar, anchored top-left.
    Area::new(egui::Id::unique("find_bar_overlay"))
        .order(egui::Order::Foreground)
        .anchor(egui::Align2::LEFT_TOP, egui::vec2(8.0, 8.0))
        .show(ui.ctx(), |ui| {
            egui::Frame::group(ui.style()).show(ui, |ui| {
                ui.horizontal(|ui| {
                    // Query field with accessible name "Find".
                    let field_id = ui.scope_id().with(egui::IdSalt::new("find_query_field"));
                    let focused = ui.ctx().memory(|mem| mem.has_focus(field_id));
                    let response = ui.add(
                        egui::TextEdit::singleline(&mut app.ui.find.query)
                            .id(field_id)
                            .desired_width(200.0)
                            .hint_text("Find..."),
                    );
                    response.widget_info(|| {
                        let enabled = response.enabled();
                        let current_text = app.ui.find.query.clone();
                        let mut info =
                            egui::WidgetInfo::text_edit(enabled, &current_text, &current_text, "");
                        info.label = Some("Find".to_owned());
                        info
                    });
                    // Focus request from Ctrl+F (consumed once).
                    if app.ui.find_focus && !focused {
                        response.request_focus();
                        app.ui.find_focus = false;
                    }
                    // Re-run search on every frame (cheap for small docs; the
                    // text cache makes repeated queries fast).
                    app.run_find_search();
                    // Hit counter: "current+1 of total" or "No matches".
                    let total = app.ui.find.total();
                    if total == 0 {
                        if !app.ui.find.query.is_empty() {
                            ui.label("No matches");
                        }
                    } else {
                        let current = app.ui.find.current.min(total - 1);
                        ui.label(format!("{} of {}", current + 1, total));
                    }
                    // Previous match button (ASCII label for bundled fonts).
                    let prev_resp = ui.add(egui::Button::new("<").min_size(egui::vec2(24.0, 24.0)));
                    prev_resp.widget_info(|| {
                        egui::WidgetInfo::labeled(
                            egui::Role::Button,
                            prev_resp.enabled(),
                            "Previous match",
                        )
                    });
                    if prev_resp.clicked() {
                        app.jump_to_find_hit(true);
                    }
                    // Next match button.
                    let next_resp = ui.add(egui::Button::new(">").min_size(egui::vec2(24.0, 24.0)));
                    next_resp.widget_info(|| {
                        egui::WidgetInfo::labeled(
                            egui::Role::Button,
                            next_resp.enabled(),
                            "Next match",
                        )
                    });
                    if next_resp.clicked() {
                        app.jump_to_find_hit(false);
                    }
                    // Close button.
                    let close_resp =
                        ui.add(egui::Button::new("x").min_size(egui::vec2(24.0, 24.0)));
                    close_resp.widget_info(|| {
                        egui::WidgetInfo::labeled(
                            egui::Role::Button,
                            close_resp.enabled(),
                            "Close find bar",
                        )
                    });
                    if close_resp.clicked() {
                        app.ui.find.reset();
                    }
                });
            });
        });
}
