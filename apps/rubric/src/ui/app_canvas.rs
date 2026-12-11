//! Canvas (central panel) orchestration.
//!
//! Extracted from `ui/app.rs` to reduce the god-file size.

use cpui::{App, Bitmap, Color, Options, Point, Rect, Response, Sizing, Ui, Vec2, Window};

use crate::data::{
    autosave, autosave_due, load_prefs, load_project, load_recent, normalise_project_filename,
    save_prefs, save_project, save_recent,
};
use crate::domain::style::DefaultStyles;
use crate::domain::units::calibrate_scale;
use crate::domain::{
    session::StatusKind,
    session::{DrawState, InspectorMode, MarkupLayerFilter, StatusKind, TextEditState},
    view, AppPrefs, Corner, Document, EditorAction, Grid, History, Markup, MarkupGroupKey,
    MarkupKind, MarkupListSort, MarkupStyle, MeasureUnit, Project, Pt, Report, ReportGroupKey,
    ReviewStatus, StampPreset, StylePreset, StylePresetLibrary, Theme, Tool,
};
use crate::ui::{app_dialogs, canvas, pages, theme};
use uuid::Uuid;

/// User guide embedded at build time for Help ▸ User Guide. Baking it in
/// means the guide works in a packaged binary, where a source-checkout
/// relative path would not resolve.
pub(crate) const USER_GUIDE: &str = include_str!("../../../../USER_GUIDE.md");

/// Session-only state for the calibration dialog (v0.4 gap #4): the drawn
/// reference segment plus the user-editable real-world distance it represents.
/// Exists only between the second click and Apply/Cancel; never serialized.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct CalibrationDialog {
    /// Page the reference segment was drawn on; its scale is rewritten on
    /// Apply (kept so a page switch with the dialog open stays honest).
    pub(crate) page: usize,
    /// Length of the drawn reference segment, in PDF points.
    pub(crate) segment_points: f64,
    /// Real-world distance of the segment. Pre-filled with what the page's
    /// *current* scale says the segment measures, so confirming unchanged
    /// leaves the scale as it is.
    pub(crate) real_units: f64,
    /// Display unit for [`CalibrationDialog::real_units`]; pre-filled from the
    /// page's current scale.
    pub(crate) unit: MeasureUnit,
}

/// Session-only state for the takeoff condition dialog (T8).
/// Used for both creating new conditions and editing existing ones.
/// Never serialized; lives only while the dialog is open.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct TakeoffDialogState {
    /// The condition being edited, or `None` for a new condition.
    pub(crate) editing_id: Option<uuid::Uuid>,
    /// Condition name (validated on commit: non-empty after trim, unique case-insensitively).
    pub(crate) name: String,
    /// Condition kind. Locked when `has_assignments` is true.
    pub(crate) kind: crate::domain::takeoff::ConditionKind,
    /// Wall height input as string (for WallSurface kind). Validated on commit: > 0.
    pub(crate) height: String,
    /// True when height validation failed (empty or <= 0 for WallSurface).
    pub(crate) height_error: bool,
    /// Condition colour.
    pub(crate) colour: crate::domain::style::Color,
    /// Optional notes field.
    pub(crate) notes: String,
    /// Original name (for detecting changes when editing).
    pub(crate) original_name: String,
    /// Whether the condition has assigned markups (locks kind combo).
    pub(crate) has_assignments: bool,
    /// Number of assigned markups (for delete confirmation).
    pub(crate) assigned_count: usize,
    /// Focus the name field on open.
    pub(crate) focus_name: bool,
    /// True when delete confirmation dialog should be shown.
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

