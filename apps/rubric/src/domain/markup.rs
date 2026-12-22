//! Markup entities: what a user draws on a page.
//!
//! Core types: [`MarkupKind`], [`ToolGroup`], [`Markup`], [`MarkupGeometry`],
//! [`ReviewStatus`] and [`Corner`]. Comments, measurements and stamp presets
//! live in their own modules ([`crate::domain::markup_comment`],
//! [`crate::domain::markup_measurement`], [`crate::domain::markup_stamp`]) and
//! are re-exported through [`crate::domain::mod`].

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use super::geom::{self, Pt, Rect};
pub use super::markup_comment::Comment;
use super::markup_geometry::{
    distance_to_segment, ellipse_contains, point_in_polygon, polyline_hit,
};
pub use super::markup_geometry::{text_box_rect, text_line_height, MarkupGeometry};
use super::markup_measurement::Measurement;
use super::markup_stamp::{StampContent, StampPreset};
use super::style::{palette, Color, FillMode, MarkupStyle};
use super::units::{self, MeasureKind, Scale};

/// The tool / shape family of a markup.
///
/// This is deliberately a flat enum rather than a trait object tree: it is
/// trivially serialisable, exhaustively matchable, and cheap to clone.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MarkupKind {
    // Text markups
    Highlight,
    Strikeout,
    Underline,
    Squiggly,
    Text,
    Callout,
    Note,
    Stamp,
    Legend,
    // Shape markups
    Rectangle,
    Ellipse,
    Cloud,
    Polygon,
    Polyline,
    // Path markups
    Line,
    Arrow,
    Ink,
    // Measurements
    MeasureLength,
    MeasurePerimeter,
    MeasureArea,
    MeasureAngle,
    MeasureDiameter,
    MeasureRadius,
    MeasureCount,
}

/// Broad grouping used to lay out the tool palette.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ToolGroup {
    Review,
    Shapes,
    Paths,
    Measure,
}

impl MarkupKind {
    pub const ALL: [MarkupKind; 24] = [
        MarkupKind::Highlight,
        MarkupKind::Strikeout,
        MarkupKind::Underline,
        MarkupKind::Squiggly,
        MarkupKind::Text,
        MarkupKind::Callout,
        MarkupKind::Note,
        MarkupKind::Stamp,
        MarkupKind::Legend,
        MarkupKind::Rectangle,
        MarkupKind::Ellipse,
        MarkupKind::Cloud,
        MarkupKind::Polygon,
        MarkupKind::Polyline,
        MarkupKind::Line,
        MarkupKind::Arrow,
        MarkupKind::Ink,
        MarkupKind::MeasureLength,
        MarkupKind::MeasurePerimeter,
        MarkupKind::MeasureArea,
        MarkupKind::MeasureAngle,
        MarkupKind::MeasureDiameter,
        MarkupKind::MeasureRadius,
        MarkupKind::MeasureCount,
    ];

    pub fn label(self) -> &'static str {
        match self {
            MarkupKind::Highlight => "Highlight",
            MarkupKind::Strikeout => "Strikeout",
            MarkupKind::Underline => "Underline",
            MarkupKind::Squiggly => "Squiggly",
            MarkupKind::Text => "Text Box",
            MarkupKind::Callout => "Callout",
            MarkupKind::Note => "Sticky Note",
            MarkupKind::Stamp => "Stamp",
            MarkupKind::Legend => "Legend",
            MarkupKind::Rectangle => "Rectangle",
            MarkupKind::Ellipse => "Ellipse",
            MarkupKind::Cloud => "Cloud",
            MarkupKind::Polygon => "Polygon",
            MarkupKind::Polyline => "Polyline",
            MarkupKind::Line => "Line",
            MarkupKind::Arrow => "Arrow",
            MarkupKind::Ink => "Pen",
            MarkupKind::MeasureLength => "Length",
            MarkupKind::MeasurePerimeter => "Perimeter",
            MarkupKind::MeasureArea => "Area",
            MarkupKind::MeasureAngle => "Angle",
            MarkupKind::MeasureDiameter => "Diameter",
            MarkupKind::MeasureRadius => "Radius",
            MarkupKind::MeasureCount => "Count",
        }
    }

    pub fn group(self) -> ToolGroup {
        match self {
            MarkupKind::Highlight
            | MarkupKind::Strikeout
            | MarkupKind::Underline
            | MarkupKind::Squiggly
            | MarkupKind::Text
            | MarkupKind::Callout
            | MarkupKind::Note
            | MarkupKind::Stamp
            | MarkupKind::Legend => ToolGroup::Review,
            MarkupKind::Rectangle
            | MarkupKind::Ellipse
            | MarkupKind::Cloud
            | MarkupKind::Polygon => ToolGroup::Shapes,
            MarkupKind::Polyline | MarkupKind::Line | MarkupKind::Arrow | MarkupKind::Ink => {
                ToolGroup::Paths
            }
            MarkupKind::MeasureLength
            | MarkupKind::MeasurePerimeter
            | MarkupKind::MeasureArea
            | MarkupKind::MeasureAngle
            | MarkupKind::MeasureDiameter
            | MarkupKind::MeasureRadius
            | MarkupKind::MeasureCount => ToolGroup::Measure,
        }
    }

    pub fn is_measure(self) -> bool {
        self.group() == ToolGroup::Measure
    }

    /// Whether this markup kind can be assigned to a takeoff condition
    /// (all measure kinds except Angle).
    pub fn is_assignable_to_condition(self) -> bool {
        matches!(
            self,
            MarkupKind::MeasureLength
                | MarkupKind::MeasurePerimeter
                | MarkupKind::MeasureArea
                | MarkupKind::MeasureDiameter
                | MarkupKind::MeasureRadius
                | MarkupKind::MeasureCount
        )
    }

    /// The measurement quantity this tool produces, if any.
    pub fn measure_kind(self) -> Option<MeasureKind> {
        Some(match self {
            MarkupKind::MeasureLength => MeasureKind::Length,
            MarkupKind::MeasurePerimeter => MeasureKind::Perimeter,
            MarkupKind::MeasureArea => MeasureKind::Area,
            MarkupKind::MeasureAngle => MeasureKind::Angle,
            MarkupKind::MeasureDiameter => MeasureKind::Diameter,
            MarkupKind::MeasureRadius => MeasureKind::Radius,
            MarkupKind::MeasureCount => MeasureKind::Count,
            _ => return None,
        })
    }

    /// Default review colour per tool family.
    pub fn default_style(self) -> MarkupStyle {
        let base = MarkupStyle::default();
        match self {
            MarkupKind::Highlight => base
                .with_stroke(palette::YELLOW)
                .with_width(14.0)
                .with_fill_mode(FillMode::Highlight),
            MarkupKind::Strikeout | MarkupKind::Underline | MarkupKind::Squiggly => {
                base.with_stroke(palette::RED).with_width(2.0)
            }
            MarkupKind::Text | MarkupKind::Note | MarkupKind::Callout => {
                base.with_stroke(palette::BLACK)
            }
            MarkupKind::Stamp => base.with_stroke(palette::GREEN).with_width(3.0),
            // v0.8.10 P1 (spec R3): the legend is a neutral panel-coloured
            // box with a border; the status swatches keep their own colours.
            MarkupKind::Legend => MarkupStyle {
                stroke: palette::GREY,
                fill: Color::rgb(246, 247, 250),
                fill_mode: FillMode::Solid,
                width: 1.5,
                ..base
            },
            MarkupKind::Cloud => base
                .with_stroke(palette::BLUE)
                .with_width(2.0)
                .with_fill_mode(FillMode::None),
            MarkupKind::Ink => base.with_stroke(palette::RED).with_width(2.5),
            MarkupKind::MeasureLength
            | MarkupKind::MeasurePerimeter
            | MarkupKind::MeasureArea
            | MarkupKind::MeasureAngle
            | MarkupKind::MeasureDiameter
            | MarkupKind::MeasureRadius => base.with_stroke(palette::TEAL).with_width(1.5),
            _ => base,
        }
    }
}

impl MarkupStyle {
    fn with_fill_mode(mut self, m: FillMode) -> Self {
        self.fill_mode = m;
        self
    }
}

/// Review workflow status (spec F-301).
///
/// The four-state set is `Open` / `In review` / `Approved` / `Rejected`. It
/// supersedes an earlier, larger enum; no released files exist, so old status
/// strings are intentionally not accepted on load.
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default, Serialize, Deserialize,
)]
#[serde(rename_all = "snake_case")]
pub enum ReviewStatus {
    /// Newly created and not yet picked up by a reviewer (default).
    #[default]
    Open,
    /// Actively being reviewed.
    InReview,
    /// Signed off.
    Approved,
    /// Not accepted.
    Rejected,
}

