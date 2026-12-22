//! Project model and workspace-level state.

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use super::bates::BatesConfig;
use super::document::{Document, Page};
use super::markup::MarkupKind;
use super::takeoff::{
    quantity_rows, ConditionKind, TakeoffCondition, TakeoffError, TakeoffSettings,
};
use super::units::{clamp_precision, MeasureKind, DEFAULT_PRECISION};
use crate::data::export::write_quantities_csv;
use crate::data::DataError;
use crate::domain::style::Color;

/// Schema version written into every `.rubric.json` project file.
///
/// Bump this whenever a change makes an older build mis-read a newer file.
/// [`crate::data::load_project`] refuses anything outside
/// `1..=CURRENT_SCHEMA_VERSION`; files written before the field existed have no
/// `schema_version` and load as this version.
pub const CURRENT_SCHEMA_VERSION: u32 = 1;

/// Smallest auto-save interval the UI will persist, in seconds. A zero or tiny
/// interval would rewrite the file every frame, so it is clamped up.
pub const MIN_AUTO_SAVE_INTERVAL_SECS: u32 = 5;

/// Interval choices offered by `File → Auto-save`, in seconds.
pub const AUTO_SAVE_INTERVALS: [u32; 5] = [30, 60, 120, 300, 600];

/// Serde default for [`Project::schema_version`]: a file saved before the field
/// existed is the current schema.
fn default_schema_version() -> u32 {
    CURRENT_SCHEMA_VERSION
}

/// Serde default for [`Settings::prompt_scale_on_measure`]: the unscaled-page
/// measure prompt (v0.8.4 P1) is on until the project suppresses it.
fn default_true() -> bool {
    true
}

/// Human-readable label for an auto-save interval, e.g. `"2 minutes"`.
///
/// Exact minutes use the singular/plural minute form; anything else is shown in
/// seconds. Values are not rounded, so an unusual persisted interval stays
/// honest in the menu.
pub fn auto_save_interval_label(secs: u32) -> String {
    if secs >= 60 && secs.is_multiple_of(60) {
        let minutes = secs / 60;
        if minutes == 1 {
            "1 minute".to_string()
        } else {
            format!("{minutes} minutes")
        }
    } else {
        format!("{secs} seconds")
    }
}

/// Application-level settings (preferences).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Settings {
    pub author: String,
    pub auto_save: bool,
    pub auto_save_interval_secs: u32,
    /// UI scale factor (0.85..=1.5).
    pub ui_scale: f32,
    /// Whether to show the grid on the canvas.
    pub show_grid: bool,
    /// Whether to show measurement labels by default.
    pub show_measurements: bool,
    /// Decimal places (0..=6) used when formatting linear and area
    /// measurements. Older project files without this field default to 3.
    #[serde(default = "default_precision")]
    pub precision: u8,
    /// Bates numbering configuration (spec F-801–F-803). Older project files
    /// without this field default to disabled.
    #[serde(default)]
    pub bates: BatesConfig,
    /// Auto-save active profile on close: None = unprompted (prompt on first close),
    /// Some(true) = auto-save, Some(false) = don't auto-save (and don't prompt).
    #[serde(default)]
    pub auto_save_profile: Option<bool>,
    /// Whether to show the auto-save prompt on next close (reset after prompt).
    #[serde(default)]
    pub show_auto_save_prompt: bool,
    /// Whether the first measure gesture on an unscaled (`Scale::PAPER`) page
    /// opens the calibration dialog before the measurement is committed
    /// (v0.8.4 P1). Stored per project; older files default to true.
    #[serde(default = "default_true")]
    pub prompt_scale_on_measure: bool,
}

/// Maximum number of entries retained in [`RecentList`].
pub const MAX_RECENT: usize = 10;

/// App-level list of recently opened project paths, most recent first.
///
/// Deliberately *not* part of [`Settings`] or [`Project`]: a project file is
/// shareable, so it must never embed the user's absolute local paths.
/// Recent projects live in the data layer instead (see `data::load_recent` /
/// `data::save_recent`); this type is the pure container they persist.
///
/// Serde representation is a plain JSON array of strings.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(transparent)]
pub struct RecentList(Vec<String>);

impl RecentList {
    /// Record `path` as the most recently opened project.
    ///
    /// An existing entry with the same exact string is removed and the path is
    /// moved to the front. The list is capped at [`MAX_RECENT`] entries; the
    /// oldest entries are dropped.
    pub fn push(&mut self, path: impl Into<String>) {
        let path = path.into();
        self.0.retain(|existing| existing != &path);
        self.0.insert(0, path);
        self.0.truncate(MAX_RECENT);
    }

    /// Drop every entry with the exact string `path` (e.g. a file that no
    /// longer exists). No-op when it is not present.
    pub fn remove(&mut self, path: &str) {
        self.0.retain(|existing| existing != path);
    }

    /// Remove all entries from the list.
    pub fn clear(&mut self) {
        self.0.clear();
    }

    /// Iterate entries, most recent first.
    pub fn iter(&self) -> std::slice::Iter<'_, String> {
        self.0.iter()
    }

    /// Entries as a slice, most recent first.
    pub fn as_slice(&self) -> &[String] {
        &self.0
    }

    /// True when the list has no entries.
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
}

/// Serde default for [`Settings::precision`], also used by projects saved
/// before the preference existed.
fn default_precision() -> u8 {
    DEFAULT_PRECISION
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            author: "Reviewer".to_string(),
            auto_save: false,
            auto_save_interval_secs: 60,
            ui_scale: 1.0,
            show_grid: false,
            show_measurements: true,
            precision: default_precision(),
            bates: BatesConfig::default(),
            auto_save_profile: None,
            show_auto_save_prompt: false,
            prompt_scale_on_measure: true,
        }
    }
}

impl Settings {
    /// Set the measurement decimal precision, clamped to the supported
    /// `0..=6` range.
    ///
    /// Prefer this over assigning the field directly so out-of-range values
    /// from UI widgets cannot be persisted.
    pub fn set_precision(&mut self, precision: u8) {
        self.precision = clamp_precision(precision);
    }
}

/// A reusable toolbar preset grouping markup tools by family.
///
/// This is a tool-palette grouping only: it does not own markups and does not
/// control visibility or z-order. Markup visibility/locking lives in
/// [`super::document::Layer`] (one document owns many layers). The
/// `visible`/`locked` fields are retained for serialization compatibility and
/// future palette behaviour.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ToolSet {
    pub id: Uuid,
    pub name: String,
    pub tools: Vec<MarkupKind>,
    #[serde(default)]
    pub visible: bool,
    #[serde(default)]
    pub locked: bool,
}

impl ToolSet {
    pub fn new(name: impl Into<String>, tools: Vec<MarkupKind>) -> Self {
        Self {
            id: Uuid::new_v4(),
            name: name.into(),
            tools,
            visible: true,
            locked: false,
        }
    }

    pub fn default_review() -> Self {
        Self::new(
            "Review",
            vec![
                MarkupKind::Highlight,
                MarkupKind::Strikeout,
                MarkupKind::Underline,
                MarkupKind::Squiggly,
                MarkupKind::Text,
                MarkupKind::Callout,
                MarkupKind::Note,
                MarkupKind::Stamp,
            ],
        )
    }

