//! Canvas: page rendering, tool interaction, drafting and selection.

use std::path::Path;

use eframe::egui::{self, Align2, Color32, FontId, Painter, Pos2, Sense, Ui, Vec2};
use image;
use uuid::Uuid;

use crate::data::pdf::find_text_line_at_point_cached;
use crate::domain::markup::{
    count_markers_on_page, count_total_label, next_count_number, text_line_height,
};
use crate::domain::{
    angle_degrees, format_value, Corner, GlyphBox, GlyphLine, GlyphRange, Markup, MarkupGeometry,
    MarkupKind, MeasureKind, Project, Pt, Rect as DRect, ReviewStatus, StampContent, StampPreset,
    StylePreset, Tool,
};

use super::theme::{to_color32, TEXT_SIZE_BODY_SMALL};

/// Paper-white page background painted when no PDF texture is available.
/// Dark mode keeps the page paper-white by design (theme.rs); only the
/// surrounding chrome follows the theme.
const PAGE_BG: Color32 = Color32::WHITE;
/// Outline stroke drawn around the page rectangle.
const PAGE_BORDER: Color32 = Color32::from_rgb(200, 206, 218);
/// Fixed dark ink used on the always-paper-white page. Equals the theme's
/// `LIGHT_TEXT` (32, 34, 48) so empty-state copy stays legible on the sheet.
const PAGE_INK: Color32 = Color32::from_rgb(32, 34, 48);
/// Rubber-band drag must travel at least this many logical px before it
/// selects (v0.8.8 P1, R2); a shorter press on empty canvas clears instead.
const MARQUEE_MIN_TRAVEL: f32 = 4.0;
/// Draft bounding-box stroke used for empty text markups.
const DRAFT_BBOX: Color32 = Color32::from_rgba_premultiplied(30, 144, 255, 89);

use crate::ui::canvas_draw::{
    draw_bates_overlay, draw_grid, draw_measure_badge, draw_minimap, draw_rulers, draw_selection,
    draw_selection_ring, draw_snap_ring,
};
use crate::ui::canvas_geom::{
    hit_tolerance_page, measure_anchor, screen_rect_page_rotated, to_page_rotated,
    to_screen_rotated,
};
use crate::ui::canvas_hit::{handle_at, pick_markup_id, point_handle_at};

/// Format the combined AccessKit accessible name for a placed Legend markup
/// (v0.8.10 P3, spec R7): the combined text label the painted rows carry,
/// e.g. `"Legend: Open 4, In review 0, Approved 0, Rejected 0"`. The counts
/// are the same live whole-document counts the paint shows, so the name is
/// only attached while the markup actually paints (the caller skips markups
/// on hidden layers and export frames). The canvas paint loop clones the
/// counts out of the project so this closure captures owned data only; the
/// unit test below asserts the exact wording through `legend_counts`.
pub(crate) fn legend_accessible_name_from_counts(
    counts: &crate::domain::report::StatusCounts,
) -> String {
    let rows = ReviewStatus::ALL
        .iter()
        .map(|s| format!("{} {}", s.label(), counts.count(*s)))
        .collect::<Vec<_>>()
        .join(", ");
    format!("Legend: {rows}")
}

/// Draw the on-page Legend markup content (v0.8.10 P1, spec R3): a titled
/// box with one row per status - swatch, label, live count. The counts come
/// from `crate::domain::legend_counts` and must be recomputed by the caller
/// on every frame; nothing is cached. `project` supplies the whole-document
/// counts (every markup of every document, not just the visible page).
fn draw_legend(painter: &Painter, project: &Project, sr: egui::Rect, zoom: f32) {
    // The box itself is already filled and bordered by the shared Bounds
    // paint arm; here we only paint the title and the four status rows.
    // Everything below is clipped to the markup bounds so a small box
    // stays legible instead of spilling (spec R3: clip, no ellipsis).
    let painter = painter.with_clip_rect(sr);
    let scale = zoom.max(0.35);
    let pad = 8.0 * scale;
    let text_h = 11.0 * scale;
    let row_h = text_h + 3.0 * scale;
    let title_h = text_h + 4.0 * scale;
    // Title "Legend": bold enough to read as a header at small sizes.
    painter.text(
        Pos2::new(sr.min.x + pad, sr.min.y + pad),
        Align2::LEFT_TOP,
        "Legend",
        FontId::proportional(12.0 * scale),
        PAGE_INK,
    );
    // One row per status in canonical order (ReviewStatus::ALL) with the
    // status swatch colour the side panel legend uses (spec R3), the label
    // and the live whole-document count (spec R2).
    let counts = crate::domain::legend_counts(project);
    let swatch = 8.0 * scale;
    let mut y = sr.min.y + pad + title_h;
    for status in ReviewStatus::ALL {
        let row_mid = y + row_h * 0.5;
        let swatch_c = egui::Rect::from_min_size(
            Pos2::new(sr.min.x + pad, row_mid - swatch * 0.5),
            egui::vec2(swatch, swatch),
        );
        // v0.8.10 P3 (spec R3/R7): the darkened swatch variant keeps every
        // status hue clear of WCAG AA-large (>= 3:1) on the box fill, and the
        // thin ink outline keeps each swatch's boundary legible on the
        // paper-white page even where a light hue would sit faintly.
        painter.rect_filled(
            swatch_c,
            egui::CornerRadius::same(2),
            to_color32(status.swatch_color()),
        );
        painter.rect_stroke(
            swatch_c,
            egui::CornerRadius::same(2),
            egui::Stroke::new(1.0, PAGE_INK),
            egui::StrokeKind::Inside,
        );
        let label_x = sr.min.x + pad + swatch + 5.0 * scale;
        painter.text(
            Pos2::new(label_x, row_mid),
            Align2::LEFT_CENTER,
            status.label(),
            FontId::proportional(text_h),
            PAGE_INK,
        );
        painter.text(
            Pos2::new(sr.max.x - pad, row_mid),
            Align2::RIGHT_CENTER,
            counts.count(status).to_string(),
            FontId::proportional(text_h),
            PAGE_INK,
        );
        y += row_h;
    }
}

/// Refuse to begin a draft when the markup it would create could not be edited.
///
/// New markups always land on the default layer (`layer_id = None`), so a
/// locked default layer would commit instantly uneditable markups. Returns
/// `false` when no document is open (nothing to add markups to) or when the
/// default layer is locked.
fn creation_allowed(project: &Project, ui_state: &mut super::app::UiState) -> bool {
    let has_document = project.active().is_some();
    let locked = project
        .active()
        .and_then(|d| d.default_layer())
        .is_some_and(|l| l.locked);
    let allowed = has_document && !locked;
    if has_document && locked {
        ui_state.set_status(
            super::app::StatusKind::Warning,
            "Layer locked — new markups cannot be created",
        );
    }
    allowed
}

/// Whether the unscaled-page measure prompt (v0.8.4 P1) must intercept a
/// starting measure gesture on this page: the tool is a measure tool, the
/// page still carries the paper default scale (`Scale::PAPER`, i.e. 1 pt =
/// 1 pt), the project has not suppressed the prompt, the user has not just
/// acknowledged a paper-scale measurement this session, and the calibration
/// dialog is not already open (it owns the flow, as for `Tool::Calibrate`).
fn measure_prompt_needed(
    project: &Project,
    page: &crate::domain::Page,
    ui_state: &super::app::UiState,
) -> bool {
    ui_state.active_tool.is_measure_tool()
        && page.scale == crate::domain::Scale::PAPER
        && project.settings.prompt_scale_on_measure
        && !ui_state.measure_prompt_ack
        && ui_state.calibration.is_none()
}

/// Intercept the first measure gesture on an unscaled page (v0.8.4 P1,
/// spec R1): discard the gesture (no markup, no snapshot) and open the
/// existing calibration dialog pre-filled from a nominal reference segment,
/// the same pre-fill a deliberate `Tool::Calibrate` open uses (segment
/// length under the page's *current* scale). The measure tool stays armed
/// so the interrupted measurement can be repeated after the dialog closes.
fn intercept_unscaled_measure(
    page: &crate::domain::Page,
    ui_state: &mut super::app::UiState,
    draw_state: &mut super::app::DrawState,
) {
    // 72 pt = one inch: a nominal reference the user adjusts in the dialog
    // (pre-filled as 72 units under the page's paper scale, exactly what a
    // deliberate Calibrate drag of one inch would show).
    const NOMINAL_SEGMENT_POINTS: f64 = 72.0;
    *draw_state = super::app::DrawState::Idle;
    // The pointer is usually still down at drag-start; block the still-held
    // drag from spawning a fresh draft the same way an Esc cancel does.
    ui_state.draw_cancelled = true;
    ui_state.calibration = Some(super::app::CalibrationDialog {
        page: ui_state.current_page,
        segment_points: NOMINAL_SEGMENT_POINTS,
        real_units: page
            .scale
            .points_to_units(NOMINAL_SEGMENT_POINTS)
            .max(f64::EPSILON),
        unit: page.scale.unit,
        suppress: false,
    });
    ui_state.set_status(
        super::app::StatusKind::Warning,
        "Page is not calibrated — set the scale or measure without it",
    );
}

/// Build glyph-tight text-anchor geometry for `start`..`end` on `line`.
///
/// A click (start == end) anchors the single glyph under the point (falling
/// back to the whole line); a drag anchors the glyphs the dragged rectangle
/// intersects (falling back to the whole line when the intersection is empty).
pub(crate) fn text_anchor_from_line(line: &GlyphLine, start: Pt, end: Pt) -> MarkupGeometry {
    let range = if start == end {
        match line.index_at(start) {
            Some(i) => GlyphRange::single(i),
            None => GlyphRange::all(line.len()),
        }
    } else {
        line.range_for_rect(DRect::from_corners(start, end))
    };
    let range = if range.is_empty() {
        GlyphRange::all(line.len())
    } else {
        range
    };
    let bounds = line.range_bounds(range).or_else(|| line.bounds());
    let (at, text_width) = match bounds {
        Some(b) => (Pt::new(b.x, b.y), b.w.max(1.0)),
        None => (Pt::new(start.x, start.y), 1.0_f32.max(1.0)),
    };
    MarkupGeometry::TextAnchor {
        at,
        text: line.text_range(range),
        line_height: line.line_height,
        line_count: 1,
        text_width,
    }
}

/// The text line under `pp` when a source PDF is present, else `None`.
///
/// Uses the cached extraction (`find_text_line_at_point_cached`) so repeated
/// anchoring during a drag does not re-bind PDFium and re-parse the document
/// on every frame (UI audit P1-2).
fn line_at(project: &Project, page_index: usize, pp: Pt) -> Option<GlyphLine> {
    let source = project.source_pdf.as_deref()?;
    let line = find_text_line_at_point_cached(Path::new(source), page_index, pp.x, pp.y, 10.0)?;
    if line.chars.is_empty() {
        return None;
    }
    // The extraction layer carries the real per-character boxes (mapped into
    // display page space), so anchoring is glyph-tight without a synthetic
    // equal-width split.
    let glyphs: Vec<GlyphBox> = line
        .chars
        .iter()
        .map(|(ch, rect)| GlyphBox::new(*ch, *rect))
        .collect();
    Some(GlyphLine::new(glyphs, line.line_height))
}

/// Whether a drafted path is worth committing: it must have enough points
/// (`min`, which encodes whether the path is closed) and at least one edge
/// long enough to be meaningful — coincident points, which double-clicks and
/// repeated clicks produce, do not count.
fn path_points_ok(points: &[Pt], min: usize, _closed: bool) -> bool {
    points.len() >= min && points.windows(2).any(|w| w[0].distance(w[1]) > 0.5)
}

/// Whether an ink stroke is worth committing: it must contain at least two
/// distinct points and a small amount of total length.
fn ink_stroke_ok(strokes: &[Vec<Pt>]) -> bool {
    let point_count: usize = strokes.iter().map(|s| s.len()).sum();
    let total_len: f32 = strokes
        .iter()
        .flat_map(|s| s.windows(2))
        .map(|w| w[0].distance(w[1]))
        .sum();
    point_count >= 2 && (point_count >= 3 || total_len >= 1.0)
}

/// Load an image file into an egui texture. Used for image stamps (v0.8.6 P1).
/// Returns a fallback 1x1 white texture on any failure so the UI never panics.
fn load_image_texture(ctx: &egui::Context, path: &str) -> egui::TextureHandle {
    match image::open(path) {
        Ok(img) => {
            let img = img.to_rgba8();
            let size = [img.width() as usize, img.height() as usize];
            let pixels = img.into_raw();
            let color_image = egui::ColorImage::from_rgba_unmultiplied(size, &pixels);
            ctx.load_texture(
                format!("image_stamp:{}", path),
                color_image,
                egui::TextureOptions::LINEAR,
            )
        }
        Err(_) => {
            // Fallback: 1x1 white pixel so the UI stays coherent.
            let white = egui::ColorImage::new([1, 1], vec![egui::Color32::WHITE]);
            ctx.load_texture(
                format!("image_stamp:fallback:{}", path),
                white,
                egui::TextureOptions::LINEAR,
            )
        }
    }
}

/// egui temp key for the custom stamp tool draft shared with the inspector
/// picker (v0.8.3 R6). Same value as `inspector.rs`'s `CUSTOM_STAMP_TOOL_KEY`.
const CUSTOM_STAMP_TOOL_KEY: &str = "rubric_custom_stamp_tool_draft";

/// Apply the active stamp preset (and any validated custom text) to a freshly
/// created stamp markup. Non-stamp markups pass through untouched.
fn finish_markup(mut m: Markup, ui: &Ui, ui_state: &super::app::UiState) -> Markup {
    if m.kind == MarkupKind::Stamp {
        let preset = ui_state.active_stamp;
        let mut m = m.with_stamp(preset);
        m.style = m.style.with_stroke(preset.color());
        // Custom stamp text (v0.8.3 R6): when the picker holds validated text,
        // it becomes the drawn content (rendered amber, spec R8). Unvalidated
        // or empty drafts are ignored, never panic, and the plain preset
        // applies as before.
        if let Some(text) = ui
            .ctx()
            .data(|d| d.get_temp::<String>(egui::Id::unique(CUSTOM_STAMP_TOOL_KEY)))
        {
            if let Ok(valid) = crate::domain::markup_stamp::validate_custom_stamp_text(&text) {
                m.custom_stamp = Some(valid);
                m.style = m
                    .style
                    .with_stroke(crate::domain::markup_stamp::CUSTOM_STAMP_COLOR);
            }
        }
        m
    } else if let Some(preset) = &ui_state.pending_style_preset {
        // Tool Chest apply-at-creation (v0.4 gap #7): style only. Author /
        // subject already come from project settings / the kind label; there is
        // no review verdict to overwrite at creation time.
        m.with_style(preset.style)
    } else {
        // Apply per-kind default style override if set (gap #2: Set As Default).
        // When no override is set, effective_style falls back to
        // kind.default_style(), making this a no-op and preserving existing behaviour.
        if !ui_state.default_styles.is_empty() {
            m.style = ui_state.default_styles.effective_style(m.kind);
        }
        m
    }
}

/// Geometry for a Drawing Mode placement: the preset's captured (origin-
/// normalised) geometry translated so its bounding box's top-left corner sits
/// at `at` (the click point).
///
/// Returns `None` for a style-only preset, which is how the caller keeps
/// today's draw-a-new-markup path exactly as it was before Drawing Mode.
pub(crate) fn placed_geometry(preset: &StylePreset, at: Pt) -> Option<MarkupGeometry> {
    let captured = preset.geometry.as_ref()?;
    let bounds = captured.bounds();
    let mut placed = captured.clone();
    placed.translate(at.x - bounds.x, at.y - bounds.y);
    Some(placed)
}

/// The duplicate to place for a Tool Chest preset at `at`, when the armed
/// preset captured geometry AND its kind matches the active tool.
///
/// Style-only presets (`geometry: None`) and a mismatched active tool return
/// `None`, so the canvas falls through to its normal per-kind drawing path
/// with the preset styling the new markup — the pre-Drawing-Mode behaviour.
fn drawing_placement(
    ui_state: &super::app::UiState,
    kind: MarkupKind,
    at: Pt,
) -> Option<(StylePreset, MarkupGeometry)> {
    let preset = ui_state.pending_style_preset.as_ref()?;
    if preset.kind != kind {
        return None;
    }
    let geometry = placed_geometry(preset, at)?;
    Some((preset.clone(), geometry))
}

/// Snap a segment's endpoint to the nearest 0°/45°/90° direction from `start`,
/// keeping the same distance. Used when Shift is held while dragging to draw a
/// line or arrow (Bluebeam behaviour), and since v0.8.5 (spec R1) while Shift
/// is held during a Segment-type measure draft. Returns `end` unchanged for a
/// zero-length gesture.
fn constrain_segment_to_angle(start: Pt, end: Pt) -> Pt {
    let dx = end.x - start.x;
    let dy = end.y - start.y;
    let dist = (dx * dx + dy * dy).sqrt();
    if dist == 0.0 {
        return end;
    }
    let quarter = std::f32::consts::PI / 4.0;
    let angle = dy.atan2(dx);
    // Nearest multiple of 45°, as an octant index so the cardinal cases can be
    // placed exactly: trig at 90° leaves a ~4e-6 f32 drift that would show up
    // as a wobbly vertical/horizontal constraint while drawing.
    let octant = (angle / quarter).round() as i32;
    match octant.rem_euclid(8) {
        0 => Pt::new(start.x + dist, start.y),
        2 => Pt::new(start.x, start.y + dist),
        4 => Pt::new(start.x - dist, start.y),
        6 => Pt::new(start.x, start.y - dist),
        _ => {
            let snapped = octant as f32 * quarter;
            Pt::new(
                start.x + dist * snapped.cos(),
                start.y + dist * snapped.sin(),
            )
        }
    }
}

/// Snap a bounds endpoint so the rectangle is a square (width == height),
/// using the larger of the two extents and preserving the drag direction.
/// Used when Shift is held while dragging to draw a rectangle or ellipse.
/// Returns `end` unchanged for a zero-length gesture.
fn constrain_bounds_to_square(start: Pt, end: Pt) -> Pt {
    let dx = end.x - start.x;
    let dy = end.y - start.y;
    let s = dx.abs().max(dy.abs());
    if s == 0.0 {
        return end;
    }
    Pt::new(start.x + dx.signum() * s, start.y + dy.signum() * s)
}

/// v0.8.5 P1 (spec R2): snap radius for measure-draft endpoints, in logical
/// screen pixels. A code constant by design (spec non-goal: no global snap
/// setting); call sites convert it to page units by the current zoom.
pub(crate) const SNAP_RADIUS_PX: f32 = 8.0;

/// The vertex in `vertices` nearest to `cursor` when it lies within
/// `tolerance` (same units as the points), else `None`. Ties keep the first
/// vertex seen. Pure so Segment, Path and Angle drafts share one snap rule
/// (spec R2).
fn snap_to_vertex(
    cursor: Pt,
    vertices: impl IntoIterator<Item = Pt>,
    tolerance: f32,
) -> Option<Pt> {
    let mut best: Option<(f32, Pt)> = None;
    for v in vertices {
        let d = cursor.distance(v);
        let closer = match best {
            Some((bd, _)) => d < bd,
            None => true,
        };
        if d <= tolerance && closer {
            best = Some((d, v));
        }
    }
    best.map(|(_, v)| v)
}