impl ReviewStatus {
    /// All statuses in display order (status picker / legend).
    pub const ALL: [ReviewStatus; 4] = [
        ReviewStatus::Open,
        ReviewStatus::InReview,
        ReviewStatus::Approved,
        ReviewStatus::Rejected,
    ];

    /// Human-readable label shown in the UI.
    pub fn label(self) -> &'static str {
        match self {
            ReviewStatus::Open => "Open",
            ReviewStatus::InReview => "In review",
            ReviewStatus::Approved => "Approved",
            ReviewStatus::Rejected => "Rejected",
        }
    }

    /// Legend/indicator colour (spec F-305). Every status has a distinct hue.
    pub fn color(self) -> Color {
        match self {
            ReviewStatus::Open => palette::GREY,
            ReviewStatus::InReview => palette::AMBER,
            ReviewStatus::Approved => palette::GREEN,
            ReviewStatus::Rejected => palette::RED,
        }
    }

    /// A darkened variant of [`ReviewStatus::color`] that is safe to draw as
    /// *text* on the light chrome: every variant clears WCAG AA normal text
    /// (≥ 4.5:1) against the light panel and its faint stripe. The bright
    /// legend hues do not (the amber swatch is only ≈ 1.9:1 on white), so the
    /// Markups List status column uses this instead of the swatch colour
    /// (full-app audit, Markups List status text).
    pub fn text_color(self) -> Color {
        match self {
            ReviewStatus::Open => Color::rgb(90, 95, 110),
            ReviewStatus::InReview => Color::rgb(150, 95, 0),
            ReviewStatus::Approved => Color::rgb(20, 110, 60),
            ReviewStatus::Rejected => Color::rgb(170, 30, 25),
        }
    }

    /// The on-page Legend swatch colour (v0.8.10 P3, spec R3/R7): same hue as
    /// [`ReviewStatus::color`] but every variant is darkened far enough to
    /// clear WCAG AA-large (>= 3:1, non-text contrast per WCAG 1.4.11) against
    /// the always-paper-white page and the Legend box fill (246, 247, 250).
    /// The bright status hues do not: amber is only about 1.8:1 and green
    /// about 2.8:1 on the box fill. The side panel legend keeps the bright
    /// [`color()`] on its panel surface (unchanged); only the canvas Legend
    /// paint uses this variant, and the canvas outline keeps each swatch's
    /// boundary legible even where a light hue would sit faintly on white.
    pub fn swatch_color(self) -> Color {
        match self {
            ReviewStatus::Open => Color::rgb(107, 114, 128),
            ReviewStatus::InReview => Color::rgb(146, 64, 14),
            ReviewStatus::Approved => Color::rgb(21, 128, 61),
            ReviewStatus::Rejected => Color::rgb(153, 27, 27),
        }
    }
}

/// A corner of a bounding-box markup that can be dragged to resize it
/// (v0.4 gap #5: resize grips).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Corner {
    #[default]
    TopLeft,
    TopRight,
    BottomLeft,
    BottomRight,
}

/// A single markup on a page.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Markup {
    pub id: Uuid,
    /// Index of the page this markup lives on.
    pub page: usize,
    pub kind: MarkupKind,
    pub geometry: MarkupGeometry,
    pub style: MarkupStyle,
    pub author: String,
    pub subject: String,
    #[serde(default)]
    pub status: ReviewStatus,
    /// Legacy free-form group label (from early tool-set presets). Kept for
    /// serialization compatibility; it is not the visibility/lock layer.
    /// Use [`Markup::layer_id`] for layer membership.
    #[serde(default)]
    pub layer: Option<String>,
    /// Id of the [`super::document::Layer`] this markup belongs to.
    ///
    /// `None` means the document's default layer. Legacy files have no such
    /// field and therefore migrate onto the default layer automatically.
    #[serde(default)]
    pub layer_id: Option<Uuid>,
    /// Per-markup lock. Layer locking lives on [`super::document::Layer`].
    #[serde(default)]
    pub locked: bool,
    #[serde(default)]
    pub comments: Vec<Comment>,
    #[serde(default)]
    pub condition_id: Option<Uuid>,
    #[serde(default)]
    pub measurement: Option<Measurement>,
    /// Built-in stamp preset drawn inside the stamp bounds (spec F-111).
    ///
    /// `None` means a legacy or blank stamp: renderers draw the plain stamp
    /// rectangle only. Only meaningful when [`Markup::kind`] is
    /// [`MarkupKind::Stamp`]; other kinds ignore it. Legacy files have no such
    /// field and therefore load with no preset.
    #[serde(default)]
    pub stamp: Option<StampPreset>,
    /// Reviewer-supplied text for a custom stamp (v0.8.3 spec R6-R8).
    ///
    /// Only meaningful when [`Markup::kind`] is [`MarkupKind::Stamp`]. Set
    /// together with `stamp: Some(preset)` (the preset marks the stamp as
    /// attached and supplies the amber in-progress colour); when both are
    /// present the custom text is what renderers draw. Text is validated by
    /// [`super::markup_stamp::validate_custom_stamp_text`] before storing:
    /// trimmed, non-empty, at most 32 characters, no control characters.
    /// Older project files have no such field and load with `None` via the
    /// serde default, so v0.8.2 projects deserialize unchanged.
    #[serde(default)]
    pub custom_stamp: Option<String>,
    /// File path for an image stamp (v0.8.6 spec: image stamps).
    ///
    /// Only meaningful when [`Markup::kind`] is [`MarkupKind::Stamp`] and
    /// `stamp` is `Some(StampPreset::Image)`. The path is stored as a string
    /// so it serializes compatibly; renderers load the image at draw time.
    #[serde(default)]
    pub image_stamp_path: Option<String>,
    pub created: DateTime<Utc>,
    pub modified: DateTime<Utc>,
}

impl Markup {
    pub fn new(
        page: usize,
        kind: MarkupKind,
        geometry: MarkupGeometry,
        author: impl Into<String>,
    ) -> Self {
        let now = Utc::now();
        Self {
            id: Uuid::new_v4(),
            page,
            kind,
            geometry,
            style: kind.default_style(),
            author: author.into(),
            subject: kind.label().to_string(),
            status: ReviewStatus::Open,
            layer: None,
            layer_id: None,
            locked: false,
            comments: Vec::new(),
            condition_id: None,
            measurement: None,
            stamp: None,
            custom_stamp: None,
            image_stamp_path: None,
            created: now,
            modified: now,
        }
    }

    pub fn with_style(mut self, style: MarkupStyle) -> Self {
        self.style = style;
        self.style.font_size = self.style.font_size.max(6.0);
        self
    }

    /// Assign this markup to a layer (builder form). `None` would mean the
    /// default layer, so only explicit ids are accepted here.
    pub fn with_layer(mut self, layer_id: Uuid) -> Self {
        self.layer_id = Some(layer_id);
        self
    }

    /// Attach a built-in stamp preset (builder form).
    ///
    /// Only meaningful when the markup's kind is [`MarkupKind::Stamp`]; other
    /// kinds ignore the preset. The preset supplies the drawn content and
    /// colour; callers should also apply [`StampPreset::color`] to the style.
    pub fn with_stamp(mut self, preset: StampPreset) -> Self {
        self.stamp = Some(preset);
        self
    }

    /// Attach an image file path to an image stamp (builder form).
    ///
    /// Only meaningful when the markup's kind is [`MarkupKind::Stamp`] and
    /// `stamp` is `Some(StampPreset::Image)`.
    pub fn with_image_stamp(mut self, path: String) -> Self {
        self.image_stamp_path = Some(path);
        self
    }

    /// What this markup's stamp draws (v0.8.3 spec R6-R8, v0.8.6 image stamps).
    ///
    /// Custom text wins over the built-in preset when both are set (the
    /// custom-text stamp keeps its `stamp` marker); otherwise the preset's
    /// word or glyph is drawn. For `StampPreset::Image`, returns an
    /// `Image` variant with the stored file path. `None` when no stamp is
    /// attached at all.
    pub fn stamp_content(&self) -> Option<StampContent> {
        if let Some(text) = &self.custom_stamp {
            return Some(StampContent::Custom { text: text.clone() });
        }
        match self.stamp {
            Some(StampPreset::Image) => self.image_stamp_path.clone().map(StampContent::image),
            Some(preset) => Some(StampContent::from_preset(preset)),
            None => None,
        }
    }

    /// Tight bounding box in page points.
    ///
    /// For text markups the height is estimated from the markup's own
    /// `style.font_size` (see `text_box_rect`), so a 24 pt text occupies its
    /// drawn height; the geometry-only [`MarkupGeometry::bounds`] estimate
    /// falls back to the default font size.
    pub fn bounds(&self) -> Rect {
        match &self.geometry {
            MarkupGeometry::Text { at, wrap, text } => {
                text_box_rect(*at, *wrap, text, self.style.font_size)
            }
            _ => self.geometry.bounds(),
        }
    }

