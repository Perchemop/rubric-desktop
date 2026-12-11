//! UI theme and styling helpers (cpui).
//!
//! Two palettes are supported: the light default and a dark variant derived
//! from Rubric's own brand palette. Markup colours themselves live in the
//! domain (`src/domain/style.rs`); this module only dresses the application shell.

use cpui::{Appearance, Color, Theme};

use crate::domain::style::Color as DomainColor;

/// Rubric brand accent (green) used for selection and highlights.
/// Matches the current brand: #16a34a (green-600)
pub(crate) const ACCENT: Color = Color::from_rgb(0x16, 0xa3, 0x4a);

/// Light theme surface colors
const LIGHT_SURFACE: Color = Color::from_rgb(0xfa, 0xfa, 0xfc); // #FAFAFC
const LIGHT_PANEL: Color = Color::from_rgb(0xfc, 0xfc, 0xfd); // #FCFCFD
const LIGHT_EXTREME: Color = Color::from_rgb(0xeb, 0xee, 0xf4); // #EBEEF4
const LIGHT_FAINT: Color = Color::from_rgb(0xf0, 0xf2, 0xf7); // #F0F2F7
const LIGHT_TEXT: Color = Color::from_rgb(0x20, 0x22, 0x30); // #202230

/// Dark theme surface colors (indigo palette)
const DARK_SURFACE: Color = Color::from_rgb(0x1f, 0x24, 0x40); // #1F2440 (INK_700)
const DARK_PANEL: Color = Color::from_rgb(0x1f, 0x24, 0x40); // #1F2440
const DARK_EXTREME: Color = Color::from_rgb(0x14, 0x17, 0x2b); // #14172B (INK_900)
const DARK_FAINT: Color = Color::from_rgb(0x26, 0x2b, 0x48); // #262B48
const DARK_TEXT: Color = Color::from_rgb(0xe8, 0xea, 0xf2); // #E8EAF2

/// High-contrast light (pure black on white)
const HC_LIGHT_TEXT: Color = Color::from_rgb(0x00, 0x00, 0x00);
const HC_LIGHT_PANEL: Color = Color::from_rgb(0xff, 0xff, 0xff);
const HC_LIGHT_LINK: Color = Color::from_rgb(0x00, 0x00, 0xb4);
const HC_LIGHT_SELECT: Color = Color::from_rgb(0x00, 0x00, 0xb4);

/// High-contrast dark (pure white on black)
const HC_DARK_TEXT: Color = Color::from_rgb(0xff, 0xff, 0xff);
const HC_DARK_PANEL: Color = Color::from_rgb(0x00, 0x00, 0x00);
const HC_DARK_LINK: Color = Color::from_rgb(0x82, 0xbe, 0xff);
const HC_DARK_SELECT: Color = Color::from_rgb(0xff, 0xd6, 0x00);

/// Base font size (cpui default is 13 on macOS, 14 elsewhere; we use 14 uniformly)
const BASE_FONT_SIZE: f32 = 14.0;
const SMALL_FONT_SIZE: f32 = 12.0;
const HEADING_FONT_SIZE: f32 = 17.0;
const TITLE_FONT_SIZE: f32 = 22.0;

/// Text sizes shared by canvas overlays and panel chrome.
pub(crate) const TEXT_SIZE_LARGE: f32 = HEADING_FONT_SIZE;
pub(crate) const TEXT_SIZE_SECONDARY: f32 = SMALL_FONT_SIZE;
pub(crate) const TEXT_SIZE_BODY_SMALL: f32 = SMALL_FONT_SIZE;
/// Muted caption colour for secondary labels (matches light muted_foreground).
pub(crate) const TEXT_CAPTION: Color = Color::from_rgb(0x6b, 0x72, 0x80);

/// Corner radius for controls (cpui default is 6; we use 4 for consistency)
const CONTROL_RADIUS: f32 = 4.0;
const CONTROL_RADIUS_SM: f32 = 3.0;
const CONTROL_RADIUS_LG: f32 = 8.0;

/// Spacing tokens
const SPACING: f32 = 8.0;
const MOTION: f32 = 0.12;

/// Convert domain Color to cpui Color.
pub fn to_color(c: DomainColor) -> Color {
    Color::from_rgba(c.r, c.g, c.b, c.a)
}

