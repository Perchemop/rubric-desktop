//! The main cpui application: layout, state, and high-level orchestration.

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use cpui::{App, Bitmap, Key, Modifiers, Painter, Point, Rect, Ui, Vec2};
use rfd::AsyncFileDialog;

use crate::data::{
    autosave, autosave_due, load_prefs, load_project, load_recent, normalise_project_filename,
    save_prefs, save_project, save_recent,
};
use crate::domain::style::DefaultStyles;
use crate::domain::units::calibrate_scale;
use crate::domain::{
    view, AppPrefs, Corner, Document, EditorAction, Grid, History, Markup, MarkupGroupKey,
    MarkupKind, MarkupListSort, MarkupStyle, MeasureUnit, Project, Pt, Report, ReportGroupKey,
    ReviewStatus, StampPreset, StylePreset, StylePresetLibrary, Theme, Tool,
};
use crate::ui::{app_dialogs, canvas, pages, theme};
use uuid::Uuid;

/// User guide embedded at build time for Help ▸ User Guide.
pub(crate) const USER_GUIDE: &str = include_str!("../../../../USER_GUIDE.md");

/// Session-only state for the calibration dialog (v0.4 gap #4).
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct CalibrationDialog {
    pub(crate) page: usize,
    pub(crate) segment_points: f64,
    pub(crate) real_units: f64,
    pub(crate) unit: MeasureUnit,
}

