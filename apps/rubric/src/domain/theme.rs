//! Theme preference (light/dark).
//!
//! The theme is an **app-level** preference (like the recent-files list), not
//! project data: it lives in the platform config directory and is never
//! written into a shareable `.rubric.json` project file.

use crate::domain::workspace::WorkspaceState;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

use crate::domain::style::DefaultStyles;
use crate::domain::style_preset::StylePresetLibrary;
use crate::domain::view;
use crate::domain::MeasureUnit;

/// Lowest UI scale the app supports (50 %, the bottom of the UI Scale control
/// in Preferences ▸ Interface).
pub const MIN_UI_SCALE: f32 = 0.5;
/// Highest UI scale the app supports (200 %, the top of the UI Scale control).
pub const MAX_UI_SCALE: f32 = 2.0;

/// Colour theme used by the application shell.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum Theme {
    /// Light surfaces with dark text.
    #[default]
    Light,
    /// Dark surfaces with light text.
    Dark,
}

impl Theme {
    /// Every theme, in menu order.
    pub const ALL: [Theme; 2] = [Theme::Light, Theme::Dark];

    /// Human-readable label for menus.
    pub fn label(self) -> &'static str {
        match self {
            Theme::Light => "Light",
            Theme::Dark => "Dark",
        }
    }

    /// Whether this is the dark theme.
    pub fn is_dark(self) -> bool {
        matches!(self, Theme::Dark)
    }
}

/// [`MeasureUnit`] has no inherent default in `units.rs`; the app default is
/// the paper-space unit (`Point`), matching [`Scale::PAPER`].
impl Default for MeasureUnit {
    fn default() -> Self {
        MeasureUnit::Point
    }
}

/// Application-level preferences stored outside project files.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AppPrefs {
    /// Selected colour theme. Missing values fall back to
    /// [`Theme::Light`] so older preference files keep loading.
    #[serde(default)]
    pub theme: Theme,
    /// Show the Markups List panel. Missing values fall back to `true`.
    #[serde(default = "default_true")]
    pub show_markups_list: bool,
    /// Show the Tool Chest panel. Missing values fall back to `true`.
    #[serde(default = "default_true")]
    pub show_tool_chest: bool,
    /// Show the Pages panel. Missing values fall back to `true`.
    #[serde(default = "default_true")]
    pub show_pages: bool,
    /// Canvas zoom level. Missing values fall back to `1.0`.
    #[serde(default = "default_one")]
    pub zoom: f32,
    /// Current page index. Missing values fall back to `0`.
    #[serde(default)]
    pub current_page: usize,
    /// Tool Chest style preset library, persisted across sessions.
    #[serde(default)]
    pub tool_chest_library: StylePresetLibrary,
    /// UI scale multiplier. Missing values fall back to `1.0`.
    #[serde(default = "default_one")]
    pub ui_scale: f32,
    /// Focus/reading mode: hides all side panels. Missing values fall back to `false`.
    #[serde(default)]
    pub focus_mode: bool,
    /// Show minimap overlay in canvas corner (proposal P2-16). Missing values fall back to `false`.
    #[serde(default)]
    pub show_minimap: bool,
    /// High-contrast mode (a11y A3 / proposal P2-15): pure black-on-white or
    /// white-on-black text and surfaces with stronger widget borders, for users
    /// who need maximum contrast. Missing values fall back to `false`.
    #[serde(default)]
    pub high_contrast: bool,
    /// Show Quantities tab in the bottom panel (R-12). Missing values fall back to `true`
    /// for new installs; backward compatibility defaults to `true`.
    #[serde(default = "default_true")]
    pub show_quantities: bool,
    /// Which tab is selected when the Quantities panel is open: `true` = Quantities,
    /// `false` = Markups List (R-12). Missing values fall back to `true`.
    #[serde(default = "default_quantities_tab_selected")]
    pub quantities_tab_selected: bool,
    /// Per-kind default style overrides ("Set As Default"). Missing values fall
    /// back to empty overrides, so new markups use their kind's coded default.
    #[serde(default)]
    pub default_styles: DefaultStyles,
    /// Display unit used for new measurements (gap #8: app default).
    #[serde(default)]
    pub default_measure_unit: MeasureUnit,
    /// Maximum number of entries kept in the Tool Chest "Recent" list
    /// (gap #3: Recent Tools). Session-temporary list; the cap is persisted.
    #[serde(default = "default_max_recents")]
    pub tool_chest_max_recents: usize,
    /// Persistent per-family tool-group open state (v0.8.11 P2 spec R2).
    /// Keyed by family name as shown in the tool chest; absent keys mean
    /// the group has never been toggled and opens by default.
    #[serde(default)]
    pub tool_group_open: BTreeMap<String, bool>,
    /// Active profile name for UI layout persistence.
    #[serde(default)]
    pub active_profile: String,
    /// Persisted workspace state — dock regions, floating panels, split view.
    /// `#[serde(default)]` ensures legacy preference files that omit this key
    /// load unchanged; the default layout matches `WorkspaceState::default()`.
    #[serde(default)]
    pub workspace: WorkspaceState,
    /// Error from a failed self-update attempt, persisted so the update
    /// window can honestly show it at the next app start (it used to be
    /// session-only while documented as "shown at next app start"). Missing
    /// values fall back to `None`; cleared when a later update check no
    /// longer offers an update.
    #[serde(default)]
    pub self_update_error: Option<String>,
}

