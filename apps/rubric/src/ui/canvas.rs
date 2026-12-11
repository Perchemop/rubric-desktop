//! Canvas: page rendering, tool interaction, drafting and selection.
//!
//! Split into interaction handling (called from `ui()`) and painting (called from `App::paint`).

use std::collections::{HashMap, HashSet};
use std::path::Path;

use cpui::{Bitmap, Color, Font, Frame, Point, Rect, Response, Sizing, Stroke, Vec2};
use uuid::Uuid;

use crate::data::pdf::find_text_line_at_point_cached;
use crate::domain::markup::{
    count_markers_on_page, count_total_label, next_count_number, text_line_height,
};
use crate::domain::{
    angle_degrees, format_value,
    session::StatusKind,
    session::{DrawState, InspectorMode, MarkupLayerFilter, StatusKind, TextEditState, UiState},
    Corner, GlyphBox, GlyphLine, GlyphRange, Markup, MarkupGeometry, MarkupKind, MeasureKind,
    Project, Pt, Rect as DRect, ReviewStatus, StampPreset, StylePreset, Tool,
};

use super::theme::{to_color, TEXT_SIZE_BODY_SMALL, TEXT_SIZE_LARGE};

use crate::ui::canvas_draw::{
    draw_bates_overlay, draw_grid, draw_measure_badge, draw_minimap, draw_rulers, draw_selection,
};
use crate::ui::canvas_geom::{
    hit_tolerance_page, measure_anchor, screen_rect_page_rotated, to_page_rotated,
    to_screen_rotated,
};
use crate::ui::canvas_hit::{handle_at, pick_markup_id, point_handle_at};
use cpui_render::VectorScratch;

/// Paper-white page background painted when no PDF texture is available.
/// Dark mode keeps the page paper-white by design (theme.rs); only the
/// surrounding chrome follows the theme.
const PAGE_BG: Color = Color::WHITE;
/// Outline stroke drawn around the page rectangle.
const PAGE_BORDER: Color = Color::from_rgb(200, 206, 218);
/// Fixed dark ink used on the always-paper-white page. Equals the theme's
/// `LIGHT_TEXT` (32, 34, 48) so empty-state copy stays legible on the sheet.
const PAGE_INK: Color = Color::from_rgb(32, 34, 48);
/// Muted ink for secondary copy on the paper-white page.
const PAGE_INK_MUTED: Color = Color::from_rgb(110, 116, 132);
/// First-run empty-state card background (paper white, 96% opacity at site).
const CARD_BG: Color = Color::WHITE;
/// Draft bounding-box stroke used for empty text markups.
const DRAFT_BBOX: Color = Color::from_rgba_unmultiplied(30, 144, 255, 89);