/// Session-only state for the takeoff condition dialog (T8).
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct TakeoffDialogState {
    pub(crate) editing_id: Option<uuid::Uuid>,
    pub(crate) name: String,
    pub(crate) kind: crate::domain::takeoff::ConditionKind,
    pub(crate) height: String,
    pub(crate) height_error: bool,
    pub(crate) colour: crate::domain::style::Color,
    pub(crate) notes: String,
    pub(crate) original_name: String,
    pub(crate) has_assignments: bool,
    pub(crate) assigned_count: usize,
    pub(crate) focus_name: bool,
    pub(crate) show_delete_confirm: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ReportExportFormat {
    Text,
    Json,
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) struct ReportExportUi {
    pub(crate) group_key: ReportGroupKey,
    pub(crate) format: ReportExportFormat,
    pub(crate) project_title: String,
    pub(crate) total_markups: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum InspectorMode {
    Selection,
    Properties,
    Comments,
    Measure,
    Settings,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum StatusKind {
    Info,
    Success,
    Warning,
    Error,
}

/// UI-only session state.
#[derive(Debug, Clone)]
pub(crate) struct UiState {
    pub(crate) selected: HashSet<Uuid>,
    pub(crate) active_tool: Tool,
    pub(crate) active_stamp: StampPreset,
    pub(crate) inspector_mode: InspectorMode,
    pub(crate) zoom: f32,
    pub(crate) pan: Vec2,
    pub(crate) show_pages: bool,
    pub(crate) show_inspector: bool,
    pub(crate) show_markups_list: bool,
    pub(crate) show_tool_chest: bool,
    pub(crate) show_quantities: bool,
    pub(crate) show_minimap: bool,
    pub(crate) focus_mode: bool,
    pub(crate) status_message: Option<(String, StatusKind)>,
    pub(crate) status_timestamp: Option<Instant>,
    pub(crate) last_autosave_check: Instant,
    pub(crate) calibration_dialog: Option<CalibrationDialog>,
    pub(crate) takeoff_dialog: Option<TakeoffDialogState>,
    pub(crate) report_export_dialog: Option<ReportExportUi>,
    pub(crate) toolbar_customize_open: bool,
    pub(crate) profile_manager_open: bool,
    pub(crate) save_profile_dialog: Option<crate::ui::save_profile_dialog::SaveProfileDialogState>,
    pub(crate) keyboard_shortcuts_open: bool,
    pub(crate) preferences_open: bool,
    pub(crate) about_open: bool,
    pub(crate) crash_report_dialog: Option<crate::crash_report::CrashReport>,
    pub(crate) update_available: Option<crate::update_check::UpdateInfo>,
}

impl Default for UiState {
    fn default() -> Self {
        Self {
            selected: HashSet::new(),
            active_tool: Tool::Select,
            active_stamp: StampPreset::default(),
            inspector_mode: InspectorMode::Selection,
            zoom: 1.0,
            pan: Vec2::ZERO,
            show_pages: true,
            show_inspector: true,
            show_markups_list: false,
            show_tool_chest: true,
            show_quantities: false,
            show_minimap: false,
            focus_mode: false,
            status_message: None,
            status_timestamp: None,
            last_autosave_check: Instant::now(),
            calibration_dialog: None,
            takeoff_dialog: None,
            report_export_dialog: None,
            toolbar_customize_open: false,
            profile_manager_open: false,
            save_profile_dialog: None,
            keyboard_shortcuts_open: false,
            preferences_open: false,
            about_open: false,
            crash_report_dialog: None,
            update_available: None,
        }
    }
}

/// Main application state.
pub struct RubricApp {
    /// Current project (document + UI state).
    project: Option<Project>,
    /// Project file path (for save/autosave).
    project_path: Option<PathBuf>,
    /// Application preferences (persisted).
    prefs: AppPrefs,
    /// Recent files list (persisted).
    recent: Vec<PathBuf>,
    /// UI-only state.
    ui_state: UiState,
    /// Undo/redo history.
    history: History,
    /// Cached page bitmaps for rendering.
    page_bitmaps: Vec<Option<Bitmap>>,
    /// Cached thumbnail bitmaps.
    thumb_bitmaps: Vec<Option<Bitmap>>,
    /// Style preset library (persisted).
    style_presets: StylePresetLibrary,
    /// Whether a file operation is in progress.
    file_operation: Option<FileOperation>,
}

#[derive(Debug, Clone, PartialEq)]
enum FileOperation {
    New,
    Open,
    Save,
    SaveAs,
    ExportPdf,
    Print,
}

impl RubricApp {
    /// Create a new app instance, optionally with a parked crash report.
    pub fn new(parked_crash: Option<crate::crash_report::CrashReport>) -> Self {
        let prefs = load_prefs().unwrap_or_default();
        let recent = load_recent().unwrap_or_default();
        let style_presets = crate::data::profile_store::ProfileStore::load_style_presets()
            .unwrap_or_else(StylePresetLibrary::default);

        let mut app = Self {
            project: None,
            project_path: None,
            prefs,
            recent,
            ui_state: UiState::default(),
            history: History::new(),
            page_bitmaps: Vec::new(),
            thumb_bitmaps: Vec::new(),
            style_presets,
            file_operation: None,
        };

        if let Some(crash) = parked_crash {
            app.ui_state.crash_report_dialog = Some(crash);
        }

        // Restore UI state from prefs
        app.ui_state.show_pages = app.prefs.show_pages;
        app.ui_state.show_inspector = app.prefs.show_inspector;
        app.ui_state.show_markups_list = app.prefs.show_markups_list;
        app.ui_state.show_tool_chest = app.prefs.show_tool_chest;
        app.ui_state.show_quantities = app.prefs.show_quantities;
        app.ui_state.show_minimap = app.prefs.show_minimap;
        app.ui_state.focus_mode = app.prefs.focus_mode;

        app
    }

    /// Get a mutable reference to the current project.
    fn project_mut(&mut self) -> Option<&mut Project> {
        self.project.as_mut()
    }

    /// Get a reference to the current project.
    fn project(&self) -> Option<&Project> {
        self.project.as_ref()
    }

    /// Get the current document.
    fn document(&self) -> Option<&Document> {
        self.project.as_ref().map(|p| &p.document)
    }

    /// Get a mutable reference to the current document.
    fn document_mut(&mut self) -> Option<&mut Document> {
        self.project.as_mut().map(|p| &mut p.document)
    }

    /// Push an action to history.
    fn push_history(&mut self, action: EditorAction) {
        if let Some(project) = &mut self.project {
            self.history.push(project.clone(), action);
        }
    }

    /// Handle auto-save.
    fn check_autosave(&mut self) {
        if autosave_due(&self.prefs, &self.ui_state.last_autosave_check) {
            self.ui_state.last_autosave_check = Instant::now();
            if let (Some(path), Some(project)) = (&self.project_path, &self.project) {
                if crate::data::store::is_dirty(project) {
                    if let Err(e) = save_project(path, project) {
                        self.set_status(
                            format!("Auto-save failed: {}", e),
                            StatusKind::Error,
                        );
                    } else {
                        self.set_status("Auto-saved".into(), StatusKind::Success);
                    }
                }
            }
        }
    }

    /// Set a status message with severity.
    fn set_status(&mut self, message: String, kind: StatusKind) {
        self.ui_state.status_message = Some((message, kind));
        self.ui_state.status_timestamp = Some(Instant::now());
    }

    /// Execute an editor action.
    fn execute_action(&mut self, action: EditorAction) {
        if let Some(project) = &mut self.project {
            let result = project.execute(action);
            match result {
                Ok(new_actions) => {
                    for a in new_actions {
                        self.push_history(a);
                    }
                }
                Err(e) => {
                    self.set_status(
                        format!("Action failed: {}", e),
                        StatusKind::Error,
                    );
                }
            }
        }
    }

    /// Create a new empty project.
    fn new_project(&mut self) {
        let mut project = Project::new();
        project.document.pages.push(crate::domain::Page::default());
        self.project = Some(project);
        self.project_path = None;
        self.history = History::new();
        self.page_bitmaps.clear();
        self.thumb_bitmaps.clear();
        self.set_status("New project created".into(), StatusKind::Success);
    }

    /// Open a project file.
    async fn open_project(&mut self, path: PathBuf) {
        match load_project(&path) {
            Ok(project) => {
                self.project = Some(project);
                self.project_path = Some(path.clone());
                self.history = History::new();
                self.page_bitmaps.clear();
                self.thumb_bitmaps.clear();
                self.add_recent(path);
                self.set_status("Project opened".into(), StatusKind::Success);
            }
            Err(e) => {
                self.set_status(
                    format!("Failed to open project: {}", e),
                    StatusKind::Error,
                );
            }
        }
    }

    /// Save the current project.
    fn save_project(&mut self) {
        if let Some(path) = &self.project_path {
            if let Some(project) = &self.project {
                match save_project(path, project) {
                    Ok(()) => {
                        self.set_status("Project saved".into(), StatusKind::Success);
                        crate::data::store::mark_clean(project);
                    }
                    Err(e) => {
                        self.set_status(
                            format!("Save failed: {}", e),
                            StatusKind::Error,
                        );
                    }
                }
            }
        } else {
            self.file_operation = Some(FileOperation::SaveAs);
        }
    }

    /// Add a file to the recent list.
    fn add_recent(&mut self, path: PathBuf) {
        self.recent.retain(|p| p != &path);
        self.recent.insert(0, path);
        self.recent.truncate(10);
        let _ = save_recent(&self.recent);
    }
}

impl App for RubricApp {
    fn ui(&mut self, ui: &mut Ui<'_>) {
        // Check auto-save
        self.check_autosave();

        // Top-level layout: menu bar + main content
        ui.column().gap(0).children(|ui| {
            // Menu bar
            self.ui_menu_bar(ui);

            // Main content area
            ui.row().w_fill().h_fill().gap(0).children(|ui| {
                // Left panel (tool chest / pages / markups list)
                if self.ui_state.show_tool_chest || self.ui_state.show_pages || self.ui_state.show_markups_list {
                    self.ui_left_panel(ui);
                }

                // Center: canvas
                self.ui_canvas(ui);

                // Right panel (inspector / quantities)
                if self.ui_state.show_inspector || self.ui_state.show_quantities {
                    self.ui_right_panel(ui);
                }
            });

            // Bottom panel (status, quantities tab)
            if self.ui_state.show_quantities {
                self.ui_bottom_panel(ui);
            }
        });

        // Dialogs (rendered on top)
        self.ui_dialogs(ui);
    }
}

impl RubricApp {
    // Menu bar
    fn ui_menu_bar(&mut self, ui: &mut Ui<'_>) {
        ui.menubar(|ui| {
            // File menu
            ui.menu("File", |ui| {
                if ui.button("New").shortcut(Modifiers::CTRL, Key::N).clicked() {
                    self.new_project();
                }
                if ui.button("Open…").shortcut(Modifiers::CTRL, Key::O).clicked() {
                    self.file_operation = Some(FileOperation::Open);
                }
                if ui.button("Save").shortcut(Modifiers::CTRL, Key::S).clicked() {
                    self.save_project();
                }
                if ui.button("Save As…").shortcut(Modifiers::CTRL | Modifiers::SHIFT, Key::S).clicked() {
                    self.file_operation = Some(FileOperation::SaveAs);
                }
                ui.separator();
                if ui.button("Export PDF…").shortcut(Modifiers::CTRL, Key::E).clicked() {
                    self.file_operation = Some(FileOperation::ExportPdf);
                }
                if ui.button("Print…").shortcut(Modifiers::CTRL, Key::P).clicked() {
                    self.file_operation = Some(FileOperation::Print);
                }
                ui.separator();
                if ui.button("Quit").shortcut(Modifiers::CTRL, Key::Q).clicked() {
                    ui.close_window();
                }
            });

            // Edit menu
            ui.menu("Edit", |ui| {
                if ui.button("Undo").shortcut(Modifiers::CTRL, Key::Z).clicked() {
                    if let Some(project) = &mut self.project {
                        if let Some(prev) = self.history.undo(project) {
                            *project = prev;
                        }
                    }
                }
                if ui.button("Redo").shortcut(Modifiers::CTRL | Modifiers::SHIFT, Key::Z).clicked() {
                    if let Some(project) = &mut self.project {
                        if let Some(next) = self.history.redo(project) {
                            *project = next;
                        }
                    }
                }
                ui.separator();
                if ui.button("Copy Style").shortcut(Modifiers::CTRL | Modifiers::SHIFT, Key::C).clicked() {
                    // TODO: implement
                }
                if ui.button("Paste Style").shortcut(Modifiers::CTRL | Modifiers::SHIFT, Key::V).clicked() {
                    // TODO: implement
                }
            });

            // View menu
            ui.menu("View", |ui| {
                if ui.switch(&mut self.ui_state.show_pages, "Pages").changed() {
                    self.prefs.show_pages = self.ui_state.show_pages;
                    let _ = save_prefs(&self.prefs);
                }
                if ui.switch(&mut self.ui_state.show_inspector, "Inspector").changed() {
                    self.prefs.show_inspector = self.ui_state.show_inspector;
                    let _ = save_prefs(&self.prefs);
                }
                if ui.switch(&mut self.ui_state.show_markups_list, "Markups List").changed() {
                    self.prefs.show_markups_list = self.ui_state.show_markups_list;
                    let _ = save_prefs(&self.prefs);
                }
                if ui.switch(&mut self.ui_state.show_tool_chest, "Tool Chest").changed() {
                    self.prefs.show_tool_chest = self.ui_state.show_tool_chest;
                    let _ = save_prefs(&self.prefs);
                }
                if ui.switch(&mut self.ui_state.show_quantities, "Quantities").changed() {
                    self.prefs.show_quantities = self.ui_state.show_quantities;
                    let _ = save_prefs(&self.prefs);
                }
                if ui.switch(&mut self.ui_state.show_minimap, "Minimap").changed() {
                    self.prefs.show_minimap = self.ui_state.show_minimap;
                    let _ = save_prefs(&self.prefs);
                }
                if ui.switch(&mut self.ui_state.focus_mode, "Focus Mode").changed() {
                    self.prefs.focus_mode = self.ui_state.focus_mode;
                    let _ = save_prefs(&self.prefs);
                }
                ui.separator();
                if ui.button("Zoom In").shortcut(Modifiers::CTRL, Key::Equal).clicked() {
                    self.ui_state.zoom = (self.ui_state.zoom * 1.2).min(10.0);
                }
                if ui.button("Zoom Out").shortcut(Modifiers::CTRL, Key::Minus).clicked() {
                    self.ui_state.zoom = (self.ui_state.zoom / 1.2).max(0.1);
                }
                if ui.button("Actual Size").shortcut(Modifiers::CTRL, Key::Key0).clicked() {
                    self.ui_state.zoom = 1.0;
                }
                if ui.button("Fit Page").shortcut(Modifiers::CTRL | Modifiers::SHIFT, Key::Key0).clicked() {
                    // TODO: implement fit to page
                }
            });

            // Tools menu
            ui.menu("Tools", |ui| {
                if ui.button("Customize Toolbar…").shortcut(Modifiers::CTRL | Modifiers::SHIFT, Key::T).clicked() {
                    self.ui_state.toolbar_customize_open = true;
                }
                if ui.button("Profiles…").clicked() {
                    self.ui_state.profile_manager_open = true;
                }
                if ui.button("Keyboard Shortcuts…").clicked() {
                    self.ui_state.keyboard_shortcuts_open = true;
                }
                ui.separator();
                if ui.button("Preferences…").shortcut(Modifiers::CTRL, Key::Comma).clicked() {
                    self.ui_state.preferences_open = true;
                }
            });

            // Help menu
            ui.menu("Help", |ui| {
                if ui.button("User Guide").clicked() {
                    // TODO: open user guide
                }
                ui.separator();
                if ui.button("Report a Bug…").clicked() {
                    // TODO: open crash report dialog
                }
                if ui.button("Check for Updates…").clicked() {
                    // TODO: trigger update check
                }
                ui.separator();
                if ui.button("About Rubric").clicked() {
                    self.ui_state.about_open = true;
                }
            });
        });
    }

    // Left panel (tool chest, pages sidebar, markups list)
    fn ui_left_panel(&mut self, ui: &mut Ui<'_>) {
        let panel_width = 210.0;
        ui.column().w(panel_width).h_fill().gap(0).children(|ui| {
            // Tab bar for left panel
            ui.row().h(32).gap(0).children(|ui| {
                let tabs = [
                    ("Tool Chest", self.ui_state.show_tool_chest),
                    ("Pages", self.ui_state.show_pages),
                    ("Markups", self.ui_state.show_markups_list),
                ];
                for (label, active) in tabs {
                    let btn = ui.button(label).w_fill();
                    if active {
                        btn.selected(true);
                    }
                    if btn.clicked() {
                        self.ui_state.show_tool_chest = label == "Tool Chest";
                        self.ui_state.show_pages = label == "Pages";
                        self.ui_state.show_markups_list = label == "Markups";
                        self.prefs.show_tool_chest = self.ui_state.show_tool_chest;
                        self.prefs.show_pages = self.ui_state.show_pages;
                        self.prefs.show_markups_list = self.ui_state.show_markups_list;
                        let _ = save_prefs(&self.prefs);
                    }
                }
            });

            ui.separator();

            // Panel content
            if self.ui_state.show_tool_chest {
                self.ui_tool_chest(ui);
            } else if self.ui_state.show_pages {
                self.ui_pages_sidebar(ui);
            } else if self.ui_state.show_markups_list {
                self.ui_markups_list(ui);
            }
        });
    }

    // Tool chest panel
    fn ui_tool_chest(&mut self, ui: &mut Ui<'_>) {
        ui.column().p(8).gap(8).children(|ui| {
            ui.heading("Tool Chest");
            ui.text("Style presets").muted();
            if let Some(project) = self.project.as_mut() {
                crate::ui::tool_chest::draw_tool_chest(ui, &mut self.style_presets, project, &mut self.ui_state);
            }
        });
    }

    // Pages sidebar
    fn ui_pages_sidebar(&mut self, ui: &mut Ui<'_>) {
        ui.column().p(8).gap(8).children(|ui| {
            ui.heading("Pages");
            if let Some(project) = &self.project {
                for (i, _) in project.document.pages.iter().enumerate() {
                    let label = format!("Page {}", i + 1);
                    let btn = ui.button(label).w_fill();
                    if Some(i) == project.view.current_page {
                        btn.selected(true);
                    }
                    if btn.clicked() {
                        if let Some(project) = &mut self.project {
                            project.view.current_page = Some(i);
                        }
                    }
                }
            }
        });
    }

    // Markups list panel
    fn ui_markups_list(&mut self, ui: &mut Ui<'_>) {
        ui.column().p(8).gap(8).children(|ui| {
            ui.heading("Markups List");
            if let Some(project) = self.project.as_mut() {
                let _ = crate::ui::markups_list::draw_markups_list(ui, project, &mut self.ui_state);
            }
        });
    }

    // Center canvas
    fn ui_canvas(&mut self, ui: &mut Ui<'_>) {
        ui.column().w_fill().h_fill().p(0).children(|ui| {
            // Toolbar
            self.ui_toolbar(ui);

            // Canvas area
            let canvas_w = ui.remaining_width();
            let canvas_h = ui.remaining_height();
            ui.canvas(canvas_w, canvas_h)
                .bg(canvas_background())
                .paint(|painter| {
                    self.paint_canvas(painter);
                });
        });
    }

    // Top toolbar
    fn ui_toolbar(&mut self, ui: &mut Ui<'_>) {
        ui.row().h(40).p(8).gap(8).children(|ui| {
            // Tool selector
            let tools = [
                ("Select", Tool::Select),
                ("Pan", Tool::Pan),
                ("Zoom", Tool::Zoom),
                ("Line", Tool::Line),
                ("Arrow", Tool::Arrow),
                ("Rectangle", Tool::Rectangle),
                ("Ellipse", Tool::Ellipse),
                ("Polygon", Tool::Polygon),
                ("Cloud", Tool::Cloud),
                ("Text", Tool::Text),
                ("Callout", Tool::Callout),
                ("Stamp", Tool::Stamp),
                ("Measure", Tool::Measure),
                ("Area", Tool::Area),
                ("Perimeter", Tool::Perimeter),
                ("Calibrate", Tool::Calibrate),
            ];

            for (label, tool) in tools {
                let btn = ui.button(label);
                if self.ui_state.active_tool == tool {
                    btn.selected(true).primary();
                }
                if btn.clicked() {
                    self.ui_state.active_tool = tool;
                }
            }

            ui.separator();

            // Page navigation
            if let Some(project) = &self.project {
                let page_count = project.document.pages.len();
                if page_count > 0 {
                    let current = project.view.current_page.unwrap_or(0) + 1;
                    ui.text(format!("{} / {}", current, page_count));

                    if ui.button("◀").clicked() {
                        if let Some(project) = &mut self.project {
                            if let Some(p) = project.view.current_page {
                                if p > 0 {
                                    project.view.current_page = Some(p - 1);
                                }
                            }
                        }
                    }
                    if ui.button("▶").clicked() {
                        if let Some(project) = &mut self.project {
                            if let Some(p) = project.view.current_page {
                                if p + 1 < project.document.pages.len() {
                                    project.view.current_page = Some(p + 1);
                                }
                            }
                        }
                    }
                }
            }

            ui.spacer();

            // Zoom display
            ui.text(format!("{:.0}%", self.ui_state.zoom * 100.0));
        });
    }

    // Right panel (inspector, quantities)
    fn ui_right_panel(&mut self, ui: &mut Ui<'_>) {
        let panel_width = 280.0;
        ui.column().w(panel_width).h_fill().gap(0).children(|ui| {
            // Tab bar for right panel
            ui.row().h(32).gap(0).children(|ui| {
                let tabs = [
                    ("Inspector", self.ui_state.show_inspector),
                    ("Quantities", self.ui_state.show_quantities),
                ];
                for (label, active) in tabs {
                    let btn = ui.button(label).w_fill();
                    if active {
                        btn.selected(true);
                    }
                    if btn.clicked() {
                        self.ui_state.show_inspector = label == "Inspector";
                        self.ui_state.show_quantities = label == "Quantities";
                        self.prefs.show_inspector = self.ui_state.show_inspector;
                        self.prefs.show_quantities = self.ui_state.show_quantities;
                        let _ = save_prefs(&self.prefs);
                    }
                }
            });

            ui.separator();

            if self.ui_state.show_inspector {
                self.ui_inspector(ui);
            } else if self.ui_state.show_quantities {
                self.ui_quantities(ui);
            }
        });
    }

    // Inspector panel
    fn ui_inspector(&mut self, ui: &mut Ui<'_>) {
        ui.column().p(12).gap(12).children(|ui| {
            ui.heading("Inspector");
            if let Some(project) = self.project.as_mut() {
                let _ = crate::ui::inspector::draw_inspector(ui, project, &mut self.ui_state, &mut self.comment_text);
            }
        });
    }

    // Quantities panel
    fn ui_quantities(&mut self, ui: &mut Ui<'_>) {
        ui.column().p(12).gap(12).children(|ui| {
            ui.heading("Quantities");
            if let Some(project) = self.project.as_ref() {
                let _ = crate::ui::quantities_panel::draw_quantities_content(ui, project, &mut self.ui_state);
            }
        });
    }

    // Bottom panel
    fn ui_bottom_panel(&mut self, ui: &mut Ui<'_>) {
        ui.row().h(120).p(8).gap(8).children(|ui| {
            ui.column().w_fill().gap(4).children(|ui| {
                ui.heading("Quantities Summary");
                ui.text("Measurements will appear here").muted();
            });
        });
    }

    // Dialogs
    fn ui_dialogs(&mut self, ui: &mut Ui<'_>) {
        // Toolbar customize dialog
        if self.ui_state.toolbar_customize_open {
            ui.dialog("Customize Toolbar", |ui| {
                ui.column().p(24).gap(16).children(|ui| {
                    ui.text("Toolbar customization UI not yet implemented").muted();
                    ui.row().gap(8).children(|ui| {
                        if ui.button("Close").primary().clicked() {
                            self.ui_state.toolbar_customize_open = false;
                        }
                    });
                });
            });
        }

        // Profile manager dialog
        if self.ui_state.profile_manager_open {
            ui.dialog("Profiles", |ui| {
                ui.column().p(24).gap(16).children(|ui| {
                    ui.text("Profile manager UI not yet implemented").muted();
                    ui.row().gap(8).children(|ui| {
                        if ui.button("Close").primary().clicked() {
                            self.ui_state.profile_manager_open = false;
                        }
                    });
                });
            });
        }

        // Keyboard shortcuts dialog
        if self.ui_state.keyboard_shortcuts_open {
            ui.dialog("Keyboard Shortcuts", |ui| {
                ui.column().p(24).gap(16).children(|ui| {
                    ui.text("Keyboard shortcuts UI not yet implemented").muted();
                    ui.row().gap(8).children(|ui| {
                        if ui.button("Close").primary().clicked() {
                            self.ui_state.keyboard_shortcuts_open = false;
                        }
                    });
                });
            });
        }

        // Preferences dialog
        if self.ui_state.preferences_open {
            ui.dialog("Preferences", |ui| {
                ui.column().p(24).gap(16).children(|ui| {
                    ui.text("Preferences UI not yet implemented").muted();
                    ui.row().gap(8).children(|ui| {
                        if ui.button("Close").primary().clicked() {
                            self.ui_state.preferences_open = false;
                        }
                    });
                });
            });
        }

        // About dialog
        if self.ui_state.about_open {
            ui.dialog("About Rubric", |ui| {
                ui.column().p(24).gap(16).children(|ui| {
                    ui.heading("Rubric");
                    ui.text("Version 0.7.0").muted();
                    ui.text("Free, cross-platform PDF markup, review & measurement.").muted();
                    ui.separator();
                    ui.text("MIT License").muted();
                    ui.text("https://github.com/Perchemop/rubric-desktop").muted();
                    ui.row().gap(8).children(|ui| {
                        if ui.button("Close").primary().clicked() {
                            self.ui_state.about_open = false;
                        }
                    });
                });
            });
        }

        // Crash report dialog
        if let Some(crash) = self.ui_state.crash_report_dialog.take() {
            ui.dialog("Rubric Crashed", |ui| {
                ui.column().p(24).gap(16).children(|ui| {
                    ui.heading("The application crashed on the last run");
                    ui.text(crash.message).muted();
                    ui.separator();
                    ui.text("Would you like to report this bug?").muted();
                    ui.row().gap(8).children(|ui| {
                        if ui.button("Report Bug").primary().clicked() {
                            // TODO: open GitHub issue
                        }
                        if ui.button("Cancel").clicked() {
                            // Dismiss
                        }
                    });
                });
            });
        }
    }

    // Canvas painting
    fn paint_canvas(&mut self, painter: &mut Painter<'_>) {
        let size = painter.size();
        let (w, h) = (size.0, size.1);

        // Background
        painter.rect(
            Rect::new(0.0, 0.0, w, h),
            canvas_background(),
        );

        // Draw page if available
        if let Some(project) = &self.project {
            if let Some(page_idx) = project.view.current_page {
                if page_idx < self.page_bitmaps.len() {
                    if let Some(bitmap) = &self.page_bitmaps[page_idx] {
                        // Draw page bitmap centered
                        let bw = bitmap.width() as f32;
                        let bh = bitmap.height() as f32;
                        let scale = self.ui_state.zoom;
                        let dw = bw * scale;
                        let dh = bh * scale;
                        let x = (w - dw) / 2.0 + self.ui_state.pan.x;
                        let y = (h - dh) / 2.0 + self.ui_state.pan.y;
                        painter.bitmap(bitmap, Rect::new(x, y, dw, dh));
                    }
                }
            }
        }

        // Draw markups (placeholder)
        if let Some(project) = &self.project {
            if let Some(page_idx) = project.view.current_page {
                if let Some(page) = project.document.pages.get(page_idx) {
                    for markup in &page.markups {
                        self.paint_markup(painter, markup, page_idx);
                    }
                }
            }
        }
    }

    fn paint_markup(&mut self, painter: &mut Painter<'_>, markup: &Markup, _page_idx: usize) {
        use crate::domain::geom::{Point, Rect as DomainRect};
        use crate::domain::style::Color;

        let scale = self.ui_state.zoom;
        let pan = self.ui_state.pan;

        let color = cpui::Color::from_rgba(markup.style.stroke_color.r, markup.style.stroke_color.g, markup.style.stroke_color.b, markup.style.stroke_color.a);
        let fill = cpui::Color::from_rgba(markup.style.fill_color.r, markup.style.fill_color.g, markup.style.fill_color.b, markup.style.fill_color.a);
        let stroke_width = (markup.style.stroke_width * scale).max(1.0);

        match markup.kind {
            MarkupKind::Line => {
                if let (Some(p1), Some(p2)) = (markup.geometry.points.first(), markup.geometry.points.get(1)) {
                    let x1 = p1.x * scale + pan.x;
                    let y1 = p1.y * scale + pan.y;
                    let x2 = p2.x * scale + pan.x;
                    let y2 = p2.y * scale + pan.y;
                    painter.line(Point::new(x1, y1), Point::new(x2, y2), stroke_width, color);
                }
            }
            MarkupKind::Rectangle => {
                if let Some(bounds) = markup.geometry.bounds {
                    let x = bounds.min.x * scale + pan.x;
                    let y = bounds.min.y * scale + pan.y;
                    let w = (bounds.max.x - bounds.min.x) * scale;
                    let h = (bounds.max.y - bounds.min.y) * scale;
                    painter.rect(Rect::new(x, y, w, h), fill);
                    painter.rect_stroke(Rect::new(x, y, w, h), stroke_width, color);
                }
            }
            MarkupKind::Ellipse => {
                if let Some(bounds) = markup.geometry.bounds {
                    let x = bounds.min.x * scale + pan.x;
                    let y = bounds.min.y * scale + pan.y;
                    let w = (bounds.max.x - bounds.min.x) * scale;
                    let h = (bounds.max.y - bounds.min.y) * scale;
                    painter.ellipse(Rect::new(x, y, w, h), fill);
                    painter.ellipse_stroke(Rect::new(x, y, w, h), stroke_width, color);
                }
            }
            MarkupKind::Text | MarkupKind::Callout => {
                if let Some(pos) = markup.geometry.points.first() {
                    let x = pos.x * scale + pan.x;
                    let y = pos.y * scale + pan.y;
                    painter.text(&markup.text, Point::new(x, y), color);
                }
            }
            _ => {
                // Other markup types: draw bounds as rectangle
                if let Some(bounds) = markup.geometry.bounds {
                    let x = bounds.min.x * scale + pan.x;
                    let y = bounds.min.y * scale + pan.y;
                    let w = (bounds.max.x - bounds.min.x) * scale;
                    let h = (bounds.max.y - bounds.min.y) * scale;
                    painter.rect_stroke(Rect::new(x, y, w, h), stroke_width, color);
                }
            }
        }
    }
}

/// Canvas background color
pub fn canvas_background() -> cpui::Color {
    cpui::Color::from_rgb(0x80, 0x80, 0x80) // Medium gray
}