#[derive(Debug, Clone, PartialEq)]
pub(crate) struct UiState {
    pub(crate) selected: HashSet<uuid::Uuid>,
    pub(crate) active_tool: Tool,
    pub(crate) active_stamp: StampPreset,
    pub(crate) inspector_mode: InspectorMode,
    pub(crate) zoom: f32,
    pub(crate) pan: Vec2,
    /// Last known canvas viewport size (points), captured each frame in the
    /// central panel so Fit Page can scale to it.
    pub(crate) canvas_size: Vec2,
    pub(crate) page_origin: Point,
    /// One-frame flag raised by the canvas empty state's "Import PDF…"
    /// button; consumed in `draw_ui` right after the central panel.
    pub(crate) request_import: bool,
    /// Bates-numbering edits are in flight (UI audit P1-4): set live by the
    /// inspector's continuous Bates controls, cleared when the single undo
    /// snapshot commits at interaction end.
    pub(crate) bates_dirty: bool,
    pub(crate) hint: String,
    pub(crate) status: String,
    pub(crate) status_kind: StatusKind,
    /// Set when an in-progress draw is cancelled (Esc) so the still-held drag
    /// does not spawn a fresh draft; cleared when that drag starts or ends.
    pub(crate) draw_cancelled: bool,
    /// The tool that was active when the last canvas frame ran. Used to detect
    /// a tool switch and abort any draft that is still in progress.
    pub(crate) last_tool: Tool,
    /// True while a drag that began on a selected markup is moving it.
    pub(crate) move_selection: bool,
    /// True once the current move-selection drag has actually translated a
    /// markup. Cleared when the drag starts and when it ends; drives the
    /// "move markups" snapshot so a zero-delta drag pushes nothing.
    pub(crate) move_changed: bool,
    /// Marquee drag start position in screen space (set when a marquee drag
    /// begins on empty canvas space). UI-only; never serialized.
    pub(crate) marquee_start: Option<Point>,
    /// In-canvas text editor state (Text/Callout markups only). UI-only, no
    /// serde: it never leaves the session.
    pub(crate) text_edit: Option<TextEditState>,
    /// Note pin whose floating popover is open (spec F-103). UI-only.
    pub(crate) note_popover: Option<Uuid>,
    /// Draft text in the note popover's comment box (spec F-103). UI-only.
    pub(crate) note_draft: String,
    /// A context-menu action requested this frame (spec F-603). The canvas and
    /// the inspector only *request* actions; `ui()` performs them so history
    /// snapshots and status text follow a single path.
    pub(crate) pending_action: Option<EditorAction>,
    /// Visual style captured by Copy Properties. Session-only; applying review
    /// status or lock state is deliberately not part of this clipboard.
    pub(crate) style_clipboard: Option<MarkupStyle>,
    /// Per-kind default style overrides ("Set As Default"). Loaded from prefs at
    /// startup and written back whenever a default is set or cleared.
    pub(crate) default_styles: DefaultStyles,
    /// Display unit used for new measurements (gap #8: app default), seeded from
    /// prefs and persisted back on save.
    pub(crate) unit: MeasureUnit,
    /// Visible columns for the Markups List (session-local, gap #5).
    pub(crate) markup_list_columns: Vec<crate::ui::markups_list::MarkupListColumn>,
    /// Currently displayed page index (session state; never snapshotted).
    pub(crate) current_page: usize,
    /// True when a committed project change has not reached disk yet (save or
    /// autosave). Session-only; it drives autosave and the save path.
    pub(crate) dirty: bool,
    /// Custom scale editor inputs (paper inches and real units).
    pub(crate) scale_paper_inches: f64,
    pub(crate) scale_real_units: f64,
    /// Canvas grid / snap-to-grid settings (spec F-405). Session state: it
    /// describes how the canvas behaves, never project data, so it is not
    /// persisted into `.rubric.json`.
    pub(crate) grid: Grid,
    /// Whether the Markups List panel is visible (View menu toggle).
    pub(crate) show_markups_list: bool,
    /// Which tab the consolidated left panel is showing (UI redesign T1):
    /// Pages, Tools, or the Tool Chest.
    pub(crate) left_panel: crate::ui::app_left_panel::LeftPanel,
    /// Whether the Pages panel is visible (View menu toggle).
    pub(crate) show_pages: bool,
    /// Whether the Tool Chest panel is visible (View menu toggle, v0.4 gap
    /// #7). On by default so saved tools are discoverable.
    pub(crate) show_tool_chest: bool,
    /// Focus/reading mode: hides all side panels so only the canvas is
    /// visible, for distraction-free review (proposal P2-13).
    pub(crate) focus_mode: bool,
    /// Whether the consolidated left panel is visible (UI redesign T5:
    /// Ctrl+1 toggle / View menu). Focus mode overrides it.
    pub(crate) left_panel_visible: bool,
    /// Whether the inspector (right) panel is visible (UI redesign T5:
    /// Ctrl+2 toggle / View menu). Focus mode overrides it.
    pub(crate) inspector_visible: bool,
    /// Whether the unified bottom panel is visible (UI redesign T5: Ctrl+3
    /// toggle / View menu). Focus mode overrides it.
    pub(crate) bottom_panel_visible: bool,
    /// Show Quantities tab in the bottom panel (R-12).
    pub(crate) show_quantities: bool,
    /// Which tab the unified bottom panel is showing (UI redesign T3):
    /// Markups List or Quantities.
    pub(crate) bottom_tab: crate::ui::app_bottom_panel::BottomTab,
    /// Which tab is selected when the Quantities panel is open: `true` =
    /// Quantities tab, `false` = Markups List tab (R-12).
    pub(crate) quantities_tab_selected: bool,
    /// Show a small minimap in the corner of the canvas showing page overview
    /// with viewport rectangle (proposal P2-16).
    pub(crate) show_minimap: bool,
    /// Pending quit confirmation when the project has unsaved changes.
    pub(crate) quit_confirm: bool,
    /// Calibration dialog state (v0.4 gap #4). UI-only, never serialized.
    pub(crate) calibration: Option<CalibrationDialog>,
    /// Takeoff condition dialog state (T8). UI-only, never serialized.
    pub(crate) takeoff_dialog: Option<TakeoffDialogState>,
    /// Resize corner handle being dragged (v0.4 gap #5).
    pub(crate) resize_corner: Option<Corner>,
    /// Resize point handle index being dragged (v0.4 gap #5 follow-up).
    pub(crate) resize_point: Option<usize>,
    /// Whether the current resize drag actually changed a markup.
    pub(crate) resize_changed: bool,
    /// Pending style preset to apply at next markup creation (Tool Chest / Drawing Mode).
    pub(crate) pending_style_preset: Option<StylePreset>,
}

