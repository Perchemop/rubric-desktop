//! The main cpui application: layout, state, and high-level orchestration.

use std::collections::{HashMap, HashSet};
use std::path::{PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use cpui::{App, AppControl, Appearance, Bitmap, Color, Key, Options, Rect, RichText, Side, Style, TextAntialias, TextScale, Ui, Waker, Window};

use crate::data::{
    autosave, autosave_due, load_prefs, load_project, load_recent, normalise_project_filename,
    save_prefs, save_project, save_recent,
};
use crate::domain::style::DefaultStyles;
use crate::domain::units::calibrate_scale;
use crate::domain::{
    session::{DrawState, InspectorMode, MarkupLayerFilter, StatusKind, TextEditState},
    view, AppPrefs, Corner, Document, EditorAction, Grid, History, Markup, MarkupGroupKey,
    MarkupKind, MarkupListSort, MarkupStyle, MeasureUnit, Project, Report, ReportGroupKey,
    ReviewStatus, StampPreset, StylePreset, StylePresetLibrary, Theme, Tool,
};
use crate::ui::{app_dialogs, canvas, pages, theme};
use uuid::Uuid;


// Custom logic for drawing and updating the application UI.

...
