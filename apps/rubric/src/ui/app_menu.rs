//! Main menu bar (File / Edit / View / Help).
//!
//! Extracted from `ui/app.rs` to reduce the god-file size. All methods called
//! from here must be `pub(crate)` on `RubricApp`.

use eframe::egui::{self, Ui};

use std::path::{Path, PathBuf};

use crate::data::pdf;
use crate::domain::project::Project;
use crate::ui::app::RubricApp;

/// Draw the top menu bar. Called from [`RubricApp::draw_ui`].
pub(crate) fn draw_menu_bar(app: &mut RubricApp, ui: &mut Ui) {
    use egui::MenuBar;
    MenuBar::new().ui(ui, |ui| {
        ui.menu_button("File", |ui| {
            if ui.button("New Project").clicked() {
                app.install_project(
                    Project::new("Untitled Rubric Project"),
                    None,
                    "New project created".to_string(),
                );
                ui.close();
            }
            if crate::ui::app::menu_shortcut_button(ui, "Open Project...", "Ctrl+O") {
                if let Some(path) = rfd::FileDialog::new()
                    .add_filter("Rubric project", &["rubric.json"])
                    .pick_file()
                {
                    app.open_project_path(path);
                }
                ui.close();
            }
            if crate::ui::app::menu_shortcut_button(ui, "Import PDF…", "Ctrl+I") {
                app.import_pdf_dialog();
                ui.close();
            }
            // Compare Project… (v0.8.2 P1): needs an active document to diff
            // against, so the entry is disabled with an explanatory hover
            // text when the current project has none (spec §6).
            let has_active_doc = app.active_doc().is_some();
            if ui
                .add_enabled(has_active_doc, egui::Button::new("Compare Project…"))
                .on_disabled_hover_text("Open a project first")
                .clicked()
            {
                app.open_compare_dialog();
                ui.close();
            }
            let total_markups: usize = app
                .history
                .current()
                .documents
                .iter()
                .map(|d| d.markups.len())
                .sum();
            let report_enabled = total_markups > 0;
            let has_source_pdf = app
                .history
                .current()
                .source_pdf
                .as_deref()
                .is_some_and(|p| !p.is_empty());
            if ui
                .add_enabled(report_enabled, egui::Button::new("Export Report…"))
                .on_disabled_hover_text("No markups to report yet")
                .clicked()
            {
                let project = app.history.current();
                let total_markups: usize = project.documents.iter().map(|d| d.markups.len()).sum();
                app.report_export = Some(crate::ui::app::ReportExportUi {
                    group_key: crate::domain::ReportGroupKey::Status,
                    format: crate::ui::app::ReportExportFormat::Text,
                    project_title: project.name.clone(),
                    total_markups,
                });
                ui.close();
            }
            if ui
                .add_enabled(has_source_pdf, egui::Button::new("Export Page Image…"))
                .on_disabled_hover_text("Import a PDF before exporting an image")
                .clicked()
            {
                if let Some(path) = rfd::FileDialog::new()
                    .set_file_name("rubric-page.png")
                    .add_filter("PNG image", &["png"])
                    .save_file()
                {
                    app.export_page_image(ui.ctx(), path);
                }
                ui.close();
            }
            if ui
                .add_enabled(has_source_pdf, egui::Button::new("Export PDF…"))
                .on_disabled_hover_text("Import a PDF before exporting")
                .clicked()
            {
                let source_pdf = app.history.current().source_pdf.clone().unwrap_or_default();
                if let Some(path) = rfd::FileDialog::new()
                    .set_file_name("rubric-export.pdf")
                    .add_filter("PDF document", &["pdf"])
                    .save_file()
                {
                    if !source_pdf.is_empty() {
                        if let Some(doc) = app.active_doc() {
                            let bates = app.history.current().settings.bates.clone();
                            match pdf::export_pdf_to(
                                Path::new(&source_pdf),
                                &path,
                                &doc.markups,
                                &bates,
                            ) {
                                Ok(()) => {
                                    app.set_status(
                                        crate::ui::app::StatusKind::Success,
                                        format!("PDF exported to {}", path.display()),
                                    );
                                }
                                Err(e) => {
                                    app.set_status(
                                        crate::ui::app::StatusKind::Error,
                                        format!("PDF export failed: {e}"),
                                    );
                                }
                            }
                        }
                    } else {
                        app.set_status(
                            crate::ui::app::StatusKind::Error,
                            "Nothing to export — import a PDF first",
                        );
                    }
                }
                ui.close();
            }
            if ui
                .add_enabled(
                    has_source_pdf,
                    egui::Button::new("Export Page to PDF…").shortcut_text("Ctrl+Alt+E"),
                )
                .on_disabled_hover_text("Import a PDF before exporting a single page")
                .clicked()
            {
                app.export_current_page_to_pdf();
                ui.close();
            }
            if ui
                .add_enabled(
                    has_source_pdf,
                    egui::Button::new("Export All Pages to PDF…").shortcut_text("Ctrl+Shift+E"),
                )
                .on_disabled_hover_text("Import a PDF before exporting all pages")
                .clicked()
            {
                app.export_all_pages_to_pdf_action();
                ui.close();
            }
            if ui
                .add_enabled(has_source_pdf, egui::Button::new("Print…"))
                .on_disabled_hover_text("Import a PDF before printing")
                .clicked()
            {
                app.print_page(ui.ctx());
                ui.close();
            }
            // Recent submenu: app-level recents (data layer), not project
            // settings — reads/writes `recent.json` in the config dir.
            ui.menu_button("Recent", |ui| {
                let recents = crate::data::load_recent();
                if recents.is_empty() {
                    ui.label("No recent projects");
                } else {
                    for r in recents.as_slice() {
                        let path = PathBuf::from(r);
                        let label = path
                            .file_name()
                            .map(|n| n.to_string_lossy().to_string())
                            .unwrap_or_else(|| r.clone());
                        let resp = ui.button(&label);
                        resp.clone().on_hover_text(r.as_str());
                        if resp.clicked() {
                            app.open_project_path(path);
                            ui.close();
                        }
                    }
                    ui.separator();
                    if ui.button("Clear Recent").clicked() {
                        let mut recent = crate::data::load_recent();
                        recent.clear();
                        // Report the real outcome: don't claim success when
                        // the recents file could not be rewritten (audit M2).
                        match crate::data::save_recent(&recent) {
                            Ok(()) => app.set_status(
                                crate::ui::app::StatusKind::Success,
                                "Recent list cleared",
                            ),
                            Err(e) => app.set_status(
                                crate::ui::app::StatusKind::Error,
                                format!("Could not clear the recent list: {e}"),
                            ),
                        };
                        ui.close();
                    }
                }
            });
            if crate::ui::app::menu_shortcut_button(ui, "Save Project", "Ctrl+S") {
                app.save_project_action();
                ui.close();
            }
            if crate::ui::app::menu_shortcut_button(ui, "Save Project As…", "Ctrl+Shift+S") {
                app.save_project_as_action();
                ui.close();
            }
            // Autosave controls (spec F-502). These edit `Settings`, which
            // is project data, so each change pushes one undo snapshot.
            ui.menu_button("Auto-save", |ui| {
                let mut enabled = app.history.current().settings.auto_save;
                if ui.checkbox(&mut enabled, "Enable Auto-save").changed() {
                    app.history.current_mut().settings.auto_save = enabled;
                    app.set_status(
                        crate::ui::app::StatusKind::Success,
                        if enabled {
                            "Auto-save on"
                        } else {
                            "Auto-save off"
                        },
                    );
                    app.push_snapshot_quiet();
                }
                ui.separator();
                let current = app.history.current().settings.auto_save_interval_secs;
                // Keep a non-preset persisted interval honest by showing it.
                let mut options = crate::domain::AUTO_SAVE_INTERVALS.to_vec();
                if !options.contains(&current) {
                    options.insert(0, current);
                }
                let mut chosen = current;
                for secs in options {
                    ui.selectable_value(
                        &mut chosen,
                        secs,
                        crate::domain::auto_save_interval_label(secs),
                    );
                }
                if chosen != current {
                    app.history.current_mut().settings.auto_save_interval_secs = chosen;
                    app.set_status(
                        crate::ui::app::StatusKind::Success,
                        format!(
                            "Auto-save every {}",
                            crate::domain::auto_save_interval_label(chosen)
                        ),
                    );
                    app.push_snapshot_quiet();
                }
            });
            ui.separator();
            if ui.button("Quit").clicked() {
                if app.ui.dirty {
                    app.ui.quit_confirm = true;
                } else {
                    // Let eframe tear down normally instead of exiting the
                    // process outright.
                    ui.ctx().send_viewport_cmd(egui::ViewportCommand::Close);
                }
            }
        });
        ui.menu_button("Edit", |ui| {
            if ui
                .add_enabled(
                    app.history.can_undo(),
                    egui::Button::new("Undo").shortcut_text("Ctrl+Z"),
                )
                .clicked()
            {
                app.apply_editor_action(crate::domain::EditorAction::Undo);
                ui.close();
            }
            if ui
                .add_enabled(
                    app.history.can_redo(),
                    egui::Button::new("Redo").shortcut_text("Ctrl+Y"),
                )
                .clicked()
            {
                app.apply_editor_action(crate::domain::EditorAction::Redo);
                ui.close();
            }
            ui.separator();
            // Select All (full-app audit M10): select every editable,
            // visible markup on the current page — the delete and
            // apply-style paths already operate on the whole selection.
            if crate::ui::app::menu_shortcut_button(ui, "Select All", "Ctrl+A") {
                app.select_all_on_page();
                ui.close();
            }
            ui.separator();
            // Find... entry opening the find bar (same action as Ctrl+F / Cmd+F)
            if crate::ui::app::menu_shortcut_button(ui, "Find...", "Ctrl+F") {
                app.toggle_find_bar();
            }
            // AccessKit: the menu button's visible label ("Find...") is
            // registered automatically by egui; no extra widget_info needed.
            crate::ui::menu::draw_selection_commands(ui, &mut app.ui);
        });
        ui.menu_button("View", |ui| {
            if crate::ui::app::menu_shortcut_button(ui, "Zoom In", "Ctrl++") {
                app.set_zoom_level(app.ui.zoom * 1.25);
                ui.close();
            }
            if crate::ui::app::menu_shortcut_button(ui, "Zoom Out", "Ctrl+-") {
                app.set_zoom_level(app.ui.zoom * 0.8);
                ui.close();
            }
            if crate::ui::app::menu_shortcut_button(ui, "Fit Page", "Ctrl+0") {
                app.fit_page();
                ui.close();
            }
            // Drag calibration (v0.4 gap #4): selecting the tool starts a
            // two-click reference segment on the canvas; the dialog that
            // follows writes the page scale.
            if ui
                .button("Calibrate Scale (click two points on canvas)…")
                .clicked()
            {
                app.select_tool(crate::domain::Tool::Calibrate);
                ui.close();
            }
            ui.separator();
            // Page navigation in the menu (full-app audit M10): gated at
            // document boundaries so the menu never silently does nothing.
            let count = app.active_doc().map(|d| d.page_count()).unwrap_or(0);
            let current = app.ui.current_page.min(count.saturating_sub(1));
            if ui
                .add_enabled(
                    current > 0,
                    egui::Button::new("Previous Page").shortcut_text("PageUp"),
                )
                .on_disabled_hover_text("Already on the first page")
                .clicked()
            {
                app.jump_to_page(current.saturating_sub(1));
            }
            if ui
                .add_enabled(
                    current + 1 < count,
                    egui::Button::new("Next Page").shortcut_text("PageDown"),
                )
                .on_disabled_hover_text("Already on the last page")
                .clicked()
            {
                app.jump_to_page(current + 1);
            }
            if ui.button("Full Screen").clicked() {
                // Read the live state so the toggle is truthful even if the
                // WM changed it out from under us.
                let fullscreen = ui
                    .ctx()
                    .input(|i| i.viewport().fullscreen)
                    .unwrap_or(app.ui.fullscreen);
                app.ui.fullscreen = !fullscreen;
                ui.ctx()
                    .send_viewport_cmd(egui::ViewportCommand::Fullscreen(!fullscreen));
                app.set_status(
                    crate::ui::app::StatusKind::Info,
                    if app.ui.fullscreen {
                        "Full screen on (Esc-exit via the View menu)"
                    } else {
                        "Full screen off"
                    },
                );
            }
            ui.separator();
            for pct in crate::domain::view::ZOOM_PRESETS {
                let zoom = pct as f32 / 100.0;
                if ui.button(format!("{}%", pct)).clicked() {
                    // Issue #470: scale about the canvas centre instead of the
                    // page's top-left corner.
                    app.zoom_to_with_toast(zoom, &format!("Zoom {}%", pct));
                }
            }
            ui.separator();
            // Custom zoom entry (type any percentage).
            ui.horizontal(|ui| {
                ui.label("Custom zoom:");
                let mut custom_zoom = (app.ui.zoom * 100.0) as i32;
                if ui
                    .add(
                        egui::DragValue::new(&mut custom_zoom)
                            .speed(1)
                            .range(
                                (crate::domain::view::MIN_ZOOM * 100.0) as i32
                                    ..=(crate::domain::view::MAX_ZOOM * 100.0) as i32,
                            )
                            .suffix(" %"),
                    )
                    .changed()
                {
                    // Issue #470: same centre anchor as the presets.
                    app.zoom_to_with_toast(
                        custom_zoom as f32 / 100.0,
                        &format!("Zoom {}%", custom_zoom),
                    );
                }
            });
            ui.separator();
            // Canvas guides (F-405): grid visibility, snapping and pitch.
            // Grid lines are only drawn when the pitch resolves at the
            // current zoom, so the tick stays honest even when off.
            let mut grid_visible = app.ui.grid.visible;
            if ui.checkbox(&mut grid_visible, "Show Grid").changed() {
                app.ui.grid.visible = grid_visible;
            }
            if ui.checkbox(&mut app.ui.grid.snap, "Snap to Grid").clicked() {
                app.set_status(
                    crate::ui::app::StatusKind::Info,
                    if app.ui.grid.snap {
                        "Snap to grid on"
                    } else {
                        "Snap to grid off"
                    },
                );
            }
            ui.menu_button("Grid Spacing", |ui| {
                let mut spacing = app.ui.grid.spacing;
                for s in crate::domain::Grid::SPACINGS {
                    if ui
                        .selectable_value(&mut spacing, s, format!("{s} pt"))
                        .clicked()
                    {
                        app.ui.grid.spacing = s;
                        app.set_status(
                            crate::ui::app::StatusKind::Info,
                            format!("Grid spacing → {s} pt"),
                        );
                    }
                }
            });
            ui.separator();
            {
                let mut show_measurements = app.history.current().settings.show_measurements;
                if ui
                    .checkbox(&mut show_measurements, "Show Measurements")
                    .changed()
                {
                    app.history.current_mut().settings.show_measurements = show_measurements;
                    app.set_status(
                        crate::ui::app::StatusKind::Info,
                        if show_measurements {
                            "Measurements shown"
                        } else {
                            "Measurements hidden"
                        },
                    );
                    app.push_snapshot_quiet();
                }
            }
            ui.separator();
            ui.menu_button("Theme", |ui| {
                for option in crate::domain::Theme::ALL {
                    let mut current = app.theme;
                    if ui
                        .radio_value(&mut current, option, option.label())
                        .clicked()
                        && current != app.theme
                    {
                        app.set_theme(ui.ctx(), current);
                    }
                }
            });
            let mut high_contrast = app.high_contrast;
            if ui
                .checkbox(&mut high_contrast, "High Contrast")
                .on_hover_text("Maximum contrast for low-vision use (WCAG AAA text)")
                .changed()
            {
                app.set_high_contrast(ui.ctx(), high_contrast);
            }
            ui.separator();
            // UI scale (P1-11): user-visible control for the pixels-per-point
            // factor already persisted in prefs and applied at startup.
            ui.horizontal(|ui| {
                ui.label("UI Scale:");
                let mut ui_scale = (app.ui_scale * 100.0) as i32;
                if ui
                    .add(
                        egui::DragValue::new(&mut ui_scale)
                            .speed(1)
                            .range(50..=200)
                            .suffix(" %"),
                    )
                    .changed()
                {
                    app.ui_scale = ui_scale as f32 / 100.0;
                    ui.ctx().set_pixels_per_point(app.ui_scale.clamp(
                        crate::domain::theme::MIN_UI_SCALE,
                        crate::domain::theme::MAX_UI_SCALE,
                    ));
                    app.set_status(
                        crate::ui::app::StatusKind::Info,
                        format!("UI scale {}%", ui_scale),
                    );
                    app.save_app_prefs();
                }
            });
            ui.separator();
            // The consolidated left panel carries Pages/Tools/Tool Chest as
            // tabs (UI redesign T1), so the per-panel toggles below replace
            // the old "Show Tool Chest"/"Show Pages" checkboxes.
            if ui.checkbox(&mut app.ui.focus_mode, "Focus Mode").changed() {
                app.set_status(
                    crate::ui::app::StatusKind::Info,
                    if app.ui.focus_mode {
                        "Focus mode on — panels hidden"
                    } else {
                        "Focus mode off"
                    },
                );
                app.save_app_prefs();
            }
            if ui
                .checkbox(&mut app.ui.left_panel_visible, "Show Left Panel (Ctrl+1)")
                .changed()
            {
                app.ui.focus_mode = false;
                app.set_status(
                    crate::ui::app::StatusKind::Info,
                    if app.ui.left_panel_visible {
                        "Left panel shown"
                    } else {
                        "Left panel hidden"
                    },
                );
                app.save_app_prefs();
            }
            if ui
                .checkbox(&mut app.ui.inspector_visible, "Show Inspector (Ctrl+2)")
                .changed()
            {
                app.ui.focus_mode = false;
                app.set_status(
                    crate::ui::app::StatusKind::Info,
                    if app.ui.inspector_visible {
                        "Inspector shown"
                    } else {
                        "Inspector hidden"
                    },
                );
                app.save_app_prefs();
            }
            if ui
                .checkbox(
                    &mut app.ui.bottom_panel_visible,
                    "Show Bottom Panel (Ctrl+3)",
                )
                .changed()
            {
                app.ui.focus_mode = false;
                app.set_status(
                    crate::ui::app::StatusKind::Info,
                    if app.ui.bottom_panel_visible {
                        "Bottom panel shown"
                    } else {
                        "Bottom panel hidden"
                    },
                );
                app.save_app_prefs();
            }
            ui.separator();
            ui.menu_button("Bottom Tab", |ui| {
                for tab in crate::ui::app_bottom_panel::BottomTab::ALL {
                    if ui
                        .selectable_label(app.ui.bottom_tab == tab, tab.label())
                        .clicked()
                    {
                        app.ui.bottom_tab = tab;
                        app.ui.bottom_panel_visible = true;
                        app.ui.focus_mode = false;
                    }
                }
            });
            ui.menu_button("Left Tab", |ui| {
                for tab in crate::ui::app_left_panel::LeftPanel::ALL {
                    if ui
                        .selectable_label(app.ui.left_panel == tab, tab.label())
                        .clicked()
                    {
                        app.ui.left_panel = tab;
                        app.ui.left_panel_visible = true;
                        app.ui.focus_mode = false;
                    }
                }
            });
            ui.separator();
            // Toolbar customization (F-608): opens the 4-pane customize
            // dialog with live preview and drag-to-assign commands.
            if ui.button("Customize Toolbars…").clicked() {
                app.toolbar_customize_state.open = true;
                app.set_status(
                    crate::ui::app::StatusKind::Info,
                    "Toolbar customization opened",
                );
                ui.close();
            }
        });
        ui.menu_button("Help", |ui| {
            if ui.button("About Rubric").clicked() {
                app.show_about = !app.show_about;
                ui.close();
            }
            if ui.button("Check for Updates…").clicked() {
                app.set_status(crate::ui::app::StatusKind::Info, "Checking for updates…");
                app.begin_update_check(ui.ctx());
                ui.close();
            }
            if ui.button("Report a Bug…").clicked() {
                app.report = Some(crate::ui::app::BugReportUi::new(
                    crash_report::Environment::capture(env!("CARGO_PKG_VERSION")),
                    "describe what you were doing when the problem happened",
                ));
                ui.close();
            }
            ui.separator();
            if ui.button("Keyboard Shortcuts…").clicked() {
                app.show_keyboard_shortcuts = !app.show_keyboard_shortcuts;
                ui.close();
            }
            if ui.button("User Guide…").clicked() {
                app.show_user_guide = !app.show_user_guide;
                ui.close();
            }
        });
    });
}

