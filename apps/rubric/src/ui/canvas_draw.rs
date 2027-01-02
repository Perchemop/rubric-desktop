//! Canvas drawing primitives: grid, rulers, Bates overlay, minimap, selection.
//!
//! All functions take screen-space/page-space coordinates and draw directly
//! onto an egui [`Painter`].

use eframe::egui::{self, Align2, Color32, FontId, Painter, Pos2, Stroke, StrokeKind, Ui, Vec2};

use crate::domain::bates::BatesConfig;
use crate::domain::geom::Pt;
use crate::domain::markup::Markup;
use crate::domain::{ruler_ticks, Grid, Page, Rect as DRect, Scale};
use crate::ui::canvas_geom::{screen_rect_page_rotated, to_screen, to_screen_rotated};
use crate::ui::theme::{ACCENT, TEXT_SIZE_BODY_SMALL, TEXT_SIZE_SECONDARY};

/// Draw a small dark measurement badge with white text at `anchor` (screen
/// space). Used for measurement labels and the running count total.
pub(crate) fn draw_measure_badge(painter: &Painter, anchor: Pos2, label: String) {
    let galley = painter.layout_no_wrap(
        label,
        FontId::proportional(TEXT_SIZE_BODY_SMALL),
        Color32::WHITE,
    );
    let text_rect = galley.rect.translate(Vec2::new(anchor.x, anchor.y));
    painter.rect_filled(text_rect.expand(4.0), 4.0, Color32::from_black_alpha(180));
    painter.galley(anchor, galley, Color32::WHITE);
}

/// v0.8.5 P1 (spec R2): ring marker painted at the snapped draft endpoint
/// while it is locked to a committed markup vertex. Painter-only on the same
/// layer as [`draw_measure_badge`] (the v0.8.4 badge layer), so it carries no
/// AccessKit burden by design; the accent colour matches the draft preview.
pub(crate) fn draw_snap_ring(painter: &Painter, center: Pos2) {
    painter.circle_stroke(
        center,
        6.0,
        egui::Stroke::new(2.0, crate::ui::theme::ACCENT),
    );
}

/// Canvas grid (spec F-405). Guides only: drawn under the markups and skipped
/// entirely when the pitch would be too fine to resolve, so a far zoom never
/// produces an unreadable wash.
pub(crate) fn draw_grid(
    painter: &Painter,
    bounds: DRect,
    grid: Grid,
    pan: Vec2,
    zoom: f32,
    origin: Pos2,
) {
    if !grid.should_draw(zoom) {
        return;
    }
    let step = grid.spacing as f64;
    let stroke = egui::Stroke::new(1.0, Color32::from_rgb(203, 206, 221));
    let cols = (bounds.right() as f64 / step).ceil() as i32;
    for k in 0..=cols {
        let x = (k as f64 * step) as f32;
        let a = to_screen(Pt::new(x, bounds.y), pan, zoom, origin);
        let b = to_screen(Pt::new(x, bounds.bottom()), pan, zoom, origin);
        painter.line_segment([a, b], stroke);
    }
    let rows = (bounds.bottom() as f64 / step).ceil() as i32;
    for k in 0..=rows {
        let y = (k as f64 * step) as f32;
        let a = to_screen(Pt::new(bounds.x, y), pan, zoom, origin);
        let b = to_screen(Pt::new(bounds.right(), y), pan, zoom, origin);
        painter.line_segment([a, b], stroke);
    }
}

/// Horizontal thickness of the left ruler, in screen px.
pub(crate) const RULER_W: f32 = 30.0;
/// Vertical thickness of the top ruler, in screen px.
pub(crate) const RULER_H: f32 = 18.0;

