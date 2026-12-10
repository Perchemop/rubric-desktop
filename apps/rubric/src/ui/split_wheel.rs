//! Split Wheel overlay — 4-zone drop indicator shown when dragging a panel
//! over an existing docked panel.

use crate::ui::panel_manager::SplitZone;
use cpui::{Color, FontId, Pos2, Rect, Ui, Vec2};
use std::time::{Duration, Instant};

/// Animated 4-zone split wheel overlay.
pub struct SplitWheelOverlay {
    pub visible: bool,
    pub center: Pos2,
    pub size: f32,
    pub appear_at: Option<Instant>,
    pub duration: Duration,
}

impl Default for SplitWheelOverlay {
    fn default() -> Self {
        Self {
            visible: false,
            center: Pos2::ZERO,
            size: 80.0,
            appear_at: None,
            duration: Duration::from_millis(100),
        }
    }
}

impl SplitWheelOverlay {
    pub fn show(&mut self, center: Pos2) {
        self.visible = true;
        self.center = center;
        self.appear_at = Some(Instant::now());
    }

    pub fn hide(&mut self) {
        self.visible = false;
        self.appear_at = None;
    }

    /// Alpha for the appear animation (0..=1).
    pub fn alpha(&self) -> f32 {
        match self.appear_at {
            Some(t) => {
                let elapsed = t.elapsed().as_secs_f32();
                let total = self.duration.as_secs_f32().max(0.001);
                (elapsed / total).clamp(0.0, 1.0)
            }
            None => 0.0,
        }
    }

    /// Hit-test a point against the 4 zones. Returns the zone if inside.
    pub fn hit_zone(&self, pos: Pos2) -> Option<SplitZone> {
        if !self.visible {
            return None;
        }
        let rect = Rect::from_center_size(self.center, Vec2::splat(self.size));
        if !rect.contains(pos) {
            return None;
        }
        // Divide into 4 quadrants.
        let dx = pos.x - self.center.x;
        let dy = pos.y - self.center.y;
        let zone = if dx.abs() > dy.abs() {
            if dx < 0.0 {
                SplitZone::Left
            } else {
                SplitZone::Right
            }
        } else if dy < 0.0 {
            SplitZone::Top
        } else {
            SplitZone::Bottom
        };
        Some(zone)
    }

    /// Paint the wheel into the root `Ui`. `active` is the zone currently
    /// under the pointer (highlighted); the whole wheel fades in over
    /// `duration` (100 ms, AC-05).
    pub fn render_in_ui(&self, ui: &mut Ui, active: Option<SplitZone>) {
        if !self.visible {
            return;
        }
        let alpha = self.alpha();
        if alpha <= 0.0 {
            return;
        }
        let fade = |c: Color| -> Color {
            Color::rgba(c.r(), c.g(), c.b(), (c.a() as f32 * alpha).round() as u8)
        };
        let accent = Color::rgb(80, 140, 220);
        let ink = Color::WHITE;
        let hot = Color::rgb(255, 200, 90);

        let rect = Rect::from_center_size(self.center, Vec2::splat(self.size));
        
        // Draw using custom area
        ui.custom_area(|p| {
            let center = self.center;
            let size = self.size;
            
            p.circle_filled(center, size * 0.62, fade(accent.alpha(0.25)));
            p.rect_stroke(rect, 6.0, (1.5, fade(accent)), cpui::StrokeKind::Inside);

            // One arrow per zone; the active zone draws hotter and larger so the
            // drop target is unmistakable (AC-04 zone highlight).
            let arrows: [(SplitZone, Pos2, cpui::Align2, f32); 4] = [
                (
                    SplitZone::Left,
                    cpui::pos2(rect.min.x, rect.center().y),
                    cpui::Align2::RIGHT_CENTER,
                    14.0,
                ),
                (
                    SplitZone::Right,
                    cpui::pos2(rect.max.x, rect.center().y),
                    cpui::Align2::LEFT_CENTER,
                    14.0,
                ),
                (
                    SplitZone::Top,
                    cpui::pos2(rect.center().x, rect.min.y),
                    cpui::Align2::CENTER_BOTTOM,
                    14.0,
                ),
                (
                    SplitZone::Bottom,
                    cpui::pos2(rect.center().x, rect.max.y),
                    cpui::Align2::CENTER_TOP,
                    14.0,
                ),
            ];
            for (zone, pos, anchor, size) in arrows {
                let is_active = active == Some(zone);
                let glyph = match zone {
                    SplitZone::Left => "\u{25c0}",
                    SplitZone::Right => "\u{25b6}",
                    SplitZone::Top => "\u{25b2}",
                    SplitZone::Bottom => "\u{25bc}",
                };
                p.text(
                    pos,
                    anchor,
                    glyph,
                    FontId::proportional(if is_active { size * 1.3 } else { size }),
                    fade(if is_active { hot } else { ink }),
                );
            }
        });
    }
}