//! Canvas drawing primitives: grid, rulers, Bates overlay, minimap, selection.
//!
//! All functions take screen-space/page-space coordinates and draw directly
//! onto a cpui_render [`Frame`].

use cpui::{Color, Font, Frame, Point, Rect, Stroke, Vec2};
use cpui_render::VectorScratch;

use crate::domain::bates::BatesConfig;
use crate::domain::geom::Pt;
use crate::domain::markup::Markup;
use crate::domain::{ruler_ticks, Grid, Page, Rect as DRect, Scale};
use crate::ui::canvas_geom::{screen_rect_page_rotated, to_screen, to_screen_rotated};
use crate::ui::theme::{ACCENT, TEXT_SIZE_BODY_SMALL, TEXT_SIZE_SECONDARY};

/// Draw a small dark measurement badge with white text at `anchor` (screen
/// space). Used for measurement labels and the running count total.
pub(crate) fn draw_measure_badge(frame: &mut Frame<'_>, anchor: Point, label: String, clip: Rect) {
    let font = Font::ui(TEXT_SIZE_BODY_SMALL);
    let text_width = frame.measure(font, &label);
    let text_height = font.size();
    let text_rect = Rect::from_min_size(anchor, Vec2::new(text_width, text_height));
    frame.rect_clipped(
        text_rect.expand(4.0),
        4.0,
        Color::from_black_alpha(180),
        clip,
    );
    frame.text(font, (anchor.x, anchor.y), &label, Color::WHITE, clip);
}

/// Canvas grid (spec F-405). Guides only: drawn under the markups and skipped
/// entirely when the pitch would be too fine to resolve, so a far zoom never
/// produces an unreadable wash.
pub(crate) fn draw_grid(
    frame: &mut Frame<'_>,
    bounds: DRect,
    grid: Grid,
    pan: Vec2,
    zoom: f32,
    origin: Point,
    clip: Rect,
) {
    if !grid.should_draw(zoom) {
        return;
    }
    let step = grid.spacing as f64;
    let stroke = Stroke::new(1.0, Color::from_rgb(203, 206, 221));
    let cols = (bounds.right() as f64 / step).ceil() as i32;
    for k in 0..=cols {
        let x = (k as f64 * step) as f32;
        let a = to_screen(Pt::new(x, bounds.y), pan, zoom, origin);
        let b = to_screen(Pt::new(x, bounds.bottom()), pan, zoom, origin);
        frame.stroke(
            &[Stroke::Line(a.x, a.y, b.x, b.y)],
            1.0,
            1.0,
            (0, 0),
            stroke.color,
            clip,
            &mut VectorScratch::default(),
        );
    }
    let rows = (bounds.bottom() as f64 / step).ceil() as i32;
    for k in 0..=rows {
        let y = (k as f64 * step) as f32;
        let a = to_screen(Pt::new(bounds.x, y), pan, zoom, origin);
        let b = to_screen(Pt::new(bounds.right(), y), pan, zoom, origin);
        frame.stroke(
            &[Stroke::Line(a.x, a.y, b.x, b.y)],
            1.0,
            1.0,
            (0, 0),
            stroke.color,
            clip,
            &mut VectorScratch::default(),
        );
    }
}

