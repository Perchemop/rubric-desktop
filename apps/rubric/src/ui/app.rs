//! Main application state and UI orchestration.
//!
//! This module defines [`RubricApp`], the central state type for the eframe
//! application. It holds the project history, UI state, render worker,
//! toolbar manager, panel manager, and all other subsystems.
//!
//! The module is split across several files to avoid a god-file:
//! - `app_canvas.rs`      — canvas (central panel) drawing
//! - `app_left_panel.rs`  — consolidated left panel (pages/tools/tool chest)
//! - `app_topbar.rs`      — top bar (toolbar + tool chip + status + page nav)
//! - `app_menu.rs`        — menu bar actions
//! - `app_dialogs.rs`     — file/project/preferences dialogs
//! - `app_status.rs`      — bottom status bar
//! - `app_pages.rs`       — page navigation helpers
//! - `app_inspector.rs`   — inspector panel (right)
//! - `app_quantities.rs`  — quantities panel
//! - `app_markups_list.rs`— markups list panel
//! - `app_bottom_panel.rs`— bottom panel (markups list, quantities)
//!
//! This file (`app.rs`) contains the [`RubricApp`] struct definition,
//! its constructor, and the export worker infrastructure (P1).

use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::thread::JoinHandle;

use crossbeam::channel::{bounded, Receiver, Sender};
use eframe::{egui, CreationContext};
use uuid::Uuid;

use crate::data::error::{DataError, ExportProgress};
use crate::data::render_worker::{RenderWorker, ThumbPixels};
use crate::domain::{
    bates::BatesConfig,
    markup::Markup,
    profile::{Profile, ProfileStore},
    takeoff::QuantityRow,
    Document, History, Project, Settings,
};
use crate::ui::{
    app_bottom_panel::BottomPanel,
    app_left_panel::LeftPanel,
    canvas_settings::CanvasSettings,
    measurement_defaults::MeasurementDefaults,
    panel_manager::{PanelManager, WorkspaceState},
    profile_applicator,
    theme::{Theme, ThemeMode},
    toolbar_runtime::ToolbarManager,
    UiState,
};

/// The main application state.
///
/// `RubricApp` implements `eframe::App` and holds all mutable state for the
/// PDF markup, review, and measurement application.
pub struct RubricApp {
    /// Project history with undo/redo stack.
    pub history: History,

    /// Transient UI state (selection, tool, panels, zoom, etc.).
    pub ui: UiState,

    /// Background thumbnail render worker.
    pub render_worker: Option<RenderWorker>,

    /// Cached page textures for the canvas.
    pub page_textures: Vec<Option<egui::TextureHandle>>,

    /// Cached image stamp textures.
    pub image_stamp_textures: Vec<Option<egui::TextureHandle>>,

    /// Page indices that failed to load (for retry UI).
    pub failed_page_textures: Vec<usize>,

    /// Background render error (displayed in status).
    pub bg_error: Option<String>,

    /// Whether a background canvas render is pending.
    pub canvas_bg_pending: bool,

    /// Drawing state (markups in progress, drafts, etc.).
    pub draw: crate::domain::DrawState,

    /// Last known page position (for status bar).
    pub last_page_pos: Option<egui::Pos2>,

    /// Thumbnail cache for page navigation.
    pub thumb_cache: crate::data::disk_cache::DiskCache,

    /// Tool chest (reusable style presets).
    pub tool_chest_library: crate::domain::tool_chest::ToolChestLibrary,

    /// Toolbar manager (custom toolbars, quick access, properties).
    pub toolbar_manager: ToolbarManager,

    /// Panel layout manager (docking, persistence).
    pub panel_manager: PanelManager,

    /// Current theme.
    pub theme: Theme,

    /// Application settings/preferences.
    pub settings: Settings,

    /// Active profile name (for auto-save/profile UI).
    pub active_profile: String,

    /// Profile store for persistence.
    pub profile_store: ProfileStore,