    pub fn default_shapes() -> Self {
        Self::new(
            "Shapes",
            vec![
                MarkupKind::Rectangle,
                MarkupKind::Ellipse,
                MarkupKind::Cloud,
                MarkupKind::Polygon,
                MarkupKind::Polyline,
            ],
        )
    }

    pub fn default_measure() -> Self {
        Self::new(
            "Measure",
            vec![
                MarkupKind::MeasureLength,
                MarkupKind::MeasurePerimeter,
                MarkupKind::MeasureArea,
                MarkupKind::MeasureAngle,
                MarkupKind::MeasureDiameter,
                MarkupKind::MeasureRadius,
                MarkupKind::MeasureCount,
            ],
        )
    }
}

/// A workspace project containing one or more documents.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Project {
    pub id: Uuid,
    /// On-disk schema version (see [`CURRENT_SCHEMA_VERSION`]).
    ///
    /// Files written before this field existed have no `schema_version` and
    /// deserialize to the current version. [`crate::data::load_project`]
    /// refuses a newer/unknown version rather than loading it as if it were
    /// this schema.
    #[serde(default = "default_schema_version")]
    pub schema_version: u32,
    pub name: String,
    /// Absolute or relative path of the PDF backing this project.
    ///
    /// `None` means the project has no backing PDF (a blank, PDF-less project).
    /// Older `.rubric.json` files saved before PDF import existed have no such
    /// field and deserialize to `None` thanks to `#[serde(default)]`.
    #[serde(default)]
    pub source_pdf: Option<String>,
    pub documents: Vec<Document>,
    #[serde(default)]
    pub active_document: usize,
    #[serde(default)]
    pub tool_sets: Vec<ToolSet>,
    pub settings: Settings,
    #[serde(default)]
    pub takeoff: TakeoffSettings,
    pub created: DateTime<Utc>,
    pub modified: DateTime<Utc>,
}

impl Project {
    pub fn new(name: impl Into<String>) -> Self {
        let now = Utc::now();
        let mut p = Self {
            id: Uuid::new_v4(),
            schema_version: CURRENT_SCHEMA_VERSION,
            name: name.into(),
            source_pdf: None,
            documents: vec![Document::empty("Untitled Document")],
            active_document: 0,
            tool_sets: vec![
                ToolSet::default_review(),
                ToolSet::default_shapes(),
                ToolSet::default_measure(),
            ],
            settings: Settings::default(),
            takeoff: TakeoffSettings::default(),
            created: now,
            modified: now,
        };
        if p.documents.is_empty() {
            p.documents.push(Document::empty("Untitled Document"));
            p.active_document = 0;
        }
        p
    }

    /// Build a project backed by a PDF whose page sizes are already known.
    ///
    /// `page_sizes` holds one `(width, height)` pair per PDF page, in document
    /// order and in PDF points. Each pair becomes a [`Page`] with a zero-based
    /// index, no rotation, and the paper-space scale used by [`Project::new`]
    /// (one point = one point). Pages smaller than one point are clamped by
    /// [`Page::with_size`].
    ///
    /// The single document is titled `name`, and both
    /// [`Project::source_pdf`] and [`Document::source_path`] record
    /// `source_pdf`.
    ///
    /// An empty `page_sizes` slice is degenerate (a zero-page document cannot
    /// be edited), so defensively it produces a single A4 page instead of
    /// panicking. Callers normally pass the page sizes returned by
    /// [`crate::data::read_pdf_info`]; a PDF that reports no pages yields this
    /// fallback rather than an empty document.
    pub fn from_pdf(
        name: impl Into<String>,
        source_pdf: impl Into<String>,
        page_sizes: &[(f32, f32)],
    ) -> Self {
        let name = name.into();
        let source_pdf = source_pdf.into();
        let pages: Vec<Page> = if page_sizes.is_empty() {
            vec![Page::a4(0)]
        } else {
            page_sizes
                .iter()
                .enumerate()
                .map(|(index, (width, height))| Page::letter(index).with_size(*width, *height))
                .collect()
        };

        let mut document = Document::new(name.clone(), pages);
        document.source_path = Some(source_pdf.clone());

        let mut project = Self::new(name);
        project.source_pdf = Some(source_pdf);
        project.documents = vec![document];
        project.active_document = 0;
        project
    }

    pub fn add_document(&mut self, d: Document) {
        self.documents.push(d);
        self.active_document = self.documents.len().saturating_sub(1);
        self.touch();
    }

    pub fn remove_document(&mut self, index: usize) {
        if index < self.documents.len() && self.documents.len() > 1 {
            self.documents.remove(index);
            if self.active_document >= self.documents.len() {
                self.active_document = self.documents.len() - 1;
            }
            self.touch();
        }
    }

    /// Switch the active document by id. Returns `true` when the document
    /// exists and the active index changed.
    ///
    /// Switching is view state: this method does not push an undo snapshot and
    /// does not touch `modified` (the caller decides whether to mark dirty).
    pub fn set_active_document(&mut self, doc_id: Uuid) -> bool {
        if let Some(idx) = self.documents.iter().position(|d| d.id == doc_id) {
            if self.active_document != idx {
                self.active_document = idx;
            }
            true
        } else {
            false
        }
    }

    /// Close the document identified by `doc_id`.
    ///
    /// Removes it from `documents`, keeping at least one document (refusing to
    /// close the last one). Fixes `active_document` to a sensible neighbour.
    /// Returns `true` when a document was removed.
    pub fn close_document(&mut self, doc_id: Uuid) -> bool {
        let Some(idx) = self.documents.iter().position(|d| d.id == doc_id) else {
            return false;
        };
        if self.documents.len() <= 1 {
            return false;
        }
        self.documents.remove(idx);
        if self.active_document >= self.documents.len() {
            self.active_document = self.documents.len().saturating_sub(1);
        } else if idx < self.active_document {
            self.active_document = self.active_document.saturating_sub(1);
        }
        self.touch();
        true
    }

    pub fn active(&self) -> Option<&Document> {
        self.documents.get(self.active_document)
    }

    pub fn active_mut(&mut self) -> Option<&mut Document> {
        self.documents.get_mut(self.active_document)
    }

    pub fn touch(&mut self) {
        self.modified = Utc::now();
    }

    pub fn has_documents(&self) -> bool {
        !self.documents.is_empty()
    }

    pub fn rename(&mut self, name: impl Into<String>) {
        self.name = name.into();
        self.touch();
    }