/// Build the light theme for Rubric.
pub fn light_theme() -> Theme {
    let mut t = Theme::light()
        .with_accent(ACCENT)
        .with_font_size(BASE_FONT_SIZE)
        .with_radius(CONTROL_RADIUS)
        .with_base_color(cpui::BaseColor::Zinc); // neutral gray palette

    // Override specific theme values to match Rubric's light theme
    t.background = LIGHT_PANEL;
    t.foreground = LIGHT_TEXT;
    t.surface = LIGHT_SURFACE;
    t.muted = LIGHT_FAINT;
    t.muted_foreground = Color::from_rgb(0x6b, 0x72, 0x80); // muted text
    t.border = Color::from_rgb(0xd0, 0xd5, 0xdd);
    t.border_strong = Color::from_rgb(0x94, 0x9b, 0xa8);
    t.accent = ACCENT;
    t.accent_hover = Color::from_rgb(0x15, 0x80, 0x3d); // green-700
    t.accent_active = Color::from_rgb(0x16, 0x65, 0x34); // green-800
    t.accent_foreground = Color::WHITE;
    t.secondary = LIGHT_SURFACE;
    t.secondary_foreground = LIGHT_TEXT;
    t.danger = Color::from_rgb(0xdc, 0x26, 0x26); // red-600
    t.danger_hover = Color::from_rgb(0xb9, 0x1c, 0x1c);
    t.danger_active = Color::from_rgb(0x99, 0x1b, 0x1b);
    t.danger_foreground = Color::WHITE;
    t.success = Color::from_rgb(0x16, 0xa3, 0x4a);
    t.success_foreground = Color::WHITE;
    t.warning = Color::from_rgb(0xca, 0x8a, 0x04);
    t.warning_foreground = Color::WHITE;
    t.ring = ACCENT;
    t.shadow = Color::from_rgba(0x00, 0x00, 0x00, 0x14); // subtle shadow
    t.scrim = Color::from_rgba(0x00, 0x00, 0x00, 0x40);
    t.tooltip = LIGHT_EXTREME;
    t.tooltip_foreground = LIGHT_TEXT;
    t.selection = ACCENT;

    t.font_size = BASE_FONT_SIZE;
    t.font_size_sm = SMALL_FONT_SIZE;
    t.font_size_heading = HEADING_FONT_SIZE;
    t.font_size_title = TITLE_FONT_SIZE;
    t.radius_sm = CONTROL_RADIUS_SM;
    t.radius = CONTROL_RADIUS;
    t.radius_lg = CONTROL_RADIUS_LG;
    t.control_height_sm = 24.0;
    t.control_height = 32.0;
    t.control_height_lg = 40.0;
    t.row_height = 28.0;
    t.spacing = SPACING;
    t.motion = MOTION;
    t.disabled_opacity = 0.5;

    t
}

/// Build the dark theme for Rubric.
pub fn dark_theme() -> Theme {
    let mut t = Theme::dark()
        .with_accent(ACCENT)
        .with_font_size(BASE_FONT_SIZE)
        .with_radius(CONTROL_RADIUS)
        .with_base_color(cpui::BaseColor::Zinc);

    // Override specific theme values to match Rubric's dark theme
    t.background = DARK_PANEL;
    t.foreground = DARK_TEXT;
    t.surface = DARK_SURFACE;
    t.muted = DARK_FAINT;
    t.muted_foreground = Color::from_rgb(0x94, 0x9b, 0xa8);
    t.border = Color::from_rgb(0x3f, 0x46, 0x60);
    t.border_strong = Color::from_rgb(0x5a, 0x63, 0x80);
    t.accent = ACCENT;
    t.accent_hover = Color::from_rgb(0x22, 0xc5, 0x5e); // green-500
    t.accent_active = Color::from_rgb(0x16, 0xa3, 0x4a);
    t.accent_foreground = Color::WHITE;
    t.secondary = DARK_SURFACE;
    t.secondary_foreground = DARK_TEXT;
    t.danger = Color::from_rgb(0xef, 0x44, 0x44); // red-500
    t.danger_hover = Color::from_rgb(0xf8, 0x71, 0x71);
    t.danger_active = Color::from_rgb(0xdc, 0x26, 0x26);
    t.danger_foreground = Color::WHITE;
    t.success = Color::from_rgb(0x22, 0xc5, 0x5e);
    t.success_foreground = Color::WHITE;
    t.warning = Color::from_rgb(0xea, 0xb3, 0x0b);
    t.warning_foreground = Color::WHITE;
    t.ring = ACCENT;
    t.shadow = Color::from_rgba(0x00, 0x00, 0x00, 0x30);
    t.scrim = Color::from_rgba(0x00, 0x00, 0x00, 0x60);
    t.tooltip = DARK_EXTREME;
    t.tooltip_foreground = DARK_TEXT;
    t.selection = ACCENT;

    t.font_size = BASE_FONT_SIZE;
    t.font_size_sm = SMALL_FONT_SIZE;
    t.font_size_heading = HEADING_FONT_SIZE;
    t.font_size_title = TITLE_FONT_SIZE;
    t.radius_sm = CONTROL_RADIUS_SM;
    t.radius = CONTROL_RADIUS;
    t.radius_lg = CONTROL_RADIUS_LG;
    t.control_height_sm = 24.0;
    t.control_height = 32.0;
    t.control_height_lg = 40.0;
    t.row_height = 28.0;
    t.spacing = SPACING;
    t.motion = MOTION;
    t.disabled_opacity = 0.5;

    t
}