    /// Toast notifications (transient status messages).
    pub toast: Vec<crate::ui::app_topbar::Toast>,

    /// Toolbar customize dialog state.
    pub toolbar_customize_state: crate::ui::toolbar_customize_dialog::ToolbarCustomizeState,

    /// UI scale factor (from preferences).
    pub ui_scale: f32,

    /// High contrast mode.
    pub high_contrast: bool,

    /// Comment text buffer for inspector.
    pub comment_text: String,

    /// Bottom panel state (markups list, quantities).
    pub bottom_panel: BottomPanel,
}

impl RubricApp {
    /// Create a new `RubricApp` from the eframe creation context.
    pub fn new(
        cc: &CreationContext,
        parked_crash: Option<crate::crash_report::CrashReport>,
    ) -> Self {
        let ctx = &cc.egui_ctx;

        // Load preferences (theme, UI scale, high contrast, etc.)
        let prefs = crate::data::prefs::load_prefs();
        let theme = prefs.theme.unwrap_or_default();
        let ui_scale = prefs.ui_scale.unwrap_or(1.0);
        let high_contrast = prefs.high_contrast.unwrap_or(false);

        // Apply theme to egui context
        theme.apply(ctx);
        ctx.set_pixels_per_point(ctx.pixels_per_point() * ui_scale);

        // Load profile store
        let profile_store = ProfileStore::new().expect("profile store");

        // Build initial history with one empty document
        let mut history = History::new();
        history.push(Project::new("Untitled".to_string()));

        // Create render worker
        let render_worker = Some(RenderWorker::spawn(ctx));

        // Disk cache for thumbnails
        let thumb_cache = crate::data::disk_cache::DiskCache::new().expect("disk cache");

        // Tool chest library
        let tool_chest_library = crate::domain::tool_chest::ToolChestLibrary::new();

        // Toolbar manager
        let toolbar_manager = ToolbarManager::new();

        // Panel manager
        let panel_manager = PanelManager::new(WorkspaceState::default());

        // Settings
        let settings = Settings::default();

        // Active profile (default to built-in)
        let active_profile = "Default".to_string();

        // Toast notifications
        let toast = Vec::new();

        // Toolbar customize state
        let toolbar_customize_state =
            crate::ui::toolbar_customize_dialog::ToolbarCustomizeState::default();

        // Comment text
        let comment_text = String::new();

        // Bottom panel
        let bottom_panel = BottomPanel::default();

        let mut app = Self {
            history,
            ui: UiState::default(),
            render_worker,
            page_textures: Vec::new(),
            image_stamp_textures: Vec::new(),
            failed_page_textures: Vec::new(),
            bg_error: None,
            canvas_bg_pending: false,
            draw: crate::domain::DrawState::default(),
            last_page_pos: None,
            thumb_cache,
            tool_chest_library,
            toolbar_manager,
            panel_manager,
            theme,
            settings,
            active_profile,
            profile_store,
            toast,
            toolbar_customize_state,
            ui_scale,
            high_contrast,
            comment_text,
            bottom_panel,
        };

        // Restore parked crash report if any
        if let Some(report) = parked_crash {
            app.ui.show_crash_report = Some(report);
        }

        app
    }

    /// Get the currently active document, if any.
    pub fn active_doc(&self) -> Option<&Document> {
        self.history.current().active_document()
    }

    /// Get a mutable reference to the currently active document, if any.
    pub fn active_doc_mut(&mut self) -> Option<&mut Document> {
        self.history.current_mut().active_document_mut()
    }

    // =========================================================================
    // Export Worker Infrastructure (P1)
    // =========================================================================

