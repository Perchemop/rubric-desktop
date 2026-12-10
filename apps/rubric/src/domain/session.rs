//! Session state types shared between domain, data, and UI layers.
//!
//! These types are UI-adjacent but must live in the domain layer so that
//! the data layer (render, export/print workers) can depend on them without
//! pulling in the UI layer. They are serializable and contain no egui
//! types that would leak UI concerns into the domain.
use std::collections::HashMap;
use uuid::Uuid;

use crate::domain::geom::Pt;
use crate::domain::markup::{MarkupKind, ReviewStatus};
use crate::domain::style::MarkupStyle;
use crate::domain::style_preset::StylePreset;
use crate::domain::takeoff::TakeoffCondition;
use crate::domain::units::MeasureUnit;
use crate::domain::workspace::{Grid, WorkspaceState};

/// Drawing state for the canvas — mirrors ui/app.rs DrawState but without
/// egui-specific types. Used by the render and export/print workers.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub enum DrawState {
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
    /// Dragging a text-anchored markup across a text line.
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
    /// Placing a count marker.
    Count { kind: MarkupKind },
    /// Two-click page-scale calibration.
    Calibrate { start: Option<Pt>, end: Pt },
}

impl Default for DrawState {
    fn default() -> Self {
        DrawState::Idle
    }
}

/// Minimal UI state needed by the data layer (render, export/print workers).
/// This is a subset of the full UiState from ui/app.rs, containing only
/// fields that the data layer actually reads during headless rendering.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize, Default)]
pub struct UiState {
    /// Currently displayed page index.
    pub current_page: usize,
    /// Canvas zoom level.
    pub zoom: f32,
    /// Canvas pan offset.
    pub pan: (f32, f32),
    /// Page origin in screen space.
    pub page_origin: (f32, f32),
}

impl UiState {
    /// Create a default UiState for headless rendering.
    pub fn headless_default() -> Self {
        Self::default()
    }
}

/// Editor action types — re-exported from action module for convenience.
pub use crate::domain::action::EditorAction;

/// Inspector tab mode.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, serde::Serialize, serde::Deserialize)]
pub enum InspectorMode {
    #[default]
    Selection,
    Properties,
    Comments,
    Measurements,
    Settings,
}

/// Visual severity for status messages.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, serde::Serialize, serde::Deserialize)]
pub enum StatusKind {
    #[default]
    Info,
    Success,
    Warning,
    Error,
}

/// Layer criterion in the Markups List.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, serde::Serialize, serde::Deserialize)]
pub enum MarkupLayerFilter {
    #[default]
    All,
    DefaultLayer,
    Layer(Uuid),
}

/// Text editor state (minimal version for domain).
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize, Default)]
pub struct TextEditState {
    pub id: Uuid,
    pub original: String,
    pub current: String,
    /// Whether the editor has requested focus this frame (UI layer use only).
    pub focus_requested: bool,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn draw_state_default_is_idle() {
        assert_eq!(DrawState::default(), DrawState::Idle);
    }

    #[test]
    fn ui_state_default_is_usable() {
        let state = UiState::headless_default();
        assert_eq!(state.current_page, 0);
        assert_eq!(state.zoom, 1.0);
        assert_eq!(state.pan, (0.0, 0.0));
        assert_eq!(state.page_origin, (0.0, 0.0));
    }

    #[test]
    fn draw_state_serializes() {
        let state = DrawState::Bounds {
            start: Pt::new(10.0, 20.0),
            kind: MarkupKind::Rectangle,
            end: Pt::new(100.0, 200.0),
        };
        let json = serde_json::to_string(&state).unwrap();
        assert!(json.contains("Bounds"));
        assert!(json.contains("Rectangle"));
        let back: DrawState = serde_json::from_str(&json).unwrap();
        assert_eq!(state, back);
    }

    #[test]
    fn ui_state_serializes() {
        let state = UiState {
            current_page: 5,
            zoom: 1.5,
            pan: (10.0, 20.0),
            page_origin: (0.0, 0.0),
        };
        let json = serde_json::to_string(&state).unwrap();
        let back: UiState = serde_json::from_str(&json).unwrap();
        assert_eq!(state, back);
    }
}