/// Rulers (spec F-406): labelled ticks in the margin just outside the page, so
/// a canvas position can be read in page points. Tick spacing follows the
/// 1/2/5 ladder in `domain::grid`, chosen from the zoom so labels never
/// collide.
#[allow(clippy::too_many_arguments)]
pub(crate) fn draw_rulers(
    frame: &mut Frame<'_>,
    page_rect: Rect,
    bounds: DRect,
    pan: Vec2,
    zoom: f32,
    origin: Point,
    scale: &Scale,
    clip: Rect,
) {
    const RULER_H: f32 = 18.0;
    const RULER_W: f32 = 30.0;
    let text_c = Color::WHITE; // Would use theme color in real implementation
    let tick_c = Color::from_rgba_unmultiplied(
        text_c.r(),
        text_c.g(),
        text_c.b(),
        text_c.a().saturating_mul(6) / 10,
    );
    let tick = Stroke::new(1.0, tick_c);
    let font = Font::ui(TEXT_SIZE_SECONDARY);
    let min_step = 72.0 / (zoom as f64).max(1e-3);

    // Top ruler: page x.
    let base_y = page_rect.min.y;
    let top = base_y - RULER_H;
    if top > -RULER_H {
        frame.stroke(
            &[Stroke::Line(
                page_rect.min.x,
                base_y - 1.0,
                page_rect.max.x,
                base_y - 1.0,
            )],
            1.0,
            1.0,
            (0, 0),
            tick_c,
            clip,
            &mut VectorScratch::default(),
        );
        for v in ruler_ticks(bounds.x as f64, bounds.right() as f64, min_step) {
            let x = to_screen(Pt::new(v as f32, bounds.y), pan, zoom, origin).x;
            frame.stroke(
                &[Stroke::Line(x, base_y - 5.0, x, base_y - 1.0)],
                1.0,
                1.0,
                (0, 0),
                tick_c,
                clip,
                &mut VectorScratch::default(),
            );
            let units = scale.points_to_units(v);
            frame.text(
                font.clone(),
                (x + 2.0, top + 2.0),
                &format!("{v:.0}"),
                text_c,
                clip,
            );
            frame.text(
                font.clone(),
                (x + 2.0, top + 12.0),
                &format!("{units:.2}{}", scale.unit.suffix()),
                text_c.gamma_multiply(0.6),
                clip,
            );
        }
    }

    // Left ruler: page y.
    let base_x = page_rect.min.x;
    let left = base_x - RULER_W;
    if left > -RULER_W {
        frame.stroke(
            &[Stroke::Line(
                base_x - 1.0,
                page_rect.min.y,
                base_x - 1.0,
                page_rect.max.y,
            )],
            1.0,
            1.0,
            (0, 0),
            tick_c,
            clip,
            &mut VectorScratch::default(),
        );
        for v in ruler_ticks(bounds.y as f64, bounds.bottom() as f64, min_step) {
            let y = to_screen(Pt::new(bounds.x, v as f32), pan, zoom, origin).y;
            frame.stroke(
                &[Stroke::Line(base_x - 5.0, y, base_x - 1.0, y)],
                1.0,
                1.0,
                (0, 0),
                tick_c,
                clip,
                &mut VectorScratch::default(),
            );
            let units = scale.points_to_units(v);
            frame.text(
                font.clone(),
                (left + 2.0, y + 2.0),
                &format!("{v:.0}"),
                text_c,
                clip,
            );
            frame.text(
                font.clone(),
                (left + 2.0, y + 12.0),
                &format!("{units:.2}{}", scale.unit.suffix()),
                text_c.gamma_multiply(0.6),
                clip,
            );
        }
    }
}

/// Draw the Bates stamp for one page as a non-destructive overlay
/// (spec F-804/F-805).
///
/// The stamp is ghosted in the live editor so it reads as a preview, and solid
/// in export/print (both paths reuse `draw_canvas`). Nothing is created in the
/// project and the source PDF is never modified; this is purely a painted
/// overlay derived from [`BatesConfig`].
pub(crate) fn draw_bates_overlay(
    frame: &mut Frame<'_>,
    origin: Point,
    pan: Vec2,
    zoom: f32,
    page: &Page,
    bates: &BatesConfig,
    is_export: bool,
    clip: Rect,
) {
    if !bates.enabled {
        return;
    }
    let Some(stamp) = bates.stamp_for_page(page.index) else {
        return;
    };
    let align = match (bates.corner.is_right(), bates.corner.is_top()) {
        (false, true) => Align2::LEFT_TOP,
        (true, true) => Align2::RIGHT_TOP,
        (false, false) => Align2::LEFT_BOTTOM,
        (true, false) => Align2::RIGHT_BOTTOM,
    };
    let anchor = crate::ui::canvas_geom::to_screen_rotated(
        bates.anchor_point(page.width, page.height),
        pan,
        zoom,
        origin,
        page.width,
        page.height,
        page.rotation,
    );
    let font = Font::proportional((bates.font_size.max(4.0) * zoom).max(4.0));
    let color = if is_export {
        Color::from_rgb(20, 20, 20)
    } else {
        Color::from_rgba_unmultiplied(20, 20, 20, 110)
    };
    // Frame::text doesn't support alignment directly; we measure and position manually
    let text_width = frame.measure(font.clone(), &stamp);
    let text_height = font.size();
    let pos = match (bates.corner.is_right(), bates.corner.is_top()) {
        (false, true) => (anchor.x, anchor.y),
        (true, true) => (anchor.x - text_width, anchor.y),
        (false, false) => (anchor.x, anchor.y - text_height),
        (true, false) => (anchor.x - text_width, anchor.y - text_height),
    };
    frame.text(font, pos, &stamp, color, clip);
}