    /// Hit test with a tolerance in page points.
    ///
    /// Filled closed shapes hit anywhere inside; unfilled (stroke-only) shapes
    /// hit only near their outline, within `tolerance` of an edge or segment.
    /// Highlights keep full-bounds hits and the remaining geometry kinds keep
    /// their existing behaviour. The signature is stable for the UI layer.
    pub fn hit_test(&self, p: Pt, tolerance: f32) -> bool {
        let tolerance = tolerance.max(0.0);
        let filled = self.style.fill_mode != FillMode::None;
        match &self.geometry {
            MarkupGeometry::Bounds(r) => match self.kind {
                MarkupKind::Rectangle => {
                    if filled {
                        r.expanded(tolerance).contains(p)
                    } else {
                        distance_to_rect_border(*r, p) <= tolerance
                    }
                }
                MarkupKind::Ellipse => {
                    if filled {
                        ellipse_contains(r.expanded(tolerance), p)
                    } else {
                        // Empty interior: hit only in the band around the
                        // elliptical edge (inside outer, outside inner).
                        ellipse_contains(r.expanded(tolerance), p)
                            && !ellipse_contains(r.expanded(-tolerance), p)
                    }
                }
                MarkupKind::Cloud => {
                    // Approximation: a revision cloud is drawn as scalloped
                    // bumps straddling the rectangle perimeter; the exact
                    // scallop path lives in the renderer. Hit-testing therefore
                    // uses the underlying rectangle border (unfilled) or the
                    // rectangle interior (filled) as a close approximation.
                    if filled {
                        r.expanded(tolerance).contains(p)
                    } else {
                        distance_to_rect_border(*r, p) <= tolerance
                    }
                }
                _ => {
                    // Text-ish markups and highlights are hit anywhere in their
                    // bounds; other unfilled bounds hit within an edge band.
                    if self.kind == MarkupKind::Highlight || filled {
                        r.expanded(tolerance).contains(p)
                    } else {
                        let outer = r.expanded(tolerance);
                        let inner = Rect::new(
                            r.x + tolerance,
                            r.y + tolerance,
                            (r.w - 2.0 * tolerance).max(0.0),
                            (r.h - 2.0 * tolerance).max(0.0),
                        );
                        outer.contains(p) && !inner.contains(p)
                    }
                }
            },
            MarkupGeometry::Segment { a, b } => {
                distance_to_segment(p, *a, *b) <= tolerance.max(3.0)
            }
            MarkupGeometry::Path { points, closed } => {
                let tol = tolerance.max(3.0);
                polyline_hit(p, points, *closed, tol)
                    || (*closed && filled && point_in_polygon(points, p))
            }
            MarkupGeometry::Ink { strokes } => strokes
                .iter()
                .any(|s| polyline_hit(p, s, false, tolerance.max(3.0))),
            MarkupGeometry::Text { at, wrap, text } => {
                text_box_rect(*at, *wrap, text, self.style.font_size)
                    .expanded(tolerance)
                    .contains(p)
            }
            MarkupGeometry::Callout { rect, tail, .. } => {
                rect.expanded(tolerance).contains(p) || p.distance(*tail) <= tolerance.max(4.0)
            }
            MarkupGeometry::Angle { a, vertex, b } => {
                p.distance(*vertex) <= tolerance.max(4.0)
                    || distance_to_segment(p, *vertex, *a) <= tolerance.max(3.0)
                    || distance_to_segment(p, *vertex, *b) <= tolerance.max(3.0)
            }
            MarkupGeometry::Count { at, .. } => p.distance(*at) <= tolerance.max(10.0),
            MarkupGeometry::TextAnchor { .. } => {
                self.geometry.bounds().expanded(tolerance).contains(p)
            }
        }
    }

    /// Recompute the measurement (if this is a measure markup) using `scale`.
    ///
    /// A measure kind whose geometry does not fit it (possible for imported or
    /// hand-edited files, e.g. a length measure carrying path geometry) is
    /// left with no measurement rather than a misleading zero value.
    /// Non-measure kinds always clear the measurement. An open perimeter
    /// measures only its drawn segments; a closed one adds the closing edge.
    pub fn recompute_measurement(&mut self, points: Scale) {
        let Some(kind) = self.kind.measure_kind() else {
            self.measurement = None;
            return;
        };
        let raw = match (&self.geometry, kind) {
            (MarkupGeometry::Segment { a, b }, MeasureKind::Length)
            | (MarkupGeometry::Segment { a, b }, MeasureKind::Diameter)
            | (MarkupGeometry::Segment { a, b }, MeasureKind::Radius) => {
                Some(a.distance(*b) as f64)
            }
            (MarkupGeometry::Path { points, closed }, MeasureKind::Perimeter) => {
                let length = if *closed {
                    geom::closed_path_length(points)
                } else {
                    geom::path_length(points)
                };
                Some(length as f64)
            }
            (MarkupGeometry::Path { points, .. }, MeasureKind::Area) => {
                Some(geom::polygon_area(points) as f64)
            }
            (MarkupGeometry::Angle { a, vertex, b }, MeasureKind::Angle) => {
                Some(geom::angle_degrees(*a, *vertex, *b) as f64)
            }
            (MarkupGeometry::Count { number, .. }, MeasureKind::Count) => Some(*number as f64),
            // Unmatched kind/geometry pair: no measurement, not a fake zero.
            _ => None,
        };
        let Some(raw) = raw else {
            self.measurement = None;
            return;
        };
        // Radius is half the segment length; diameter is the full length.
        let raw = match kind {
            MeasureKind::Radius => raw / 2.0,
            _ => raw,
        };
        let value = match kind {
            MeasureKind::Angle | MeasureKind::Count => raw,
            MeasureKind::Area => raw * (points.units_per_point * points.units_per_point),
            _ => points.points_to_units(raw),
        };
        self.measurement = Some(Measurement {
            kind,
            value,
            value_points: raw,
        });
    }

    /// Replace the visual style without changing geometry, metadata, review
    /// status, lock state, comments or measurements. Refreshes `modified`.
    pub fn apply_style(&mut self, style: MarkupStyle) {
        self.style = style;
        self.style.font_size = self.style.font_size.max(6.0);
        self.touch();
    }

    /// Append a comment authored by `author` and return its id.
    ///
    /// Whitespace-only text is refused (`None`) so a note pin cannot collect
    /// empty entries from a stray Enter. Refreshes `modified` on success.
    pub fn add_comment(
        &mut self,
        author: impl Into<String>,
        text: impl Into<String>,
    ) -> Option<Uuid> {
        let text = text.into();
        if text.trim().is_empty() {
            return None;
        }
        let comment = Comment::new(author, text);
        let id = comment.id;
        self.comments.push(comment);
        self.touch();
        Some(id)
    }

    pub fn touch(&mut self) {
        self.modified = Utc::now();
    }

    /// Plain-text summary line used in lists and exports.
    ///
    /// Measurement values are formatted in raw PDF points (uncalibrated); use
    /// [`Markup::summary_with`] to format them in a page's display unit, as
    /// the canvas does.
    pub fn summary(&self) -> String {
        self.summary_with(Scale::PAPER)
    }

    /// Plain-text summary line, formatting any measurement in `scale`'s
    /// display unit.
    ///
    /// The value is recomputed from the stored raw points exactly as
    /// [`Markup::recompute_measurement`] does, so a calibrated page lists
    /// `10.000 ft` where the canvas shows `10.000 ft`.
    pub fn summary_with(&self, scale: Scale) -> String {
        let mut s = self.subject.clone();
        if let Some(m) = &self.measurement {
            s.push_str(": ");
            let value = match m.kind {
                MeasureKind::Angle | MeasureKind::Count => m.value_points,
                _ => scale.points_to_units(m.value_points),
            };
            s.push_str(&units::format_value(m.kind, scale.unit, value));
        }
        s
    }

    /// A short colour/kind-free description used by tests and logs.
    pub fn describe(&self) -> String {
        format!("{:?} on page {} by {}", self.kind, self.page, self.author)
    }

    /// Resize the markup's bounding-box geometry from `corner` towards `pt`.
    ///
    /// Only `Bounds` geometry is resized; every other geometry kind returns
    /// `false` unchanged. The corner opposite `corner` stays fixed and `pt`
    /// becomes the new position of `corner`. Width/height are clamped to 1 pt
    /// so the markup can never collapse to zero size. Returns `true` when the
    /// geometry changed (v0.4 gap #5: resize grips).
    pub fn resize_bounds(&mut self, corner: Corner, pt: Pt) -> bool {
        let MarkupGeometry::Bounds(r) = &mut self.geometry else {
            return false;
        };
        let old_right = r.right();
        let old_bottom = r.bottom();
        let old_left = r.x;
        let old_top = r.y;
        match corner {
            Corner::TopLeft => {
                r.x = pt.x.min(old_right - 1.0);
                r.y = pt.y.min(old_bottom - 1.0);
                r.w = (old_right - r.x).max(1.0);
                r.h = (old_bottom - r.y).max(1.0);
            }
            Corner::TopRight => {
                r.w = (pt.x.max(old_left + 1.0) - old_left).max(1.0);
                r.y = pt.y.min(old_bottom - 1.0);
                r.h = (old_bottom - r.y).max(1.0);
            }
            Corner::BottomLeft => {
                r.x = pt.x.min(old_right - 1.0);
                r.w = (old_right - r.x).max(1.0);
                r.h = (pt.y.max(old_top + 1.0) - old_top).max(1.0);
            }
            Corner::BottomRight => {
                r.w = (pt.x.max(old_left + 1.0) - old_left).max(1.0);
                r.h = (pt.y.max(old_top + 1.0) - old_top).max(1.0);
            }
        }
        true
    }