    /// Create a new condition with a unique default name.
    ///
    /// If `name` is empty or whitespace-only, generates `"Condition N"` where N
    /// is one more than the current condition count (capped at 128).
    /// Rejects empty-after-trim and case-insensitive duplicates.
    ///
    /// Returns the new condition's id. Returning the id (not a `&mut` into the
    /// conditions vector) keeps the borrow local, so callers can chain other
    /// project mutations in the same statement sequence.
    pub fn create_condition(
        &mut self,
        name: impl Into<String>,
        kind: ConditionKind,
        height: Option<f64>,
    ) -> Result<Uuid, TakeoffError> {
        let name = name.into().trim().to_string();
        if name.is_empty() {
            return Err(TakeoffError::EmptyName);
        }
        // Check for case-insensitive duplicate.
        let normalized = name.to_lowercase();
        if self
            .takeoff
            .conditions
            .iter()
            .any(|c| c.name.to_lowercase() == normalized)
        {
            return Err(TakeoffError::DuplicateName);
        }
        // Enforce 128 cap.
        if self.takeoff.conditions.len() >= 128 {
            return Err(TakeoffError::CapReached);
        }
        let colour = match kind {
            ConditionKind::Linear => Color::rgb(0, 128, 255),
            ConditionKind::Area => Color::rgb(255, 165, 0),
            ConditionKind::Perimeter => Color::rgb(0, 0, 255),
            ConditionKind::WallSurface => Color::rgb(255, 105, 180),
            ConditionKind::Count => Color::rgb(128, 128, 128),
        };
        let condition = TakeoffCondition {
            id: Uuid::new_v4(),
            name,
            kind,
            height,
            colour,
            notes: None,
            created: chrono::Utc::now(),
            modified: chrono::Utc::now(),
        };
        let id = condition.id;
        self.takeoff.conditions.push(condition);
        self.touch();
        Ok(id)
    }

    /// Rename an existing condition, rejecting empty/duplicate names.
    pub fn rename_condition(
        &mut self,
        id: Uuid,
        name: impl Into<String>,
    ) -> Result<(), TakeoffError> {
        let new_name = name.into().trim().to_string();
        if new_name.is_empty() {
            return Err(TakeoffError::EmptyName);
        }
        let normalized = new_name.to_lowercase();
        // Case-insensitive duplicate check.
        // Rejects renaming to an existing name (including case-only changes to self).
        if self
            .takeoff
            .conditions
            .iter()
            .any(|c| c.name.to_lowercase() == normalized)
        {
            return Err(TakeoffError::DuplicateName);
        }
        let condition = self
            .takeoff
            .conditions
            .iter_mut()
            .find(|c| c.id == id)
            .ok_or(TakeoffError::NotFound(id))?;
        condition.name = new_name;
        condition.modified = chrono::Utc::now();
        self.touch();
        Ok(())
    }

    /// Delete a condition, unassigning all markups that point to it.
    ///
    /// Returns the number of markups that were unassigned.
    pub fn delete_condition(&mut self, id: Uuid) -> Result<usize, TakeoffError> {
        let Some(_condition) = self.takeoff.conditions.iter().find(|c| c.id == id) else {
            return Err(TakeoffError::NotFound(id));
        };
        // Unassign from all markups pointing at this condition (markups live on
        // documents, so iterate every document of every document list).
        let mut unassigned = 0usize;
        for document in &mut self.documents {
            for m in &mut document.markups {
                if m.condition_id == Some(id) {
                    m.condition_id = None;
                    m.touch();
                    unassigned += 1;
                }
            }
        }
        // Remove the condition itself.
        self.takeoff.conditions.retain(|c| c.id != id);
        self.touch();
        Ok(unassigned)
    }

    /// Assign markups to a condition, validating measure-kind compatibility.
    ///
    /// - Linear condition: accepts Length, Diameter, Radius measures.
    /// - Area condition: accepts Area measures.
    /// - Perimeter condition: accepts Perimeter measures.
    /// - WallSurface condition: accepts Perimeter and Length measures (the "run").
    /// - Count condition: accepts Count markers.
    ///
    /// Returns the number of markups successfully assigned.
    pub fn assign_to_condition(
        &mut self,
        markup_ids: &[uuid::Uuid],
        condition_id: Uuid,
    ) -> Result<usize, TakeoffError> {
        let Some(condition) = self
            .takeoff
            .conditions
            .iter()
            .find(|c| c.id == condition_id)
        else {
            return Err(TakeoffError::NotFound(condition_id));
        };

        // Validate the condition kind once (immutable pass), then mutate.
        let condition_kind = condition.kind;

        // Acceptance by measure family (spec §2.2):
        let accepts = |mk: Option<MeasureKind>| {
            matches!(
                (condition_kind, mk),
                (ConditionKind::Linear, Some(MeasureKind::Length))
                    | (ConditionKind::Linear, Some(MeasureKind::Diameter))
                    | (ConditionKind::Linear, Some(MeasureKind::Radius))
                    | (ConditionKind::Area, Some(MeasureKind::Area))
                    | (ConditionKind::Perimeter, Some(MeasureKind::Perimeter))
                    | (ConditionKind::WallSurface, Some(MeasureKind::Perimeter))
                    | (ConditionKind::WallSurface, Some(MeasureKind::Length))
                    | (ConditionKind::Count, Some(MeasureKind::Count))
            )
        };

        // First pass: verify every markup exists and is compatible (fail fast,
        // all-or-nothing so a partial assignment never lands).
        let found: Vec<usize> = self
            .documents
            .iter()
            .enumerate()
            .flat_map(|(di, d)| d.markups.iter().map(move |m| (di, m)))
            .filter(|(_, m)| markup_ids.contains(&m.id))
            .map(|(di, m)| {
                if !accepts(m.kind.measure_kind()) {
                    Err(TakeoffError::MeasureMismatch)
                } else {
                    Ok(di)
                }
            })
            .collect::<Result<Vec<_>, _>>()?;

        // Second pass: mutate.
        let mut assigned = 0usize;
        for (di, mid) in found.into_iter().zip(markup_ids.iter()) {
            if let Some(document) = self.documents.get_mut(di) {
                if let Some(markup) = document.markups.iter_mut().find(|m| m.id == *mid) {
                    markup.condition_id = Some(condition_id);
                    markup.touch();
                    assigned += 1;
                }
            }
        }
        self.touch();
        Ok(assigned)
    }

    /// Unassign markups from their conditions.
    pub fn unassign_from_conditions(&mut self, markup_ids: &[uuid::Uuid]) -> usize {
        let mut unassigned = 0usize;
        for document in &mut self.documents {
            for markup in &mut document.markups {
                if markup_ids.contains(&markup.id) && markup.condition_id.is_some() {
                    markup.condition_id = None;
                    markup.touch();
                    unassigned += 1;
                }
            }
        }
        self.touch();
        unassigned
    }

    /// Export takeoff quantities to a CSV file at the given path.
    ///
    /// Returns the path written on success, or an error on failure.
    /// The write is atomic (temp file + rename).
    pub fn export_quantities_csv<P: AsRef<std::path::Path>>(
        &self,
        path: P,
    ) -> Result<std::path::PathBuf, DataError> {
        let rows = quantity_rows(self);
        write_quantities_csv(path.as_ref(), &rows)?;
        Ok(path.as_ref().to_path_buf())
    }
}

/// The current drawing tool selected in the UI.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Tool {
    #[default]
    Select,
    // Review
    Highlight,
    Strikeout,
    Underline,
    Squiggly,
    Text,
    Callout,
    Note,
    Stamp,
    Legend,
    // Shapes/paths
    Rectangle,
    Ellipse,
    Cloud,
    Polygon,
    Polyline,
    Line,
    Arrow,
    Ink,
    // Measure
    MeasureLength,
    MeasurePerimeter,
    MeasureArea,
    MeasureAngle,
    MeasureDiameter,
    MeasureRadius,
    MeasureCount,
    // Page setup
    /// Two-click drag calibration of the page scale (v0.4 gap #4). Captures a
    /// reference segment of known real-world distance and rewrites
    /// `Page.scale`; it never creates a markup.
    Calibrate,
}