/// High-contrast light theme (pure black on white)
pub fn light_theme_high_contrast() -> Theme {
    let mut t = light_theme();
    t.background = HC_LIGHT_PANEL;
    t.foreground = HC_LIGHT_TEXT;
    t.surface = HC_LIGHT_PANEL;
    t.muted = Color::from_rgb(0xf0, 0xf0, 0xf0);
    t.muted_foreground = HC_LIGHT_TEXT;
    t.border = HC_LIGHT_TEXT;
    t.border_strong = HC_LIGHT_TEXT;
    t.accent = HC_LIGHT_LINK;
    t.accent_hover = HC_LIGHT_LINK;
    t.accent_active = HC_LIGHT_LINK;
    t.accent_foreground = Color::WHITE;
    t.secondary = HC_LIGHT_PANEL;
    t.secondary_foreground = HC_LIGHT_TEXT;
    t.danger = HC_LIGHT_TEXT;
    t.danger_foreground = Color::WHITE;
    t.success = HC_LIGHT_TEXT;
    t.success_foreground = Color::WHITE;
    t.warning = HC_LIGHT_TEXT;
    t.warning_foreground = Color::WHITE;
    t.ring = HC_LIGHT_TEXT;
    t.shadow = Color::from_rgba(0x00, 0x00, 0x00, 0x80);
    t.scrim = Color::from_rgba(0x00, 0x00, 0x00, 0x80);
    t.tooltip = HC_LIGHT_PANEL;
    t.tooltip_foreground = HC_LIGHT_TEXT;
    t.selection = HC_LIGHT_SELECT;
    t.disabled_opacity = 0.7;
    t
}

/// High-contrast dark theme (pure white on black)
pub fn dark_theme_high_contrast() -> Theme {
    let mut t = dark_theme();
    t.background = HC_DARK_PANEL;
    t.foreground = HC_DARK_TEXT;
    t.surface = HC_DARK_PANEL;
    t.muted = Color::from_rgb(0x1a, 0x1a, 0x1a);
    t.muted_foreground = HC_DARK_TEXT;
    t.border = HC_DARK_TEXT;
    t.border_strong = HC_DARK_TEXT;
    t.accent = HC_DARK_LINK;
    t.accent_hover = HC_DARK_LINK;
    t.accent_active = HC_DARK_LINK;
    t.accent_foreground = Color::BLACK;
    t.secondary = HC_DARK_PANEL;
    t.secondary_foreground = HC_DARK_TEXT;
    t.danger = HC_DARK_TEXT;
    t.danger_foreground = Color::BLACK;
    t.success = HC_DARK_TEXT;
    t.success_foreground = Color::BLACK;
    t.warning = HC_DARK_TEXT;
    t.warning_foreground = Color::BLACK;
    t.ring = HC_DARK_TEXT;
    t.shadow = Color::from_rgba(0x00, 0x00, 0x00, 0x80);
    t.scrim = Color::from_rgba(0x00, 0x00, 0x00, 0x80);
    t.tooltip = HC_DARK_PANEL;
    t.tooltip_foreground = HC_DARK_TEXT;
    t.selection = HC_DARK_SELECT;
    t.disabled_opacity = 0.7;
    t
}

/// Get the appropriate theme pair based on appearance and high-contrast setting.
pub fn theme_pair(appearance: Appearance, high_contrast: bool) -> (Theme, Theme) {
    match (appearance, high_contrast) {
        (Appearance::Light, false) => (light_theme(), light_theme()),
        (Appearance::Dark, false) => (dark_theme(), dark_theme()),
        (Appearance::System, false) => (light_theme(), dark_theme()),
        (Appearance::Light, true) => (light_theme_high_contrast(), light_theme_high_contrast()),
        (Appearance::Dark, true) => (dark_theme_high_contrast(), dark_theme_high_contrast()),
        (Appearance::System, true) => (light_theme_high_contrast(), dark_theme_high_contrast()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn light_theme_has_correct_accent() {
        let t = light_theme();
        assert_eq!(t.accent, ACCENT);
        assert!(!t.is_dark());
    }

    #[test]
    fn dark_theme_has_correct_accent() {
        let t = dark_theme();
        assert_eq!(t.accent, ACCENT);
        assert!(t.is_dark());
    }

    #[test]
    fn high_contrast_themes_are_dark_mode_aware() {
        let light_hc = light_theme_high_contrast();
        let dark_hc = dark_theme_high_contrast();
        assert!(!light_hc.is_dark());
        assert!(dark_hc.is_dark());
    }

    #[test]
    fn theme_pair_returns_correct_themes() {
        let (light, dark) = theme_pair(Appearance::System, false);
        assert!(!light.is_dark());
        assert!(dark.is_dark());

        let (light_hc, dark_hc) = theme_pair(Appearance::System, true);
        assert!(!light_hc.is_dark());
        assert!(dark_hc.is_dark());
    }
}