    /// Structural, user-draggable points of this geometry, in a stable index
    /// order for [`Markup::move_point`] (v0.4 gap #5 follow-up: endpoint and
    /// vertex editing).
    ///
    /// Segments expose their two endpoints, paths every vertex, angles all
    /// three points. Kinds without meaningful per-point reshaping — bounding
    /// box shapes use [`Markup::resize_bounds`], and ink/text/callout/count
    /// keep their whole-markup move — return an empty vector.
    pub fn draggable_points(&self) -> Vec<Pt> {
        match &self.geometry {
            MarkupGeometry::Segment { a, b } => vec![*a, *b],
            MarkupGeometry::Path { points, .. } => points.clone(),
            MarkupGeometry::Angle { a, vertex, b } => vec![*a, *vertex, *b],
            MarkupGeometry::TextAnchor { at, .. } => vec![*at],
            _ => Vec::new(),
        }
    }

    /// Move the draggable point at `index` (see [`Markup::draggable_points`])
    /// to `pt`. Returns `true` when the geometry changed; out-of-range indices
    /// and no-op moves return `false`.
    ///
    /// Lock is enforced by the caller (the canvas checks
    /// `is_markup_editable`), matching [`Markup::resize_bounds`]. Measurements
    /// are *not* recomputed here — the caller recomputes for measure kinds
    /// after a successful move.
    pub fn move_point(&mut self, index: usize, pt: Pt) -> bool {
        match &mut self.geometry {
            MarkupGeometry::Segment { a, b } => match index {
                0 => Self::set_if_changed(a, pt),
                1 => Self::set_if_changed(b, pt),
                _ => false,
            },
            MarkupGeometry::Path { points, .. } => points
                .get_mut(index)
                .is_some_and(|p| Self::set_if_changed(p, pt)),
            MarkupGeometry::Angle { a, vertex, b } => match index {
                0 => Self::set_if_changed(a, pt),
                1 => Self::set_if_changed(vertex, pt),
                2 => Self::set_if_changed(b, pt),
                _ => false,
            },
            MarkupGeometry::TextAnchor { at, .. } => index == 0 && Self::set_if_changed(at, pt),
            _ => false,
        }
    }

    /// Assign `pt` to `slot`, reporting whether the value changed.
    fn set_if_changed(slot: &mut Pt, pt: Pt) -> bool {
        if *slot == pt {
            false
        } else {
            *slot = pt;
            true
        }
    }
}

/// How many [`MarkupKind::MeasureCount`] markers lie on `page`.
///
/// Used for the page's running count total; this counts markers independently
/// of the numbers stored on them.
pub fn count_markers_on_page<'a>(
    markups: impl IntoIterator<Item = &'a Markup>,
    page: usize,
) -> u32 {
    markups
        .into_iter()
        .filter(|m| m.page == page && m.kind == MarkupKind::MeasureCount)
        .count() as u32
}

/// The number for the next count marker placed on `page`.
///
/// One more than the highest number already on the page, so deleting a marker
/// never reissues its number. Numbering restarts at `1` on each page.
pub fn next_count_number<'a>(markups: impl IntoIterator<Item = &'a Markup>, page: usize) -> u32 {
    markups
        .into_iter()
        .filter(|m| m.page == page && m.kind == MarkupKind::MeasureCount)
        .filter_map(|m| match &m.geometry {
            MarkupGeometry::Count { number, .. } => Some(*number),
            _ => None,
        })
        .max()
        .map_or(1, |n| n.saturating_add(1))
}

/// Human-readable running-total label for `total` count markers, e.g.
/// `3 count`.
pub fn count_total_label(total: u32) -> String {
    units::format_value(
        MeasureKind::Count,
        units::MeasureUnit::Point,
        f64::from(total),
    )
}

impl MarkupStyle {
    pub fn dash_color(&self) -> Color {
        self.stroke
    }

    pub fn dash_segments(&self) -> Option<[f32; 2]> {
        self.dash.segments(self.width)
    }
}