fn default_max_recents() -> usize {
    8
}

fn default_true() -> bool {
    true
}

fn default_one() -> f32 {
    1.0
}

fn default_quantities_tab_selected() -> bool {
    // Fresh installs open on the Markups List (the documented default tab);
    // the Quantities tab is restored only for users who selected it (T9).
    false
}

impl AppPrefs {
    /// Clamp persisted values into the ranges the UI itself enforces and
    /// replace non-finite floats with defaults. Returns `true` when anything
    /// was changed, so the caller can repair the file on disk (issue #485).
    ///
    /// `ui_scale` is the critical one: an out-of-range value reaches
    /// `egui_ctx.set_pixels_per_point` before the first frame and panics egui,
    /// leaving the app in a startup crash loop the user cannot repair from
    /// inside the app.
    pub fn sanitise(&mut self) -> bool {
        let before = (self.ui_scale, self.zoom, self.tool_chest_max_recents);
        self.ui_scale = if self.ui_scale.is_finite() {
            self.ui_scale.clamp(MIN_UI_SCALE, MAX_UI_SCALE)
        } else {
            1.0
        };
        self.zoom = if self.zoom.is_finite() {
            self.zoom.clamp(view::MIN_ZOOM, view::MAX_ZOOM)
        } else {
            1.0
        };
        self.tool_chest_max_recents = self.tool_chest_max_recents.clamp(1, 32);
        (self.ui_scale, self.zoom, self.tool_chest_max_recents) != before
    }
}

