//! Canvas: page rendering, tool interaction, drafting and selection (spec B-201).
//!
//! Split into interaction handling (called from `ui()`) and painting (called from `App::paint`).

use std::collections::{HashMap, HashSet};
use cpui::{Color, Frame, Rect, Response, Stroke};
use uuid::Uuid;
use crate::data::pdf::find_text_line_at_point_cached;
use crate::domain::markup::{count_markers_on_page, next_count_number, text_line_height};
use crate::domain::{angle_degrees, format_value, session::{DrawState, InspectorMode, StatusKind, UiState}, Corner, GlyphBox, GlyphLine, GlyphRange, Markup, MarkupGeometry, MarkupKind, Project, Pt, Rect as DRect};
use crate::ui::canvas_draw::{draw_measure_badge, draw_selection};
use crate::ui::canvas_geom::{hit_tolerance_page, to_screen_rotated};
use crate::ui::canvas_hit::{handle_at, pick_markup_id};

const PAGE_BG: Color = Color::WHITE;
const PAGE_BORDER: Color = Color::from_rgb(200, 206, 218);
const PAGE_INK: Color = Color::from_rgb(32, 34, 48);
const PAGE_INK_MUTED: Color = Color::from_rgb(110, 116, 132);
const CARD_BG: Color = Color::WHITE;
const DRAFT_BBOX: Color = Color::from_rgba_unmultiplied(30, 144, 255, 89);

/// Check whether the user can create markups.
fn creation_allowed(project: &Project, ui_state: &mut UiState) -> bool {
    let has_document = project.active().is_some();
    let is_locked = project.active().and_then(|d| d.default_layer()).is_some_and(|l| l.locked);
    if has_document && is_locked {
        ui_state.set_status(StatusKind::Warning, "Layer locked — new markups cannot be created");
    }
    has_document && !is_locked;
}

fn draw_markup(frame: &mut Frame<'_>, origin: Pt, pan: (f32, f32), zoom: f32, markup: &Markup, show_measurements: bool, page_width: f32, page_height: f32) {
    let stroke = Stroke::new(1.0, match markup.kind {
        MarkupKind::Highlight => Color::from_rgb(255, 215, 0),
        _ => Color::from_rgb(32, 34, 48),
    });
    match markup.geometry {
        MarkupGeometry::Bounds(r) => {
            let rect = Rect::from_min_max(
                to_screen_rotated(r.top_left(), pan, zoom, origin, page_width, page_height),
                to_screen_rotated(r.bottom_right(), pan, zoom, origin, page_width, page_height),
            );
            frame.rect(rect, stroke.color(), 0.5);
        }
        MarkupGeometry::TextAnchor { at, .. } => {
            let point = to_screen_rotated(at, pan, zoom, origin, page_width, page_height);
            frame.rect(point, stroke.color(), 1.0);
        }
        _ => {},
    }
}