/// Minimum distance from `p` to the four edges of `r` (its border).
fn distance_to_rect_border(r: Rect, p: Pt) -> f32 {
    let tl = Pt::new(r.x, r.y);
    let tr = Pt::new(r.right(), r.y);
    let br = Pt::new(r.right(), r.bottom());
    let bl = Pt::new(r.x, r.bottom());
    distance_to_segment(p, tl, tr)
        .min(distance_to_segment(p, tr, br))
        .min(distance_to_segment(p, br, bl))
        .min(distance_to_segment(p, bl, tl))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scale() -> Scale {
        Scale::new(units::MeasureUnit::Foot, 1.0 / 72.0) // 1 in = 1 ft
    }

    #[test]
    fn length_measurement_uses_scale() {
        let mut m = Markup::new(
            0,
            MarkupKind::MeasureLength,
            MarkupGeometry::Segment {
                a: Pt::new(0.0, 0.0),
                b: Pt::new(720.0, 0.0),
            },
            "tester",
        );
        m.recompute_measurement(scale());
        let meas = m.measurement.unwrap();
        assert!(
            (meas.value - 10.0).abs() < 1e-6,
            "720 pt = 10 ft, got {}",
            meas.value
        );
    }

    #[test]
    fn area_measurement_is_squared() {
        let mut m = Markup::new(
            0,
            MarkupKind::MeasureArea,
            MarkupGeometry::Path {
                points: vec![
                    Pt::new(0.0, 0.0),
                    Pt::new(72.0, 0.0),
                    Pt::new(72.0, 72.0),
                    Pt::new(0.0, 72.0),
                ],
                closed: true,
            },
            "tester",
        );
        m.recompute_measurement(scale());
        // 1 in x 1 in = 1 ft x 1 ft = 1 ft².
        assert!((m.measurement.unwrap().value - 1.0).abs() < 1e-6);
    }

    #[test]
    fn radius_is_half_diameter() {
        let geom = MarkupGeometry::Segment {
            a: Pt::new(0.0, 0.0),
            b: Pt::new(100.0, 0.0),
        };
        let mut d = Markup::new(0, MarkupKind::MeasureDiameter, geom.clone(), "t");
        let mut r = Markup::new(0, MarkupKind::MeasureRadius, geom, "t");
        d.recompute_measurement(Scale::PAPER);
        r.recompute_measurement(Scale::PAPER);
        assert!((d.measurement.unwrap().value - 100.0).abs() < 1e-6);
        assert!((r.measurement.unwrap().value - 50.0).abs() < 1e-6);
    }

    #[test]
    fn perimeter_measurement_honours_the_closed_flag() {
        // Three sides of a 72 pt square: 216 pt drawn, 288 pt when closed.
        let points = vec![
            Pt::new(0.0, 0.0),
            Pt::new(72.0, 0.0),
            Pt::new(72.0, 72.0),
            Pt::new(0.0, 72.0),
        ];
        let mut open = Markup::new(
            0,
            MarkupKind::MeasurePerimeter,
            MarkupGeometry::Path {
                points: points.clone(),
                closed: false,
            },
            "t",
        );
        open.recompute_measurement(Scale::PAPER);
        assert!(
            (open.measurement.unwrap().value_points - 216.0).abs() < 1e-6,
            "an open perimeter measures only the drawn segments"
        );

        let mut closed = Markup::new(
            0,
            MarkupKind::MeasurePerimeter,
            MarkupGeometry::Path {
                points,
                closed: true,
            },
            "t",
        );
        closed.recompute_measurement(Scale::PAPER);
        assert!(
            (closed.measurement.unwrap().value_points - 288.0).abs() < 1e-6,
            "a closed perimeter adds the closing segment"
        );
    }

    #[test]
    fn mismatched_measure_kind_and_geometry_leaves_no_measurement() {
        // Importers can pair a measure kind with alien geometry; the markup
        // must carry no measurement rather than a misleading zero.
        let mut m = Markup::new(
            0,
            MarkupKind::MeasureLength,
            MarkupGeometry::Path {
                points: vec![Pt::new(0.0, 0.0), Pt::new(72.0, 0.0)],
                closed: false,
            },
            "t",
        );
        m.recompute_measurement(Scale::PAPER);
        assert_eq!(m.measurement, None);

        // Non-measure kinds still clear a stale measurement.
        let mut r = Markup::new(
            0,
            MarkupKind::Rectangle,
            MarkupGeometry::Bounds(Rect::new(0.0, 0.0, 10.0, 10.0)),
            "t",
        );
        r.measurement = Some(Measurement {
            kind: MeasureKind::Length,
            value: 1.0,
            value_points: 1.0,
        });
        r.recompute_measurement(Scale::PAPER);
        assert_eq!(r.measurement, None);
    }

    #[test]
    fn summary_formats_measurements_in_the_page_unit() {
        let mut m = Markup::new(
            0,
            MarkupKind::MeasureLength,
            MarkupGeometry::Segment {
                a: Pt::new(0.0, 0.0),
                b: Pt::new(720.0, 0.0),
            },
            "t",
        );
        m.recompute_measurement(scale()); // 1 in = 1 ft
        assert_eq!(
            m.summary(),
            "Length: 720.000 pt",
            "uncalibrated fallback formats raw points"
        );
        assert_eq!(
            m.summary_with(scale()),
            "Length: 10.000 ft",
            "the page's display unit, as the canvas shows it"
        );
    }

    #[test]
    fn hit_testing_segment_and_bounds() {
        let seg = Markup::new(
            0,
            MarkupKind::Line,
            MarkupGeometry::Segment {
                a: Pt::new(0.0, 0.0),
                b: Pt::new(100.0, 0.0),
            },
            "t",
        );
        assert!(seg.hit_test(Pt::new(50.0, 1.0), 2.0));
        assert!(!seg.hit_test(Pt::new(50.0, 40.0), 2.0));

        let rect = Markup::new(
            0,
            MarkupKind::Rectangle,
            MarkupGeometry::Bounds(Rect::new(0.0, 0.0, 100.0, 100.0)),
            "t",
        );
        assert!(rect.hit_test(Pt::new(0.0, 50.0), 2.0), "on the left edge");
        assert!(
            !rect.hit_test(Pt::new(50.0, 50.0), 2.0),
            "centre of empty rect"
        );

        let highlight = Markup::new(
            0,
            MarkupKind::Highlight,
            MarkupGeometry::Bounds(Rect::new(0.0, 0.0, 100.0, 20.0)),
            "t",
        );
        assert!(
            highlight.hit_test(Pt::new(50.0, 10.0), 2.0),
            "fills are hit inside"
        );
    }

    #[test]
    fn translate_moves_all_geometry_variants() {
        let mut m = Markup::new(
            0,
            MarkupKind::Rectangle,
            MarkupGeometry::Bounds(Rect::new(0.0, 0.0, 10.0, 10.0)),
            "t",
        );
        m.geometry.translate(5.0, -3.0);
        assert_eq!(m.bounds(), Rect::new(5.0, -3.0, 10.0, 10.0));
    }

    #[test]
    fn apply_style_changes_only_the_visual_style_and_touches() {
        let mut m = Markup::new(
            0,
            MarkupKind::Rectangle,
            MarkupGeometry::Bounds(Rect::new(0.0, 0.0, 10.0, 10.0)),
            "tester",
        );
        m.author = "Author".to_string();
        m.subject = "Subject".to_string();
        m.status = ReviewStatus::Approved;
        m.locked = true;
        let geometry = m.geometry.clone();
        let before = m.modified;
        let style = MarkupStyle::default()
            .with_stroke(palette::BLUE)
            .with_width(4.0);

        m.apply_style(style);

        assert_eq!(m.style, style);
        assert_eq!(m.geometry, geometry);
        assert_eq!(m.author, "Author");
        assert_eq!(m.subject, "Subject");
        assert_eq!(m.status, ReviewStatus::Approved);
        assert!(m.locked);
        assert!(m.modified >= before);
    }

    #[test]
    fn bounds_are_tight_for_paths() {
        let m = Markup::new(
            0,
            MarkupKind::Polygon,
            MarkupGeometry::Path {
                points: vec![
                    Pt::new(10.0, 10.0),
                    Pt::new(30.0, 12.0),
                    Pt::new(20.0, 40.0),
                ],
                closed: true,
            },
            "t",
        );
        assert_eq!(m.bounds(), Rect::new(10.0, 10.0, 20.0, 30.0));
    }

    /// Copy a markup with a different fill mode (the UI's fill toggle).
    fn with_fill(mut m: Markup, mode: FillMode) -> Markup {
        m.style.fill_mode = mode;
        m
    }

    #[test]
    fn filled_rectangle_hits_interior() {
        let base = Markup::new(
            0,
            MarkupKind::Rectangle,
            MarkupGeometry::Bounds(Rect::new(0.0, 0.0, 100.0, 100.0)),
            "t",
        );
        // Default style is stroke-only: the hollow centre is not a hit.
        assert!(!base.hit_test(Pt::new(50.0, 50.0), 2.0), "hollow centre");
        assert!(base.hit_test(Pt::new(0.0, 50.0), 2.0), "left edge");

        let filled = with_fill(base, FillMode::Solid);
        assert!(
            filled.hit_test(Pt::new(50.0, 50.0), 2.0),
            "filled rectangle is hit in its interior"
        );
        assert!(
            !filled.hit_test(Pt::new(150.0, 50.0), 2.0),
            "outside the tolerance band"
        );
    }

    #[test]
    fn unfilled_rectangle_hits_only_near_edge() {
        let m = Markup::new(
            0,
            MarkupKind::Rectangle,
            MarkupGeometry::Bounds(Rect::new(0.0, 0.0, 100.0, 100.0)),
            "t",
        );
        assert!(m.hit_test(Pt::new(50.0, 0.0), 2.0), "top edge");
        assert!(
            m.hit_test(Pt::new(50.0, -1.5), 2.0),
            "just outside the top edge"
        );
        assert!(!m.hit_test(Pt::new(50.0, 50.0), 2.0), "hollow centre");
        assert!(!m.hit_test(Pt::new(-10.0, 50.0), 2.0), "far outside");
    }

    #[test]
    fn ellipse_fill_and_outline_hits() {
        let base = Markup::new(
            0,
            MarkupKind::Ellipse,
            MarkupGeometry::Bounds(Rect::new(0.0, 0.0, 100.0, 100.0)),
            "t",
        );
        assert!(
            !base.hit_test(Pt::new(2.0, 2.0), 2.0),
            "bounding-box corner lies outside the ellipse"
        );
        assert!(
            !base.hit_test(Pt::new(50.0, 50.0), 2.0),
            "unfilled ellipse centre"
        );
        assert!(
            base.hit_test(Pt::new(50.0, 1.0), 2.0),
            "near the top of the outline"
        );

        let filled = with_fill(base, FillMode::Solid);
        assert!(
            filled.hit_test(Pt::new(50.0, 50.0), 2.0),
            "filled ellipse interior"
        );
        assert!(
            !filled.hit_test(Pt::new(2.0, 2.0), 2.0),
            "corner still outside the ellipse"
        );
    }

    #[test]
    fn cloud_hits_near_perimeter_not_interior() {
        let base = Markup::new(
            0,
            MarkupKind::Cloud,
            MarkupGeometry::Bounds(Rect::new(0.0, 0.0, 100.0, 60.0)),
            "t",
        );
        assert_eq!(base.style.fill_mode, FillMode::None);
        assert!(base.hit_test(Pt::new(50.0, 1.0), 2.0), "near top surround");
        assert!(
            base.hit_test(Pt::new(99.0, 30.0), 2.0),
            "near right surround"
        );
        assert!(!base.hit_test(Pt::new(50.0, 30.0), 2.0), "hollow centre");

        let filled = with_fill(base, FillMode::Solid);
        assert!(
            filled.hit_test(Pt::new(50.0, 30.0), 2.0),
            "filled cloud interior"
        );
    }

    #[test]
    fn filled_polygon_hits_interior() {
        let geom = MarkupGeometry::Path {
            points: vec![
                Pt::new(0.0, 0.0),
                Pt::new(100.0, 0.0),
                Pt::new(100.0, 100.0),
                Pt::new(0.0, 100.0),
            ],
            closed: true,
        };
        let base = Markup::new(0, MarkupKind::Polygon, geom, "t");
        assert!(
            !base.hit_test(Pt::new(50.0, 50.0), 2.0),
            "unfilled polygon is hollow"
        );
        assert!(base.hit_test(Pt::new(0.0, 50.0), 2.0), "polygon edge");

        let filled = with_fill(base, FillMode::Solid);
        assert!(
            filled.hit_test(Pt::new(50.0, 50.0), 2.0),
            "filled polygon interior"
        );
        assert!(
            !filled.hit_test(Pt::new(150.0, 50.0), 2.0),
            "outside the polygon"
        );
    }

    #[test]
    fn ink_hits_near_strokes_not_whole_bounds() {
        let m = Markup::new(
            0,
            MarkupKind::Ink,
            MarkupGeometry::Ink {
                strokes: vec![vec![
                    Pt::new(0.0, 0.0),
                    Pt::new(100.0, 0.0),
                    Pt::new(100.0, 100.0),
                ]],
            },
            "t",
        );
        assert!(
            m.hit_test(Pt::new(50.0, 1.0), 2.0),
            "near the horizontal stroke"
        );
        assert!(
            m.hit_test(Pt::new(99.0, 50.0), 2.0),
            "near the vertical stroke"
        );
        assert!(
            !m.hit_test(Pt::new(20.0, 80.0), 2.0),
            "inside the bounding box but far from any stroke"
        );
        assert!(!m.hit_test(Pt::new(200.0, 200.0), 2.0), "far away");
    }

    #[test]
    fn ink_single_point_stroke_acts_as_dot() {
        let m = Markup::new(
            0,
            MarkupKind::Ink,
            MarkupGeometry::Ink {
                strokes: vec![vec![Pt::new(10.0, 10.0)]],
            },
            "t",
        );
        assert!(m.hit_test(Pt::new(11.0, 10.0), 2.0));
        assert!(!m.hit_test(Pt::new(20.0, 10.0), 2.0));
    }

    #[test]
    fn markup_geometry_serde_roundtrip() {
        let geometries = [
            MarkupGeometry::Ink {
                strokes: vec![vec![Pt::new(0.0, 0.0), Pt::new(5.0, 5.0)]],
            },
            MarkupGeometry::Path {
                points: vec![Pt::new(0.0, 0.0), Pt::new(5.0, 0.0), Pt::new(5.0, 5.0)],
                closed: true,
            },
            MarkupGeometry::Bounds(Rect::new(1.0, 2.0, 3.0, 4.0)),
        ];
        for geom in geometries {
            let m = Markup::new(0, MarkupKind::Ink, geom, "t");
            let json = serde_json::to_string(&m).expect("serialize");
            let back: Markup = serde_json::from_str(&json).expect("deserialize");
            assert_eq!(m.geometry, back.geometry);
            assert_eq!(m.style.fill_mode, back.style.fill_mode);
        }
    }

    #[test]
    fn text_and_callout_geometry_roundtrip_and_hit_test() {
        let text_m = Markup::new(
            0,
            MarkupKind::Text,
            MarkupGeometry::Text {
                at: Pt::new(10.0, 10.0),
                wrap: 60.0,
                text: "a\nb".to_string(),
            },
            "t",
        );
        let json = serde_json::to_string(&text_m).expect("serialize");
        let back: Markup = serde_json::from_str(&json).expect("deserialize");
        assert_eq!(text_m.geometry, back.geometry);

        // Hit box (per `hit_test`): `at` is the top-left corner, width is
        // `wrap`, height is the estimated line height at the markup's font
        // size (default 12 pt × 1.35 ≈ 16.2 pt per line; 2 lines ≈ 32.4).
        assert!(text_m.hit_test(Pt::new(10.0, 10.0), 2.0), "at the anchor");
        assert!(
            text_m.hit_test(Pt::new(40.0, 30.0), 2.0),
            "inside the wrap box"
        );
        assert!(
            !text_m.hit_test(Pt::new(80.0, 12.0), 2.0),
            "beyond the wrap width"
        );
        assert!(!text_m.hit_test(Pt::new(200.0, 200.0), 2.0), "far away");

        let callout_m = Markup::new(
            0,
            MarkupKind::Callout,
            MarkupGeometry::Callout {
                rect: Rect::new(0.0, 0.0, 50.0, 20.0),
                tail: Pt::new(70.0, 40.0),
                text: "callout".to_string(),
            },
            "t",
        );
        let json = serde_json::to_string(&callout_m).expect("serialize");
        let back: Markup = serde_json::from_str(&json).expect("deserialize");
        assert_eq!(callout_m.geometry, back.geometry);

        assert!(
            callout_m.hit_test(Pt::new(25.0, 10.0), 2.0),
            "inside the rect"
        );
        // The tail is hit-tested as a point with a 4 pt minimum tolerance.
        assert!(
            callout_m.hit_test(Pt::new(70.0, 40.0), 2.0),
            "the tail point hits within tolerance"
        );
        assert!(!callout_m.hit_test(Pt::new(200.0, 200.0), 2.0), "far away");
    }

    #[test]
    fn text_anchor_geometry_roundtrip_bounds_and_hit_test() {
        let anchor_m = Markup::new(
            0,
            MarkupKind::Strikeout,
            MarkupGeometry::TextAnchor {
                at: Pt::new(20.0, 30.0),
                text: "Hello Rubric".to_string(),
                line_height: 14.0,
                line_count: 1,
                text_width: 100.0,
            },
            "t",
        );
        let json = serde_json::to_string(&anchor_m).expect("serialize");
        let back: Markup = serde_json::from_str(&json).expect("deserialize");
        assert_eq!(anchor_m.geometry, back.geometry);

        // Bounds cover the drawn line area: from `at` rightward by
        // `text_width` and downward by `line_height * line_count`.
        let b = anchor_m.geometry.bounds();
        assert_eq!(b, Rect::new(20.0, 30.0, 100.0, 14.0));
        assert!(anchor_m.hit_test(Pt::new(70.0, 35.0), 2.0), "on the line");
        assert!(anchor_m.hit_test(Pt::new(20.0, 30.0), 2.0), "the anchor");
        assert!(
            !anchor_m.hit_test(Pt::new(20.0, 28.0), 0.0),
            "just above the line"
        );
        assert!(!anchor_m.hit_test(Pt::new(200.0, 200.0), 2.0), "far away");
    }

    #[test]
    fn text_bounds_and_hit_box_scale_with_font_size() {
        let geom = MarkupGeometry::Text {
            at: Pt::new(10.0, 10.0),
            wrap: 60.0,
            text: "a\nb\nc".to_string(),
        };
        let small = Markup::new(0, MarkupKind::Text, geom.clone(), "t");
        let mut big = Markup::new(0, MarkupKind::Text, geom, "t");
        big.style.font_size = 24.0;

        let small_h = small.bounds().h;
        let big_h = big.bounds().h;
        assert!(
            (big_h - small_h * 2.0).abs() < 1e-4,
            "doubling the font size doubles the estimated text height"
        );
        assert!(
            (big_h - 3.0 * 1.35 * 24.0).abs() < 1e-4,
            "3 lines at 24 pt ≈ 3 × 1.35 × 24"
        );

        // bounds() and hit_test() agree: a point below the small box but
        // inside the 24 pt box hits only the big markup.
        let below_small = Pt::new(40.0, 70.0);
        assert!(
            !small.hit_test(below_small, 1.0),
            "a point below the small box must not hit it"
        );
        assert!(big.hit_test(below_small, 1.0), "inside the 24 pt box");
    }

    #[test]
    fn text_with_degenerate_wrap_stays_hittable() {
        let m = Markup::new(
            0,
            MarkupKind::Text,
            MarkupGeometry::Text {
                at: Pt::new(10.0, 10.0),
                wrap: 0.0, // hand-edited or imported file
                text: "one line".to_string(),
            },
            "t",
        );
        // The wrap width is clamped to at least 1 pt so the box cannot
        // collapse into an unhittable sliver.
        assert_eq!(m.bounds().w, 1.0);
        assert!(m.hit_test(Pt::new(10.5, 12.0), 1.0));
        assert!(!m.hit_test(Pt::new(20.0, 12.0), 1.0), "still bounded");
    }

    #[test]
    fn review_status_default_is_open() {
        assert_eq!(ReviewStatus::default(), ReviewStatus::Open);
        let m = Markup::new(
            0,
            MarkupKind::Note,
            MarkupGeometry::Count {
                at: Pt::new(1.0, 1.0),
                number: 1,
            },
            "t",
        );
        assert_eq!(m.status, ReviewStatus::Open);
    }

    #[test]
    fn review_status_all_matches_spec_set() {
        assert_eq!(
            ReviewStatus::ALL,
            [
                ReviewStatus::Open,
                ReviewStatus::InReview,
                ReviewStatus::Approved,
                ReviewStatus::Rejected,
            ]
        );
        assert_eq!(ReviewStatus::ALL.len(), 4);
        assert_eq!(ReviewStatus::Open.label(), "Open");
        assert_eq!(ReviewStatus::InReview.label(), "In review");
        assert_eq!(ReviewStatus::Approved.label(), "Approved");
        assert_eq!(ReviewStatus::Rejected.label(), "Rejected");
    }

    #[test]
    fn review_status_colors_are_pairwise_distinct() {
        for (i, a) in ReviewStatus::ALL.iter().enumerate() {
            for b in ReviewStatus::ALL.iter().skip(i + 1) {
                assert_ne!(a.color(), b.color(), "{a:?} and {b:?} share a colour");
            }
        }
        assert_eq!(ReviewStatus::Open.color(), palette::GREY);
        assert_eq!(ReviewStatus::InReview.color(), palette::AMBER);
        assert_eq!(ReviewStatus::Approved.color(), palette::GREEN);
        assert_eq!(ReviewStatus::Rejected.color(), palette::RED);
    }

    #[test]
    fn review_status_text_colors_meet_wcag_aa_on_light_chrome() {
        use crate::domain::a11y::{meets, WcagLevel};
        use crate::domain::style::Color;

        // The light panel and its faint (striped) stripe from `ui/theme.rs`.
        let light_panel = Color::rgb(250, 250, 252);
        let light_faint = Color::rgb(240, 242, 247);
        for status in ReviewStatus::ALL {
            let fg = status.text_color();
            assert!(
                meets(WcagLevel::AaNormal, fg, light_panel),
                "{status:?} text colour fails AA on the light panel"
            );
            assert!(
                meets(WcagLevel::AaNormal, fg, light_faint),
                "{status:?} text colour fails AA on the light stripe"
            );
        }
    }

    /// v0.8.10 P3 (spec R7, gap #11): the on-page Legend swatch colours must
    /// clear WCAG AA-large (>= 3:1, non-text contrast per WCAG 1.4.11) against
    /// both the always-paper-white page and the Legend box fill, and the
    /// legend title/label/count ink (PAGE_INK in `ui/canvas.rs`, equal to the
    /// light theme body text) must clear AA normal text (>= 4.5:1) on both.
    /// The page is paper-white in every theme (dark mode and high-contrast
    /// included - `ui/theme.rs` keeps the page light by design), so these two
    /// backgrounds cover every theme the Legend can be seen in. The CI
    /// `a11y-contrast-tests` job audits the `ui-egui` design tokens; this is
    /// the rubric-side counterpart for the domain legend colours (same audit
    /// engine as `review_status_text_colors_meet_wcag_aa_on_light_chrome`).
    #[test]
    fn legend_swatch_colors_meet_wcag_non_text_contrast_on_paper() {
        use crate::domain::a11y::{audit, AuditPair, WcagLevel};
        use crate::domain::style::Color;

        // The page background (canvas.rs PAGE_BG) and the Legend box fill
        // (MarkupKind::Legend default style). The page stays paper-white in
        // every theme; the box fill is the swatch backdrop inside the box.
        let page_white = Color::rgb(255, 255, 255);
        let legend_fill = Color::rgb(246, 247, 250);
        // The legend ink: canvas.rs PAGE_INK (32, 34, 48), documented as
        // equal to the light theme LIGHT_TEXT body ink.
        let legend_ink = Color::rgb(32, 34, 48);

        let mut pairs = Vec::new();
        for status in ReviewStatus::ALL {
            let swatch = status.swatch_color();
            pairs.push(AuditPair::new(
                format!("{status:?} legend swatch on the paper page"),
                swatch,
                page_white,
                WcagLevel::AaLarge,
            ));
            pairs.push(AuditPair::new(
                format!("{status:?} legend swatch on the legend box fill"),
                swatch,
                legend_fill,
                WcagLevel::AaLarge,
            ));
            pairs.push(AuditPair::new(
                format!("{status:?} legend label ink on the legend box fill"),
                legend_ink,
                legend_fill,
                WcagLevel::AaNormal,
            ));
            pairs.push(AuditPair::new(
                format!("{status:?} legend label ink on the paper page"),
                legend_ink,
                page_white,
                WcagLevel::AaNormal,
            ));
        }

        let issues = audit(&pairs);
        let report = issues
            .iter()
            .map(|i| i.describe())
            .collect::<Vec<_>>()
            .join("\n");
        assert!(issues.is_empty(), "WCAG failures:\n{report}");
    }

    #[test]
    fn review_status_serde_uses_snake_case() {
        let cases = [
            (ReviewStatus::Open, "\"open\""),
            (ReviewStatus::InReview, "\"in_review\""),
            (ReviewStatus::Approved, "\"approved\""),
            (ReviewStatus::Rejected, "\"rejected\""),
        ];
        for (status, json) in cases {
            assert_eq!(serde_json::to_string(&status).expect("serialize"), json);
            let back: ReviewStatus = serde_json::from_str(json).expect("deserialize");
            assert_eq!(back, status);
        }
        assert_eq!(
            serde_json::from_str::<ReviewStatus>("\"in_review\"").expect("deserialize"),
            ReviewStatus::InReview
        );
        assert_eq!(
            serde_json::from_str::<ReviewStatus>("\"open\"").expect("deserialize"),
            ReviewStatus::Open
        );
    }

    #[test]
    fn legacy_review_status_strings_no_longer_load() {
        // The pre-Phase-4 variant set is intentionally rejected; files using it
        // are re-saved. `"rejected"` is excluded because it remains valid.
        for legacy in [
            "\"none\"",
            "\"accepted\"",
            "\"completed\"",
            "\"cancelled\"",
            "\"alert\"",
        ] {
            assert!(
                serde_json::from_str::<ReviewStatus>(legacy).is_err(),
                "legacy status {legacy} should not deserialize"
            );
        }
    }

    #[test]
    fn markup_status_serde_roundtrip_preserves_in_review() {
        let mut m = Markup::new(
            0,
            MarkupKind::Note,
            MarkupGeometry::Count {
                at: Pt::new(3.0, 4.0),
                number: 2,
            },
            "t",
        );
        m.status = ReviewStatus::InReview;
        let json = serde_json::to_string(&m).expect("serialize");
        assert!(json.contains("\"status\":\"in_review\""), "json = {json}");
        let back: Markup = serde_json::from_str(&json).expect("deserialize");
        assert_eq!(back.status, ReviewStatus::InReview);
    }

    fn count_marker(page: usize, number: u32) -> Markup {
        Markup::new(
            page,
            MarkupKind::MeasureCount,
            MarkupGeometry::Count {
                at: Pt::new(0.0, 0.0),
                number,
            },
            "t",
        )
    }

    #[test]
    fn next_count_number_is_per_page_and_never_reissues() {
        // A non-count markup that happens to carry Count geometry must not
        // influence the numbering.
        let decoy = Markup::new(
            0,
            MarkupKind::Note,
            MarkupGeometry::Count {
                at: Pt::new(0.0, 0.0),
                number: 9,
            },
            "t",
        );
        let markups = vec![
            count_marker(0, 1),
            count_marker(0, 2),
            count_marker(1, 1),
            decoy,
        ];
        assert_eq!(next_count_number(&markups, 0), 3);
        assert_eq!(next_count_number(&markups, 1), 2);
        assert_eq!(next_count_number(&markups, 2), 1, "fresh page starts at 1");
        assert_eq!(next_count_number(&Vec::new(), 0), 1);
    }

    #[test]
    fn count_markers_on_page_counts_only_counters_on_that_page() {
        let decoy = Markup::new(
            0,
            MarkupKind::Note,
            MarkupGeometry::Count {
                at: Pt::new(0.0, 0.0),
                number: 9,
            },
            "t",
        );
        let markups = vec![
            count_marker(0, 1),
            count_marker(0, 5),
            count_marker(1, 1),
            decoy,
        ];
        assert_eq!(count_markers_on_page(&markups, 0), 2);
        assert_eq!(count_markers_on_page(&markups, 1), 1);
        assert_eq!(count_markers_on_page(&markups, 2), 0);
    }

    #[test]
    fn count_total_label_is_an_integer_with_count_suffix() {
        assert_eq!(count_total_label(0), "0 count");
        assert_eq!(count_total_label(3), "3 count");
    }

    #[test]
    fn count_number_survives_serde_roundtrip() {
        let m = count_marker(1, 7);
        let json = serde_json::to_string(&m).expect("serialize");
        let back: Markup = serde_json::from_str(&json).expect("deserialize");
        assert_eq!(back.geometry, m.geometry);
        assert_eq!(back.kind, MarkupKind::MeasureCount);
        assert_eq!(next_count_number(&[back], 1), 8);
    }

    #[test]
    fn add_comment_appends_and_refuses_blank() {
        let mut m = Markup::new(
            0,
            MarkupKind::Note,
            MarkupGeometry::Bounds(Rect::new(0.0, 0.0, 20.0, 20.0)),
            "tester",
        );
        let before = m.modified;
        assert_eq!(m.add_comment("Ann", "   "), None);
        assert!(m.comments.is_empty());
        assert_eq!(m.modified, before, "a refused comment must not touch");

        let id = m.add_comment("Ann", "looks good").expect("comment id");
        assert_eq!(m.comments.len(), 1);
        assert_eq!(m.comments[0].id, id);
        assert_eq!(m.comments[0].author, "Ann");
        assert_eq!(m.comments[0].text, "looks good");
        assert!(m.modified >= before);
    }

    #[test]
    fn new_stamp_has_no_preset_and_with_stamp_sets_it() {
        let m = Markup::new(
            0,
            MarkupKind::Stamp,
            MarkupGeometry::Bounds(Rect::new(0.0, 0.0, 80.0, 30.0)),
            "t",
        );
        assert_eq!(m.stamp, None);
        let stamped = m.with_stamp(StampPreset::Approved);
        assert_eq!(stamped.stamp, Some(StampPreset::Approved));
        assert_eq!(stamped.kind, MarkupKind::Stamp);
        // Builder leaves the rest of the markup untouched.
        assert_eq!(stamped.page, 0);
    }

    #[test]
    fn legacy_markup_without_stamp_field_loads_as_none() {
        let m = Markup::new(
            0,
            MarkupKind::Stamp,
            MarkupGeometry::Bounds(Rect::new(0.0, 0.0, 80.0, 30.0)),
            "t",
        );
        let mut value = serde_json::to_value(&m).expect("json");
        value.as_object_mut().expect("object").remove("stamp");
        let back: Markup = serde_json::from_value(value).expect("deserialize");
        assert_eq!(back.stamp, None);
    }

    #[test]
    fn markup_stamp_serde_roundtrip_preserves_preset() {
        let m = Markup::new(
            0,
            MarkupKind::Stamp,
            MarkupGeometry::Bounds(Rect::new(0.0, 0.0, 80.0, 30.0)),
            "t",
        )
        .with_stamp(StampPreset::Rejected);
        let json = serde_json::to_string(&m).expect("serialize");
        assert!(json.contains("\"stamp\":\"rejected\""), "json = {json}");
        let back: Markup = serde_json::from_str(&json).expect("deserialize");
        assert_eq!(back.stamp, Some(StampPreset::Rejected));
    }

    #[test]
    fn resize_bounds_drags_each_corner() {
        let mut m = Markup::new(
            0,
            MarkupKind::Rectangle,
            MarkupGeometry::Bounds(Rect::new(10.0, 20.0, 60.0, 40.0)),
            "t",
        );
        let id = m.id;

        // Bottom-right: drag to (90, 70) → grows right and down.
        assert!(m.resize_bounds(Corner::BottomRight, Pt::new(90.0, 70.0)));
        assert_eq!(
            m.geometry.bounds(),
            Rect::new(10.0, 20.0, 80.0, 50.0),
            "bottom-right grows w/h"
        );

        // Top-left: drag to (20, 30) → shrinks from top-left.
        assert!(m.resize_bounds(Corner::TopLeft, Pt::new(20.0, 30.0)));
        assert_eq!(
            m.geometry.bounds(),
            Rect::new(20.0, 30.0, 70.0, 40.0),
            "top-left moves left/top up"
        );

        // Top-right: drag to (100, 25) → grows right, shrinks top; bottom stays at 70.
        assert!(m.resize_bounds(Corner::TopRight, Pt::new(100.0, 25.0)));
        assert_eq!(
            m.geometry.bounds(),
            Rect::new(20.0, 25.0, 80.0, 45.0),
            "top-right grows right, top up, bottom fixed"
        );

        // Bottom-left: drag to (5, 60) → grows left, grows down.
        assert!(m.resize_bounds(Corner::BottomLeft, Pt::new(5.0, 60.0)));
        assert_eq!(
            m.geometry.bounds(),
            Rect::new(5.0, 25.0, 95.0, 35.0),
            "bottom-left moves left, bottom down"
        );
        assert_eq!(m.id, id, "id unchanged by resize");
    }

    #[test]
    fn resize_bounds_clamps_to_one_pt() {
        let mut m = Markup::new(
            0,
            MarkupKind::Rectangle,
            MarkupGeometry::Bounds(Rect::new(10.0, 10.0, 10.0, 10.0)),
            "t",
        );
        // Drag bottom-right all the way to top-left → clamps at 1x1.
        m.resize_bounds(Corner::BottomRight, Pt::new(9.0, 9.0));
        assert_eq!(m.geometry.bounds(), Rect::new(10.0, 10.0, 1.0, 1.0));
        // Drag top-left all the way to bottom-right → clamps at 1x1.
        m.resize_bounds(Corner::TopLeft, Pt::new(10.9, 10.9));
        assert_eq!(m.geometry.bounds(), Rect::new(10.0, 10.0, 1.0, 1.0));
    }

    #[test]
    fn resize_bounds_skips_non_bounds_geometry() {
        let mut m = Markup::new(
            0,
            MarkupKind::Line,
            MarkupGeometry::Segment {
                a: Pt::new(0.0, 0.0),
                b: Pt::new(10.0, 10.0),
            },
            "t",
        );
        assert!(!m.resize_bounds(Corner::BottomRight, Pt::new(50.0, 50.0)));
        assert_eq!(
            m.geometry.bounds(),
            Rect::new(0.0, 0.0, 10.0, 10.0),
            "segment bounds unchanged"
        );
        // Lock is enforced by the caller (canvas checks is_markup_editable),
        // not by resize_bounds itself.
    }

    #[test]
    fn draggable_points_cover_segments_paths_and_angles_only() {
        let segment = Markup::new(
            0,
            MarkupKind::Line,
            MarkupGeometry::Segment {
                a: Pt::new(0.0, 0.0),
                b: Pt::new(10.0, 20.0),
            },
            "t",
        );
        assert_eq!(
            segment.draggable_points(),
            vec![Pt::new(0.0, 0.0), Pt::new(10.0, 20.0)]
        );

        let path = Markup::new(
            0,
            MarkupKind::Polygon,
            MarkupGeometry::Path {
                points: vec![Pt::new(1.0, 1.0), Pt::new(2.0, 2.0), Pt::new(3.0, 3.0)],
                closed: true,
            },
            "t",
        );
        assert_eq!(path.draggable_points().len(), 3);

        let angle = Markup::new(
            0,
            MarkupKind::MeasureAngle,
            MarkupGeometry::Angle {
                a: Pt::new(0.0, 0.0),
                vertex: Pt::new(5.0, 5.0),
                b: Pt::new(10.0, 0.0),
            },
            "t",
        );
        assert_eq!(angle.draggable_points().len(), 3);

        // Bounds shapes resize from corners instead; everything else keeps
        // its whole-markup move.
        let bounds = Markup::new(
            0,
            MarkupKind::Rectangle,
            MarkupGeometry::Bounds(Rect::new(0.0, 0.0, 10.0, 10.0)),
            "t",
        );
        assert!(bounds.draggable_points().is_empty());
        let ink = Markup::new(
            0,
            MarkupKind::Ink,
            MarkupGeometry::Ink {
                strokes: vec![vec![Pt::new(0.0, 0.0), Pt::new(1.0, 1.0)]],
            },
            "t",
        );
        assert!(ink.draggable_points().is_empty());
    }

    #[test]
    fn move_point_moves_segment_endpoints() {
        let mut m = Markup::new(
            0,
            MarkupKind::MeasureLength,
            MarkupGeometry::Segment {
                a: Pt::new(0.0, 0.0),
                b: Pt::new(72.0, 0.0),
            },
            "t",
        );
        assert!(m.move_point(1, Pt::new(144.0, 0.0)));
        assert_eq!(m.draggable_points()[1], Pt::new(144.0, 0.0));
        assert!(!m.move_point(1, Pt::new(144.0, 0.0)), "no-op returns false");
        assert!(!m.move_point(2, Pt::new(0.0, 0.0)), "out-of-range index");
    }

    #[test]
    fn move_point_moves_a_path_vertex() {
        let mut m = Markup::new(
            0,
            MarkupKind::Polygon,
            MarkupGeometry::Path {
                points: vec![Pt::new(0.0, 0.0), Pt::new(10.0, 0.0), Pt::new(5.0, 10.0)],
                closed: true,
            },
            "t",
        );
        assert!(m.move_point(2, Pt::new(5.0, 20.0)));
        assert_eq!(m.draggable_points()[2], Pt::new(5.0, 20.0));
        assert!(!m.move_point(3, Pt::new(0.0, 0.0)), "out-of-range index");
    }

    #[test]
    fn move_point_moves_an_angle_point_and_recompute_updates_the_value() {
        let mut m = Markup::new(
            0,
            MarkupKind::MeasureAngle,
            MarkupGeometry::Angle {
                a: Pt::new(-10.0, 0.0),
                vertex: Pt::new(0.0, 0.0),
                b: Pt::new(10.0, 0.0),
            },
            "t",
        );
        m.recompute_measurement(Scale::PAPER);
        let before = m.measurement.as_ref().map(|me| me.value_points);
        assert!(m.move_point(2, Pt::new(10.0, 10.0)));
        m.recompute_measurement(Scale::PAPER);
        let after = m.measurement.as_ref().map(|me| me.value_points);
        assert_ne!(
            before, after,
            "moving an angle leg must change the measured angle"
        );
    }
}