#[cfg(test)]
mod tests {
    /// Treat "..." and "…" as the same trailing ellipsis, so the guide can
    /// write either while matching the menu label.
    fn without_ellipsis(label: &str) -> &str {
        let trimmed = label.trim();
        trimmed
            .strip_suffix('…')
            .or_else(|| trimmed.strip_suffix("..."))
            .unwrap_or(trimmed)
            .trim()
    }

    /// Every string literal inside the File menu builder in this file.
    fn file_menu_literals() -> Vec<String> {
        let src = include_str!("app_menu.rs");
        let start = src
            .find("ui.menu_button(\"File\"")
            .expect("File menu builder must exist");
        let rest = &src[start..];
        let end = rest
            .find("ui.menu_button(\"Edit\"")
            .expect("Edit menu builder must follow the File menu");
        let mut literals = Vec::new();
        let mut chars = rest[..end].chars();
        while let Some(c) = chars.next() {
            if c != '"' {
                continue;
            }
            let mut literal = String::new();
            while let Some(c) = chars.next() {
                match c {
                    '\\' => {
                        if let Some(escaped) = chars.next() {
                            literal.push(escaped);
                        }
                    }
                    '"' => break,
                    _ => literal.push(c),
                }
            }
            literals.push(literal);
        }
        literals
    }