/// The committed markup vertex on `page_index` nearest to `cursor` within
/// [`SNAP_RADIUS_PX`] logical px (converted to page units by `zoom`), or
/// `None`. Committed markups only: a draft never snaps to itself (spec R2).
pub(crate) fn measure_snap_target(
    project: &Project,
    page_index: usize,
    zoom: f32,
    cursor: Pt,
) -> Option<Pt> {
    let doc = project.active()?;
    let tolerance = SNAP_RADIUS_PX / zoom.max(0.1);
    let vertices = doc
        .markups
        .iter()
        .filter(|m| m.page == page_index)
        .flat_map(|m| m.draggable_points());
    snap_to_vertex(cursor, vertices, tolerance)
}

/// v0.8.4 P2 (spec R6): the live measurement label for an in-progress
/// measure draft, identical to what [`crate::domain::Markup::recompute_measurement`]
/// will store at commit time: radius is half the segment, area scales by
/// units_per_point squared, angle is raw degrees. Returning `None` hides
/// the badge (degenerate two-point geometry, sub-3-point area, and the
/// pre-vertex angle all measure nothing yet).
pub(crate) fn draft_measure_label(
    kind: MeasureKind,
    geometry: &MarkupGeometry,
    scale: crate::domain::Scale,
    precision: u8,
) -> Option<String> {
    let raw = match (geometry, kind) {
        (MarkupGeometry::Segment { a, b }, MeasureKind::Angle) => {
            // A two-point segment is not an angle: the vertex click comes
            // later in the gesture, so nothing is measured yet (spec R6).
            let _ = (a, b);
            None
        }
        (MarkupGeometry::Segment { a, b }, _) => Some(f64::from(a.distance(*b))),
        (MarkupGeometry::Path { points, closed }, MeasureKind::Perimeter) => {
            let len = if *closed {
                crate::domain::closed_path_length(points)
            } else {
                crate::domain::path_length(points)
            };
            Some(f64::from(len))
        }
        // An open path stores no area at commit time (shoelace over a line
        // is meaningless), so none is previewed either.
        (MarkupGeometry::Path { points, closed }, MeasureKind::Area) if *closed => {
            Some(f64::from(crate::domain::polygon_area(points)))
        }
        (MarkupGeometry::Angle { a, vertex, b }, MeasureKind::Angle) => {
            Some(f64::from(crate::domain::angle_degrees(*a, *vertex, *b)))
        }
        _ => None,
    }?;
    let raw = match kind {
        MeasureKind::Radius => raw / 2.0,
        _ => raw,
    };
    let value = match kind {
        MeasureKind::Angle => raw,
        MeasureKind::Area => raw * (scale.units_per_point * scale.units_per_point),
        _ => scale.points_to_units(raw),
    };
    Some(crate::domain::format_value_precise(
        kind, scale.unit, value, precision,
    ))
}

#[cfg(test)]
mod draft_measure_label_tests {
    use super::*;
    use crate::domain::{MeasureUnit, Scale};

    #[test]
    fn segment_draft_label_matches_commit_measurement() {
        // 72 pt at 1 pt = 1/72 in (i.e. 1 in of drawing per 72 pt) reads
        // exactly 1.000 in.
        let geom = MarkupGeometry::Segment {
            a: Pt::new(0.0, 0.0),
            b: Pt::new(72.0, 0.0),
        };
        let label = draft_measure_label(
            MeasureKind::Length,
            &geom,
            Scale::new(MeasureUnit::Inch, 1.0 / 72.0),
            3,
        )
        .expect("a spanning segment measures");
        assert_eq!(label, "1.000 in");
    }

    #[test]
    fn radius_draft_label_is_half_the_segment() {
        // 72 pt diameter -> 36 pt radius = 0.5 in at 72 pt-per-unit.
        let geom = MarkupGeometry::Segment {
            a: Pt::new(0.0, 0.0),
            b: Pt::new(72.0, 0.0),
        };
        let label = draft_measure_label(
            MeasureKind::Radius,
            &geom,
            Scale::new(MeasureUnit::Inch, 1.0 / 72.0),
            3,
        )
        .expect("radius measures from the segment");
        assert_eq!(label, "0.500 in");
    }

    #[test]
    fn perimeter_draft_includes_cursor_and_closing_edge() {
        // 30x40 right triangle: perimeter 120 pt closed, 70 pt open;
        // area 600 pt2 on a 1:1 scale comes straight from the page points.
        let pts = vec![Pt::new(0.0, 0.0), Pt::new(30.0, 0.0), Pt::new(30.0, 40.0)];
        let open = MarkupGeometry::Path {
            points: pts.clone(),
            closed: false,
        };
        let closed = MarkupGeometry::Path {
            points: pts,
            closed: true,
        };
        let scale = Scale::new(MeasureUnit::Point, 1.0);
        assert_eq!(
            draft_measure_label(MeasureKind::Perimeter, &open, scale, 3).as_deref(),
            Some("70.000 pt"),
            "open perimeter draws its segments only"
        );
        assert_eq!(
            draft_measure_label(MeasureKind::Perimeter, &closed, scale, 3).as_deref(),
            Some("120.000 pt"),
            "closed perimeter adds the closing edge"
        );
        assert_eq!(
            draft_measure_label(MeasureKind::Area, &closed, scale, 3).as_deref(),
            Some("600.000 pt\u{b2}"),
        );
        assert_eq!(
            draft_measure_label(MeasureKind::Area, &open, scale, 3),
            None,
            "an open path stores no area at commit time"
        );
    }

    #[test]
    fn angle_draft_label_is_degrees_after_vertex() {
        let geom = MarkupGeometry::Angle {
            a: Pt::new(-10.0, 0.0),
            vertex: Pt::new(0.0, 0.0),
            b: Pt::new(0.0, -10.0),
        };
        let label = draft_measure_label(
            MeasureKind::Angle,
            &geom,
            Scale::new(MeasureUnit::Point, 1.0),
            3,
        )
        .expect("angle with vertex measures");
        assert_eq!(label, "90.00\u{b0}");
        assert_eq!(
            draft_measure_label(
                MeasureKind::Angle,
                &MarkupGeometry::Segment {
                    a: Pt::new(0.0, 0.0),
                    b: Pt::new(1.0, 0.0),
                },
                Scale::new(MeasureUnit::Point, 1.0),
                3,
            ),
            None,
            "no vertex, no angle badge"
        );
    }
}

/// Shortest reference segment (page points) accepted for drag calibration
/// (v0.4 gap #4). A shorter gesture carries no meaningful ratio and is
/// cancelled instead of opening the calibration dialog.
const MIN_CALIBRATION_POINTS: f32 = 1.0;

/// Whether a measured reference segment is long enough to calibrate from.
fn calibration_segment_ok(points: f32) -> bool {
    points.is_finite() && points >= MIN_CALIBRATION_POINTS
}

/// Draw a single markup.
#[allow(clippy::too_many_arguments)]
fn draw_markup(
    painter: &Painter,
    origin: Pos2,
    pan: Vec2,
    zoom: f32,
    m: &Markup,
    show_measurements: bool,
    page: &crate::domain::Page,
    image_stamp_textures: &mut std::collections::HashMap<String, egui::TextureHandle>,
    ctx: &egui::Context,
    project: &Project,
) {
    let style = m.style;
    let stroke_c = to_color32(style.stroke);
    let fill_c = to_color32(style.fill.with_alpha(style.fill_mode.alpha(style.fill.a)));
    let stroke_w = (style.width * zoom).max(0.25);
    let stroke_eg = egui::Stroke::new(stroke_w, stroke_c);

    match &m.geometry {
        MarkupGeometry::Bounds(r) => {
            let sr = screen_rect_page_rotated(
                *r,
                origin,
                pan,
                zoom,
                page.width,
                page.height,
                page.rotation,
            );
            match m.kind {
                MarkupKind::Rectangle
                | MarkupKind::Stamp
                | MarkupKind::Note
                | MarkupKind::Callout
                | MarkupKind::Text => {
                    if fill_c.a() > 0 {
                        painter.rect_filled(sr, egui::CornerRadius::same(6), fill_c);
                    }
                    painter.rect_stroke(
                        sr,
                        egui::CornerRadius::same(6),
                        stroke_eg,
                        egui::StrokeKind::Middle,
                    );
                }
                MarkupKind::Legend => {
                    // Solid panel-coloured fill with a border (spec R3):
                    // the neutral box style the default style carries.
                    painter.rect_filled(sr, egui::CornerRadius::ZERO, fill_c);
                    painter.rect_stroke(
                        sr,
                        egui::CornerRadius::ZERO,
                        stroke_eg,
                        egui::StrokeKind::Middle,
                    );
                    draw_legend(painter, project, sr, zoom);
                }
                MarkupKind::Ellipse => {
                    let radius = Vec2::new(sr.width() * 0.5, sr.height() * 0.5);
                    if fill_c.a() > 0 {
                        painter.add(egui::Shape::ellipse_filled(sr.center(), radius, fill_c));
                    }
                    painter.add(egui::Shape::ellipse_stroke(sr.center(), radius, stroke_eg));
                }
                MarkupKind::Cloud => {
                    // A simple cloud: a few overlapping oval bumps around the bounds.
                    let cx = sr.center().x;
                    let cy = sr.center().y;
                    let rx = sr.width() * 0.30;
                    let ry = sr.height() * 0.30;
                    let bumps = [
                        (Pos2::new(cx - rx * 0.7, cy - ry * 0.3), Vec2::new(rx, ry)),
                        (Pos2::new(cx + rx * 0.7, cy - ry * 0.3), Vec2::new(rx, ry)),
                        (Pos2::new(cx, cy - ry * 0.9), Vec2::new(rx * 1.1, ry)),
                        (Pos2::new(cx, cy + ry * 0.7), Vec2::new(rx * 1.2, ry)),
                    ];
                    for (center, radius) in bumps {
                        painter.add(egui::Shape::ellipse_stroke(center, radius, stroke_eg));
                    }
                }
                _ => {
                    if fill_c.a() > 0 {
                        painter.rect_filled(sr, egui::CornerRadius::ZERO, fill_c);
                    }
                    painter.rect_stroke(
                        sr,
                        egui::CornerRadius::ZERO,
                        stroke_eg,
                        egui::StrokeKind::Middle,
                    );
                }
            }
        }
        MarkupGeometry::TextAnchor {
            at,
            text,
            line_height,
            text_width,
            ..
        } => {
            // Text-anchored markup: draw line(s) at text line positions,
            // anchored to text rather than a bounding box. `at` is the
            // top-left of the text line in page space (y-down); every value
            // is scaled into screen space before it reaches the painter.
            let sa = to_screen_rotated(
                *at,
                pan,
                zoom,
                origin,
                page.width,
                page.height,
                page.rotation,
            );
            let w = text_width.max(text.chars().count() as f32 * line_height * 0.6) * zoom;
            let h = *line_height * zoom;
            match m.kind {
                MarkupKind::Highlight => {
                    let fill = style.fill;
                    if fill.a > 0 {
                        // Draw fill highlight over text line area
                        let hl_rect = egui::Rect::from_min_size(sa, Vec2::new(w, h));
                        painter.rect_filled(hl_rect, egui::CornerRadius::ZERO, fill_c);
                    }
                    painter.rect_stroke(
                        egui::Rect::from_min_size(sa, Vec2::new(w, h)),
                        egui::CornerRadius::ZERO,
                        stroke_eg,
                        egui::StrokeKind::Inside,
                    );
                }
                MarkupKind::Strikeout => {
                    // Line through middle of text line
                    let y = sa.y + h * 0.5;
                    painter.line_segment([Pos2::new(sa.x, y), Pos2::new(sa.x + w, y)], stroke_eg);
                }
                MarkupKind::Underline => {
                    // Line at bottom of text line
                    let y = sa.y + h - stroke_w * 0.5;
                    painter.line_segment([Pos2::new(sa.x, y), Pos2::new(sa.x + w, y)], stroke_eg);
                }
                MarkupKind::Squiggly => {
                    // Zig-zag near the bottom of the text line
                    let y = sa.y + h - stroke_w * 0.5;
                    let step = (w / 16.0).clamp(3.0, 12.0);
                    let mut pts: Vec<Pos2> = Vec::new();
                    let mut x = sa.x;
                    let mut up = true;
                    while x < sa.x + w {
                        let dy = if up { -step * 0.5 } else { step * 0.5 };
                        pts.push(Pos2::new(x, y + dy));
                        x += step;
                        up = !up;
                    }
                    pts.push(Pos2::new(sa.x + w, y));
                    if pts.len() >= 2 {
                        painter.add(egui::Shape::line(pts, stroke_eg));
                    }
                }
                _ => {}
            }
        }
        MarkupGeometry::Segment { a, b } => {
            let sa = to_screen_rotated(
                *a,
                pan,
                zoom,
                origin,
                page.width,
                page.height,
                page.rotation,
            );
            let sb = to_screen_rotated(
                *b,
                pan,
                zoom,
                origin,
                page.width,
                page.height,
                page.rotation,
            );
            painter.line_segment([sa, sb], stroke_eg);
            if matches!(m.kind, MarkupKind::Arrow) {
                let dir = (sb - sa).normalized();
                let perp = Vec2::new(-dir.y, dir.x);
                let base = sb - dir * 12.0 * zoom;
                let left = base + perp * 6.0 * zoom;
                let right = base - perp * 6.0 * zoom;
                painter.line_segment([sb, left], stroke_eg);
                painter.line_segment([sb, right], stroke_eg);
            }
        }
        MarkupGeometry::Path { points, closed } => {
            let pts: Vec<Pos2> = points
                .iter()
                .map(|p| {
                    to_screen_rotated(
                        *p,
                        pan,
                        zoom,
                        origin,
                        page.width,
                        page.height,
                        page.rotation,
                    )
                })
                .collect();
            if pts.len() >= 2 {
                if *closed {
                    painter.add(egui::Shape::closed_line(pts, stroke_eg));
                } else {
                    painter.add(egui::Shape::line(pts, stroke_eg));
                }
            }
        }
        MarkupGeometry::Ink { strokes } => {
            for s in strokes {
                let pts: Vec<Pos2> = s
                    .iter()
                    .map(|p| {
                        to_screen_rotated(
                            *p,
                            pan,
                            zoom,
                            origin,
                            page.width,
                            page.height,
                            page.rotation,
                        )
                    })
                    .collect();
                if pts.len() >= 2 {
                    painter.add(egui::Shape::line(pts, stroke_eg));
                }
            }
        }
        MarkupGeometry::Text { at, wrap, text } => {
            let sa = to_screen_rotated(
                *at,
                pan,
                zoom,
                origin,
                page.width,
                page.height,
                page.rotation,
            );
            if text.is_empty() {
                // Empty text paints no glyphs; draw the bounds as a faint
                // outline so the markup stays visible where it hit-tests
                // (e.g. a Text the user placed and immediately cancelled).
                let sr = screen_rect_page_rotated(
                    m.bounds(),
                    origin,
                    pan,
                    zoom,
                    page.width,
                    page.height,
                    page.rotation,
                );
                painter.rect_stroke(
                    sr,
                    egui::CornerRadius::same(4),
                    egui::Stroke::new(1.0, DRAFT_BBOX),
                    egui::StrokeKind::Middle,
                );
            } else {
                // Wrap at `wrap` points (scaled to screen) to match the
                // in-canvas editor; the `bounds()` line count is only an
                // approximation of the wrapped height.
                let font = FontId::proportional(11.0 * zoom.max(0.8));
                let galley =
                    painter.layout(text.as_str().to_string(), font, stroke_c, *wrap * zoom);
                painter.galley(sa, galley, stroke_c);
            }
        }
        MarkupGeometry::Callout { rect, tail, text } => {
            let sr = screen_rect_page_rotated(
                *rect,
                origin,
                pan,
                zoom,
                page.width,
                page.height,
                page.rotation,
            );
            let sta = to_screen_rotated(
                *tail,
                pan,
                zoom,
                origin,
                page.width,
                page.height,
                page.rotation,
            );
            painter.line_segment([sta, sr.center()], stroke_eg);
            if fill_c.a() > 0 {
                painter.rect_filled(sr, egui::CornerRadius::same(8), fill_c);
            }
            painter.rect_stroke(
                sr,
                egui::CornerRadius::same(8),
                stroke_eg,
                egui::StrokeKind::Middle,
            );
            painter.text(
                sr.min,
                Align2::LEFT_TOP,
                text,
                FontId::proportional(10.0 * zoom.max(0.7)),
                stroke_c,
            );
        }
        MarkupGeometry::Angle { a, vertex, b } => {
            let sa = to_screen_rotated(
                *a,
                pan,
                zoom,
                origin,
                page.width,
                page.height,
                page.rotation,
            );
            let sv = to_screen_rotated(
                *vertex,
                pan,
                zoom,
                origin,
                page.width,
                page.height,
                page.rotation,
            );
            let sb = to_screen_rotated(
                *b,
                pan,
                zoom,
                origin,
                page.width,
                page.height,
                page.rotation,
            );
            painter.line_segment([sv, sa], stroke_eg);
            painter.line_segment([sv, sb], stroke_eg);
            // The angle value is the markup's measurement label, so it obeys
            // the same "show measurements" preference as the overlay badges.
            if show_measurements {
                let ang = format!("{:.0}°", angle_degrees(*a, *vertex, *b));
                painter.text(
                    sv + Vec2::new(4.0, 4.0),
                    Align2::LEFT_TOP,
                    ang,
                    FontId::proportional(9.0 * zoom.max(0.7)),
                    stroke_c,
                );
            }
        }
        MarkupGeometry::Count { at, number } => {
            let sa = to_screen_rotated(
                *at,
                pan,
                zoom,
                origin,
                page.width,
                page.height,
                page.rotation,
            );
            painter.circle_filled(sa, 10.0 * zoom.max(0.7), Color32::from_rgb(30, 30, 36));
            // The dot stays visible; its number is the count measurement, so
            // it is hidden with the other measurement labels.
            if show_measurements {
                painter.text(
                    sa,
                    Align2::CENTER_CENTER,
                    number.to_string(),
                    FontId::proportional(10.0 * zoom.max(0.7)),
                    Color32::WHITE,
                );
            }
        }
    }

    // Stamp content (spec F-111; custom text v0.8.3 R8): centred,
    // colour-matched, shrink-to-fit.
    if m.kind == MarkupKind::Stamp {
        let content = m.stamp_content();
        if let Some(preset) = m.stamp {
            let sr = screen_rect_page_rotated(
                m.bounds(),
                origin,
                pan,
                zoom,
                page.width,
                page.height,
                page.rotation,
            );
            if sr.width() >= 12.0 && sr.height() >= 12.0 {
                // A custom-text stamp draws its stored text (spec R8) with the
                // %DATE% token expanded to the markup's creation date at paint
                // time (v0.8.4 spec R7; the stored text stays literal);
                // otherwise the preset's word or glyph.
                let custom_text = match &content {
                    Some(StampContent::Custom { text }) => Some(
                        crate::domain::markup_stamp::expand_stamp_date(text, m.created),
                    ),
                    _ => None,
                };
                let (drawn, color) = match &custom_text {
                    Some(text) => (
                        text.as_str(),
                        to_color32(crate::domain::markup_stamp::CUSTOM_STAMP_COLOR),
                    ),
                    None => (preset.glyph(), to_color32(preset.color())),
                };
                match preset {
                    StampPreset::Check if content.is_none() => {
                        // Drawn as strokes: the check glyph is not covered by the
                        // bundled fonts and would render as tofu on a bare system.
                        let c = sr.center();
                        let s = sr.width().min(sr.height()) * 0.5;
                        let stroke_w = stroke_w.max(1.5);
                        let stroke = egui::Stroke::new(stroke_w, color);
                        let pts = vec![
                            Pos2::new(c.x - s * 0.45, c.y + s * 0.05),
                            Pos2::new(c.x - s * 0.1, c.y + s * 0.35),
                            Pos2::new(c.x + s * 0.45, c.y - s * 0.35),
                        ];
                        painter.add(egui::Shape::line(pts, stroke));
                    }
                    StampPreset::Cross if content.is_none() => {
                        // Drawn as strokes: the cross glyph is not covered by the
                        // bundled fonts and would render as tofu on a bare system.
                        let c = sr.center();
                        let s = sr.width().min(sr.height()) * 0.5;
                        let stroke_w = stroke_w.max(1.5);
                        let stroke = egui::Stroke::new(stroke_w, color);
                        let a = Pos2::new(c.x - s * 0.35, c.y - s * 0.35);
                        let b = Pos2::new(c.x + s * 0.35, c.y + s * 0.35);
                        let c2 = Pos2::new(c.x - s * 0.35, c.y + s * 0.35);
                        let d = Pos2::new(c.x + s * 0.35, c.y - s * 0.35);
                        painter.add(egui::Shape::line(vec![a, b], stroke));
                        painter.add(egui::Shape::line(vec![c2, d], stroke));
                    }
                    StampPreset::Image => {
                        // Image stamp (v0.8.6 P1): load texture from cache or file.
                        if let Some(StampContent::Image { path }) = &content {
                            let tex = image_stamp_textures
                                .entry(path.clone())
                                .or_insert_with(|| load_image_texture(ctx, path));
                            painter.image(
                                tex.id(),
                                sr,
                                egui::Rect::from_min_max(
                                    egui::Pos2::new(0.0, 0.0),
                                    egui::Pos2::new(1.0, 1.0),
                                ),
                                egui::Color32::WHITE,
                            );
                        }
                    }
                    _ => {
                        let glyph = drawn;
                        let mut font_size = (sr.height() * 0.4).clamp(8.0, 64.0);
                        for _ in 0..8 {
                            let fid = FontId::proportional(font_size);
                            let g = painter.layout_no_wrap(glyph.to_string(), fid, color);
                            if g.size().x <= sr.width() * 0.9 || font_size <= 6.0 {
                                break;
                            }
                            font_size *= 0.85;
                        }
                        let fid = FontId::proportional(font_size);
                        let galley = painter.layout_no_wrap(glyph.to_string(), fid, color);
                        let pos = sr.center() - galley.size() * 0.5;
                        painter.galley(pos, galley, color);
                    }
                }
            }
        }
    }

    if m.status != ReviewStatus::Open {
        let b = screen_rect_page_rotated(
            m.bounds(),
            origin,
            pan,
            zoom,
            page.width,
            page.height,
            page.rotation,
        );
        let dot = Pos2::new(b.right() + 4.0, b.top() - 4.0);
        painter.circle_filled(dot, 5.0 * zoom.max(0.7), to_color32(m.status.color()));
    }
}