/// Is the ruler strip painted at `base - RULER .. base` still reaching into
/// the canvas clip rect at `base`?
///
/// Issue #470: the canvas rect is now the CentralPanel's own rect and
/// `page_origin` is layout-derived, so the visible strip depends on where the
/// clip starts. Taking the [`Painter`] rather than a precomputed `f32`
/// `clip_min` is deliberate: the first version took `clip_min` and one of its
/// two call sites passed `page_rect.min.y - RULER_H`, which reduced the
/// predicate to `base > base - RULER` and made it a tautology that could never
/// hide a ruler. A `&Painter` cannot be derived from `base` by accident, so the
/// clip is always the painter's own; the `bool` picks the axis, so the call
/// reads `ruler_visible(&painter, base_y, true)` for y and `false` for x.
fn ruler_visible(painter: &Painter, base: f32, vertical: bool) -> bool {
    let clip = painter.clip_rect();
    let clip_min = if vertical { clip.min.y } else { clip.min.x };
    base > clip_min
}

/// Rulers (spec F-406): labelled ticks in the margin just outside the page, so
/// a canvas position can be read in page points. Tick spacing follows the
/// 1/2/5 ladder in `domain::grid`, chosen from the zoom so labels never
/// collide.
#[allow(clippy::too_many_arguments)]
pub(crate) fn draw_rulers(
    painter: &Painter,
    ui: &Ui,
    page_rect: egui::Rect,
    bounds: DRect,
    pan: Vec2,
    zoom: f32,
    origin: Pos2,
    scale: &Scale,
) {
    let text_c = ui.visuals().text_color();
    let tick_c = Color32::from_rgba_unmultiplied(
        text_c.r(),
        text_c.g(),
        text_c.b(),
        text_c.a().saturating_mul(6) / 10,
    );
    let tick = egui::Stroke::new(1.0, tick_c);
    let font = FontId::proportional(TEXT_SIZE_SECONDARY);
    // Aim for labelled ticks at least ~72 px apart.
    let min_step = 72.0 / (zoom as f64).max(1e-3);

    // Top ruler: page x.
    let base_y = page_rect.min.y;
    let top = base_y - RULER_H;
    // Issue #470: clip against the canvas's real clip rect, not a value
    // derived from `base_y` (that made the predicate always true).
    if ruler_visible(painter, base_y, true) {
        painter.line_segment(
            [
                Pos2::new(page_rect.min.x, base_y - 1.0),
                Pos2::new(page_rect.max.x, base_y - 1.0),
            ],
            tick,
        );
        for v in ruler_ticks(bounds.x as f64, bounds.right() as f64, min_step) {
            let x = to_screen(Pt::new(v as f32, bounds.y), pan, zoom, origin).x;
            painter.line_segment(
                [Pos2::new(x, base_y - 5.0), Pos2::new(x, base_y - 1.0)],
                tick,
            );
            let units = scale.points_to_units(v);
            painter.text(
                Pos2::new(x + 2.0, top + 2.0),
                Align2::LEFT_TOP,
                format!("{v:.0}"),
                font.clone(),
                text_c,
            );
            painter.text(
                Pos2::new(x + 2.0, top + 12.0),
                Align2::LEFT_TOP,
                format!("{units:.2}{}", scale.unit.suffix()),
                font.clone(),
                text_c.gamma_multiply(0.6),
            );
        }
    }

    // Left ruler: page y.
    let base_x = page_rect.min.x;
    let left = base_x - RULER_W;
    // Issue #470: same clip source as the top ruler, on the x axis.
    if ruler_visible(painter, base_x, false) {
        painter.line_segment(
            [
                Pos2::new(base_x - 1.0, page_rect.min.y),
                Pos2::new(base_x - 1.0, page_rect.max.y),
            ],
            tick,
        );
        for v in ruler_ticks(bounds.y as f64, bounds.bottom() as f64, min_step) {
            let y = to_screen(Pt::new(bounds.x, v as f32), pan, zoom, origin).y;
            painter.line_segment(
                [Pos2::new(base_x - 5.0, y), Pos2::new(base_x - 1.0, y)],
                tick,
            );
            let units = scale.points_to_units(v);
            painter.text(
                Pos2::new(left + 2.0, y + 2.0),
                Align2::LEFT_TOP,
                format!("{v:.0}"),
                font.clone(),
                text_c,
            );
            painter.text(
                Pos2::new(left + 2.0, y + 12.0),
                Align2::LEFT_TOP,
                format!("{units:.2}{}", scale.unit.suffix()),
                font.clone(),
                text_c.gamma_multiply(0.6),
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
    painter: &Painter,
    origin: Pos2,
    pan: Vec2,
    zoom: f32,
    page: &Page,
    bates: &BatesConfig,
    is_export: bool,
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
    let font = FontId::proportional((bates.font_size.max(4.0) * zoom).max(4.0));
    let color = if is_export {
        Color32::from_rgb(20, 20, 20)
    } else {
        Color32::from_rgba_unmultiplied(20, 20, 20, 110)
    };
    painter.text(anchor, align, stamp, font, color);
}

/// Map the on-screen viewport rect back to page space (undoing the
/// `to_screen` transform), then into the minimap's page-content rect.
///
/// Issue #480: the viewport rect must land inside `page_rect_minimap`, the
/// page content area drawn in the minimap. That rect is built from `anchor`
/// and then translated, so its own `top()`/`left()` already include the
/// anchor offset; the previous code added `anchor.y` on top of `top()`,
/// double-counting it and throwing the viewport rect outside the minimap.
/// Reading the offset from `page_rect_minimap` alone is both correct and
/// immune to that double-count.
fn minimap_viewport_rect(
    viewport_rect: egui::Rect,
    origin: Pos2,
    pan: Vec2,
    zoom: f32,
    page_rect_minimap: egui::Rect,
    scale: f32,
) -> egui::Rect {
    let x1 = (viewport_rect.min.x - origin.x - pan.x) / zoom;
    let y1 = (viewport_rect.min.y - origin.y - pan.y) / zoom;
    let x2 = (viewport_rect.max.x - origin.x - pan.x) / zoom;
    let y2 = (viewport_rect.max.y - origin.y - pan.y) / zoom;
    egui::Rect::from_two_pos(
        Pos2::new(
            page_rect_minimap.left() + x1 * scale,
            page_rect_minimap.top() + y1 * scale,
        ),
        Pos2::new(
            page_rect_minimap.left() + x2 * scale,
            page_rect_minimap.top() + y2 * scale,
        ),
    )
}

/// Draw a minimap in the bottom-right corner of the canvas showing the full
/// page with a viewport rectangle indicating the current view area.
pub(crate) fn draw_minimap(
    painter: &Painter,
    page_bounds: DRect,
    viewport_rect: egui::Rect,
    zoom: f32,
    canvas_size: Vec2,
    origin: Pos2,
    pan: Vec2,
) {
    const MINIMAP_SIZE: f32 = 140.0;
    let aspect = page_bounds.w / page_bounds.h;
    let minimap_w = MINIMAP_SIZE;
    let minimap_h = MINIMAP_SIZE / aspect.clamp(0.1, 10.0);

    // Position: bottom-right corner with padding
    let margin = 10.0;
    let anchor_x = canvas_size.x - margin - minimap_w;
    let anchor_y = canvas_size.y - margin - minimap_h;
    let anchor = Pos2::new(anchor_x, anchor_y);

    // Draw minimap background (page bounds)
    let minimap_rect = egui::Rect::from_min_size(anchor, Vec2::new(minimap_w, minimap_h));
    painter.rect_filled(
        minimap_rect,
        4.0,
        Color32::from_rgba_unmultiplied(0, 0, 0, 120),
    );
    painter.rect_stroke(
        minimap_rect,
        4.0,
        Stroke::new(1.0, Color32::WHITE),
        StrokeKind::Middle,
    );

    // Draw page content area scaled into minimap
    let page_w = page_bounds.w;
    let page_h = page_bounds.h;
    let scale = minimap_w / page_w.max(1.0);
    let page_height_scaled = page_h * scale;
    let page_rect_minimap =
        egui::Rect::from_min_size(anchor, Vec2::new(minimap_w, page_height_scaled))
            .translate(Vec2::new(0.0, (minimap_h - page_height_scaled) / 2.0));

    // Draw page bounds rect
    painter.rect_stroke(
        page_rect_minimap,
        0.0,
        Stroke::new(0.5, Color32::from_rgba_unmultiplied(200, 200, 200, 100)),
        StrokeKind::Middle,
    );

    // Draw viewport rectangle
    // Map viewport_rect (in screen space) back to page space, then to minimap
    // space. `page_rect_minimap` is built from `anchor` and then translated, so
    // its `top()` already includes `anchor.y`; adding `anchor.y` again used to
    // double-count it and push the viewport rect outside the minimap (issue
    // #480). The offset comes from the page rect alone.
    let viewport_minimap =
        minimap_viewport_rect(viewport_rect, origin, pan, zoom, page_rect_minimap, scale);
    painter.rect_stroke(
        viewport_minimap,
        1.0,
        Stroke::new(1.0, ACCENT),
        StrokeKind::Middle,
    );
    painter.rect_filled(
        viewport_minimap,
        0.0,
        Color32::from_rgba_unmultiplied(228, 87, 46, 60),
    );

    // Draw minimap border label
    painter.text(
        anchor + Vec2::new(4.0, -8.0),
        Align2::LEFT_TOP,
        "Overview",
        FontId::proportional(TEXT_SIZE_SECONDARY),
        Color32::WHITE,
    );
}

/// Draw the plain selection ring for a selected (non-primary) markup:
/// the same bounding-box stroke as [`draw_selection`], without handles, so
/// the primary keeps today's stronger look (v0.8.8 P1, spec item 6).
#[allow(clippy::too_many_arguments)]
pub(crate) fn draw_selection_ring(
    painter: &Painter,
    origin: Pos2,
    pan: Vec2,
    zoom: f32,
    m: &Markup,
    page_w: f32,
    page_h: f32,
    rotation: i32,
) {
    let b = screen_rect_page_rotated(m.bounds(), origin, pan, zoom, page_w, page_h, rotation);
    painter.rect_stroke(
        b,
        egui::CornerRadius::same(4),
        egui::Stroke::new(1.0, Color32::from_rgb(30, 144, 255)),
        egui::StrokeKind::Middle,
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
    painter: &Painter,
    origin: Pos2,
    pan: Vec2,
    zoom: f32,
    m: &Markup,
    page_w: f32,
    page_h: f32,
    rotation: i32,
) {
    let b = screen_rect_page_rotated(m.bounds(), origin, pan, zoom, page_w, page_h, rotation);
    let stroke = egui::Stroke::new(1.0, Color32::from_rgb(30, 144, 255));
    let points = m.draggable_points();
    if points.is_empty() {
        let handle = |p: Pos2| painter.circle(p, 4.5 * zoom.max(0.7), Color32::WHITE, stroke);
        handle(b.left_top());
        handle(b.right_top());
        handle(b.left_bottom());
        handle(b.right_bottom());
        handle(b.center());
    } else {
        for p in points {
            let sp = to_screen_rotated(p, pan, zoom, origin, page_w, page_h, rotation);
            painter.circle(sp, 4.0 * zoom.max(0.7), Color32::WHITE, stroke);
        }
    }
    painter.rect_stroke(
        b,
        egui::CornerRadius::same(4),
        stroke,
        egui::StrokeKind::Middle,
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Issue #470: the ruler strips live just outside the page edge, so they
    /// are drawn only while the strip still reaches into the canvas clip rect.
    ///
    /// This drives the exact signature and argument the two `draw_rulers` call
    /// sites use: a real [`egui::Painter`] whose own `clip_rect` is the clip.
    /// Because the predicate reads the painter's clip rather than a value the
    /// caller passes, no call site can hand it `base - RULER` and turn the
    /// predicate back into the tautology it was before the fix.
    #[test]
    fn ruler_strips_are_drawn_only_inside_the_clip() {
        let margin = crate::ui::canvas_geom::CANVAS_MARGIN;
        let ctx = egui::Context::default();
        let layer = egui::LayerId::new(egui::Order::Middle, egui::Id::new("ruler_clip_test"));
        // The canvas clip rect, as egui hands it to the painter.
        let painter = egui::Painter::new(
            ctx,
            layer,
            egui::Rect::from_min_size(egui::pos2(0.0, 0.0), egui::vec2(800.0, 600.0)),
        );

        // A fitted page sits CANVAS_MARGIN inside the canvas, so its strip
        // (base - RULER .. base) is fully on-clip and both rulers draw.
        assert!(
            ruler_visible(&painter, margin, true),
            "a fitted page shows its top ruler"
        );
        assert!(
            ruler_visible(&painter, margin, false),
            "a fitted page shows its left ruler"
        );
        assert!(
            margin - RULER_H > 0.0 && margin - RULER_W > 0.0,
            "the canvas margin must cover both ruler thicknesses"
        );

        // Panned up/left so the page edge sits exactly on the clip min: the
        // strip lies wholly above/left of the clip and must not draw.
        assert!(
            !ruler_visible(&painter, 0.0, true),
            "a page at the clip min shows no top ruler"
        );
        assert!(
            !ruler_visible(&painter, 0.0, false),
            "a page at the clip min shows no left ruler"
        );

        // Panned off the clip entirely.
        assert!(!ruler_visible(&painter, -50.0, true));

        // Only a sliver of strip left on-clip: still drawn, since the ticks
        // that reach into the clip are the useful part.
        assert!(
            ruler_visible(&painter, 1.0, true),
            "a sliver of strip is on-clip"
        );
        assert!(ruler_visible(&painter, RULER_H + 1.0, true));
    }

    /// Issue #480: the minimap viewport rect must stay inside the page-content
    /// rect it is drawn against. The old code added `anchor.y` on top of
    /// `page_rect_minimap.top()`, but that rect is built from `anchor` and then
    /// translated, so `top()` already includes `anchor.y`; double-counting it
    /// threw the viewport rect outside the minimap. This drives the real
    /// helper and asserts containment, plus that the old formula would have
    /// violated it, so the regression cannot silently return.
    #[test]
    fn minimap_viewport_rect_stays_inside_the_page_content_rect() {
        // Canvas 1000x800, minimap 140 wide in the bottom-right corner.
        let canvas_size = Vec2::new(1000.0, 800.0);
        let minimap_w = 140.0;
        // Page aspect 2:1 -> minimap 140x70.
        let minimap_h = 70.0;
        let anchor = Pos2::new(
            canvas_size.x - 10.0 - minimap_w,
            canvas_size.y - 10.0 - minimap_h,
        );
        // Page 600x300 scaled into the minimap width; content is vertically
        // centred, exactly as draw_minimap builds it.
        let scale = minimap_w / 600.0;
        let page_height_scaled = 300.0 * scale;
        let page_rect_minimap =
            egui::Rect::from_min_size(anchor, Vec2::new(minimap_w, page_height_scaled))
                .translate(Vec2::new(0.0, (minimap_h - page_height_scaled) / 2.0));

        // A viewport sitting on the page origin: page_pt (0,0) maps to screen
        // (origin + pan). With pan 0 and origin at the canvas corner.
        let origin = Pos2::new(20.0, 20.0);
        let pan = Vec2::ZERO;
        let zoom = 1.0;
        let viewport_rect = egui::Rect::from_min_size(origin, Vec2::new(400.0, 300.0));

        let vm = minimap_viewport_rect(viewport_rect, origin, pan, zoom, page_rect_minimap, scale);

        // Containment: the viewport rect must be within the page-content rect.
        assert!(
            vm.min.x >= page_rect_minimap.left() - 0.5,
            "viewport left {} escaped page left {}",
            vm.min.x,
            page_rect_minimap.left()
        );
        assert!(
            vm.min.y >= page_rect_minimap.top() - 0.5,
            "viewport top {} escaped page top {}",
            vm.min.y,
            page_rect_minimap.top()
        );
        assert!(
            vm.max.x <= page_rect_minimap.right() + 0.5,
            "viewport right {} escaped page right {}",
            vm.max.x,
            page_rect_minimap.right()
        );
        assert!(
            vm.max.y <= page_rect_minimap.bottom() + 0.5,
            "viewport bottom {} escaped page bottom {}",
            vm.max.y,
            page_rect_minimap.bottom()
        );

        // The old formula double-counted anchor.y. Reproduce it and prove it
        // lands outside the page-content rect, so this test guards the fix.
        let old_top = anchor.y + page_rect_minimap.top();
        assert!(
            old_top > page_rect_minimap.bottom(),
            "old formula should have escaped downward (anchor.y={} + top={})",
            anchor.y,
            page_rect_minimap.top()
        );
    }
}