/// Refuse to begin a draft when the markup it would create could not be edited.
///
/// New markups always land on the default layer (`layer_id = None`), so a
/// locked default layer would commit instantly uneditable markups. Returns
/// `false` when no document is open (nothing to add markups to) or when the
/// default layer is locked.
fn creation_allowed(project: &Project, ui_state: &mut UiState) -> bool {
    let has_document = project.active().is_some();
    let locked = project
        .active()
        .and_then(|d| d.default_layer())
        .is_some_and(|l| l.locked);
    let allowed = has_document && !locked;
    if has_document && locked {
        ui_state.set_status(
            StatusKind::Warning,
            "Layer locked — new markups cannot be created",
        );
    }
    allowed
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

/// Apply the active stamp preset to a freshly created stamp markup. Non-stamp
/// markups pass through untouched.
fn finish_markup(mut m: Markup, ui_state: &UiState) -> Markup {
    if m.kind == MarkupKind::Stamp {
        let preset = ui_state.active_stamp;
        let mut m = m.with_stamp(preset);
        m.style = m.style.with_stroke(preset.color());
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
    ui_state: &UiState,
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
/// line or arrow (Bluebeam behaviour). Returns `end` unchanged for a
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

/// Shortest reference segment (page points) accepted for drag calibration
/// (v0.4 gap #4). A shorter gesture carries no meaningful ratio and is
/// cancelled instead of opening the calibration dialog.
const MIN_CALIBRATION_POINTS: f32 = 1.0;

/// Whether a measured reference segment is long enough to calibrate from.
fn calibration_segment_ok(points: f32) -> bool {
    points.is_finite() && points >= MIN_CALIBRATION_POINTS
}

/// Draw a single markup using cpui's Frame API.
fn draw_markup(
    frame: &mut Frame<'_>,
    origin: Point,
    pan: Vec2,
    zoom: f32,
    m: &Markup,
    show_measurements: bool,
    page: &crate::domain::Page,
    clip: Rect,
) {
    let style = m.style;
    let stroke_c = to_color(style.stroke);
    let fill_c = to_color(style.fill.with_alpha(style.fill_mode.alpha(style.fill.a)));
    let stroke_w = (style.width * zoom).max(0.25);
    let stroke = Stroke::new(stroke_w, stroke_c);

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
                        frame.rounded_rect(sr, 6.0, fill_c, clip, None, None);
                    }
                    // rounded_rect_stroke using Stroke::rounded_rect
                    let shapes = Stroke::rounded_rect(sr, 6.0);
                    frame.stroke(
                        &shapes,
                        stroke_w,
                        1.0,
                        (0, 0),
                        stroke_c,
                        clip,
                        &mut VectorScratch::default(),
                    );
                }
                MarkupKind::Ellipse => {
                    let center = sr.center();
                    let radius_x = sr.w * 0.5;
                    let radius_y = sr.h * 0.5;
                    if fill_c.a() > 0 {
                        // Ellipse fill: approximate with a path
                        let mut path = cpui_render::Path::new();
                        let rx = radius_x;
                        let ry = radius_y;
                        let cx = center.x;
                        let cy = center.y;
                        // Approximate ellipse with 4 cubic bezier curves
                        let k = 0.5522847498; // 4/3 * (sqrt(2) - 1)
                        path.move_to(cx, cy - ry)
                            .cubic_to(cx + rx * k, cy - ry, cx + rx, cy - ry * k, cx + rx, cy)
                            .cubic_to(cx + rx, cy + ry * k, cx + rx * k, cy + ry, cx, cy + ry)
                            .cubic_to(cx - rx * k, cy + ry, cx - rx, cy + ry * k, cx - rx, cy)
                            .cubic_to(cx - rx, cy - ry * k, cx - rx * k, cy - ry, cx, cy - ry)
                            .close();
                        frame.fill_path(&path, cpui_render::FillRule::NonZero, fill_c, clip);
                    }
                    // Ellipse stroke: approximate with 4 arcs
                    let shapes = [
                        Stroke::Arc(
                            center.x,
                            center.y - radius_y,
                            radius_x,
                            -std::f32::consts::FRAC_PI_2,
                            0.0,
                        ),
                        Stroke::Arc(
                            center.x + radius_x,
                            center.y,
                            radius_y,
                            0.0,
                            std::f32::consts::FRAC_PI_2,
                        ),
                        Stroke::Arc(
                            center.x,
                            center.y + radius_y,
                            radius_x,
                            std::f32::consts::FRAC_PI_2,
                            std::f32::consts::PI,
                        ),
                        Stroke::Arc(
                            center.x - radius_x,
                            center.y,
                            radius_y,
                            -std::f32::consts::PI,
                            -std::f32::consts::FRAC_PI_2,
                        ),
                    ];
                    frame.stroke(
                        &shapes,
                        stroke_w,
                        1.0,
                        (0, 0),
                        stroke_c,
                        clip,
                        &mut VectorScratch::default(),
                    );
                }
                MarkupKind::Cloud => {
                    // A simple cloud: a few overlapping oval bumps around the bounds.
                    let cx = sr.center().x;
                    let cy = sr.center().y;
                    let rx = sr.w * 0.30;
                    let ry = sr.h * 0.30;
                    let bumps = [
                        (Point::new(cx - rx * 0.7, cy - ry * 0.3), Vec2::new(rx, ry)),
                        (Point::new(cx + rx * 0.7, cy - ry * 0.3), Vec2::new(rx, ry)),
                        (Point::new(cx, cy - ry * 0.9), Vec2::new(rx * 1.1, ry)),
                        (Point::new(cx, cy + ry * 0.7), Vec2::new(rx * 1.2, ry)),
                    ];
                    for (center, radius) in bumps {
                        // ellipse_stroke using arcs
                        let radius_x = radius.x;
                        let radius_y = radius.y;
                        let shapes = [
                            Stroke::Arc(
                                center.x,
                                center.y - radius_y,
                                radius_x,
                                -std::f32::consts::FRAC_PI_2,
                                0.0,
                            ),
                            Stroke::Arc(
                                center.x + radius_x,
                                center.y,
                                radius_y,
                                0.0,
                                std::f32::consts::FRAC_PI_2,
                            ),
                            Stroke::Arc(
                                center.x,
                                center.y + radius_y,
                                radius_x,
                                std::f32::consts::FRAC_PI_2,
                                std::f32::consts::PI,
                            ),
                            Stroke::Arc(
                                center.x - radius_x,
                                center.y,
                                radius_y,
                                -std::f32::consts::PI,
                                -std::f32::consts::FRAC_PI_2,
                            ),
                        ];
                        frame.stroke(
                            &shapes,
                            stroke_w,
                            1.0,
                            (0, 0),
                            stroke_c,
                            clip,
                            &mut VectorScratch::default(),
                        );
                    }
                }
                _ => {
                    if fill_c.a() > 0 {
                        frame.rect_clipped(sr, 0.0, fill_c, clip);
                    }
                    // rect_stroke using Stroke::rounded_rect
                    let shapes = Stroke::rounded_rect(sr, 0.0);
                    frame.stroke(
                        &shapes,
                        stroke_w,
                        1.0,
                        (0, 0),
                        stroke_c,
                        clip,
                        &mut VectorScratch::default(),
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
                        let hl_rect = Rect::from_min_size(sa, Vec2::new(w, h));
                        frame.rect_clipped(hl_rect, 0.0, fill_c, clip);
                    }
                    // rect_stroke using Stroke::rounded_rect
                    let rect = Rect::from_min_size(sa, Vec2::new(w, h));
                    let shapes = Stroke::rounded_rect(rect, 0.0);
                    frame.stroke(
                        &shapes,
                        stroke_w,
                        1.0,
                        (0, 0),
                        stroke_c,
                        clip,
                        &mut VectorScratch::default(),
                    );
                }
                MarkupKind::Strikeout => {
                    // Line through middle of text line
                    let y = sa.y + h * 0.5;
                    frame.stroke(
                        &[Stroke::Line(sa.x, y, sa.x + w, y)],
                        stroke_w,
                        1.0,
                        (0, 0),
                        stroke_c,
                        clip,
                        &mut VectorScratch::default(),
                    );
                }
                MarkupKind::Underline => {
                    // Line at bottom of text line
                    let y = sa.y + h - stroke_w * 0.5;
                    frame.stroke(
                        &[Stroke::Line(sa.x, y, sa.x + w, y)],
                        stroke_w,
                        1.0,
                        (0, 0),
                        stroke_c,
                        clip,
                        &mut VectorScratch::default(),
                    );
                }
                MarkupKind::Squiggly => {
                    // Zig-zag near the bottom of the text line
                    let y = sa.y + h - stroke_w * 0.5;
                    let step = (w / 16.0).clamp(3.0, 12.0);
                    let mut pts: Vec<Point> = Vec::new();
                    let mut x = sa.x;
                    let mut up = true;
                    while x < sa.x + w {
                        let dy = if up { -step * 0.5 } else { step * 0.5 };
                        pts.push(Point::new(x, y + dy));
                        x += step;
                        up = !up;
                    }
                    pts.push(Point::new(sa.x + w, y));
                    if pts.len() >= 2 {
                        let mut stroke_shapes = Vec::new();
                        for window in pts.windows(2) {
                            stroke_shapes.push(Stroke::Line(
                                window[0].x,
                                window[0].y,
                                window[1].x,
                                window[1].y,
                            ));
                        }
                        frame.stroke(
                            &stroke_shapes,
                            stroke_w,
                            1.0,
                            (0, 0),
                            stroke_c,
                            clip,
                            &mut VectorScratch::default(),
                        );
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
            frame.stroke(
                &[Stroke::Line(sa.x, sa.y, sb.x, sb.y)],
                stroke_w,
                1.0,
                (0, 0),
                stroke_c,
                clip,
                &mut VectorScratch::default(),
            );
            if matches!(m.kind, MarkupKind::Arrow) {
                let dir = (sb - sa).normalized();
                let perp = Vec2::new(-dir.y, dir.x);
                let base = sb - dir * 12.0 * zoom;
                let left = base + perp * 6.0 * zoom;
                let right = base - perp * 6.0 * zoom;
                frame.stroke(
                    &[Stroke::Line(sb.x, sb.y, left.x, left.y)],
                    stroke_w,
                    1.0,
                    (0, 0),
                    stroke_c,
                    clip,
                    &mut VectorScratch::default(),
                );
                frame.stroke(
                    &[Stroke::Line(sb.x, sb.y, right.x, right.y)],
                    stroke_w,
                    1.0,
                    (0, 0),
                    stroke_c,
                    clip,
                    &mut VectorScratch::default(),
                );
            }
        }
        MarkupGeometry::Path { points, closed } => {
            let pts: Vec<Point> = points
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
                let mut stroke_shapes = Vec::new();
                for window in pts.windows(2) {
                    stroke_shapes.push(Stroke::Line(
                        window[0].x,
                        window[0].y,
                        window[1].x,
                        window[1].y,
                    ));
                }
                if *closed && pts.len() >= 3 {
                    stroke_shapes.push(Stroke::Line(
                        pts.last().unwrap().x,
                        pts.last().unwrap().y,
                        pts[0].x,
                        pts[0].y,
                    ));
                }
                frame.stroke(
                    &stroke_shapes,
                    stroke_w,
                    1.0,
                    (0, 0),
                    stroke_c,
                    clip,
                    &mut VectorScratch::default(),
                );
            }
        }
        MarkupGeometry::Ink { strokes } => {
            for s in strokes {
                let pts: Vec<Point> = s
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
                    let mut stroke_shapes = Vec::new();
                    for window in pts.windows(2) {
                        stroke_shapes.push(Stroke::Line(
                            window[0].x,
                            window[0].y,
                            window[1].x,
                            window[1].y,
                        ));
                    }
                    frame.stroke(
                        &stroke_shapes,
                        stroke_w,
                        1.0,
                        (0, 0),
                        stroke_c,
                        clip,
                        &mut VectorScratch::default(),
                    );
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
                // rect_stroke using Stroke::rounded_rect
                let shapes = Stroke::rounded_rect(sr, 4.0);
                frame.stroke(
                    &shapes,
                    1.0,
                    1.0,
                    (0, 0),
                    DRAFT_BBOX,
                    clip,
                    &mut VectorScratch::default(),
                );
            } else {
                // Wrap at `wrap` points (scaled to screen) to match the
                // in-canvas editor; the `bounds()` line count is only an
                // approximation of the wrapped height.
                let font = Font::proportional(11.0 * zoom.max(0.8));
                // Frame::text doesn't support wrapping directly; we'd need to
                // measure and split lines. For now, draw as single line at
                // the anchor position.
                frame.text(font, (sa.x, sa.y), text.as_str(), stroke_c, clip);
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
            frame.stroke(
                &[Stroke::Line(sta.x, sta.y, sr.center().x, sr.center().y)],
                stroke_w,
                1.0,
                (0, 0),
                stroke_c,
                clip,
                &mut VectorScratch::default(),
            );
            if fill_c.a() > 0 {
                frame.rounded_rect(sr, 8.0, fill_c, clip, None, None);
            }
            // rounded_rect_stroke using Stroke::rounded_rect
            let shapes = Stroke::rounded_rect(sr, 8.0);
            frame.stroke(
                &shapes,
                stroke_w,
                1.0,
                (0, 0),
                stroke_c,
                clip,
                &mut VectorScratch::default(),
            );
            frame.text(
                Font::proportional(10.0 * zoom.max(0.7)),
                (sr.min.x, sr.min.y),
                text,
                stroke_c,
                clip,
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
            frame.stroke(
                &[
                    Stroke::Line(sv.x, sv.y, sa.x, sa.y),
                    Stroke::Line(sv.x, sv.y, sb.x, sb.y),
                ],
                stroke_w,
                1.0,
                (0, 0),
                stroke_c,
                clip,
                &mut VectorScratch::default(),
            );
            // The angle value is the markup's measurement label, so it obeys
            // the same "show measurements" preference as the overlay badges.
            if show_measurements {
                let ang = format!("{:.0}°", angle_degrees(*a, *vertex, *b));
                frame.text(
                    Font::proportional(9.0 * zoom.max(0.7)),
                    (sv.x + 4.0, sv.y + 4.0),
                    &ang,
                    stroke_c,
                    clip,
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
            // circle using Stroke::Circle
            frame.stroke(
                &[Stroke::Circle(sa.x, sa.y, 10.0 * zoom.max(0.7))],
                1.0,
                1.0,
                (0, 0),
                Color::from_rgb(30, 30, 36),
                clip,
                &mut VectorScratch::default(),
            );
            // The dot stays visible; its number is the count measurement, so
            // it is hidden with the other measurement labels.
            if show_measurements {
                frame.text(
                    Font::proportional(10.0 * zoom.max(0.7)),
                    (sa.x, sa.y),
                    &number.to_string(),
                    Color::WHITE,
                    clip,
                );
            }
        }
    }

    // Stamp preset glyph (spec F-111): centred, colour-matched, shrink-to-fit.
    if m.kind == MarkupKind::Stamp {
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
            if sr.w >= 12.0 && sr.h >= 12.0 {
                let color = to_color(preset.color());
                match preset {
                    StampPreset::Check => {
                        // Drawn as strokes: the check glyph is not covered by the
                        // bundled fonts and would render as tofu on a bare system.
                        let c = sr.center();
                        let s = sr.w.min(sr.h) * 0.5;
                        let stroke_w = stroke_w.max(1.5);
                        let stroke = Stroke::new(stroke_w, color);
                        let shapes = vec![
                            Stroke::Line(
                                c.x - s * 0.45,
                                c.y + s * 0.05,
                                c.x - s * 0.1,
                                c.y + s * 0.35,
                            ),
                            Stroke::Line(
                                c.x - s * 0.1,
                                c.y + s * 0.35,
                                c.x + s * 0.45,
                                c.y - s * 0.35,
                            ),
                        ];
                        frame.stroke(
                            &shapes,
                            stroke_w,
                            1.0,
                            (0, 0),
                            color,
                            clip,
                            &mut VectorScratch::default(),
                        );
                    }
                    StampPreset::Cross => {
                        // Drawn as strokes: the cross glyph is not covered by the
                        // bundled fonts and would render as tofu on a bare system.
                        let c = sr.center();
                        let s = sr.w.min(sr.h) * 0.5;
                        let stroke_w = stroke_w.max(1.5);
                        let stroke = Stroke::new(stroke_w, color);
                        let shapes = vec![
                            Stroke::Line(
                                c.x - s * 0.35,
                                c.y - s * 0.35,
                                c.x + s * 0.35,
                                c.y + s * 0.35,
                            ),
                            Stroke::Line(
                                c.x - s * 0.35,
                                c.y + s * 0.35,
                                c.x + s * 0.35,
                                c.y - s * 0.35,
                            ),
                        ];
                        frame.stroke(
                            &shapes,
                            stroke_w,
                            1.0,
                            (0, 0),
                            color,
                            clip,
                            &mut VectorScratch::default(),
                        );
                    }
                    _ => {
                        let glyph = preset.glyph();
                        let mut font_size = (sr.h * 0.4).clamp(8.0, 64.0);
                        for _ in 0..8 {
                            let fid = Font::proportional(font_size);
                            let g_width = frame.measure(fid, &glyph.to_string());
                            if g_width <= sr.w * 0.9 || font_size <= 6.0 {
                                break;
                            }
                            font_size *= 0.85;
                        }
                        let fid = Font::proportional(font_size);
                        let g_width = frame.measure(fid, &glyph.to_string());
                        let g_height = fid.size();
                        let pos = Point::new(
                            sr.center().x - g_width * 0.5,
                            sr.center().y - g_height * 0.5,
                        );
                        frame.text(fid, (pos.x, pos.y), &glyph.to_string(), color, clip);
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
        let dot = Point::new(b.right() + 4.0, b.top() - 4.0);
        // circle using Stroke::Circle
        frame.stroke(
            &[Stroke::Circle(dot.x, dot.y, 5.0 * zoom.max(0.7))],
            1.0,
            1.0,
            (0, 0),
            to_color(m.status.color()),
            clip,
            &mut VectorScratch::default(),
        );
    }
}

/// Paint the canvas content. Called from `App::paint`.
pub(crate) fn paint_canvas(
    frame: &mut Frame<'_>,
    rect: Rect,
    project: &Project,
    ui_state: &UiState,
    page_textures: &HashMap<String, Bitmap>,
    failed_page_textures: &HashSet<String>,
    bg_error: &Option<String>,
    is_export: bool,
    show_minimap: bool,
) {
    let clip = rect;

    // Clamp the displayed page defensively; never panic on an out-of-range index.
    let Some(doc) = project.active() else {
        return;
    };
    let count = doc.page_count();
    if count == 0 {
        return;
    }
    let page_index = ui_state.current_page.min(count - 1);
    let Some(page) = doc.pages.get(page_index).copied() else {
        return;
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
    let has_pdf = source_pdf.as_ref().is_some_and(|p| !p.is_empty());

    // Paint the PDF page as a background texture when available.
    let mut painted_texture = false;
    if let Some(pdf_path) = source_pdf {
        let max_width = crate::data::pdf::MAX_RENDER_WIDTH_PX;
        let min_width = ((page.width * 2.0).round() as u32).max(64).min(max_width);
        let desired = (page_rect.w * 1.25).round() as u32;
        let clamped = desired.clamp(min_width, max_width);
        let target_width = (clamped.div_ceil(256) * 256).min(max_width);
        let page_no = page.index;
        let attempt_key = format!("{pdf_path}:{page_no}:{target_width}");

        if failed_page_textures.contains(&attempt_key) {
            // Already poisoned; nothing to paint here (white fill below).
        } else if let Some(bitmap) = page_textures.get(&attempt_key) {
            let turns = crate::ui::canvas_geom::quarter_turns(page.rotation);
            let (w, h) = bitmap.size();
            if turns == 0 {
                frame.pixels_scaled(page_rect, w, h, bitmap.rgba(), clip);
            } else {
                // For rotated pages, we'd need to rotate the bitmap or use a mesh.
                // Fallback: draw unrotated for now.
                frame.pixels_scaled(page_rect, w, h, bitmap.rgba(), clip);
            }
            painted_texture = true;
        }
    }
    if !painted_texture {
        frame.rounded_rect(page_rect, 12.0, PAGE_BG, clip, None, None);
    }
    if !is_export {
        // rounded_rect_stroke using Stroke::rounded_rect
        let shapes = Stroke::rounded_rect(page_rect, 12.0);
        frame.stroke(
            &shapes,
            1.0,
            1.0,
            (0, 0),
            PAGE_BORDER,
            clip,
            &mut VectorScratch::default(),
        );
    }

    // Canvas grid (F-405) and rulers (F-406). Both are guides: they are painted
    // before the markups so they always sit under the content.
    if !is_export && page.rotation.rem_euclid(360) == 0 {
        draw_grid(
            frame,
            page.bounds(),
            ui_state.grid,
            ui_state.pan,
            ui_state.zoom,
            origin,
            clip,
        );
        draw_rulers(
            frame,
            page_rect,
            page.bounds(),
            ui_state.pan,
            ui_state.zoom,
            origin,
            &page.scale,
            clip,
        );
    }

    // First-run empty state (UI audit P0-2): a project with no imported PDF
    // and nothing drawn yet teaches the next step instead of showing a blank
    // page. The card sits on the always-paper-white page, so its ink is a
    // fixed dark paper ink (matching the theme's light-text value) rather
    // than a theme-following colour that would vanish on the white sheet.
    if !is_export && !has_pdf && project.active().is_some_and(|d| d.markups.is_empty()) {
        let card = Rect::from_center_size(page_rect.center(), Vec2::new(300.0, 132.0));
        frame.rounded_rect(card, 8.0, CARD_BG, clip, None, None);
        frame.rounded_rect_stroke(card, 8.0, Stroke::new(1.0, PAGE_BORDER), clip);
        let paper_ink = PAGE_INK;
        let muted_ink = PAGE_INK_MUTED;
        let font_large = Font::proportional(TEXT_SIZE_LARGE);
        let font_small = Font::proportional(TEXT_SIZE_BODY_SMALL);
        frame.text(
            font_large,
            (card.center().x - 100.0, card.top() + 22.0),
            "Import a PDF to begin",
            paper_ink,
            clip,
        );
        frame.text(
            font_small,
            (card.center().x - 140.0, card.top() + 46.0),
            "Drag a PDF file here, or use the button below.\nMarkups are stored separately — the PDF is never modified.",
            muted_ink,
            clip,
        );
        // Note: Button would need to be handled in ui(), not in paint.
    }

    // Render markups in paint order (layer-major, then vector order).
    let paint_order: Vec<&crate::domain::Markup> = project
        .active()
        .map(|doc| doc.markups_in_paint_order(page.index).into_iter().collect())
        .unwrap_or_default();
    for m in &paint_order {
        draw_markup(
            frame,
            origin,
            pan,
            zoom,
            m,
            project.settings.show_measurements,
            &page,
            clip,
        );
    }

    // Bates numbering overlay (spec F-804/F-805): a ghosted preview on the live
    // canvas, solid in the exported page image / print (both reuse this path
    // with `is_export = true`).
    draw_bates_overlay(
        frame,
        origin,
        pan,
        zoom,
        &page,
        &project.settings.bates,
        is_export,
        clip,
    );

    // Render selection. Handles are not drawn for a selected markup whose
    // layer has since been hidden: it cannot be picked or moved any more, and
    // the selection itself is kept.
    if let Some(doc) = project.active() {
        let selected_ids: Vec<Uuid> = ui_state.selected.iter().copied().collect();
        for id in selected_ids {
            if let Some(m) = doc.find_markup(id) {
                if doc.is_markup_visible(m) {
                    draw_selection(
                        frame,
                        origin,
                        pan,
                        zoom,
                        m,
                        page.width,
                        page.height,
                        page.rotation,
                        clip,
                    );
                }
            }
        }
    }

    // Measurement labels on canvas.
    if project.settings.show_measurements {
        let unit = page.scale.unit;
        for m in &paint_order {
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
                draw_measure_badge(frame, anchor, label, clip);
            }
        }
        if let Some(doc) = project.active() {
            let total = count_markers_on_page(&doc.markups, page.index);
            if total > 0 {
                let anchor = page_rect.min + Vec2::new(8.0, 8.0);
                draw_measure_badge(frame, anchor, count_total_label(total), clip);
            }
        }
    }

    // Floating comment popover for a selected note pin (spec F-103). Rendered
    // above all markups; clicking empty canvas space closes it.
    // Note: Popover is UI, not paint. Handled in interaction code.

    // Draw minimap overlay in corner of canvas
    if show_minimap && !is_export {
        if let Some(doc) = project.active() {
            if let Some(page) = doc.pages.get(ui_state.current_page) {
                let page_bounds = page.bounds();
                let viewport_rect = rect;
                draw_minimap(
                    frame,
                    page_bounds,
                    viewport_rect,
                    zoom,
                    rect.size(),
                    origin,
                    pan,
                    clip,
                );
            }
        }
    }
}

/// Handle canvas interactions. Called from `ui()` with the custom area response.
pub(crate) fn handle_canvas_interactions(
    ui: &mut cpui::Ui,
    response: Response,
    project: &mut Project,
    ui_state: &mut UiState,
    draw_state: &mut DrawState,
    last_page_pos: &mut Option<Pt>,
    page_textures: &mut HashMap<String, Bitmap>,
    failed_page_textures: &mut HashSet<String>,
    bg_error: &mut Option<String>,
    canvas_bg_pending: &mut HashSet<String>,
    is_export: bool,
) -> bool {
    let mut mutated = false;

    // Switching tools abandons whatever draft was in progress: a multi-point
    // path/angle must not survive (and later commit) under a different tool.
    // Discarded without a snapshot, since nothing was committed.
    if ui_state.active_tool != ui_state.last_tool {
        *draw_state = DrawState::Idle;
        ui_state.last_tool = ui_state.active_tool;
    }

    // Get page info for coordinate transforms
    let Some(doc) = project.active() else {
        return false;
    };
    let count = doc.page_count();
    if count == 0 {
        return false;
    }
    if ui_state.current_page >= count {
        ui_state.current_page = count - 1;
    }
    let page = match doc.pages.get(ui_state.current_page).copied() {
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
    let has_pdf = source_pdf.as_ref().is_some_and(|p| !p.is_empty());

    // Pointer position in page space.
    let raw_pos = response
        .hover_pos()
        .map(|h| to_page_rotated(h, pan, zoom, origin, page.width, page.height, page.rotation));
    let modifiers = ui.ctx().input(|i| i.modifiers);
    let shift_held = modifiers.shift;
    let ctrl_held = modifiers.ctrl;
    let page_pos = raw_pos.map(|p| if ctrl_held { p } else { ui_state.grid.snap(p) });
    *last_page_pos = raw_pos;

    // Pan state.
    let space_held = ui.ctx().input(|i| i.key_down(cpui::Key::Space));
    if space_held {
        ui.ctx().set_cursor_icon(cpui::CursorIcon::Grab);
    }

    // Wheel navigation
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

    // Cursor affordances
    if response.hovered() && !space_held {
        let hover_icon = if ui_state.text_edit.is_some() {
            cpui::CursorIcon::Text
        } else if ui_state.active_tool != Tool::Select {
            cpui::CursorIcon::Crosshair
        } else {
            let mut icon = cpui::CursorIcon::Default;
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
                            Corner::TopLeft | Corner::BottomRight => cpui::CursorIcon::ResizeNwSe,
                            Corner::TopRight | Corner::BottomLeft => cpui::CursorIcon::ResizeNeSw,
                        };
                    }
                }
                if icon == cpui::CursorIcon::Default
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
                    icon = cpui::CursorIcon::Move;
                }
            }
            icon
        };
        ui.ctx().set_cursor_icon(hover_icon);
    }

    let panning = space_held || response.dragged_by(cpui::PointerButton::Middle);

    // Pan via middle-button or Space+primary drag.
    if panning && response.dragged() {
        let delta = response.drag_delta();
        if delta != Vec2::ZERO {
            ui_state.pan += delta;
        }
        *draw_state = DrawState::Idle;
        ui_state.draw_cancelled = true;
    }

    // Cancel in-progress draw if Space pressed mid-drag.
    if space_held && !matches!(*draw_state, DrawState::Idle) {
        *draw_state = DrawState::Idle;
        ui_state.draw_cancelled = true;
    }

    // Calibration rubber-band
    if let Some(pp) = page_pos {
        if let DrawState::Calibrate { end, .. } = &mut *draw_state {
            *end = pp;
        }
    }

    // Preview for in-progress draw.
    // Note: Preview drawing should happen in paint_canvas, not here.
    // We'd need to pass draw_state to paint_canvas.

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

    // Click handling.
    if ui_state.text_edit.is_none() && response.clicked_by(cpui::PointerButton::Primary) && !panning
    {
        let modifiers = ui.ctx().input(|i| i.modifiers);
        let shift = modifiers.shift;
        if let Some(pp) = page_pos {
            if ui_state.active_tool == Tool::Select {
                match pick_markup_id(
                    project,
                    page.index,
                    raw_pos.unwrap_or(pp),
                    hit_tolerance_page(zoom),
                ) {
                    Some(id) => {
                        if shift {
                            if ui_state.selected.contains(&id) {
                                ui_state.selected.remove(&id);
                                ui_state.set_status(
                                    StatusKind::Info,
                                    format!("Selected {} markup(s)", ui_state.selected.len()),
                                );
                            } else {
                                ui_state.selected.insert(id);
                                ui_state.set_status(
                                    StatusKind::Info,
                                    format!("Selected {} markup(s)", ui_state.selected.len()),
                                );
                            }
                        } else {
                            ui_state.selected.clear();
                            ui_state.selected.insert(id);
                            ui_state.set_status(StatusKind::Info, "Selected 1 markup");
                        }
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
                                        StatusKind::Warning,
                                        "Locked layer — edits disabled",
                                    );
                                } else if !visible {
                                } else {
                                    ui_state.text_edit = Some(TextEditState {
                                        id,
                                        original: original.clone(),
                                        text: original,
                                        focus_requested: false,
                                    });
                                    ui_state.set_status(StatusKind::Info, "Editing text");
                                }
                            }
                        }
                    }
                    None => {
                        if !shift {
                            ui_state.selected.clear();
                            ui_state.note_popover = None;
                        }
                    }
                }
                if response.drag_started()
                    && ui_state.text_edit.is_none()
                    && ui_state.marquee_start.is_none()
                    && pick_markup_id(
                        project,
                        page.index,
                        raw_pos.unwrap_or(pp),
                        hit_tolerance_page(zoom),
                    )
                    .is_none()
                {
                    ui_state.marquee_start = Some(response.hover_pos().unwrap_or(Point::ZERO));
                }
                if ui_state.marquee_start.is_some() && response.drag_stopped() {
                    let start = ui_state.marquee_start.take().unwrap();
                    let end = response.interact_pointer_pos().unwrap_or(start);
                    let rect = Rect::from_two_pos(start, end);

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
                    if n > 0 {
                        ui_state.set_status(
                            StatusKind::Info,
                            format!("Selected {} markup{}", n, if n == 1 { "" } else { "s" }),
                        );
                    } else {
                        ui_state.set_status(StatusKind::Info, "Nothing selected");
                    }
                }
            } else if let Some(kind) = ui_state.active_tool.to_kind() {
                let duplicate = if matches!(*draw_state, DrawState::Idle) {
                    drawing_placement(ui_state, kind, pp)
                } else {
                    None
                };
                if let Some((preset, geometry)) = duplicate {
                    if creation_allowed(project, ui_state) {
                        let author = project.settings.author.clone();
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
                        if !preset.subject.is_empty() {
                            m.subject = preset.subject.clone();
                        }
                        m.status = preset.status;
                        let m = finish_markup(m, ui_state);
                        if let Some(doc) = project.active_mut() {
                            crate::ui::tool_chest::record_recent(ui_state, &m);
                            doc.add_markup(m);
                        }
                        mutated = true;
                    }
                } else if is_path_kind(kind) {
                    let closed = path_closed(kind);
                    if response.double_clicked() {
                        let commit_points = match &*draw_state {
                            DrawState::Path { points, .. } => points.clone(),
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
                                ui_state,
                            );
                            if let Some(doc) = project.active_mut() {
                                crate::ui::tool_chest::record_recent(ui_state, &m);
                                doc.add_markup(m);
                            }
                            ui_state
                                .set_status(StatusKind::Success, format!("Added {}", kind.label()));
                            mutated = true;
                        }
                        *draw_state = DrawState::Idle;
                    } else {
                        match draw_state {
                            DrawState::Path { points, .. } => {
                                points.push(pp);
                            }
                            _ if !creation_allowed(project, ui_state) => {}
                            _ => {
                                *draw_state = DrawState::Path {
                                    points: vec![pp],
                                    kind,
                                    closed,
                                };
                            }
                        }
                    }
                } else if kind == MarkupKind::MeasureAngle {
                    match draw_state {
                        DrawState::Angle {
                            a,
                            vertex: Some(_v),
                            ..
                        } => {
                            let a_pt = *a;
                            let vertex_pt = *_v;
                            let b_pt = pp;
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
                                    ui_state,
                                );
                                if let Some(doc) = project.active_mut() {
                                    crate::ui::tool_chest::record_recent(ui_state, &m);
                                    doc.add_markup(m);
                                }
                                ui_state.set_status(
                                    StatusKind::Success,
                                    format!("Added {}", kind.label()),
                                );
                                mutated = true;
                            }
                            *draw_state = DrawState::Idle;
                        }
                        DrawState::Angle { vertex, .. } => {
                            *vertex = Some(pp);
                        }
                        _ => {
                            if creation_allowed(project, ui_state) {
                                *draw_state = DrawState::Angle {
                                    a: pp,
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
                            let number = match project.active() {
                                Some(doc) => next_count_number(&doc.markups, page.index),
                                None => 1,
                            };
                            MarkupGeometry::Count { at: pp, number }
                        }
                        MarkupKind::Ink => MarkupGeometry::Ink {
                            strokes: vec![vec![pp]],
                        },
                        _ => MarkupGeometry::Bounds(DRect::new(pp.x, pp.y, 40.0 * inv, 24.0 * inv)),
                    };
                    let m = finish_markup(Markup::new(page.index, kind, geom, author), ui_state);
                    let new_id = m.id;
                    let is_text = matches!(kind, MarkupKind::Text | MarkupKind::Callout);
                    if let Some(doc) = project.active_mut() {
                        crate::ui::tool_chest::record_recent(ui_state, &m);
                        doc.add_markup(m);
                    }
                    ui_state.set_status(StatusKind::Success, format!("Added {}", kind.label()));
                    mutated = true;
                    if is_text {
                        ui_state.text_edit = Some(TextEditState {
                            id: new_id,
                            original: String::new(),
                            text: String::new(),
                            focus_requested: false,
                        });
                        ui_state.set_status(StatusKind::Info, "Editing text");
                    }
                    if kind == MarkupKind::Note {
                        ui_state.note_popover = Some(new_id);
                        ui_state.note_draft.clear();
                        ui_state.set_status(StatusKind::Success, "Note added — add a comment");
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
                        DrawState::Calibrate {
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
                            *draw_state = DrawState::Idle;
                            ui_state.set_status(
                                StatusKind::Warning,
                                "Calibration cancelled — segment too short",
                            );
                        } else {
                            let measured = page.scale.points_to_units(f64::from(len));
                            ui_state.calibration = Some(super::app::CalibrationDialog {
                                page: ui_state.current_page,
                                segment_points: f64::from(len),
                                real_units: measured.max(f64::EPSILON),
                                unit: page.scale.unit,
                            });
                            *draw_state = DrawState::Idle;
                            ui_state.set_status(
                                StatusKind::Info,
                                "Calibrating — enter the real distance",
                            );
                        }
                    } else {
                        // First click anchors the known-distance segment.
                        *draw_state = DrawState::Calibrate {
                            start: Some(pp),
                            end: pp,
                        };
                        ui_state.set_status(
                            StatusKind::Info,
                            "Calibrate: click the second point of the known distance",
                        );
                    }
                }
            }
        }
    }

    // Text edit commit handling
    if ui_state.text_edit.is_some() {
        let edit_id = ui_state.text_edit.as_ref().unwrap().id;
        let sr = project
            .active()
            .and_then(|doc| doc.find_markup(edit_id))
            .map(|m| match &m.geometry {
                MarkupGeometry::Text { at, wrap, text } => {
                    let lines = (text.lines().count().max(1)) as f32;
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
        if let Some(_sr) = sr {
            // In cpui, text editing is done via custom_area with ime, not via put
            // This is a placeholder - actual implementation would use ui.custom_area with ime
            if response.lost_focus() {
                if commit_text_edit(ui_state, project) {
                    mutated = true;
                }
            }
        } else {
            ui_state.text_edit = None;
        }
    }

    // Note popover handling
    if let Some(note_id) = ui_state.note_popover {
        // Popover is UI, handled in ui() not paint
        // This is a placeholder
    }

    // Context menu (spec F-603). Attached only when no multi-point draft is in
    // progress: a right-click during a draft commits that draft (below) rather
    // than opening the menu.
    if matches!(*draw_state, DrawState::Idle) {
        response.context_menu(|ui| {
            super::menu::draw_editor_context_menu(ui, ui_state, project);
        });
    }

    // Right-click commits an in-progress multi-point sequence.
    if response.clicked_by(cpui::PointerButton::Secondary) && !panning {
        match draw_state {
            DrawState::Path {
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
                    let m = finish_markup(Markup::new(page.index, *kind, geom, author), ui_state);
                    if let Some(doc) = project.active_mut() {
                        crate::ui::tool_chest::record_recent(ui_state, &m);
                        doc.add_markup(m);
                    }
                    ui_state.set_status(StatusKind::Success, format!("Added {}", kind.label()));
                    mutated = true;
                }
                *draw_state = DrawState::Idle;
            }
            DrawState::Angle {
                a,
                vertex: Some(v),
                kind,
            } => {
                let kind = *kind;
                if let Some(pp) = page_pos {
                    let distinct = a != v && pp != *v && *a != pp;
                    if distinct {
                        let author = project.settings.author.clone();
                        let geom = MarkupGeometry::Angle {
                            a: *a,
                            vertex: *v,
                            b: pp,
                        };
                        let m =
                            finish_markup(Markup::new(page.index, kind, geom, author), ui_state);
                        if let Some(doc) = project.active_mut() {
                            crate::ui::tool_chest::record_recent(ui_state, &m);
                            doc.add_markup(m);
                        }
                        ui_state.set_status(StatusKind::Success, format!("Added {}", kind.label()));
                        mutated = true;
                    }
                }
                *draw_state = DrawState::Idle;
            }
            DrawState::Calibrate { .. } => {
                *draw_state = DrawState::Idle;
                ui_state.set_status(StatusKind::Info, "Calibration cancelled");
            }
            _ => {}
        }
    }

    // Enter commits an in-progress multi-point sequence — but not while a text
    // field has focus (Enter there belongs to the widget, not the canvas).
    let enter_pressed = ui.ctx().input(|i| i.key_pressed(cpui::Key::Enter));
    let keyboard_taken = ui.ctx().input(|i| i.text_edit_focused);
    if enter_pressed && !keyboard_taken && !panning {
        match draw_state {
            DrawState::Path {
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
                    let m = finish_markup(Markup::new(page.index, *kind, geom, author), ui_state);
                    if let Some(doc) = project.active_mut() {
                        crate::ui::tool_chest::record_recent(ui_state, &m);
                        doc.add_markup(m);
                    }
                    ui_state.set_status(StatusKind::Success, format!("Added {}", kind.label()));
                    mutated = true;
                }
                *draw_state = DrawState::Idle;
            }
            DrawState::Angle {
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
                        let m =
                            finish_markup(Markup::new(page.index, kind, geom, author), ui_state);
                        if let Some(doc) = project.active_mut() {
                            crate::ui::tool_chest::record_recent(ui_state, &m);
                            doc.add_markup(m);
                        }
                        ui_state.set_status(StatusKind::Success, format!("Added {}", kind.label()));
                        mutated = true;
                    }
                }
                *draw_state = DrawState::Idle;
            }
            _ => {}
        }
    }

    // Marquee selection overlay: draw while dragging on empty canvas.
    // Note: This is a paint-time thing, would need to be handled in paint_canvas
    // by passing marquee state.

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
    if !panning
        && !matches!(ui_state.active_tool, Tool::Select | Tool::Calibrate)
        && !multi_tool
        && ui_state.text_edit.is_none()
    {
        if response.drag_started() || response.drag_stopped() {
            ui_state.draw_cancelled = false;
        }

        if response.dragged() {
            if matches!(*draw_state, DrawState::Idle)
                && !ui_state.draw_cancelled
                && creation_allowed(project, ui_state)
            {
                if let Some(pp) = page_pos {
                    if let Some(kind) = ui_state.active_tool.to_kind() {
                        match kind {
                            MarkupKind::Ink => {
                                *draw_state = DrawState::Ink {
                                    strokes: Vec::new(),
                                    current: vec![pp],
                                };
                            }
                            MarkupKind::Line
                            | MarkupKind::Arrow
                            | MarkupKind::MeasureLength
                            | MarkupKind::MeasureDiameter
                            | MarkupKind::MeasureRadius => {
                                *draw_state = DrawState::Segment {
                                    start: pp,
                                    end: pp,
                                    kind,
                                };
                            }
                            MarkupKind::Highlight
                            | MarkupKind::Strikeout
                            | MarkupKind::Underline
                            | MarkupKind::Squiggly => {
                                *draw_state = DrawState::TextRange { start: pp, end: pp };
                            }
                            _ => {
                                *draw_state = DrawState::Bounds {
                                    start: pp,
                                    end: pp,
                                    kind,
                                };
                            }
                        }
                    }
                }
            }
            if let Some(pp) = page_pos {
                match draw_state {
                    DrawState::Bounds { start, end, kind } => {
                        let start = *start;
                        let kind = *kind;
                        if shift_held && matches!(kind, MarkupKind::Rectangle | MarkupKind::Ellipse)
                        {
                            *end = constrain_bounds_to_square(start, pp);
                        } else {
                            *end = pp;
                        }
                    }
                    DrawState::Segment { start, end, kind } => {
                        let start = *start;
                        let kind = *kind;
                        if shift_held && matches!(kind, MarkupKind::Line | MarkupKind::Arrow) {
                            *end = constrain_segment_to_angle(start, pp);
                        } else {
                            *end = pp;
                        }
                    }
                    DrawState::TextRange { end, .. } => {
                        *end = pp;
                    }
                    DrawState::Ink { current, .. } => {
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
            if ui_state.active_tool.to_kind().is_some() {
                let author = project.settings.author.clone();
                match std::mem::replace(draw_state, DrawState::Idle) {
                    DrawState::Bounds { start, end, kind } => {
                        let r = DRect::from_corners(start, end);
                        if r.w.abs() < 1.0 || r.h.abs() < 1.0 {
                        } else {
                            let geom = match kind {
                                MarkupKind::Text => MarkupGeometry::Text {
                                    at: Pt::new(r.x, r.y),
                                    wrap: r.w,
                                    text: String::new(),
                                },
                                MarkupKind::Callout => MarkupGeometry::Callout {
                                    rect: r,
                                    tail: start,
                                    text: String::new(),
                                },
                                _ => MarkupGeometry::Bounds(r),
                            };
                            let m = finish_markup(
                                Markup::new(page.index, kind, geom, author),
                                ui_state,
                            );
                            let new_id = m.id;
                            let is_text = matches!(kind, MarkupKind::Text | MarkupKind::Callout);
                            if let Some(doc) = project.active_mut() {
                                crate::ui::tool_chest::record_recent(ui_state, &m);
                                doc.add_markup(m);
                            }
                            ui_state
                                .set_status(StatusKind::Success, format!("Added {}", kind.label()));
                            mutated = true;
                            if is_text {
                                ui_state.text_edit = Some(TextEditState {
                                    id: new_id,
                                    original: String::new(),
                                    text: String::new(),
                                    focus_requested: false,
                                });
                                ui_state.set_status(StatusKind::Info, "Editing text");
                            }
                            if kind == MarkupKind::Note {
                                ui_state.note_popover = Some(new_id);
                                ui_state.note_draft.clear();
                                ui_state
                                    .set_status(StatusKind::Success, "Note added — add a comment");
                            }
                        }
                    }
                    DrawState::Segment { start, end, kind } => {
                        if start.distance(end) < 1.0 {
                        } else {
                            let geom = MarkupGeometry::Segment { a: start, b: end };
                            let m = finish_markup(
                                Markup::new(page.index, kind, geom, author),
                                ui_state,
                            );
                            if let Some(doc) = project.active_mut() {
                                crate::ui::tool_chest::record_recent(ui_state, &m);
                                doc.add_markup(m);
                            }
                            ui_state
                                .set_status(StatusKind::Success, format!("Added {}", kind.label()));
                            mutated = true;
                        }
                    }
                    DrawState::TextRange { start, end } => {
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
                        let m =
                            finish_markup(Markup::new(page.index, kind, geom, author), ui_state);
                        if let Some(doc) = project.active_mut() {
                            crate::ui::tool_chest::record_recent(ui_state, &m);
                            doc.add_markup(m);
                        }
                        ui_state.set_status(StatusKind::Success, format!("Added {}", kind.label()));
                        mutated = true;
                    }
                    DrawState::Ink {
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
                                ui_state,
                            );
                            if let Some(doc) = project.active_mut() {
                                crate::ui::tool_chest::record_recent(ui_state, &m);
                                doc.add_markup(m);
                            }
                            ui_state.set_status(StatusKind::Success, "Added Ink");
                            mutated = true;
                        }
                    }
                    other => {
                        *draw_state = other;
                    }
                }
            }
            *draw_state = DrawState::Idle;
        }
    }

    // If an edit just started, silently drop any in-progress move/resize drag
    // so no stray snapshot is pushed for this gesture.
    if ui_state.text_edit.is_some() {
        ui_state.move_selection = false;
        ui_state.move_changed = false;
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
            if response.drag_stopped() {
                ui_state.resize_corner = None;
                mutated |= ui_state.resize_changed;
                ui_state.resize_changed = false;
            }
        } else if let Some(index) = ui_state.resize_point {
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
            if response.drag_stopped() {
                ui_state.resize_point = None;
                mutated |= ui_state.resize_changed;
                ui_state.resize_changed = false;
            }
        }
    }

    // Drag to move the selection (when not drawing/panning).
    if !panning && matches!(ui_state.active_tool, Tool::Select) && ui_state.text_edit.is_none() {
        if response.drag_started() {
            let picked = raw_pos.and_then(|pp| {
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
                    } else {
                        ui_state.selected.clear();
                        ui_state.selected.insert(id);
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
            ui_state.move_changed = false;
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
            if response.drag_stopped() {
                ui_state.move_selection = false;
                mutated |= ui_state.move_changed;
                ui_state.move_changed = false;
            }
        }
    }

    // Cancel a freshly created empty text edit on Escape without leaving an
    // empty markup behind.
    if ui.ctx().input(|i| i.key_pressed(cpui::Key::Escape)) && ui_state.text_edit.is_some() {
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
            ui_state.set_status(StatusKind::Info, "Text edit cancelled");
        }
    }

    // Minimap is drawn in paint_canvas

    mutated
}

