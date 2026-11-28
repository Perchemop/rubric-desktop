//! Toolbar: tool groups and active tool selection.

use eframe::egui::{Align, Layout, Ui};

use crate::domain::project::ToolSet;
use crate::domain::{MarkupKind, Tool, ToolGroup};
use crate::ui::icon_button::{
    draw_arrow_icon, draw_calibrate_icon, draw_callout_icon, draw_cloud_icon, draw_ellipse_icon,
    draw_highlight_icon, draw_ink_icon, draw_length_icon, draw_line_icon, draw_measure_angle_icon,
    draw_measure_area_icon, draw_measure_count_icon, draw_measure_diameter_icon,
    draw_measure_perimeter_icon, draw_measure_radius_icon, draw_note_icon, draw_polygon_icon,
    draw_polyline_icon, draw_rectangle_icon, draw_select_icon, draw_squiggly_icon, draw_stamp_icon,
    draw_strikeout_icon, draw_text_icon, draw_underline_icon, icon_button,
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
        &[Tool::Text, Tool::Callout, Tool::Note, Tool::Stamp],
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

/// Draw a single "Tools" drop-down menu button that lists every tool grouped
/// by family. This replaces the inline toolbar strip so the top bar stays
/// compact regardless of how many tools exist.
///
/// Follows the same pattern as the canvas context-menu tool list
/// (`ui/menu.rs`): each item is a [`egui::selectable_label`] that shows a
/// checkmark beside the active tool and the shortcut key (e.g. `"Highlight\tH"`).
pub(crate) fn draw_tool_dropdown(ui: &mut Ui, active: &mut Tool) -> bool {
    let mut changed = false;
    ui.menu_button("Tools", |ui| {
        // Group tools by family so related tools sit together, mirroring
        // TOOL_FAMILIES but without the inline icons.
        for (_family_name, tools) in TOOL_FAMILIES.iter() {
            if !tools.is_empty() {
                ui.label((*_family_name).to_string());
                for tool in tools.iter() {
                    let selected = *active == *tool;
                    let text = match tool.shortcut_key() {
                        Some(key) => format!("{}\t{}", tool.label(), key.to_ascii_uppercase()),
                        None => tool.label().to_string(),
                    };
                    if ui.selectable_label(selected, text).clicked() {
                        *active = *tool;
                        changed = true;
                    }
                }
                ui.separator();
            }
        }
    });
    changed
}

pub(crate) fn draw_tool_groups(
    ui: &mut Ui,
    active: &mut Tool,
    _mode: &mut super::app::InspectorMode,
    hint: &mut String,
) {
    ui.with_layout(Layout::top_down(Align::Min), |ui| {
        ui.heading("Tools");
        ui.separator();

        // Single source of truth: TOOL_FAMILIES drives both this panel
        // and the top bar dropdown (`draw_tool_dropdown`). Calibrate is
        // included via its own family in TOOL_FAMILIES.
        for (family_name, tools) in TOOL_FAMILIES.iter() {
            ui.collapsing(*family_name, |ui| {
                for tool in tools.iter() {
                    if tool_button(ui, active, *tool, tool.label()) {
                        *hint = format!("Using {}", tool.label());
                    }
                }
            });
        }

        ui.separator();
        ui.small("Click canvas to place shapes; drag to move selection.");
    });
}

/// Build a tool set from a group (for future reuse).
#[allow(dead_code)]
fn tools_for_group(g: ToolGroup) -> Vec<MarkupKind> {
    match g {
        ToolGroup::Review => ToolSet::default_review().tools,
        ToolGroup::Shapes => ToolSet::default_shapes().tools,
        ToolGroup::Paths => vec![MarkupKind::Line, MarkupKind::Arrow, MarkupKind::Ink],
        ToolGroup::Measure => ToolSet::default_measure().tools,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every `Tool` variant must appear exactly once in `TOOL_FAMILIES`,
    /// including `Tool::Calibrate` which was previously missing from both
    /// pickers. This is the single source of truth for both the top bar
    /// dropdown and the left panel Toolbox.
    #[test]
    fn tool_families_contains_all_25_tools_including_calibrate() {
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
            "TOOL_FAMILIES must contain exactly 25 tools"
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