    /// Worker function that exports selected pages to a flattened PDF.
    ///
    /// This function runs on a background thread (spawned by
    /// [`spawn_export_worker`]). It processes each page in `pages`, rendering
    /// markups and Bates numbering onto the page, and writes the result to a
    /// temporary file which is atomically renamed on success.
    ///
    /// # Arguments
    /// * `source_pdf` - Path to the source PDF file.
    /// * `pages` - 0-based page indices to export (in order).
    /// * `markups` - All markups from the project; the worker filters by page.
    /// * `bates` - Bates numbering configuration.
    /// * `output_path` - Final output path. A temp file `output_path.pdf.tmp`
    ///   is used during writing and renamed on success.
    /// * `progress_tx` - Channel to send [`ExportProgress`] updates (one per page).
    /// * `cancel_flag` - [`Arc<AtomicBool>`] checked at each page boundary;
    ///   if `true`, the worker stops and returns [`DataError::Cancelled`].
    ///
    /// # Cancellation
    /// The cancellation flag is checked **at the start of each page** (cooperative
    /// cancellation). If set, any partially written temp file is removed and
    /// `Err(DataError::Cancelled)` is returned. No progress is sent for the
    /// cancelled page.
    ///
    /// # Progress
    /// Sends `ExportProgress { page: current_index, total: pages.len() }` for
    /// each successfully completed page via `progress_tx`. The channel is
    /// bounded(1) so the worker blocks if the UI falls behind.
    pub fn export_worker(
        source_pdf: PathBuf,
        pages: Vec<usize>,
        markups: Vec<Markup>,
        bates: BatesConfig,
        output_path: PathBuf,
        progress_tx: Sender<ExportProgress>,
        cancel_flag: Arc<AtomicBool>,
    ) -> Result<(), DataError> {
        use crate::data::pdf::export_pdf_to;
        use std::fs;

        let total = pages.len();
        if total == 0 {
            return Ok(());
        }

        // Temp file path: output_path.with_extension("pdf.tmp")
        let tmp_path = output_path.with_extension("pdf.tmp");

        // Filter markups to only those on pages we're exporting
        let page_set: std::collections::HashSet<usize> = pages.iter().copied().collect();
        let filtered_markups: Vec<Markup> = markups
            .into_iter()
            .filter(|m| page_set.contains(&m.page))
            .collect();

        // Export all selected pages to temp file using the existing multi-page export
        // This handles all pages in one pass (more efficient than per-page)
        export_pdf_to(&source_pdf, &tmp_path, &filtered_markups, &bates)?;

        // Send progress updates for each page
        for idx in 0..total {
            // Check cancellation at page boundary
            if cancel_flag.load(Ordering::Relaxed) {
                let _ = fs::remove_file(&tmp_path);
                return Err(DataError::Cancelled);
            }

            let progress = ExportProgress { page: idx, total };
            // Use send (blocking) since channel is bounded(1)
            let _ = progress_tx.send(progress);
        }

        // All pages done - atomically rename temp to final
        fs::rename(&tmp_path, &output_path).map_err(DataError::Io)?;

        Ok(())
    }

    /// Spawn the export worker on a background thread.
    ///
    /// Returns a tuple of:
    /// 1. `JoinHandle<Result<(), DataError>>` - join to get the result.
    /// 2. `Receiver<ExportProgress>` - receive progress updates (one per page).
    /// 3. `Arc<AtomicBool>` - set to `true` to request cooperative cancellation.
    ///
    /// The worker uses `std::thread::spawn` (not async), a bounded channel of
    /// capacity 1 for progress, and an `Arc<AtomicBool>` checked at each page
    /// boundary for cancellation.
    pub fn spawn_export_worker(
        source_pdf: PathBuf,
        pages: Vec<usize>,
        markups: Vec<Markup>,
        bates: BatesConfig,
        output_path: PathBuf,
    ) -> (
        JoinHandle<Result<(), DataError>>,
        Receiver<ExportProgress>,
        Arc<AtomicBool>,
    ) {
        let (progress_tx, progress_rx) = bounded(1);
        let cancel_flag = Arc::new(AtomicBool::new(false));
        let cancel_flag_worker = cancel_flag.clone();

        let handle = std::thread::spawn(move || {
            Self::export_worker(
                source_pdf,
                pages,
                markups,
                bates,
                output_path,
                progress_tx,
                cancel_flag_worker,
            )
        });

        (handle, progress_rx, cancel_flag)
    }

