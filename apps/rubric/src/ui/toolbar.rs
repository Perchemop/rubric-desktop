//! Toolbar: tool groups and active tool selection.

use eframe::egui::{Align, Layout, Ui};

use crate::domain::Tool;
use crate::ui::icon_button::{
    draw_arrow_icon, draw_calibrate_icon, draw_callout_icon, draw_cloud_icon, draw_ellipse_icon,
    draw_highlight_icon, draw_ink_icon, draw_legend_icon, draw_length_icon, draw_line_icon,
    draw_measure_angle_icon, draw_measure_area_icon, draw_measure_count_icon,
    draw_measure_diameter_icon, draw_measure_perimeter_icon, draw_measure_radius_icon,
    draw_note_icon, draw_polygon_icon, draw_polyline_icon, draw_rectangle_icon, draw_select_icon,
    draw_squiggly_icon, draw_stamp_icon, draw_strikeout_icon, draw_text_icon, draw_underline_icon,
    icon_button,
};

/// Map a tool to its icon drawing function.
fn tool_icon(tool: Tool) -> fn(&eframe::egui::Painter, eframe::egui::Rect, eframe::egui::Color32) {
    match tool {
        Tool::Select => draw_select_icon,
        Tool::Highlight => draw_highlight_icon,
        Tool::Strikeout => draw_strikeout_icon,
        Tool::Underline => draw_underline_icon,
        Tool::Squiggly => draw_squiggly_icon,
        Tool::Text => draw_text_icon,
        Tool::Callout => draw_callout_icon,
        Tool::Note => draw_note_icon,
        Tool::Stamp => draw_stamp_icon,
        Tool::Legend => draw_legend_icon,
        Tool::Rectangle => draw_rectangle_icon,
        Tool::Ellipse => draw_ellipse_icon,
        Tool::Cloud => draw_cloud_icon,
        Tool::Polygon => draw_polygon_icon,
        Tool::Polyline => draw_polyline_icon,
        Tool::Line => draw_line_icon,
        Tool::Arrow => draw_arrow_icon,
        Tool::Ink => draw_ink_icon,
        Tool::MeasureLength => draw_length_icon,
        Tool::MeasurePerimeter => draw_measure_perimeter_icon,
        Tool::MeasureArea => draw_measure_area_icon,
        Tool::MeasureAngle => draw_measure_angle_icon,
        Tool::MeasureDiameter => draw_measure_diameter_icon,
        Tool::MeasureRadius => draw_measure_radius_icon,
        Tool::MeasureCount => draw_measure_count_icon,
        Tool::Calibrate => draw_calibrate_icon,
    }
}

fn tool_button(ui: &mut Ui, active: &mut Tool, tool: Tool, label: &str) -> bool {
    let is_active = *active == tool;
    let icon = tool_icon(tool);
    let mut response = icon_button(ui, icon, label, is_active);
    if let Some(key) = tool.shortcut_key() {
        response = response.on_hover_text(format!("{} ({})", label, key.to_ascii_uppercase()));
    }
    if response.clicked() {
        *active = tool;
        true
    } else {
        false
    }
}

/// Tool families used to order and visually group the toolbar strip.
/// Each family is a contiguous run of tools; a small gap separates families.
const TOOL_FAMILIES: &[(&str, &[Tool])] = &[
    (
        "Select",
        &[
            Tool::Select,
            Tool::Highlight,
            Tool::Strikeout,
            Tool::Underline,
            Tool::Squiggly,
        ],
    ),
    (
        "Review",
        &[
            Tool::Text,
            Tool::Callout,
            Tool::Note,
            Tool::Stamp,
            Tool::Legend,
        ],
    ),
    (
        "Shapes",
        &[
            Tool::Rectangle,
            Tool::Ellipse,
            Tool::Cloud,
            Tool::Polygon,
            Tool::Polyline,
        ],
    ),
    ("Paths", &[Tool::Line, Tool::Arrow, Tool::Ink]),
    (
        "Measure",
        &[
            Tool::MeasureLength,
            Tool::MeasurePerimeter,
            Tool::MeasureArea,
            Tool::MeasureAngle,
            Tool::MeasureDiameter,
            Tool::MeasureRadius,
            Tool::MeasureCount,
        ],
    ),
    ("Calibrate", &[Tool::Calibrate]),
];