/// Commit a pending in-canvas text edit (if any) using focus-loss semantics.
/// Returns `true` when the text actually changed and was written back.
pub(crate) fn commit_text_edit(ui_state: &mut super::app::UiState, project: &mut Project) -> bool {
    let Some(edit) = ui_state.text_edit.clone() else {
        return false;
    };
    let id = edit.id;
    let new_text = edit.text.clone();
    let original = edit.original.clone();
    let editable = project
        .active()
        .and_then(|d| d.find_markup(id).map(|m| d.is_markup_editable(m)))
        .unwrap_or(false);
    let changed = new_text != original;
    if changed && editable {
        if let Some(doc) = project.active_mut() {
            if let Some(m) = doc.find_markup_mut(id) {
                match &mut m.geometry {
                    MarkupGeometry::Text { text, .. } => *text = new_text.clone(),
                    MarkupGeometry::Callout { text, .. } => *text = new_text.clone(),
                    _ => {}
                }
                m.touch();
            }
            doc.touch();
        }
        ui_state.set_status(super::app::StatusKind::Success, "Text updated");
    }
    // A fresh Text/Callout that never received any text is removed on cancel/
    // commit so no empty markup is left behind.
    let fresh_empty = original.is_empty() && !changed;
    if fresh_empty {
        if let Some(doc) = project.active_mut() {
            doc.remove_markup(id);
            doc.touch();
        }
        ui_state.set_status(super::app::StatusKind::Info, "Text edit cancelled");
    }
    ui_state.text_edit = None;
    if fresh_empty {
        true
    } else {
        changed && editable
    }
}

