//! Canvas (central panel) orchestration.
//!
//! Extracted from `ui/app.rs` to reduce the god-file size.

use cpui::{App, Bitmap, Color, Options, Rect, Response, Sizing, Ui};

use std::collections::{HashMap, HashSet};
use std::collections::{HashMap, HashSet};
use std::path::PathBuf;


use crate::data::{
    autosave, autosave_due, load_prefs, load_project, load_recent, normalise_project_filename,
    save_prefs, save_project, save_recent,
};
use crate::domain::style::DefaultStyles;
use crate::domain::units::calibrate_scale;
use crate::domain::{
    session::{DrawState as DomainDrawState, InspectorMode, MarkupLayerFilter, StatusKind, TextEditState},
    view, AppPrefs, Corner, Document, EditorAction, Grid, History, Markup, MarkupGroupKey,
    MarkupKind, MarkupListSort, MarkupStyle, MeasureUnit, Project, Report, ReportGroupKey,
    ReviewStatus, StampPreset, StylePreset, StylePresetLibrary, Theme, Tool,
};
use crate::ui::{app_dialogs, canvas, pages, theme};
use uuid::Uuid;

// Custom logic for drawing and updating the application UI.

...
