//! Domain module re-exports and common types.

pub mod a11y;
pub mod action;
pub mod bates;
pub mod commands;
pub mod diff;
pub mod document;
pub mod export_print;
pub mod geom;
pub mod grid;
pub mod markup;
pub mod markup_comment;
pub mod markup_geometry;
pub use markup_geometry::{text_box_rect, text_line_height, MarkupGeometry};
pub mod markup_list;
pub mod markup_measurement;
pub mod markup_stamp;
pub mod panel;
pub mod predefined_profiles;
pub mod profile;
pub mod project;
pub mod report;
pub mod style;
pub mod style_preset;
pub mod takeoff;
pub mod text_anchor;
pub mod theme;
pub mod thumb_render;
pub mod thumbs;
pub mod toolbar;
pub mod units;
pub mod view;
pub mod workspace;

pub mod export_error;
pub mod session;

pub use a11y::{audit, contrast_ratio, meets, relative_luminance, A11yIssue, AuditPair, WcagLevel};
pub use action::EditorAction;
pub use bates::{
    BatesConfig, BatesCorner, BatesRange, DEFAULT_BATES_DIGITS, MAX_BATES_DIGITS, MAX_BATES_START,
    MIN_BATES_DIGITS,
};
pub use commands::{
    command_count, command_registry, commands_by_category, get_all_command_ids, get_command,
    get_commands_for_category, has_command,
};
pub use diff::{diff_documents, diff_projects, DiffResult, MarkupChange, MarkupSummaryRow};
pub use document::{Document, Layer, LayerError, Page};
pub use geom::{
    angle_degrees, path_length, polygon_area, rotate_rect_cw, rotated_page_size, Pt, Rect,
};
pub use grid::{nice_step, ruler_ticks, Grid};
pub use markup::{Corner, Markup, MarkupKind, ReviewStatus, ToolGroup};
pub use markup_comment::Comment;
pub use markup_list::{MarkupGroupKey, MarkupList, MarkupListFilter, MarkupListSort, MarkupRow};
pub use markup_measurement::Measurement;
pub use markup_stamp::StampPreset;
pub use panel::PanelLayout;
pub use panel::PanelLayout;
pub use panel::PanelLayout;
pub use panel::{
    predefined_layouts, DockLocation, DockedPanel, FloatingMode, FloatingPanel,
    PanelAccessBarState, PanelLayout, SplitOrientation, SplitTree, TabGroup, PANEL_SCHEMA_VERSION,
};
pub use predefined_profiles::{
    create_default_profile, create_markup_profile, create_measurement_profile,
    create_review_profile, find_predefined_by_id, find_predefined_by_name, is_predefined_id,
    predefined_profiles, serialize_predefined_profiles_json,
};
pub use profile::{
    CanvasSettings, MeasurementDefaults, Profile, ProfileSummary, ToolbarLayout,
    CURRENT_PROFILE_SCHEMA_VERSION, MAX_PROFILES, MAX_PROFILE_DESCRIPTION_LENGTH,
    MAX_PROFILE_NAME_LENGTH, PROFILE_EXTENSION, PROFILE_WARNING_THRESHOLD,
};
pub use project::{
    auto_save_interval_label, History, Project, ProjectSnapshot, RecentList, Settings, Tool,
    AUTO_SAVE_INTERVALS, CURRENT_SCHEMA_VERSION, MAX_RECENT, MIN_AUTO_SAVE_INTERVAL_SECS,
};
pub use report::{Report, ReportEntry, ReportGroupKey, ReportSection, StatusCounts, NONE_LABEL};
pub use style::{palette, Color, DashPattern, FillMode, MarkupStyle};
pub use style_preset::{
    export_set_json, import_set_json, PresetSet, StylePreset, StylePresetLibrary, ToolSetExport,
};
pub use takeoff::{QuantityRow, TakeoffCondition, TakeoffError, TakeoffSettings};
pub use text_anchor::{GlyphBox, GlyphLine, GlyphRange};
pub use theme::{AppPrefs, Theme};
pub use thumb_render::{
    plan_disk_eviction, DiskCacheEntry, RenderJob, RenderKey, RenderOutcome, RenderQueueState,
    TextureLru, MAX_DISK_CACHE_AGE_SECS, MAX_DISK_CACHE_BYTES,
};
pub use thumbs::{thumb_layout, ThumbLayout};
pub use toolbar::{
    CommandCategory, CommandId, CommandInfo, QuickAccessConfig, ToolbarConfig, ToolbarItem,
    ToolbarLockState, ToolbarProfileConfig,
};
pub use units::{
    clamp_precision, format_value, format_value_precise, MeasureKind, MeasureUnit, Scale,
    DEFAULT_PRECISION, MAX_PRECISION,
};
pub use workspace::{PanelId, Region, WorkspaceState};

pub use export_error::ExportError;
pub use session::{
    DrawState, InspectorMode, MarkupLayerFilter, StatusKind, TextEditState, UiState,
};