/// Draw and interact with the page canvas. Returns `true` when the caller
/// should snapshot the project into undo history.
// Rendering context, not business logic: the canvas needs live handles to
// several UI-side caches at once; a bundled context struct is a later
// refactor if more handles accumulate.
#[allow(clippy::too_many_arguments)]
pub(crate) fn draw_canvas(
    ui: &mut Ui,
    project: &mut Project,
    ui_state: &mut super::app::UiState,
    draw_state: &mut super::app::DrawState,
    last_page_pos: &mut Option<Pt>,
    page_textures: &mut std::collections::HashMap<String, egui::TextureHandle>,
    image_stamp_textures: &mut std::collections::HashMap<String, egui::TextureHandle>,
    failed_page_textures: &mut std::collections::HashSet<String>,
    bg_error: &mut Option<String>,
    worker: Option<&crate::data::render_worker::RenderWorker>,
    canvas_bg_pending: &mut std::collections::HashSet<String>,
    is_export: bool,
    show_minimap: bool,
) -> bool {
    let mut mutated = false;

    // Switching tools abandons whatever draft was in progress: a multi-point
    // path/angle must not survive (and later commit) under a different tool.
    // Discarded without a snapshot, since nothing was committed. A tool
    // switch also re-arms the unscaled-page measure prompt (v0.8.4 P1): an
    // acknowledgement belongs to one measuring session with one tool.
    if ui_state.active_tool != ui_state.last_tool {
        *draw_state = super::app::DrawState::Idle;
        ui_state.last_tool = ui_state.active_tool;
        ui_state.measure_prompt_ack = false;
    }

    // The area around the page follows the application theme; the page itself
    // always stays paper-white so exported images match what is measured.
    let (response, painter) = ui.allocate_painter(ui.available_size(), Sense::click_and_drag());
    response.widget_info(|| {
        egui::WidgetInfo::labeled(
            egui::Role::Image,
            true,
            "Canvas — page preview and markup drawing area",
        )
    });
    if !is_export {
        // Issue #470: the live origin is owned by app_canvas and tracks the
        // canvas rect. The export harness (data/render.rs) pins its own
        // origin and is exempt.
        debug_assert!(
            (ui_state.page_origin
                - (response.rect.min + egui::Vec2::splat(crate::ui::canvas_geom::CANVAS_MARGIN)))
            .length()
                <= 0.5,
            "page_origin {:?} must equal response.rect.min + CANVAS_MARGIN (rect {:?})",
            ui_state.page_origin,
            response.rect
        );
        let backdrop = ui.visuals().extreme_bg_color;
        painter.rect_filled(response.rect, egui::CornerRadius::ZERO, backdrop);
    }

    // Clamp the displayed page defensively; never panic on an out-of-range index.
    if let Some(doc) = project.active() {
        let count = doc.page_count();
        if count == 0 {
            return false;
        }
        if ui_state.current_page >= count {
            ui_state.current_page = count - 1;
        }
    } else {
        return false;
    }
    let page = match project
        .active()
        .and_then(|d| d.pages.get(ui_state.current_page).copied())
    {
        Some(p) => p,
        None => return false,
    };
    let origin = ui_state.page_origin;
    let pan = ui_state.pan;
    let zoom = ui_state.zoom;

    let page_rect = screen_rect_page_rotated(
        page.bounds(),
        origin,
        pan,
        zoom,
        page.width,
        page.height,
        page.rotation,
    );
    let source_pdf = project.source_pdf.clone();
    // True when a real PDF backs this project (UI audit P0-2): an empty
    // string behaves like no source at all.
    let has_pdf = source_pdf.as_ref().is_some_and(|p| !p.is_empty());
    // Paint the PDF page as a background texture when available; otherwise
    // keep the existing flat white fill. On the live path (worker present,
    // not exporting) the raster runs on the shared RenderWorker and this
    // function only requests it, painting an honest "Rendering page…"
    // placeholder while it is in flight. The off-screen export harness
    // (worker == None) keeps the legacy synchronous raster so print/export
    // stays self-contained.
    let mut painted_texture = false;
    let mut show_pending_hint = false;
    if let Some(pdf_path) = source_pdf {
        // Track the page's on-screen device width so text stays sharp at high
        // zoom. Oversample slightly and quantise to coarse 256-px steps so
        // tiny zoom changes do not trigger re-rasterisation, while keeping the
        // number of cached widths small.
        let max_width = crate::data::pdf::MAX_RENDER_WIDTH_PX;
        // Floor at 2x the page box so a zoomed-out view is never softer than
        // the old fixed baseline; cap at `max_width` so a huge-format page
        // cannot make `clamp` panic on an inverted range.
        let min_width = ((page.width * 2.0).round() as u32).max(64).min(max_width);
        let desired = (page_rect.width() * 1.25).round() as u32;
        let clamped = desired.clamp(min_width, max_width);
        let target_width = (clamped.div_ceil(256) * 256).min(max_width);
        // Identity of one render attempt. A failed attempt is poisoned for the
        // project session so it is never retried: without this, a broken page
        // would re-rasterise (and re-report its error) on every repaint frame.
        let page_no = page.index;
        let attempt_key = format!("{pdf_path}:{page_no}:{target_width}");
        let render_key = crate::domain::thumb_render::RenderKey {
            pdf_id: pdf_path.clone(),
            page: page_no,
            width_px: target_width,
        };
        if failed_page_textures.contains(&attempt_key) {
            // Already poisoned; nothing to paint here (white fill below).
        } else if let Some(tex) = page_textures.get(&attempt_key) {
            let turns = crate::ui::canvas_geom::quarter_turns(page.rotation);
            if turns == 0 {
                painter.image(
                    tex.id(),
                    page_rect,
                    egui::Rect::from_min_max(egui::Pos2::new(0.0, 0.0), egui::Pos2::new(1.0, 1.0)),
                    egui::Color32::WHITE,
                );
            } else {
                // Rotate the raster inside the (already swapped) page rect by
                // `turns` clockwise using per-corner UV assignment.
                let uvs = match turns {
                    1 => [
                        egui::Pos2::new(0.0, 1.0),
                        egui::Pos2::new(0.0, 0.0),
                        egui::Pos2::new(1.0, 0.0),
                        egui::Pos2::new(1.0, 1.0),
                    ],
                    2 => [
                        egui::Pos2::new(1.0, 1.0),
                        egui::Pos2::new(0.0, 1.0),
                        egui::Pos2::new(0.0, 0.0),
                        egui::Pos2::new(1.0, 0.0),
                    ],
                    3 => [
                        egui::Pos2::new(1.0, 0.0),
                        egui::Pos2::new(1.0, 1.0),
                        egui::Pos2::new(0.0, 1.0),
                        egui::Pos2::new(0.0, 0.0),
                    ],
                    _ => [
                        egui::Pos2::new(0.0, 0.0),
                        egui::Pos2::new(1.0, 0.0),
                        egui::Pos2::new(1.0, 1.0),
                        egui::Pos2::new(0.0, 1.0),
                    ],
                };
                let mut mesh = egui::Mesh::with_texture(tex.id());
                let corners = [
                    page_rect.left_top(),
                    page_rect.right_top(),
                    page_rect.right_bottom(),
                    page_rect.left_bottom(),
                ];
                for (i, c) in corners.iter().enumerate() {
                    mesh.vertices.push(egui::epaint::Vertex {
                        pos: *c,
                        uv: uvs[i],
                        color: egui::Color32::WHITE,
                    });
                }
                mesh.indices.extend_from_slice(&[0, 1, 2, 0, 2, 3]);
                painter.add(egui::Shape::mesh(mesh));
            }
            painted_texture = true;
        } else if let Some(w) = worker {
            if !is_export {
                if !canvas_bg_pending.contains(&attempt_key) {
                    canvas_bg_pending.insert(attempt_key.clone());
                    w.submit(crate::domain::thumb_render::RenderJob {
                        key: render_key,
                        priority: 0,
                    });
                }
                show_pending_hint = true;
            }
        } else {
            // Synchronous fallback (export harness / no worker).
            match crate::data::pdf::render_page_to_cache(&pdf_path, page.index, target_width) {
                Ok(cache_path) => {
                    let tex_key = attempt_key.clone();
                    if !page_textures.contains_key(&tex_key) {
                        match std::fs::read(&cache_path) {
                            Ok(bytes) => match image::load_from_memory(&bytes) {
                                Ok(img) => {
                                    let rgba = img.to_rgba8();
                                    let (w, h) = rgba.dimensions();
                                    let color_image = egui::ColorImage::from_rgba_unmultiplied(
                                        [w as usize, h as usize],
                                        rgba.as_raw(),
                                    );
                                    let tex = ui.ctx().load_texture(
                                        tex_key.clone(),
                                        color_image,
                                        egui::TextureOptions::LINEAR,
                                    );
                                    page_textures.insert(tex_key.clone(), tex);
                                }
                                Err(e) => {
                                    failed_page_textures.insert(attempt_key.clone());
                                    let msg = format!("PDF background unavailable: {e}");
                                    if bg_error.as_ref() != Some(&msg) {
                                        ui_state
                                            .set_status(super::app::StatusKind::Error, msg.clone());
                                        *bg_error = Some(msg);
                                    }
                                }
                            },
                            Err(e) => {
                                failed_page_textures.insert(attempt_key.clone());
                                let msg = format!("PDF background unavailable: {e}");
                                if bg_error.as_ref() != Some(&msg) {
                                    ui_state.set_status(super::app::StatusKind::Error, msg.clone());
                                    *bg_error = Some(msg);
                                }
                            }
                        }
                    }
                    if let Some(tex) = page_textures.get(&tex_key) {
                        let turns = crate::ui::canvas_geom::quarter_turns(page.rotation);
                        if turns == 0 {
                            painter.image(
                                tex.id(),
                                page_rect,
                                egui::Rect::from_min_max(
                                    egui::Pos2::new(0.0, 0.0),
                                    egui::Pos2::new(1.0, 1.0),
                                ),
                                egui::Color32::WHITE,
                            );
                        } else {
                            let uvs = match turns {
                                1 => [
                                    egui::Pos2::new(0.0, 1.0),
                                    egui::Pos2::new(0.0, 0.0),
                                    egui::Pos2::new(1.0, 0.0),
                                    egui::Pos2::new(1.0, 1.0),
                                ],
                                2 => [
                                    egui::Pos2::new(1.0, 1.0),
                                    egui::Pos2::new(0.0, 1.0),
                                    egui::Pos2::new(0.0, 0.0),
                                    egui::Pos2::new(1.0, 0.0),
                                ],
                                3 => [
                                    egui::Pos2::new(1.0, 0.0),
                                    egui::Pos2::new(1.0, 1.0),
                                    egui::Pos2::new(0.0, 1.0),
                                    egui::Pos2::new(0.0, 0.0),
                                ],
                                _ => [
                                    egui::Pos2::new(0.0, 0.0),
                                    egui::Pos2::new(1.0, 0.0),
                                    egui::Pos2::new(1.0, 1.0),
                                    egui::Pos2::new(0.0, 1.0),
                                ],
                            };
                            let mut mesh = egui::Mesh::with_texture(tex.id());
                            let corners = [
                                page_rect.left_top(),
                                page_rect.right_top(),
                                page_rect.right_bottom(),
                                page_rect.left_bottom(),
                            ];
                            for (i, c) in corners.iter().enumerate() {
                                mesh.vertices.push(egui::epaint::Vertex {
                                    pos: *c,
                                    uv: uvs[i],
                                    color: egui::Color32::WHITE,
                                });
                            }
                            mesh.indices.extend_from_slice(&[0, 1, 2, 0, 2, 3]);
                            painter.add(egui::Shape::mesh(mesh));
                        }
                        painted_texture = true;
                    }
                }
                Err(e) => {
                    failed_page_textures.insert(attempt_key.clone());
                    let msg = format!("PDF background unavailable: {e}");
                    if bg_error.as_ref() != Some(&msg) {
                        ui_state.set_status(super::app::StatusKind::Error, msg.clone());
                        *bg_error = Some(msg);
                    }
                }
            }
        }
    }
    if !painted_texture {
        painter.rect_filled(page_rect, egui::CornerRadius::same(12), PAGE_BG);
    }
    if show_pending_hint {
        let muted = ui.visuals().weak_text_color();
        painter.text(
            page_rect.center(),
            Align2::CENTER_CENTER,
            "Rendering page…",
            FontId::proportional(TEXT_SIZE_BODY_SMALL),
            muted,
        );
    }
    if !is_export {
        painter.rect_stroke(
            page_rect,
            egui::CornerRadius::same(12),
            egui::Stroke::new(1.0, PAGE_BORDER),
            egui::StrokeKind::Middle,
        );
    }

    // Canvas grid (F-405) and rulers (F-406). Both are guides: they are painted
    // before the markups so they always sit under the content.
    if !is_export && page.rotation.rem_euclid(360) == 0 {
        // TODO(rotation): grid/rulers are computed in unrotated page space and
        // are only correct for 0° pages; hide them for rotated pages rather
        // than render them wrongly.
        draw_grid(
            &painter,
            page.bounds(),
            ui_state.grid,
            ui_state.pan,
            ui_state.zoom,
            origin,
        );
        draw_rulers(
            &painter,
            ui,
            page_rect,
            page.bounds(),
            ui_state.pan,
            ui_state.zoom,
            origin,
            &page.scale,
        );
    }

    // First-run empty state (UI audit P0-2; welcome panel redesign in
    // v0.8.11 P2 spec R3/R4): a project with no imported PDF and nothing
    // drawn yet shows the centred welcome panel instead of a blank page.
    // Deterministic content (no timestamps, no version strings) so snapshot
    // tests stay stable. Theme colours only: window fill surface, normal
    // text colour, so the a11y contrast gate passes in both themes.
    // Structure (accesskit group named "Rubric welcome"; reading order
    // title, description, pointers, then the labelled Open button) is
    // exposed to screen readers via real egui widgets laid over the painted
    // card, not painter-only shapes.
    if !is_export && !has_pdf && project.active().is_some_and(|d| d.markups.is_empty()) {
        let card_size = egui::vec2(380.0, 220.0);
        let card = egui::Rect::from_center_size(response.rect.center(), card_size);
        // Painted surface (theme colours only) so the card is exactly centred
        // regardless of content flow; the widgets on top carry the a11y tree
        // and the action.
        painter.rect_filled(card, egui::CornerRadius::same(8), ui.visuals().window_fill);
        painter.rect_stroke(
            card,
            egui::CornerRadius::same(8),
            egui::Stroke::new(1.0, ui.visuals().widgets.noninteractive.bg_stroke.color),
            egui::StrokeKind::Middle,
        );
        let inner = card.shrink2(egui::vec2(16.0, 12.0));
        let mut welcome = ui.new_child(
            egui::UiBuilder::new()
                .id_salt("rubric_welcome")
                .max_rect(inner)
                .accessibility_role(egui::accesskit::Role::Group)
                .accessibility_label("Rubric welcome"),
        );
        welcome.vertical_centered_justified(|ui| {
            ui.add_space(10.0);
            ui.heading("Rubric");
            ui.add_space(2.0);
            ui.label("A measurement and markup tool for PDF plans.");
            ui.add_space(6.0);
            ui.label("Open a PDF: File menu, Ctrl+I, or the button below.");
            ui.label("Markups save to a sidecar file next to the PDF.");
            ui.label("Tools live in the toolbar and the Tool Chest panel.");
            ui.add_space(8.0);
            if ui
                .button("Open PDF...")
                .on_hover_text("Opens the PDF import dialog (Ctrl+I)")
                .clicked()
            {
                ui_state.request_import = true;
            }
        });
    }

    // Render markups in paint order (layer-major, then vector order). Computed
    // once per frame and reused for the measurement labels below.
    let paint_order: Vec<&crate::domain::Markup> = project
        .active()
        .map(|doc| doc.markups_in_paint_order(page.index).into_iter().collect())
        .unwrap_or_default();
    for m in &paint_order {
        draw_markup(
            &painter,
            origin,
            pan,
            zoom,
            m,
            project.settings.show_measurements,
            &page,
            image_stamp_textures,
            ui.ctx(),
            project,
        );
        // v0.8.10 P3 (spec R7): expose the placed Legend's combined text
        // label to screen readers. The legend rows are painter-only shapes,
        // so this registers a hover-sense AccessKit node over the markup
        // bounds carrying the same live counts the paint shows. `paint_order`
        // already holds only the markups that paint on this page (hidden
        // layers excluded), and export frames have no accessibility tree, so
        // the node is skipped there.
        if m.kind == crate::domain::MarkupKind::Legend && !is_export {
            if let crate::domain::markup_geometry::MarkupGeometry::Bounds(r) = m.geometry {
                // Clone the counts out so the a11y closure captures owned
                // data only (no borrow of `project` inside the loop body).
                let counts = crate::domain::legend_counts(project);
                let sr = screen_rect_page_rotated(
                    r,
                    origin,
                    pan,
                    zoom,
                    page.width,
                    page.height,
                    page.rotation,
                );
                let id = egui::Id::unique(("legend_a11y", m.id));
                let resp = ui.interact(sr, id, egui::Sense::hover());
                resp.widget_info(|| {
                    egui::WidgetInfo::labeled(
                        egui::Role::Image,
                        true,
                        legend_accessible_name_from_counts(&counts),
                    )
                });
            }
        }
    }

    // v0.8.12 P3: paint the active find-highlight washes on the visible page.
    // Theme colour only (the selection fill, which high-contrast mode already
    // overrides), drawn after the markups so the match stays visible. Skipped
    // on export frames: an exported page image must match what is measured.
    if ui_state.find.visible && !is_export {
        let base = ui.visuals().selection.bg_fill;
        for (idx, hit) in ui_state.find.hits.iter().enumerate() {
            if hit.page != page.index {
                continue;
            }
            let Some(r) = ui_state.find.hit_rects.get(idx).and_then(|opt| *opt) else {
                continue;
            };
            let sr = screen_rect_page_rotated(
                r,
                origin,
                pan,
                zoom,
                page.width,
                page.height,
                page.rotation,
            );
            // Active match gets a stronger wash than the rest so "3 of 42"
            // points at one rect. Same hue either way: theme colour only.
            // Blend toward transparent to drop alpha while keeping the hue.
            let t = if idx == ui_state.find.current {
                0.37
            } else {
                0.69
            };
            let wash = base.lerp_to_gamma(egui::Color32::TRANSPARENT, t);
            painter.rect_filled(sr, egui::CornerRadius::ZERO, wash);
        }
    }

    // Bates numbering overlay (spec F-804/F-805): a ghosted preview on the live
    // canvas, solid in the exported page image / print (both reuse this path
    // with `is_export = true`).
    draw_bates_overlay(
        &painter,
        origin,
        pan,
        zoom,
        &page,
        &project.settings.bates,
        is_export,
    );

    // Render selection. Handles are not drawn for a selected markup whose
    // layer has since been hidden: it cannot be picked or moved any more, and
    // the selection itself is kept. A stale primary (removed by an undo or a
    // batch op) silently falls back to the plain ring (v0.8.8 P1).
    if let Some(doc) = project.active() {
        let selected_ids: Vec<Uuid> = ui_state.selected.iter().copied().collect();
        let primary_live = ui_state
            .primary
            .is_some_and(|id| selected_ids.contains(&id) && doc.find_markup(id).is_some());
        for id in selected_ids {
            if let Some(m) = doc.find_markup(id) {
                if doc.is_markup_visible(m) {
                    if primary_live && ui_state.primary == Some(id) {
                        draw_selection(
                            &painter,
                            origin,
                            pan,
                            zoom,
                            m,
                            page.width,
                            page.height,
                            page.rotation,
                        );
                    } else {
                        draw_selection_ring(
                            &painter,
                            origin,
                            pan,
                            zoom,
                            m,
                            page.width,
                            page.height,
                            page.rotation,
                        );
                    }
                }
            }
        }
    }

    // Measurement labels on canvas.
    if project.settings.show_measurements {
        let unit = page.scale.unit;
        for m in &paint_order {
            // Angle and count already draw their value from geometry (the
            // degree text and the numbered dot), so an overlay label would
            // stack a second copy on the same anchor. Skip it for those.
            if matches!(m.kind, MarkupKind::MeasureAngle | MarkupKind::MeasureCount) {
                continue;
            }
            if let Some(meas) = m.measurement {
                let label = meas.label_with(unit, project.settings.precision);
                let anchor = to_screen_rotated(
                    measure_anchor(m),
                    pan,
                    zoom,
                    origin,
                    page.width,
                    page.height,
                    page.rotation,
                );
                draw_measure_badge(&painter, anchor, label);
            }
        }
        // Running total for the page's count markers, drawn once near the
        // page corner; each marker still draws its own number.
        if let Some(doc) = project.active() {
            let total = count_markers_on_page(&doc.markups, page.index);
            if total > 0 {
                let anchor = page_rect.min + Vec2::new(8.0, 8.0);
                draw_measure_badge(&painter, anchor, count_total_label(total));
            }
        }
    }
    // Release the borrow of `project` held by `paint_order` before we mutate it.
    drop(paint_order);
    let mut commit_edit = false;
    let mut text_edit_committed_this_frame = false;
    if ui_state.text_edit.is_some() {
        let edit_id = ui_state.text_edit.as_ref().unwrap().id;
        let sr = project
            .active()
            .and_then(|doc| doc.find_markup(edit_id))
            .map(|m| match &m.geometry {
                MarkupGeometry::Text { at, wrap, text } => {
                    let lines = (text.lines().count().max(1)) as f32;
                    // Same metrics the domain uses for bounds/hit testing, so
                    // the editor overlay covers exactly what is drawn.
                    let line_h = text_line_height(m.style.font_size);
                    screen_rect_page_rotated(
                        DRect::new(at.x, at.y, wrap.max(1.0), lines * line_h),
                        origin,
                        pan,
                        zoom,
                        page.width,
                        page.height,
                        page.rotation,
                    )
                }
                MarkupGeometry::Callout { rect, .. } => screen_rect_page_rotated(
                    *rect,
                    origin,
                    pan,
                    zoom,
                    page.width,
                    page.height,
                    page.rotation,
                ),
                _ => screen_rect_page_rotated(
                    m.bounds(),
                    origin,
                    pan,
                    zoom,
                    page.width,
                    page.height,
                    page.rotation,
                ),
            });
        if let Some(sr) = sr {
            let edit = ui_state.text_edit.as_mut().unwrap();
            let resp = ui.put(
                sr,
                egui::TextEdit::multiline(&mut edit.text)
                    .id(egui::Id::unique(("rubric_text_edit", edit.id))),
            );
            if !edit.focus_requested {
                resp.request_focus();
                edit.focus_requested = true;
            }
            if resp.lost_focus() {
                commit_edit = true;
            }
        } else {
            // Backstop: the markup being edited is gone from the active
            // document (undo past its creation, menu delete, file switch).
            // Drop the edit without a snapshot or commit; otherwise every
            // interaction arm stays gated on a dead overlay.
            ui_state.text_edit = None;
        }
    }
    if commit_edit {
        // The app shell preserves a status the canvas set this frame when it
        // pushes the text-commit snapshot.
        if commit_text_edit(ui_state, project) {
            mutated = true;
        }
        text_edit_committed_this_frame = true;
    }

    // Floating comment popover for a selected note pin (spec F-103). Rendered
    // above all markups; clicking empty canvas space closes it.
    if let Some(note_id) = ui_state.note_popover {
        let note_screen = project.active().and_then(|doc| {
            doc.find_markup(note_id).map(|m| {
                screen_rect_page_rotated(
                    m.bounds(),
                    origin,
                    pan,
                    zoom,
                    page.width,
                    page.height,
                    page.rotation,
                )
            })
        });
        if let Some(sr) = note_screen {
            let zoom = ui_state.zoom.max(0.1);
            let popover = egui::Rect::from_min_max(
                Pos2::new(sr.max.x + 8.0 / zoom, sr.min.y),
                Pos2::new(
                    sr.max.x + 8.0 / zoom + 220.0 / zoom,
                    sr.min.y + 160.0 / zoom,
                ),
            );
            // Box painted directly (egui 0.36's Frame has no `none` ctor);
            // the interact response covers the whole popover area for the
            // "click outside" check.
            painter.rect_filled(
                popover,
                egui::CornerRadius::default(),
                ui.visuals().extreme_bg_color,
            );
            painter.rect_stroke(
                popover,
                egui::CornerRadius::default(),
                egui::Stroke::new(1.0, ui.visuals().widgets.noninteractive.bg_stroke.color),
                egui::StrokeKind::Middle,
            );
            let popover_resp = ui.interact(
                popover,
                egui::Id::unique("note_popover"),
                egui::Sense::click(),
            );
            let inner = popover.shrink(8.0);
            let mut cy = inner.min.y;
            let mut next_row = move |h: f32| {
                let r = egui::Rect::from_min_size(
                    Pos2::new(inner.min.x, cy),
                    egui::vec2(inner.width(), h),
                );
                cy += h + 4.0;
                r
            };
            ui.put(
                next_row(20.0),
                egui::Label::new(egui::RichText::new("Note").heading()),
            );
            ui.put(next_row(1.0), egui::Separator::default());
            if let Some(doc) = project.active() {
                if let Some(m) = doc.find_markup(note_id) {
                    for c in &m.comments {
                        let label = format!("{} · {}", c.author, c.created.format("%H:%M:%S"));
                        ui.put(next_row(16.0), egui::Label::new(label));
                        ui.put(
                            next_row(14.0),
                            egui::Label::new(egui::RichText::new(&c.text).small()),
                        );
                        ui.put(next_row(1.0), egui::Separator::default());
                    }
                }
            }
            let note_editable = project
                .active()
                .and_then(|d| d.find_markup(note_id).map(|m| d.is_markup_editable(m)))
                .unwrap_or(false);
            let (_draft_r, add_resp) = ui
                .add_enabled_ui(note_editable, |ui| {
                    let dr = ui.put(
                        next_row(60.0),
                        egui::TextEdit::multiline(&mut ui_state.note_draft),
                    );
                    let ar = ui.put(next_row(20.0), egui::Button::new("Add comment"));
                    (dr, ar)
                })
                .inner;
            let close_resp = ui.put(next_row(20.0), egui::Button::new("Close"));
            if !note_editable {
                ui.put(next_row(16.0), egui::Label::new("Selection is locked"));
            }
            if add_resp.clicked() && note_editable && !ui_state.note_draft.trim().is_empty() {
                let author = project.settings.author.clone();
                if let Some(doc) = project.active_mut() {
                    if let Some(m) = doc.find_markup_mut(note_id) {
                        if m.add_comment(author.clone(), ui_state.note_draft.clone())
                            .is_some()
                        {
                            ui_state.note_draft.clear();
                            ui_state.set_status(super::app::StatusKind::Success, "Comment added");
                            m.touch();
                            doc.touch();
                        }
                    }
                }
                mutated = true;
            }
            if close_resp.clicked() {
                ui_state.note_popover = None;
            }
            // Close when clicking elsewhere on the canvas, but not when the
            // click that opened this popover is still over the note itself.
            let click_on_note = response.hover_pos().is_some_and(|hp| sr.contains(hp));
            if response.clicked() && !popover_resp.hovered() && !click_on_note {
                ui_state.note_popover = None;
            }
            if ui.ctx().input(|i| i.key_pressed(egui::Key::Escape)) {
                ui_state.note_popover = None;
            }
        } else {
            // The note no longer exists; close the popover.
            ui_state.note_popover = None;
        }
    }

    // Pointer position in page space. `raw_pos` is exact and drives
    // hit-testing — a click must still pick a markup that is not grid-aligned.
    // `page_pos` additionally honours snap-to-grid (F-405) and drives creation,
    // so new markups land on grid intersections.
    let raw_pos = response
        .hover_pos()
        .map(|h| to_page_rotated(h, pan, zoom, origin, page.width, page.height, page.rotation));
    // Read the keyboard modifiers once: Shift constrains drags, Ctrl bypasses
    // grid snap so the user can draw freely between grid points.
    let modifiers = ui.ctx().input(|i| i.modifiers);
    let shift_held = modifiers.shift;
    let ctrl_held = modifiers.ctrl;
    // `page_pos` drives creation positions; honour snap-to-grid (F-405) unless
    // Ctrl is held, in which case the pointer lands exactly where it is.
    let page_pos = raw_pos.map(|p| if ctrl_held { p } else { ui_state.grid.snap(p) });
    // The status-bar readout reports the *true* pointer (audit M9), matching
    // what hit-testing uses; snapping only affects where new markups land.
    *last_page_pos = raw_pos;

    // Pan state.
    let space_held = ui.ctx().input(|i| i.key_down(egui::Key::Space));
    if space_held {
        ui.ctx().set_cursor_icon(egui::CursorIcon::Grab);
    }

    // Wheel navigation (UI audit P1-5): plain scroll pans the page — the
    // dominant trackpad gesture in document viewers — while Ctrl/⌘+scroll
    // zooms centred on the cursor. Previously every scroll zoomed, making
    // two-finger trackpad panning unusable.
    if response.hovered() {
        let scroll = ui.ctx().input(|i| i.smooth_scroll_delta);
        if scroll != Vec2::ZERO {
            let zoom_modifier = ui.ctx().input(|i| i.modifiers.command || i.modifiers.ctrl);
            if zoom_modifier && scroll.y.abs() > f32::EPSILON {
                if let Some(hover) = response.hover_pos() {
                    let page_before = to_page_rotated(
                        hover,
                        pan,
                        zoom,
                        origin,
                        page.width,
                        page.height,
                        page.rotation,
                    );
                    let factor = (scroll.y * 0.001).exp();
                    let new_zoom = crate::domain::view::clamp_zoom(zoom * factor);
                    let new_pan = hover
                        - origin
                        - Vec2::new(page_before.x * new_zoom, page_before.y * new_zoom);
                    ui_state.zoom = new_zoom;
                    ui_state.pan = new_pan;
                }
            } else {
                ui_state.pan += scroll;
            }
        }
    }

    // Cursor affordances (UI audit P1-8): the pointer reflects the hovered
    // target instead of one arrow everywhere. Space-pan keeps its Grab
    // cursor (set above); an in-progress text edit shows the I-beam; draw
    // and calibrate tools show a crosshair; Select shows move over a markup
    // and the matching resize cursor over a selected markup's corner
    // handles.
    if response.hovered() && !space_held {
        let hover_icon = if ui_state.text_edit.is_some() {
            egui::CursorIcon::Text
        } else if ui_state.active_tool != crate::domain::Tool::Select {
            egui::CursorIcon::Crosshair
        } else {
            let mut icon = egui::CursorIcon::Default;
            if let Some(sp) = response.hover_pos() {
                let corner_hit = project.active().and_then(|d| {
                    if ui_state.selected.len() != 1 {
                        return None;
                    }
                    let id = *ui_state.selected.iter().next()?;
                    d.markups.iter().find(|m| m.id == id)
                });
                if let Some(m) = corner_hit {
                    let screen_bounds = screen_rect_page_rotated(
                        m.bounds(),
                        origin,
                        pan,
                        zoom,
                        page.width,
                        page.height,
                        page.rotation,
                    );
                    if let Some(corner) = handle_at(screen_bounds, sp, ui_state.zoom) {
                        icon = match corner {
                            crate::domain::Corner::TopLeft | crate::domain::Corner::BottomRight => {
                                egui::CursorIcon::ResizeNwSe
                            }
                            crate::domain::Corner::TopRight | crate::domain::Corner::BottomLeft => {
                                egui::CursorIcon::ResizeNeSw
                            }
                        };
                    }
                }
                if icon == egui::CursorIcon::Default
                    && pick_markup_id(
                        project,
                        page.index,
                        to_page_rotated(
                            sp,
                            pan,
                            zoom,
                            origin,
                            page.width,
                            page.height,
                            page.rotation,
                        ),
                        hit_tolerance_page(zoom),
                    )
                    .is_some()
                {
                    icon = egui::CursorIcon::Move;
                }
            }
            icon
        };
        ui.ctx().set_cursor_icon(hover_icon);
    }

    let panning = space_held || response.dragged_by(egui::PointerButton::Middle);

    // Pan via middle-button or Space+primary drag.
    if panning && response.dragged() {
        let delta = response.drag_delta();
        if delta != Vec2::ZERO {
            ui_state.pan += delta;
        }
        // Cancel any in-progress draw while panning.
        *draw_state = super::app::DrawState::Idle;
        ui_state.draw_cancelled = true;
    }

    // Cancel in-progress draw if Space pressed mid-drag.
    if space_held && !matches!(*draw_state, super::app::DrawState::Idle) {
        *draw_state = super::app::DrawState::Idle;
        ui_state.draw_cancelled = true;
    }

    // Calibration rubber-band (v0.4 gap #4): while the Calibrate tool is mid
    // gesture the segment end follows the cursor, so the preview below stays
    // attached to it between the two clicks.
    if let Some(pp) = page_pos {
        if let super::app::DrawState::Calibrate { end, .. } = &mut *draw_state {
            *end = pp;
        }
    }

    // Preview for in-progress draw.
    let preview_color = Color32::from_rgb(30, 144, 255);
    match &*draw_state {
        super::app::DrawState::Bounds { start, end, .. } => {
            let r = DRect::from_corners(*start, *end);
            let sr = screen_rect_page_rotated(
                r,
                origin,
                pan,
                ui_state.zoom,
                page.width,
                page.height,
                page.rotation,
            );
            painter.rect_stroke(
                sr,
                egui::CornerRadius::ZERO,
                egui::Stroke::new(1.0, preview_color),
                egui::StrokeKind::Middle,
            );
        }
        super::app::DrawState::Segment { start, end, kind } => {
            let sa = to_screen_rotated(
                *start,
                ui_state.pan,
                ui_state.zoom,
                origin,
                page.width,
                page.height,
                page.rotation,
            );
            let sb = to_screen_rotated(
                *end,
                ui_state.pan,
                ui_state.zoom,
                origin,
                page.width,
                page.height,
                page.rotation,
            );
            painter.line_segment([sa, sb], egui::Stroke::new(1.5, preview_color));
            // v0.8.4 P2: live value badge, same formatting the committed
            // markup will carry (spec R6). Plain Line/Arrow drafts measure
            // nothing, and degenerate spans stay unlabelled.
            if let Some(mkind) = kind.measure_kind() {
                if let Some(label) = draft_measure_label(
                    mkind,
                    &MarkupGeometry::Segment { a: *start, b: *end },
                    page.scale,
                    project.settings.precision,
                ) {
                    draw_measure_badge(&painter, sb + Vec2::new(8.0, 8.0), label);
                }
            }
        }
        super::app::DrawState::Ink { strokes, current } => {
            let stroke = egui::Stroke::new(2.0, preview_color);
            for s in strokes.iter().chain(std::iter::once(current)) {
                let pts: Vec<Pos2> = s
                    .iter()
                    .map(|p| {
                        to_screen_rotated(
                            *p,
                            ui_state.pan,
                            ui_state.zoom,
                            origin,
                            page.width,
                            page.height,
                            page.rotation,
                        )
                    })
                    .collect();
                if pts.len() >= 2 {
                    painter.add(egui::Shape::line(pts, stroke));
                }
            }
        }
        super::app::DrawState::Path {
            points,
            closed,
            kind,
            ..
        } => {
            let stroke = egui::Stroke::new(1.5, preview_color);
            let mut pts: Vec<Pos2> = points
                .iter()
                .map(|p| {
                    to_screen_rotated(
                        *p,
                        ui_state.pan,
                        ui_state.zoom,
                        origin,
                        page.width,
                        page.height,
                        page.rotation,
                    )
                })
                .collect();
            // Rubber-band segment from the last committed point to the cursor.
            if let Some(cursor) = page_pos {
                let sc = to_screen_rotated(
                    cursor,
                    ui_state.pan,
                    ui_state.zoom,
                    origin,
                    page.width,
                    page.height,
                    page.rotation,
                );
                if !pts.is_empty() {
                    if let Some(last) = pts.last().copied() {
                        painter.line_segment([last, sc], stroke);
                    }
                }
                if *closed && pts.len() >= 2 {
                    // Auto-closing segment in preview.
                    if let Some(first) = pts.first().copied() {
                        painter.line_segment([sc, first], stroke);
                    }
                }
                pts.push(sc);
            }
            // Badge anchor: the running end (cursor when present, else the
            // last committed point), captured BEFORE the paint branches
            // consume `pts` (Pos2 is Copy, so this is free).
            let badge_anchor = pts.last().copied();
            if pts.len() >= 2 {
                if *closed && pts.len() >= 3 {
                    painter.add(egui::Shape::closed_line(pts, stroke));
                } else {
                    painter.add(egui::Shape::line(pts, stroke));
                }
            }
            // v0.8.4 P2: running perimeter/area over the committed points
            // plus the cursor (spec R6), formatted exactly like the commit.
            // An open area path measures nothing until it closes.
            let kind = *kind;
            if let Some(mkind) = kind.measure_kind() {
                let mut measured = points.clone();
                if let Some(cursor) = page_pos {
                    measured.push(cursor);
                }
                let geometry = MarkupGeometry::Path {
                    points: measured,
                    closed: *closed,
                };
                if let Some(label) =
                    draft_measure_label(mkind, &geometry, page.scale, project.settings.precision)
                {
                    // The badge trails the running end like the calibration
                    // draft's badge does.
                    if let Some(anchor) = badge_anchor {
                        draw_measure_badge(&painter, anchor + Vec2::new(8.0, 8.0), label);
                    }
                }
            }
        }
        // v0.8.4 P2 (spec R6): after the vertex is set, the third ray
        // tracks the cursor and the badge shows the live angle, formatted
        // like the committed markup (two decimals, always degrees). Placed
        // before the general preview arm so the general one only renders
        // the pre-vertex rubber band.
        super::app::DrawState::Angle {
            a,
            vertex: Some(vertex),
            kind,
        } if kind.measure_kind() == Some(MeasureKind::Angle) => {
            let stroke = egui::Stroke::new(1.5, preview_color);
            let sa = to_screen_rotated(
                *a,
                ui_state.pan,
                ui_state.zoom,
                origin,
                page.width,
                page.height,
                page.rotation,
            );
            let sv = to_screen_rotated(
                *vertex,
                ui_state.pan,
                ui_state.zoom,
                origin,
                page.width,
                page.height,
                page.rotation,
            );
            painter.line_segment([sv, sa], stroke);
            if let Some(cursor) = page_pos {
                let sc = to_screen_rotated(
                    cursor,
                    ui_state.pan,
                    ui_state.zoom,
                    origin,
                    page.width,
                    page.height,
                    page.rotation,
                );
                painter.line_segment([sv, sc], stroke);
                if let Some(label) = draft_measure_label(
                    MeasureKind::Angle,
                    &MarkupGeometry::Angle {
                        a: *a,
                        vertex: *vertex,
                        b: cursor,
                    },
                    page.scale,
                    project.settings.precision,
                ) {
                    draw_measure_badge(&painter, sv + Vec2::new(8.0, 8.0), label);
                }
            }
        }
        super::app::DrawState::Angle { a, vertex, .. } => {
            let stroke = egui::Stroke::new(1.5, preview_color);
            let sa = to_screen_rotated(
                *a,
                ui_state.pan,
                ui_state.zoom,
                origin,
                page.width,
                page.height,
                page.rotation,
            );
            if let Some(v) = vertex {
                let sv = to_screen_rotated(
                    *v,
                    ui_state.pan,
                    ui_state.zoom,
                    origin,
                    page.width,
                    page.height,
                    page.rotation,
                );
                painter.line_segment([sv, sa], stroke);
                if let Some(cursor) = page_pos {
                    let sc = to_screen_rotated(
                        cursor,
                        ui_state.pan,
                        ui_state.zoom,
                        origin,
                        page.width,
                        page.height,
                        page.rotation,
                    );
                    painter.line_segment([sv, sc], stroke);
                }
            } else if let Some(cursor) = page_pos {
                let sc = to_screen_rotated(
                    cursor,
                    ui_state.pan,
                    ui_state.zoom,
                    origin,
                    page.width,
                    page.height,
                    page.rotation,
                );
                painter.line_segment([sa, sc], stroke);
            }
        }
        super::app::DrawState::Calibrate {
            start: Some(start),
            end,
        } => {
            // Reference segment under construction: line from the anchored
            // start to the cursor, plus a live length badge in the page's
            // display unit so the user can aim at the known feature before
            // committing the second click.
            let stroke = egui::Stroke::new(1.5, preview_color);
            let sa = to_screen_rotated(
                *start,
                ui_state.pan,
                ui_state.zoom,
                origin,
                page.width,
                page.height,
                page.rotation,
            );
            let sb = to_screen_rotated(
                *end,
                ui_state.pan,
                ui_state.zoom,
                origin,
                page.width,
                page.height,
                page.rotation,
            );
            painter.line_segment([sa, sb], stroke);
            painter.circle_filled(sa, 3.0, preview_color);
            let len = start.distance(*end);
            if len > 0.0 {
                let measured = page.scale.points_to_units(f64::from(len));
                draw_measure_badge(
                    &painter,
                    sb + Vec2::new(8.0, 8.0),
                    format_value(MeasureKind::Length, page.scale.unit, measured),
                );
            }
        }
        _ => {}
    }

    // Helper classification for multi-point tools.
    let is_path_kind = |k: MarkupKind| {
        matches!(
            k,
            MarkupKind::Polygon
                | MarkupKind::Polyline
                | MarkupKind::MeasurePerimeter
                | MarkupKind::MeasureArea
        )
    };
    let path_closed = |k: MarkupKind| {
        matches!(
            k,
            MarkupKind::Polygon | MarkupKind::MeasurePerimeter | MarkupKind::MeasureArea
        )
    };
    // Segment kinds are drag-drawn, never click-placed.
    let is_segment_kind = |k: MarkupKind| {
        matches!(
            k,
            MarkupKind::Line
                | MarkupKind::Arrow
                | MarkupKind::MeasureLength
                | MarkupKind::MeasureDiameter
                | MarkupKind::MeasureRadius
        )
    };
    // v0.8.5 P1 (spec R2): the measure drafts whose endpoints snap. Line/Arrow
    // and Polygon/Polyline are draw tools and keep exact cursor positions
    // (spec R5/non-goal: existing draw behaviour untouched).
    let is_measure_segment_kind = |k: MarkupKind| {
        matches!(
            k,
            MarkupKind::MeasureLength | MarkupKind::MeasureDiameter | MarkupKind::MeasureRadius
        )
    };
    let is_measure_path_kind =
        |k: MarkupKind| matches!(k, MarkupKind::MeasurePerimeter | MarkupKind::MeasureArea);

    // v0.8.5 P1 (spec R2/R5): while a measure draft is in progress and the
    // cursor is within the snap radius of a committed vertex, paint a ring at
    // the snapped point — the same predicate that locks the endpoint. No
    // draft, no ring (Select, draw tools and Calibrate are untouched). The
    // ring is painter-only, on the same layer as the v0.8.4 measure badge.
    let ring_target = match &*draw_state {
        super::app::DrawState::Segment { kind, .. } if is_measure_segment_kind(*kind) => page_pos,
        super::app::DrawState::Path { kind, .. } if is_measure_path_kind(*kind) => page_pos,
        // Only MeasureAngle produces an Angle draft.
        super::app::DrawState::Angle { .. } => page_pos,
        _ => None,
    }
    .and_then(|pp| measure_snap_target(project, page.index, zoom, pp));
    if let Some(target) = ring_target {
        let sc = to_screen_rotated(
            target,
            pan,
            zoom,
            origin,
            page.width,
            page.height,
            page.rotation,
        );
        draw_snap_ring(&painter, sc);
    }

    // Click handling. `clicked_by` (not `clicked`) so a focused widget's fake
    // click cannot place or commit a markup on the canvas.
    if !text_edit_committed_this_frame
        && ui_state.text_edit.is_none()
        && response.clicked_by(egui::PointerButton::Primary)
        && !panning
    {
        let modifiers = ui.ctx().input(|i| i.modifiers);
        let shift = modifiers.shift;
        if let Some(pp) = page_pos {
            if ui_state.active_tool == Tool::Select {
                // Hit-testing ignores the grid (F-405).
                match pick_markup_id(
                    project,
                    page.index,
                    raw_pos.unwrap_or(pp),
                    hit_tolerance_page(zoom),
                ) {
                    Some(id) => {
                        if modifiers.ctrl {
                            // Ctrl+click toggles membership without touching
                            // the rest of the selection (v0.8.8 P1, R3).
                            if ui_state.selected.remove(&id) {
                                if ui_state.primary == Some(id) {
                                    ui_state.primary = ui_state.selected.iter().next().copied();
                                }
                            } else {
                                ui_state.selected.insert(id);
                                ui_state.primary = Some(id);
                            }
                            ui_state.set_status(
                                super::app::StatusKind::Info,
                                format!("Selected {} markup(s)", ui_state.selected.len()),
                            );
                        } else if shift {
                            // Shift+click adds an unselected markup or removes
                            // a selected one; the clicked markup becomes the
                            // primary selection (v0.8.8 P1, R1).
                            if ui_state.selected.remove(&id) {
                                if ui_state.primary == Some(id) {
                                    ui_state.primary = ui_state.selected.iter().next().copied();
                                }
                            } else {
                                ui_state.selected.insert(id);
                                ui_state.primary = Some(id);
                            }
                            ui_state.set_status(
                                super::app::StatusKind::Info,
                                format!("Selected {} markup(s)", ui_state.selected.len()),
                            );
                        } else {
                            ui_state.selected.clear();
                            ui_state.selected.insert(id);
                            ui_state.set_status(super::app::StatusKind::Info, "Selected 1 markup");
                        }
                        // Note pins open a floating comment popover (F-103);
                        // selecting anything else closes an open one.
                        let is_note = project
                            .active()
                            .and_then(|d| d.find_markup(id))
                            .is_some_and(|m| m.kind == MarkupKind::Note);
                        if is_note {
                            ui_state.note_popover = Some(id);
                            ui_state.note_draft.clear();
                        } else {
                            ui_state.note_popover = None;
                        }
                        // Enter edit mode on double-click for Text/Callout markups.
                        if response.double_clicked() && !shift {
                            let (kind_ok, editable, visible, original) = {
                                let doc = project.active();
                                let m = doc.and_then(|d| d.find_markup(id));
                                let kind_ok = m
                                    .map(|mk| {
                                        matches!(mk.kind, MarkupKind::Text | MarkupKind::Callout)
                                    })
                                    .unwrap_or(false);
                                let editable = doc
                                    .and_then(|d| m.map(|mk| d.is_markup_editable(mk)))
                                    .unwrap_or(false);
                                let visible = doc
                                    .and_then(|d| m.map(|mk| d.is_markup_visible(mk)))
                                    .unwrap_or(false);
                                let original = m
                                    .and_then(|mk| match &mk.geometry {
                                        MarkupGeometry::Text { text, .. } => Some(text.clone()),
                                        MarkupGeometry::Callout { text, .. } => Some(text.clone()),
                                        _ => None,
                                    })
                                    .unwrap_or_default();
                                (kind_ok, editable, visible, original)
                            };
                            if kind_ok {
                                if !editable {
                                    ui_state.set_status(
                                        super::app::StatusKind::Warning,
                                        "Locked layer — edits disabled",
                                    );
                                } else if !visible {
                                    // not pickable when hidden; nothing to do
                                } else {
                                    ui_state.text_edit = Some(super::app::TextEditState {
                                        id,
                                        original: original.clone(),
                                        text: original,
                                        focus_requested: false,
                                    });
                                    ui_state
                                        .set_status(super::app::StatusKind::Info, "Editing text");
                                }
                            }
                        }
                    }
                    None => {
                        if !shift && !modifiers.ctrl {
                            ui_state.selected.clear();
                            ui_state.primary = None;
                            ui_state.note_popover = None;
                        }
                    }
                }
            } else if let Some(kind) = ui_state.active_tool.to_kind() {
                // v0.8.4 P1: on an unscaled page the first measure gesture is
                // intercepted before any click-placed markup or multi-point
                // draft starts (spec R1); the dialog takes the flow instead.
                if measure_prompt_needed(project, &page, ui_state) {
                    intercept_unscaled_measure(&page, ui_state, draw_state);
                    return mutated;
                }
                // Drawing Mode (audit B1/B5): an armed preset that captured
                // geometry places an exact duplicate of the original markup at
                // the click point, going through the normal
                // `finish_markup` + `add_markup` + snapshot path. It only
                // fires on a fresh click (no half-drawn multi-point draft) and
                // in every other case the per-kind paths below are untouched,
                // so a style-only preset behaves exactly as before.
                let duplicate = if matches!(*draw_state, super::app::DrawState::Idle) {
                    drawing_placement(ui_state, kind, pp)
                } else {
                    None
                };
                if let Some((preset, geometry)) = duplicate {
                    if creation_allowed(project, ui_state) {
                        let author = project.settings.author.clone();
                        // A duplicated count marker is renumbered after the
                        // highest on the page, so duplicating a counter does
                        // not repeat a running number.
                        let geometry = match geometry {
                            MarkupGeometry::Count { at, .. } => {
                                let number = project
                                    .active()
                                    .map(|doc| next_count_number(&doc.markups, page.index))
                                    .unwrap_or(1);
                                MarkupGeometry::Count { at, number }
                            }
                            other => other,
                        };
                        let mut m = Markup::new(page.index, kind, geometry, author);
                        // Carry the captured review verdict and subject so the
                        // duplicate matches the original tool rather than the
                        // kind's blank defaults; the author stays the current
                        // project author (the person placing it).
                        if !preset.subject.is_empty() {
                            m.subject = preset.subject.clone();
                        }
                        m.status = preset.status;
                        let m = finish_markup(m, ui, ui_state);
                        if let Some(doc) = project.active_mut() {
                            crate::ui::tool_chest::record_recent(ui_state, &m);
                            doc.add_markup(m);
                        }
                        ui_state.set_status(
                            super::app::StatusKind::Success,
                            format!("Placed '{}'", preset.name),
                        );
                        mutated = true;
                    }
                } else if is_path_kind(kind) {
                    let closed = path_closed(kind);
                    // v0.8.5 P1 (spec R2/AC4): every new vertex of a measure
                    // path (Perimeter/Area) snaps to a committed markup vertex
                    // in range; Polygon/Polyline keep exact clicks (spec R5).
                    let snapped_pp = if is_measure_path_kind(kind) {
                        measure_snap_target(project, page.index, zoom, pp).unwrap_or(pp)
                    } else {
                        pp
                    };
                    // A double-click in egui is also a click, so the point of
                    // that release must not be appended before committing.
                    if response.double_clicked() {
                        let commit_points = match &*draw_state {
                            super::app::DrawState::Path { points, .. } => points.clone(),
                            _ => Vec::new(),
                        };
                        let min = if closed { 3 } else { 2 };
                        if path_points_ok(&commit_points, min, closed) {
                            let author = project.settings.author.clone();
                            let geom = MarkupGeometry::Path {
                                points: commit_points,
                                closed,
                            };
                            let m = finish_markup(
                                Markup::new(page.index, kind, geom, author),
                                ui,
                                ui_state,
                            );
                            if let Some(doc) = project.active_mut() {
                                crate::ui::tool_chest::record_recent(ui_state, &m);
                                doc.add_markup(m);
                            }
                            ui_state.set_status(
                                super::app::StatusKind::Success,
                                format!("Added {}", kind.label()),
                            );
                            mutated = true;
                        }
                        *draw_state = super::app::DrawState::Idle;
                    } else {
                        // Append point to in-progress path (or start one).
                        match draw_state {
                            super::app::DrawState::Path { points, .. } => {
                                points.push(snapped_pp);
                            }
                            // Refused: the default layer is locked.
                            _ if !creation_allowed(project, ui_state) => {}
                            _ => {
                                *draw_state = super::app::DrawState::Path {
                                    points: vec![snapped_pp],
                                    kind,
                                    closed,
                                };
                            }
                        }
                    }
                } else if kind == MarkupKind::MeasureAngle {
                    // v0.8.5 P1 (spec R2): every click-placed endpoint of an
                    // angle draft (first ray, vertex, second ray) snaps to a
                    // committed markup vertex in range.
                    let snapped_pp =
                        measure_snap_target(project, page.index, zoom, pp).unwrap_or(pp);
                    match draw_state {
                        super::app::DrawState::Angle {
                            a,
                            vertex: Some(_v),
                            ..
                        } => {
                            // Third click: commit.
                            let a_pt = *a;
                            let vertex_pt = *_v;
                            let b_pt = snapped_pp;
                            let distinct = a_pt != vertex_pt && b_pt != vertex_pt && a_pt != b_pt;
                            if distinct {
                                let author = project.settings.author.clone();
                                let geom = MarkupGeometry::Angle {
                                    a: a_pt,
                                    vertex: vertex_pt,
                                    b: b_pt,
                                };
                                let m = finish_markup(
                                    Markup::new(page.index, kind, geom, author),
                                    ui,
                                    ui_state,
                                );
                                if let Some(doc) = project.active_mut() {
                                    crate::ui::tool_chest::record_recent(ui_state, &m);
                                    doc.add_markup(m);
                                }
                                ui_state.set_status(
                                    super::app::StatusKind::Success,
                                    format!("Added {}", kind.label()),
                                );
                                mutated = true;
                            }
                            *draw_state = super::app::DrawState::Idle;
                        }
                        super::app::DrawState::Angle { vertex, .. } => {
                            // Second click: set vertex.
                            *vertex = Some(snapped_pp);
                        }
                        _ => {
                            // First click starts the sequence: refuse it when
                            // the default layer is locked.
                            if creation_allowed(project, ui_state) {
                                *draw_state = super::app::DrawState::Angle {
                                    a: snapped_pp,
                                    vertex: None,
                                    kind,
                                };
                            }
                        }
                    }
                } else if is_segment_kind(kind) {
                    // Segment tools are drag-drawn; a bare click commits
                    // nothing (and pushes no snapshot).
                } else if !creation_allowed(project, ui_state) {
                    // Default layer locked: refuse to create an uneditable markup.
                } else {
                    let author = project.settings.author.clone();
                    let inv = 1.0 / ui_state.zoom.max(0.1);
                    let geom = match kind {
                        MarkupKind::Text => MarkupGeometry::Text {
                            at: Pt::new(pp.x, pp.y),
                            wrap: 40.0 * inv,
                            text: String::new(),
                        },
                        MarkupKind::Callout => MarkupGeometry::Callout {
                            rect: DRect::new(pp.x, pp.y, 40.0 * inv, 24.0 * inv),
                            tail: Pt::new(pp.x + 20.0 * inv, pp.y + 24.0 * inv + 20.0 * inv),
                            text: String::new(),
                        },
                        MarkupKind::Rectangle
                        | MarkupKind::Ellipse
                        | MarkupKind::Cloud
                        | MarkupKind::Stamp
                        | MarkupKind::Note => {
                            MarkupGeometry::Bounds(DRect::new(pp.x, pp.y, 40.0 * inv, 24.0 * inv))
                        }
                        MarkupKind::Highlight
                        | MarkupKind::Strikeout
                        | MarkupKind::Underline
                        | MarkupKind::Squiggly => {
                            // Snap to the text line under the click when one is
                            // close enough: anchor, text and metrics all come
                            // from the real line so the markup tracks the text.
                            // Without a source PDF there is nothing to extract.
                            let line = line_at(project, page.index, pp);
                            match line {
                                Some(line) => text_anchor_from_line(&line, pp, pp),
                                None => MarkupGeometry::TextAnchor {
                                    at: pp,
                                    text: String::new(),
                                    line_height: 12.0 * inv,
                                    line_count: 1,
                                    text_width: 40.0 * inv,
                                },
                            }
                        }
                        MarkupKind::MeasureCount => {
                            // Number each new marker after the highest already
                            // on this page, so the running count never repeats
                            // (even after a marker is deleted).
                            let number = match project.active() {
                                Some(doc) => next_count_number(&doc.markups, page.index),
                                None => 1,
                            };
                            MarkupGeometry::Count { at: pp, number }
                        }
                        MarkupKind::Ink => MarkupGeometry::Ink {
                            strokes: vec![vec![pp]],
                        },
                        // Every MarkupKind is matched above; this arm stays as
                        // a safe default for kinds added in the future.
                        _ => MarkupGeometry::Bounds(DRect::new(pp.x, pp.y, 40.0 * inv, 24.0 * inv)),
                    };
                    let m =
                        finish_markup(Markup::new(page.index, kind, geom, author), ui, ui_state);
                    let new_id = m.id;
                    let is_text = matches!(kind, MarkupKind::Text | MarkupKind::Callout);
                    if let Some(doc) = project.active_mut() {
                        crate::ui::tool_chest::record_recent(ui_state, &m);
                        doc.add_markup(m);
                    }
                    ui_state.set_status(
                        super::app::StatusKind::Success,
                        format!("Added {}", kind.label()),
                    );
                    mutated = true;
                    if is_text {
                        ui_state.text_edit = Some(super::app::TextEditState {
                            id: new_id,
                            original: String::new(),
                            text: String::new(),
                            focus_requested: false,
                        });
                        ui_state.set_status(super::app::StatusKind::Info, "Editing text");
                    }
                    if kind == MarkupKind::Note {
                        ui_state.note_popover = Some(new_id);
                        ui_state.note_draft.clear();
                        ui_state.set_status(
                            super::app::StatusKind::Success,
                            "Note added — add a comment",
                        );
                    }
                }
            } else if ui_state.active_tool == Tool::Calibrate {
                // Drag calibration (v0.4 gap #4): click 1 anchors the known
                // distance, click 2 commits the reference segment and opens
                // the calibration dialog. Never creates a markup.
                if ui_state.calibration.is_some() {
                    // The dialog owns the flow; ignore canvas clicks behind it.
                } else {
                    let anchored = match &*draw_state {
                        super::app::DrawState::Calibrate {
                            start: Some(start), ..
                        } => Some(*start),
                        _ => None,
                    };
                    if let Some(start) = anchored {
                        // Second click: commit the reference segment and open
                        // the dialog, pre-filled with the segment's length
                        // under the page's *current* scale.
                        let len = start.distance(pp);
                        if !calibration_segment_ok(len) {
                            // A zero-length reference calibrates nothing:
                            // cancel without a snapshot.
                            *draw_state = super::app::DrawState::Idle;
                            ui_state.set_status(
                                super::app::StatusKind::Warning,
                                "Calibration cancelled — segment too short",
                            );
                        } else {
                            let measured = page.scale.points_to_units(f64::from(len));
                            ui_state.calibration = Some(super::app::CalibrationDialog {
                                page: ui_state.current_page,
                                segment_points: f64::from(len),
                                real_units: measured.max(f64::EPSILON),
                                unit: page.scale.unit,
                                suppress: false,
                            });
                            *draw_state = super::app::DrawState::Idle;
                            ui_state.set_status(
                                super::app::StatusKind::Info,
                                "Calibrating — enter the real distance",
                            );
                        }
                    } else {
                        // First click anchors the known-distance segment.
                        *draw_state = super::app::DrawState::Calibrate {
                            start: Some(pp),
                            end: pp,
                        };
                        ui_state.set_status(
                            super::app::StatusKind::Info,
                            "Calibrate: click the second point of the known distance",
                        );
                    }
                }
            }
        }
    }

    // Context menu (spec F-603). Attached only when no multi-point draft is in
    // progress: a right-click during a draft commits that draft (below) rather
    // than opening the menu.
    if matches!(*draw_state, super::app::DrawState::Idle) {
        let _ = response.context_menu(|ui| {
            super::menu::draw_editor_context_menu(ui, ui_state, project);
        });
    }

    // Right-click commits an in-progress multi-point sequence.
    if response.clicked_by(egui::PointerButton::Secondary) && !panning {
        match draw_state {
            super::app::DrawState::Path {
                points,
                kind,
                closed,
            } => {
                let min = if *closed { 3 } else { 2 };
                if path_points_ok(points, min, *closed) {
                    let author = project.settings.author.clone();
                    let geom = MarkupGeometry::Path {
                        points: points.clone(),
                        closed: *closed,
                    };
                    let m =
                        finish_markup(Markup::new(page.index, *kind, geom, author), ui, ui_state);
                    if let Some(doc) = project.active_mut() {
                        crate::ui::tool_chest::record_recent(ui_state, &m);
                        doc.add_markup(m);
                    }
                    ui_state.set_status(
                        super::app::StatusKind::Success,
                        format!("Added {}", kind.label()),
                    );
                    mutated = true;
                }
                *draw_state = super::app::DrawState::Idle;
            }
            super::app::DrawState::Angle {
                a,
                vertex: Some(v),
                kind,
            } => {
                let kind = *kind;
                // Need a third point; use cursor if available, else cancel.
                if let Some(pp) = page_pos {
                    let distinct = a != v && pp != *v && *a != pp;
                    if distinct {
                        let author = project.settings.author.clone();
                        let geom = MarkupGeometry::Angle {
                            a: *a,
                            vertex: *v,
                            b: pp,
                        };
                        let m = finish_markup(
                            Markup::new(page.index, kind, geom, author),
                            ui,
                            ui_state,
                        );
                        if let Some(doc) = project.active_mut() {
                            crate::ui::tool_chest::record_recent(ui_state, &m);
                            doc.add_markup(m);
                        }
                        ui_state.set_status(
                            super::app::StatusKind::Success,
                            format!("Added {}", kind.label()),
                        );
                        mutated = true;
                    }
                }
                *draw_state = super::app::DrawState::Idle;
            }
            super::app::DrawState::Calibrate { .. } => {
                // Right-click abandons the reference segment (no snapshot);
                // the context menu stays closed while a draft is in progress.
                *draw_state = super::app::DrawState::Idle;
                ui_state.set_status(super::app::StatusKind::Info, "Calibration cancelled");
            }
            _ => {}
        }
    }

    // Enter commits an in-progress multi-point sequence — but not while a text
    // field has focus (Enter there belongs to the widget, not the canvas).
    let enter_pressed = ui.ctx().input(|i| i.key_pressed(egui::Key::Enter));
    let keyboard_taken = ui.ctx().text_edit_focused();
    if enter_pressed && !keyboard_taken && !panning {
        match draw_state {
            super::app::DrawState::Path {
                points,
                kind,
                closed,
            } => {
                let min = if *closed { 3 } else { 2 };
                if path_points_ok(points, min, *closed) {
                    let author = project.settings.author.clone();
                    let geom = MarkupGeometry::Path {
                        points: points.clone(),
                        closed: *closed,
                    };
                    let m =
                        finish_markup(Markup::new(page.index, *kind, geom, author), ui, ui_state);
                    if let Some(doc) = project.active_mut() {
                        crate::ui::tool_chest::record_recent(ui_state, &m);
                        doc.add_markup(m);
                    }
                    ui_state.set_status(
                        super::app::StatusKind::Success,
                        format!("Added {}", kind.label()),
                    );
                    mutated = true;
                }
                *draw_state = super::app::DrawState::Idle;
            }
            super::app::DrawState::Angle {
                a,
                vertex: Some(v),
                kind,
            } => {
                let kind = *kind;
                if let Some(pp) = page_pos {
                    let distinct = *a != *v && pp != *v && *a != pp;
                    if distinct {
                        let author = project.settings.author.clone();
                        let geom = MarkupGeometry::Angle {
                            a: *a,
                            vertex: *v,
                            b: pp,
                        };
                        let m = finish_markup(
                            Markup::new(page.index, kind, geom, author),
                            ui,
                            ui_state,
                        );
                        if let Some(doc) = project.active_mut() {
                            crate::ui::tool_chest::record_recent(ui_state, &m);
                            doc.add_markup(m);
                        }
                        ui_state.set_status(
                            super::app::StatusKind::Success,
                            format!("Added {}", kind.label()),
                        );
                        mutated = true;
                    }
                }
                *draw_state = super::app::DrawState::Idle;
            }
            _ => {}
        }
    }

    // Marquee selection overlay: draw while dragging on empty canvas. Drag
    // start/end is handled at frame level below (the press frame is not a
    // click frame, so a click-scoped block can never see `drag_started`).
    if let Some(start) = ui_state.marquee_start {
        let end = response.interact_pointer_pos().unwrap_or(start);
        let rect = egui::Rect::from_two_pos(start, end);
        painter.rect_stroke(
            rect,
            egui::CornerRadius::same(0),
            egui::Stroke::new(1.0, egui::Color32::from_black_alpha(120)),
            egui::StrokeKind::Middle,
        );
        painter.rect_filled(
            rect,
            egui::CornerRadius::same(0),
            egui::Color32::from_black_alpha(30),
        );
    }

    // Drag-to-draw (bounds/segment/ink only; multi-point tools use clicks).
    let multi_tool = ui_state.active_tool.to_kind().is_some_and(|k| {
        matches!(
            k,
            MarkupKind::Polygon
                | MarkupKind::Polyline
                | MarkupKind::MeasurePerimeter
                | MarkupKind::MeasureArea
                | MarkupKind::MeasureAngle
        )
    });
    // A drag cancelled with Esc (or by the calibration intercept, panning,
    // or a tool switch) stays cancelled only while that drag is still held:
    // the pointer is down, so the release must not spawn a fresh draft from
    // it. Each drag boundary re-arms the gesture path for EVERY tool
    // (v0.8.8 P3b): the reset used to live inside the non-Select branch, so
    // under Select the latch survived past the drag and silently killed the
    // next rubber band (spec R7; regression covered by the AC-2 kittest
    // test in app.rs).
    if response.drag_started() || response.drag_stopped() {
        ui_state.draw_cancelled = false;
    }

    if !panning
        && !matches!(ui_state.active_tool, Tool::Select | Tool::Calibrate)
        && !multi_tool
        && ui_state.text_edit.is_none()
    {
        if response.dragged() {
            // Start a new draw if idle and this drag was not cancelled.
            // `creation_allowed` refuses the draft when the default layer is
            // locked (and reports it in the status bar).
            if matches!(*draw_state, super::app::DrawState::Idle)
                && !ui_state.draw_cancelled
                && creation_allowed(project, ui_state)
            {
                if let Some(pp) = page_pos {
                    if let Some(kind) = ui_state.active_tool.to_kind() {
                        // v0.8.4 P1: on an unscaled page the first measure
                        // gesture is intercepted before any draft starts
                        // (spec R1); the dialog takes the flow instead.
                        if measure_prompt_needed(project, &page, ui_state) {
                            intercept_unscaled_measure(&page, ui_state, draw_state);
                            return mutated;
                        }
                        match kind {
                            MarkupKind::Ink => {
                                *draw_state = super::app::DrawState::Ink {
                                    strokes: Vec::new(),
                                    current: vec![pp],
                                };
                            }
                            MarkupKind::Line
                            | MarkupKind::Arrow
                            | MarkupKind::MeasureLength
                            | MarkupKind::MeasureDiameter
                            | MarkupKind::MeasureRadius => {
                                // v0.8.5 P1 (spec R2): a measure draft's start
                                // endpoint locks to a committed vertex in
                                // range, so chained takeoffs share endpoints;
                                // Line/Arrow starts stay at the cursor (R5).
                                let start = if is_measure_segment_kind(kind) {
                                    measure_snap_target(project, page.index, zoom, pp).unwrap_or(pp)
                                } else {
                                    pp
                                };
                                *draw_state = super::app::DrawState::Segment {
                                    start,
                                    end: start,
                                    kind,
                                };
                            }
                            MarkupKind::Highlight
                            | MarkupKind::Strikeout
                            | MarkupKind::Underline
                            | MarkupKind::Squiggly => {
                                *draw_state =
                                    super::app::DrawState::TextRange { start: pp, end: pp };
                            }
                            _ => {
                                *draw_state = super::app::DrawState::Bounds {
                                    start: pp,
                                    end: pp,
                                    kind,
                                };
                            }
                        }
                    }
                }
            }
            // Update in-progress draw.
            if let Some(pp) = page_pos {
                match draw_state {
                    super::app::DrawState::Bounds { start, end, kind } => {
                        let start = *start;
                        let kind = *kind;
                        if shift_held && matches!(kind, MarkupKind::Rectangle | MarkupKind::Ellipse)
                        {
                            // Shift constrains a rectangle/ellipse drag to a
                            // square/circle (both sides equal the larger extent).
                            *end = constrain_bounds_to_square(start, pp);
                        } else {
                            *end = pp;
                        }
                    }
                    super::app::DrawState::Segment { start, end, kind } => {
                        let start = *start;
                        let kind = *kind;
                        if shift_held && is_segment_kind(kind) {
                            // Shift constrains a segment drag to the nearest of
                            // horizontal (0°), vertical (90°) or a 45° diagonal
                            // from the start point, at the same distance.
                            // v0.8.5 P1 (spec R1) extends this to measure
                            // drafts with the same math; Line/Arrow behaviour
                            // is unchanged (spec non-goal).
                            *end = constrain_segment_to_angle(start, pp);
                        } else {
                            *end = pp;
                        }
                        // v0.8.5 P1 (spec R2/R3): a committed markup vertex
                        // within the snap radius wins over the constraint;
                        // measure drafts only, recomputed per frame.
                        if is_measure_segment_kind(kind) {
                            if let Some(target) = measure_snap_target(project, page.index, zoom, pp)
                            {
                                *end = target;
                            }
                        }
                    }
                    super::app::DrawState::TextRange { end, .. } => {
                        *end = pp;
                    }
                    super::app::DrawState::Ink { current, .. } => {
                        if let Some(last) = current.last().copied() {
                            let dscreen = to_screen_rotated(
                                pp,
                                ui_state.pan,
                                ui_state.zoom,
                                origin,
                                page.width,
                                page.height,
                                page.rotation,
                            )
                            .distance(to_screen_rotated(
                                last,
                                ui_state.pan,
                                ui_state.zoom,
                                origin,
                                page.width,
                                page.height,
                                page.rotation,
                            ));
                            if dscreen >= 2.0 {
                                current.push(pp);
                            }
                        } else {
                            current.push(pp);
                        }
                    }
                    _ => {}
                }
            }
        }

        if response.drag_stopped() {
            // Commit.
            if ui_state.active_tool.to_kind().is_some() {
                let author = project.settings.author.clone();
                match std::mem::replace(draw_state, super::app::DrawState::Idle) {
                    super::app::DrawState::Bounds { start, end, kind } => {
                        let r = DRect::from_corners(start, end);
                        // Drop degenerate (near-zero extent) drags without a
                        // snapshot.
                        if r.w.abs() < 1.0 || r.h.abs() < 1.0 {
                            // nothing
                        } else {
                            let geom = match kind {
                                MarkupKind::Text => MarkupGeometry::Text {
                                    at: Pt::new(r.x, r.y),
                                    wrap: r.w,
                                    text: String::new(),
                                },
                                MarkupKind::Callout => MarkupGeometry::Callout {
                                    rect: r,
                                    // The press point anchors the tail; the dragged
                                    // rect is the box (see doc comment in task).
                                    tail: start,
                                    text: String::new(),
                                },
                                _ => MarkupGeometry::Bounds(r),
                            };
                            let m = finish_markup(
                                Markup::new(page.index, kind, geom, author),
                                ui,
                                ui_state,
                            );
                            let new_id = m.id;
                            let is_text = matches!(kind, MarkupKind::Text | MarkupKind::Callout);
                            if let Some(doc) = project.active_mut() {
                                crate::ui::tool_chest::record_recent(ui_state, &m);
                                doc.add_markup(m);
                            }
                            ui_state.set_status(
                                super::app::StatusKind::Success,
                                format!("Added {}", kind.label()),
                            );
                            mutated = true;
                            if is_text {
                                ui_state.text_edit = Some(super::app::TextEditState {
                                    id: new_id,
                                    original: String::new(),
                                    text: String::new(),
                                    focus_requested: false,
                                });
                                ui_state.set_status(super::app::StatusKind::Info, "Editing text");
                            }
                            if kind == MarkupKind::Note {
                                ui_state.note_popover = Some(new_id);
                                ui_state.note_draft.clear();
                                ui_state.set_status(
                                    super::app::StatusKind::Success,
                                    "Note added — add a comment",
                                );
                            }
                        }
                    }
                    super::app::DrawState::Segment { start, end, kind } => {
                        if start.distance(end) < 1.0 {
                            // drop degenerate
                        } else {
                            let geom = MarkupGeometry::Segment { a: start, b: end };
                            let m = finish_markup(
                                Markup::new(page.index, kind, geom, author),
                                ui,
                                ui_state,
                            );
                            if let Some(doc) = project.active_mut() {
                                crate::ui::tool_chest::record_recent(ui_state, &m);
                                doc.add_markup(m);
                            }
                            ui_state.set_status(
                                super::app::StatusKind::Success,
                                format!("Added {}", kind.label()),
                            );
                            mutated = true;
                        }
                    }
                    super::app::DrawState::TextRange { start, end } => {
                        let author = project.settings.author.clone();
                        let inv = 1.0 / ui_state.zoom.max(0.1);
                        let line = line_at(project, page.index, start);
                        let geom = match line {
                            Some(line) => text_anchor_from_line(&line, start, end),
                            None => MarkupGeometry::TextAnchor {
                                at: start,
                                text: String::new(),
                                line_height: 12.0 * inv,
                                line_count: 1,
                                text_width: 40.0 * inv,
                            },
                        };
                        let kind = ui_state
                            .active_tool
                            .to_kind()
                            .unwrap_or(MarkupKind::Highlight);
                        let m = finish_markup(
                            Markup::new(page.index, kind, geom, author),
                            ui,
                            ui_state,
                        );
                        if let Some(doc) = project.active_mut() {
                            crate::ui::tool_chest::record_recent(ui_state, &m);
                            doc.add_markup(m);
                        }
                        ui_state.set_status(
                            super::app::StatusKind::Success,
                            format!("Added {}", kind.label()),
                        );
                        mutated = true;
                    }
                    super::app::DrawState::Ink {
                        mut strokes,
                        current,
                    } => {
                        if !current.is_empty() {
                            strokes.push(current);
                        }
                        if !strokes.is_empty() && ink_stroke_ok(&strokes) {
                            let geom = MarkupGeometry::Ink { strokes };
                            let m = finish_markup(
                                Markup::new(page.index, MarkupKind::Ink, geom, author),
                                ui,
                                ui_state,
                            );
                            if let Some(doc) = project.active_mut() {
                                crate::ui::tool_chest::record_recent(ui_state, &m);
                                doc.add_markup(m);
                            }
                            ui_state.set_status(super::app::StatusKind::Success, "Added Ink");
                            mutated = true;
                        }
                    }
                    other => {
                        *draw_state = other;
                    }
                }
            }
            *draw_state = super::app::DrawState::Idle;
        }
    }

    // If an edit just started, silently drop any in-progress move/resize drag
    // so no stray snapshot is pushed for this gesture.
    if ui_state.text_edit.is_some() {
        ui_state.move_selection = false;
        ui_state.move_changed = false;
        ui_state.move_before = None;
        ui_state.resize_corner = None;
        ui_state.resize_point = None;
        ui_state.resize_changed = false;
    }
    // Drag to resize the selection from a corner handle (v0.4 gap #5).
    // A drag starting on a corner handle of a selected, editable markup
    // resizes it; dragging the body or center handle moves it (below).
    if !panning && matches!(ui_state.active_tool, Tool::Select) && ui_state.text_edit.is_none() {
        if response.drag_started() {
            if let Some(pp) = raw_pos {
                if let Some(doc) = project.active() {
                    let screen_pp = to_screen_rotated(
                        pp,
                        pan,
                        zoom,
                        origin,
                        page.width,
                        page.height,
                        page.rotation,
                    );
                    let mut picked_point = None;
                    let mut picked_corner = None;
                    for id in &ui_state.selected {
                        let editable = doc
                            .find_markup(*id)
                            .map(|m| doc.is_markup_editable(m))
                            .unwrap_or(false);
                        if !editable || !ui_state.selected.contains(id) {
                            continue;
                        }
                        let Some(m) = doc.find_markup(*id) else {
                            continue;
                        };
                        // Point handles first: an endpoint/vertex grab is more
                        // specific than a bounding-box corner grab.
                        if let Some(idx) = point_handle_at(m, screen_pp, origin, pan, zoom, &page) {
                            picked_point = Some(idx);
                            break;
                        }
                        if matches!(m.geometry, MarkupGeometry::Bounds(_)) {
                            let b = screen_rect_page_rotated(
                                m.bounds(),
                                origin,
                                pan,
                                zoom,
                                page.width,
                                page.height,
                                page.rotation,
                            );
                            if let Some(c) = handle_at(b, screen_pp, ui_state.zoom) {
                                picked_corner = Some(c);
                                break;
                            }
                        }
                    }
                    if picked_point.is_some() || picked_corner.is_some() {
                        ui_state.resize_point = picked_point;
                        ui_state.resize_corner = picked_corner;
                        ui_state.move_selection = false;
                        ui_state.move_before = None;
                        ui_state.resize_changed = false;
                    }
                }
            }
        }

        if let Some(corner) = ui_state.resize_corner {
            let delta = if response.dragged() {
                response.drag_delta()
            } else {
                Vec2::ZERO
            };
            if delta != Vec2::ZERO {
                let dx = delta.x / ui_state.zoom;
                let dy = delta.y / ui_state.zoom;
                let sel: Vec<Uuid> = ui_state.selected.iter().copied().collect();
                if let Some(doc) = project.active_mut() {
                    for id in sel {
                        let editable = doc
                            .find_markup(id)
                            .map(|m| doc.is_markup_editable(m))
                            .unwrap_or(false);
                        if !editable {
                            continue;
                        }
                        if let Some(m) = doc.find_markup_mut(id) {
                            if let MarkupGeometry::Bounds(r) = &m.geometry {
                                let old = match corner {
                                    Corner::TopLeft => Pt::new(r.x, r.y),
                                    Corner::TopRight => Pt::new(r.right(), r.y),
                                    Corner::BottomLeft => Pt::new(r.x, r.bottom()),
                                    Corner::BottomRight => Pt::new(r.right(), r.bottom()),
                                };
                                let new_pt = Pt::new(old.x + dx, old.y + dy);
                                if m.resize_bounds(corner, new_pt) {
                                    if m.kind.is_measure() {
                                        m.recompute_measurement(page.scale);
                                    }
                                    ui_state.resize_changed = true;
                                }
                            }
                        }
                    }
                }
            }
            // Snapshot once, when the drag ends (never per frame), and only
            // when the drag actually resized a markup.
            if response.drag_stopped() {
                ui_state.resize_corner = None;
                mutated |= ui_state.resize_changed;
                ui_state.resize_changed = false;
            }
        } else if let Some(index) = ui_state.resize_point {
            // Drag to reshape the markup from a draggable endpoint/vertex
            // (v0.4 gap #5 follow-up). The same index applies to every
            // selected markup, mirroring how a corner drag reshapes each.
            let delta = if response.dragged() {
                response.drag_delta()
            } else {
                Vec2::ZERO
            };
            if delta != Vec2::ZERO {
                let dx = delta.x / ui_state.zoom;
                let dy = delta.y / ui_state.zoom;
                let sel: Vec<Uuid> = ui_state.selected.iter().copied().collect();
                if let Some(doc) = project.active_mut() {
                    for id in sel {
                        let editable = doc
                            .find_markup(id)
                            .map(|m| doc.is_markup_editable(m))
                            .unwrap_or(false);
                        if !editable {
                            continue;
                        }
                        if let Some(m) = doc.find_markup_mut(id) {
                            let Some(old) = m.draggable_points().get(index).copied() else {
                                continue;
                            };
                            let new_pt = Pt::new(old.x + dx, old.y + dy);
                            if m.move_point(index, new_pt) {
                                if m.kind.is_measure() {
                                    m.recompute_measurement(page.scale);
                                }
                                ui_state.resize_changed = true;
                            }
                        }
                    }
                }
            }
            // Snapshot once, when the drag ends (never per frame), and only
            // when the drag actually reshaped a markup.
            if response.drag_stopped() {
                ui_state.resize_point = None;
                mutated |= ui_state.resize_changed;
                ui_state.resize_changed = false;
            }
        }
    }

    // Press origin for drag classification (marquee vs move), shared by the
    // two drag_started handlers below. egui fires drag_started on the first
    // frame the pointer MOVES, so the pointer position on that frame may
    // already have travelled; the press origin is where the gesture began.
    // Converted to page space like `raw_pos` (press_origin is a screen Pos2;
    // pick_markup_id expects a page-space Pt).
    let drag_press_origin = ui
        .ctx()
        .input(|i| i.pointer.press_origin())
        .or_else(|| response.hover_pos())
        .map(|h| to_page_rotated(h, pan, zoom, origin, page.width, page.height, page.rotation));

    // Rubber-band (marquee) selection, v0.8.8 P1 spec R2. Runs at frame level
    // for the Select tool outside text editing: a press on empty canvas starts
    // the band, travel of at least MARQUEE_MIN_TRAVEL logical px selects every
    // markup whose bounds intersect the band on release, and a shorter press
    // clears the selection. A press on a markup is a move/selection drag, not
    // a band (hit-testing ignores the grid, F-405).
    if !panning
        && ui_state.active_tool == Tool::Select
        && ui_state.text_edit.is_none()
        && !ui_state.draw_cancelled
    {
        if response.drag_started()
            && ui_state.marquee_start.is_none()
            && drag_press_origin
                .and_then(|po| pick_markup_id(project, page.index, po, hit_tolerance_page(zoom)))
                .is_none()
        {
            // press_origin, not the pointer pos: hover_pos() on the
            // drag_started frame would capture the post-travel point and
            // shrink the band. press_origin() lives on PointerState (input
            // state), not on Response; verified against egui source. Stored
            // back in screen space: `marquee_start` is a screen Pos2.
            ui_state.marquee_start = drag_press_origin.map(|pt| {
                to_screen_rotated(
                    pt,
                    pan,
                    zoom,
                    origin,
                    page.width,
                    page.height,
                    page.rotation,
                )
            });
        }
        if ui_state.marquee_start.is_some() && response.drag_stopped() {
            let start = ui_state.marquee_start.take().unwrap();
            let end = response.interact_pointer_pos().unwrap_or(start);
            let travel = (end - start).length();
            if travel < MARQUEE_MIN_TRAVEL {
                // A click (not a drag) on empty canvas: clear, like plain
                // click-selection on empty space.
                ui_state.selected.clear();
                ui_state.primary = None;
                ui_state.note_popover = None;
                ui_state.set_status(super::app::StatusKind::Info, "Selection cleared");
            } else {
                let rect = egui::Rect::from_two_pos(start, end);
                if let Some(doc) = project.active() {
                    for m in doc.markups_in_paint_order(page.index) {
                        let mr = screen_rect_page_rotated(
                            m.bounds(),
                            origin,
                            pan,
                            zoom,
                            page.width,
                            page.height,
                            page.rotation,
                        );
                        if rect.intersects(mr) {
                            ui_state.selected.insert(m.id);
                        }
                    }
                }
                let n = ui_state.selected.len();
                ui_state.set_status(
                    super::app::StatusKind::Info,
                    format!("Selected {} markup{}", n, if n == 1 { "" } else { "s" }),
                );
            }
        }
    }

    // Drag to move the selection (when not drawing/panning).
    if !panning && matches!(ui_state.active_tool, Tool::Select) && ui_state.text_edit.is_none() {
        if response.drag_started() {
            // Only a drag that starts on a selected, editable markup moves it;
            // dragging from empty space must not touch the selection or history.
            // Hit-testing ignores the grid (F-405): a drag must grab the markup
            // the pointer is actually over, grid-aligned or not.
            // Classify by press origin, like the marquee above: the drag
            // moves the markup it STARTED on, not whatever the pointer has
            // travelled to by the drag_started frame.
            let picked = drag_press_origin.and_then(|pp| {
                pick_markup_id(project, page.index, pp, hit_tolerance_page(ui_state.zoom))
            });
            if let Some(id) = picked {
                let editable = project
                    .active()
                    .and_then(|d| d.find_markup(id).map(|m| d.is_markup_editable(m)))
                    .unwrap_or(false);
                if editable {
                    let shift = ui.ctx().input(|i| i.modifiers.shift);
                    if shift {
                        ui_state.selected.insert(id);
                        ui_state.primary = Some(id);
                    } else if ui_state.selected.contains(&id) {
                        // Dragging a member of the existing selection keeps
                        // the whole set selected (v0.8.8 P2, R4): the move
                        // loop below translates every member. Only the
                        // primary follows the pressed markup.
                        ui_state.primary = Some(id);
                    } else {
                        ui_state.selected.clear();
                        ui_state.selected.insert(id);
                        ui_state.primary = Some(id);
                    }
                }
            }
            let can_move = picked
                .map(|id| {
                    let editable = project
                        .active()
                        .and_then(|d| d.find_markup(id).map(|m| d.is_markup_editable(m)))
                        .unwrap_or(false);
                    ui_state.resize_corner.is_none()
                        && ui_state.resize_point.is_none()
                        && ui_state.selected.contains(&id)
                        && editable
                })
                .unwrap_or(false);
            ui_state.move_selection = can_move;
            // Nothing has moved yet in this drag. The flag lives in `UiState`
            // because egui clears `dragged()` on the release frame, so the
            // release frame itself cannot see whether the drag moved anything.
            ui_state.move_changed = false;
            if can_move {
                // R4: capture the pre-drag document so app_canvas can rebuild
                // [pre, moved] history after the in-place move loop finishes.
                ui_state.move_before = Some(project.clone());
            }
        }

        if ui_state.move_selection {
            let delta = if response.dragged() {
                response.drag_delta()
            } else {
                Vec2::ZERO
            };
            if delta != Vec2::ZERO {
                let dx = delta.x / ui_state.zoom;
                let dy = delta.y / ui_state.zoom;
                let sel: Vec<Uuid> = ui_state.selected.iter().copied().collect();
                if let Some(doc) = project.active_mut() {
                    for id in sel {
                        let editable = doc
                            .find_markup(id)
                            .map(|m| doc.is_markup_editable(m))
                            .unwrap_or(false);
                        if !editable {
                            continue;
                        }
                        if let Some(m) = doc.find_markup_mut(id) {
                            m.geometry.translate(dx, dy);
                            m.touch();
                            if m.kind.is_measure() {
                                m.recompute_measurement(page.scale);
                            }
                            ui_state.move_changed = true;
                        }
                    }
                }
            }
            // Snapshot once, when the drag ends (never per frame), and only
            // when the drag actually moved a markup — a click-release on a
            // selected markup with zero delta changes nothing.
            if response.drag_stopped() {
                ui_state.move_selection = false;
                mutated |= ui_state.move_changed;
                // Keep `move_changed` set: app_canvas consumes it this same
                // frame to rebuild [pre, moved] history. Clearing it here
                // made that rebuild branch unreachable and double-pushed the
                // moved state, so one undo landed on a duplicate post-move
                // snapshot instead of the pre-drag one.
            }
        }
    }

    // Cancel a freshly created empty text edit on Escape without leaving an
    // empty markup behind.
    if ui.ctx().input(|i| i.key_pressed(egui::Key::Escape)) && ui_state.text_edit.is_some() {
        let (id, original, text) = {
            let e = ui_state.text_edit.as_ref().unwrap();
            (e.id, e.original.clone(), e.text.clone())
        };
        if original.is_empty() && (text.is_empty() || text == original) {
            if let Some(doc) = project.active_mut() {
                doc.remove_markup(id);
                doc.touch();
            }
            ui_state.text_edit = None;
            mutated = true;
            ui_state.set_status(super::app::StatusKind::Info, "Text edit cancelled");
            ui.ctx()
                .input_mut(|i| i.consume_key(egui::Modifiers::default(), egui::Key::Escape));
        }
    }

    // Draw minimap overlay in corner of canvas
    if show_minimap && !is_export {
        if let Some(doc) = project.active() {
            if let Some(page) = doc.pages.get(ui_state.current_page) {
                let page_bounds = page.bounds();
                let viewport_rect = response.rect;
                draw_minimap(
                    &painter,
                    page_bounds,
                    viewport_rect,
                    zoom,
                    ui.available_size(),
                    origin,
                    pan,
                );
            }
        }
    }

    mutated
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::MeasureUnit;
    use crate::ui::app::DrawState;
    use crate::ui::app::UiState;

    /// v0.8.10 P3 (spec R7): the combined accessible name the canvas a11y
    /// node carries is built from the same live `legend_counts` the paint
    /// shows, in the spec's wording ("Legend: Open 3, In review 1, ...").
    #[test]
    fn legend_accessible_name_matches_the_painted_rows_wording() {
        let mut project = Project::new("t");
        {
            let doc = project.documents.first_mut().expect("default document");
            doc.add_page(crate::domain::Page::a4(0));
            let mut m = crate::domain::Markup::new(
                0,
                crate::domain::MarkupKind::Rectangle,
                crate::domain::MarkupGeometry::Bounds(crate::domain::geom::Rect::new(
                    10.0, 10.0, 40.0, 40.0,
                )),
                "Alice",
            );
            m.status = crate::domain::ReviewStatus::InReview;
            doc.add_markup(m);
            doc.add_markup(crate::domain::Markup::new(
                0,
                crate::domain::MarkupKind::Ellipse,
                crate::domain::MarkupGeometry::Bounds(crate::domain::geom::Rect::new(
                    80.0, 10.0, 40.0, 40.0,
                )),
                "Bob",
            ));
        }
        let counts = crate::domain::legend_counts(&project);
        assert_eq!(
            legend_accessible_name_from_counts(&counts),
            "Legend: Open 1, In review 1, Approved 0, Rejected 0"
        );
    }

    #[test]
    fn measure_prompt_fires_only_for_measure_tools_on_paper_pages_unsuppressed() {
        // v0.8.4 P1 gate (spec R1/R5): the prompt needs a measure tool AND a
        // Scale::PAPER page AND an unsuppressed project setting. Any other
        // combination starts the gesture exactly as before.
        let project = Project::new("t");
        let page = crate::domain::Page::a4(0);
        let mut ui_state = UiState::default();

        // Measure tool + paper page + default (prompting) project: fires.
        ui_state.active_tool = Tool::MeasureLength;
        assert!(measure_prompt_needed(&project, &page, &ui_state));

        // Non-measure tool on the same page: never fires (NFR3).
        let mut draw_ui_state = UiState::default();
        draw_ui_state.active_tool = Tool::Rectangle;
        assert!(!measure_prompt_needed(&project, &page, &draw_ui_state));
        draw_ui_state.active_tool = Tool::Select;
        assert!(!measure_prompt_needed(&project, &page, &draw_ui_state));

        // Measure tool with the prompt suppressed in project settings: no
        // dialog, the measurement proceeds at paper scale (R4/R5).
        let mut suppressed = Project::new("t");
        suppressed.settings.prompt_scale_on_measure = false;
        assert!(!measure_prompt_needed(&suppressed, &page, &ui_state));

        // Measure tool on a calibrated (non-PAPER) page: never fires (AC5).
        let mut calibrated_page = crate::domain::Page::a4(0);
        calibrated_page.scale = crate::domain::Scale::new(MeasureUnit::Foot, 12.0);
        assert!(!measure_prompt_needed(
            &project,
            &calibrated_page,
            &ui_state
        ));
    }

    #[test]
    fn measure_prompt_skipped_while_dialog_already_open() {
        // The open dialog owns the flow (same rule as Tool::Calibrate), so a
        // second gesture must not reopen or reset it.
        let project = Project::new("t");
        let page = crate::domain::Page::a4(0);
        let mut ui_state = UiState::default();
        ui_state.active_tool = Tool::MeasureArea;
        ui_state.calibration = Some(crate::ui::app::CalibrationDialog {
            page: 0,
            segment_points: 72.0,
            real_units: 72.0,
            unit: MeasureUnit::Point,
            suppress: false,
        });
        assert!(!measure_prompt_needed(&project, &page, &ui_state));
    }

    #[test]
    fn measure_prompt_suppressed_after_explicit_acknowledgement() {
        // spec R3: once the user acknowledges "Measure without scale", the
        // measurement proceeds at paper scale instead of looping the prompt
        // (the session-only ack; R4 is the persisted per-project variant).
        let project = Project::new("t");
        let page = crate::domain::Page::a4(0);
        let mut ui_state = UiState::default();
        ui_state.active_tool = Tool::MeasureLength;
        assert!(measure_prompt_needed(&project, &page, &ui_state));
        ui_state.measure_prompt_ack = true;
        assert!(
            !measure_prompt_needed(&project, &page, &ui_state),
            "the acknowledged session measures without prompting again"
        );
    }

    #[test]
    fn intercept_discards_gesture_opens_dialog_and_keeps_tool_armed() {
        // spec R1/AC1: the intercepted gesture leaves no draft, pushes no
        // snapshot state, opens the calibration dialog pre-filled from the
        // paper scale, and the measure tool stays armed for the retry.
        let page = crate::domain::Page::a4(0);
        let mut ui_state = UiState::default();
        ui_state.active_tool = Tool::MeasureLength;
        let mut draw_state = DrawState::Segment {
            start: Pt::new(10.0, 10.0),
            end: Pt::new(200.0, 10.0),
            kind: MarkupKind::MeasureLength,
        };
        intercept_unscaled_measure(&page, &mut ui_state, &mut draw_state);

        assert!(matches!(draw_state, DrawState::Idle));
        assert!(ui_state.draw_cancelled, "held drag must not re-draft");
        assert_eq!(
            ui_state.active_tool,
            Tool::MeasureLength,
            "tool stays armed"
        );
        let dialog = ui_state.calibration.expect("dialog opens");
        assert_eq!(dialog.page, ui_state.current_page);
        assert!(
            (dialog.real_units - 72.0).abs() < 1e-9,
            "pre-filled from the paper scale (72 pt reads 72 units)"
        );
        assert_eq!(dialog.unit, MeasureUnit::Point);
    }

    #[test]
    fn hit_tolerance_scales_with_zoom() {
        assert!((hit_tolerance_page(1.0) - 6.0).abs() < 1e-6);
        assert!((hit_tolerance_page(2.0) - 3.0).abs() < 1e-6);
    }

    #[test]
    fn stamp_content_prefers_custom_text_over_preset() {
        // Renderer assertion (spec R8, AC5): the drawn string of a custom-text
        // stamp is the stored text, while a preset-only stamp keeps its word.
        let mut custom = Markup::new(
            0,
            MarkupKind::Stamp,
            MarkupGeometry::Bounds(DRect::new(0.0, 0.0, 40.0, 24.0)),
            "t",
        );
        custom.stamp = Some(StampPreset::Approved);
        custom.custom_stamp = Some("AS NOTED".to_string());
        let content = custom.stamp_content().expect("custom stamp content");
        assert_eq!(content.drawn_text(), "AS NOTED");
        assert!(matches!(content, StampContent::Custom { .. }));
        assert_eq!(
            content.color(),
            crate::domain::markup_stamp::CUSTOM_STAMP_COLOR
        );

        let mut preset_only = Markup::new(
            0,
            MarkupKind::Stamp,
            MarkupGeometry::Bounds(DRect::new(0.0, 0.0, 40.0, 24.0)),
            "t",
        );
        preset_only.stamp = Some(StampPreset::Approved);
        let content = preset_only.stamp_content().expect("preset stamp content");
        assert_eq!(content.drawn_text(), "APPROVED");
        assert_eq!(content.color(), StampPreset::Approved.color());

        // A legacy stamp without a preset draws nothing (no content).
        let blank = Markup::new(
            0,
            MarkupKind::Stamp,
            MarkupGeometry::Bounds(DRect::new(0.0, 0.0, 40.0, 24.0)),
            "t",
        );
        assert!(blank.stamp_content().is_none());
    }

    #[test]
    fn custom_stamp_field_round_trips_through_serde() {
        // Spec R7 / AC5: Custom stamps roundtrip through save/load; v0.8.2
        // files (no custom_stamp field) load unchanged via the serde default.
        let mut m = Markup::new(
            0,
            MarkupKind::Stamp,
            MarkupGeometry::Bounds(DRect::new(0.0, 0.0, 40.0, 24.0)),
            "t",
        );
        m.stamp = Some(StampPreset::Approved);
        m.custom_stamp = Some("HOLD".to_string());
        let json = serde_json::to_string(&m).expect("serialize markup");
        let back: Markup = serde_json::from_str(&json).expect("deserialize markup");
        assert_eq!(back.custom_stamp.as_deref(), Some("HOLD"));
        assert_eq!(back.stamp, Some(StampPreset::Approved));

        // v0.8.2 markup JSON has no custom_stamp field. The geometry uses
        // serde's externally tagged enum form ("bounds": {x, y, w, h}).
        let legacy = format!(
            "{{\"id\":\"{}\",\"page\":0,\"kind\":\"stamp\",\"geometry\":{{\"bounds\":{{\"x\":0.0,\"y\":0.0,\"w\":40.0,\"h\":24.0}}}},\"style\":{},\"author\":\"t\",\"subject\":\"Stamp\",\"stamp\":\"approved\",\"created\":\"2026-01-01T00:00:00Z\",\"modified\":\"2026-01-01T00:00:00Z\"}}",
            uuid::Uuid::new_v4(),
            serde_json::to_string(&crate::domain::MarkupKind::Stamp.default_style())
                .expect("style json")
        );
        let back: Markup = serde_json::from_str(&legacy).expect("v0.8.2 markup deserializes");
        assert_eq!(back.stamp, Some(StampPreset::Approved));
        assert_eq!(back.custom_stamp, None);
        assert!(matches!(
            back.stamp_content(),
            Some(StampContent::Preset { .. })
        ));
    }

    #[test]
    fn text_anchor_drag_is_glyph_tight() {
        // "hello" as five 10 pt wide boxes.
        let mut glyphs = Vec::new();
        for (i, ch) in "hello".chars().enumerate() {
            glyphs.push(GlyphBox::new(
                ch,
                DRect::new(i as f32 * 10.0, 0.0, 10.0, 12.0),
            ));
        }
        let line = GlyphLine::new(glyphs, 12.0);
        // Drag rect covering the first two glyphs.
        // End just inside glyph 1's box: range_for_rect is edge-inclusive,
        // so a rect ending exactly at 20.0 would also select glyph 2.
        let geom = text_anchor_from_line(&line, Pt::new(0.0, 0.0), Pt::new(19.0, 12.0));
        match geom {
            MarkupGeometry::TextAnchor {
                text, text_width, ..
            } => {
                assert_eq!(text, "he");
                assert!((text_width - 20.0).abs() < 1e-4);
            }
            _ => panic!("expected TextAnchor"),
        }
    }

    #[test]
    fn text_anchor_click_anchors_single_glyph() {
        let mut glyphs = Vec::new();
        for (i, ch) in "hello".chars().enumerate() {
            glyphs.push(GlyphBox::new(
                ch,
                DRect::new(i as f32 * 10.0, 0.0, 10.0, 12.0),
            ));
        }
        let line = GlyphLine::new(glyphs, 12.0);
        // Click on the third glyph (x ~ 25).
        let geom = text_anchor_from_line(&line, Pt::new(25.0, 6.0), Pt::new(25.0, 6.0));
        match geom {
            MarkupGeometry::TextAnchor {
                text, text_width, ..
            } => {
                assert_eq!(text, "l");
                assert!((text_width - 10.0).abs() < 1e-4);
            }
            _ => panic!("expected TextAnchor"),
        }
    }

    #[test]
    fn text_anchor_outside_falls_back_to_whole_line() {
        let mut glyphs = Vec::new();
        for (i, ch) in "hello".chars().enumerate() {
            glyphs.push(GlyphBox::new(
                ch,
                DRect::new(i as f32 * 10.0, 0.0, 10.0, 12.0),
            ));
        }
        let line = GlyphLine::new(glyphs, 12.0);
        // Rect far outside the line -> empty intersection -> whole line fallback.
        let geom = text_anchor_from_line(&line, Pt::new(500.0, 500.0), Pt::new(510.0, 510.0));
        match geom {
            MarkupGeometry::TextAnchor {
                text, text_width, ..
            } => {
                assert_eq!(text, "hello");
                assert!((text_width - 50.0).abs() < 1e-4);
            }
            _ => panic!("expected TextAnchor"),
        }
    }

    #[test]
    fn ink_stroke_ok_rejects_single_point() {
        assert!(!ink_stroke_ok(&[vec![Pt::new(0.0, 0.0)]]));
        assert!(ink_stroke_ok(&[vec![
            Pt::new(0.0, 0.0),
            Pt::new(10.0, 0.0)
        ]]));
    }

    #[test]
    fn calibration_segment_ok_refuses_degenerate_references() {
        assert!(calibration_segment_ok(1.0), "the minimum is accepted");
        assert!(calibration_segment_ok(720.0));
        assert!(!calibration_segment_ok(0.0), "a point calibrates nothing");
        assert!(!calibration_segment_ok(0.5), "sub-point drag is refused");
        assert!(!calibration_segment_ok(-10.0));
        assert!(!calibration_segment_ok(f32::NAN));
        assert!(!calibration_segment_ok(f32::INFINITY));
    }

    #[test]
    fn point_handle_at_finds_endpoints_but_not_the_middle() {
        // Letter-size page at rotation 0 for the identity mapping.
        let page = crate::domain::Page {
            index: 0,
            width: 612.0,
            height: 792.0,
            rotation: 0,
            scale: crate::domain::Scale::PAPER,
        };
        let m = Markup::new(
            0,
            MarkupKind::Line,
            MarkupGeometry::Segment {
                a: Pt::new(0.0, 0.0),
                b: Pt::new(100.0, 100.0),
            },
            "t",
        );
        // Identity transform: page points land on the same screen coords.
        // Rotation=0 gives identity mapping; page dims use the test's default size.
        assert_eq!(
            point_handle_at(&m, Pos2::new(0.0, 0.0), Pos2::ZERO, Vec2::ZERO, 1.0, &page),
            Some(0)
        );
        assert_eq!(
            point_handle_at(
                &m,
                Pos2::new(100.0, 100.0),
                Pos2::ZERO,
                Vec2::ZERO,
                1.0,
                &page
            ),
            Some(1)
        );
        assert_eq!(
            point_handle_at(
                &m,
                Pos2::new(50.0, 50.0),
                Pos2::ZERO,
                Vec2::ZERO,
                1.0,
                &page
            ),
            None,
            "the middle of the segment carries no point handle"
        );
    }

    #[test]
    fn constrain_segment_to_angle_snaps_to_nearest_quarter_turn() {
        let start = Pt::new(0.0, 0.0);

        // Already on a cardinal axis: unchanged.
        assert_eq!(
            constrain_segment_to_angle(start, Pt::new(100.0, 0.0)),
            Pt::new(100.0, 0.0)
        );
        assert_eq!(
            constrain_segment_to_angle(start, Pt::new(0.0, 100.0)),
            Pt::new(0.0, 100.0)
        );

        // Already on a 45° diagonal: unchanged.
        assert_eq!(
            constrain_segment_to_angle(start, Pt::new(100.0, 100.0)),
            Pt::new(100.0, 100.0)
        );

        // Shallow drag (~17°) snaps to horizontal (0°), same distance.
        let shallow = constrain_segment_to_angle(start, Pt::new(100.0, 30.0));
        let dist = (100.0_f32).hypot(30.0);
        assert!((shallow.x - dist).abs() < 0.01);
        assert!(shallow.y.abs() < 0.01);

        // Mid drag (~31°) snaps to 45° diagonal, same distance.
        let mid = constrain_segment_to_angle(start, Pt::new(100.0, 60.0));
        let dist = (100.0_f32).hypot(60.0);
        let expect = dist / 2.0_f32.sqrt();
        assert!((mid.x - expect).abs() < 0.01);
        assert!((mid.y - expect).abs() < 0.01);

        // Zero-length gesture returns the endpoint unchanged.
        assert_eq!(
            constrain_segment_to_angle(start, Pt::new(0.0, 0.0)),
            Pt::new(0.0, 0.0)
        );
    }

    /// v0.8.5 P1 (spec R2): the pure snap helper picks the nearest vertex and
    /// stays silent past the radius.
    #[test]
    fn snap_to_vertex_picks_nearest_within_radius_or_none() {
        let cursor = Pt::new(100.0, 100.0);
        let a = Pt::new(96.0, 100.0);
        let b = Pt::new(103.0, 100.0);

        // Nearest of two in-range vertices wins: b is 3 pt away, a is 4 pt.
        assert_eq!(
            snap_to_vertex(cursor, vec![a, b], 8.0),
            Some(b),
            "the nearest vertex (3 pt) beats the farther one (4 pt)"
        );

        // Exactly on the radius boundary still snaps (<=).
        assert_eq!(
            snap_to_vertex(cursor, vec![Pt::new(108.0, 100.0)], 8.0),
            Some(Pt::new(108.0, 100.0)),
            "a vertex exactly SNAP_RADIUS_PX away is in range"
        );

        // Just past the boundary: no snap, the draft follows the cursor.
        assert_eq!(
            snap_to_vertex(cursor, vec![Pt::new(108.1, 100.0)], 8.0),
            None,
            "past the radius nothing locks"
        );

        // Empty page: no snap.
        assert_eq!(snap_to_vertex(cursor, Vec::new(), 8.0), None);
    }

    /// v0.8.5 P1 (spec R2): the project-level lookup only offers committed
    /// vertices from the same page, converted from the 8 logical-px radius by
    /// the zoom.
    #[test]
    fn measure_snap_target_uses_same_page_vertices_only() {
        let mut project = Project::new("t");
        let doc = project.active_mut().expect("fresh project has a document");
        // A real second page: add_markup clamps out-of-range page indices
        // onto the last page, so the fixture must add the page first.
        doc.add_page(crate::domain::Page::a4(1));
        doc.add_markup(Markup::new(
            0,
            MarkupKind::Line,
            MarkupGeometry::Segment {
                a: Pt::new(90.0, 100.0),
                b: Pt::new(200.0, 100.0),
            },
            "t",
        ));
        doc.add_markup(Markup::new(
            1,
            MarkupKind::Line,
            MarkupGeometry::Segment {
                a: Pt::new(105.0, 100.0),
                b: Pt::new(200.0, 200.0),
            },
            "t",
        ));

        // At zoom 1 the 8 px radius is 8 pt of page distance.
        assert_eq!(
            measure_snap_target(&project, 0, 1.0, Pt::new(94.0, 100.0)),
            Some(Pt::new(90.0, 100.0)),
            "the page-0 vertex snaps"
        );
        // The page-1 vertex is 5 pt away but is invisible to page 0, and the
        // nearest page-0 vertex (90, 100) is 18 pt away: nothing on THIS page
        // is in range, so the lookup must stay silent.
        assert_eq!(
            measure_snap_target(&project, 0, 1.0, Pt::new(108.0, 100.0)),
            None,
            "another page's vertices never snap"
        );
        // Zoomed in, the same 8 px radius covers fewer page points.
        assert_eq!(
            measure_snap_target(&project, 0, 2.0, Pt::new(107.0, 100.0)),
            None,
            "at 2x zoom the 8 px radius is only 4 pt of page distance"
        );
        assert_eq!(
            measure_snap_target(&project, 0, 2.0, Pt::new(93.0, 100.0)),
            Some(Pt::new(90.0, 100.0)),
        );
    }

    #[test]
    fn constrain_bounds_to_square_makes_sides_equal() {
        let start = Pt::new(0.0, 0.0);

        // Wider than tall: height grows to match width.
        assert_eq!(
            constrain_bounds_to_square(start, Pt::new(100.0, 50.0)),
            Pt::new(100.0, 100.0)
        );

        // Taller than wide: width grows to match height.
        assert_eq!(
            constrain_bounds_to_square(start, Pt::new(50.0, 100.0)),
            Pt::new(100.0, 100.0)
        );

        // Drag up-left preserves direction: both signs negative.
        assert_eq!(
            constrain_bounds_to_square(start, Pt::new(-100.0, -50.0)),
            Pt::new(-100.0, -100.0)
        );

        // Offset start point is respected.
        assert_eq!(
            constrain_bounds_to_square(Pt::new(10.0, 10.0), Pt::new(60.0, 20.0)),
            Pt::new(60.0, 60.0)
        );

        // Zero-length gesture returns the endpoint unchanged.
        assert_eq!(
            constrain_bounds_to_square(start, Pt::new(0.0, 0.0)),
            Pt::new(0.0, 0.0)
        );
    }

    /// A rectangle markup at an offset from the page origin, captured as a
    /// Tool Chest preset (geometry normalised to the origin by the domain).
    fn rect_preset() -> StylePreset {
        let source = Markup::new(
            0,
            MarkupKind::Rectangle,
            MarkupGeometry::Bounds(DRect::new(100.0, 200.0, 40.0, 24.0)),
            "Alice",
        );
        StylePreset::from_markup(&source, "Rect")
    }

    #[test]
    fn placed_geometry_translates_capture_onto_the_click_point() {
        let preset = rect_preset();
        let placed = placed_geometry(&preset, Pt::new(310.0, 410.0)).expect("geometry captured");
        // The capture is origin-normalised, so the placement keeps the size
        // and moves the top-left corner exactly onto the click point.
        assert_eq!(
            placed,
            MarkupGeometry::Bounds(DRect::new(310.0, 410.0, 40.0, 24.0))
        );
    }

    #[test]
    fn placed_geometry_offsets_every_variant_from_its_own_bounds() {
        // A segment's bounding box is derived from its endpoints, not stored,
        // so this also proves the offset uses `bounds()` rather than a
        // rectangle-only assumption.
        let source = Markup::new(
            0,
            MarkupKind::Line,
            MarkupGeometry::Segment {
                a: Pt::new(10.0, 10.0),
                b: Pt::new(30.0, 10.0),
            },
            "Alice",
        );
        let preset = StylePreset::from_markup(&source, "Line");
        let placed = placed_geometry(&preset, Pt::new(5.0, 5.0)).expect("geometry captured");
        assert_eq!(
            placed,
            MarkupGeometry::Segment {
                a: Pt::new(5.0, 5.0),
                b: Pt::new(25.0, 5.0),
            }
        );
    }

    #[test]
    fn placed_geometry_is_none_without_captured_geometry() {
        let style_only = rect_preset().without_geometry();
        assert!(placed_geometry(&style_only, Pt::new(1.0, 2.0)).is_none());
    }

    #[test]
    fn drawing_placement_requires_matching_kind_and_captured_geometry() {
        let preset = rect_preset();
        let mut ui_state = UiState::default();
        let at = Pt::new(10.0, 20.0);

        // Nothing armed: the normal draw path handles the click.
        assert!(drawing_placement(&ui_state, MarkupKind::Rectangle, at).is_none());

        // Style mode (geometry dropped from the armed copy): unchanged path.
        ui_state.pending_style_preset = Some(preset.without_geometry());
        assert!(drawing_placement(&ui_state, MarkupKind::Rectangle, at).is_none());

        // Drawing mode, but the active tool draws a different kind: fall back
        // to the normal per-kind path (the preset still restyles it).
        ui_state.pending_style_preset = Some(preset.clone());
        assert!(drawing_placement(&ui_state, MarkupKind::Ellipse, at).is_none());

        // Drawing mode with the matching tool: an exact duplicate is placed.
        let (armed, geometry) =
            drawing_placement(&ui_state, MarkupKind::Rectangle, at).expect("placement");
        assert_eq!(armed.id, preset.id);
        assert_eq!(
            geometry,
            MarkupGeometry::Bounds(DRect::new(10.0, 20.0, 40.0, 24.0))
        );
    }
}