impl Tool {
    /// Every tool variant, in enum declaration order.
    ///
    /// Useful for tests, keyboard-shortcut legends and UI palette grids.
    pub const ALL: [Tool; 26] = [
        Tool::Select,
        Tool::Highlight,
        Tool::Strikeout,
        Tool::Underline,
        Tool::Squiggly,
        Tool::Text,
        Tool::Callout,
        Tool::Note,
        Tool::Stamp,
        Tool::Legend,
        Tool::Rectangle,
        Tool::Ellipse,
        Tool::Cloud,
        Tool::Polygon,
        Tool::Polyline,
        Tool::Line,
        Tool::Arrow,
        Tool::Ink,
        Tool::MeasureLength,
        Tool::MeasurePerimeter,
        Tool::MeasureArea,
        Tool::MeasureAngle,
        Tool::MeasureDiameter,
        Tool::MeasureRadius,
        Tool::MeasureCount,
        Tool::Calibrate,
    ];

    /// Canonical single-key shortcut for this tool, as a lowercase [`char`].
    ///
    /// Markup and shape tools use letters; measurement tools use digits `1`
    /// through `7`, and calibration uses `k`. These are *unmodified* keys, so
    /// the UI must ignore them while a text field has focus and must not fire
    /// them when Ctrl/Alt/Super is held. Returns `None` for tools that have
    /// no assigned key yet.
    pub fn shortcut_key(self) -> Option<char> {
        tool_meta(self).map(|m| m.shortcut).unwrap_or(None)
    }
    /// Resolve a single-key shortcut back to its tool.
    ///
    /// Matching is ASCII case-insensitive (`'V'` and `'v'` both select
    /// [`Tool::Select`]); no other equivalence is applied. Returns `None` for
    /// keys that are not bound to a tool.
    pub fn from_shortcut_key(key: char) -> Option<Tool> {
        let key = key.to_ascii_lowercase();
        TOOL_METADATA
            .iter()
            .find(|meta| meta.shortcut == Some(key))
            .map(|meta| meta.tool)
    }

    /// Resolve a kind back to its tool.
    pub fn from_kind(k: MarkupKind) -> Tool {
        TOOL_METADATA
            .iter()
            .find(|meta| meta.kind == Some(k))
            .map(|meta| meta.tool)
            .expect("every MarkupKind has a corresponding tool")
    }

    pub fn to_kind(self) -> Option<MarkupKind> {
        Some(match self {
            Tool::Select => return None,
            // Calibration is not a markup: it rewrites the page scale.
            Tool::Calibrate => return None,
            Tool::Highlight => MarkupKind::Highlight,
            Tool::Strikeout => MarkupKind::Strikeout,
            Tool::Underline => MarkupKind::Underline,
            Tool::Squiggly => MarkupKind::Squiggly,
            Tool::Text => MarkupKind::Text,
            Tool::Callout => MarkupKind::Callout,
            Tool::Note => MarkupKind::Note,
            Tool::Stamp => MarkupKind::Stamp,
            Tool::Legend => MarkupKind::Legend,
            Tool::Rectangle => MarkupKind::Rectangle,
            Tool::Ellipse => MarkupKind::Ellipse,
            Tool::Cloud => MarkupKind::Cloud,
            Tool::Polygon => MarkupKind::Polygon,
            Tool::Polyline => MarkupKind::Polyline,
            Tool::Line => MarkupKind::Line,
            Tool::Arrow => MarkupKind::Arrow,
            Tool::Ink => MarkupKind::Ink,
            Tool::MeasureLength => MarkupKind::MeasureLength,
            Tool::MeasurePerimeter => MarkupKind::MeasurePerimeter,
            Tool::MeasureArea => MarkupKind::MeasureArea,
            Tool::MeasureAngle => MarkupKind::MeasureAngle,
            Tool::MeasureDiameter => MarkupKind::MeasureDiameter,
            Tool::MeasureRadius => MarkupKind::MeasureRadius,
            Tool::MeasureCount => MarkupKind::MeasureCount,
        })
    }

    pub fn is_draw_tool(self) -> bool {
        !matches!(self, Tool::Select | Tool::Calibrate)
    }

    pub fn is_measure_tool(self) -> bool {
        matches!(
            self,
            Tool::MeasureLength
                | Tool::MeasurePerimeter
                | Tool::MeasureArea
                | Tool::MeasureAngle
                | Tool::MeasureDiameter
                | Tool::MeasureRadius
                | Tool::MeasureCount
        )
    }

    /// Canonical human-readable label for this tool (TOOL_METADATA).
    pub fn label(self) -> &'static str {
        tool_meta(self).map(|meta| meta.label).unwrap_or("")
    }

    /// One-line human-readable description of what the tool does, used for
    /// hover text and the hint bar.
    pub fn describe(self) -> String {
        match self {
            Tool::Select => "Select, move and resize markups".to_string(),
            Tool::Calibrate => {
                "Calibrate page scale: click two points of a known distance".to_string()
            }
            other => format!("Draw {}", other.label()),
        }
    }
}

/// Single source of truth for tool metadata (label, shortcut, kind).
///
/// Every tool property that needs to be readable from both domain and UI
/// code is defined here once. `Tool::shortcut_key()`,
/// `Tool::from_shortcut_key()`, `Tool::from_kind()` and `Tool::label()`
/// are all derived from this table so they can never diverge.
///
/// UI-specific data (icon drawing functions, colors) lives in
/// `ui/toolbar.rs` and `ui/menu.rs` and references this table by `Tool`.
#[derive(Debug, Clone, Copy)]
pub struct ToolMeta {
    /// The tool variant.
    pub tool: Tool,
    /// Human-readable label shown on buttons and in menus.
    pub label: &'static str,
    /// Keyboard shortcut (lowercase `char`), or `None` for tools without one.
    pub shortcut: Option<char>,
    /// Associated `MarkupKind`, if the tool creates a markup of that kind.
    pub kind: Option<MarkupKind>,
}