    /// Command labels the user guide attributes to the File menu: the text
    /// after "File ▸" / "File >" and any quoted "…" command such as
    /// `Choose "Export Page to PDF…"`.
    fn guide_file_menu_labels(guide: &str) -> Vec<String> {
        let mut labels = Vec::new();
        for marker in ["File ▸ ", "File > "] {
            let mut rest = guide;
            while let Some(i) = rest.find(marker) {
                rest = &rest[i + marker.len()..];
                let end = rest.find(['\n', '`', '(', ',']).unwrap_or(rest.len());
                let mut candidate = &rest[..end];
                // Stop at the ellipsis: anything after it is prose, e.g.
                // "File ▸ Export PDF… bakes your markups".
                if let Some(dots) = candidate.find("...") {
                    candidate = &candidate[..dots + 3];
                } else if let Some(dots) = candidate.find('…') {
                    candidate = &candidate[..dots + '…'.len_utf8()];
                }
                let label = candidate.trim();
                if !label.is_empty() {
                    labels.push(label.to_string());
                }
            }
        }
        // Quoted menu commands ending in an ellipsis.
        let mut rest = guide;
        while let Some(i) = rest.find('"') {
            rest = &rest[i + 1..];
            let Some(j) = rest.find('"') else {
                break;
            };
            let inner = &rest[..j];
            rest = &rest[j + 1..];
            if inner.ends_with('…') || inner.ends_with("...") {
                labels.push(inner.to_string());
            }
        }
        labels
    }

    #[test]
    fn user_guide_file_menu_commands_exist_in_the_menu_builder() {
        let menu: Vec<String> = file_menu_literals()
            .iter()
            .map(|label| without_ellipsis(label).to_string())
            .collect();
        let mentions = guide_file_menu_labels(crate::ui::app::USER_GUIDE);
        assert!(
            mentions.len() >= 8,
            "expected USER_GUIDE.md to name File-menu commands, found {mentions:?}"
        );
        for label in mentions {
            let wanted = without_ellipsis(&label);
            assert!(
                menu.iter().any(|candidate| candidate == wanted),
                "USER_GUIDE.md names File-menu command {label:?}, but app_menu.rs has no such label"
            );
        }
    }
}
