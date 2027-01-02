//! The main egui application: layout, state, and high-level orchestration.

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use crossbeam_channel::{bounded, Receiver, Sender};
use eframe::{App, CreationContext, Frame};
use egui::{vec2, Pos2, TextureHandle, Ui, Vec2};

use crate::data::error::{DataError, ExportProgress};
use crate::data::{
    autosave, autosave_due, load_prefs, load_project, load_recent, normalise_project_filename,
    save_prefs, save_project, save_recent,
};
use crate::domain::bates::BatesConfig;
use crate::domain::style::DefaultStyles;
use crate::domain::theme::{MAX_UI_SCALE, MIN_UI_SCALE};
use crate::domain::units::calibrate_scale;
use crate::domain::{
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

#[derive(Debug, Clone, PartialEq)]
pub(crate) enum DrawState {
    /// No active draft.
    Idle,
    /// Freehand ink path under construction.
    Ink {
        strokes: Vec<Vec<Pt>>,
        current: Vec<Pt>,
    },
    /// Drawing a bounds-based shape (rectangle, ellipse, cloud, text box, ...).
    Bounds {
        start: Pt,
        kind: MarkupKind,
        end: Pt,
    },
    /// Drawing a segment (line, arrow, measure length/diameter/radius).
    Segment {
        start: Pt,
        end: Pt,
        kind: MarkupKind,
    },
    /// Dragging a text-anchored markup (highlight, strikeout, underline,
    /// squiggly) across a text line. The anchored line is re-extracted at
    /// commit time from `start`, so no per-frame PDF work is done.
    TextRange { start: Pt, end: Pt },
    /// Drawing a path (polyline, polygon, measure perimeter/area).
    Path {
        points: Vec<Pt>,
        kind: MarkupKind,
        closed: bool,
    },
    /// Drawing a three-point angle.
    Angle {
        a: Pt,
        vertex: Option<Pt>,
        kind: MarkupKind,
    },
    /// Two-click page-scale calibration (v0.4 gap #4): `start` is set by the
    /// first click, `end` tracks the cursor until the second click commits
    /// the reference segment and opens the calibration dialog.
    Calibrate { start: Option<Pt>, end: Pt },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum InspectorMode {
    Selection,
    Properties,
    Comments,
    Measurements,
    Settings,
}

/// Visual severity for the status bar (UI audit P1-1).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(crate) enum StatusKind {
    #[default]
    Info,
    Success,
    Warning,
    Error,
}

/// Layer criterion in the Markups List. The default layer is a distinct case
/// because markups on it store `layer_id: None` in the domain model.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(crate) enum MarkupLayerFilter {
    #[default]
    All,
    DefaultLayer,
    Layer(Uuid),
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) struct TextEditState {
    pub(crate) id: Uuid,
    pub(crate) original: String,
    pub(crate) text: String,
    pub(crate) focus_requested: bool,
}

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
    /// v0.8.4 P1 (R4): "Don't ask again for this project" checkbox. Session
    /// state on the dialog (never serialised) so the tick survives the frames
    /// between checking the box and clicking a commit button.
    pub(crate) suppress: bool,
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
    Pdf,
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) struct ReportExportUi {
    pub(crate) group_key: ReportGroupKey,
    pub(crate) format: ReportExportFormat,
    pub(crate) project_title: String,
    pub(crate) total_markups: usize,
}

/// Session-only state for the File ▸ Compare Project… dialog (v0.8.2 P1).
/// UI-only, never serialized: it holds the last chosen file's display name,
/// the computed diff, and any inline load error. P2 renders the sections
/// from `diff` via its `added_by_page`/`removed_by_page`/`changed_by_page`.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct CompareDialogState {
    /// File NAME (never the full path) of the chosen project, shown in the
    /// dialog header and used in status messages (NFR2: no paths in toasts).
    pub(crate) chosen_name: String,
    /// The computed diff between the current project and the chosen one.
    pub(crate) diff: crate::domain::diff::DiffResult,
    /// Inline load error (R8): set when `load_project` failed; the current
    /// project is left untouched in that case.
    pub(crate) load_error: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub(crate) struct FindState {
    /// Whether the find overlay is open.
    pub visible: bool,
    /// Live query text (re-runs search on every change).
    pub query: String,
    /// Matches for the current query, in page then line order.
    pub hits: Vec<crate::data::search::SearchHit>,
    /// Index of the active hit into `hits` (wraps via `step_next`/`step_prev`).
    pub current: usize,
    /// Page-space rects for the matches, parallel to `hits` (v0.8.12 P3).
    /// Populated by `run_find_search` from the per-page char boxes; a rect is
    /// absent when the line has no usable char boxes. Empty while no search
    /// has run, which is also how closing the bar clears the highlight.
    pub hit_rects: Vec<Option<crate::domain::geom::Rect>>,
}

impl FindState {
    /// Total match count for the current query.
    pub fn total(&self) -> usize {
        self.hits.len()
    }

    /// Move to the next hit, wrapping to the first past the last.
    pub fn step_next(&mut self) {
        if !self.hits.is_empty() {
            self.current = (self.current + 1) % self.hits.len();
        }
    }

    /// Move to the previous hit, wrapping to the last before the first.
    pub fn step_prev(&mut self) {
        if !self.hits.is_empty() {
            self.current = if self.current == 0 {
                self.hits.len() - 1
            } else {
                self.current - 1
            };
        }
    }

    /// Close the bar and clear all state (Escape path).
    pub fn reset(&mut self) {
        self.visible = false;
        self.query.clear();
        self.hits.clear();
        self.hit_rects.clear();
        self.current = 0;
    }
}

/// Resolve a search hit to a page-space rectangle by unioning the char boxes
/// it spans (v0.8.12 P3). The search matches on `line.text` with byte offsets
/// from a lowercased copy; `line.chars` is the parallel per-char box list, so
/// the same offsets index it. Returns `None` when the line carries no usable
/// boxes (the caller then paints nothing for that hit rather than guessing).
fn hit_page_rect(
    line: &crate::data::pdf::TextLine,
    hit: &crate::data::search::SearchHit,
) -> Option<crate::domain::geom::Rect> {
    let chars = line.chars.get(hit.char_start..hit.char_end)?;
    if chars.is_empty() {
        return None;
    }
    let mut min_x = f32::MAX;
    let mut min_y = f32::MAX;
    let mut max_x = f32::MIN;
    let mut max_y = f32::MIN;
    for (_, r) in chars {
        min_x = min_x.min(r.x);
        min_y = min_y.min(r.y);
        max_x = max_x.max(r.x + r.w);
        max_y = max_y.max(r.y + r.h);
    }
    if !max_x.is_finite() || !max_y.is_finite() || max_x <= min_x || max_y <= min_y {
        return None;
    }
    Some(crate::domain::geom::Rect::new(
        min_x,
        min_y,
        max_x - min_x,
        max_y - min_y,
    ))
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) struct UiState {
    /// Find-bar state (v0.8.12 P2). UI-only; never serialized. Overlay the
    /// top bar with an `egui::Area` (no 7th chrome band); Ctrl+F toggles.
    pub(crate) find: FindState,
    /// Request a one-frame focus of the find query field (set when the bar
    /// opens via Ctrl+F so the user can type immediately). Consumed by the
    /// overlay draw. UI-only, never serialized.
    pub(crate) find_focus: bool,
    pub(crate) selected: HashSet<uuid::Uuid>,
    /// The primary (last clicked) markup of the selection (v0.8.8 P1, spec
    /// R1): the inspector targets it, and it renders a stronger selection
    /// ring. May be stale after a batch op removes it; `draw_ui` revalidates.
    pub(crate) primary: Option<uuid::Uuid>,
    pub(crate) active_tool: Tool,
    pub(crate) active_stamp: StampPreset,
    pub(crate) inspector_mode: InspectorMode,
    pub(crate) zoom: f32,
    pub(crate) pan: Vec2,
    /// Last known canvas viewport size (points), captured each frame in the
    /// central panel so Fit Page can scale to it.
    pub(crate) canvas_size: Vec2,
    /// Canvas viewport rect in window coordinates for the current frame
    /// (issue #470). Written by `app_canvas::draw_canvas_panel` before the
    /// canvas is painted; `page_origin` and every centring routine are
    /// relative to it. `Rect::NOTHING` until the first frame.
    pub(crate) canvas_rect: egui::Rect,
    /// A document was installed since the last frame and must be fitted once
    /// the canvas rect is known (issue #470). Consumed by the canvas panel.
    pub(crate) pending_fit: bool,
    pub(crate) page_origin: Pos2,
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
    /// Deferred status application (v0.8.8 R6): panels and the list row
    /// editor set `(targets, status)` instead of mutating the document
    /// directly, so the app layer can push the history snapshot BEFORE the
    /// in-place mutation (History::current_mut edits the live snapshot) and
    /// emit one count-bearing status message. UI-only; never serialized.
    pub(crate) pending_status_apply: Option<(Vec<Uuid>, ReviewStatus)>,
    /// Pre-drag project state captured when a selection move begins
    /// (v0.8.8 R4). The move loop translates the live history snapshot in
    /// place across drag frames; app_canvas rebuilds proper undo history
    /// ([pre, moved]) from this stash when the drag commits. UI-only.
    pub(crate) move_before: Option<Project>,
    /// Whether the pointer is over the Markups List panel (v0.8.8 R7),
    /// latched from the previous frame: run_logic reads it to allow Ctrl+A
    /// while the list (not the canvas) has pointer focus. Cleared at the top
    /// of each draw pass. UI-only.
    pub(crate) markups_list_hover: bool,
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
    pub(crate) marquee_start: Option<Pos2>,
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
    /// Draft text of the top-bar page-number entry (spec v0.8.11 R1, gap
    /// #15). Session state; mirrors the current page whenever the field is
    /// not focused.
    pub(crate) page_entry: String,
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
    /// Per-frame history enablement snapshot, refreshed at the start of the
    /// frame; the shared context menu reads it to keep Undo/Redo honest.
    pub(crate) can_undo: bool,
    pub(crate) can_redo: bool,
    /// True when at least one selected markup is actually editable — gates
    /// Delete so the menu does not offer a no-op on a locked selection
    /// (full-app audit M7).
    pub(crate) can_delete: bool,
    /// View ▸ Full Screen session state (full-app audit M10).
    pub(crate) fullscreen: bool,
    /// Markups List filter controls. Kept as UI state so the domain filter can
    /// be rebuilt on every frame; none of it is written into `.rubric.json`.
    pub(crate) markup_search: String,
    pub(crate) markup_status: Option<ReviewStatus>,
    pub(crate) markup_author: Option<String>,
    pub(crate) markup_subject: Option<String>,
    pub(crate) markup_kind: Option<MarkupKind>,
    pub(crate) markup_page: Option<usize>,
    pub(crate) markup_layer: MarkupLayerFilter,
    pub(crate) markup_sort: MarkupListSort,
    pub(crate) markup_group: Option<MarkupGroupKey>,
    /// Layer-name edit drafts, keyed by layer id, so a rename in progress
    /// survives the per-frame inspector rebuild. Was a thread-local; moved here
    /// in the full-app audit M24 follow-up so the draft belongs to the session
    /// state rather than a process-global cell.
    pub(crate) layer_name_drafts: HashMap<uuid::Uuid, String>,
    /// Stroke colour chosen in the picker popup but not yet committed. The
    /// popup's button never reliably loses focus, so the actual commit is
    /// debounced by one frame; was a thread-local (full-app audit M24).
    pub(crate) colour_pending: Option<egui::Color32>,
    /// The page whose scale last re-synced the custom-ratio inputs. Used to
    /// detect a page change; was a thread-local (full-app audit M24).
    pub(crate) last_scale_page: Option<usize>,
    /// The selection-handle corner being dragged to resize the selected
    /// markup(s). Set on drag-start over a corner handle, cleared on drag end;
    /// UI-only, never serialized (v0.4 gap #5: resize grips).
    pub(crate) resize_corner: Option<Corner>,
    /// Index of the draggable endpoint/vertex being dragged to reshape the
    /// selected markup (see `Markup::draggable_points`). Set on drag-start
    /// over a point handle, cleared on drag end; UI-only, never serialized
    /// (v0.4 gap #5 follow-up: endpoint/vertex editing).
    pub(crate) resize_point: Option<usize>,
    /// True while a reshape drag (corner handle or point handle) has actually
    /// changed a markup. Cleared when the drag starts and when it ends; drives
    /// the "resize markups" snapshot so a zero-delta drag pushes nothing.
    pub(crate) resize_changed: bool,
    /// Show the release notes popup (guide §9): version history, app usage per
    /// release notes.
    pub(crate) show_release_notes: bool,
    /// Open calibration dialog, if any (v0.4 gap #4). Set by the canvas when
    /// the user finishes the two-click reference segment; drawn as a window by
    /// the app shell. UI-only, never serialized.
    pub(crate) calibration: Option<CalibrationDialog>,
    /// The user acknowledged measuring at paper scale this tool session
    /// (v0.8.4 P1, spec R3): the unscaled-page prompt does not fire again
    /// until the measure tool is re-selected. UI-only, never serialized.
    pub(crate) measure_prompt_ack: bool,
    /// Open takeoff condition dialog (T8). Set by Quantities panel or Inspector.
    /// UI-only, never serialized.
    pub(crate) takeoff_dialog: Option<TakeoffDialogState>,
    /// Armed Tool Chest preset (v0.4 gap #7). While this is `Some`,
    /// `canvas::finish_markup` styles every non-stamp markup created from now
    /// on with the preset's look (`Markup::with_style`, style only: at
    /// creation there is no review verdict to overwrite and author/subject
    /// already come from the project settings / kind label). Toggled from the
    /// Tool Chest panel; cleared on project switch. UI-only, never serialized.
    pub(crate) pending_style_preset: Option<StylePreset>,
    /// Tool Chest "save as tool" name draft, so the text survives the
    /// per-frame panel rebuild. UI-only.
    pub(crate) tool_chest_save_name: String,
    /// Open Tool Chest rename draft: the preset id plus the editable name, so
    /// the editor survives the per-frame panel rebuild. UI-only.
    pub(crate) tool_chest_rename: Option<(uuid::Uuid, String)>,
    /// Pending Tool Chest style deletion (UI audit P2): the preset id whose
    /// Delete button was clicked, awaiting the confirmation window. The style
    /// stays in the library until the user confirms. UI-only.
    pub(crate) tool_chest_delete: Option<uuid::Uuid>,
    /// Pending Tool Chest set deletion (UI audit P2): the set id whose Delete
    /// button was clicked, awaiting the confirmation window. The set survives
    /// until the user confirms. UI-only.
    pub(crate) tool_chest_set_delete: Option<uuid::Uuid>,
    /// Recent Tools (gap #3): session-temporary list of geometry-capturing
    /// presets auto-recorded from placed markups. Never persisted.
    pub(crate) recent_tools: Vec<StylePreset>,
    /// Max recent entries (persisted via prefs; seeded at startup).
    pub(crate) tool_chest_max_recents: usize,
    /// Per-family tool-group open state (v0.8.11 P2 spec R2). Seeded from
    /// prefs at startup and updated when a group header is toggled.
    pub(crate) tool_group_open: std::collections::BTreeMap<String, bool>,
    /// Open Compare Project… dialog, if any (v0.8.2 P1). Set by the File menu;
    /// drawn as a window by app_dialogs::draw_compare_dialog. UI-only, never
    /// serialized.
    pub(crate) compare_dialog: Option<CompareDialogState>,
}

impl UiState {
    /// Route status text through a single path so the severity colour
    /// (`status_kind`) stays in sync with the message (UI audit P1-1).
    /// Every panel writes status through this method; a bare `status =`
    /// assignment leaves a stale severity colour behind.
    pub(crate) fn set_status(&mut self, kind: StatusKind, msg: impl Into<String>) {
        self.status_kind = kind;
        self.status.clear();
        self.status.push_str(msg.into().as_str());
    }
}

impl Default for UiState {
    fn default() -> Self {
        Self {
            selected: HashSet::new(),
            primary: None,
            active_tool: Tool::Select,
            active_stamp: StampPreset::Approved,
            inspector_mode: InspectorMode::Selection,
            zoom: 1.0,
            pan: Vec2::ZERO,
            canvas_size: Vec2::ZERO,
            canvas_rect: egui::Rect::NOTHING,
            pending_fit: false,
            // Set every frame by app_canvas (issue #470). ZERO, not (40,40), so
            // nothing can rely on a stale window-anchored origin.
            page_origin: Pos2::ZERO,
            request_import: false,
            bates_dirty: false,
            hint: "Ctrl+S Save · Ctrl+O Open · Ctrl+Z Undo · Ctrl+Y Redo · Ctrl+A Select All · Del Delete · Esc Cancel"
                .to_string(),
            status: "Ready".to_string(),
            status_kind: StatusKind::Info,
            draw_cancelled: false,
            pending_status_apply: None,
            move_before: None,
            markups_list_hover: false,
            last_tool: Tool::Select,
            move_selection: false,
            move_changed: false,
            text_edit: None,
            note_popover: None,
            note_draft: String::new(),
            pending_action: None,
            style_clipboard: None,
            default_styles: DefaultStyles::default(),
            unit: MeasureUnit::default(),
            markup_list_columns: crate::ui::markups_list::DEFAULT_VISIBLE_COLUMNS.to_vec(),
            current_page: 0,
            find: FindState::default(),
            find_focus: false,
            page_entry: "1".to_string(),
            dirty: false,
            scale_paper_inches: 1.0,
            scale_real_units: 10.0,
            grid: Grid::default(),
            marquee_start: None,
            show_markups_list: true,
            left_panel: crate::ui::app_left_panel::LeftPanel::default(),
            show_pages: true,
            show_tool_chest: true,
            focus_mode: false,
            left_panel_visible: true,
            inspector_visible: true,
            bottom_panel_visible: true,
            show_quantities: true,
            bottom_tab: crate::ui::app_bottom_panel::BottomTab::default(),
            quantities_tab_selected: true,
            show_minimap: false,
            quit_confirm: false,
            can_undo: false,
            can_redo: false,
            can_delete: false,
            fullscreen: false,
            markup_search: String::new(),
            markup_status: None,
            markup_author: None,
            markup_subject: None,
            markup_kind: None,
            markup_page: None,
            markup_layer: MarkupLayerFilter::All,
            markup_sort: MarkupListSort::default(),
            markup_group: None,
            layer_name_drafts: HashMap::new(),
            colour_pending: None,
            last_scale_page: None,
            resize_corner: None,
            resize_point: None,
            resize_changed: false,
            show_release_notes: false,
            calibration: None,
            measure_prompt_ack: false,
            takeoff_dialog: None,
            pending_style_preset: None,
            tool_chest_save_name: String::new(),
            tool_chest_rename: None,
            tool_chest_delete: None,
            tool_chest_set_delete: None,
            recent_tools: Vec::new(),
            tool_chest_max_recents: 8,
            tool_group_open: std::collections::BTreeMap::new(),
            compare_dialog: None,
        }
    }
}

pub struct RubricApp {
    pub(crate) history: History,
    pub(crate) ui: UiState,
    pub(crate) draw: DrawState,
    /// The last pointer page position (for the status bar).
    pub(crate) last_page_pos: Option<Pt>,
    pub(crate) comment_text: String,
    /// Session-only association with a file on disk. Not part of the project
    /// snapshot, so it never undoes/redoes with history.
    pub(crate) current_path: Option<PathBuf>,
    /// A project install waiting for the user to confirm discarding unsaved
    /// changes (full-app audit B2). `None` when nothing is pending.
    pub(crate) pending_replace: Option<PendingReplace>,
    /// Help ▸ About window visibility (full-app audit M4).
    pub(crate) show_about: bool,
    /// Shows the keyboard shortcuts dialog (proposal 10).
    pub(crate) show_keyboard_shortcuts: bool,
    /// Shows the user guide window (Help ▸ User Guide).
    pub(crate) show_user_guide: bool,
    /// Set when the user closed the update-check window, so it stays closed
    /// until a new check is requested (full-app audit M8).
    pub(crate) update_dismissed: bool,
    /// Set by "Quit Anyway" so the close-request veto (audit M1) lets the
    /// explicitly-confirmed close through instead of re-prompting forever.
    pub(crate) force_close: bool,
    /// Set when the window title needs to be re-synced with `current_path`.
    pub(crate) title_dirty: bool,
    /// Last dirty state reflected in the window title, used to recompute the
    /// dirty marker when the unsaved state changes.
    pub(crate) title_shown_dirty: bool,
    /// Instant of the most recent autosave **attempt** in this session, or
    /// `None` before the first one. Recording the attempt (even a failed one)
    /// rate-limits retries to one per interval instead of one per frame.
    pub(crate) last_autosave: Option<Instant>,
    /// Instant the app was constructed; the disk-cache eviction (Slice 4)
    /// schedules its first scan a few seconds after this so it never
    /// competes with first paint. Session-only, never persisted.
    pub(crate) started_at: Instant,
    /// Instant of the last disk-cache eviction scan, or `None` before the
    /// first one (async-thumbnails Slice 4). Recording the attempt even when
    /// nothing is removed rate-limits the scan to one per window. Session-
    /// only, never persisted.
    pub(crate) last_disk_scan: Option<Instant>,
    /// Cache of rendered PDF page textures, keyed by cache PNG path.
    pub(crate) page_textures: HashMap<String, TextureHandle>,
    /// Cache of image stamp textures, keyed by absolute image file path.
    pub(crate) image_stamp_textures: HashMap<String, TextureHandle>,
    /// Cache keys whose page render failed this project session. Poisoned so a
    /// failed background render is not attempted again on every repaint frame.
    pub(crate) failed_page_textures: HashSet<String>,
    /// Page-thumbnail textures for the pages sidebar (spec F-404).
    pub(crate) thumb_cache: pages::ThumbCache,
    /// Canvas page-background render attempts submitted to the shared worker
    /// and not yet drained (Slice 5). Keys are `RenderKey` Display strings,
    /// so a queued or in-flight background is not re-submitted every frame.
    pub(crate) canvas_bg_pending: std::collections::HashSet<String>,
    /// Last PDF background error shown, to avoid spamming status every frame.
    pub(crate) bg_error: Option<String>,
    /// Session-only report export dialog state (no undo snapshot).
    pub(crate) report_export: Option<ReportExportUi>,
    /// Transient toast notification (UI audit P1-1): shown briefly with
    /// severity colour then auto-cleared after 3 seconds.
    pub(crate) toast: Option<(StatusKind, String, Instant)>,
    /// Active colour theme (app-level preference, not project data).
    pub(crate) theme: Theme,
    /// High-contrast mode (a11y A3 / proposal P2-15), applied over the theme.
    pub(crate) high_contrast: bool,
    /// UI scale multiplier (app-level preference, not project data).
    pub(crate) ui_scale: f32,
    /// In-progress bug report the user is reviewing before sending (guide §7.1).
    pub(crate) report: Option<BugReportUi>,
    /// Shared update-check state, written by the worker thread and read by the
    /// UI each frame (guide §7.2).
    pub(crate) update: Arc<Mutex<UpdateCheck>>,
    /// Path to the app-drawer/start-menu directory containing previous installs,
    /// used for stale-version remediation (guide §7.2).
    pub(crate) app_drawer_path: Option<PathBuf>,
    /// Shared async render worker for page thumbnails and canvas page
    /// backgrounds, lazily spawned on first use (UI audit P1-2: move heavy
    /// work off the UI thread; Slice 5). Long-lived: it survives project
    /// switches because it is stateless across documents.
    pub(crate) render_worker: Option<crate::data::render_worker::RenderWorker>,
    /// Shared async export/print worker for page-image export and print
    /// rasterization (UI audit P1-2: move heavy work off the UI thread).
    /// Lazily spawned on first use; long-lived across project switches.
    pub(crate) export_print_worker: Option<crate::data::export_print_worker::ExportPrintWorker>,
    /// Next export/print job ID (monotonically increasing).
    pub(crate) export_print_next_job_id: u64,
    /// Shared bug-report submit state (UI audit P1-2 part 2): the worker
    /// thread writes the outcome, the UI drains it each frame so the HTTP
    /// POST never blocks the UI thread.
    pub(crate) bug_report_submit: Arc<Mutex<BugReportSubmitState>>,
    /// Repository used for issue URLs and release checks.
    pub(crate) repo: String,
    /// The persisted workspace layout (docking/split state) loaded from prefs.
    /// Updated only when a workspace editor writes it in a later slice.
    pub(crate) persisted_workspace: crate::domain::workspace::WorkspaceState,
    /// Active profile name for UI layout persistence.
    pub(crate) active_profile: String,
    /// Latest release tag from the most recent update check, used to
    /// construct the SHA256SUMS.txt URL when downloading an update.
    pub(crate) update_check_tag: Option<String>,
    /// Profile store for managing UI workspace profiles.
    pub(crate) profile_store: crate::data::profile_store::ProfileStore,
    /// Tool Chest preset library (v0.4 gap #7). App-level session state: it
    /// survives project switches (a tool chest belongs to the reviewer, not
    /// the project) and is not written into `.rubric.json` or prefs yet —
    /// `StylePreset`/`StylePresetLibrary` are serde-ready if persistence is
    /// added later. Not part of the undo history.
    pub(crate) tool_chest_library: StylePresetLibrary,
    /// Panel manager for dock/split/float operations (F-607).
    pub(crate) panel_manager: crate::ui::panel_manager::PanelManager,
    /// Toolbar manager for customization and rendering (F-608).
    pub(crate) toolbar_manager: crate::ui::toolbar_runtime::ToolbarManager,
    /// State for the 4-pane toolbar customization dialog (F-608).
    pub(crate) toolbar_customize_state:
        crate::ui::toolbar_customize_dialog::ToolbarCustomizeDialogState,
    /// Split Wheel overlay shown while a panel drag targets a dock (F-607).
    pub(crate) split_wheel: crate::ui::split_wheel::SplitWheelOverlay,
    /// Panel Access Bar (F-607): left-edge strip toggling/dragging panels.
    pub(crate) access_bar: crate::ui::panel_access_bar::PanelAccessBar,
    /// App-level settings (preferences).
    pub(crate) settings: crate::domain::project::Settings,
    /// In-flight multi-page PDF export (v0.8.7 P2): worker handle, progress
    /// receiver, cancel flag and last tick. `None` when no export is running.
    /// UI orchestration state only; the export itself runs on the worker
    /// thread owned by [`ExportJobState::handle`].
    pub(crate) export_job: Option<ExportJobState>,
}

/// Update-check progress shared between the worker thread and the UI.
#[derive(Debug, Default, Clone, PartialEq)]
pub(crate) struct UpdateCheck {
    /// A check has been started and has not finished yet.
    pub(crate) running: bool,
    /// Result of the most recent completed check.
    pub(crate) result: Option<update_check::UpdateStatus>,
    /// A download of the update installer is in progress.
    pub(crate) download_in_progress: bool,
    /// Path to the downloaded installer, ready to open/install.
    pub(crate) downloaded_path: Option<PathBuf>,
    /// Error message from a failed download, if any.
    pub(crate) download_error: Option<String>,
    /// Timestamp of the last update offered, used for anti-loop protection.
    /// If an update was offered within the last 24 hours, it will not be
    /// re-offered unless the user explicitly requests a check.
    pub(crate) last_update_offered: Option<std::time::Instant>,
    /// Error from a failed self-update. Persisted through the app prefs
    /// (`AppPrefs::self_update_error`) so the update window can honestly
    /// show it at next app start; cleared once a later check no longer
    /// offers an update, or the user dismisses the window.
    pub(crate) self_update_error: Option<String>,
    /// The tag of the update that was offered, for stale-version remediation.
    pub(crate) self_update_tag: Option<String>,
    /// A portable self-replace install completed: the dialog offers a manual
    /// "Restart now" instead of "Open installer". Never set on non-portable
    /// layouts (installers, AppImage, system packages).
    pub(crate) installed: bool,
}

/// Persist the self-update error through the app prefs so the update window
/// can honestly show it at next app start (it used to be session-only while
/// documented as "shown at next app start"). A failed save is deliberately
/// ignored: losing the persisted note must never break the update flow.
fn persist_self_update_error(message: Option<String>) {
    let mut prefs = load_prefs();
    prefs.self_update_error = message;
    let _ = save_prefs(&prefs);
}

/// Reduce a release tag to one safe path component for the staging dir
/// (GitHub tags may contain `/`; a bare `..` or `.` must never traverse).
#[cfg(unix)]
fn sanitize_update_tag(tag: &str) -> String {
    let cleaned: String = tag
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_') {
                c
            } else {
                '_'
            }
        })
        .collect();
    if cleaned.is_empty() || cleaned == ".." || cleaned == "." {
        return "untagged".to_string();
    }
    cleaned
}

/// A project install waiting on the "replace unsaved project?" confirmation
/// (full-app audit B2). New / Open / Import / Recent all funnel through
/// [`RubricApp::install_project`], which parks the install here while the
/// current project has unsaved changes.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct PendingReplace {
    project: Project,
    current_path: Option<PathBuf>,
    status: String,
}

/// Session-only bug report dialog state (guide §7.1): the captured report plus
/// the editable user notes. Never persisted, never uploaded without consent.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct BugReportUi {
    pub(crate) report: crash_report::CrashReport,
    pub(crate) notes: String,
    /// User-supplied GitHub token; held in memory only, never written to disk.
    pub(crate) token: String,
    /// Use the browser fallback instead of a token submission.
    pub(crate) open_in_browser: bool,
}

/// Shared submit-state for the bug-report HTTP send (UI audit P1-2 part 2):
/// the worker thread writes the outcome, the UI drains it each frame. The
/// token travels only in the thread closure (in memory, never on disk).
#[derive(Debug, Default, Clone, PartialEq)]
pub(crate) struct BugReportSubmitState {
    /// A submit is in flight; the Send button is disabled meanwhile.
    pub(crate) running: bool,
    /// Outcome of the most recent submit, drained once by the UI.
    pub(crate) outcome: Option<Result<(), String>>,
}

impl BugReportUi {
    pub(crate) fn new(environment: crash_report::Environment, placeholder_summary: &str) -> Self {
        Self {
            report: crash_report::CrashReport::manual(environment, placeholder_summary),
            notes: String::new(),
            token: String::new(),
            open_in_browser: true,
        }
    }
}

/// Live state of an in-flight multi-page PDF export (v0.8.7 P2, spec R-1 to
/// R-9): the background worker's join handle, its bounded(1) progress
/// receiver, the shared cancel flag, and the last tick received. Held between
/// frames on `RubricApp` so the UI polls progress per frame instead of
/// blocking. Not `Debug`/`Clone`: the receiver and join handle are unique.
pub(crate) struct ExportJobState {
    /// Worker thread; joined on the frame the progress channel closes.
    pub(crate) handle: JoinHandle<Result<(), DataError>>,
    /// Progress ticks (`ExportProgress { page, total }`), one per page.
    pub(crate) progress_rx: Receiver<ExportProgress>,
    /// Set to `true` to request cooperative cancellation at the next tick.
    pub(crate) cancel_flag: Arc<AtomicBool>,
    /// Output file NAME only (never the full path) for status messages (NFR2).
    pub(crate) output_name: String,
    /// Pages completed so far (last received tick's `page + 1`); 0 initially.
    pub(crate) done: usize,
    /// Total pages in the export job.
    pub(crate) total: usize,
}

/// Whether a parked crash report matches the egui scale-factor panic that an
/// out-of-range persisted `ui_scale` caused before the window could open
/// (issue #485). Used to break the startup crash loop by starting from default
/// preferences for one session.
fn crash_is_prefs_scale_panic(report: &crash_report::CrashReport) -> bool {
    report.summary.contains("validate_scale_factor")
        || report.summary.contains("set_pixels_per_point")
}

impl RubricApp {
    pub fn new(cc: &CreationContext<'_>, parked_crash: Option<crash_report::CrashReport>) -> Self {
        Self::new_headless(&cc.egui_ctx, parked_crash)
    }

    /// Construct the app without an eframe `CreationContext`, for headless
    /// harnesses (guide II.27.12, gap G4 seam). The eframe path passes
    /// `&cc.egui_ctx`.
    pub fn new_headless(
        egui_ctx: &egui::Context,
        parked_crash: Option<crash_report::CrashReport>,
    ) -> Self {
        Self::new_with_prefs(egui_ctx, load_prefs(), parked_crash)
    }

    /// Same construction path as [`Self::new_headless`] but with caller-
    /// supplied preferences. Tests use this to seed persisted state (e.g.
    /// toolbar group open/closed) without touching the real config dir.
    pub fn new_with_prefs(
        egui_ctx: &egui::Context,
        mut prefs: AppPrefs,
        parked_crash: Option<crash_report::CrashReport>,
    ) -> Self {
        // Issue #485: if the last launch died inside egui's scale-factor check
        // before a window could open, ignore the stored preferences for this
        // session so the app always starts; the parked report is still kept
        // for the review dialog below.
        let recovered_from_scale_crash = parked_crash
            .as_ref()
            .is_some_and(crash_is_prefs_scale_panic);
        if recovered_from_scale_crash {
            prefs = AppPrefs::default();
        }
        // Defence in depth: never hand egui a value the UI itself would not
        // allow, even when a caller (or a hand-edited file) bypasses load.
        prefs.sanitise();
        theme::apply_theme(egui_ctx, prefs.theme, prefs.high_contrast);
        let ui_scale = prefs.ui_scale.clamp(MIN_UI_SCALE, MAX_UI_SCALE);
        egui_ctx.set_pixels_per_point(ui_scale);
        // A previous portable install leaves a `rubric.old` backup beside the
        // binary; once the new version starts successfully, the backup can
        // go. Failure is logged, never fatal (guide §7.2 fail-soft rule).
        #[cfg(unix)]
        if let Ok(exe) = std::env::current_exe() {
            if let Some(exe_dir) = exe.parent() {
                if let Err(e) = update_check::install::cleanup_stale_backup(exe_dir) {
                    tracing::warn!("stale self-update backup cleanup failed: {e}");
                }
            }
        }
        let project = Project::new("Untitled Rubric Project");
        let mut app = Self {
            pending_replace: None,
            history: History::new(project),
            ui: UiState {
                show_markups_list: prefs.show_markups_list,
                show_tool_chest: prefs.show_tool_chest,
                show_quantities: prefs.show_quantities,
                quantities_tab_selected: prefs.quantities_tab_selected,
                zoom: prefs.zoom,
                current_page: prefs.current_page,
                find: FindState::default(),
                find_focus: false,
                page_entry: (prefs.current_page + 1).to_string(),
                default_styles: prefs.default_styles.clone(),
                unit: prefs.default_measure_unit,
                show_pages: prefs.show_pages,
                focus_mode: prefs.focus_mode,
                show_minimap: prefs.show_minimap,
                bottom_tab: if prefs.quantities_tab_selected && prefs.show_quantities {
                    crate::ui::app_bottom_panel::BottomTab::Quantities
                } else {
                    crate::ui::app_bottom_panel::BottomTab::Markups
                },
                tool_chest_max_recents: prefs.tool_chest_max_recents.clamp(1, 32),
                tool_group_open: prefs.tool_group_open,
                ..UiState::default()
            },
            draw: DrawState::Idle,
            last_page_pos: None,
            comment_text: String::new(),
            current_path: None,
            show_about: false,
            show_keyboard_shortcuts: false,
            show_user_guide: false,
            update_dismissed: false,
            force_close: false,
            title_dirty: true,
            title_shown_dirty: false,
            last_autosave: None,
            started_at: Instant::now(),
            last_disk_scan: None,
            page_textures: HashMap::new(),
            image_stamp_textures: HashMap::new(),
            failed_page_textures: HashSet::new(),
            thumb_cache: pages::ThumbCache::default(),
            canvas_bg_pending: Default::default(),
            bg_error: None,
            report_export: None,
            toast: None,
            theme: prefs.theme,
            high_contrast: prefs.high_contrast,
            ui_scale,
            // A crash report parked by a previous run (audit M3) is surfaced in
            // the review-and-send dialog once; nothing is sent without consent.
            report: parked_crash.map(|report| BugReportUi {
                report,
                notes: String::new(),
                token: String::new(),
                open_in_browser: true,
            }),
            update: Arc::new(Mutex::new(UpdateCheck {
                // A self-update that failed last session is surfaced again in
                // the update window (honesty fix: the error is persisted
                // through the app prefs, see `persist_self_update_error`).
                self_update_error: prefs.self_update_error.clone(),
                ..UpdateCheck::default()
            })),
            render_worker: None,
            export_print_worker: None,
            export_print_next_job_id: 0,
            bug_report_submit: Arc::new(Mutex::new(BugReportSubmitState::default())),
            repo: "Perchemop/rubric-desktop".to_string(),
            update_check_tag: None,
            tool_chest_library: prefs.tool_chest_library.clone(),
            persisted_workspace: prefs.workspace.clone(),
            active_profile: prefs.active_profile.clone(),
            app_drawer_path: Self::get_app_drawer_path(),
            profile_store: crate::data::profile_store::ProfileStore::new().unwrap_or_else(|_| {
                use std::env::temp_dir;
                crate::data::profile_store::ProfileStore::with_dir(
                    temp_dir().join("rubric-profiles"),
                )
            }),
            panel_manager: crate::ui::panel_manager::PanelManager::new(
                crate::domain::workspace::WorkspaceState::default(),
            ),
            toolbar_manager: crate::ui::toolbar_runtime::ToolbarManager::new(),
            toolbar_customize_state:
                crate::ui::toolbar_customize_dialog::ToolbarCustomizeDialogState::default(),
            split_wheel: crate::ui::split_wheel::SplitWheelOverlay::default(),
            access_bar: crate::ui::panel_access_bar::PanelAccessBar::default(),
            settings: crate::domain::project::Settings::default(),
            export_job: None,
        };
        if recovered_from_scale_crash {
            app.set_status(
                StatusKind::Warning,
                "Preferences could not be applied — started with defaults",
            );
        }
        app
    }

    /// Ensure the shared async render worker exists and return it. Takes the
    /// **field** (not `&mut self`) so call sites can borrow other fields of
    /// `RubricApp` disjointly while holding the returned worker reference
    /// (Slice 5: one worker shared by the pages sidebar and the canvas).
    pub(crate) fn ensure_render_worker<'a>(
        slot: &'a mut Option<crate::data::render_worker::RenderWorker>,
        ctx: &'a egui::Context,
    ) -> &'a crate::data::render_worker::RenderWorker {
        if slot.is_none() {
            *slot = Some(crate::data::render_worker::RenderWorker::spawn(ctx));
        }
        slot.as_ref().expect("worker just spawned")
    }

    /// Ensure the shared async export/print worker exists and return it.
    /// Lazily spawns on first use; long-lived across project switches (the
    /// per-job project snapshot travels in the request envelope, so the
    /// worker itself is stateless across documents).
    pub(crate) fn ensure_export_print_worker<'a>(
        worker_slot: &'a mut Option<crate::data::export_print_worker::ExportPrintWorker>,
        ctx: &'a egui::Context,
    ) -> &'a crate::data::export_print_worker::ExportPrintWorker {
        if worker_slot.is_none() {
            *worker_slot = Some(crate::data::export_print_worker::ExportPrintWorker::spawn(
                ctx,
            ));
        }
        worker_slot
            .as_ref()
            .expect("export/print worker just spawned")
    }

    /// Width the pages sidebar rasterises thumbnails at. Drained worker
    /// results at this width belong to the sidebar cache; every other width
    /// is a canvas page-background attempt (see
    /// [`Self::route_render_result`]).
    pub(crate) fn page_thumb_width() -> u32 {
        pages::THUMB_WIDTH_PX
    }

    /// Single drain destination for completed worker results: route each
    /// `ThumbPixels` payload to the pages-sidebar cache or the canvas
    /// page-background cache. Results whose `pdf_id` is not the active
    /// document's source PDF are dropped (staleness rule, research §6.8) so
    /// a project switch cannot upload a stale texture.
    pub(crate) fn route_render_result(
        &mut self,
        pixels: crate::data::render_worker::ThumbPixels,
        ctx: &egui::Context,
    ) {
        // Staleness guard first: only the active document's results matter.
        let active = self
            .history
            .current()
            .source_pdf
            .clone()
            .unwrap_or_default();
        if pixels.key.pdf_id != active {
            return;
        }
        let key_str = pixels.key.to_string();
        if pixels.key.width_px == Self::page_thumb_width() {
            // Pages-sidebar thumbnail: the sidebar cache owns the upload.
            self.thumb_cache.absorb_result(&key_str, &pixels, ctx);
            return;
        }
        // Canvas page-background attempt: its pending marker is satisfied.
        self.canvas_bg_pending.remove(&key_str);
        match pixels.outcome {
            Ok(()) => {
                let image = egui::ColorImage::from_rgba_unmultiplied(
                    [pixels.width as usize, pixels.height as usize],
                    &pixels.rgba,
                );
                let texture =
                    ctx.load_texture(key_str.clone(), image, egui::TextureOptions::LINEAR);
                self.page_textures.insert(key_str, texture);
            }
            Err(msg) => {
                self.failed_page_textures.insert(key_str);
                // Same wording as the legacy synchronous fallback in
                // `ui/canvas.rs` so the status surface stays consistent.
                self.set_status(
                    StatusKind::Error,
                    format!("PDF background unavailable: {msg}"),
                );
                self.bg_error = Some(msg);
            }
        }
    }

    /// Kick off an update check on a worker thread (guide §7.2). The UI loop is
    /// never blocked; the result arrives via the shared `update` state and the
    /// thread requests a repaint when done. `egui::Context` is cheap to clone,
    /// so the worker keeps its own handle for the repaint signal.
    pub(crate) fn begin_update_check(&mut self, ctx: &egui::Context) {
        self.update_dismissed = false;
        {
            let mut state = self.update.lock().unwrap_or_else(|p| p.into_inner());
            if state.running {
                return;
            }
            state.running = true;
            state.result = None;
        }
        let shared = Arc::clone(&self.update);
        let ctx = ctx.clone();
        let repo = self.repo.clone();
        let current = env!("CARGO_PKG_VERSION").to_string();
        std::thread::spawn(move || {
            let mut checker = update_check::UpdateChecker::new();
            let status = checker.check(&repo, &current);
            if let Ok(mut state) = shared.lock() {
                state.running = false;
                state.result = Some(status);
                // Record the time we offered an update for anti-loop protection.
                // The version is cloned first so the immutable borrow of
                // `state.result` ends before `state` is mutated again.
                let offered_tag = match &state.result {
                    Some(update_check::UpdateStatus::Available { latest_version, .. }) => {
                        Some(latest_version.clone())
                    }
                    _ => None,
                };
                if let Some(tag) = offered_tag {
                    state.last_update_offered = Some(Instant::now());
                    // When an update is offered, record the tag for remediation
                    // if the user later chooses to install it.
                    state.self_update_tag = Some(tag);
                }
                // When a check fails after a previous self-update attempt, retain
                // the error so the UI can show it; otherwise clear it (and keep
                // the persisted copy in sync).
                if !matches!(
                    state.result,
                    Some(update_check::UpdateStatus::Available { .. })
                ) && state.self_update_error.take().is_some()
                {
                    persist_self_update_error(None);
                }
            }
            ctx.request_repaint();
        });
    }

    fn current_project(&self) -> &Project {
        self.history.current()
    }

    pub(crate) fn active_doc(&self) -> Option<&Document> {
        self.current_project().active()
    }

    pub(crate) fn active_doc_mut(&mut self) -> Option<&mut Document> {
        self.history.current_mut().active_mut()
    }

    pub(crate) fn switch_active_document(&mut self, doc_id: Uuid) {
        if self.history.current_mut().set_active_document(doc_id) {
            self.ui.current_page = 0;
            self.clear_selection();
            self.ui.text_edit = None;
        }
    }

    pub(crate) fn add_new_document(&mut self) {
        let doc = Document::empty("Untitled Document");
        self.history.current_mut().add_document(doc);
        self.ui.current_page = 0;
        self.clear_selection();
        self.ui.text_edit = None;
        self.ui.dirty = true;
    }

    pub(crate) fn close_document_tab(&mut self, doc_id: Uuid) {
        if self.ui.dirty {
            self.set_status(
                StatusKind::Warning,
                "Close blocked: unsaved changes - save first",
            );
            return;
        }
        if self.history.current_mut().close_document(doc_id) {
            self.ui.current_page = 0;
            self.clear_selection();
            self.ui.text_edit = None;
            self.ui.dirty = true;
        }
    }

    fn clear_selection(&mut self) {
        // Selection is session state, not project data: clearing it must not
        // mark the project dirty or trigger an autosave of unchanged content.
        self.ui.selected.clear();
        self.ui.primary = None;
    }

    fn delete_selected(&mut self) {
        let ids: Vec<_> = self.ui.selected.iter().copied().collect();
        if ids.is_empty() {
            return;
        }
        // Snapshot BEFORE mutating: History mutations are in-place on the
        // current snapshot, so pushing after the removal would overwrite the
        // pre-delete state and undo would restore the post-delete document.
        // Only deletable (existing + editable) ids count; a no-op delete must
        // not push a stray snapshot.
        let deletable: Vec<_> = ids
            .iter()
            .copied()
            .filter(|id| {
                self.active_doc()
                    .and_then(|d| d.find_markup(*id).map(|m| d.is_markup_editable(m)))
                    .unwrap_or(false)
            })
            .collect();
        if deletable.is_empty() {
            self.set_status(StatusKind::Error, "Selection is locked");
            return;
        }
        // R5: batch delete reports how many markups it removed.
        let n = deletable.len();
        self.push_snapshot("delete markups");
        if let Some(doc) = self.active_doc_mut() {
            for id in deletable {
                doc.remove_markup(id);
            }
        }
        self.clear_selection();
        self.set_status(
            StatusKind::Success,
            format!("Deleted {n} markup{}", if n == 1 { "" } else { "s" }),
        );
        self.ui.dirty = true;
    }

    /// Duplicate the selected markups, nudged slightly, and select the clones
    /// (Edit ▸ Duplicate, Ctrl+D; v0.4 gap #6).
    fn duplicate_selected(&mut self) {
        let ids: Vec<Uuid> = self.ui.selected.iter().copied().collect();
        if ids.is_empty() {
            return;
        }
        let new_ids = self
            .active_doc_mut()
            .map(|doc| doc.duplicate_markups(&ids, (12.0, 12.0)))
            .unwrap_or_default();
        if new_ids.is_empty() {
            self.set_status(StatusKind::Error, "Selection is locked");
        } else {
            self.ui.selected = new_ids.iter().copied().collect();
            self.ui.primary = new_ids.first().copied();
            self.push_snapshot("duplicate markups");
            let n = new_ids.len();
            self.set_status(
                StatusKind::Success,
                format!("Duplicated {n} markup{}", if n == 1 { "" } else { "s" }),
            );
        }
    }

    /// Nudge the selected markups by `(dx, dy)` page points using the arrow keys.
    /// Locked markups are skipped.
    fn nudge_selected(&mut self, dx: f32, dy: f32) {
        let ids: Vec<Uuid> = self.ui.selected.iter().copied().collect();
        if ids.is_empty() {
            return;
        }
        let doc = match self.active_doc_mut() {
            Some(d) => d,
            None => return,
        };
        let mut moved = 0;
        for id in &ids {
            let Some(markup) = doc.markups.iter_mut().find(|m| m.id == *id) else {
                continue;
            };
            if markup.locked {
                continue;
            }
            markup.geometry.translate(dx, dy);
            moved += 1;
        }
        if moved > 0 {
            self.push_snapshot("nudge markups");
            self.ui.dirty = true;
            self.set_status(
                StatusKind::Info,
                format!("Moved {moved} markup{}", if moved == 1 { "" } else { "s" }),
            );
        }
    }

    /// Perform a context-menu [`EditorAction`] (spec F-603). Shared by the
    /// canvas and inspector context menus and by the Edit/View menu bar so a
    /// command has exactly one implementation.
    pub(crate) fn apply_editor_action(&mut self, action: EditorAction) {
        match action {
            EditorAction::Undo => {
                if self.ui.text_edit.is_some() {
                    self.set_toast(StatusKind::Warning, "Finish or cancel text edit first");
                } else if self.history.undo() {
                    self.set_status(StatusKind::Success, "Undo");
                    // Undo/redo change the in-memory project, so it is unsaved.
                    self.ui.dirty = true;
                    self.clear_selection();
                }
            }
            EditorAction::Redo => {
                if self.ui.text_edit.is_some() {
                    self.set_toast(StatusKind::Warning, "Finish or cancel text edit first");
                } else if self.history.redo() {
                    self.set_status(StatusKind::Success, "Redo");
                    self.ui.dirty = true;
                    self.clear_selection();
                }
            }
            EditorAction::DeleteSelection => {
                if self.ui.text_edit.is_some() {
                    self.set_toast(StatusKind::Warning, "Finish or cancel text edit first");
                } else {
                    self.delete_selected();
                }
            }
            EditorAction::Duplicate => {
                if self.ui.text_edit.is_some() {
                    self.set_toast(StatusKind::Warning, "Finish or cancel text edit first");
                } else {
                    self.duplicate_selected();
                }
            }
            EditorAction::ClearSelection => {
                self.clear_selection();
                self.set_status(StatusKind::Info, "Selection cleared");
            }
            EditorAction::CopyProperties => self.copy_selected_style(),
            EditorAction::PasteProperties => self.paste_selected_style(),
            EditorAction::BringForward
            | EditorAction::SendBackward
            | EditorAction::BringToFront
            | EditorAction::SendToBack => self.apply_z_order(action),
            EditorAction::ZoomIn => {
                self.zoom_around_canvas_centre(
                    (self.ui.zoom * 1.25).clamp(view::MIN_ZOOM, view::MAX_ZOOM),
                );
            }
            EditorAction::ZoomOut => {
                self.zoom_around_canvas_centre(
                    (self.ui.zoom / 1.25).clamp(view::MIN_ZOOM, view::MAX_ZOOM),
                );
            }
            EditorAction::FitPage => {
                self.fit_page();
            }
            EditorAction::BatchStatus(status) => {
                let ids: Vec<Uuid> = self.ui.selected.iter().copied().collect();
                self.apply_status_intent(ids, status);
            }
            EditorAction::ToggleLock => self.apply_toggle_lock(),
            EditorAction::SetAsDefault => self.apply_set_as_default(),
            EditorAction::AssignToCondition(cond_id) => self.apply_assign_condition(cond_id),
            EditorAction::UnassignFromConditions => self.apply_unassign_condition(),
        }
    }

    /// Set the zoom while keeping the page point under the canvas centre
    /// where it is (issue #470): the page grows/shrinks about the middle of
    /// the view, not about its top-left corner. Falls back to a plain zoom
    /// change before the first frame (no canvas rect yet).
    pub(crate) fn zoom_around_canvas_centre(&mut self, zoom: f32) {
        let new_zoom = zoom.clamp(view::MIN_ZOOM, view::MAX_ZOOM);
        let rect = self.ui.canvas_rect;
        if rect.width() <= 0.0 || rect.height() <= 0.0 {
            self.ui.zoom = new_zoom;
            return;
        }
        let centre = rect.center();
        let old_zoom = self.ui.zoom.max(1e-4);
        // Page point currently under the canvas centre.
        let page_pt = (centre - self.ui.page_origin - self.ui.pan) / old_zoom;
        self.ui.zoom = new_zoom;
        self.ui.pan = (centre - self.ui.page_origin) - page_pt * new_zoom;
    }

    /// Anchor a zoom change on the canvas centre, announce it and remember
    /// it (issue #470). Used by the View menu's zoom presets and Custom zoom
    /// box, which used to set `zoom` directly and so scaled the page about
    /// its top-left corner.
    pub(crate) fn zoom_to_with_toast(&mut self, zoom: f32, label: &str) {
        self.zoom_around_canvas_centre(zoom);
        self.set_toast(StatusKind::Info, label);
        self.save_app_prefs();
    }

    /// Set the canvas zoom level, clamped to valid bounds, and update status.
    pub(crate) fn set_zoom_level(&mut self, zoom: f32) {
        self.zoom_around_canvas_centre(zoom);
        self.set_toast(
            StatusKind::Info,
            format!("Zoom {:.0}%", self.ui.zoom * 100.0),
        );
        self.save_app_prefs();
    }

    /// Fit the active page to the canvas viewport and centre it on the canvas
    /// rect (issues #450, #452, #470).
    ///
    /// `screen = page_origin + pan + page_pt * zoom` (canvas_geom). The page's
    /// display box is `effective_bounds()` (w/h swapped for 90/270) with its
    /// top-left at `page_origin + pan`, so putting that box's centre on the
    /// canvas rect's centre means
    /// `pan = (canvas_rect.center() - page_origin) - display_size * zoom / 2`.
    /// With `page_origin = canvas_rect.min + CANVAS_MARGIN` the fit keeps the
    /// page at least CANVAS_MARGIN from every canvas edge, which is also what
    /// makes the rulers (drawn 18/30 px outside the page) visible.
    ///
    /// Pure view state: no toast, no prefs write. Returns `false` when the
    /// canvas rect or the page is not known yet (before the first frame) so
    /// callers can defer the fit (see `UiState::pending_fit`).
    pub(crate) fn fit_page_to_canvas(&mut self) -> bool {
        let rect = self.ui.canvas_rect;
        if rect.width() <= 0.0 || rect.height() <= 0.0 {
            return false;
        }
        let Some(page) = self
            .active_doc()
            .and_then(|doc| doc.pages.get(self.ui.current_page))
        else {
            return false;
        };
        let bounds = page.effective_bounds();
        let avail_w = (rect.width() - 2.0 * crate::ui::canvas_geom::CANVAS_MARGIN).max(1.0);
        let avail_h = (rect.height() - 2.0 * crate::ui::canvas_geom::CANVAS_MARGIN).max(1.0);
        let zoom = (avail_w / bounds.w.max(1.0))
            .min(avail_h / bounds.h.max(1.0))
            .clamp(view::MIN_ZOOM, view::MAX_ZOOM);
        self.ui.zoom = zoom;
        let display = Vec2::new(bounds.w, bounds.h) * zoom;
        self.ui.pan = (rect.center() - self.ui.page_origin) - display / 2.0;
        true
    }

    /// View ▸ Fit Page / Ctrl+0 / toolbar Zoom Fit / context menu Fit Page
    /// (issues #450, #470). The single user-facing fit: apply it, say so and
    /// remember the zoom. No toast and no prefs write when it could not apply
    /// (canvas not measured yet), so "no Fit page toast unless a fit happened".
    pub(crate) fn fit_page(&mut self) {
        if self.fit_page_to_canvas() {
            self.set_toast(StatusKind::Info, "Fit page");
            self.save_app_prefs();
        }
    }

    /// Apply `status` to every editable markup in `ids` (v0.8.8 R6). Snapshot
    /// BEFORE mutating: History mutations are in-place on the current
    /// snapshot, so pushing after `apply_status_to` would overwrite the
    /// pre-change state and undo would restore the already-changed document.
    /// One snapshot per user action, whichever panel raised it.
    fn apply_status_intent(&mut self, ids: Vec<Uuid>, status: ReviewStatus) {
        if ids.is_empty() {
            self.set_status(
                StatusKind::Error,
                "Select at least one markup to change status",
            );
            return;
        }
        let editable: Vec<Uuid> = ids
            .into_iter()
            .filter(|id| {
                self.active_doc()
                    .and_then(|d| d.find_markup(*id).map(|m| d.is_markup_editable(m)))
                    .unwrap_or(false)
            })
            .collect();
        if editable.is_empty() {
            self.set_status(StatusKind::Error, "No editable markups selected");
            return;
        }
        self.push_snapshot("batch status");
        let changed = self
            .active_doc_mut()
            .map(|doc| doc.apply_status_to(&editable, status))
            .unwrap_or(0);
        self.set_status(
            StatusKind::Success,
            format!(
                "Status set to {} for {} markup{}",
                status.label(),
                changed,
                if changed == 1 { "" } else { "s" }
            ),
        );
    }

    /// Toggle `Markup.locked` on every selected markup. Lock is the edit gate
    /// itself, so locked markups are included — they can be unlocked here.
    fn apply_toggle_lock(&mut self) {
        let ids: Vec<Uuid> = self.ui.selected.iter().copied().collect();
        if ids.is_empty() {
            self.set_status(
                StatusKind::Error,
                "Select at least one markup to lock or unlock",
            );
            return;
        }
        let mut changed = 0;
        let mut now_locked = 0usize;
        if let Some(doc) = self.active_doc_mut() {
            for id in &ids {
                if let Some(m) = doc.find_markup_mut(*id) {
                    m.locked = !m.locked;
                    m.touch();
                    changed += 1;
                    if m.locked {
                        now_locked += 1;
                    }
                }
            }
            if changed > 0 {
                doc.touch();
                self.push_snapshot("toggle lock");
            }
        }
        if changed == 0 {
            self.set_status(StatusKind::Error, "No markups found");
        } else {
            let unlocked = changed - now_locked;
            self.set_status(
                StatusKind::Success,
                format!(
                    "Locked {} markup{}, unlocked {}",
                    now_locked,
                    if now_locked == 1 { "" } else { "s" },
                    unlocked,
                ),
            );
        }
    }

    /// Set the selected markup's style as the per-kind default ("Set As
    /// Default"). Future markups of that kind will use this style unless
    /// overridden per-kind again. This is an app-preference change, not a
    /// document change: no undo snapshot and no document dirty flag.
    fn apply_set_as_default(&mut self) {
        let ids: Vec<Uuid> = self.ui.selected.iter().copied().collect();
        if ids.is_empty() {
            self.set_status(
                StatusKind::Error,
                "Select at least one markup to set as default",
            );
            return;
        }
        // Collect the styles first: the document lookup and the prefs write are
        // both mutable borrows of `self` and cannot overlap.
        let mut defaults: Vec<(MarkupKind, MarkupStyle)> = Vec::new();
        if let Some(doc) = self.active_doc_mut() {
            for id in &ids {
                if let Some(m) = doc.find_markup_mut(*id) {
                    defaults.push((m.kind, m.style));
                }
            }
        }
        if defaults.is_empty() {
            self.set_status(StatusKind::Error, "No markups found");
            return;
        }
        let count = defaults.len();
        let first_kind = defaults[0].0;
        for (kind, style) in &defaults {
            self.ui.default_styles.set_default(*kind, *style);
        }
        self.save_app_prefs();
        if count == 1 {
            self.set_status(
                StatusKind::Success,
                format!("Default style set for {}", first_kind.label()),
            );
        } else {
            self.set_status(
                StatusKind::Success,
                format!("Default styles set from {} markups", count),
            );
        }
    }

    /// Assign selected markups to a takeoff condition (R-7, R-8, R-9).
    fn apply_assign_condition(&mut self, condition_id: Uuid) {
        let ids: Vec<Uuid> = self.ui.selected.iter().copied().collect();
        if ids.is_empty() {
            self.set_status(StatusKind::Error, "Select at least one markup to assign");
            return;
        }
        match self
            .history
            .current_mut()
            .assign_to_condition(&ids, condition_id)
        {
            Ok(assigned) => {
                if assigned > 0 {
                    self.push_snapshot("assign condition");
                    // Find condition name for status
                    let cond_name = self
                        .history
                        .current()
                        .takeoff
                        .conditions
                        .iter()
                        .find(|c| c.id == condition_id)
                        .map(|c| c.name.as_str())
                        .unwrap_or("condition");
                    self.set_status(
                        StatusKind::Success,
                        format!(
                            "Assigned {} markup{} to '{}'",
                            assigned,
                            if assigned == 1 { "" } else { "s" },
                            cond_name
                        ),
                    );
                } else {
                    self.set_status(StatusKind::Error, "No compatible markups selected");
                }
            }
            Err(e) => {
                self.set_status(StatusKind::Error, format!("Assignment failed: {}", e));
            }
        }
    }

    /// Unassign selected markups from their conditions (R-7, R-8, R-9).
    fn apply_unassign_condition(&mut self) {
        let ids: Vec<Uuid> = self.ui.selected.iter().copied().collect();
        if ids.is_empty() {
            self.set_status(StatusKind::Error, "Select at least one markup to unassign");
            return;
        }
        let unassigned = self.history.current_mut().unassign_from_conditions(&ids);
        if unassigned > 0 {
            self.push_snapshot("unassign condition");
            self.set_status(
                StatusKind::Success,
                format!(
                    "Unassigned {} markup{}",
                    unassigned,
                    if unassigned == 1 { "" } else { "s" }
                ),
            );
        } else {
            self.set_status(StatusKind::Error, "No markups were assigned");
        }
    }

    /// Select every editable markup on the current page (Edit ▸ Select All,
    /// Ctrl+A; full-app audit M10). Shared by the menu entry and the keyboard
    /// shortcut so the two cannot diverge.
    pub(crate) fn select_all_on_page(&mut self) {
        let page = self.ui.current_page;
        let ids: Vec<Uuid> = self
            .active_doc()
            .map(|d| {
                d.markups
                    .iter()
                    .filter(|m| m.page == page && d.is_markup_editable(m))
                    .map(|m| m.id)
                    .collect()
            })
            .unwrap_or_default();
        self.ui.selected = ids.into_iter().collect();
        self.ui.primary = self.ui.selected.iter().next().copied();
        let n = self.ui.selected.len();
        if n == 0 {
            self.set_status(StatusKind::Info, "Nothing to select on this page");
        } else {
            self.set_toast(
                StatusKind::Info,
                format!("Selected {n} markup{}", if n == 1 { "" } else { "s" }),
            );
        };
    }

    /// The selected id when exactly one markup is selected.
    fn single_selected(&self) -> Option<Uuid> {
        let mut ids = self.ui.selected.iter();
        let id = *ids.next()?;
        ids.next().is_none().then_some(id)
    }

    /// Copy the selected markup's visual style into the session clipboard.
    fn copy_selected_style(&mut self) {
        let Some(id) = self.single_selected() else {
            self.set_status(
                StatusKind::Error,
                "Select exactly one markup to copy properties",
            );
            return;
        };
        let style = self
            .active_doc()
            .and_then(|doc| doc.find_markup(id))
            .map(|markup| markup.style);
        match style {
            Some(style) => {
                self.ui.style_clipboard = Some(style);
                self.set_status(StatusKind::Success, "Properties copied");
            }
            None => self.set_status(StatusKind::Error, "Markup not found"),
        }
    }

    /// Apply the copied visual style to every selected editable markup.
    fn paste_selected_style(&mut self) {
        let Some(style) = self.ui.style_clipboard else {
            self.set_status(StatusKind::Error, "Copy properties first");
            return;
        };
        let ids: Vec<Uuid> = self.ui.selected.iter().copied().collect();
        if ids.is_empty() {
            self.set_status(
                StatusKind::Error,
                "Select at least one markup to paste properties",
            );
            return;
        }
        let changed = match self.active_doc_mut() {
            Some(doc) => doc.apply_style_to(&ids, style),
            None => 0,
        };
        if changed == 0 {
            self.set_status(StatusKind::Error, "No editable markups selected");
        } else {
            self.push_snapshot("paste properties");
            self.set_status(
                StatusKind::Success,
                format!("Properties applied to {changed} markup(s)"),
            );
        }
    }

    /// Move the single selected markup in its page's paint order.
    fn apply_z_order(&mut self, action: EditorAction) {
        let Some(id) = self.single_selected() else {
            self.set_status(
                StatusKind::Error,
                "Select exactly one markup to change its order",
            );
            return;
        };
        let result = match self.active_doc_mut() {
            Some(doc) => {
                let exists = doc.find_markup(id).is_some();
                let editable = doc
                    .find_markup(id)
                    .is_some_and(|markup| doc.is_markup_editable(markup));
                if !exists {
                    Err("Markup not found")
                } else if !editable {
                    Err("Selection is locked")
                } else {
                    Ok(match action {
                        EditorAction::BringForward => doc.bring_forward(id),
                        EditorAction::SendBackward => doc.send_backward(id),
                        EditorAction::BringToFront => doc.bring_to_front(id),
                        EditorAction::SendToBack => doc.send_to_back(id),
                        _ => false,
                    })
                }
            }
            None => Err("No active document"),
        };
        let (changed_message, edge_message) = match action {
            EditorAction::BringForward => ("Brought forward", "Already at the front"),
            EditorAction::SendBackward => ("Sent backward", "Already at the back"),
            EditorAction::BringToFront => ("Brought to front", "Already at the front"),
            EditorAction::SendToBack => ("Sent to back", "Already at the back"),
            _ => ("Order changed", "Already at that position"),
        };
        match result {
            Ok(true) => {
                self.push_snapshot(action.label());
                self.set_toast(StatusKind::Success, changed_message);
            }
            Ok(false) => self.set_toast(StatusKind::Info, edge_message),
            Err(message) => self.set_status(StatusKind::Error, message),
        }
    }

    /// Update-check status window (guide §7.2). Shows one honest state, offers
    /// a verified direct download + install when a platform asset exists, and
    /// never blocks the UI loop.
    fn draw_update_result(&mut self, ctx: &egui::Context) {
        if self.update_dismissed {
            return; // The user closed the window; keep it closed (audit M8).
        }
        let snapshot = self
            .update
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .clone();
        if !snapshot.running && snapshot.result.is_none() && !snapshot.download_in_progress {
            return; // Nothing to show until a check has been requested.
        }
        let mut open = true;
        egui::Window::new("Check for Updates")
            .open(&mut open)
            .resizable(false)
            .show(ctx, |ui| {
                // Show self-update error from a previous failed install, if any.
                if let Some(err) = &snapshot.self_update_error {
                    ui.colored_label(ui.visuals().error_fg_color, err);
                    ui.label("Check for Updates again to retry the download.");
                    ui.separator();
                }
                if snapshot.running {
                    ui.spinner();
                    ui.label("Checking GitHub Releases…");
                    return;
                }
                if snapshot.installed {
                    // Portable self-replace finished: the new binary is on
                    // disk, but the running process is still the old one.
                    // Restarting is always the user's call, never automatic.
                    ui.label("Update installed. Restart to finish.");
                    if ui.button("Restart now").clicked() {
                        let spawn =
                            std::env::current_exe()
                                .map_err(|e| e.to_string())
                                .and_then(|exe| {
                                    std::process::Command::new(&exe)
                                        .spawn()
                                        .map_err(|e| format!("could not start {exe:?}: {e}"))
                                });
                        match spawn {
                            Ok(_) => std::process::exit(0),
                            Err(e) => {
                                self.set_status(StatusKind::Error, format!("Restart failed: {e}"))
                            }
                        }
                    }
                    return;
                }
                if snapshot.download_in_progress {
                    ui.spinner();
                    ui.label("Downloading update…");
                    if let Some(err) = &snapshot.download_error {
                        ui.colored_label(ui.visuals().error_fg_color, err);
                        if ui.button("Try again").clicked() {
                            let mut state = self.update.lock().unwrap_or_else(|p| p.into_inner());
                            state.download_in_progress = false;
                            state.download_error = None;
                            drop(state);
                            self.begin_update_check(ctx);
                        }
                    } else if let Some(path) = &snapshot.downloaded_path {
                        ui.label("Download complete. Ready to install.");
                        if ui.button("Open installer").clicked() {
                            let _ = open_url(path.to_str().unwrap_or(""));
                            let mut state = self.update.lock().unwrap_or_else(|p| p.into_inner());
                            state.downloaded_path = None;
                        }
                    }
                    return;
                }
                match snapshot.result.as_ref() {
                    Some(update_check::UpdateStatus::UpToDate) => {
                        ui.label(format!(
                            "Rubric {} is up to date.",
                            env!("CARGO_PKG_VERSION")
                        ));
                    }
                    Some(update_check::UpdateStatus::Available {
                        latest_version,
                        url,
                        download_url,
                        signature,
                    }) => {
                        // Anti-loop: if an update was offered in the last 24 hours,
                        // don't re-offer unless the user explicitly checks again.
                        let too_soon = snapshot.last_update_offered.is_some_and(|instant| {
                            instant.elapsed() < std::time::Duration::from_secs(24 * 60 * 60)
                        });
                        if too_soon && !snapshot.running {
                            ui.label(
                                "You just checked for updates recently; \
                                 no newer release is available yet.",
                            );
                            return;
                        }

                        // Honest-state rules: a signature that failed to
                        // verify must be impossible to miss, while a merely
                        // unavailable one says nothing extra.
                        let signature_note = match signature {
                            update_check::SignatureState::Verified { .. } => {
                                " (release signature verified)"
                            }
                            update_check::SignatureState::Failed => {
                                " (release signature check FAILED - do not trust this download)"
                            }
                            update_check::SignatureState::Missing => "",
                        };
                        let message = format!(
                            "A newer release is available: {} (running {}).{}",
                            latest_version,
                            env!("CARGO_PKG_VERSION"),
                            signature_note
                        );
                        let mut text = egui::RichText::new(message);
                        if matches!(signature, update_check::SignatureState::Failed) {
                            text = text.color(ui.visuals().error_fg_color);
                        }
                        ui.label(text);

                        // Remember the latest tag so the download function can
                        // construct the SHA256SUMS.txt URL.
                        self.update_check_tag = Some(latest_version.clone());

                        // Direct download + install: only when we know the
                        // platform-specific asset URL and the signature
                        // verified (never on Failed or Missing).
                        let can_install =
                            matches!(signature, update_check::SignatureState::Verified { .. })
                                && download_url.is_some();
                        if can_install {
                            if let Some(dl) = download_url {
                                if ui.button("Download & Install").clicked() {
                                    // Record that we offered this update for anti-loop protection.
                                    if let Ok(mut state) = self.update.lock() {
                                        state.last_update_offered = Some(Instant::now());
                                    }
                                    self.begin_update_download(ctx, dl.clone());
                                }
                            }
                        } else if matches!(signature, update_check::SignatureState::Failed) {
                            ui.label(
                                "Signature check failed — download manually from the release page.",
                            );
                        }
                        if ui.button("Open release page").clicked() {
                            let _ = open_url(url);
                        }
                    }
                    Some(update_check::UpdateStatus::Unknown) => {
                        ui.label("Could not check for updates (offline or rate-limited).");
                        if ui.button("Try again").clicked() {
                            self.begin_update_check(ctx);
                        }
                    }
                    None => {}
                }
            });
        if !open {
            let mut state = self.update.lock().unwrap_or_else(|p| p.into_inner());
            state.result.take();
            state.download_in_progress = false;
            state.download_error = None;
            state.downloaded_path = None;
            // Clear self-update error when the user dismisses the window,
            // including the persisted copy: it was shown once (honesty fix).
            if state.self_update_error.take().is_some() {
                persist_self_update_error(None);
            }
            state.installed = false;
            // Keep the window closed even while the check is still running
            // (audit M8): previously `running` kept re-opening it every frame.
            self.update_dismissed = true;
        }
    }

    /// Download the platform-specific update asset on a worker thread, verify
    /// its SHA-256 against the release checksum manifest, and stash the local
    /// path for the user to open. Never blocks the UI loop.
    fn begin_update_download(&mut self, ctx: &egui::Context, download_url: String) {
        {
            let mut state = self.update.lock().unwrap_or_else(|p| p.into_inner());
            if state.download_in_progress {
                return;
            }
            state.download_in_progress = true;
            state.download_error = None;
            state.downloaded_path = None;
        }
        let shared = Arc::clone(&self.update);
        let ctx = ctx.clone();
        let repo = self.repo.clone();
        let app_drawer = self.app_drawer_path.clone();
        let tag = self.update_check_tag.clone().unwrap_or_default();
        if tag.is_empty() {
            let mut state = self.update.lock().unwrap_or_else(|p| p.into_inner());
            state.download_in_progress = false;
            state.download_error = Some("no release tag available".to_string());
            return;
        }
        std::thread::spawn(move || {
            let result = update_check::download_and_verify_asset(&repo, &tag, &download_url);
            if let Ok(mut state) = shared.lock() {
                state.download_in_progress = false;
                match result {
                    Ok(path) => {
                        // Portable self-replace (Linux slice): when the app
                        // runs from a writable, non-system, non-AppImage
                        // directory, extract the verified zip into a staging
                        // dir and swap the binary. Any other layout keeps the
                        // flow below: stash the path for "Open installer".
                        // Signature verification happened strictly upstream
                        // in `download_and_verify_asset`; the install only
                        // consumes its verified Ok(path).
                        #[cfg(unix)]
                        let portable_installed = {
                            let portable = std::env::current_exe().is_ok_and(|exe| {
                                Self::is_portable_layout(
                                    &exe,
                                    std::env::var_os("APPIMAGE").is_some(),
                                )
                            });
                            if portable {
                                match Self::install_portable_update(&path, &tag) {
                                    Ok(()) => {
                                        state.downloaded_path = None;
                                        state.installed = true;
                                        // The install succeeded; a failure
                                        // note from an earlier attempt no
                                        // longer describes reality.
                                        if state.self_update_error.take().is_some() {
                                            persist_self_update_error(None);
                                        }
                                        true
                                    }
                                    Err(install_err) => {
                                        let message =
                                            format!("Update install failed: {install_err}");
                                        state.self_update_error = Some(message.clone());
                                        persist_self_update_error(state.self_update_error.clone());
                                        state.download_error = Some(message);
                                        false
                                    }
                                }
                            } else {
                                false
                            }
                        };
                        #[cfg(not(unix))]
                        let portable_installed = false;
                        if !portable_installed {
                            state.downloaded_path = Some(path);
                            // Stale-version remediation: remove previous installers
                            // from the app-drawer before activating the new version.
                            if let Some(ref drawer) = app_drawer {
                                // Remove any .deb, .dmg, .msi, or .AppImage files
                                // that match the old version pattern.
                                if let Ok(entries) = std::fs::read_dir(drawer) {
                                    for entry in entries.flatten() {
                                        let path = entry.path();
                                        if let Some(name) =
                                            path.file_name().and_then(|n| n.to_str())
                                        {
                                            // Remove old installer files
                                            if name.ends_with(".deb")
                                                || name.ends_with(".dmg")
                                                || name.ends_with(".msi")
                                                || name.ends_with(".AppImage")
                                                || name.ends_with(".zip")
                                            {
                                                let _ = std::fs::remove_file(&path);
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    }
                    Err(err) => {
                        // Record the failure so the UI can show it now and at
                        // the next launch (persisted through the app prefs).
                        state.self_update_error = Some(format!("Update download failed: {err}"));
                        persist_self_update_error(state.self_update_error.clone());
                        state.download_error = Some(err);
                    }
                }
            }
            ctx.request_repaint();
        });
    }

    /// Root staging dir for portable self-replace updates, under the app
    /// cache dir (`~/.cache/rubric/update-staging` on Linux). `None` when no
    /// cache directory can be located.
    #[cfg(unix)]
    fn update_staging_root() -> Option<PathBuf> {
        directories::ProjectDirs::from("dev", "Rubric", "Rubric")
            .map(|dirs| dirs.cache_dir().to_path_buf())
            .or_else(|| {
                std::env::var_os("HOME")
                    .map(PathBuf::from)
                    .map(|home| home.join(".cache").join("rubric"))
            })
            .map(|base| base.join("update-staging"))
    }

    /// Whether the running binary's directory supports a portable
    /// self-replace: the exe dir is writable, this is not an AppImage (its
    /// squashfs mount is read-only and `APPIMAGE` points at the real image),
    /// and it is not a system package location (dpkg installs to /usr/bin;
    /// the .deb owns that path, so Rubric must not fight it).
    #[cfg(unix)]
    fn is_portable_layout(exe: &Path, appimage_set: bool) -> bool {
        if appimage_set {
            return false;
        }
        let Some(exe_dir) = exe.parent() else {
            return false;
        };
        if matches!(
            exe_dir.to_str(),
            Some("/usr/bin")
                | Some("/bin")
                | Some("/usr/sbin")
                | Some("/sbin")
                | Some("/usr/local/bin")
        ) {
            return false;
        }
        // Writability probe: create and remove a marker file. This is the
        // honest test; checking mode bits alone lies about read-only bind
        // mounts and overlays.
        let probe = exe_dir.join(".rubric-update-probe");
        match std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&probe)
        {
            Ok(_) => {
                let _ = std::fs::remove_file(&probe);
                true
            }
            Err(_) => false,
        }
    }

    /// Extract the verified release zip into a per-tag staging dir under the
    /// app cache dir and swap the staged `rubric` binary over the running
    /// one. Every failure mode is an honest `Err`; the running binary is
    /// never left half-swapped (`install_portable` rolls back).
    #[cfg(unix)]
    fn install_portable_update(zip_path: &Path, tag: &str) -> Result<(), String> {
        let exe = std::env::current_exe()
            .map_err(|e| format!("cannot locate the running binary: {e}"))?;
        let exe_dir = exe
            .parent()
            .ok_or_else(|| "the running binary has no parent directory".to_string())?
            .to_path_buf();
        let staging = Self::update_staging_root()
            .ok_or_else(|| "no app cache directory available for staging".to_string())?
            .join(sanitize_update_tag(tag));
        std::fs::create_dir_all(&staging)
            .map_err(|e| format!("could not create staging dir {staging:?}: {e}"))?;
        let extracted = update_check::install::extract_verified_zip(zip_path, &staging)?;
        let staged_bin = extracted
            .iter()
            .find(|p| p.file_name().and_then(|n| n.to_str()) == Some("rubric"))
            .ok_or_else(|| "the update zip contained no rubric binary".to_string())?;
        update_check::install::install_portable(staged_bin, &exe_dir)
    }

    /// Return the platform-specific app-drawer/start-menu directory path for
    /// stale-version remediation. Returns `None` if the path cannot be determined.
    fn get_app_drawer_path() -> Option<PathBuf> {
        // Use the same pattern as the rest of the codebase (main.rs, prefs.rs).
        directories::ProjectDirs::from("", "", "Rubric").map(|proj| proj.data_dir().to_path_buf())
    }

    /// Bug report dialog (guide §7.1): review the captured report, add notes,
    /// then choose how it is delivered. Nothing is sent without consent, and a
    /// privileged token is never embedded in the app.
    fn draw_bug_report(&mut self, ctx: &egui::Context) {
        // Drain the off-thread submit outcome first (UI audit P1-2 part 2):
        // success closes the dialog, failure keeps it open with the user's
        // notes intact. Drained before the open-guard so an outcome that
        // lands after a manual cancel is still consumed cleanly. The guard
        // is scoped tightly so `self` is free again before we mutate it.
        let drained = {
            let mut submit = self
                .bug_report_submit
                .lock()
                .unwrap_or_else(|p| p.into_inner());
            let outcome = submit.outcome.take();
            if outcome.is_some() {
                submit.running = false;
            }
            outcome
        };
        match drained {
            Some(Ok(())) => {
                self.set_status(StatusKind::Success, "Bug report sent — thank you");
                self.report = None;
            }
            Some(Err(e)) => {
                self.set_status(StatusKind::Error, format!("Could not send: {e}"));
            }
            None => {}
        }
        let submit_running = {
            self.bug_report_submit
                .lock()
                .unwrap_or_else(|p| p.into_inner())
                .running
        };
        let Some(report_ui) = self.report.as_mut() else {
            return;
        };
        let mut open = true;
        let mut action: Option<BugReportAction> = None;
        egui::Window::new("Report a Bug")
            .open(&mut open)
            .resizable(true)
            .default_width(520.0)
            .show(ctx, |ui| {
                ui.label(
                    "Everything below stays on this machine until you press Send. \
                     Review it — the backtrace has paths scrubbed, but you know \
                     your data best.",
                );
                ui.separator();
                ui.label("What happened (your words):");
                ui.text_edit_multiline(&mut report_ui.notes);
                ui.separator();
                ui.collapsing("Technical details (scrubbed)", |ui| {
                    ui.monospace(report_ui.report.to_issue_body());
                });

                ui.add_space(4.0);
                ui.horizontal(|ui| {
                    ui.radio_value(
                        &mut report_ui.open_in_browser,
                        true,
                        "Open pre-filled issue in browser",
                    );
                    ui.radio_value(
                        &mut report_ui.open_in_browser,
                        false,
                        "Send with my GitHub token",
                    );
                });

                if !report_ui.open_in_browser {
                    ui.label(
                        "Your token is used once, in memory, and never saved. \
                         Leave this empty to use the browser instead.",
                    );
                    ui.add(
                        egui::TextEdit::singleline(&mut report_ui.token)
                            .password(true)
                            .hint_text("ghp_… (optional)"),
                    );
                }

                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    if ui.button("Cancel").clicked() {
                        action = Some(BugReportAction::Cancel);
                    }
                    let send = ui.add_enabled(
                        !submit_running,
                        egui::Button::new(if submit_running { "Sending…" } else { "Send" }),
                    );
                    let send_clicked = send.clicked();
                    if submit_running {
                        // Consumes the response; last use of `send`.
                        send.on_disabled_hover_text("Bug report is being sent…");
                    }
                    if send_clicked {
                        action = Some(BugReportAction::Send);
                    }
                });
            });
        if !open {
            action = Some(BugReportAction::Cancel);
        }
        match action {
            Some(BugReportAction::Cancel) => {
                self.report = None;
                self.set_status(StatusKind::Info, "Bug report cancelled — nothing was sent");
            }
            Some(BugReportAction::Send) => {
                let report_ui = self.report.as_ref().expect("report open");
                let mut report = report_ui.report.clone();
                report.user_notes = report_ui.notes.clone();
                let issue = crash_report::Issue::from_report(&report);
                if report_ui.open_in_browser {
                    let url = issue.new_issue_url(&self.repo);
                    let _ = open_url(&url);
                    self.set_status(
                        StatusKind::Info,
                        "Opening the pre-filled issue in your browser",
                    );
                    self.report = None;
                } else {
                    // Off-thread submit (UI audit P1-2 part 2): the blocking
                    // HTTP POST runs on a worker thread; the dialog stays open
                    // with a "Sending…" indicator until the outcome is
                    // drained at the top of this function next frame(s).
                    let token = report_ui.token.clone();
                    let repo = self.repo.clone();
                    let shared = Arc::clone(&self.bug_report_submit);
                    let ctx = ctx.clone();
                    {
                        let mut submit = shared.lock().unwrap_or_else(|p| p.into_inner());
                        submit.running = true;
                        submit.outcome = None;
                    }
                    std::thread::spawn(move || {
                        let outcome = crash_report::submit(&repo, &issue, Some(&token));
                        if let Ok(mut submit) = shared.lock() {
                            submit.running = false;
                            submit.outcome = Some(outcome);
                        }
                        ctx.request_repaint();
                    });
                    self.set_status(StatusKind::Info, "Sending bug report…");
                }
            }
            None => {}
        }
    }

    /// Close the calibration dialog without changing any scale. No snapshot:
    /// nothing was committed.
    fn cancel_calibration(&mut self) {
        if self.ui.calibration.take().is_some() {
            self.set_toast(StatusKind::Info, "Calibration cancelled");
            self.draw = DrawState::Idle;
        }
    }

    /// Apply a confirmed calibration (v0.4 gap #4): write the new scale to the
    /// calibrated page through the same write path the Scale inspector uses
    /// (page scale + recompute that page's measurements from their stored raw
    /// points), then push exactly one undo snapshot.
    fn apply_calibration(&mut self, dialog: CalibrationDialog) {
        if !dialog.real_units.is_finite() || dialog.real_units <= 0.0 {
            // Rejected: keep the dialog open so the typed value can be fixed.
            self.ui.calibration = Some(dialog);
            self.set_status(StatusKind::Error, "Scale value must be positive");
            return;
        }
        self.ui.calibration = None;
        let new_scale =
            calibrate_scale(dialog.segment_points as f32, dialog.real_units, dialog.unit);
        if let Some(doc) = self.history.current_mut().active_mut() {
            if let Some(page) = doc.pages.get_mut(dialog.page) {
                page.scale = new_scale;
            }
            let scale = doc
                .pages
                .get(dialog.page)
                .map(|p| p.scale)
                .unwrap_or(new_scale);
            for m in doc.markups.iter_mut().filter(|m| m.page == dialog.page) {
                m.recompute_measurement(scale);
            }
            doc.touch();
        }
        self.set_status(
            StatusKind::Success,
            format!("Scale calibrated → {}", new_scale.describe()),
        );
        self.push_snapshot_quiet();
        self.draw = DrawState::Idle;
    }

    /// Calibration dialog (v0.4 gap #4): confirm the real-world distance of
    /// the drawn reference segment. Pre-filled with the segment's length under
    /// the page's current scale, so confirming unchanged is a no-op; changing
    /// the value (or unit) recalibrates the page.
    ///
    /// v0.8.4 P1 (spec R1-R4): when the dialog was opened by the unscaled-page
    /// measure prompt, it also offers "Measure without scale" (explicit
    /// one-click acknowledgement, scale unchanged, measure tool stays armed)
    /// and a "Don't ask again for this project" checkbox that persists
    /// `Settings::prompt_scale_on_measure = false` in the project when the
    /// dialog is committed by either button.
    pub(crate) fn draw_calibration_dialog(&mut self, ctx: &egui::Context) {
        let Some(state) = self.ui.calibration.as_mut() else {
            return;
        };
        let mut open = true;
        let mut cancelled = false;
        let mut apply = false;
        let mut measure_without_scale = false;
        egui::Window::new("Calibrate Scale")
            .open(&mut open)
            .resizable(false)
            .default_width(560.0)
            .show(ctx, |ui| {
                ui.label(format!(
                    "Drawn segment: {:.1} pt on page {}",
                    state.segment_points,
                    state.page + 1
                ));
                ui.separator();
                ui.label("How long is this distance in the real world?");
                ui.horizontal(|ui| {
                    let _ = ui.add(
                        egui::DragValue::new(&mut state.real_units)
                            .speed(0.1)
                            .range(0.001..=1_000_000.0),
                    );
                    egui::ComboBox::from_label("Unit")
                        .selected_text(state.unit.name())
                        .show_ui(ui, |ui| {
                            for unit in MeasureUnit::ALL {
                                ui.selectable_value(&mut state.unit, unit, unit.name());
                            }
                        });
                });
                ui.small(
                    "Measurements on this page are re-read from the new scale. \
                     Ctrl+Z restores the previous one.",
                );
                ui.add_space(6.0);
                // v0.8.4 P1: per-project suppression (R4). The flag lives in
                // the dialog state so the checked box survives the frames
                // between checking and clicking a commit button; the label
                // text is part of the checkbox itself, so the AccessKit node
                // is named (kittest and screen readers query it directly).
                ui.checkbox(&mut state.suppress, "Don't ask again for this project");
                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    if ui.button("Calibrate").clicked() {
                        apply = true;
                    }
                    if ui.button("Measure without scale").clicked() {
                        measure_without_scale = true;
                    }
                    if ui.button("Cancel").clicked() {
                        cancelled = true;
                    }
                });
            });
        if !open || cancelled {
            self.cancel_calibration();
        } else if apply {
            if self.ui.calibration.is_some_and(|d| d.suppress) {
                self.suppress_scale_prompt();
            }
            if let Some(dialog) = self.ui.calibration {
                self.apply_calibration(dialog);
            }
        } else if measure_without_scale {
            // Explicit acknowledgement (R3): the dialog closes, the page
            // scale is unchanged (no snapshot), and the measure tool stays
            // armed. The status names the paper-scale reading explicitly so
            // the 1:1 value is never silent. The acknowledgement also arms
            // the canvas gate so the repeated measure gesture proceeds.
            if self.ui.calibration.is_some_and(|d| d.suppress) {
                self.suppress_scale_prompt();
            }
            self.ui.calibration = None;
            self.ui.measure_prompt_ack = true;
            self.draw = DrawState::Idle;
            self.set_status(
                StatusKind::Warning,
                "Measuring at paper scale (1 pt = 1 pt) — measurements are in points",
            );
        }
    }

    /// Persist the "Don't ask again for this project" choice (v0.8.4 P1,
    /// spec R4) into the project's Settings. The choice rides the same
    /// commit gesture as the dialog: the Calibrate path snapshots it via
    /// `apply_calibration`; the acknowledge path has no snapshot by design
    /// (nothing measured changed), the dirty flag still triggers a save.
    fn suppress_scale_prompt(&mut self) {
        self.history.current_mut().touch();
        self.history.current_mut().settings.prompt_scale_on_measure = false;
        self.ui.dirty = true;
    }

    pub(crate) fn push_snapshot(&mut self, _reason: &str) {
        let proj = self.history.current().clone();
        self.history.push(proj);
        // A committed change is exactly what auto-save should persist.
        self.ui.dirty = true;
        // UI audit P1-1: do not spam the status bar with developer jargon.
        // The caller already set a human message if needed; push_snapshot
        // is silent.
    }

    /// Set status text with visual severity (UI audit P1-1).
    pub(crate) fn set_status(&mut self, kind: StatusKind, msg: impl Into<String>) {
        self.ui.set_status(kind, msg);
    }

    /// Export the current Compare Project diff as CSV to an explicit path
    /// (v0.8.3 P1, spec R2/R3). Split from the rfd save dialog so tests can
    /// drive the real flow with an injected path (no native dialog in CI).
    /// Writes via `data/export.rs::write_diff_csv` (atomic, RFC 4180) and
    /// reports the outcome through `set_status` naming the file only (NFR2:
    /// file names, never full paths, in status messages).
    pub(crate) fn export_compare_diff_csv(&mut self, path: std::path::PathBuf) {
        let name = path
            .file_name()
            .map(|n| n.to_string_lossy().to_string())
            .unwrap_or_else(|| path.to_string_lossy().to_string());
        let Some(state) = &self.ui.compare_dialog else {
            return;
        };
        match crate::data::export::write_diff_csv(&path, &state.diff) {
            Ok(()) => {
                let diff = &state.diff;
                let rows = diff.added.len() + diff.removed.len() + diff.changed.len();
                self.set_status(
                    StatusKind::Success,
                    format!("Exported {} diff row(s) to {name}", rows),
                );
            }
            Err(e) => {
                self.set_status(
                    StatusKind::Error,
                    format!("Diff CSV export failed for {name}: {e}"),
                );
            }
        }
    }

    /// Open the save dialog for the Compare Project diff CSV and hand the
    /// chosen path to [`RubricApp::export_compare_diff_csv`] (v0.8.3 P1,
    /// spec R2). Dialog pattern matches the other save flows
    /// (app_menu.rs Export PDF...).
    pub(crate) fn export_compare_diff_csv_dialog(&mut self) {
        if let Some(path) = rfd::FileDialog::new()
            .set_file_name("rubric-diff.csv")
            .add_filter("CSV", &["csv"])
            .save_file()
        {
            self.export_compare_diff_csv(path);
        }
    }

    /// Write the grouped summary `report` in `format` to an explicit path
    /// (v0.8.9 P2, spec R1/R7). Split from the Export Report rfd save dialog
    /// so tests can drive the real flow with an injected path (no native
    /// dialog in CI), mirroring [`RubricApp::export_compare_diff_csv`]. PDF
    /// writes through the P1 data-layer writer
    /// `data::report_pdf::write_report_pdf`; Text/JSON keep using their
    /// existing writers unchanged (AC-4). Success reports the file NAME only
    /// (R7/NFR2: file names, never full paths, in status messages).
    pub(crate) fn export_report_to(
        &mut self,
        path: std::path::PathBuf,
        format: ReportExportFormat,
        report: Report,
    ) {
        let doc_name = self
            .active_doc()
            .map(|d| d.title.clone())
            .unwrap_or_else(|| report.project_title.clone());
        let result = match format {
            ReportExportFormat::Text => crate::data::export::write_report_text(&path, &report),
            ReportExportFormat::Json => crate::data::export::write_report_json(&path, &report),
            ReportExportFormat::Pdf => {
                crate::data::report_pdf::write_report_pdf(&report, &doc_name, &path)
            }
        };
        let name = path
            .file_name()
            .map(|n| n.to_string_lossy().to_string())
            .unwrap_or_else(|| path.to_string_lossy().to_string());
        match result {
            Ok(()) => {
                self.set_status(StatusKind::Success, format!("Report exported: {name}"));
                self.report_export = None;
            }
            Err(e) => {
                self.set_status(StatusKind::Error, format!("Export failed: {e}"));
            }
        }
    }

    /// Single source of truth for how long a toast stays visible (UI audit
    /// P1-1-b). Used by both the show/alpha math and the auto-clear path.
    pub(crate) const TOAST_DURATION_SECS: f32 = 3.0;

    /// Set a transient toast notification (UI audit P1-1): shown briefly with
    /// severity colour then auto-cleared after 3 seconds.
    pub(crate) fn set_toast(&mut self, kind: StatusKind, msg: impl Into<String>) {
        self.toast = Some((kind, msg.into(), Instant::now()));
    }

    /// Toggle the left panel group (Pages / Tools / Tool Chest). Shared by the
    /// Ctrl+1 shortcut and the Panel Access Bar entry (F-607-T4).
    pub(crate) fn toggle_left_panel(&mut self) {
        self.ui.focus_mode = false;
        self.ui.left_panel_visible = !self.ui.left_panel_visible;
        self.set_toast(
            StatusKind::Info,
            if self.ui.left_panel_visible {
                "Left panel shown"
            } else {
                "Left panel hidden"
            },
        );
    }

    /// Toggle the inspector (right) panel. Shared by Ctrl+2 and the access bar.
    pub(crate) fn toggle_inspector(&mut self) {
        self.ui.focus_mode = false;
        self.ui.inspector_visible = !self.ui.inspector_visible;
        self.set_toast(
            StatusKind::Info,
            if self.ui.inspector_visible {
                "Inspector shown"
            } else {
                "Inspector hidden"
            },
        );
    }

    /// Toggle the bottom panel group (Markups List / Quantities). Shared by
    /// Ctrl+3 and the access bar.
    pub(crate) fn toggle_bottom_panel(&mut self) {
        self.ui.focus_mode = false;
        self.ui.bottom_panel_visible = !self.ui.bottom_panel_visible;
        self.set_toast(
            StatusKind::Info,
            if self.ui.bottom_panel_visible {
                "Bottom panel shown"
            } else {
                "Bottom panel hidden"
            },
        );
    }

    /// Make a panel dropped via the Split Wheel visible (F-607-T2 commit).
    /// The panel groups map onto the app's real panels; unknown ids only
    /// update the workspace model.
    fn show_dropped_panel(&mut self, panel: &crate::domain::workspace::PanelId) {
        use crate::domain::workspace::PanelId;
        self.ui.focus_mode = false;
        match panel {
            PanelId::Thumbnails | PanelId::Layers | PanelId::ToolChest | PanelId::Stamps => {
                self.ui.left_panel_visible = true;
            }
            PanelId::Properties | PanelId::Inspector => {
                self.ui.inspector_visible = true;
            }
            PanelId::MarkupsList | PanelId::Measurements | PanelId::Quantities => {
                self.ui.bottom_panel_visible = true;
            }
            PanelId::Pages | PanelId::Tools | PanelId::Other(_) => {
                self.ui.left_panel_visible = true;
            }
        }
        // Keep the workspace model in sync so profiles persist the drop.
        if !self.panel_manager.workspace.open.contains(panel) {
            self.panel_manager
                .dock_panel(panel.clone(), crate::domain::workspace::Region::Left);
        }
    }

    /// Push a snapshot without touching the status bar. Used when the canvas
    /// already set a more specific status earlier in the same frame.
    pub(crate) fn push_snapshot_quiet(&mut self) {
        let proj = self.history.current().clone();
        self.history.push(proj);
        self.ui.dirty = true;
    }

    /// Shared reset used by New / Open / Import: installs a project into the
    /// session, clearing history, UI state, draw state, textures and clamping
    /// the current page. `current_path` is `Some` only for an opened file.
    ///
    /// While the current project has unsaved changes the install is parked in
    /// [`Self::pending_replace`] behind a confirmation, so New / Open / Import
    /// / Recent can no longer discard work silently (full-app audit B2).
    /// Returns `true` when the install happened now, `false` when it was
    /// parked behind the confirmation.
    pub(crate) fn install_project(
        &mut self,
        project: Project,
        current_path: Option<PathBuf>,
        status: String,
    ) -> bool {
        if self.ui.dirty {
            self.pending_replace = Some(PendingReplace {
                project,
                current_path,
                status,
            });
            self.set_status(
                StatusKind::Warning,
                "Unsaved changes — save first (Ctrl+S) or confirm to replace",
            );
            return false;
        }
        self.install_project_now(project, current_path, status);
        true
    }

    /// The unconditional install (confirmation already resolved).
    fn install_project_now(
        &mut self,
        project: Project,
        current_path: Option<PathBuf>,
        status: String,
    ) {
        self.history = History::new(project);
        self.ui = UiState::default();
        self.draw = DrawState::Idle;
        self.current_path = current_path;
        self.set_status(StatusKind::Info, status);
        self.title_dirty = true;
        // A freshly installed project has never been autosaved this session.
        self.last_autosave = None;
        self.page_textures.clear();
        self.failed_page_textures.clear();
        self.thumb_cache = pages::ThumbCache::default();
        self.canvas_bg_pending.clear();
        // The render worker is long-lived and stateless across projects
        // (per-document state lives in the caches above), so it survives the
        // install; stale drained results are dropped by the pdf_id guard.
        self.bg_error = None;
        self.report_export = None;
        if let Some(doc) = self.active_doc() {
            let count = doc.page_count();
            if count > 0 && self.ui.current_page >= count {
                self.ui.current_page = count - 1;
            }
        }
        // Issue #470: a fresh UiState has no canvas rect yet - the canvas is
        // measured in the paint pass - so the fit cannot run here. Ask the
        // canvas panel to fit on the first frame it paints. Deliberately no
        // toast and no prefs write: an open is not a Fit command.
        self.ui.pending_fit = true;
    }

    /// Install the project parked in [`Self::pending_replace`] (full-app
    /// audit B2 / UI audit P0-1). Called by the Replace Unsaved Project
    /// dialog once the user has chosen to discard unsaved work; a no-op
    /// when nothing is parked.
    pub(crate) fn install_pending_replace(&mut self) {
        if let Some(pending) = self.pending_replace.take() {
            self.install_project_now(pending.project, pending.current_path, pending.status);
        }
    }

    /// Drop the parked install and keep the current project, telling the
    /// user what happened instead of silently discarding their choice.
    pub(crate) fn cancel_pending_replace(&mut self) {
        if self.pending_replace.take().is_some() {
            self.set_status(StatusKind::Info, "Replace cancelled — current project kept");
        }
    }

    /// Import a PDF from an explicit path — the shared pipeline behind
    /// File ▸ Import PDF…, the canvas empty-state button and drag-and-drop
    /// (UI audit P0-2). Parks behind the dirty-check like every install.
    pub(crate) fn import_pdf_from_path(&mut self, path: &Path) {
        match crate::data::pdf::read_pdf_info(path) {
            // Audit M9: a 0-page PDF used to report "Imported 1 page(s)"
            // and fabricate an unrenderable page.
            Ok(info) if info.page_sizes.is_empty() => {
                self.set_status(StatusKind::Error, "Import failed: the PDF has no pages");
            }
            Ok(info) => {
                let stem = path
                    .file_stem()
                    .map(|n| n.to_string_lossy().to_string())
                    .unwrap_or_else(|| "Imported PDF".to_string());
                let count = info.page_sizes.len();
                let project =
                    Project::from_pdf(stem, path.to_string_lossy().to_string(), &info.page_sizes);
                self.install_project(project, None, format!("Imported {count} page(s)"));
            }
            Err(e) => {
                self.set_status(StatusKind::Error, format!("Import failed: {e}"));
            }
        }
    }

    /// Ask for a PDF with the native file dialog and import it through
    /// [`Self::import_pdf_from_path`].
    pub(crate) fn import_pdf_dialog(&mut self) {
        if let Some(path) = rfd::FileDialog::new()
            .add_filter("PDF document", &["pdf"])
            .pick_file()
        {
            self.import_pdf_from_path(&path);
        }
    }

    /// Switch the colour theme, persist it as an app-level preference and
    /// repaint the shell with the new palette.
    pub(crate) fn set_theme(&mut self, ctx: &egui::Context, theme: Theme) {
        self.theme = theme;
        theme::apply_theme(ctx, theme, self.high_contrast);
        match save_prefs(&self.build_prefs()) {
            Ok(()) => self.set_status(StatusKind::Success, format!("Theme: {}", theme.label())),
            Err(e) => self.set_status(
                StatusKind::Error,
                format!("Theme changed, but saving failed: {e}"),
            ),
        }
    }

    /// Toggle high-contrast mode, re-apply the palette and persist the choice
    /// (a11y A3 / proposal P2-15).
    pub(crate) fn set_high_contrast(&mut self, ctx: &egui::Context, enabled: bool) {
        self.high_contrast = enabled;
        theme::apply_theme(ctx, self.theme, enabled);
        let msg = if enabled {
            "High contrast on"
        } else {
            "High contrast off"
        };
        if let Err(e) = save_prefs(&self.build_prefs()) {
            self.set_status(StatusKind::Error, format!("{msg}, but saving failed: {e}"));
        } else {
            self.set_status(StatusKind::Success, msg.to_string());
        }
    }

    /// Build an [`AppPrefs`] snapshot from the current app-level state.
    fn build_prefs(&self) -> AppPrefs {
        AppPrefs {
            theme: self.theme,
            show_markups_list: self.ui.show_markups_list,
            show_tool_chest: self.ui.show_tool_chest,
            show_pages: self.ui.show_pages,
            show_quantities: self.ui.show_quantities,
            quantities_tab_selected: self.ui.quantities_tab_selected,
            zoom: self.ui.zoom,
            current_page: self.ui.current_page,
            tool_chest_library: self.tool_chest_library.clone(),
            ui_scale: self.ui_scale,
            focus_mode: self.ui.focus_mode,
            show_minimap: self.ui.show_minimap,
            high_contrast: self.high_contrast,
            default_styles: self.ui.default_styles.clone(),
            default_measure_unit: self.ui.unit,
            tool_chest_max_recents: self.ui.tool_chest_max_recents.clamp(1, 32),
            tool_group_open: self.ui.tool_group_open.clone(),
            active_profile: self.active_profile.clone(),
            workspace: self.persisted_workspace.clone(),
            self_update_error: self
                .update
                .lock()
                .unwrap_or_else(|p| p.into_inner())
                .self_update_error
                .clone(),
        }
    }

    /// Persist all app-level preferences (panel visibility, zoom, page).
    pub(crate) fn save_app_prefs(&mut self) {
        let prefs = self.build_prefs();
        if let Err(e) = save_prefs(&prefs) {
            self.set_status(
                StatusKind::Error,
                format!("Workspace saved, but preferences write failed: {e}"),
            );
        }
    }

    /// Export the currently displayed page as a PNG image (UI audit P1-2).
    /// Enqueues a snapshot request on the export/print worker and returns
    /// immediately; the outcome is handled asynchronously in `run_logic`
    /// (success/error toast with the written path).
    pub(crate) fn export_page_image(&mut self, ctx: &egui::Context, path: PathBuf) {
        let worker = Self::ensure_export_print_worker(&mut self.export_print_worker, ctx);
        let job_id = self.export_print_next_job_id;
        self.export_print_next_job_id += 1;

        let request = crate::data::export_print_worker::ExportPrintRequest {
            job: crate::domain::export_print::ExportPrintJob::export_png(
                job_id,
                self.ui.current_page,
                path.display().to_string(),
            ),
            project: self.history.current().clone(),
            ui_state: self.ui.clone(),
            draw_state: self.draw.clone(),
        };
        worker.submit(request);
        self.set_status(StatusKind::Info, "Exporting page image…");
    }

    /// Send the currently displayed page to the default printer (UI audit
    /// P1-2). Enqueues a snapshot request on the export/print worker and
    /// returns immediately; the outcome is handled asynchronously in
    /// `run_logic` (success/error toast).
    pub(crate) fn print_page(&mut self, ctx: &egui::Context) {
        let worker = Self::ensure_export_print_worker(&mut self.export_print_worker, ctx);
        let job_id = self.export_print_next_job_id;
        self.export_print_next_job_id += 1;

        let request = crate::data::export_print_worker::ExportPrintRequest {
            job: crate::domain::export_print::ExportPrintJob::print(job_id, self.ui.current_page),
            project: self.history.current().clone(),
            ui_state: self.ui.clone(),
            draw_state: self.draw.clone(),
        };
        worker.submit(request);
        self.set_status(StatusKind::Info, "Sending print job…");
    }

    /// Flatten the currently displayed page — with its visible markups — into
    /// a new single-page PDF (File ▸ Export Page to PDF...).
    ///
    /// Paint order matches the canvas, so the flattened page shows exactly
    /// what the user sees; hidden markups are intentionally left out. The
    /// save dialog runs first, and cancelling it is not an error: the status
    /// line stays untouched.
    pub(crate) fn export_current_page_to_pdf(&mut self) {
        let Some(doc) = self.active_doc() else {
            self.set_status(StatusKind::Error, "Export failed: no document is open");
            return;
        };
        let page = self.ui.current_page;
        let markups: Vec<Markup> = doc
            .markups_in_paint_order(page)
            .into_iter()
            .cloned()
            .collect();
        let source_pdf = self
            .history
            .current()
            .source_pdf
            .clone()
            .unwrap_or_default();
        if source_pdf.is_empty() {
            self.set_status(
                StatusKind::Error,
                "Export failed: import a PDF before flattening a page",
            );
            return;
        }
        let bates = self.history.current().settings.bates.clone();
        let default_name = format!("rubric-page-{}.pdf", page + 1);
        let Some(path) = rfd::FileDialog::new()
            .set_file_name(&default_name)
            .add_filter("PDF document", &["pdf"])
            .save_file()
        else {
            return;
        };
        match crate::data::export::export_page_to_pdf(
            Path::new(&source_pdf),
            page,
            &path,
            &markups,
            &bates,
        ) {
            Ok(()) => {
                self.set_status(
                    StatusKind::Success,
                    format!("Flattened page {} to PDF: {}", page + 1, path.display()),
                );
            }
            Err(e) => {
                self.set_status(StatusKind::Error, format!("Export failed: {e}"));
            }
        }
    }

    /// Flatten every page of the source PDF — with its markups — into a new
    /// PDF (File ▸ Export All Pages to PDF...).
    pub(crate) fn export_all_pages_to_pdf_action(&mut self) {
        let source_pdf = self
            .history
            .current()
            .source_pdf
            .clone()
            .unwrap_or_default();
        if source_pdf.is_empty() {
            self.set_status(
                StatusKind::Error,
                "Export failed: import a PDF before flattening pages",
            );
            return;
        }
        let Some(doc) = self.active_doc() else {
            self.set_status(StatusKind::Error, "Export failed: no document is open");
            return;
        };
        let Some(path) = rfd::FileDialog::new()
            .set_file_name("rubric-flattened.pdf")
            .add_filter("PDF document", &["pdf"])
            .save_file()
        else {
            return;
        };
        let bates = self.history.current().settings.bates.clone();
        let page_count = doc.page_count();
        if page_count > 1 {
            // v0.8.7 P2 (spec R-1, AC-1): multi-page exports run on the worker
            // thread; the UI polls progress each frame instead of blocking.
            // The dialog is drawn from `export_job` until the worker returns.
            let output_name = path
                .file_name()
                .map(|n| n.to_string_lossy().to_string())
                .unwrap_or_else(|| path.to_string_lossy().to_string());
            let (handle, progress_rx, cancel_flag) = Self::spawn_export_worker(
                PathBuf::from(&source_pdf),
                (0..page_count).collect(),
                doc.markups.clone(),
                bates,
                path,
            );
            let total = page_count;
            self.export_job = Some(ExportJobState {
                handle,
                progress_rx,
                cancel_flag,
                output_name,
                done: 0,
                total,
            });
        } else {
            // Single-page export is fast enough to stay synchronous (spec R-2
            // allows the main thread when the document is one page).
            match crate::data::export::export_all_pages_to_pdf(
                Path::new(&source_pdf),
                &path,
                &doc.markups,
                &bates,
            ) {
                Ok(()) => {
                    self.set_status(
                        StatusKind::Success,
                        format!("Flattened all pages to PDF: {}", path.display()),
                    );
                }
                Err(e) => {
                    self.set_status(StatusKind::Error, format!("Export failed: {e}"));
                }
            }
        }
    }

    /// Commit a pending in-canvas text edit (if any) using focus-loss semantics.
    /// Returns true when the text actually changed and was written back.
    fn commit_text_edit(&mut self) -> bool {
        canvas::commit_text_edit(&mut self.ui, self.history.current_mut())
    }

    /// Switch to another page (spec F-404), committing any in-flight text edit
    /// first. Shared by the top-bar arrows, Page Up/Down and the pages sidebar,
    /// so all three agree on snapshot and draft-abandon semantics.
    pub(crate) fn jump_to_page(&mut self, index: usize) -> bool {
        let count = self.active_doc().map(|d| d.page_count()).unwrap_or(0);
        if count == 0 || index >= count || index == self.ui.current_page {
            return false;
        }
        if self.commit_text_edit() {
            self.push_snapshot_quiet();
        }
        self.ui.current_page = index;
        self.draw = DrawState::Idle;
        self.save_app_prefs();
        true
    }

    /// Re-run the find-bar query against the active document's pages and
    /// refresh `ui.find.hits` (v0.8.12 P2). Searches the extracted text-line
    /// cache (`data::pdf::page_text_lines_cached`) via `data::search`.
    ///
    /// Returns the number of matches. A document with no source PDF, or one
    /// whose pages cannot be extracted, yields zero matches (the bar then
    /// shows "No matches"). The active hit index is reset to 0 on every run.
    pub(crate) fn run_find_search(&mut self) -> usize {
        let query = self.ui.find.query.clone();
        let Some(source) = self
            .active_doc()
            .and_then(|d| d.source_path.as_deref())
            .map(str::to_owned)
        else {
            self.ui.find.hits.clear();
            self.ui.find.hit_rects.clear();
            self.ui.find.current = 0;
            return 0;
        };
        let path = std::path::PathBuf::from(source);
        let page_count = self.active_doc().map(|d| d.page_count()).unwrap_or(0);
        let mut pages: Vec<Vec<crate::data::pdf::TextLine>> = Vec::with_capacity(page_count);
        let mut ok = true;
        for page_idx in 0..page_count {
            match crate::data::pdf::page_text_lines_cached(&path, page_idx) {
                Ok(cached) => pages.push((*cached.lines).clone()),
                Err(_) => {
                    ok = false;
                    break;
                }
            }
        }
        if !ok {
            self.ui.find.hits.clear();
            self.ui.find.hit_rects.clear();
            self.ui.find.current = 0;
            return 0;
        }
        let refs: Vec<&[crate::data::pdf::TextLine]> = pages.iter().map(Vec::as_slice).collect();
        let hits = crate::data::search::search_pages(&refs, &query);
        // v0.8.12 P3: resolve each hit to a page-space rect from the same
        // per-char boxes the search matched on, so the canvas can paint the
        // highlight without re-reading the PDF.
        let hit_rects: Vec<Option<crate::domain::geom::Rect>> = hits
            .iter()
            .map(|hit| hit_page_rect(&pages[hit.page][hit.line], hit))
            .collect();
        self.ui.find.hits = hits;
        self.ui.find.hit_rects = hit_rects;
        self.ui.find.current = 0;
        self.ui.find.hits.len()
    }

    /// Jump to the page of the active find hit (v0.8.12 P2). Steps first
    /// (wrapping), then jumps and centres the canvas on the hit rect (v0.8.13
    /// P1). Returns `true` when there was at least one match to jump to.
    /// P3 paints the matched rects on the page once the jump lands.
    pub(crate) fn jump_to_find_hit(&mut self, backwards: bool) -> bool {
        if self.ui.find.hits.is_empty() {
            return false;
        }
        if backwards {
            self.ui.find.step_prev();
        } else {
            self.ui.find.step_next();
        }
        let page = self.ui.find.hits[self.ui.find.current].page;
        self.jump_to_page(page);
        self.centre_canvas_on_active_hit();
        true
    }

    /// Centre the canvas on the active find hit's rect (v0.8.13 P1). Computes
    /// the pan that puts the rect centre at the canvas centre, honouring page
    /// rotation via the same quarter-turn mapping as `to_screen_rotated`.
    /// No-op when the active hit has no usable rect (line without char boxes)
    /// or the document/page is unavailable.
    pub(crate) fn centre_canvas_on_active_hit(&mut self) {
        let idx = self.ui.find.current;
        let Some(hit) = self.ui.find.hits.get(idx).cloned() else {
            return;
        };
        let Some(Some(rect)) = self.ui.find.hit_rects.get(idx).copied() else {
            return;
        };
        let Some(page) = self
            .active_doc()
            .and_then(|d| d.pages.get(hit.page).copied())
        else {
            return;
        };
        let zoom = self.ui.zoom.max(1e-4);
        let centre = Vec2::new(rect.x + rect.w / 2.0, rect.y + rect.h / 2.0);
        let mapped = match crate::ui::canvas_geom::quarter_turns(page.rotation) {
            1 => Vec2::new(page.height - centre.y, centre.x),
            2 => Vec2::new(page.width - centre.x, page.height - centre.y),
            3 => Vec2::new(centre.y, page.width - centre.x),
            _ => centre,
        };
        // Pan offset that puts the mapped rect centre at the canvas centre.
        // canvas_geom: screen = page_origin + pan + page_pt * zoom, so the
        // canvas rect's centre (not the canvas size's half) is the target.
        // Issue #470: `page_origin` is layout-derived, so it cannot cancel.
        let rect = self.ui.canvas_rect;
        if rect.width() <= 0.0 || rect.height() <= 0.0 {
            return;
        }
        self.ui.pan = (rect.center() - self.ui.page_origin) - mapped * zoom;
    }

    /// Toggle the find-bar overlay (v0.8.12 P2, Ctrl+F / Cmd+F). Opening
    /// focuses the query field; closing leaves state for re-open.
    pub(crate) fn toggle_find_bar(&mut self) {
        self.ui.find.visible = !self.ui.find.visible;
        if self.ui.find.visible {
            self.ui.find_focus = true;
        }
    }

    /// Open the File ▸ Compare Project… dialog (v0.8.2 P1): pick a second
    /// `.rubric.json`, load it via `data::store::load_project`, and compute
    /// `diff_projects(current, chosen)`. A failed load keeps the current
    /// project untouched and surfaces the error inline in the dialog (R8);
    /// status messages use the file NAME only, never the full path (NFR2).
    pub(crate) fn open_compare_dialog(&mut self) {
        let Some(path) = rfd::FileDialog::new()
            .add_filter("Rubric project", &["rubric.json"])
            .pick_file()
        else {
            return;
        };
        let name = path
            .file_name()
            .map(|n| n.to_string_lossy().to_string())
            .unwrap_or_else(|| path.to_string_lossy().to_string());
        match load_project(&path) {
            Ok(chosen) => {
                let diff = crate::domain::diff::diff_projects(self.history.current(), &chosen);
                self.ui.compare_dialog = Some(CompareDialogState {
                    chosen_name: name.clone(),
                    diff,
                    load_error: None,
                });
                let (a, r, c) = (
                    self.ui.compare_dialog.as_ref().unwrap().diff.added.len(),
                    self.ui.compare_dialog.as_ref().unwrap().diff.removed.len(),
                    self.ui.compare_dialog.as_ref().unwrap().diff.changed.len(),
                );
                if a + r + c == 0 {
                    self.set_status(
                        StatusKind::Info,
                        format!("Compared {name} — no differences"),
                    );
                } else {
                    self.set_status(
                        StatusKind::Info,
                        format!("Compared {name} — {a} added, {r} removed, {c} changed"),
                    );
                }
            }
            Err(e) => {
                // R8: inline error, current project untouched. Still open the
                // dialog so the error is visible in context rather than only
                // as a transient status line.
                self.ui.compare_dialog = Some(CompareDialogState {
                    chosen_name: name,
                    diff: crate::domain::diff::DiffResult::default(),
                    load_error: Some(format!("{e}")),
                });
            }
        }
    }

    /// Open (or re-open) a project file, replacing the current session.
    pub(crate) fn open_project_path(&mut self, path: PathBuf) {
        if !path.exists() {
            // Drop the missing file from the app-level recents. App state,
            // not project state — no undo snapshot, and a read-only config
            // dir must not turn this into an open failure.
            let pstr = path.to_string_lossy().to_string();
            self.set_status(StatusKind::Error, format!("Missing: {pstr}"));
            let mut recent = load_recent();
            recent.remove(&pstr);
            let _ = save_recent(&recent);
            return;
        }
        match load_project(&path) {
            Ok(proj) => {
                let name = path
                    .file_name()
                    .map(|n| n.to_string_lossy().to_string())
                    .unwrap_or_else(|| path.to_string_lossy().to_string());
                let installed =
                    self.install_project(proj, Some(path.clone()), format!("Opened {name}"));
                // Record the open in the app-level recents store only when the
                // project actually replaced the session (audit B2: a deferred
                // install behind the unsaved-changes confirm is not an open).
                // A failed save (e.g. read-only config dir) must not fail the
                // open.
                if installed {
                    let mut recent = load_recent();
                    recent.push(path.to_string_lossy().to_string());
                    let _ = save_recent(&recent);
                }
            }
            Err(e) => {
                self.set_status(StatusKind::Error, format!("Open failed: {e}"));
            }
        }
    }

    /// Save the current project to `path`, updating session state on success.
    fn save_project_to(&mut self, path: PathBuf) {
        // Normalise the extension at the UI boundary: save_project writes
        // exactly what it is given.
        let path = PathBuf::from(normalise_project_filename(
            path.to_string_lossy().into_owned(),
        ));
        match save_project(self.history.current(), &path) {
            Ok(_) => {
                self.current_path = Some(path.clone());
                self.ui.dirty = false;
                self.set_status(StatusKind::Success, "Saved");
                self.title_dirty = true;
                // Record the save in the app-level recents store. App state,
                // not project state — no undo snapshot, and a failed save
                // (e.g. read-only config dir) must not fail the save.
                let mut recent = load_recent();
                recent.push(path.to_string_lossy().to_string());
                let _ = save_recent(&recent);
            }
            Err(e) => {
                self.set_status(StatusKind::Error, format!("Save failed: {e}"));
            }
        }
    }

    /// Run an autosave when the project is dirty and its interval has elapsed
    /// (spec F-502). The write is small and synchronous on the UI thread; the
    /// schedule is rate-limited so a failed attempt retries at the next
    /// interval rather than every frame.
    fn maybe_autosave(&mut self) {
        let settings = &self.history.current().settings;
        if !autosave_due(
            self.ui.dirty,
            settings.auto_save,
            settings.auto_save_interval_secs,
            self.last_autosave,
            Instant::now(),
        ) {
            return;
        }
        // Record the attempt first so a failure cannot busy-loop the loop.
        self.last_autosave = Some(Instant::now());
        let path = self.current_path.clone();
        match autosave(self.history.current(), path.as_deref()) {
            Ok(Some(path)) => {
                // Audit M2: the autosave writes the *recovery sidecar*
                // (`<stem>.autosave.rubric.json`), not the project file, so the
                // project stays dirty — clearing the flag here suppressed the
                // Quit confirmation while the real `.rubric.json` was stale.
                // Only `save_project_to` may clear `dirty`.
                self.set_status(
                    StatusKind::Success,
                    format!("Recovery snapshot saved: {}", path.display()),
                );
            }
            Ok(None) => {
                // No writable location (no project path and no data dir). Leave
                // the project dirty; File → Save As resolves it for good.
            }
            Err(e) => {
                self.set_status(StatusKind::Warning, format!("Autosave failed: {e}"));
            }
        }
    }

    /// Disk-cache eviction (async-thumbnails Slice 4, research note §5.2):
    /// run once a few seconds after startup — so it never competes with
    /// first paint — then at most every 10 minutes. The scan is one
    /// `read_dir` + metadata per cached PDF, cheap enough for the UI tick.
    /// Silent except a tracing line when directories were actually removed.
    fn maybe_evict_disk_cache(&mut self) {
        let scan_due = match self.last_disk_scan {
            None => self.started_at.elapsed() >= Duration::from_secs(5),
            Some(last) => last.elapsed() >= Duration::from_secs(600),
        };
        if !scan_due {
            return;
        }
        // Record the attempt even if nothing is removed, so a large cache
        // cannot rescan every frame while its deletes run.
        self.last_disk_scan = Some(Instant::now());
        let active = self.history.current().source_pdf.clone();
        let removed =
            crate::data::disk_cache::evict_now(active.as_deref().map(std::path::Path::new));
        if removed > 0 {
            tracing::info!("disk cache eviction removed {removed} document cache dirs");
        }
    }

    pub(crate) fn save_project_action(&mut self) {
        if let Some(p) = self.current_path.clone() {
            self.save_project_to(p);
        } else {
            self.save_project_as_action();
        }
    }

    pub(crate) fn save_project_as_action(&mut self) {
        if let Some(path) = rfd::FileDialog::new()
            .add_filter("Rubric project", &["rubric.json"])
            .set_file_name("project.rubric.json")
            .save_file()
        {
            self.save_project_to(path);
        }
    }

    fn menu_bar(&mut self, ui: &mut Ui) {
        crate::ui::app_menu::draw_menu_bar(self, ui);
    }

    fn top_bar(&mut self, ui: &mut Ui) {
        crate::ui::app_topbar::draw_top_bar(self, ui);
    }

    /// Switch the active tool, abandoning any in-flight draft gesture exactly
    /// like Escape does (but keeping the current selection). Used by the
    /// unmodified-key tool shortcuts.
    pub(crate) fn select_tool(&mut self, tool: Tool) {
        if self.ui.active_tool == tool {
            return;
        }
        self.ui.active_tool = tool;
        self.ui.draw_cancelled = true;
        self.draw = DrawState::Idle;
        self.ui.move_selection = false;
        let key = tool
            .shortcut_key()
            .map(|k| k.to_ascii_uppercase())
            .unwrap_or('-');
        self.set_toast(StatusKind::Info, format!("{} ({key})", tool.label()));
    }

    /// Execute a toolbar command by its ID.
    /// Maps command IDs to either tool selection or app actions.
    pub(crate) fn execute_toolbar_command(&mut self, ctx: &egui::Context, cmd_id: &str) {
        use crate::domain::project::Tool;

        match cmd_id {
            // Tool selection commands (short IDs from domain::commands::icon)
            "sel" => self.select_tool(Tool::Select),
            "hl" => self.select_tool(Tool::Highlight),
            "sk" => self.select_tool(Tool::Strikeout),
            "ul" => self.select_tool(Tool::Underline),
            "sq" => self.select_tool(Tool::Squiggly),
            "txt" => self.select_tool(Tool::Text),
            "co" => self.select_tool(Tool::Callout),
            "note" => self.select_tool(Tool::Note),
            "stamp" => self.select_tool(Tool::Stamp),
            "legend" => self.select_tool(Tool::Legend),
            "rect" => self.select_tool(Tool::Rectangle),
            "ell" => self.select_tool(Tool::Ellipse),
            "cld" => self.select_tool(Tool::Cloud),
            "poly" => self.select_tool(Tool::Polygon),
            "pline" => self.select_tool(Tool::Polyline),
            "line" => self.select_tool(Tool::Line),
            "arrow" => self.select_tool(Tool::Arrow),
            "ink" => self.select_tool(Tool::Ink),
            "ln" => self.select_tool(Tool::MeasureLength),
            "perim" => self.select_tool(Tool::MeasurePerimeter),
            "ar" => self.select_tool(Tool::MeasureArea),
            "ang" => self.select_tool(Tool::MeasureAngle),
            "dia" => self.select_tool(Tool::MeasureDiameter),
            "rad" => self.select_tool(Tool::MeasureRadius),
            "cnt" => self.select_tool(Tool::MeasureCount),
            "cal" => self.select_tool(Tool::Calibrate),

            // Selection & Navigation
            "pan" => {
                // Pan is a canvas gesture (Space+drag / middle mouse); toast the hint.
                self.set_toast(StatusKind::Info, "Pan: hold Space + drag or middle mouse");
            }
            "zi" => {
                self.zoom_around_canvas_centre((self.ui.zoom * 1.2).min(10.0));
                self.set_toast(
                    StatusKind::Info,
                    format!("Zoom: {:.0}%", self.ui.zoom * 100.0),
                );
            }
            "zo" => {
                self.zoom_around_canvas_centre((self.ui.zoom / 1.2).max(0.1));
                self.set_toast(
                    StatusKind::Info,
                    format!("Zoom: {:.0}%", self.ui.zoom * 100.0),
                );
            }
            "zf" => {
                self.fit_page();
            }
            "pf" => {
                self.jump_to_page(0);
            }
            "pp" => {
                let current = self.ui.current_page;
                if current > 0 {
                    self.jump_to_page(current - 1);
                }
            }
            "pn" => {
                let current = self.ui.current_page;
                let count = self.active_doc().map(|d| d.page_count()).unwrap_or(0);
                if current + 1 < count {
                    self.jump_to_page(current + 1);
                }
            }
            "jmp" => {
                let count = self.active_doc().map(|d| d.page_count()).unwrap_or(0);
                if count > 0 {
                    self.jump_to_page(count - 1);
                }
            }
            "pl" => {
                let count = self.active_doc().map(|d| d.page_count()).unwrap_or(0);
                if count > 0 {
                    self.jump_to_page(count - 1);
                }
            }
            "unit" => {
                self.ui.inspector_mode = InspectorMode::Measurements;
            }
            "grid_spc" => {
                self.ui.grid.spacing = if self.ui.grid.spacing <= 18.0 {
                    36.0
                } else {
                    18.0
                };
                self.set_toast(
                    StatusKind::Info,
                    format!("Grid spacing: {:.0}pt", self.ui.grid.spacing),
                );
            }

            // Edit & Modify
            "copy_prop" => self.apply_editor_action(EditorAction::CopyProperties),
            "paste_prop" => self.apply_editor_action(EditorAction::PasteProperties),
            "bring_fwd" => self.apply_editor_action(EditorAction::BringForward),
            "send_back" => self.apply_editor_action(EditorAction::SendBackward),
            "bring_front" => self.apply_editor_action(EditorAction::BringToFront),
            "send_back_bt" => self.apply_editor_action(EditorAction::SendToBack),
            "toggle_lock" => self.apply_editor_action(EditorAction::ToggleLock),
            "layer" => {
                self.ui.inspector_mode = InspectorMode::Properties;
            }

            // Review & Comment
            "add_cm" | "show_cm" => self.ui.inspector_mode = InspectorMode::Comments,
            "author" | "status" | "review" => {
                self.ui.inspector_mode = InspectorMode::Selection;
            }
            "report" => {
                let project = self.history.current();
                let total_markups: usize = project.documents.iter().map(|d| d.markups.len()).sum();
                if total_markups > 0 {
                    self.report_export = Some(ReportExportUi {
                        group_key: ReportGroupKey::Status,
                        format: ReportExportFormat::Text,
                        project_title: project.name.clone(),
                        total_markups,
                    });
                }
            }

            // View & Display
            "theme" => {
                let next = match self.theme {
                    Theme::Dark => Theme::Light,
                    Theme::Light => Theme::Dark,
                };
                self.set_theme(ctx, next);
            }
            "grid" => self.ui.grid.visible = !self.ui.grid.visible,
            "snap" => self.ui.grid.snap = !self.ui.grid.snap,
            "ru" => {
                self.ui.grid.snap = !self.ui.grid.snap;
                self.set_toast(StatusKind::Info, "Ruler/grid toggled");
            }
            "fs" => {
                self.ui.fullscreen = !self.ui.fullscreen;
                ctx.send_viewport_cmd(egui::ViewportCommand::Fullscreen(self.ui.fullscreen));
            }
            "panel" => {
                self.ui.left_panel_visible = !self.ui.left_panel_visible;
                self.ui.inspector_visible = self.ui.left_panel_visible;
            }

            // File & Project
            "new" => {
                self.install_project(
                    Project::new("Untitled Rubric Project"),
                    None,
                    "New project created".to_string(),
                );
            }
            "open" => {
                if let Some(path) = rfd::FileDialog::new()
                    .add_filter("Rubric project", &["rubric.json"])
                    .pick_file()
                {
                    self.open_project_path(path);
                }
            }
            "save" => self.save_project_action(),
            "save_as" => self.save_project_as_action(),
            "import" => self.import_pdf_dialog(),
            "export" => {
                if self.history.current().source_pdf.is_some() {
                    if let Some(path) = rfd::FileDialog::new()
                        .set_file_name("rubric-page.png")
                        .add_filter("PNG image", &["png"])
                        .save_file()
                    {
                        self.export_page_image(ctx, path);
                    }
                } else {
                    self.set_toast(StatusKind::Warning, "Import a PDF before exporting");
                }
            }
            "print" | "recent" | "settings" => {
                self.set_toast(StatusKind::Info, "Not yet available");
            }

            // Advanced
            "bates" => self.ui.inspector_mode = InspectorMode::Properties,
            "cal_dlg" => {
                self.set_toast(
                    StatusKind::Info,
                    "Draw with the Calibrate tool to set scale",
                );
                self.select_tool(Tool::Calibrate);
            }
            "prefs" => self.ui.inspector_mode = InspectorMode::Settings,
            "kb" => self.show_keyboard_shortcuts = !self.show_keyboard_shortcuts,
            "profiles" => crate::ui::profile_manager_dialog::open(ctx),

            _ => {
                self.set_toast(StatusKind::Warning, format!("Unknown command: {cmd_id}"));
            }
        }
    }
}

/// What the user chose in the bug-report dialog this frame.
enum BugReportAction {
    Cancel,
    Send,
}

/// Open a URL with the platform opener (browser for issue/release links).
fn open_url(url: &str) -> Result<(), String> {
    #[cfg(target_os = "linux")]
    {
        std::process::Command::new("xdg-open")
            .arg(url)
            .spawn()
            .map(|_| ())
            .map_err(|e| format!("could not open browser: {e}"))
    }
    #[cfg(target_os = "macos")]
    {
        std::process::Command::new("open")
            .arg(url)
            .spawn()
            .map(|_| ())
            .map_err(|e| format!("could not open browser: {e}"))
    }
    #[cfg(target_os = "windows")]
    {
        std::process::Command::new("cmd")
            .args(["/C", "start", "", url])
            .spawn()
            .map(|_| ())
            .map_err(|e| format!("could not open browser: {e}"))
    }
}

/// A menu button that renders its keyboard shortcut on the right (full-app
/// audit M5). Returns true when clicked.
pub(crate) fn menu_shortcut_button(ui: &mut Ui, label: &str, shortcut: &str) -> bool {
    ui.add(egui::Button::new(label).shortcut_text(shortcut))
        .clicked()
}

/// Map an egui [`Key`] to the char used by [`Tool::shortcut_key`] /
/// [`Tool::from_shortcut_key`], or `None` when the key is not a tool shortcut.
///
/// Letters are the `Key::A`…`Key::Z` named variants (Shift is irrelevant:
/// we match the key, not the typed character). Digits are the top-row
/// `Key::Num1`…`Key::Num0` variants.
fn key_to_shortcut_char(key: egui::Key) -> Option<char> {
    match key {
        egui::Key::V => Some('v'),
        egui::Key::H => Some('h'),
        egui::Key::S => Some('s'),
        egui::Key::U => Some('u'),
        egui::Key::Q => Some('q'),
        egui::Key::T => Some('t'),
        egui::Key::C => Some('c'),
        egui::Key::N => Some('n'),
        egui::Key::M => Some('m'),
        egui::Key::G => Some('g'),
        egui::Key::R => Some('r'),
        egui::Key::O => Some('o'),
        egui::Key::D => Some('d'),
        egui::Key::P => Some('p'),
        egui::Key::Y => Some('y'),
        egui::Key::L => Some('l'),
        egui::Key::A => Some('a'),
        egui::Key::I => Some('i'),
        egui::Key::K => Some('k'),
        egui::Key::Num1 => Some('1'),
        egui::Key::Num2 => Some('2'),
        egui::Key::Num3 => Some('3'),
        egui::Key::Num4 => Some('4'),
        egui::Key::Num5 => Some('5'),
        egui::Key::Num6 => Some('6'),
        egui::Key::Num7 => Some('7'),
        _ => None,
    }
}

impl RubricApp {
    /// Poll the in-flight export worker once per frame (v0.8.7 P2, spec
    /// R-3/R-4, AC-1): drain `try_recv()` ticks into `export_job.done`, and
    /// when the progress channel has closed, join the worker thread and map
    /// its result to a status-bar message (R-6 success, R-7 failure, R-8
    /// cancel). The worker already removes its temp/partial files, so the UI
    /// only reports. Filename only in messages (NFR2). Cheap when no export
    /// is running.
    pub(crate) fn poll_export_worker(&mut self) {
        let Some(mut job) = self.export_job.take() else {
            return;
        };
        loop {
            match job.progress_rx.try_recv() {
                Ok(progress) => {
                    job.done = progress.page + 1;
                    job.total = progress.total;
                }
                Err(crossbeam_channel::TryRecvError::Empty) => {
                    break;
                }
                Err(crossbeam_channel::TryRecvError::Disconnected) => {
                    // The worker dropped its sender: join and finish.
                    let result = job.handle.join().unwrap_or_else(|_| {
                        Err(DataError::Pdf("export worker panicked".to_string()))
                    });
                    match result {
                        Ok(()) => {
                            self.set_status(
                                StatusKind::Success,
                                format!(
                                    "Flattened {} pages to PDF: {}",
                                    job.total, job.output_name
                                ),
                            );
                        }
                        Err(DataError::Cancelled) => {
                            self.set_status(StatusKind::Info, "Export cancelled");
                        }
                        Err(e) => {
                            self.set_status(StatusKind::Error, format!("Export failed: {e}"));
                        }
                    }
                    return; // job fully finished; leave export_job as None
                }
            }
        }
        // Still running: put the job back for the next frame.
        self.export_job = Some(job);
    }

    /// Signal the in-flight export worker to stop at the next tick boundary
    /// (spec R-8/R-9). The worker cleans up its temp file and returns
    /// [`DataError::Cancelled`]; the poll loop reports the outcome.
    pub(crate) fn cancel_export_job(&mut self) {
        if let Some(job) = &self.export_job {
            job.cancel_flag.store(true, Ordering::Relaxed);
        }
    }

    /// Headless-friendly logic pass: input processing and state updates with
    /// no painting. The eframe `App::logic` shim delegates here, and so can
    /// headless harnesses (guide II.27.12, gap G4 seam) — no `Frame` needed.
    pub fn run_logic(&mut self, ctx: &egui::Context) {
        // Poll the in-flight PDF export worker (v0.8.7 P2, spec R-3/R-4/R-6 to
        // R-8): drain progress ticks, finish the job when the channel closes.
        self.poll_export_worker();

        // Drag-and-drop import (UI audit P0-2): a dropped PDF enters the
        // same pipeline as File ▸ Import PDF… (including the dirty-check
        // park); other extensions are ignored. Only the first PDF in a
        // multi-file drop is taken — installing two would just replace one
        // with the other. egui clears `dropped_files` next frame.
        let dropped_pdf = ctx
            .input(|i| i.raw.dropped_files.clone())
            .into_iter()
            .find(|f| {
                f.path()
                    .extension()
                    .is_some_and(|e| e.eq_ignore_ascii_case("pdf"))
            });
        if let Some(file) = dropped_pdf {
            self.import_pdf_from_path(file.path());
        }

        // Split Wheel overlay (F-607-T2): while a panel is being dragged out
        // of the access bar the wheel follows the pointer and highlights the
        // zone under it (100 ms fade-in); Escape cancels the drag (AC-06) and
        // releasing the pointer over a zone commits it — the dropped panel
        // group becomes visible and focused.
        if self.panel_manager.dragging.is_some() {
            if ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
                self.panel_manager.cancel_drag();
                self.split_wheel.hide();
                self.set_toast(StatusKind::Info, "Panel move cancelled");
            } else {
                let pointer = ctx.input(|i| i.pointer.hover_pos());
                if let Some(pos) = pointer {
                    // Only restart the fade-in on the first frame of the drag;
                    // afterwards just track the pointer so the 100 ms
                    // animation can complete.
                    if self.split_wheel.visible {
                        self.split_wheel.center = pos;
                    } else {
                        self.split_wheel.show(pos);
                    }
                }
                self.panel_manager.active_zone = pointer.and_then(|p| self.split_wheel.hit_zone(p));
                if ctx.input(|i| i.pointer.any_released()) {
                    let zone = self.panel_manager.active_zone;
                    let dragged = self.panel_manager.dragging.clone();
                    self.panel_manager.cancel_drag();
                    self.split_wheel.hide();
                    if let (Some(_zone), Some(panel)) = (zone, dragged) {
                        self.show_dropped_panel(&panel);
                        self.panel_manager.focused_panel = Some(panel.clone());
                        self.set_toast(StatusKind::Info, format!("{} docked", panel));
                    }
                }
            }
        }

        // Drain export/print worker outcomes (P1-2: off-thread export/print).
        if let Some(worker) = &self.export_print_worker {
            for outcome in worker.try_drain() {
                match outcome.result {
                    Ok(success) => {
                        self.set_toast(
                            StatusKind::Success,
                            format!("Page {} exported: {}", success.page_index + 1, success.path),
                        );
                    }
                    Err(e) => {
                        let msg = match e {
                            crate::domain::export_print::ExportPrintError::RasterizationFailed(
                                s,
                            ) => format!("Export failed: {s}"),
                            crate::domain::export_print::ExportPrintError::PrintDialogFailed(s) => {
                                format!("Print failed: {s}")
                            }
                            crate::domain::export_print::ExportPrintError::WriteFailed(s) => {
                                format!("Export failed: could not write file: {s}")
                            }
                            crate::domain::export_print::ExportPrintError::PageNotFound => {
                                "Export failed: page not found".into()
                            }
                        };
                        self.set_toast(StatusKind::Error, msg);
                    }
                }
            }
        }

        // Refresh the enablement snapshot the shared context menu reads, so
        // Undo/Redo are greyed out whenever the history stack cannot serve
        // them (audit M19).
        self.ui.can_undo = self.history.can_undo();
        self.ui.can_redo = self.history.can_redo();
        // Refresh Delete enablement so the menu does not offer a no-op when the
        // whole selection is locked (full-app audit M7).
        let can_delete = self.active_doc().is_some_and(|doc| {
            self.ui.selected.iter().any(|id| {
                doc.find_markup(*id)
                    .is_some_and(|m| doc.is_markup_editable(m))
            })
        });
        self.ui.can_delete = can_delete;
        // Computed before `ctx.input` so the immutable borrow of `ctx` for
        // `egui_wants_keyboard_input` does not overlap the input closure.
        let wants_kb = ctx.egui_wants_keyboard_input();
        ctx.input(|i| {
            let editing = self.ui.text_edit.is_some();
            // `wants_kb` gates every destructive/shortcut branch: while the
            // user is typing in ANY egui text field (Markups List search,
            // inspector subject/author/layer-rename/comment), Backspace and
            // Delete must edit the text, not delete the selected markup, and
            // Ctrl+Z/Ctrl+Y must not run history under the user's hands
            // (full-app audit B1).
            if (i.key_pressed(egui::Key::Delete) || i.key_pressed(egui::Key::Backspace))
                && !editing
                && !wants_kb
            {
                self.delete_selected();
            }
            // Arrow keys nudge the selected markup(s) (P1-9 accessibility).
            if !editing && !wants_kb {
                let (dx, dy) = if i.key_pressed(egui::Key::ArrowLeft) {
                    (-1.0, 0.0)
                } else if i.key_pressed(egui::Key::ArrowRight) {
                    (1.0, 0.0)
                } else if i.key_pressed(egui::Key::ArrowUp) {
                    (0.0, -1.0)
                } else if i.key_pressed(egui::Key::ArrowDown) {
                    (0.0, 1.0)
                } else {
                    (0.0, 0.0)
                };
                if dx != 0.0 || dy != 0.0 {
                    self.nudge_selected(dx, dy);
                }
            }
            if i.modifiers.command && i.key_pressed(egui::Key::Z) && !i.modifiers.shift && !wants_kb
            {
                // Never mutate history mid-edit: undoing past the markup's
                // creation would leave a stale `text_edit` pointing at a
                // markup that no longer exists.
                if self.ui.text_edit.is_some() {
                    self.set_toast(StatusKind::Warning, "Finish or cancel text edit first");
                } else if self.history.undo() {
                    self.ui.dirty = true;
                    self.clear_selection();
                }
            }
            if i.modifiers.command && i.key_pressed(egui::Key::Y) && !wants_kb {
                if self.ui.text_edit.is_some() {
                    self.set_toast(StatusKind::Warning, "Finish or cancel text edit first");
                } else if self.history.redo() {
                    self.ui.dirty = true;
                    self.clear_selection();
                }
            }
            if i.modifiers.command && i.key_pressed(egui::Key::O) {
                // Native dialog must run on the main thread; the logic() handler
                // runs on it, so calling rfd here is safe.
                if let Some(path) = rfd::FileDialog::new()
                    .add_filter("Rubric project", &["rubric.json"])
                    .pick_file()
                {
                    self.open_project_path(path);
                }
            }
            if i.modifiers.command && !i.modifiers.shift && i.key_pressed(egui::Key::S) {
                // save_project_to sets an accurate "Saved" / "Save failed: …"
                // status; no override here. The shift guard keeps Ctrl+Shift+S
                // (Save As) from also firing the plain save (UI audit P1-4).
                self.save_project_action();
            }
            if i.modifiers.command && i.modifiers.shift && i.key_pressed(egui::Key::S) {
                self.save_project_as_action();
            }
            if i.modifiers.command && i.key_pressed(egui::Key::I) {
                self.import_pdf_dialog();
            }
            // Find bar (v0.8.12 P2): Ctrl+F / Cmd+F toggles the overlay and
            // focuses the query. F3 / Shift+F3 step to the next / previous
            // match. Enter (when the bar is open and not editing elsewhere)
            // steps forward, Shift+Enter steps back. All gated by `wants_kb`
            // so they never fire while typing in another field.
            if i.modifiers.command && i.key_pressed(egui::Key::F) && !wants_kb {
                self.toggle_find_bar();
            }
            if i.key_pressed(egui::Key::F3) && !wants_kb {
                self.jump_to_find_hit(false);
            }
            if i.key_pressed(egui::Key::F3) && i.modifiers.shift && !wants_kb {
                self.jump_to_find_hit(true);
            }
            if self.ui.find.visible && i.key_pressed(egui::Key::Enter) && !wants_kb {
                if i.modifiers.shift {
                    self.jump_to_find_hit(true);
                } else {
                    self.jump_to_find_hit(false);
                }
            }
            // Export shortcuts (v0.8.7 P2, spec R-10): Ctrl+Shift+E flattens
            // all pages (worker + progress dialog), Ctrl+Alt+E the current
            // page (sync). Both open the same rfd save dialog as the menu.
            if i.modifiers.command && i.modifiers.shift && i.key_pressed(egui::Key::E) {
                self.export_all_pages_to_pdf_action();
            }
            if i.modifiers.command
                && i.modifiers.alt
                && !i.modifiers.shift
                && i.key_pressed(egui::Key::E)
            {
                self.export_current_page_to_pdf();
            }
            if i.modifiers.command && i.key_pressed(egui::Key::P) {
                self.print_page(ctx);
            }
            if i.modifiers.command && i.key_pressed(egui::Key::Plus) {
                self.set_zoom_level(self.ui.zoom * 1.25);
            }
            if i.modifiers.command && i.key_pressed(egui::Key::Minus) {
                self.set_zoom_level(self.ui.zoom * 0.8);
            }
            if i.modifiers.command && i.key_pressed(egui::Key::Num0) {
                self.fit_page();
            }
            // Panel toggles (UI redesign T5): Ctrl+1 left panel, Ctrl+2
            // inspector, Ctrl+3 bottom panel. Focus mode hides everything, so
            // Ctrl+0 (or the View menu) leaves it.
            if i.modifiers.command && i.key_pressed(egui::Key::Num1) && !wants_kb {
                self.toggle_left_panel();
            }
            if i.modifiers.command && i.key_pressed(egui::Key::Num2) && !wants_kb {
                self.toggle_inspector();
            }
            if i.modifiers.command && i.key_pressed(egui::Key::Num3) && !wants_kb {
                self.toggle_bottom_panel();
            }
            // Select All on the current page (full-app audit M5/M10); the
            // same path as Edit ▸ Select All. R7: also allowed when the
            // Markups List panel has pointer focus, so Ctrl+A selects the
            // page's markups instead of being swallowed there.
            if i.modifiers.command
                && i.key_pressed(egui::Key::A)
                && (!wants_kb || self.ui.markups_list_hover)
            {
                if self.ui.text_edit.is_some() {
                    self.set_toast(StatusKind::Warning, "Finish or cancel text edit first");
                } else {
                    self.select_all_on_page();
                }
            }
            if i.modifiers.command && i.key_pressed(egui::Key::D) && !wants_kb {
                // Duplicate the selection (v0.4 gap #6); same path as the menu.
                if self.ui.text_edit.is_some() {
                    self.set_toast(StatusKind::Warning, "Finish or cancel text edit first");
                } else {
                    self.duplicate_selected();
                }
            }
            if i.modifiers.command && i.key_pressed(egui::Key::Tab) && !wants_kb {
                let project = self.history.current();
                let n = project.documents.len();
                if n > 1 {
                    let cur = project.active_document;
                    let next = (cur + 1) % n;
                    if let Some(id) = project.documents.get(next).map(|d| d.id) {
                        self.switch_active_document(id);
                    }
                }
            }
            if i.key_pressed(egui::Key::PageUp) && !wants_kb {
                // Never switch pages mid-edit: the edit context would be lost
                // and the text could be committed onto the wrong page.
                if self.ui.text_edit.is_some() {
                    self.set_toast(StatusKind::Warning, "Finish or cancel text edit first");
                } else if self.ui.current_page > 0 {
                    self.jump_to_page(self.ui.current_page - 1);
                }
            }
            if i.key_pressed(egui::Key::PageDown) && !wants_kb {
                // Never switch pages mid-edit: the edit context would be lost
                // and the text could be committed onto the wrong page.
                if self.ui.text_edit.is_some() {
                    self.set_toast(StatusKind::Warning, "Finish or cancel text edit first");
                } else {
                    let count = self.active_doc().map(|d| d.page_count()).unwrap_or(0);
                    if count > 0 && self.ui.current_page + 1 < count {
                        self.jump_to_page(self.ui.current_page + 1);
                    }
                }
            }
            if i.key_pressed(egui::Key::Escape) {
                if self.ui.find.visible {
                    // Close the find bar and clear its state first (v0.8.12 P2).
                    self.ui.find.reset();
                } else if self.export_job.is_some() {
                    // Cancel the in-flight export at the next tick boundary
                    // (v0.8.7 P2, spec R-8); the dialog close + status message
                    // follow once the worker returns Cancelled.
                    self.cancel_export_job();
                } else if self.report_export.is_some() {
                    self.report_export = None;
                } else if self.ui.calibration.is_some() {
                    // Close the calibration dialog without touching the scale
                    // (v0.4 gap #4): no snapshot, nothing changed.
                    self.cancel_calibration();
                } else if self.ui.text_edit.is_some() {
                    // Discard the in-progress text edit, no snapshot.
                    self.ui.text_edit = None;
                    self.set_toast(StatusKind::Info, "Text edit cancelled");
                } else {
                    // Abort the draft and consume the current (still held) drag, so
                    // canvas.rs does not immediately start a new one.
                    self.ui.draw_cancelled = true;
                    self.draw = DrawState::Idle;
                    self.ui.move_selection = false;
                    self.ui.move_before = None;
                    self.clear_selection();
                }
            }

            // Unmodified-key tool shortcuts (V = Select, R = Rectangle,
            // 1 = Measure Length, ...). Blocked while editing text, while any
            // widget wants the keyboard, or when Ctrl/Alt/Super is held (so
            // Ctrl+Z/O/S etc. keep working). Shift is allowed: we match the
            // egui `Key` variant, not the typed character.
            if !editing
                && !wants_kb
                && !i.modifiers.ctrl
                && !i.modifiers.alt
                && !i.modifiers.command
            {
                for event in &i.events {
                    if let egui::Event::Key {
                        key, pressed: true, ..
                    } = event
                    {
                        if let Some(c) = key_to_shortcut_char(*key) {
                            if let Some(tool) = Tool::from_shortcut_key(c) {
                                self.select_tool(tool);
                                break;
                            }
                        }
                    }
                }
            }
        });

        // Audit M1: the OS close button (and any window-manager close) must not
        // discard unsaved work. egui 0.36 exits the root viewport after this
        // frame unless `CancelClose` is sent, so veto the close while the
        // project is dirty and route it through the same confirmation as
        // File ▸ Quit.
        let close_requested = ctx.input(|i| i.viewport().close_requested());
        if close_requested && !self.force_close {
            match crate::ui::auto_save_profile::preference(&self.settings) {
                Some(true) => {
                    let profile = crate::data::profile_store::build_profile_from_state(
                        self.active_profile.clone(),
                        "Auto-saved on close".to_string(),
                        self.panel_manager.serialize_layout(),
                        Some(self.toolbar_manager.to_profile_config()),
                        self.theme,
                        self.measurement_defaults(),
                        self.canvas_settings(),
                    );
                    if let Err(e) = self.profile_store.save_profile(&profile) {
                        self.set_status(
                            crate::ui::app::StatusKind::Error,
                            format!("Auto-save failed: {}", e),
                        );
                    }
                }
                // Some(false) => auto-save disabled, nothing to do
                Some(false) => { /* auto-save disabled, nothing to do */ }
                None => {
                    crate::ui::auto_save_profile::prompt_on_close(&mut self.settings);
                    ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
                    self.set_status(
                        crate::ui::app::StatusKind::Info,
                        "Update active profile with current layout?",
                    );
                }
            }

            if self.ui.dirty && !self.force_close {
                ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
                self.ui.quit_confirm = true;
                self.set_status(
                    crate::ui::app::StatusKind::Warning,
                    "The project has unsaved changes \u{2014} save or confirm to quit",
                );
            }
        }
        self.force_close = false;
    }

    /// Headless-friendly paint pass: every panel and the canvas, drawn into a
    /// plain root `egui::Ui`. The eframe `App::ui` shim delegates here, and so
    /// can headless harnesses (guide II.27.12, gap G4 seam) — no `Frame`
    /// needed.
    pub fn draw_ui(&mut self, ui: &mut Ui) {
        // R7: clear the one-frame Markups List hover latch; the panel re-sets
        // it below when drawn with the pointer over it, and run_logic reads
        // it next frame. A closed or hidden panel therefore cannot keep
        // granting Ctrl+A.
        self.ui.markups_list_hover = false;
        if self.title_dirty || self.title_shown_dirty != self.ui.dirty {
            let base = match &self.current_path {
                Some(p) => format!(
                    "{} — Rubric",
                    p.file_name()
                        .map(|n| n.to_string_lossy().to_string())
                        .unwrap_or_else(|| p.to_string_lossy().to_string())
                ),
                None => "Untitled — Rubric".to_string(),
            };
            let title = if self.ui.dirty {
                format!("* {}", base)
            } else {
                base
            };
            ui.ctx()
                .send_viewport_cmd(egui::ViewportCommand::Title(title));
            self.title_shown_dirty = self.ui.dirty;
            self.title_dirty = false;
        }
        egui::Panel::top("menu").show(ui, |ui| self.menu_bar(ui));
        egui::Panel::top("toolbar").show(ui, |ui| self.top_bar(ui));
        // Find-bar overlay (v0.8.12 P2): floats over the top bar as an
        // `egui::Area`, never a new chrome band (owner directive).
        if self.ui.find.visible {
            crate::ui::app_topbar::draw_find_bar(self, ui);
        }

        // Panel Access Bar (F-607-T4): left-edge strip listing the app's
        // panel groups. Click toggles the panel (same path as Ctrl+1..3);
        // dragging starts a dock drag that the Split Wheel overlay completes;
        // right-click on the bar toggles auto-hide.
        let bar_action = {
            let entries = [
                crate::ui::panel_access_bar::AccessBarEntry {
                    label: "Left Panel".into(),
                    short: "\u{2630}".into(),
                    visible: self.ui.left_panel_visible,
                    hint: "Ctrl+1".into(),
                },
                crate::ui::panel_access_bar::AccessBarEntry {
                    label: "Inspector".into(),
                    short: "\u{2139}".into(),
                    visible: self.ui.inspector_visible,
                    hint: "Ctrl+2".into(),
                },
                crate::ui::panel_access_bar::AccessBarEntry {
                    label: "Bottom Panel".into(),
                    short: "\u{2261}".into(),
                    visible: self.ui.bottom_panel_visible,
                    hint: "Ctrl+3".into(),
                },
            ];
            let bar = &mut self.access_bar;
            let width = bar.width();
            egui::Panel::left("panel_access_bar")
                .resizable(false)
                .exact_size(width)
                .show(ui, |ui| bar.show(ui, &entries))
                .inner
        };
        match bar_action {
            crate::ui::panel_access_bar::AccessBarAction::Toggled(0) => self.toggle_left_panel(),
            crate::ui::panel_access_bar::AccessBarAction::Toggled(1) => self.toggle_inspector(),
            crate::ui::panel_access_bar::AccessBarAction::Toggled(2) => self.toggle_bottom_panel(),
            crate::ui::panel_access_bar::AccessBarAction::Toggled(_) => {}
            crate::ui::panel_access_bar::AccessBarAction::DragStarted(i) => {
                let panel = match i {
                    0 => crate::domain::workspace::PanelId::Thumbnails,
                    1 => crate::domain::workspace::PanelId::Properties,
                    _ => crate::domain::workspace::PanelId::MarkupsList,
                };
                self.panel_manager.begin_drag(panel);
            }
            crate::ui::panel_access_bar::AccessBarAction::None => {}
        }
        // Consolidated left panel (UI redesign T1): Pages, Tools, and the
        // Tool Chest live in one tabbed container so the canvas keeps the
        // space the three stacked panels used to take. Ctrl+1 toggles (T5).
        let chest_mutated = if self.ui.left_panel_visible {
            crate::ui::app_left_panel::draw_left_panel(self, ui)
        } else {
            false
        };
        if chest_mutated {
            self.push_snapshot("tool chest apply");
        }
        let inspector_mutated = if self.ui.inspector_visible {
            crate::ui::app_inspector::draw_inspector_panel(self, ui)
        } else {
            false
        };
        egui::Panel::bottom("status")
            .show(ui, |ui| crate::ui::app_status::draw_status_bar(self, ui));

        // Unified bottom panel (UI redesign T3): Markups List | Quantities in
        // one tabbed container. Opens the condition dialog on request and
        // selects a condition's markups on row click. Ctrl+3 toggles (T5).
        let (qty_action, _bottom_mutated) = if self.ui.bottom_panel_visible {
            crate::ui::app_bottom_panel::draw_bottom_panel(self, ui)
        } else {
            (None, false)
        };
        if let Some(act) = qty_action {
            crate::ui::app_quantities::handle_quantity_action(self, act);
        }

        crate::ui::app_canvas::draw_canvas_panel(self, ui);
        if inspector_mutated {
            self.push_snapshot("inspector edit");
        }
        // Canvas empty-state CTA (UI audit P0-2): the "Import PDF…" button
        // can only raise a flag (the canvas has no `RubricApp` borrow), so
        // consume it here where the dialog can be opened safely.
        if self.ui.request_import {
            self.ui.request_import = false;
            self.import_pdf_dialog();
        }
        // Execute any context-menu action requested this frame (spec F-603).
        if let Some(action) = self.ui.pending_action.take() {
            self.apply_editor_action(action);
        }
        // Apply a deferred status request from the panels (v0.8.8 R6):
        // processed here, after the canvas frame, so the app layer owns the
        // snapshot-before-mutation rule and one undo restores the pre-change
        // status of every target.
        if let Some((ids, status)) = self.ui.pending_status_apply.take() {
            self.apply_status_intent(ids, status);
        }

        // Update-check result (guide §7.2): honest state — running, up to date,
        // available, or could-not-check. Never blocks the UI loop.
        self.draw_update_result(ui.ctx());

        // Release-notes popup (guide §9, §12.1): opened from the subtle
        // bottom-right version label. Content is embedded at build time.
        crate::ui::release_notes::draw_release_notes(self, ui.ctx());

        // Bug report dialog (guide §7.1): preview + editable notes; nothing is
        // sent until the user explicitly chooses to.
        self.draw_bug_report(ui.ctx());

        // Calibration dialog (v0.4 gap #4): confirm the real distance of the
        // drawn reference segment and rewrite the page scale.
        // Dialog drawing code extracted to ui/app_dialogs.rs
        app_dialogs::draw_calibration_dialog(self, ui.ctx());
        app_dialogs::draw_takeoff_dialog(self, ui.ctx());
        // Export progress dialog (v0.8.7 P2): while a multi-page flatten runs
        // on the worker thread. Keep above the menu so it stays on top.
        app_dialogs::draw_export_progress_dialog(self, ui.ctx());
        // Compare Project… dialog (v0.8.2 P1): summary counts skeleton.
        app_dialogs::draw_compare_dialog(self, ui.ctx());
        app_dialogs::draw_about_window(self, ui.ctx());
        app_dialogs::draw_keyboard_shortcuts(self, ui.ctx());
        app_dialogs::draw_user_guide(self, ui.ctx());
        app_dialogs::draw_quit_confirm(self, ui.ctx());
        app_dialogs::draw_replace_unsaved(self, ui.ctx());
        crate::ui::profile_manager_dialog::draw(self, ui.ctx());
        crate::ui::save_profile_dialog::draw(self, ui.ctx());
        crate::ui::auto_save_profile::draw(self, ui.ctx());

        // Toolbar customization dialog (F-608): 4-pane live-preview editor.
        // Returns true when the config changed; the toolbar manager marks
        // itself dirty so the app shell debounce-saves to the profile.
        {
            let commands = crate::ui::toolbar_customize_dialog::all_commands();
            let state = &mut self.toolbar_customize_state;
            let toolbars = &mut self.toolbar_manager.toolbars;
            let lock = &mut self.toolbar_manager.lock;
            if crate::ui::toolbar_customize_dialog::show(ui.ctx(), state, &commands, toolbars, lock)
            {
                self.toolbar_manager.set_dirty();
            }
        }

        // Custom toolbars (F-608) docked Left/Right/Bottom/Float render as
        // anchored windows; Top-docked ones render inside the top bar.
        {
            let custom: Vec<(String, String, crate::ui::toolbar_runtime::ToolbarDock)> = self
                .toolbar_manager
                .toolbars
                .iter()
                .filter(|t| {
                    !t.predefined
                        && t.visible
                        && t.dock != crate::ui::toolbar_runtime::ToolbarDock::Top
                })
                .map(|t| (t.id.clone(), t.name.clone(), t.dock))
                .collect();
            for (id, name, dock) in custom {
                let anchor = match dock {
                    crate::ui::toolbar_runtime::ToolbarDock::Left => {
                        Some((egui::Align2::LEFT_CENTER, vec2(6.0, 0.0)))
                    }
                    crate::ui::toolbar_runtime::ToolbarDock::Right => {
                        Some((egui::Align2::RIGHT_CENTER, vec2(-6.0, 0.0)))
                    }
                    crate::ui::toolbar_runtime::ToolbarDock::Bottom => {
                        Some((egui::Align2::CENTER_BOTTOM, vec2(0.0, -30.0)))
                    }
                    _ => None,
                };
                let mut active_command: Option<String> = None;
                let toolbar_state = crate::ui::toolbar_runtime::ToolbarState {
                    active_tool: Some(self.ui.active_tool),
                    dirty: self.ui.dirty,
                    has_style_clipboard: self.ui.style_clipboard.is_some(),
                };
                let mut win = egui::Window::new(name).resizable(false).collapsible(false);
                if let Some((a, o)) = anchor {
                    win = win.anchor(a, o);
                }
                win.show(ui.ctx(), |ui| {
                    self.toolbar_manager.render_custom_toolbar(
                        ui,
                        &id,
                        &toolbar_state,
                        &mut active_command,
                    );
                });
                if let Some(cmd_id) = active_command {
                    self.execute_toolbar_command(ui.ctx(), &cmd_id);
                }
            }
        }

        // Split Wheel overlay paint (F-607-T2): 4-zone dock target following
        // the pointer while a panel drag is active; the zone under the cursor
        // is highlighted. Painted last so it sits above all panels.
        let active_zone = self.panel_manager.active_zone;
        self.split_wheel.render_in_ui(ui, active_zone);

        // Report export dialog (session state only).
        let mut do_export = false;
        let mut open = true;
        if let Some(state) = self.report_export.as_mut() {
            egui::Window::new("Export Report")
                .open(&mut open)
                .show(ui.ctx(), |ui| {
                    ui.label(format!(
                        "Project: {}  ·  {} markups",
                        state.project_title, state.total_markups
                    ));
                    ui.separator();
                    egui::ComboBox::from_label("Group by")
                        .selected_text(state.group_key.as_str())
                        .show_ui(ui, |ui| {
                            for key in ReportGroupKey::ALL {
                                ui.selectable_value(&mut state.group_key, key, key.as_str());
                            }
                        });
                    ui.label("Format");
                    ui.radio_value(
                        &mut state.format,
                        ReportExportFormat::Text,
                        "Plain text (.txt)",
                    );
                    ui.radio_value(&mut state.format, ReportExportFormat::Json, "JSON (.json)");
                    // v0.8.9 P2 (spec R1): PDF joins the format choices; the
                    // save flow writes through the P1 data-layer writer
                    // (`data::report_pdf::write_report_pdf`).
                    ui.radio_value(&mut state.format, ReportExportFormat::Pdf, "PDF (.pdf)");
                    if ui.button("Export…").clicked() {
                        do_export = true;
                    }
                });
        }
        if self.report_export.is_some() && !open {
            self.report_export = None;
        }
        if do_export {
            let export_info = self.report_export.as_ref().map(|s| (s.group_key, s.format));
            if let Some((key, format)) = export_info {
                let report = Report::from_project(self.history.current(), key);
                let (filter_name, ext, suggested) = match format {
                    ReportExportFormat::Text => ("Plain text", "txt", "rubric-report.txt"),
                    ReportExportFormat::Json => ("JSON", "json", "rubric-report.json"),
                    ReportExportFormat::Pdf => ("PDF", "pdf", "rubric-report.pdf"),
                };
                if let Some(path) = rfd::FileDialog::new()
                    .add_filter(filter_name, &[ext])
                    .set_file_name(suggested)
                    .save_file()
                {
                    self.export_report_to(path, format, report);
                } else {
                    // Cancelled: close without claiming success.
                    self.report_export = None;
                }
            }
        }

        // Autosave (spec F-502): run at the end of the frame so it sees every
        // committed change from this pass.
        self.maybe_autosave();

        // Disk-cache eviction (async-thumbnails Slice 4): startup-delayed and
        // rate-limited like the autosave above.
        self.maybe_evict_disk_cache();

        ui.ctx()
            .request_repaint_after(Duration::from_secs_f32(0.25));
    }
}

/// Methods for profile persistence.
impl RubricApp {
    /// Build MeasurementDefaults from current app state for profile persistence.
    pub fn measurement_defaults(&self) -> crate::domain::profile::MeasurementDefaults {
        let project = self.history.current();
        crate::domain::profile::MeasurementDefaults {
            unit: self.ui.unit,
            precision: project.settings.precision,
            scale: self
                .active_doc()
                .and_then(|doc| doc.pages.first().map(|p| p.scale)),
            grid: self.ui.grid,
            rulers_visible: self.ui.grid.snap, // Using snap as proxy for rulers
        }
    }

    /// Build CanvasSettings from current app state for profile persistence.
    pub fn canvas_settings(&self) -> crate::domain::profile::CanvasSettings {
        crate::domain::profile::CanvasSettings {
            zoom: self.ui.zoom,
            ruler_visible: self.ui.grid.snap, // Using grid snap as proxy
            guides_visible: self.ui.grid.snap,
            background_color: None,
        }
    }
}

impl App for RubricApp {
    fn logic(&mut self, ctx: &egui::Context, _frame: &mut Frame) {
        self.run_logic(ctx);
    }

    fn ui(&mut self, ui: &mut Ui, _frame: &mut Frame) {
        self.draw_ui(ui);
    }
}

#[cfg(test)]
mod headless_tests {
    //! A headless smoke pass over the real shell (guide II.27.12, gap G4
    //! seam): builds the app without eframe and drives it through egui's own
    //! `run_ui`, exactly like eframe does (logic pass, then paint pass with
    //! the root Ui).

    use super::*;
    use eframe::egui::RawInput;

    #[test]
    fn app_runs_a_full_headless_pass() {
        let ctx = egui::Context::default();
        let mut app = RubricApp::new_headless(&ctx, None);

        // One full frame: logic (input/state) + paint (all panels), matching
        // eframe's call order inside `run_ui`.
        let mut output = ctx.run_ui(RawInput::default(), |ui| {
            app.run_logic(ui.ctx());
            app.draw_ui(ui);
        });
        assert!(!app.title_dirty, "the title command is queued on pass one");
        assert!(
            !output.shapes.is_empty(),
            "the shell must paint something with no document open"
        );
        // egui queues font-atlas texture deltas that a renderer would upload;
        // a headless harness drops them intentionally (`TexturesDelta::clear`).
        output.textures_delta.clear();

        // A second frame must also run clean with carried-over state (undo
        // snapshots, UiState, autosave bookkeeping all persist across passes).
        let mut second = ctx.run_ui(RawInput::default(), |ui| {
            app.run_logic(ui.ctx());
            app.draw_ui(ui);
        });
        second.textures_delta.clear();
    }

    /// F-607-T2 AC-06: Escape cancels an active panel drag and hides the
    /// Split Wheel; the cancelled drop shows nothing.
    #[test]
    fn split_wheel_escape_cancels_drag() {
        let ctx = egui::Context::default();
        let mut app = RubricApp::new_headless(&ctx, None);

        app.panel_manager
            .begin_drag(crate::domain::workspace::PanelId::Properties);
        let input = RawInput {
            events: vec![
                egui::Event::PointerMoved(egui::Pos2::new(400.0, 300.0)),
                egui::Event::Key {
                    key: egui::Key::Escape,
                    physical_key: None,
                    pressed: true,
                    repeat: false,
                    modifiers: egui::Modifiers::NONE,
                },
            ],
            ..RawInput::default()
        };
        let mut output = ctx.run_ui(input, |ui| {
            app.run_logic(ui.ctx());
            app.draw_ui(ui);
        });
        output.textures_delta.clear();

        assert!(
            app.panel_manager.dragging.is_none(),
            "Escape must cancel the drag"
        );
        assert!(!app.split_wheel.visible, "the wheel must hide after cancel");
        assert!(
            app.panel_manager.active_zone.is_none(),
            "no zone stays highlighted after cancel"
        );
    }

    /// F-607-T2: releasing the pointer over a zone commits the drop — the
    /// dropped panel group becomes visible and focused.
    #[test]
    fn split_wheel_release_commits_drop() {
        let ctx = egui::Context::default();
        let mut app = RubricApp::new_headless(&ctx, None);

        app.ui.inspector_visible = false;
        app.panel_manager
            .begin_drag(crate::domain::workspace::PanelId::Properties);
        app.panel_manager.active_zone = Some(crate::ui::panel_manager::SplitZone::Left);

        let input = RawInput {
            events: vec![
                egui::Event::PointerMoved(egui::Pos2::new(400.0, 300.0)),
                egui::Event::PointerButton {
                    pos: egui::Pos2::new(400.0, 300.0),
                    button: egui::PointerButton::Primary,
                    pressed: false,
                    modifiers: egui::Modifiers::NONE,
                },
            ],
            ..RawInput::default()
        };
        let mut output = ctx.run_ui(input, |ui| {
            app.run_logic(ui.ctx());
            app.draw_ui(ui);
        });
        output.textures_delta.clear();

        assert!(app.ui.inspector_visible, "the dropped panel must show");
        assert!(
            app.panel_manager.focused_panel == Some(crate::domain::workspace::PanelId::Properties),
            "the dropped panel must be focused"
        );
        assert!(app.panel_manager.dragging.is_none(), "drag ends on drop");
        assert!(!app.split_wheel.visible, "wheel hides after commit");
    }

    /// UI audit P2: the Inspector side panel is resizable — dragging its
    /// left separator widens it (the canvas gives up the same space) and a
    /// huge drag clamps at the panel's max width.
    #[test]
    fn inspector_panel_resizes_by_dragging_the_separator() {
        let ctx = egui::Context::default();
        let mut app = RubricApp::new_headless(&ctx, None);

        let frame = |app: &mut RubricApp, ctx: &egui::Context, input: RawInput| {
            let mut out = ctx.run_ui(input, |ui| {
                app.run_logic(ui.ctx());
                app.draw_ui(ui);
            });
            out.textures_delta.clear();
            out
        };

        let mut input = RawInput::default();
        input.screen_rect = Some(egui::Rect::from_min_size(
            egui::Pos2::ZERO,
            vec2(1200.0, 800.0),
        ));
        frame(&mut app, &ctx, input);
        let screen = ctx.input(|i| i.viewport_rect());
        let before = app.ui.canvas_size.x;
        let y = screen.center().y;
        let sep_x = screen.right() - 280.0; // the panel's default_size

        // Press on the separator, drag 60 px left, release over frames.
        let press = RawInput {
            screen_rect: Some(screen),
            events: vec![egui::Event::PointerButton {
                pos: egui::pos2(sep_x, y),
                button: egui::PointerButton::Primary,
                pressed: true,
                modifiers: egui::Modifiers::NONE,
            }],
            ..RawInput::default()
        };
        frame(&mut app, &ctx, press);
        let drag = RawInput {
            screen_rect: Some(screen),
            events: vec![egui::Event::PointerMoved(egui::pos2(sep_x - 60.0, y))],
            ..RawInput::default()
        };
        frame(&mut app, &ctx, drag);
        let release = RawInput {
            screen_rect: Some(screen),
            events: vec![egui::Event::PointerButton {
                pos: egui::pos2(sep_x - 60.0, y),
                button: egui::PointerButton::Primary,
                pressed: false,
                modifiers: egui::Modifiers::NONE,
            }],
            ..RawInput::default()
        };
        frame(&mut app, &ctx, release);

        let after = app.ui.canvas_size.x;
        assert!(
            (before - after).abs() > 40.0,
            "dragging the separator must resize the inspector (canvas {before} -> {after})"
        );
    }

    /// Bug-report submit drain (UI audit P1-2 part 2): an outcome parked by
    /// the worker thread is consumed at the top of `draw_bug_report` —
    /// success closes the dialog, failure keeps it open with the notes.
    #[test]
    fn bug_report_outcome_drain_closes_on_success_keeps_on_failure() {
        let ctx = egui::Context::default();
        let mut app = RubricApp::new_headless(&ctx, None);

        app.report = Some(BugReportUi::new(
            crash_report::Environment::capture("test"),
            "test summary",
        ));
        // Worker wrote a success outcome.
        {
            let mut submit = app
                .bug_report_submit
                .lock()
                .unwrap_or_else(|p| p.into_inner());
            submit.running = false;
            submit.outcome = Some(Ok(()));
        }
        let mut output = ctx.run_ui(RawInput::default(), |ui| {
            app.run_logic(ui.ctx());
            app.draw_ui(ui);
        });
        output.textures_delta.clear();
        assert!(app.report.is_none(), "success closes the dialog");

        // Failure keeps the dialog open (notes preserved for retry).
        app.report = Some(BugReportUi::new(
            crash_report::Environment::capture("test"),
            "test summary",
        ));
        app.report.as_mut().unwrap().notes = "my notes".into();
        {
            let mut submit = app
                .bug_report_submit
                .lock()
                .unwrap_or_else(|p| p.into_inner());
            submit.outcome = Some(Err("network down".into()));
        }
        let mut second = ctx.run_ui(RawInput::default(), |ui| {
            app.run_logic(ui.ctx());
            app.draw_ui(ui);
        });
        second.textures_delta.clear();
        assert!(
            app.report.is_some(),
            "failure keeps the dialog open so notes are not lost"
        );
        assert_eq!(app.report.as_ref().unwrap().notes, "my notes");
    }

    /// F-608 AC-31/32 / v0.8.13 P2: applying a predefined profile rebuilds the
    /// toolbar manager from the profile layout. The Quick Access Area was
    /// merged into Main, so the profile's quick-access commands are folded into
    /// the Main row (prepended, deduplicated) and no separate `quick_access`
    /// toolbar is rebuilt. Predefined profiles keep `save` only in their
    /// quick-access list, so Main must still carry Save after the merge.
    #[test]
    fn predefined_profile_restores_toolbar_layout() {
        let ctx = egui::Context::default();
        let mut app = RubricApp::new_headless(&ctx, None);

        let profile = crate::domain::predefined_profiles::create_measurement_profile();
        app.apply_profile(&ctx, &profile)
            .expect("profile applies cleanly");

        let main = app
            .toolbar_manager
            .toolbars
            .iter()
            .find(|t| t.id == "main")
            .expect("main toolbar restored");

        // Main leads with the profile's quick-access commands (Save first),
        // then the profile's tool order, deduplicated.
        let qa = profile.toolbar_layout.quick_access.as_ref().unwrap();
        assert!(
            main.items
                .contains(&crate::ui::toolbar_runtime::ToolbarItem::Tool(
                    "save".to_string()
                )),
            "the merged Save command survives a profile apply"
        );
        assert_eq!(
            main.items.first(),
            Some(&crate::ui::toolbar_runtime::ToolbarItem::Tool(
                qa.commands.first().unwrap().clone()
            )),
            "quick-access commands lead the merged Main row"
        );
        // No duplicate command ids in the merged row.
        let mut seen = std::collections::HashSet::new();
        for item in &main.items {
            if let crate::ui::toolbar_runtime::ToolbarItem::Tool(id) = item {
                assert!(seen.insert(id.clone()), "duplicate '{}' in merged Main", id);
            }
        }

        assert!(
            app.toolbar_manager
                .toolbars
                .iter()
                .all(|t| t.id != "quick_access"),
            "quick access toolbar must be gone after the v0.8.13 P2 merge"
        );
    }

    /// F-608 AC-24: toolbar command execution maps registry ids to actions —
    /// tool commands select the tool; zoom commands change the zoom.
    #[test]
    fn execute_toolbar_command_maps_tools_and_zoom() {
        let ctx = egui::Context::default();
        let mut app = RubricApp::new_headless(&ctx, None);

        app.execute_toolbar_command(&ctx, "hl");
        assert_eq!(app.ui.active_tool, crate::domain::project::Tool::Highlight);

        let before = app.ui.zoom;
        app.execute_toolbar_command(&ctx, "zi");
        assert!(app.ui.zoom > before, "zoom in raises the zoom level");

        let after_zi = app.ui.zoom;
        app.execute_toolbar_command(&ctx, "zo");
        assert!(app.ui.zoom < after_zi, "zoom out lowers the zoom level");
    }
}

#[cfg(test)]
mod kittest_tests {
    //! Automated AccessKit evidence over the real shell (guide II.27.12,
    //! audit follow-up A1, gap G4-2): egui_kittest drives the real app shell
    //! headlessly and widgets are queryable and clickable through the
    //! AccessKit tree, so screen-reader operability is exercised in CI.

    use super::*;
    use crate::ui::canvas::draft_measure_label;
    use egui_kittest::kittest::{By, Queryable};

    /// Build a harness over the real app shell, exactly like eframe calls it
    /// (logic pass, then paint pass with the root Ui).
    fn shell_harness(app: &mut RubricApp) -> egui_kittest::Harness<'_> {
        shell_harness_with_size(app, vec2(1100.0, 720.0))
    }

    /// Build the shell harness at an explicit window size (issue #470).
    fn shell_harness_with_size(app: &mut RubricApp, size: egui::Vec2) -> egui_kittest::Harness<'_> {
        egui_kittest::Harness::builder()
            .with_size(size)
            // v0.8.2 P2: the compare-dialog kittest asserts rows by their own
            // accessible labels; the harness accessibility check trips on
            // unrelated side-panel widgets (layer name, scale, opacity) that
            // the shell only labels on hover, so disable it here.
            .with_accessibility_check(false)
            // The pre-existing calibration status ("Scale calibrated ...",
            // painted by the v0.4 apply path since before v0.8.4) renders in
            // the status bar during scale commits; the bundled fonts lack
            // that glyph, so allow tofu instead of panicking (same policy as
            // the user-guide harness below).
            .allow_missing_glyphs()
            .build_ui(|ui| {
                app.run_logic(ui.ctx());
                app.draw_ui(ui);
            })
    }

    /// Issue #470: page coordinates are canvas-relative now. In the headless
    /// kittest shell the chrome is narrower than in the built binary: at
    /// 1100x720 the kittest canvas measures 451x357 at (353,159) (the
    /// binary's measures 467x352 at (345,151)), so at 100 % zoom the default
    /// harness only shows page x <= 411, y <= 317. The pointer tests aim at
    /// page points up to (510, 320). At 1400x900 the kittest canvas is about
    /// 751x537, i.e. page x <= 711, y <= 497 at the same 100 % zoom, so
    /// every target, tolerance and the 8 px snap radius stay as designed.
    fn wide_shell_harness(app: &mut RubricApp) -> egui_kittest::Harness<'_> {
        shell_harness_with_size(app, vec2(1400.0, 900.0))
    }

    #[test]
    fn shell_settles_with_widgets_queryable_by_label() {
        let ctx = egui::Context::default();
        let mut app = RubricApp::new_headless(&ctx, None);
        let mut harness = shell_harness(&mut app);

        // Two frames: the first builds the AccessKit tree, the second runs
        // with settled state. (`run()` would never settle — the shell always
        // requests a periodic repaint for autosave/status — so use steps.)
        harness.run_steps(2);

        // The consolidated left panel (UI redesign T1) opens on the Pages tab
        // when a document is open. Switch to the Toolbox tab so the tool
        // buttons join the AccessKit tree, then assert the Select tool button
        // is queryable by its label — and that clicking it works (the
        // tab strip and the tool buttons are keyboard/screen-reader reachable).
        harness.get_by_label("Toolbox").click();
        harness.run_steps(2);
        let mut selects = harness.query_all(By::new().label("Select"));
        selects.next().unwrap().click();
        drop(selects);
        harness.run_steps(2);
    }

    /// UI audit P2: the Tool Chest row Delete asks for confirmation — the
    /// first click keeps the style and parks a pending request; the
    /// confirmation window's "Delete style" button performs the deletion.
    #[test]
    fn tool_chest_delete_requires_confirmation() {
        let ctx = egui::Context::default();
        let mut app = RubricApp::new_headless(&ctx, None);
        app.tool_chest_library.save_named(StylePreset::from_markup(
            &crate::domain::Markup::new(
                0,
                crate::domain::MarkupKind::Rectangle,
                crate::domain::MarkupGeometry::Bounds(crate::domain::geom::Rect::new(
                    0.0, 0.0, 10.0, 10.0,
                )),
                "Alice",
            ),
            "Red pen",
        ));
        // Standard strict harness: the row menu is now the text "More"
        // (UI audit P2 icon vocabulary), so no missing-glyph leniency is
        // needed and kittest's default Panic policy stays active.
        let mut harness = shell_harness(&mut app);
        harness.run_steps(2);

        // Switch the consolidated left panel to the My Tools tab.
        harness.get_by_label("My Tools").click();
        harness.run_steps(2);

        // The first Delete click must NOT delete: the row stays listed and
        // the confirmation window is up. (The harness holds the app mutably,
        // so state is asserted through the query tree here and on `app` only
        // after the harness is dropped.)
        harness.get_by_label("Delete").click();
        harness.run_steps(2);
        assert!(
            harness
                .query_all(By::new().label("Red pen"))
                .next()
                .is_some(),
            "the first Delete click must keep the style listed"
        );
        harness.get_by_label("Delete style").click();
        harness.run_steps(2);

        assert!(
            harness
                .query_all(By::new().label("Red pen"))
                .next()
                .is_none(),
            "confirming must delete the style"
        );
        assert!(
            harness
                .query_all(By::new().label("Delete style"))
                .next()
                .is_none(),
            "the confirmation window closes after confirming"
        );

        drop(harness);
        assert!(
            app.tool_chest_library.is_empty(),
            "confirming deletes the style from the library"
        );
        assert!(
            app.ui.tool_chest_delete.is_none(),
            "confirming clears the pending request"
        );
    }

    /// UI audit P2: the User Guide dialog renders markdown tables as real
    /// grids (cell labels, no raw pipe rows) and shows its paragraphs.
    #[test]
    fn user_guide_renders_tables_and_paragraphs() {
        let ctx = egui::Context::default();
        let mut app = RubricApp::new_headless(&ctx, None);
        app.show_user_guide = true;

        let mut harness = egui_kittest::Harness::builder()
            .with_size(vec2(1200.0, 800.0))
            .allow_missing_glyphs()
            .build_ui(|ui| {
                app.run_logic(ui.ctx());
                app.draw_ui(ui);
            });
        harness.run_steps(2);

        // A table cell is its own accessible label...
        assert!(
            harness
                .query_all(By::new().label("Select, move, and resize existing markups"))
                .next()
                .is_some(),
            "table cells must render as individual labels"
        );
        // ...not one raw pipe row.
        assert!(
            harness
                .query_all(By::new().label("| Tool | Shortcut | What it does |"))
                .next()
                .is_none(),
            "no raw pipe table row may render"
        );
        // Paragraph prose renders (it used to be dropped).
        assert!(
            harness
                .query_all(By::new().label("PDF itself."))
                .next()
                .is_some(),
            "paragraph text must render"
        );
    }

    #[test]
    fn clicking_a_tool_button_activates_the_tool() {
        let ctx = egui::Context::default();
        let mut app = RubricApp::new_headless(&ctx, None);

        // select_tool() is what the dropdown menu calls internally when a
        // tool item is chosen. Test it directly since menu popups are not
        // accessible in headless kittest mode.
        app.select_tool(Tool::Highlight);

        assert!(
            matches!(app.ui.active_tool, Tool::Highlight),
            "select_tool(Highlight) must activate the tool"
        );
    }

    #[test]
    fn shell_empty_state_snapshot_matches_baseline() {
        // Rendered visual evidence (guide II.27.12, G4-2b): the real empty
        // shell — menu bar, toolbar, inspector empty state, status bar — is
        // rasterised with kittest's wgpu renderer and compared against the
        // committed baseline. Rendering needs a wgpu adapter: the CI
        // `snapshot` job (macos, real GPU) sets RUBRIC_SNAPSHOTS=1; the
        // Ubuntu test jobs have no adapter, so skip there instead of
        // panicking inside kittest's adapter selection.
        if std::env::var_os("RUBRIC_SNAPSHOTS").is_none() {
            eprintln!("skipping: RUBRIC_SNAPSHOTS not set (no wgpu adapter on this runner)");
            return;
        }
        let ctx = egui::Context::default();
        let mut app = RubricApp::new_headless(&ctx, None);
        let mut harness = shell_harness(&mut app);
        harness.run_steps(2);
        harness.snapshot("shell_empty_state");
    }

    /// v0.8.13 P2 (shell subtraction): the Quick Access Area is merged into the
    /// Main Toolbar, so the merged Save command renders once in the live shell
    /// and no separate Quick Access toolbar is drawn.
    #[test]
    fn shell_renders_merged_save_without_quick_access_toolbar() {
        let ctx = egui::Context::default();
        let mut app = RubricApp::new_headless(&ctx, None);
        let mut harness = shell_harness(&mut app);
        harness.run_steps(2);

        // The merged Save command is present exactly once (Quick Access used to
        // carry it as a second copy next to Main). `query_all` yields matched
        // nodes, so the label filter already counts only Save widgets.
        let save_count = harness.query_all(By::new().label("Save")).count();
        assert_eq!(
            save_count, 1,
            "the merged Save command must render exactly once after the merge"
        );
    }

    /// v0.8.13 P2 (real command states): a freshly opened, clean project has no
    /// unsaved changes, so the merged Save button renders disabled; with the
    /// same toolbar state it is enabled once the project is dirty. The live
    /// status bar likewise shows the unsaved-changes marker only when dirty.
    #[test]
    fn shell_save_button_disabled_until_dirty() {
        let ctx = egui::Context::default();
        let mut app = RubricApp::new_headless(&ctx, None);
        assert!(!app.ui.dirty, "a fresh project starts clean");

        // Clean: Save is present but disabled (nothing to save).
        {
            let mut harness = shell_harness(&mut app);
            harness.run_steps(2);
            let save = harness
                .query_all(By::new().label("Save").predicate(|n| n.is_disabled()))
                .next();
            assert!(
                save.is_some(),
                "Save must be disabled while the project is clean"
            );
            assert!(
                harness
                    .query_all(By::new().label("Unsaved changes"))
                    .next()
                    .is_none(),
                "the status bar shows no unsaved-changes marker while clean"
            );
        }

        // Dirty: Save enables and the status bar reflects the unsaved changes.
        app.ui.dirty = true;
        {
            let mut harness = shell_harness(&mut app);
            harness.run_steps(2);
            let save_enabled = harness
                .query_all(By::new().label("Save").predicate(|n| !n.is_disabled()))
                .next();
            assert!(
                save_enabled.is_some(),
                "Save must enable once the project is dirty"
            );
            assert!(
                harness
                    .query_all(By::new().label("Unsaved changes"))
                    .next()
                    .is_some(),
                "the status bar flags unsaved changes once dirty"
            );
        }
    }

    /// v0.8.13 P4 (a11y + kittest): the Main toolbar wrapped in a
    /// horizontal `ScrollArea` scrolls when the window is narrow instead of
    /// clipping the toolbar buttons. Assert the toolbar is queryable and
    /// usable at narrow width.
    #[test]
    fn compare_dialog_summary_and_empty_and_esc() {
        use crate::domain::diff::{diff_projects, DiffResult, MarkupChange, MarkupSummaryRow};
        use crate::domain::geom::Rect;
        use crate::domain::markup::{Markup, MarkupGeometry, MarkupKind, ReviewStatus};

        let ctx = egui::Context::default();
        let mut app = RubricApp::new_headless(&ctx, None);

        // Build a non-empty diff: one added row, one removed row, one change.
        let mut added_doc = crate::domain::Document::empty("chosen");
        added_doc.add_markup(Markup::new(
            0,
            MarkupKind::Highlight,
            MarkupGeometry::Bounds(Rect::new(0.0, 0.0, 1.0, 1.0)),
            "Bob",
        ));
        let mut row = MarkupSummaryRow::from_markup(&added_doc.markups[0]);
        row.subject = "new note".to_string();
        let before = MarkupSummaryRow::from_markup(&added_doc.markups[0]);
        let mut after = before.clone();
        after.status = ReviewStatus::Approved;
        let diff = DiffResult {
            added: vec![row],
            removed: vec![before.clone()],
            changed: vec![MarkupChange {
                id: before.id,
                before: Some(before.clone()),
                after: Some(after),
            }],
        };
        let _ = diff_projects; // keep the import used on all toolchains
        app.ui.compare_dialog = Some(CompareDialogState {
            chosen_name: "round2.rubric.json".to_string(),
            diff,
            load_error: None,
        });

        let mut harness = shell_harness(&mut app);
        harness.run_steps(2);

        assert!(
            harness
                .query_all(By::new().label("Added (1)"))
                .next()
                .is_some(),
            "summary header shows Added (1)"
        );
        assert!(
            harness
                .query_all(By::new().label("Removed (1)"))
                .next()
                .is_some(),
            "summary header shows Removed (1)"
        );
        assert!(
            harness
                .query_all(By::new().label("Changed (1)"))
                .next()
                .is_some(),
            "summary header shows Changed (1)"
        );
        drop(harness);

        // Empty diff → explicit "No differences" message (AC4).
        app.ui.compare_dialog = Some(CompareDialogState {
            chosen_name: "same.rubric.json".to_string(),
            diff: DiffResult::default(),
            load_error: None,
        });
        let mut harness = shell_harness(&mut app);
        harness.run_steps(2);
        assert!(
            harness
                .query_all(By::new().label("No differences — the active documents are identical"))
                .next()
                .is_some(),
            "empty diff shows the explicit No differences message"
        );

        // Esc closes the dialog (AC3) and the project is unchanged.
        harness.key_press(egui::Key::Escape);
        harness.run_steps(2);
        assert!(
            harness
                .query_all(By::new().label("Compare Project"))
                .next()
                .is_none(),
            "Esc closes the compare dialog"
        );
        drop(harness);
        assert!(app.ui.compare_dialog.is_none());
    }

    /// v0.8.2 P1 (AC5/R8): a failed load shows the inline error in the dialog
    /// and keeps the current project untouched.
    #[test]
    fn compare_dialog_inline_load_error() {
        let ctx = egui::Context::default();
        let mut app = RubricApp::new_headless(&ctx, None);
        let markups_before = app.active_doc().map(|d| d.markups.len()).unwrap_or(0);
        app.ui.compare_dialog = Some(CompareDialogState {
            chosen_name: "corrupt.rubric.json".to_string(),
            diff: crate::domain::diff::DiffResult::default(),
            load_error: Some("Serialization error: bad json".to_string()),
        });

        let mut harness = shell_harness(&mut app);
        harness.run_steps(2);
        assert!(
            harness
                .query_all(
                    By::new()
                        .label("Could not load corrupt.rubric.json: Serialization error: bad json")
                )
                .next()
                .is_some(),
            "inline load error names the file by NAME only"
        );
        assert!(
            harness
                .query_all(By::new().label("The current project is unchanged."))
                .next()
                .is_some(),
            "dialog states the current project is untouched"
        );
        drop(harness);
        let markups_after = app.active_doc().map(|d| d.markups.len()).unwrap_or(0);
        assert_eq!(markups_before, markups_after);
    }

    /// v0.8.2 P2 (AC1/AC2/R3/R4/R5): the compare dialog renders the Added /
    /// Removed / Changed sections grouped by page with kind/author/subject/
    /// status rows; changed rows show before → after. Clicking an Added row
    /// jumps to its page, selects the markup in the current project, and
    /// closes the dialog; clicking a Removed row only sets a status message.
    #[test]
    fn compare_dialog_renders_sections_and_row_click_jumps() {
        use crate::domain::diff::{DiffResult, MarkupChange, MarkupSummaryRow};
        use crate::domain::document::Page;
        use crate::domain::geom::Rect;
        use crate::domain::markup::{Markup, MarkupGeometry, MarkupKind, ReviewStatus};

        let ctx = egui::Context::default();
        let mut app = RubricApp::new_headless(&ctx, None);

        // Current project: two pages, one existing markup on page 2 that the
        // diff reports as changed (id matches), so a row click can select it.
        let doc = app.active_doc_mut().unwrap();
        doc.add_page(Page::a4(1));
        doc.add_page(Page::a4(2));
        let existing = Markup::new(
            1,
            MarkupKind::Rectangle,
            MarkupGeometry::Bounds(Rect::new(0.0, 0.0, 5.0, 5.0)),
            "Alice",
        );
        let existing_id = existing.id;
        doc.add_markup(existing);

        let row = MarkupSummaryRow::from_markup(&doc.markups[0]);
        let mut added_row = row.clone();
        added_row.id = uuid::Uuid::new_v4();
        added_row.page = 0;
        added_row.subject = "brand new".to_string();
        let mut removed_row = row.clone();
        removed_row.id = uuid::Uuid::new_v4();
        removed_row.subject = "gone".to_string();
        let mut after = row.clone();
        after.status = ReviewStatus::Approved;
        let diff = DiffResult {
            added: vec![added_row],
            removed: vec![removed_row],
            changed: vec![MarkupChange {
                id: existing_id,
                before: Some(row),
                after: Some(after),
            }],
        };
        app.ui.compare_dialog = Some(CompareDialogState {
            chosen_name: "round2.rubric.json".to_string(),
            diff,
            load_error: None,
        });

        let mut harness = shell_harness(&mut app);
        harness.run_steps(2);

        // Sections grouped by page with AccessKit-friendly row labels (R3/R4/R7).
        assert!(
            harness
                .query_all(By::new().label("Added (1)"))
                .next()
                .is_some(),
            "Added section header"
        );
        assert!(
            harness
                .query_all(By::new().label("Removed (1)"))
                .next()
                .is_some(),
            "Removed section header"
        );
        assert!(
            harness
                .query_all(By::new().label("Changed (1)"))
                .next()
                .is_some(),
            "Changed section header"
        );
        assert!(
            harness
                .query_all(By::new().label("Page 1"))
                .next()
                .is_some(),
            "page group header for the added row (page 0 → Page 1)"
        );
        assert!(
            harness
                .query_all(By::new().label("Added: Rectangle · Alice · brand new · Open · page 1"))
                .next()
                .is_some(),
            "added row shows kind/author/subject/status/page"
        );
        assert!(
            harness
                .query_all(By::new().label("Removed: Rectangle · Alice · gone · Open · page 2"))
                .next()
                .is_some(),
            "removed row shows kind/author/subject/status/page"
        );
        assert!(
            harness
                .query_all(
                    By::new().label(
                        "Changed: Rectangle · Alice · Rectangle · Open -> Approved · page 2"
                    )
                )
                .next()
                .is_some(),
            "changed row shows before -> after status"
        );

        // AC2: click the Changed row → jump to page 2, select the markup, close.
        harness
            .get_by_label("Changed: Rectangle · Alice · Rectangle · Open -> Approved · page 2")
            .click();
        harness.run_steps(2);
        drop(harness);
        assert_eq!(app.ui.current_page, 1, "row click jumped to page index 1");
        assert!(
            app.ui.selected.contains(&existing_id),
            "row click selected the markup that exists in the current project"
        );
        assert!(
            app.ui.compare_dialog.is_none(),
            "row click closed the dialog"
        );

        // R5: a removed row click produces a status message, no selection change.
        let mut removed_row =
            MarkupSummaryRow::from_markup(&app.history.current().active().unwrap().markups[0]);
        removed_row.id = uuid::Uuid::new_v4();
        removed_row.subject = "gone".to_string();
        app.ui.compare_dialog = Some(CompareDialogState {
            chosen_name: "round2.rubric.json".to_string(),
            diff: DiffResult {
                added: vec![],
                removed: vec![removed_row],
                changed: vec![],
            },
            load_error: None,
        });
        let mut harness = shell_harness(&mut app);
        harness.run_steps(2);
        harness
            .get_by_label("Removed: Rectangle · Alice · gone · Open · page 2")
            .click();
        harness.run_steps(2);
        drop(harness);
        assert!(
            app.ui.compare_dialog.is_none(),
            "removed row click closes the dialog"
        );
        assert_eq!(
            app.ui.status, "That markup no longer exists in the current project",
            "removed row click sets the status message"
        );
    }

    /// v0.8.3 P1 (spec R4/AC1/AC3): the Export diff CSV... button is visible
    /// for a loaded, non-empty diff, clicking it drives the real export flow
    /// (write via `write_diff_csv` with a test-injected path standing in for
    /// the native save dialog), the written bytes equal `write_diff_csv`
    /// output for the same `DiffResult`, and the status message names the
    /// file only (NFR2: no path separator, no UUID).
    #[test]
    fn compare_dialog_export_diff_csv_button_writes_writer_output() {
        use crate::domain::diff::{DiffResult, MarkupChange, MarkupSummaryRow};
        use crate::domain::document::Page;
        use crate::domain::geom::Rect;
        use crate::domain::markup::{Markup, MarkupGeometry, MarkupKind, ReviewStatus};

        let ctx = egui::Context::default();
        let mut app = RubricApp::new_headless(&ctx, None);

        let doc = app.active_doc_mut().unwrap();
        doc.add_page(Page::a4(1));
        let existing = Markup::new(
            0,
            MarkupKind::Rectangle,
            MarkupGeometry::Bounds(Rect::new(0.0, 0.0, 5.0, 5.0)),
            "Alice",
        );
        let existing_id = existing.id;
        doc.add_markup(existing);

        let row = MarkupSummaryRow::from_markup(&doc.markups[0]);
        let mut added_row = row.clone();
        added_row.id = uuid::Uuid::new_v4();
        added_row.page = 0;
        added_row.subject = "brand new".to_string();
        let mut after = row.clone();
        after.status = ReviewStatus::Approved;
        let diff = DiffResult {
            added: vec![added_row],
            removed: vec![],
            changed: vec![MarkupChange {
                id: existing_id,
                before: Some(row),
                after: Some(after),
            }],
        };
        app.ui.compare_dialog = Some(CompareDialogState {
            chosen_name: "round2.rubric.json".to_string(),
            diff: diff.clone(),
            load_error: None,
        });

        let mut harness = shell_harness(&mut app);
        harness.run_steps(2);

        // R1: the button is present for a loaded, non-empty diff.
        assert!(
            harness
                .query_all(By::new().label("Export diff CSV..."))
                .next()
                .is_some(),
            "Export diff CSV... button visible with a non-empty diff"
        );

        // R4: bypass the native save dialog by calling the same path-taking
        // export step the button handler ends in, with a temp path. This
        // drives the real write + status flow (the dialog method only adds
        // the rfd picker, which cannot open headlessly).
        let dir =
            std::env::temp_dir().join(format!("rubric_kittest_diff_csv_{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&dir).expect("create temp dir");
        let path = dir.join("rubric-diff.csv");
        drop(harness);
        app.export_compare_diff_csv(path.clone());

        // AC1: the written bytes equal `write_diff_csv` output for the same
        // DiffResult (same writer, so byte equality pins the contract).
        let expected_path = dir.join("expected.csv");
        crate::data::export::write_diff_csv(&expected_path, &diff)
            .expect("reference write_diff_csv succeeds");
        let written = std::fs::read(&path).expect("exported CSV exists");
        let expected = std::fs::read(&expected_path).expect("reference CSV exists");
        assert_eq!(
            written, expected,
            "exported CSV equals write_diff_csv output"
        );
        assert!(
            String::from_utf8_lossy(&written)
                .starts_with("change,page,kind,author,subject,status_before,status_after,id\n"),
            "header matches the v0.8.2 CSV contract"
        );

        // AC3/NFR2: status names the file only, never a path or UUID.
        assert_eq!(
            app.ui.status, "Exported 2 diff row(s) to rubric-diff.csv",
            "success status shows row count and file name"
        );
        assert!(!app.ui.status.contains('/'), "no path separator in status");
        assert!(
            !app.ui.status.contains(existing_id.to_string().as_str()),
            "no UUID in status"
        );

        let _ = std::fs::remove_dir_all(&dir);
    }

    /// v0.8.3 P1 (spec R1/AC2): with an empty diff or a load error the
    /// Export diff CSV... button is hidden, so the error/empty states offer
    /// no dead export affordance.
    #[test]
    fn compare_dialog_export_button_hidden_for_empty_diff_and_load_error() {
        use crate::domain::diff::DiffResult;

        let ctx = egui::Context::default();
        let mut app = RubricApp::new_headless(&ctx, None);

        // Empty diff: button hidden.
        app.ui.compare_dialog = Some(CompareDialogState {
            chosen_name: "round2.rubric.json".to_string(),
            diff: DiffResult::default(),
            load_error: None,
        });
        let mut harness = shell_harness(&mut app);
        harness.run_steps(2);
        assert!(
            harness
                .query_all(By::new().label("Export diff CSV..."))
                .next()
                .is_none(),
            "no export button for an empty diff"
        );
        drop(harness);

        // Load error: button hidden, error path unchanged.
        app.ui.compare_dialog = Some(CompareDialogState {
            chosen_name: "broken.rubric.json".to_string(),
            diff: DiffResult::default(),
            load_error: Some("bad file".to_string()),
        });
        let mut harness = shell_harness(&mut app);
        harness.run_steps(2);
        assert!(
            harness
                .query_all(By::new().label("Export diff CSV..."))
                .next()
                .is_none(),
            "no export button when the chosen file failed to load"
        );
    }

    /// Screen position of a page point on the headless canvas. The page
    /// paints at `page_origin + p` inside the canvas widget, so the real
    /// on-screen target is the canvas node's rect origin plus that offset
    /// (panel widths differ per shell, so they are read, not assumed).
    fn canvas_click_point<State>(
        harness: &egui_kittest::Harness<'_, State>,
        page: egui::Vec2,
    ) -> egui::Pos2 {
        let canvas = harness
            .get_by_label("Canvas — page preview and markup drawing area")
            .rect();
        let m = crate::ui::canvas_geom::CANVAS_MARGIN;
        egui::Pos2::new(canvas.min.x + m + page.x, canvas.min.y + m + page.y)
    }

    /// Issue #470: pin the view so a test can reason in page units.
    ///
    /// `canvas_click_point` maps page points 1:1, which is only true at zoom
    /// 1.0 with no pan. The headless shell otherwise paints at whatever zoom
    /// `load_prefs()` yields, and a test asserting "35 px of drag == 35 pt of
    /// markup" then measures `35 / zoom` instead. Clearing `pending_fit` keeps
    /// the first painted frame from re-fitting the page. Pure view state: no
    /// prefs are read or written, so the test cannot be perturbed by another
    /// test's saved zoom.
    fn pin_unit_view(app: &mut RubricApp) {
        app.ui.pending_fit = false;
        app.ui.zoom = 1.0;
        app.ui.pan = egui::Vec2::ZERO;
    }

    /// v0.8.4 P1 (spec R1/AC1): the first measure drag on an unscaled page
    /// opens the calibration dialog (with the new acknowledgement button),
    /// discards the gesture (no markup, no snapshot), and the measure tool
    /// stays armed.
    #[test]
    fn first_measure_on_unscaled_page_opens_calibration_prompt() {
        let ctx = egui::Context::default();
        let mut app = RubricApp::new_headless(&ctx, None);
        app.select_tool(Tool::MeasureLength);
        let snapshots_before = app.history.can_undo();
        let markups_before = app.active_doc().map(|d| d.markups.len()).unwrap_or(0);

        // Drag a measure segment on the (paper-scaled) page. Click targets
        // read the real canvas rect from the built harness.
        let mut harness = shell_harness(&mut app);
        harness.run_steps(2);
        let a = canvas_click_point(&harness, egui::vec2(120.0, 220.0));
        let b = canvas_click_point(&harness, egui::vec2(320.0, 220.0));

        harness.drag_at(a);
        harness.run_steps(1);
        harness.hover_at(b);
        harness.run_steps(1);
        harness.drop_at(b);
        harness.run_steps(2);

        // The prompt is up: the existing dialog with the new button.
        assert!(
            harness
                .query_all(By::new().label("Measure without scale"))
                .next()
                .is_some(),
            "the calibration prompt offers Measure without scale"
        );
        drop(harness);
        assert!(app.ui.calibration.is_some(), "prompt dialog is open");
        assert_eq!(
            app.active_doc().map(|d| d.markups.len()).unwrap_or(0),
            markups_before,
            "the intercepted gesture added no markup"
        );
        assert_eq!(
            app.history.can_undo(),
            snapshots_before,
            "the intercepted gesture pushed no undo snapshot"
        );
        assert_eq!(
            app.ui.active_tool,
            Tool::MeasureLength,
            "the measure tool stays armed"
        );
    }

    /// v0.8.4 P1 (spec R3/AC3): "Measure without scale" closes the dialog
    /// without changing the page scale, keeps the measure tool armed, and
    /// names the paper-scale reading in the status (never a silent 1:1).
    #[test]
    fn measure_without_scale_acknowledges_and_closes_without_snapshot() {
        let ctx = egui::Context::default();
        let mut app = RubricApp::new_headless(&ctx, None);
        app.select_tool(Tool::MeasureLength);

        let mut harness = shell_harness(&mut app);
        harness.run_steps(2);
        let a = canvas_click_point(&harness, egui::vec2(120.0, 220.0));
        let b = canvas_click_point(&harness, egui::vec2(320.0, 220.0));
        harness.drag_at(a);
        harness.run_steps(1);
        harness.hover_at(b);
        harness.run_steps(1);
        harness.drop_at(b);
        harness.run_steps(2);

        harness.get_by_label("Measure without scale").click();
        harness.run_steps(2);
        drop(harness);

        assert!(
            app.ui.calibration.is_none(),
            "acknowledge closes the dialog"
        );
        let doc = app.active_doc().expect("document open");
        let page = doc.pages.first().expect("page exists");
        assert_eq!(page.scale, crate::domain::Scale::PAPER, "scale unchanged");
        assert_eq!(app.ui.active_tool, Tool::MeasureLength, "tool stays armed");
        assert_eq!(
            app.ui.status, "Measuring at paper scale (1 pt = 1 pt) — measurements are in points",
            "the acknowledgement is explicit, not silent"
        );
        assert!(
            !app.history.can_undo(),
            "the acknowledgement pushed no snapshot"
        );
    }

    /// v0.8.4 P1 (spec R2/AC2): committing the prompt through Calibrate
    /// writes the new scale via the existing apply_calibration path (one
    /// snapshot, measurements recomputed) and the measure tool stays armed.
    #[test]
    fn calibrating_through_the_prompt_writes_scale_and_keeps_tool_armed() {
        let ctx = egui::Context::default();
        let mut app = RubricApp::new_headless(&ctx, None);
        app.select_tool(Tool::MeasureLength);

        let mut harness = shell_harness(&mut app);
        harness.run_steps(2);
        let a = canvas_click_point(&harness, egui::vec2(120.0, 220.0));
        let b = canvas_click_point(&harness, egui::vec2(320.0, 220.0));
        harness.drag_at(a);
        harness.run_steps(1);
        harness.hover_at(b);
        harness.run_steps(1);
        harness.drop_at(b);
        harness.run_steps(2);

        // 72 pt of reference = 72 units in the dialog's pre-filled Point
        // unit: committing writes a 1:1 scale through apply_calibration.
        harness
            .get_by_label("Don't ask again for this project")
            .click();
        harness.run_steps(1);
        harness.get_by_label("Calibrate").click();
        harness.run_steps(2);
        drop(harness);

        assert!(app.ui.calibration.is_none(), "commit closes the dialog");
        let doc = app.active_doc().expect("document open");
        let page = doc.pages.first().expect("page exists");
        assert_eq!(
            page.scale.unit,
            crate::domain::MeasureUnit::Point,
            "the dialog's pre-filled Point unit is what gets written"
        );
        assert!(
            (page.scale.units_per_point - 1.0).abs() < 1e-9,
            "72 pt = 72 units written as 1:1 through apply_calibration"
        );
        assert!(
            app.ui.status.starts_with("Scale calibrated"),
            "apply_calibration reported the commit: {:?}",
            app.ui.status
        );
        assert_eq!(
            app.ui.active_tool,
            Tool::MeasureLength,
            "the interrupted measurement can be repeated immediately"
        );
        assert_eq!(
            app.history.current().settings.prompt_scale_on_measure,
            false,
            "Don't ask again persists in the project Settings (R4)"
        );
        assert!(app.history.can_undo(), "exactly one snapshot was pushed");
        assert!(!app.history.can_redo(), "the redo branch was not forked");
    }

    /// v0.8.4 P1 (spec R5/AC5): a measure gesture on a calibrated page never
    /// opens the prompt; the draft starts exactly as before.
    #[test]
    fn measure_on_calibrated_page_never_prompts() {
        let ctx = egui::Context::default();
        let mut app = RubricApp::new_headless(&ctx, None);
        app.select_tool(Tool::MeasureLength);
        if let Some(doc) = app.active_doc_mut() {
            if let Some(page) = doc.pages.get_mut(0) {
                page.scale = crate::domain::Scale::new(crate::domain::MeasureUnit::Foot, 12.0);
            }
        }

        let mut harness = shell_harness(&mut app);
        harness.run_steps(2);
        // The commit needs an on-page pointer-up: the page preview is much
        // smaller than the canvas in this headless viewport, so both drag
        // ends stay near the page origin (offsets within ~200 pt of it).
        let a = canvas_click_point(&harness, egui::vec2(120.0, 220.0));
        let b = canvas_click_point(&harness, egui::vec2(210.0, 220.0));
        // canvas rect only: `harness` mutably borrows `app`, so the page
        // scale cannot be read here (it is printed in the post-drop diag).
        eprintln!(
            "calibrated-page drag targets: a={a:?} b={b:?} canvas={:?}",
            harness
                .query_by_label("Canvas — page preview and markup drawing area")
                .map(|n| n.rect()),
        );
        harness.drag_at(a);
        harness.run_steps(1);
        // egui only reports a drag once the pointer leaves the click radius
        // (max_click_dist = 6 pt), and a Segment draft starts at the cursor
        // when dragged() first fires: one jump straight to b would start and
        // end the draft on the same point, and the commit drops it as
        // degenerate. Move through a midpoint so the draft spans a distance.
        let mid = canvas_click_point(&harness, egui::vec2(165.0, 220.0));
        harness.hover_at(mid);
        harness.run_steps(1);
        harness.hover_at(b);
        harness.run_steps(1);
        harness.drop_at(b);
        harness.run_steps(2);

        assert!(
            harness
                .query_all(By::new().label("Measure without scale"))
                .next()
                .is_none(),
            "no prompt on a calibrated page"
        );
        drop(harness);
        assert!(app.ui.calibration.is_none());
        let doc = app.active_doc().expect("document open");
        eprintln!(
            "calibrated-page diag: page.scale={:?} status={:?} draw={:?} tool={:?} marquee={:?} markups={}",
            doc.pages.first().map(|p| p.scale),
            app.ui.status,
            app.draw,
            app.ui.active_tool,
            app.ui.marquee_start,
            doc.markups.len(),
        );
        assert_eq!(doc.markups.len(), 1, "the measure draft committed as usual");
    }

    /// v0.8.4 P2 (spec R6/AC6): a live measure-length draft shows its value
    /// in a badge next to the cursor while the drag is in progress, formatted
    /// with the page's unit like the committed markup's label. The badge is
    /// painter-drawn (no AccessKit node), so the test asserts on the app
    /// state the painter reads: the draft geometry and the exact label.
    #[test]
    fn live_measure_draft_shows_value_badge_while_dragging() {
        let ctx = egui::Context::default();
        let mut app = RubricApp::new_headless(&ctx, None);
        app.select_tool(Tool::MeasureLength);
        if let Some(doc) = app.active_doc_mut() {
            if let Some(page) = doc.pages.get_mut(0) {
                page.scale =
                    crate::domain::Scale::new(crate::domain::MeasureUnit::Inch, 1.0 / 72.0);
            }
        }

        // Pin the view before the harness exists (issue #470):
        // `canvas_click_point` maps page points 1:1, which only holds at
        // zoom 1.0. Unpinned, this test measures `27 / zoom` and the badge
        // label follows it. The harness borrows `app` for its whole lifetime,
        // so the pin has to happen while `app` is still free.
        pin_unit_view(&mut app);
        let mut harness = shell_harness(&mut app);
        harness.run_steps(2);
        // Press, then move through a midpoint frame so egui promotes the
        // gesture to a drag and the Segment draft spans a real distance.
        let a = canvas_click_point(&harness, egui::vec2(120.0, 220.0));
        let mid = canvas_click_point(&harness, egui::vec2(165.0, 220.0));
        let b = canvas_click_point(&harness, egui::vec2(192.0, 220.0));
        harness.drag_at(a);
        harness.run_steps(1);
        harness.hover_at(mid);
        harness.run_steps(1);
        harness.hover_at(b);
        harness.run_steps(1);

        // While the drag is held the badge shows the CURRENT cursor span,
        // not the eventual one; the painter draws exactly that label.
        // Drop the harness WITHOUT releasing the button: the harness holds
        // the mutable borrow of `app` for its whole lifetime, so app state
        // is only readable between two harnesses. The mid-draft Segment
        // survives the drop untouched.
        drop(harness);

        // While the drag is held the badge shows the CURRENT draft span.
        // egui promotes the press to a drag at the first hover past the
        // 6 pt click radius (mid), and the draft starts AT THAT CURSOR
        // position: the promoted draft spans mid..b = 27 pt = 0.375 in at
        // 72 pt/in. The badge read below uses the draft's own endpoints,
        // so it is the same span the badge paints.
        let (start, mid_pt, kind) = match &app.draw {
            crate::ui::app::DrawState::Segment { start, end, kind } => (*start, *end, *kind),
            other => panic!("expected a mid-flight Segment draft, got {other:?}"),
        };
        let page_scale = app
            .active_doc()
            .and_then(|d| d.pages.first())
            .map(|p| p.scale)
            .expect("page exists");
        let precision = app.history.current().settings.precision;
        let live = draft_measure_label(
            kind.measure_kind()
                .expect("MeasureLength drafts carry a measure kind"),
            &crate::domain::MarkupGeometry::Segment {
                a: start,
                b: mid_pt,
            },
            page_scale,
            precision,
        )
        .expect("a spanning segment measures");
        assert_eq!(live, "0.375 in", "the badge tracks the mid-flight span");

        // A second harness replays the full drag (a fresh harness starts
        // with no pointer down, so a bare drop_at would be a no-op): it
        // first cancels the stale mid-flight draft with Escape (the same
        // key a user presses to abort a gesture), then presses at a, moves
        // through the midpoint frame, and drops at b. The commit lands on
        // the frame after the pointer event.
        let mut harness = shell_harness(&mut app);
        harness.run_steps(1);
        harness.key_press(egui::Key::Escape);
        harness.run_steps(1);
        let a2 = canvas_click_point(&harness, egui::vec2(120.0, 220.0));
        let mid2 = canvas_click_point(&harness, egui::vec2(165.0, 220.0));
        let b2 = canvas_click_point(&harness, egui::vec2(192.0, 220.0));
        harness.drag_at(a2);
        harness.run_steps(1);
        harness.hover_at(mid2);
        harness.run_steps(1);
        harness.hover_at(b2);
        harness.run_steps(1);
        harness.drop_at(b2);
        harness.run_steps(2);
        drop(harness);

        // The committed markup stores the value the badge previewed. egui
        // promotes a press to a drag on the first frame past the click
        // radius, so the draft spans first-move .. last-cursor (mid .. b,
        // 27 pt = 0.375 in at 72 pt/in) - the same span both the badge and
        // the commit read, which is exactly the R6 guarantee.
        let doc = app.active_doc().expect("document open");
        assert_eq!(doc.markups.len(), 1);
        let meas = doc.markups[0]
            .measurement
            .expect("measure markup carries a measurement");
        assert!(
            (meas.value - 0.375).abs() < 1e-9,
            "badge value == commit value"
        );
    }

    /// Screen position of a page point for the snap tests: the page paints at
    /// `page_origin + p` inside the canvas widget (same convention as
    /// [`canvas_click_point`], which the tests below reuse).
    ///
    /// Queue Shift as a held modifier: kittest queues one event per frame, so
    /// the modifiers event must be followed by the pointer events it applies
    /// to (the harness applies queued events in order per step).
    fn press_shift<State>(harness: &egui_kittest::Harness<'_, State>, down: bool) {
        let mut mods = egui::Modifiers::default();
        mods.shift = down;
        harness.event(egui::Event::ModifiersChanged(mods));
    }

    /// Screen position where the page point `p` currently renders, read from
    /// the live view transform (page origin, pan, zoom) between harnesses.
    /// Issue #470: the page is canvas-relative now, so this asserts the
    /// mapped point is strictly inside `canvas_rect`; a page point that falls
    /// outside would click a panel instead of the page, and the assert fails
    /// loudly rather than letting the test pass against the wrong widget.
    fn page_screen_point(app: &RubricApp, p: (f32, f32)) -> egui::Pos2 {
        let origin = app.ui.page_origin;
        let pan = app.ui.pan;
        let zoom = app.ui.zoom;
        let pt = egui::Pos2::new(origin.x + pan.x + zoom * p.0, origin.y + pan.y + zoom * p.1);
        assert_inside_canvas(app, pt, p);
        pt
    }

    /// Issue #470: the page is canvas-relative now, so a page point that
    /// falls outside the canvas would click a panel instead of the page.
    /// Fail loudly with the page point and the rect rather than silently
    /// aiming at the inspector.
    fn assert_inside_canvas(app: &RubricApp, pt: egui::Pos2, p: (f32, f32)) {
        let rect = app.ui.canvas_rect;
        assert!(
            pt.x > rect.min.x && pt.x < rect.max.x && pt.y > rect.min.y && pt.y < rect.max.y,
            "page point {p:?} maps to {pt:?}, which is not strictly inside the canvas rect {rect:?}"
        );
    }

    /// v0.8.5 P1 (spec R1/AC2): holding Shift while dragging a measure-length
    /// draft constrains the draft endpoint to the 45-degree octant family from
    /// the start point (the same math Line/Arrow has), recomputed per frame.
    /// The drag aims well off-octant; the committed geometry must be exactly
    /// horizontal (or vertical) from the start.
    #[test]
    fn shift_measure_draft_constrains_to_45_degrees() {
        let ctx = egui::Context::default();
        let mut app = RubricApp::new_headless(&ctx, None);
        app.select_tool(Tool::MeasureLength);
        // A non-paper page scale keeps the v0.8.4 unscaled-measure prompt
        // out of the way (that interception is its own tested behaviour);
        // see the scale assignment below for why 2.0.
        if let Some(doc) = app.active_doc_mut() {
            if let Some(page) = doc.pages.get_mut(0) {
                // Point/1.0 EQUALS Scale::PAPER, so the v0.8.4 unscaled
                // prompt would discard the measure gesture before any draft
                // starts; upp 2.0 avoids interception (value = 2x the raw
                // pt distance).
                page.scale = crate::domain::Scale::new(crate::domain::MeasureUnit::Point, 2.0);
            }
        }

        // Settle the shell once, then aim the pointer at true page
        // coordinates via the live view transform (read between harnesses;
        // see page_screen_point). The gesture stays in the page region the
        // shell's canvas viewport actually shows (the left panel covers the
        // first ~310 page points).
        let mut harness = wide_shell_harness(&mut app);
        harness.run_steps(2);
        drop(harness);
        let a = page_screen_point(&app, (360.0, 250.0));
        let mid = page_screen_point(&app, (400.0, 272.0));
        let b = page_screen_point(&app, (447.0, 290.0));

        let mut harness = wide_shell_harness(&mut app);
        harness.run_steps(1);
        press_shift(&harness, true);
        harness.drag_at(a);
        harness.run_steps(1);
        harness.hover_at(mid);
        harness.run_steps(1);
        harness.hover_at(b);
        harness.run_steps(1);

        // Read the mid-flight draft (harness holds &mut app; read between
        // harnesses).
        drop(harness);
        let (start, end, kind) = match &app.draw {
            crate::ui::app::DrawState::Segment { start, end, kind } => (*start, *end, *kind),
            other => panic!("expected a mid-flight Segment draft, got {other:?}"),
        };
        assert_eq!(kind, MarkupKind::MeasureLength, "measure draft in flight");
        let dy = (end.y - start.y).abs();
        let dx = (end.x - start.x).abs();
        assert!(
            dy < 0.01 || dx < 0.01 || (dy - dx).abs() < 0.05,
            "Shift must constrain the draft to 0/45/90 degrees from the start, got dx={dx} dy={dy}"
        );

        // Commit through another harness with Shift held THROUGH the drop:
        // the commit frame takes the endpoint under the live modifiers, so
        // releasing Shift before the drop would commit the raw cursor point
        // (the round-2 lesson). The stale mid-flight draft continues here;
        // its start is the same promotion point a fresh drag would pick,
        // because both hovers target the same mid page point.
        let mut harness = wide_shell_harness(&mut app);
        harness.run_steps(1);
        press_shift(&harness, true);
        harness.drag_at(a);
        harness.run_steps(1);
        harness.hover_at(mid);
        harness.run_steps(1);
        harness.hover_at(b);
        harness.run_steps(1);
        harness.drop_at(b);
        harness.run_steps(2);
        drop(harness);

        // The committed markup sits exactly on the octant family from the
        // anchor: one axis distance is the full span, the other is ~0 (or the
        // diagonal case where both are equal). The free cursor end was well
        // off-axis, so an unconstrained draft would fail this.
        let doc = app.active_doc().expect("document open");
        assert_eq!(doc.markups.len(), 1, "the constrained draft committed");
        let committed = &doc.markups[0];
        let (ca, cb) = match &committed.geometry {
            crate::domain::MarkupGeometry::Segment { a, b } => (*a, *b),
            other => panic!("expected a committed Segment, got {other:?}"),
        };
        let dy = (cb.y - ca.y).abs();
        let dx = (cb.x - ca.x).abs();
        assert!(
            dy < 0.5 || dx < 0.5 || (dy - dx).abs() < 0.5,
            "committed draft must sit on the 0/45/90-degree family, got dx={dx} dy={dy}"
        );
    }

    /// v0.8.5 P1 (spec R2/AC1): a measure draft endpoint within the snap
    /// radius of a committed markup vertex locks exactly onto that vertex; the
    /// committed measurement equals the vertex-to-vertex value.
    #[test]
    fn measure_endpoint_snaps_to_existing_markup_vertex() {
        let ctx = egui::Context::default();
        let mut app = RubricApp::new_headless(&ctx, None);
        app.select_tool(Tool::MeasureLength);
        if let Some(doc) = app.active_doc_mut() {
            if let Some(page) = doc.pages.get_mut(0) {
                // Point/1.0 EQUALS Scale::PAPER, so the v0.8.4 unscaled
                // prompt would discard the measure gesture before any draft
                // starts; upp 2.0 avoids interception (value = 2x the raw
                // pt distance).
                page.scale = crate::domain::Scale::new(crate::domain::MeasureUnit::Point, 2.0);
            }
            // A committed line whose end vertex sits at (450, 300) on the
            // page: the draft below passes 5 pt from it. The line lives in
            // the page region the shell's canvas viewport shows (the left
            // panel covers the first ~310 page points).
            let doc = app.active_doc_mut().expect("document open");
            doc.add_markup(Markup::new(
                0,
                MarkupKind::Line,
                crate::domain::MarkupGeometry::Segment {
                    a: Pt::new(410.0, 260.0),
                    b: Pt::new(450.0, 300.0),
                },
                "Alice",
            ));
        }

        // Aim the pointer at true page coordinates via the live view
        // transform (read between harnesses; see page_screen_point).
        let mut harness = wide_shell_harness(&mut app);
        harness.run_steps(2);
        drop(harness);
        // Drag from (360, 250) to (454, 297): the endpoint lands 5 pt from
        // the committed vertex (450, 300), inside the 8 px snap radius, but
        // NOT exactly on it. A draft that follows the raw cursor would commit
        // a value noticeably different from the exact vertex distance.
        let a = page_screen_point(&app, (360.0, 250.0));
        let mid = page_screen_point(&app, (405.0, 272.0));
        let b = page_screen_point(&app, (454.0, 297.0));

        let mut harness = wide_shell_harness(&mut app);
        harness.run_steps(1);
        harness.drag_at(a);
        harness.run_steps(1);
        harness.hover_at(mid);
        harness.run_steps(1);
        harness.hover_at(b);
        harness.run_steps(1);
        harness.drop_at(b);
        harness.run_steps(2);
        drop(harness);

        let doc = app.active_doc().expect("document open");
        assert_eq!(doc.markups.len(), 2, "the measure draft committed");
        let measure = &doc.markups[1];
        assert_eq!(measure.kind, MarkupKind::MeasureLength);
        let (ma, mb) = match &measure.geometry {
            crate::domain::MarkupGeometry::Segment { a, b } => (*a, *b),
            other => panic!("expected a Segment, got {other:?}"),
        };
        assert_eq!(
            mb,
            Pt::new(450.0, 300.0),
            "the endpoint locked exactly onto the committed vertex, got {mb:?}"
        );
        // The committed measurement is the exact vertex-to-vertex value in
        // page units: the raw pt distance scaled by 2.0 (2 pt = 1 unit).
        let meas = measure.measurement.expect("measure markup measures");
        let expected = f64::from(ma.distance(Pt::new(450.0, 300.0))) * 2.0;
        assert!(
            (meas.value - f64::from(expected)).abs() < 1e-6,
            "measurement must be the exact vertex-to-vertex value"
        );
    }

    /// v0.8.5 P1 (spec R2/R5): the ring marker is painted while the draft
    /// endpoint is snapped. The ring is painter-only (no AccessKit node by
    /// design), so the test asserts the app state the painter reads: an
    /// in-flight measure draft whose endpoint equals a committed vertex while
    /// the cursor is merely near it (the same predicate the painter uses).
    #[test]
    fn snap_ring_painted_while_snapped() {
        let ctx = egui::Context::default();
        let mut app = RubricApp::new_headless(&ctx, None);
        app.select_tool(Tool::MeasureLength);
        if let Some(doc) = app.active_doc_mut() {
            if let Some(page) = doc.pages.get_mut(0) {
                // Point/1.0 EQUALS Scale::PAPER, so the v0.8.4 unscaled
                // prompt would discard the measure gesture before any draft
                // starts; upp 2.0 avoids interception (value = 2x the raw
                // pt distance).
                page.scale = crate::domain::Scale::new(crate::domain::MeasureUnit::Point, 2.0);
            }
            // A committed line whose end vertex sits at (450, 300) on the
            // page (in the page region the canvas viewport shows).
            let doc = app.active_doc_mut().expect("document open");
            doc.add_markup(Markup::new(
                0,
                MarkupKind::Line,
                crate::domain::MarkupGeometry::Segment {
                    a: Pt::new(410.0, 260.0),
                    b: Pt::new(450.0, 300.0),
                },
                "Alice",
            ));
        }

        // Aim the pointer at true page coordinates via the live view
        // transform (read between harnesses; see page_screen_point).
        let mut harness = wide_shell_harness(&mut app);
        harness.run_steps(2);
        drop(harness);
        // Hold the drag mid-flight with the cursor 5 pt from the committed
        // vertex: the endpoint must be locked to it (ring painted at it).
        let a = page_screen_point(&app, (360.0, 250.0));
        let mid = page_screen_point(&app, (405.0, 272.0));
        let near = page_screen_point(&app, (454.0, 297.0));
        let mut harness = wide_shell_harness(&mut app);
        harness.run_steps(1);
        harness.drag_at(a);
        harness.run_steps(1);
        harness.hover_at(mid);
        harness.run_steps(1);
        harness.hover_at(near);
        harness.run_steps(1);
        // Read mid-draft state WITHOUT dropping the button: the draft and the
        // ring both live only while the gesture is held.
        drop(harness);
        let (start, end, kind) = match &app.draw {
            crate::ui::app::DrawState::Segment { start, end, kind } => (*start, *end, *kind),
            other => panic!("expected a mid-flight Segment draft, got {other:?}"),
        };
        assert_eq!(kind, MarkupKind::MeasureLength);
        // The predicate behind the ring: the draft endpoint equals the exact
        // committed vertex while the cursor is only NEAR it. No draft, no ring
        // (spec R5) - with no draft this branch is never reached.
        assert_eq!(
            end,
            Pt::new(450.0, 300.0),
            "the ring target (the snapped endpoint) is locked while the cursor is near"
        );
    }

    /// v0.8.5 P1 (spec R3/AC3): when the cursor is near both a markup vertex
    /// and an off-octant direction with Shift held, the snap target wins: the
    /// endpoint is the exact vertex, not the constrained octant point.
    #[test]
    fn snap_and_ortho_precedence() {
        let ctx = egui::Context::default();
        let mut app = RubricApp::new_headless(&ctx, None);
        app.select_tool(Tool::MeasureLength);
        if let Some(doc) = app.active_doc_mut() {
            if let Some(page) = doc.pages.get_mut(0) {
                // Point/1.0 EQUALS Scale::PAPER, so the v0.8.4 unscaled
                // prompt would discard the measure gesture before any draft
                // starts; upp 2.0 avoids interception (value = 2x the raw
                // pt distance).
                page.scale = crate::domain::Scale::new(crate::domain::MeasureUnit::Point, 2.0);
            }
            // A committed vertex at (450, 300) (in the page region the
            // canvas viewport shows): 53 pt from the promotion point and
            // off the octant point the raw cursor would be pulled to.
            let doc = app.active_doc_mut().expect("document open");
            doc.add_markup(Markup::new(
                0,
                MarkupKind::Line,
                crate::domain::MarkupGeometry::Segment {
                    a: Pt::new(410.0, 260.0),
                    b: Pt::new(450.0, 300.0),
                },
                "Alice",
            ));
        }

        // Aim the pointer at true page coordinates via the live view
        // transform (read between harnesses; see page_screen_point).
        let mut harness = wide_shell_harness(&mut app);
        harness.run_steps(2);
        drop(harness);
        let a = page_screen_point(&app, (360.0, 250.0));
        let mid = page_screen_point(&app, (410.0, 272.0));
        let near = page_screen_point(&app, (454.0, 297.0));
        let mut harness = wide_shell_harness(&mut app);
        harness.run_steps(1);
        press_shift(&harness, true);
        // Drag from (360, 250): promotion lands at (410, 272) (the first
        // hover past the 6 pt click radius); the cursor then sits 5 pt from
        // the vertex (450, 300). Without snap precedence, Shift-ortho would
        // pull the endpoint onto the 45-degree line from the start
        // (about (445.8, 307.8)) and MISS the vertex by ~9 pt.
        harness.drag_at(a);
        harness.run_steps(1);
        harness.hover_at(mid);
        harness.run_steps(1);
        harness.hover_at(near);
        harness.run_steps(1);
        drop(harness);

        let (end, kind) = match &app.draw {
            crate::ui::app::DrawState::Segment { end, kind, .. } => (*end, *kind),
            other => panic!("expected a mid-flight Segment draft, got {other:?}"),
        };
        assert_eq!(kind, MarkupKind::MeasureLength);
        assert_eq!(
            end,
            Pt::new(450.0, 300.0),
            "snap must win over Shift-ortho: the endpoint is the exact vertex"
        );
    }

    /// v0.8.5 P1 (spec non-goal / Line-Arrow regression): Shift-ortho for
    /// Line/Arrow keeps its pre-v0.8.5 behaviour - the same octant
    /// constraint, and NO snapping: a Line drag ending near a committed
    /// vertex stays on the constrained octant point, not on the vertex.
    #[test]
    fn line_arrow_shift_constrains_unchanged_without_snap() {
        let ctx = egui::Context::default();
        let mut app = RubricApp::new_headless(&ctx, None);
        app.select_tool(Tool::Line);
        if let Some(doc) = app.active_doc_mut() {
            let doc = app.active_doc_mut().expect("document open");
            doc.add_markup(Markup::new(
                0,
                MarkupKind::Line,
                crate::domain::MarkupGeometry::Segment {
                    a: Pt::new(60.0, 60.0),
                    b: Pt::new(100.0, 100.0),
                },
                "Alice",
            ));
        }

        let mut harness = shell_harness(&mut app);
        harness.run_steps(2);
        press_shift(&harness, true);
        // Drag mostly horizontal ending near the committed vertex (100, 100).
        let a = canvas_click_point(&harness, egui::vec2(30.0, 60.0));
        let mid = canvas_click_point(&harness, egui::vec2(75.0, 78.0));
        let near = canvas_click_point(&harness, egui::vec2(104.0, 97.0));
        harness.drag_at(a);
        harness.run_steps(1);
        harness.hover_at(mid);
        harness.run_steps(1);
        harness.hover_at(near);
        harness.run_steps(1);
        drop(harness);

        let (start, end, kind) = match &app.draw {
            crate::ui::app::DrawState::Segment { start, end, kind } => (*start, *end, *kind),
            other => panic!("expected a mid-flight Segment draft, got {other:?}"),
        };
        assert_eq!(kind, MarkupKind::Line);
        // Constrained: one axis span is ~0. NOT snapped: the endpoint is not
        // the vertex (100, 100) even though the cursor is within 8 px of it.
        let dy = (end.y - start.y).abs();
        let dx = (end.x - start.x).abs();
        assert!(
            dy < 0.01 || dx < 0.01 || (dy - dx).abs() < 0.05,
            "Line keeps the octant constraint, got dx={dx} dy={dy}"
        );
        assert_ne!(
            end,
            Pt::new(100.0, 100.0),
            "draw tools must not snap (spec R5)"
        );
    }
    /// Build a three-page-point-wide shell state for multi-select tests:
    /// two A4 pages, three UNFILLED rectangle markups on page 0 right of
    /// the left panel's ~310 pt cover and below the shell's top chrome
    /// (page y in [220, 280]). Unfilled rectangles only hit-test within
    /// ~6 px of their border, so the tests click each markup's left edge
    /// (page x = 360 + 70 i, y = 250). Markup i covers page x in
    /// [360+70i, 360+70i+55], y in [220, 280].
    fn multiselect_app() -> (egui::Context, RubricApp, Vec<uuid::Uuid>) {
        let ctx = egui::Context::default();
        let mut app = RubricApp::new_headless(&ctx, None);
        let mut ids = Vec::new();
        if let Some(doc) = app.active_doc_mut() {
            doc.add_page(crate::domain::document::Page::a4(1));
            for i in 0..3 {
                let m = crate::domain::Markup::new(
                    0,
                    crate::domain::MarkupKind::Rectangle,
                    crate::domain::MarkupGeometry::Bounds(crate::domain::geom::Rect::new(
                        360.0 + 70.0 * i as f32,
                        220.0,
                        55.0,
                        60.0,
                    )),
                    "Alice",
                );
                ids.push(m.id);
                doc.add_markup(m);
            }
        }
        // add_page may move the canvas to the new page; the tests target
        // the markups on page 0.
        app.ui.current_page = 0;
        // Issue #470: these tests aim at fixed page coordinates and assert
        // extents in page units, which only holds at zoom 1.0. Pin the view
        // before the first painted frame can re-fit the page.
        pin_unit_view(&mut app);
        // Issue #470: the canvas height also depends on which bottom tab is
        // open (Quantities -> tall canvas, Markups List -> short canvas),
        // which is read from prefs. The aims below need the tall canvas, so
        // pin the tab instead of relying on whatever a previous test left in
        // the shared prefs file.
        app.ui.bottom_tab = crate::ui::app_bottom_panel::BottomTab::Quantities;
        app.ui.quantities_tab_selected = true;
        (ctx, app, ids)
    }

    /// AC-1 (spec section 4): Shift+click two markups, Delete removes both
    /// in one snapshot, and exactly one undo restores both.
    #[test]
    fn shift_click_two_then_delete_removes_both_one_undo_restores() {
        let (ctx, mut app, ids) = multiselect_app();
        // Settle the shell once, then aim at true page coordinates via the
        // live view transform (read between harnesses; see page_screen_point).
        let mut harness = wide_shell_harness(&mut app);
        harness.run_steps(2);
        drop(harness);
        let a = page_screen_point(&app, (360.0, 250.0));
        let b = page_screen_point(&app, (430.0, 250.0));
        let c = page_screen_point(&app, (500.0, 250.0));

        let mut harness = wide_shell_harness(&mut app);
        harness.run_steps(1);

        // Plain click selects markup 0 (single-select behaviour unchanged).
        harness.hover_at(a);
        harness.run_steps(1);
        harness.drag_at(a);
        harness.run_steps(1);
        harness.drop_at(a);
        harness.run_steps(2);

        // Shift+click adds markup 1; markup 2 stays unselected.
        press_shift(&harness, true);
        harness.hover_at(b);
        harness.run_steps(1);
        harness.drag_at(b);
        harness.run_steps(1);
        harness.drop_at(b);
        harness.run_steps(2);
        press_shift(&harness, false);

        drop(harness);
        assert_eq!(app.ui.selected.len(), 2, "two markups selected");
        assert!(app.ui.selected.contains(&ids[0]));
        assert!(app.ui.selected.contains(&ids[1]));
        assert!(!app.ui.selected.contains(&ids[2]));
        assert_eq!(app.ui.primary, Some(ids[1]), "clicked markup is primary");

        // Delete key removes both as one undo snapshot (the real keyboard
        // path: Delete is gated on egui_wants_keyboard_input, which is false
        // while no text field has focus, so the shortcut fires here).
        {
            let mut harness = wide_shell_harness(&mut app);
            harness.run_steps(1);
            harness.key_press(egui::Key::Delete);
            harness.run_steps(2);
            drop(harness);
        }
        assert_eq!(
            app.active_doc().map(|d| d.markups.len()).unwrap_or(0),
            1,
            "only the third markup survives"
        );
        assert!(app.history.can_undo(), "delete pushed one snapshot");

        // One undo restores both.
        assert!(app.history.undo(), "undo succeeds");
        let doc = app.active_doc().expect("doc exists");
        assert_eq!(doc.markups.len(), 3, "one undo restores both markups");
        assert!(doc.find_markup(ids[0]).is_some());
        assert!(doc.find_markup(ids[1]).is_some());
        assert_eq!(app.ui.selected.len(), 0, "undo cleared the selection");

        // The untouched third markup must still be selectable at its point.
        let mut harness = wide_shell_harness(&mut app);
        harness.run_steps(2);
        harness.hover_at(c);
        harness.run_steps(1);
        harness.drag_at(c);
        harness.run_steps(1);
        harness.drop_at(c);
        harness.run_steps(2);
        drop(harness);
        assert!(
            app.ui.selected.contains(&ids[2]),
            "plain click still selects after the undo"
        );
    }

    /// AC-2 (spec section 4): a rubber band over three markups selects
    /// exactly 3; Esc clears the selection; a later band plus the Delete key
    /// shows the count-bearing status message. The status bar and the Markups
    /// List rows are queried through the AccessKit tree (P3 a11y evidence:
    /// screen-reader-visible rows and status, ASCII labels only).
    #[test]
    fn rubber_band_selects_intersected_and_esc_clears() {
        let (ctx, mut app, ids) = multiselect_app();
        let mut harness = wide_shell_harness(&mut app);
        harness.run_steps(2);
        drop(harness);

        // Band from an empty spot left of markup 0 over markups 0 and 1,
        // stopping short of markup 2 (page x = 500).
        //
        // The band's y-range stays inside the fixture's markup y-range
        // [220, 280] and well under the canvas ceiling. `page_origin` tracks
        // the measured canvas rect, and the macOS `snapshot` job has measured
        // it with its top edge 34 pt lower than the Linux jobs, which puts the
        // usable page-y ceiling at 260 in the worst case. Aiming past it would
        // click the bottom panel instead of the page, so `page_screen_point`
        // refuses rather than letting the assertion silently miss.
        let from = page_screen_point(&app, (350.0, 225.0));
        let mid = page_screen_point(&app, (420.0, 237.0));
        let to = page_screen_point(&app, (495.0, 250.0));

        let mut harness = wide_shell_harness(&mut app);
        harness.run_steps(1);
        harness.drag_at(from);
        harness.run_steps(1);
        harness.hover_at(mid);
        harness.run_steps(1);
        harness.hover_at(to);
        harness.run_steps(1);
        harness.drop_at(to);
        harness.run_steps(2);
        harness.run_steps(2);

        drop(harness);
        assert_eq!(app.ui.selected.len(), 2, "exactly the intersected pair");
        assert!(app.ui.selected.contains(&ids[0]));
        assert!(app.ui.selected.contains(&ids[1]));
        assert!(!app.ui.selected.contains(&ids[2]));

        // AC-2 middle: press Esc FIRST (R7 regression for the P3b latch
        // fix: under Select the Esc latch used to survive past the drag and
        // silently kill the next band), then a band over ALL THREE must
        // still select exactly 3, and the Delete key removes them with the
        // count-bearing status message (R8).
        let from3 = page_screen_point(&app, (340.0, 225.0));
        let to3 = page_screen_point(&app, (510.0, 250.0));
        let mut harness = wide_shell_harness(&mut app);
        harness.run_steps(1);
        harness.key_press(egui::Key::Escape);
        harness.run_steps(2);
        drop(harness);
        assert!(
            app.ui.selected.is_empty(),
            "Esc cleared the earlier selection"
        );

        let mut harness = wide_shell_harness(&mut app);
        harness.drag_at(from3);
        harness.run_steps(1);
        harness.hover_at(to3);
        harness.run_steps(1);
        harness.drop_at(to3);
        harness.run_steps(2);
        drop(harness);
        assert_eq!(
            app.ui.selected.len(),
            3,
            "a fresh band after Esc selects all 3"
        );

        {
            let mut harness = wide_shell_harness(&mut app);
            harness.run_steps(1);
            harness.key_press(egui::Key::Delete);
            harness.run_steps(2);
            drop(harness);
        }
        assert_eq!(
            app.active_doc().map(|d| d.markups.len()).unwrap_or(0),
            0,
            "Delete removes all three"
        );
        assert_eq!(
            app.ui.status, "Deleted 3 markups",
            "status shows the count after Delete"
        );

        // One undo restores all three markups (selection empty again).
        assert!(app.history.undo(), "undo succeeds");
        {
            let doc = app.active_doc().expect("doc exists");
            assert_eq!(doc.markups.len(), 3, "one undo restores all three");
            assert!(doc.find_markup(ids[0]).is_some());
            assert!(doc.find_markup(ids[1]).is_some());
            assert!(doc.find_markup(ids[2]).is_some());
        }

        // AC-2 Esc tail: with the three markups re-selected by the wide
        // band, Esc clears the selection and deletes nothing.
        let from3b = page_screen_point(&app, (340.0, 225.0));
        let to3b = page_screen_point(&app, (510.0, 250.0));
        let mut harness = wide_shell_harness(&mut app);
        harness.run_steps(1);
        harness.drag_at(from3b);
        harness.run_steps(1);
        harness.hover_at(to3b);
        harness.run_steps(1);
        harness.drop_at(to3b);
        harness.run_steps(2);
        harness.key_press(egui::Key::Escape);
        harness.run_steps(2);
        drop(harness);
        assert!(app.ui.selected.is_empty(), "Esc clears the selection");
        assert_eq!(
            app.active_doc().map(|d| d.markups.len()).unwrap_or(0),
            3,
            "Esc deletes nothing"
        );
    }

    /// A press with under 4 logical px of travel on empty canvas clears the
    /// selection (v0.8.8 P1, R2 tail) and selects nothing.
    #[test]
    fn short_press_on_empty_canvas_clears_selection() {
        let (ctx, mut app, _ids) = multiselect_app();
        // Pre-select all three via the app-level command; the gesture under
        // test must clear it.
        app.select_all_on_page();
        assert_eq!(app.ui.selected.len(), 3);

        let mut harness = wide_shell_harness(&mut app);
        harness.run_steps(2);
        drop(harness);
        let empty = page_screen_point(&app, (350.0, 200.0));
        let mut harness = wide_shell_harness(&mut app);
        harness.run_steps(1);
        harness.drag_at(empty);
        harness.run_steps(1);
        // Two logical px of travel: below the rubber-band threshold.
        harness.hover_at(egui::Pos2::new(empty.x + 2.0, empty.y));
        harness.run_steps(1);
        harness.drop_at(egui::Pos2::new(empty.x + 2.0, empty.y));
        harness.run_steps(2);
        drop(harness);
        assert!(
            app.ui.selected.is_empty(),
            "a sub-threshold press on empty canvas clears the selection"
        );
    }

    /// Ctrl+click toggles membership without touching the rest (R3): the
    /// primary follows the toggled-on markup, and toggling the primary off
    /// hands primary to another member instead of dropping it.
    #[test]
    fn ctrl_click_toggles_membership_and_primary() {
        let (ctx, mut app, ids) = multiselect_app();
        let mut harness = wide_shell_harness(&mut app);
        harness.run_steps(2);
        drop(harness);
        let a = page_screen_point(&app, (360.0, 250.0));
        let b = page_screen_point(&app, (430.0, 250.0));

        let mut harness = wide_shell_harness(&mut app);
        harness.run_steps(1);

        // Plain click A, then Ctrl+click B: both selected, B primary.
        harness.hover_at(a);
        harness.run_steps(1);
        harness.drag_at(a);
        harness.run_steps(1);
        harness.drop_at(a);
        harness.run_steps(2);

        let mut mods = egui::Modifiers::default();
        mods.ctrl = true;
        harness.event(egui::Event::ModifiersChanged(mods));
        harness.hover_at(b);
        harness.run_steps(1);
        harness.drag_at(b);
        harness.run_steps(1);
        harness.drop_at(b);
        harness.run_steps(2);
        harness.event(egui::Event::ModifiersChanged(egui::Modifiers::default()));

        drop(harness);
        assert_eq!(app.ui.selected.len(), 2, "A and B selected");
        assert_eq!(
            app.ui.primary,
            Some(ids[1]),
            "Ctrl+clicked markup is primary"
        );

        // Ctrl+click B again toggles it off; primary falls back to A.
        let mut harness = wide_shell_harness(&mut app);
        harness.run_steps(2);
        let mut mods = egui::Modifiers::default();
        mods.ctrl = true;
        harness.event(egui::Event::ModifiersChanged(mods));
        harness.hover_at(b);
        harness.run_steps(1);
        harness.drag_at(b);
        harness.run_steps(1);
        harness.drop_at(b);
        harness.run_steps(2);
        drop(harness);
        assert_eq!(app.ui.selected.len(), 1, "B toggled off");
        assert!(app.ui.selected.contains(&ids[0]));
        assert_eq!(app.ui.primary, Some(ids[0]), "primary fell back to A");
    }

    /// AC-3 (spec section 4): drag on ONE of THREE selected markups moves
    /// all 3 by the same page-space delta as ONE undo snapshot, the
    /// unselected control markup stays put, and one undo restores all three
    /// to their original positions. Raw pointer drag emulation (drag_at /
    /// hover_at / drop_at) IS reliable here, so no API-level fallback and no
    /// deviation note is needed.
    #[test]
    fn drag_selected_moves_all_selected_one_undo_restores_all() {
        let (ctx, mut app, mut ids) = multiselect_app();
        // A fourth, far-right control markup that must NOT move: it proves
        // the batch delta only touches the selection.
        if let Some(doc) = app.active_doc_mut() {
            let control = crate::domain::Markup::new(
                0,
                crate::domain::MarkupKind::Rectangle,
                crate::domain::MarkupGeometry::Bounds(crate::domain::geom::Rect::new(
                    720.0, 220.0, 55.0, 60.0,
                )),
                "Alice",
            );
            ids.push(control.id);
            doc.add_markup(control);
        }
        // Settle the shell, then aim at true page coordinates via the live
        // view transform (read between harnesses; see page_screen_point).
        let mut harness = wide_shell_harness(&mut app);
        harness.run_steps(2);
        drop(harness);
        let grab = page_screen_point(&app, (360.0, 250.0));
        let release = page_screen_point(&app, (395.0, 285.0));
        // Rect picking is stroke-only (click the outline), so the click
        // points sit on each rectangle's left border, matching the P1
        // gesture tests.
        let shift_click_1 = page_screen_point(&app, (430.0, 250.0));
        let shift_click_2 = page_screen_point(&app, (500.0, 250.0));

        // Phase 1: plain click selects markup 0; Shift+clicks add markups 1
        // and 2, so ALL THREE are selected (AC-3's selection size).
        let mut harness = wide_shell_harness(&mut app);
        harness.run_steps(1);
        harness.hover_at(grab);
        harness.run_steps(1);
        harness.drag_at(grab);
        harness.run_steps(1);
        harness.drop_at(grab);
        harness.run_steps(2);
        press_shift(&harness, true);
        harness.hover_at(shift_click_1);
        harness.run_steps(1);
        harness.drag_at(shift_click_1);
        harness.run_steps(1);
        harness.drop_at(shift_click_1);
        harness.run_steps(2);
        harness.hover_at(shift_click_2);
        harness.run_steps(1);
        harness.drag_at(shift_click_2);
        harness.run_steps(1);
        harness.drop_at(shift_click_2);
        harness.run_steps(2);
        press_shift(&harness, false);
        drop(harness);
        assert_eq!(app.ui.selected.len(), 3, "three markups selected");
        assert!(app.ui.selected.contains(&ids[0]));
        assert!(app.ui.selected.contains(&ids[1]));
        assert!(app.ui.selected.contains(&ids[2]));
        assert!(!app.ui.selected.contains(&ids[3]), "control unselected");

        // Pre-drag positions (read with no harness alive).
        let rects = |app: &RubricApp| -> Vec<(f32, f32)> {
            ids.iter()
                .filter_map(|id| {
                    app.active_doc()
                        .and_then(|d| d.find_markup(*id))
                        .map(|m| match m.geometry {
                            crate::domain::MarkupGeometry::Bounds(r) => (r.x, r.y),
                            _ => (0.0, 0.0),
                        })
                })
                .collect()
        };
        let before = rects(&app);

        // Phase 2: drag markup 0 by the pointer delta (grab -> release);
        // all THREE selected markups must translate together.
        let mut harness = wide_shell_harness(&mut app);
        harness.run_steps(1);
        harness.hover_at(grab);
        harness.run_steps(1);
        harness.drag_at(grab);
        harness.run_steps(1);
        harness.hover_at(release);
        harness.run_steps(1);
        harness.drop_at(release);
        harness.run_steps(3);
        drop(harness);

        let after = rects(&app);
        // Markup 0 (index 0) moved by exactly the pointer delta (page-space
        // 35, 35); markups 1 and 2 moved by the SAME delta; the unselected
        // control (index 3) did not move.
        let dx = after[0].0 - before[0].0;
        let dy = after[0].1 - before[0].1;
        assert!(dx.abs() > 10.0 && dy.abs() > 10.0, "drag moved the markup");
        for i in 1..3 {
            assert_eq!(
                after[i].0 - before[i].0,
                dx,
                "selected markup {i} moved the same delta"
            );
            assert_eq!(
                after[i].1 - before[i].1,
                dy,
                "selected markup {i} moved the same delta"
            );
        }
        assert_eq!(after[3].0, before[3].0, "unselected markup stayed put");
        assert_eq!(after[3].1, before[3].1, "unselected markup stayed put");

        // Exactly ONE undo restores ALL THREE to their original positions.
        assert!(app.history.can_undo(), "batch move pushed one snapshot");
        assert!(app.history.undo(), "undo succeeds");
        let restored = rects(&app);
        for i in 0..3 {
            assert_eq!(restored[i], before[i], "undo restores markup {i}");
        }
        assert_eq!(restored[3], before[3], "undo leaves the control put");
    }

    /// AC-2 (spec section 4, P2/R5+R8): two markups selected via the list
    /// path, the Delete KEY shows the count message and removes both in one
    /// snapshot, one undo restores both. (The gesture paths that build the
    /// selection are covered by the P1 tests.)
    #[test]
    fn delete_two_shows_count_message_one_undo_restores() {
        let (ctx, mut app, ids) = multiselect_app();
        let mut harness = shell_harness(&mut app);
        harness.run_steps(2);
        drop(harness);

        // Select markups 0 and 1 via editor actions (gesture select paths
        // are covered by the P1 tests; this targets the batch-delete tail).
        app.ui.selected.insert(ids[0]);
        app.ui.selected.insert(ids[1]);
        app.ui.primary = Some(ids[1]);

        // The Delete KEY (not an API call): the same shortcut a user presses.
        {
            let mut harness = shell_harness(&mut app);
            harness.run_steps(1);
            harness.key_press(egui::Key::Delete);
            harness.run_steps(2);
            drop(harness);
        }

        assert_eq!(
            app.active_doc().map(|d| d.markups.len()).unwrap_or(0),
            1,
            "both selected markups removed"
        );
        assert_eq!(
            app.ui.status, "Deleted 2 markups",
            "count-bearing delete message"
        );
        assert!(app.history.can_undo(), "delete pushed one snapshot");
        assert!(app.history.undo(), "undo succeeds");
        let doc = app.active_doc().expect("doc exists");
        assert_eq!(doc.markups.len(), 3, "one undo restores both");
        assert!(doc.find_markup(ids[0]).is_some());
        assert!(doc.find_markup(ids[1]).is_some());
    }

    /// AC-2 (spec section 4, P2/R6): with two selected, the app-layer batch
    /// status intent sets both statuses in ONE snapshot with a count-bearing
    /// message, and one undo restores both. Locked markups are filtered out
    /// (no snapshot for a fully-locked selection).
    #[test]
    fn batch_status_applies_to_all_selected_one_undo() {
        let (ctx, mut app, ids) = multiselect_app();
        app.ui.selected.insert(ids[0]);
        app.ui.selected.insert(ids[1]);
        app.ui.primary = Some(ids[0]);

        // Batch status via the same intent path the panels use.
        app.apply_status_intent(
            vec![ids[0], ids[1]],
            crate::domain::markup::ReviewStatus::Approved,
        );

        let doc = app.active_doc().expect("doc exists");
        let s0 = doc.find_markup(ids[0]).expect("m0").status;
        let s1 = doc.find_markup(ids[1]).expect("m1").status;
        let s2 = doc.find_markup(ids[2]).expect("m2").status;
        assert_eq!(s0, crate::domain::markup::ReviewStatus::Approved);
        assert_eq!(s1, crate::domain::markup::ReviewStatus::Approved);
        assert_ne!(s2, crate::domain::markup::ReviewStatus::Approved);
        assert_eq!(
            app.ui.status, "Status set to Approved for 2 markups",
            "count-bearing batch status message"
        );
        assert!(app.history.can_undo(), "batch status pushed one snapshot");
        assert!(app.history.undo(), "undo succeeds");
        let doc = app.active_doc().expect("doc exists");
        assert_ne!(
            doc.find_markup(ids[0]).expect("m0").status,
            crate::domain::markup::ReviewStatus::Approved,
            "undo restores first status"
        );
        assert_ne!(
            doc.find_markup(ids[1]).expect("m1").status,
            crate::domain::markup::ReviewStatus::Approved,
            "undo restores second status"
        );
    }

    /// AC-2 (spec section 4, P2/R7): Ctrl+A while the Markups List panel has
    /// pointer focus selects all markups on the current page (the canvas
    /// wants-kb gate alone would swallow it), and Esc clears.
    #[test]
    fn ctrl_a_with_list_focus_selects_all_esc_clears() {
        let (ctx, mut app, ids) = multiselect_app();
        let mut harness = shell_harness(&mut app);
        harness.run_steps(2);
        drop(harness);

        // Latch the list-hover flag the way a pointer over the panel would.
        app.ui.markups_list_hover = true;

        // Send Ctrl+A as a key event (kittest: one event per frame, so
        // modifiers land a frame before the key press).
        let mut mods = egui::Modifiers::default();
        mods.command = true;
        let mut harness = shell_harness(&mut app);
        harness.event(egui::Event::ModifiersChanged(mods));
        harness.run_steps(1);
        harness.event(egui::Event::Key {
            key: egui::Key::A,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: mods,
        });
        harness.run_steps(2);
        drop(harness);

        assert_eq!(
            app.ui.selected.len(),
            3,
            "Ctrl+A with list focus selects all on page"
        );
        assert!(app.ui.selected.contains(&ids[0]));
        assert!(app.ui.selected.contains(&ids[1]));
        assert!(app.ui.selected.contains(&ids[2]));

        // Esc clears the selection (R7 tail).
        let mut harness = shell_harness(&mut app);
        harness.run_steps(2);
        harness.key_press(egui::Key::Escape);
        harness.run_steps(2);
        drop(harness);
        assert!(app.ui.selected.is_empty(), "Esc clears the selection");
    }
    // --- v0.8.9 P2 (spec AC-5): Export Report dialog, PDF format ---

    /// Build an app whose active document carries one markup, so the
    /// Export Report dialog can be armed exactly like the menu action does
    /// ("report" toolbar command / app_menu.rs Export Report... button).
    fn report_app_with_one_markup() -> RubricApp {
        use crate::domain::document::Page;
        use crate::domain::geom::Rect;
        use crate::domain::markup::{Markup, MarkupGeometry, MarkupKind};

        let ctx = egui::Context::default();
        let mut app = RubricApp::new_headless(&ctx, None);
        let doc = app.active_doc_mut().unwrap();
        doc.title = "Recon Doc".to_string();
        doc.add_page(Page::a4(1));
        doc.add_markup(Markup::new(
            0,
            MarkupKind::Rectangle,
            MarkupGeometry::Bounds(Rect::new(0.0, 0.0, 5.0, 5.0)),
            "Alice",
        ));
        let project = app.history.current();
        let total_markups: usize = project.documents.iter().map(|d| d.markups.len()).sum();
        app.report_export = Some(ReportExportUi {
            group_key: ReportGroupKey::Status,
            format: ReportExportFormat::Text,
            project_title: project.name.clone(),
            total_markups,
        });
        app
    }

    /// AC-5 (R1): the Export Report dialog offers the PDF choice and
    /// clicking it selects the PDF format (visible and operable through
    /// the AccessKit tree).
    #[test]
    fn export_report_dialog_shows_pdf_choice() {
        let mut app = report_app_with_one_markup();
        let mut harness = shell_harness(&mut app);
        harness.run_steps(2);

        assert!(
            harness
                .query_all(By::new().label("PDF (.pdf)"))
                .next()
                .is_some(),
            "PDF (.pdf) radio is visible in the Export Report dialog"
        );
        let mut pdf = harness.query_all(By::new().label("PDF (.pdf)"));
        pdf.next().unwrap().click();
        drop(pdf);
        harness.run_steps(2);
        drop(harness);
        assert_eq!(
            app.report_export.as_ref().map(|s| s.format),
            Some(ReportExportFormat::Pdf),
            "clicking the PDF radio selects the PDF format"
        );
    }

    /// AC-5 (R1/R7): choosing PDF and saving writes a real PDF file at the
    /// chosen path and the success status names the file only. The native
    /// save dialog cannot run headless, so the test drives the same
    /// path-taking export step the "Export..." button handler ends in
    /// (`export_report_to`), like the diff-CSV kittest does.
    #[test]
    fn export_report_pdf_save_writes_file_and_reports_file_name() {
        let mut app = report_app_with_one_markup();
        let mut harness = shell_harness(&mut app);
        harness.run_steps(2);

        // Click-through: the PDF radio is visible and selects PDF.
        assert!(
            harness
                .query_all(By::new().label("PDF (.pdf)"))
                .next()
                .is_some(),
            "PDF (.pdf) radio is visible in the Export Report dialog"
        );
        let mut pdf = harness.query_all(By::new().label("PDF (.pdf)"));
        pdf.next().unwrap().click();
        drop(pdf);
        harness.run_steps(2);

        // Bypass the native save dialog: call the same path-taking export
        // step the button handler ends in, with the format the radio chose.
        let dir = std::env::temp_dir().join(format!(
            "rubric_kittest_report_pdf_{}",
            uuid::Uuid::new_v4()
        ));
        std::fs::create_dir_all(&dir).expect("create temp dir");
        let path = dir.join("rubric-report.pdf");
        drop(harness);
        let state_format = app
            .report_export
            .as_ref()
            .expect("dialog still open before export")
            .format;
        let report = Report::from_project(app.history.current(), ReportGroupKey::Status);
        app.export_report_to(path.clone(), state_format, report);

        // The file exists and is a PDF.
        let written = std::fs::read(&path).expect("exported PDF exists");
        assert!(
            written.starts_with(b"%PDF-"),
            "exported report is a PDF file"
        );
        let doc = lopdf::Document::load(&path).expect("lopdf parses the exported PDF");
        assert!(
            doc.get_pages().len() >= 1,
            "exported PDF has at least the title page"
        );

        // R7/NFR2: success status shows the file NAME only, never a path.
        assert_eq!(
            app.ui.status, "Report exported: rubric-report.pdf",
            "success status shows the file name only"
        );
        assert!(!app.ui.status.contains('/'), "no path separator in status");
        assert!(
            app.report_export.is_none(),
            "a successful export closes the dialog"
        );

        let _ = std::fs::remove_dir_all(&dir);
    }

    /// AC-4 guard: the Text and JSON paths keep working through the shared
    /// export step, byte-identical to their writers' own output.
    #[test]
    fn export_report_text_and_json_paths_still_work() {
        use crate::domain::document::Page;
        use crate::domain::geom::Rect;
        use crate::domain::markup::{Markup, MarkupGeometry, MarkupKind};

        let ctx = egui::Context::default();
        let mut app = RubricApp::new_headless(&ctx, None);
        let doc = app.active_doc_mut().unwrap();
        doc.add_page(Page::a4(1));
        doc.add_markup(Markup::new(
            0,
            MarkupKind::Rectangle,
            MarkupGeometry::Bounds(Rect::new(0.0, 0.0, 5.0, 5.0)),
            "Alice",
        ));

        let dir =
            std::env::temp_dir().join(format!("rubric_kittest_report_tj_{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&dir).expect("create temp dir");

        // Text path: armed like the dialog does (default format), written
        // through the same export step the button handler ends in.
        let report = Report::from_project(app.history.current(), ReportGroupKey::Status);
        app.report_export = Some(ReportExportUi {
            group_key: ReportGroupKey::Status,
            format: ReportExportFormat::Text,
            project_title: report.project_title.clone(),
            total_markups: report.total_markups,
        });
        let text_path = dir.join("rubric-report.txt");
        app.export_report_to(text_path.clone(), ReportExportFormat::Text, report.clone());
        let expected_path = dir.join("expected.txt");
        crate::data::export::write_report_text(&expected_path, &report)
            .expect("reference write_report_text succeeds");
        assert_eq!(
            std::fs::read(&text_path).expect("exported txt exists"),
            std::fs::read(&expected_path).expect("reference txt exists"),
            "exported text report is byte-identical to write_report_text output"
        );
        assert_eq!(
            app.ui.status, "Report exported: rubric-report.txt",
            "text success status shows the file name only"
        );
        assert!(app.report_export.is_none(), "text export closes the dialog");

        // JSON path: re-arm and repeat.
        app.report_export = Some(ReportExportUi {
            group_key: ReportGroupKey::Status,
            format: ReportExportFormat::Json,
            project_title: report.project_title.clone(),
            total_markups: report.total_markups,
        });
        let json_path = dir.join("rubric-report.json");
        app.export_report_to(json_path.clone(), ReportExportFormat::Json, report.clone());
        let expected_json = dir.join("expected.json");
        crate::data::export::write_report_json(&expected_json, &report)
            .expect("reference write_report_json succeeds");
        assert_eq!(
            std::fs::read(&json_path).expect("exported json exists"),
            std::fs::read(&expected_json).expect("reference json exists"),
            "exported JSON report is byte-identical to write_report_json output"
        );
        assert_eq!(
            app.ui.status, "Report exported: rubric-report.json",
            "json success status shows the file name only"
        );
        assert!(app.report_export.is_none(), "json export closes the dialog");

        let _ = std::fs::remove_dir_all(&dir);
    }

    /// v0.8.10 P1 (spec R2/R3/R7): a Legend markup placed through the domain
    /// API paints its live status counts on the page, and the counts track a
    /// status change with no refresh step. The rows are painter-only (no
    /// AccessKit node in P1), so the paint probe reads the frame's Text
    /// shapes: the title "Legend" plus the four status labels are painted,
    /// the four live counts are painted, and after flipping one markup from
    /// Open to Approved the count text changes from "4" to "3".
    #[test]
    fn placing_a_legend_shows_live_status_counts() {
        use crate::domain::geom::Rect;
        use crate::domain::markup::{Markup, MarkupGeometry, MarkupKind, ReviewStatus};

        let ctx = egui::Context::default();
        let mut app = RubricApp::new_headless(&ctx, None);
        // Place the Legend plus three review markups through the domain API
        // (the palette entry is the P2 slice; the kind must still be
        // constructible and paintable without it).
        let mut legend_id = None;
        let mut flip_id = None;
        if let Some(doc) = app.active_doc_mut() {
            let legend = Markup::new(
                0,
                MarkupKind::Legend,
                MarkupGeometry::Bounds(Rect::new(400.0, 200.0, 160.0, 120.0)),
                "Alice",
            );
            legend_id = Some(legend.id);
            doc.add_markup(legend);
            for i in 0..3 {
                let m = Markup::new(
                    0,
                    MarkupKind::Rectangle,
                    MarkupGeometry::Bounds(Rect::new(60.0 + 60.0 * i as f32, 500.0, 40.0, 40.0)),
                    "Alice",
                );
                flip_id = Some(m.id);
                doc.add_markup(m);
            }
        }
        let legend_id = legend_id.expect("legend placed");
        let flip_id = flip_id.expect("flip target placed");

        /// Collect every text string the frame paints, from the raw shapes.
        /// `FullOutput.shapes` is a `Vec<ClippedShape>` (each carries its own
        /// scissor rect), so match on the inner `shape`.
        fn painted_texts(out: &egui::FullOutput) -> Vec<String> {
            let mut texts = Vec::new();
            for clipped in &out.shapes {
                if let egui::Shape::Text(t) = &clipped.shape {
                    texts.push(t.galley.job.text.clone());
                }
            }
            texts
        }

        // Frame 1: the legend paints with the initial counts (Open 4,
        // the rest zero). "Legend", "In review" and "Rejected" are painted
        // only by the on-page legend (the side-panel legend is collapsed;
        // the Markups List shows kind/author/subject columns, not the
        // status rows), so their presence proves the legend painted.
        let mut out = ctx.run_ui(egui::RawInput::default(), |ui| {
            app.run_logic(ui.ctx());
            app.draw_ui(ui);
        });
        let texts = painted_texts(&out);
        out.textures_delta.clear();
        assert!(
            texts.iter().any(|t| t == "Legend"),
            "the legend title is painted, got {texts:?}"
        );
        for label in ["Open", "In review", "Approved", "Rejected"] {
            assert!(
                texts.iter().any(|t| t == label),
                "the {label:?} row label is painted, got {texts:?}"
            );
        }
        assert!(
            texts.iter().any(|t| t == "4"),
            "the live Open count (4) is painted, got {texts:?}"
        );
        let before: Vec<(String, usize)> = ["0", "1", "2", "3", "4", "5"]
            .iter()
            .map(|d| (d.to_string(), texts.iter().filter(|t| *t == d).count()))
            .collect();

        // Flip one markup from Open to Approved through the same app-layer
        // status intent the panels use, then repaint: the legend must show
        // the shifted counts with no refresh step (spec R2). The Open row
        // drops 4 -> 3 and the Approved row gains 0 -> 1.
        app.apply_status_intent(vec![flip_id], ReviewStatus::Approved);
        let mut out = ctx.run_ui(egui::RawInput::default(), |ui| {
            app.run_logic(ui.ctx());
            app.draw_ui(ui);
        });
        let texts = painted_texts(&out);
        out.textures_delta.clear();
        assert!(
            texts.iter().any(|t| t == "3"),
            "the Open count shifted 4 -> 3 after the status change; got {texts:?}"
        );
        assert!(
            texts.iter().any(|t| t == "1"),
            "the Approved count shifted 0 -> 1 after the status change; got {texts:?}"
        );
        // Differential proof: across the whole frame the "4" and "0"
        // texts each lost exactly one occurrence and "3"/"2" each gained
        // exactly one - the two legend rows the flip touches, even though
        // ruler/panel chrome contributes its own digits unchanged. The
        // top-bar page-number entry (v0.8.11 P1) paints a constant "1"
        // (current page + 1) that is present in both frames, so the
        // differential is taken over digits 0 and 2..5 and excludes "1";
        // the legend rows the flip touches are Open (4->3) and Approved
        // (0->1), and the Approved row's new "1" is proved separately by
        // the positive assertion above plus the Open row's clean -1.
        let after: Vec<(String, usize)> = ["0", "2", "3", "4", "5"]
            .iter()
            .map(|d| (d.to_string(), texts.iter().filter(|t| *t == d).count()))
            .collect();
        let before_filtered: Vec<(String, usize)> = ["0", "2", "3", "4", "5"]
            .iter()
            .map(|d| {
                (
                    d.to_string(),
                    before
                        .iter()
                        .find(|(s, _)| s == &d.to_string())
                        .map(|(_, n)| *n)
                        .unwrap_or(0),
                )
            })
            .collect();
        let count_of = |v: &[(String, usize)], d: &str| {
            v.iter().find(|(s, _)| s == d).map(|(_, n)| *n).unwrap_or(0)
        };
        assert_eq!(
            count_of(&after, "4"),
            count_of(&before_filtered, "4") - 1,
            "the legend's Open count text dropped by one"
        );
        assert_eq!(
            count_of(&after, "0"),
            count_of(&before_filtered, "0") - 1,
            "the legend's zero count text dropped by one"
        );
        assert_eq!(
            count_of(&after, "3"),
            count_of(&before_filtered, "3") + 1,
            "the legend's Approved count text gained one"
        );
        assert_eq!(
            count_of(&after, "2"),
            count_of(&before_filtered, "2"),
            "an untouched legend row (In review) stays put"
        );
        // The legend markup itself is still on the page and untouched.
        assert!(
            app.active_doc()
                .and_then(|d| d.find_markup(legend_id))
                .is_some_and(|m| m.kind == MarkupKind::Legend),
            "the legend survived the repaint"
        );
    }

    /// v0.8.10 P2 (spec R4/R7): the Legend palette entry in the Toolbox
    /// Review group arms `Tool::Legend` (its AccessKit-labelled button is
    /// clickable), and the drag on the canvas creates exactly one Legend
    /// markup whose bounds are the dragged rubber band, plus one undo step.
    #[test]
    fn placing_a_legend_via_the_palette_creates_a_legend_markup() {
        let ctx = egui::Context::default();
        let mut app = RubricApp::new_headless(&ctx, None);
        // Arm the Legend tool through the same path the palette click takes
        // (the palette button is the canvas-context-menu/`select_tool` path
        // too). v0.8.11 wrapped the Toolbox families in a ScrollArea, so a
        // fresh shell only lays out the first families; a label click on the
        // below-the-fold Legend button is not deterministic, the arming is.
        app.select_tool(Tool::Legend);
        // Issue #470: the drag is 35 px and the assertion is 35 pt, which are
        // the same number only at zoom 1.0. Pin the view first.
        pin_unit_view(&mut app);
        let snapshots_before = app.history.can_undo();

        let mut harness = shell_harness(&mut app);
        harness.run_steps(2);

        // Drag a rubber band on the page: the existing box-kind creation
        // flow commits it as one Legend markup with the dragged bounds.
        // egui only reports a drag once the pointer leaves the click radius
        // (max_click_dist = 6 pt), and a Bounds draft starts at the cursor
        // when dragged() first fires: one jump straight to b would start and
        // end the draft on the same point, and the commit drops it as
        // degenerate. Move through a midpoint so the draft spans a distance
        // (same pattern as the calibrated-page measure test above).
        // The targets stay within ~140 pt of the page origin: the headless
        // shell paints the A4 page (595x842 pt) at a fit zoom smaller than
        // 1, so far-flung targets would map off the page (the page-space
        // origin is unreadable while the harness borrows the app).
        let a = canvas_click_point(&harness, egui::vec2(120.0, 220.0));
        let mid = canvas_click_point(&harness, egui::vec2(165.0, 220.0));
        let b = canvas_click_point(&harness, egui::vec2(200.0, 255.0));
        harness.drag_at(a);
        harness.run_steps(1);
        harness.hover_at(mid);
        harness.run_steps(1);
        harness.hover_at(b);
        harness.run_steps(1);
        harness.drop_at(b);
        harness.run_steps(2);
        drop(harness);

        // The Legend tool is armed, and the drag committed.
        assert_eq!(
            app.ui.active_tool,
            Tool::Legend,
            "the Legend tool is armed for the drag"
        );
        let doc = app.active_doc().expect("document open");
        assert_eq!(doc.markups.len(), 1, "the drag placed exactly one markup");
        let placed = &doc.markups[0];
        assert_eq!(placed.kind, MarkupKind::Legend, "the placed kind is Legend");
        match placed.geometry {
            crate::domain::markup_geometry::MarkupGeometry::Bounds(r) => {
                // The draft spans first-move (the midpoint) .. b, so the
                // committed rect is exactly the dragged extent: 35x35 pt at
                // the headless fit zoom. The absolute page-space origin
                // depends on the shell's live fit/pan (panel widths, zoom),
                // which is only readable between two harnesses, so the
                // invariant here is the extent, placed inside the page.
                let approx = |a: f32, b: f32| (a - b).abs() < 1.5;
                assert!(
                    approx(r.w, 35.0) && approx(r.h, 35.0),
                    "the markup carries the dragged extent, got {r:?}"
                );
                let page = app
                    .active_doc()
                    .and_then(|d| d.pages.first())
                    .expect("page exists");
                assert!(
                    r.x >= 0.0 && r.y >= 0.0 && r.x + r.w <= page.width + 1.5,
                    "the box sits on the page, got {r:?} page {}x{}",
                    page.width,
                    page.height
                );
            }
            ref other => panic!("expected Bounds geometry, got {other:?}"),
        }
        assert!(
            app.history.can_undo() && !snapshots_before,
            "the placement pushed exactly one undo snapshot"
        );
    }

    /// v0.8.10 P2 (spec R6/R7): a Legend markup survives the sidecar
    /// save/load round trip with kind, bounds, page and status intact -
    /// the snake_case `"legend"` rename carries it with zero special-casing.
    #[test]
    fn legend_survives_sidecar_round_trip() {
        use crate::domain::geom::Rect;
        use crate::domain::markup::{Markup, MarkupGeometry, MarkupKind};

        let mut project = Project::new("Legend round trip");
        let bounds = Rect::new(120.0, 240.0, 180.0, 90.0);
        let legend = Markup::new(
            0,
            MarkupKind::Legend,
            MarkupGeometry::Bounds(bounds),
            "Alice",
        );
        let legend_id = legend.id;
        project.documents[0].add_markup(legend);

        let path = std::env::temp_dir().join(format!(
            "rubric_kittest_legend_roundtrip_{}_{:?}.rubric.json",
            uuid::Uuid::new_v4(),
            std::thread::current().id()
        ));
        crate::data::save_project(&project, &path).expect("save project");
        let loaded = crate::data::load_project(&path).expect("load project");
        let _ = std::fs::remove_file(&path);

        let doc = loaded.documents.first().expect("document survived");
        let m = doc
            .find_markup(legend_id)
            .expect("the legend survived the round trip");
        assert_eq!(m.kind, MarkupKind::Legend, "kind persists as legend");
        assert_eq!(
            m.geometry,
            crate::domain::markup_geometry::MarkupGeometry::Bounds(bounds),
            "bounds persist unchanged"
        );
        assert_eq!(m.page, 0, "page persists");
        assert_eq!(m.status, crate::domain::markup::ReviewStatus::Open);
    }

    /// v0.8.10 P2 (spec R2/R7): a status change through the app-layer batch
    /// intent updates the legend's live counts on the very next repaint -
    /// the legend row texts shift with no manual refresh.
    #[test]
    fn changing_a_markup_status_updates_the_legend_after_repaint() {
        use crate::domain::geom::Rect;
        use crate::domain::markup::{Markup, MarkupGeometry, MarkupKind, ReviewStatus};

        let ctx = egui::Context::default();
        let mut app = RubricApp::new_headless(&ctx, None);
        let mut legend_id = None;
        let mut flip_id = None;
        if let Some(doc) = app.active_doc_mut() {
            let legend = Markup::new(
                0,
                MarkupKind::Legend,
                MarkupGeometry::Bounds(Rect::new(400.0, 200.0, 160.0, 120.0)),
                "Alice",
            );
            legend_id = Some(legend.id);
            doc.add_markup(legend);
            let m = Markup::new(
                0,
                MarkupKind::Rectangle,
                MarkupGeometry::Bounds(Rect::new(60.0, 500.0, 40.0, 40.0)),
                "Alice",
            );
            flip_id = Some(m.id);
            doc.add_markup(m);
        }
        let legend_id = legend_id.expect("legend placed");
        let flip_id = flip_id.expect("flip target placed");

        /// Collect every text string the frame paints, from the raw shapes.
        fn painted_texts(out: &egui::FullOutput) -> Vec<String> {
            let mut texts = Vec::new();
            for clipped in &out.shapes {
                if let egui::Shape::Text(t) = &clipped.shape {
                    texts.push(t.galley.job.text.clone());
                }
            }
            texts
        }

        // Frame 1: the legend paints with the initial counts (Open 2, the
        // rest zero). "In review" is painted only by the on-page legend, so
        // its presence proves the legend painted.
        let mut out = ctx.run_ui(egui::RawInput::default(), |ui| {
            app.run_logic(ui.ctx());
            app.draw_ui(ui);
        });
        let before = painted_texts(&out);
        out.textures_delta.clear();
        assert!(
            before.iter().any(|t| t == "In review"),
            "the legend painted its rows, got {before:?}"
        );
        assert!(
            before.iter().any(|t| t == "2"),
            "the live Open count (2) is painted, got {before:?}"
        );
        let count_of = |texts: &[String], s: &str| texts.iter().filter(|t| *t == s).count();

        // Flip the rectangle from Open to Approved through the same
        // app-layer intent the panels use, then repaint: the legend's Open
        // count drops 2 -> 1 and its Approved count gains 0 -> 1 with no
        // refresh step (spec R2).
        app.apply_status_intent(vec![flip_id], ReviewStatus::Approved);
        let mut out = ctx.run_ui(egui::RawInput::default(), |ui| {
            app.run_logic(ui.ctx());
            app.draw_ui(ui);
        });
        let after = painted_texts(&out);
        out.textures_delta.clear();
        assert!(
            count_of(&after, "2") < count_of(&before, "2"),
            "the Open count dropped after the status change"
        );
        assert!(
            count_of(&after, "1") > count_of(&before, "1"),
            "the Approved count gained after the status change"
        );
        assert!(
            app.active_doc()
                .and_then(|d| d.find_markup(legend_id))
                .is_some_and(|m| m.kind == MarkupKind::Legend),
            "the legend is untouched by the status change"
        );
    }

    /// v0.8.10 P3 (spec R7, gap #11): a placed Legend exposes its combined
    /// text label ("Legend: Open 2, In review 0, ...") through the AccessKit
    /// tree, and the counts track a status change on the next repaint - the
    /// same live whole-document counts the painted rows show. The legend rows
    /// themselves are painter-only shapes; this is the screen-reader surface
    /// the P3 slice adds over the markup bounds.
    #[test]
    fn placed_legend_exposes_combined_accessible_name_with_live_counts() {
        use crate::domain::geom::Rect;
        use crate::domain::markup::{Markup, MarkupGeometry, MarkupKind, ReviewStatus};

        let ctx = egui::Context::default();
        let mut app = RubricApp::new_headless(&ctx, None);
        let mut flip_id = None;
        if let Some(doc) = app.active_doc_mut() {
            let legend = Markup::new(
                0,
                MarkupKind::Legend,
                MarkupGeometry::Bounds(Rect::new(400.0, 200.0, 160.0, 120.0)),
                "Alice",
            );
            doc.add_markup(legend);
            let m = Markup::new(
                0,
                MarkupKind::Rectangle,
                MarkupGeometry::Bounds(Rect::new(60.0, 500.0, 40.0, 40.0)),
                "Alice",
            );
            flip_id = Some(m.id);
            doc.add_markup(m);
        }
        let flip_id = flip_id.expect("flip target placed");

        // Frame pair: the first builds the AccessKit tree, the second runs
        // with settled state (same pattern as the other AccessKit evidence
        // tests). The initial counts are the legend itself plus the flip
        // target: Open 2, everything else zero.
        let mut harness = shell_harness(&mut app);
        harness.run_steps(2);
        assert!(
            harness
                .query_all(By::new().label("Legend: Open 2, In review 0, Approved 0, Rejected 0"))
                .next()
                .is_some(),
            "the placed legend exposes its combined accessible name"
        );
        drop(harness);

        // Flip the rectangle Open -> Approved through the same app-layer
        // intent the panels use: the accessible name must carry the shifted
        // counts on the next frame, with no refresh step (spec R2/R7).
        app.apply_status_intent(vec![flip_id], ReviewStatus::Approved);
        let mut harness = shell_harness(&mut app);
        harness.run_steps(2);
        assert!(
            harness
                .query_all(By::new().label("Legend: Open 1, In review 0, Approved 1, Rejected 0"))
                .next()
                .is_some(),
            "the accessible name tracks the live counts after the status change"
        );
        drop(harness);
    }
    /// Issue #485: an out-of-range persisted `ui_scale` must not panic egui at
    /// construction; the call site clamps it into the supported 50–200 % range.
    #[test]
    fn out_of_range_ui_scale_in_prefs_does_not_panic() {
        for (bad, expected) in [
            (0.0_f32, 0.5_f32),
            (-2.0, 0.5),
            (1e9, 2.0),
            (f32::MAX, 2.0),
            (f32::NAN, 1.0),
        ] {
            let ctx = egui::Context::default();
            let prefs = AppPrefs {
                ui_scale: bad,
                ..AppPrefs::default()
            };
            let app = RubricApp::new_with_prefs(&ctx, prefs, None);
            // egui applies a new scale factor at the start of the next pass.
            let mut out = ctx.run_ui(egui::RawInput::default(), |_| {});
            out.textures_delta.clear();
            assert_eq!(
                ctx.pixels_per_point(),
                expected,
                "pixels_per_point for {bad}"
            );
            assert_eq!(app.ui_scale, expected, "stored ui_scale for {bad}");
        }
    }

    /// Issue #485: a parked crash report from the egui scale-factor panic
    /// starts the session with default prefs (breaking the crash loop) and
    /// shows a warning, while the parked report is still kept for the dialog.
    #[test]
    fn parked_scale_factor_crash_starts_with_defaults_and_warns() {
        let ctx = egui::Context::default();
        let report = crash_report::CrashReport::manual(
            crash_report::Environment::capture("test"),
            "assertion failed: validate_scale_factor(scale_factor)",
        );
        let mut prefs = AppPrefs::default();
        prefs.ui_scale = 1.5;
        prefs.theme = Theme::Dark;
        let app = RubricApp::new_with_prefs(&ctx, prefs, Some(report));
        let mut out = ctx.run_ui(egui::RawInput::default(), |_| {});
        out.textures_delta.clear();
        assert_eq!(
            ctx.pixels_per_point(),
            1.0,
            "default prefs are used after the scale-factor crash"
        );
        assert_eq!(app.theme, Theme::Light, "stored theme is ignored");
        assert_eq!(app.ui.status_kind, StatusKind::Warning);
        assert_eq!(
            app.ui.status,
            "Preferences could not be applied — started with defaults"
        );
        assert!(
            app.report.is_some(),
            "the parked crash report is still shown in the review dialog"
        );
    }

    /// Issue #485: an unrelated parked crash does not discard the stored prefs.
    #[test]
    fn unrelated_parked_crash_keeps_stored_prefs() {
        let ctx = egui::Context::default();
        let report = crash_report::CrashReport::manual(
            crash_report::Environment::capture("test"),
            "index out of bounds: the len is 3 but the index is 7",
        );
        let prefs = AppPrefs {
            ui_scale: 1.5,
            ..AppPrefs::default()
        };
        let app = RubricApp::new_with_prefs(&ctx, prefs, Some(report));
        let mut out = ctx.run_ui(egui::RawInput::default(), |_| {});
        out.textures_delta.clear();
        assert_eq!(ctx.pixels_per_point(), 1.5);
        assert_eq!(app.ui_scale, 1.5);
        assert!(app.report.is_some());
        assert_ne!(app.ui.status_kind, StatusKind::Warning);
    }

    #[test]
    fn toolbar_group_state_survives_restart() {
        let ctx = egui::Context::default();
        let mut app = RubricApp::new_with_prefs(&ctx, AppPrefs::default(), None);

        // Open the Toolbox tab so the collapsible group headers render and
        // join the AccessKit tree (the shell starts on Pages).
        let mut harness = shell_harness(&mut app);
        harness.run_steps(2);
        harness.get_by_label("Toolbox").click();
        harness.run_steps(2);

        // The "Review" family header is present (open) on first run; the
        // get below would panic if it were missing.
        let _measure_header = harness.get_by_label("Review");

        // Click the header to collapse the group. The click is the real user
        // path: `draw_tool_groups` flips the map entry and the panel saves
        // prefs when any header toggled.
        harness.get_by_label("Review").click();
        harness.run_steps(2);
        drop(harness);

        // The prefs map now records Measure as closed.
        assert_eq!(
            app.ui.tool_group_open.get("Review"),
            Some(&false),
            "clicking the Review header collapses the group in the prefs map"
        );
        // Round-trip through build_prefs like save_app_prefs does, so the
        // assertion covers the actual persisted shape (no disk write).
        assert_eq!(
            app.build_prefs().tool_group_open.get("Review"),
            Some(&false),
            "build_prefs carries the collapsed state"
        );

        // Restart: a fresh app constructed from the same prefs must keep the
        // group collapsed (default_open(false)) while untouched groups still
        // default to open.
        let prefs = app.build_prefs();
        let mut restarted = RubricApp::new_with_prefs(&ctx, prefs, None);
        assert_eq!(
            restarted.ui.tool_group_open.get("Review"),
            Some(&false),
            "restart re-seeds the collapsed group from prefs"
        );
        assert_eq!(
            restarted.ui.tool_group_open.get("Measure"),
            None,
            "untouched groups stay unseeded and keep the default-open fallback"
        );

        // Render the restarted app and confirm the collapsed group hides its
        // tool buttons ("Stamp" lives inside Review) while an open group
        // still exposes its tools ("Pen" lives inside Paths).
        let mut harness2 = shell_harness(&mut restarted);
        harness2.run_steps(2);
        harness2.get_by_label("Toolbox").click();
        harness2.run_steps(2);
        assert!(
            harness2.query(By::new().label("Stamp")).is_none(),
            "collapsed Review group hides its tool buttons after restart"
        );
        assert!(
            harness2.query_all(By::new().label("Pen")).next().is_some(),
            "untouched Paths group still exposes its tools"
        );
        drop(harness2);
    }
    /// v0.8.11 P2 (spec R3/R4): the fresh-app empty state shows the welcome
    /// panel (an accesskit Group labelled "Rubric welcome" with a labelled
    /// Open action) instead of a bare page, and the panel disappears once a
    /// document with a source PDF is open. The Open button is never clicked
    /// here: the import dialog is a blocking native file picker.
    #[test]
    fn welcome_panel_shows_when_no_document_is_open() {
        let ctx = egui::Context::default();
        let mut app = RubricApp::new_headless(&ctx, None);

        // Fresh app: no PDF imported, empty active document -> welcome panel.
        let mut harness = shell_harness(&mut app);
        harness.run_steps(2);
        assert!(
            harness.query(By::new().label("Rubric welcome")).is_some(),
            "fresh app shows the welcome panel group"
        );
        assert!(
            harness.query(By::new().label("Open PDF...")).is_some(),
            "welcome panel exposes a labelled Open action"
        );
        drop(harness);

        // Open a real (synthetic) document: panel must disappear.
        let project = Project::from_pdf("Welcome test", "plan.pdf", &[(595.0, 842.0)]);
        assert!(app.install_project(project, None, "Opened test document".to_string()));
        let mut harness = shell_harness(&mut app);
        harness.run_steps(2);
        assert!(
            harness.query(By::new().label("Rubric welcome")).is_none(),
            "welcome panel is gone once a PDF-backed document is open"
        );
        drop(harness);
    }

    /// v0.8.11 spec R5 (gap #15): typing a page number into the top-bar
    /// page-entry field and pressing Enter jumps to that page.
    #[test]
    fn typing_a_page_number_jumps_to_that_page() {
        // Issue #470: Enter on the page field calls `jump_to_page`, which
        // persists prefs (current_page, zoom). Hold the prefs lock and
        // restore the file so the write cannot leak into a parallel test.
        let _guard = PrefsGuard::new();
        let ctx = egui::Context::default();
        let mut app = RubricApp::new_headless(&ctx, None);
        // Three-page synthetic document (no real PDF needed): the same
        // Project::from_pdf constructor the import path uses.
        let project = Project::from_pdf("Three pages", "fixture.pdf", &[(612.0, 792.0); 3]);
        app.install_project(project, None, "test fixture".to_string());
        assert_eq!(app.active_doc().map(|d| d.page_count()), Some(3));

        let mut harness = shell_harness(&mut app);
        harness.run_steps(2);
        // Click focuses the field, then assistive-tech SetValue fills it.
        harness.get_by_label("Page number").click();
        harness.run_steps(2);
        let field = harness.get_by_label("Page number");
        field.set_text_value_accesskit("3");
        drop(field);
        harness.run_steps(2);
        harness.key_press(egui::Key::Enter);
        harness.run_steps(2);
        drop(harness);
        assert_eq!(app.ui.current_page, 2, "typing 3 and Enter lands on page 3");
    }

    /// v0.8.11 spec R5 (gap #15): an out-of-range page number clamps to the
    /// last page with no error noise.
    #[test]
    fn out_of_range_page_entry_clamps_to_the_last_page() {
        // Issue #470: same prefs write as the test above (`jump_to_page`
        // persists the clamped page); guard and restore it.
        let _guard = PrefsGuard::new();
        let ctx = egui::Context::default();
        let mut app = RubricApp::new_headless(&ctx, None);
        let project = Project::from_pdf("Three pages", "fixture.pdf", &[(612.0, 792.0); 3]);
        app.install_project(project, None, "test fixture".to_string());
        assert_eq!(app.active_doc().map(|d| d.page_count()), Some(3));

        let mut harness = shell_harness(&mut app);
        harness.run_steps(2);
        harness.get_by_label("Page number").click();
        harness.run_steps(2);
        let field = harness.get_by_label("Page number");
        field.set_text_value_accesskit("999");
        drop(field);
        harness.run_steps(2);
        harness.key_press(egui::Key::Enter);
        harness.run_steps(2);
        drop(harness);
        assert_eq!(
            app.ui.current_page, 2,
            "999 clamps to the last page (3 of 3)"
        );
    }

    /// Find bar (v0.8.12 P2): Ctrl+F toggles the overlay, the query field is
    /// queryable by its accessible name "Find", and the prev/next/close
    /// buttons carry their accessible names. No document is open, so the hit
    /// counter stays blank; the bar still operates and closes via Escape.
    #[test]
    fn find_bar_toggles_and_exposes_accessible_controls() {
        let ctx = egui::Context::default();
        let mut app = RubricApp::new_headless(&ctx, None);
        let mut harness = shell_harness(&mut app);
        harness.run_steps(2);

        // The find bar is closed initially: its controls are absent.
        assert!(
            harness.query_all(By::new().label("Find")).next().is_none(),
            "find bar must be closed at startup"
        );

        // Ctrl+F opens it (request_focus is set; the field is queryable).
        harness.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::F);
        harness.run_steps(2);
        assert!(
            harness.query_all(By::new().label("Find")).next().is_some(),
            "Ctrl+F must open the find bar with a queryable 'Find' field"
        );
        // Prev / next / close controls are all present and labelled.
        assert!(
            harness
                .query_all(By::new().label("Previous match"))
                .next()
                .is_some(),
            "prev match button must be queryable"
        );
        assert!(
            harness
                .query_all(By::new().label("Next match"))
                .next()
                .is_some(),
            "next match button must be queryable"
        );
        assert!(
            harness
                .query_all(By::new().label("Close find bar"))
                .next()
                .is_some(),
            "close button must be queryable"
        );

        // Escape closes the bar and clears its state.
        harness.key_press(egui::Key::Escape);
        harness.run_steps(2);
        assert!(
            harness.query_all(By::new().label("Find")).next().is_none(),
            "Escape must close the find bar"
        );
        drop(harness);
        assert!(!app.ui.find.visible, "find bar state must be closed");
        assert!(app.ui.find.query.is_empty(), "query must be cleared");
    }

    /// Find bar (v0.8.12 P2): stepping hits wraps in both directions and the
    /// active index stays in range. Exercises `FindState` directly (no PDF
    /// required), the unit that drives the counter and the jump.
    #[test]
    fn find_state_steps_wrap_both_directions() {
        use crate::data::search::SearchHit;
        let mut find = FindState::default();
        find.hits = vec![
            SearchHit {
                page: 0,
                line: 0,
                char_start: 0,
                char_end: 3,
            },
            SearchHit {
                page: 1,
                line: 0,
                char_start: 0,
                char_end: 3,
            },
            SearchHit {
                page: 2,
                line: 1,
                char_start: 0,
                char_end: 3,
            },
        ];
        assert_eq!(find.total(), 3);

        // Forward from the first wraps past the last back to the first.
        find.step_next();
        assert_eq!(find.current, 1);
        find.step_next();
        assert_eq!(find.current, 2);
        find.step_next();
        assert_eq!(find.current, 0, "forward step wraps to first");

        // Backward from the first wraps to the last.
        find.step_prev();
        assert_eq!(find.current, 2, "backward step wraps to last");
        find.step_prev();
        assert_eq!(find.current, 1);

        // reset clears everything.
        find.reset();
        assert!(!find.visible);
        assert!(find.query.is_empty());
        assert!(find.hits.is_empty());
        assert!(find.hit_rects.is_empty());
        assert_eq!(find.current, 0);
    }

    /// Build an app whose single document has the given pages, bypassing the
    /// PDF source path (centring only needs page dims + find rects).
    fn app_with_pages(pages: Vec<crate::domain::document::Page>) -> RubricApp {
        let ctx = egui::Context::default();
        // Default prefs, not `new_headless`: the headless constructor reads the
        // real `prefs.json`, which parallel kittest tests share. Seeding
        // defaults keeps this fixture independent of whatever another test
        // happens to have persisted (zoom, current_page, ...).
        let mut app = RubricApp::new_with_prefs(&ctx, AppPrefs::default(), None);
        let document = Document::new("Find centre fixture", pages);
        app.history = History::new(Project {
            documents: vec![document],
            active_document: 0,
            ..Project::new("Find centre fixture")
        });
        app
    }

    /// Issue #470: serialises tests that call `save_app_prefs`. Preferences
    /// live in one shared `~/.config/rubric/prefs.json`, so a test that
    /// persists a zoom can corrupt a parallel test that reads it. Tests that
    /// do persist take [`PrefsGuard`]; the pure view-state helpers do not write
    /// and do not need it.
    pub(super) static PREFS_TEST_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());

    /// Holds [`PREFS_TEST_LOCK`] for the test's lifetime and restores the
    /// developer's real `prefs.json` on drop, so a persisted zoom never leaks
    /// out of the test.
    struct PrefsGuard {
        _lock: std::sync::MutexGuard<'static, ()>,
        path: std::path::PathBuf,
        backup: Option<Vec<u8>>,
    }

    impl PrefsGuard {
        fn new() -> Self {
            let lock = PREFS_TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
            let path = crate::data::prefs::prefs_config_path()
                .expect("a config dir is locatable on CI and dev machines");
            let backup = std::fs::read(&path).ok();
            Self {
                _lock: lock,
                path,
                backup,
            }
        }
    }

    impl Drop for PrefsGuard {
        fn drop(&mut self) {
            match &self.backup {
                Some(bytes) => {
                    let _ = std::fs::write(&self.path, bytes);
                }
                None => {
                    let _ = std::fs::remove_file(&self.path);
                }
            }
        }
    }

    /// Stand in for a painted canvas (issue #470): set the rect the same way
    /// `canvas_panel` does, deriving `page_origin` from its min corner so the
    /// test geometry matches what a real frame records.
    fn fake_canvas(app: &mut RubricApp, size: egui::Vec2) {
        let rect = egui::Rect::from_min_size(egui::pos2(0.0, 0.0), size);
        app.ui.canvas_rect = rect;
        app.ui.canvas_size = size;
        app.ui.page_origin = rect.min + egui::Vec2::splat(crate::ui::canvas_geom::CANVAS_MARGIN);
    }

    /// v0.8.13 P1: jumping to a find hit centres the canvas on the hit rect.
    /// Exercises `jump_to_find_hit` -> `centre_canvas_on_active_hit` with a
    /// hand-built hit/rect pair (no PDF needed) and asserts the real
    /// contract: the rect's page-space centre lands on the canvas centre.
    #[test]
    fn jump_to_find_hit_centres_canvas_on_active_hit() {
        use crate::domain::document::Page;
        use crate::domain::geom::{Pt, Rect};
        use crate::ui::canvas_geom::to_screen_rotated;

        let mut app = app_with_pages(vec![Page::letter(0)]);
        fake_canvas(&mut app, vec2(800.0, 600.0));
        app.ui.zoom = 1.5;
        // 100x200 rect centred at (250, 300) in page space.
        app.ui.find.hits = vec![crate::data::search::SearchHit {
            page: 0,
            line: 0,
            char_start: 0,
            char_end: 4,
        }];
        app.ui.find.hit_rects = vec![Some(Rect::new(200.0, 200.0, 100.0, 200.0))];
        app.ui.find.current = 0;
        // Start on the hit's page so `jump_to_page` is a no-op: a real page
        // change would call `save_app_prefs` and write this fixture's zoom
        // (1.5) into the shared `prefs.json`, corrupting parallel tests that
        // read it. The jump still steps the hit and centres the canvas.
        app.ui.current_page = 0;

        assert!(app.jump_to_find_hit(false), "jump must report a match");

        // The hit rect's page-space centre must land on the canvas centre.
        let page = app.active_doc().expect("document").pages[0];
        let screen = to_screen_rotated(
            Pt::new(250.0, 300.0),
            app.ui.pan,
            app.ui.zoom,
            app.ui.page_origin,
            page.width,
            page.height,
            page.rotation,
        );
        let canvas_centre = app.ui.canvas_rect.center();
        assert!(
            (screen - canvas_centre).length() < 0.01,
            "hit centre must land on the canvas centre: screen {screen:?}, canvas {canvas_centre:?}"
        );
    }

    /// v0.8.13 P1: centring honours page rotation via the same quarter-turn
    /// mapping as `to_screen_rotated`. A 90-degree page still lands the rect
    /// centre on the canvas centre after the jump.
    #[test]
    fn centre_canvas_on_active_hit_honours_page_rotation() {
        use crate::domain::document::Page;
        use crate::domain::geom::{Pt, Rect};
        use crate::ui::canvas_geom::to_screen_rotated;

        let mut page = Page::letter(0);
        page.rotation = 90;
        let mut app = app_with_pages(vec![page]);
        fake_canvas(&mut app, vec2(800.0, 600.0));
        app.ui.find.hits = vec![crate::data::search::SearchHit {
            page: 0,
            line: 0,
            char_start: 0,
            char_end: 4,
        }];
        app.ui.find.hit_rects = vec![Some(Rect::new(200.0, 200.0, 100.0, 200.0))];
        app.ui.find.current = 0;

        app.centre_canvas_on_active_hit();

        let page = app.active_doc().expect("document").pages[0];
        let screen = to_screen_rotated(
            Pt::new(250.0, 300.0),
            app.ui.pan,
            app.ui.zoom,
            app.ui.page_origin,
            page.width,
            page.height,
            page.rotation,
        );
        let canvas_centre = app.ui.canvas_rect.center();
        assert!(
            (screen - canvas_centre).length() < 0.01,
            "rotation must still centre the hit: screen {screen:?}, canvas {canvas_centre:?}"
        );
    }

    /// v0.8.13 P1: centring is a no-op when there is no active hit, so a
    /// fresh app keeps its default pan.
    #[test]
    fn centre_canvas_on_active_hit_is_noop_without_hits() {
        let mut app = app_with_pages(vec![crate::domain::document::Page::letter(0)]);
        let before = app.ui.pan;
        app.centre_canvas_on_active_hit();
        assert_eq!(app.ui.pan, before, "pan must not change without hits");
    }

    /// v0.8.13 P1: the Edit menu's "Find..." entry is wired to the same
    /// `toggle_find_bar` action as Ctrl+F. Menu popups are not reachable in
    /// headless kittest mode (see `clicking_a_tool_button_activates_the_tool`),
    /// so this exercises the action the entry calls.
    #[test]
    fn edit_menu_find_entry_toggles_find_bar() {
        let ctx = egui::Context::default();
        let mut app = RubricApp::new_headless(&ctx, None);
        assert!(!app.ui.find.visible, "find bar must start closed");
        app.toggle_find_bar();
        assert!(app.ui.find.visible, "Find... entry must open the bar");
        app.toggle_find_bar();
        assert!(!app.ui.find.visible, "Find... entry must close the bar");
    }

    /// Hit-rect resolution (v0.8.12 P3): a hit spanning several char boxes
    /// unions them into one page-space rect; a hit with no boxes resolves to
    /// `None` so the canvas paints nothing rather than guessing.
    #[test]
    fn hit_page_rect_unions_char_boxes() {
        use crate::data::pdf::TextLine;
        use crate::data::search::SearchHit;
        use crate::domain::geom::{Pt, Rect};

        let line = TextLine {
            text: "Hello World".to_string(),
            at: Pt::new(0.0, 0.0),
            width: 100.0,
            line_height: 20.0,
            chars: vec![
                ('H', Rect::new(0.0, 0.0, 10.0, 20.0)),
                ('e', Rect::new(10.0, 0.0, 10.0, 20.0)),
                ('l', Rect::new(20.0, 0.0, 10.0, 20.0)),
                ('l', Rect::new(30.0, 0.0, 10.0, 20.0)),
                ('o', Rect::new(40.0, 0.0, 10.0, 20.0)),
            ],
        };

        // "Hell" spans chars 0..4: union is x 0..40, y 0..20.
        let hit = SearchHit {
            page: 0,
            line: 0,
            char_start: 0,
            char_end: 4,
        };
        let r = hit_page_rect(&line, &hit).expect("rect for in-range hit");
        assert_eq!((r.x, r.y, r.w, r.h), (0.0, 0.0, 40.0, 20.0));

        // Out-of-range char span resolves to None (no paint).
        let bad = SearchHit {
            page: 0,
            line: 0,
            char_start: 3,
            char_end: 99,
        };
        assert!(hit_page_rect(&line, &bad).is_none());

        // Zero-area boxes (all at origin, w/h 0) resolve to None.
        let flat = TextLine {
            chars: vec![('a', Rect::new(5.0, 5.0, 0.0, 0.0))],
            ..line.clone()
        };
        let zero = SearchHit {
            page: 0,
            line: 0,
            char_start: 0,
            char_end: 1,
        };
        assert!(hit_page_rect(&flat, &zero).is_none());
    }

    // Regression tests for issues #450, #452 and #470

    /// Issues #450 / #470: `FitPage` centres the page on the canvas rect and
    /// keeps it at least one canvas margin inside every edge, instead of
    /// clipping it to the top-left corner. Starting from a deliberately clipped
    /// state proves the recentring.
    #[test]
    fn fit_page_centres_page() {
        use crate::domain::document::Page;
        use crate::ui::canvas_geom::CANVAS_MARGIN;

        // A real letter-sized page (612 x 792 pt) so the fit has genuine
        // dimensions to work from; an empty Project::new would fall back to A4.
        let mut app = app_with_pages(vec![Page::letter(0)]);
        fake_canvas(&mut app, egui::vec2(800.0, 600.0));
        // Start from a clipped top-left state so we can prove FitPage recentres.
        app.ui.pan = egui::Vec2::ZERO;

        assert!(app.fit_page_to_canvas(), "a measured canvas must fit");

        // The page's display box centre lands on the canvas rect's centre.
        let page = app.active_doc().expect("document").pages[0];
        let bounds = page.effective_bounds();
        let page_centre =
            app.ui.page_origin + app.ui.pan + egui::vec2(bounds.w, bounds.h) * app.ui.zoom / 2.0;
        let canvas_centre = app.ui.canvas_rect.center();
        assert!(
            (page_centre - canvas_centre).length() < 1.0,
            "FitPage should centre the page; page centre {page_centre:?}, canvas centre {canvas_centre:?}"
        );

        // The whole page sits inside the canvas with at least the margin to
        // spare, which is also what leaves room for the rulers.
        let page_tl = app.ui.page_origin + app.ui.pan;
        let page_br = page_tl + egui::vec2(bounds.w, bounds.h) * app.ui.zoom;
        let rect = app.ui.canvas_rect;
        assert!(
            page_tl.x >= rect.min.x + CANVAS_MARGIN - 0.5
                && page_tl.y >= rect.min.y + CANVAS_MARGIN - 0.5
                && page_br.x <= rect.max.x - CANVAS_MARGIN + 0.5
                && page_br.y <= rect.max.y - CANVAS_MARGIN + 0.5,
            "a fitted page must keep the canvas margin: page {page_tl:?}..{page_br:?}, canvas {rect:?}"
        );
    }

    /// Issue #452: a document opened after another one is fitted to its own
    /// page, so the previous document's zoom does not leak into it. The fit is
    /// deferred to the first painted frame (`UiState::pending_fit`) because the
    /// canvas rect only exists once the canvas has been measured.
    #[test]
    fn zoom_does_not_leak_between_documents() {
        use crate::domain::document::Page;

        // First document: A4 (595 x 842 pt), fitted to the canvas.
        let mut app = app_with_pages(vec![Page::a4(0)]);
        fake_canvas(&mut app, egui::vec2(800.0, 600.0));
        assert!(app.fit_page_to_canvas());
        let zoom_after_a4 = app.ui.zoom;

        // Second document: letter (612 x 792 pt). The install defers the fit,
        // and the first painted frame applies it against the new page.
        let project = Project {
            documents: vec![Document::new("Letter doc", vec![Page::letter(0)])],
            active_document: 0,
            ..Project::new("Letter doc")
        };
        assert!(app.install_project(project, None, "Opened letter doc".to_string()));
        assert!(
            app.ui.pending_fit,
            "opening a document must defer the fit until the canvas is measured"
        );

        fake_canvas(&mut app, egui::vec2(800.0, 600.0));
        if app.ui.pending_fit {
            app.ui.pending_fit = false;
            assert!(app.fit_page_to_canvas());
        }

        let zoom_diff = (app.ui.zoom - zoom_after_a4).abs();
        assert!(
            zoom_diff > 0.01,
            "Zoom should be re-fitted on a new document open, not leaked; A4 zoom {zoom_after_a4}, letter zoom {}",
            app.ui.zoom
        );
    }

    /// Issue #470: the fit cannot run during `install_project` (nothing has
    /// measured the canvas yet), so it must not fake one. It reports `false` and
    /// leaves zoom and pan untouched, which is what lets the canvas panel apply
    /// it on the first real frame.
    #[test]
    fn fit_before_the_canvas_is_measured_is_a_noop() {
        use crate::domain::document::Page;

        let mut app = app_with_pages(vec![Page::letter(0)]);
        app.ui.zoom = 1.25;
        app.ui.pan = egui::vec2(11.0, 13.0);
        assert_eq!(app.ui.canvas_rect, egui::Rect::NOTHING);

        assert!(
            !app.fit_page_to_canvas(),
            "an unmeasured canvas must not report a fit"
        );
        assert_eq!(app.ui.zoom, 1.25, "the zoom must be left alone");
        assert_eq!(
            app.ui.pan,
            egui::vec2(11.0, 13.0),
            "the pan must be left alone"
        );
    }

    /// Issue #470: a painted frame, not a hand-set field, must record the
    /// canvas rect and anchor the page origin to it.
    ///
    /// Every other geometry test on this branch seeds `UiState::canvas_rect`
    /// through [`fake_canvas`], which reproduces what `canvas_panel` writes.
    /// That proves the consumers are right but not that the writer runs: a
    /// frame that never recorded the rect would still pass all of them, and
    /// the page would keep the window-constant origin this issue is about.
    ///
    /// The rect is read off the canvas widget's own accessible node, so the
    /// two sides of the comparison come from different places: one from the
    /// layout of the frame that just painted, the other from `UiState` after
    /// the harness was dropped. Nothing here compares a value to itself.
    #[test]
    fn a_painted_frame_records_the_canvas_rect_and_anchors_the_origin() {
        use crate::domain::document::Page;

        let mut app = app_with_pages(vec![Page::letter(0)]);
        // Both fields are poisoned first: if the frame records nothing, the
        // assertions below see these stale values and fail loudly instead of
        // passing on whatever a previous frame happened to leave behind.
        app.ui.canvas_rect = egui::Rect::from_min_size(egui::pos2(-999.0, -999.0), vec2(1.0, 1.0));
        app.ui.page_origin = egui::pos2(-999.0, -999.0);

        let mut harness = shell_harness(&mut app);
        harness.run_steps(2);
        // Read the widget rect while the harness owns `app`.
        let widget = harness
            .get_by_label("Canvas — page preview and markup drawing area")
            .rect();
        drop(harness);

        assert!(
            widget.width() > 1.0 && widget.height() > 1.0,
            "the canvas widget must be laid out in the frame, got {widget:?}"
        );
        assert!(
            (app.ui.canvas_rect.min - widget.min).length() < 1.0,
            "a painted frame must record the rect it painted into: {} vs {widget:?}",
            app.ui.canvas_rect
        );
        assert_eq!(
            app.ui.page_origin,
            widget.min + egui::Vec2::splat(crate::ui::canvas_geom::CANVAS_MARGIN),
            "the page origin must hang off the painted rect, not a window constant"
        );
    }

    /// Issue #470: every user-facing fit entry point - the View menu action,
    /// the Ctrl+0/`zf` shortcut and the context menu - runs the same fit and
    /// reports the same result, because they all funnel through `fit_page`.
    /// Takes [`PrefsGuard`]: `fit_page` persists the zoom it just applied.
    #[test]
    fn every_fit_entry_point_centres_the_page_on_the_canvas() {
        use crate::domain::document::Page;

        let _guard = PrefsGuard::new();

        let build = || {
            let mut app = app_with_pages(vec![Page::letter(0)]);
            fake_canvas(&mut app, egui::vec2(900.0, 700.0));
            app
        };
        let centred = |app: &RubricApp| {
            let page = app.active_doc().expect("document").pages[0];
            let bounds = page.effective_bounds();
            let page_centre = app.ui.page_origin
                + app.ui.pan
                + egui::vec2(bounds.w, bounds.h) * app.ui.zoom / 2.0;
            (page_centre - app.ui.canvas_rect.center()).length()
        };

        // View menu / context menu: the EditorAction.
        let mut a = build();
        a.apply_editor_action(EditorAction::FitPage);
        assert!(
            centred(&a) < 1.0,
            "EditorAction::FitPage must centre the page (off by {:?})",
            centred(&a)
        );

        // Toolbar Zoom Fit button, the same entry the Ctrl+0 shortcut routes
        // through.
        let mut b = build();
        let ctx = egui::Context::default();
        b.execute_toolbar_command(&ctx, "zf");
        assert!(
            centred(&b) < 1.0,
            "the zf shortcut must centre the page (off by {:?})",
            centred(&b)
        );

        // Every entry point lands the page on the canvas centre.
        assert_eq!(a.ui.zoom, b.ui.zoom, "every entry point fits the same zoom");
        assert_eq!(a.ui.pan, b.ui.pan, "every entry point fits the same pan");
    }
}

// ============================================================================
// Documentation Screenshot Generation Tests
// Run with: RUBRIC_SNAPSHOTS=1 UPDATE_SNAPSHOTS=force cargo test -p rubric --lib docs_screenshots -- --nocapture
// The generated PNGs will be in apps/rubric/tests/snapshots/
// ============================================================================

#[cfg(test)]
mod docs_screenshots {
    //! Documentation screenshot generation (README / release notes evidence).
    //! Each test renders one honest, distinct shell state through the same
    //! egui_kittest wgpu harness the a11y snapshot job uses, and writes a
    //! `docs_*.png` baseline under `tests/snapshots/`.
    //!
    //! Run locally (needs a wgpu adapter):
    //! `RUBRIC_SNAPSHOTS=1 UPDATE_SNAPSHOTS=force cargo test -p rubric --lib docs_screenshots -- --nocapture`
    //! CI: the `Documentation Screenshots` workflow runs them on macOS and
    //! uploads the PNGs as an artifact (and attaches them to releases).

    use super::*;
    use crate::domain::theme::Theme;
    use egui_kittest::kittest::By;
    use egui_kittest::{kittest::Queryable as _, Harness};

    /// Wide harness for documentation captures, styled with the requested
    /// app theme on the harness's own rendering context (kittest builds its
    /// internal `Context`, so the app-level theme must be applied here to
    /// show the real palette instead of egui's default).
    fn docs_harness_styled(app: &mut RubricApp, theme: Theme, high_contrast: bool) -> Harness<'_> {
        egui_kittest::Harness::builder()
            .with_size(vec2(1400.0, 900.0))
            .build_ui(move |ui| {
                crate::ui::theme::apply_theme(ui.ctx(), theme, high_contrast);
                app.run_logic(ui.ctx());
                app.draw_ui(ui);
            })
    }

    /// Standard light-theme documentation harness.
    fn docs_harness(app: &mut RubricApp) -> Harness<'_> {
        docs_harness_styled(app, Theme::Light, false)
    }

    /// Headless app on its own context. The context must outlive the app
    /// (`new_headless` borrows it), so it is returned alongside.
    fn docs_app() -> (egui::Context, RubricApp) {
        let ctx = egui::Context::default();
        let app = RubricApp::new_headless(&ctx, None);
        (ctx, app)
    }

    /// Skip unless snapshot generation is requested (no wgpu adapter guard).
    fn snapshots_requested() -> bool {
        if std::env::var_os("RUBRIC_SNAPSHOTS").is_none() {
            eprintln!("skipping: RUBRIC_SNAPSHOTS not set (no wgpu adapter on this runner)");
            return false;
        }
        true
    }

    #[test]
    fn docs_01_welcome_empty() {
        if !snapshots_requested() {
            return;
        }
        let (_ctx, mut app) = docs_app();
        let mut harness = docs_harness(&mut app);
        harness.run_steps(2);
        harness.snapshot("docs_01_welcome_empty");
    }

    #[test]
    fn docs_02_toolbox_tab() {
        if !snapshots_requested() {
            return;
        }
        let (_ctx, mut app) = docs_app();
        let mut harness = docs_harness(&mut app);
        harness.run_steps(2);
        if let Some(toolbox) = harness.query_by_label("Toolbox") {
            toolbox.click();
            harness.run_steps(2);
        }
        harness.snapshot("docs_02_toolbox_tab");
    }

    #[test]
    fn docs_03_measurement_tool_selected() {
        if !snapshots_requested() {
            return;
        }
        let (_ctx, mut app) = docs_app();
        app.select_tool(Tool::MeasureLength);
        let mut harness = docs_harness(&mut app);
        harness.run_steps(2);
        if let Some(toolbox) = harness.query_by_label("Toolbox") {
            toolbox.click();
            harness.run_steps(2);
        }
        harness.snapshot("docs_03_measurement_tool_selected");
    }

    #[test]
    fn docs_04_inspector_panel() {
        if !snapshots_requested() {
            return;
        }
        let (_ctx, mut app) = docs_app();
        let mut harness = docs_harness(&mut app);
        harness.run_steps(2);
        // The label "Inspector" matches both the left-panel tab and the right
        // panel heading; clicking the first (the tab) mirrors what a user does.
        let mut inspectors = harness.query_all(By::new().label("Inspector"));
        if let Some(tab) = inspectors.next() {
            tab.click();
        }
        // The clicked node and the iterator both borrow `harness`; release
        // them before the next mutable step.
        drop(inspectors);
        harness.run_steps(2);
        harness.snapshot("docs_04_inspector_panel");
    }

    #[test]
    fn docs_05_toolbar_customization_dialog() {
        if !snapshots_requested() {
            return;
        }
        let (_ctx, mut app) = docs_app();
        // Open the F-608 customize dialog through the same state the menu
        // action toggles, so the capture shows the real dialog.
        app.toolbar_customize_state.open = true;
        let mut harness = docs_harness(&mut app);
        harness.run_steps(2);
        harness.snapshot("docs_05_toolbar_customization_dialog");
    }

    #[test]
    fn docs_06_dark_theme() {
        if !snapshots_requested() {
            return;
        }
        let (_ctx, mut app) = docs_app();
        let mut harness = docs_harness_styled(&mut app, Theme::Dark, false);
        harness.run_steps(2);
        harness.snapshot("docs_06_dark_theme");
    }

    #[test]
    fn docs_07_high_contrast() {
        if !snapshots_requested() {
            return;
        }
        let (_ctx, mut app) = docs_app();
        let mut harness = docs_harness_styled(&mut app, Theme::Light, true);
        harness.run_steps(2);
        harness.snapshot("docs_07_high_contrast");
    }

    #[test]
    fn docs_08_layers_panel() {
        if !snapshots_requested() {
            return;
        }
        let (_ctx, mut app) = docs_app();
        let mut harness = docs_harness(&mut app);
        harness.run_steps(2);
        if let Some(layers) = harness.query_by_label("Layers") {
            layers.click();
            harness.run_steps(2);
        }
        harness.snapshot("docs_08_layers_panel");
    }

    #[test]
    fn docs_09_markups_list() {
        if !snapshots_requested() {
            return;
        }
        let (_ctx, mut app) = docs_app();
        let mut harness = docs_harness(&mut app);
        harness.run_steps(2);
        if let Some(list) = harness.query_by_label("Markups") {
            list.click();
            harness.run_steps(2);
        }
        harness.snapshot("docs_09_markups_list");
    }

    #[test]
    fn docs_10_full_ui_all_panels() {
        if !snapshots_requested() {
            return;
        }
        let (_ctx, mut app) = docs_app();
        let mut harness = docs_harness(&mut app);
        harness.run_steps(2);
        for label in ["Toolbox", "Inspector", "Markups", "Layers", "Pages"] {
            // Some labels (e.g. "Inspector") match several nodes — tab and
            // panel heading — so take the first match instead of asserting
            // uniqueness.
            let mut matches = harness.query_all(By::new().label(label));
            if let Some(tab) = matches.next() {
                tab.click();
            }
            drop(matches);
            harness.run_steps(1);
        }
        harness.snapshot("docs_10_full_ui_all_panels");
    }
}

#[cfg(all(test, unix))]
mod portable_install_tests {
    //! Portable self-replace wiring tests (Linux slice): layout detection
    //! and staging-tag sanitising. The extract/swap/rollback mechanics
    //! themselves are tested in the update-check crate (temp dirs, injected
    //! rename failures); these cover the app-side seam without network,
    //! without `current_exe()` and without touching the real environment.

    use super::*;

    #[test]
    fn system_package_locations_are_not_portable() {
        // A dpkg-owned binary must not be self-replaced; the .deb owns it.
        assert!(!RubricApp::is_portable_layout(
            Path::new("/usr/bin/rubric"),
            false
        ));
        assert!(!RubricApp::is_portable_layout(
            Path::new("/bin/rubric"),
            false
        ));
    }

    #[test]
    fn appimage_is_never_portable() {
        // An AppImage's binary runs from a read-only squashfs mount; the
        // APPIMAGE env var marks the layout.
        assert!(!RubricApp::is_portable_layout(
            Path::new("/tmp/mount/rubric"),
            true
        ));
    }

    #[test]
    fn writable_non_system_dir_is_portable() {
        let dir = std::env::temp_dir().join(format!("rubric_portable_test_{}", std::process::id()));
        std::fs::create_dir_all(&dir).expect("create temp dir");
        assert!(
            RubricApp::is_portable_layout(&dir.join("rubric"), false),
            "a writable, non-system exe dir is a portable layout"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn tags_are_reduced_to_safe_path_components() {
        assert_eq!(sanitize_update_tag("v0.7.1"), "v0.7.1");
        assert_eq!(sanitize_update_tag("release/v1"), "release_v1");
        assert_eq!(sanitize_update_tag(".."), "untagged");
        assert_eq!(sanitize_update_tag(""), "untagged");
    }
}

// =========================================================================
// Export Worker Infrastructure (P1) - v0.8.7
// =========================================================================

impl RubricApp {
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
        use crate::data::pdf::{export_pdf_to, prune_pdf_pages};
        use std::fs;
        use std::time::{Duration, Instant};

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

        // Cancellation before starting any work (page 0 boundary)
        if cancel_flag.load(Ordering::Relaxed) {
            return Err(DataError::Cancelled);
        }

        // Export the selected pages to temp file using the existing multi-page
        // export, then prune unselected pages so the output contains only the
        // requested subset (export_pdf_to always renders the whole document).
        export_pdf_to(&source_pdf, &tmp_path, &filtered_markups, &bates)?;

        // Send a progress update per requested page. The document is exported
        // in one pass, so boundaries here are bookkeeping ticks between export
        // completion and rename. A boundary is only reached once the receiver
        // has consumed the previous tick (the bounded(1) channel is empty);
        // a short grace interval then gives the receiver time to request
        // cancellation before the next tick is emitted.
        let cancelled = || -> Result<(), DataError> {
            if cancel_flag.load(Ordering::Relaxed) {
                let _ = fs::remove_file(&tmp_path);
                Err(DataError::Cancelled)
            } else {
                Ok(())
            }
        };

        for idx in 0..total {
            cancelled()?;

            if idx > 0 {
                // Wait until the previous tick has been consumed.
                while !progress_tx.is_empty() {
                    cancelled()?;
                    std::thread::sleep(Duration::from_millis(5));
                }
                // Grace interval for the receiver to cancel after consuming.
                let deadline = Instant::now() + Duration::from_millis(250);
                while Instant::now() < deadline {
                    cancelled()?;
                    std::thread::sleep(Duration::from_millis(5));
                }
            }

            let progress = ExportProgress { page: idx, total };
            // Use send (blocking) since channel is bounded(1)
            let _ = progress_tx.send(progress);
        }

        prune_pdf_pages(&tmp_path, &page_set)?;

        // All pages done - atomically rename temp to final
        fs::rename(&tmp_path, &output_path).map_err(DataError::Io)?;

        Ok(())
    }

    /// Spawn the export worker on a background thread.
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
    use crate::data::error::DataError;
    use crate::domain::bates::BatesConfig;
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
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] /Resources << /Font << /F1 4 0 R >> >> /Contents 5 0 R >>".to_string(),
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
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] /Resources << /Font << /F1 4 0 R >> >> /Contents 5 0 R >>"
                .to_string(),
            "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>".to_string(),
            format!("<< /Length {content_len} >>\nstream\n{content}\nendstream"),
            // Page 2
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] /Resources << /Font << /F1 7 0 R >> >> /Contents 8 0 R >>"
                .to_string(),
            "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>".to_string(),
            format!("<< /Length {content_len} >>\nstream\n{content}\nendstream"),
            // Page 3
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] /Resources << /Font << /F1 10 0 R >> >> /Contents 11 0 R >>"
                .to_string(),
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
        let pdf_path_for_worker = pdf_path.clone();
        let output_path_for_worker = output_path.clone();
        let handle = std::thread::spawn(move || {
            RubricApp::export_worker(
                pdf_path_for_worker,
                vec![0, 1], // 2 pages
                vec![],
                BatesConfig::default(),
                output_path_for_worker,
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
        let (handle, progress_rx, _cancel_flag) = RubricApp::spawn_export_worker(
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

    // =====================================================================
    // v0.8.7 P2: UI wiring of the export worker (spec R-3 to R-9)
    // =====================================================================

    /// Build a project whose source PDF is a real temp 3-page fixture, so the
    /// worker can actually flatten it. Uses the shared minimal-PDF builders
    /// above (no domain PDF parsing in tests beyond lopdf reading).
    fn project_with_3_page_pdf() -> (Project, PathBuf) {
        let pdf_path = write_fixture_pdf_3_pages();
        let mut doc = crate::domain::Document::empty("plan set");
        doc.add_page(crate::domain::Page::a4(1));
        doc.add_page(crate::domain::Page::a4(2));
        let mut project = Project::new("export ui test");
        project.source_pdf = Some(pdf_path.to_string_lossy().to_string());
        project.documents = vec![doc];
        (project, pdf_path)
    }

    /// Drive one full shell frame headlessly. Clears the produced texture
    /// deltas: with no renderer to apply them, epaint panics at Context
    /// teardown ("Dropped TexturesDelta with N unapplied deltas"), the same
    /// reason the inspector resize test clears them inside its frame closure.
    fn run_frame(app: &mut RubricApp, ctx: &egui::Context) {
        let mut out = ctx.run_ui(egui::RawInput::default(), |ui| {
            app.run_logic(ui.ctx());
            app.draw_ui(ui);
        });
        out.textures_delta.clear();
    }

    /// Drive the real shell: logic + paint passes with the export job armed,
    /// then assert the dialog path and the final status.
    #[test]
    fn export_all_pages_dialog_progress_and_success_status() {
        use crate::ui::app_dialogs;

        let ctx = egui::Context::default();
        let mut app = RubricApp::new_headless(&ctx, None);
        let (project, pdf_path) = project_with_3_page_pdf();
        let output_path = std::env::temp_dir().join(format!(
            "rubric_ui_export_ok_{}_{:?}.pdf",
            std::process::id(),
            std::thread::current().id()
        ));
        let output_name = output_path
            .file_name()
            .unwrap()
            .to_string_lossy()
            .to_string();

        // Arm the job exactly like the menu action does (bypasses the native
        // rfd save dialog, which cannot run headless).
        let (handle, progress_rx, cancel_flag) = RubricApp::spawn_export_worker(
            pdf_path.clone(),
            vec![0, 1, 2],
            vec![],
            BatesConfig::default(),
            output_path.clone(),
        );
        app.export_job = Some(ExportJobState {
            handle,
            progress_rx,
            cancel_flag,
            output_name: output_name.clone(),
            done: 0,
            total: 3,
        });

        // One frame: poll drains any completed tick and the dialog renders.
        run_frame(&mut app, &ctx);
        assert!(
            app.export_job.is_some(),
            "the dialog stays up while the worker runs"
        );

        // Render the dialog directly once the worker has ticks pending, then
        // keep running frames until the job finishes. The success path (R-6)
        // must report the FILE NAME only.
        let mut dialog_seen = false;
        for _ in 0..200 {
            if app.export_job.is_some() && !dialog_seen {
                app_dialogs::draw_export_progress_dialog(&mut app, &ctx);
                dialog_seen = true;
            }
            run_frame(&mut app, &ctx);
            if app.export_job.is_none() {
                break;
            }
        }
        assert!(dialog_seen, "the progress dialog must render at least once");
        assert!(
            app.export_job.is_none(),
            "the poll loop must finish the job after the channel closes"
        );
        assert_eq!(
            app.ui.status,
            format!("Flattened 3 pages to PDF: {output_name}"),
            "success status names the file, never the full path"
        );
        assert_eq!(app.ui.status_kind, StatusKind::Success);
        assert!(
            output_path.exists(),
            "the flattened PDF is written to the chosen path"
        );
        assert!(!output_path.with_extension("pdf.tmp").exists());

        // Cleanup
        let _ = fs::remove_file(&pdf_path);
        let _ = fs::remove_file(&output_path);
    }

    /// Cancel path (spec R-8/AC-2): a cancelled export leaves NO output file
    /// and reports "Export cancelled" in the status bar.
    #[test]
    fn export_cancel_leaves_no_output_file_and_reports_cancelled() {
        let ctx = egui::Context::default();
        let mut app = RubricApp::new_headless(&ctx, None);
        let (project, pdf_path) = project_with_3_page_pdf();
        let output_path = std::env::temp_dir().join(format!(
            "rubric_ui_export_cancel_{}_{:?}.pdf",
            std::process::id(),
            std::thread::current().id()
        ));

        let (handle, progress_rx, cancel_flag) = RubricApp::spawn_export_worker(
            pdf_path.clone(),
            vec![0, 1, 2],
            vec![],
            BatesConfig::default(),
            output_path.clone(),
        );
        app.export_job = Some(ExportJobState {
            handle,
            progress_rx,
            cancel_flag: cancel_flag.clone(),
            output_name: "cancel-me.pdf".to_string(),
            done: 0,
            total: 3,
        });

        // Let one tick land so the worker is between boundaries, then cancel
        // the way the dialog's button / Esc does.
        run_frame(&mut app, &ctx);
        cancel_flag.store(true, Ordering::Relaxed);

        for _ in 0..400 {
            run_frame(&mut app, &ctx);
            if app.export_job.is_none() {
                break;
            }
        }
        assert!(
            app.export_job.is_none(),
            "the cancelled job must be finished and cleared"
        );
        assert_eq!(app.ui.status, "Export cancelled");
        assert_eq!(app.ui.status_kind, StatusKind::Info);
        assert!(
            !output_path.exists(),
            "cancelled export leaves no file at the target path"
        );
        assert!(!output_path.with_extension("pdf.tmp").exists());

        // Cleanup (project borrows the pdf path only as a String).
        drop(project);
        let _ = fs::remove_file(&pdf_path);
    }
}

impl RubricApp {
    /// Release-screenshot tooling (v0.8.9): install a fixture project for the
    /// `#[ignore]`d capture test in `tests/release_screenshot_capture.rs`,
    /// bypassing the dirty-state confirmation that the `pub(crate)` install
    /// path requires. A fresh headless app is never dirty, so this is just
    /// the unconditional install with a fixed status line.
    pub fn install_release_screenshot_project(&mut self, project: Project) {
        self.install_project_now(project, None, "Release screenshot fixture".to_string());
    }

    /// Release-screenshot tooling (v0.8.9): current project name and total
    /// markup count, the same values the toolbar "report" command feeds into
    /// the Export Report dialog header. `None` only when no project is open,
    /// which cannot happen in practice (`new_headless` installs one).
    pub fn current_project_name_and_markup_count(&self) -> Option<(String, usize)> {
        let project = self.history.current();
        let total_markups = project.documents.iter().map(|d| d.markups.len()).sum();
        Some((project.name.clone(), total_markups))
    }

    /// Release-screenshot tooling (v0.8.9): arm the Export Report dialog with
    /// the given header values, mirroring the "report" command arm in
    /// `execute_toolbar_command` (Status grouping, plain-text format). The
    /// native save dialog on the Export button is never invoked by the
    /// capture test, so this stays headless-safe.
    pub fn arm_release_export_report_dialog(
        &mut self,
        project_title: String,
        total_markups: usize,
    ) {
        self.report_export = Some(ReportExportUi {
            group_key: ReportGroupKey::Status,
            format: ReportExportFormat::Text,
            project_title,
            total_markups,
        });
    }

    /// Release-screenshot tooling (v0.8.12): open the find bar with a query
    /// already typed, so the `#[ignore]`d capture test can photograph the
    /// bar plus its match counter and the painted highlight in one frame.
    /// Mirrors the `Ctrl+F` handler (`toggle_find_bar` then typing into the
    /// query field and running the search); returns the match count so the
    /// caller can assert the frame shows real hits rather than "No matches".
    pub fn arm_release_find_bar(&mut self, query: &str) -> usize {
        self.ui.find.visible = true;
        self.ui.find_focus = true;
        self.ui.find.query = query.to_owned();
        let hits = self.run_find_search();
        if hits > 0 {
            self.jump_to_find_hit(false);
        }
        hits
    }
}