/// Draw a minimap in the bottom-right corner of the canvas showing the full
/// page with a viewport rectangle indicating the current view area.
pub(crate) fn draw_minimap(
    frame: &mut Frame<'_>,
    page_bounds: DRect,
    viewport_rect: Rect,
    zoom: f32,
    canvas_size: Vec2,
    origin: Point,
    pan: Vec2,
    clip: Rect,
) {
    const MINIMAP_SIZE: f32 = 140.0;
    let aspect = page_bounds.w / page_bounds.h;
    let minimap_w = MINIMAP_SIZE;
    let minimap_h = MINIMAP_SIZE / aspect.clamp(0.1, 10.0);

    let margin = 10.0;
    let anchor_x = canvas_size.x - margin - minimap_w;
    let anchor_y = canvas_size.y - margin - minimap_h;
    let anchor = Point::new(anchor_x, anchor_y);

    let minimap_rect = Rect::from_min_size(anchor, Vec2::new(minimap_w, minimap_h));
    frame.rounded_rect(
        minimap_rect,
        4.0,
        Color::from_rgba_unmultiplied(0, 0, 0, 120),
        clip,
        None,
        None,
    );
    // rounded_rect_stroke using Stroke::rounded_rect
    let shapes = Stroke::rounded_rect(minimap_rect, 4.0);
    frame.stroke(
        &shapes,
        1.0,
        1.0,
        (0, 0),
        Color::WHITE,
        clip,
        &mut VectorScratch::default(),
    );

    let page_w = page_bounds.w;
    let page_h = page_bounds.h;
    let scale = minimap_w / page_w.max(1.0);
    let page_height_scaled = page_h * scale;
    let page_rect_minimap = Rect::from_min_size(anchor, Vec2::new(minimap_w, page_height_scaled))
        .translate(Vec2::new(0.0, (minimap_h - page_height_scaled) / 2.0));

    // rect_stroke using Stroke::rounded_rect
    let shapes = Stroke::rounded_rect(page_rect_minimap, 0.0);
    frame.stroke(
        &shapes,
        0.5,
        1.0,
        (0, 0),
        Color::from_rgba_unmultiplied(200, 200, 200, 100),
        clip,
        &mut VectorScratch::default(),
    );

    let viewport_page_x1 = (viewport_rect.min.x - origin.x - pan.x) / zoom;
    let viewport_page_y1 = (viewport_rect.min.y - origin.y - pan.y) / zoom;
    let viewport_page_x2 = (viewport_rect.max.x - origin.x - pan.x) / zoom;
    let viewport_page_y2 = (viewport_rect.max.y - origin.y - pan.y) / zoom;

    let p1 = Point::new(
        anchor.x + viewport_page_x1 * scale,
        anchor.y + page_rect_minimap.top() + viewport_page_y1 * scale,
    );
    let p2 = Point::new(
        anchor.x + viewport_page_x2 * scale,
        anchor.y + page_rect_minimap.top() + viewport_page_y2 * scale,
    );
    let viewport_minimap = Rect::from_min_max(p1.min(p2), p1.max(p2));
    // rect_stroke using Stroke::rounded_rect
    let shapes = Stroke::rounded_rect(viewport_minimap, 1.0);
    frame.stroke(
        &shapes,
        1.0,
        1.0,
        (0, 0),
        ACCENT,
        clip,
        &mut VectorScratch::default(),
    );
    frame.rect_clipped(
        viewport_minimap,
        0.0,
        Color::from_rgba_unmultiplied(228, 87, 46, 60),
        clip,
    );

    frame.text(
        Font::ui(TEXT_SIZE_SECONDARY),
        (anchor.x + 4.0, anchor.y - 8.0),
        "Overview",
        Color::WHITE,
        clip,
    );
}

/// Draw selection handles for a selected markup.
///
/// Geometries with draggable points (segments, paths, angles) show one handle
/// per endpoint/vertex — dragging it reshapes the markup directly (v0.4 gap #5
/// follow-up). Everything else keeps the bounding-box corner handles plus a
/// centre grab dot; only `Bounds` geometry actually resizes from a corner.
#[allow(clippy::too_many_arguments)]
pub(crate) fn draw_selection(
    frame: &mut Frame<'_>,
    origin: Point,
    pan: Vec2,
    zoom: f32,
    m: &Markup,
    page_w: f32,
    page_h: f32,
    rotation: i32,
    clip: Rect,
) {
    let b = screen_rect_page_rotated(m.bounds(), origin, pan, zoom, page_w, page_h, rotation);
    let stroke = Stroke::new(1.0, Color::from_rgb(30, 144, 255));
    let points = m.draggable_points();
    if points.is_empty() {
        let handle = |p: Point| {
            // circle using Stroke::Circle
            frame.stroke(
                &[Stroke::Circle(p.x, p.y, 4.5 * zoom.max(0.7))],
                1.0,
                1.0,
                (0, 0),
                Color::WHITE,
                clip,
                &mut VectorScratch::default(),
            );
        };
        handle(b.left_top());
        handle(b.right_top());
        handle(b.left_bottom());
        handle(b.right_bottom());
        handle(b.center());
    } else {
        for p in points {
            let sp = to_screen_rotated(p, pan, zoom, origin, page_w, page_h, rotation);
            // circle using Stroke::Circle
            frame.stroke(
                &[Stroke::Circle(sp.x, sp.y, 4.0 * zoom.max(0.7))],
                1.0,
                1.0,
                (0, 0),
                Color::WHITE,
                clip,
                &mut VectorScratch::default(),
            );
        }
    }
    // rect_stroke using Stroke::rounded_rect
    let shapes = Stroke::rounded_rect(b, 4.0);
    frame.stroke(
        &shapes,
        1.0,
        1.0,
        (0, 0),
        stroke.color,
        clip,
        &mut VectorScratch::default(),
    )
}