impl Default for UiState {
    fn default() -> Self {
        Self {
            selected: HashSet::new(),
            active_tool: Tool::Select,
            active_stamp: StampPreset::Approved,
            inspector_mode: InspectorMode::Properties,
            zoom: 1.0,
            pan: Vec2::ZERO,
            canvas_size: Vec2::ZERO,
            page_origin: Point::ZERO,
            request_import: false,
            bates_dirty: false,
            hint: String::new(),
            status: String::new(),
            status_kind: StatusKind::Info,
            draw_cancelled: false,
            last_tool: Tool::Select,
            move_selection: false,
            move_changed: false,
            marquee_start: None,
            text_edit: None,
            note_popover: None,
            note_draft: String::new(),
            pending_action: None,
            style_clipboard: None,
            default_styles: DefaultStyles::default(),
            unit: MeasureUnit::Feet,
            markup_list_columns: Vec::new(),
            current_page: 0,
            dirty: false,
            scale_paper_inches: 1.0,
            scale_real_units: 1.0,
            grid: Grid::default(),
            show_markups_list: true,
            left_panel: crate::ui::app_left_panel::LeftPanel::Pages,
            show_pages: true,
            show_tool_chest: true,
            focus_mode: false,
            left_panel_visible: true,
            inspector_visible: true,
            bottom_panel_visible: true,
            show_quantities: false,
            bottom_tab: crate::ui::app_bottom_panel::BottomTab::MarkupsList,
            quantities_tab_selected: false,
            show_minimap: false,
            quit_confirm: false,
            calibration: None,
            takeoff_dialog: None,
            resize_corner: None,
            resize_point: None,
            resize_changed: false,
            pending_style_preset: None,
        }
    }
}

impl UiState {
    pub(crate) fn set_status(&mut self, kind: StatusKind, msg: impl Into<String>) {
        self.status_kind = kind;
        self.status = msg.into();
    }
}

/// Drawing state for the canvas.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum DrawState {
    Idle,
    Bounds {
        start: Pt,
        end: Pt,
        kind: MarkupKind,
    },
    Segment {
        start: Pt,
        end: Pt,
        kind: MarkupKind,
    },
    TextRange {
        start: Pt,
        end: Pt,
    },
    Ink {
        strokes: Vec<Vec<Pt>>,
        current: Vec<Pt>,
    },
    Path {
        points: Vec<Pt>,
        kind: MarkupKind,
        closed: bool,
    },
    Angle {
        a: Pt,
        vertex: Option<Pt>,
        kind: MarkupKind,
    },
    Calibrate {
        start: Option<Pt>,
        end: Pt,
    },
}