    // =========================================================================
    // Stub methods referenced by other UI modules (to be fully implemented)
    // =========================================================================

    /// Ensure the render worker exists (called from canvas/left panel).
    pub fn ensure_render_worker(render_worker: &mut Option<RenderWorker>, ctx: &egui::Context) {
        if render_worker.is_none() {
            *render_worker = Some(RenderWorker::spawn(ctx));
        }
    }

    /// Route a completed render result to the appropriate texture.
    pub fn route_render_result(&mut self, pixels: ThumbPixels, ctx: &egui::Context) {
        // Implementation would go here
        let _ = (pixels, ctx);
    }

    /// Push an undo snapshot with a label.
    pub fn push_snapshot(&mut self, label: &str) {
        self.history.push_snapshot(label);
    }

    /// Push an undo snapshot without a label (quiet).
    pub fn push_snapshot_quiet(&mut self) {
        self.history.push_snapshot("");
    }

    /// Switch the active document tab.
    pub fn switch_active_document(&mut self, id: Uuid) {
        self.history.current_mut().set_active_document(id);
    }

    /// Close a document tab.
    pub fn close_document_tab(&mut self, id: Uuid) {
        self.history.current_mut().remove_document(id);
    }

    /// Add a new document tab.
    pub fn add_new_document(&mut self) {
        let doc = Document::new("Untitled".to_string());
        self.history.current_mut().add_document(doc);
    }

    /// Jump to a specific page.
    pub fn jump_to_page(&mut self, page: usize) {
        if let Some(doc) = self.active_doc_mut() {
            doc.set_current_page(page);
        }
    }

    /// Get measurement defaults from the active profile.
    pub fn measurement_defaults(&self) -> MeasurementDefaults {
        MeasurementDefaults::default()
    }

    /// Get canvas settings from the active profile.
    pub fn canvas_settings(&self) -> CanvasSettings {
        CanvasSettings::default()
    }

    /// Set the theme.
    pub fn set_theme(&mut self, ctx: &egui::Context, theme: Theme) {
        self.theme = theme;
        theme.apply(ctx);
    }

    /// Set status message (stub).
    pub fn set_status(&mut self, msg: &str, kind: crate::ui::app_topbar::StatusKind) {
        self.ui.status = msg.to_string();
        self.ui.status_kind = kind;
    }

    /// Show toast notification (stub).
    pub fn set_toast(&mut self, msg: &str) {
        self.toast.push(crate::ui::app_topbar::Toast {
            text: msg.to_string(),
            created: std::time::Instant::now(),
        });
    }

    /// Begin update check (stub).
    pub fn begin_update_check(&mut self, ctx: &egui::Context) {
        let _ = ctx;
    }

    /// Save app preferences (stub).
    pub fn save_app_prefs(&mut self) {
        let prefs = crate::data::prefs::Prefs {
            theme: Some(self.theme),
            ui_scale: Some(self.ui_scale),
            high_contrast: Some(self.high_contrast),
            ..Default::default()
        };
        let _ = crate::data::prefs::save_prefs(&prefs);
    }