/// Canonical table of all tool metadata, in `Tool::ALL` order.
pub const TOOL_METADATA: &[ToolMeta; 26] = &[
    ToolMeta {
        tool: Tool::Select,
        label: "Select",
        shortcut: Some('v'),
        kind: None,
    },
    ToolMeta {
        tool: Tool::Highlight,
        label: "Highlight",
        shortcut: Some('h'),
        kind: Some(MarkupKind::Highlight),
    },
    ToolMeta {
        tool: Tool::Strikeout,
        label: "Strikeout",
        shortcut: Some('s'),
        kind: Some(MarkupKind::Strikeout),
    },
    ToolMeta {
        tool: Tool::Underline,
        label: "Underline",
        shortcut: Some('u'),
        kind: Some(MarkupKind::Underline),
    },
    ToolMeta {
        tool: Tool::Squiggly,
        label: "Squiggly",
        shortcut: Some('q'),
        kind: Some(MarkupKind::Squiggly),
    },
    ToolMeta {
        tool: Tool::Text,
        label: "Text Box",
        shortcut: Some('t'),
        kind: Some(MarkupKind::Text),
    },
    ToolMeta {
        tool: Tool::Callout,
        label: "Callout",
        shortcut: Some('c'),
        kind: Some(MarkupKind::Callout),
    },
    ToolMeta {
        tool: Tool::Note,
        label: "Sticky Note",
        shortcut: Some('n'),
        kind: Some(MarkupKind::Note),
    },
    ToolMeta {
        tool: Tool::Stamp,
        label: "Stamp",
        shortcut: Some('m'),
        kind: Some(MarkupKind::Stamp),
    },
    ToolMeta {
        tool: Tool::Legend,
        label: "Legend",
        // 'g' for "legend" keycap: no other tool binds it (checked against
        // the whole table; the uniqueness tests guard it).
        shortcut: Some('g'),
        kind: Some(MarkupKind::Legend),
    },
    ToolMeta {
        tool: Tool::Rectangle,
        label: "Rectangle",
        shortcut: Some('r'),
        kind: Some(MarkupKind::Rectangle),
    },
    ToolMeta {
        tool: Tool::Ellipse,
        label: "Ellipse",
        shortcut: Some('o'),
        kind: Some(MarkupKind::Ellipse),
    },
    ToolMeta {
        tool: Tool::Cloud,
        label: "Cloud",
        shortcut: Some('d'),
        kind: Some(MarkupKind::Cloud),
    },
    ToolMeta {
        tool: Tool::Polygon,
        label: "Polygon",
        shortcut: Some('p'),
        kind: Some(MarkupKind::Polygon),
    },
    ToolMeta {
        tool: Tool::Polyline,
        label: "Polyline",
        shortcut: Some('y'),
        kind: Some(MarkupKind::Polyline),
    },
    ToolMeta {
        tool: Tool::Line,
        label: "Line",
        shortcut: Some('l'),
        kind: Some(MarkupKind::Line),
    },
    ToolMeta {
        tool: Tool::Arrow,
        label: "Arrow",
        shortcut: Some('a'),
        kind: Some(MarkupKind::Arrow),
    },
    ToolMeta {
        tool: Tool::Ink,
        label: "Pen",
        shortcut: Some('i'),
        kind: Some(MarkupKind::Ink),
    },
    ToolMeta {
        tool: Tool::MeasureLength,
        label: "Length",
        shortcut: Some('1'),
        kind: Some(MarkupKind::MeasureLength),
    },
    ToolMeta {
        tool: Tool::MeasurePerimeter,
        label: "Perimeter",
        shortcut: Some('2'),
        kind: Some(MarkupKind::MeasurePerimeter),
    },
    ToolMeta {
        tool: Tool::MeasureArea,
        label: "Area",
        shortcut: Some('3'),
        kind: Some(MarkupKind::MeasureArea),
    },
    ToolMeta {
        tool: Tool::MeasureAngle,
        label: "Angle",
        shortcut: Some('4'),
        kind: Some(MarkupKind::MeasureAngle),
    },
    ToolMeta {
        tool: Tool::MeasureDiameter,
        label: "Diameter",
        shortcut: Some('5'),
        kind: Some(MarkupKind::MeasureDiameter),
    },
    ToolMeta {
        tool: Tool::MeasureRadius,
        label: "Radius",
        shortcut: Some('6'),
        kind: Some(MarkupKind::MeasureRadius),
    },
    ToolMeta {
        tool: Tool::MeasureCount,
        label: "Count",
        shortcut: Some('7'),
        kind: Some(MarkupKind::MeasureCount),
    },
    ToolMeta {
        tool: Tool::Calibrate,
        label: "Calibrate",
        shortcut: Some('k'),
        kind: None,
    },
];

/// Look up metadata for a tool by variant.
pub(crate) fn tool_meta(tool: Tool) -> Option<&'static ToolMeta> {
    TOOL_METADATA.iter().find(|meta| meta.tool == tool)
}

/// Historical snapshot of a project for undo/redo.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ProjectSnapshot {
    pub project: Project,
}

/// A simple, deterministic command stack.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct History {
    snapshots: Vec<ProjectSnapshot>,
    cursor: usize,
}

impl History {
    pub fn new(initial: Project) -> Self {
        Self {
            snapshots: vec![ProjectSnapshot { project: initial }],
            cursor: 0,
        }
    }

    pub fn current(&self) -> &Project {
        &self.snapshots[self.cursor].project
    }

    pub fn current_mut(&mut self) -> &mut Project {
        &mut self.snapshots[self.cursor].project
    }

    /// Push a new snapshot after the current one (truncating the redo branch).
    pub fn push(&mut self, project: Project) {
        // Truncate any redo history.
        self.snapshots.truncate(self.cursor + 1);
        self.snapshots.push(ProjectSnapshot { project });
        self.cursor = self.snapshots.len() - 1;
        // Keep history bounded (cheap snapshots for now; first slice small).
        if self.snapshots.len() > 128 {
            self.snapshots.remove(0);
            self.cursor = self.snapshots.len() - 1;
        }
    }

    pub fn can_undo(&self) -> bool {
        self.cursor > 0
    }

    pub fn can_redo(&self) -> bool {
        self.cursor + 1 < self.snapshots.len()
    }

    pub fn undo(&mut self) -> bool {
        if self.can_undo() {
            self.cursor -= 1;
            true
        } else {
            false
        }
    }

    pub fn redo(&mut self) -> bool {
        if self.can_redo() {
            self.cursor += 1;
            true
        } else {
            false
        }
    }

    /// Replace current snapshot without creating a new branch entry (useful on
    /// live edits where we don't want every drag frame in history).
    pub fn overwrite_current(&mut self, project: Project) {
        self.snapshots[self.cursor] = ProjectSnapshot { project };
    }

    pub fn clear(&mut self, initial: Project) {
        *self = History::new(initial);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn settings_default_precision_is_three() {
        assert_eq!(Settings::default().precision, 3);
    }

    #[test]
    fn settings_precision_setter_clamps_to_supported_range() {
        let mut settings = Settings::default();
        settings.set_precision(99);
        assert_eq!(settings.precision, 6);
        settings.set_precision(0);
        assert_eq!(settings.precision, 0);
        settings.set_precision(4);
        assert_eq!(settings.precision, 4);
    }

    #[test]
    fn settings_without_precision_field_loads_default() {
        // A project saved before the preference existed has no `precision`.
        let json = r#"{
            "author": "Reviewer",
            "auto_save": false,
            "auto_save_interval_secs": 60,
            "ui_scale": 1.0,
            "show_grid": false,
            "show_measurements": true
        }"#;
        let settings: Settings = serde_json::from_str(json).expect("deserialize");
        assert_eq!(settings.precision, 3);
    }

    #[test]
    fn settings_precision_serde_roundtrip() {
        let mut settings = Settings::default();
        settings.set_precision(5);
        let json = serde_json::to_string(&settings).expect("serialize");
        let back: Settings = serde_json::from_str(&json).expect("deserialize");
        assert_eq!(back, settings);
        assert_eq!(back.precision, 5);
    }