impl Default for AppPrefs {
    fn default() -> Self {
        Self {
            theme: Theme::Light,
            show_markups_list: true,
            show_tool_chest: true,
            show_pages: true,
            zoom: 1.0,
            current_page: 0,
            tool_chest_library: StylePresetLibrary::new(),
            ui_scale: 1.0,
            focus_mode: false,
            show_minimap: false,
            high_contrast: false,
            show_quantities: true,
            quantities_tab_selected: default_quantities_tab_selected(),
            default_styles: DefaultStyles::default(),
            default_measure_unit: MeasureUnit::default(),
            tool_chest_max_recents: default_max_recents(),
            tool_group_open: BTreeMap::new(),
            active_profile: String::new(),
            workspace: WorkspaceState::default(),
            self_update_error: None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn theme_defaults_to_light() {
        assert_eq!(Theme::default(), Theme::Light);
        assert!(!Theme::default().is_dark());
        assert!(Theme::Dark.is_dark());
    }

    #[test]
    fn theme_all_lists_both_variants() {
        assert_eq!(Theme::ALL, [Theme::Light, Theme::Dark]);
        assert_eq!(Theme::ALL[0].label(), "Light");
        assert_eq!(Theme::ALL[1].label(), "Dark");
    }

    #[test]
    fn theme_serde_roundtrips() {
        for theme in Theme::ALL {
            let json = serde_json::to_string(&theme).expect("serialize");
            assert!(json.contains(&theme.label().to_lowercase()));
            let back: Theme = serde_json::from_str(&json).expect("deserialize");
            assert_eq!(back, theme);
        }
    }

    #[test]
    fn prefs_without_theme_field_default_to_light() {
        let prefs: AppPrefs = serde_json::from_str("{}").expect("deserialize");
        assert_eq!(prefs.theme, Theme::Light);
        assert_eq!(prefs, AppPrefs::default());
    }

    #[test]
    fn prefs_roundtrip() {
        let prefs = AppPrefs {
            theme: Theme::Dark,
            show_markups_list: true,
            show_tool_chest: true,
            show_pages: true,
            zoom: 1.5,
            current_page: 2,
            tool_chest_library: StylePresetLibrary::new(),
            ui_scale: 1.0,
            focus_mode: true,
            show_minimap: false,
            high_contrast: true,
            show_quantities: true,
            quantities_tab_selected: false,
            default_styles: DefaultStyles::default(),
            default_measure_unit: MeasureUnit::Inch,
            tool_chest_max_recents: 12,
            tool_group_open: BTreeMap::new(),
            active_profile: String::new(),
            workspace: WorkspaceState::default(),
            self_update_error: Some("previous self-update failed".to_string()),
        };
        let json = serde_json::to_string_pretty(&prefs).expect("serialize");
        let back: AppPrefs = serde_json::from_str(&json).expect("deserialize");
        assert_eq!(back, prefs);
    }

    #[test]
    fn prefs_without_workspace_defaults_to_default_workspace() {
        // Legacy prefs that omit the `workspace` key should fall back to
        // `WorkspaceState::default()` via `#[serde(default)]`.
        let json = r#"{}"#;
        let prefs: AppPrefs = serde_json::from_str(json).expect("deserialize");
        assert_eq!(prefs.workspace, WorkspaceState::default());
    }

    #[test]
    fn prefs_roundtrip_with_workspace() {
        let prefs = AppPrefs {
            theme: Theme::Light,
            show_markups_list: true,
            show_tool_chest: true,
            show_pages: true,
            zoom: 1.0,
            current_page: 0,
            tool_chest_library: StylePresetLibrary::new(),
            ui_scale: 1.0,
            focus_mode: false,
            show_minimap: false,
            high_contrast: false,
            show_quantities: true,
            quantities_tab_selected: true,
            default_styles: DefaultStyles::default(),
            default_measure_unit: MeasureUnit::Point,
            tool_chest_max_recents: 8,
            tool_group_open: BTreeMap::new(),
            active_profile: String::new(),
            workspace: WorkspaceState::default(),
            self_update_error: None,
        };
        let json = serde_json::to_string_pretty(&prefs).expect("serialize");
        let back: AppPrefs = serde_json::from_str(&json).expect("deserialize");
        assert_eq!(back, prefs);
    }

    #[test]
    fn self_update_error_defaults_and_roundtrips() {
        // Legacy prefs that omit the key load as None.
        let prefs: AppPrefs = serde_json::from_str("{}").expect("deserialize");
        assert_eq!(prefs.self_update_error, None);
        for message in [None, Some("update install failed".to_string())] {
            let prefs = AppPrefs {
                self_update_error: message,
                ..AppPrefs::default()
            };
            let json = serde_json::to_string(&prefs).expect("serialize");
            let back: AppPrefs = serde_json::from_str(&json).expect("deserialize");
            assert_eq!(back.self_update_error, prefs.self_update_error);
        }
    }

    #[test]
    fn show_quantities_defaults_to_true() {
        let prefs: AppPrefs = serde_json::from_str("{}").expect("deserialize");
        assert!(prefs.show_quantities);
    }

    #[test]
    fn quantities_tab_selected_defaults_to_false() {
        let prefs: AppPrefs = serde_json::from_str("{}").expect("deserialize");
        assert!(!prefs.quantities_tab_selected);
    }

    #[test]
    fn show_quantities_serde_roundtrip() {
        for value in [true, false] {
            let prefs = AppPrefs {
                show_quantities: value,
                ..AppPrefs::default()
            };
            let json = serde_json::to_string(&prefs).expect("serialize");
            let back: AppPrefs = serde_json::from_str(&json).expect("deserialize");
            assert_eq!(back.show_quantities, value);
        }
    }

    #[test]
    fn quantities_tab_selected_serde_roundtrip() {
        for value in [true, false] {
            let prefs = AppPrefs {
                quantities_tab_selected: value,
                ..AppPrefs::default()
            };
            let json = serde_json::to_string(&prefs).expect("serialize");
            let back: AppPrefs = serde_json::from_str(&json).expect("deserialize");
            assert_eq!(back.quantities_tab_selected, value);
        }
    }

    #[test]
    fn sanitise_clamps_ui_scale_zoom_and_recents() {
        for (raw, expected) in [
            (0.0_f32, MIN_UI_SCALE),
            (-2.0, MIN_UI_SCALE),
            (1e9, MAX_UI_SCALE),
            (f32::MAX, MAX_UI_SCALE),
            (f32::NAN, 1.0),
            (f32::INFINITY, 1.0),
            (1.5, 1.5),
        ] {
            let mut prefs = AppPrefs {
                ui_scale: raw,
                ..AppPrefs::default()
            };
            let changed = prefs.sanitise();
            assert_eq!(prefs.ui_scale, expected, "ui_scale {raw}");
            assert_eq!(changed, raw != expected, "changed flag for {raw}");
        }
        let mut prefs = AppPrefs {
            zoom: 1e9,
            tool_chest_max_recents: 999,
            ..AppPrefs::default()
        };
        assert!(prefs.sanitise());
        assert_eq!(prefs.zoom, view::MAX_ZOOM);
        assert_eq!(prefs.tool_chest_max_recents, 32);
        assert!(
            !prefs.sanitise(),
            "already-sanitised prefs report no change"
        );
    }
}