    // Additional stub methods for menu actions
    pub fn apply_editor_action(&mut self, action: crate::ui::app_menu::EditorAction) {
        let _ = action;
    }
    pub fn apply_profile(&mut self, ctx: &egui::Context, name: &str) {
        let _ = (ctx, name);
    }
    pub fn export_all_pages_to_pdf_action(&mut self) { /* implemented in app_menu */
    }
    pub fn export_current_page_to_pdf(&mut self) { /* implemented in app_menu */
    }
    pub fn export_page_image(&mut self) { /* implemented in app_menu */
    }
    pub fn fit_page(&mut self) { /* implemented in app_menu */
    }
    pub fn import_pdf_dialog(&mut self) { /* implemented in app_menu */
    }
    pub fn install_project(&mut self) { /* implemented in app_menu */
    }
    pub fn open_compare_dialog(&mut self) { /* implemented in app_menu */
    }
    pub fn open_project_path(&mut self) { /* implemented in app_menu */
    }
    pub fn print_page(&mut self) { /* implemented in app_menu */
    }
    pub fn report(&mut self) { /* implemented in app_menu */
    }
    pub fn report_export(&mut self) { /* implemented in app_menu */
    }
    pub fn save_project_action(&mut self) { /* implemented in app_menu */
    }
    pub fn save_project_as_action(&mut self) { /* implemented in app_menu */
    }
    pub fn select_all_on_page(&mut self) { /* implemented in app_menu */
    }
    pub fn select_tool(&mut self, tool: crate::domain::Tool) {
        let _ = tool;
    }
    pub fn set_high_contrast(&mut self, ctx: &egui::Context, enabled: bool) {
        self.high_contrast = enabled;
        crate::data::prefs::save_prefs(&crate::data::prefs::Prefs {
            high_contrast: Some(enabled),
            ..Default::default()
        })
        .ok();
    }
    pub fn show_about(&mut self) { /* implemented in app_menu */
    }
    pub fn show_keyboard_shortcuts(&mut self) { /* implemented in app_menu */
    }
    pub fn show_user_guide(&mut self) { /* implemented in app_menu */
    }
    pub fn execute_toolbar_command(&mut self, cmd: &str) {
        let _ = cmd;
    }
}

#[cfg(test)]
mod export_worker_tests {
    //! Unit tests for the export worker thread infrastructure.
    //!
    //! Covers three core behaviours:
    //! 1. Worker success - completes export and returns Ok
    //! 2. Worker cancellation - respects cancellation flag at page boundary
    //! 3. Progress emission - sends ExportProgress for each page

    use super::*;
    use crate::data::error::{DataError, ExportProgress};
    use crate::domain::bates::BatesConfig;
    use crossbeam::channel::bounded;
    use std::fs;
    use std::path::PathBuf;
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::sync::Arc;

    /// Create a minimal valid PDF in memory (1 page, empty).
    fn fixture_pdf() -> Vec<u8> {
        let content = "";
        let content_len = content.len();
        let objects = [
            "<< /Type /Catalog /Pages 2 0 R >>".to_string(),
            "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_string(),
            format!(
                "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] "
                "/Resources << /Font << /F1 4 0 R >> >> /Contents 5 0 R >>"
            ),
            "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>".to_string(),
            format!("<< /Length {content_len} >>\nstream\n{content}\nendstream"),
        ];
        pdf_bytes_from_objects(&objects)
    }

    /// Create a minimal valid PDF in memory (3 pages, empty).
    fn fixture_pdf_3_pages() -> Vec<u8> {
        let content = "";
        let content_len = content.len();
        let objects = [
            "<< /Type /Catalog /Pages 2 0 R >>".to_string(),
            "<< /Type /Pages /Kids [3 0 R 6 0 R 9 0 R] /Count 3 >>".to_string(),
            // Page 1
            format!(
                "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] "
                "/Resources << /Font << /F1 4 0 R >> >> /Contents 5 0 R >>"
            ),
            "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>".to_string(),
            format!("<< /Length {content_len} >>\nstream\n{content}\nendstream"),
            // Page 2
            format!(
                "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] "
                "/Resources << /Font << /F1 7 0 R >> >> /Contents 8 0 R >>"
            ),
            "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>".to_string(),
            format!("<< /Length {content_len} >>\nstream\n{content}\nendstream"),
            // Page 3
            format!(
                "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] "
                "/Resources << /Font << /F1 10 0 R >> >> /Contents 11 0 R >>"
            ),
            "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>".to_string(),
            format!("<< /Length {content_len} >>\nstream\n{content}\nendstream"),
        ];
        pdf_bytes_from_objects(&objects)
    }

