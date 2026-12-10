//! Main menu bar (File / Edit / View / Help).
//!
//! Extracted from `ui/app.rs` to reduce the god-file size. All methods called
//! from here must be `pub(crate)` on `RubricApp`.

use cpui::{Ui, Shortcut};

use std::path::{Path, PathBuf};

use crate::data::pdf;
use crate::domain::project::Project;
use crate::domain::session::StatusKind;
use crate::ui::app::RubricApp;

/// Draw the top menu bar. Called from [`RubricApp::draw_ui`].
pub(crate) fn draw_menu_bar(app: &mut RubricApp, ui: &mut Ui) {
    ui.menu_bar().children(|ui| {
        ui.menu("File").children(|ui| {
            if ui.menu_item("New Project").clicked() {
                app.install_project(
                    Project::new("Untitled Rubric Project"),
                    None,
                    "New project created".to_string(),
                );
            }
            if menu_shortcut_item(ui, "Open Project…", "Ctrl+O") {
                if let Some(path) = rfd::FileDialog::new()
                    .add_filter("Rubric project", &["rubric.json"])
                    .pick_file()
                {
                    app.open_project_path(path);
                }
            }
            if menu_shortcut_item(ui, "Import PDF…", "Ctrl+I") {
                app.import_pdf_dialog();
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
            if ui.menu_item("Export Report…")
                .enabled(report_enabled)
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
            }
            if ui.menu_item("Export Page Image…")
                .enabled(has_source_pdf)
                .on_disabled_hover_text("Import a PDF before exporting an image")
                .clicked()
            {
                if let Some(path) = rfd::FileDialog::new()
                    .set_file_name("rubric-page.png")
                    .add_filter("PNG image", &["png"])
                    .save_file()
                {
                    // NOTE: export_page_image signature needs to accept &mut Ui instead of &Context
                    app.export_page_image(ui, path);
                }
            }
            if ui.menu_item("Export PDF…")
                .enabled(has_source_pdf)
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
                                        StatusKind::Success,
                                        format!("PDF exported to {}", path.display()),
                                    );
                                }
                                Err(e) => {
                                    app.set_status(
                                        StatusKind::Error,
                                        format!("PDF export failed: {e}"),
                                    );
                                }
                            }
                        }
                    } else {
                        app.set_status(
                            StatusKind::Error,
                            "Nothing to export — import a PDF first",
                        );
                    }
                }
            }
            // Flatten-to-PDF (gap #1): a path from markups back into a PDF.
            // Both items need the imported source PDF — without one there is no
            // page content to flatten the markups onto — so they are disabled
            // until a PDF is imported.
            if ui.menu_item("Export Page to PDF…")
                .enabled(has_source_pdf)
                .on_disabled_hover_text("Import a PDF before flattening a page")
                .clicked()
            {
                app.export_current_page_to_pdf();
            }
            if ui.menu_item("Export All Pages to PDF…")
                .enabled(has_source_pdf)
                .on_disabled_hover_text("Import a PDF before flattening pages")
                .clicked()
            {
                app.export_all_pages_to_pdf_action();
            }
            if ui.menu_item("Print…")
                .enabled(has_source_pdf)
                .on_disabled_hover_text("Import a PDF before printing")
                .clicked()
            {
                // NOTE: print_page signature needs to accept &mut Ui instead of &Context
                app.print_page(ui);
            }
            // Recent submenu: app-level recents (data layer), not project
            // settings — reads/writes `recent.json` in the config dir.
            ui.submenu("Recent").children(|ui| {
                let recents = crate::data::load_recent();
                if recents.is_empty() {
                    ui.menu_item("No recent projects");
                } else {
                    for r in recents.as_slice() {
                        let path = PathBuf::from(r);
                        let label = path
                            .file_name()
                            .map(|n| n.to_string_lossy().to_string())
                            .unwrap_or_else(|| r.clone());
                        if ui.menu_item(label).on_hover_text(r.as_str()).clicked() {
                            app.open_project_path(path);
                        }
                    }
                    ui.menu_separator();
                    if ui.menu_item("Clear Recent").clicked() {
                        let mut recent = crate::data::load_recent();
                        recent.clear();
                        // Report the real outcome: don't claim success when
                        // the recents file could not be rewritten (audit M2).
                        match crate::data::save_recent(&recent) {
                            Ok(()) => app.set_status(
                                StatusKind::Success,
                                "Recent list cleared",
                            ),
                            Err(e) => app.set_status(
                                StatusKind::Error,
                                format!("Could not clear the recent list: {e}"),
                            ),
                        };
                    }
                }
            });
            if menu_shortcut_item(ui, "Save Project", "Ctrl+S") {
                app.save_project_action();
            }
            if menu_shortcut_item(ui, "Save Project As…", "Ctrl+Shift+S") {
                app.save_project_as_action();
            }
            // Autosave controls (spec F-502). These edit `Settings`, which
            // is project data, so each change pushes one undo snapshot.
            ui.submenu("Auto-save").children(|ui| {
                let mut enabled = app.history.current().settings.auto_save;
                if ui.menu_item("Enable Auto-save")
                    .checked(enabled)
                    .clicked()
                {
                    app.history.current_mut().settings.auto_save = enabled;
                    app.set_status(
                        StatusKind::Success,
                        if enabled {
                            "Auto-save on"
                        } else {
                            "Auto-save off"
                        },
                    );
                    app.push_snapshot_quiet();
                }
                ui.menu_separator();
                let current = app.history.current().settings.auto_save_interval_secs;
                // Keep a non-preset persisted interval honest by showing it.
                let mut options = crate::domain::AUTO_SAVE_INTERVALS.to_vec();
                if !options.contains(&current) {
                    options.insert(0, current);
                }
                let mut chosen = current;
                for secs in options {
                    let label = crate::domain::auto_save_interval_label(secs);
                    if ui.menu_item(label).checked(chosen == secs).clicked() {
                        chosen = secs;
                    }
                }
                if chosen != current {
                    app.history.current_mut().settings.auto_save_interval_secs = chosen;
                    app.set_status(
                        StatusKind::Success,
                        format!(
                            "Auto-save every {}",
                            crate::domain::auto_save_interval_label(chosen)
                        ),
                    );
                    app.push_snapshot_quiet();
                }
            });
            ui.menu_separator();
            if ui.menu_item("Quit").clicked() {
                if app.ui.dirty {
                    app.ui.quit_confirm = true;
                } else {
                    // Close the window via the platform.
                    ui.close_window();
                }
            }
        });
        ui.menu("Edit").children(|ui| {
            if ui.menu_item("Undo")
                .shortcut("Ctrl+Z")
                .enabled(app.history.can_undo())
                .clicked()
            {
                app.apply_editor_action(crate::domain::EditorAction::Undo);
            }
            if ui.menu_item("Redo")
                .shortcut("Ctrl+Y")
                .enabled(app.history.can_redo())
                .clicked()
            {
                app.apply_editor_action(crate::domain::EditorAction::Redo);
            }
            ui.menu_separator();
            // Select All (full-app audit M10): select every editable,
            // visible markup on the current page — the delete and
            // apply-style paths already operate on the whole selection.
            if menu_shortcut_item(ui, "Select All", "Ctrl+A") {
                app.select_all_on_page();
            }
            ui.menu_separator();
            crate::ui::menu::draw_selection_commands(ui, &mut app.ui);
        });
        ui.menu("View").children(|ui| {
            if menu_shortcut_item(ui, "Zoom In", "Ctrl++") {
                app.set_zoom_level(app.ui.zoom * 1.25);
            }
            if menu_shortcut_item(ui, "Zoom Out", "Ctrl+-") {
                app.set_zoom_level(app.ui.zoom * 0.8);
            }
            if menu_shortcut_item(ui, "Fit Page", "Ctrl+0") {
                app.fit_page();
            }
            // Drag calibration (v0.4 gap #4): selecting the tool starts a
            // two-click reference segment on the canvas; the dialog that
            // follows writes the page scale.
            if ui.menu_item("Calibrate Scale (click two points on canvas)…").clicked() {
                app.select_tool(crate::domain::Tool::Calibrate);
            }
            ui.menu_separator();
            // Page navigation in the menu (full-app audit M10): gated at
            // document boundaries so the menu never silently does nothing.
            let count = app.active_doc().map(|d| d.page_count()).unwrap_or(0);
            let current = app.ui.current_page.min(count.saturating_sub(1));
            if ui.menu_item("Previous Page")
                .shortcut("PageUp")
                .enabled(current > 0)
                .on_disabled_hover_text("Already on the first page")
                .clicked()
            {
                app.jump_to_page(current.saturating_sub(1));
            }
            if ui.menu_item("Next Page")
                .shortcut("PageDown")
                .enabled(current + 1 < count)
                .on_disabled_hover_text("Already on the last page")
                .clicked()
            {
                app.jump_to_page(current + 1);
            }
            if ui.menu_item("Full Screen").clicked() {
                // Read the live state so the toggle is truthful even if the
                // WM changed it out from under us.
                // NOTE: is_fullscreen() not available on Ui; use tracked state
                let fullscreen = app.ui.fullscreen;
                app.ui.fullscreen = !fullscreen;
                ui.set_fullscreen(!fullscreen);
                app.set_status(
                    StatusKind::Info,
                    if app.ui.fullscreen {
                        "Full screen on (Esc-exit via the View menu)"
                    } else {
                        "Full screen off"
                    },
                );
            }
            ui.menu_separator();
            for pct in crate::domain::view::ZOOM_PRESETS {
                let zoom = pct as f32 / 100.0;
                if ui.menu_item(format!("{}%", pct)).clicked() {
                    app.ui.zoom = crate::domain::view::clamp_zoom(zoom);
                    app.set_toast(StatusKind::Info, format!("Zoom {}%", pct));
                }
            }
            ui.menu_separator();
            // Custom zoom entry (type any percentage).
            ui.menu_item("Custom zoom:").children(|ui| {
                let mut custom_zoom = (app.ui.zoom * 100.0) as i32;
                if ui.number_input(&mut custom_zoom)
                    .speed(1)
                    .range(
                        (crate::domain::view::MIN_ZOOM * 100.0) as i32
                            ..=(crate::domain::view::MAX_ZOOM * 100.0) as i32,
                    )
                    .suffix(" %")
                    .changed()
                {
                    app.ui.zoom = crate::domain::view::clamp_zoom(custom_zoom as f32 / 100.0);
                    app.set_toast(
                        StatusKind::Info,
                        format!("Zoom {}%", custom_zoom),
                    );
                }
            });
            ui.menu_separator();
            // Canvas guides (F-405): grid visibility, snapping and pitch.
            // Grid lines are only drawn when the pitch resolves at the
            // current zoom, so the tick stays honest even when off.
            let mut grid_visible = app.ui.grid.visible;
            if ui.menu_item("Show Grid").checked(grid_visible).clicked() {
                app.ui.grid.visible = grid_visible;
            }
            let mut grid_snap = app.ui.grid.snap;
            if ui.menu_item("Snap to Grid").checked(grid_snap).clicked() {
                app.ui.grid.snap = grid_snap;
                app.set_status(
                    StatusKind::Info,
                    if grid_snap {
                        "Snap to grid on"
                    } else {
                        "Snap to grid off"
                    },
                );
            }
            ui.submenu("Grid Spacing").children(|ui| {
                let mut spacing = app.ui.grid.spacing;
                for s in crate::domain::Grid::SPACINGS {
                    if ui.menu_item(format!("{} pt", s))
                        .checked(spacing == s)
                        .clicked()
                    {
                        app.ui.grid.spacing = s;
                        app.set_status(
                            StatusKind::Info,
                            format!("Grid spacing → {s} pt"),
                        );
                    }
                }
            });
            ui.menu_separator();
            {
                let mut show_measurements = app.history.current().settings.show_measurements;
                if ui.menu_item("Show Measurements")
                    .checked(show_measurements)
                    .clicked()
                {
                    app.history.current_mut().settings.show_measurements = show_measurements;
                    app.set_status(
                        StatusKind::Info,
                        if show_measurements {
                            "Measurements shown"
                        } else {
                            "Measurements hidden"
                        },
                    );
                    app.push_snapshot_quiet();
                }
            }
            ui.menu_separator();
            ui.submenu("Theme").children(|ui| {
                for option in crate::domain::Theme::ALL {
                    let mut current = app.theme;
                    if ui.menu_item(option.label())
                        .checked(current == option)
                        .clicked()
                        && current != app.theme
                    {
                        // NOTE: set_theme signature needs to accept &mut Ui instead of &Context
                        app.set_theme(ui, current);
                    }
                }
            });
            let mut high_contrast = app.high_contrast;
            if ui.menu_item("High Contrast")
                .checked(high_contrast)
                .on_hover_text("Maximum contrast for low-vision use (WCAG AAA text)")
                .clicked()
            {
                // NOTE: set_high_contrast signature needs to accept &mut Ui instead of &Context
                app.set_high_contrast(ui, high_contrast);
            }
            ui.menu_separator();
            // UI scale (P1-11): user-visible control for the pixels-per-point
            // factor already persisted in prefs and applied at startup.
            ui.menu_item("UI Scale:").children(|ui| {
                let mut ui_scale = (app.ui_scale * 100.0) as i32;
                if ui.number_input(&mut ui_scale)
                    .speed(1)
                    .range(50..=200)
                    .suffix(" %")
                    .changed()
                {
                    app.ui_scale = ui_scale as f32 / 100.0;
                    ui.set_text_scale(cpui::TextScale::Fixed(app.ui_scale));
                    app.set_status(
                        StatusKind::Info,
                        format!("UI scale {}%", ui_scale),
                    );
                    app.save_app_prefs();
                }
            });
            ui.menu_separator();
            // The consolidated left panel carries Pages/Tools/Tool Chest as
            // tabs (UI redesign T1), so the per-panel toggles below replace
            // the old "Show Tool Chest"/"Show Pages" checkboxes.
            let mut focus_mode = app.ui.focus_mode;
            if ui.menu_item("Focus Mode")
                .checked(focus_mode)
                .clicked()
            {
                app.ui.focus_mode = focus_mode;
                app.set_status(
                    StatusKind::Info,
                    if focus_mode {
                        "Focus mode on — panels hidden"
                    } else {
                        "Focus mode off"
                    },
                );
                app.save_app_prefs();
            }
            let mut left_visible = app.ui.left_panel_visible;
            if ui.menu_item("Show Left Panel (Ctrl+1)")
                .checked(left_visible)
                .clicked()
            {
                app.ui.left_panel_visible = left_visible;
                app.ui.focus_mode = false;
                app.set_status(
                    StatusKind::Info,
                    if left_visible {
                        "Left panel shown"
                    } else {
                        "Left panel hidden"
                    },
                );
                app.save_app_prefs();
            }
            let mut inspector_visible = app.ui.inspector_visible;
            if ui.menu_item("Show Inspector (Ctrl+2)")
                .checked(inspector_visible)
                .clicked()
            {
                app.ui.inspector_visible = inspector_visible;
                app.ui.focus_mode = false;
                app.set_status(
                    StatusKind::Info,
                    if inspector_visible {
                        "Inspector shown"
                    } else {
                        "Inspector hidden"
                    },
                );
                app.save_app_prefs();
            }
            let mut bottom_visible = app.ui.bottom_panel_visible;
            if ui.menu_item("Show Bottom Panel (Ctrl+3)")
                .checked(bottom_visible)
                .clicked()
            {
                app.ui.bottom_panel_visible = bottom_visible;
                app.ui.focus_mode = false;
                app.set_status(
                    StatusKind::Info,
                    if bottom_visible {
                        "Bottom panel shown"
                    } else {
                        "Bottom panel hidden"
                    },
                );
                app.save_app_prefs();
            }
            ui.menu_separator();
            ui.submenu("Bottom Tab").children(|ui| {
                for tab in crate::ui::app_bottom_panel::BottomTab::ALL {
                    if ui.menu_item(tab.label())
                        .checked(app.ui.bottom_tab == tab)
                        .clicked()
                    {
                        app.ui.bottom_tab = tab;
                        app.ui.bottom_panel_visible = true;
                        app.ui.focus_mode = false;
                    }
                }
            });
            ui.submenu("Left Tab").children(|ui| {
                for tab in crate::ui::app_left_panel::LeftPanel::ALL {
                    if ui.menu_item(tab.label())
                        .checked(app.ui.left_panel == tab)
                        .clicked()
                    {
                        app.ui.left_panel = tab;
                        app.ui.left_panel_visible = true;
                        app.ui.focus_mode = false;
                    }
                }
            });
            ui.menu_separator();
            // Toolbar customization (F-608): opens the 4-pane customize
            // dialog with live preview and drag-to-assign commands.
            if ui.menu_item("Customize Toolbars…").clicked() {
                app.toolbar_customize_state.open = true;
                app.set_status(
                    StatusKind::Info,
                    "Toolbar customization opened",
                );
            }
        });
        ui.menu("Profiles").children(|ui| {
            // Real saved profiles from the ProfileStore. Names only — no
            // glyph column, no fake predefined list. Applying goes through
            // the existing ProfileApplicator path (apply_profile).
            let names: Vec<String> = app
                .profile_store
                .list_profiles()
                .map(|v| v.into_iter().map(|s| s.name).collect())
                .unwrap_or_default();
            for name in &names {
                if ui.menu_item(name).clicked() {
                    if let Ok(profile) = app.profile_store.load_profile(name) {
                        // NOTE: apply_profile signature needs to accept &mut Ui instead of &Context
                        let _ = app.apply_profile(ui, &profile);
                        app.active_profile = name.clone();
                        app.save_app_prefs();
                    }
                }
            }
            if !names.is_empty() {
                ui.menu_separator();
            }
            if ui.menu_item("Manage Profiles…").clicked() {
                // NOTE: profile_manager_dialog::open signature needs to accept &mut Ui instead of &Context
                crate::ui::profile_manager_dialog::open(ui);
            }
            ui.menu_separator();
            if ui.menu_item("Save Current Layout…").clicked() {
                // NOTE: save_profile_dialog::open signature needs to accept &mut Ui instead of &Context
                crate::ui::save_profile_dialog::open(ui);
            }
        });
        ui.menu("Help").children(|ui| {
            if ui.menu_item("About Rubric").clicked() {
                app.show_about = !app.show_about;
            }
            if ui.menu_item("Check for Updates…").clicked() {
                app.set_status(StatusKind::Info, "Checking for updates…");
                // NOTE: begin_update_check signature needs to accept &mut Ui instead of &Context
                app.begin_update_check(ui);
            }
            if ui.menu_item("Report a Bug…").clicked() {
                app.report = Some(crate::ui::app::BugReportUi::new(
                    crash_report::Environment::capture(env!("CARGO_PKG_VERSION")),
                    "describe what you were doing when the problem happened",
                ));
            }
            ui.menu_separator();
            if ui.menu_item("Keyboard Shortcuts…").clicked() {
                app.show_keyboard_shortcuts = !app.show_keyboard_shortcuts;
            }
            if ui.menu_item("User Guide…").clicked() {
                app.show_user_guide = !app.show_user_guide;
            }
        });
    });
}

/// Helper for menu items with keyboard shortcuts.
fn menu_shortcut_item(ui: &mut Ui, label: &str, shortcut: &str) -> bool {
    ui.menu_item(label).shortcut(shortcut).clicked()
}