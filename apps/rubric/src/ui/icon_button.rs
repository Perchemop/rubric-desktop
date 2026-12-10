//! Original icon buttons drawn with cpui's canvas painter — no external font or
//! image dependencies. Icons are simple, geometric, and consistent with
//! Rubric's brand (spec F-603 context menu, toolbar tool buttons).

use cpui::{Color, Font, Painter, Rect, Response, Ui};

/// Draw a small geometric icon to the left of a text label inside `ui`.
///
/// `icon` is a closure that paints into a square region. `label` is shown to
/// the right. Returns the button [`Response`] so callers can chain
/// `on_hover_text` or check `.clicked()`.
pub(crate) fn icon_button(
    ui: &mut Ui,
    icon: impl FnOnce(&mut cpui::Painter<'_>, Rect, Color),
    label: &str,
    active: bool,
) -> Response {
    let icon_size = 16.0;
    let gap = 4.0;
    let font = Font::ui(13.0);
    // Approximate text width: average character width at 13pt ~ 7.5px
    let text_width = label.len() as f32 * 7.5;

    let total_width = icon_size + gap + text_width;
    let height = icon_size + 8.0;
    let hover_fill = theme.muted;
    let active_color = theme.accent;
    let text_color = theme.foreground;

    // Use a canvas for custom painting with click handling
    let canvas_response = ui.canvas(total_width, height).paint(|p| {
        let rect = Rect::new(0.0, 0.0, total_width, height);
        let response = p.response();

        // Hover background
        if response.hovered() {
            p.rounded(rect, 4.0, hover_fill.alpha(0.5));
        }
        // Active border
        if active {
            // Draw a stroke around the rect - cpui doesn't have direct rect_stroke,
            // so we draw four lines or use a path
            let stroke_width = 1.0;
            p.line((0.0, 0.0), (total_width, 0.0), stroke_width, active_color);
            p.line((total_width, 0.0), (total_width, height), stroke_width, active_color);
            p.line((total_width, height), (0.0, height), stroke_width, active_color);
            p.line((0.0, height), (0.0, 0.0), stroke_width, active_color);
        }

        // Icon square on the left, vertically centered in the button
        let icon_rect = Rect::new(0.0, 4.0, icon_size, icon_size);
        icon(p, icon_rect, stroke_color);

        // Label to the right of the icon, centered on the icon square
        let text_x = icon_size + gap;
        let text_y = 4.0;
        p.text(font, (text_x, text_y), label, text_color);
    });

    canvas_response.response()
}

/// Icon: select / arrow cursor.
pub(crate) fn draw_select_icon(painter: &mut cpui::Painter<'_>, rect: Rect, stroke_color: Color) {
    let stroke_width = 1.5;
    // Arrow shaft pointing up-right.
    painter.line(
        (rect.x, rect.y + rect.h / 2.0),
        (rect.x + rect.w, rect.y),
        stroke_width,
        stroke_color,
    );
    // Arrow head.
    let head_x = rect.x + rect.w;
    let head_y = rect.y;
    painter.line(
        (head_x, head_y),
        (head_x - 6.0, head_y - 2.0),
        stroke_width,
        stroke_color,
    );
    painter.line(
        (head_x, head_y),
        (head_x - 6.0, head_y + 2.0),
        stroke_width,
        stroke_color,
    );
}

/// Icon: highlight marker.
pub(crate) fn draw_highlight_icon(painter: &mut cpui::Painter<'_>, rect: Rect, stroke_color: Color) {
    let stroke_width = 2.0;
    painter.line(
        (rect.x, rect.y + rect.h),
        (rect.x + rect.w, rect.y),
        stroke_width,
        stroke_color,
    );
    // Cap at each end.
    painter.circle((rect.x, rect.y + rect.h), 2.0, stroke_width, stroke_color);
    painter.circle((rect.x + rect.w, rect.y), 2.0, stroke_width, stroke_color);
}

/// Icon: rectangle outline.
pub(crate) fn draw_rectangle_icon(painter: &mut cpui::Painter<'_>, rect: Rect, stroke_color: Color) {
    let stroke_width = 1.5;
    let radius = 2.0;
    // Draw rectangle outline using four lines
    painter.line((rect.x, rect.y), (rect.x + rect.w, rect.y), stroke_width, stroke_color);
    painter.line(
        (rect.x + rect.w, rect.y),
        (rect.x + rect.w, rect.y + rect.h),
        stroke_width,
        stroke_color,
    );
    painter.line(
        (rect.x + rect.w, rect.y + rect.h),
        (rect.x, rect.y + rect.h),
        stroke_width,
        stroke_color,
    );
    painter.line((rect.x, rect.y + rect.h), (rect.x, rect.y), stroke_width, stroke_color);
}

/// Icon: ellipse outline (approximated with rect).
pub(crate) fn draw_ellipse_icon(painter: &mut cpui::Painter<'_>, rect: Rect, stroke_color: Color) {
    let stroke_width = 1.5;
    let radius = rect.h / 2.0;
    painter.circle(
        (rect.x + rect.w / 2.0, rect.y + rect.h / 2.0),
        radius.min(rect.w / 2.0),
        stroke_width,
        stroke_color,
    );
}

/// Icon: diagonal line.
pub(crate) fn draw_line_icon(painter: &mut cpui::Painter<'_>, rect: Rect, stroke_color: Color) {
    let stroke_width = 1.5;
    painter.line(
        (rect.x, rect.y),
        (rect.x + rect.w, rect.y + rect.h),
        stroke_width,
        stroke_color,
    );
}

/// Icon: arrow (line with head).
pub(crate) fn draw_arrow_icon(painter: &mut cpui::Painter<'_>, rect: Rect, stroke_color: Color) {
    let stroke_width = 1.5;
    let mid_y = rect.y + rect.h / 2.0;
    painter.line(
        (rect.x, mid_y),
        (rect.x + rect.w, mid_y),
        stroke_width,
        stroke_color,
    );
    let head_x = rect.x + rect.w;
    painter.line(
        (head_x, mid_y),
        (head_x - 5.0, mid_y - 3.0),
        stroke_width,
        stroke_color,
    );
    painter.line(
        (head_x, mid_y),
        (head_x - 5.0, mid_y + 3.0),
        stroke_width,
        stroke_color,
    );
}

/// Icon: text box (T in a square).
pub(crate) fn draw_text_icon(painter: &mut cpui::Painter<'_>, rect: Rect, stroke_color: Color) {
    let stroke_width = 1.5;
    // Rectangle outline
    painter.line((rect.x, rect.y), (rect.x + rect.w, rect.y), stroke_width, stroke_color);
    painter.line(
        (rect.x + rect.w, rect.y),
        (rect.x + rect.w, rect.y + rect.h),
        stroke_width,
        stroke_color,
    );
    painter.line(
        (rect.x + rect.w, rect.y + rect.h),
        (rect.x, rect.y + rect.h),
        stroke_width,
        stroke_color,
    );
    painter.line((rect.x, rect.y + rect.h), (rect.x, rect.y), stroke_width, stroke_color);
    // T character
    let font = Font::ui(16.0);
    let text = "T";
    let text_width = painter.measure(font, text);
    let text_x = rect.x + (rect.w - text_width) / 2.0;
    let text_y = rect.y + (rect.h - 16.0) / 2.0; // approximate vertical center
    painter.text(font, (text_x, text_y), text, stroke_color);
}

/// Icon: ruler / measurement.
pub(crate) fn draw_length_icon(painter: &mut cpui::Painter<'_>, rect: Rect, stroke_color: Color) {
    let stroke_width = 1.5;
    let bottom_y = rect.y + rect.h;
    // Ruler body.
    painter.line((rect.x, bottom_y), (rect.x + rect.w, bottom_y), stroke_width, stroke_color);
    // Tick marks.
    let ticks = 5;
    for i in 0..=ticks {
        let x = rect.x + (rect.w * i as f32 / ticks as f32);
        painter.line(
            (x, bottom_y),
            (x, bottom_y - 6.0),
            stroke_width,
            stroke_color,
        );
    }
    // End caps.
    painter.circle((rect.x, bottom_y), 2.0, stroke_width, stroke_color);
    painter.circle((rect.x + rect.w, bottom_y), 2.0, stroke_width, stroke_color);
}

/// Icon: strikeout (horizontal line through text center).
pub(crate) fn draw_strikeout_icon(painter: &mut cpui::Painter<'_>, rect: Rect, stroke_color: Color) {
    let stroke_width = 2.0;
    let mid_y = rect.y + rect.h / 2.0;
    painter.line(
        (rect.x, mid_y),
        (rect.x + rect.w, mid_y),
        stroke_width,
        stroke_color,
    );
    painter.circle((rect.x, mid_y), 2.0, stroke_width, stroke_color);
    painter.circle((rect.x + rect.w, mid_y), 2.0, stroke_width, stroke_color);
}

/// Icon: underline (line at text baseline).
pub(crate) fn draw_underline_icon(painter: &mut cpui::Painter<'_>, rect: Rect, stroke_color: Color) {
    let stroke_width = 2.0;
    // Line at top (baseline in this coordinate system)
    painter.line((rect.x, rect.y), (rect.x + rect.w, rect.y), stroke_width, stroke_color);
    // Small caps to read as a baseline.
    let cap_y = rect.y + rect.h - 2.0;
    painter.circle((rect.x, cap_y), 1.5, stroke_width, stroke_color);
    painter.circle((rect.x + rect.w, cap_y), 1.5, stroke_width, stroke_color);
}

/// Icon: squiggly (zig-zag annotation line).
pub(crate) fn draw_squiggly_icon(painter: &mut cpui::Painter<'_>, rect: Rect, stroke_color: Color) {
    let stroke_width = 1.5;
    let steps = 6;
    let step_w = rect.w / steps as f32;
    let mid = rect.y + rect.h / 2.0;
    let mut pts: Vec<(f32, f32)> = Vec::new();
    for i in 0..=steps {
        let x = rect.x + step_w * i as f32;
        let y = if i % 2 == 0 { mid - 3.0 } else { mid + 3.0 };
        pts.push((x, y));
    }
    // Draw polyline by connecting points
    for i in 0..pts.len() - 1 {
        painter.line(pts[i], pts[i + 1], stroke_width, stroke_color);
    }
}

/// Icon: callout (text box with leader tail).
pub(crate) fn draw_callout_icon(painter: &mut cpui::Painter<'_>, rect: Rect, stroke_color: Color) {
    let stroke_width = 1.5;
    let box_rect = Rect::new(
        rect.x,
        rect.y,
        rect.w * 0.6,
        rect.h * 0.6,
    );
    // Box outline
    painter.line(
        (box_rect.x, box_rect.y),
        (box_rect.x + box_rect.w, box_rect.y),
        stroke_width,
        stroke_color,
    );
    painter.line(
        (box_rect.x + box_rect.w, box_rect.y),
        (box_rect.x + box_rect.w, box_rect.y + box_rect.h),
        stroke_width,
        stroke_color,
    );
    painter.line(
        (box_rect.x + box_rect.w, box_rect.y + box_rect.h),
        (box_rect.x, box_rect.y + box_rect.h),
        stroke_width,
        stroke_color,
    );
    painter.line(
        (box_rect.x, box_rect.y + box_rect.h),
        (box_rect.x, box_rect.y),
        stroke_width,
        stroke_color,
    );
    // Leader tail from box corner toward bottom-right.
    let head_x = box_rect.x + box_rect.w;
    let head_y = box_rect.y + box_rect.h;
    painter.line(
        (head_x, head_y),
        (rect.x + rect.w, rect.y + rect.h),
        stroke_width,
        stroke_color,
    );
    painter.line(
        (rect.x + rect.w, rect.y + rect.h),
        (rect.x + rect.w - 4.0, rect.y + rect.h),
        stroke_width,
        stroke_color,
    );
}

/// Icon: sticky note (dog-eared corner).
pub(crate) fn draw_note_icon(painter: &mut cpui::Painter<'_>, rect: Rect, stroke_color: Color) {
    let stroke_width = 1.5;
    // Rectangle outline
    painter.line((rect.x, rect.y), (rect.x + rect.w, rect.y), stroke_width, stroke_color);
    painter.line(
        (rect.x + rect.w, rect.y),
        (rect.x + rect.w, rect.y + rect.h),
        stroke_width,
        stroke_color,
    );
    painter.line(
        (rect.x + rect.w, rect.y + rect.h),
        (rect.x, rect.y + rect.h),
        stroke_width,
        stroke_color,
    );
    painter.line((rect.x, rect.y + rect.h), (rect.x, rect.y), stroke_width, stroke_color);
    // Dog-eared top-right corner.
    let head_x = rect.x + rect.w;
    let head_y = rect.y;
    painter.line(
        (head_x, head_y),
        (head_x - 8.0, head_y),
        stroke_width,
        stroke_color,
    );
    painter.line(
        (head_x, head_y),
        (head_x, head_y + 8.0),
        stroke_width,
        stroke_color,
    );
    painter.line(
        (head_x - 8.0, head_y),
        (head_x, head_y + 8.0),
        stroke_width,
        stroke_color,
    );
}

/// Icon: stamp (square border with review mark).
pub(crate) fn draw_stamp_icon(painter: &mut cpui::Painter<'_>, rect: Rect, stroke_color: Color) {
    let stroke_width = 1.5;
    // Square border
    painter.line((rect.x, rect.y), (rect.x + rect.w, rect.y), stroke_width, stroke_color);
    painter.line(
        (rect.x + rect.w, rect.y),
        (rect.x + rect.w, rect.y + rect.h),
        stroke_width,
        stroke_color,
    );
    painter.line(
        (rect.x + rect.w, rect.y + rect.h),
        (rect.x, rect.y + rect.h),
        stroke_width,
        stroke_color,
    );
    painter.line((rect.x, rect.y + rect.h), (rect.x, rect.y), stroke_width, stroke_color);
    // Review check glyph.
    let center_x = rect.x + rect.w / 2.0;
    let center_y = rect.y + rect.h / 2.0;
    painter.line(
        (center_x - 4.0, center_y),
        (center_x, center_y + 4.0),
        stroke_width,
        stroke_color,
    );
    painter.line(
        (center_x, center_y + 4.0),
        (center_x + 6.0, center_y - 4.0),
        stroke_width,
        stroke_color,
    );
}

/// Icon: cloud (bumpy outline).
pub(crate) fn draw_cloud_icon(painter: &mut cpui::Painter<'_>, rect: Rect, stroke_color: Color) {
    let stroke_width = 1.5;
    let cx = rect.x + rect.w / 2.0;
    let cy = rect.y + rect.h / 2.0;
    let rx = rect.w * 0.35;
    let ry = rect.h * 0.35;
    let mut pts: Vec<(f32, f32)> = Vec::new();
    for i in 0..=8 {
        let angle = (i as f32) * std::f32::consts::PI / 4.0;
        let r = if i % 2 == 0 { 1.0 } else { 0.75 };
        pts.push((
            cx + angle.cos() * rx * r,
            cy + angle.sin() * ry * r,
        ));
    }
    for i in 0..pts.len() - 1 {
        painter.line(pts[i], pts[i + 1], stroke_width, stroke_color);
    }
    // Close the loop
    painter.line(pts[8], pts[0], stroke_width, stroke_color);
}

/// Icon: polygon (closed multi-point shape).
pub(crate) fn draw_polygon_icon(painter: &mut cpui::Painter<'_>, rect: Rect, stroke_color: Color) {
    let stroke_width = 1.5;
    let cx = rect.x + rect.w / 2.0;
    let cy = rect.y + rect.h / 2.0;
    let r = rect.w * 0.3;
    let mut pts: Vec<(f32, f32)> = Vec::new();
    for i in 0..=5 {
        let angle = (i as f32) * 2.0 * std::f32::consts::PI / 5.0 - std::f32::consts::PI / 2.0;
        pts.push((
            cx + angle.cos() * r,
            cy + angle.sin() * r,
        ));
    }
    for i in 0..pts.len() - 1 {
        painter.line(pts[i], pts[i + 1], stroke_width, stroke_color);
    }
    painter.line(pts[5], pts[0], stroke_width, stroke_color);
}

/// Icon: polyline (open multi-point stroke).
pub(crate) fn draw_polyline_icon(painter: &mut cpui::Painter<'_>, rect: Rect, stroke_color: Color) {
    let stroke_width = 1.5;
    let cx = rect.x + rect.w / 2.0;
    let cy = rect.y + rect.h / 2.0;
    let r = rect.w * 0.3;
    let mut pts: Vec<(f32, f32)> = Vec::new();
    for i in 0..=4 {
        let angle = (i as f32) * 2.0 * std::f32::consts::PI / 4.0 - std::f32::consts::PI / 2.0;
        pts.push((
            cx + angle.cos() * r,
            cy + angle.sin() * r,
        ));
    }
    for i in 0..pts.len() - 1 {
        painter.line(pts[i], pts[i + 1], stroke_width, stroke_color);
    }
}

/// Icon: ink (freehand squiggly stroke).
pub(crate) fn draw_ink_icon(painter: &mut cpui::Painter<'_>, rect: Rect, stroke_color: Color) {
    let stroke_width = 2.0;
    let cy = rect.y + rect.h / 2.0;
    let mut pts: Vec<(f32, f32)> = Vec::new();
    for i in 0..=7 {
        let x = rect.x + rect.w * i as f32 / 7.0;
        let jitter = if i % 2 == 0 { -4.0 } else { 4.0 };
        pts.push((x, cy + jitter));
    }
    for i in 0..pts.len() - 1 {
        painter.line(pts[i], pts[i + 1], stroke_width, stroke_color);
    }
}

/// Icon: measure perimeter (closed loop with dimension ticks).
pub(crate) fn draw_measure_perimeter_icon(
    painter: &mut cpui::Painter<'_>,
    rect: Rect,
    stroke_color: Color,
) {
    let stroke_width = 1.5;
    // Rectangle outline
    painter.line((rect.x, rect.y), (rect.x + rect.w, rect.y), stroke_width, stroke_color);
    painter.line(
        (rect.x + rect.w, rect.y),
        (rect.x + rect.w, rect.y + rect.h),
        stroke_width,
        stroke_color,
    );
    painter.line(
        (rect.x + rect.w, rect.y + rect.h),
        (rect.x, rect.y + rect.h),
        stroke_width,
        stroke_color,
    );
    painter.line((rect.x, rect.y + rect.h), (rect.x, rect.y), stroke_width, stroke_color);
    // Dimension ticks along bottom.
    let y = rect.y + rect.h;
    for x in [rect.x, rect.x + rect.w / 2.0, rect.x + rect.w] {
        painter.line(
            (x, y),
            (x, y - 6.0),
            stroke_width,
            stroke_color,
        );
    }
}

/// Icon: measure area (hatched fill).
pub(crate) fn draw_measure_area_icon(
    painter: &mut cpui::Painter<'_>,
    rect: Rect,
    stroke_color: Color,
) {
    let stroke_width = 1.5;
    // Rectangle outline
    painter.line((rect.x, rect.y), (rect.x + rect.w, rect.y), stroke_width, stroke_color);
    painter.line(
        (rect.x + rect.w, rect.y),
        (rect.x + rect.w, rect.y + rect.h),
        stroke_width,
        stroke_color,
    );
    painter.line(
        (rect.x + rect.w, rect.y + rect.h),
        (rect.x, rect.y + rect.h),
        stroke_width,
        stroke_color,
    );
    painter.line((rect.x, rect.y + rect.h), (rect.x, rect.y), stroke_width, stroke_color);
    // Diagonal hatch lines.
    let steps = 4;
    for i in 0..=steps {
        let t = i as f32 / steps as f32;
        let x = rect.x + t * rect.w;
        painter.line(
            (x, rect.y),
            (x, rect.y + rect.h),
            stroke_width,
            stroke_color,
        );
    }
}

/// Icon: measure angle (arc between two lines).
pub(crate) fn draw_measure_angle_icon(
    painter: &mut cpui::Painter<'_>,
    rect: Rect,
    stroke_color: Color,
) {
    let stroke_width = 1.5;
    let vertex_x = rect.x + rect.w / 2.0;
    let vertex_y = rect.y + rect.h / 2.0;
    // Two rays from vertex.
    painter.line(
        (vertex_x, vertex_y),
        (rect.x, rect.y + rect.h),
        stroke_width,
        stroke_color,
    );
    painter.line(
        (vertex_x, vertex_y),
        (rect.x + rect.w, rect.y + rect.h),
        stroke_width,
        stroke_color,
    );
    // Angle arc near vertex.
    let mut pts: Vec<(f32, f32)> = Vec::new();
    for i in 0..=6 {
        let angle = (i as f32) * std::f32::consts::PI / 4.0;
        let r = 14.0;
        pts.push((
            vertex_x + angle.cos() * r,
            vertex_y + angle.sin() * r,
        ));
    }
    for i in 0..pts.len() - 1 {
        painter.line(pts[i], pts[i + 1], stroke_width, stroke_color);
    }
}

/// Icon: measure diameter (circle with line through center).
pub(crate) fn draw_measure_diameter_icon(
    painter: &mut cpui::Painter<'_>,
    rect: Rect,
    stroke_color: Color,
) {
    let stroke_width = 1.5;
    let center_x = rect.x + rect.w / 2.0;
    let center_y = rect.y + rect.h / 2.0;
    let r = rect.w * 0.3;
    // Circle outline.
    let mut pts: Vec<(f32, f32)> = Vec::new();
    for i in 0..=12 {
        let angle = (i as f32) * 2.0 * std::f32::consts::PI / 12.0;
        pts.push((
            center_x + angle.cos() * r,
            center_y + angle.sin() * r,
        ));
    }
    for i in 0..pts.len() - 1 {
        painter.line(pts[i], pts[i + 1], stroke_width, stroke_color);
    }
    painter.line(pts[12], pts[0], stroke_width, stroke_color);
    // Diameter line.
    painter.line(
        (center_x - r, center_y),
        (center_x + r, center_y),
        stroke_width,
        stroke_color,
    );
}

/// Icon: measure radius (circle with radius line from center to edge).
pub(crate) fn draw_measure_radius_icon(
    painter: &mut cpui::Painter<'_>,
    rect: Rect,
    stroke_color: Color,
) {
    let stroke_width = 1.5;
    let center_x = rect.x + rect.w / 2.0;
    let center_y = rect.y + rect.h / 2.0;
    let r = rect.w * 0.3;
    // Circle outline.
    let mut pts: Vec<(f32, f32)> = Vec::new();
    for i in 0..=12 {
        let angle = (i as f32) * 2.0 * std::f32::consts::PI / 12.0;
        pts.push((
            center_x + angle.cos() * r,
            center_y + angle.sin() * r,
        ));
    }
    for i in 0..pts.len() - 1 {
        painter.line(pts[i], pts[i + 1], stroke_width, stroke_color);
    }
    painter.line(pts[12], pts[0], stroke_width, stroke_color);
    // Radius line.
    painter.line(
        (center_x, center_y),
        (center_x + r, center_y),
        stroke_width,
        stroke_color,
    );
}

/// Icon: measure count (numbered circle).
pub(crate) fn draw_measure_count_icon(
    painter: &mut cpui::Painter<'_>,
    rect: Rect,
    stroke_color: Color,
) {
    let stroke_width = 1.5;
    let center_x = rect.x + rect.w / 2.0;
    let center_y = rect.y + rect.h / 2.0;
    let r = rect.w * 0.3;
    // Circle outline.
    let mut pts: Vec<(f32, f32)> = Vec::new();
    for i in 0..=12 {
        let angle = (i as f32) * 2.0 * std::f32::consts::PI / 12.0;
        pts.push((
            center_x + angle.cos() * r,
            center_y + angle.sin() * r,
        ));
    }
    for i in 0..pts.len() - 1 {
        painter.line(pts[i], pts[i + 1], stroke_width, stroke_color);
    }
    painter.line(pts[12], pts[0], stroke_width, stroke_color);
    // Number "1" in center.
    let font = Font::ui(12.0);
    let text = "1";
    let text_width = painter.measure(font, text);
    let text_x = center_x - text_width / 2.0;
    let text_y = center_y - 6.0; // approximate vertical center for 12pt font
    painter.text(font, (text_x, text_y), text, stroke_color);
}

/// Icon: calibrate (ruler with two reference marks).
pub(crate) fn draw_calibrate_icon(
    painter: &mut cpui::Painter<'_>,
    rect: Rect,
    stroke_color: Color,
) {
    let stroke_width = 1.5;
    let y = rect.y + rect.h / 2.0;
    // Ruler baseline.
    painter.line(
        (rect.x, y),
        (rect.x + rect.w, y),
        stroke_width,
        stroke_color,
    );
    // Two reference ticks.
    for x in [
        rect.x + rect.w * 0.25,
        rect.x + rect.w * 0.75,
    ] {
        painter.line(
            (x, y - 6.0),
            (x, y + 6.0),
            stroke_width,
            stroke_color,
        );
    }
}

/// Which way a painter-drawn triangle points.
#[derive(Clone, Copy)]
pub(crate) enum TriangleDir {
    Up,
    Down,
    Left,
    Right,
}

/// Small button whose content is a painter-drawn triangle pointing in `dir`.
///
/// Part of the original painter-icon set: no font glyph is involved, so the
/// control cannot regress into tofu or trip the missing-glyph panic egui's
/// test harness enables. Returns `true` when clicked.
pub(crate) fn triangle_button(ui: &mut Ui, dir: TriangleDir, enabled: bool, hover: &str) -> bool {
    let size = 20.0;
    let response = ui
        .canvas(size, size)
        .focusable()
        .keys(&[])
        .paint(move |p| {
            let rect = Rect::new(0.0, 0.0, size, size);
            let theme = p.theme();
            let color = if p.response().hovered() {
                theme.accent
            } else {
                theme.foreground
            };
            // Dim if disabled
            let color = if enabled { color } else { color.alpha(0.4) };

            // Draw button background
            p.rounded(rect, theme.radius, theme.muted);

            // Draw triangle
            let cx = size / 2.0;
            let cy = size / 2.0;
            let tri_size = 5.0;
            let perp = 4.5;

            let (tip, a, b) = match dir {
                TriangleDir::Up => (
                    (cx, cy - tri_size),
                    (cx - perp, cy + 3.5),
                    (cx + perp, cy + 3.5),
                ),
                TriangleDir::Down => (
                    (cx, cy + tri_size),
                    (cx - perp, cy - 3.5),
                    (cx + perp, cy - 3.5),
                ),
                TriangleDir::Left => (
                    (cx - tri_size, cy),
                    (cx + 3.5, cy - perp),
                    (cx + 3.5, cy + perp),
                ),
                TriangleDir::Right => (
                    (cx + tri_size, cy),
                    (cx - 3.5, cy - perp),
                    (cx - 3.5, cy + perp),
                ),
            };

            // Draw filled triangle using lines
            p.line(tip, a, 1.0, color);
            p.line(a, b, 1.0, color);
            p.line(b, tip, 1.0, color);

            // Accessibility
            p.response().widget_info(|| {
                let mut info = accesskit::NodeInfo::new(Role::Button);
                info.set_label(hover.to_owned());
                info.set_enabled(enabled);
                info
            });
        });

    response.clicked()
}

/// Small button showing a painter-drawn eye; a slash marks a hidden layer.
/// Returns `true` when clicked.
pub(crate) fn eye_button(ui: &mut Ui, visible: bool, hover: &str) -> bool {
    let size = 20.0;
    let response = ui
        .canvas(size, size)
        .focusable()
        .keys(&[])
        .paint(move |p| {
            let rect = Rect::new(0.0, 0.0, size, size);
            let theme = p.theme();
            let color = if p.response().hovered() {
                theme.accent
            } else {
                theme.foreground
            };
            let cx = size / 2.0;
            let cy = size / 2.0;

            // Draw button background
            p.rounded(rect, theme.radius, theme.muted);

            // Eye outline (ellipse approximated with circle)
            p.circle((cx, cy), 7.0, 1.4, color);
            // Pupil (filled circle - width 0 = fill)
            p.circle((cx, cy), 2.0, 0.0, color);
            if !visible {
                // Slash
                p.line((cx - 6.0, cy - 5.0), (cx + 6.0, cy + 5.0), 1.4, color);
            }

            // Accessibility
            p.response().widget_info(|| {
                let mut info = accesskit::NodeInfo::new(Role::Button);
                info.set_label(hover.to_owned());
                info.set_enabled(true);
                info
            });
        });

    response.clicked()
}

/// Small button showing a painter-drawn padlock; an outlined body with an
/// open shackle marks an unlocked layer. Returns `true` when clicked.
pub(crate) fn lock_button(ui: &mut Ui, locked: bool, hover: &str) -> bool {
    let size = 20.0;
    let response = ui
        .canvas(size, size)
        .focusable()
        .keys(&[])
        .paint(move |p| {
            let rect = Rect::new(0.0, 0.0, size, size);
            let theme = p.theme();
            let color = if p.response().hovered() {
                theme.accent
            } else {
                theme.foreground
            };
            let cx = size / 2.0;
            let cy = size / 2.0;
            // Lock body
            let body_x = cx - 5.0;
            let body_y = cy;
            let body_w = 10.0;
            let body_h = 8.0;
            if locked {
                p.rounded(Rect::new(body_x, body_y, body_w, body_h), 2.0, color);
            } else {
                // Outline
                p.line((body_x, body_y), (body_x + body_w, body_y), 1.4, color);
                p.line((body_x + body_w, body_y), (body_x + body_w, body_y + body_h), 1.4, color);
                p.line((body_x + body_w, body_y + body_h), (body_x, body_y + body_h), 1.4, color);
                p.line((body_x, body_y + body_h), (body_x, body_y), 1.4, color);
            }
            // Shackle
            let arcs = if locked { 8 } else { 5 };
            let mut pts: Vec<(f32, f32)> = Vec::new();
            for i in 0..=arcs {
                let a = std::f32::consts::PI + i as f32 * std::f32::consts::PI / 8.0;
                let x = cx + a.cos() * 3.2;
                let y = body_y + a.sin() * 3.2;
                pts.push((x, y));
            }
            if !locked {
                if let Some(&end) = pts.last() {
                    pts.push((end.0, end.1 - 2.5));
                }
            }
            for i in 0..pts.len() - 1 {
                p.line(pts[i], pts[i + 1], 1.4, color);
            }

            // Accessibility
            p.response().widget_info(|| {
                let mut info = accesskit::NodeInfo::new(Role::Button);
                info.set_label(hover.to_owned());
                info.set_enabled(true);
                info
            });
        });

    response.clicked()
}