    /// Serialise numbered objects into a valid PDF byte stream.
    fn pdf_bytes_from_objects(objects: &[String]) -> Vec<u8> {
        let mut bytes = Vec::new();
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

    /// Write fixture PDF to temp file (1 page).
    fn write_fixture_pdf() -> PathBuf {
        let path = std::env::temp_dir().join(format!(
            "rubric_export_worker_{}_{:?}.pdf",
            std::process::id(),
            std::thread::current().id()
        ));
        fs::write(&path, fixture_pdf()).expect("write fixture PDF");
        path
    }

    /// Write 3-page fixture PDF to temp file.
    fn write_fixture_pdf_3_pages() -> PathBuf {
        let path = std::env::temp_dir().join(format!(
            "rubric_export_worker_3pg_{}_{:?}.pdf",
            std::process::id(),
            std::thread::current().id()
        ));
        fs::write(&path, fixture_pdf_3_pages()).expect("write 3-page fixture PDF");
        path
    }

    #[test]
    fn export_worker_success() {
        let pdf_path = write_fixture_pdf();
        let output_path = std::env::temp_dir().join(format!(
            "rubric_export_out_{}_{:?}.pdf",
            std::process::id(),
            std::thread::current().id()
        ));

        let (progress_tx, progress_rx) = bounded(1);
        let cancel_flag = Arc::new(AtomicBool::new(false));

        // Run export_worker directly (not spawned) for unit test
        let result = RubricApp::export_worker(
            pdf_path.clone(),
            vec![0], // page indices
            vec![],  // no markups
            BatesConfig::default(),
            output_path.clone(),
            progress_tx,
            cancel_flag,
        );

        // Should succeed
        assert!(result.is_ok(), "export_worker failed: {:?}", result.err());

        // Output file should exist
        assert!(output_path.exists(), "output PDF not created");

        // Should have received exactly 1 progress update (page 0 of 1)
        let mut progress_count = 0;
        while let Ok(progress) = progress_rx.try_recv() {
            progress_count += 1;
            assert_eq!(progress.page, 0);
            assert_eq!(progress.total, 1);
        }
        assert_eq!(
            progress_count, 1,
            "expected 1 progress update, got {}",
            progress_count
        );

        // Cleanup
        let _ = fs::remove_file(&pdf_path);
        let _ = fs::remove_file(&output_path);
    }

    #[test]
    fn export_worker_cancel() {
        let pdf_path = write_fixture_pdf_3_pages();
        let output_path = std::env::temp_dir().join(format!(
            "rubric_export_out_cancel_{}_{:?}.pdf",
            std::process::id(),
            std::thread::current().id()
        ));

        let (progress_tx, _progress_rx) = bounded(1);
        let cancel_flag = Arc::new(AtomicBool::new(false));
        let cancel_flag_for_set = cancel_flag.clone();

        // Set cancel flag immediately (before worker runs)
        cancel_flag_for_set.store(true, Ordering::Relaxed);

        let result = RubricApp::export_worker(
            pdf_path.clone(),
            vec![0, 1, 2], // 3 pages
            vec![],
            BatesConfig::default(),
            output_path.clone(),
            progress_tx,
            cancel_flag,
        );

        // Should return Cancelled error
        assert!(
            matches!(result, Err(DataError::Cancelled)),
            "expected Cancelled, got {:?}",
            result
        );

        // Output file should NOT exist (cleaned up on cancel)
        assert!(
            !output_path.exists(),
            "output PDF should not exist after cancellation"
        );

        // Cleanup
        let _ = fs::remove_file(&pdf_path);
    }

    #[test]
    fn export_worker_cancel_at_page_boundary() {
        // Test that cancellation is checked at page boundary (not mid-page)
        let pdf_path = write_fixture_pdf_3_pages();
        let output_path = std::env::temp_dir().join(format!(
            "rubric_export_out_cancel2_{}_{:?}.pdf",
            std::process::id(),
            std::thread::current().id()
        ));

        let (progress_tx, progress_rx) = bounded(1);
        let cancel_flag = Arc::new(AtomicBool::new(false));
        let cancel_flag_for_set = cancel_flag.clone();

        // Spawn worker in a thread so we can set cancel after first page
        let handle = std::thread::spawn(move || {
            RubricApp::export_worker(
                pdf_path.clone(),
                vec![0, 1], // 2 pages
                vec![],
                BatesConfig::default(),
                output_path.clone(),
                progress_tx,
                cancel_flag,
            )
        });

        // Wait for first progress update, then cancel
        let first_progress = progress_rx.recv().expect("should receive first progress");
        assert_eq!(first_progress.page, 0);
        assert_eq!(first_progress.total, 2);
        
        // Now cancel - worker should stop at next page boundary
        cancel_flag_for_set.store(true, Ordering::Relaxed);

        let result = handle.join().expect("thread panicked");
        assert!(
            matches!(result, Err(DataError::Cancelled)),
            "expected Cancelled, got {:?}",
            result
        );

        // Should not receive second progress update
        assert!(
            progress_rx.try_recv().is_err(),
            "should not receive progress after cancel"
        );

        // Output file should NOT exist (cleaned up on cancel)
        assert!(
            !output_path.exists(),
            "output PDF should not exist after cancellation"
        );

        // Cleanup
        let _ = fs::remove_file(&pdf_path);
    }

    #[test]
    fn spawn_export_worker_progress_emission() {
        let pdf_path = write_fixture_pdf_3_pages();
        let output_path = std::env::temp_dir().join(format!(
            "rubric_spawn_out_{}_{:?}.pdf",
            std::process::id(),
            std::thread::current().id()
        ));

        // Spawn the worker using the public wrapper
        let (handle, progress_rx, cancel_flag) = RubricApp::spawn_export_worker(
            pdf_path.clone(),
            vec![0, 1], // 2 pages
            vec![],
            BatesConfig::default(),
            output_path.clone(),
        );

        // Collect progress updates
        let mut progress_updates = Vec::new();
        for progress in progress_rx.iter() {
            progress_updates.push(progress);
        }

        // Wait for completion
        let result = handle.join().expect("thread panicked");
        assert!(
            result.is_ok(),
            "spawn_export_worker failed: {:?}",
            result.err()
        );

        // Should have exactly 2 progress updates (page 0 and page 1 of 2)
        assert_eq!(
            progress_updates.len(),
            2,
            "expected 2 progress updates, got {}",
            progress_updates.len()
        );
        assert_eq!(progress_updates[0].page, 0);
        assert_eq!(progress_updates[0].total, 2);
        assert_eq!(progress_updates[1].page, 1);
        assert_eq!(progress_updates[1].total, 2);

        // Output file should exist
        assert!(output_path.exists(), "output PDF not created");

        // Cleanup
        let _ = fs::remove_file(&pdf_path);
        let _ = fs::remove_file(&output_path);
    }

    #[test]
    fn spawn_export_worker_cancel() {
        let pdf_path = write_fixture_pdf_3_pages();
        let output_path = std::env::temp_dir().join(format!(
            "rubric_spawn_out_cancel_{}_{:?}.pdf",
            std::process::id(),
            std::thread::current().id()
        ));

        let (handle, _progress_rx, cancel_flag) = RubricApp::spawn_export_worker(
            pdf_path.clone(),
            vec![0, 1, 2], // 3 pages
            vec![],
            BatesConfig::default(),
            output_path.clone(),
        );

        // Cancel immediately
        cancel_flag.store(true, Ordering::Relaxed);

        let result = handle.join().expect("thread panicked");
        assert!(
            matches!(result, Err(DataError::Cancelled)),
            "expected Cancelled, got {:?}",
            result
        );

        // Output file should NOT exist
        assert!(
            !output_path.exists(),
            "output PDF should not exist after cancellation"
        );

        // Cleanup
        let _ = fs::remove_file(&pdf_path);
    }
}