/// Commit a pending in-canvas text edit (if any) using focus-loss semantics.
/// Returns `true` when the text actually changed and was written back.
pub(crate) fn commit_text_edit(ui_state: &mut UiState, project: &mut Project) -> bool {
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
        ui_state.set_status(StatusKind::Success, "Text updated");
    }
    let fresh_empty = original.is_empty() && !changed;
    if fresh_empty {
        if let Some(doc) = project.active_mut() {
            doc.remove_markup(id);
            doc.touch();
        }
        ui_state.set_status(StatusKind::Info, "Text edit cancelled");
    }
    ui_state.text_edit = None;
    if fresh_empty {
        true
    } else {
        changed && editable
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ui::app::UiState;

    #[test]
    fn hit_tolerance_scales_with_zoom() {
        assert!((hit_tolerance_page(1.0) - 6.0).abs() < 1e-6);
        assert!((hit_tolerance_page(2.0) - 3.0).abs() < 1e-6);
    }

    #[test]
    fn text_anchor_drag_is_glyph_tight() {
        let mut glyphs = Vec::new();
        for (i, ch) in "hello".chars().enumerate() {
            glyphs.push(GlyphBox::new(
                ch,
                DRect::new(i as f32 * 10.0, 0.0, 10.0, 12.0),
            ));
        }
        let line = GlyphLine::new(glyphs, 12.0);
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
        assert_eq!(
            point_handle_at(
                &m,
                Point::new(0.0, 0.0),
                Point::ZERO,
                Vec2::ZERO,
                1.0,
                &page
            ),
            Some(0)
        );
        assert_eq!(
            point_handle_at(
                &m,
                Point::new(100.0, 100.0),
                Point::ZERO,
                Vec2::ZERO,
                1.0,
                &page
            ),
            Some(1)
        );
        assert_eq!(
            point_handle_at(
                &m,
                Point::new(50.0, 50.0),
                Point::ZERO,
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

        assert_eq!(
            constrain_segment_to_angle(start, Pt::new(100.0, 0.0)),
            Pt::new(100.0, 0.0)
        );
        assert_eq!(
            constrain_segment_to_angle(start, Pt::new(0.0, 100.0)),
            Pt::new(0.0, 100.0)
        );

        assert_eq!(
            constrain_segment_to_angle(start, Pt::new(100.0, 100.0)),
            Pt::new(100.0, 100.0)
        );

        let shallow = constrain_segment_to_angle(start, Pt::new(100.0, 30.0));
        let dist = (100.0_f32).hypot(30.0);
        assert!((shallow.x - dist).abs() < 0.01);
        assert!(shallow.y.abs() < 0.01);

        let mid = constrain_segment_to_angle(start, Pt::new(100.0, 60.0));
        let dist = (100.0_f32).hypot(60.0);
        let expect = dist / 2.0_f32.sqrt();
        assert!((mid.x - expect).abs() < 0.01);
        assert!((mid.y - expect).abs() < 0.01);

        assert_eq!(
            constrain_segment_to_angle(start, Pt::new(0.0, 0.0)),
            Pt::new(0.0, 0.0)
        );
    }

    #[test]
    fn constrain_bounds_to_square_makes_sides_equal() {
        let start = Pt::new(0.0, 0.0);

        assert_eq!(
            constrain_bounds_to_square(start, Pt::new(100.0, 50.0)),
            Pt::new(100.0, 100.0)
        );

        assert_eq!(
            constrain_bounds_to_square(start, Pt::new(50.0, 100.0)),
            Pt::new(100.0, 100.0)
        );

        assert_eq!(
            constrain_bounds_to_square(start, Pt::new(-100.0, -50.0)),
            Pt::new(-100.0, -100.0)
        );

        assert_eq!(
            constrain_bounds_to_square(Pt::new(10.0, 10.0), Pt::new(60.0, 20.0)),
            Pt::new(60.0, 60.0)
        );

        assert_eq!(
            constrain_bounds_to_square(start, Pt::new(0.0, 0.0)),
            Pt::new(0.0, 0.0)
        );
    }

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
        assert_eq!(
            placed,
            MarkupGeometry::Bounds(DRect::new(310.0, 410.0, 40.0, 24.0))
        );
    }

    #[test]
    fn placed_geometry_offsets_every_variant_from_its_own_bounds() {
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

        assert!(drawing_placement(&ui_state, MarkupKind::Rectangle, at).is_none());

        ui_state.pending_style_preset = Some(preset.without_geometry());
        assert!(drawing_placement(&ui_state, MarkupKind::Rectangle, at).is_none());

        ui_state.pending_style_preset = Some(preset.clone());
        assert!(drawing_placement(&ui_state, MarkupKind::Ellipse, at).is_none());

        let (armed, geometry) =
            drawing_placement(&ui_state, MarkupKind::Rectangle, at).expect("placement");
        assert_eq!(armed.id, preset.id);
        assert_eq!(
            geometry,
            MarkupGeometry::Bounds(DRect::new(10.0, 20.0, 40.0, 24.0))
        );
    }
}
/// Paint the canvas content directly to a Bitmap for export/print.
/// This is the headless version of `paint_canvas` that renders to a cpui Bitmap
/// instead of a Frame. It suppresses editor chrome (grid, rulers, backdrop,
/// minimap) and uses a fixed export DPI.
pub(crate) fn paint_canvas_export(
    bitmap: &mut Bitmap,
    project: &Project,
    ui_state: &mut UiState,
    draw_state: &mut DrawState,
    last_page_pos: &mut Option<Pt>,
    page_textures: &mut HashMap<String, Bitmap>,
    failed_page_textures: &mut HashSet<String>,
    bg_error: &mut Option<String>,
    canvas_bg_pending: &mut HashSet<String>,
    is_export: bool,
    show_minimap: bool,
) {
    let Some(doc) = project.active() else {
        return;
    };
    let count = doc.page_count();
    if count == 0 {
        return;
    }
    let page_index = ui_state.current_page.min(count - 1);
    let Some(page) = doc.pages.get(page_index).copied() else {
        return;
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

    // Get bitmap dimensions
    let (width, height) = bitmap.size();

    // Create a cpui_render Frame for drawing to the bitmap
    let mut frame = Frame::new(bitmap);

    let clip = Rect::from_min_size(Point::ZERO, Vec2::new(width as f32, height as f32));

    // Paint the PDF page as a background texture when available.
    let mut painted_texture = false;
    if let Some(pdf_path) = project.source_pdf.as_ref() {
        let max_width = crate::data::pdf::MAX_RENDER_WIDTH_PX;
        let min_width = ((page.width * 2.0).round() as u32).max(64).min(max_width);
        let desired = (page_rect.w * 1.25).round() as u32;
        let clamped = desired.clamp(min_width, max_width);
        let target_width = (clamped.div_ceil(256) * 256).min(max_width);
        let page_no = page.index;
        let attempt_key = format!("{pdf_path}:{page_no}:{target_width}");

        if !failed_page_textures.contains(&attempt_key) {
            if let Some(bitmap) = page_textures.get(&attempt_key) {
                let turns = crate::ui::canvas_geom::quarter_turns(page.rotation);
                let (w, h) = bitmap.size();
                if turns == 0 {
                    frame.pixels_scaled(page_rect, w, h, bitmap.rgba(), clip);
                } else {
                    // For rotated pages, draw unrotated for now.
                    frame.pixels_scaled(page_rect, w, h, bitmap.rgba(), clip);
                }
                painted_texture = true;
            }
        }
    }
    if !painted_texture {
        frame.rounded_rect(page_rect, 12.0, PAGE_BG, clip, None, None);
    }
    if !is_export {
        let shapes = Stroke::rounded_rect(page_rect, 12.0);
        frame.stroke(
            &shapes,
            1.0,
            1.0,
            (0, 0),
            PAGE_BORDER,
            clip,
            &mut VectorScratch::default(),
        );
    }

    // Canvas grid (F-405) and rulers (F-406). Both are guides: they are painted
    // before the markups so they always sit under the content.
    if !is_export && page.rotation.rem_euclid(360) == 0 {
        draw_grid(
            &mut frame,
            page.bounds(),
            ui_state.grid,
            ui_state.pan,
            ui_state.zoom,
            origin,
            clip,
        );
        draw_rulers(
            &mut frame,
            page_rect,
            page.bounds(),
            ui_state.pan,
            ui_state.zoom,
            origin,
            &page.scale,
            clip,
        );
    }

    // First-run empty state (UI audit P0-2): a project with no imported PDF
    // and nothing drawn yet teaches the next step instead of showing a blank
    // page. The card sits on the always-paper-white page, so its ink is a
    // fixed dark paper ink (matching the theme's light-text value) rather
    // than a theme-following colour that would vanish on the white sheet.
    if !is_export
        && !project.source_pdf.as_ref().is_some_and(|p| !p.is_empty())
        && project.active().is_some_and(|d| d.markups.is_empty())
    {
        let card = Rect::from_center_size(page_rect.center(), Vec2::new(300.0, 132.0));
        frame.rounded_rect(card, 8.0, CARD_BG, clip, None, None);
        frame.rounded_rect_stroke(card, 8.0, Stroke::new(1.0, PAGE_BORDER), clip);
        let paper_ink = PAGE_INK;
        let muted_ink = PAGE_INK_MUTED;
        let font_large = Font::proportional(TEXT_SIZE_LARGE);
        let font_small = Font::proportional(TEXT_SIZE_BODY_SMALL);
        frame.text(
            font_large,
            (card.center().x - 100.0, card.top() + 22.0),
            "Import a PDF to begin",
            paper_ink,
            clip,
        );
        frame.text(
            font_small,
            (card.center().x - 140.0, card.top() + 46.0),
            "Drag a PDF file here, or use the button below.\nMarkups are stored separately — the PDF is never modified.",
            muted_ink,
            clip,
        );
    }

    // Render markups in paint order (layer-major, then vector order).
    let paint_order: Vec<&crate::domain::Markup> = project
        .active()
        .map(|doc| doc.markups_in_paint_order(page.index).into_iter().collect())
        .unwrap_or_default();
    for m in &paint_order {
        draw_markup(
            &mut frame,
            origin,
            pan,
            zoom,
            m,
            project.settings.show_measurements,
            &page,
            clip,
        );
    }

    // Bates numbering overlay (spec F-804/F-805): a ghosted preview on the live
    // canvas, solid in the exported page image / print (both reuse this path
    // with `is_export = true`).
    draw_bates_overlay(
        &mut frame,
        origin,
        pan,
        zoom,
        &page,
        &project.settings.bates,
        is_export,
        clip,
    );

    // Render selection. Handles are not drawn for a selected markup whose
    // layer has since been hidden: it cannot be picked or moved any more, and
    // the selection itself is kept.
    if let Some(doc) = project.active() {
        let selected_ids: Vec<Uuid> = ui_state.selected.iter().copied().collect();
        for id in selected_ids {
            if let Some(m) = doc.find_markup(id) {
                if doc.is_markup_visible(m) {
                    draw_selection(
                        &mut frame,
                        origin,
                        pan,
                        zoom,
                        m,
                        page.width,
                        page.height,
                        page.rotation,
                        clip,
                    );
                }
            }
        }
    }

    // Measurement labels on canvas.
    if project.settings.show_measurements {
        let unit = page.scale.unit;
        for m in &paint_order {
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
                draw_measure_badge(&mut frame, anchor, label, clip);
            }
        }
        if let Some(doc) = project.active() {
            let total = count_markers_on_page(&doc.markups, page.index);
            if total > 0 {
                let anchor = page_rect.min + Vec2::new(8.0, 8.0);
                draw_measure_badge(&mut frame, anchor, count_total_label(total), clip);
            }
        }
    }

    // Floating comment popover for a selected note pin (spec F-103). Rendered
    // above all markups; clicking empty canvas space closes it.
    // Note: Popover is UI, not paint. Handled in interaction code.

    // Draw minimap overlay in corner of canvas
    if show_minimap && !is_export {
        if let Some(doc) = project.active() {
            if let Some(page) = doc.pages.get(ui_state.current_page) {
                let page_bounds = page.bounds();
                let viewport_rect =
                    Rect::from_min_size(Point::ZERO, Vec2::new(width as f32, height as f32));
                draw_minimap(
                    &mut frame,
                    page_bounds,
                    viewport_rect,
                    zoom,
                    Vec2::new(width as f32, height as f32),
                    origin,
                    pan,
                    clip,
                );
            }
        }
    }
}