/// Draw the "Tools" list in the left panel, grouped by family in collapsible
/// sections. Single source of truth with the main toolbar runtime.
///
/// v0.8.11 P2 (spec R2): each group's open/closed state is persisted in the
/// prefs store (`AppPrefs::tool_group_open`) so it survives restarts. The
/// panel records clicks into the caller-owned map (absent keys default to
/// open) and returns `true` when any header was toggled this frame so the
/// caller can save through the standard prefs path.
pub(crate) fn draw_tool_groups(
    ui: &mut Ui,
    active: &mut Tool,
    _mode: &mut super::app::InspectorMode,
    hint: &mut String,
    tool_group_open: &mut std::collections::BTreeMap<String, bool>,
) -> bool {
    let mut any_toggled = false;
    ui.with_layout(Layout::top_down(Align::Min), |ui| {
        ui.heading("Tools");
        ui.separator();

        // Single source of truth: TOOL_FAMILIES drives this panel, the
        // main toolbar runtime (`ui/toolbar_runtime.rs`) and the canvas
        // context menu. Calibrate is included via its own family in
        // TOOL_FAMILIES.
        for (family_name, tools) in TOOL_FAMILIES.iter() {
            // Absent keys (first run, upgraded profile, corrupt file) fall
            // back to today's default: the group starts open. `default_open`
            // seeds egui's per-context collapsing state on the first frame;
            // egui then toggles natively on click and this code only mirrors
            // the flip into the persisted map (v0.8.11 P2 spec R2). Note
            // `.open(Some(_))` cannot be used here: in egui 0.38 that
            // override wins every frame and clicks would stop toggling.
            let stored_open = tool_group_open.get(*family_name).copied().unwrap_or(true);
            let response = egui::CollapsingHeader::new(*family_name)
                .default_open(stored_open)
                .show(ui, |ui| {
                    for tool in tools.iter() {
                        if tool_button(ui, active, *tool, tool.label()) {
                            *hint = format!("Using {}", tool.label());
                        }
                    }
                });
            if response.header_response.clicked() {
                tool_group_open.insert((*family_name).to_string(), !stored_open);
                any_toggled = true;
            }
        }

        ui.separator();
        ui.small("Click canvas to place shapes; drag to move selection.");
    });
    any_toggled
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every `Tool` variant must appear exactly once in `TOOL_FAMILIES`,
    /// including `Tool::Calibrate` which was previously missing from the
    /// pickers. This is the single source of truth for the left panel
    /// Toolbox and the toolbar command labels.
    #[test]
    fn tool_families_contains_all_26_tools_including_calibrate() {
        let mut found: Vec<Tool> = Vec::new();
        for (_family, tools) in TOOL_FAMILIES.iter() {
            for tool in tools.iter() {
                found.push(*tool);
            }
        }

        // All 25 variants must be present, each exactly once.
        let expected: Vec<Tool> = vec![
            Tool::Select,
            Tool::Highlight,
            Tool::Strikeout,
            Tool::Underline,
            Tool::Squiggly,
            Tool::Text,
            Tool::Callout,
            Tool::Note,
            Tool::Stamp,
            Tool::Legend,
            Tool::Rectangle,
            Tool::Ellipse,
            Tool::Cloud,
            Tool::Polygon,
            Tool::Polyline,
            Tool::Line,
            Tool::Arrow,
            Tool::Ink,
            Tool::MeasureLength,
            Tool::MeasurePerimeter,
            Tool::MeasureArea,
            Tool::MeasureAngle,
            Tool::MeasureDiameter,
            Tool::MeasureRadius,
            Tool::MeasureCount,
            Tool::Calibrate,
        ];

        assert_eq!(
            found.len(),
            expected.len(),
            "TOOL_FAMILIES must contain exactly 26 tools"
        );

        for tool in &expected {
            assert!(
                found.contains(tool),
                "TOOL_FAMILIES is missing tool {:?}",
                tool
            );
        }

        // No duplicates: each tool appears exactly once.
        for tool in &found {
            let count = found.iter().filter(|t| *t == tool).count();
            assert_eq!(
                count, 1,
                "tool {:?} appears {} times in TOOL_FAMILIES",
                tool, count
            );
        }

        // Calibrate must be present (regression: was missing from both pickers).
        assert!(
            found.contains(&Tool::Calibrate),
            "Tool::Calibrate must be in TOOL_FAMILIES"
        );
    }
}
