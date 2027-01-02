//! WCAG 2.x contrast-ratio helpers for egui colours.
//!
//! The semantic colour roles and the WCAG contrast audit live in the app
//! layer (`apps/rubric/src/ui/theme.rs` + `apps/rubric/src/domain/a11y.rs`),
//! which is where the shipped palettes are defined. This module only keeps the
//! pure luminance / contrast-ratio primitives that the focus-ring and keyboard
//! accessibility tests measure against; it deliberately does NOT carry a second
//! copy of the theme palette (that duplicate is what issue #447 removed).

use egui::Color32;

/// Linearise an sRGB channel (0-255) for WCAG luminance calculation.
fn linearise(channel: u8) -> f64 {
    let c = channel as f64 / 255.0;
    if c <= 0.039_28 {
        c / 12.92
    } else {
        ((c + 0.055) / 1.055).powf(2.4)
    }
}

/// Relative luminance of an sRGB colour (WCAG 2.x). Alpha is ignored.
pub fn relative_luminance(col: Color32) -> f64 {
    0.2126 * linearise(col.r()) + 0.7152 * linearise(col.g()) + 0.0722 * linearise(col.b())
}

/// WCAG contrast ratio between two opaque colours, always >= 1.
pub fn contrast_ratio(a: Color32, b: Color32) -> f64 {
    let (l1, l2) = (relative_luminance(a), relative_luminance(b));
    let (hi, lo) = if l1 >= l2 { (l1, l2) } else { (l2, l1) };
    (hi + 0.05) / (lo + 0.05)
}