impl Default for DrawState {
    fn default() -> Self {
        Self::Idle
    }
}

/// Main application state.
pub(crate) struct RubricApp {
    pub(crate) ui: UiState,
    pub(crate) draw: DrawState,
    pub(crate) history: History<Project>,
    pub(crate) prefs: AppPrefs,
    pub(crate) recent: Vec<PathBuf>,
    pub(crate) page_textures: HashMap<String, Bitmap>,
    pub(crate) failed_page_textures: HashSet<String>,
    pub(crate) bg_error: Option<String>,
    pub(crate) render_worker: Option<crate::data::render_worker::RenderWorker>,
    pub(crate) canvas_bg_pending: HashSet<String>,
    pub(crate) last_page_pos: Option<Pt>,
    pub(crate) current_project_path: Option<PathBuf>,
    pub(crate) autosave_timer: Option<std::time::Instant>,
    pub(crate) theme_mode: crate::domain::Theme,
    pub(crate) high_contrast: bool,
}

impl RubricApp {
    pub(crate) fn ensure_render_worker(
        worker: &mut Option<crate::data::render_worker::RenderWorker>,
        ui: &mut Ui,
    ) {
        if worker.is_none() {
            *worker = Some(crate::data::render_worker::RenderWorker::new(ui.waker()));
        }
    }

    pub(crate) fn route_render_result(
        &mut self,
        pixels: crate::domain::thumb_render::RenderResult,
        ui: &mut Ui,
    ) {
        // Convert pixels to Bitmap and store in page_textures
        let key = pixels.key;
        let width = pixels.width;
        let height = pixels.height;
        let rgba = pixels.rgba;
        let bitmap = Bitmap::from_rgba(width, height, &rgba);
        self.page_textures.insert(key, bitmap);
    }

    pub(crate) fn push_snapshot(&mut self, reason: &str) {
        self.history.push(self.history.current().clone(), reason);
        self.ui.dirty = true;
    }

    pub(crate) fn push_snapshot_quiet(&mut self) {
        self.history.push(self.history.current().clone(), "quiet");
        self.ui.dirty = true;
    }
}

impl App for RubricApp {
    fn ui(&mut self, ui: &mut Ui<'_>) {
        // The main UI is in app.rs, this is just for the canvas paint callback
    }

    fn paint(&mut self, tag: u32, frame: &mut Frame<'_>, rect: Rect) {
        if tag == 0 {
            // Main canvas
            crate::ui::canvas::paint_canvas(
                frame,
                rect,
                self.history.current(),
                &self.ui,
                &self.page_textures,
                &self.failed_page_textures,
                &self.bg_error,
                false, // is_export
                self.ui.show_minimap,
            );
        }
    }
}

pub(crate) fn draw_canvas_panel(app: &mut RubricApp, ui: &mut Ui) {
    let prior_status = app.ui.status.clone();
    let show_minimap = app.ui.show_minimap;
    let mut need_snapshot = false;

    // Ensure the shared render worker exists (hoisted to RubricApp).
    RubricApp::ensure_render_worker(&mut app.render_worker, ui);

    app.ui.canvas_size = ui.available_size();

    // Create the canvas as a custom area for interaction handling
    let response = ui.custom_area(0, Sizing::FILL, Sizing::FILL).show();

    // Handle canvas interactions
    need_snapshot = crate::ui::canvas::handle_canvas_interactions(
        ui,
        response,
        app.history.current_mut(),
        &mut app.ui,
        &mut app.draw,
        &mut app.last_page_pos,
        &mut app.page_textures,
        &mut app.failed_page_textures,
        &mut app.bg_error,
        app.render_worker.as_ref(),
        &mut app.canvas_bg_pending,
        false, // is_export: show chrome in live editor
    );

    // Drain completed background renders once per frame, after the panel closure.
    let drained = app
        .render_worker
        .as_ref()
        .map(|w| w.try_drain())
        .unwrap_or_default();
    for pixels in drained {
        app.route_render_result(pixels, ui);
    }

    if need_snapshot {
        if app.ui.status != prior_status {
            app.push_snapshot_quiet();
        } else {
            app.push_snapshot("drawing");
        }
    }
}