    #[test]
    fn settings_without_prompt_scale_on_measure_field_defaults_to_prompting() {
        // A project saved before v0.8.4 P1 has no `prompt_scale_on_measure`;
        // it must load with the unscaled-page measure prompt ENABLED (AC4).
        let json = r#"{
            "author": "Reviewer",
            "auto_save": false,
            "auto_save_interval_secs": 60,
            "ui_scale": 1.0,
            "show_grid": false,
            "show_measurements": true
        }"#;
        let settings: Settings = serde_json::from_str(json).expect("deserialize");
        assert!(settings.prompt_scale_on_measure);
    }

    #[test]
    fn settings_prompt_scale_on_measure_suppression_roundtrips() {
        // "Don't ask again for this project" persists in the project Settings
        // and survives save/load (R4).
        let mut settings = Settings::default();
        settings.prompt_scale_on_measure = false;
        let json = serde_json::to_string(&settings).expect("serialize");
        assert!(json.contains("prompt_scale_on_measure"));
        let back: Settings = serde_json::from_str(&json).expect("deserialize");
        assert!(!back.prompt_scale_on_measure);
    }

    #[test]
    fn recent_list_default_is_empty() {
        let recent = RecentList::default();
        assert!(recent.is_empty());
        assert!(recent.as_slice().is_empty());
    }

    #[test]
    fn recent_list_push_dedupes_and_moves_to_front() {
        let mut recent = RecentList::default();
        recent.push("a.rubric.json");
        recent.push("b.rubric.json");
        recent.push("a.rubric.json");
        assert_eq!(recent.as_slice(), &["a.rubric.json", "b.rubric.json"]);
    }

    #[test]
    fn recent_list_remove_drops_only_matching_entry() {
        let mut recent = RecentList::default();
        recent.push("a.rubric.json");
        recent.push("b.rubric.json");
        recent.remove("missing.rubric.json"); // no-op
        assert_eq!(recent.as_slice(), &["b.rubric.json", "a.rubric.json"]);
        recent.remove("a.rubric.json");
        assert_eq!(recent.as_slice(), &["b.rubric.json"]);
    }

    #[test]
    fn recent_list_push_caps_at_max_recent_dropping_oldest() {
        let mut recent = RecentList::default();
        for i in 0..12 {
            recent.push(format!("path_{i}.rubric.json"));
        }
        assert_eq!(recent.as_slice().len(), MAX_RECENT);
        assert_eq!(recent.as_slice()[0], "path_11.rubric.json");
        assert_eq!(recent.as_slice()[MAX_RECENT - 1], "path_2.rubric.json");
        assert!(recent.iter().all(|p| p != "path_0.rubric.json"));
        assert!(recent.iter().all(|p| p != "path_1.rubric.json"));
    }

    #[test]
    fn recent_list_clear_empties_list() {
        let mut recent = RecentList::default();
        recent.push("a.rubric.json");
        recent.push("b.rubric.json");
        recent.clear();
        assert!(recent.is_empty());
    }

    #[test]
    fn recent_list_serde_roundtrip_is_json_array_of_strings() {
        let mut recent = RecentList::default();
        recent.push("first.rubric.json");
        recent.push("second.rubric.json");
        let json = serde_json::to_string(&recent).expect("serialize");
        assert_eq!(json, r#"["second.rubric.json","first.rubric.json"]"#);
        let back: RecentList = serde_json::from_str(&json).expect("deserialize");
        assert_eq!(back, recent);
    }

    #[test]
    fn settings_with_legacy_recent_paths_field_still_loads() {
        // Transient project files recorded recents inside Settings; serde
        // (no `deny_unknown_fields` in this codebase) ignores the now-unknown
        // field instead of failing.
        let json = r#"{
            "author": "Reviewer",
            "auto_save": false,
            "auto_save_interval_secs": 60,
            "ui_scale": 1.0,
            "show_grid": false,
            "show_measurements": true,
            "recent_paths": ["old.rubric.json"]
        }"#;
        let settings: Settings = serde_json::from_str(json).expect("deserialize");
        assert_eq!(settings.precision, 3);
    }

    #[test]
    fn auto_save_interval_label_formats_minutes_and_seconds() {
        assert_eq!(auto_save_interval_label(30), "30 seconds");
        assert_eq!(auto_save_interval_label(45), "45 seconds");
        assert_eq!(auto_save_interval_label(60), "1 minute");
        assert_eq!(auto_save_interval_label(120), "2 minutes");
        assert_eq!(auto_save_interval_label(600), "10 minutes");
    }

    #[test]
    fn new_project_carries_the_current_schema_version() {
        assert_eq!(Project::new("Plan").schema_version, CURRENT_SCHEMA_VERSION);
    }

    #[test]
    fn legacy_project_without_schema_version_loads_current() {
        let mut value = serde_json::to_value(Project::new("Legacy")).expect("json");
        value
            .as_object_mut()
            .expect("object")
            .remove("schema_version");
        let loaded: Project = serde_json::from_value(value).expect("deserialize legacy");
        assert_eq!(loaded.schema_version, CURRENT_SCHEMA_VERSION);
    }

    #[test]
    fn project_new_has_no_source_pdf() {
        assert_eq!(Project::new("Plan").source_pdf, None);
    }

    #[test]
    fn project_source_pdf_serde_roundtrip() {
        let mut project = Project::new("Plan");
        project.source_pdf = Some("plans/site.pdf".into());
        let json = serde_json::to_string(&project).expect("serialize");
        let back: Project = serde_json::from_str(&json).expect("deserialize");
        assert_eq!(back, project);
        assert_eq!(back.source_pdf.as_deref(), Some("plans/site.pdf"));
    }

    #[test]
    fn legacy_project_without_source_pdf_loads_none() {
        let mut value = serde_json::to_value(Project::new("Legacy")).expect("project json");
        value
            .as_object_mut()
            .expect("project object")
            .remove("source_pdf");

        let loaded: Project = serde_json::from_value(value).expect("deserialize legacy");
        assert_eq!(loaded.source_pdf, None);
    }

    #[test]
    fn from_pdf_builds_one_page_per_page_size() {
        let sizes = [(612.0, 792.0), (595.28, 841.89)];
        let project = Project::from_pdf("Site Plan", "plans/site.pdf", &sizes);

        assert_eq!(project.name, "Site Plan");
        assert_eq!(project.source_pdf.as_deref(), Some("plans/site.pdf"));
        assert_eq!(project.documents.len(), 1);
        assert_eq!(project.active_document, 0);

        let document = &project.documents[0];
        assert_eq!(document.title, "Site Plan");
        assert_eq!(document.source_path.as_deref(), Some("plans/site.pdf"));
        assert_eq!(document.page_count(), 2);

        let first = document.pages[0];
        assert_eq!(first.index, 0);
        assert_eq!(first.width, 612.0);
        assert_eq!(first.height, 792.0);
        assert_eq!(first.rotation, 0);
        assert_eq!(first.scale, Page::a4(0).scale);

        let second = document.pages[1];
        assert_eq!(second.index, 1);
        assert!((second.width - 595.28).abs() < 0.001);
        assert!((second.height - 841.89).abs() < 0.001);
    }

    #[test]
    fn from_pdf_roundtrips_through_serde() {
        let project = Project::from_pdf("Plan", "/tmp/plan.pdf", &[(100.0, 200.0)]);
        let json = serde_json::to_string(&project).expect("serialize");
        let back: Project = serde_json::from_str(&json).expect("deserialize");

        assert_eq!(back, project);
        assert_eq!(back.source_pdf.as_deref(), Some("/tmp/plan.pdf"));
        assert_eq!(back.documents[0].pages[0].width, 100.0);
        assert_eq!(back.documents[0].pages[0].height, 200.0);
        assert_eq!(back.documents[0].pages[0].index, 0);
    }

    #[test]
    fn from_pdf_with_no_pages_falls_back_to_one_a4_page_without_panicking() {
        let project = Project::from_pdf("Empty", "empty.pdf", &[]);

        assert_eq!(project.documents.len(), 1);
        assert_eq!(project.documents[0].page_count(), 1);

        let page = project.documents[0].primary_page().expect("primary page");
        let a4 = Page::a4(0);
        assert_eq!(page.index, 0);
        assert_eq!(page.width, a4.width);
        assert_eq!(page.height, a4.height);
        assert_eq!(page.rotation, 0);
    }

    #[test]
    fn tool_all_contains_all_26_variants_exactly_once() {
        assert_eq!(Tool::ALL.len(), 26);
        for (i, tool) in Tool::ALL.iter().enumerate() {
            for other in Tool::ALL.iter().skip(i + 1) {
                assert_ne!(tool, other, "duplicate variant in Tool::ALL: {tool:?}");
            }
        }
    }

    #[test]
    fn tool_all_is_in_enum_declaration_order() {
        assert_eq!(
            Tool::ALL,
            [
                Tool::Select,
                Tool::Highlight,
                Tool::Strikeout,
                Tool::Underline,
                Tool::Squiggly,
                Tool::Text,
                Tool::Callout,
                Tool::Note,
                Tool::Stamp,
                Tool::Legend,
                Tool::Rectangle,
                Tool::Ellipse,
                Tool::Cloud,
                Tool::Polygon,
                Tool::Polyline,
                Tool::Line,
                Tool::Arrow,
                Tool::Ink,
                Tool::MeasureLength,
                Tool::MeasurePerimeter,
                Tool::MeasureArea,
                Tool::MeasureAngle,
                Tool::MeasureDiameter,
                Tool::MeasureRadius,
                Tool::MeasureCount,
                Tool::Calibrate,
            ]
        );
    }

    #[test]
    fn every_tool_has_a_shortcut_key() {
        for tool in Tool::ALL {
            assert!(
                tool.shortcut_key().is_some(),
                "tool {tool:?} has no shortcut key"
            );
        }
    }

    #[test]
    fn tool_shortcut_keys_are_pairwise_unique() {
        let mut keys: Vec<char> = Tool::ALL
            .iter()
            .map(|tool| tool.shortcut_key().expect("every tool has a key"))
            .collect();
        keys.sort_unstable();
        let unique = {
            let mut seen = keys.clone();
            seen.dedup();
            seen
        };
        assert_eq!(
            keys.len(),
            unique.len(),
            "duplicate shortcut keys in {keys:?}"
        );
    }

    #[test]
    fn tool_shortcut_key_roundtrips_via_from_shortcut_key() {
        for tool in Tool::ALL {
            let key = tool.shortcut_key().expect("every tool has a key");
            assert_eq!(
                Tool::from_shortcut_key(key),
                Some(tool),
                "shortcut '{key}' did not round-trip to {tool:?}"
            );
        }
    }

    #[test]
    fn tool_from_shortcut_key_is_ascii_case_insensitive() {
        assert_eq!(Tool::from_shortcut_key('V'), Tool::from_shortcut_key('v'));
        for tool in Tool::ALL {
            let key = tool.shortcut_key().expect("every tool has a key");
            let upper = key.to_ascii_uppercase();
            assert_eq!(Tool::from_shortcut_key(upper), Some(tool));
            assert_eq!(Tool::from_shortcut_key(key), Some(tool));
        }
    }

    #[test]
    fn tool_from_shortcut_key_rejects_unknown_keys() {
        for key in ['x', 'z', '0', '8', '9', ' ', '\n', 'é'] {
            assert_eq!(
                Tool::from_shortcut_key(key),
                None,
                "key {key:?} unexpectedly resolved to a tool"
            );
        }
    }

    #[test]
    fn tool_shortcut_table_matches_documented_mapping() {
        let expected = [
            (Tool::Select, 'v'),
            (Tool::Highlight, 'h'),
            (Tool::Strikeout, 's'),
            (Tool::Underline, 'u'),
            (Tool::Squiggly, 'q'),
            (Tool::Text, 't'),
            (Tool::Callout, 'c'),
            (Tool::Note, 'n'),
            (Tool::Stamp, 'm'),
            (Tool::Legend, 'g'),
            (Tool::Rectangle, 'r'),
            (Tool::Ellipse, 'o'),
            (Tool::Cloud, 'd'),
            (Tool::Polygon, 'p'),
            (Tool::Polyline, 'y'),
            (Tool::Line, 'l'),
            (Tool::Arrow, 'a'),
            (Tool::Ink, 'i'),
            (Tool::MeasureLength, '1'),
            (Tool::MeasurePerimeter, '2'),
            (Tool::MeasureArea, '3'),
            (Tool::MeasureAngle, '4'),
            (Tool::MeasureDiameter, '5'),
            (Tool::MeasureRadius, '6'),
            (Tool::MeasureCount, '7'),
            (Tool::Calibrate, 'k'),
        ];
        assert_eq!(expected.len(), Tool::ALL.len());
        for (tool, key) in expected {
            assert_eq!(tool.shortcut_key(), Some(key));
            assert_eq!(Tool::from_shortcut_key(key), Some(tool));
        }
    }

    #[test]
    fn tool_serde_representation_is_unaffected_by_shortcuts() {
        for tool in Tool::ALL {
            let json = serde_json::to_string(&tool).expect("serialize tool");
            let back: Tool = serde_json::from_str(&json).expect("deserialize tool");
            assert_eq!(back, tool);
        }
        assert_eq!(
            serde_json::to_string(&Tool::MeasureDiameter).expect("serialize"),
            "\"measure_diameter\""
        );
    }

    #[test]
    fn calibrate_tool_is_not_a_markup_and_not_a_measure_tool() {
        let tool = Tool::Calibrate;
        assert_eq!(tool.to_kind(), None, "calibration never creates a markup");
        assert!(!tool.is_measure_tool());
        assert!(!tool.is_draw_tool(), "calibration draws no markup");
    }

    #[test]
    fn calibrate_tool_labels_itself() {
        assert_eq!(Tool::Calibrate.label(), "Calibrate");
        // Every tool exposes a usable label and a non-empty description.
        for tool in Tool::ALL {
            assert!(!tool.label().is_empty(), "{tool:?} has an empty label");
            assert!(!tool.describe().is_empty(), "{tool:?} has no description");
        }
    }

    #[test]
    fn calibrate_tool_describes_the_page_scale_gesture() {
        let text = Tool::Calibrate.describe().to_lowercase();
        assert!(text.contains("calibrat"), "unexpected describe(): {text}");
        assert!(text.contains("scale"), "unexpected describe(): {text}");
    }

    #[test]
    fn calibrate_tool_serde_representation_is_snake_case() {
        let json = serde_json::to_string(&Tool::Calibrate).expect("serialize");
        assert_eq!(json, "\"calibrate\"");
        let back: Tool = serde_json::from_str(&json).expect("deserialize");
        assert_eq!(back, Tool::Calibrate);
    }

    #[test]
    fn history_new_starts_at_the_initial_project_with_no_travel() {
        let initial = Project::new("Initial");
        let history = History::new(initial.clone());
        assert_eq!(history.snapshots.len(), 1);
        assert_eq!(history.cursor, 0);
        assert!(!history.can_undo());
        assert!(!history.can_redo());
        assert_eq!(history.current(), &initial);
    }

    #[test]
    fn history_undo_redo_roundtrip() {
        let initial = Project::new("Initial");
        let mut modified = initial.clone();
        modified.rename("Modified");

        let mut history = History::new(initial.clone());
        history.push(modified.clone());

        assert!(history.undo());
        assert_eq!(history.current(), &initial);
        assert!(history.redo());
        assert_eq!(history.current(), &modified);
    }

    #[test]
    fn history_undo_at_bottom_and_redo_at_tip_change_nothing() {
        let initial = Project::new("Initial");
        let mut modified = initial.clone();
        modified.rename("Modified");

        let mut history = History::new(initial.clone());
        history.push(modified);

        assert!(history.undo());
        assert!(!history.can_undo());
        assert!(!history.undo());
        assert_eq!(history.current(), &initial);

        assert!(history.redo());
        assert!(!history.can_redo());
        assert!(!history.redo());
        assert_eq!(history.current().name, "Modified");
    }

    #[test]
    fn history_push_truncates_the_redo_branch() {
        let initial = Project::new("Initial");
        let mut a = initial.clone();
        a.rename("A");
        let mut b = initial.clone();
        b.rename("B");

        let mut history = History::new(initial);
        history.push(a);
        assert!(history.undo());
        assert!(history.can_redo());

        history.push(b);
        assert!(!history.can_redo());
        assert!(!history.redo());
        assert_eq!(history.current().name, "B");
    }

    #[test]
    fn history_push_caps_at_128_snapshots_dropping_the_oldest() {
        let initial = Project::new("Initial");
        let mut history = History::new(initial.clone());

        for i in 1..=200 {
            let mut project = initial.clone();
            project.rename(format!("p{i}"));
            history.push(project);
        }

        assert_eq!(history.snapshots.len(), 128);
        assert_eq!(history.cursor, 127);
        assert_eq!(history.current().name, "p200");
        assert!(history.can_undo());

        assert!(history.undo());
        assert_eq!(history.current().name, "p199");

        while history.undo() {
            // Fully unwind to the oldest surviving snapshot.
        }
        assert_eq!(history.current().name, "p73");
        assert!(!history.can_undo());
    }

    #[test]
    fn history_overwrite_current_replaces_the_tip_without_a_new_entry() {
        let initial = Project::new("Initial");
        let mut updated = initial.clone();
        updated.rename("Updated");

        let mut history = History::new(initial);
        let entries_before = history.snapshots.len();

        history.overwrite_current(updated.clone());
        assert_eq!(history.snapshots.len(), entries_before);
        assert_eq!(history.current(), &updated);
        assert!(!history.can_undo());
        assert!(!history.can_redo());
    }

    #[test]
    fn history_clear_resets_to_a_fresh_single_snapshot() {
        let initial = Project::new("Initial");
        let mut modified = initial.clone();
        modified.rename("Modified");

        let mut history = History::new(initial);
        history.push(modified);
        assert!(history.can_undo());

        let fresh = Project::new("Fresh");
        history.clear(fresh.clone());
        assert_eq!(history.snapshots.len(), 1);
        assert_eq!(history.cursor, 0);
        assert_eq!(history.current(), &fresh);
        assert!(!history.can_undo());
        assert!(!history.can_redo());
    }

    #[test]
    fn tool_metadata_labels_are_unique_and_match_tool_label() {
        // (a) Every TOOL_METADATA label is non-empty and unique across the 26 entries.
        let labels: Vec<&str> = TOOL_METADATA.iter().map(|meta| meta.label).collect();
        assert_eq!(labels.len(), 26);
        for label in &labels {
            assert!(!label.is_empty(), "empty label in TOOL_METADATA");
        }
        let mut sorted = labels.clone();
        sorted.sort_unstable();
        let mut unique = sorted.clone();
        unique.dedup();
        assert_eq!(
            sorted.len(),
            unique.len(),
            "duplicate labels in TOOL_METADATA: {sorted:?}"
        );

        // (b) For every tool, Tool::label() equals the TOOL_METADATA entry's label.
        for tool in Tool::ALL {
            let meta = tool_meta(tool).expect("metadata for tool");
            assert_eq!(tool.label(), meta.label, "label mismatch for {tool:?}");
        }
    }

    #[test]
    fn settings_without_bates_field_defaults_to_disabled() {
        // A project saved before Bates numbering existed must still load: the
        // `#[serde(default)]` on `Settings::bates` supplies a disabled config.
        let json = r#"{
            "author": "Reviewer",
            "auto_save": false,
            "auto_save_interval_secs": 60,
            "ui_scale": 1.0,
            "show_grid": false,
            "show_measurements": true,
            "precision": 3
        }"#;
        let settings: Settings = serde_json::from_str(json).expect("deserialize");
        assert_eq!(settings.bates, BatesConfig::default());
        assert!(!settings.bates.enabled);
    }

    #[test]
    fn close_document_switches_active_to_neighbour() {
        let mut p = Project::new("P");
        let d1 = Document::empty("Doc1");
        let id1 = d1.id;
        p.add_document(d1);
        let d2 = Document::empty("Doc2");
        let id2 = d2.id;
        p.add_document(d2);
        assert_eq!(p.active_document, 2);
        assert!(p.close_document(id2));
        assert_eq!(p.documents.len(), 2);
        assert_eq!(p.active_document, 1);
        assert_eq!(p.active().unwrap().title, "Doc1");
        let _ = id1;
    }

    #[test]
    fn close_document_refuses_last() {
        let mut p = Project::new("P");
        let id = p.documents[0].id;
        assert!(!p.close_document(id));
        assert_eq!(p.documents.len(), 1);
    }

    #[test]
    fn close_document_preserves_titles() {
        let mut p = Project::new("P");
        let d = Document::empty("Secondary");
        p.add_document(d);
        let first_id = p.documents[0].id;
        assert!(p.close_document(first_id));
        assert_eq!(p.documents[0].title, "Secondary");
    }

    #[test]
    fn set_active_document_switches_index() {
        let mut p = Project::new("P");
        let d = Document::empty("Second");
        let id = d.id;
        p.add_document(d);
        assert_eq!(p.active_document, 1);
        assert!(p.set_active_document(p.documents[0].id));
        assert_eq!(p.active_document, 0);
        assert!(!p.set_active_document(uuid::Uuid::new_v4()));
        let _ = id;
    }
}
